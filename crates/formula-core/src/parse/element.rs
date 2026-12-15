//! Self-contained stateless `ElementSpec` hook contract, $O(1)$ compile-time indexed
//! `ElementRegistry`, and TeX/MathJax [`GrammarHooks`] (`INV-1`, `INV-3`, `INV-6`, `INV-8`).
//!
//! Architectural boundary (`§3.1, §7.1`):
//! - `parse::core` is 100% syntax-agnostic (zero references to `crate::symbols`, `crate::variants`,
//!   `SemanticKind`, or TeX error messages).
//! - All syntax-level leaf construction, default character classification, fraction split
//!   finalization, and diagnostic wording live outside `parse::core` via [`GrammarHooks`] and
//!   [`ElementSpec`] callbacks.

use std::fmt;
use std::sync::Arc;

use crate::ir::{EmUnit, PaintToken};
use crate::parse::core::{OpaqueScanFailure, OpaqueScanRule, ScopeStyle};
use crate::semantic::{
    ColPlacement, FontChoice, MathLevel, SemAtomClass, SemDim, SemLimits, SemanticItem,
    SemanticKind, SemanticNode, TagFormSpec, TaggingSpec,
};
use crate::symbols::{AtomClass, Kind as SymKind, classify_char, styled as style_math_char};
use crate::variants::Variant;

use super::host::Host;
use super::notice::{ErrorId, Fix, Notice, NoticeLevel, NoticeSource, RelSpan, TextEdit, TextSpan};
use super::symbol::{NamespaceId, SymbolId};
use super::tree::{LoweredProgram, SyntaxNode};

/// Unique compile-time identifier of an [`ElementSpec`] (`0` = synthetic container / root).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ElementId(pub(crate) u16);

impl ElementId {
    pub(crate) const ROOT: Self = Self(0);
    pub(crate) const IMPLICIT_CHAR: Self = Self(1);
    pub(crate) const MACRO_CALL: Self = Self(2);
    pub(crate) const ENV_ROW: Self = Self(3);
    pub(crate) const ENV_CELL: Self = Self(4);
    pub(crate) const MALFORMED: Self = Self(5);
    /// First user/package syntax element ID (`>= 16`).
    pub(crate) const FIRST_REGISTERED: u16 = 16;
}

/// Child slot or token role tag within an enclosing [`SyntaxNode`].
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct RoleTag(pub(crate) u8);

impl RoleTag {
    pub(crate) const ROOT: Self = Self(0);
    pub(crate) const CMD: Self = Self(1);
    pub(crate) const OPEN: Self = Self(2);
    pub(crate) const CLOSE: Self = Self(3);
    pub(crate) const ARG_0: Self = Self(4);
    pub(crate) const ARG_1: Self = Self(5);
    pub(crate) const ARG_2: Self = Self(6);
    pub(crate) const OPT_0: Self = Self(7);
    pub(crate) const OPT_1: Self = Self(8);
    pub(crate) const SEP: Self = Self(9);
    pub(crate) const BODY: Self = Self(10);
    pub(crate) const TRIVIA: Self = Self(11);
}

/// Package identifier (`0..64`, fitting in [`PkgMask`]).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct PkgId(pub(crate) u8);

impl PkgId {
    pub(crate) const BASE: Self = Self(0);

    #[inline]
    pub(crate) const fn bit(self) -> PkgMask {
        debug_assert!(self.0 < 64);
        PkgMask(1u64 << self.0)
    }
}

/// Bitmask of active TeX / MathJax packages (`u64` covers all built-in packages in $O(1)$).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct PkgMask(pub(crate) u64);

impl PkgMask {
    pub(crate) const EMPTY: Self = Self(0);
    pub(crate) const BASE_ONLY: Self = PkgId::BASE.bit();

    #[inline]
    pub(crate) const fn contains(self, pkg: PkgId) -> bool {
        (self.0 & pkg.bit().0) != 0
    }

    #[inline]
    pub(crate) const fn insert(&mut self, pkg: PkgId) {
        self.0 |= pkg.bit().0;
    }

    #[inline]
    pub(crate) const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Scanner and parser mode governing character classification and command eligibility.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum LexMode {
    #[default]
    Math = 0,
    Text = 1,
    Preamble = 2,
    Dimen = 3,
    LabelIdent = 4,
    ColorSpec = 5,
    /// Internal package expansion mode where `@` is treated as a control-word letter.
    InternalAtLetter = 6,
}

impl LexMode {
    #[inline]
    pub(crate) const fn recognizes_math_specials(self) -> bool {
        matches!(self, Self::Math | Self::InternalAtLetter)
    }

    #[inline]
    pub(crate) const fn bit(self) -> ModeMask {
        ModeMask(1u8 << (self as u8))
    }
}

/// Bitmask of [`LexMode`]s in which an [`ElementSpec`] is eligible to trigger.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct ModeMask(pub(crate) u8);

impl ModeMask {
    pub(crate) const MATH: Self = LexMode::Math.bit();
    pub(crate) const TEXT: Self = LexMode::Text.bit();
    pub(crate) const MATH_AND_TEXT: Self =
        Self(LexMode::Math.bit().0 | LexMode::Text.bit().0 | LexMode::InternalAtLetter.bit().0);
    pub(crate) const ALL: Self = Self(0xFF);

    #[inline]
    pub(crate) const fn allows(self, mode: LexMode) -> bool {
        (self.0 & mode.bit().0) != 0
    }
}

/// Four exact TeX math-list algebraic roles (`tex.web` §§1181–1186, *The TeXbook* Ch. 17).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ElementRole {
    /// Produces a math/text list item.
    Atom = 0,
    /// Modifies the preceding math-list atom (`prev: Option<AtomEntry>`), looking past non-atom
    /// `StyleSwitch` markers, or synthesizes an empty nucleus if none exists in the current segment.
    NucleusModifier = 1,
    /// Mutates active style state in Two-Tier scoping (`mlist` `style_node` vs group-scoped declaration).
    ScopeSwitch = 2,
    /// Partitions the enclosing `GroupFrame` `mlist` at the split point (at most one per group).
    GroupSplit = 3,
}

/// Surface trigger pattern binding a token or environment name to an [`ElementSpec`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum TriggerPattern {
    /// Control sequence name without leading backslash (`"frac"`, `"alpha"`, `","`, `"\\"`).
    ControlSeq(&'static str),
    /// Active / special character (`'{'`, `'^'`, `'_'`, `'\''`, `'~'`, `'&'`).
    Char(char),
    /// Environment name (`"align"`, `"array"`, `"matrix"`).
    Environment(&'static str),
}

/// Concrete trigger occurrence passed to an [`ElementDispatch`] callback.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct TriggerSite {
    pub(crate) elem_id: ElementId,
    pub(crate) trigger_idx: u16,
    pub(crate) span: RelSpan,
    pub(crate) frozen_builtin: bool,
    pub(crate) alias_sym: Option<SymbolId>,
}

impl TriggerSite {
    /// Formats the surface command or character name as written by the user (preserving `\alias` on `\let`).
    pub(crate) fn display_name(&self, spec: &ElementSpec, host: &Host<'_, '_>) -> String {
        if let Some(sym) = self.alias_sym {
            let name = host.resolve_symbol_arc(sym);
            return format!("\\{name}");
        }
        match spec.triggers.get(self.trigger_idx as usize).copied() {
            Some(TriggerPattern::ControlSeq(cs)) => format!("\\{cs}"),
            Some(TriggerPattern::Char(ch)) => ch.to_string(),
            Some(TriggerPattern::Environment(env)) => env.to_owned(),
            None => format!("\\{}", spec.debug_name),
        }
    }
}

/// Syntax-agnostic Dyck delimiter contribution declared on [`ElementAlgebra`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum DyckContribution {
    #[default]
    Neutral,
    OpenBrace,
    CloseBrace,
    OpenCustom(u16),
    CloseCustom(u16),
    /// Reads a braced `{name}` argument to produce `GroupOpenTag::Named(kind, sym)`.
    OpenNamed(u16),
    /// Reads a braced `{name}` argument to produce closing `GroupOpenTag::Named(kind, sym)`.
    CloseNamed(u16),
}

