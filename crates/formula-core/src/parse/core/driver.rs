//! Syntax-agnostic core driver running on `src/stack.rs` `Calls`, owning `Host<'a, 's>`,
//! Two-Tier `GroupFrame` style lifecycle, 4-Tier symbol resolution, user-macro expansion,
//! and `ParseCache` chunk reuse (`§3.2–§3.4, §5.3`).
//!
//! Structural invariant (`§3.1, §7.1`):
//! - Zero references to `crate::symbols`, `crate::variants`, `SemanticKind`, or grammar-specific
//!   command names / diagnostic messages. All leaf semantic builders and diagnostic formatting
//!   are delegated through `ElementRegistry::hooks` (`GrammarHooks`) and `ElementSpec` callbacks.

use std::any::{Any, TypeId};
use std::sync::Arc;

use crate::parse::core::cache::{
    BudgetCost, BudgetLedger, ParseCache, ParseCacheEntry, ScopeStyle,
};
use crate::parse::core::cursor::{
    BracketScanOutcome, CompactAtomText, ConsumedAtom, CoreCursor, LexAtomView, OpaqueScanMatch,
    SpliceFrame, SubBufferCloser, VirtualAtom,
};
use crate::parse::core::dyck::DyckSummary;
use crate::parse::core::env::{
    BindingEnv, BindingValue, ChunkEnvDelta, CompactReadSet, MacroBodyPiece, UserControlSeqDef,
};
use crate::parse::core::lexer::{AtomScanner, LexAtom, LexAtomKind, OpaqueScanRule};
use crate::parse::core::rope::TextRope;
use crate::parse::core::sink::{BatchSink, FullBuilder, NodeMarker, Sink};
use crate::parse::element::{
    ARG_BRACE_DELIMITER_DIAG, BRACE_DELIMITER_DIAG, BarrierMask, DyckContribution, ElementDispatch,
    ElementId, ElementRegistry, ElementRole, ElementSpec, GroupSplitRecord, LexMode, PkgId,
    PkgMask, RoleTag, SemTokClass, SlotKind, SlotSpec, StyleMutation, TriggerSite,
};
use crate::parse::host::{
    AtomEntry, BindingDecl, BracketSlice, DelimiterDiagnostics, GroupExtState, RowExtState,
    StopCond, StopOutcome, SymbolLookup,
};
use crate::parse::notice::{ErrorId, Fix, Notice, NoticeLevel, RelSpan, TextSpan};
use crate::parse::symbol::{
    DefId, GroupOpenTag, MacroShapeSummary, NamespaceId, RelDefEntry, RelDefTarget,
    RelExpansionEntry, RelParentScope, RelRefEntry, RelScope, RelSymbolDelta, ScopeId, SymbolId,
    SymbolTable,
};
use crate::parse::tree::{
    ChunkPayload, LoweredProgram, MAX_CHUNK_FANOUT, NodeFlags, NodeSemanticIndex, ParsedFormula,
    SyntaxChild, SyntaxChunk, SyntaxNode,
};
use crate::semantic::{MathLevel, SemanticItem, SemanticNode};
use crate::session::StepStats;
use crate::stack::Calls;

/// Math/text list entry inside a [`GroupFrame`]: distinguishes atoms from inline `StyleSwitch`
/// markers so `ElementRole::NucleusModifier` attaches to the preceding atom across intervening
/// non-atom style switches while closing open prime runs on style transitions.
#[derive(Clone, Debug)]
pub(in crate::parse::core) enum ListEntry {
    Atom(AtomEntry),
    StyleSwitch(SemanticItem),
}

impl ListEntry {
    #[inline]
    pub(in crate::parse::core) fn into_semantic_item(
        self,
        registry: &ElementRegistry,
    ) -> SemanticItem {
        match self {
            Self::Atom(mut ae) => {
                if let Some(p_sup) = ae.prime_sup_open.take() {
                    (registry.hooks.attach_open_prime)(ae.item, p_sup)
                } else {
                    ae.item
                }
            }
            Self::StyleSwitch(it) => it,
        }
    }
}

/// Core-owned group frame implementing Two-Tier style scoping and slice-watermark tracking (`§3.1–§3.4`).
#[derive(Debug)]
pub(in crate::parse::core) struct GroupFrame {
    pub(in crate::parse::core) entry_style: ScopeStyle,
    /// Group-local style (ink, scale, font, bold): persists across `GroupSplit` until group close,
    /// while resetting at `finish_middle_segment`'s `unsave` + `push_math` transition.
    pub(in crate::parse::core) group_style: ScopeStyle,
    /// Active math-list `style_node` state: resets at `GroupSplit`, while persisting across
    /// `finish_middle_segment` on the spliced math list.
    pub(in crate::parse::core) mlist_level: MathLevel,
    pub(in crate::parse::core) mlist_cramped: bool,
    pub(in crate::parse::core) non_script_pending: bool,
    pub(in crate::parse::core) entries: Vec<ListEntry>,
    pub(in crate::parse::core) pending_split: Option<(Vec<SemanticItem>, GroupSplitRecord)>,
    pub(in crate::parse::core) ext_states: Vec<(TypeId, Box<dyn Any>)>,
    pub(in crate::parse::core) row_states: Option<Vec<(TypeId, Box<dyn Any>)>>,
    pub(in crate::parse::core) used_container_state: bool,
    pub(in crate::parse::core) is_plain_brace_group: bool,
    pub(in crate::parse::core) forbid_splice_close_above: Option<u16>,
    /// Active `parse_and_memoize_slice` entry watermark guarding against cross-leaf mutations (`Claude #4872751299`).
    pub(in crate::parse::core) slice_watermark: usize,
    pub(in crate::parse::core) mutated_before_watermark: bool,
    /// True if a `NucleusModifier` popped with zero preceding atoms in `entries` (`Claude #4874302301`).
    pub(in crate::parse::core) reached_before_empty_start: bool,
    pub(in crate::parse::core) charged_depth: u16,
    pub(in crate::parse::core) exceeded_depth_budget: bool,
}

impl GroupFrame {
    pub(in crate::parse::core) fn new(entry_style: ScopeStyle, is_grid_row: bool) -> Self {
        Self {
            entry_style,
            group_style: entry_style,
            mlist_level: entry_style.math_level,
            mlist_cramped: entry_style.cramped,
            non_script_pending: entry_style.non_script_pending,
            entries: Vec::new(),
            pending_split: None,
            ext_states: Vec::new(),
            row_states: is_grid_row.then(Vec::new),
            used_container_state: false,
            is_plain_brace_group: false,
            forbid_splice_close_above: None,
            slice_watermark: 0,
            mutated_before_watermark: false,
            reached_before_empty_start: false,
            charged_depth: 0,
            exceeded_depth_budget: false,
        }
    }

    #[inline]
    pub(in crate::parse::core) const fn active_style(&self) -> ScopeStyle {
        ScopeStyle {
            math_level: self.mlist_level,
            cramped: self.mlist_cramped,
            font: self.group_style.font,
            bold_mode: self.group_style.bold_mode,
            in_text: self.group_style.in_text,
            size_scale: self.group_style.size_scale,
            ink: self.group_style.ink,
            non_script_pending: self.non_script_pending,
        }
    }

    fn drain_current_segment(&mut self, registry: &ElementRegistry) -> Vec<SemanticItem> {
        self.entries
            .drain(..)
            .map(|e| e.into_semantic_item(registry))
            .collect()
    }

    pub(in crate::parse::core) fn finalize_items(
        &mut self,
        registry: &ElementRegistry,
    ) -> Vec<SemanticItem> {
        let cur_items = self.drain_current_segment(registry);
        if let Some((num_items, split_rec)) = self.pending_split.take() {
            let size_override = (self.group_style.size_scale != self.entry_style.size_scale)
                .then_some(self.group_style.size_scale);
            let ink_override =
                (self.group_style.ink != self.entry_style.ink).then_some(self.group_style.ink);
            let finalizer = registry
                .element_by_id(split_rec.elem_id)
                .and_then(|spec| spec.finalize_split)
                .unwrap_or(split_rec.finalize);
            return vec![finalizer(
                num_items,
                cur_items,
                &split_rec,
                size_override,
                ink_override,
            )];
        }
        cur_items
    }
}

/// Concrete execution host passed to `Element` callbacks (`§3.2`).
///
/// Every field is `pub(in crate::parse::core)` so external syntax elements cannot bypass hook APIs.
#[derive(Debug)]
pub(crate) struct Host<'a, 's> {
    pub(in crate::parse::core) calls: Calls,
    pub(in crate::parse::core) rope: &'a TextRope,
    pub(in crate::parse::core) registry: &'a ElementRegistry,
    pub(in crate::parse::core) cursor: CoreCursor<'a>,
    pub(in crate::parse::core) env: &'s mut BindingEnv,
    pub(in crate::parse::core) cache: Option<&'s mut ParseCache>,
    pub(in crate::parse::core) groups: Vec<GroupFrame>,
    pub(in crate::parse::core) logical_depth: u16,
    pub(in crate::parse::core) max_observed_depth: u16,
    pub(in crate::parse::core) budget: BudgetLedger,
    pub(in crate::parse::core) strict_errored: bool,
    pub(in crate::parse::core) strict_error_count: u32,
    pub(in crate::parse::core) active_read_set: CompactReadSet,
    pub(in crate::parse::core) active_env_delta: ChunkEnvDelta,
    pub(in crate::parse::core) env_scope_stack: Vec<(CompactReadSet, ChunkEnvDelta)>,
    pub(in crate::parse::core) memoized_slice_frame_depth: Option<usize>,
    pub(in crate::parse::core) construct_depth: u16,
    pub(in crate::parse::core) hit_construct_eof: bool,
    pub(in crate::parse::core) ir_rebuilt: u32,
    pub(in crate::parse::core) ir_reused: u32,
    pub(in crate::parse::core) sink: Sink<'s>,
}

