//! `BindingEnv`-aware, brace-depth-exact typed-Dyck cancellation monoid (`DyckSummary`)
//! and dirty-slice algebraic classifier (`evaluate_dirty_algebra`, `§5.2`).

use crate::parse::core::env::BindingEnv;
use crate::parse::core::lexer::{LexAtom, LexAtomKind};
use crate::parse::core::rope::TextRope;
use crate::parse::element::{BarrierMask, DyckContribution, ElementRegistry, LexMode};
use crate::parse::notice::InlineSlice;
use crate::parse::symbol::{GroupOpenTag, MacroShapeSummary};
use crate::parse::tree::NodeFlags;

/// Associative non-commutative typed-Dyck monoid over [`GroupOpenTag`]s.
///
/// Normal form:
/// - `crossed == true`: absorbing $\bot$ element for mismatched pairs (`{ \right)` or `\begin{a} \end{b}`).
/// - `closes`: unmatched closing delimiters `[-c_1, ..., -c_m]` in source order.
/// - `opens`: unmatched opening delimiters `[+o_1, ..., +o_n]` stack-ordered (last pushed = innermost open).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DyckSummary {
    pub(crate) closes: InlineSlice<GroupOpenTag, 4>,
    pub(crate) opens: InlineSlice<GroupOpenTag, 4>,
    pub(crate) crossed: bool,
}

impl DyckSummary {
    #[inline]
    pub(crate) fn neutral() -> Self {
        Self::default()
    }

    #[inline]
    pub(crate) fn open(tag: GroupOpenTag) -> Self {
        Self {
            closes: InlineSlice::new(),
            opens: InlineSlice::single(tag),
            crossed: false,
        }
    }

    #[inline]
    pub(crate) fn close(tag: GroupOpenTag) -> Self {
        Self {
            closes: InlineSlice::single(tag),
            opens: InlineSlice::new(),
            crossed: false,
        }
    }

    #[inline]
    pub(crate) fn crossed() -> Self {
        Self {
            closes: InlineSlice::new(),
            opens: InlineSlice::new(),
            crossed: true,
        }
    }

    #[inline]
    pub(crate) fn is_neutral(&self) -> bool {
        !self.crossed && self.closes.is_empty() && self.opens.is_empty()
    }

    pub(crate) fn push_open(&mut self, tag: GroupOpenTag) {
        if !self.crossed {
            self.opens.push(tag);
        }
    }

    pub(crate) fn push_close(&mut self, tag: GroupOpenTag) {
        if self.crossed {
            return;
        }
        if let Some(last_open) = self.opens.pop() {
            if last_open != tag {
                self.crossed = true;
                self.opens = InlineSlice::new();
                self.closes = InlineSlice::new();
            }
        } else {
            self.closes.push(tag);
        }
    }

    /// Associative monoid product `self * rhs`.
    pub(crate) fn combine(&self, rhs: &Self) -> Self {
        if self.crossed || rhs.crossed {
            return Self::crossed();
        }
        let mut out = self.clone();
        for &c in rhs.closes.as_slice() {
            out.push_close(c);
            if out.crossed {
                return out;
            }
        }
        out.opens.extend_from_slice(rhs.opens.as_slice());
        out
    }
}

/// Structural & algebraic fingerprint of an edited dirty slice produced by [`evaluate_dirty_algebra`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::parse::core) struct DirtyAlgebraSummary {
    pub(in crate::parse::core) dyck: DyckSummary,
    /// Barriers (`&`, `\\`, `\cr`, `\middle`, `\of`, `\over`) occurring at relative brace depth `0`!
    pub(in crate::parse::core) barriers_depth0: BarrierMask,
    pub(in crate::parse::core) flags: NodeFlags,
    /// 64-bit bloom filter of control-word / token texts present in the dirty slice,
    /// matched against active `DELIMITED_ARGS` delimiter signatures on left siblings!
    pub(in crate::parse::core) token_bloom: u64,
}

impl DirtyAlgebraSummary {
    #[inline]
    pub(in crate::parse::core) fn has_impure_shape(&self) -> bool {
        self.flags.intersects(NodeFlags::IMPURE_SHAPE)
            || self.barriers_depth0.intersects(BarrierMask::OVER_SPLIT)
    }
}