/// Depth-0 barrier mask used by `parse_group_until` and incremental `evaluate_dirty_algebra`.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct BarrierMask(pub(crate) u8);

impl BarrierMask {
    pub(crate) const NONE: Self = Self(0);
    pub(crate) const CELL_AMP: Self = Self(1 << 0);
    pub(crate) const ROW_BRK: Self = Self(1 << 1);
    pub(crate) const MIDDLE: Self = Self(1 << 2);
    pub(crate) const OF: Self = Self(1 << 3);
    pub(crate) const OVER_SPLIT: Self = Self(1 << 4);
    pub(crate) const INTERTEXT: Self = Self(1 << 5);
    pub(crate) const END_ENV: Self = Self(1 << 6);
    pub(crate) const TABLE_HLINE: Self = Self(1 << 7);

    #[inline]
    pub(crate) const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub(crate) const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub(crate) const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

/// Structural body topology of an [`ElementSpec`] for incremental B-tree recombination.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum BodyStructure {
    #[default]
    Inline,
    Sequence,
    Grid {
        cell_sep: BarrierMask,
        row_sep: BarrierMask,
    },
}

/// Syntax-agnostic raw-token argument scan rule declared on [`ElementAlgebra`] (`§5.2`),
/// advancing `evaluate_dirty_algebra` past raw tokens that could swallow `{` or `}` delimiters
/// while preserving `DyckSummary::neutral()` on well-formed definitions for `ParseCache` reuse.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum RawArgScanRule {
    /// Consumes `1` target token, raw parameter tokens up to `{`, and one balanced `{...}` body;
    /// marks `DyckSummary::crossed()` if `slice_end` is reached before the body closes.
    HeadParamsAndBracedBody,
    /// Consumes `1` target token, optional `'='`, and `1` raw RHS token;
    /// marks `DyckSummary::crossed()` if `slice_end` is reached before the RHS token is consumed.
    AliasAssignment,
}

/// Static algebraic properties of an [`ElementSpec`] read by `dyck.rs` and `incremental.rs`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct ElementAlgebra {
    pub(crate) dyck: DyckContribution,
    pub(crate) barrier: BarrierMask,
    pub(crate) body: BodyStructure,
    pub(crate) mutates_env: bool,
    pub(crate) mutates_container_state: bool,
    pub(crate) opaque_lex: bool,
    pub(crate) opaque_rule: Option<OpaqueScanRule>,
    pub(crate) raw_arg_rule: Option<RawArgScanRule>,
    pub(crate) peek_lookahead: bool,
}

impl ElementAlgebra {
    pub(crate) const PURE_ATOM: Self = Self {
        dyck: DyckContribution::Neutral,
        barrier: BarrierMask::NONE,
        body: BodyStructure::Inline,
        mutates_env: false,
        mutates_container_state: false,
        opaque_lex: false,
        opaque_rule: None,
        raw_arg_rule: None,
        peek_lookahead: false,
    };
}

/// Declarative argument slot schema driving error recovery, LSP completion, snippets, and call help.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SlotKind {
    MandMath,
    OptBracket,
    MandBraceText,
    DelimToken,
    Dimen,
    KeyVal,
    Preamble,
    SymbolDef(NamespaceId),
    SymbolRef(NamespaceId),
}

/// Single parameter slot descriptor in [`ElementSpec::slots`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SlotSpec {
    pub(crate) role: RoleTag,
    pub(crate) name: &'static str,
    pub(crate) kind: SlotKind,
    pub(crate) optional: bool,
}

/// Static documentation metadata attached to an [`ElementSpec`] for LSP hover and completion.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ElementDoc {
    pub(crate) signature: &'static str,
    pub(crate) summary: &'static str,
}

impl ElementDoc {
    pub(crate) const EMPTY: Self = Self {
        signature: "",
        summary: "",
    };
}

/// Semantic token classification recorded on green [`super::tree::SyntaxToken`]s for LSP highlighting.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum SemTokClass {
    #[default]
    Plain = 0,
    BuiltinCommand = 1,
    MacroCall = 2,
    MacroDef = 3,
    Environment = 4,
    Delimiter = 5,
    Operator = 6,
    Number = 7,
    Comment = 8,
    Label = 9,
    ColorName = 10,
    Parameter = 11,
    Verbatim = 12,
}

/// Two-tier TeX / e-TeX style mutation applied via `host.push_style_switch` or `FastStyleSwitch`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum StyleMutation {
    MathStyle {
        level: MathLevel,
        cramped: Option<bool>,
    },
    NonScript,
    Font(FontChoice),
    BoldMode(bool),
    SizeScale(EmUnit),
    Ink(PaintToken),
}

/// Finalizer callback turning `(num_items, den_items, &GroupSplitRecord, size_scale, ink)`
/// into a lowered `SemanticItem` at group or segment exit (lives outside `parse::core`!).
pub(crate) type SplitFinalizer = fn(
    Vec<SemanticItem>,
    Vec<SemanticItem>,
    &GroupSplitRecord,
    Option<EmUnit>,
    Option<PaintToken>,
) -> SemanticItem;

/// Generalized infix split record passed to `host.record_group_split(...)`.
#[derive(Copy, Clone)]
pub(crate) struct GroupSplitRecord {
    pub(crate) elem_id: ElementId,
    pub(crate) span: RelSpan,
    pub(crate) rule_thickness: Option<SemDim>,
    pub(crate) open_delim: Option<char>,
    pub(crate) close_delim: Option<char>,
    pub(crate) finalize: SplitFinalizer,
}

impl fmt::Debug for GroupSplitRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GroupSplitRecord")
            .field("elem_id", &self.elem_id)
            .field("span", &self.span)
            .field("rule_thickness", &self.rule_thickness)
            .field("open_delim", &self.open_delim)
            .field("close_delim", &self.close_delim)
            .finish()
    }
}

/// Standard TeX infix fraction finalizer (`\over`, `\atop`, `\choose`, `\*withdelims`) living
/// outside `parse::core` (`Claude #4872751365`).
pub(crate) fn tex_fraction_split_finalizer(
    mut num_items: Vec<SemanticItem>,
    mut den_items: Vec<SemanticItem>,
    rec: &GroupSplitRecord,
    size_factor: Option<EmUnit>,
    frac_ink: Option<PaintToken>,
) -> SemanticItem {
    let start_rel = num_items.first().map_or(rec.span.rel_start, |f| {
        f.rel_src_start.min(rec.span.rel_start)
    });
    let end_rel = den_items.last().map_or(rec.span.end(), |l| {
        (l.rel_src_start + l.src_len).max(rec.span.end())
    });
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
        .map_or(rec.span.end(), |f| f.rel_src_start);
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
                num_align: ColPlacement::Mid,
                den_align: ColPlacement::Mid,
                nice: false,
            },
        )),
    }
}

/// Hot-path inline table dispatch + single-compiled (`1x` WASM codegen) sync/async element callbacks.
#[derive(Copy, Clone)]
pub(crate) enum ElementDispatch {
    FastSymbol {
        ch: char,
        class: SemAtomClass,
        sym_kind: SymKind,
    },
    FastLargeOp {
        large: Option<char>,
        small: Option<char>,
        limits: SemLimits,
    },
    FastSpace {
        dim: SemDim,
    },
    FastStyleSwitch(StyleMutation),
    /// Synchronous leaf callback (compiled ONCE; zero `stack::Calls` frame needed).
    Sync(fn(&mut Host<'_, '_>, TriggerSite) -> Option<SemanticItem>),
    /// Straight-line `async` callback compiled ONCE and executed on `src/stack.rs` `Calls` arena!
    Stacked(
        for<'p, 'a, 's> fn(
            &'p mut Host<'a, 's>,
            TriggerSite,
            crate::stack::Out<Option<SemanticItem>>,
        ) -> crate::stack::Frame<'p>,
    ),
}

