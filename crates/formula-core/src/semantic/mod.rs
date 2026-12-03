//! Stage 2: Stream-scoped `MacroEnv`, `MacroReadSet` (with positive & negative
//! probe tracking), and Semantic IR lowering (**INV-3**).

pub(crate) mod font_pkgs;
mod lower;
pub(crate) mod packages;
pub(crate) mod pkg_catalog;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use crate::cst::{CstElement, CstNode, CstToken, Hasher128};
use crate::ir::{EmUnit, PaintToken};
use crate::tape::ParseIssue;

pub(crate) use lower::compile_cst_strict;
pub use lower::lower_cst;

/// Stage-2 instrumentation counters.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SemanticStepCounts {
    pub ir_rebuilt: u32,
    pub ir_reused: u32,
}

/// Math style level in Semantic IR (zero `g/j/y` identifier convention).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum MathLevel {
    /// Display math (`$$...$$`, `\displaystyle`).
    Disp = 0,
    /// Inline / text math (`$...$`, `\textstyle`).
    #[default]
    Inline = 1,
    /// First-level script (`\scriptstyle`).
    Script = 2,
    /// Second-level script (`\scriptscriptstyle`).
    SubScript = 3,
}

/// Math alphabet override active in a lexical scope.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontChoice {
    #[default]
    DefaultMath = 0,
    Roman = 1,
    Bold = 2,
    Italic = 3,
    BoldItalic = 4,
    Cal = 5,
    BoldCal = 6,
    Frak = 7,
    BoldFrak = 8,
    DoubleStruck = 9,
    Sans = 10,
    SansBold = 11,
    SansItalic = 12,
    Mono = 13,
    ScriptFont = 14,
}

impl FontChoice {
    pub const fn to_bold(self) -> Self {
        match self {
            Self::DefaultMath | Self::Italic => Self::BoldItalic,
            Self::Roman => Self::Bold,
            Self::Cal | Self::ScriptFont => Self::BoldCal,
            Self::Frak => Self::BoldFrak,
            Self::Sans | Self::SansItalic => Self::SansBold,
            other => other,
        }
    }
}

/// TeX atom spacing class (**INV-4** & **INV-6**).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum SemAtomClass {
    #[default]
    Ord = 0,
    Op = 1,
    Bin = 2,
    Rel = 3,
    Open = 4,
    Close = 5,
    Punct = 6,
    Inner = 7,
}

/// Operator script placement policy.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum SemLimits {
    /// Above/below in `MathLevel::Disp`, side otherwise.
    #[default]
    AutoDisp = 0,
    /// Always above/below (`\limits`).
    AboveBelow = 1,
    /// Always at side (`\nolimits`).
    Side = 2,
}

/// Horizontal placement within a box or column.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColPlacement {
    Start = 0,
    #[default]
    Mid = 1,
    End = 2,
}

/// Vertical baseline anchor for tables and vboxes.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum VertAnchor {
    Top = 0,
    #[default]
    Axis = 1,
    Bot = 2,
}

/// Unit domain for explicit lengths.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum DimUnit {
    /// Follows font size (`em`, `ex`).
    #[default]
    FontEm = 0,
    /// Math units (`18 mu == 1 em` in current math style).
    MathMu = 1,
    /// Fixed points/mm/cm independent of script/size switches.
    FixedEm = 2,
}

/// Deterministic fixed-point dimension specification.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SemDim {
    pub value: EmUnit,
    pub unit: DimUnit,
}

impl SemDim {
    pub const ZERO: Self = Self {
        value: 0,
        unit: DimUnit::FontEm,
    };

    #[inline]
    pub const fn font_em(value: EmUnit) -> Self {
        Self {
            value,
            unit: DimUnit::FontEm,
        }
    }

    #[inline]
    pub const fn math_mu(value: EmUnit) -> Self {
        Self {
            value,
            unit: DimUnit::MathMu,
        }
    }

    #[inline]
    pub const fn fixed_em(value: EmUnit) -> Self {
        Self {
            value,
            unit: DimUnit::FixedEm,
        }
    }
}

/// Context key affecting Stage-2 lowering of a CST subtree (**INV-3**).
///
/// Deliberately excludes `PaintToken` and `MathLevel` so `\color{red} -> \color{blue}`
/// and `\displaystyle` reuse cached `SemanticNode` subtrees with `ir_rebuilt == 0`!
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ScopeMode {
    pub in_text: bool,
    pub font: FontChoice,
    pub bold_mode: bool,
}

// ============================================================================
// Persistent Scoped `MacroEnv` & `MacroReadSet` (INV-3)
// ============================================================================

/// Parameter pattern token in a `\def` template (`#1`..`#9` or literal delimiter token).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DefPatPart {
    Param(u8),
    Literal(String),
}

/// Internal macro definition stored in [`MacroEnv`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MacroDef {
    pub(crate) num_params: u8,
    /// Optional default value for `#1` (`\newcommand{\foo}[2][default]{...}`).
    pub(crate) opt_default: Option<Arc<[CstToken]>>,
    /// Optional `\def` parameter template (`None` for standard undelimited `#1..#n`).
    pub(crate) pattern: Option<Arc<[DefPatPart]>>,
    /// Replacement token stream (`#1`..`#9` substituted on expansion).
    pub(crate) body: Arc<[CstToken]>,
    pub(crate) def_hash128: u128,
}

impl MacroDef {
    pub(crate) fn compute_hash(
        num_params: u8,
        opt_default: &Option<Arc<[CstToken]>>,
        pattern: &Option<Arc<[DefPatPart]>>,
        body: &[CstToken],
    ) -> u128 {
        let mut h = Hasher128::new(0x4D41_4352_4F5F_4445);
        h.write_u8(num_params);
        if let Some(def_toks) = opt_default {
            h.write_u8(1);
            h.write_u64(def_toks.len() as u64);
            for t in def_toks.iter() {
                h.write_u128(t.hash128());
            }
        } else {
            h.write_u8(0);
        }
        if let Some(pat) = pattern {
            h.write_u8(1);
            h.write_u64(pat.len() as u64);
            for p in pat.iter() {
                match p {
                    DefPatPart::Param(idx) => {
                        h.write_u8(1);
                        h.write_u8(*idx);
                    }
                    DefPatPart::Literal(s) => {
                        h.write_u8(2);
                        h.write_bytes(s.as_bytes());
                    }
                }
            }
        } else {
            h.write_u8(0);
        }
        h.write_u64(body.len() as u64);
        for t in body {
            h.write_u128(t.hash128());
        }
        h.finish()
    }

    pub(crate) fn simple(
        num_params: u8,
        opt_default: Option<Arc<[CstToken]>>,
        body: Arc<[CstToken]>,
    ) -> Self {
        let def_hash128 = Self::compute_hash(num_params, &opt_default, &None, &body);
        Self {
            num_params,
            opt_default,
            pattern: None,
            body,
            def_hash128,
        }
    }

    pub(crate) fn undefined_tombstone() -> Self {
        Self::simple(
            0,
            None,
            Arc::from([CstToken::new(
                crate::cst::TokenKind::ControlWord,
                "\\@undefined@",
            )]),
        )
    }

    #[inline]
    pub(crate) fn is_undefined_tombstone(&self) -> bool {
        self.num_params == 0
            && self.opt_default.is_none()
            && self.pattern.is_none()
            && self.body.len() == 1
            && self.body[0].as_str() == "\\@undefined@"
    }
}

/// User-defined environment (`\newenvironment{name}[n][opt]{begin_toks}{end_toks}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UserEnvDef {
    pub(crate) num_params: u8,
    pub(crate) opt_default: Option<Arc<[CstToken]>>,
    pub(crate) open_toks: Arc<[CstToken]>,
    pub(crate) close_toks: Arc<[CstToken]>,
    pub(crate) def_hash128: u128,
}

/// Persistent Copy-on-Write scoped macro, environment, and color environment (**INV-3**).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroEnv {
    macros: Arc<BTreeMap<String, MacroDef>>,
    envs: Arc<BTreeMap<String, UserEnvDef>>,
    pub(crate) colors: Arc<BTreeMap<String, (PaintToken, u128)>>,
}

impl MacroEnv {
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub(crate) fn lookup_macro(&self, name: &str) -> Option<&MacroDef> {
        self.macros.get(name)
    }

    #[inline]
    pub(crate) fn lookup_env(&self, name: &str) -> Option<&UserEnvDef> {
        self.envs.get(name)
    }

    #[inline]
    pub(crate) fn lookup_color(&self, name: &str) -> Option<(PaintToken, u128)> {
        self.colors.get(name).copied()
    }

    pub(crate) fn define_macro(&mut self, name: String, def: MacroDef) {
        Arc::make_mut(&mut self.macros).insert(name, def);
    }

    pub(crate) fn define_env(&mut self, name: String, def: UserEnvDef) {
        Arc::make_mut(&mut self.envs).insert(name, def);
    }

    pub(crate) fn define_color(&mut self, name: String, token: PaintToken) {
        let mut h = Hasher128::new(0x434F_4C4F_525F_4445);
        match token {
            PaintToken::Inherit => h.write_u8(0),
            PaintToken::Semantic(slot) => {
                h.write_u8(1);
                h.write_u8(slot as u8);
            }
            PaintToken::FixedSrgb(r, g, b, a) => {
                h.write_u8(2);
                h.write_u32(u32::from_le_bytes([r, g, b, a]));
            }
        }
        Arc::make_mut(&mut self.colors).insert(name, (token, h.finish()));
    }

    pub(crate) fn merge_from(&mut self, delta: &MacroDelta) {
        if !delta.macros.is_empty() {
            let map = Arc::make_mut(&mut self.macros);
            for (k, v) in &delta.macros {
                map.insert(k.clone(), v.clone());
            }
        }
        if !delta.envs.is_empty() {
            let map = Arc::make_mut(&mut self.envs);
            for (k, v) in &delta.envs {
                map.insert(k.clone(), v.clone());
            }
        }
        if !delta.colors.is_empty() {
            let map = Arc::make_mut(&mut self.colors);
            for (k, v) in &delta.colors {
                map.insert(k.clone(), *v);
            }
        }
    }

    pub(crate) fn env_hash128(&self) -> u128 {
        let mut h = Hasher128::new(0x4D41_4352_4F5F_454E);
        h.write_u64(self.macros.len() as u64);
        for (k, v) in self.macros.iter() {
            h.write_bytes(k.as_bytes());
            h.write_u128(v.def_hash128);
        }
        h.write_u64(self.envs.len() as u64);
        for (k, v) in self.envs.iter() {
            h.write_bytes(k.as_bytes());
            h.write_u128(v.def_hash128);
        }
        h.write_u64(self.colors.len() as u64);
        for (k, (_, ch)) in self.colors.iter() {
            h.write_bytes(k.as_bytes());
            h.write_u128(*ch);
        }
        h.finish()
    }
}

/// Global definitions (`\gdef`, `\xdef`, `\global\def`, `\definecolor`) escaping `{...}`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroDelta {
    pub(crate) macros: BTreeMap<String, MacroDef>,
    pub(crate) envs: BTreeMap<String, UserEnvDef>,
    pub(crate) colors: BTreeMap<String, (PaintToken, u128)>,
}

impl MacroDelta {
    #[inline]
    pub fn has_entries(&self) -> bool {
        !self.macros.is_empty() || !self.envs.is_empty() || !self.colors.is_empty()
    }