impl<'a, 's> Host<'a, 's> {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::parse::core) fn new(
        calls: Calls,
        rope: &'a TextRope,
        registry: &'a ElementRegistry,
        cursor: CoreCursor<'a>,
        env: &'s mut BindingEnv,
        cache: Option<&'s mut ParseCache>,
        entry_style: ScopeStyle,
        sink: Sink<'s>,
    ) -> Self {
        let budget = BudgetLedger {
            max_macros: env.max_macros(),
            max_buffer: env.max_buffer(),
            ..BudgetLedger::default()
        };
        let entry_hashes = env.per_ns_hashes();
        Self {
            calls,
            rope,
            registry,
            cursor,
            env,
            cache,
            groups: vec![GroupFrame::new(entry_style, false)],
            logical_depth: 0,
            max_observed_depth: 0,
            budget,
            strict_errored: false,
            strict_error_count: 0,
            active_read_set: CompactReadSet::with_entry_ns_hashes(entry_hashes),
            active_env_delta: ChunkEnvDelta::default(),
            env_scope_stack: Vec::new(),
            memoized_slice_frame_depth: None,
            construct_depth: 0,
            hit_construct_eof: false,
            ir_rebuilt: 0,
            ir_reused: 0,
            sink,
        }
    }

    #[inline]
    pub(in crate::parse::core) fn enter_construct(&mut self) {
        if self.construct_depth == 0 {
            let _ = self.cursor.take_hit_base_eof();
        }
        self.construct_depth = self.construct_depth.saturating_add(1);
    }

    #[inline]
    pub(in crate::parse::core) fn exit_construct(&mut self) {
        if self.construct_depth > 0 && self.cursor.take_hit_base_eof() {
            self.hit_construct_eof = true;
            self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
        }
        self.construct_depth = self.construct_depth.saturating_sub(1);
    }

    #[inline]
    pub(crate) fn mark_active_group_plain_brace(&mut self) {
        if let Some(grp) = self.groups.last_mut() {
            grp.is_plain_brace_group = true;
        }
    }

    #[inline]
    pub(crate) fn active_group_is_plain_brace(&self) -> bool {
        self.groups.last().is_some_and(|g| g.is_plain_brace_group)
    }

    #[inline]
    pub(crate) fn forbid_active_group_inner_splice_close(&mut self) {
        let cur_depth = self.cursor.splice_depth();
        if let Some(grp) = self.groups.last_mut() {
            grp.forbid_splice_close_above = Some(cur_depth);
        }
    }

    fn push_env_delta_scope(&mut self) {
        let entry_hashes = self.env.per_ns_hashes();
        let saved_reads = std::mem::replace(
            &mut self.active_read_set,
            CompactReadSet::with_entry_ns_hashes(entry_hashes),
        );
        let saved_delta = std::mem::take(&mut self.active_env_delta);
        self.env_scope_stack.push((saved_reads, saved_delta));
    }

    fn pop_env_delta_scope(&mut self) {
        if let Some((mut parent_reads, mut parent_delta)) = self.env_scope_stack.pop() {
            let child_reads = std::mem::take(&mut self.active_read_set);
            let child_delta = std::mem::take(&mut self.active_env_delta);
            parent_reads.merge_from_child(&child_reads, &parent_delta);
            // Local bindings in `child_delta.local_delta` were just undone by `self.env.pop_group()`;
            // only `child_delta.global_delta` survives into the enclosing scope (clearing any prior
            // local write to the same symbol in `parent_delta`, `Codex #4874206871`)!
            parent_delta.merge_global_from_closed_child(&child_delta.global_delta);
            self.active_read_set = parent_reads;
            self.active_env_delta = parent_delta;
        }
    }

    /// Clones the lightweight `Rc`-backed [`Calls`] handle for `stacked_element!` callbacks.
    #[inline]
    pub(crate) fn calls(&self) -> Calls {
        self.calls.clone()
    }

    #[inline]
    pub(crate) fn registry(&self) -> &'a ElementRegistry {
        self.registry
    }

    #[inline]
    pub(crate) fn env_ref(&self) -> &BindingEnv {
        self.env
    }

    #[inline]
    pub(crate) fn lex_mode(&self) -> LexMode {
        self.cursor.lex_mode()
    }

    #[inline]
    pub(crate) fn set_lex_mode(&mut self, mode: LexMode) {
        self.cursor.set_lex_mode(mode);
    }

    #[inline]
    pub(crate) fn active_style(&self) -> ScopeStyle {
        self.groups
            .last()
            .map_or_else(ScopeStyle::default, GroupFrame::active_style)
    }

    #[inline]
    pub(crate) fn active_entry_style(&self) -> ScopeStyle {
        self.groups
            .last()
            .map_or_else(ScopeStyle::default, |g| g.entry_style)
    }

    #[inline]
    pub(crate) fn entry_math_level(&self) -> MathLevel {
        self.groups
            .first()
            .map_or(MathLevel::Disp, |g| g.entry_style.math_level)
    }

    #[inline]
    pub(crate) fn is_at_root_group(&self) -> bool {
        self.groups.len() == 1
    }

    #[inline]
    pub(crate) fn active_group_has_items(&self) -> bool {
        self.groups
            .last()
            .is_some_and(|g| !g.entries.is_empty() || g.pending_split.is_some())
    }

    #[inline]
    pub(crate) fn active_group_has_atoms(&self) -> bool {
        self.groups.last().is_some_and(|g| {
            g.entries.iter().any(|e| matches!(e, ListEntry::Atom(_))) || g.pending_split.is_some()
        })
    }

    #[inline]
    pub(crate) fn strict_errored(&self) -> bool {
        self.strict_errored
    }

    #[inline]
    pub(crate) fn strict_error_count(&self) -> u32 {
        self.strict_error_count
    }

    #[inline]
    pub(crate) fn will_exceed_nesting_depth(&self, add: u16) -> bool {
        self.logical_depth.saturating_add(add) > self.budget.max_nesting
    }

    #[inline]
    pub(crate) fn scope_base(&self) -> u32 {
        self.cursor.scope_base()
    }

    #[inline]
    pub(crate) fn last_rel_end(&self) -> u32 {
        self.cursor.last_rel_end()
    }

    #[inline]
    pub(crate) fn source_byte_len(&self) -> u32 {
        self.rope.byte_len()
    }

    #[inline]
    pub(crate) fn in_splice(&self) -> bool {
        self.cursor.in_splice()
    }

    #[inline]
    pub(crate) fn is_full_sink(&self) -> bool {
        self.sink.is_full()
    }

    // ── 1. Atomic Cursor, Trivia Consumption & Opaque Raw-Span Scanning ──

    /// Peeks the `k`-th upcoming non-trivia atom (`k = 0` is next significant token).
    pub(crate) fn peek_atom(&mut self, k: usize) -> Option<LexAtomView<'_>> {
        self.cursor.peek_nth(k, false)
    }

    /// Peeks the immediate front atom including whitespace and line-comment trivia.
    pub(crate) fn peek_raw_atom(&mut self, k: usize) -> Option<LexAtomView<'_>> {
        self.cursor.peek_nth(k, true)
    }

    /// Drains leading comment trivia only (preserving significant `Whitespace` in `LexMode::Text`).
    pub(crate) fn skip_comments(&mut self) {
        while let Some(front) = self.cursor.peek_nth(0, true) {
            if front.kind != LexAtomKind::Comment {
                break;
            }
            let from_splice = front.from_splice;
            if let Some(consumed) = self.cursor.bump_raw()
                && !from_splice
                && let Sink::Full(fb) = &mut self.sink
            {
                let text = match &consumed {
                    ConsumedAtom::Source(a) => self.cursor.source_text(a.span()),
                    ConsumedAtom::Virtual(va) => va.text.as_str(),
                };
                fb.push_token(
                    LexAtomKind::Comment,
                    RoleTag::TRIVIA,
                    SemTokClass::Comment,
                    text,
                    &DyckSummary::neutral(),
                    BarrierMask::NONE,
                    0,
                    NodeFlags::OPAQUE_LEX,
                );
            }
        }
    }

    fn skip_source_ws_after_text_control_word(&mut self) {
        if self.cursor.lex_mode() == LexMode::Text
            && !self.cursor.in_splice()
            && self
                .cursor
                .peek_nth(0, true)
                .is_some_and(|f| !f.from_splice && f.kind == LexAtomKind::Whitespace)
            && let Some(ConsumedAtom::Source(ws_a)) = self.cursor.bump_raw()
            && let Sink::Full(fb) = &mut self.sink
        {
            let text = self.cursor.source_text(ws_a.span());
            fb.push_token(
                LexAtomKind::Whitespace,
                RoleTag::TRIVIA,
                SemTokClass::Plain,
                text,
                &DyckSummary::neutral(),
                BarrierMask::NONE,
                0,
                NodeFlags::NONE,
            );
        }
    }

    /// Drains leading whitespace and comment trivia, recording lossless green tokens in `Sink::Full`.
    pub(crate) fn skip_trivia(&mut self) {
        while let Some(front) = self.cursor.peek_nth(0, true) {
            if !front.kind.is_trivia() {
                break;
            }
            let is_comment = front.kind == LexAtomKind::Comment;
            let from_splice = front.from_splice;
            if let Some(consumed) = self.cursor.bump_raw()
                && !from_splice
                && let Sink::Full(fb) = &mut self.sink
            {
                let text = match &consumed {
                    ConsumedAtom::Source(a) => self.cursor.source_text(a.span()),
                    ConsumedAtom::Virtual(va) => va.text.as_str(),
                };
                let flags = if is_comment {
                    NodeFlags::OPAQUE_LEX
                } else {
                    NodeFlags::NONE
                };
                let cls = if is_comment {
                    SemTokClass::Comment
                } else {
                    SemTokClass::Plain
                };
                fb.push_token(
                    if is_comment {
                        LexAtomKind::Comment
                    } else {
                        LexAtomKind::Whitespace
                    },
                    RoleTag::TRIVIA,
                    cls,
                    text,
                    &DyckSummary::neutral(),
                    BarrierMask::NONE,
                    0,
                    flags,
                );
            }
        }
    }

    /// Consumes the next non-trivia atom (auto-draining leading trivia), recording it in `Sink::Full`.
    pub(crate) fn eat_atom(&mut self, role: RoleTag, sem_class: SemTokClass) -> RelSpan {
        self.skip_trivia();
        self.eat_raw_atom(role, sem_class)
    }

    /// Consumes the next non-trivia atom and records an explicit [`DyckSummary`] contribution in `Sink::Full`.
    pub(crate) fn eat_atom_with_dyck(
        &mut self,
        role: RoleTag,
        sem_class: SemTokClass,
        dyck: DyckSummary,
    ) -> RelSpan {
        self.skip_trivia();
        let Some(consumed) = self.cursor.bump_raw() else {
            return RelSpan::new(self.cursor.last_rel_end(), 0);
        };
        match consumed {
            ConsumedAtom::Source(a) => {
                let span = a.span();
                if let Sink::Full(fb) = &mut self.sink {
                    let text = self.cursor.source_text(span);
                    let bloom = MacroShapeSummary::token_bloom_bit(text);
                    fb.push_token(
                        a.kind,
                        role,
                        sem_class,
                        text,
                        &dyck,
                        BarrierMask::NONE,
                        bloom,
                        NodeFlags::NONE,
                    );
                }
                if a.kind == LexAtomKind::ControlWord {
                    self.skip_source_ws_after_text_control_word();
                }
                span
            }
            ConsumedAtom::Virtual(va) => va.origin_span,
        }
    }

    /// Consumes a single-character delimiter/atom (splitting `DoubleDollar` `$$` into two 1-byte
    /// `$` tokens if needed) and records `dyck` in `Sink::Full`.
    pub(crate) fn eat_single_char_atom_with_dyck(
        &mut self,
        role: RoleTag,
        sem_class: SemTokClass,
        dyck: DyckSummary,
    ) -> RelSpan {
        if self.cursor.lex_mode() != LexMode::Text {
            self.skip_trivia();
        }
        let Some(consumed) = self.cursor.bump_single_char_raw() else {
            return RelSpan::new(self.cursor.last_rel_end(), 0);
        };
        match consumed {
            ConsumedAtom::Source(a) => {
                let span = a.span();
                if let Sink::Full(fb) = &mut self.sink {
                    let text = self.cursor.source_text(span);
                    let bloom = MacroShapeSummary::token_bloom_bit(text);
                    fb.push_token(
                        a.kind,
                        role,
                        sem_class,
                        text,
                        &dyck,
                        BarrierMask::NONE,
                        bloom,
                        NodeFlags::NONE,
                    );
                }
                span
            }
            ConsumedAtom::Virtual(va) => {
                if !dyck.is_neutral() {
                    self.record_dyck(dyck);
                }
                va.origin_span
            }
        }
    }

    /// Records an explicit [`DyckSummary`] contribution on the active `Sink::Full` green frame.
    pub(crate) fn record_dyck(&mut self, dyck: DyckSummary) {
        if let Sink::Full(fb) = &mut self.sink {
            fb.record_dyck_on_active(&dyck);
        }
    }

    /// Consumes the immediate front atom without skipping trivia.
    pub(crate) fn eat_raw_atom(&mut self, role: RoleTag, sem_class: SemTokClass) -> RelSpan {
        let Some(consumed) = self.cursor.bump_raw() else {
            return RelSpan::new(self.cursor.last_rel_end(), 0);
        };
        match consumed {
            ConsumedAtom::Source(a) => {
                let span = a.span();
                if let Sink::Full(fb) = &mut self.sink {
                    let text = self.cursor.source_text(span);
                    let dyck = match a.kind {
                        LexAtomKind::OpenBrace => DyckSummary::open(GroupOpenTag::Brace),
                        LexAtomKind::CloseBrace => DyckSummary::close(GroupOpenTag::Brace),
                        _ => DyckSummary::neutral(),
                    };
                    let barriers = if a.kind == LexAtomKind::CellSep {
                        BarrierMask::CELL_AMP
                    } else {
                        BarrierMask::NONE
                    };
                    let bloom = MacroShapeSummary::token_bloom_bit(text);
                    fb.push_token(
                        a.kind,
                        role,
                        sem_class,
                        text,
                        &dyck,
                        barriers,
                        bloom,
                        NodeFlags::NONE,
                    );
                }
                if a.kind == LexAtomKind::ControlWord {
                    self.skip_source_ws_after_text_control_word();
                }
                span
            }
            ConsumedAtom::Virtual(va) => va.origin_span,
        }
    }

    /// Reads the raw UTF-8 source slice of `rel_span` inside the current cursor scope.
    #[inline]
    pub(crate) fn slice_rel_str(&self, rel_span: RelSpan) -> &str {
        self.cursor.source_text(rel_span)
    }

    /// Scans an opaque raw payload across active virtual splices and/or the underlying `TextRope`
    /// without leaking grammar rules into `AtomScanner` (`§3.4 #6`, `Codex #4876272197`).
    #[inline]
    pub(crate) fn scan_opaque_until(
        &mut self,
        rule: OpaqueScanRule,
        role: RoleTag,
    ) -> Result<OpaqueScanMatch, Notice> {
        self.scan_opaque_until_for(rule, role, "")
    }

    pub(crate) fn scan_opaque_until_for(
        &mut self,
        rule: OpaqueScanRule,
        role: RoleTag,
        caller_display: &str,
    ) -> Result<OpaqueScanMatch, Notice> {
        self.enter_construct();
        let res = match self.cursor.scan_opaque_source(rule) {
            Ok(matched) => {
                if let Sink::Full(fb) = &mut self.sink {
                    let raw_txt = self.cursor.source_text(matched.consumed_source_span);
                    if !raw_txt.is_empty() {
                        fb.push_token(
                            LexAtomKind::OpaqueRaw,
                            role,
                            SemTokClass::Verbatim,
                            raw_txt,
                            &DyckSummary::neutral(),
                            BarrierMask::NONE,
                            0,
                            NodeFlags::OPAQUE_LEX,
                        );
                        fb.add_flags_to_active(NodeFlags::OPAQUE_LEX);
                    }
                }
                Ok(matched)
            }
            Err((consumed_span, fail)) => {
                let (err_id, reason, rel_span, rel_strict_off, notice) =
                    (self.registry.hooks.format_opaque_error)(
                        fail,
                        caller_display,
                        self.cursor.scope_base(),
                    );
                if let Sink::Full(fb) = &mut self.sink {
                    let raw_txt = self.cursor.source_text(consumed_span);
                    if !raw_txt.is_empty() {
                        fb.push_token(
                            LexAtomKind::OpaqueRaw,
                            role,
                            SemTokClass::Verbatim,
                            raw_txt,
                            &DyckSummary::neutral(),
                            BarrierMask::NONE,
                            0,
                            NodeFlags::OPAQUE_LEX.union(NodeFlags::RECOVERED_AT_END),
                        );
                        fb.add_flags_to_active(
                            NodeFlags::OPAQUE_LEX.union(NodeFlags::RECOVERED_AT_END),
                        );
                    } else {
                        fb.add_flags_to_active(NodeFlags::RECOVERED_AT_END);
                    }
                }
                self.emit_strict_error(err_id, reason, rel_span, rel_strict_off);
                Err(notice)
            }
        };
        self.exit_construct();
        res
    }

    // ── 2. Green Node Lifecycle & Math-List Item / Modifier / Switch Helpers ──

    #[inline]
    pub(crate) fn open_node(
        &mut self,
        elem_id: ElementId,
        role: RoleTag,
        entry_mode: LexMode,
    ) -> NodeMarker {
        self.open_node_with_flags(elem_id, role, entry_mode, NodeFlags::NONE)
    }

    #[inline]
    pub(crate) fn open_isolating_node(
        &mut self,
        elem_id: ElementId,
        role: RoleTag,
        entry_mode: LexMode,
    ) -> NodeMarker {
        self.open_node_with_flags(elem_id, role, entry_mode, NodeFlags::ISOLATING_CONTAINER)
    }

    pub(in crate::parse::core) fn open_node_with_flags(
        &mut self,
        elem_id: ElementId,
        role: RoleTag,
        entry_mode: LexMode,
        flags: NodeFlags,
    ) -> NodeMarker {
        match &mut self.sink {
            Sink::Batch(_) => NodeMarker(0),
            Sink::Full(fb) => fb.open_node(elem_id, role, entry_mode, flags),
        }
    }

    pub(crate) fn mark_node_flags(&mut self, flags: NodeFlags) {
        if let Sink::Full(fb) = &mut self.sink {
            fb.add_flags_to_active(flags);
        }
    }

    pub(crate) fn close_node(&mut self, marker: NodeMarker, sem_node: Option<&Arc<SemanticNode>>) {
        self.close_node_inner(marker, sem_node, false);
    }

    /// Closes a group-owning nested container node that drained its own `GroupFrame`, clearing
    /// `NodeFlags::SCOPED_CONTAINER_FLAGS` on the closed node while preserving inner chunk flags.
    pub(crate) fn close_container_node(
        &mut self,
        marker: NodeMarker,
        sem_node: Option<&Arc<SemanticNode>>,
    ) {
        self.close_node_inner(marker, sem_node, true);
    }

    fn close_node_inner(
        &mut self,
        marker: NodeMarker,
        sem_node: Option<&Arc<SemanticNode>>,
        clears_scoped_flags: bool,
    ) {
        let peeked = self.cursor.take_peeked_flag();
        if let Sink::Full(fb) = &mut self.sink {
            if peeked {
                fb.add_flags_to_active(NodeFlags::PEEKED_AHEAD);
            }
            let _ = fb.close_node(marker, sem_node, &[], clears_scoped_flags);
        }
    }

    /// Pushes a lowered atom [`SemanticItem`] onto the active [`GroupFrame`] math/text list.
    pub(crate) fn push_item(&mut self, item: SemanticItem) {
        self.ir_rebuilt = self.ir_rebuilt.saturating_add(1);
        if let Some(grp) = self.groups.last_mut() {
            grp.non_script_pending = false;
            grp.entries.push(ListEntry::Atom(AtomEntry::plain(item)));
        }
    }

    /// Pushes an [`AtomEntry`] (preserving `prime_sup_open` for prime coalescing) onto the active [`GroupFrame`].
    pub(crate) fn push_atom_entry(&mut self, entry: AtomEntry) {
        self.ir_rebuilt = self.ir_rebuilt.saturating_add(1);
        if let Some(grp) = self.groups.last_mut() {
            grp.non_script_pending = false;
            grp.entries.push(ListEntry::Atom(entry));
        }
    }

    /// Pops the preceding `AtomEntry` in the current segment (looking past non-atom `StyleSwitch`
    /// markers while leaving trailing `StyleSwitch` markers in place).
    pub(crate) fn pop_preceding_atom(&mut self) -> Option<AtomEntry> {
        let is_outermost_grp = self.groups.len() == 1;
        let grp = self.groups.last_mut()?;
        let Some(pos) = grp
            .entries
            .iter()
            .rposition(|e| matches!(e, ListEntry::Atom(_)))
        else {
            grp.reached_before_empty_start = true;
            if grp.slice_watermark > 0 {
                grp.mutated_before_watermark = true;
            }
            if is_outermost_grp {
                self.mark_node_flags(NodeFlags::HAS_CONTAINER_STATE);
            }
            return None;
        };
        if pos < grp.slice_watermark {
            grp.mutated_before_watermark = true;
        }
        match grp.entries.remove(pos) {
            ListEntry::Atom(ae) => Some(ae),
            ListEntry::StyleSwitch(_) => unreachable!(),
        }
    }

    // ── 3. Two-Tier Style Switches, `GroupSplit`, Middle-Segment & Persistent Scope Stack ──

    /// Applies a math-list `style_node` or group-local style declaration (`§3.1, §3.4 #3`),
    /// recording `NodeFlags::HAS_STYLE_WRITE` on the active green frame (`Claude #4872751275`).
    pub(crate) fn push_style_switch(&mut self, switch: StyleMutation, span: RelSpan) {
        self.mark_node_flags(NodeFlags::HAS_STYLE_WRITE);
        let hooks = self.registry.hooks;
        let Some(grp) = self.groups.last_mut() else {
            return;
        };
        // Any intervening `ScopeSwitch` closes an open prime-coalescing run.
        if let Some(pos) = grp
            .entries
            .iter()
            .rposition(|e| matches!(e, ListEntry::Atom(_)))
            && let ListEntry::Atom(ae) = &mut grp.entries[pos]
            && let Some(p_sup) = ae.prime_sup_open.take()
        {
            if pos < grp.slice_watermark {
                grp.mutated_before_watermark = true;
            }
            ae.item = (hooks.attach_open_prime)(ae.item.clone(), p_sup);
        }

        match switch {
            StyleMutation::MathStyle { level, cramped } => {
                grp.mlist_level = level;
                if let Some(c) = cramped {
                    grp.mlist_cramped = c;
                }
                grp.non_script_pending = false;
            }
            StyleMutation::NonScript => {
                grp.non_script_pending = true;
            }
            StyleMutation::Font(fc) => {
                grp.group_style.font = fc;
                grp.non_script_pending = false;
            }
            StyleMutation::BoldMode(b) => {
                grp.group_style.bold_mode = b;
                grp.non_script_pending = false;
            }
            StyleMutation::SizeScale(sc) => {
                grp.group_style.size_scale = sc;
                grp.non_script_pending = false;
            }
            StyleMutation::Ink(paint) => {
                grp.group_style.ink = paint;
                grp.non_script_pending = false;
            }
        }

        if let Some(item) = (hooks.build_style_item)(switch, span) {
            self.ir_rebuilt = self.ir_rebuilt.saturating_add(1);
            grp.entries.push(ListEntry::StyleSwitch(item));
        }
    }

    /// Partitions the active `GroupFrame` list at an infix split point (`§3.4 #3`).
    pub(crate) fn record_group_split(&mut self, spec: GroupSplitRecord, cs_display: &str) -> bool {
        self.mark_node_flags(NodeFlags::HAS_GROUP_SPLIT);
        let already_split = self
            .groups
            .last()
            .is_some_and(|g| g.pending_split.is_some());
        if already_split {
            let cb = self.registry.hooks.on_ambiguous_group_split;
            cb(self, cs_display, spec.span);
            return false;
        }
        let registry = self.registry;
        if let Some(grp) = self.groups.last_mut() {
            grp.mutated_before_watermark = true;
            let mut num_items = grp.drain_current_segment(registry);
            grp.mlist_level = grp.entry_style.math_level;
            grp.mlist_cramped = grp.entry_style.cramped;
            grp.non_script_pending = false;
            if num_items.is_empty() {
                let scale_seed = (grp.group_style.size_scale != grp.entry_style.size_scale)
                    .then_some(grp.group_style.size_scale);
                let ink_seed =
                    (grp.group_style.ink != grp.entry_style.ink).then_some(grp.group_style.ink);
                if let Some(seed_item) =
                    (registry.hooks.build_style_seed)(scale_seed, ink_seed, spec.span)
                {
                    num_items.push(seed_item);
                }
            }
            grp.pending_split = Some((num_items, spec));
        }
        true
    }

    /// Executes the Two-Tier middle-delimiter segment transition (`§3.4 #3`).
    pub(crate) fn finish_middle_segment(&mut self) -> (Vec<SemanticItem>, ScopeStyle) {
        let pre_cut_style = self.active_style();
        let last_end = self.cursor.last_rel_end();
        let registry = self.registry;
        let seg_items = if let Some(grp) = self.groups.last_mut() {
            let items = grp.finalize_items(registry);
            grp.group_style = grp.entry_style;
            grp.non_script_pending = false;
            let scale_reset = (pre_cut_style.size_scale != grp.entry_style.size_scale)
                .then_some(grp.entry_style.size_scale);
            let ink_reset =
                (pre_cut_style.ink != grp.entry_style.ink).then_some(grp.entry_style.ink);
            let style_persist =
                (grp.mlist_level != grp.entry_style.math_level).then_some(grp.mlist_level);
            let cramped_persist =
                (grp.mlist_cramped != grp.entry_style.cramped).then_some(grp.mlist_cramped);
            if let Some(trans_item) = (registry.hooks.build_middle_style_transition)(
                style_persist,
                cramped_persist,
                scale_reset,
                ink_reset,
                last_end,
            ) {
                grp.entries.push(ListEntry::StyleSwitch(trans_item));
            }
            items
        } else {
            Vec::new()
        };
        self.env.pop_group();
        self.pop_env_delta_scope();
        self.env.push_group();
        self.push_env_delta_scope();
        if let Sink::Full(fb) = &mut self.sink {
            fb.pop_lexical_scope();
            fb.push_lexical_scope();
        }
        (seg_items, pre_cut_style)
    }

    /// Pushes a persistent cross-formula scope frame onto `BindingEnv` (`Claude #4872751335`).
    pub(crate) fn push_begingroup(&mut self) {
        self.mark_node_flags(NodeFlags::HAS_ENV_WRITE.union(NodeFlags::HAS_PERSISTENT_SCOPE));
        self.env.push_begingroup();
        if let Sink::Full(fb) = &mut self.sink {
            fb.push_lexical_scope();
        }
    }

    /// Pops a persistent cross-formula scope frame from `BindingEnv`, returning `false` on underflow.
    pub(crate) fn pop_endgroup(&mut self) -> bool {
        self.mark_node_flags(NodeFlags::HAS_ENV_WRITE.union(NodeFlags::HAS_PERSISTENT_SCOPE));
        let ok = self.env.pop_endgroup();
        if ok && let Sink::Full(fb) = &mut self.sink {
            fb.pop_lexical_scope();
        }
        ok
    }

    /// Resets all open persistent scope frames back to the current sandbox boundary.
    pub(crate) fn begingroup_reset(&mut self) {
        self.mark_node_flags(NodeFlags::HAS_ENV_WRITE.union(NodeFlags::HAS_PERSISTENT_SCOPE));
        self.env.begingroup_reset();
    }

    /// Establishes a persistent scope sandbox floor at the current stack depth.
    pub(crate) fn begingroup_sandbox(&mut self) {
        self.mark_node_flags(NodeFlags::HAS_ENV_WRITE.union(NodeFlags::HAS_PERSISTENT_SCOPE));
        self.env.begingroup_sandbox();
    }

    // ── 4. Container Extension State (`GroupExtState`, `RowExtState`) ──

    /// Accesses per-group extension state keyed by `T: GroupExtState`, automatically marking
    /// `NodeFlags::HAS_ROOT_STATE` if at root (`groups[0]`) or `NodeFlags::HAS_CONTAINER_STATE` otherwise.
    pub(crate) fn group_state_mut<T: GroupExtState>(&mut self) -> &mut T {
        let is_root = self.groups.len() <= 1;
        self.mark_node_flags(if is_root {
            NodeFlags::HAS_ROOT_STATE
        } else {
            NodeFlags::HAS_CONTAINER_STATE
        });
        let grp = self
            .groups
            .last_mut()
            .expect("Host always maintains at least root GroupFrame");
        grp.used_container_state = true;
        let tid = TypeId::of::<T>();
        if let Some(pos) = grp.ext_states.iter().position(|(id, _)| *id == tid) {
            return grp.ext_states[pos]
                .1
                .downcast_mut::<T>()
                .expect("GroupExtState TypeId matches T");
        }
        grp.ext_states.push((tid, Box::new(T::default())));
        grp.ext_states
            .last_mut()
            .unwrap()
            .1
            .downcast_mut::<T>()
            .expect("GroupExtState TypeId matches T")
    }

    /// Read-only borrow of `T: GroupExtState` on the active group without allocating if absent.
    pub(crate) fn group_state<T: GroupExtState>(&self) -> Option<&T> {
        let grp = self.groups.last()?;
        let tid = TypeId::of::<T>();
        grp.ext_states
            .iter()
            .find(|(id, _)| *id == tid)
            .and_then(|(_, b)| b.downcast_ref::<T>())
    }

    /// Accesses formula-root extension state on `groups[0]`, marking `NodeFlags::HAS_ROOT_STATE`
    /// (which is never cleared when an inner isolating container closes, `Claude #4912511893`).
    pub(crate) fn root_state_mut<T: GroupExtState>(&mut self) -> &mut T {
        self.mark_node_flags(NodeFlags::HAS_ROOT_STATE);
        let grp = self
            .groups
            .first_mut()
            .expect("Host always maintains root GroupFrame at index 0");
        grp.used_container_state = true;
        let tid = TypeId::of::<T>();
        if let Some(pos) = grp.ext_states.iter().position(|(id, _)| *id == tid) {
            return grp.ext_states[pos]
                .1
                .downcast_mut::<T>()
                .expect("GroupExtState TypeId matches T");
        }
        grp.ext_states.push((tid, Box::new(T::default())));
        grp.ext_states
            .last_mut()
            .unwrap()
            .1
            .downcast_mut::<T>()
            .expect("GroupExtState TypeId matches T")
    }

    /// Read-only borrow of formula-root extension state on `groups[0]` without allocating if absent.
    pub(crate) fn root_state<T: GroupExtState>(&self) -> Option<&T> {
        let grp = self.groups.first()?;
        let tid = TypeId::of::<T>();
        grp.ext_states
            .iter()
            .find(|(id, _)| *id == tid)
            .and_then(|(_, b)| b.downcast_ref::<T>())
    }

    /// Finds the innermost enclosing `GroupFrame` that already holds `T: GroupExtState`.
    pub(crate) fn enclosing_group_state_mut<T: GroupExtState>(&mut self) -> Option<&mut T> {
        let tid = TypeId::of::<T>();
        let found = self
            .groups
            .iter()
            .enumerate()
            .rev()
            .find_map(|(g_idx, grp)| {
                grp.ext_states
                    .iter()
                    .position(|(id, _)| *id == tid)
                    .map(|pos| (g_idx, pos))
            });
        let Some((g_idx, pos)) = found else {
            self.mark_node_flags(NodeFlags::HAS_CONTAINER_STATE);
            return None;
        };
        self.mark_node_flags(if g_idx == 0 {
            NodeFlags::HAS_ROOT_STATE
        } else {
            NodeFlags::HAS_CONTAINER_STATE
        });
        let grp = &mut self.groups[g_idx];
        grp.used_container_state = true;
        grp.ext_states[pos].1.downcast_mut::<T>()
    }

    /// Read-only borrow of the innermost enclosing `GroupFrame` holding `T: GroupExtState`.
    pub(crate) fn enclosing_group_state<T: GroupExtState>(&self) -> Option<&T> {
        let tid = TypeId::of::<T>();
        for grp in self.groups.iter().rev() {
            if let Some((_, b)) = grp.ext_states.iter().find(|(id, _)| *id == tid) {
                return b.downcast_ref::<T>();
            }
        }
        None
    }

    /// Accesses per-row extension state on the innermost enclosing grid `RowFrame`, if inside a grid.
    pub(crate) fn row_state_mut<T: RowExtState>(&mut self) -> Option<&mut T> {
        self.mark_node_flags(NodeFlags::HAS_CONTAINER_STATE);
        let grp = self
            .groups
            .iter_mut()
            .rev()
            .find(|g| g.row_states.is_some())?;
        grp.used_container_state = true;
        let states = grp.row_states.as_mut()?;
        let tid = TypeId::of::<T>();
        if let Some(pos) = states.iter().position(|(id, _)| *id == tid) {
            return states[pos].1.downcast_mut::<T>();
        }
        states.push((tid, Box::new(T::default())));
        states.last_mut().unwrap().1.downcast_mut::<T>()
    }

    ///Read-only borrow of per-row extension state on the innermost enclosing grid `RowFrame`.
    pub(crate) fn row_state<T: RowExtState>(&self) -> Option<&T> {
        let grp = self.groups.iter().rev().find(|g| g.row_states.is_some())?;
        let states = grp.row_states.as_ref()?;
        let tid = TypeId::of::<T>();
        states
            .iter()
            .find(|(id, _)| *id == tid)
            .and_then(|(_, b)| b.downcast_ref::<T>())
    }

    /// Clears all per-row extension states on the active grid `RowFrame` when advancing to the next row.
    pub(crate) fn reset_active_row_states(&mut self) {
        if let Some(grp) = self
            .groups
            .iter_mut()
            .rev()
            .find(|g| g.row_states.is_some())
            && let Some(states) = grp.row_states.as_mut()
        {
            states.clear();
        }
    }

    // ── 5. 4-Tier Symbol Resolution, Definitions, `SpliceFrame` & Diagnostics ──

    pub(crate) fn intern_symbol(&mut self, name: &str) -> SymbolId {
        self.env.intern_symbol(name)
    }

    #[inline]
    pub(crate) fn resolve_symbol_arc(&self, sym: SymbolId) -> Arc<str> {
        self.env.resolve_symbol_arc(sym)
    }

    #[inline]
    pub(crate) fn is_pkg_active(&mut self, pkg: PkgId) -> bool {
        let active = self.env.active_pkgs();
        let has = active.contains(pkg);
        self.active_read_set.record_pkg_requirement(
            self.env.non_binding_config_hash128(),
            if has { pkg.bit() } else { PkgMask::EMPTY },
            if has { PkgMask::EMPTY } else { pkg.bit() },
        );
        has
    }

    #[inline]
    pub(crate) fn config_options(&mut self) -> &Arc<crate::options::OptionList> {
        self.active_read_set.record_pkg_requirement(
            self.env.non_binding_config_hash128(),
            PkgMask::EMPTY,
            PkgMask::EMPTY,
        );
        self.env.config_options()
    }

    #[inline]
    pub(crate) fn config_options_unrecorded(&self) -> &Arc<crate::options::OptionList> {
        self.env.config_options()
    }

    #[inline]
    pub(crate) fn active_tag_form(&mut self) -> Option<SymbolId> {
        self.active_read_set.record_pkg_requirement(
            self.env.non_binding_config_hash128(),
            PkgMask::EMPTY,
            PkgMask::EMPTY,
        );
        self.env.active_tag_form()
    }

    pub(crate) fn set_active_tag_form(&mut self, sym: Option<SymbolId>) {
        self.mark_node_flags(NodeFlags::HAS_ENV_WRITE);
        self.env
            .set_active_tag_form_recorded(sym, &mut self.active_env_delta);
    }

    pub(crate) fn activate_package(&mut self, pkg: PkgId) {
        self.mark_node_flags(NodeFlags::HAS_ENV_WRITE);
        let mut visited = PkgMask::EMPTY;
        self.activate_package_rec(pkg, &mut visited);
    }

    fn activate_package_rec(&mut self, pkg: PkgId, visited: &mut PkgMask) {
        if visited.contains(pkg) {
            return;
        }
        visited.insert(pkg);
        if let Some(spec) = self.registry.package_by_id(pkg) {
            for &dep in spec.dependencies {
                self.activate_package_rec(dep, visited);
            }
        }
        self.env
            .activate_package_dynamic(pkg, &mut self.active_env_delta);
    }

    /// Resolves a built-in environment name against active packages (with Tier-4 `autoload` fallback).
    pub(crate) fn resolve_builtin_environment(
        &mut self,
        env_name: &str,
    ) -> Option<(&'static ElementSpec, u16)> {
        self.active_read_set.record_pkg_requirement(
            self.env.non_binding_config_hash128(),
            self.env.active_pkgs(),
            PkgMask::EMPTY,
        );
        if let Some(found) = self.registry.resolve_environment(
            env_name,
            self.env.pkg_ranks(),
            self.env.active_pkgs(),
        ) {
            return Some(found);
        }
        if let Some(auto_pkg) = self.registry.find_autoload_environment(
            env_name,
            self.env.autoload_pkgs(),
            self.env.active_pkgs(),
        ) {
            self.active_read_set.record_autoload_used(auto_pkg);
            self.activate_package(auto_pkg);
            return self.registry.resolve_environment(
                env_name,
                self.env.pkg_ranks(),
                self.env.active_pkgs(),
            );
        }
        None
    }

    /// Resolves a built-in control sequence against active packages in $O(1)$ using `pkg_ranks()`.
    #[inline]
    pub(crate) fn resolve_builtin_control_seq(
        &mut self,
        cs_name: &str,
    ) -> Option<&'static ElementSpec> {
        self.active_read_set.record_pkg_requirement(
            self.env.non_binding_config_hash128(),
            self.env.active_pkgs(),
            PkgMask::EMPTY,
        );
        self.registry
            .resolve_control_seq(
                cs_name,
                self.cursor.lex_mode(),
                self.env.pkg_ranks(),
                self.env.active_pkgs(),
            )
            .map(|(s, _)| s)
    }

    pub(crate) fn resolve_symbol(
        &mut self,
        ns: NamespaceId,
        sym: SymbolId,
        span: RelSpan,
    ) -> SymbolLookup {
        let val = self
            .env
            .probe(ns, sym, &mut self.active_read_set, &self.active_env_delta)
            .cloned();
        let def_id = val.as_ref().and_then(BindingValue::def_id);
        if let Sink::Full(fb) = &mut self.sink {
            fb.record_symbol_ref(ns, sym, span.to_abs(self.cursor.scope_base()), def_id);
        }
        SymbolLookup { value: val, def_id }
    }

    pub(crate) fn define_symbol(&mut self, mut decl: BindingDecl) -> DefId {
        self.mark_node_flags(NodeFlags::HAS_ENV_WRITE);
        let base = self.cursor.scope_base();
        let def_id = match &mut self.sink {
            Sink::Batch(_) => DefId(0),
            Sink::Full(fb) => fb.record_symbol_def(
                decl.namespace,
                decl.symbol,
                decl.name_span.to_abs(base),
                decl.decl_span.to_abs(base),
                decl.is_global,
                Arc::clone(&decl.preview),
            ),
        };
        decl.value = decl.value.with_def_id(Some(def_id));
        self.env.set_binding(
            decl.namespace,
            decl.symbol,
            decl.value,
            decl.is_global,
            &mut self.active_env_delta,
        );
        def_id
    }

    #[inline]
    pub(crate) fn push_splice(&mut self, frame: SpliceFrame, preview: Option<&str>) -> bool {
        self.push_splice_inner(frame, preview, false)
    }

    #[inline]
    pub(crate) fn push_env_splice(&mut self, frame: SpliceFrame, preview: Option<&str>) -> bool {
        self.push_splice_inner(frame, preview, true)
    }

    #[inline]
    pub(crate) fn push_continuation_splice(&mut self, frame: SpliceFrame) {
        self.cursor.push_splice(frame);
    }

    /// Pushes an `isolated_eof: true` virtual token fence (without charging a macro expansion)
    /// and returns the previous isolated fence count for `unwind_isolated_splice`.
    pub(crate) fn enter_isolated_splice(
        &mut self,
        atoms: Arc<[VirtualAtom]>,
        call_span: RelSpan,
    ) -> usize {
        let prev_fences = self.cursor.isolated_fence_count();
        let byte_len: u32 = atoms
            .iter()
            .map(|a| a.text.as_str().len() as u32)
            .fold(0u32, u32::saturating_add);
        self.cursor.push_splice(SpliceFrame {
            atoms,
            idx: 0,
            call_span,
            def_id: None,
            byte_len,
            isolated_eof: true,
            after_eof_atom: None,
        });
        prev_fences
    }

    /// Unwinds the cursor's splice stack back down to `target_fence_count` isolated fences.
    #[inline]
    pub(crate) fn unwind_isolated_splice(&mut self, target_fence_count: usize) {
        self.cursor
            .unwind_to_isolated_fence_count(target_fence_count);
    }

    /// Establishes an $O(1)$-bounded sub-parser buffer horizon on `CoreCursor` (`Claude #4915252103`).
    #[inline]
    pub(crate) fn push_sub_buffer_horizon(&mut self, closer: SubBufferCloser<'_>) -> bool {
        let limit = self.budget.max_buffer.saturating_add(64);
        self.cursor.push_sub_buffer_horizon(closer, limit)
    }

    /// Restores the outer buffer horizon previously pushed by [`Self::push_sub_buffer_horizon`].
    #[inline]
    pub(crate) fn pop_sub_buffer_horizon(&mut self, pushed: bool) {
        self.cursor.pop_sub_buffer_horizon(pushed);
    }

    /// Checks accumulated expansion output bytes against `max_buffer`, firing
    /// `on_buffer_budget_exceeded` when exceeded (`\edef\a{\a\a}` doubling guard).
    pub(crate) fn check_buffer_budget(&mut self, accumulated_bytes: u32, span: RelSpan) -> bool {
        let total_buf = accumulated_bytes.saturating_add(self.cursor.remaining_buffer_bytes());
        if total_buf > self.budget.max_buffer {
            let cb = self.registry.hooks.on_buffer_budget_exceeded;
            cb(self, span);
            return false;
        }
        true
    }

    fn push_splice_inner(
        &mut self,
        frame: SpliceFrame,
        preview: Option<&str>,
        is_env_substitution: bool,
    ) -> bool {
        if self.budget.used_expansions >= self.budget.max_macros {
            let cb = if is_env_substitution {
                self.registry.hooks.on_env_budget_exceeded
            } else {
                self.registry.hooks.on_macro_budget_exceeded
            };
            cb(self, frame.call_span);
            return false;
        }
        self.budget.used_expansions += 1;
        let splice_total = frame
            .byte_len
            .saturating_add(self.cursor.remaining_splice_bytes());
        let total_buf = frame
            .byte_len
            .saturating_add(self.cursor.remaining_buffer_bytes());
        if total_buf > self.budget.max_buffer {
            let cb = self.registry.hooks.on_buffer_budget_exceeded;
            cb(self, frame.call_span);
            return false;
        }
        let unbounded_peak = (!self.cursor.is_buffer_bounded()).then_some(splice_total);
        if let Sink::Full(fb) = &mut self.sink {
            fb.record_splice_push(unbounded_peak);
            if let Some(prev_txt) = preview {
                fb.record_expansion(
                    frame.call_span.to_abs(self.cursor.scope_base()),
                    frame.def_id,
                    self.cursor.splice_depth().saturating_add(1),
                    Arc::from(prev_txt),
                );
            }
        }
        self.cursor.push_splice(frame);
        true
    }

    /// Probes `(ns, sym)` in `BindingEnv`, recording the dependency in `CompactReadSet`
    /// without emitting an LSP `SymbolRef` at the caller's span.
    #[inline]
    pub(crate) fn probe_symbol(&mut self, ns: NamespaceId, sym: SymbolId) -> Option<BindingValue> {
        self.env
            .probe(ns, sym, &mut self.active_read_set, &self.active_env_delta)
            .cloned()
    }

    /// Snapshots all active bindings in `ns`, recording a whole-namespace read witness in
    /// `CompactReadSet` so upstream additions or mutations in `ns` invalidate cached chunks (`Codex #4921313414`).
    pub(crate) fn snapshot_namespace_recording_reads(
        &mut self,
        ns: NamespaceId,
    ) -> Vec<(String, BindingValue)> {
        self.active_read_set.record_namespace_snapshot(ns);
        self.env
            .iter_namespace_unrecorded(ns)
            .map(|(_, name, val)| (name.to_string(), val.clone()))
            .collect()
    }

    /// Emits a strict error (`INV-2`: freezes `env_at_first_error` on `seq == 0`).
    pub(crate) fn emit_strict_error(
        &mut self,
        id: ErrorId,
        reason: impl Into<String>,
        rel_span: RelSpan,
        rel_strict_offset: u32,
    ) {
        let msg = reason.into();
        let base = self.cursor.scope_base();
        let abs_strict_off = base.saturating_add(rel_strict_offset);
        self.strict_errored = true;
        self.strict_error_count = self.strict_error_count.saturating_add(1);
        match &mut self.sink {
            Sink::Batch(bs) => {
                if bs.first_error.is_none() {
                    bs.first_error = Some((id, msg, abs_strict_off));
                }
            }
            Sink::Full(fb) => {
                let env_ref = &*self.env;
                fb.emit_strict(id, msg, rel_span.to_abs(base), abs_strict_off, || {
                    env_ref.clone()
                });
            }
        }
    }

    /// Emits a recovery notice or lint hint (`NoticeSource::Recover`), never overriding `strict_seq == 0` (`INV-2`).
    pub(crate) fn emit_recovery_notice(
        &mut self,
        id: ErrorId,
        level: NoticeLevel,
        reason: impl Into<String>,
        rel_span: RelSpan,
        fixes: &[Fix],
    ) {
        if let Sink::Full(fb) = &mut self.sink {
            let base = self.cursor.scope_base();
            let fx = (!fixes.is_empty()).then(|| Arc::from(fixes));
            fb.emit_recovery(id, level, reason.into(), rel_span.to_abs(base), None, fx);
        }
    }

    // ── 6. Heap-Safe Nested Group & Argument Parsing via `src/stack.rs` `Calls` ──

    fn check_and_enter_depth(&mut self, delta: u16, span: RelSpan) -> bool {
        let next = self.logical_depth.saturating_add(delta);
        if next > self.budget.max_nesting {
            let cb = self.registry.hooks.on_nesting_budget_exceeded;
            cb(self, span);
            return false;
        }
        self.logical_depth = next;
        self.max_observed_depth = self.max_observed_depth.max(next);
        true
    }

    /// Parses a single mandatory field (`{...}` braced group OR single non-trivia token/command)
    /// on `src/stack.rs`'s heap `Calls` arena (`O(1)` machine stack).
    pub(crate) async fn parse_math_field(
        &mut self,
        slot: &SlotSpec,
        caller_cs: &str,
        child_style: Option<ScopeStyle>,
    ) -> SemanticItem {
        self.enter_construct();
        let calls = self.calls.clone();
        let role = slot.role;
        let caller_owned = caller_cs.to_owned();
        calls
            .call_with(|out| {
                let c2 = calls.clone();
                c2.frame(|| async move {
                    let res = self
                        .parse_math_field_body(role, &caller_owned, child_style)
                        .await;
                    self.exit_construct();
                    out.set(res);
                })
            })
            .await
    }

    /// Parses a single item directly into the active `GroupFrame` (used by unbraced single-token
    /// text arguments such as `\textit a` when streaming on `CoreCursor`).
    pub(crate) async fn step_single_item(&mut self) -> bool {
        self.enter_construct();
        let ok = self.step_one_item(false).await;
        self.exit_construct();
        ok
    }

    async fn parse_math_field_body(
        &mut self,
        role: RoleTag,
        caller_cs: &str,
        child_style: Option<ScopeStyle>,
    ) -> SemanticItem {
        loop {
            self.skip_trivia();
            let Some(peek) = self.peek_atom(0) else {
                break;
            };
            let peek_kind = peek.kind;
            let peek_frozen = peek.frozen_elem;
            let peek_span = peek.span;
            let peek_first_ch = peek.text.chars().next().unwrap_or('\u{FFFD}');
            let peek_is_single_char = peek_first_ch.len_utf8() == peek.text.len();

            if matches!(
                peek_kind,
                LexAtomKind::ControlWord | LexAtomKind::ControlChar
            ) && peek_frozen.is_none()
            {
                let raw_cs = peek.text.strip_prefix('\\').unwrap_or(peek.text).to_owned();
                let sym = self.env.intern_symbol(&raw_cs);
                if let Some(BindingValue::ControlSeq(user_def)) = self
                    .env
                    .probe(
                        NamespaceId::CONTROL_SEQ,
                        sym,
                        &mut self.active_read_set,
                        &self.active_env_delta,
                    )
                    .cloned()
                    && !user_def.is_undefined_tombstone
                    && user_def.frozen_element.is_none()
                {
                    if let Sink::Full(fb) = &mut self.sink {
                        fb.record_symbol_ref(
                            NamespaceId::CONTROL_SEQ,
                            sym,
                            peek_span.to_abs(self.cursor.scope_base()),
                            user_def.def_id,
                        );
                    }
                    if !self.expand_user_macro_call(&raw_cs, &user_def).await {
                        return (self.registry.hooks.empty_placeholder)(peek_span.rel_start);
                    }
                    continue;
                }
            } else if peek_is_single_char
                && !matches!(
                    peek_kind,
                    LexAtomKind::ControlWord
                        | LexAtomKind::ControlChar
                        | LexAtomKind::Comment
                        | LexAtomKind::Whitespace
                )
                && self.cursor.lex_mode().recognizes_math_specials()
                && self.env.has_any_bindings_in(NamespaceId::ACTIVE_CHAR)
            {
                let mut ch_buf = [0u8; 4];
                let ch_txt = peek_first_ch.encode_utf8(&mut ch_buf);
                let sym = self.env.intern_symbol(ch_txt);
                if let Some(BindingValue::ActiveChar(active_def)) = self
                    .env
                    .probe(
                        NamespaceId::ACTIVE_CHAR,
                        sym,
                        &mut self.active_read_set,
                        &self.active_env_delta,
                    )
                    .cloned()
                {
                    if !self.expand_user_macro_call(ch_txt, &active_def).await {
                        return (self.registry.hooks.empty_placeholder)(peek_span.rel_start);
                    }
                    continue;
                }
            }
            break;
        }

        let fallback_off = self.cursor.last_rel_end();
        let Some(peek) = self.peek_atom(0) else {
            self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
            let cb = self.registry.hooks.on_missing_brace_field;
            cb(self, caller_cs, RelSpan::new(fallback_off, 0));
            return (self.registry.hooks.empty_placeholder)(fallback_off);
        };

        let peek_kind = peek.kind;
        let peek_span = peek.span;

        if peek_kind == LexAtomKind::CloseBrace {
            let cb = self.registry.hooks.on_extra_close_for_arg;
            cb(self, caller_cs, peek_span);
            return (self.registry.hooks.empty_placeholder)(peek_span.rel_start);
        }

        // Braced `{ ... }` field (`parse_scoped_group` charges the single TeX group level so
        // `MAX_NESTING = 800` counts 1 level per TeX group uniformly — `Claude #4876707506`):
        if peek_kind == LexAtomKind::OpenBrace {
            if self.logical_depth.saturating_add(1) > self.budget.max_nesting {
                let cb = self.registry.hooks.on_nesting_budget_exceeded;
                cb(self, peek_span);
                let _ = self.eat_atom(role, SemTokClass::Delimiter);
                return (self.registry.hooks.empty_placeholder)(peek_span.rel_start);
            }
            let marker = self.open_isolating_node(ElementId::ROOT, role, LexMode::Math);
            let opened_in_splice = self.cursor.in_splice();
            let open_span = self.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
            let entry_st = child_style.unwrap_or_else(|| self.active_style());
            let brace_diag = if caller_cs == "{" {
                BRACE_DELIMITER_DIAG
            } else {
                ARG_BRACE_DELIMITER_DIAG
            };
            let (mut items, outcome) = self
                .parse_scoped_group(
                    entry_st,
                    LexMode::Math,
                    StopCond::ClosingTag {
                        tag: GroupOpenTag::Brace,
                        diag: brace_diag,
                    },
                    true,
                    false,
                )
                .await;
            let end_rel = match outcome {
                StopOutcome::Closed(close_sp) => close_sp.end(),
                _ => {
                    self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
                    items
                        .last()
                        .map_or(open_span.end(), |l| l.rel_src_start + l.src_len)
                }
            };
            let total_span = RelSpan::new(
                open_span.rel_start,
                end_rel.saturating_sub(open_span.rel_start),
            );
            for it in &mut items {
                it.rel_src_start = it.rel_src_start.saturating_sub(total_span.rel_start);
            }
            if items.is_empty() && !opened_in_splice {
                items.push((self.registry.hooks.empty_placeholder)(total_span.len / 2));
            }
            let row_node = (self.registry.hooks.wrap_brace_group_row)(total_span.len, items);
            self.close_container_node(marker, Some(&row_node));
            return SemanticItem {
                rel_src_start: total_span.rel_start,
                src_len: total_span.len,
                node: row_node,
            };
        }

        // Unbraced single-token field: isolate math-list entries in an ephemeral `GroupFrame`
        // (without pushing a `BindingEnv` group) so an unbraced `GroupSplit` token cannot drain
        // the enclosing parent group (`Claude #4872751299`).
        if !self.check_and_enter_depth(1, peek_span) {
            let _ = self.eat_atom(role, SemTokClass::Plain);
            return (self.registry.hooks.empty_placeholder)(peek_span.rel_start);
        }
        let field_style = child_style.unwrap_or_else(|| self.active_style());
        self.groups.push(GroupFrame::new(field_style, false));
        let ok = self.step_one_item(false).await;
        let mut field_grp = self.groups.pop().expect("ephemeral field GroupFrame");
        self.logical_depth = self.logical_depth.saturating_sub(1);

        let mut field_items = field_grp.finalize_items(self.registry);
        if let Some(first) = field_items.drain(..).next() {
            return first;
        }
        if !ok && !self.strict_errored {
            let cb = self.registry.hooks.on_missing_brace_field;
            cb(self, caller_cs, peek_span);
        }
        (self.registry.hooks.empty_placeholder)(peek_span.rel_start)
    }

    fn consume_raw_unclosed_bracket_atoms(&mut self, count: usize, start_end: u32) -> u32 {
        let mut end_rel = start_end;
        for _ in 0..count {
            let Some(p) = self.peek_raw_atom(0) else {
                break;
            };
            let sp = match p.kind {
                LexAtomKind::Comment => self.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment),
                LexAtomKind::Whitespace => self.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Plain),
                _ => self.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Parameter),
            };
            end_rel = end_rel.max(sp.end());
        }
        end_rel
    }

    /// Parses an optional `[...]` bracket argument if the next non-trivia token is `[`,
    /// delimiting the matching `]` at `{...}` brace depth `0` BEFORE evaluating any interior
    /// commands (`Claude #4912511934`, matching TeX/MathJax `GetBrackets`).
    pub(crate) async fn parse_opt_bracket_checked(
        &mut self,
        slot: &SlotSpec,
        caller_display: &str,
    ) -> Result<Option<BracketSlice>, ()> {
        self.skip_trivia();
        let Some(peek) = self.peek_atom(0) else {
            return Ok(None);
        };
        if peek.kind != LexAtomKind::OpenBracket {
            return Ok(None);
        }
        self.enter_construct();
        let open_sp = self.eat_atom(slot.role, SemTokClass::Delimiter);
        if !self.check_and_enter_depth(1, open_sp) {
            self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
            self.exit_construct();
            return Err(());
        }

        match self.cursor.scan_matching_bracket() {
            BracketScanOutcome::StrayCloseBrace { raw_before } => {
                let _ = self.consume_raw_unclosed_bracket_atoms(raw_before, open_sp.end());
                let close_sp = self.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                self.logical_depth = self.logical_depth.saturating_sub(1);
                self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
                if !self.strict_errored {
                    let cb = self.registry.hooks.on_extra_close_in_opt_arg;
                    cb(self, close_sp);
                }
                self.exit_construct();
                return Err(());
            }
            BracketScanOutcome::UnclosedAtIsolatedFence { raw_before }
            | BracketScanOutcome::UnclosedAtEof { raw_before } => {
                let end_rel = self.consume_raw_unclosed_bracket_atoms(raw_before, open_sp.end());
                self.logical_depth = self.logical_depth.saturating_sub(1);
                self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
                if !self.strict_errored {
                    let bare_cs = caller_display.strip_prefix('\\').unwrap_or(caller_display);
                    let full_span =
                        RelSpan::new(open_sp.rel_start, end_rel.saturating_sub(open_sp.rel_start));
                    let strict_off = self.cursor.last_rel_end();
                    let cb = self.registry.hooks.on_unclosed_opt_macro_arg;
                    cb(self, bare_cs, full_span, strict_off);
                }
                self.exit_construct();
                return Err(());
            }
            BracketScanOutcome::Closed { .. } => {}
        }

        let entry_st = self.active_style();
        let (items, end_rel, inner_end, closed) =
            self.parse_bracket_interior(entry_st, open_sp.end()).await;
        self.logical_depth = self.logical_depth.saturating_sub(1);
        let bs = BracketSlice {
            full_span: RelSpan::new(open_sp.rel_start, end_rel.saturating_sub(open_sp.rel_start)),
            inner_span: RelSpan::new(open_sp.end(), inner_end.saturating_sub(open_sp.end())),
            items,
            closed,
        };
        if bs.closed {
            self.exit_construct();
            return Ok(Some(bs));
        }
        if self.strict_errored {
            self.exit_construct();
            return Err(());
        }
        if self
            .peek_atom(0)
            .is_some_and(|p| p.kind == LexAtomKind::CloseBrace)
        {
            let close_sp = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
            let cb = self.registry.hooks.on_extra_close_in_opt_arg;
            cb(self, close_sp);
        } else {
            let bare_cs = caller_display.strip_prefix('\\').unwrap_or(caller_display);
            let strict_off = self.cursor.last_rel_end();
            let cb = self.registry.hooks.on_unclosed_opt_macro_arg;
            cb(self, bare_cs, bs.full_span, strict_off);
        }
        self.exit_construct();
        Err(())
    }

    /// Parses an optional `[...]` bracket argument if the next non-trivia token is `[`.
    pub(crate) async fn parse_opt_bracket(&mut self, slot: &SlotSpec) -> Option<BracketSlice> {
        self.skip_trivia();
        let peek = self.peek_atom(0)?;
        if peek.kind != LexAtomKind::OpenBracket {
            return None;
        }
        self.enter_construct();
        let open_sp = self.eat_atom(slot.role, SemTokClass::Delimiter);
        if !self.check_and_enter_depth(1, open_sp) {
            self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
            self.exit_construct();
            return Some(BracketSlice {
                full_span: open_sp,
                inner_span: RelSpan::new(open_sp.end(), 0),
                items: Vec::new(),
                closed: false,
            });
        }
        let entry_st = self.active_style();
        let (items, end_rel, inner_end, closed) =
            self.parse_bracket_interior(entry_st, open_sp.end()).await;
        self.logical_depth = self.logical_depth.saturating_sub(1);
        self.exit_construct();
        Some(BracketSlice {
            full_span: RelSpan::new(open_sp.rel_start, end_rel.saturating_sub(open_sp.rel_start)),
            inner_span: RelSpan::new(open_sp.end(), inner_end.saturating_sub(open_sp.end())),
            items,
            closed,
        })
    }

    async fn parse_bracket_interior(
        &mut self,
        entry_st: ScopeStyle,
        inner_start: u32,
    ) -> (Vec<SemanticItem>, u32, u32, bool) {
        self.groups.push(GroupFrame::new(entry_st, false));
        let mut closed_sp: Option<RelSpan> = None;
        loop {
            self.budget.work_steps = self.budget.work_steps.saturating_add(1);
            if self.strict_errored && !self.sink.is_full() {
                break;
            }
            self.skip_trivia();
            let Some(peek) = self.peek_atom(0) else {
                if self.cursor.release_exhausted_isolated_splice() {
                    continue;
                }
                self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
                break;
            };
            // Each `step_one_item(true)` consumes an entire balanced `{...}` group atomically, and
            // TeX / MathJax `GetBrackets` stops at the first brace-depth-0 `]` without nesting `[`
            // (`Codex #4876272169`, `Claude #4876675870`)!
            match peek.kind {
                LexAtomKind::CloseBracket => {
                    let sp = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                    closed_sp = Some(sp);
                    break;
                }
                LexAtomKind::CloseBrace => {
                    self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
                    break;
                }
                _ => {}
            }
            let stamp_before = self.cursor.progress_stamp();
            if !self.step_one_item(true).await {
                if self.strict_errored && !self.sink.is_full() {
                    break;
                }
                if self.cursor.progress_stamp() == stamp_before {
                    break;
                }
            }
        }
        let mut grp = self.groups.pop().unwrap();
        let items = grp.finalize_items(self.registry);
        let last_end = items
            .last()
            .map_or(inner_start, |l| l.rel_src_start + l.src_len);
        match closed_sp {
            Some(sp) => (items, sp.end(), sp.rel_start, true),
            None => (items, last_end, last_end, false),
        }
    }

    /// Enters a scoped `GroupFrame` (and optional `BindingEnv` + `SymbolTable` lexical scope),
    /// returning the previous `LexMode` to pass to [`Self::exit_scoped_group`].
    pub(crate) fn enter_scoped_group(
        &mut self,
        entry_style: ScopeStyle,
        mode: LexMode,
        isolate_env_group: bool,
        is_grid_row: bool,
    ) -> LexMode {
        let prev_mode = self.cursor.lex_mode();
        self.cursor.set_lex_mode(mode);
        let at_span = RelSpan::new(self.cursor.last_rel_end(), 0);
        let within_budget = self.check_and_enter_depth(1, at_span);
        if isolate_env_group {
            self.env.push_group();
            self.push_env_delta_scope();
            if let Sink::Full(fb) = &mut self.sink {
                fb.push_lexical_scope();
            }
        }
        let mut frame = GroupFrame::new(entry_style, is_grid_row);
        if within_budget {
            frame.charged_depth = 1;
        } else {
            frame.exceeded_depth_budget = true;
        }
        self.groups.push(frame);
        prev_mode
    }

    /// Runs the active `GroupFrame` sequence loop until `stop` on `src/stack.rs` `Calls` (`O(1)` machine stack).
    pub(crate) async fn continue_group_until(&mut self, stop: StopCond) -> StopOutcome {
        let calls = self.calls.clone();
        calls
            .call_with(|out| {
                let c2 = calls.clone();
                c2.frame(|| async move {
                    out.set(self.run_sequence_loop(stop).await);
                })
            })
            .await
    }

    /// Finalizes and pops the active `GroupFrame` (plus optional `BindingEnv` + `SymbolTable` scope).
    pub(crate) fn exit_scoped_group(
        &mut self,
        prev_mode: LexMode,
        isolate_env_group: bool,
    ) -> Vec<SemanticItem> {
        let mut grp = self.groups.pop().unwrap();
        self.logical_depth = self.logical_depth.saturating_sub(grp.charged_depth);
        let items = grp.finalize_items(self.registry);
        if isolate_env_group {
            self.env.pop_group();
            self.pop_env_delta_scope();
            if let Sink::Full(fb) = &mut self.sink {
                fb.pop_lexical_scope();
            }
        }
        self.cursor.set_lex_mode(prev_mode);
        items
    }

    /// Parses a single-segment group or container body until `stop` on `src/stack.rs` `Calls`.
    pub(crate) async fn parse_group_until(
        &mut self,
        stop: StopCond,
        mode: LexMode,
        isolate_env_group: bool,
    ) -> (Vec<SemanticItem>, StopOutcome) {
        let entry_st = self.active_style();
        self.parse_scoped_group(entry_st, mode, stop, isolate_env_group, false)
            .await
    }

    pub(in crate::parse::core) async fn parse_scoped_group(
        &mut self,
        entry_style: ScopeStyle,
        mode: LexMode,
        stop: StopCond,
        isolate_env_group: bool,
        is_grid_row: bool,
    ) -> (Vec<SemanticItem>, StopOutcome) {
        let prev_mode = self.enter_scoped_group(entry_style, mode, isolate_env_group, is_grid_row);
        let outcome = self.continue_group_until(stop).await;
        let items = self.exit_scoped_group(prev_mode, isolate_env_group);
        (items, outcome)
    }

    pub(in crate::parse::core) async fn run_sequence_loop(
        &mut self,
        stop: StopCond,
    ) -> StopOutcome {
        let is_delimited = !matches!(stop, StopCond::Eof);
        if is_delimited {
            self.enter_construct();
        }
        let out = self.run_sequence_loop_inner(stop).await;
        if is_delimited {
            self.exit_construct();
        }
        out
    }

    async fn run_sequence_loop_inner(&mut self, stop: StopCond) -> StopOutcome {
        if self.groups.last().is_some_and(|g| g.exceeded_depth_budget) {
            self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
            return StopOutcome::Eof;
        }
        let entry_isolated_count = self.cursor.isolated_fence_count();
        let (expected_close, barrier_mask, consume_stray_brace) = match stop {
            StopCond::Eof => (None, BarrierMask::NONE, true),
            StopCond::ClosingTag { tag, diag } => (Some((tag, diag)), BarrierMask::NONE, true),
            StopCond::ClosingTagLeaveBrace { tag, diag } => {
                (Some((tag, diag)), BarrierMask::NONE, false)
            }
            StopCond::ClosingOrBarrier { closing, barriers } => (closing, barriers, true),
        };

        loop {
            self.budget.work_steps = self.budget.work_steps.saturating_add(1);
            if self.strict_errored && !self.sink.is_full() {
                return StopOutcome::Eof;
            }

            let at_eof = if self.cursor.lex_mode() == LexMode::Text {
                self.skip_comments();
                self.peek_raw_atom(0).is_none()
            } else {
                self.skip_trivia();
                self.peek_atom(0).is_none()
            };
            if at_eof {
                if self.cursor.release_exhausted_isolated_splice() {
                    if self.cursor.isolated_fence_count() < entry_isolated_count {
                        return StopOutcome::Eof;
                    }
                    continue;
                }
                if let Some((exp, diag)) = expected_close {
                    let at = self.cursor.last_rel_end();
                    self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
                    (diag.on_missing_closer)(self, exp, RelSpan::new(at, 0));
                    return StopOutcome::UnclosedRecovered {
                        expected: exp,
                        at_rel: at,
                    };
                }
                return StopOutcome::Eof;
            }

            // 1. Check stop conditions (closing delimiter or depth-0 barrier) BEFORE macro fallback
            //    when frozen or unshadowed. If `on_named_close` expanded a user `\end{...}` splice,
            //    restart from top of loop so newly spliced front barriers (`\\`, `\end`) match first!
            let stamp_before_stop = self.cursor.progress_stamp();
            if let Some(stop_out) =
                self.try_match_stop_condition(expected_close, barrier_mask, consume_stray_brace)
            {
                return stop_out;
            }
            if self.cursor.progress_stamp() != stamp_before_stop {
                continue;
            }

            // 2. Execute one item (plus any trailing `NucleusModifier`s in math mode):
            if !self.step_one_item(true).await && self.strict_errored && !self.sink.is_full() {
                return StopOutcome::Eof;
            }
        }
    }

    fn try_match_stop_condition(
        &mut self,
        expected_close: Option<(GroupOpenTag, DelimiterDiagnostics)>,
        barrier_mask: BarrierMask,
        consume_stray_brace: bool,
    ) -> Option<StopOutcome> {
        let is_text = self.cursor.lex_mode() == LexMode::Text;
        let (kind, span, frozen_elem, text_buf) = {
            let peek = if is_text {
                self.peek_raw_atom(0)?
            } else {
                self.peek_atom(0)?
            };
            if peek.kind.is_trivia() {
                return None;
            }
            (
                peek.kind,
                peek.span,
                peek.frozen_elem,
                CompactAtomText::from_str_slice(peek.text),
            )
        };
        let peek_text = text_buf.as_str();

        // Literal `}`: only intercepted here when inside a delimited group (`expected_close.is_some()`).
        // At top-level (`expected_close.is_none()`), `step_one_item` handles `CloseBrace` directly so
        // full parses, root-window splices, and memoized slices share ONE unified dispatch path!
        if kind == LexAtomKind::CloseBrace {
            if let Some((exp_tag, diag)) = expected_close {
                if exp_tag == GroupOpenTag::Brace {
                    let blocked = self
                        .groups
                        .last()
                        .and_then(|g| g.forbid_splice_close_above)
                        .is_some_and(|max_d| self.cursor.splice_depth() > max_d);
                    if blocked {
                        return None;
                    }
                    let sp = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                    return Some(StopOutcome::Closed(sp));
                }
                (diag.on_stray_close_brace)(self, exp_tag, span);
                if consume_stray_brace {
                    let _ = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                }
                return Some(StopOutcome::UnclosedRecovered {
                    expected: exp_tag,
                    at_rel: if consume_stray_brace {
                        span.end()
                    } else {
                        span.rel_start
                    },
                });
            }
            return None;
        }

        // Literal `&` cell separator at relative brace depth 0 of a grid cell:
        if kind == LexAtomKind::CellSep && barrier_mask.intersects(BarrierMask::CELL_AMP) {
            let sp = self.eat_atom(RoleTag::SEP, SemTokClass::Delimiter);
            return Some(StopOutcome::Barrier {
                mask: BarrierMask::CELL_AMP,
                span: sp,
                cs_name: Arc::from("&"),
            });
        }

        // Control-sequence closers & depth-0 barriers:
        if matches!(kind, LexAtomKind::ControlWord | LexAtomKind::ControlChar) {
            let cs_raw = peek_text.strip_prefix('\\').unwrap_or(peek_text);
            let cs_owned: Arc<str> = Arc::from(cs_raw);

            // Check user `BindingEnv` for macro shadowing OR `\let` frozen delimiter/barrier aliases (`Codex #4874206893`)!
            let mut effective_frozen = frozen_elem;
            let mut alias_ref: Option<(SymbolId, Option<DefId>)> = None;
            if effective_frozen.is_none() {
                let sym = self.env.intern_symbol(&cs_owned);
                if let Some(BindingValue::ControlSeq(user_def)) = self.env.probe(
                    NamespaceId::CONTROL_SEQ,
                    sym,
                    &mut self.active_read_set,
                    &self.active_env_delta,
                ) {
                    let fid = user_def.frozen_element?;
                    effective_frozen = Some(fid);
                    alias_ref = Some((sym, user_def.def_id));
                }
            }

            let resolved_spec = if let Some(fid) = effective_frozen {
                self.registry.element_by_id(fid)
            } else {
                self.active_read_set.record_pkg_requirement(
                    self.env.non_binding_config_hash128(),
                    self.env.active_pkgs(),
                    PkgMask::EMPTY,
                );
                self.registry
                    .resolve_control_seq(
                        &cs_owned,
                        self.cursor.lex_mode(),
                        self.env.pkg_ranks(),
                        self.env.active_pkgs(),
                    )
                    .map(|(s, _)| s)
            };

            if let Some(spec) = resolved_spec {
                match (spec.algebra.dyck, expected_close) {
                    (DyckContribution::CloseCustom(k), Some((GroupOpenTag::Custom(ek), _)))
                        if k == ek =>
                    {
                        if let (Sink::Full(fb), Some((sym, def_id))) = (&mut self.sink, alias_ref) {
                            fb.record_symbol_ref(
                                NamespaceId::CONTROL_SEQ,
                                sym,
                                span.to_abs(self.cursor.scope_base()),
                                def_id,
                            );
                        }
                        let sp = self.eat_atom_with_dyck(
                            RoleTag::CLOSE,
                            SemTokClass::BuiltinCommand,
                            DyckSummary::close(GroupOpenTag::Custom(k)),
                        );
                        return Some(StopOutcome::Closed(sp));
                    }
                    (
                        DyckContribution::CloseNamed(k),
                        Some((GroupOpenTag::Named(ek, expected_sym), diag)),
                    ) if k == ek => {
                        if let (Sink::Full(fb), Some((sym, def_id))) = (&mut self.sink, alias_ref) {
                            fb.record_symbol_ref(
                                NamespaceId::CONTROL_SEQ,
                                sym,
                                span.to_abs(self.cursor.scope_base()),
                                def_id,
                            );
                        }
                        return self.consume_and_check_close_named(
                            k,
                            expected_sym,
                            frozen_elem.is_some(),
                            diag,
                        );
                    }
                    _ => {}
                }

                let matched_bar = spec.algebra.barrier.0 & barrier_mask.0;
                if matched_bar != 0 {
                    if let (Sink::Full(fb), Some((sym, def_id))) = (&mut self.sink, alias_ref) {
                        fb.record_symbol_ref(
                            NamespaceId::CONTROL_SEQ,
                            sym,
                            span.to_abs(self.cursor.scope_base()),
                            def_id,
                        );
                    }
                    let sp = self.eat_atom(RoleTag::SEP, SemTokClass::BuiltinCommand);
                    if let Sink::Full(fb) = &mut self.sink {
                        fb.record_barrier_on_active(BarrierMask(matched_bar));
                    }
                    return Some(StopOutcome::Barrier {
                        mask: BarrierMask(matched_bar),
                        span: sp,
                        cs_name: cs_owned,
                    });
                }
            }
            return None;
        }

        // Single-character custom closers (e.g. inline-math `$` closing `$...$` on live `CoreCursor`,
        // splitting `$$` cleanly into 1-byte `$` + 1-byte `$`):
        if let Some((GroupOpenTag::Custom(ek), _)) = expected_close
            && let Some(first_ch) = peek_text.chars().next()
        {
            let shadowed_by_active = self.cursor.lex_mode().recognizes_math_specials()
                && self.env.has_any_bindings_in(NamespaceId::ACTIVE_CHAR)
                && {
                    let mut ch_buf = [0u8; 4];
                    let ch_txt = first_ch.encode_utf8(&mut ch_buf);
                    let sym = self.env.intern_symbol(ch_txt);
                    self.env
                        .probe(
                            NamespaceId::ACTIVE_CHAR,
                            sym,
                            &mut self.active_read_set,
                            &self.active_env_delta,
                        )
                        .is_some()
                };
            if !shadowed_by_active
                && let Some((spec, _)) = self.registry.resolve_char(
                    first_ch,
                    self.cursor.lex_mode(),
                    self.env.pkg_ranks(),
                    self.env.active_pkgs(),
                )
                && spec.algebra.dyck == DyckContribution::CloseCustom(ek)
            {
                let sp = self.eat_single_char_atom_with_dyck(
                    RoleTag::CLOSE,
                    SemTokClass::Delimiter,
                    DyckSummary::close(GroupOpenTag::Custom(ek)),
                );
                return Some(StopOutcome::Closed(sp));
            }
        }
        None
    }

    fn consume_and_check_close_named(
        &mut self,
        kind: u16,
        expected_sym: SymbolId,
        frozen_closer: bool,
        diag: DelimiterDiagnostics,
    ) -> Option<StopOutcome> {
        self.enter_construct();
        let on_named_close = self.registry.hooks.on_named_close;
        let action = on_named_close(self, kind, frozen_closer);
        self.exit_construct();
        match action {
            crate::parse::element::NamedCloseAction::Expanded => None,
            crate::parse::element::NamedCloseAction::Errored(sp) => {
                Some(StopOutcome::UnclosedRecovered {
                    expected: GroupOpenTag::Named(kind, expected_sym),
                    at_rel: sp.end(),
                })
            }
            crate::parse::element::NamedCloseAction::Close {
                actual_sym,
                actual_name,
                span: total_sp,
            } => {
                self.record_dyck(DyckSummary::close(GroupOpenTag::Named(kind, actual_sym)));
                if actual_sym != expected_sym
                    && let Some(on_mismatch) = diag.on_named_mismatch
                {
                    on_mismatch(self, expected_sym, &actual_name, total_sp);
                }
                Some(StopOutcome::Closed(total_sp))
            }
        }
    }

    /// Returns `true` if the next non-trivia token could execute or expand to a `NucleusModifier`,
    /// delaying $B = 32$ leaf-chunk flushes so nucleus + modifier never split across chunk seams!
    fn next_token_could_modify_nucleus(&mut self) -> bool {
        let mode = self.cursor.lex_mode();
        if !mode.recognizes_math_specials() {
            return false;
        }
        let (kind, frozen_elem, text_buf) = {
            let Some(peek) = self.peek_atom(0) else {
                return false;
            };
            (
                peek.kind,
                peek.frozen_elem,
                CompactAtomText::from_str_slice(peek.text),
            )
        };
        let peek_text = text_buf.as_str();
        match kind {
            LexAtomKind::ControlWord | LexAtomKind::ControlChar => {
                if let Some(fid) = frozen_elem {
                    return self
                        .registry
                        .element_by_id(fid)
                        .is_some_and(|s| s.role == ElementRole::NucleusModifier);
                }
                let cs = peek_text.strip_prefix('\\').unwrap_or(peek_text);
                if self.env.peek_control_seq_unrecorded(cs).is_some() {
                    return true;
                }
                self.registry
                    .resolve_control_seq(cs, mode, self.env.pkg_ranks(), self.env.active_pkgs())
                    .is_some_and(|(s, _)| s.role == ElementRole::NucleusModifier)
            }
            _ => {
                let ch = peek_text.chars().next().unwrap_or('\0');
                self.registry
                    .resolve_char(ch, mode, self.env.pkg_ranks(), self.env.active_pkgs())
                    .is_some_and(|(s, _)| s.role == ElementRole::NucleusModifier)
            }
        }
    }

    /// Steps one grammatical construct on `CoreCursor` (and, if `allow_trailing_modifiers`,
    /// loops through any immediately following `ElementRole::NucleusModifier` triggers).
    pub(in crate::parse::core) async fn step_one_item(
        &mut self,
        allow_trailing_modifiers: bool,
    ) -> bool {
        if self.cursor.lex_mode() == LexMode::Text {
            self.skip_comments();
            if self
                .peek_raw_atom(0)
                .is_some_and(|p| p.kind == LexAtomKind::Whitespace)
            {
                let mut ws_sp = self.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                loop {
                    self.skip_comments();
                    if self
                        .peek_raw_atom(0)
                        .is_some_and(|p| p.kind == LexAtomKind::Whitespace)
                    {
                        let next_sp = self.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                        ws_sp = ws_sp.cover(next_sp);
                    } else {
                        break;
                    }
                }
                let item = (self.registry.hooks.build_word_space)(true, ws_sp);
                self.push_item(item);
                return true;
            }
        } else {
            self.skip_trivia();
        }
        let Some(peek) = self.peek_atom(0) else {
            return false;
        };
        let kind = peek.kind;
        let span = peek.span;
        let frozen_elem = peek.frozen_elem;
        let alias_sym = peek.alias_sym;

        match kind {
            LexAtomKind::OpenBrace => {
                if let Some((spec, trig_idx)) = self.registry.resolve_char(
                    '{',
                    self.cursor.lex_mode(),
                    self.env.pkg_ranks(),
                    self.env.active_pkgs(),
                ) {
                    let site = TriggerSite {
                        elem_id: spec.id,
                        trigger_idx: trig_idx,
                        span,
                        frozen_builtin: false,
                        alias_sym: None,
                    };
                    self.dispatch_element(spec, site).await;
                } else {
                    let slot = SlotSpec {
                        role: RoleTag::BODY,
                        name: "group",
                        kind: SlotKind::MandMath,
                        optional: false,
                    };
                    let item = self.parse_math_field(&slot, "{", None).await;
                    self.push_item(item);
                }
            }
            LexAtomKind::CloseBrace => {
                let sp = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                let cb = self.registry.hooks.on_stray_close_brace;
                cb(self, sp);
            }
            LexAtomKind::ControlWord | LexAtomKind::ControlChar => {
                let raw_cs = peek.text.strip_prefix('\\').unwrap_or(peek.text).to_owned();
                if !self
                    .dispatch_control_sequence(&raw_cs, span, frozen_elem, alias_sym)
                    .await
                {
                    return false;
                }
            }
            _ => {
                let first_ch = peek.text.chars().next().unwrap_or('\u{FFFD}');
                let is_single_char = first_ch.len_utf8() == peek.text.len();
                if is_single_char
                    && self.cursor.lex_mode().recognizes_math_specials()
                    && self.env.has_any_bindings_in(NamespaceId::ACTIVE_CHAR)
                {
                    let mut ch_buf = [0u8; 4];
                    let ch_txt = first_ch.encode_utf8(&mut ch_buf);
                    let sym = self.env.intern_symbol(ch_txt);
                    if let Some(BindingValue::ActiveChar(active_def)) = self
                        .env
                        .probe(
                            NamespaceId::ACTIVE_CHAR,
                            sym,
                            &mut self.active_read_set,
                            &self.active_env_delta,
                        )
                        .cloned()
                    {
                        if !self.expand_user_macro_call(ch_txt, &active_def).await {
                            return false;
                        }
                        if allow_trailing_modifiers
                            && self.cursor.lex_mode().recognizes_math_specials()
                        {
                            self.consume_trailing_modifiers().await;
                        }
                        return true;
                    }
                }
                if let Some((spec, trig_idx)) = self.registry.resolve_char(
                    first_ch,
                    self.cursor.lex_mode(),
                    self.env.pkg_ranks(),
                    self.env.active_pkgs(),
                ) {
                    let site = TriggerSite {
                        elem_id: spec.id,
                        trigger_idx: trig_idx,
                        span,
                        frozen_builtin: false,
                        alias_sym: None,
                    };
                    self.dispatch_element(spec, site).await;
                } else if kind == LexAtomKind::CellSep {
                    let sp = self.eat_atom(RoleTag::SEP, SemTokClass::Operator);
                    let cb = self.registry.hooks.on_unhandled_cell_sep;
                    cb(self, sp);
                } else {
                    self.consume_default_char(first_ch);
                }
            }
        }

        if allow_trailing_modifiers && self.cursor.lex_mode().recognizes_math_specials() {
            self.consume_trailing_modifiers().await;
        }
        if allow_trailing_modifiers && self.cursor.splice_depth() == 0 {
            let can_flush = !self.next_token_could_modify_nucleus();
            if let Sink::Full(fb) = &mut self.sink
                && self.memoized_slice_frame_depth != Some(fb.open_frame_depth())
                && (can_flush || fb.active_leaf_child_count() >= MAX_CHUNK_FANOUT * 3)
            {
                fb.maybe_flush_item_boundary();
            }
        }
        true
    }

    async fn consume_trailing_modifiers(&mut self) {
        loop {
            if self.strict_errored && !self.sink.is_full() {
                break;
            }
            self.skip_trivia();
            let (kind, span, frozen_elem, alias_sym, text_buf) = {
                let Some(peek) = self.peek_atom(0) else {
                    break;
                };
                (
                    peek.kind,
                    peek.span,
                    peek.frozen_elem,
                    peek.alias_sym,
                    CompactAtomText::from_str_slice(peek.text),
                )
            };
            let peek_text = text_buf.as_str();

            let mut alias_ref: Option<(SymbolId, Option<DefId>)> = None;
            let mut effective_alias_sym = alias_sym;
            let mod_spec: Option<(&'static ElementSpec, u16, bool)> = match kind {
                LexAtomKind::ControlWord | LexAtomKind::ControlChar => {
                    let cs = peek_text.strip_prefix('\\').unwrap_or(peek_text);
                    if let Some(fid) = frozen_elem {
                        self.registry
                            .element_by_id(fid)
                            .filter(|s| s.role == ElementRole::NucleusModifier)
                            .map(|s| (s, 0, true))
                    } else if let Some(user_def) = self.env.peek_control_seq_unrecorded(cs).cloned()
                    {
                        if let Some(fid) = user_def.frozen_element
                            && let Some(spec) = self
                                .registry
                                .element_by_id(fid)
                                .filter(|s| s.role == ElementRole::NucleusModifier)
                        {
                            let sym = self.env.intern_symbol(cs);
                            let _ = self.env.probe(
                                NamespaceId::CONTROL_SEQ,
                                sym,
                                &mut self.active_read_set,
                                &self.active_env_delta,
                            );
                            alias_ref = Some((sym, user_def.def_id));
                            effective_alias_sym = Some(sym);
                            Some((spec, 0, true))
                        } else {
                            None
                        }
                    } else if let Some((spec, idx)) = self
                        .registry
                        .resolve_control_seq(
                            cs,
                            self.cursor.lex_mode(),
                            self.env.pkg_ranks(),
                            self.env.active_pkgs(),
                        )
                        .filter(|(s, _)| s.role == ElementRole::NucleusModifier)
                    {
                        let sym = self.env.intern_symbol(cs);
                        let _ = self.env.probe(
                            NamespaceId::CONTROL_SEQ,
                            sym,
                            &mut self.active_read_set,
                            &self.active_env_delta,
                        );
                        self.active_read_set.record_pkg_requirement(
                            self.env.non_binding_config_hash128(),
                            self.env.active_pkgs(),
                            PkgMask::EMPTY,
                        );
                        Some((spec, idx, false))
                    } else {
                        None
                    }
                }
                _ => {
                    let ch = peek_text.chars().next().unwrap_or('\0');
                    self.registry
                        .resolve_char(
                            ch,
                            self.cursor.lex_mode(),
                            self.env.pkg_ranks(),
                            self.env.active_pkgs(),
                        )
                        .filter(|(s, _)| s.role == ElementRole::NucleusModifier)
                        .map(|(s, idx)| (s, idx, false))
                }
            };

            let Some((spec, trig_idx, is_frozen)) = mod_spec else {
                break;
            };
            if let (Sink::Full(fb), Some((sym, def_id))) = (&mut self.sink, alias_ref) {
                fb.record_symbol_ref(
                    NamespaceId::CONTROL_SEQ,
                    sym,
                    span.to_abs(self.cursor.scope_base()),
                    def_id,
                );
            }
            let site = TriggerSite {
                elem_id: spec.id,
                trigger_idx: trig_idx,
                span,
                frozen_builtin: is_frozen,
                alias_sym: effective_alias_sym,
            };
            self.dispatch_element(spec, site).await;
        }
    }

    /// 4-Tier control-sequence resolution (`§3.3`):
    /// 1. Frozen `@builtin@` token,
    /// 2. User `BindingEnv` (definitions, aliases, undefined tombstones),
    /// 3. Active `ElementRegistry` $O(1)$ package-priority lookup,
    /// 4. Dynamic `autoload` package activation.
    async fn dispatch_control_sequence(
        &mut self,
        cs_name: &str,
        span: RelSpan,
        frozen_elem: Option<ElementId>,
        alias_sym: Option<SymbolId>,
    ) -> bool {
        let mode = self.cursor.lex_mode();

        // Tier 1: Frozen builtin primitive:
        if let Some(fid) = frozen_elem
            && let Some(spec) = self.registry.element_by_id(fid)
        {
            if !spec.active_modes.allows(mode) {
                let sp = self.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
                let cb = self.registry.hooks.on_wrong_mode_control_seq;
                cb(self, cs_name, mode, sp);
                self.push_malformed_recovery(cs_name, sp);
                return true;
            }
            let site = TriggerSite {
                elem_id: spec.id,
                trigger_idx: 0,
                span,
                frozen_builtin: true,
                alias_sym,
            };
            self.dispatch_element(spec, site).await;
            return true;
        }

        // In non-math modes (e.g. `LexMode::Text`), mode-native built-in triggers (`\'`, `\"`, `\emph`)
        // that are NOT active in `LexMode::Math` resolve directly before user macro fallback;
        // dual-mode commands (`\color`, `\ref`, `\text`) still allow user macro overrides first!
        if !mode.recognizes_math_specials() {
            self.active_read_set.record_pkg_requirement(
                self.env.non_binding_config_hash128(),
                self.env.active_pkgs(),
                PkgMask::EMPTY,
            );
            if let Some((spec, trig_idx)) = self.registry.resolve_control_seq(
                cs_name,
                mode,
                self.env.pkg_ranks(),
                self.env.active_pkgs(),
            ) && !spec.active_modes.allows(LexMode::Math)
            {
                let site = TriggerSite {
                    elem_id: spec.id,
                    trigger_idx: trig_idx,
                    span,
                    frozen_builtin: false,
                    alias_sym,
                };
                self.dispatch_element(spec, site).await;
                return true;
            }
        }

        // Tier 2: User `BindingEnv` lookup (records positive OR negative probe in `active_read_set`):
        let sym = self.env.intern_symbol(cs_name);
        if let Some(BindingValue::ControlSeq(user_def)) = self
            .env
            .probe(
                NamespaceId::CONTROL_SEQ,
                sym,
                &mut self.active_read_set,
                &self.active_env_delta,
            )
            .cloned()
        {
            if let Sink::Full(fb) = &mut self.sink {
                fb.record_symbol_ref(
                    NamespaceId::CONTROL_SEQ,
                    sym,
                    span.to_abs(self.cursor.scope_base()),
                    user_def.def_id,
                );
            }
            if user_def.is_undefined_tombstone {
                let sp = self.eat_atom(RoleTag::CMD, SemTokClass::MacroCall);
                let cb = self.registry.hooks.on_undefined_control_seq;
                cb(self, cs_name, sp);
                self.push_malformed_recovery(cs_name, sp);
                return true;
            }
            if let Some(fid) = user_def.frozen_element
                && let Some(spec) = self.registry.element_by_id(fid)
            {
                if !spec.active_modes.allows(mode) {
                    let sp = self.eat_atom(RoleTag::CMD, SemTokClass::MacroCall);
                    let cb = self.registry.hooks.on_wrong_mode_control_seq;
                    cb(self, cs_name, mode, sp);
                    self.push_malformed_recovery(cs_name, sp);
                    return true;
                }
                let site = TriggerSite {
                    elem_id: spec.id,
                    trigger_idx: 0,
                    span,
                    frozen_builtin: true,
                    alias_sym: Some(sym),
                };
                self.dispatch_element(spec, site).await;
                return true;
            }
            return self.expand_user_macro_call(cs_name, &user_def).await;
        }

        // Tier 3: Active package $O(1)$ priority lookup:
        self.active_read_set.record_pkg_requirement(
            self.env.non_binding_config_hash128(),
            self.env.active_pkgs(),
            PkgMask::EMPTY,
        );
        if let Some((spec, trig_idx)) = self.registry.resolve_control_seq(
            cs_name,
            mode,
            self.env.pkg_ranks(),
            self.env.active_pkgs(),
        ) {
            let site = TriggerSite {
                elem_id: spec.id,
                trigger_idx: trig_idx,
                span,
                frozen_builtin: false,
                alias_sym,
            };
            self.dispatch_element(spec, site).await;
            return true;
        }

        // Tier 4: Dynamic $O(1)$ `autoload` trigger:
        if let Some(auto_pkg) = self.registry.find_autoload_package(
            cs_name,
            mode,
            self.env.autoload_pkgs(),
            self.env.active_pkgs(),
        ) {
            self.active_read_set.record_autoload_used(auto_pkg);
            self.activate_package(auto_pkg);
            if let Some((spec, trig_idx)) = self.registry.resolve_control_seq(
                cs_name,
                mode,
                self.env.pkg_ranks(),
                self.env.active_pkgs(),
            ) {
                let site = TriggerSite {
                    elem_id: spec.id,
                    trigger_idx: trig_idx,
                    span,
                    frozen_builtin: false,
                    alias_sym,
                };
                self.dispatch_element(spec, site).await;
                return true;
            }
        }

        // Registered in another mode (e.g., math-only command invoked inside `LexMode::Text`):
        let eligible = self.env.active_pkgs().union(self.env.autoload_pkgs());
        if self.registry.has_control_seq_in_any_mode(cs_name, eligible) {
            let sp = self.eat_atom(RoleTag::CMD, SemTokClass::MacroCall);
            let cb = self.registry.hooks.on_wrong_mode_control_seq;
            cb(self, cs_name, mode, sp);
            self.push_malformed_recovery(cs_name, sp);
            return true;
        }

        // Undefined control sequence:
        let sp = self.eat_atom(RoleTag::CMD, SemTokClass::MacroCall);
        let cb = self.registry.hooks.on_undefined_control_seq;
        cb(self, cs_name, sp);
        self.push_malformed_recovery(cs_name, sp);
        true
    }

    /// Expands a user macro invocation (`0..=9` arguments, optional `[default]`, and delimited
    /// templates), wrapping the entire consumed call + argument tokens in `ElementId::MACRO_CALL`.
    async fn expand_user_macro_call(
        &mut self,
        cs_name: &str,
        def: &Arc<UserControlSeqDef>,
    ) -> bool {
        self.enter_construct();
        let ok = self.expand_user_macro_call_inner(cs_name, def).await;
        self.exit_construct();
        ok
    }

    async fn expand_user_macro_call_inner(
        &mut self,
        cs_name: &str,
        def: &Arc<UserControlSeqDef>,
    ) -> bool {
        let in_source = !self.cursor.in_splice();
        let marker = if in_source {
            let mut flags = NodeFlags::NONE;
            if def.shape.has_delimited_params {
                flags = flags.union(NodeFlags::DELIMITED_ARGS);
            }
            if def.shape.has_opt_arg {
                flags = flags.union(NodeFlags::PEEKED_AHEAD);
            }
            if def.shape.mutates_env {
                flags = flags.union(NodeFlags::HAS_ENV_WRITE);
            }
            if def.shape.mutates_container_state {
                flags = flags.union(NodeFlags::HAS_CONTAINER_STATE);
            }
            Some(self.open_node_with_flags(
                ElementId::MACRO_CALL,
                RoleTag::ROOT,
                self.lex_mode(),
                flags,
            ))
        } else {
            None
        };

        let cmd_sp = self.eat_atom(RoleTag::CMD, SemTokClass::MacroCall);
        let mut total_sp = cmd_sp;
        let mut args: Vec<Vec<VirtualAtom>> = Vec::with_capacity(def.arity as usize);
        let mut opt_arg0_used_default = false;

        if let Some(prefix) = &def.leading_prefix
            && !prefix.is_empty()
        {
            let Some(pfx_sp) = self.match_macro_literal_prefix(cs_name, prefix, total_sp) else {
                if let Some(m) = marker {
                    self.close_node(m, None);
                }
                return false;
            };
            total_sp = total_sp.cover(pfx_sp);
        }

        for p_idx in 0..def.arity {
            if p_idx == 0
                && let Some(default_toks) = &def.opt_default
            {
                self.skip_trivia();
                if self
                    .peek_atom(0)
                    .is_some_and(|p| p.kind == LexAtomKind::OpenBracket)
                {
                    let Some((arg_toks, sp)) = self.read_bracket_macro_arg(cs_name, total_sp)
                    else {
                        if let Some(m) = marker {
                            self.close_node(m, None);
                        }
                        return false;
                    };
                    total_sp = total_sp.cover(sp);
                    args.push(arg_toks);
                } else {
                    opt_arg0_used_default = true;
                    args.push(default_toks.to_vec());
                }
                continue;
            }

            if let Some(delims) = &def.param_delimiters
                && let Some(delim_str) = delims.get(p_idx as usize)
                && !delim_str.is_empty()
            {
                let Some((arg_toks, sp)) =
                    self.read_delimited_macro_arg(cs_name, delim_str, total_sp)
                else {
                    if let Some(m) = marker {
                        self.close_node(m, None);
                    }
                    return false;
                };
                total_sp = total_sp.cover(sp);
                args.push(arg_toks);
                continue;
            }

            let Some((arg_toks, sp)) = self.read_undelimited_macro_arg(cs_name, total_sp) else {
                if let Some(m) = marker {
                    self.close_node(m, None);
                }
                return false;
            };
            total_sp = total_sp.cover(sp);
            args.push(arg_toks);
        }

        if let Some(m) = marker {
            self.close_node(m, None);
        }

        let mut expanded: Vec<VirtualAtom> = Vec::with_capacity(def.body.len() + 8);
        let mut preview = String::new();
        for piece in def.body.iter() {
            match piece {
                MacroBodyPiece::Atom(va) => {
                    preview.push_str(va.text.as_str());
                    expanded.push(VirtualAtom {
                        origin_span: total_sp,
                        ..va.clone()
                    });
                }
                MacroBodyPiece::Param(idx) => {
                    if let Some(arg) = args.get(*idx as usize) {
                        let rebase_default = *idx == 0 && opt_arg0_used_default;
                        for a in arg {
                            preview.push_str(a.text.as_str());
                            if rebase_default {
                                expanded.push(VirtualAtom {
                                    origin_span: total_sp,
                                    ..a.clone()
                                });
                            } else {
                                expanded.push(a.clone());
                            }
                        }
                    }
                }
                MacroBodyPiece::IllegalParam => {
                    let strict_off = self.cursor.last_rel_end();
                    let cb = self.registry.hooks.on_illegal_macro_param;
                    cb(self, total_sp, strict_off);
                    return false;
                }
            }
        }
        let frame = SpliceFrame::from_virtual_atoms(expanded.into(), total_sp, def.def_id);
        self.push_splice(frame, Some(&preview))
    }

    fn match_macro_literal_prefix(
        &mut self,
        cs_name: &str,
        prefix_str: &str,
        call_sp: RelSpan,
    ) -> Option<RelSpan> {
        self.skip_trivia();
        let pfx_atoms: Vec<LexAtom> = AtomScanner::scan_str(prefix_str, self.cursor.lex_mode())
            .into_iter()
            .filter(|a| a.kind != LexAtomKind::Comment)
            .collect();
        let mut total_sp = call_sp;
        for da in pfx_atoms {
            while self
                .peek_raw_atom(0)
                .is_some_and(|p| p.kind == LexAtomKind::Comment)
            {
                let _ = self.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
            }
            let da_txt = &prefix_str[da.rel_start as usize..(da.rel_start + da.len) as usize];
            let matched = self.peek_raw_atom(0).is_some_and(|cand| {
                if da.kind == LexAtomKind::Whitespace {
                    cand.kind == LexAtomKind::Whitespace
                } else if da.kind == LexAtomKind::ControlChar && da_txt == "\\ " {
                    cand.kind == LexAtomKind::ControlChar
                        && matches!(
                            cand.text.strip_prefix('\\').unwrap_or(""),
                            "" | " " | "\n" | "\r"
                        )
                } else {
                    cand.kind == da.kind && cand.text == da_txt
                }
            });
            if !matched {
                if self.peek_raw_atom(0).is_none() {
                    self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
                }
                let strict_off = self.cursor.last_rel_end();
                let cb = self.registry.hooks.on_macro_prefix_mismatch;
                cb(self, cs_name, total_sp, strict_off);
                return None;
            }
            let sp = self.eat_raw_atom(RoleTag::SEP, SemTokClass::Delimiter);
            total_sp = total_sp.cover(sp);
        }
        Some(total_sp)
    }

    fn read_bracket_macro_arg(
        &mut self,
        cs_name: &str,
        call_sp: RelSpan,
    ) -> Option<(Vec<VirtualAtom>, RelSpan)> {
        let open_sp = self.eat_atom(RoleTag::OPT_0, SemTokClass::Delimiter);
        let mut total_sp = call_sp.cover(open_sp);
        let mut out = Vec::new();
        let mut depth = 0u32;
        while let Some(p) = self.peek_raw_atom(0) {
            let kind = p.kind;
            let sp_peek = p.span;
            let text = p.text.to_owned();
            let frozen = p.frozen_elem;
            let alias = p.alias_sym;
            if depth == 0 && kind == LexAtomKind::CloseBracket {
                let close_sp = self.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                total_sp = total_sp.cover(close_sp);
                return Some((out, total_sp));
            }
            if kind == LexAtomKind::OpenBrace {
                depth += 1;
            } else if kind == LexAtomKind::CloseBrace {
                if depth == 0 {
                    let cb = self.registry.hooks.on_extra_close_in_opt_arg;
                    cb(self, sp_peek);
                    return None;
                }
                depth -= 1;
            }
            let sp = self.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Parameter);
            total_sp = total_sp.cover(sp);
            out.push(VirtualAtom {
                kind,
                text: CompactAtomText::from_str_slice(&text),
                origin_span: sp,
                frozen_elem: frozen,
                alias_sym: alias,
            });
        }
        self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
        let strict_off = self.cursor.last_rel_end();
        let cb = self.registry.hooks.on_unclosed_opt_macro_arg;
        cb(self, cs_name, total_sp, strict_off);
        None
    }

    fn read_undelimited_macro_arg(
        &mut self,
        cs_name: &str,
        call_sp: RelSpan,
    ) -> Option<(Vec<VirtualAtom>, RelSpan)> {
        self.skip_trivia();
        let Some(peek) = self.peek_atom(0) else {
            self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
            let strict_off = self.cursor.last_rel_end();
            let cb = self.registry.hooks.on_missing_macro_arg;
            cb(self, cs_name, call_sp, strict_off);
            return None;
        };
        if peek.kind == LexAtomKind::CloseBrace {
            let sp = peek.span;
            let cb = self.registry.hooks.on_extra_close_for_arg;
            cb(self, cs_name, sp);
            return None;
        }
        if peek.kind != LexAtomKind::OpenBrace {
            let kind = peek.kind;
            let txt = peek.text.to_owned();
            let frozen = peek.frozen_elem;
            let alias = peek.alias_sym;
            let sp = self.eat_atom(RoleTag::ARG_0, SemTokClass::Parameter);
            return Some((
                vec![VirtualAtom {
                    kind,
                    text: CompactAtomText::from_str_slice(&txt),
                    origin_span: sp,
                    frozen_elem: frozen,
                    alias_sym: alias,
                }],
                sp,
            ));
        }

        let open_sp = self.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
        let mut total_sp = open_sp;
        let mut out = Vec::new();
        let mut depth = 1u32;
        while let Some(p) = self.peek_raw_atom(0) {
            let kind = p.kind;
            let txt = p.text.to_owned();
            let frozen = p.frozen_elem;
            let alias = p.alias_sym;
            if kind == LexAtomKind::OpenBrace {
                depth += 1;
            } else if kind == LexAtomKind::CloseBrace {
                depth -= 1;
                if depth == 0 {
                    let close_sp = self.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                    total_sp = total_sp.cover(close_sp);
                    return Some((out, total_sp));
                }
            }
            let sp = self.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Parameter);
            total_sp = total_sp.cover(sp);
            out.push(VirtualAtom {
                kind,
                text: CompactAtomText::from_str_slice(&txt),
                origin_span: sp,
                frozen_elem: frozen,
                alias_sym: alias,
            });
        }
        self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
        let strict_off = self.cursor.last_rel_end();
        let cb = self.registry.hooks.on_runaway_macro_arg;
        cb(self, total_sp, strict_off);
        None
    }

    fn read_delimited_macro_arg(
        &mut self,
        cs_name: &str,
        delim_str: &str,
        call_sp: RelSpan,
    ) -> Option<(Vec<VirtualAtom>, RelSpan)> {
        let delim_atoms: Vec<LexAtom> = AtomScanner::scan_str(delim_str, self.cursor.lex_mode())
            .into_iter()
            .filter(|a| a.kind != LexAtomKind::Comment)
            .collect();
        let mut out: Vec<VirtualAtom> = Vec::new();
        let mut total_sp = call_sp;
        let mut brace_depth = 0u32;
        while self.peek_raw_atom(0).is_some() {
            if brace_depth == 0 && !delim_atoms.is_empty() {
                let mut raw_k = 0usize;
                let mut d_idx = 0usize;
                let mut matched = true;
                while d_idx < delim_atoms.len() {
                    let Some(cand) = self.peek_raw_atom(raw_k) else {
                        matched = false;
                        break;
                    };
                    if cand.kind == LexAtomKind::Comment {
                        // Skip comments only once at least one delimiter atom has matched;
                        // leading comments before the delimiter belong to the argument stream.
                        if d_idx == 0 {
                            matched = false;
                            break;
                        }
                        raw_k += 1;
                        continue;
                    }
                    let da = delim_atoms[d_idx];
                    let da_txt =
                        &delim_str[da.rel_start as usize..(da.rel_start + da.len) as usize];
                    let atom_ok = if da.kind == LexAtomKind::Whitespace {
                        cand.kind == LexAtomKind::Whitespace
                    } else if da.kind == LexAtomKind::ControlChar && da_txt == "\\ " {
                        cand.kind == LexAtomKind::ControlChar
                            && matches!(
                                cand.text.strip_prefix('\\').unwrap_or(""),
                                "" | " " | "\n" | "\r"
                            )
                    } else {
                        cand.kind == da.kind && cand.text == da_txt
                    };
                    if !atom_ok {
                        matched = false;
                        break;
                    }
                    raw_k += 1;
                    d_idx += 1;
                }
                if matched {
                    for _ in 0..raw_k {
                        let is_comment = self
                            .peek_raw_atom(0)
                            .is_some_and(|p| p.kind == LexAtomKind::Comment);
                        let dsp = if is_comment {
                            self.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment)
                        } else {
                            self.eat_raw_atom(RoleTag::SEP, SemTokClass::Delimiter)
                        };
                        total_sp = total_sp.cover(dsp);
                    }
                    if out.len() >= 2
                        && out
                            .first()
                            .is_some_and(|f| f.kind == LexAtomKind::OpenBrace)
                        && out
                            .last()
                            .is_some_and(|l| l.kind == LexAtomKind::CloseBrace)
                        && is_single_outer_brace_pair(&out)
                    {
                        out.pop();
                        out.remove(0);
                    }
                    return Some((out, total_sp));
                }
            }
            let Some(p) = self.peek_raw_atom(0) else {
                break;
            };
            let kind = p.kind;
            let txt = p.text.to_owned();
            let frozen = p.frozen_elem;
            let alias = p.alias_sym;
            if kind == LexAtomKind::OpenBrace {
                brace_depth += 1;
            } else if kind == LexAtomKind::CloseBrace {
                if brace_depth == 0 {
                    break;
                }
                brace_depth -= 1;
            }
            let sp = self.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Parameter);
            total_sp = total_sp.cover(sp);
            out.push(VirtualAtom {
                kind,
                text: CompactAtomText::from_str_slice(&txt),
                origin_span: sp,
                frozen_elem: frozen,
                alias_sym: alias,
            });
        }
        self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
        let strict_off = self.cursor.last_rel_end();
        if brace_depth > 0 {
            let cb = self.registry.hooks.on_runaway_macro_arg;
            cb(self, total_sp, strict_off);
        } else {
            let cb = self.registry.hooks.on_delimited_arg_mismatch;
            cb(self, cs_name, delim_str, total_sp, strict_off);
        }
        None
    }

    /// Dispatches a single [`ElementSpec`] via its inline fast-path or single-codegen callback (`§3.1`).
    async fn dispatch_element(&mut self, spec: &'static ElementSpec, site: TriggerSite) {
        match spec.dispatch {
            ElementDispatch::FastSymbol {
                ch,
                class,
                sym_kind,
            } => {
                let m = self.open_node(spec.id, RoleTag::ROOT, self.lex_mode());
                let sp = self.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
                let item = (self.registry.hooks.build_styled_symbol)(
                    ch,
                    class,
                    sym_kind,
                    self.active_style(),
                    sp,
                );
                self.close_node(m, Some(&item.node));
                self.push_item(item);
            }
            ElementDispatch::FastLargeOp {
                large,
                small,
                limits,
            } => {
                let m = self.open_node(spec.id, RoleTag::ROOT, self.lex_mode());
                let sp = self.eat_atom(RoleTag::CMD, SemTokClass::Operator);
                let item = (self.registry.hooks.build_large_op)(large, small, limits, sp);
                self.close_node(m, Some(&item.node));
                self.push_item(item);
            }
            ElementDispatch::FastSpace { dim } => {
                let m = self.open_node(spec.id, RoleTag::ROOT, self.lex_mode());
                let sp = self.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
                let item = (self.registry.hooks.build_space)(dim, sp);
                self.close_node(m, Some(&item.node));
                self.push_item(item);
            }
            ElementDispatch::FastStyleSwitch(mutation) => {
                let m = self.open_node(spec.id, RoleTag::ROOT, self.lex_mode());
                let sp = self.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
                self.push_style_switch(mutation, sp);
                self.close_node(m, None);
            }
            ElementDispatch::Sync(cb) => {
                self.enter_construct();
                let maybe_item = cb(self, site);
                self.exit_construct();
                if let Some(item) = maybe_item {
                    self.push_item(item);
                }
            }
            ElementDispatch::Stacked(cb) => {
                self.enter_construct();
                let calls = self.calls.clone();
                let maybe_item = calls.call_with(|out| cb(self, site, out)).await;
                self.exit_construct();
                if let Some(item) = maybe_item {
                    self.push_item(item);
                }
            }
        }
    }

    fn consume_default_char(&mut self, ch: char) {
        let mode = self.cursor.lex_mode();
        let sp = self.eat_atom(
            RoleTag::ROOT,
            if ch.is_ascii_digit() {
                SemTokClass::Number
            } else {
                SemTokClass::Plain
            },
        );
        let item = (self.registry.hooks.build_default_char)(ch, mode, self.active_style(), sp);
        self.push_item(item);
    }

    fn push_malformed_recovery(&mut self, label: &str, span: RelSpan) {
        if !self.sink.is_full() {
            return;
        }
        let item = (self.registry.hooks.malformed_recovery)(label, span);
        self.push_item(item);
    }

    /// Replays or re-parses an existing leaf [`SyntaxChunk`] during container re-evaluation (`§5.3`).
    ///
    /// Returns `None` if re-parsing a dirty/uncached leaf triggered a cross-leaf mutation
    /// (`mutated_before_watermark` or top-level `pending_split`), signaling the caller to fall back
    /// cleanly to `drive_full` (`Claude #4872751299`).
    pub(in crate::parse::core) async fn eval_or_reuse_leaf_chunk(
        &mut self,
        chunk: &Arc<SyntaxChunk>,
        chunk_abs_start: u32,
        mode: LexMode,
    ) -> Option<Vec<SemanticItem>> {
        let chunk_len = chunk.summary.byte_len;
        let entry_style = self.active_style();
        let tail_bytes_after_chunk = self
            .rope
            .byte_len()
            .saturating_sub(chunk_abs_start.saturating_add(chunk_len));

        // 1. Probe `ParseCache` (automatically rejects `HAS_CONTAINER_STATE | HAS_NOTICE` chunks):
        let hit = self.cache.as_deref_mut().and_then(|cache| {
            cache.probe(
                chunk,
                mode,
                entry_style,
                self.logical_depth,
                &self.budget,
                tail_bytes_after_chunk,
                self.env,
            )
        });

        if let Some(entry) = hit {
            self.budget.apply(&entry.cost);
            self.ir_reused = self.ir_reused.saturating_add(entry.sem_items.len() as u32);

            let mut surviving_rebinds: Vec<(NamespaceId, SymbolId, DefId)> = Vec::new();
            if let Sink::Full(fb) = &mut self.sink {
                let replay_scope_id0 = fb.next_scope_id();
                let enc_cur_scope = fb.current_scope_id();
                let enc_par_scope = fb.parent_scope_id();
                fb.append_reused_chunk(Arc::clone(&entry.green));
                for (node_arc, sem_arc) in entry.sem_nodes.iter() {
                    fb.sem_index.record(node_arc, Arc::clone(sem_arc));
                }
                if let Some(rel_sym) = &entry.rel_symbols {
                    let mut local_def_ids = Vec::with_capacity(rel_sym.defs.len());
                    for d in &rel_sym.defs {
                        let d_sym = self.env.intern_sym_key(&d.symbol);
                        let cur_scope = d.rel_scope.decode(replay_scope_id0, enc_cur_scope);
                        let parent_scope = d.rel_parent_scope.decode(
                            replay_scope_id0,
                            enc_cur_scope,
                            enc_par_scope,
                        );
                        let new_def_id = fb.record_symbol_def_with_scope(
                            d.namespace,
                            d_sym,
                            d.name_span.to_abs(chunk_abs_start),
                            d.decl_span.to_abs(chunk_abs_start),
                            cur_scope,
                            parent_scope,
                            d.is_global,
                            Arc::clone(&d.preview),
                        );
                        if d.survives_at_exit {
                            surviving_rebinds.push((d.namespace, d_sym, new_def_id));
                        }
                        local_def_ids.push(new_def_id);
                    }
                    let resolve_target = |t: &RelDefTarget, env: &BindingEnv| -> Option<DefId> {
                        match t {
                            RelDefTarget::None => None,
                            RelDefTarget::ChunkLocal(idx) => {
                                local_def_ids.get(*idx as usize).copied()
                            }
                            RelDefTarget::EnvLookup(ns, key) => env.current_def_id_by_key(*ns, key),
                            RelDefTarget::External(did) => Some(*did),
                        }
                    };
                    for r in &rel_sym.refs {
                        let r_sym = self.env.intern_sym_key(&r.symbol);
                        let ref_scope = r.rel_scope.decode(replay_scope_id0, enc_cur_scope);
                        fb.record_symbol_ref_with_scope(
                            r.namespace,
                            r_sym,
                            r.span.to_abs(chunk_abs_start),
                            ref_scope,
                            resolve_target(&r.target, self.env),
                        );
                    }
                    for ex in &rel_sym.expansions {
                        fb.record_expansion(
                            ex.call_span.to_abs(chunk_abs_start),
                            resolve_target(&ex.target, self.env),
                            ex.depth,
                            Arc::clone(&ex.one_step),
                        );
                    }
                }
            }

            if let Some(delta) = &entry.env_delta {
                self.env.replay_chunk_delta(delta);
                self.active_env_delta.merge_sequential(delta);
            }
            for (ns, sym, new_def_id) in surviving_rebinds {
                self.env.rebind_def_id(ns, sym, new_def_id);
            }

            if let Some(grp) = self.groups.last_mut() {
                grp.mlist_level = entry.exit_style.math_level;
                grp.mlist_cramped = entry.exit_style.cramped;
                grp.non_script_pending = entry.exit_style.non_script_pending;
                grp.group_style = entry.exit_style;
            }
            let rel_base = chunk_abs_start.saturating_sub(self.cursor.scope_base());
            return Some(
                entry
                    .sem_items
                    .iter()
                    .map(|it| SemanticItem {
                        rel_src_start: it.rel_src_start.saturating_add(rel_base),
                        src_len: it.src_len,
                        node: Arc::clone(&it.node),
                    })
                    .collect(),
            );
        }

        self.parse_and_memoize_slice(chunk_abs_start, chunk_len, mode)
            .await
    }

    /// Parses `[slice_abs_start .. slice_abs_start + slice_len]` in `mode`, flushing and memoizing
    /// each $B = 32$ leaf chunk individually (`Codex #4872117222`), and returning `None` (never
    /// panicking!) if any item mutates preceding entries or splits the enclosing group (`Claude #4872751299`).
    pub(in crate::parse::core) async fn parse_and_memoize_slice(
        &mut self,
        slice_abs_start: u32,
        slice_len: u32,
        mode: LexMode,
    ) -> Option<Vec<SemanticItem>> {
        let outer_saved_reads = std::mem::take(&mut self.active_read_set);
        let outer_saved_delta = std::mem::take(&mut self.active_env_delta);
        let outer_saved_max_depth = self.max_observed_depth;
        let prev_hit_construct_eof = std::mem::replace(&mut self.hit_construct_eof, false);
        let prev_memo_depth = self.memoized_slice_frame_depth;
        self.memoized_slice_frame_depth = match &self.sink {
            Sink::Full(fb) => Some(fb.open_frame_depth()),
            Sink::Batch(_) => None,
        };
        let (prev_watermark, prev_mutated) = self.groups.last().map_or((0, false), |g| {
            (g.slice_watermark, g.mutated_before_watermark)
        });

        let slice_abs_end = slice_abs_start.saturating_add(slice_len);
        let has_right_wall = slice_abs_end < self.rope.byte_len();
        let slice_entries_base = self.groups.last().map_or(0, |g| g.entries.len());

        let sub_cursor = CoreCursor::new(self.rope, slice_abs_start, slice_abs_end, mode, None);
        let parent_cursor = std::mem::replace(&mut self.cursor, sub_cursor);
        let parent_base = parent_cursor.scope_base();

        let mut acc_reads = CompactReadSet::with_entry_ns_hashes(self.env.per_ns_hashes());
        let mut acc_delta = ChunkEnvDelta::default();
        let mut leaf_rel_start: u32 = 0;
        let mut max_depth_across_slice = self.logical_depth;

        loop {
            if self.peek_atom(0).is_none() && self.peek_raw_atom(0).is_none() {
                if self.cursor.release_exhausted_isolated_splice() {
                    continue;
                }
                break;
            }

            let leaf_entry_style = self.active_style();
            let leaf_owner = self.env.owner_id;
            let leaf_witness = self.env.state_witness128();
            let leaf_config_hash128 = self.env.non_binding_config_hash128();
            self.active_read_set = CompactReadSet::with_entry_ns_hashes(self.env.per_ns_hashes());
            self.active_read_set.record_pkg_requirement(
                leaf_config_hash128,
                self.env.active_pkgs(),
                PkgMask::EMPTY,
            );
            self.active_env_delta = ChunkEnvDelta::default();
            let leaf_exp0 = self.budget.used_expansions;
            let leaf_steps0 = self.budget.work_steps;
            self.max_observed_depth = self.logical_depth;

            let (notice_idx0, def_idx0, ref_idx0, exp_idx0, leaf_scope_id0, enc_cur_scope) =
                match &self.sink {
                    Sink::Batch(_) => (0, 0, 0, 0, 1, ScopeId(0)),
                    Sink::Full(fb) => (
                        fb.notices.len(),
                        fb.symbols.defs.len(),
                        fb.symbols.refs.len(),
                        fb.symbols.expansions.len(),
                        fb.next_scope_id(),
                        fb.current_scope_id(),
                    ),
                };
            let entries_idx0 = self.groups.last().map_or(0, |g| g.entries.len());
            if let Some(grp) = self.groups.last_mut() {
                grp.slice_watermark = entries_idx0;
                grp.mutated_before_watermark = false;
            }

            loop {
                let no_more = if self.cursor.lex_mode() == LexMode::Text {
                    self.skip_comments();
                    self.peek_raw_atom(0).is_none()
                } else {
                    self.peek_atom(0).is_none()
                };
                if no_more {
                    if self.cursor.release_exhausted_isolated_splice() {
                        continue;
                    }
                    break;
                }
                self.budget.work_steps = self.budget.work_steps.saturating_add(1);
                let stamp_before = self.cursor.progress_stamp();
                let ok = self.step_one_item(true).await;
                if !ok && self.cursor.progress_stamp() == stamp_before {
                    break;
                }
                if self.cursor.splice_depth() == 0 {
                    let count = match &self.sink {
                        Sink::Full(fb) => fb.active_leaf_child_count(),
                        Sink::Batch(_) => 0,
                    };
                    if count >= MAX_CHUNK_FANOUT * 3
                        || (count >= MAX_CHUNK_FANOUT && !self.next_token_could_modify_nucleus())
                    {
                        break;
                    }
                }
            }
            if self.cursor.lex_mode() != LexMode::Text && self.peek_atom(0).is_none() {
                self.skip_trivia();
            }

            let cross_leaf_mutation = self.groups.last().is_some_and(|grp| {
                grp.mutated_before_watermark
                    || grp.pending_split.is_some()
                    || grp.entries.len() < entries_idx0
            });
            if cross_leaf_mutation {
                if let Some(grp) = self.groups.last_mut() {
                    grp.entries.truncate(slice_entries_base);
                    grp.slice_watermark = prev_watermark;
                    grp.mutated_before_watermark = prev_mutated;
                }
                self.cursor = parent_cursor;
                self.memoized_slice_frame_depth = prev_memo_depth;
                self.hit_construct_eof |= prev_hit_construct_eof;
                self.active_read_set = outer_saved_reads;
                self.active_env_delta = outer_saved_delta;
                self.max_observed_depth = outer_saved_max_depth;
                return None;
            }

            // Clone leaf items for `ParseCache` WITHOUT draining `grp.entries` so subsequent leaves
            // in the slice still observe preceding nuclei across invisible `\let`/`\def`/`\rm` items!
            let registry = self.registry;
            let leaf_slice_items: Vec<SemanticItem> = if let Some(grp) = self.groups.last() {
                grp.entries[entries_idx0..]
                    .iter()
                    .map(|e| e.clone().into_semantic_item(registry))
                    .collect()
            } else {
                Vec::new()
            };

            let leaf_exit_style = self.active_style();
            let leaf_reads = std::mem::take(&mut self.active_read_set);
            let leaf_delta = std::mem::take(&mut self.active_env_delta);
            acc_reads.merge_from_child(&leaf_reads, &acc_delta);
            acc_delta.merge_sequential(&leaf_delta);

            let leaf_rel_depth = self.max_observed_depth.saturating_sub(self.logical_depth);
            max_depth_across_slice = max_depth_across_slice.max(self.max_observed_depth);

            let leaf_zero_items: Vec<SemanticItem> = leaf_slice_items
                .iter()
                .map(|it| SemanticItem {
                    rel_src_start: it.rel_src_start.saturating_sub(leaf_rel_start),
                    src_len: it.src_len,
                    node: Arc::clone(&it.node),
                })
                .collect();

            let leaf_abs_start = slice_abs_start.saturating_add(leaf_rel_start);
            let mut flushed_len = 0u32;
            let mut hit_slice_wall_recovery = has_right_wall && self.hit_construct_eof;

            if let Sink::Full(fb) = &mut self.sink
                && let Some(green_leaf) = fb.flush_chunk_boundary(&leaf_zero_items)
            {
                flushed_len = green_leaf.summary.byte_len;
                if has_right_wall
                    && (self.hit_construct_eof
                        || green_leaf.flags().contains(NodeFlags::RECOVERED_AT_END))
                {
                    hit_slice_wall_recovery = true;
                } else {
                    let emitted_notices = fb.notices.len() > notice_idx0;
                    if !emitted_notices
                        && !green_leaf.flags().intersects(NodeFlags::UNCACHEABLE_FLAGS)
                        && green_leaf.summary.dyck.is_neutral()
                        && let Some(cache) = self.cache.as_deref_mut()
                    {
                        let cost = BudgetCost {
                            expansions: self.budget.used_expansions.saturating_sub(leaf_exp0),
                            peak_buffer_bytes: green_leaf.summary.peak_splice_buffer,
                            work_steps: self.budget.work_steps.saturating_sub(leaf_steps0),
                        };
                        let rel_symbols = build_rel_symbol_delta(
                            &fb.symbols,
                            self.env,
                            def_idx0,
                            ref_idx0,
                            exp_idx0,
                            leaf_abs_start,
                            leaf_scope_id0,
                            enc_cur_scope,
                        );
                        let sem_nodes = fb.sem_index.collect_for_chunk(&green_leaf);
                        let env_delta_opt = (!leaf_delta.is_empty()).then(|| Arc::new(leaf_delta));
                        cache.insert(
                            mode,
                            leaf_entry_style,
                            ParseCacheEntry {
                                green: green_leaf,
                                sem_items: leaf_zero_items.into(),
                                sem_nodes: sem_nodes.into(),
                                entry_config_hash128: leaf_config_hash128,
                                exit_style: leaf_exit_style,
                                max_rel_depth: leaf_rel_depth,
                                cost,
                                read_set: leaf_reads,
                                env_delta: env_delta_opt,
                                rel_notices: Arc::from(&[][..]),
                                rel_symbols: (!rel_symbols.is_empty())
                                    .then(|| Arc::new(rel_symbols)),
                                verified_owner_id: leaf_owner,
                                verified_witness128: leaf_witness,
                            },
                        );
                    }
                }
            }

            if hit_slice_wall_recovery {
                if let Some(grp) = self.groups.last_mut() {
                    grp.entries.truncate(slice_entries_base);
                    grp.slice_watermark = prev_watermark;
                    grp.mutated_before_watermark = prev_mutated;
                }
                self.cursor = parent_cursor;
                self.memoized_slice_frame_depth = prev_memo_depth;
                self.hit_construct_eof |= prev_hit_construct_eof;
                self.active_read_set = outer_saved_reads;
                self.active_env_delta = outer_saved_delta;
                self.max_observed_depth = outer_saved_max_depth;
                return None;
            }

            leaf_rel_start = leaf_rel_start.saturating_add(flushed_len);

            if flushed_len == 0 && self.peek_atom(0).is_some() {
                break;
            }
        }

        if has_right_wall && self.hit_construct_eof {
            if let Some(grp) = self.groups.last_mut() {
                grp.entries.truncate(slice_entries_base);
                grp.slice_watermark = prev_watermark;
                grp.mutated_before_watermark = prev_mutated;
            }
            self.cursor = parent_cursor;
            self.memoized_slice_frame_depth = prev_memo_depth;
            self.hit_construct_eof |= prev_hit_construct_eof;
            self.active_read_set = outer_saved_reads;
            self.active_env_delta = outer_saved_delta;
            self.max_observed_depth = outer_saved_max_depth;
            return None;
        }

        let registry = self.registry;
        let mut all_slice_items: Vec<SemanticItem> = if let Some(grp) = self.groups.last_mut() {
            grp.slice_watermark = prev_watermark;
            grp.mutated_before_watermark = prev_mutated;
            grp.entries
                .drain(slice_entries_base..)
                .map(|e| e.into_semantic_item(registry))
                .collect()
        } else {
            Vec::new()
        };
        self.cursor = parent_cursor;
        self.memoized_slice_frame_depth = prev_memo_depth;
        self.hit_construct_eof |= prev_hit_construct_eof;
        self.active_read_set = outer_saved_reads;
        self.active_env_delta = outer_saved_delta;
        self.active_read_set
            .merge_from_child(&acc_reads, &self.active_env_delta);
        self.active_env_delta.merge_sequential(&acc_delta);
        self.max_observed_depth = outer_saved_max_depth.max(max_depth_across_slice);

        let rel_shift = slice_abs_start.saturating_sub(parent_base);
        for it in &mut all_slice_items {
            it.rel_src_start = it.rel_src_start.saturating_add(rel_shift);
        }
        Some(all_slice_items)
    }
}