/// Classifies `atoms` (scanned from `rope[slice_base..]`) against BOTH `env` (user macros,
/// `\let` aliases, `MacroShapeSummary`, `autoload` triggers) AND `registry` (`&ElementRegistry`).
///
/// Crucially tracks `rel_brace_depth` so `\\` inside `{a \\ b}` (`rel_brace_depth > 0`) is NOT
/// misclassified as a grid `ROW_BRK` (`\begin{array}{c} {a \\ b} \end{array}`)!
pub(in crate::parse::core) fn evaluate_dirty_algebra(
    rope: &TextRope,
    slice_base: u32,
    atoms: &[LexAtom],
    mode: LexMode,
    env: &mut BindingEnv,
    registry: &ElementRegistry,
) -> DirtyAlgebraSummary {
    let mut out = DirtyAlgebraSummary::default();
    let mut rel_brace_depth: i32 = 0;
    let mut idx = 0usize;

    while idx < atoms.len() {
        let atom = atoms[idx];
        idx += 1;
        if atom.kind.is_trivia() {
            continue;
        }
        let abs_s = slice_base + atom.rel_start;
        let cow = rope.slice_to_cow(abs_s..abs_s + atom.len);
        let text = cow.as_ref();
        out.token_bloom |= MacroShapeSummary::token_bloom_bit(text);

        match atom.kind {
            LexAtomKind::OpenBrace => {
                out.dyck.push_open(GroupOpenTag::Brace);
                rel_brace_depth = rel_brace_depth.saturating_add(1);
            }
            LexAtomKind::CloseBrace => {
                out.dyck.push_close(GroupOpenTag::Brace);
                rel_brace_depth = (rel_brace_depth - 1).max(0);
            }
            LexAtomKind::CellSep => {
                if rel_brace_depth == 0 {
                    out.barriers_depth0 = out.barriers_depth0.union(BarrierMask::CELL_AMP);
                }
            }
            LexAtomKind::ControlWord | LexAtomKind::ControlChar => {
                let cs_name = text.strip_prefix('\\').unwrap_or(text);
                classify_control_seq(
                    cs_name,
                    mode,
                    rope,
                    slice_base,
                    atoms,
                    &mut idx,
                    &mut rel_brace_depth,
                    env,
                    registry,
                    &mut out,
                );
            }
            _ => {}
        }
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn classify_control_seq(
    cs_name: &str,
    mode: LexMode,
    rope: &TextRope,
    slice_base: u32,
    atoms: &[LexAtom],
    idx: &mut usize,
    rel_brace_depth: &mut i32,
    env: &mut BindingEnv,
    registry: &ElementRegistry,
    out: &mut DirtyAlgebraSummary,
) {
    // Tier 2: Check user `BindingEnv` (`\def`, `\newcommand`, `\let`, tombstones) first!
    if let Some(user_cs) = env.peek_control_seq_unrecorded(cs_name).cloned() {
        if let Some(frozen_id) = user_cs.frozen_element
            && let Some(spec) = registry.element_by_id(frozen_id)
        {
            apply_element_algebra(
                spec.algebra,
                rope,
                slice_base,
                atoms,
                idx,
                rel_brace_depth,
                env,
                out,
            );
            return;
        }
        apply_macro_shape(&user_cs.shape, *rel_brace_depth, out);
        return;
    }

    // Tier 3: Active package `ElementRegistry` lookup:
    if let Some((spec, _)) =
        registry.resolve_control_seq(cs_name, mode, env.pkg_order(), env.active_pkgs())
    {
        apply_element_algebra(
            spec.algebra,
            rope,
            slice_base,
            atoms,
            idx,
            rel_brace_depth,
            env,
            out,
        );
        return;
    }

    // Tier 4: Inactive `autoload` trigger mutates `BindingEnv` (activates a package!):
    if registry
        .find_autoload_package(cs_name, mode, env.autoload_pkgs(), env.active_pkgs())
        .is_some()
    {
        out.flags = out.flags.union(NodeFlags::HAS_ENV_WRITE);
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_element_algebra(
    alg: crate::parse::element::ElementAlgebra,
    rope: &TextRope,
    slice_base: u32,
    atoms: &[LexAtom],
    idx: &mut usize,
    rel_brace_depth: &mut i32,
    env: &mut BindingEnv,
    out: &mut DirtyAlgebraSummary,
) {
    if alg.mutates_env {
        out.flags = out.flags.union(NodeFlags::HAS_ENV_WRITE);
    }
    if alg.mutates_container_state {
        out.flags = out.flags.union(NodeFlags::HAS_CONTAINER_STATE);
    }
    if alg.opaque_lex {
        out.flags = out.flags.union(NodeFlags::OPAQUE_LEX);
    }
    if alg.peek_lookahead {
        out.flags = out.flags.union(NodeFlags::PEEKED_AHEAD);
    }
    if *rel_brace_depth == 0 && !alg.barrier.is_empty() {
        out.barriers_depth0 = out.barriers_depth0.union(alg.barrier);
        if alg.barrier.intersects(BarrierMask::OVER_SPLIT) {
            out.flags = out.flags.union(NodeFlags::HAS_GROUP_SPLIT);
        }
    }
    match alg.dyck {
        DyckContribution::Neutral => {}
        DyckContribution::OpenBrace => {
            out.dyck.push_open(GroupOpenTag::Brace);
            *rel_brace_depth = rel_brace_depth.saturating_add(1);
        }
        DyckContribution::CloseBrace => {
            out.dyck.push_close(GroupOpenTag::Brace);
            *rel_brace_depth = (*rel_brace_depth - 1).max(0);
        }
        DyckContribution::OpenBeginGroup => out.dyck.push_open(GroupOpenTag::BeginGroup),
        DyckContribution::CloseEndGroup => out.dyck.push_close(GroupOpenTag::BeginGroup),
        DyckContribution::OpenLeft => out.dyck.push_open(GroupOpenTag::LeftRight),
        DyckContribution::CloseRight => out.dyck.push_close(GroupOpenTag::LeftRight),
        DyckContribution::OpenEnv => {
            let sym = scan_braced_env_name(rope, slice_base, atoms, idx, env);
            out.dyck.push_open(GroupOpenTag::Env(sym));
            if env
                .peek_env_by_id_unrecorded(sym)
                .is_some_and(|u| u.shape.is_impure())
            {
                out.flags = out.flags.union(NodeFlags::HAS_ENV_WRITE);
            }
        }
        DyckContribution::CloseEnv => {
            let sym = scan_braced_env_name(rope, slice_base, atoms, idx, env);
            out.dyck.push_close(GroupOpenTag::Env(sym));
        }
    }
}

fn apply_macro_shape(
    shape: &MacroShapeSummary,
    rel_brace_depth: i32,
    out: &mut DirtyAlgebraSummary,
) {
    if shape.crossed_dyck {
        out.dyck = DyckSummary::crossed();
    } else {
        for &c in &*shape.unbalanced_closes {
            out.dyck.push_close(c);
        }
        for &o in &*shape.unbalanced_opens {
            out.dyck.push_open(o);
        }
    }
    if rel_brace_depth == 0 && !shape.barriers.is_empty() {
        out.barriers_depth0 = out.barriers_depth0.union(shape.barriers);
        if shape.barriers.intersects(BarrierMask::OVER_SPLIT) {
            out.flags = out.flags.union(NodeFlags::HAS_GROUP_SPLIT);
        }
    }
    if shape.has_delimited_params {
        out.flags = out.flags.union(NodeFlags::DELIMITED_ARGS);
    }
    if shape.mutates_env {
        out.flags = out.flags.union(NodeFlags::HAS_ENV_WRITE);
    }
    if shape.mutates_container_state {
        out.flags = out.flags.union(NodeFlags::HAS_CONTAINER_STATE);
    }
    if shape.has_opt_arg {
        out.flags = out.flags.union(NodeFlags::PEEKED_AHEAD);
    }
}

fn scan_braced_env_name(
    rope: &TextRope,
    slice_base: u32,
    atoms: &[LexAtom],
    idx: &mut usize,
    env: &mut BindingEnv,
) -> crate::parse::symbol::SymbolId {
    let mut scan = *idx;
    while scan < atoms.len() && atoms[scan].kind.is_trivia() {
        scan += 1;
    }
    if scan >= atoms.len() || atoms[scan].kind != LexAtomKind::OpenBrace {
        return env.intern_symbol("");
    }
    scan += 1;
    let mut name = String::new();
    while scan < atoms.len() {
        let a = atoms[scan];
        scan += 1;
        if a.kind == LexAtomKind::CloseBrace {
            *idx = scan;
            return env.intern_symbol(name.trim());
        }
        let abs_s = slice_base + a.rel_start;
        name.push_str(&rope.slice_to_cow(abs_s..abs_s + a.len));
    }
    *idx = scan;
    env.intern_symbol(name.trim())
}