    pub(crate) fn merge_from(&mut self, other: &Self) {
        if !other.macros.is_empty() {
            self.macros
                .extend(other.macros.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        if !other.envs.is_empty() {
            self.envs
                .extend(other.envs.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        if !other.colors.is_empty() {
            self.colors
                .extend(other.colors.iter().map(|(k, v)| (k.clone(), *v)));
        }
    }
}

/// Namespace of a symbol probed against [`MacroEnv`].
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProbeSpace {
    Macro = 0,
    Env = 1,
    Color = 2,
}

/// Dependency firewall recording both positive (`Some(hash128)`) and **negative**
/// (`None`) probes into [`MacroEnv`] during Stage-2 lowering (**INV-3**).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroReadSet {
    probes: BTreeMap<(ProbeSpace, String), Option<u128>>,
}

impl MacroReadSet {
    #[inline]
    pub fn record(&mut self, space: ProbeSpace, name: &str, found_hash: Option<u128>) {
        // First probe in a scope captures the external binding before any local shadowing!
        let key = (space, name.to_owned());
        self.probes.entry(key).or_insert(found_hash);
    }

    pub fn extend_outer(&mut self, child_reads: &Self, local_defs: &MacroDelta) {
        for ((space, name), expected) in &child_reads.probes {
            let shadowed = match space {
                ProbeSpace::Macro => local_defs.macros.contains_key(name),
                ProbeSpace::Env => local_defs.envs.contains_key(name),
                ProbeSpace::Color => local_defs.colors.contains_key(name),
            };
            if !shadowed {
                self.probes
                    .entry((*space, name.clone()))
                    .or_insert(*expected);
            }
        }
    }

    /// Validates that every recorded positive AND negative probe matches `env`.
    pub fn matches_env(&self, env: &MacroEnv) -> bool {
        for ((space, name), expected) in &self.probes {
            let actual = match space {
                ProbeSpace::Macro => env.lookup_macro(name).map(|d| d.def_hash128),
                ProbeSpace::Env => env.lookup_env(name).map(|d| d.def_hash128),
                ProbeSpace::Color => env.lookup_color(name).map(|(_, h)| h),
            };
            if &actual != expected {
                return false;
            }
        }
        true
    }
}

// ============================================================================
// Position-Independent Semantic IR (`SemanticNode`, INV-3 & INV-4)
// ============================================================================

/// Child item inside a sequence [`SemanticNode`], storing parent-relative UTF-8 spans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SemanticItem {
    pub(crate) rel_src_start: u32,
    pub(crate) src_len: u32,
    pub(crate) node: Arc<SemanticNode>,
}

/// Rule stroke style for boxes and table dividers.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum StrokeKind {
    #[default]
    None = 0,
    Solid = 1,
    Dashed = 2,
}

/// Column descriptor in a [`TableSpec`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ColSpec {
    pub(crate) align: ColPlacement,
    pub(crate) gap_after: SemDim,
}

/// Row descriptor in a [`TableSpec`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TableRow {
    pub(crate) cells: Arc<[SemanticItem]>,
    pub(crate) extra_space: SemDim,
    pub(crate) row_surface: PaintToken,
    pub(crate) cell_surfaces: Arc<[PaintToken]>,
    pub(crate) col0_placement: Option<ColPlacement>,
}

/// Preamble slot in an `array` / `darray` table, preserving `@{...}` and `!{...}` items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TableSlot {
    /// User-supplied cell column (`l`, `c`, `r`, `p`, `m`, `b`, `w`, `W`).
    UserCol {
        col_idx: usize,
        align: ColPlacement,
        left_pad_em: EmUnit,
        right_pad_em: EmUnit,
    },
    /// Intercolumn or outer-edge template item (`@{...}` or `!{...}`).
    ExtraCol {
        min_user_cols: usize,
        item: Option<SemanticItem>,
        left_pad_em: EmUnit,
        right_pad_em: EmUnit,
    },
}

impl TableSlot {
    #[inline]
    pub(crate) fn left_pad_em(&self) -> EmUnit {
        match self {
            Self::UserCol { left_pad_em, .. } | Self::ExtraCol { left_pad_em, .. } => *left_pad_em,
        }
    }

    #[inline]
    pub(crate) fn right_pad_em(&self) -> EmUnit {
        match self {
            Self::UserCol { right_pad_em, .. } | Self::ExtraCol { right_pad_em, .. } => {
                *right_pad_em
            }
        }
    }
}

/// Complete semantic specification of an `amsmath` / `array` grid (**INV-6**).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TableSpec {
    pub(crate) env_name: String,
    pub(crate) rows: Arc<[TableRow]>,
    pub(crate) cols: Arc<[ColSpec]>,
    pub(crate) array_slots: Option<Arc<[TableSlot]>>,
    pub(crate) cell_style: Option<MathLevel>,
    pub(crate) cell_cramped: bool,
    pub(crate) anchor: VertAnchor,
    pub(crate) open_delim: Option<char>,
    pub(crate) close_delim: Option<char>,
    pub(crate) row_baseline_em: EmUnit,
    pub(crate) row_line_gap_em: EmUnit,
    pub(crate) strut_ascent_em: EmUnit,
    pub(crate) strut_descent_em: EmUnit,
    pub(crate) edge_pad_em: EmUnit,
    pub(crate) min_width: Option<SemDim>,
    /// Per-column background fills from `>{\columncolor...}`.
    pub(crate) col_surfaces: Arc<[PaintToken]>,
    /// Horizontal rules before row `r` (`0..=rows.len()`).
    pub(crate) h_rules: Arc<[StrokeKind]>,
    /// Optional multi-rule runs (`\hline\hline`) per row boundary (`0..=rows.len()`).
    pub(crate) h_rule_runs: Option<Arc<[Arc<[StrokeKind]>]>>,
    /// Vertical rules before col/slot `c` (`0..=cols_or_slots.len()`).
    pub(crate) v_rules: Arc<[StrokeKind]>,
    /// Alternating right/left alignment pairs (`align`, `aligned`, `alignat`, `split`).
    pub(crate) is_pair_alignment: bool,
    /// Plain TeX `\matrix`: `\mathstrut` height/depth on first and last row.
    pub(crate) mathstrut: bool,
    /// Rows created by `\intertext` / `\shortintertext` (`true` at row index `r`).
    pub(crate) intertexts: Arc<[bool]>,
    /// `empheq` `left`/`right` or `numcases` `[lhs, brace]` placed before and after the grid.
    pub(crate) sides: Option<Box<[SemanticItem; 2]>>,
}

/// Semantic `\enclose{notations}[attributes]{body}` specification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EncloseSpec {
    pub(crate) notations: Arc<[crate::enclose_util::Notation]>,
    pub(crate) body: SemanticItem,
    pub(crate) padding: Option<SemDim>,
    pub(crate) thickness: Option<SemDim>,
    pub(crate) arrowhead: [EmUnit; 3],
    pub(crate) stroke_ink: PaintToken,
    pub(crate) surface: PaintToken,
    pub(crate) class: SemAtomClass,
}

/// Inference line style in `bussproofs` proof trees.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum ProofLineSpec {
    None = 0,
    #[default]
    Solid = 1,
    Dashed = 2,
    Dotted = 3,
    Double = 4,
}

/// Semantic inference step in a `bussproofs` proof tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InferenceSpec {
    pub(crate) premises: Arc<[SemanticItem]>,
    pub(crate) conclusion: SemanticItem,
    pub(crate) left: Option<SemanticItem>,
    pub(crate) right: Option<SemanticItem>,
    pub(crate) line: ProofLineSpec,
    pub(crate) root_at_top: bool,
}

/// Semantic tag form (`\newtagform{name}[format]{left}{right}` or `tagformat` template).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagFormSpec {
    pub(crate) left_source: String,
    pub(crate) left: SemanticItem,
    pub(crate) right_source: String,
    pub(crate) right: SemanticItem,
    pub(crate) format: String,
}

impl TagFormSpec {
    #[inline]
    pub(crate) fn apply_plain(&self, tag: &str) -> String {
        format!("{}{tag}{}", self.left_source, self.right_source)
    }
}

/// Per-row / per-equation tag metadata collected during Stage-2 lowering.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowTagSpec {
    /// Explicit `\tag{...}` (`false`) or `\tag*{...}` (`true`), storing `(plain_source, lowered_item, starred)`.
    pub(crate) explicit_tag: Option<(String, SemanticItem, bool)>,
    pub(crate) no_tag: bool,
    pub(crate) label: Option<String>,
    pub(crate) raise: Option<SemDim>,
}

/// Horizontal column-pair distribution mode for display alignments (`amsmath`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum PairSpacingSpec {
    #[default]
    Natural = 0,
    Fixed = 1,
    Spread = 2,
    Flush = 3,
}

/// Kind of display equation environment for equation numbering & tag placement.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum EquationKindSpec {
    #[default]
    Display = 0,
    Equation = 1,
    Align = 2,
    Gather = 3,
    Multline = 4,
}

/// Top-level equation environment metadata produced by strict/document lowering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EquationEnvSpec {
    pub(crate) kind: EquationKindSpec,
    pub(crate) numbered: bool,
    pub(crate) sub_numbered: bool,
    pub(crate) tags_left: bool,
    pub(crate) spacing: PairSpacingSpec,
    /// `Some(table)` for `Align`, `Gather`, `Multline`; `None` when `root` holds the body directly (`Display`, `Equation`).
    pub(crate) table: Option<Box<TableSpec>>,
    pub(crate) tags: Vec<RowTagSpec>,
    pub(crate) tag_forms: Vec<TagFormSpec>,
    pub(crate) shoves: Vec<Option<ColPlacement>>,
}

/// Post-parse tag configuration (`\usetagform`, `tagformat`, `\setOptions{tagSide=...}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TaggingSpec {
    pub(crate) form: TagFormSpec,
    pub(crate) number_template: Option<String>,
    /// `Some(true)` = left, `Some(false)` = right, `None` = follow `RenderOptions::tag_side`.
    pub(crate) side_left: Option<bool>,
}

/// Output of `RenderEngine::compile_strict` for single-formula and document rendering.
#[derive(Clone, Debug)]
pub(crate) struct LoweredFormula {
    pub(crate) root: Arc<SemanticNode>,
    pub(crate) equation: Option<EquationEnvSpec>,
    pub(crate) tagging: TaggingSpec,
    pub(crate) env_after: MacroEnv,
}

/// Strict TeX parse error carrying MathJax error ID, message, and UTF-8 byte offset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StrictParseError {
    pub(crate) id: &'static str,
    pub(crate) message: String,
    pub(crate) offset: usize,
}

