//! Syntax-agnostic core driver running on `src/stack.rs` `Calls`, owning `Host<'a, 's>`,
//! Two-Tier TeX / `etex.ch` `[48.1191]` `GroupFrame` style lifecycle, 4-Tier symbol resolution,
//! user-macro expansion, and `ParseCache` chunk reuse (`§3.2–§3.4, §5.3`).

use std::any::{Any, TypeId};
use std::sync::Arc;

use crate::ir::{EmUnit, PaintToken};
use crate::parse::core::cache::{
    BudgetCost, BudgetLedger, ParseCache, ParseCacheEntry, ScopeStyle,
};
use crate::parse::core::cursor::{
    CompactAtomText, ConsumedAtom, CoreCursor, LexAtomView, SpliceFrame, VirtualAtom,
};
use crate::parse::core::dyck::DyckSummary;
use crate::parse::core::env::{
    BindingEnv, BindingValue, ChunkEnvDelta, CompactReadSet, MacroBodyPiece, UserControlSeqDef,
};
use crate::parse::core::lexer::{LexAtom, LexAtomKind, OpaqueScanRule};
use crate::parse::core::rope::TextRope;
use crate::parse::core::sink::{BatchSink, FullBuilder, NodeMarker, Sink};
use crate::parse::element::{
    BarrierMask, DyckContribution, ElementDispatch, ElementId, ElementRegistry, ElementRole,
    ElementSpec, GroupSplitRecord, LexMode, RoleTag, SemTokClass, SlotSpec, StyleMutation,
    TriggerSite,
};
use crate::parse::host::{
    AtomEntry, BindingDecl, BracketSlice, GroupExtState, RowExtState, StopCond, StopOutcome,
    SymbolLookup,
};
use crate::parse::notice::{ErrorId, Fix, Notice, NoticeLevel, RelSpan};
use crate::parse::symbol::{DefId, GroupOpenTag, MacroShapeSummary, NamespaceId, SymbolId};
use crate::parse::tree::{LoweredProgram, NodeFlags, ParsedFormula, SyntaxChild, SyntaxChunk};
use crate::semantic::{
    FontChoice, MathLevel, SemAtomClass, SemanticItem, SemanticKind, SemanticNode, TagFormSpec,
    TaggingSpec,
};
use crate::session::StepStats;
use crate::stack::Calls;
use crate::symbols::{AtomClass, Kind as SymKind, classify_char, styled as style_math_char};
use crate::variants::Variant;

/// Math/text list entry inside a [`GroupFrame`]: distinguishes atoms from inline `StyleSwitch`
/// markers so `ElementRole::NucleusModifier` attaches `^`/`_`/`'`/`\limits` to the preceding
/// atom (`x\rm^2`, `x'\rm^2` -> `DoubleExponent` per *The TeXbook* Appendix B!).
#[derive(Clone, Debug)]
pub(in crate::parse::core) enum ListEntry {
    Atom(AtomEntry),
    StyleSwitch(SemanticItem),
}

impl ListEntry {
    #[inline]
    fn into_semantic_item(self) -> SemanticItem {
        match self {
            Self::Atom(mut ae) => {
                if let Some(p_sup) = ae.prime_sup_open.take() {
                    attach_open_prime_to_atom(ae.item, p_sup)
                } else {
                    ae.item
                }
            }
            Self::StyleSwitch(it) => it,
        }
    }
}

fn attach_open_prime_to_atom(base: SemanticItem, prime_sup: SemanticItem) -> SemanticItem {
    let start = base.rel_src_start.min(prime_sup.rel_src_start);
    let end = (base.rel_src_start + base.src_len).max(prime_sup.rel_src_start + prime_sup.src_len);
    let len = end.saturating_sub(start);
    let rebased_base = SemanticItem {
        rel_src_start: base.rel_src_start.saturating_sub(start),
        src_len: base.src_len,
        node: base.node,
    };
    let rebased_sup = SemanticItem {
        rel_src_start: prime_sup.rel_src_start.saturating_sub(start),
        src_len: prime_sup.src_len,
        node: prime_sup.node,
    };
    SemanticItem {
        rel_src_start: start,
        src_len: len,
        node: Arc::new(SemanticNode::new(
            len,
            SemanticKind::Scripts {
                base: rebased_base,
                sup: Some(rebased_sup),
                sub: None,
                is_prescript: false,
            },
        )),
    }
}

/// Core-owned TeX group frame implementing Two-Tier TeX / e-TeX style scoping (`§3.1–§3.4`).
#[derive(Debug)]
pub(in crate::parse::core) struct GroupFrame {
    pub(in crate::parse::core) entry_style: ScopeStyle,
    /// Group-local style (`\color`, `\large`/size, `\rm`/`\bf` `\fam`): persists across `GroupSplit`
    /// `\over` until `}`, while popping at `\middle`'s `unsave` + `push_math` (`etex.ch` `[48.1191]`)!
    pub(in crate::parse::core) group_style: ScopeStyle,
    /// Active math-list `style_node` state (`\displaystyle`..`\scriptscriptstyle`, `\nonscript`):
    /// resets at `GroupSplit` `\over`, while persisting across `\middle` on the spliced `mlist` `q`!
    pub(in crate::parse::core) mlist_level: MathLevel,
    pub(in crate::parse::core) mlist_cramped: bool,
    pub(in crate::parse::core) non_script_pending: bool,
    pub(in crate::parse::core) entries: Vec<ListEntry>,
    pub(in crate::parse::core) pending_split: Option<(Vec<SemanticItem>, GroupSplitRecord)>,
    pub(in crate::parse::core) ext_states: Vec<(TypeId, Box<dyn Any>)>,
    pub(in crate::parse::core) row_states: Option<Vec<(TypeId, Box<dyn Any>)>>,
    pub(in crate::parse::core) used_container_state: bool,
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

    fn drain_current_segment(&mut self) -> Vec<SemanticItem> {
        self.entries
            .drain(..)
            .map(ListEntry::into_semantic_item)
            .collect()
    }

