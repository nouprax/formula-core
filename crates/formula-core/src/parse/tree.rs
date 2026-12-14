//! Position-independent persistent green syntax B-trees (`SyntaxChunk`, `SyntaxNode`, $B = 32$),
//! associative row-boundary monoids (`BinTransducer`, `NonScriptXfer`), ephemeral `RedCursor`,
//! `ParsedFormula`, and iterative $O(1)$-machine-stack `Drop` / `PartialEq`.

use std::collections::HashMap;
use std::sync::Arc;

use super::core::{BindingEnv, DyckSummary, LexAtomKind, TextRope};
use crate::parse::element::{BarrierMask, ElementId, LexMode, RoleTag, SemTokClass};
use crate::parse::notice::{Notice, NoticeSource, ParseHasher128, TextSpan};
use crate::parse::symbol::SymbolTable;
use crate::semantic::{
    EquationEnvSpec, MathLevel, SemAtomClass, SemanticItem, SemanticKind, SemanticNode, TaggingSpec,
};
use crate::session::StepStats;

pub(crate) const MAX_CHUNK_FANOUT: usize = 32;
const MIN_CHUNK_FANOUT: usize = 16;

// ============================================================================
// `NodeFlags` & Associative Stage-3 Row Boundary Monoids (§5.2–§5.4)
// ============================================================================

/// Bitmask of structural and incremental invalidation properties cached on every
/// [`SyntaxNode`] and [`SyntaxChunk`].
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct NodeFlags(pub(crate) u16);

impl NodeFlags {
    pub(crate) const NONE: Self = Self(0);
    /// Contains raw-scanned payload (`\verb|...|`, `%..\n`, `\ce{...}`) — never split inside!
    pub(crate) const OPAQUE_LEX: Self = Self(1 << 0);
    /// Executes `\def`, `\gdef`, `\newcommand`, `\let`, `\definecolor`, `\require`, `\setOptions`.
    pub(crate) const HAS_ENV_WRITE: Self = Self(1 << 1);
    /// Invokes a delimited `\def\x#1\stop` macro template.
    pub(crate) const DELIMITED_ARGS: Self = Self(1 << 2);
    /// Contains a `GroupSplit` (`\over`, `\choose`, `\above`, `\*withdelims`).
    pub(crate) const HAS_GROUP_SPLIT: Self = Self(1 << 3);
    /// Accesses Core-owned `GroupExtState` / `RowExtState` (`bussproofs`, `\cellcolor`, `\tag`).
    pub(crate) const HAS_CONTAINER_STATE: Self = Self(1 << 4);
    /// Peeked past its last consumed token (`\sqrt`, `\newcommand\opt[1][d]`, `\sin(x)`).
    pub(crate) const PEEKED_AHEAD: Self = Self(1 << 5);
    /// Healed or truncated at scope end / EOF during recovery.
    pub(crate) const RECOVERED_AT_END: Self = Self(1 << 6);
    /// Emitted at least one diagnostic notice.
    pub(crate) const HAS_NOTICE: Self = Self(1 << 7);
    /// True isolating container (`Root`, `{...}`, `\begin..\end`, row, cell).
    pub(crate) const ISOLATING_CONTAINER: Self = Self(1 << 8);
    /// Mutates active `GroupFrame` `ScopeStyle` (`\rm`, `\bf`, `\color`, `\large`, `\displaystyle`, `\nonscript`).
    pub(crate) const HAS_STYLE_WRITE: Self = Self(1 << 9);
    /// Mutates persistent cross-group / cross-formula `BindingEnv` scope stack (`\begingroup`, `\endgroup`).
    pub(crate) const HAS_PERSISTENT_SCOPE: Self = Self(1 << 10);
    /// Accesses formula-root `GroupExtState` on `groups[0]` (`RootEquationState`, top-level tags/labels).
    /// Never cleared when an inner isolating container closes (`Claude #4912511893`).
    pub(crate) const HAS_ROOT_STATE: Self = Self(1 << 11);

    /// Flags scoped strictly to an enclosing group/container (`{...}`, `\frac`, `\left..\right`, `\begin..\end`),
    /// cleared on the outer closed `SyntaxNode` once its `GroupFrame` has drained (`Claude #4872751275`).
    pub(crate) const SCOPED_CONTAINER_FLAGS: Self =
        Self(Self::HAS_CONTAINER_STATE.0 | Self::HAS_GROUP_SPLIT.0 | Self::HAS_STYLE_WRITE.0);

    /// Flags that must execute live against `Host` / `BindingEnv` rather than replaying from `ParseCache`.
    pub(crate) const UNCACHEABLE_FLAGS: Self = Self(
        Self::HAS_CONTAINER_STATE.0
            | Self::HAS_ROOT_STATE.0
            | Self::HAS_NOTICE.0
            | Self::HAS_PERSISTENT_SCOPE.0,
    );

    /// Union of flags that prohibit unascended local window recombination (`§5.2`).
    pub(crate) const IMPURE_SHAPE: Self = Self(
        Self::HAS_ENV_WRITE.0
            | Self::DELIMITED_ARGS.0
            | Self::HAS_GROUP_SPLIT.0
            | Self::HAS_CONTAINER_STATE.0
            | Self::HAS_ROOT_STATE.0
            | Self::HAS_PERSISTENT_SCOPE.0,
    );

    #[inline]
    pub(crate) const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    #[inline]
    pub(crate) const fn intersects(self, mask: Self) -> bool {
        (self.0 & mask.0) != 0
    }

    #[inline]
    pub(crate) const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub(crate) const fn without(self, mask: Self) -> Self {
        Self(self.0 & !mask.0)
    }
}

/// Associative 2-bit boolean transfer function `{false, true} -> {false, true}` modeling
/// TeX Appendix G Rules 5 & 6 (`left_has_operand -> exit_has_operand`) across `SyntaxChunk`s (§5.4).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum BinTransducer {
    /// Identity (`out = in`): glue-only chunk or even-length run of `Bin`s.
    #[default]
    Id = 0,
    /// Parity flip (`out = !in`): odd-length run of `Bin`s (`+`, `+ - +`).
    Not = 1,
    /// Synchronizing constant `false` (`out = false`): ends in `{Op, Rel, Open, Punct}` (or `Bin` after operand).
    ConstFalse = 2,
    /// Synchronizing constant `true` (`out = true`): ends in `{Ord, Close, Inner}`.
    ConstTrue = 3,
}

impl BinTransducer {
    #[inline]
    pub(crate) const fn eval(self, left_has_operand: bool) -> bool {
        match self {
            Self::Id => left_has_operand,
            Self::Not => !left_has_operand,
            Self::ConstFalse => false,
            Self::ConstTrue => true,
        }
    }