/// Semantic math construct lowered from CST after scoped macro expansion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SemanticKind {
    /// Horizontal sequence of positioned items (`Root`, `{...}` body, numerator, cell).
    Row {
        items: Arc<[SemanticItem]>,
        is_brace_scope: bool,
        edit_zone: bool,
    },
    /// Leaf math/text character resolved to codepoint, alphabet, and spacing class.
    Sym {
        raw_ch: char,
        styled_ch: char,
        font: FontChoice,
        bold_mode: bool,
        in_text: bool,
        class: SemAtomClass,
    },
    /// Large operator (`\sum`, `\int`) or upright multi-letter operator (`\sin`, `\lim`).
    OpAtom {
        large_ch: Option<char>,
        small_ch: Option<char>,
        label: Option<String>,
        body: Option<SemanticItem>,
        limits: SemLimits,
    },
    /// Superscript and/or subscript attached to `base`.
    Scripts {
        base: SemanticItem,
        sup: Option<SemanticItem>,
        sub: Option<SemanticItem>,
        is_prescript: bool,
    },
    /// `\sideset{_a^b}{_c^d}\sum`
    SideSet {
        left_sup: Option<SemanticItem>,
        left_sub: Option<SemanticItem>,
        right_sup: Option<SemanticItem>,
        right_sub: Option<SemanticItem>,
        op: SemanticItem,
    },
    /// Generalized fraction / binomial (`\frac`, `\dfrac`, `\tfrac`, `\cfrac`, `\binom`, `\over`, `\choose`, `\genfrac`).
    Frac {
        num: SemanticItem,
        den: SemanticItem,
        rule_thickness: Option<SemDim>,
        forced_style: Option<MathLevel>,
        size_factor: Option<EmUnit>,
        frac_ink: Option<PaintToken>,
        open_delim: Option<char>,
        close_delim: Option<char>,
        num_align: ColPlacement,
        den_align: ColPlacement,
        nice: bool,
    },
    /// Square or nth radical (`\sqrt{x}`, `\sqrt[n]{x}`).
    Radical {
        deg: Option<SemanticItem>,
        body: SemanticItem,
    },
    /// Auto-sized `\left ... \middle ... \right` group.
    DelimGroup {
        open_delim: Option<char>,
        open_span: (u32, u32),
        /// Segments split by `\middle` delimiters: `segments.len() == middles.len() + 1`.
        segments: Arc<[SemanticItem]>,
        middles: Arc<[(Option<char>, u32, u32)]>,
        close_delim: Option<char>,
        close_span: (u32, u32),
    },
    /// Fixed-size delimiter (`\big`, `\Big`, `\bigg`, `\Bigg` + `l/r/m`).
    FixedDelim {
        delim: Option<char>,
        target_total_em: EmUnit,
        class: SemAtomClass,
    },
    /// Math accent (`\hat`, `\widehat`, `\vec`, `\tilde`, ...).
    Accent {
        accent_ch: char,
        wide: bool,
        body: SemanticItem,
    },
    /// Horizontal over/under line (`\overline`, `\underline`).
    BarLine { over: bool, body: SemanticItem },
    /// Stretchy horizontal brace/bracket/arrow over or under `body` (`\overbrace`, `\underbrace`, `\overbracket`, ...).
    HorizBrace {
        ch: char,
        over: bool,
        is_square_bracket: bool,
        limits: bool,
        rule_thickness: Option<SemDim>,
        arm_len: Option<SemDim>,
        body: SemanticItem,
    },
    /// `\overset`, `\underset`, `\stackrel`
    Stack {
        base: SemanticItem,
        over: Option<SemanticItem>,
        under: Option<SemanticItem>,
        class: SemAtomClass,
    },
    /// Extensible arrow (`\xrightarrow[under]{over}`, `\xleftarrow`, `\xLeftrightarrow`, `\Newextarrow`).
    ExtArrow {
        arrow_ch: char,
        over: Option<SemanticItem>,
        under: Option<SemanticItem>,
        min_width_em: EmUnit,
        custom_kerns_mu: Option<(u16, u16)>,
    },
    /// Explicit inline style/size/color switch affecting subsequent siblings in the enclosing `Row`!
    StyleChange {
        style: Option<MathLevel>,
        cramped: Option<bool>,
        scale_factor: Option<EmUnit>,
        ink: Option<PaintToken>,
        non_script: bool,
    },
    /// Scoped color / box / border wrapper (`\textcolor`, `\colorbox`, `\fcolorbox`, `\boxed`, `\fbox`, `\framebox`, `\makebox`, `\bbox`, `\enclose`).
    Boxed {
        body: SemanticItem,
        ink: PaintToken,
        surface: PaintToken,
        border_ink: PaintToken,
        border_thickness: SemDim,
        border_dashed: bool,
        /// Bitmask of active border sides (`0x0F` = all 4: `1`=top, `2`=right, `4`=bottom, `8`=left).
        border_sides: u8,
        padding: SemDim,
        width_override: Option<SemDim>,
        placement: ColPlacement,
        class: SemAtomClass,
    },
    /// `\phantom`, `\hphantom`, `\vphantom`
    Phantom {
        body: SemanticItem,
        keep_w: bool,
        keep_v: bool,
    },
    /// `\smash`, `\smash[t]`, `\smash[b]`
    Smash {
        body: SemanticItem,
        zero_ascent: bool,
        zero_descent: bool,
    },
    /// `\llap`, `\rlap`, `\clap`, `\mathclap`
    Lap {
        align: ColPlacement,
        body: SemanticItem,
    },
    /// `\raise`, `\lower`, `\moveright`, `\moveleft`
    Shift {
        du: SemDim,
        dv: SemDim,
        body: SemanticItem,
    },
    /// Explicit horizontal space (`\,`, `\;`, `\!`, `\quad`, `\kern`, `\mkern`, `\hspace`).
    Kern(SemDim),
    /// Solid or invisible rule (`\rule[raise]{w}{h}`, `\strut`, `\mathstrut`).
    Rule {
        width: SemDim,
        ascent: SemDim,
        descent: SemDim,
        raise: SemDim,
        visible: bool,
    },
    /// `mathtools` `\xmathstrut[down]{up}` scaled relative to `(` in the active math style.
    XMathStrut {
        up_scale: EmUnit,
        down_scale: EmUnit,
    },
    /// `\vbox`, `\vtop`, `\vcenter`, `\parbox`, and `p{w}`/`m{w}`/`b{w}` paragraph boxes
    VBox {
        body: SemanticItem,
        anchor: VertAnchor,
        width: Option<SemDim>,
        is_text_par: bool,
    },
    /// Explicit line break (`\\`, `\newline`, `\break`) inside paragraph / vbox containers
    LineBreak,
    /// Interword text space (` ` breakable vs `~` non-breakable tie)
    WordSpace { breakable: bool },
    /// `\cancel`, `\bcancel`, `\xcancel`, `\cancelto`, `\enclose` strikes
    Strike {
        dir_mask: u8,
        body: SemanticItem,
        tip: Option<SemanticItem>,
        stroke_thickness: Option<SemDim>,
        stroke_ink: PaintToken,
        surface: PaintToken,
        padding: Option<SemDim>,
        class: SemAtomClass,
    },
    /// Explicit atom class wrapper (`\mathbin{...}`, `\mathrel{...}`, `\mathord{...}`, ...).
    ClassOverride {
        class: SemAtomClass,
        body: SemanticItem,
    },
    /// `\mathchoice{D}{T}{S}{SS}`
    MathChoice { choices: Box<[SemanticItem; 4]> },
    /// `\centernot` / `\centerOver`
    CenterOver {
        base: SemanticItem,
        over: SemanticItem,
        class: SemAtomClass,
    },
    /// `amsmath` / LaTeX tabular grid (`matrix`, `pmatrix`, `cases`, `array`, `align`, `gather`, ...).
    Table(Box<TableSpec>),
    /// Explicit line-break penalty (`\allowbreak` = 0, `\nobreak` = 10000, `\break` / top-level `\\` = -10000).
    Penalty(i32),
    /// Discretionary break (`\*` -> `\times` at end of broken line, zero width otherwise).
    Discretionary(SemanticItem),
    /// MathJax `indentalign` environment controlling broken display line alignment and shift.
    IndentAlign {
        body: SemanticItem,
        aligns: [ColPlacement; 3],
        shifts: [SemDim; 3],
    },
    /// `\ref{label}` (`eq_form: None`) or `\eqref{label}` (`eq_form: Some(...)`).
    Ref {
        label: String,
        eq_form: Option<Box<TagFormSpec>>,
        env_snapshot: MacroEnv,
    },
    /// `amsmath` `\hdotsfor[spread]{columns}` spanning `columns` cells in an array/matrix row.
    DotsFor { columns: u32, spread_em: EmUnit },
    /// `empheq` (`\empheqlbrace`, ...) and `numcases` display-height side delimiter.
    DisplayDelimiter {
        delim: Option<char>,
        open: bool,
        numcases: bool,
    },
    /// `bussproofs` `prooftree` / `\DisplayProof`.
    ProofTree { proofs: Arc<[SemanticItem]> },
    /// `bussproofs` inference step (`\UnaryInfC`, `\BinaryInfC`, ...).
    Inference(Box<InferenceSpec>),
    /// `bussproofs` sequent (`\Axiom$left \fCenter right$`).
    Sequent { parts: Box<[SemanticItem; 3]> },
    /// `mathtools` `\MTAboxedhalf{box}`: half the width of `box`, zero height/depth, nothing drawn.
    HalfPhantom(SemanticItem),
    /// MathJax `\enclose{notations}[attributes]{body}`.
    Enclose(Box<EncloseSpec>),
    /// Empty placeholder (`{}` in `\frac{}{x}`, `x^{}`, etc.) carrying an interactive `CaretStop`.
    Placeholder,
    /// Recoverable malformed TeX construct rendered as a visible `ErrorBox` without poisoning siblings.
    Malformed { label: String },
}

/// Origin-independent, hash-consed Stage-2 semantic node (**INV-3** & **INV-5**).
#[derive(Clone, Debug, Eq)]
pub struct SemanticNode {
    pub src_len: u32,
    pub ir_hash128: u128,
    pub(crate) kind: SemanticKind,
}

impl PartialEq for SemanticNode {
    fn eq(&self, other: &Self) -> bool {
        if self.ir_hash128 != other.ir_hash128 || self.src_len != other.src_len {
            return false;
        }
        let mut stack: Vec<(&SemanticNode, &SemanticNode)> = vec![(self, other)];
        while let Some((a, b)) = stack.pop() {
            if std::ptr::eq(a, b) {
                continue;
            }
            if a.ir_hash128 != b.ir_hash128 || a.src_len != b.src_len {
                return false;
            }
            if !semantic_kind_shallow_eq(&a.kind, &b.kind, &mut stack) {
                return false;
            }
        }
        true
    }
}

fn push_item_pair<'a>(
    a: &'a SemanticItem,
    b: &'a SemanticItem,
    stack: &mut Vec<(&'a SemanticNode, &'a SemanticNode)>,
) -> bool {
    if a.rel_src_start != b.rel_src_start || a.src_len != b.src_len {
        return false;
    }
    if !Arc::ptr_eq(&a.node, &b.node) {
        if a.node.ir_hash128 != b.node.ir_hash128 || a.node.src_len != b.node.src_len {
            return false;
        }
        stack.push((&a.node, &b.node));
    }
    true
}

fn push_opt_item_pair<'a>(
    a: &'a Option<SemanticItem>,
    b: &'a Option<SemanticItem>,
    stack: &mut Vec<(&'a SemanticNode, &'a SemanticNode)>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(ia), Some(ib)) => push_item_pair(ia, ib, stack),
        _ => false,
    }
}