#[allow(clippy::too_many_arguments)]
fn build_rel_symbol_delta(
    symbols: &SymbolTable,
    exit_env: &BindingEnv,
    def_idx0: usize,
    ref_idx0: usize,
    exp_idx0: usize,
    leaf_abs_start: u32,
    leaf_scope_id0: u32,
    enc_cur_scope: ScopeId,
) -> RelSymbolDelta {
    let to_rel = |sp: TextSpan| RelSpan::new(sp.start.saturating_sub(leaf_abs_start), sp.len);
    let defs: Vec<RelDefEntry> = symbols.defs[def_idx0..]
        .iter()
        .map(|d| RelDefEntry {
            namespace: d.namespace,
            symbol: exit_env.sym_key(d.symbol),
            name_span: to_rel(d.name_span),
            decl_span: to_rel(d.decl_span),
            rel_scope: RelScope::encode_def(d.scope, d.is_global, leaf_scope_id0, enc_cur_scope),
            rel_parent_scope: RelParentScope::encode(d.parent_scope, leaf_scope_id0, enc_cur_scope),
            is_global: d.is_global,
            preview: Arc::clone(&d.preview),
            survives_at_exit: exit_env.current_def_id(d.namespace, d.symbol) == Some(d.id),
        })
        .collect();

    let refs: Vec<RelRefEntry> = symbols.refs[ref_idx0..]
        .iter()
        .map(|r| {
            let r_key = exit_env.sym_key(r.symbol);
            let target = match r.target_def {
                None => RelDefTarget::None,
                Some(did) => {
                    let idx = did.0 as usize;
                    if idx >= def_idx0
                        && symbols
                            .defs
                            .get(idx)
                            .is_some_and(|d| d.namespace == r.namespace && d.symbol == r.symbol)
                    {
                        RelDefTarget::ChunkLocal((idx - def_idx0) as u32)
                    } else {
                        RelDefTarget::EnvLookup(r.namespace, r_key.clone())
                    }
                }
            };
            RelRefEntry {
                namespace: r.namespace,
                symbol: r_key,
                span: to_rel(r.span),
                rel_scope: RelScope::encode_ref(r.scope, leaf_scope_id0, enc_cur_scope),
                target,
            }
        })
        .collect();

    let expansions: Vec<RelExpansionEntry> = symbols.expansions[exp_idx0..]
        .iter()
        .map(|ex| {
            let target = match ex.def_id {
                None => RelDefTarget::None,
                Some(did) => {
                    if let Some(matching_ref) = symbols.refs[ref_idx0..]
                        .iter()
                        .find(|r| r.target_def == Some(did))
                    {
                        let idx = did.0 as usize;
                        if idx >= def_idx0
                            && symbols.defs.get(idx).is_some_and(|d| {
                                d.namespace == matching_ref.namespace
                                    && d.symbol == matching_ref.symbol
                            })
                        {
                            RelDefTarget::ChunkLocal((idx - def_idx0) as u32)
                        } else {
                            RelDefTarget::EnvLookup(
                                matching_ref.namespace,
                                exit_env.sym_key(matching_ref.symbol),
                            )
                        }
                    } else {
                        let idx = did.0 as usize;
                        if idx >= def_idx0 && idx < symbols.defs.len() {
                            RelDefTarget::ChunkLocal((idx - def_idx0) as u32)
                        } else if let Some(d) = symbols.defs.get(idx) {
                            RelDefTarget::EnvLookup(d.namespace, exit_env.sym_key(d.symbol))
                        } else {
                            RelDefTarget::External(did)
                        }
                    }
                }
            };
            RelExpansionEntry {
                call_span: to_rel(ex.call_span),
                target,
                depth: ex.depth,
                one_step: Arc::clone(&ex.one_step),
            }
        })
        .collect();

    RelSymbolDelta {
        defs,
        refs,
        expansions,
    }
}