    /// Associative composition `self; next` (`next.eval(self.eval(x))`).
    #[inline]
    pub(crate) const fn then(self, next: Self) -> Self {
        match next {
            Self::Id => self,
            Self::Not => match self {
                Self::Id => Self::Not,
                Self::Not => Self::Id,
                Self::ConstFalse => Self::ConstTrue,
                Self::ConstTrue => Self::ConstFalse,
            },
            Self::ConstFalse => Self::ConstFalse,
            Self::ConstTrue => Self::ConstTrue,
        }
    }

    #[inline]
    pub(crate) const fn from_atom_class(cls: SemAtomClass) -> Self {
        match cls {
            SemAtomClass::Bin => Self::Not,
            SemAtomClass::Ord | SemAtomClass::Close | SemAtomClass::Inner => Self::ConstTrue,
            SemAtomClass::Op | SemAtomClass::Rel | SemAtomClass::Open | SemAtomClass::Punct => {
                Self::ConstFalse
            }
        }
    }
}

/// Associative 2-bit transfer function `{false, true} -> {false, true}` for pending `\nonscript`
/// state across `SyntaxChunk` boundaries (`compose/rules.rs:2613, 2680-2683`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum NonScriptXfer {
    /// Empty / style-only chunk without `\nonscript` or atoms (`out = in`).
    #[default]
    Pass = 0,
    /// Consumed or cleared pending `\nonscript` (`out = false`).
    Clear = 1,
    /// Ends with a trailing `\nonscript` (`out = true`).
    Set = 2,
}

impl NonScriptXfer {
    #[inline]
    pub(crate) const fn eval(self, non_script_in: bool) -> bool {
        match self {
            Self::Pass => non_script_in,
            Self::Clear => false,
            Self::Set => true,
        }
    }

    /// Associative composition `self; next` (`next.eval(self.eval(x))`).
    #[inline]
    pub(crate) const fn then(self, next: Self) -> Self {
        match next {
            Self::Pass => self,
            Self::Clear => Self::Clear,
            Self::Set => Self::Set,
        }
    }
}

/// Per-`MathLevel` Stage-3 row-boundary transfer summary (`4` bytes per level).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct LevelRowXfer {
    pub(crate) first_raw_non_glue: Option<SemAtomClass>,
    pub(crate) bin_xfer: BinTransducer,
    pub(crate) non_script_xfer: NonScriptXfer,
    pub(crate) exit_level: MathLevel,
}

impl LevelRowXfer {
    #[inline]
    pub(crate) const fn identity(level: MathLevel) -> Self {
        Self {
            first_raw_non_glue: None,
            bin_xfer: BinTransducer::Id,
            non_script_xfer: NonScriptXfer::Pass,
            exit_level: level,
        }
    }
}

/// Associative 4-level Stage-3 row-boundary monoid handling `Bin -> Ord`, `\nonscript`,
/// inline `\displaystyle`..`\scriptscriptstyle` switches, and `\mathchoice` branches in $O(1)$!
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RowBoundarySummary {
    pub(crate) by_level: [LevelRowXfer; 4],
}

impl Default for RowBoundarySummary {
    #[inline]
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl RowBoundarySummary {
    pub(crate) const IDENTITY: Self = Self {
        by_level: [
            LevelRowXfer::identity(MathLevel::Disp),
            LevelRowXfer::identity(MathLevel::Inline),
            LevelRowXfer::identity(MathLevel::Script),
            LevelRowXfer::identity(MathLevel::SubScript),
        ],
    };

    #[inline]
    pub(crate) const fn for_level(&self, level: MathLevel) -> LevelRowXfer {
        self.by_level[level as usize]
    }

    /// Associative monoid composition `self.then(rhs)` across all 4 entry `MathLevel`s!
    pub(crate) const fn then(self, rhs: Self) -> Self {
        let mut out = Self::IDENTITY;
        let mut i = 0;
        while i < 4 {
            let l = self.by_level[i];
            let r = rhs.by_level[l.exit_level as usize];
            out.by_level[i] = LevelRowXfer {
                first_raw_non_glue: match l.first_raw_non_glue {
                    Some(cls) => Some(cls),
                    None => r.first_raw_non_glue,
                },
                bin_xfer: l.bin_xfer.then(r.bin_xfer),
                non_script_xfer: l.non_script_xfer.then(r.non_script_xfer),
                exit_level: r.exit_level,
            };
            i += 1;
        }
        out
    }

    /// Computes the exact [`RowBoundarySummary`] of a slice of lowered [`SemanticItem`]s.
    pub(crate) fn from_semantic_items(items: &[SemanticItem]) -> Self {
        let levels = [
            MathLevel::Disp,
            MathLevel::Inline,
            MathLevel::Script,
            MathLevel::SubScript,
        ];
        let mut by_level = [LevelRowXfer::identity(MathLevel::Disp); 4];
        for (idx, &init_lvl) in levels.iter().enumerate() {
            let mut st = LevelRowXfer::identity(init_lvl);
            summarize_items_for_level(items, &mut st);
            by_level[idx] = st;
        }
        Self { by_level }
    }
}

fn summarize_items_for_level(items: &[SemanticItem], st: &mut LevelRowXfer) {
    // Iterative explicit stack so arbitrarily nested `\mathchoice` / unbraced `Row`s use O(1) stack.
    let mut stack: Vec<(&[SemanticItem], usize)> = vec![(items, 0)];
    while let Some((slice, idx)) = stack.last_mut() {
        if *idx >= slice.len() {
            stack.pop();
            continue;
        }
        let item = &slice[*idx];
        *idx += 1;

        match &item.node.kind {
            SemanticKind::StyleChange {
                style, non_script, ..
            } => {
                if let Some(s) = style {
                    st.exit_level = *s;
                }
                st.non_script_xfer = if *non_script {
                    st.non_script_xfer.then(NonScriptXfer::Set)
                } else {
                    st.non_script_xfer.then(NonScriptXfer::Clear)
                };
            }
            SemanticKind::MathChoice { choices } => {
                let branch = &choices[st.exit_level as usize];
                if let SemanticKind::Row {
                    items: sub_items, ..
                } = &branch.node.kind
                {
                    stack.push((sub_items, 0));
                } else {
                    stack.push((std::slice::from_ref(branch), 0));
                }
            }
            SemanticKind::Row {
                items: sub_items,
                is_brace_scope: false,
                edit_zone: false,
            } => {
                stack.push((sub_items, 0));
            }
            SemanticKind::Penalty(_) | SemanticKind::Discretionary(_) => {
                st.non_script_xfer = st.non_script_xfer.then(NonScriptXfer::Clear);
            }
            SemanticKind::Kern(_) | SemanticKind::WordSpace { .. } | SemanticKind::LineBreak => {
                st.non_script_xfer = st.non_script_xfer.then(NonScriptXfer::Clear);
            }
            other => {
                st.non_script_xfer = st.non_script_xfer.then(NonScriptXfer::Clear);
                let cls = raw_semantic_atom_class(other);
                if st.first_raw_non_glue.is_none() {
                    st.first_raw_non_glue = Some(cls);
                }
                st.bin_xfer = st.bin_xfer.then(BinTransducer::from_atom_class(cls));
            }
        }
    }
}

pub(crate) fn raw_semantic_atom_class(kind: &SemanticKind) -> SemAtomClass {
    match kind {
        SemanticKind::Sym { class, .. }
        | SemanticKind::FixedDelim { class, .. }
        | SemanticKind::Stack { class, .. }
        | SemanticKind::Boxed { class, .. }
        | SemanticKind::Strike { class, .. }
        | SemanticKind::ClassOverride { class, .. }
        | SemanticKind::CenterOver { class, .. } => *class,
        SemanticKind::OpAtom { .. } | SemanticKind::SideSet { .. } => SemAtomClass::Op,
        SemanticKind::ExtArrow { .. } => SemAtomClass::Rel,
        SemanticKind::DelimGroup { .. } => SemAtomClass::Inner,
        SemanticKind::Scripts { base, .. } => raw_semantic_atom_class(&base.node.kind),
        SemanticKind::Accent { body, .. }
        | SemanticKind::Phantom { body, .. }
        | SemanticKind::Smash { body, .. } => raw_semantic_atom_class(&body.node.kind),
        SemanticKind::HorizBrace { limits: true, .. } => SemAtomClass::Op,
        _ => SemAtomClass::Ord,
    }
}

// ============================================================================
// Green `SyntaxToken`, `SyntaxChunk` ($B = 32$) & `SyntaxNode` (`INV-7`)
// ============================================================================

/// Position-independent leaf token in a [`SyntaxChunk`] (`0` absolute byte offsets).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SyntaxToken {
    pub(crate) kind: LexAtomKind,
    pub(crate) role: RoleTag,
    pub(crate) sem_class: SemTokClass,
    pub(crate) len: u32,
    pub(crate) hash128: u128,
}