/// Wraps a straight-line `async fn(&mut Host<'_, '_>, TriggerSite) -> Option<SemanticItem>`
/// into an Arena-allocated [`ElementDispatch::Stacked`] callback (`O(1)` machine stack, `0` heap `Box`).
#[allow(unused_macros)]
macro_rules! stacked_element {
    ($async_fn:path) => {{
        fn __stacked_entry<'p, 'a, 's>(
            host: &'p mut $crate::parse::host::Host<'a, 's>,
            site: $crate::parse::element::TriggerSite,
            out: $crate::stack::Out<Option<$crate::semantic::SemanticItem>>,
        ) -> $crate::stack::Frame<'p> {
            let calls = host.calls();
            calls.frame(|| async move {
                out.set($async_fn(host, site).await);
            })
        }
        $crate::parse::element::ElementDispatch::Stacked(__stacked_entry)
    }};
}
#[allow(unused_imports)]
pub(crate) use stacked_element;

impl fmt::Debug for ElementDispatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FastSymbol {
                ch,
                class,
                sym_kind,
            } => f
                .debug_struct("FastSymbol")
                .field("ch", ch)
                .field("class", class)
                .field("sym_kind", sym_kind)
                .finish(),
            Self::FastLargeOp {
                large,
                small,
                limits,
            } => f
                .debug_struct("FastLargeOp")
                .field("large", large)
                .field("small", small)
                .field("limits", limits)
                .finish(),
            Self::FastSpace { dim } => f.debug_struct("FastSpace").field("dim", dim).finish(),
            Self::FastStyleSwitch(m) => f.debug_tuple("FastStyleSwitch").field(m).finish(),
            Self::Sync(_) => f.write_str("ElementDispatch::Sync(..)"),
            Self::Stacked(_) => f.write_str("ElementDispatch::Stacked(..)"),
        }
    }
}

pub(crate) type LspHoverHook = fn(&SyntaxNode, TextSpan) -> Option<String>;
pub(crate) type LspActionsHook = fn(&SyntaxNode, TextSpan) -> Vec<Fix>;
pub(crate) type LspLinkedSpansHook = fn(&SyntaxNode, u32) -> Option<(TextSpan, TextSpan)>;
pub(crate) type LspFormatHook = fn(&SyntaxNode, u32) -> Vec<TextEdit>;

/// Optional element-specific LSP enrichment callbacks (`None` falls back to generic `SlotSpec` LSP).
#[derive(Copy, Clone, Default)]
pub(crate) struct ElementLspHooks {
    pub(crate) on_hover: Option<LspHoverHook>,
    pub(crate) on_actions: Option<LspActionsHook>,
    pub(crate) on_linked_spans: Option<LspLinkedSpansHook>,
    pub(crate) on_format: Option<LspFormatHook>,
}

impl ElementLspHooks {
    pub(crate) const NONE: Self = Self {
        on_hover: None,
        on_actions: None,
        on_linked_spans: None,
        on_format: None,
    };
}

impl fmt::Debug for ElementLspHooks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ElementLspHooks")
            .field("has_on_hover", &self.on_hover.is_some())
            .field("has_on_actions", &self.on_actions.is_some())
            .field("has_on_linked_spans", &self.on_linked_spans.is_some())
            .field("has_on_format", &self.on_format.is_some())
            .finish()
    }
}

/// Complete static descriptor of a self-contained grammatical element.
pub(crate) struct ElementSpec {
    pub(crate) id: ElementId,
    pub(crate) debug_name: &'static str,
    pub(crate) package: PkgId,
    pub(crate) triggers: &'static [TriggerPattern],
    pub(crate) active_modes: ModeMask,
    pub(crate) role: ElementRole,
    pub(crate) algebra: ElementAlgebra,
    pub(crate) slots: &'static [SlotSpec],
    pub(crate) doc: ElementDoc,
    pub(crate) dispatch: ElementDispatch,
    pub(crate) finalize_split: Option<SplitFinalizer>,
    pub(crate) lsp: ElementLspHooks,
}

impl fmt::Debug for ElementSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ElementSpec")
            .field("id", &self.id)
            .field("debug_name", &self.debug_name)
            .field("package", &self.package)
            .field("role", &self.role)
            .field("algebra", &self.algebra)
            .finish()
    }
}

/// Static package descriptor grouping a slice of [`ElementSpec`]s.
#[derive(Copy, Clone, Debug)]
pub(crate) struct PackageSpec {
    pub(crate) id: PkgId,
    pub(crate) name: &'static str,
    pub(crate) default_priority: i16,
    pub(crate) dependencies: &'static [PkgId],
    pub(crate) elements: &'static [&'static ElementSpec],
}

// ============================================================================
// Grammar Hooks Table (Keeps `parse::core` 100% Free of TeX / IR / Symbol Leaks!)
// ============================================================================

pub(crate) type MiddleStyleTransitionFn = fn(
    Option<MathLevel>,
    Option<bool>,
    Option<EmUnit>,
    Option<PaintToken>,
    u32,
) -> Option<SemanticItem>;

pub(crate) type FormatOpaqueErrorFn =
    fn(OpaqueScanFailure, &str, u32) -> (ErrorId, String, RelSpan, u32, Notice);

pub(crate) type FinalizeRootProgramFn = for<'p, 'a, 's> fn(
    &'p mut Host<'a, 's>,
    u32,
    &'p [SemanticItem],
    crate::stack::Out<LoweredProgram>,
) -> crate::stack::Frame<'p>;

macro_rules! stacked_root_finalizer {
    ($async_fn:path) => {{
        fn __stacked_finalize<'p, 'a, 's>(
            host: &'p mut $crate::parse::host::Host<'a, 's>,
            total_len: u32,
            items: &'p [$crate::semantic::SemanticItem],
            out: $crate::stack::Out<$crate::parse::tree::LoweredProgram>,
        ) -> $crate::stack::Frame<'p> {
            let calls = host.calls();
            calls.frame(|| async move {
                out.set($async_fn(host, total_len, items).await);
            })
        }
        __stacked_finalize
    }};
}
#[allow(unused_imports)]
pub(crate) use stacked_root_finalizer;

/// Action returned by `GrammarHooks::on_named_close` when a `DyckContribution::CloseNamed`
/// closer is encountered inside a named container.
#[derive(Clone, Debug)]
pub(crate) enum NamedCloseAction {
    /// Normal named closer consumed with its interned symbol, raw trimmed name, and span.
    Close {
        actual_sym: SymbolId,
        actual_name: String,
        span: RelSpan,
    },
    /// Closer expanded a macro / user-environment close splice onto `CoreCursor`; continue parsing.
    Expanded,
    /// Closer emitted a syntax/argument error and consumed its malformed tokens; recover/abort.
    Errored(RelSpan),
}

pub(crate) type OnNamedCloseFn = fn(&mut Host<'_, '_>, u16, bool) -> NamedCloseAction;