fn is_single_outer_brace_pair(atoms: &[VirtualAtom]) -> bool {
    let mut depth = 0i32;
    for (i, a) in atoms.iter().enumerate() {
        if a.kind == LexAtomKind::OpenBrace {
            depth += 1;
        } else if a.kind == LexAtomKind::CloseBrace {
            depth -= 1;
            if depth == 0 && i + 1 < atoms.len() {
                return false;
            }
        }
    }
    depth == 0
}

// ============================================================================
// Top-Level Batch (`Sink::Batch`) & Full (`Sink::Full`) Driver Entry Points
// ============================================================================

/// Cold one-shot batch parse (`Sink::Batch`, zero green-tree / LSP allocations).
pub(crate) fn drive_batch(
    rope: &TextRope,
    registry: &ElementRegistry,
    env: &mut BindingEnv,
    math_level: MathLevel,
    pre_scanned: Option<Vec<LexAtom>>,
) -> Result<LoweredProgram, (ErrorId, String, u32)> {
    env.compact_interner_if_needed();
    let calls = Calls::new();
    let entry_style = ScopeStyle::for_math_level(math_level);
    let total_len = rope.byte_len();
    let cursor = CoreCursor::new(rope, 0, total_len, LexMode::Math, pre_scanned);
    let mut batch_sink = BatchSink::default();

    let maybe_program = calls.run(async {
        let mut host = Host::new(
            calls.clone(),
            rope,
            registry,
            cursor,
            env,
            None,
            entry_style,
            Sink::Batch(&mut batch_sink),
        );
        let _ = host.run_sequence_loop(StopCond::Eof).await;
        let items = host
            .groups
            .first_mut()
            .map_or_else(Vec::new, |g| g.finalize_items(registry));
        if host.strict_errored {
            return None;
        }
        let finalized = (registry.hooks.finalize_root_program)(&mut host, total_len, &items);
        if host.strict_errored {
            return None;
        }
        Some(finalized)
    });

    if let Some(err) = batch_sink.first_error {
        return Err(err);
    }

    Ok(maybe_program.expect("non-errored batch parse always returns finalized LoweredProgram"))
}