impl SyntaxToken {
    pub(crate) fn new(
        kind: LexAtomKind,
        role: RoleTag,
        sem_class: SemTokClass,
        text: &str,
    ) -> Self {
        let mut h = ParseHasher128::new(0x5359_4E5F_544F_4B31);
        h.write_u8(kind as u8);
        h.write_u8(role.0);
        h.write_u8(sem_class as u8);
        h.write_bytes(text.as_bytes());
        Self {
            kind,
            role,
            sem_class,
            len: text.len() as u32,
            hash128: h.finish(),
        }
    }
}

/// Child entry of a leaf [`SyntaxChunk`].
#[derive(Clone, Debug)]
pub(crate) enum SyntaxChild {
    Token(SyntaxToken),
    Node(Arc<SyntaxNode>),
}

impl SyntaxChild {
    #[inline]
    pub(crate) fn byte_len(&self) -> u32 {
        match self {
            Self::Token(t) => t.len,
            Self::Node(n) => n.byte_len,
        }
    }

    #[inline]
    pub(crate) fn hash128(&self) -> u128 {
        match self {
            Self::Token(t) => t.hash128,
            Self::Node(n) => n.hash128,
        }
    }

    #[inline]
    pub(crate) fn flags(&self) -> NodeFlags {
        match self {
            Self::Token(t) => {
                if t.kind == LexAtomKind::OpaqueRaw {
                    NodeFlags::OPAQUE_LEX
                } else {
                    NodeFlags::NONE
                }
            }
            Self::Node(n) => n.flags,
        }
    }

    #[inline]
    pub(crate) fn scopes_opened(&self) -> u32 {
        match self {
            Self::Token(_) => 0,
            Self::Node(n) => n.chunks.summary.scopes_opened,
        }
    }

    #[inline]
    pub(crate) fn expansions(&self) -> u32 {
        match self {
            Self::Token(_) => 0,
            Self::Node(n) => n.chunks.summary.expansions,
        }
    }

    #[inline]
    pub(crate) fn peak_splice_buffer(&self) -> Option<u32> {
        match self {
            Self::Token(_) => None,
            Self::Node(n) => n.chunks.summary.peak_splice_buffer,
        }
    }
}

/// Aggregated structural, algebraic, budget, and Stage-3 boundary summary on every [`SyntaxChunk`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ChunkSummary {
    pub(crate) byte_len: u32,
    pub(crate) child_count: u32,
    pub(crate) scopes_opened: u32,
    /// Total macro/template `push_splice` expansions executed inside this chunk subtree.
    pub(crate) expansions: u32,
    /// Peak `(active_splice_bytes + bytes_remaining_to_chunk_end)` across all unbounded outer
    /// `push_splice` calls inside this chunk subtree (`None` when `expansions == 0` or all
    /// expansions occurred inside buffer-bounded sub-parsers). Associative under `(len, peak)`.
    pub(crate) peak_splice_buffer: Option<u32>,
    pub(crate) flags: NodeFlags,
    pub(crate) dyck: DyckSummary,
    pub(crate) barriers_depth0: BarrierMask,
    pub(crate) delimiter_bloom: u64,
    pub(crate) row_boundary: RowBoundarySummary,
}