/// Grammar-level leaf builders and diagnostic hooks passed to `parse::core` via [`ElementRegistry`].
#[derive(Copy, Clone)]
pub(crate) struct GrammarHooks {
    pub(crate) build_default_char: fn(char, LexMode, ScopeStyle, RelSpan) -> SemanticItem,
    pub(crate) build_styled_symbol:
        fn(char, SemAtomClass, SymKind, ScopeStyle, RelSpan) -> SemanticItem,
    pub(crate) build_large_op: fn(Option<char>, Option<char>, SemLimits, RelSpan) -> SemanticItem,
    pub(crate) build_space: fn(SemDim, RelSpan) -> SemanticItem,
    pub(crate) build_word_space: fn(bool, RelSpan) -> SemanticItem,
    pub(crate) build_style_item: fn(StyleMutation, RelSpan) -> Option<SemanticItem>,
    pub(crate) build_style_seed:
        fn(Option<EmUnit>, Option<PaintToken>, RelSpan) -> Option<SemanticItem>,
    pub(crate) build_middle_style_transition: MiddleStyleTransitionFn,
    pub(crate) attach_open_prime: fn(SemanticItem, SemanticItem) -> SemanticItem,
    pub(crate) empty_placeholder: fn(u32) -> SemanticItem,
    pub(crate) malformed_recovery: fn(&str, RelSpan) -> SemanticItem,
    pub(crate) wrap_brace_group_row: fn(u32, Vec<SemanticItem>) -> Arc<SemanticNode>,
    pub(crate) wrap_root_row: fn(u32, Vec<SemanticItem>) -> Arc<SemanticNode>,
    pub(crate) finalize_root_program: FinalizeRootProgramFn,
    pub(crate) extract_root_items: fn(&SemanticNode) -> Option<&[SemanticItem]>,
    pub(crate) format_opaque_error: FormatOpaqueErrorFn,
    pub(crate) on_named_close: OnNamedCloseFn,
    pub(crate) on_stray_close_brace: fn(&mut Host<'_, '_>, RelSpan),
    pub(crate) on_extra_close_for_arg: fn(&mut Host<'_, '_>, &str, RelSpan),
    pub(crate) on_unhandled_cell_sep: fn(&mut Host<'_, '_>, RelSpan),
    pub(crate) on_undefined_control_seq: fn(&mut Host<'_, '_>, &str, RelSpan),
    pub(crate) on_wrong_mode_control_seq: fn(&mut Host<'_, '_>, &str, LexMode, RelSpan),
    pub(crate) on_ambiguous_group_split: fn(&mut Host<'_, '_>, &str, RelSpan),
    pub(crate) on_missing_brace_field: fn(&mut Host<'_, '_>, &str, RelSpan),
    pub(crate) on_nesting_budget_exceeded: fn(&mut Host<'_, '_>, RelSpan),
    pub(crate) on_macro_budget_exceeded: fn(&mut Host<'_, '_>, RelSpan),
    pub(crate) on_env_budget_exceeded: fn(&mut Host<'_, '_>, RelSpan),
    pub(crate) on_buffer_budget_exceeded: fn(&mut Host<'_, '_>, RelSpan),
    pub(crate) on_macro_prefix_mismatch: fn(&mut Host<'_, '_>, &str, RelSpan, u32),
    pub(crate) on_delimited_arg_mismatch: fn(&mut Host<'_, '_>, &str, &str, RelSpan, u32),
    pub(crate) on_missing_macro_arg: fn(&mut Host<'_, '_>, &str, RelSpan, u32),
    pub(crate) on_runaway_macro_arg: fn(&mut Host<'_, '_>, RelSpan, u32),
    pub(crate) on_unclosed_opt_macro_arg: fn(&mut Host<'_, '_>, &str, RelSpan, u32),
    pub(crate) on_extra_close_in_opt_arg: fn(&mut Host<'_, '_>, RelSpan),
    pub(crate) on_illegal_macro_param: fn(&mut Host<'_, '_>, RelSpan, u32),
}

impl fmt::Debug for GrammarHooks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GrammarHooks(..)")
    }
}

impl GrammarHooks {
    pub(crate) const TEX_DEFAULT: Self = Self {
        build_default_char: tex_build_default_char,
        build_styled_symbol: tex_build_styled_symbol,
        build_large_op: tex_build_large_op,
        build_space: tex_build_space,
        build_word_space: tex_build_word_space,
        build_style_item: tex_build_style_item,
        build_style_seed: tex_build_style_seed,
        build_middle_style_transition: tex_build_middle_style_transition,
        attach_open_prime: tex_attach_open_prime,
        empty_placeholder: tex_empty_placeholder,
        malformed_recovery: tex_malformed_recovery,
        wrap_brace_group_row: tex_wrap_brace_group_row,
        wrap_root_row: tex_wrap_root_row,
        finalize_root_program: stacked_root_finalizer!(tex_default_finalize_root_program),
        extract_root_items: tex_extract_root_items,
        format_opaque_error: tex_format_opaque_error,
        on_named_close: tex_default_on_named_close,
        on_stray_close_brace: tex_on_stray_close_brace,
        on_extra_close_for_arg: tex_on_extra_close_for_arg,
        on_unhandled_cell_sep: tex_on_unhandled_cell_sep,
        on_undefined_control_seq: tex_on_undefined_control_seq,
        on_wrong_mode_control_seq: tex_on_wrong_mode_control_seq,
        on_ambiguous_group_split: tex_on_ambiguous_group_split,
        on_missing_brace_field: tex_on_missing_brace_field,
        on_nesting_budget_exceeded: tex_on_nesting_budget_exceeded,
        on_macro_budget_exceeded: tex_on_macro_budget_exceeded,
        on_env_budget_exceeded: tex_on_env_budget_exceeded,
        on_buffer_budget_exceeded: tex_on_buffer_budget_exceeded,
        on_macro_prefix_mismatch: tex_on_macro_prefix_mismatch,
        on_delimited_arg_mismatch: tex_on_delimited_arg_mismatch,
        on_missing_macro_arg: tex_on_missing_macro_arg,
        on_runaway_macro_arg: tex_on_runaway_macro_arg,
        on_unclosed_opt_macro_arg: tex_on_unclosed_opt_macro_arg,
        on_extra_close_in_opt_arg: tex_on_extra_close_in_opt_arg,
        on_illegal_macro_param: tex_on_illegal_macro_param,
    };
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

pub(crate) fn build_text_mode_sym(ch: char, st_font: FontChoice, sp: RelSpan) -> SemanticItem {
    if ch == '\u{00A0}' {
        return SemanticItem {
            rel_src_start: sp.rel_start,
            src_len: sp.len,
            node: Arc::new(SemanticNode::new(
                sp.len,
                SemanticKind::WordSpace { breakable: false },
            )),
        };
    }
    if ch == ' ' {
        return SemanticItem {
            rel_src_start: sp.rel_start,
            src_len: sp.len,
            node: Arc::new(SemanticNode::new(
                sp.len,
                SemanticKind::WordSpace { breakable: true },
            )),
        };
    }
    let font = if st_font == FontChoice::DefaultMath {
        FontChoice::Roman
    } else {
        st_font
    };
    let styled_ch = match font_choice_to_variant(font) {
        Some(v) if v != Variant::Normal => crate::variants::styled(ch, v),
        _ => ch,
    };
    SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node: Arc::new(SemanticNode::new(
            sp.len,
            SemanticKind::Sym {
                raw_ch: ch,
                styled_ch,
                font,
                bold_mode: false,
                in_text: true,
                class: SemAtomClass::Ord,
            },
        )),
    }
}

fn tex_build_styled_symbol(
    ch: char,
    class: SemAtomClass,
    sym_kind: SymKind,
    st: ScopeStyle,
    span: RelSpan,
) -> SemanticItem {
    if st.in_text {
        return build_text_mode_sym(ch, st.font, span);
    }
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
                in_text: false,
                class,
            },
        )),
    }
}

fn tex_build_word_space(breakable: bool, sp: RelSpan) -> SemanticItem {
    SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node: Arc::new(SemanticNode::new(
            sp.len,
            SemanticKind::WordSpace { breakable },
        )),
    }
}

fn tex_build_default_char(ch: char, mode: LexMode, st: ScopeStyle, sp: RelSpan) -> SemanticItem {
    if mode == LexMode::Text {
        if ch == '\u{00A0}' {
            return tex_build_word_space(false, sp);
        }
        if ch == ' ' {
            return tex_build_word_space(true, sp);
        }
        return build_text_mode_sym(ch, st.font, sp);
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
    tex_build_styled_symbol(mapped_ch, sem_cls, sym_kind, st, sp)
}

fn tex_build_large_op(
    large: Option<char>,
    small: Option<char>,
    limits: SemLimits,
    sp: RelSpan,
) -> SemanticItem {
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
    SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node,
    }
}

fn tex_build_space(dim: SemDim, sp: RelSpan) -> SemanticItem {
    let node = Arc::new(SemanticNode::new(sp.len, SemanticKind::Kern(dim)));
    SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node,
    }
}