/// Evaluates `rope` in an isolated scratch `Sink::Batch` pass over a CoW clone of `env` ($O(1)$
/// clone), installing `guard_state` on the root `GroupFrame` and returning the exact
/// [`CompactReadSet`] of bindings probed by the kernel plus any strict error (`Claude #4921447940`).
pub(crate) fn drive_batch_probes_with_guard<G: GroupExtState>(
    rope: &TextRope,
    registry: &ElementRegistry,
    env: &BindingEnv,
    math_level: MathLevel,
    guard_state: G,
) -> (CompactReadSet, Option<(ErrorId, String, u32)>) {
    let mut scratch_env = env.clone();
    let calls = Calls::new();
    let entry_style = ScopeStyle::for_math_level(math_level);
    let total_len = rope.byte_len();
    let cursor = CoreCursor::new(rope, 0, total_len, LexMode::Math, None);
    let mut batch_sink = BatchSink::default();

    let read_set = calls.run(async {
        let mut host = Host::new(
            calls.clone(),
            rope,
            registry,
            cursor,
            &mut scratch_env,
            None,
            entry_style,
            Sink::Batch(&mut batch_sink),
        );
        *host.root_state_mut::<G>() = guard_state;
        let _ = host.run_sequence_loop(StopCond::Eof).await;
        while !host.env_scope_stack.is_empty() {
            host.pop_env_delta_scope();
        }
        std::mem::take(&mut host.active_read_set)
    });

    (read_set, batch_sink.first_error)
}