impl ChunkSummary {
    pub(crate) fn combine(&self, rhs: &Self) -> Self {
        let shifted_left_peak = self
            .peak_splice_buffer
            .map(|p| p.saturating_add(rhs.byte_len));
        let peak_splice_buffer = match (shifted_left_peak, rhs.peak_splice_buffer) {
            (Some(l), Some(r)) => Some(l.max(r)),
            (Some(l), None) => Some(l),
            (None, Some(r)) => Some(r),
            (None, None) => None,
        };
        Self {
            byte_len: self.byte_len.saturating_add(rhs.byte_len),
            child_count: self.child_count.saturating_add(rhs.child_count),
            scopes_opened: self.scopes_opened.saturating_add(rhs.scopes_opened),
            expansions: self.expansions.saturating_add(rhs.expansions),
            peak_splice_buffer,
            flags: self.flags.union(rhs.flags),
            dyck: self.dyck.combine(&rhs.dyck),
            barriers_depth0: self.barriers_depth0.union(rhs.barriers_depth0),
            delimiter_bloom: self.delimiter_bloom | rhs.delimiter_bloom,
            row_boundary: self.row_boundary.then(rhs.row_boundary),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ChunkPayload {
    Leaf(Vec<SyntaxChild>),
    Internal {
        height: u8,
        children: Vec<Arc<SyntaxChunk>>,
    },
}

pub(crate) type ChunkSplitResult = (
    Option<Arc<SyntaxChunk>>,
    u32,
    Vec<Arc<SyntaxChunk>>,
    Option<Arc<SyntaxChunk>>,
);

/// Persistent $B = 32$ B-tree chunk sequence storing green children of a [`SyntaxNode`].
#[derive(Clone, Debug)]
pub(crate) struct SyntaxChunk {
    pub(crate) summary: ChunkSummary,
    pub(crate) hash128: u128,
    pub(crate) payload: ChunkPayload,
}

impl SyntaxChunk {
    pub(crate) fn empty() -> Arc<Self> {
        Self::from_leaf_children(
            Vec::new(),
            DyckSummary::neutral(),
            BarrierMask::NONE,
            0,
            RowBoundarySummary::IDENTITY,
            NodeFlags::NONE,
        )
    }

    pub(crate) fn from_leaf_children(
        children: Vec<SyntaxChild>,
        dyck: DyckSummary,
        barriers_depth0: BarrierMask,
        delimiter_bloom: u64,
        row_boundary: RowBoundarySummary,
        extra_flags: NodeFlags,
    ) -> Arc<Self> {
        let mut exp = 0u32;
        let mut peak: Option<u32> = None;
        for c in &children {
            let clen = c.byte_len();
            let cexp = c.expansions();
            let shifted = peak.map(|p| p.saturating_add(clen));
            exp = exp.saturating_add(cexp);
            peak = match (shifted, c.peak_splice_buffer()) {
                (Some(l), Some(r)) => Some(l.max(r)),
                (Some(l), None) => Some(l),
                (None, Some(r)) => Some(r),
                (None, None) => None,
            };
        }
        Self::from_leaf_children_exact(
            children,
            dyck,
            barriers_depth0,
            delimiter_bloom,
            row_boundary,
            extra_flags,
            0,
            exp,
            peak,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_leaf_children_exact(
        children: Vec<SyntaxChild>,
        dyck: DyckSummary,
        barriers_depth0: BarrierMask,
        delimiter_bloom: u64,
        row_boundary: RowBoundarySummary,
        extra_flags: NodeFlags,
        direct_scopes_opened: u32,
        total_expansions: u32,
        peak_splice_buffer: Option<u32>,
    ) -> Arc<Self> {
        let mut h = ParseHasher128::new(0x4348_554E_4B5F_4C46);
        let mut byte_len = 0u32;
        let mut scopes_opened = direct_scopes_opened;
        let mut flags = extra_flags;
        h.write_u32(children.len() as u32);
        for c in &children {
            byte_len = byte_len.saturating_add(c.byte_len());
            scopes_opened = scopes_opened.saturating_add(c.scopes_opened());
            flags = flags.union(c.flags());
            h.write_u128(c.hash128());
        }
        let summary = ChunkSummary {
            byte_len,
            child_count: children.len() as u32,
            scopes_opened,
            expansions: total_expansions,
            peak_splice_buffer,
            flags,
            dyck,
            barriers_depth0,
            delimiter_bloom,
            row_boundary,
        };
        Arc::new(Self {
            summary,
            hash128: h.finish(),
            payload: ChunkPayload::Leaf(children),
        })
    }

    pub(crate) fn from_internal(children: Vec<Arc<SyntaxChunk>>) -> Arc<Self> {
        debug_assert!(!children.is_empty() && children.len() <= MAX_CHUNK_FANOUT);
        let mut h = ParseHasher128::new(0x4348_554E_4B5F_494E);
        let mut sum = ChunkSummary::default();
        let mut max_h = 0u8;
        h.write_u32(children.len() as u32);
        for c in &children {
            sum = sum.combine(&c.summary);
            max_h = max_h.max(c.height());
            h.write_u128(c.hash128);
        }
        Arc::new(Self {
            summary: sum,
            hash128: h.finish(),
            payload: ChunkPayload::Internal {
                height: max_h.saturating_add(1),
                children,
            },
        })
    }

    /// Packs an arbitrary list of leaf `Arc<SyntaxChunk>`s into a balanced $B = 32$ B-tree.
    pub(crate) fn build_tree(mut leaves: Vec<Arc<SyntaxChunk>>) -> Arc<Self> {
        if leaves.is_empty() {
            return Self::empty();
        }
        while leaves.len() > 1 {
            leaves = pack_chunk_level(leaves);
        }
        leaves.pop().unwrap()
    }

    /// Joins two `SyntaxChunk` B-trees in $O(\log N)$.
    pub(crate) fn join(left: Arc<Self>, right: Arc<Self>) -> Arc<Self> {
        if left.summary.child_count == 0 && left.summary.byte_len == 0 {
            return right;
        }
        if right.summary.child_count == 0 && right.summary.byte_len == 0 {
            return left;
        }
        join_chunk_trees(left, right)
    }

    /// Splits a `SyntaxChunk` B-tree at leaf-chunk boundaries intersecting `[del_start..del_end]`,
    /// returning `(left_clean_tree, left_byte_len, overlapped_leaves, right_clean_tree)` in $O(\log N)$!
    pub(crate) fn split_around_byte_range(
        root: &Arc<Self>,
        del_start: u32,
        del_end: u32,
    ) -> ChunkSplitResult {
        let mut left_leaves = Vec::new();
        let mut mid_leaves = Vec::new();
        let mut right_leaves = Vec::new();
        let mut left_bytes = 0u32;
        collect_split_chunks(
            root,
            0,
            del_start,
            del_end,
            &mut left_leaves,
            &mut left_bytes,
            &mut mid_leaves,
            &mut right_leaves,
        );
        (
            left_leaves.into_iter().reduce(Self::join),
            left_bytes,
            mid_leaves,
            right_leaves.into_iter().reduce(Self::join),
        )
    }

    /// Resolves `(non_script_in, left_has_operand, right_blocks_bin)` at byte offset `chunk_rel_byte`
    /// inside this `SyntaxChunk` B-tree in **$O(\log N)$** via prefix/successor monoid queries (§5.4)!
    pub(crate) fn query_row_boundary_at(
        &self,
        chunk_rel_byte: u32,
        chunk_byte_len: u32,
        entry_level: MathLevel,
    ) -> (bool, bool, bool) {
        let prefix = prefix_row_summary(self, chunk_rel_byte);
        let pre_xfer = prefix.for_level(entry_level);
        let non_script_in = pre_xfer.non_script_xfer.eval(false);
        let left_has_operand = pre_xfer.bin_xfer.eval(false);

        let after_byte = chunk_rel_byte.saturating_add(chunk_byte_len);
        let cur_exit_level = self
            .leaf_exit_level_at(chunk_rel_byte, pre_xfer.exit_level)
            .unwrap_or(pre_xfer.exit_level);
        let next_raw_cls = first_non_glue_after(self, after_byte, cur_exit_level);
        let right_blocks_bin = matches!(
            next_raw_cls,
            None | Some(SemAtomClass::Rel | SemAtomClass::Close | SemAtomClass::Punct)
        );
        (non_script_in, left_has_operand, right_blocks_bin)
    }

    fn leaf_exit_level_at(&self, target_byte: u32, in_level: MathLevel) -> Option<MathLevel> {
        let mut cur = self;
        let mut base = 0u32;
        loop {
            match &cur.payload {
                ChunkPayload::Leaf(_) => {
                    return (base == target_byte)
                        .then(|| cur.summary.row_boundary.for_level(in_level).exit_level);
                }
                ChunkPayload::Internal { children, .. } => {
                    let mut next_node = None;
                    for c in children {
                        let clen = c.summary.byte_len;
                        if target_byte < base + clen || (clen == 0 && target_byte == base) {
                            next_node = Some(c.as_ref());
                            break;
                        }
                        base += clen;
                    }
                    cur = next_node?;
                }
            }
        }
    }

    #[inline]
    pub(crate) fn height(&self) -> u8 {
        match &self.payload {
            ChunkPayload::Leaf(_) => 0,
            ChunkPayload::Internal { height, .. } => *height,
        }
    }

    #[inline]
    pub(crate) fn flags(&self) -> NodeFlags {
        self.summary.flags
    }
}

fn prefix_row_summary(root: &SyntaxChunk, target_byte: u32) -> RowBoundarySummary {
    let mut acc = RowBoundarySummary::IDENTITY;
    let mut cur = root;
    let mut base = 0u32;
    loop {
        if target_byte <= base {
            return acc;
        }
        match &cur.payload {
            ChunkPayload::Leaf(_) => return acc,
            ChunkPayload::Internal { children, .. } => {
                let mut descended = None;
                for c in children {
                    let clen = c.summary.byte_len;
                    if base + clen <= target_byte {
                        acc = acc.then(c.summary.row_boundary);
                        base += clen;
                        if base == target_byte {
                            return acc;
                        }
                    } else {
                        descended = Some(c.as_ref());
                        break;
                    }
                }
                match descended {
                    Some(next) => cur = next,
                    None => return acc,
                }
            }
        }
    }
}

fn first_non_glue_after(
    root: &SyntaxChunk,
    after_byte: u32,
    mut level: MathLevel,
) -> Option<SemAtomClass> {
    let mut stack: Vec<(&SyntaxChunk, u32)> = vec![(root, 0)];
    while let Some((node, base)) = stack.pop() {
        let end = base + node.summary.byte_len;
        if end <= after_byte {
            continue;
        }
        if base >= after_byte {
            let xf = node.summary.row_boundary.for_level(level);
            if let Some(cls) = xf.first_raw_non_glue {
                return Some(cls);
            }
            level = xf.exit_level;
            continue;
        }
        if let ChunkPayload::Internal { children, .. } = &node.payload {
            let mut c_base = end;
            for c in children.iter().rev() {
                c_base -= c.summary.byte_len;
                if c_base + c.summary.byte_len > after_byte {
                    stack.push((c.as_ref(), c_base));
                }
            }
        }
    }
    None
}

fn pack_chunk_level(nodes: Vec<Arc<SyntaxChunk>>) -> Vec<Arc<SyntaxChunk>> {
    let n = nodes.len();
    if n <= MAX_CHUNK_FANOUT {
        return vec![SyntaxChunk::from_internal(nodes)];
    }
    let mut out = Vec::with_capacity(n.div_ceil(MAX_CHUNK_FANOUT));
    let mut idx = 0;
    while idx < n {
        let rem = n - idx;
        let take = if rem > MAX_CHUNK_FANOUT && rem < MAX_CHUNK_FANOUT + MIN_CHUNK_FANOUT {
            rem / 2
        } else {
            rem.min(MAX_CHUNK_FANOUT)
        };
        out.push(SyntaxChunk::from_internal(nodes[idx..idx + take].to_vec()));
        idx += take;
    }
    out
}

fn join_chunk_trees(left: Arc<SyntaxChunk>, right: Arc<SyntaxChunk>) -> Arc<SyntaxChunk> {
    let hl = left.height();
    let hr = right.height();
    if hl == hr {
        if let (
            ChunkPayload::Internal { children: cl, .. },
            ChunkPayload::Internal { children: cr, .. },
        ) = (&left.payload, &right.payload)
            && cl.len() + cr.len() <= MAX_CHUNK_FANOUT
        {
            let mut combined = Vec::with_capacity(cl.len() + cr.len());
            combined.extend(cl.iter().cloned());
            combined.extend(cr.iter().cloned());
            return SyntaxChunk::from_internal(combined);
        }
        return SyntaxChunk::from_internal(vec![left, right]);
    }
    if hl > hr {
        let ChunkPayload::Internal { children, .. } = &left.payload else {
            return SyntaxChunk::from_internal(vec![left, right]);
        };
        let mut next = children[..children.len() - 1].to_vec();
        let tail = join_chunk_trees(Arc::clone(children.last().unwrap()), right);
        if tail.height() == hl
            && let ChunkPayload::Internal {
                children: tail_kids,
                ..
            } = &tail.payload
        {
            next.extend(tail_kids.iter().cloned());
        } else {
            next.push(tail);
        }
        let packed = pack_chunk_level(next);
        if packed.len() == 1 {
            packed.into_iter().next().unwrap()
        } else {
            SyntaxChunk::from_internal(packed)
        }
    } else {
        let ChunkPayload::Internal { children, .. } = &right.payload else {
            return SyntaxChunk::from_internal(vec![left, right]);
        };
        let head = join_chunk_trees(left, Arc::clone(&children[0]));
        let mut next = Vec::with_capacity(children.len() + 2);
        if head.height() == hr
            && let ChunkPayload::Internal {
                children: head_kids,
                ..
            } = &head.payload
        {
            next.extend(head_kids.iter().cloned());
        } else {
            next.push(head);
        }
        next.extend(children[1..].iter().cloned());
        let packed = pack_chunk_level(next);
        if packed.len() == 1 {
            packed.into_iter().next().unwrap()
        } else {
            SyntaxChunk::from_internal(packed)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_split_chunks(
    node: &Arc<SyntaxChunk>,
    base: u32,
    del_start: u32,
    del_end: u32,
    left_out: &mut Vec<Arc<SyntaxChunk>>,
    left_bytes: &mut u32,
    mid_out: &mut Vec<Arc<SyntaxChunk>>,
    right_out: &mut Vec<Arc<SyntaxChunk>>,
) {
    let end = base + node.summary.byte_len;
    // Keep strictly non-touching subtrees whole (`end < del_start` or `base > del_end`)!
    if end < del_start {
        left_out.push(Arc::clone(node));
        *left_bytes += node.summary.byte_len;
        return;
    }
    if base > del_end {
        right_out.push(Arc::clone(node));
        return;
    }
    match &node.payload {
        ChunkPayload::Leaf(_) => {
            mid_out.push(Arc::clone(node));
        }
        ChunkPayload::Internal { children, .. } => {
            let mut c_base = base;
            for c in children {
                collect_split_chunks(
                    c, c_base, del_start, del_end, left_out, left_bytes, mid_out, right_out,
                );
                c_base += c.summary.byte_len;
            }
        }
    }
}

/// Position-independent immutable green syntax node (**INV-7**).
///
/// Covers **all tokens consumed by the construct** (including macro arguments and delimiters).
#[derive(Clone, Debug)]
pub(crate) struct SyntaxNode {
    pub(crate) elem_id: ElementId,
    pub(crate) role: RoleTag,
    pub(crate) entry_mode: LexMode,
    pub(crate) flags: NodeFlags,
    pub(crate) byte_len: u32,
    pub(crate) hash128: u128,
    pub(crate) chunks: Arc<SyntaxChunk>,
}

impl SyntaxNode {
    pub(crate) fn new(
        elem_id: ElementId,
        role: RoleTag,
        entry_mode: LexMode,
        extra_flags: NodeFlags,
        chunks: Arc<SyntaxChunk>,
    ) -> Arc<Self> {
        let flags = chunks.summary.flags.union(extra_flags);
        let byte_len = chunks.summary.byte_len;
        let mut h = ParseHasher128::new(0x5359_4E5F_4E4F_4445);
        h.write_u16(elem_id.0);
        h.write_u8(role.0);
        h.write_u8(entry_mode as u8);
        h.write_u16(flags.0);
        h.write_u32(byte_len);
        h.write_u128(chunks.hash128);
        Arc::new(Self {
            elem_id,
            role,
            entry_mode,
            flags,
            byte_len,
            hash128: h.finish(),
            chunks,
        })
    }

    /// Returns a copy of this closed nested container node whose outer `SyntaxNode.flags` clears
    /// `SCOPED_CONTAINER_FLAGS` (`HAS_CONTAINER_STATE | HAS_GROUP_SPLIT | HAS_STYLE_WRITE`, all of
    /// which are confined to the container's own `GroupFrame`) while keeping `self.chunks` intact
    /// if an incremental edit later descends inside this container.
    pub(crate) fn with_cleared_scoped_flags(node: &Self) -> Arc<Self> {
        let flags = node.flags.without(NodeFlags::SCOPED_CONTAINER_FLAGS);
        let mut h = ParseHasher128::new(0x5359_4E5F_4E4F_4445);
        h.write_u16(node.elem_id.0);
        h.write_u8(node.role.0);
        h.write_u8(node.entry_mode as u8);
        h.write_u16(flags.0);
        h.write_u32(node.byte_len);
        h.write_u128(node.chunks.hash128);
        Arc::new(Self {
            elem_id: node.elem_id,
            role: node.role,
            entry_mode: node.entry_mode,
            flags,
            byte_len: node.byte_len,
            hash128: h.finish(),
            chunks: Arc::clone(&node.chunks),
        })
    }

    #[inline]
    pub(crate) fn can_isolate_descent(&self) -> bool {
        self.flags.contains(NodeFlags::ISOLATING_CONTAINER)
            && !self.flags.contains(NodeFlags::OPAQUE_LEX)
    }
}

// ============================================================================
// Iterative $O(1)$-Machine-Stack `PartialEq` & `Drop` (§4.2, 200,000+ Levels)
// ============================================================================

enum EqPair<'a> {
    Nodes(&'a SyntaxNode, &'a SyntaxNode),
    Chunks(&'a SyntaxChunk, &'a SyntaxChunk),
}

impl SyntaxChunk {
    /// Verifies exact green token/node structural equality (`O(1)` via `Arc::ptr_eq`, otherwise
    /// iterative $O(1)$-machine-stack walk ignoring `BindingEnv`-dependent summary fields).
    #[inline]
    pub(crate) fn green_eq(a: &Arc<Self>, b: &Arc<Self>) -> bool {
        Arc::ptr_eq(a, b) || iterative_syntax_eq(EqPair::Chunks(a, b), false)
    }
}

impl PartialEq for SyntaxChunk {
    fn eq(&self, other: &Self) -> bool {
        iterative_syntax_eq(EqPair::Chunks(self, other), true)
    }
}

impl Eq for SyntaxChunk {}

impl PartialEq for SyntaxNode {
    fn eq(&self, other: &Self) -> bool {
        iterative_syntax_eq(EqPair::Nodes(self, other), true)
    }
}

impl Eq for SyntaxNode {}

fn iterative_syntax_eq(start: EqPair<'_>, check_summary: bool) -> bool {
    let mut stack = vec![start];
    while let Some(pair) = stack.pop() {
        match pair {
            EqPair::Nodes(a, b) => {
                if std::ptr::eq(a, b) {
                    continue;
                }
                if a.hash128 != b.hash128
                    || a.elem_id != b.elem_id
                    || a.role != b.role
                    || a.entry_mode != b.entry_mode
                    || a.flags != b.flags
                    || a.byte_len != b.byte_len
                {
                    return false;
                }
                if !Arc::ptr_eq(&a.chunks, &b.chunks) {
                    stack.push(EqPair::Chunks(&a.chunks, &b.chunks));
                }
            }
            EqPair::Chunks(ca, cb) => {
                if std::ptr::eq(ca, cb) {
                    continue;
                }
                if ca.hash128 != cb.hash128 {
                    return false;
                }
                if check_summary {
                    if ca.summary != cb.summary {
                        return false;
                    }
                } else if ca.summary.byte_len != cb.summary.byte_len
                    || ca.summary.child_count != cb.summary.child_count
                {
                    return false;
                }
                match (&ca.payload, &cb.payload) {
                    (ChunkPayload::Leaf(la), ChunkPayload::Leaf(lb)) => {
                        if la.len() != lb.len() {
                            return false;
                        }
                        for (xa, xb) in la.iter().zip(lb.iter()) {
                            match (xa, xb) {
                                (SyntaxChild::Token(ta), SyntaxChild::Token(tb)) => {
                                    if ta != tb {
                                        return false;
                                    }
                                }
                                (SyntaxChild::Node(na), SyntaxChild::Node(nb)) => {
                                    if !Arc::ptr_eq(na, nb) {
                                        stack.push(EqPair::Nodes(na, nb));
                                    }
                                }
                                _ => return false,
                            }
                        }
                    }
                    (
                        ChunkPayload::Internal {
                            height: ha,
                            children: ka,
                        },
                        ChunkPayload::Internal {
                            height: hb,
                            children: kb,
                        },
                    ) => {
                        if ha != hb || ka.len() != kb.len() {
                            return false;
                        }
                        for (xa, xb) in ka.iter().zip(kb.iter()) {
                            if !Arc::ptr_eq(xa, xb) {
                                stack.push(EqPair::Chunks(xa, xb));
                            }
                        }
                    }
                    _ => return false,
                }
            }
        }
    }
    true
}

enum DropWork {
    ChunkArc(Arc<SyntaxChunk>),
    NodeArc(Arc<SyntaxNode>),
}

fn drain_syntax_drop_work(mut work: Vec<DropWork>) {
    while let Some(item) = work.pop() {
        match item {
            DropWork::NodeArc(node_arc) => {
                if let Ok(mut owned_node) = Arc::try_unwrap(node_arc) {
                    let chunk_arc = std::mem::replace(
                        &mut owned_node.chunks,
                        empty_placeholder_chunk_for_drop(),
                    );
                    work.push(DropWork::ChunkArc(chunk_arc));
                }
            }
            DropWork::ChunkArc(chunk_arc) => {
                if let Ok(mut owned_chunk) = Arc::try_unwrap(chunk_arc) {
                    extract_chunk_drop_children(&mut owned_chunk.payload, &mut work);
                }
            }
        }
    }
}

#[inline]
fn empty_placeholder_chunk_for_drop() -> Arc<SyntaxChunk> {
    Arc::new(SyntaxChunk {
        summary: ChunkSummary::default(),
        hash128: 0,
        payload: ChunkPayload::Leaf(Vec::new()),
    })
}

#[inline]
fn extract_chunk_drop_children(payload: &mut ChunkPayload, work: &mut Vec<DropWork>) {
    match payload {
        ChunkPayload::Leaf(children) => {
            for child in children.drain(..) {
                if let SyntaxChild::Node(n) = child
                    && Arc::strong_count(&n) == 1
                {
                    work.push(DropWork::NodeArc(n));
                }
            }
        }
        ChunkPayload::Internal { children, .. } => {
            for sub in children.drain(..) {
                if Arc::strong_count(&sub) == 1 {
                    work.push(DropWork::ChunkArc(sub));
                }
            }
        }
    }
}

impl Drop for SyntaxChunk {
    fn drop(&mut self) {
        let mut work = Vec::new();
        extract_chunk_drop_children(&mut self.payload, &mut work);
        if !work.is_empty() {
            drain_syntax_drop_work(work);
        }
    }
}

impl Drop for SyntaxNode {
    fn drop(&mut self) {
        if Arc::strong_count(&self.chunks) == 1 {
            let chunk_arc = std::mem::replace(&mut self.chunks, empty_placeholder_chunk_for_drop());
            drain_syntax_drop_work(vec![DropWork::ChunkArc(chunk_arc)]);
        }
    }
}

// ============================================================================
// Ephemeral $O(\log N)$ `RedCursor` & `ParsedFormula` (§4 & §6)
// ============================================================================

/// Single ancestor frame along an ephemeral [`RedCursor`] path from `syntax_root` to a byte offset.
#[derive(Clone, Debug)]
pub(crate) struct RedAncestor {
    pub(crate) node: Arc<SyntaxNode>,
    pub(crate) abs_start: u32,
}

impl RedAncestor {
    #[inline]
    pub(crate) fn span(&self) -> TextSpan {
        TextSpan::new(self.abs_start, self.node.byte_len)
    }
}

/// Ephemeral $O(\log N)$ red-tree cursor constructed on demand for LSP queries (`0` parent pointers).
#[derive(Clone, Debug)]
pub(crate) struct RedCursor {
    pub(crate) ancestors: Vec<RedAncestor>,
    pub(crate) leaf_token: Option<(SyntaxToken, TextSpan)>,
}

impl RedCursor {
    /// Descends iteratively from `root` to `byte_offset` in $O(\log N + \text{depth})$ with zero recursion.
    pub(crate) fn locate(root: &Arc<SyntaxNode>, byte_offset: u32) -> Self {
        let mut ancestors = vec![RedAncestor {
            node: Arc::clone(root),
            abs_start: 0,
        }];
        let mut leaf_token = None;
        let mut cur_node = Arc::clone(root);
        let mut cur_base = 0u32;

        loop {
            let mut next_descent: Option<(Arc<SyntaxNode>, u32)> = None;
            {
                let mut chunk_stack: Vec<(&SyntaxChunk, u32)> =
                    vec![(cur_node.chunks.as_ref(), cur_base)];
                'chunk_walk: while let Some((chunk, c_base)) = chunk_stack.pop() {
                    let c_end = c_base + chunk.summary.byte_len;
                    if byte_offset > c_end || byte_offset < c_base {
                        continue;
                    }
                    match &chunk.payload {
                        ChunkPayload::Internal { children, .. } => {
                            let mut sub_base = c_end;
                            for sub in children.iter().rev() {
                                sub_base -= sub.summary.byte_len;
                                let sub_end = sub_base + sub.summary.byte_len;
                                if byte_offset >= sub_base && byte_offset <= sub_end {
                                    chunk_stack.push((sub.as_ref(), sub_base));
                                }
                            }
                        }
                        ChunkPayload::Leaf(kids) => {
                            let mut k_base = c_base;
                            for kid in kids {
                                let k_len = kid.byte_len();
                                let k_end = k_base + k_len;
                                let hits = if k_len == 0 {
                                    byte_offset == k_base
                                } else {
                                    byte_offset >= k_base
                                        && (byte_offset < k_end
                                            || (byte_offset == k_end && !kid.is_trivia_token()))
                                };
                                if hits {
                                    match kid {
                                        SyntaxChild::Token(tok) => {
                                            leaf_token =
                                                Some((*tok, TextSpan::new(k_base, tok.len)));
                                            break 'chunk_walk;
                                        }
                                        SyntaxChild::Node(sub_node) => {
                                            next_descent = Some((Arc::clone(sub_node), k_base));
                                            break 'chunk_walk;
                                        }
                                    }
                                }
                                k_base = k_end;
                            }
                        }
                    }
                }
            }
            if let Some((sub_node, k_base)) = next_descent {
                ancestors.push(RedAncestor {
                    node: Arc::clone(&sub_node),
                    abs_start: k_base,
                });
                cur_node = sub_node;
                cur_base = k_base;
            } else {
                break;
            }
        }

        Self {
            ancestors,
            leaf_token,
        }
    }

    #[inline]
    pub(crate) fn innermost(&self) -> &RedAncestor {
        self.ancestors
            .last()
            .expect("RedCursor always contains root ancestor")
    }
}

impl SyntaxChild {
    #[inline]
    fn is_trivia_token(&self) -> bool {
        matches!(self, Self::Token(t) if t.kind.is_trivia())
    }
}

/// Pointer-identity wrapper holding `Arc<SyntaxNode>` strongly so freed addresses can never
/// suffer ABA reuse while indexed (`Claude #4872755585`), while keeping $O(1)$ pointer hashing/eq!
#[derive(Clone, Debug)]
struct SyntaxNodePtrKey(Arc<SyntaxNode>);

impl PartialEq for SyntaxNodePtrKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for SyntaxNodePtrKey {}

impl std::hash::Hash for SyntaxNodePtrKey {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (Arc::as_ptr(&self.0) as usize).hash(state);
    }
}

/// Maps `Arc<SyntaxNode>` pointer identity to its lowered `Arc<SemanticNode>` for instant
/// subtree SVG hover previews (`§6`).
#[derive(Clone, Debug, Default)]
pub(crate) struct NodeSemanticIndex {
    by_node_ptr: HashMap<SyntaxNodePtrKey, Arc<SemanticNode>>,
}

impl NodeSemanticIndex {
    #[inline]
    pub(crate) fn record(&mut self, syntax: &Arc<SyntaxNode>, sem: Arc<SemanticNode>) {
        self.by_node_ptr
            .insert(SyntaxNodePtrKey(Arc::clone(syntax)), sem);
    }

    #[inline]
    pub(crate) fn remove_node(&mut self, syntax: &Arc<SyntaxNode>) {
        self.by_node_ptr
            .remove(&SyntaxNodePtrKey(Arc::clone(syntax)));
    }

    #[inline]
    pub(crate) fn lookup(&self, syntax: &Arc<SyntaxNode>) -> Option<&Arc<SemanticNode>> {
        self.by_node_ptr.get(&SyntaxNodePtrKey(Arc::clone(syntax)))
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.by_node_ptr.len()
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.by_node_ptr.is_empty()
    }

    pub(crate) fn extend_from(&mut self, other: Self) {
        self.by_node_ptr.extend(other.by_node_ptr);
    }

    /// Collects all `(Arc<SyntaxNode>, Arc<SemanticNode>)` entries reachable
    /// inside `chunk` using an explicit heap stack (`INV-1` zero recursion).
    pub(crate) fn collect_for_chunk(
        &self,
        chunk: &Arc<SyntaxChunk>,
    ) -> Vec<(Arc<SyntaxNode>, Arc<SemanticNode>)> {
        if self.by_node_ptr.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut stack: Vec<&SyntaxChunk> = vec![chunk.as_ref()];
        while let Some(cur) = stack.pop() {
            match &cur.payload {
                ChunkPayload::Internal { children, .. } => {
                    for c in children.iter().rev() {
                        stack.push(c.as_ref());
                    }
                }
                ChunkPayload::Leaf(kids) => {
                    for kid in kids {
                        if let SyntaxChild::Node(n) = kid {
                            if let Some(sem) = self.lookup(n) {
                                out.push((Arc::clone(n), Arc::clone(sem)));
                            }
                            stack.push(n.chunks.as_ref());
                        }
                    }
                }
            }
        }
        out
    }

    /// Purges all `SyntaxNode` pointers inside a replaced `chunk` subtree in $O(|\text{dirty}|)$
    /// using an explicit heap stack (`INV-1`).
    pub(crate) fn remove_chunk_subtree(&mut self, chunk: &Arc<SyntaxChunk>) {
        if self.by_node_ptr.is_empty() {
            return;
        }
        let mut stack: Vec<&SyntaxChunk> = vec![chunk.as_ref()];
        while let Some(cur) = stack.pop() {
            match &cur.payload {
                ChunkPayload::Internal { children, .. } => {
                    for c in children {
                        stack.push(c.as_ref());
                    }
                }
                ChunkPayload::Leaf(kids) => {
                    for kid in kids {
                        if let SyntaxChild::Node(n) = kid {
                            self.remove_node(n);
                            stack.push(n.chunks.as_ref());
                        }
                    }
                }
            }
        }
    }
}

/// Unified Stage-2 semantic output driving Stage-3 `compose`, `equations`, and `linebreak`.
#[derive(Clone, Debug)]
pub(crate) struct LoweredProgram {
    pub(crate) root: Arc<SemanticNode>,
    pub(crate) equation: Option<EquationEnvSpec>,
    pub(crate) tagging: TaggingSpec,
    pub(crate) consumes_eq_counter: bool,
}

/// Complete single-source-of-truth parse snapshot produced in `Sink::Full` (`§4`).
#[derive(Clone, Debug)]
pub(crate) struct ParsedFormula {
    pub(crate) rope: TextRope,
    pub(crate) syntax_root: Arc<SyntaxNode>,
    pub(crate) program: LoweredProgram,
    pub(crate) sem_index: Arc<NodeSemanticIndex>,
    pub(crate) symbols: Arc<SymbolTable>,
    /// 128-bit incoming `BindingEnv` witness under which `program` / `syntax_root` were evaluated (`Codex #4876095537`).
    pub(crate) entry_env_witness128: u128,
    /// Entry `MathLevel` under which `program` / `syntax_root` were evaluated.
    pub(crate) entry_math_level: MathLevel,
    /// Frozen CoW snapshot captured at the exact instant `strict_seq == 0` fires (`INV-2`).
    pub(crate) env_at_first_error: Option<BindingEnv>,
    /// Post-recovery environment used for live editor completion after an earlier typo.
    pub(crate) env_after_recovered: BindingEnv,
    pub(crate) notices: Arc<[Notice]>,
    pub(crate) stats: StepStats,
}

impl ParsedFormula {
    /// Extracts the exact first strict TeX / MathJax 4.1.3 error (`seq == 0`), matching `Sink::Batch` (`INV-2`).
    pub(crate) fn first_strict_error(&self) -> Option<(&Notice, u32)> {
        self.notices.iter().find_map(|n| match n.source {
            NoticeSource::Strict {
                seq: 0,
                strict_offset,
            } => Some((n, strict_offset)),
            _ => None,
        })
    }
}