fn tex_build_style_item(mutation: StyleMutation, span: RelSpan) -> Option<SemanticItem> {
    let kind = match mutation {
        StyleMutation::MathStyle { level, cramped } => SemanticKind::StyleChange {
            style: Some(level),
            cramped,
            scale_factor: None,
            ink: None,
            non_script: false,
        },
        StyleMutation::NonScript => SemanticKind::StyleChange {
            style: None,
            cramped: None,
            scale_factor: None,
            ink: None,
            non_script: true,
        },
        StyleMutation::Font(_) | StyleMutation::BoldMode(_) => return None,
        StyleMutation::SizeScale(sc) => SemanticKind::StyleChange {
            style: None,
            cramped: None,
            scale_factor: Some(sc),
            ink: None,
            non_script: false,
        },
        StyleMutation::Ink(paint) => SemanticKind::StyleChange {
            style: None,
            cramped: None,
            scale_factor: None,
            ink: Some(paint),
            non_script: false,
        },
    };
    Some(SemanticItem {
        rel_src_start: span.rel_start,
        src_len: span.len,
        node: Arc::new(SemanticNode::new(span.len, kind)),
    })
}

fn tex_build_style_seed(
    scale_factor: Option<EmUnit>,
    ink: Option<PaintToken>,
    span: RelSpan,
) -> Option<SemanticItem> {
    if scale_factor.is_none() && ink.is_none() {
        return None;
    }
    Some(SemanticItem {
        rel_src_start: span.rel_start,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::StyleChange {
                style: None,
                cramped: None,
                scale_factor,
                ink,
                non_script: false,
            },
        )),
    })
}

fn tex_attach_open_prime(base_item: SemanticItem, prime_sup: SemanticItem) -> SemanticItem {
    match &base_item.node.kind {
        SemanticKind::Scripts {
            sup: Some(_),
            is_prescript: false,
            ..
        } => base_item,
        SemanticKind::Scripts {
            base,
            sup: None,
            sub,
            is_prescript: false,
        } => {
            let total_end = (base_item.rel_src_start + base_item.src_len)
                .max(prime_sup.rel_src_start + prime_sup.src_len);
            let total_len = total_end.saturating_sub(base_item.rel_src_start);
            let rebased_sup = SemanticItem {
                rel_src_start: prime_sup
                    .rel_src_start
                    .saturating_sub(base_item.rel_src_start),
                src_len: prime_sup.src_len,
                node: prime_sup.node,
            };
            SemanticItem {
                rel_src_start: base_item.rel_src_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Scripts {
                        base: base.clone(),
                        sup: Some(rebased_sup),
                        sub: sub.clone(),
                        is_prescript: false,
                    },
                )),
            }
        }
        _ => {
            let start = base_item.rel_src_start.min(prime_sup.rel_src_start);
            let end = (base_item.rel_src_start + base_item.src_len)
                .max(prime_sup.rel_src_start + prime_sup.src_len);
            let len = end.saturating_sub(start);
            let rebased_base = SemanticItem {
                rel_src_start: base_item.rel_src_start.saturating_sub(start),
                src_len: base_item.src_len,
                node: base_item.node,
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
    }
}

fn tex_empty_placeholder(rel_start: u32) -> SemanticItem {
    SemanticItem {
        rel_src_start: rel_start,
        src_len: 0,
        node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
    }
}

fn tex_malformed_recovery(label: &str, span: RelSpan) -> SemanticItem {
    let node = Arc::new(SemanticNode::new(
        span.len,
        SemanticKind::Malformed {
            label: label.to_owned(),
        },
    ));
    SemanticItem {
        rel_src_start: span.rel_start,
        src_len: span.len,
        node,
    }
}

fn tex_wrap_brace_group_row(src_len: u32, items: Vec<SemanticItem>) -> Arc<SemanticNode> {
    Arc::new(SemanticNode::new(
        src_len,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: true,
            edit_zone: true,
        },
    ))
}

fn tex_wrap_root_row(src_len: u32, items: Vec<SemanticItem>) -> Arc<SemanticNode> {
    Arc::new(SemanticNode::new(
        src_len,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: false,
            edit_zone: true,
        },
    ))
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

pub(crate) fn default_tex_tagging_spec() -> TaggingSpec {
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

async fn tex_default_finalize_root_program(
    _host: &mut Host<'_, '_>,
    total_len: u32,
    items: &[SemanticItem],
) -> LoweredProgram {
    let root = tex_wrap_root_row(total_len, items.to_vec());
    LoweredProgram {
        root,
        equation: None,
        tagging: default_tex_tagging_spec(),
        consumes_eq_counter: false,
    }
}

fn tex_default_on_named_close(
    host: &mut Host<'_, '_>,
    _kind: u16,
    _frozen_closer: bool,
) -> NamedCloseAction {
    let end_cmd_sp = host.eat_atom(RoleTag::CLOSE, SemTokClass::BuiltinCommand);
    host.skip_trivia();
    let mut total_sp = end_cmd_sp;
    let mut actual_name = String::new();
    if host
        .peek_atom(0)
        .is_some_and(|p| p.kind == crate::parse::core::LexAtomKind::OpenBrace)
    {
        let ob = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
        total_sp = total_sp.cover(ob);
        while let Some(p) = host.peek_raw_atom(0) {
            if p.kind == crate::parse::core::LexAtomKind::CloseBrace {
                let cb = host.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                total_sp = total_sp.cover(cb);
                break;
            }
            actual_name.push_str(p.text);
            let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Environment);
            total_sp = total_sp.cover(sp);
        }
    }
    let trimmed = actual_name.trim().to_owned();
    let actual_sym = host.intern_symbol(&trimmed);
    NamedCloseAction::Close {
        actual_sym,
        actual_name: trimmed,
        span: total_sp,
    }
}

fn tex_extract_root_items(root: &SemanticNode) -> Option<&[SemanticItem]> {
    match &root.kind {
        SemanticKind::Row { items, .. } => Some(items),
        _ => None,
    }
}

fn tex_format_opaque_error(
    fail: OpaqueScanFailure,
    caller_display: &str,
    scope_base: u32,
) -> (ErrorId, String, RelSpan, u32, Notice) {
    let (id, reason, rel_span, rel_strict_off) = match fail {
        OpaqueScanFailure::MissingDelimiter { at_rel } => (
            ErrorId::MISSING_ARG_FOR,
            if caller_display.is_empty() {
                "Missing delimiter for verbatim argument".to_owned()
            } else {
                format!("Missing argument for {caller_display}")
            },
            RelSpan::new(at_rel, 0),
            at_rel,
        ),
        OpaqueScanFailure::WhitespaceDelimiter { span } => (
            ErrorId::MISSING_ARG_FOR,
            "Invalid whitespace delimiter for verbatim argument".to_owned(),
            span,
            span.rel_start,
        ),
        OpaqueScanFailure::UnterminatedLine { delim, span } => (
            ErrorId::NO_CLOSING_DELIM,
            if caller_display.is_empty() {
                format!("Couldn't find closing '{delim}' for verbatim argument")
            } else {
                format!("Can't find closing delimiter for {caller_display}")
            },
            span,
            span.end(),
        ),
        OpaqueScanFailure::UnterminatedByte { target, span } => {
            if target == b'}' {
                (
                    ErrorId::MISSING_CLOSE_BRACE,
                    "Missing close brace".to_owned(),
                    span,
                    span.end(),
                )
            } else {
                (
                    ErrorId::EXTRA_OPEN_MISSING_CLOSE,
                    format!("Missing closing '{}'", char::from(target)),
                    span,
                    span.end(),
                )
            }
        }
    };
    let abs_span = rel_span.to_abs(scope_base);
    let abs_off = scope_base.saturating_add(rel_strict_off);
    let notice = Notice {
        code: id.0,
        level: NoticeLevel::Error,
        reason: reason.clone(),
        span: abs_span,
        source: NoticeSource::Strict {
            seq: 0,
            strict_offset: abs_off,
        },
        related: None,
        fixes: None,
    };
    (id, reason, rel_span, rel_strict_off, notice)
}

fn tex_on_stray_close_brace(host: &mut Host<'_, '_>, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::EXTRA_CLOSE_MISSING_OPEN,
        "Extra close brace or missing open brace",
        span,
        span.end(),
    );
}

fn tex_on_unhandled_cell_sep(host: &mut Host<'_, '_>, span: RelSpan) {
    host.emit_strict_error(ErrorId::MISPLACED, "Misplaced &", span, span.end());
}

fn tex_on_undefined_control_seq(host: &mut Host<'_, '_>, cs_name: &str, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::UNDEFINED_CONTROL_SEQ,
        format!("Undefined control sequence \\{cs_name}"),
        span,
        span.end(),
    );
}