/// Cold full parse (`Sink::Full`, building $B = 32$ `SyntaxChunk` B-trees, `SymbolTable`,
/// `NodeSemanticIndex`, `Notice`s, `env_at_first_error`, and populating `ParseCache`).
pub(crate) fn drive_full(
    rope: &TextRope,
    registry: &ElementRegistry,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
    math_level: MathLevel,
) -> ParsedFormula {
    let calls = Calls::new();
    let mut working_env = env_in.clone();
    working_env.compact_interner_if_needed();
    let entry_style = ScopeStyle::for_math_level(math_level);
    let total_len = rope.byte_len();

    let cursor = CoreCursor::new(rope, 0, total_len, LexMode::Math, None);
    let mut builder = FullBuilder::new();

    let (items, program, ir_rebuilt, ir_reused) = calls.run(async {
        let mut host = Host::new(
            calls.clone(),
            rope,
            registry,
            cursor,
            &mut working_env,
            Some(cache),
            entry_style,
            Sink::Full(&mut builder),
        );
        let root_marker = host.open_isolating_node(ElementId::ROOT, RoleTag::ROOT, LexMode::Math);
        let _ = host.run_sequence_loop(StopCond::Eof).await;
        let final_items = host
            .groups
            .first_mut()
            .map_or_else(Vec::new, |g| g.finalize_items(registry));
        let program = (registry.hooks.finalize_root_program)(&mut host, total_len, &final_items);
        // Pass `clears_scoped_flags: false` on `ElementId::ROOT` so root-level
        // `HAS_STYLE_WRITE | HAS_GROUP_SPLIT | HAS_CONTAINER_STATE | HAS_ROOT_STATE` remain recorded on `syntax_root`!
        if let Sink::Full(fb) = &mut host.sink {
            let _ = fb.close_node(root_marker, Some(&program.root), &final_items, false);
        }
        (final_items, program, host.ir_rebuilt, host.ir_reused)
    });

    let syntax_root = builder.take_root();
    seed_cache_with_pure_root_leaves(
        rope,
        &syntax_root,
        &items,
        entry_style,
        env_in,
        &working_env,
        &builder.notices,
        &builder.sem_index,
        &builder.symbols,
        registry,
        cache,
    );

    let stats = StepStats {
        cst_rebuilt: builder.cst_rebuilt,
        cst_reused: builder.cst_reused,
        ir_rebuilt,
        ir_reused,
        frame_hits: 0,
        frame_misses: 0,
        cells_computed: 0,
        cells_reused: 0,
    };
    ParsedFormula {
        rope: rope.clone(),
        syntax_root,
        program,
        sem_index: Arc::new(builder.sem_index),
        symbols: Arc::new(builder.symbols),
        entry_env_witness128: env_in.state_witness128(),
        entry_math_level: math_level,
        env_at_first_error: builder.env_at_first_error,
        env_after_recovered: working_env,
        notices: builder.notices.into(),
        stats,
    }
}

