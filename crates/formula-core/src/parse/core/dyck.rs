//! `BindingEnv`-aware, brace-depth-exact typed-Dyck cancellation monoid (`DyckSummary`)
//! and dirty-slice algebraic classifier (`evaluate_dirty_algebra`, `§5.2`).

use crate::parse::core::env::BindingEnv;
use crate::parse::core::lexer::{AtomScanner, LexAtom, LexAtomKind};
use crate::parse::core::rope::TextRope;
use crate::parse::element::{BarrierMask, DyckContribution, ElementRegistry, LexMode};
use crate::parse::notice::InlineSlice;
use crate::parse::symbol::{GroupOpenTag, MacroShapeSummary};
use crate::parse::tree::NodeFlags;

/// Associative non-commutative typed-Dyck monoid over [`GroupOpenTag`]s.
///
/// Normal form:
/// - `crossed == true`: absorbing $\bot$ element for mismatched pairs.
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
    /// Barriers occurring at relative brace depth `0`!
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

/// Classifies `atoms` (scanned from `rope[slice_base..]`) against BOTH `env` and `registry`.
///
/// Tracks `rel_brace_depth` so barriers inside `{...}` (`rel_brace_depth > 0`) are not
/// misclassified as depth-0 barriers, and skips opaque payloads (`OpaqueScanRule`) so raw
/// characters inside opaque arguments are never miscounted as `{` or `}` (`Claude #4872751310`)!
pub(in crate::parse::core) fn evaluate_dirty_algebra(
    rope: &TextRope,
    slice_base: u32,
    slice_end: u32,
    atoms_in: &[LexAtom],
    mode: LexMode,
    env: &mut BindingEnv,
    registry: &ElementRegistry,
) -> DirtyAlgebraSummary {
    let mut atoms: std::borrow::Cow<'_, [LexAtom]> = std::borrow::Cow::Borrowed(atoms_in);
    let mut out = DirtyAlgebraSummary::default();
    let mut rel_brace_depth: i32 = 0;
    let mut idx = 0usize;
    let mut trailing_live_comment: Option<LexAtom> = None;

    while idx < atoms.len() {
        let atom = atoms[idx];
        idx += 1;
        if atom.kind == LexAtomKind::Comment {
            trailing_live_comment = Some(atom);
            continue;
        }
        trailing_live_comment = None;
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
                    atom.span().end(),
                    mode,
                    rope,
                    slice_base,
                    slice_end,
                    &mut atoms,
                    &mut idx,
                    &mut rel_brace_depth,
                    env,
                    registry,
                    &mut out,
                );
            }
            _ => {
                if mode.recognizes_math_specials()
                    && env.has_any_bindings_in(crate::parse::symbol::NamespaceId::ACTIVE_CHAR)
                    && let Some(active_def) = env.peek_active_char_unrecorded(text).cloned()
                {
                    apply_macro_shape(&active_def.shape, rel_brace_depth, &mut out);
                }
            }
        }
    }

    // If the dirty slice ends in a live `%` comment without a line terminator before `slice_end`
    // (or split right between `\r` and `\n`), that comment bleeds across `slice_end` into `right_tree`!
    if slice_end < rope.byte_len()
        && let Some(c_atom) = trailing_live_comment
    {
        let c_end = slice_base.saturating_add(c_atom.span().end());
        if c_end >= slice_end {
            let last_b = rope.byte_at(c_end.saturating_sub(1)).unwrap_or(0);
            let split_crlf = last_b == b'\r' && rope.byte_at(slice_end) == Some(b'\n');
            if (last_b != b'\n' && last_b != b'\r') || split_crlf {
                out.dyck = DyckSummary::crossed();
            }
        }
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn classify_control_seq(
    cs_name: &str,
    cmd_rel_end: u32,
    mode: LexMode,
    rope: &TextRope,
    slice_base: u32,
    slice_end: u32,
    atoms: &mut std::borrow::Cow<'_, [LexAtom]>,
    idx: &mut usize,
    rel_brace_depth: &mut i32,
    env: &mut BindingEnv,
    registry: &ElementRegistry,
    out: &mut DirtyAlgebraSummary,
) {
    // Tier 2: Check user `BindingEnv` first!
    if let Some(user_cs) = env.peek_control_seq_unrecorded(cs_name).cloned() {
        if let Some(frozen_id) = user_cs.frozen_element
            && let Some(spec) = registry.element_by_id(frozen_id)
        {
            apply_element_algebra(
                spec.algebra,
                spec.role,
                cmd_rel_end,
                mode,
                rope,
                slice_base,
                slice_end,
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

    // Tier 3: Active package $O(1)$ `ElementRegistry` lookup:
    if let Some((spec, _)) =
        registry.resolve_control_seq(cs_name, mode, env.pkg_ranks(), env.active_pkgs())
    {
        apply_element_algebra(
            spec.algebra,
            spec.role,
            cmd_rel_end,
            mode,
            rope,
            slice_base,
            slice_end,
            atoms,
            idx,
            rel_brace_depth,
            env,
            out,
        );
        return;
    }

    // Tier 4: Inactive $O(1)$ `autoload` trigger mutates `BindingEnv`:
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
    role: crate::parse::element::ElementRole,
    cmd_rel_end: u32,
    mode: LexMode,
    rope: &TextRope,
    slice_base: u32,
    slice_end: u32,
    atoms: &mut std::borrow::Cow<'_, [LexAtom]>,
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
    if alg.opaque_lex || alg.opaque_rule.is_some() {
        out.flags = out.flags.union(NodeFlags::OPAQUE_LEX);
    }
    if alg.peek_lookahead {
        out.flags = out.flags.union(NodeFlags::PEEKED_AHEAD);
    }
    if let Some(raw_rule) = alg.raw_arg_rule {
        if !advance_raw_arg_rule(rope, slice_base, atoms, idx, raw_rule, out) {
            out.dyck = DyckSummary::crossed();
            *idx = atoms.len();
            return;
        }
    }
    if *rel_brace_depth == 0 && role == crate::parse::element::ElementRole::ScopeSwitch {
        out.flags = out.flags.union(NodeFlags::HAS_STYLE_WRITE);
    }
    if *rel_brace_depth == 0 && !alg.barrier.is_empty() {
        out.barriers_depth0 = out.barriers_depth0.union(alg.barrier);
        if alg.barrier.intersects(BarrierMask::OVER_SPLIT) {
            out.flags = out.flags.union(NodeFlags::HAS_GROUP_SPLIT);
        }
    }

    // If this element scans an opaque raw argument (`VerbDelimiter`, `BracedRawArg`, etc.),
    // advance `idx` past the opaque span (re-lexing if the opaque terminator split a `%` comment
    // or `\` token!) so raw characters inside it are neither miscounted nor allowed to swallow
    // subsequent tokens (`Claude #4872751310`)!
    if let Some(rule) = alg.opaque_rule {
        let abs_after_cmd = slice_base.saturating_add(cmd_rel_end);
        match AtomScanner::scan_opaque(rope, slice_base, abs_after_cmd, slice_end, rule) {
            Ok((consumed_rel, _, _)) => {
                advance_atoms_to_rel_byte(
                    atoms,
                    idx,
                    consumed_rel.end(),
                    rope,
                    slice_base,
                    slice_end,
                    mode,
                );
            }
            Err(crate::parse::core::lexer::OpaqueScanFailure::MissingDelimiter { at_rel })
                if matches!(
                    rule,
                    crate::parse::core::lexer::OpaqueScanRule::BracedRawArg
                ) && (slice_base.saturating_add(at_rel) < slice_end
                    || slice_end >= rope.byte_len()) =>
            {
                // Stopped at a real non-`{` byte inside the slice (or at true EOF): advance past skipped trivia.
                advance_atoms_to_rel_byte(atoms, idx, at_rel, rope, slice_base, slice_end, mode);
            }
            Err(_) => {
                // Unterminated opaque span (or trailing `\color` at `slice_end`) reaches `slice_end`
                // and may bleed across `slice_end` into `right_tree`!
                out.dyck = DyckSummary::crossed();
                *idx = atoms.len();
                return;
            }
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
        DyckContribution::OpenCustom(kind) => out.dyck.push_open(GroupOpenTag::Custom(kind)),
        DyckContribution::CloseCustom(kind) => out.dyck.push_close(GroupOpenTag::Custom(kind)),
        DyckContribution::OpenNamed(kind) => {
            let sym = scan_braced_name(rope, slice_base, atoms, idx, env);
            out.dyck.push_open(GroupOpenTag::Named(kind, sym));
            if env
                .peek_env_by_id_unrecorded(sym)
                .is_some_and(|u| u.shape.is_impure())
            {
                out.flags = out.flags.union(NodeFlags::HAS_ENV_WRITE);
            }
        }
        DyckContribution::CloseNamed(kind) => {
            let sym = scan_braced_name(rope, slice_base, atoms, idx, env);
            out.dyck.push_close(GroupOpenTag::Named(kind, sym));
        }
    }
}

fn advance_atoms_to_rel_byte(
    atoms: &mut std::borrow::Cow<'_, [LexAtom]>,
    idx: &mut usize,
    target_rel: u32,
    rope: &TextRope,
    slice_base: u32,
    slice_end: u32,
    mode: LexMode,
) {
    while *idx < atoms.len() {
        let a = atoms[*idx];
        if a.span().end() <= target_rel {
            *idx += 1;
        } else if a.rel_start < target_rel {
            let abs_resume = slice_base.saturating_add(target_rel).min(slice_end);
            let mut tail = AtomScanner::scan_rope_slice(rope, abs_resume..slice_end, mode);
            for t in &mut tail {
                t.rel_start += target_rel;
            }
            let vec = atoms.to_mut();
            vec.truncate(*idx);
            vec.extend(tail);
            break;
        } else {
            break;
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

fn scan_braced_name(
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

fn advance_raw_arg_rule(
    rope: &TextRope,
    slice_base: u32,
    atoms: &[LexAtom],
    idx: &mut usize,
    rule: crate::parse::element::RawArgScanRule,
    out: &mut DirtyAlgebraSummary,
) -> bool {
    let mut record_tok = |a: LexAtom| {
        if !a.kind.is_trivia() {
            let abs_s = slice_base + a.rel_start;
            let cow = rope.slice_to_cow(abs_s..abs_s + a.len);
            out.token_bloom |= MacroShapeSummary::token_bloom_bit(&cow);
        }
    };

    let mut scan = *idx;
    while scan < atoms.len() && atoms[scan].kind.is_trivia() {
        scan += 1;
    }
    if scan >= atoms.len() {
        *idx = scan;
        return false;
    }
    // 1. Target LHS token:
    record_tok(atoms[scan]);
    scan += 1;

    match rule {
        crate::parse::element::RawArgScanRule::HeadParamsAndBracedBody => {
            // 2. Raw parameter template tokens up to `{`:
            while scan < atoms.len() && atoms[scan].kind != LexAtomKind::OpenBrace {
                record_tok(atoms[scan]);
                scan += 1;
            }
            if scan >= atoms.len() {
                *idx = scan;
                return false;
            }
            // 3. Balanced `{ ... }` body:
            record_tok(atoms[scan]);
            scan += 1;
            let mut depth = 1u32;
            while scan < atoms.len() {
                let a = atoms[scan];
                record_tok(a);
                scan += 1;
                if a.kind == LexAtomKind::OpenBrace {
                    depth += 1;
                } else if a.kind == LexAtomKind::CloseBrace {
                    depth -= 1;
                    if depth == 0 {
                        *idx = scan;
                        return true;
                    }
                }
            }
            *idx = scan;
            false
        }
        crate::parse::element::RawArgScanRule::AliasAssignment => {
            while scan < atoms.len() && atoms[scan].kind.is_trivia() {
                scan += 1;
            }
            if scan < atoms.len() {
                let abs_s = slice_base + atoms[scan].rel_start;
                if rope.slice_to_cow(abs_s..abs_s + atoms[scan].len).as_ref() == "=" {
                    record_tok(atoms[scan]);
                    scan += 1;
                    while scan < atoms.len() && atoms[scan].kind.is_trivia() {
                        scan += 1;
                    }
                }
            }
            if scan >= atoms.len() {
                *idx = scan;
                return false;
            }
            // RHS token (even if `{` or `}`!):
            record_tok(atoms[scan]);
            *idx = scan + 1;
            true
        }
    }
}