fn semantic_kind_shallow_eq<'a>(
    ka: &'a SemanticKind,
    kb: &'a SemanticKind,
    stack: &mut Vec<(&'a SemanticNode, &'a SemanticNode)>,
) -> bool {
    match (ka, kb) {
        (
            SemanticKind::Row {
                items: ia,
                is_brace_scope: ba,
                edit_zone: ea,
            },
            SemanticKind::Row {
                items: ib,
                is_brace_scope: bb,
                edit_zone: eb,
            },
        ) => {
            if ba != bb || ea != eb || ia.len() != ib.len() {
                return false;
            }
            if !Arc::ptr_eq(ia, ib) {
                for (x, z) in ia.iter().zip(ib.iter()) {
                    if !push_item_pair(x, z, stack) {
                        return false;
                    }
                }
            }
            true
        }
        (
            SemanticKind::Sym {
                raw_ch: ra,
                styled_ch: sa,
                font: fa,
                bold_mode: ba,
                in_text: ta,
                class: ca,
            },
            SemanticKind::Sym {
                raw_ch: rb,
                styled_ch: sb,
                font: fb,
                bold_mode: bb,
                in_text: tb,
                class: cb,
            },
        ) => ra == rb && sa == sb && fa == fb && ba == bb && ta == tb && ca == cb,
        (
            SemanticKind::OpAtom {
                large_ch: la,
                small_ch: sa,
                label: lba,
                body: ba,
                limits: lma,
            },
            SemanticKind::OpAtom {
                large_ch: lb,
                small_ch: sb,
                label: lbb,
                body: bb,
                limits: lmb,
            },
        ) => la == lb && sa == sb && lba == lbb && lma == lmb && push_opt_item_pair(ba, bb, stack),
        (
            SemanticKind::Scripts {
                base: ba,
                sup: spa,
                sub: sba,
                is_prescript: pa,
            },
            SemanticKind::Scripts {
                base: bb,
                sup: spb,
                sub: sbb,
                is_prescript: pb,
            },
        ) => {
            pa == pb
                && push_item_pair(ba, bb, stack)
                && push_opt_item_pair(spa, spb, stack)
                && push_opt_item_pair(sba, sbb, stack)
        }
        (
            SemanticKind::SideSet {
                left_sup: lspa,
                left_sub: lsba,
                right_sup: rspa,
                right_sub: rsba,
                op: oa,
            },
            SemanticKind::SideSet {
                left_sup: lspb,
                left_sub: lsbb,
                right_sup: rspb,
                right_sub: rsbb,
                op: ob,
            },
        ) => {
            push_opt_item_pair(lspa, lspb, stack)
                && push_opt_item_pair(lsba, lsbb, stack)
                && push_opt_item_pair(rspa, rspb, stack)
                && push_opt_item_pair(rsba, rsbb, stack)
                && push_item_pair(oa, ob, stack)
        }
        (
            SemanticKind::Frac {
                num: na,
                den: da,
                rule_thickness: rta,
                forced_style: fsa,
                size_factor: sfa,
                frac_ink: fia,
                open_delim: oda,
                close_delim: cda,
                num_align: naa,
                den_align: daa,
                nice: nca,
            },
            SemanticKind::Frac {
                num: nb,
                den: db,
                rule_thickness: rtb,
                forced_style: fsb,
                size_factor: sfb,
                frac_ink: fib,
                open_delim: odb,
                close_delim: cdb,
                num_align: nab,
                den_align: dab,
                nice: ncb,
            },
        ) => {
            rta == rtb
                && fsa == fsb
                && sfa == sfb
                && fia == fib
                && oda == odb
                && cda == cdb
                && naa == nab
                && daa == dab
                && nca == ncb
                && push_item_pair(na, nb, stack)
                && push_item_pair(da, db, stack)
        }
        (
            SemanticKind::Radical { deg: da, body: ba },
            SemanticKind::Radical { deg: db, body: bb },
        ) => push_opt_item_pair(da, db, stack) && push_item_pair(ba, bb, stack),
        (
            SemanticKind::DelimGroup {
                open_delim: oda,
                open_span: osa,
                segments: sa,
                middles: ma,
                close_delim: cda,
                close_span: csa,
            },
            SemanticKind::DelimGroup {
                open_delim: odb,
                open_span: osb,
                segments: sb,
                middles: mb,
                close_delim: cdb,
                close_span: csb,
            },
        ) => {
            if oda != odb
                || osa != osb
                || cda != cdb
                || csa != csb
                || ma != mb
                || sa.len() != sb.len()
            {
                return false;
            }
            if !Arc::ptr_eq(sa, sb) {
                for (x, z) in sa.iter().zip(sb.iter()) {
                    if !push_item_pair(x, z, stack) {
                        return false;
                    }
                }
            }
            true
        }
        (
            SemanticKind::FixedDelim {
                delim: da,
                target_total_em: ta,
                class: ca,
            },
            SemanticKind::FixedDelim {
                delim: db,
                target_total_em: tb,
                class: cb,
            },
        ) => da == db && ta == tb && ca == cb,
        (
            SemanticKind::Accent {
                accent_ch: ca,
                wide: wa,
                body: ba,
            },
            SemanticKind::Accent {
                accent_ch: cb,
                wide: wb,
                body: bb,
            },
        ) => ca == cb && wa == wb && push_item_pair(ba, bb, stack),
        (
            SemanticKind::BarLine { over: oa, body: ba },
            SemanticKind::BarLine { over: ob, body: bb },
        ) => oa == ob && push_item_pair(ba, bb, stack),
        (
            SemanticKind::HorizBrace {
                ch: ca,
                over: oa,
                is_square_bracket: sa,
                limits: la,
                rule_thickness: rta,
                arm_len: ala,
                body: ba,
            },
            SemanticKind::HorizBrace {
                ch: cb,
                over: ob,
                is_square_bracket: sb,
                limits: lb,
                rule_thickness: rtb,
                arm_len: alb,
                body: bb,
            },
        ) => {
            ca == cb
                && oa == ob
                && sa == sb
                && la == lb
                && rta == rtb
                && ala == alb
                && push_item_pair(ba, bb, stack)
        }
        (
            SemanticKind::Stack {
                base: ba,
                over: oa,
                under: ua,
                class: ca,
            },
            SemanticKind::Stack {
                base: bb,
                over: ob,
                under: ub,
                class: cb,
            },
        ) => {
            ca == cb
                && push_item_pair(ba, bb, stack)
                && push_opt_item_pair(oa, ob, stack)
                && push_opt_item_pair(ua, ub, stack)
        }
        (
            SemanticKind::ExtArrow {
                arrow_ch: ca,
                over: oa,
                under: ua,
                min_width_em: wa,
                custom_kerns_mu: ka,
            },
            SemanticKind::ExtArrow {
                arrow_ch: cb,
                over: ob,
                under: ub,
                min_width_em: wb,
                custom_kerns_mu: kb,
            },
        ) => {
            ca == cb
                && wa == wb
                && ka == kb
                && push_opt_item_pair(oa, ob, stack)
                && push_opt_item_pair(ua, ub, stack)
        }
        (
            SemanticKind::StyleChange {
                style: sa,
                cramped: ca,
                scale_factor: sfa,
                ink: ia,
                non_script: nsa,
            },
            SemanticKind::StyleChange {
                style: sb,
                cramped: cb,
                scale_factor: sfb,
                ink: ib,
                non_script: nsb,
            },
        ) => sa == sb && ca == cb && sfa == sfb && ia == ib && nsa == nsb,
        (
            SemanticKind::Boxed {
                body: ba,
                ink: ia,
                surface: sfa,
                border_ink: bia,
                border_thickness: bta,
                border_dashed: bda,
                border_sides: bsa,
                padding: pa,
                width_override: woa,
                placement: pla,
                class: ca,
            },
            SemanticKind::Boxed {
                body: bb,
                ink: ib,
                surface: sfb,
                border_ink: bib,
                border_thickness: btb,
                border_dashed: bdb,
                border_sides: bsb,
                padding: pb,
                width_override: wob,
                placement: plb,
                class: cb,
            },
        ) => {
            ia == ib
                && sfa == sfb
                && bia == bib
                && bta == btb
                && bda == bdb
                && bsa == bsb
                && pa == pb
                && woa == wob
                && pla == plb
                && ca == cb
                && push_item_pair(ba, bb, stack)
        }
        (
            SemanticKind::Phantom {
                body: ba,
                keep_w: kwa,
                keep_v: kva,
            },
            SemanticKind::Phantom {
                body: bb,
                keep_w: kwb,
                keep_v: kvb,
            },
        ) => kwa == kwb && kva == kvb && push_item_pair(ba, bb, stack),
        (
            SemanticKind::Smash {
                body: ba,
                zero_ascent: zaa,
                zero_descent: zda,
            },
            SemanticKind::Smash {
                body: bb,
                zero_ascent: zab,
                zero_descent: zdb,
            },
        ) => zaa == zab && zda == zdb && push_item_pair(ba, bb, stack),
        (
            SemanticKind::Lap {
                align: aa,
                body: ba,
            },
            SemanticKind::Lap {
                align: ab,
                body: bb,
            },
        ) => aa == ab && push_item_pair(ba, bb, stack),
        (
            SemanticKind::Shift {
                du: dua,
                dv: dva,
                body: ba,
            },
            SemanticKind::Shift {
                du: dub,
                dv: dvb,
                body: bb,
            },
        ) => dua == dub && dva == dvb && push_item_pair(ba, bb, stack),
        (SemanticKind::Kern(da), SemanticKind::Kern(db)) => da == db,
        (
            SemanticKind::Rule {
                width: wa,
                ascent: aa,
                descent: da,
                raise: ra,
                visible: va,
            },
            SemanticKind::Rule {
                width: wb,
                ascent: ab,
                descent: db,
                raise: rb,
                visible: vb,
            },
        ) => wa == wb && aa == ab && da == db && ra == rb && va == vb,
        (
            SemanticKind::XMathStrut {
                up_scale: ua,
                down_scale: da,
            },
            SemanticKind::XMathStrut {
                up_scale: ub,
                down_scale: db,
            },
        ) => ua == ub && da == db,
        (
            SemanticKind::VBox {
                body: ba,
                anchor: aa,
                width: wa,
                is_text_par: ta,
            },
            SemanticKind::VBox {
                body: bb,
                anchor: ab,
                width: wb,
                is_text_par: tb,
            },
        ) => aa == ab && wa == wb && ta == tb && push_item_pair(ba, bb, stack),
        (SemanticKind::LineBreak, SemanticKind::LineBreak) => true,
        (SemanticKind::WordSpace { breakable: ba }, SemanticKind::WordSpace { breakable: bb }) => {
            ba == bb
        }
        (
            SemanticKind::Strike {
                dir_mask: dma,
                body: ba,
                tip: ta,
                stroke_thickness: sta,
                stroke_ink: sia,
                surface: sfa,
                padding: pa,
                class: ca,
            },
            SemanticKind::Strike {
                dir_mask: dmb,
                body: bb,
                tip: tb,
                stroke_thickness: stb,
                stroke_ink: sib,
                surface: sfb,
                padding: pb,
                class: cb,
            },
        ) => {
            dma == dmb
                && sta == stb
                && sia == sib
                && sfa == sfb
                && pa == pb
                && ca == cb
                && push_item_pair(ba, bb, stack)
                && push_opt_item_pair(ta, tb, stack)
        }
        (
            SemanticKind::ClassOverride {
                class: ca,
                body: ba,
            },
            SemanticKind::ClassOverride {
                class: cb,
                body: bb,
            },
        ) => ca == cb && push_item_pair(ba, bb, stack),
        (SemanticKind::MathChoice { choices: ca }, SemanticKind::MathChoice { choices: cb }) => {
            for (x, z) in ca.iter().zip(cb.iter()) {
                if !push_item_pair(x, z, stack) {
                    return false;
                }
            }
            true
        }
        (
            SemanticKind::CenterOver {
                base: ba,
                over: oa,
                class: ca,
            },
            SemanticKind::CenterOver {
                base: bb,
                over: ob,
                class: cb,
            },
        ) => ca == cb && push_item_pair(ba, bb, stack) && push_item_pair(oa, ob, stack),
        (SemanticKind::Table(sa), SemanticKind::Table(sb)) => {
            if sa.env_name != sb.env_name
                || sa.cols != sb.cols
                || sa.cell_style != sb.cell_style
                || sa.cell_cramped != sb.cell_cramped
                || sa.anchor != sb.anchor
                || sa.open_delim != sb.open_delim
                || sa.close_delim != sb.close_delim
                || sa.row_baseline_em != sb.row_baseline_em
                || sa.row_line_gap_em != sb.row_line_gap_em
                || sa.strut_ascent_em != sb.strut_ascent_em
                || sa.strut_descent_em != sb.strut_descent_em
                || sa.edge_pad_em != sb.edge_pad_em
                || sa.min_width != sb.min_width
                || sa.col_surfaces != sb.col_surfaces
                || sa.h_rules != sb.h_rules
                || sa.h_rule_runs != sb.h_rule_runs
                || sa.v_rules != sb.v_rules
                || sa.is_pair_alignment != sb.is_pair_alignment
                || sa.mathstrut != sb.mathstrut
                || sa.intertexts != sb.intertexts
                || sa.rows.len() != sb.rows.len()
            {
                return false;
            }
            match (&sa.sides, &sb.sides) {
                (None, None) => {}
                (Some(sda), Some(sdb)) => {
                    if !push_item_pair(&sda[0], &sdb[0], stack)
                        || !push_item_pair(&sda[1], &sdb[1], stack)
                    {
                        return false;
                    }
                }
                _ => return false,
            }
            for (ra, rb) in sa.rows.iter().zip(sb.rows.iter()) {
                if ra.extra_space != rb.extra_space
                    || ra.row_surface != rb.row_surface
                    || ra.cell_surfaces != rb.cell_surfaces
                    || ra.col0_placement != rb.col0_placement
                    || ra.cells.len() != rb.cells.len()
                {
                    return false;
                }
                if !Arc::ptr_eq(&ra.cells, &rb.cells) {
                    for (ca, cb) in ra.cells.iter().zip(rb.cells.iter()) {
                        if !push_item_pair(ca, cb, stack) {
                            return false;
                        }
                    }
                }
            }
            match (&sa.array_slots, &sb.array_slots) {
                (None, None) => true,
                (Some(sla), Some(slb)) => {
                    if sla.len() != slb.len() {
                        return false;
                    }
                    for (xa, xb) in sla.iter().zip(slb.iter()) {
                        match (xa, xb) {
                            (
                                TableSlot::UserCol {
                                    col_idx: ia,
                                    align: aa,
                                    left_pad_em: la,
                                    right_pad_em: ra,
                                },
                                TableSlot::UserCol {
                                    col_idx: ib,
                                    align: ab,
                                    left_pad_em: lb,
                                    right_pad_em: rb,
                                },
                            ) => {
                                if ia != ib || aa != ab || la != lb || ra != rb {
                                    return false;
                                }
                            }
                            (
                                TableSlot::ExtraCol {
                                    min_user_cols: ma,
                                    item: ita,
                                    left_pad_em: la,
                                    right_pad_em: ra,
                                },
                                TableSlot::ExtraCol {
                                    min_user_cols: mb,
                                    item: itb,
                                    left_pad_em: lb,
                                    right_pad_em: rb,
                                },
                            ) => {
                                if ma != mb
                                    || la != lb
                                    || ra != rb
                                    || !push_opt_item_pair(ita, itb, stack)
                                {
                                    return false;
                                }
                            }
                            _ => return false,
                        }
                    }
                    true
                }
                _ => false,
            }
        }
        (SemanticKind::Penalty(pa), SemanticKind::Penalty(pb)) => pa == pb,
        (SemanticKind::Discretionary(da), SemanticKind::Discretionary(db)) => {
            push_item_pair(da, db, stack)
        }
        (
            SemanticKind::IndentAlign {
                body: ba,
                aligns: aa,
                shifts: sa,
            },
            SemanticKind::IndentAlign {
                body: bb,
                aligns: ab,
                shifts: sb,
            },
        ) => aa == ab && sa == sb && push_item_pair(ba, bb, stack),
        (
            SemanticKind::Ref {
                label: la,
                eq_form: fa,
                env_snapshot: ea,
            },
            SemanticKind::Ref {
                label: lb,
                eq_form: fb,
                env_snapshot: eb,
            },
        ) => {
            if la != lb || ea != eb {
                return false;
            }
            match (fa, fb) {
                (None, None) => true,
                (Some(tfa), Some(tfb)) => {
                    tfa.left_source == tfb.left_source
                        && tfa.right_source == tfb.right_source
                        && tfa.format == tfb.format
                        && push_item_pair(&tfa.left, &tfb.left, stack)
                        && push_item_pair(&tfa.right, &tfb.right, stack)
                }
                _ => false,
            }
        }
        (
            SemanticKind::DotsFor {
                columns: ca,
                spread_em: sa,
            },
            SemanticKind::DotsFor {
                columns: cb,
                spread_em: sb,
            },
        ) => ca == cb && sa == sb,
        (
            SemanticKind::DisplayDelimiter {
                delim: da,
                open: oa,
                numcases: na,
            },
            SemanticKind::DisplayDelimiter {
                delim: db,
                open: ob,
                numcases: nb,
            },
        ) => da == db && oa == ob && na == nb,
        (SemanticKind::ProofTree { proofs: pa }, SemanticKind::ProofTree { proofs: pb }) => {
            if pa.len() != pb.len() {
                return false;
            }
            if !Arc::ptr_eq(pa, pb) {
                for (x, z) in pa.iter().zip(pb.iter()) {
                    if !push_item_pair(x, z, stack) {
                        return false;
                    }
                }
            }
            true
        }
        (SemanticKind::Inference(ia), SemanticKind::Inference(ib)) => {
            if ia.line != ib.line
                || ia.root_at_top != ib.root_at_top
                || ia.premises.len() != ib.premises.len()
            {
                return false;
            }
            if !Arc::ptr_eq(&ia.premises, &ib.premises) {
                for (x, z) in ia.premises.iter().zip(ib.premises.iter()) {
                    if !push_item_pair(x, z, stack) {
                        return false;
                    }
                }
            }
            push_item_pair(&ia.conclusion, &ib.conclusion, stack)
                && push_opt_item_pair(&ia.left, &ib.left, stack)
                && push_opt_item_pair(&ia.right, &ib.right, stack)
        }
        (SemanticKind::Sequent { parts: pa }, SemanticKind::Sequent { parts: pb }) => {
            push_item_pair(&pa[0], &pb[0], stack)
                && push_item_pair(&pa[1], &pb[1], stack)
                && push_item_pair(&pa[2], &pb[2], stack)
        }
        (SemanticKind::HalfPhantom(ba), SemanticKind::HalfPhantom(bb)) => {
            push_item_pair(ba, bb, stack)
        }
        (SemanticKind::Enclose(ea), SemanticKind::Enclose(eb)) => {
            ea.notations == eb.notations
                && ea.padding == eb.padding
                && ea.thickness == eb.thickness
                && ea.arrowhead == eb.arrowhead
                && ea.stroke_ink == eb.stroke_ink
                && ea.surface == eb.surface
                && ea.class == eb.class
                && push_item_pair(&ea.body, &eb.body, stack)
        }
        (SemanticKind::Placeholder, SemanticKind::Placeholder) => true,
        (SemanticKind::Malformed { label: la }, SemanticKind::Malformed { label: lb }) => la == lb,
        _ => false,
    }
}