#[allow(clippy::too_many_arguments)]
fn seed_cache_with_pure_root_leaves(
    rope: &TextRope,
    syntax_root: &Arc<SyntaxNode>,
    all_items: &[SemanticItem],
    entry_style: ScopeStyle,
    env_in: &BindingEnv,
    env_out: &BindingEnv,
    notices: &[Notice],
    sem_index: &NodeSemanticIndex,
    symbols: &SymbolTable,
    registry: &ElementRegistry,
    cache: &mut ParseCache,
) {
    if !notices.is_empty()
        || env_out.active_pkgs() != env_in.active_pkgs()
        || env_in.has_any_bindings_in(NamespaceId::ACTIVE_CHAR)
        || syntax_root.flags.intersects(
            NodeFlags::HAS_GROUP_SPLIT
                .union(NodeFlags::HAS_CONTAINER_STATE)
                .union(NodeFlags::HAS_ROOT_STATE),
        )
    {
        return;
    }

    let witness_in = env_in.state_witness128();
    let config_hash_in = env_in.non_binding_config_hash128();
    let env_unchanged = env_out.state_witness128() == witness_in;
    let disallow = NodeFlags::IMPURE_SHAPE
        .union(NodeFlags::HAS_STYLE_WRITE)
        .union(NodeFlags::HAS_NOTICE)
        .union(NodeFlags::RECOVERED_AT_END)
        .union(NodeFlags::PEEKED_AHEAD);

    let sym_ranges: Vec<(u32, u32)> = if symbols.is_empty() {
        Vec::new()
    } else {
        let mut v =
            Vec::with_capacity(symbols.defs.len() + symbols.refs.len() + symbols.expansions.len());
        for d in &symbols.defs {
            v.push((d.decl_span.start, d.decl_span.end()));
        }
        for r in &symbols.refs {
            v.push((r.span.start, r.span.end()));
        }
        for ex in &symbols.expansions {
            v.push((ex.call_span.start, ex.call_span.end()));
        }
        v.sort_unstable_by_key(|&(s, _)| s);
        v
    };

    let mut leaves = Vec::new();
    collect_all_leaf_chunks(&syntax_root.chunks, &mut leaves);
    let mut cur_byte = 0u32;
    let mut style_still_entry = true;
    let mut sym_idx = 0usize;
    let mut max_sym_end = 0u32;
    let mut item_idx = 0usize;

    for leaf in leaves {
        let clen = leaf.summary.byte_len;
        let cend = cur_byte + clen;

        if !leaf.summary.dyck.is_neutral()
            || !leaf.summary.barriers_depth0.is_empty()
            || leaf.flags().intersects(
                NodeFlags::HAS_STYLE_WRITE
                    .union(NodeFlags::HAS_GROUP_SPLIT)
                    .union(NodeFlags::HAS_CONTAINER_STATE)
                    .union(NodeFlags::HAS_ROOT_STATE),
            )
        {
            style_still_entry = false;
        }

        if !style_still_entry {
            break;
        }

        // O(1) amortized symbol-overlap check via sorted interval sweep:
        while sym_idx < sym_ranges.len() && sym_ranges[sym_idx].0 < cend {
            max_sym_end = max_sym_end.max(sym_ranges[sym_idx].1);
            sym_idx += 1;
        }
        let has_symbols = max_sym_end > cur_byte;

        // Advance shared `item_idx` past items strictly before `cur_byte` (`O(N)` total across all leaves!):
        while item_idx < all_items.len() && all_items[item_idx].rel_src_start < cur_byte {
            item_idx += 1;
        }

        if !has_symbols
            && leaf.summary.expansions == 0
            && !leaf.flags().intersects(disallow)
            && !chunk_has_control_words(&leaf)
            && !chunk_starts_with_char_modifier(
                rope,
                cur_byte,
                &leaf,
                syntax_root.entry_mode,
                env_in,
                registry,
            )
        {
            let mut sub_items = Vec::new();
            let mut scan = item_idx;
            while scan < all_items.len() {
                let it = &all_items[scan];
                if it.rel_src_start > cend || (clen > 0 && it.rel_src_start == cend) {
                    break;
                }
                let e = it.rel_src_start + it.src_len;
                if e <= cend && (clen > 0 || e == cur_byte) {
                    sub_items.push(SemanticItem {
                        rel_src_start: it.rel_src_start.saturating_sub(cur_byte),
                        src_len: it.src_len,
                        node: Arc::clone(&it.node),
                    });
                }
                scan += 1;
            }
            item_idx = scan;
            let mut rs = CompactReadSet::new();
            rs.record_pkg_requirement(config_hash_in, env_in.active_pkgs(), PkgMask::EMPTY);
            let sem_nodes = sem_index.collect_for_chunk(&leaf);
            cache.insert(
                syntax_root.entry_mode,
                entry_style,
                ParseCacheEntry {
                    green: leaf,
                    sem_items: sub_items.into(),
                    sem_nodes: sem_nodes.into(),
                    entry_config_hash128: config_hash_in,
                    exit_style: entry_style,
                    max_rel_depth: 4,
                    cost: BudgetCost::default(),
                    read_set: rs,
                    env_delta: None,
                    rel_notices: Arc::from(&[][..]),
                    rel_symbols: None,
                    verified_owner_id: if env_unchanged { env_in.owner_id } else { 0 },
                    verified_witness128: witness_in,
                },
            );
        }
        cur_byte = cend;
    }
}