fn tex_on_wrong_mode_control_seq(
    host: &mut Host<'_, '_>,
    cs_name: &str,
    mode: LexMode,
    span: RelSpan,
) {
    if mode == LexMode::Text {
        host.emit_strict_error(
            ErrorId::MATH_MACRO,
            format!("\\{cs_name} is only supported in math mode"),
            span,
            span.end(),
        );
    } else {
        tex_on_undefined_control_seq(host, cs_name, span);
    }
}

fn tex_on_ambiguous_group_split(host: &mut Host<'_, '_>, cs_display: &str, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::AMBIGUOUS_USE_OF,
        format!("Ambiguous use of {cs_display}"),
        span,
        span.end(),
    );
}

fn tex_on_missing_brace_field(host: &mut Host<'_, '_>, caller_name: &str, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::MISSING_ARG_FOR,
        format!("Missing argument for {caller_name}"),
        span,
        span.end(),
    );
}

fn tex_on_nesting_budget_exceeded(host: &mut Host<'_, '_>, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::NESTING_TOO_DEEP,
        "formula nested too deeply (more than 800 levels)",
        span,
        span.end(),
    );
}

fn tex_on_macro_budget_exceeded(host: &mut Host<'_, '_>, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::MAX_MACRO_SUB_1,
        "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
        span,
        span.end(),
    );
}

fn tex_on_env_budget_exceeded(host: &mut Host<'_, '_>, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::MAX_MACRO_SUB_2,
        "MathJax maximum substitution count exceeded; is there a recursive latex environment?",
        span,
        span.end(),
    );
}

fn tex_on_buffer_budget_exceeded(host: &mut Host<'_, '_>, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::BUFFER_EXCEEDED,
        "MathJax internal buffer size exceeded; is there a recursive macro call?",
        span,
        span.end(),
    );
}

pub(crate) const BRACE_DELIMITER_DIAG: super::host::DelimiterDiagnostics =
    super::host::DelimiterDiagnostics {
        on_missing_closer: tex_on_missing_brace_closer,
        on_stray_close_brace: tex_on_stray_brace_in_brace,
        on_named_mismatch: None,
    };

pub(crate) const ARG_BRACE_DELIMITER_DIAG: super::host::DelimiterDiagnostics =
    super::host::DelimiterDiagnostics {
        on_missing_closer: tex_on_missing_arg_brace_closer,
        on_stray_close_brace: tex_on_stray_brace_in_brace,
        on_named_mismatch: None,
    };

fn tex_on_missing_brace_closer(
    host: &mut Host<'_, '_>,
    _expected: super::symbol::GroupOpenTag,
    span: RelSpan,
) {
    host.emit_strict_error(
        ErrorId::EXTRA_OPEN_MISSING_CLOSE,
        "Extra open brace or missing close brace",
        span,
        span.end(),
    );
}

fn tex_on_missing_arg_brace_closer(
    host: &mut Host<'_, '_>,
    _expected: super::symbol::GroupOpenTag,
    span: RelSpan,
) {
    host.emit_strict_error(
        ErrorId::MISSING_CLOSE_BRACE,
        "Missing close brace",
        span,
        span.end(),
    );
}

fn tex_on_stray_brace_in_brace(
    _host: &mut Host<'_, '_>,
    _expected: super::symbol::GroupOpenTag,
    _span: RelSpan,
) {
}

fn tex_build_middle_style_transition(
    style: Option<MathLevel>,
    cramped: Option<bool>,
    scale_factor: Option<EmUnit>,
    ink: Option<PaintToken>,
    rel_start: u32,
) -> Option<SemanticItem> {
    if style.is_none() && cramped.is_none() && scale_factor.is_none() && ink.is_none() {
        return None;
    }
    Some(SemanticItem {
        rel_src_start: rel_start,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::StyleChange {
                style,
                cramped,
                scale_factor,
                ink,
                non_script: false,
            },
        )),
    })
}

fn tex_on_extra_close_for_arg(host: &mut Host<'_, '_>, _caller_name: &str, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::EXTRA_CLOSE_MISSING_OPEN,
        "Extra close brace or missing open brace",
        span,
        span.end(),
    );
}

fn tex_on_macro_prefix_mismatch(
    host: &mut Host<'_, '_>,
    cs_name: &str,
    span: RelSpan,
    strict_off: u32,
) {
    host.emit_strict_error(
        ErrorId::MISMATCH_USE_DEF,
        format!("Use of \\{cs_name} doesn't match its definition"),
        span,
        strict_off,
    );
}

fn tex_on_delimited_arg_mismatch(
    host: &mut Host<'_, '_>,
    cs_name: &str,
    _delim_str: &str,
    span: RelSpan,
    strict_off: u32,
) {
    host.emit_strict_error(
        ErrorId::RUNAWAY_ARGUMENT,
        format!("Runaway argument for \\{cs_name}?"),
        span,
        strict_off,
    );
}

fn tex_on_missing_macro_arg(
    host: &mut Host<'_, '_>,
    cs_name: &str,
    span: RelSpan,
    strict_off: u32,
) {
    host.emit_strict_error(
        ErrorId::MISSING_ARG_FOR,
        format!("Missing argument for \\{cs_name}"),
        span,
        strict_off,
    );
}

fn tex_on_runaway_macro_arg(host: &mut Host<'_, '_>, span: RelSpan, strict_off: u32) {
    host.emit_strict_error(
        ErrorId::MISSING_CLOSE_BRACE,
        "Missing close brace",
        span,
        strict_off,
    );
}

fn tex_on_unclosed_opt_macro_arg(
    host: &mut Host<'_, '_>,
    cs_name: &str,
    span: RelSpan,
    strict_off: u32,
) {
    host.emit_strict_error(
        ErrorId::MISSING_CLOSE_BRACKET,
        format!("Could not find closing ']' for argument to \\{cs_name}"),
        span,
        strict_off,
    );
}

fn tex_on_extra_close_in_opt_arg(host: &mut Host<'_, '_>, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::EXTRA_CLOSE_LOOKING,
        "Extra close brace while looking for ']'",
        span,
        span.end(),
    );
}

fn tex_on_illegal_macro_param(host: &mut Host<'_, '_>, span: RelSpan, strict_off: u32) {
    host.emit_strict_error(
        ErrorId::ILLEGAL_MACRO_PARAM,
        "Illegal macro parameter reference",
        span,
        strict_off,
    );
}

// ============================================================================
// $O(1)$ Compile-Time Pre-Indexed `ElementRegistry` (`Claude #4872751346`, `INV-3`, `INV-8`)
// ============================================================================

const PKG_ID_CAP: usize = 64;
const ELEM_ID_CAP: usize = 4096;
const CS_BUCKET_CAP: usize = 8192;
const CS_BUCKET_MASK: usize = CS_BUCKET_CAP - 1;
const CS_ENTRY_CAP: usize = 4096;
const CHAR_ENTRY_CAP: usize = 256;
const ENV_BUCKET_CAP: usize = 512;
const ENV_BUCKET_MASK: usize = ENV_BUCKET_CAP - 1;
const ENV_ENTRY_CAP: usize = 512;

fn dummy_sync_cb(_host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    None
}

static DUMMY_ELEM_SPEC: ElementSpec = ElementSpec {
    id: ElementId::ROOT,
    debug_name: "",
    package: PkgId::BASE,
    triggers: &[],
    active_modes: ModeMask(0),
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(dummy_sync_cb),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

#[derive(Copy, Clone)]
struct StrBucket {
    key: &'static str,
    occupied: bool,
    head: u16,
}

impl StrBucket {
    const EMPTY: Self = Self {
        key: "",
        occupied: false,
        head: u16::MAX,
    };
}

#[derive(Copy, Clone)]
struct IndexedTrigger {
    pkg: PkgId,
    modes: ModeMask,
    elem: &'static ElementSpec,
    trigger_idx: u16,
    next: u16,
}

impl IndexedTrigger {
    const DUMMY: Self = Self {
        pkg: PkgId::BASE,
        modes: ModeMask(0),
        elem: &DUMMY_ELEM_SPEC,
        trigger_idx: 0,
        next: u16::MAX,
    };
}

#[inline]
const fn const_str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut i = 0usize;
    while i < ab.len() {
        if ab[i] != bb[i] {
            return false;
        }
        i += 1;
    }
    true
}