    pub(in crate::parse::core) fn finalize_items(
        &mut self,
        registry: &ElementRegistry,
    ) -> Vec<SemanticItem> {
        let cur_items = self.drain_current_segment();
        if let Some((num_items, split_rec)) = self.pending_split.take() {
            let size_override = (self.group_style.size_scale != self.entry_style.size_scale)
                .then_some(self.group_style.size_scale);
            let ink_override =
                (self.group_style.ink != self.entry_style.ink).then_some(self.group_style.ink);
            if let Some(spec) = registry.element_by_id(split_rec.elem_id)
                && let Some(finalizer) = spec.finalize_split
            {
                return vec![finalizer(
                    num_items,
                    cur_items,
                    &split_rec,
                    size_override,
                    ink_override,
                )];
            }
            return vec![default_finalize_split(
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

pub(crate) fn default_finalize_split(
    mut num_items: Vec<SemanticItem>,
    mut den_items: Vec<SemanticItem>,
    rec: &GroupSplitRecord,
    size_factor: Option<EmUnit>,
    frac_ink: Option<PaintToken>,
) -> SemanticItem {
    let start_rel = num_items.first().map_or(rec.span.rel_start, |f| {
        f.rel_src_start.min(rec.span.rel_start)
    });
    let end_rel = den_items
        .last()
        .map(|l| l.rel_src_start.saturating_add(l.src_len))
        .unwrap_or_else(|| rec.span.end());
    let total_len = end_rel.saturating_sub(start_rel);

    let num_start = num_items.first().map_or(start_rel, |f| f.rel_src_start);
    let num_end = num_items
        .last()
        .map_or(rec.span.rel_start, |l| l.rel_src_start + l.src_len);
    for it in &mut num_items {
        it.rel_src_start = it.rel_src_start.saturating_sub(num_start);
    }
    let den_start = den_items
        .first()
        .map_or_else(|| rec.span.end(), |f| f.rel_src_start);
    let den_end = den_items
        .last()
        .map_or(end_rel, |l| l.rel_src_start + l.src_len);
    for it in &mut den_items {
        it.rel_src_start = it.rel_src_start.saturating_sub(den_start);
    }

    let num_item = SemanticItem {
        rel_src_start: num_start.saturating_sub(start_rel),
        src_len: num_end.saturating_sub(num_start),
        node: Arc::new(SemanticNode::new(
            num_end.saturating_sub(num_start),
            SemanticKind::Row {
                items: num_items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        )),
    };
    let den_item = SemanticItem {
        rel_src_start: den_start.saturating_sub(start_rel),
        src_len: den_end.saturating_sub(den_start),
        node: Arc::new(SemanticNode::new(
            den_end.saturating_sub(den_start),
            SemanticKind::Row {
                items: den_items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        )),
    };
    SemanticItem {
        rel_src_start: start_rel,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Frac {
                num: num_item,
                den: den_item,
                rule_thickness: rec.rule_thickness,
                forced_style: None,
                size_factor,
                frac_ink,
                open_delim: rec.open_delim,
                close_delim: rec.close_delim,
                num_align: crate::semantic::ColPlacement::Mid,
                den_align: crate::semantic::ColPlacement::Mid,
                nice: false,
            },
        )),
    }
}

/// Concrete execution host passed to `Element` callbacks (`§3.2`).
///
/// Every field is `pub(in crate::parse::core)` so `parse::elements::*` cannot bypass hook APIs!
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
    pub(in crate::parse::core) active_read_set: CompactReadSet,
    pub(in crate::parse::core) active_env_delta: ChunkEnvDelta,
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
            budget: BudgetLedger::default(),
            strict_errored: false,
            active_read_set: CompactReadSet::new(),
            active_env_delta: ChunkEnvDelta::default(),
            ir_rebuilt: 0,
            ir_reused: 0,
            sink,
        }
    }

    /// Clones the lightweight `Rc`-backed [`Calls`] handle for `stacked_element!` callbacks.
    #[inline]
    pub(crate) fn calls(&self) -> Calls {
        self.calls.clone()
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
    pub(crate) fn strict_errored(&self) -> bool {
        self.strict_errored
    }

    #[inline]
    pub(crate) fn scope_base(&self) -> u32 {
        self.cursor.scope_base()
    }

    // ── 1. Atomic Cursor, Trivia Consumption & Opaque Raw-Span Scanning ──

    /// Peeks the `k`-th upcoming non-trivia atom (`k = 0` is next significant token).
    pub(crate) fn peek_atom(&mut self, k: usize) -> Option<LexAtomView<'_>> {
        self.cursor.peek_nth(k, false)
    }

    /// Peeks the immediate front atom including whitespace and `%` comments.
    pub(crate) fn peek_raw_atom(&mut self, k: usize) -> Option<LexAtomView<'_>> {
        self.cursor.peek_nth(k, true)
    }

    /// Drains leading whitespace and `%` comment trivia, recording lossless green tokens in `Sink::Full`.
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

    /// Consumes the next non-trivia atom and records an explicit [`DyckSummary`] contribution
    /// (`+LeftRight`, `-LeftRight`, `+BeginGroup`, `-BeginGroup`, `+Env`, `-Env`) in `Sink::Full`.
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
                span
            }
            ConsumedAtom::Virtual(va) => va.origin_span,
        }
    }

    /// Records an explicit [`DyckSummary`] contribution on the active `Sink::Full` green frame
    /// (e.g., `+Env(sym)` after consuming `\begin{name}`).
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

    /// Scans an opaque raw payload (`\verb|...|`, verbatim segment) directly from the underlying
    /// `TextRope` without leaking command knowledge into `AtomScanner` (`§3.4 #6`).
    pub(crate) fn scan_opaque_until(
        &mut self,
        rule: OpaqueScanRule,
        role: RoleTag,
    ) -> Result<(RelSpan, RelSpan), Notice> {
        let res = self.cursor.scan_opaque_source(rule);
        match res {
            Ok((total_rel, body_rel)) => {
                if let Sink::Full(fb) = &mut self.sink {
                    let raw_txt = self.cursor.source_text(total_rel);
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
                Ok((total_rel, body_rel))
            }
            Err(notice) => {
                if let Sink::Full(fb) = &mut self.sink {
                    let rel_end = notice.span.end().saturating_sub(self.cursor.scope_base());
                    let rel_start = notice.span.start.saturating_sub(self.cursor.scope_base());
                    let span = RelSpan::new(rel_start, rel_end.saturating_sub(rel_start));
                    let raw_txt = self.cursor.source_text(span);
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
                    }
                    fb.add_flags_to_active(
                        NodeFlags::OPAQUE_LEX.union(NodeFlags::RECOVERED_AT_END),
                    );
                }
                let strict_off = match notice.source {
                    crate::parse::notice::NoticeSource::Strict { strict_offset, .. } => {
                        strict_offset
                    }
                    crate::parse::notice::NoticeSource::Recover => notice.span.end(),
                };
                let rel_s = notice.span.start.saturating_sub(self.cursor.scope_base());
                self.emit_strict_error(
                    ErrorId(notice.code),
                    notice.reason.clone(),
                    RelSpan::new(rel_s, notice.span.len),
                    strict_off.saturating_sub(self.cursor.scope_base()),
                );
                Err(notice)
            }
        }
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

    /// Closes a group-owning container node (`{...}`, `\begin{prooftree}..\end{prooftree}`, grid cell)
    /// that drained its own `GroupExtState`, clearing outer `HAS_CONTAINER_STATE` on the closed node
    /// while preserving `HAS_CONTAINER_STATE` on its inner chunks (`Codex #4870608962`).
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
        clears_container_state: bool,
    ) {
        let peeked = self.cursor.take_peeked_flag();
        if let Sink::Full(fb) = &mut self.sink {
            if peeked {
                fb.add_flags_to_active(NodeFlags::PEEKED_AHEAD);
            }
            let _ = fb.close_node(marker, sem_node, &[], clears_container_state);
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

    /// Pushes an [`AtomEntry`] (preserving `prime_sup_open` for `'` coalescing) onto the active [`GroupFrame`].
    pub(crate) fn push_atom_entry(&mut self, entry: AtomEntry) {
        self.ir_rebuilt = self.ir_rebuilt.saturating_add(1);
        if let Some(grp) = self.groups.last_mut() {
            grp.non_script_pending = false;
            grp.entries.push(ListEntry::Atom(entry));
        }
    }

    /// Pops the preceding `AtomEntry` in the current segment (looking past non-atom `StyleSwitch`
    /// markers so `x\rm^2` and `x'\rm^2` attach to `x` / `x'` per *The TeXbook* Appendix B!).
    ///
    /// Note: Any trailing `StyleSwitch` markers after that atom remain in place in `entries` so
    /// `^2` in `x\rm^2` still observes `\rm` in `host.active_style()`!
    pub(crate) fn pop_preceding_atom(&mut self) -> Option<AtomEntry> {
        let grp = self.groups.last_mut()?;
        let pos = grp
            .entries
            .iter()
            .rposition(|e| matches!(e, ListEntry::Atom(_)))?;
        match grp.entries.remove(pos) {
            ListEntry::Atom(ae) => Some(ae),
            ListEntry::StyleSwitch(_) => unreachable!(),
        }
    }

    // ── 3. Two-Tier TeX / e-TeX Style Switches, `GroupSplit` & `etex.ch` `\middle` ──

    /// Applies a math-list `style_node` (`\displaystyle`..`\scriptscriptstyle`, `\nonscript`) or
    /// group-local declaration (`\color`, `\large`/size, `\rm`/`\bf` `\fam`) (`§3.1, §3.4 #3`).
    pub(crate) fn push_style_switch(&mut self, switch: StyleMutation, span: RelSpan) {
        let Some(grp) = self.groups.last_mut() else {
            return;
        };
        // Any intervening `ScopeSwitch` closes an open prime-coalescing run (`x'\rm^2` -> `DoubleExponent`!).
        if let Some(ListEntry::Atom(ae)) = grp
            .entries
            .iter_mut()
            .rev()
            .find(|e| matches!(e, ListEntry::Atom(_)))
            && let Some(p_sup) = ae.prime_sup_open.take()
        {
            ae.item = attach_open_prime_to_atom(ae.item.clone(), p_sup);
        }

        let mut sem_change: Option<SemanticKind> = None;
        match switch {
            StyleMutation::MathStyle { level, cramped } => {
                grp.mlist_level = level;
                if let Some(c) = cramped {
                    grp.mlist_cramped = c;
                }
                grp.non_script_pending = false;
                sem_change = Some(SemanticKind::StyleChange {
                    style: Some(level),
                    cramped,
                    scale_factor: None,
                    ink: None,
                    non_script: false,
                });
            }
            StyleMutation::NonScript => {
                grp.non_script_pending = true;
                sem_change = Some(SemanticKind::StyleChange {
                    style: None,
                    cramped: None,
                    scale_factor: None,
                    ink: None,
                    non_script: true,
                });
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
                sem_change = Some(SemanticKind::StyleChange {
                    style: None,
                    cramped: None,
                    scale_factor: Some(sc),
                    ink: None,
                    non_script: false,
                });
            }
            StyleMutation::Ink(paint) => {
                grp.group_style.ink = paint;
                grp.non_script_pending = false;
                sem_change = Some(SemanticKind::StyleChange {
                    style: None,
                    cramped: None,
                    scale_factor: None,
                    ink: Some(paint),
                    non_script: false,
                });
            }
        }

        if let Some(kind) = sem_change {
            self.ir_rebuilt = self.ir_rebuilt.saturating_add(1);
            grp.entries.push(ListEntry::StyleSwitch(SemanticItem {
                rel_src_start: span.rel_start,
                src_len: span.len,
                node: Arc::new(SemanticNode::new(span.len, kind)),
            }));
        }
    }

    /// Partitions the active `GroupFrame` `mlist` at `\over` / `\choose` / `\*withdelims` (`§3.4 #3`).
    ///
    /// Keeps `mlist` `style_node`s (`\displaystyle`) inside the numerator and resets `mlist`
    /// `MathLevel` to `entry_style.math_level`, while preserving group-local `\color` / size / `\fam`!
    pub(crate) fn record_group_split(&mut self, spec: GroupSplitRecord, cs_display: &str) -> bool {
        self.mark_node_flags(NodeFlags::HAS_GROUP_SPLIT);
        let already_split = self
            .groups
            .last()
            .is_some_and(|g| g.pending_split.is_some());
        if already_split {
            self.emit_strict_error(
                ErrorId::AMBIGUOUS_USE_OF,
                format!("Ambiguous use of {cs_display}"),
                spec.span,
                spec.span.end(),
            );
            return false;
        }
        if let Some(grp) = self.groups.last_mut() {
            let mut num_items = grp.drain_current_segment();
            // Seed denominator with active group ink/scale if mutated in numerator (`{\color{red} x \over y}`),
            // while `mlist_level` resets to `grp.entry_style.math_level` (`{\displaystyle a \over b}`)!
            grp.mlist_level = grp.entry_style.math_level;
            grp.mlist_cramped = grp.entry_style.cramped;
            grp.non_script_pending = false;
            if num_items.is_empty()
                && (grp.group_style.ink != grp.entry_style.ink
                    || grp.group_style.size_scale != grp.entry_style.size_scale)
            {
                num_items.push(SemanticItem {
                    rel_src_start: spec.span.rel_start,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::StyleChange {
                            style: None,
                            cramped: None,
                            scale_factor: (grp.group_style.size_scale
                                != grp.entry_style.size_scale)
                                .then_some(grp.group_style.size_scale),
                            ink: (grp.group_style.ink != grp.entry_style.ink)
                                .then_some(grp.group_style.ink),
                            non_script: false,
                        },
                    )),
                });
            }
            grp.pending_split = Some((num_items, spec));
        }
        true
    }

    /// Executes verbatim e-TeX `etex.ch` `[48.1185]` & `[48.1191]` `\middle` segment transition!
    ///
    /// `q := fin_mlist(p); unsave; {end of |math_left_group|} push_math(math_left_group); link(head) := q; tail := p;`
    ///
    /// Returns `(completed_segment_items, pre_cut_delimiter_style)` where:
    /// - `pre_cut_delimiter_style` captures the active `(math_level, size_scale, ink)` **before** `unsave`
    ///   (so `\middle|` in `\left(\color{red} a \middle| b \right)` renders in `red`!);
    /// - `unsave` + `push_math` pops local `BindingEnv` definitions (`\def`/`\let`) and resets
    ///   `group_style` (`\color`, `\large`/size, `\rm`/`\bf` `\fam`) back to `entry_style`;
    /// - `mlist` `style_node`s (`mlist_level`, `mlist_cramped` from `\scriptstyle`) **persist**
    ///   into the next segment!
    pub(crate) fn finish_middle_segment(&mut self) -> (Vec<SemanticItem>, ScopeStyle) {
        let pre_cut_style = self.active_style();
        let seg_items = if let Some(grp) = self.groups.last_mut() {
            let items = grp.finalize_items(self.registry);
            // `unsave` + `push_math`: restore group-local font/size/ink while keeping `mlist_level`!
            grp.group_style = grp.entry_style;
            grp.non_script_pending = false;
            // Emit a 0-length leading `StyleChange` in the new segment's `Row` whenever `unsave`
            // reset group-local ink/scale (`\left(\color{red} a \middle| b \right)`) or an earlier
            // segment mutated `mlist_level` (`\left(\scriptstyle a \middle| b \right)`), so Stage-3
            // `compose_delim_group` styles `\middle|` with `pre_cut_style` and then immediately
            // resets ink/scale for `b` and `\right)` while keeping `mlist_level`!
            let scale_reset = (pre_cut_style.size_scale != grp.entry_style.size_scale)
                .then_some(grp.entry_style.size_scale);
            let ink_reset =
                (pre_cut_style.ink != grp.entry_style.ink).then_some(grp.entry_style.ink);
            let style_persist =
                (grp.mlist_level != grp.entry_style.math_level).then_some(grp.mlist_level);
            let cramped_persist =
                (grp.mlist_cramped != grp.entry_style.cramped).then_some(grp.mlist_cramped);
            if scale_reset.is_some()
                || ink_reset.is_some()
                || style_persist.is_some()
                || cramped_persist.is_some()
            {
                grp.entries.push(ListEntry::StyleSwitch(SemanticItem {
                    rel_src_start: self.cursor.last_rel_end(),
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::StyleChange {
                            style: style_persist,
                            cramped: cramped_persist,
                            scale_factor: scale_reset,
                            ink: ink_reset,
                            non_script: false,
                        },
                    )),
                }));
            }
            items
        } else {
            Vec::new()
        };
        // `unsave` + `push_math` on `BindingEnv` (`save_stack` pop + push):
        self.env.pop_group();
        self.env.push_group();
        if self.sink.is_full()
            && let Sink::Full(fb) = &mut self.sink
        {
            fb.pop_lexical_scope();
            fb.push_lexical_scope();
        }
        (seg_items, pre_cut_style)
    }

    // ── 4. Container Extension State (`ProofGroupState`, `RowTagSpec`, `colortbl`) ──

    /// Accesses per-group extension state keyed by `T: GroupExtState`, automatically marking
    /// the active `SyntaxChunk` with `NodeFlags::HAS_CONTAINER_STATE` (`Codex #4870608962`).
    pub(crate) fn group_state_mut<T: GroupExtState>(&mut self) -> &mut T {
        self.mark_node_flags(NodeFlags::HAS_CONTAINER_STATE);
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

    // ── 5. 4-Tier Symbol Resolution, Definitions, `SpliceFrame` & Diagnostics ──

    pub(crate) fn intern_symbol(&mut self, name: &str) -> SymbolId {
        self.env.intern_symbol(name)
    }

    pub(crate) fn resolve_symbol(
        &mut self,
        ns: NamespaceId,
        sym: SymbolId,
        span: RelSpan,
    ) -> SymbolLookup {
        let val = self.env.probe(ns, sym, &mut self.active_read_set).cloned();
        let def_id = val.as_ref().and_then(|v| match v {
            BindingValue::ControlSeq(c) => c.def_id,
            BindingValue::Environment(e) => e.def_id,
            BindingValue::Label(l) => l.def_id,
            BindingValue::Color(c) => c.def_id,
            BindingValue::TagForm(t) => t.def_id,
            BindingValue::Counter(_) | BindingValue::PackageActive(_) => None,
        });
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
        // Attach `def_id` into the stored `BindingValue`:
        match &mut decl.value {
            BindingValue::ControlSeq(c) => Arc::make_mut(c).def_id = Some(def_id),
            BindingValue::Environment(e) => Arc::make_mut(e).def_id = Some(def_id),
            BindingValue::Label(l) => Arc::make_mut(l).def_id = Some(def_id),
            BindingValue::Color(c) => c.def_id = Some(def_id),
            BindingValue::TagForm(t) => Arc::make_mut(t).def_id = Some(def_id),
            BindingValue::Counter(_) | BindingValue::PackageActive(_) => {}
        }
        self.env.set_binding(
            decl.namespace,
            decl.symbol,
            decl.value,
            decl.is_global,
            &mut self.active_env_delta,
        );
        def_id
    }

    pub(crate) fn push_splice(&mut self, frame: SpliceFrame, preview: Option<&str>) -> bool {
        if self.budget.used_expansions >= self.budget.max_macros {
            self.emit_strict_error(
                ErrorId::MAX_MACROS_EXCEEDED,
                "MathJax maximum macro substitution count exceeded; is there a recursive macro call?",
                frame.call_span,
                frame.call_span.end(),
            );
            return false;
        }
        self.budget.used_expansions += 1;
        let total_buf = frame
            .byte_len
            .saturating_add(self.cursor.remaining_buffer_bytes());
        if total_buf > self.budget.max_buffer {
            self.emit_strict_error(
                ErrorId::BUFFER_EXCEEDED,
                "MathJax internal buffer size exceeded; is there a recursive macro call?",
                frame.call_span,
                frame.call_span.end(),
            );
            return false;
        }
        if let (Sink::Full(fb), Some(prev_txt)) = (&mut self.sink, preview) {
            fb.record_expansion(
                frame.call_span.to_abs(self.cursor.scope_base()),
                frame.def_id,
                self.cursor.splice_depth().saturating_add(1),
                Arc::from(prev_txt),
            );
        }
        self.cursor.push_splice(frame);
        true
    }

    /// Emits a genuine strict TeX / MathJax 4.1.3 error (`INV-2`: freezes `env_at_first_error` on `seq == 0`).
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
            self.emit_strict_error(
                ErrorId::NESTING_TOO_DEEP,
                format!(
                    "formula nested too deeply (more than {} levels)",
                    self.budget.max_nesting
                ),
                span,
                span.end(),
            );
            return false;
        }
        self.logical_depth = next;
        self.max_observed_depth = self.max_observed_depth.max(next);
        true
    }

    /// Parses a single TeX math field (`{...}` braced group OR single non-trivia token/command)
    /// on `src/stack.rs`'s heap `Calls` arena (`O(1)` machine stack!).
    pub(crate) async fn parse_math_field(
        &mut self,
        slot: &SlotSpec,
        caller_cs: &str,
        child_style: Option<ScopeStyle>,
    ) -> SemanticItem {
        let calls = self.calls.clone();
        let role = slot.role;
        let caller_owned = caller_cs.to_owned();
        calls
            .call_with(|out| {
                let c2 = calls.clone();
                c2.frame(|| async move {
                    out.set(
                        self.parse_math_field_body(role, &caller_owned, child_style)
                            .await,
                    );
                })
            })
            .await
    }

    async fn parse_math_field_body(
        &mut self,
        role: RoleTag,
        caller_cs: &str,
        child_style: Option<ScopeStyle>,
    ) -> SemanticItem {
        self.skip_trivia();
        let fallback_off = self.cursor.last_rel_end();
        let Some(peek) = self.peek_atom(0) else {
            self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
            self.emit_strict_error(
                ErrorId::MISSING_ARG_FOR,
                format!("Missing argument for {caller_cs}"),
                RelSpan::new(fallback_off, 0),
                fallback_off,
            );
            return empty_placeholder_at(fallback_off);
        };

        let peek_kind = peek.kind;
        let peek_span = peek.span;

        if peek_kind == LexAtomKind::CloseBrace {
            self.emit_strict_error(
                ErrorId::EXTRA_CLOSE_LOOKING,
                format!("Extra close brace while looking for argument of {caller_cs}"),
                peek_span,
                peek_span.end(),
            );
            return empty_placeholder_at(peek_span.rel_start);
        }

        // Braced `{ ... }` field:
        if peek_kind == LexAtomKind::OpenBrace {
            if !self.check_and_enter_depth(2, peek_span) {
                let _ = self.eat_atom(role, SemTokClass::Delimiter);
                return empty_placeholder_at(peek_span.rel_start);
            }
            let marker = self.open_isolating_node(ElementId::ROOT, role, LexMode::Math);
            let open_span = self.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
            let entry_st = child_style.unwrap_or_else(|| self.active_style());
            let (mut items, outcome) = self
                .parse_scoped_group(
                    entry_st,
                    LexMode::Math,
                    StopCond::ClosingTag(GroupOpenTag::Brace),
                    true,
                    false,
                )
                .await;
            self.logical_depth = self.logical_depth.saturating_sub(2);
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
            let row_node = Arc::new(SemanticNode::new(
                total_span.len,
                if items.is_empty() {
                    SemanticKind::Placeholder
                } else {
                    SemanticKind::Row {
                        items: items.into(),
                        is_brace_scope: true,
                        edit_zone: true,
                    }
                },
            ));
            self.close_container_node(marker, Some(&row_node));
            return SemanticItem {
                rel_src_start: total_span.rel_start,
                src_len: total_span.len,
                node: row_node,
            };
        }

        // Unbraced single-token math field (expands macros first if the token is a user macro!):
        if !self.check_and_enter_depth(1, peek_span) {
            let _ = self.eat_atom(role, SemTokClass::Plain);
            return empty_placeholder_at(peek_span.rel_start);
        }
        let prev_style = self.active_style();
        if let Some(st) = child_style
            && let Some(grp) = self.groups.last_mut()
        {
            grp.mlist_level = st.math_level;
            grp.mlist_cramped = st.cramped;
        }
        // Parse one single item in an ephemeral 1-item sub-frame without `^`/`_` attachment!
        let saved_len = self.groups.last().map_or(0, |g| g.entries.len());
        let ok = self.step_one_item(false).await;
        if let Some(grp) = self.groups.last_mut() {
            grp.mlist_level = prev_style.math_level;
            grp.mlist_cramped = prev_style.cramped;
        }
        self.logical_depth = self.logical_depth.saturating_sub(1);

        if let Some(grp) = self.groups.last_mut()
            && grp.entries.len() > saved_len
        {
            let tail = grp.entries.drain(saved_len..).next().unwrap();
            return tail.into_semantic_item();
        }
        if !ok && !self.strict_errored {
            self.emit_strict_error(
                ErrorId::MISSING_ARG_FOR,
                format!("Missing argument for {caller_cs}"),
                peek_span,
                peek_span.end(),
            );
        }
        empty_placeholder_at(peek_span.rel_start)
    }

    /// Parses an optional `[...]` bracket argument if the next non-trivia token is `[`.
    pub(crate) async fn parse_opt_bracket(&mut self, slot: &SlotSpec) -> Option<BracketSlice> {
        self.skip_trivia();
        let peek = self.peek_atom(0)?;
        if peek.kind != LexAtomKind::OpenBracket {
            // Note: `peek_atom` already set `peeked_past_consumed = true`, so `close_node`
            // automatically records `NodeFlags::PEEKED_AHEAD` (`\sqrt x` -> inserting `[3]`!).
            return None;
        }
        let open_sp = self.eat_atom(slot.role, SemTokClass::Delimiter);
        let entry_st = self.active_style();
        let (items, end_rel, inner_end) =
            self.parse_bracket_interior(entry_st, open_sp.end()).await;
        Some(BracketSlice {
            full_span: RelSpan::new(open_sp.rel_start, end_rel.saturating_sub(open_sp.rel_start)),
            inner_span: RelSpan::new(open_sp.end(), inner_end.saturating_sub(open_sp.end())),
            items,
        })
    }

    async fn parse_bracket_interior(
        &mut self,
        entry_st: ScopeStyle,
        inner_start: u32,
    ) -> (Vec<SemanticItem>, u32, u32) {
        self.groups.push(GroupFrame::new(entry_st, false));
        let mut brace_depth = 0u32;
        let mut closed_sp: Option<RelSpan> = None;
        loop {
            self.skip_trivia();
            let Some(peek) = self.peek_atom(0) else {
                self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
                break;
            };
            if brace_depth == 0 && peek.kind == LexAtomKind::CloseBracket {
                let sp = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                closed_sp = Some(sp);
                break;
            }
            if peek.kind == LexAtomKind::OpenBrace {
                brace_depth += 1;
            } else if peek.kind == LexAtomKind::CloseBrace {
                if brace_depth == 0 {
                    break;
                }
                brace_depth -= 1;
            }
            if !self.step_one_item(true).await {
                break;
            }
        }
        let mut grp = self.groups.pop().unwrap();
        let items = grp.finalize_items(self.registry);
        let last_end = items
            .last()
            .map_or(inner_start, |l| l.rel_src_start + l.src_len);
        match closed_sp {
            Some(sp) => (items, sp.end(), sp.rel_start),
            None => (items, last_end, last_end),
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
        if isolate_env_group {
            self.env.push_group();
            if let Sink::Full(fb) = &mut self.sink {
                fb.push_lexical_scope();
            }
        }
        self.groups.push(GroupFrame::new(entry_style, is_grid_row));
        prev_mode
    }

    /// Runs the active `GroupFrame` sequence loop until `stop` on `src/stack.rs` `Calls` (`O(1)` machine stack!).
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
        let items = grp.finalize_items(self.registry);
        if isolate_env_group {
            self.env.pop_group();
            if let Sink::Full(fb) = &mut self.sink {
                fb.pop_lexical_scope();
            }
        }
        self.cursor.set_lex_mode(prev_mode);
        items
    }

    /// Parses a single-segment group or container body until `stop` on `src/stack.rs` `Calls` (`O(1)` machine stack!).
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

    async fn run_sequence_loop(&mut self, stop: StopCond) -> StopOutcome {
        let (expected_close, barrier_mask) = match stop {
            StopCond::Eof => (None, BarrierMask::NONE),
            StopCond::ClosingTag(tag) => (Some(tag), BarrierMask::NONE),
            StopCond::ClosingOrBarrier { closing, barriers } => (closing, barriers),
        };

        loop {
            self.budget.work_steps = self.budget.work_steps.saturating_add(1);
            if self.strict_errored && !self.sink.is_full() {
                return StopOutcome::Eof;
            }

            self.skip_trivia();
            if self.peek_atom(0).is_none() {
                if let Some(exp) = expected_close {
                    let at = self.cursor.last_rel_end();
                    self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
                    self.report_missing_closer(exp, RelSpan::new(at, 0));
                    return StopOutcome::UnclosedRecovered {
                        expected: exp,
                        at_rel: at,
                    };
                }
                return StopOutcome::Eof;
            }

            // 1. Check stop conditions (closing delimiter or depth-0 barrier) BEFORE macro fallback
            //    when frozen or unshadowed (`\right`, `\middle`, `\end`, `}`, `&`, `\\`, `\of`)!
            if let Some(stop_out) = self.try_match_stop_condition(expected_close, barrier_mask) {
                return stop_out;
            }

            // 2. Execute one item (plus any trailing `NucleusModifier`s in math mode):
            if !self.step_one_item(true).await && self.strict_errored && !self.sink.is_full() {
                return StopOutcome::Eof;
            }
        }
    }

    fn try_match_stop_condition(
        &mut self,
        expected_close: Option<GroupOpenTag>,
        barrier_mask: BarrierMask,
    ) -> Option<StopOutcome> {
        let (kind, span, frozen_elem, text_buf) = {
            let peek = self.peek_atom(0)?;
            (
                peek.kind,
                peek.span,
                peek.frozen_elem,
                CompactAtomText::from_str_slice(peek.text),
            )
        };
        let peek_text = text_buf.as_str();

        // Literal `}`:
        if kind == LexAtomKind::CloseBrace {
            if expected_close == Some(GroupOpenTag::Brace) {
                let sp = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                return Some(StopOutcome::Closed(sp));
            }
            // Mismatched `}`: if we're inside another group (`\left..` or `\begin..`), report strict error!
            if let Some(exp) = expected_close {
                self.report_mismatched_brace_in_group(exp, span);
                let _ = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                return Some(StopOutcome::UnclosedRecovered {
                    expected: exp,
                    at_rel: span.end(),
                });
            }
            self.emit_strict_error(
                ErrorId::EXTRA_CLOSE_LOOKING,
                "Extra close brace or missing open brace",
                span,
                span.end(),
            );
            let _ = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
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

        // Control sequence closers & barriers (`\endgroup`, `\right`, `\end`, `\middle`, `\\`, `\cr`, `\of`):
        if matches!(kind, LexAtomKind::ControlWord | LexAtomKind::ControlChar) {
            let cs_raw = peek_text.strip_prefix('\\').unwrap_or(peek_text);
            let cs_owned: Arc<str> = Arc::from(cs_raw);

            // Check if shadowed by a user macro (unless frozen by `\let`!):
            if frozen_elem.is_none()
                && let Some(sym) = self.env.lookup_symbol(&cs_owned)
                && let Some(BindingValue::ControlSeq(user_def)) =
                    self.env
                        .probe(NamespaceId::CONTROL_SEQ, sym, &mut self.active_read_set)
                && user_def.frozen_element.is_none()
            {
                return None;
            }

            let resolved_spec = if let Some(fid) = frozen_elem {
                self.registry.element_by_id(fid)
            } else {
                self.registry
                    .resolve_control_seq(
                        &cs_owned,
                        self.cursor.lex_mode(),
                        self.env.pkg_order(),
                        self.env.active_pkgs(),
                    )
                    .map(|(s, _)| s)
            };

            if let Some(spec) = resolved_spec {
                match spec.algebra.dyck {
                    DyckContribution::CloseEndGroup
                        if expected_close == Some(GroupOpenTag::BeginGroup) =>
                    {
                        let sp = self.eat_atom_with_dyck(
                            RoleTag::CLOSE,
                            SemTokClass::BuiltinCommand,
                            DyckSummary::close(GroupOpenTag::BeginGroup),
                        );
                        return Some(StopOutcome::Closed(sp));
                    }
                    DyckContribution::CloseRight
                        if expected_close == Some(GroupOpenTag::LeftRight) =>
                    {
                        let sp = self.eat_atom_with_dyck(
                            RoleTag::CLOSE,
                            SemTokClass::BuiltinCommand,
                            DyckSummary::close(GroupOpenTag::LeftRight),
                        );
                        return Some(StopOutcome::Closed(sp));
                    }
                    DyckContribution::CloseEnv => {
                        if let Some(GroupOpenTag::Env(expected_env)) = expected_close {
                            return Some(self.consume_and_check_close_env(expected_env));
                        }
                    }
                    _ => {}
                }

                let matched_bar = spec.algebra.barrier.0 & barrier_mask.0;
                if matched_bar != 0 {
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
        }
        None
    }

    fn consume_and_check_close_env(&mut self, expected_env: SymbolId) -> StopOutcome {
        let end_cmd_sp = self.eat_atom(RoleTag::CLOSE, SemTokClass::BuiltinCommand);
        self.skip_trivia();
        let mut total_sp = end_cmd_sp;
        let mut actual_name = String::new();
        if self
            .peek_atom(0)
            .is_some_and(|p| p.kind == LexAtomKind::OpenBrace)
        {
            let ob = self.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
            total_sp = total_sp.cover(ob);
            while let Some(p) = self.peek_raw_atom(0) {
                if p.kind == LexAtomKind::CloseBrace {
                    let cb = self.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                    total_sp = total_sp.cover(cb);
                    break;
                }
                actual_name.push_str(p.text);
                let sp = self.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Environment);
                total_sp = total_sp.cover(sp);
            }
        }
        let trimmed = actual_name.trim();
        let actual_sym = self.env.intern_symbol(trimmed);
        self.record_dyck(DyckSummary::close(GroupOpenTag::Env(actual_sym)));
        if actual_sym != expected_env {
            let exp_str = self.env.resolve_symbol_str(expected_env).to_owned();
            self.emit_strict_error(
                ErrorId::ENV_BAD_END,
                format!("\\begin{{{exp_str}}} ended with \\end{{{trimmed}}}"),
                total_sp,
                total_sp.end(),
            );
        }
        StopOutcome::Closed(total_sp)
    }

    fn report_missing_closer(&mut self, expected: GroupOpenTag, span: RelSpan) {
        match expected {
            GroupOpenTag::Brace => self.emit_strict_error(
                ErrorId::EXTRA_OPEN_MISSING_CLOSE,
                "Extra open brace or missing close brace",
                span,
                span.end(),
            ),
            GroupOpenTag::BeginGroup => self.emit_strict_error(
                ErrorId::EXTRA_OPEN_MISSING_CLOSE,
                "Missing \\endgroup",
                span,
                span.end(),
            ),
            GroupOpenTag::LeftRight => self.emit_strict_error(
                ErrorId::EXTRA_LEFT_MISSING_RIGHT,
                "Extra \\left or missing \\right",
                span,
                span.end(),
            ),
            GroupOpenTag::Env(sym) => {
                let name = self.env.resolve_symbol_str(sym).to_owned();
                self.emit_strict_error(
                    ErrorId::ENV_MISSING_END,
                    format!("Missing \\end{{{name}}}"),
                    span,
                    span.end(),
                );
            }
        }
    }

    fn report_mismatched_brace_in_group(&mut self, expected: GroupOpenTag, span: RelSpan) {
        match expected {
            GroupOpenTag::LeftRight => self.emit_strict_error(
                ErrorId::EXTRA_LEFT_MISSING_RIGHT,
                "Extra \\left or missing \\right",
                span,
                span.end(),
            ),
            GroupOpenTag::BeginGroup => self.emit_strict_error(
                ErrorId::EXTRA_CLOSE_LOOKING,
                "Extra close brace or missing open brace",
                span,
                span.end(),
            ),
            GroupOpenTag::Env(_) => self.emit_strict_error(
                ErrorId::MISSING_BEGIN_EXTRA_END,
                "Extra close brace or missing open brace",
                span,
                span.end(),
            ),
            GroupOpenTag::Brace => {}
        }
    }

    /// Steps one grammatical construct on `CoreCursor` (and, if `allow_trailing_modifiers`,
    /// loops through any immediately following `ElementRole::NucleusModifier` triggers!).
    pub(in crate::parse::core) async fn step_one_item(
        &mut self,
        allow_trailing_modifiers: bool,
    ) -> bool {
        self.skip_trivia();
        let Some(peek) = self.peek_atom(0) else {
            return false;
        };
        let kind = peek.kind;
        let span = peek.span;
        let frozen_elem = peek.frozen_elem;
        let alias_sym = peek.alias_sym;

        match kind {
            LexAtomKind::OpenBrace => {
                // Check if `{` is registered as an Element (`ELEM_BRACE_GROUP`), else built-in group fallback:
                if let Some((spec, trig_idx)) = self.registry.resolve_char(
                    '{',
                    self.cursor.lex_mode(),
                    self.env.pkg_order(),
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
                        kind: crate::parse::element::SlotKind::MandMath,
                        optional: false,
                    };
                    let item = self.parse_math_field(&slot, "{", None).await;
                    self.push_item(item);
                }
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
                if let Some((spec, trig_idx)) = self.registry.resolve_char(
                    first_ch,
                    self.cursor.lex_mode(),
                    self.env.pkg_order(),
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
                    // Unhandled `&` outside a grid cell at depth 0 (or inside `{a & b}`!):
                    let sp = self.eat_atom(RoleTag::SEP, SemTokClass::Operator);
                    self.emit_strict_error(ErrorId::MISPLACED, "Misplaced &", sp, sp.end());
                } else {
                    self.consume_default_char(first_ch);
                }
            }
        }

        if allow_trailing_modifiers && self.cursor.lex_mode().recognizes_math_specials() {
            self.consume_trailing_modifiers().await;
        }
        if allow_trailing_modifiers
            && self.cursor.splice_depth() == 0
            && let Sink::Full(fb) = &mut self.sink
        {
            fb.maybe_flush_item_boundary();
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

            let mod_spec: Option<(&'static ElementSpec, u16, bool)> = match kind {
                LexAtomKind::ControlWord | LexAtomKind::ControlChar => {
                    let cs = peek_text.strip_prefix('\\').unwrap_or(peek_text);
                    if let Some(fid) = frozen_elem {
                        self.registry
                            .element_by_id(fid)
                            .filter(|s| s.role == ElementRole::NucleusModifier)
                            .map(|s| (s, 0, true))
                    } else if self
                        .env
                        .lookup_symbol(cs)
                        .and_then(|sym| self.env.get_raw(NamespaceId::CONTROL_SEQ, sym))
                        .is_some()
                    {
                        None
                    } else {
                        self.registry
                            .resolve_control_seq(
                                cs,
                                self.cursor.lex_mode(),
                                self.env.pkg_order(),
                                self.env.active_pkgs(),
                            )
                            .filter(|(s, _)| s.role == ElementRole::NucleusModifier)
                            .map(|(s, idx)| (s, idx, false))
                    }
                }
                _ => {
                    let ch = peek_text.chars().next().unwrap_or('\0');
                    self.registry
                        .resolve_char(
                            ch,
                            self.cursor.lex_mode(),
                            self.env.pkg_order(),
                            self.env.active_pkgs(),
                        )
                        .filter(|(s, _)| s.role == ElementRole::NucleusModifier)
                        .map(|(s, idx)| (s, idx, false))
                }
            };

            let Some((spec, trig_idx, is_frozen)) = mod_spec else {
                break;
            };
            let site = TriggerSite {
                elem_id: spec.id,
                trigger_idx: trig_idx,
                span,
                frozen_builtin: is_frozen,
                alias_sym,
            };
            self.dispatch_element(spec, site).await;
        }
    }

    /// 4-Tier `Host::resolve_control_seq` (`§3.3`):
    /// 1. Frozen `@builtin@` token (`\let\alias=\prim`),
    /// 2. User `BindingEnv` (`\def`, `\newcommand`, `\let`, `\let\x=\undefined` tombstone),
    /// 3. Active `ElementRegistry` package priority (`ADDED_PRIORITY = -1` > `DEFAULT_PRIORITY = 5`),
    /// 4. Dynamic `autoload` package activation!
    async fn dispatch_control_sequence(
        &mut self,
        cs_name: &str,
        span: RelSpan,
        frozen_elem: Option<ElementId>,
        alias_sym: Option<SymbolId>,
    ) -> bool {
        // Tier 1: Frozen builtin primitive captured by `\let`:
        if let Some(fid) = frozen_elem
            && let Some(spec) = self.registry.element_by_id(fid)
        {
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

        // Tier 2: User `BindingEnv` lookup (records positive OR negative probe in `active_read_set`!):
        let sym = self.env.intern_symbol(cs_name);
        if let Some(BindingValue::ControlSeq(user_def)) = self
            .env
            .probe(NamespaceId::CONTROL_SEQ, sym, &mut self.active_read_set)
            .cloned()
        {
            if user_def.is_undefined_tombstone {
                let sp = self.eat_atom(RoleTag::CMD, SemTokClass::MacroCall);
                self.emit_strict_error(
                    ErrorId::UNDEFINED_CONTROL_SEQ,
                    format!("Undefined control sequence \\{cs_name}"),
                    sp,
                    sp.end(),
                );
                self.push_malformed_recovery(&format!("\\{cs_name}"), sp);
                return true;
            }
            if let Some(fid) = user_def.frozen_element
                && let Some(spec) = self.registry.element_by_id(fid)
            {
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
            if let Sink::Full(fb) = &mut self.sink {
                fb.record_symbol_ref(
                    NamespaceId::CONTROL_SEQ,
                    sym,
                    span.to_abs(self.cursor.scope_base()),
                    user_def.def_id,
                );
            }
            return self.expand_user_macro_call(cs_name, &user_def).await;
        }

        // Tier 3: Active package priority lookup:
        let mode = self.cursor.lex_mode();
        self.active_read_set.record_pkg_requirement(
            self.env.active_pkgs(),
            crate::parse::element::PkgMask::EMPTY,
        );
        if let Some((spec, trig_idx)) = self.registry.resolve_control_seq(
            cs_name,
            mode,
            self.env.pkg_order(),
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

        // Tier 4: Dynamic `autoload` trigger:
        if let Some(auto_pkg) = self.registry.find_autoload_package(
            cs_name,
            mode,
            self.env.autoload_pkgs(),
            self.env.active_pkgs(),
        ) {
            self.mark_node_flags(NodeFlags::HAS_ENV_WRITE);
            self.env
                .activate_package_dynamic(auto_pkg, &mut self.active_env_delta);
            if let Some((spec, trig_idx)) = self.registry.resolve_control_seq(
                cs_name,
                mode,
                self.env.pkg_order(),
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

        // Undefined control sequence:
        let sp = self.eat_atom(RoleTag::CMD, SemTokClass::MacroCall);
        self.emit_strict_error(
            ErrorId::UNDEFINED_CONTROL_SEQ,
            format!("Undefined control sequence \\{cs_name}"),
            sp,
            sp.end(),
        );
        self.push_malformed_recovery(&format!("\\{cs_name}"), sp);
        true
    }

    /// Expands a user macro invocation (`0..=9` arguments, optional `#1` `[default]`, and
    /// delimited `\def\x#1\stop` templates!), wrapping the entire consumed call + argument tokens
    /// in a single non-isolating `ElementId::MACRO_CALL` `SyntaxNode` (`§5.2`).
    async fn expand_user_macro_call(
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

        for p_idx in 0..def.arity {
            if p_idx == 0
                && let Some(default_toks) = &def.opt_default
            {
                self.skip_trivia();
                if self
                    .peek_atom(0)
                    .is_some_and(|p| p.kind == LexAtomKind::OpenBracket)
                {
                    let (arg_toks, sp) = self.read_bracket_macro_arg().await;
                    total_sp = total_sp.cover(sp);
                    args.push(arg_toks);
                } else {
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

        // Substitute `#1..#9` into `def.body`:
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
                        for a in arg {
                            preview.push_str(a.text.as_str());
                            expanded.push(a.clone());
                        }
                    }
                }
            }
        }
        let frame = SpliceFrame::from_virtual_atoms(expanded.into(), total_sp, def.def_id);
        self.push_splice(frame, Some(&preview))
    }

    async fn read_bracket_macro_arg(&mut self) -> (Vec<VirtualAtom>, RelSpan) {
        let open_sp = self.eat_atom(RoleTag::OPT_0, SemTokClass::Delimiter);
        let mut end_sp = open_sp;
        let mut out = Vec::new();
        let mut depth = 0u32;
        while let Some(p) = self.peek_raw_atom(0) {
            let kind = p.kind;
            let text = p.text.to_owned();
            let frozen = p.frozen_elem;
            let alias = p.alias_sym;
            if depth == 0 && kind == LexAtomKind::CloseBracket {
                let close_sp = self.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                end_sp = end_sp.cover(close_sp);
                break;
            }
            if kind == LexAtomKind::OpenBrace {
                depth += 1;
            } else if kind == LexAtomKind::CloseBrace {
                depth = depth.saturating_sub(1);
            }
            let sp = self.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Parameter);
            end_sp = end_sp.cover(sp);
            out.push(VirtualAtom {
                kind,
                text: CompactAtomText::from_str_slice(&text),
                origin_span: sp,
                frozen_elem: frozen,
                alias_sym: alias,
            });
        }
        (out, end_sp)
    }

    fn read_undelimited_macro_arg(
        &mut self,
        cs_name: &str,
        call_sp: RelSpan,
    ) -> Option<(Vec<VirtualAtom>, RelSpan)> {
        self.skip_trivia();
        let Some(peek) = self.peek_atom(0) else {
            self.mark_node_flags(NodeFlags::RECOVERED_AT_END);
            self.emit_strict_error(
                ErrorId::MISSING_ARG_FOR,
                format!("Missing argument for \\{cs_name}"),
                call_sp,
                self.cursor.last_rel_end(),
            );
            return None;
        };
        if peek.kind == LexAtomKind::CloseBrace {
            let sp = peek.span;
            self.emit_strict_error(
                ErrorId::EXTRA_CLOSE_LOOKING,
                format!("Extra close brace while looking for argument of \\{cs_name}"),
                sp,
                sp.end(),
            );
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

        // Braced `{ ... }` macro argument (outer braces stripped per TeX rule!):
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
        self.emit_strict_error(
            ErrorId::EXTRA_OPEN_MISSING_CLOSE,
            "Runaway argument? Missing close brace",
            total_sp,
            self.cursor.last_rel_end(),
        );
        None
    }

    fn read_delimited_macro_arg(
        &mut self,
        cs_name: &str,
        delim_str: &str,
        call_sp: RelSpan,
    ) -> Option<(Vec<VirtualAtom>, RelSpan)> {
        let mut out: Vec<VirtualAtom> = Vec::new();
        let mut total_sp = call_sp;
        let mut brace_depth = 0u32;
        while let Some(p) = self.peek_raw_atom(0) {
            if brace_depth == 0 && p.text == delim_str {
                let dsp = self.eat_raw_atom(RoleTag::SEP, SemTokClass::Delimiter);
                total_sp = total_sp.cover(dsp);
                // Strip outer braces if the entire delimited argument was a single `{...}` group!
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
            let kind = p.kind;
            let txt = p.text.to_owned();
            let frozen = p.frozen_elem;
            let alias = p.alias_sym;
            if kind == LexAtomKind::OpenBrace {
                brace_depth += 1;
            } else if kind == LexAtomKind::CloseBrace {
                if brace_depth == 0 {
                    // Hit enclosing `}` before finding `delim_str`!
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
        self.emit_strict_error(
            ErrorId::MISSING_ARG_FOR,
            format!("Use of \\{cs_name} doesn't match its definition (missing '{delim_str}')"),
            total_sp,
            self.cursor.last_rel_end(),
        );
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
                let item = self.build_styled_symbol_item(ch, class, sym_kind, sp);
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
                let node = Arc::new(SemanticNode::new(
                    sp.len,
                    SemanticKind::OpAtom {
                        large_ch: large,
                        small_ch: small,
                        label: None,
                        body: None,
                        limits,
                    },
                ));
                self.close_node(m, Some(&node));
                self.push_item(SemanticItem {
                    rel_src_start: sp.rel_start,
                    src_len: sp.len,
                    node,
                });
            }
            ElementDispatch::FastSpace { dim } => {
                let m = self.open_node(spec.id, RoleTag::ROOT, self.lex_mode());
                let sp = self.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
                let node = Arc::new(SemanticNode::new(sp.len, SemanticKind::Kern(dim)));
                self.close_node(m, Some(&node));
                self.push_item(SemanticItem {
                    rel_src_start: sp.rel_start,
                    src_len: sp.len,
                    node,
                });
            }
            ElementDispatch::FastStyleSwitch(mutation) => {
                let m = self.open_node(spec.id, RoleTag::ROOT, self.lex_mode());
                let sp = self.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
                self.push_style_switch(mutation, sp);
                self.close_node(m, None);
            }
            ElementDispatch::Sync(cb) => {
                if let Some(item) = cb(self, site) {
                    self.push_item(item);
                }
            }
            ElementDispatch::Stacked(cb) => {
                let calls = self.calls.clone();
                let maybe_item = calls.call_with(|out| cb(self, site, out)).await;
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
        if mode == LexMode::Text {
            let st = self.active_style();
            let node = Arc::new(SemanticNode::new(
                sp.len,
                SemanticKind::Sym {
                    raw_ch: ch,
                    styled_ch: ch,
                    font: if st.font == FontChoice::DefaultMath {
                        FontChoice::Roman
                    } else {
                        st.font
                    },
                    bold_mode: st.bold_mode,
                    in_text: true,
                    class: SemAtomClass::Ord,
                },
            ));
            self.push_item(SemanticItem {
                rel_src_start: sp.rel_start,
                src_len: sp.len,
                node,
            });
            return;
        }
        let (mapped_ch, ac, sym_kind) = classify_char(ch);
        let sem_cls = match ac {
            AtomClass::Ord => SemAtomClass::Ord,
            AtomClass::Op => SemAtomClass::Op,
            AtomClass::Bin => SemAtomClass::Bin,
            AtomClass::Rel => SemAtomClass::Rel,
            AtomClass::Open => SemAtomClass::Open,
            AtomClass::Close => SemAtomClass::Close,
            AtomClass::Punct => SemAtomClass::Punct,
            AtomClass::Inner => SemAtomClass::Inner,
        };
        let item = self.build_styled_symbol_item(mapped_ch, sem_cls, sym_kind, sp);
        self.push_item(item);
    }

    pub(crate) fn build_styled_symbol_item(
        &self,
        ch: char,
        class: SemAtomClass,
        sym_kind: SymKind,
        span: RelSpan,
    ) -> SemanticItem {
        let st = self.active_style();
        let var = font_choice_to_variant(st.font);
        let styled_ch = style_math_char(ch, sym_kind, var, st.bold_mode);
        SemanticItem {
            rel_src_start: span.rel_start,
            src_len: span.len,
            node: Arc::new(SemanticNode::new(
                span.len,
                SemanticKind::Sym {
                    raw_ch: ch,
                    styled_ch,
                    font: st.font,
                    bold_mode: st.bold_mode,
                    in_text: st.in_text,
                    class,
                },
            )),
        }
    }

    fn push_malformed_recovery(&mut self, label: &str, span: RelSpan) {
        if !self.sink.is_full() {
            return;
        }
        let node = Arc::new(SemanticNode::new(
            span.len,
            SemanticKind::Malformed {
                label: label.to_owned(),
            },
        ));
        self.push_item(SemanticItem {
            rel_src_start: span.rel_start,
            src_len: span.len,
            node,
        });
    }

    /// Replays or re-parses an existing leaf [`SyntaxChunk`] during container re-evaluation (`§5.3`).
    pub(in crate::parse::core) async fn eval_or_reuse_leaf_chunk(
        &mut self,
        chunk: &Arc<SyntaxChunk>,
        chunk_abs_start: u32,
        mode: LexMode,
    ) -> Vec<SemanticItem> {
        let chunk_len = chunk.summary.byte_len;
        let entry_style = self.active_style();

        // 1. Probe `ParseCache` (automatically rejects `HAS_CONTAINER_STATE` chunks!):
        let hit = self.cache.as_deref_mut().and_then(|cache| {
            cache.probe(
                chunk,
                mode,
                entry_style,
                self.logical_depth,
                &self.budget,
                self.env,
            )
        });

        if let Some(entry) = hit {
            self.budget.apply(&entry.cost);
            self.ir_reused = self.ir_reused.saturating_add(entry.sem_items.len() as u32);
            // Replay `ChunkEnvDelta` (`local_delta` + `global_delta`) into `self.env` (`Codex #4870410590`)!
            if let Some(delta) = &entry.env_delta {
                self.env.replay_chunk_delta(delta);
                self.active_env_delta
                    .local_delta
                    .merge_from(&delta.local_delta);
                self.active_env_delta
                    .global_delta
                    .merge_from(&delta.global_delta);
            }
            // Restore `exit_style` onto active `GroupFrame`:
            if let Some(grp) = self.groups.last_mut() {
                grp.mlist_level = entry.exit_style.math_level;
                grp.mlist_cramped = entry.exit_style.cramped;
                grp.non_script_pending = entry.exit_style.non_script_pending;
                grp.group_style = entry.exit_style;
            }
            if let Sink::Full(fb) = &mut self.sink {
                fb.append_reused_chunk(Arc::clone(chunk));
                for n in entry.rel_notices.iter() {
                    let shifted = n.shift_offset(chunk_abs_start);
                    if matches!(
                        shifted.source,
                        crate::parse::notice::NoticeSource::Strict { .. }
                    ) {
                        self.strict_errored = true;
                        if fb.env_at_first_error.is_none() {
                            fb.env_at_first_error = Some(self.env.clone());
                        }
                    }
                    fb.notices.push(shifted);
                }
            }
            let rel_base = chunk_abs_start.saturating_sub(self.cursor.scope_base());
            return entry
                .sem_items
                .iter()
                .map(|it| SemanticItem {
                    rel_src_start: it.rel_src_start.saturating_add(rel_base),
                    src_len: it.src_len,
                    node: Arc::clone(&it.node),
                })
                .collect();
        }

        // 2. Cache miss (or `HAS_CONTAINER_STATE` chunk): parse `rope[chunk_abs_start..chunk_abs_start + chunk_len]`!
        self.parse_and_memoize_slice(chunk_abs_start, chunk_len, mode)
            .await
    }

    pub(in crate::parse::core) async fn parse_and_memoize_slice(
        &mut self,
        slice_abs_start: u32,
        slice_len: u32,
        mode: LexMode,
    ) -> Vec<SemanticItem> {
        let entry_style = self.active_style();
        let entry_owner = self.env.owner_id;
        let entry_epoch = self.env.epoch;
        let saved_reads = std::mem::take(&mut self.active_read_set);
        let saved_delta = std::mem::take(&mut self.active_env_delta);
        let saved_exp = self.budget.used_expansions;
        let saved_steps = self.budget.work_steps;
        let saved_max_depth = self.max_observed_depth;
        self.max_observed_depth = self.logical_depth;

        let sub_cursor = CoreCursor::new(
            self.rope,
            slice_abs_start,
            slice_abs_start.saturating_add(slice_len),
            mode,
            None,
        );
        let parent_cursor = std::mem::replace(&mut self.cursor, sub_cursor);
        let notice_start_idx = match &self.sink {
            Sink::Batch(_) => 0,
            Sink::Full(fb) => fb.notices.len(),
        };
        let saved_entries_len = self.groups.last().map_or(0, |g| g.entries.len());

        while self.peek_atom(0).is_some() {
            if !self.step_one_item(true).await {
                break;
            }
        }
        self.skip_trivia();

        let parent_base = parent_cursor.scope_base();
        self.cursor = parent_cursor;

        let mut raw_items: Vec<SemanticItem> = if let Some(grp) = self.groups.last_mut() {
            grp.entries
                .drain(saved_entries_len..)
                .map(ListEntry::into_semantic_item)
                .collect()
        } else {
            Vec::new()
        };

        let exit_style = self.active_style();
        let chunk_reads = std::mem::replace(&mut self.active_read_set, saved_reads);
        let chunk_delta = std::mem::replace(&mut self.active_env_delta, saved_delta);
        self.active_read_set
            .merge_from_child(&chunk_reads, &self.active_env_delta.local_delta);
        self.active_env_delta
            .local_delta
            .merge_from(&chunk_delta.local_delta);
        self.active_env_delta
            .global_delta
            .merge_from(&chunk_delta.global_delta);

        let rel_depth = self.max_observed_depth.saturating_sub(self.logical_depth);
        self.max_observed_depth = saved_max_depth.max(self.max_observed_depth);
        let cost = BudgetCost {
            expansions: self.budget.used_expansions.saturating_sub(saved_exp),
            peak_buffer_bytes: slice_len,
            work_steps: self.budget.work_steps.saturating_sub(saved_steps),
        };

        // Flush green leaf chunk & populate `ParseCache` if `!HAS_CONTAINER_STATE`:
        if let Sink::Full(fb) = &mut self.sink
            && let Some(green_leaf) = fb.flush_chunk_boundary(&raw_items)
            && !green_leaf.flags().contains(NodeFlags::HAS_CONTAINER_STATE)
            && let Some(cache) = self.cache.as_deref_mut()
        {
            let rel_notices: Vec<Notice> = fb.notices[notice_start_idx..]
                .iter()
                .map(|n| {
                    let mut c = n.clone();
                    c.span.start = c.span.start.saturating_sub(slice_abs_start);
                    if let crate::parse::notice::NoticeSource::Strict { seq, strict_offset } =
                        c.source
                    {
                        c.source = crate::parse::notice::NoticeSource::Strict {
                            seq,
                            strict_offset: strict_offset.saturating_sub(slice_abs_start),
                        };
                    }
                    c
                })
                .collect();
            let env_delta_opt = (!chunk_delta.is_empty()).then(|| Arc::new(chunk_delta));
            cache.insert(
                mode,
                entry_style,
                ParseCacheEntry {
                    green: green_leaf,
                    sem_items: raw_items.clone().into(),
                    exit_style,
                    max_rel_depth: rel_depth,
                    cost,
                    read_set: chunk_reads,
                    env_delta: env_delta_opt,
                    rel_notices: rel_notices.into(),
                    rel_symbols: None,
                    verified_owner_id: entry_owner,
                    verified_epoch: entry_epoch,
                },
            );
        }

        let rel_shift = slice_abs_start.saturating_sub(parent_base);
        for it in &mut raw_items {
            it.rel_src_start = it.rel_src_start.saturating_add(rel_shift);
        }
        raw_items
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

fn font_choice_to_variant(fc: FontChoice) -> Option<Variant> {
    Some(match fc {
        FontChoice::DefaultMath => return None,
        FontChoice::Roman => Variant::Normal,
        FontChoice::Bold => Variant::Bold,
        FontChoice::Italic => Variant::Italic,
        FontChoice::BoldItalic => Variant::BoldItalic,
        FontChoice::Cal | FontChoice::ScriptFont => Variant::Script,
        FontChoice::BoldCal => Variant::BoldScript,
        FontChoice::Frak => Variant::Fraktur,
        FontChoice::BoldFrak => Variant::BoldFraktur,
        FontChoice::DoubleStruck => Variant::DoubleStruck,
        FontChoice::Sans => Variant::SansSerif,
        FontChoice::SansBold => Variant::SansSerifBold,
        FontChoice::SansItalic => Variant::SansSerifItalic,
        FontChoice::Mono => Variant::Monospace,
    })
}

#[inline]
fn empty_placeholder_at(rel_start: u32) -> SemanticItem {
    SemanticItem {
        rel_src_start: rel_start,
        src_len: 0,
        node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
    }
}

fn plain_tag_delim_item(ch: char) -> SemanticItem {
    let len = ch.len_utf8() as u32;
    let sym = SemanticItem {
        rel_src_start: 0,
        src_len: len,
        node: Arc::new(SemanticNode::new(
            len,
            SemanticKind::Sym {
                raw_ch: ch,
                styled_ch: ch,
                font: FontChoice::Roman,
                bold_mode: false,
                in_text: true,
                class: SemAtomClass::Ord,
            },
        )),
    };
    let row = Arc::new(SemanticNode::new(
        len,
        SemanticKind::Row {
            items: Arc::from([sym]),
            is_brace_scope: false,
            edit_zone: false,
        },
    ));
    SemanticItem {
        rel_src_start: 0,
        src_len: len,
        node: row,
    }
}

pub(crate) fn default_tagging_spec() -> TaggingSpec {
    TaggingSpec {
        form: TagFormSpec {
            left_source: "(".to_owned(),
            left: plain_tag_delim_item('('),
            right_source: ")".to_owned(),
            right: plain_tag_delim_item(')'),
            format: String::new(),
        },
        number_template: None,
        side_left: None,
    }
}

// ============================================================================
// Top-Level Batch (`Sink::Batch`) & Full (`Sink::Full`) Driver Entry Points
// ============================================================================

/// Cold one-shot batch parse (`Sink::Batch`, zero green-tree / LSP allocations!).
pub(crate) fn drive_batch(
    rope: &TextRope,
    registry: &ElementRegistry,
    env: &mut BindingEnv,
    math_level: MathLevel,
    pre_scanned: Option<Vec<LexAtom>>,
) -> Result<LoweredProgram, (ErrorId, String, u32)> {
    let calls = Calls::new();
    let entry_style = ScopeStyle::for_math_level(math_level);
    let cursor = CoreCursor::new(rope, 0, rope.byte_len(), LexMode::Math, pre_scanned);
    let mut batch_sink = BatchSink::default();

    let items = calls.run(async {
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
        host.groups
            .pop()
            .map_or_else(Vec::new, |mut g| g.finalize_items(registry))
    });

    if let Some(err) = batch_sink.first_error {
        return Err(err);
    }

    let root = Arc::new(SemanticNode::new(
        rope.byte_len(),
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: false,
            edit_zone: true,
        },
    ));
    Ok(LoweredProgram {
        root,
        equation: None,
        tagging: default_tagging_spec(),
        consumes_eq_counter: false,
    })
}

/// Cold full parse (`Sink::Full`, building $B = 32$ `SyntaxChunk` B-trees, `SymbolTable`,
/// `NodeSemanticIndex`, `Notice`s, `env_at_first_error`, and populating `ParseCache`!).
pub(crate) fn drive_full(
    rope: &TextRope,
    registry: &ElementRegistry,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
    math_level: MathLevel,
) -> ParsedFormula {
    let calls = Calls::new();
    let mut working_env = env_in.clone();
    let entry_style = ScopeStyle::for_math_level(math_level);
    let total_len = rope.byte_len();

    // Segment root parse into ~32-child slices or drive directly and flush leaf chunks into `ParseCache`:
    let cursor = CoreCursor::new(rope, 0, total_len, LexMode::Math, None);
    let mut builder = FullBuilder::new();

    let (items, ir_rebuilt, ir_reused) = calls.run(async {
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
            .pop()
            .map_or_else(Vec::new, |mut g| g.finalize_items(registry));
        let root_sem = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: final_items.clone().into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        if let Sink::Full(fb) = &mut host.sink {
            let _ = fb.close_node(root_marker, Some(&root_sem), &final_items, true);
        }
        (final_items, host.ir_rebuilt, host.ir_reused)
    });

    // Populate `ParseCache` with pure top-level leaf chunks when single-pass cold-parsed:
    let syntax_root = builder.take_root();
    seed_cache_with_pure_root_leaves(
        &syntax_root,
        &items,
        entry_style,
        env_in,
        &builder.notices,
        cache,
    );

    let root_sem = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: false,
            edit_zone: true,
        },
    ));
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
        program: LoweredProgram {
            root: root_sem,
            equation: None,
            tagging: default_tagging_spec(),
            consumes_eq_counter: false,
        },
        sem_index: Arc::new(builder.sem_index),
        symbols: Arc::new(builder.symbols),
        env_at_first_error: builder.env_at_first_error,
        env_after_recovered: working_env,
        notices: builder.notices.into(),
        stats,
    }
}

fn seed_cache_with_pure_root_leaves(
    syntax_root: &Arc<crate::parse::tree::SyntaxNode>,
    all_items: &[SemanticItem],
    entry_style: ScopeStyle,
    env_in: &BindingEnv,
    notices: &[Notice],
    cache: &mut ParseCache,
) {
    if syntax_root.flags.intersects(NodeFlags::IMPURE_SHAPE) || !notices.is_empty() {
        return;
    }
    // Only seed pure declaration-free, style-invariant leaf chunks (`exit_style == entry_style`)!
    let mut leaves = Vec::new();
    collect_all_leaf_chunks(&syntax_root.chunks, &mut leaves);
    let mut cur_byte = 0u32;
    for leaf in leaves {
        let clen = leaf.summary.byte_len;
        let cend = cur_byte + clen;
        let has_style_switch = all_items.iter().any(|it| {
            let s = it.rel_src_start;
            s >= cur_byte && s < cend && matches!(it.node.kind, SemanticKind::StyleChange { .. })
        });
        if !has_style_switch && !leaf.flags().intersects(NodeFlags::IMPURE_SHAPE) {
            let sub_items: Vec<SemanticItem> = all_items
                .iter()
                .filter(|it| {
                    let e = it.rel_src_start + it.src_len;
                    it.rel_src_start >= cur_byte && e <= cend && (clen > 0 || e == cur_byte)
                })
                .map(|it| SemanticItem {
                    rel_src_start: it.rel_src_start.saturating_sub(cur_byte),
                    src_len: it.src_len,
                    node: Arc::clone(&it.node),
                })
                .collect();
            let mut rs = CompactReadSet::new();
            rs.record_pkg_requirement(env_in.active_pkgs(), crate::parse::element::PkgMask::EMPTY);
            // Only cache chunks free of user control-sequence calls (guaranteed zero untracked macro probes!):
            let has_cs_call = chunk_has_control_words(&leaf);
            if !has_cs_call {
                cache.insert(
                    syntax_root.entry_mode,
                    entry_style,
                    ParseCacheEntry {
                        green: leaf,
                        sem_items: sub_items.into(),
                        exit_style: entry_style,
                        max_rel_depth: 4,
                        cost: BudgetCost::default(),
                        read_set: rs,
                        env_delta: None,
                        rel_notices: Arc::from(&[][..]),
                        rel_symbols: None,
                        verified_owner_id: env_in.owner_id,
                        verified_epoch: env_in.epoch,
                    },
                );
            }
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
            crate::parse::tree::ChunkPayload::Leaf(_) => out.push(cur),
            crate::parse::tree::ChunkPayload::Internal { children, .. } => {
                for c in children.iter().rev() {
                    stack.push(Arc::clone(c));
                }
            }
        }
    }
}

fn chunk_has_control_words(chunk: &SyntaxChunk) -> bool {
    let crate::parse::tree::ChunkPayload::Leaf(kids) = &chunk.payload else {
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
                    if let crate::parse::tree::ChunkPayload::Leaf(sub) = &n.chunks.payload {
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