impl SemanticNode {
    pub(crate) fn new(src_len: u32, kind: SemanticKind) -> Self {
        let ir_hash128 = compute_semantic_hash(src_len, &kind);
        Self {
            src_len,
            ir_hash128,
            kind,
        }
    }
}

#[inline]
fn has_semantic_children(kind: &SemanticKind) -> bool {
    !matches!(
        kind,
        SemanticKind::Sym { .. }
            | SemanticKind::FixedDelim { .. }
            | SemanticKind::Placeholder
            | SemanticKind::Malformed { .. }
            | SemanticKind::Rule { .. }
            | SemanticKind::XMathStrut { .. }
            | SemanticKind::Kern(_)
            | SemanticKind::WordSpace { .. }
            | SemanticKind::StyleChange { .. }
            | SemanticKind::LineBreak
            | SemanticKind::Penalty(_)
            | SemanticKind::DotsFor { .. }
            | SemanticKind::DisplayDelimiter { .. }
            | SemanticKind::OpAtom { body: None, .. }
            | SemanticKind::ExtArrow {
                over: None,
                under: None,
                ..
            }
            | SemanticKind::Ref { eq_form: None, .. }
    )
}

impl Drop for SemanticNode {
    /// Iterative drop for deeply nested semantic trees without dummy heap allocations.
    fn drop(&mut self) {
        if !has_semantic_children(&self.kind) {
            return;
        }
        let mut stack: Vec<SemanticKind> = Vec::new();
        drain_semantic_children(&mut self.kind, &mut stack);
        while let Some(mut child_kind) = stack.pop() {
            drain_semantic_children(&mut child_kind, &mut stack);
        }
    }
}