#[inline]
const fn fnv1a_str(s: &str) -> u64 {
    let bytes = s.as_bytes();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0usize;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    h
}

#[derive(Copy, Clone)]
struct NonAsciiCharHead {
    ch: char,
    head: u16,
}

impl NonAsciiCharHead {
    const EMPTY: Self = Self {
        ch: '\0',
        head: u16::MAX,
    };
}

const NON_ASCII_CHAR_CAP: usize = 16;

/// Immutable, compile-time pre-indexed registry of [`PackageSpec`]s and [`GrammarHooks`]
/// passed by reference (`&ElementRegistry`).
///
/// Contains **zero** `OnceLock`, `LazyLock`, or mutable global state (`INV-8`), and resolves
/// control sequences, active characters, environments, and `autoload` packages in **$O(1)$**!
pub(crate) struct ElementRegistry {
    pub(crate) packages: &'static [PackageSpec],
    pub(crate) hooks: GrammarHooks,
    pkg_by_id: [Option<&'static PackageSpec>; PKG_ID_CAP],
    pkg_reg_order: [u16; PKG_ID_CAP],
    elem_by_id: [Option<&'static ElementSpec>; ELEM_ID_CAP],
    cs_buckets: [StrBucket; CS_BUCKET_CAP],
    cs_entries: [IndexedTrigger; CS_ENTRY_CAP],
    ascii_char_head: [u16; 128],
    non_ascii_char_heads: [NonAsciiCharHead; NON_ASCII_CHAR_CAP],
    non_ascii_char_len: usize,
    char_entries: [IndexedTrigger; CHAR_ENTRY_CAP],
    env_buckets: [StrBucket; ENV_BUCKET_CAP],
    env_entries: [IndexedTrigger; ENV_ENTRY_CAP],
}

impl fmt::Debug for ElementRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ElementRegistry")
            .field("package_count", &self.packages.len())
            .finish()
    }
}

impl ElementRegistry {
    pub(crate) const EMPTY: Self = Self::with_hooks(&[], GrammarHooks::TEX_DEFAULT);

    #[inline]
    pub(crate) const fn new(packages: &'static [PackageSpec]) -> Self {
        Self::with_hooks(packages, GrammarHooks::TEX_DEFAULT)
    }

    pub(crate) const fn with_hooks(packages: &'static [PackageSpec], hooks: GrammarHooks) -> Self {
        let mut pkg_by_id = [None; PKG_ID_CAP];
        let mut pkg_reg_order = [u16::MAX; PKG_ID_CAP];
        let mut elem_by_id = [None; ELEM_ID_CAP];
        let mut cs_buckets = [StrBucket::EMPTY; CS_BUCKET_CAP];
        let mut cs_entries = [IndexedTrigger::DUMMY; CS_ENTRY_CAP];
        let mut cs_len = 0usize;
        let mut ascii_char_head = [u16::MAX; 128];
        let mut non_ascii_char_heads = [NonAsciiCharHead::EMPTY; NON_ASCII_CHAR_CAP];
        let mut non_ascii_char_len = 0usize;
        let mut char_entries = [IndexedTrigger::DUMMY; CHAR_ENTRY_CAP];
        let mut char_len = 0usize;
        let mut env_buckets = [StrBucket::EMPTY; ENV_BUCKET_CAP];
        let mut env_entries = [IndexedTrigger::DUMMY; ENV_ENTRY_CAP];
        let mut env_len = 0usize;

        let mut p_idx = 0usize;
        while p_idx < packages.len() {
            let pkg = &packages[p_idx];
            let pid = pkg.id.0 as usize;
            assert!(pid < PKG_ID_CAP, "PkgId exceeds PKG_ID_CAP (64)");
            pkg_by_id[pid] = Some(pkg);
            pkg_reg_order[pid] = p_idx as u16;

            let mut e_idx = 0usize;
            while e_idx < pkg.elements.len() {
                let elem = pkg.elements[e_idx];
                if (elem.id.0 as usize) < ELEM_ID_CAP {
                    elem_by_id[elem.id.0 as usize] = Some(elem);
                }
                let mut t_idx = 0usize;
                while t_idx < elem.triggers.len() {
                    match elem.triggers[t_idx] {
                        TriggerPattern::ControlSeq(pat) => {
                            assert!(cs_len < CS_ENTRY_CAP, "CS_ENTRY_CAP exceeded");
                            let mut slot = (fnv1a_str(pat) as usize) & CS_BUCKET_MASK;
                            let mut probes = 0usize;
                            while cs_buckets[slot].occupied
                                && !const_str_eq(cs_buckets[slot].key, pat)
                            {
                                slot = (slot + 1) & CS_BUCKET_MASK;
                                probes += 1;
                                assert!(probes < CS_BUCKET_CAP, "CS_BUCKET_CAP full");
                            }
                            if !cs_buckets[slot].occupied {
                                cs_buckets[slot].key = pat;
                                cs_buckets[slot].occupied = true;
                            }
                            let prev_head = cs_buckets[slot].head;
                            cs_entries[cs_len] = IndexedTrigger {
                                pkg: pkg.id,
                                modes: elem.active_modes,
                                elem,
                                trigger_idx: t_idx as u16,
                                next: prev_head,
                            };
                            cs_buckets[slot].head = cs_len as u16;
                            cs_len += 1;
                        }
                        TriggerPattern::Char(ch) => {
                            assert!(char_len < CHAR_ENTRY_CAP, "CHAR_ENTRY_CAP exceeded");
                            let code = ch as u32;
                            if code < 128 {
                                let prev_head = ascii_char_head[code as usize];
                                char_entries[char_len] = IndexedTrigger {
                                    pkg: pkg.id,
                                    modes: elem.active_modes,
                                    elem,
                                    trigger_idx: t_idx as u16,
                                    next: prev_head,
                                };
                                ascii_char_head[code as usize] = char_len as u16;
                            } else {
                                let mut found_idx = non_ascii_char_len;
                                let mut k = 0usize;
                                while k < non_ascii_char_len {
                                    if non_ascii_char_heads[k].ch == ch {
                                        found_idx = k;
                                        break;
                                    }
                                    k += 1;
                                }
                                if found_idx == non_ascii_char_len {
                                    assert!(
                                        non_ascii_char_len < NON_ASCII_CHAR_CAP,
                                        "NON_ASCII_CHAR_CAP exceeded"
                                    );
                                    non_ascii_char_heads[found_idx] =
                                        NonAsciiCharHead { ch, head: u16::MAX };
                                    non_ascii_char_len += 1;
                                }
                                let prev_head = non_ascii_char_heads[found_idx].head;
                                char_entries[char_len] = IndexedTrigger {
                                    pkg: pkg.id,
                                    modes: elem.active_modes,
                                    elem,
                                    trigger_idx: t_idx as u16,
                                    next: prev_head,
                                };
                                non_ascii_char_heads[found_idx].head = char_len as u16;
                            }
                            char_len += 1;
                        }
                        TriggerPattern::Environment(pat) => {
                            assert!(env_len < ENV_ENTRY_CAP, "ENV_ENTRY_CAP exceeded");
                            let mut slot = (fnv1a_str(pat) as usize) & ENV_BUCKET_MASK;
                            let mut probes = 0usize;
                            while env_buckets[slot].occupied
                                && !const_str_eq(env_buckets[slot].key, pat)
                            {
                                slot = (slot + 1) & ENV_BUCKET_MASK;
                                probes += 1;
                                assert!(probes < ENV_BUCKET_CAP, "ENV_BUCKET_CAP full");
                            }
                            if !env_buckets[slot].occupied {
                                env_buckets[slot].key = pat;
                                env_buckets[slot].occupied = true;
                            }
                            let prev_head = env_buckets[slot].head;
                            env_entries[env_len] = IndexedTrigger {
                                pkg: pkg.id,
                                modes: elem.active_modes,
                                elem,
                                trigger_idx: t_idx as u16,
                                next: prev_head,
                            };
                            env_buckets[slot].head = env_len as u16;
                            env_len += 1;
                        }
                    }
                    t_idx += 1;
                }
                e_idx += 1;
            }
            p_idx += 1;
        }

        Self {
            packages,
            hooks,
            pkg_by_id,
            pkg_reg_order,
            elem_by_id,
            cs_buckets,
            cs_entries,
            ascii_char_head,
            non_ascii_char_heads,
            non_ascii_char_len,
            char_entries,
            env_buckets,
            env_entries,
        }
    }