pub(in crate::parse::core) fn collect_all_leaf_chunks(
    chunk: &Arc<SyntaxChunk>,
    out: &mut Vec<Arc<SyntaxChunk>>,
) {
    let mut stack = vec![Arc::clone(chunk)];
    while let Some(cur) = stack.pop() {
        match &cur.payload {
            ChunkPayload::Leaf(_) => out.push(cur),
            ChunkPayload::Internal { children, .. } => {
                for c in children.iter().rev() {
                    stack.push(Arc::clone(c));
                }
            }
        }
    }
}

fn chunk_starts_with_char_modifier(
    rope: &TextRope,
    chunk_abs_start: u32,
    chunk: &SyntaxChunk,
    mode: LexMode,
    env: &BindingEnv,
    registry: &ElementRegistry,
) -> bool {
    if !mode.recognizes_math_specials() {
        return false;
    }
    let ChunkPayload::Leaf(kids) = &chunk.payload else {
        return true;
    };
    let mut cur_off = chunk_abs_start;
    for kid in kids {
        match kid {
            SyntaxChild::Token(t) if t.kind.is_trivia() => {
                cur_off += t.len;
            }
            SyntaxChild::Token(t) => {
                let cow = rope.slice_to_cow(cur_off..cur_off + t.len);
                let ch = cow.chars().next().unwrap_or('\0');
                return registry
                    .resolve_char(ch, mode, env.pkg_ranks(), env.active_pkgs())
                    .is_some_and(|(s, _)| s.role == ElementRole::NucleusModifier);
            }
            SyntaxChild::Node(n) => {
                return registry
                    .element_by_id(n.elem_id)
                    .is_some_and(|s| s.role == ElementRole::NucleusModifier);
            }
        }
    }
    false
}

fn chunk_has_control_words(chunk: &SyntaxChunk) -> bool {
    let ChunkPayload::Leaf(kids) = &chunk.payload else {
        return true;
    };
    let mut stack: Vec<&[SyntaxChild]> = vec![kids];
    while let Some(slice) = stack.pop() {
        for c in slice {
            match c {
                SyntaxChild::Token(t) => {
                    if matches!(t.kind, LexAtomKind::ControlWord | LexAtomKind::ControlChar) {
                        return true;
                    }
                }
                SyntaxChild::Node(n) => {
                    if n.elem_id == ElementId::MACRO_CALL {
                        return true;
                    }
                    if let ChunkPayload::Leaf(sub) = &n.chunks.payload {
                        stack.push(sub);
                    } else {
                        return true;
                    }
                }
            }
        }
    }
    false
}
