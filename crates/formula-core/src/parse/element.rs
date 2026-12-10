//! Self-contained stateless `ElementSpec` hook contract (`INV-1`, `INV-6`, `INV-8`).
//!
//! Every grammatical construct in TeX, MathJax 4.1.3, `amsmath`, and extensions is
//! described by a static [`ElementSpec`] registered in an immutable [`ElementRegistry`].
//! `parse::core` dispatches solely through these descriptors and callbacks — adding a
//! new command, operator, environment, style switch, or declaration touches **zero lines**
//! in `parse::core` or `lsp`.

use std::fmt;

use crate::ir::{EmUnit, PaintToken};
use crate::semantic::{FontChoice, MathLevel, SemAtomClass, SemDim, SemLimits, SemanticItem};
use crate::symbols::Kind as SymKind;

use super::host::Host;
use super::notice::{Fix, RelSpan, TextEdit, TextSpan};
use super::symbol::{NamespaceId, SymbolId};
use super::tree::SyntaxNode;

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
    /// Produces a math/text list item (`\frac`, `\sqrt`, `{...}`, `\left..\right`, `\begin{...}`, `\ce`).
    Atom = 0,
    /// Modifies the preceding math-list atom (`prev: Option<AtomEntry>`, looking past non-atom
    /// `StyleSwitch` markers so `x\rm^2` / `x'\rm^2` attach to `x` / `x'`), or synthesizes an empty
    /// nucleus if none exists in the current segment: `^`, `_`, `'`, `\limits`, `\nolimits`, `\displaylimits`.
    NucleusModifier = 1,
    /// Mutates active style state in Two-Tier TeX / e-TeX scoping (`tex.web`, `etex.ch` `[48.1191]`):
    /// (a) math-list `style_node`s (`\displaystyle`..`\scriptscriptstyle`) append `ListEntry::StyleSwitch`
    /// to the active `mlist` (reset at `GroupSplit` `\over`, preserved across `\middle` on the spliced `mlist` `q`);
    /// (b) group-local declarations (`\color`, `\large`/size, `\rm`/`\bf` `\fam`, `\hsize`) bind to the active
    /// TeX group — persisting across `GroupSplit` `\over` until `}`, while popping at `\middle`'s `unsave` + `push_math`!
    ScopeSwitch = 2,
    /// Partitions the enclosing `GroupFrame` `mlist` at the split point (`tex.web` `math_fraction`; at most
    /// one per group, else `AmbiguousUseOf`), keeping `mlist` `style_node`s (`\displaystyle`) inside the
    /// numerator while group-scoped `\color` / size / `\fam` declarations continue into the denominator:
    /// `\over`, `\atop`, `\choose`, `\brack`, `\brace`, `\above`, `\*withdelims`.
    GroupSplit = 3,
}

/// Surface trigger pattern binding a token or environment name to an [`ElementSpec`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum TriggerPattern {
    /// Control sequence name without leading backslash (`"frac"`, `"alpha"`, `","`, `"\\"`).
    ControlSeq(&'static str),
    /// Active / special character (`'{'`, `'^'`, `'_'`, `'\''`, `'~'`, `'&'`).
    Char(char),
    /// Environment name inside `\begin{name} ... \end{name}` (`"align"`, `"array"`, `"matrix"`).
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

/// Static Dyck delimiter contribution declared on [`ElementAlgebra`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum DyckContribution {
    #[default]
    Neutral,
    OpenBrace,
    CloseBrace,
    OpenBeginGroup,
    CloseEndGroup,
    OpenLeft,
    CloseRight,
    /// `\begin` — reads `{env_name}` argument to produce `GroupOpenTag::Env(sym)`.
    OpenEnv,
    /// `\end` — reads `{env_name}` argument to produce closing `GroupOpenTag::Env(sym)`.
    CloseEnv,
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

/// Static algebraic properties of an [`ElementSpec`] read by `dyck.rs` and `incremental.rs`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct ElementAlgebra {
    pub(crate) dyck: DyckContribution,
    pub(crate) barrier: BarrierMask,
    pub(crate) body: BodyStructure,
    pub(crate) mutates_env: bool,
    pub(crate) mutates_container_state: bool,
    pub(crate) opaque_lex: bool,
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
    /// Math-list `style_node` (`\displaystyle`..`\scriptscriptstyle`, `\cramped`): lives on active `mlist`.
    MathStyle {
        level: MathLevel,
        cramped: Option<bool>,
    },
    /// Math-list `\nonscript` prefix marker suppressing an immediately following script glue item.
    NonScript,
    /// Group-scoped `\fam` declaration (`\rm`, `\bf`, `\it`, `\cal`, `\sf`, `\tt`, `\Bbb`, `\frak`).
    Font(FontChoice),
    /// Group-scoped bold math toggle (`\boldmath`).
    BoldMode(bool),
    /// Group-scoped font size scale (`\tiny`..`\Huge`).
    SizeScale(EmUnit),
    /// Group-scoped ink color (`\color{...}`).
    Ink(PaintToken),
}