    #[inline]
    pub(crate) fn package_by_id(&self, id: PkgId) -> Option<&'static PackageSpec> {
        self.pkg_by_id.get(id.0 as usize).copied().flatten()
    }

    pub(crate) fn package_by_name(&self, name: &str) -> Option<&'static PackageSpec> {
        self.packages.iter().find(|p| p.name == name)
    }

    #[inline]
    pub(crate) fn element_by_id(&self, id: ElementId) -> Option<&'static ElementSpec> {
        if let Some(found) = self.elem_by_id.get(id.0 as usize).copied().flatten() {
            return Some(found);
        }
        for pkg in self.packages {
            for &elem in pkg.elements {
                if elem.id == id {
                    return Some(elem);
                }
            }
        }
        None
    }

    #[inline]
    fn probe_cs_head(&self, cs_name: &str) -> u16 {
        let mut slot = (fnv1a_str(cs_name) as usize) & CS_BUCKET_MASK;
        loop {
            let b = &self.cs_buckets[slot];
            if !b.occupied {
                return u16::MAX;
            }
            if b.key == cs_name {
                return b.head;
            }
            slot = (slot + 1) & CS_BUCKET_MASK;
        }
    }

    #[inline]
    fn resolve_chain(
        entries: &[IndexedTrigger],
        mut cur: u16,
        mode: Option<LexMode>,
        pkg_ranks: &[u16; 64],
        active_pkgs: PkgMask,
    ) -> Option<(&'static ElementSpec, u16)> {
        let mut best: Option<(u16, &'static ElementSpec, u16)> = None;
        while cur != u16::MAX {
            let e = &entries[cur as usize];
            let mode_ok = match mode {
                Some(m) => e.modes.allows(m),
                None => true,
            };
            if mode_ok && active_pkgs.contains(e.pkg) {
                let rank = pkg_ranks.get(e.pkg.0 as usize).copied().unwrap_or(u16::MAX);
                // `<=` ensures earlier-registered triggers (closer to chain tail) win ties in the same package!
                if best.is_none_or(|(b_rank, _, _)| rank <= b_rank) {
                    best = Some((rank, e.elem, e.trigger_idx));
                }
            }
            cur = e.next;
        }
        best.map(|(_, elem, idx)| (elem, idx))
    }

    /// Resolves a control sequence name in **$O(1)$** via compile-time FNV-1a index + `pkg_ranks` (§3.3 Tier 3).
    #[inline]
    pub(crate) fn resolve_control_seq(
        &self,
        cs_name: &str,
        mode: LexMode,
        pkg_ranks: &[u16; 64],
        active_pkgs: PkgMask,
    ) -> Option<(&'static ElementSpec, u16)> {
        let head = self.probe_cs_head(cs_name);
        if head == u16::MAX {
            return None;
        }
        Self::resolve_chain(&self.cs_entries, head, Some(mode), pkg_ranks, active_pkgs)
    }

    /// Checks in **$O(1)$** whether an inactive autoloadable package defines `cs_name` in `mode` (§3.3 Tier 4).
    #[inline]
    pub(crate) fn find_autoload_package(
        &self,
        cs_name: &str,
        mode: LexMode,
        autoload_mask: PkgMask,
        active_pkgs: PkgMask,
    ) -> Option<PkgId> {
        if autoload_mask.0 == 0 {
            return None;
        }
        let mut cur = self.probe_cs_head(cs_name);
        let mut best: Option<(u16, PkgId)> = None;
        while cur != u16::MAX {
            let e = &self.cs_entries[cur as usize];
            if !active_pkgs.contains(e.pkg) && autoload_mask.contains(e.pkg) && e.modes.allows(mode)
            {
                let ord = self.pkg_reg_order[e.pkg.0 as usize];
                if best.is_none_or(|(b_ord, _)| ord <= b_ord) {
                    best = Some((ord, e.pkg));
                }
            }
            cur = e.next;
        }
        best.map(|(_, pkg)| pkg)
    }

    /// Resolves an active/special character in **$O(1)$** via direct 128-entry ASCII jump table
    /// plus bounded overflow table for Unicode active characters (such as `’` U+2019 prime).
    #[inline]
    pub(crate) fn resolve_char(
        &self,
        ch: char,
        mode: LexMode,
        pkg_ranks: &[u16; 64],
        active_pkgs: PkgMask,
    ) -> Option<(&'static ElementSpec, u16)> {
        let code = ch as u32;
        let head = if code < 128 {
            self.ascii_char_head[code as usize]
        } else {
            let mut h = u16::MAX;
            let mut k = 0usize;
            while k < self.non_ascii_char_len {
                if self.non_ascii_char_heads[k].ch == ch {
                    h = self.non_ascii_char_heads[k].head;
                    break;
                }
                k += 1;
            }
            h
        };
        if head == u16::MAX {
            return None;
        }
        Self::resolve_chain(&self.char_entries, head, Some(mode), pkg_ranks, active_pkgs)
    }

    /// Resolves an environment name in **$O(1)$** via compile-time FNV-1a index + `pkg_ranks`.
    #[inline]
    pub(crate) fn resolve_environment(
        &self,
        env_name: &str,
        pkg_ranks: &[u16; 64],
        active_pkgs: PkgMask,
    ) -> Option<(&'static ElementSpec, u16)> {
        let mut slot = (fnv1a_str(env_name) as usize) & ENV_BUCKET_MASK;
        let head = loop {
            let b = &self.env_buckets[slot];
            if !b.occupied {
                return None;
            }
            if b.key == env_name {
                break b.head;
            }
            slot = (slot + 1) & ENV_BUCKET_MASK;
        };
        Self::resolve_chain(&self.env_entries, head, None, pkg_ranks, active_pkgs)
    }

    /// Checks in **$O(1)$** whether an inactive autoloadable package defines environment `env_name`.
    #[inline]
    pub(crate) fn find_autoload_environment(
        &self,
        env_name: &str,
        autoload_mask: PkgMask,
        active_pkgs: PkgMask,
    ) -> Option<PkgId> {
        if autoload_mask.0 == 0 {
            return None;
        }
        let mut slot = (fnv1a_str(env_name) as usize) & ENV_BUCKET_MASK;
        let mut cur = loop {
            let b = &self.env_buckets[slot];
            if !b.occupied {
                return None;
            }
            if b.key == env_name {
                break b.head;
            }
            slot = (slot + 1) & ENV_BUCKET_MASK;
        };
        let mut best: Option<(u16, PkgId)> = None;
        while cur != u16::MAX {
            let e = &self.env_entries[cur as usize];
            if !active_pkgs.contains(e.pkg) && autoload_mask.contains(e.pkg) {
                let ord = self.pkg_reg_order[e.pkg.0 as usize];
                if best.is_none_or(|(b_ord, _)| ord <= b_ord) {
                    best = Some((ord, e.pkg));
                }
            }
            cur = e.next;
        }
        best.map(|(_, pkg)| pkg)
    }

    /// Checks in **$O(1)$** whether `cs_name` is registered in any mode among `eligible_pkgs`
    /// (used to distinguish wrong-mode commands like `\frac` in `\text{...}` from undefined commands).
    #[inline]
    pub(crate) fn has_control_seq_in_any_mode(
        &self,
        cs_name: &str,
        eligible_pkgs: PkgMask,
    ) -> bool {
        let mut cur = self.probe_cs_head(cs_name);
        while cur != u16::MAX {
            let e = &self.cs_entries[cur as usize];
            if eligible_pkgs.contains(e.pkg) {
                return true;
            }
            cur = e.next;
        }
        false
    }
}