fn drain_semantic_children(kind: &mut SemanticKind, out: &mut Vec<SemanticKind>) {
    let take_item = |item: &mut SemanticItem, out: &mut Vec<SemanticKind>| {
        if let Some(owned) = Arc::get_mut(&mut item.node)
            && has_semantic_children(&owned.kind)
        {
            out.push(std::mem::replace(
                &mut owned.kind,
                SemanticKind::Placeholder,
            ));
        }
    };

    match kind {
        SemanticKind::Row { items, .. } => {
            if let Some(slice) = Arc::get_mut(items) {
                for item in slice.iter_mut() {
                    take_item(item, out);
                }
            }
        }
        SemanticKind::OpAtom { body: Some(b), .. } => take_item(b, out),
        SemanticKind::Scripts { base, sup, sub, .. } => {
            take_item(base, out);
            if let Some(s) = sup {
                take_item(s, out);
            }
            if let Some(s) = sub {
                take_item(s, out);
            }
        }
        SemanticKind::SideSet {
            left_sup,
            left_sub,
            right_sup,
            right_sub,
            op,
        } => {
            for s in [left_sup, left_sub, right_sup, right_sub]
                .into_iter()
                .flatten()
            {
                take_item(s, out);
            }
            take_item(op, out);
        }
        SemanticKind::Frac { num, den, .. } => {
            take_item(num, out);
            take_item(den, out);
        }
        SemanticKind::Radical { deg, body } => {
            if let Some(d) = deg {
                take_item(d, out);
            }
            take_item(body, out);
        }
        SemanticKind::DelimGroup { segments, .. } => {
            if let Some(slice) = Arc::get_mut(segments) {
                for seg in slice.iter_mut() {
                    take_item(seg, out);
                }
            }
        }
        SemanticKind::Accent { body, .. }
        | SemanticKind::BarLine { body, .. }
        | SemanticKind::HorizBrace { body, .. }
        | SemanticKind::Boxed { body, .. }
        | SemanticKind::Phantom { body, .. }
        | SemanticKind::HalfPhantom(body)
        | SemanticKind::Smash { body, .. }
        | SemanticKind::Lap { body, .. }
        | SemanticKind::Shift { body, .. }
        | SemanticKind::VBox { body, .. }
        | SemanticKind::ClassOverride { body, .. }
        | SemanticKind::Discretionary(body)
        | SemanticKind::IndentAlign { body, .. } => take_item(body, out),
        SemanticKind::Enclose(enc) => take_item(&mut enc.body, out),
        SemanticKind::Stack {
            base, over, under, ..
        } => {
            take_item(base, out);
            if let Some(o) = over {
                take_item(o, out);
            }
            if let Some(u) = under {
                take_item(u, out);
            }
        }
        SemanticKind::ExtArrow { over, under, .. } => {
            if let Some(o) = over {
                take_item(o, out);
            }
            if let Some(u) = under {
                take_item(u, out);
            }
        }
        SemanticKind::Strike { body, tip, .. } => {
            take_item(body, out);
            if let Some(t) = tip {
                take_item(t, out);
            }
        }
        SemanticKind::MathChoice { choices } => {
            for c in choices.iter_mut() {
                take_item(c, out);
            }
        }
        SemanticKind::CenterOver { base, over, .. } => {
            take_item(base, out);
            take_item(over, out);
        }
        SemanticKind::Ref {
            eq_form: Some(tf), ..
        } => {
            take_item(&mut tf.left, out);
            take_item(&mut tf.right, out);
        }
        SemanticKind::ProofTree { proofs } => {
            if let Some(slice) = Arc::get_mut(proofs) {
                for p in slice.iter_mut() {
                    take_item(p, out);
                }
            }
        }
        SemanticKind::Inference(inf) => {
            if let Some(slice) = Arc::get_mut(&mut inf.premises) {
                for p in slice.iter_mut() {
                    take_item(p, out);
                }
            }
            take_item(&mut inf.conclusion, out);
            if let Some(l) = &mut inf.left {
                take_item(l, out);
            }
            if let Some(r) = &mut inf.right {
                take_item(r, out);
            }
        }
        SemanticKind::Sequent { parts } => {
            for p in parts.iter_mut() {
                take_item(p, out);
            }
        }
        SemanticKind::Table(spec) => {
            if let Some(sides) = &mut spec.sides {
                take_item(&mut sides[0], out);
                take_item(&mut sides[1], out);
            }
            if let Some(slots_arc) = &mut spec.array_slots
                && let Some(slots) = Arc::get_mut(slots_arc)
            {
                for slot in slots.iter_mut() {
                    if let TableSlot::ExtraCol {
                        item: Some(sep_it), ..
                    } = slot
                    {
                        take_item(sep_it, out);
                    }
                }
            }
            if let Some(rows) = Arc::get_mut(&mut spec.rows) {
                for row in rows.iter_mut() {
                    if let Some(cells) = Arc::get_mut(&mut row.cells) {
                        for cell in cells.iter_mut() {
                            take_item(cell, out);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

fn hash_paint(h: &mut Hasher128, p: PaintToken) {
    match p {
        PaintToken::Inherit => h.write_u8(0),
        PaintToken::Semantic(s) => {
            h.write_u8(1);
            h.write_u8(s as u8);
        }
        PaintToken::FixedSrgb(r, g, b, a) => {
            h.write_u8(2);
            h.write_u32(u32::from_le_bytes([r, g, b, a]));
        }
    }
}

fn hash_dim(h: &mut Hasher128, d: SemDim) {
    h.write_i32(d.value);
    h.write_u8(d.unit as u8);
}

fn hash_item(h: &mut Hasher128, item: &SemanticItem) {
    h.write_u32(item.rel_src_start);
    h.write_u32(item.src_len);
    h.write_u128(item.node.ir_hash128);
}

fn compute_semantic_hash(src_len: u32, kind: &SemanticKind) -> u128 {
    let mut h = Hasher128::new(0x5345_4D5F_4952_5632);
    h.write_u32(src_len);
    match kind {
        SemanticKind::Row {
            items,
            is_brace_scope,
            edit_zone,
        } => {
            h.write_u8(1);
            h.write_u8(u8::from(*is_brace_scope));
            h.write_u8(u8::from(*edit_zone));
            h.write_u64(items.len() as u64);
            for item in items.iter() {
                hash_item(&mut h, item);
            }
        }
        SemanticKind::Sym {
            raw_ch,
            styled_ch,
            font,
            bold_mode,
            in_text,
            class,
        } => {
            h.write_u8(2);
            h.write_u32(u32::from(*raw_ch));
            h.write_u32(u32::from(*styled_ch));
            h.write_u8(*font as u8);
            h.write_u8(u8::from(*bold_mode));
            h.write_u8(u8::from(*in_text));
            h.write_u8(*class as u8);
        }
        SemanticKind::OpAtom {
            large_ch,
            small_ch,
            label,
            body,
            limits,
        } => {
            h.write_u8(3);
            h.write_u32(large_ch.map_or(0, u32::from));
            h.write_u32(small_ch.map_or(0, u32::from));
            if let Some(s) = label {
                h.write_u8(1);
                h.write_bytes(s.as_bytes());
            } else {
                h.write_u8(0);
            }
            if let Some(b) = body {
                h.write_u8(1);
                hash_item(&mut h, b);
            } else {
                h.write_u8(0);
            }
            h.write_u8(*limits as u8);
        }
        SemanticKind::Scripts {
            base,
            sup,
            sub,
            is_prescript,
        } => {
            h.write_u8(4);
            h.write_u8(u8::from(*is_prescript));
            hash_item(&mut h, base);
            if let Some(s) = sup {
                h.write_u8(1);
                hash_item(&mut h, s);
            } else {
                h.write_u8(0);
            }
            if let Some(s) = sub {
                h.write_u8(1);
                hash_item(&mut h, s);
            } else {
                h.write_u8(0);
            }
        }
        SemanticKind::SideSet {
            left_sup,
            left_sub,
            right_sup,
            right_sub,
            op,
        } => {
            h.write_u8(5);
            for opt in [left_sup, left_sub, right_sup, right_sub] {
                if let Some(s) = opt {
                    h.write_u8(1);
                    hash_item(&mut h, s);
                } else {
                    h.write_u8(0);
                }
            }
            hash_item(&mut h, op);
        }
        SemanticKind::Frac {
            num,
            den,
            rule_thickness,
            forced_style,
            size_factor,
            frac_ink,
            open_delim,
            close_delim,
            num_align,
            den_align,
            nice,
        } => {
            h.write_u8(6);
            hash_item(&mut h, num);
            hash_item(&mut h, den);
            if let Some(rt) = rule_thickness {
                h.write_u8(1);
                hash_dim(&mut h, *rt);
            } else {
                h.write_u8(0);
            }
            h.write_u8(forced_style.map_or(255, |s| s as u8));
            h.write_i32(size_factor.unwrap_or(-1));
            if let Some(p) = frac_ink {
                h.write_u8(1);
                hash_paint(&mut h, *p);
            } else {
                h.write_u8(0);
            }
            h.write_u32(open_delim.map_or(0, u32::from));
            h.write_u32(close_delim.map_or(0, u32::from));
            h.write_u8(*num_align as u8);
            h.write_u8(*den_align as u8);
            h.write_u8(u8::from(*nice));
        }
        SemanticKind::Radical { deg, body } => {
            h.write_u8(7);
            if let Some(d) = deg {
                h.write_u8(1);
                hash_item(&mut h, d);
            } else {
                h.write_u8(0);
            }
            hash_item(&mut h, body);
        }
        SemanticKind::DelimGroup {
            open_delim,
            open_span,
            segments,
            middles,
            close_delim,
            close_span,
        } => {
            h.write_u8(8);
            h.write_u32(open_delim.map_or(0, u32::from));
            h.write_u32(open_span.0);
            h.write_u32(open_span.1);
            h.write_u32(close_delim.map_or(0, u32::from));
            h.write_u32(close_span.0);
            h.write_u32(close_span.1);
            h.write_u64(segments.len() as u64);
            for seg in segments.iter() {
                hash_item(&mut h, seg);
            }
            h.write_u64(middles.len() as u64);
            for (ch, s, l) in middles.iter() {
                h.write_u32(ch.map_or(0, u32::from));
                h.write_u32(*s);
                h.write_u32(*l);
            }
        }
        SemanticKind::FixedDelim {
            delim,
            target_total_em,
            class,
        } => {
            h.write_u8(9);
            h.write_u32(delim.map_or(0, u32::from));
            h.write_i32(*target_total_em);
            h.write_u8(*class as u8);
        }
        SemanticKind::Accent {
            accent_ch,
            wide,
            body,
        } => {
            h.write_u8(10);
            h.write_u32(u32::from(*accent_ch));
            h.write_u8(u8::from(*wide));
            hash_item(&mut h, body);
        }
        SemanticKind::BarLine { over, body } => {
            h.write_u8(11);
            h.write_u8(u8::from(*over));
            hash_item(&mut h, body);
        }
        SemanticKind::HorizBrace {
            ch,
            over,
            is_square_bracket,
            limits,
            rule_thickness,
            arm_len,
            body,
        } => {
            h.write_u8(12);
            h.write_u32(u32::from(*ch));
            h.write_u8(u8::from(*over));
            h.write_u8(u8::from(*is_square_bracket));
            h.write_u8(u8::from(*limits));
            if let Some(rt) = rule_thickness {
                h.write_u8(1);
                h.write_i32(rt.value);
                h.write_u8(rt.unit as u8);
            } else {
                h.write_u8(0);
            }
            if let Some(al) = arm_len {
                h.write_u8(1);
                h.write_i32(al.value);
                h.write_u8(al.unit as u8);
            } else {
                h.write_u8(0);
            }
            hash_item(&mut h, body);
        }
        SemanticKind::Stack {
            base,
            over,
            under,
            class,
        } => {
            h.write_u8(13);
            h.write_u8(*class as u8);
            hash_item(&mut h, base);
            if let Some(o) = over {
                h.write_u8(1);
                hash_item(&mut h, o);
            } else {
                h.write_u8(0);
            }
            if let Some(u) = under {
                h.write_u8(1);
                hash_item(&mut h, u);
            } else {
                h.write_u8(0);
            }
        }
        SemanticKind::ExtArrow {
            arrow_ch,
            over,
            under,
            min_width_em,
            custom_kerns_mu,
        } => {
            h.write_u8(14);
            h.write_u32(u32::from(*arrow_ch));
            h.write_i32(*min_width_em);
            if let Some((l, r)) = custom_kerns_mu {
                h.write_u8(1);
                h.write_u32((u32::from(*l) << 16) | u32::from(*r));
            } else {
                h.write_u8(0);
            }
            if let Some(o) = over {
                h.write_u8(1);
                hash_item(&mut h, o);
            } else {
                h.write_u8(0);
            }
            if let Some(u) = under {
                h.write_u8(1);
                hash_item(&mut h, u);
            } else {
                h.write_u8(0);
            }
        }
        SemanticKind::StyleChange {
            style,
            cramped,
            scale_factor,
            ink,
            non_script,
        } => {
            h.write_u8(15);
            h.write_u8(style.map_or(255, |s| s as u8));
            h.write_u8(cramped.map_or(255, u8::from));
            h.write_i32(scale_factor.unwrap_or(-1));
            if let Some(p) = ink {
                h.write_u8(1);
                hash_paint(&mut h, *p);
            } else {
                h.write_u8(0);
            }
            h.write_u8(u8::from(*non_script));
        }
        SemanticKind::Boxed {
            body,
            ink,
            surface,
            border_ink,
            border_thickness,
            border_dashed,
            border_sides,
            padding,
            width_override,
            placement,
            class,
        } => {
            h.write_u8(16);
            hash_item(&mut h, body);
            hash_paint(&mut h, *ink);
            hash_paint(&mut h, *surface);
            hash_paint(&mut h, *border_ink);
            hash_dim(&mut h, *border_thickness);
            h.write_u8(u8::from(*border_dashed));
            h.write_u8(*border_sides);
            hash_dim(&mut h, *padding);
            if let Some(w) = width_override {
                h.write_u8(1);
                hash_dim(&mut h, *w);
            } else {
                h.write_u8(0);
            }
            h.write_u8(*placement as u8);
            h.write_u8(*class as u8);
        }
        SemanticKind::Phantom {
            body,
            keep_w,
            keep_v,
        } => {
            h.write_u8(17);
            h.write_u8(u8::from(*keep_w));
            h.write_u8(u8::from(*keep_v));
            hash_item(&mut h, body);
        }
        SemanticKind::Smash {
            body,
            zero_ascent,
            zero_descent,
        } => {
            h.write_u8(18);
            h.write_u8(u8::from(*zero_ascent));
            h.write_u8(u8::from(*zero_descent));
            hash_item(&mut h, body);
        }
        SemanticKind::Lap { align, body } => {
            h.write_u8(19);
            h.write_u8(*align as u8);
            hash_item(&mut h, body);
        }
        SemanticKind::Shift { du, dv, body } => {
            h.write_u8(20);
            hash_dim(&mut h, *du);
            hash_dim(&mut h, *dv);
            hash_item(&mut h, body);
        }
        SemanticKind::Kern(d) => {
            h.write_u8(21);
            hash_dim(&mut h, *d);
        }
        SemanticKind::Rule {
            width,
            ascent,
            descent,
            raise,
            visible,
        } => {
            h.write_u8(22);
            hash_dim(&mut h, *width);
            hash_dim(&mut h, *ascent);
            hash_dim(&mut h, *descent);
            hash_dim(&mut h, *raise);
            h.write_u8(u8::from(*visible));
        }
        SemanticKind::XMathStrut {
            up_scale,
            down_scale,
        } => {
            h.write_u8(30);
            h.write_i32(*up_scale);
            h.write_i32(*down_scale);
        }
        SemanticKind::VBox {
            body,
            anchor,
            width,
            is_text_par,
        } => {
            h.write_u8(31);
            h.write_u8(*anchor as u8);
            h.write_u8(u8::from(*is_text_par));
            if let Some(w) = width {
                h.write_u8(1);
                hash_dim(&mut h, *w);
            } else {
                h.write_u8(0);
            }
            hash_item(&mut h, body);
        }
        SemanticKind::LineBreak => {
            h.write_u8(33);
        }
        SemanticKind::WordSpace { breakable } => {
            h.write_u8(34);
            h.write_u8(u8::from(*breakable));
        }
        SemanticKind::Strike {
            dir_mask,
            body,
            tip,
            stroke_thickness,
            stroke_ink,
            surface,
            padding,
            class,
        } => {
            h.write_u8(23);
            h.write_u8(*dir_mask);
            hash_item(&mut h, body);
            if let Some(t) = tip {
                h.write_u8(1);
                hash_item(&mut h, t);
            } else {
                h.write_u8(0);
            }
            if let Some(st) = stroke_thickness {
                h.write_u8(1);
                hash_dim(&mut h, *st);
            } else {
                h.write_u8(0);
            }
            hash_paint(&mut h, *stroke_ink);
            hash_paint(&mut h, *surface);
            if let Some(pad) = padding {
                h.write_u8(1);
                hash_dim(&mut h, *pad);
            } else {
                h.write_u8(0);
            }
            h.write_u8(*class as u8);
        }
        SemanticKind::ClassOverride { class, body } => {
            h.write_u8(24);
            h.write_u8(*class as u8);
            hash_item(&mut h, body);
        }
        SemanticKind::MathChoice { choices } => {
            h.write_u8(25);
            for ch in choices.iter() {
                hash_item(&mut h, ch);
            }
        }
        SemanticKind::CenterOver { base, over, class } => {
            h.write_u8(26);
            h.write_u8(*class as u8);
            hash_item(&mut h, base);
            hash_item(&mut h, over);
        }
        SemanticKind::Table(spec) => {
            h.write_u8(27);
            h.write_bytes(spec.env_name.as_bytes());
            h.write_u8(spec.cell_style.map_or(255, |s| s as u8));
            h.write_u8(u8::from(spec.cell_cramped));
            h.write_u8(spec.anchor as u8);
            h.write_u32(spec.open_delim.map_or(0, u32::from));
            h.write_u32(spec.close_delim.map_or(0, u32::from));
            h.write_i32(spec.row_baseline_em);
            h.write_i32(spec.row_line_gap_em);
            h.write_i32(spec.strut_ascent_em);
            h.write_i32(spec.strut_descent_em);
            h.write_i32(spec.edge_pad_em);
            if let Some(mw) = spec.min_width {
                h.write_u8(1);
                hash_dim(&mut h, mw);
            } else {
                h.write_u8(0);
            }
            h.write_u8(u8::from(spec.is_pair_alignment));
            h.write_u8(u8::from(spec.mathstrut));
            h.write_u64(spec.intertexts.len() as u64);
            for b in spec.intertexts.iter() {
                h.write_u8(u8::from(*b));
            }
            if let Some(sides) = &spec.sides {
                h.write_u8(1);
                hash_item(&mut h, &sides[0]);
                hash_item(&mut h, &sides[1]);
            } else {
                h.write_u8(0);
            }
            h.write_u64(spec.col_surfaces.len() as u64);
            for p in spec.col_surfaces.iter() {
                hash_paint(&mut h, *p);
            }
            h.write_u64(spec.cols.len() as u64);
            for c in spec.cols.iter() {
                h.write_u8(c.align as u8);
                hash_dim(&mut h, c.gap_after);
            }
            if let Some(slots) = &spec.array_slots {
                h.write_u8(1);
                h.write_u64(slots.len() as u64);
                for slot in slots.iter() {
                    match slot {
                        TableSlot::UserCol {
                            col_idx,
                            align,
                            left_pad_em,
                            right_pad_em,
                        } => {
                            h.write_u8(1);
                            h.write_u64(*col_idx as u64);
                            h.write_u8(*align as u8);
                            h.write_i32(*left_pad_em);
                            h.write_i32(*right_pad_em);
                        }
                        TableSlot::ExtraCol {
                            min_user_cols,
                            item,
                            left_pad_em,
                            right_pad_em,
                        } => {
                            h.write_u8(2);
                            h.write_u64(*min_user_cols as u64);
                            h.write_i32(*left_pad_em);
                            h.write_i32(*right_pad_em);
                            if let Some(sep_it) = item {
                                h.write_u8(1);
                                hash_item(&mut h, sep_it);
                            } else {
                                h.write_u8(0);
                            }
                        }
                    }
                }
            } else {
                h.write_u8(0);
            }
            h.write_u64(spec.h_rules.len() as u64);
            for r in spec.h_rules.iter() {
                h.write_u8(*r as u8);
            }
            if let Some(runs) = &spec.h_rule_runs {
                h.write_u8(1);
                h.write_u64(runs.len() as u64);
                for run in runs.iter() {
                    h.write_u64(run.len() as u64);
                    for rk in run.iter() {
                        h.write_u8(*rk as u8);
                    }
                }
            } else {
                h.write_u8(0);
            }
            h.write_u64(spec.v_rules.len() as u64);
            for r in spec.v_rules.iter() {
                h.write_u8(*r as u8);
            }
            h.write_u64(spec.rows.len() as u64);
            for row in spec.rows.iter() {
                hash_dim(&mut h, row.extra_space);
                hash_paint(&mut h, row.row_surface);
                h.write_u64(row.cell_surfaces.len() as u64);
                for p in row.cell_surfaces.iter() {
                    hash_paint(&mut h, *p);
                }
                h.write_u8(row.col0_placement.map_or(255, |p| p as u8));
                h.write_u64(row.cells.len() as u64);
                for cell in row.cells.iter() {
                    hash_item(&mut h, cell);
                }
            }
        }
        SemanticKind::Penalty(p) => {
            h.write_u8(35);
            h.write_i32(*p);
        }
        SemanticKind::Discretionary(body) => {
            h.write_u8(36);
            hash_item(&mut h, body);
        }
        SemanticKind::IndentAlign {
            body,
            aligns,
            shifts,
        } => {
            h.write_u8(37);
            hash_item(&mut h, body);
            for a in aligns {
                h.write_u8(*a as u8);
            }
            for s in shifts {
                hash_dim(&mut h, *s);
            }
        }
        SemanticKind::Ref {
            label,
            eq_form,
            env_snapshot,
        } => {
            h.write_u8(38);
            h.write_bytes(label.as_bytes());
            if let Some(tf) = eq_form {
                h.write_u8(1);
                h.write_bytes(tf.left_source.as_bytes());
                hash_item(&mut h, &tf.left);
                h.write_bytes(tf.right_source.as_bytes());
                hash_item(&mut h, &tf.right);
                h.write_bytes(tf.format.as_bytes());
            } else {
                h.write_u8(0);
            }
            h.write_u128(env_snapshot.env_hash128());
        }
        SemanticKind::DotsFor { columns, spread_em } => {
            h.write_u8(39);
            h.write_u32(*columns);
            h.write_i32(*spread_em);
        }
        SemanticKind::DisplayDelimiter {
            delim,
            open,
            numcases,
        } => {
            h.write_u8(40);
            h.write_u32(delim.map_or(0, u32::from));
            h.write_u8(u8::from(*open));
            h.write_u8(u8::from(*numcases));
        }
        SemanticKind::ProofTree { proofs } => {
            h.write_u8(41);
            h.write_u64(proofs.len() as u64);
            for p in proofs.iter() {
                hash_item(&mut h, p);
            }
        }
        SemanticKind::Inference(inf) => {
            h.write_u8(42);
            h.write_u8(inf.line as u8);
            h.write_u8(u8::from(inf.root_at_top));
            h.write_u64(inf.premises.len() as u64);
            for p in inf.premises.iter() {
                hash_item(&mut h, p);
            }
            hash_item(&mut h, &inf.conclusion);
            if let Some(l) = &inf.left {
                h.write_u8(1);
                hash_item(&mut h, l);
            } else {
                h.write_u8(0);
            }
            if let Some(r) = &inf.right {
                h.write_u8(1);
                hash_item(&mut h, r);
            } else {
                h.write_u8(0);
            }
        }
        SemanticKind::Sequent { parts } => {
            h.write_u8(43);
            for p in parts.iter() {
                hash_item(&mut h, p);
            }
        }
        SemanticKind::HalfPhantom(body) => {
            h.write_u8(44);
            hash_item(&mut h, body);
        }
        SemanticKind::Enclose(enc) => {
            h.write_u8(45);
            h.write_u64(enc.notations.len() as u64);
            for &nt in enc.notations.iter() {
                h.write_u8(nt as u8);
            }
            hash_item(&mut h, &enc.body);
            if let Some(p) = enc.padding {
                h.write_u8(1);
                hash_dim(&mut h, p);
            } else {
                h.write_u8(0);
            }
            if let Some(th) = enc.thickness {
                h.write_u8(1);
                hash_dim(&mut h, th);
            } else {
                h.write_u8(0);
            }
            for &a in &enc.arrowhead {
                h.write_i32(a);
            }
            hash_paint(&mut h, enc.stroke_ink);
            hash_paint(&mut h, enc.surface);
            h.write_u8(enc.class as u8);
        }
        SemanticKind::Placeholder => h.write_u8(28),
        SemanticKind::Malformed { label } => {
            h.write_u8(29);
            h.write_bytes(label.as_bytes());
        }
    }
    h.finish()
}

// ============================================================================
// Stage-2 Memoization Cache (`(CstHash128, ScopeMode)` + `MacroReadSet`)
// ============================================================================

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScopeCost {
    pub(crate) expansions: usize,
    pub(crate) expanded_tokens: usize,
    pub(crate) expanded_bytes: usize,
    pub(crate) child_work_steps: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct CachedScopeIr {
    pub(crate) cst_node: Arc<CstNode>,
    pub(crate) node: Arc<SemanticNode>,
    pub(crate) read_set: MacroReadSet,
    pub(crate) global_delta: MacroDelta,
    pub(crate) issues: Arc<[ParseIssue]>,
    pub(crate) max_rel_depth: usize,
    pub(crate) cost: ScopeCost,
}

/// Persistent Stage-2 memoization table across edits in a `Session`.
#[derive(Clone, Debug, Default)]
pub struct SemanticCache {
    entries: HashMap<(u128, ScopeMode), Vec<CachedScopeIr>>,
}

impl SemanticCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Evicts entries when cache grows past `limit`.
    pub fn trim_to(&mut self, limit: usize) {
        if self.entries.len() > limit {
            self.entries.clear();
        }
    }

    pub(crate) fn probe(
        &self,
        cst_node: &Arc<CstNode>,
        mode: ScopeMode,
        env: &MacroEnv,
        depth: usize,
        max_nesting: usize,
    ) -> Option<&CachedScopeIr> {
        let bucket = self.entries.get(&(cst_node.hash128, mode))?;
        bucket.iter().find(|entry| {
            (Arc::ptr_eq(&entry.cst_node, cst_node) || entry.cst_node.as_ref() == cst_node.as_ref())
                && depth.saturating_add(entry.max_rel_depth) <= max_nesting
                && entry.read_set.matches_env(env)
        })
    }

    pub(crate) fn insert(&mut self, cst_hash: u128, mode: ScopeMode, entry: CachedScopeIr) {
        let bucket = self.entries.entry((cst_hash, mode)).or_default();
        if let Some(existing) = bucket.iter_mut().find(|e| {
            (Arc::ptr_eq(&e.cst_node, &entry.cst_node)
                || e.cst_node.as_ref() == entry.cst_node.as_ref())
                && e.read_set == entry.read_set
        }) {
            *existing = entry;
        } else {
            if bucket.len() >= 4 {
                bucket.remove(0);
            }
            bucket.push(entry);
        }
    }
}

/// Helper counting unique semantic nodes in a cached subtree for `ir_reused`.
pub(crate) fn count_semantic_nodes(root: &Arc<SemanticNode>) -> u32 {
    let mut total = 0u32;
    let mut visited: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut stack: Vec<&Arc<SemanticNode>> = vec![root];
    while let Some(cur) = stack.pop() {
        if !visited.insert(Arc::as_ptr(cur) as usize) {
            continue;
        }
        total = total.saturating_add(1);
        match &cur.kind {
            SemanticKind::Row { items, .. } => {
                for item in items.iter() {
                    stack.push(&item.node);
                }
            }
            SemanticKind::OpAtom { body: Some(b), .. } => stack.push(&b.node),
            SemanticKind::Scripts { base, sup, sub, .. } => {
                stack.push(&base.node);
                if let Some(s) = sup {
                    stack.push(&s.node);
                }
                if let Some(s) = sub {
                    stack.push(&s.node);
                }
            }
            SemanticKind::SideSet {
                left_sup,
                left_sub,
                right_sup,
                right_sub,
                op,
            } => {
                for s in [left_sup, left_sub, right_sup, right_sub]
                    .into_iter()
                    .flatten()
                {
                    stack.push(&s.node);
                }
                stack.push(&op.node);
            }
            SemanticKind::Frac { num, den, .. } => {
                stack.push(&num.node);
                stack.push(&den.node);
            }
            SemanticKind::Radical { deg, body } => {
                if let Some(d) = deg {
                    stack.push(&d.node);
                }
                stack.push(&body.node);
            }
            SemanticKind::DelimGroup { segments, .. } => {
                for s in segments.iter() {
                    stack.push(&s.node);
                }
            }
            SemanticKind::Accent { body, .. }
            | SemanticKind::BarLine { body, .. }
            | SemanticKind::HorizBrace { body, .. }
            | SemanticKind::Boxed { body, .. }
            | SemanticKind::Phantom { body, .. }
            | SemanticKind::HalfPhantom(body)
            | SemanticKind::Smash { body, .. }
            | SemanticKind::Lap { body, .. }
            | SemanticKind::Shift { body, .. }
            | SemanticKind::VBox { body, .. }
            | SemanticKind::ClassOverride { body, .. }
            | SemanticKind::Discretionary(body)
            | SemanticKind::IndentAlign { body, .. } => stack.push(&body.node),
            SemanticKind::Enclose(enc) => stack.push(&enc.body.node),
            SemanticKind::Stack {
                base, over, under, ..
            } => {
                stack.push(&base.node);
                if let Some(o) = over {
                    stack.push(&o.node);
                }
                if let Some(u) = under {
                    stack.push(&u.node);
                }
            }
            SemanticKind::ExtArrow { over, under, .. } => {
                if let Some(o) = over {
                    stack.push(&o.node);
                }
                if let Some(u) = under {
                    stack.push(&u.node);
                }
            }
            SemanticKind::Strike { body, tip, .. } => {
                stack.push(&body.node);
                if let Some(t) = tip {
                    stack.push(&t.node);
                }
            }
            SemanticKind::MathChoice { choices } => {
                for c in choices.iter() {
                    stack.push(&c.node);
                }
            }
            SemanticKind::CenterOver { base, over, .. } => {
                stack.push(&base.node);
                stack.push(&over.node);
            }
            SemanticKind::Ref {
                eq_form: Some(tf), ..
            } => {
                stack.push(&tf.left.node);
                stack.push(&tf.right.node);
            }
            SemanticKind::ProofTree { proofs } => {
                for p in proofs.iter() {
                    stack.push(&p.node);
                }
            }
            SemanticKind::Inference(inf) => {
                for p in inf.premises.iter() {
                    stack.push(&p.node);
                }
                stack.push(&inf.conclusion.node);
                if let Some(l) = &inf.left {
                    stack.push(&l.node);
                }
                if let Some(r) = &inf.right {
                    stack.push(&r.node);
                }
            }
            SemanticKind::Sequent { parts } => {
                for p in parts.iter() {
                    stack.push(&p.node);
                }
            }
            SemanticKind::Table(spec) => {
                if let Some(sides) = &spec.sides {
                    stack.push(&sides[0].node);
                    stack.push(&sides[1].node);
                }
                if let Some(slots) = &spec.array_slots {
                    for slot in slots.iter() {
                        if let TableSlot::ExtraCol {
                            item: Some(sep_it), ..
                        } = slot
                        {
                            stack.push(&sep_it.node);
                        }
                    }
                }
                for row in spec.rows.iter() {
                    for cell in row.cells.iter() {
                        stack.push(&cell.node);
                    }
                }
            }
            _ => {}
        }
    }
    total
}

// Keep unused CST import referenced for doc/module clarity.
const _: fn(&CstNode, &CstElement) = |_, _| {};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cst::{Edit, parse_cst, reparse_cst};

    #[test]
    fn stream_macro_expansion_handles_unbraced_frac_and_ab_superscript() {
        let mut cache = SemanticCache::new();
        // `\def\ab{a + b} \ab^2 + \frac 1 2` -> `^2` attaches ONLY to `b`!
        let (cst, _) = parse_cst(r"\def\ab{a + b} \ab^2 + \frac 1 2");
        let (sem, issues, _) = lower_cst(&cst, &mut cache);
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
        let SemanticKind::Row { items, .. } = &sem.kind else {
            panic!("expected root Row");
        };
        // Expect: `a`, `+`, `Scripts(base=b, sup=2)`, `+`, `Frac(1, 2)` -> 5 items!
        assert_eq!(items.len(), 5, "items: {items:#?}");
        assert!(matches!(
            items[0].node.kind,
            SemanticKind::Sym { raw_ch: 'a', .. }
        ));
        assert!(matches!(items[2].node.kind, SemanticKind::Scripts { .. }));
        assert!(matches!(items[4].node.kind, SemanticKind::Frac { .. }));
    }

    #[test]
    fn negative_macro_probe_invalidates_only_affected_scope_and_color_reuses_inner_ir() {
        let mut cache = SemanticCache::new();

        // 1. Before defining `\foo`: `{ \foo + 1 } + { x + z }`
        let s0 = r"{ \foo + 1 } + { x + z }";
        let (cst0, _) = parse_cst(s0);
        let (sem0, issues0, _) = lower_cst(&cst0, &mut cache);
        assert_eq!(issues0.len(), 1); // `\foo` undefined

        // 2. Define `\newcommand{\foo}{42}` before both scopes!
        //    `{ \foo + 1 }` had a NEGATIVE probe on `foo` -> MUST rebuild (`issues1` empty!),
        //    while `{ x + z }` did NOT probe `foo` -> MUST hit `SemanticCache` (`ir_reused > 0`)!
        let s1 = r"\newcommand{\foo}{42} { \foo + 1 } + { x + z }";
        let (cst1, _) = reparse_cst(
            &cst0,
            s0,
            s1,
            &Edit {
                delete: 0..0,
                insert: r"\newcommand{\foo}{42} ",
            },
        );
        let (sem1, issues1, counts1) = lower_cst(&cst1, &mut cache);
        assert!(
            issues1.is_empty(),
            "negative probe failed to invalidate \\foo: {issues1:?}"
        );
        assert!(
            counts1.ir_reused >= 3,
            "sibling {{ x + z }} was not reused: {counts1:?}"
        );
        assert_ne!(sem0.ir_hash128, sem1.ir_hash128);

        // 3. Color change `\textcolor{red}{x^2 + 1}` -> `\textcolor{blue}{x^2 + 1}`:
        //    Inner `{x^2 + 1}` MUST have `ir_reused >= 4` and only the outer Boxed + Root rebuild!
        let c0 = r"\textcolor{red}{x^2 + 1}";
        let (ccst0, _) = parse_cst(c0);
        let _ = lower_cst(&ccst0, &mut cache);

        let c1 = r"\textcolor{blue}{x^2 + 1}";
        let (ccst1, _) = reparse_cst(
            &ccst0,
            c0,
            c1,
            &Edit {
                delete: 11..14,
                insert: "blue",
            },
        );
        let (_, c_issues, c_counts) = lower_cst(&ccst1, &mut cache);
        assert!(c_issues.is_empty());
        assert!(c_counts.ir_reused >= 4);
        assert_eq!(c_counts.ir_rebuilt, 2); // Only `Boxed` + `Root` (`0` rebuilt inside `{x^2 + 1}`)!
    }
}