/// Generalized infix fraction split record (`\over`, `\atop`, `\choose`, `\above`, `\*withdelims`).
#[derive(Copy, Clone)]
pub(crate) struct GroupSplitRecord {
    pub(crate) elem_id: ElementId,
    pub(crate) span: RelSpan,
    pub(crate) rule_thickness: Option<SemDim>,
    pub(crate) open_delim: Option<char>,
    pub(crate) close_delim: Option<char>,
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

/// Finalizer callback turning `(num_items, den_items, &GroupSplitRecord, entry_style, exit_group_style)`
/// into a single fraction `SemanticItem` at group or `\middle` exit.
pub(crate) type SplitFinalizer = fn(
    Vec<SemanticItem>,
    Vec<SemanticItem>,
    &GroupSplitRecord,
    Option<EmUnit>,
    Option<PaintToken>,
) -> SemanticItem;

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

/// Complete static descriptor of a self-contained TeX / MathJax grammatical element.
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

/// Static package descriptor grouping a slice of [`ElementSpec`]s and autoload metadata.
#[derive(Copy, Clone, Debug)]
pub(crate) struct PackageSpec {
    pub(crate) id: PkgId,
    pub(crate) name: &'static str,
    pub(crate) default_priority: i16,
    pub(crate) dependencies: &'static [PkgId],
    pub(crate) elements: &'static [&'static ElementSpec],
}

/// Immutable, process-global-free registry of [`PackageSpec`]s passed by reference (`&ElementRegistry`).
///
/// Contains **zero** `OnceLock`, `LazyLock`, or mutable global state (`INV-8`).
#[derive(Copy, Clone, Debug)]
pub(crate) struct ElementRegistry {
    pub(crate) packages: &'static [PackageSpec],
}

impl ElementRegistry {
    pub(crate) const EMPTY: Self = Self { packages: &[] };

    #[inline]
    pub(crate) const fn new(packages: &'static [PackageSpec]) -> Self {
        Self { packages }
    }

    pub(crate) fn package_by_id(&self, id: PkgId) -> Option<&'static PackageSpec> {
        self.packages.iter().find(|p| p.id == id)
    }

    pub(crate) fn package_by_name(&self, name: &str) -> Option<&'static PackageSpec> {
        self.packages.iter().find(|p| p.name == name)
    }

    pub(crate) fn element_by_id(&self, id: ElementId) -> Option<&'static ElementSpec> {
        for pkg in self.packages {
            for &elem in pkg.elements {
                if elem.id == id {
                    return Some(elem);
                }
            }
        }
        None
    }

    /// Resolves a control sequence name (`"frac"`, `"alpha"`, `"over"`) across `pkg_order`
    /// filtered by `active_pkgs` and `mode`, respecting MathJax package priority (§3.3 Tier 3).
    pub(crate) fn resolve_control_seq(
        &self,
        cs_name: &str,
        mode: LexMode,
        pkg_order: &[PkgId],
        active_pkgs: PkgMask,
    ) -> Option<(&'static ElementSpec, u16)> {
        for &pkg_id in pkg_order {
            if !active_pkgs.contains(pkg_id) {
                continue;
            }
            let Some(pkg) = self.package_by_id(pkg_id) else {
                continue;
            };
            for &elem in pkg.elements {
                if !elem.active_modes.allows(mode) {
                    continue;
                }
                for (idx, trig) in elem.triggers.iter().enumerate() {
                    if let TriggerPattern::ControlSeq(pat) = *trig
                        && pat == cs_name
                    {
                        return Some((elem, idx as u16));
                    }
                }
            }
        }
        None
    }

    /// Checks whether an inactive autoloadable package defines `cs_name` in `mode` (§3.3 Tier 4).
    pub(crate) fn find_autoload_package(
        &self,
        cs_name: &str,
        mode: LexMode,
        autoload_mask: PkgMask,
        active_pkgs: PkgMask,
    ) -> Option<PkgId> {
        for pkg in self.packages {
            if active_pkgs.contains(pkg.id) || !autoload_mask.contains(pkg.id) {
                continue;
            }
            for &elem in pkg.elements {
                if !elem.active_modes.allows(mode) {
                    continue;
                }
                for trig in elem.triggers {
                    if let TriggerPattern::ControlSeq(pat) = *trig
                        && pat == cs_name
                    {
                        return Some(pkg.id);
                    }
                }
            }
        }
        None
    }

    /// Resolves a special/active character trigger (`'{'`, `'^'`, `'_'`, `'\''`, `'~'`, `'&'`).
    pub(crate) fn resolve_char(
        &self,
        ch: char,
        mode: LexMode,
        pkg_order: &[PkgId],
        active_pkgs: PkgMask,
    ) -> Option<(&'static ElementSpec, u16)> {
        for &pkg_id in pkg_order {
            if !active_pkgs.contains(pkg_id) {
                continue;
            }
            let Some(pkg) = self.package_by_id(pkg_id) else {
                continue;
            };
            for &elem in pkg.elements {
                if !elem.active_modes.allows(mode) {
                    continue;
                }
                for (idx, trig) in elem.triggers.iter().enumerate() {
                    if let TriggerPattern::Char(pat) = *trig
                        && pat == ch
                    {
                        return Some((elem, idx as u16));
                    }
                }
            }
        }
        None
    }

    /// Resolves a `\begin{env_name}` environment across active packages in priority order.
    pub(crate) fn resolve_environment(
        &self,
        env_name: &str,
        pkg_order: &[PkgId],
        active_pkgs: PkgMask,
    ) -> Option<(&'static ElementSpec, u16)> {
        for &pkg_id in pkg_order {
            if !active_pkgs.contains(pkg_id) {
                continue;
            }
            let Some(pkg) = self.package_by_id(pkg_id) else {
                continue;
            };
            for &elem in pkg.elements {
                for (idx, trig) in elem.triggers.iter().enumerate() {
                    if let TriggerPattern::Environment(pat) = *trig
                        && pat == env_name
                    {
                        return Some((elem, idx as u16));
                    }
                }
            }
        }
        None
    }
}
