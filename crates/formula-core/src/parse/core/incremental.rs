//! Call-span, `BindingEnv`-aware, and `OPAQUE_LEX`-safe 4-regime sublinear incremental
//! reparser (`reparse_incremental`, `§5.2`).
//!
//! Structural invariant (`§3.1, §7.1`):
//! - Zero references to `crate::symbols`, `crate::variants`, `SemanticKind`, or grammar-specific
//!   syntax in `parse::core::incremental`.
//!
//! Regimes:
//! 1. [`Recomb::BalancedWindow`]: Pure balanced dirty window (`!IMPURE_SHAPE && !HAS_STYLE_WRITE`
//!    & neutral Dyck & no depth-0 barrier) — parses only `dirty_atoms` and joins `SyntaxChunk`
//!    B-trees in $O(\log N)$.
//! 2. [`Recomb::UnclosedTailHorizon`]: Right-biased unclosed-opener horizon typed at suffix —
//!    `0` left bytes re-lexed, parses only the unclosed tail horizon and joins onto `win.left`
//!    in $O(\log N)$.
//! 3. [`Recomb::GridRowSlice`]: Row-granular `BodyStructure::Grid` slice splitting strictly at
//!    relative brace depth `0` row/cell separators.
//! 4. [`Recomb::AscendContainer`]: Impure/delimited macro, `GroupSplit`, `HAS_CONTAINER_STATE`,
//!    `HAS_STYLE_WRITE`, or crossed delimiter — ascends 1 zipper frame and re-walks the parent
//!    container while reusing unchanged sibling chunks via `ParseCache` ($O(1)$ per reused chunk).

use std::ops::Range;
use std::sync::Arc;

use crate::parse::core::cache::{ParseCache, ScopeStyle};
use crate::parse::core::cursor::CoreCursor;
use crate::parse::core::driver::{Host, ListEntry, collect_all_leaf_chunks, drive_full};
use crate::parse::core::dyck::{DirtyAlgebraSummary, evaluate_dirty_algebra};
use crate::parse::core::env::BindingEnv;
use crate::parse::core::lexer::{AtomScanner, LexAtom, LexAtomKind};
use crate::parse::core::rope::TextRope;
use crate::parse::core::sink::FullBuilder;
use crate::parse::element::{
    BarrierMask, BodyStructure, ElementId, ElementRegistry, ElementRole, LexMode, RoleTag,
};
use crate::parse::host::{AtomEntry, StopCond};
use crate::parse::notice::{Notice, NoticeSource};
use crate::parse::symbol::{NamespaceId, SymbolTable};
use crate::parse::tree::{
    ChunkPayload, NodeFlags, ParsedFormula, SyntaxChild, SyntaxChunk, SyntaxNode, SyntaxToken,
};
use crate::semantic::{MathLevel, SemanticItem};
use crate::session::StepStats;
use crate::stack::Calls;

/// Single ancestor frame in the $O(\log N)$ isolating-container zipper (`§5.2`).
#[derive(Clone, Debug)]
struct ZipperFrame {
    container: Arc<SyntaxNode>,
    prev_abs_start: u32,
}

/// Dirty window produced by `split_chunk_btree` inside an isolating container.
#[derive(Clone, Debug)]
struct ChunkSplitWindow {
    left_tree: Option<Arc<SyntaxChunk>>,
    left_byte_len: u32,
    replaced_leaves: Vec<Arc<SyntaxChunk>>,
    replaced_byte_len: u32,
    replaced_flags: NodeFlags,
    right_tree: Option<Arc<SyntaxChunk>>,
    next_abs_bytes: Range<u32>,
}

/// Four incremental recombination regimes (`§5.2`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(in crate::parse::core) enum Recomb {
    BalancedWindow,
    UnclosedTailHorizon,
    GridRowSlice,
    AscendContainer,
}

/// Incrementally updates `prev` after replacing byte range `del` with `ins_len` bytes in `next_rope`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn reparse_incremental(
    prev: &ParsedFormula,
    next_rope: &TextRope,
    del: Range<u32>,
    ins_len: u32,
    registry: &ElementRegistry,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
    math_level: MathLevel,
) -> ParsedFormula {
    let mut zipper = descend_to_isolating_container(&prev.syntax_root, del.clone());
    let mut working_env = env_in.clone();

    while let Some(frame) = zipper.last().cloned() {
        let is_root = zipper.len() == 1;
        let rel_del_start = del.start.saturating_sub(frame.prev_abs_start);
        let rel_del_end = del.end.saturating_sub(frame.prev_abs_start);

        let (win, dirty_atoms) = split_chunk_btree(
            &frame.container,
            frame.prev_abs_start,
            rel_del_start..rel_del_end,
            ins_len,
            next_rope,
            &working_env,
            registry,
        );

        let algebra = evaluate_dirty_algebra(
            next_rope,
            win.next_abs_bytes.start,
            win.next_abs_bytes.end,
            &dirty_atoms,
            frame.container.entry_mode,
            &mut working_env,
            registry,
        );

        let delim_seam_hit = win.left_tree.as_ref().is_some_and(|lt| {
            lt.summary.flags.contains(NodeFlags::DELIMITED_ARGS)
                && (lt.summary.delimiter_bloom & algebra.token_bloom) != 0
        });

        let regime = if delim_seam_hit {
            Recomb::AscendContainer
        } else {
            plan_recombination(&frame.container, &win, &algebra, registry)
        };

        match regime {
            Recomb::BalancedWindow | Recomb::UnclosedTailHorizon if is_root => {
                if can_splice_root_window(prev, &win, env_in, math_level, next_rope.byte_len()) {
                    return splice_root_window(
                        prev,
                        next_rope,
                        &del,
                        ins_len,
                        &win,
                        dirty_atoms,
                        registry,
                        env_in,
                        cache,
                        math_level,
                    );
                }
                return rewalk_root_with_chunk_cache(
                    next_rope, &win, registry, env_in, cache, math_level,
                );
            }
            Recomb::GridRowSlice if !is_root => {
                zipper.pop();
            }
            Recomb::BalancedWindow | Recomb::UnclosedTailHorizon => {
                zipper.pop();
            }
            Recomb::AscendContainer | Recomb::GridRowSlice => {
                if is_root {
                    return rewalk_root_with_chunk_cache(
                        next_rope, &win, registry, env_in, cache, math_level,
                    );
                }
                zipper.pop();
            }
        }
    }

    drive_full(next_rope, registry, env_in, cache, math_level)
}

/// $O(\log N)$ descent stopping ONLY at isolating containers (`!OPAQUE_LEX && ISOLATING_CONTAINER`)
/// that strictly enclose `del` (`[node_start < del.start && del.end < node_end]`).
fn descend_to_isolating_container(root: &Arc<SyntaxNode>, del: Range<u32>) -> Vec<ZipperFrame> {
    let mut path = vec![ZipperFrame {
        container: Arc::clone(root),
        prev_abs_start: 0,
    }];
    let mut cur = Arc::clone(root);
    let mut cur_base = 0u32;

    loop {
        let mut descend_to: Option<(Arc<SyntaxNode>, u32)> = None;
        {
            let mut stack: Vec<(&SyntaxChunk, u32)> = vec![(cur.chunks.as_ref(), cur_base)];
            'chunk_walk: while let Some((chunk, c_base)) = stack.pop() {
                let c_end = c_base + chunk.summary.byte_len;
                if del.start < c_base || del.end > c_end {
                    continue;
                }
                match &chunk.payload {
                    ChunkPayload::Internal { children, .. } => {
                        let mut sub_base = c_end;
                        for sub in children.iter().rev() {
                            sub_base -= sub.summary.byte_len;
                            let sub_end = sub_base + sub.summary.byte_len;
                            if del.start >= sub_base && del.end <= sub_end {
                                stack.push((sub.as_ref(), sub_base));
                                break;
                            }
                        }
                    }
                    ChunkPayload::Leaf(kids) => {
                        let mut k_base = c_base;
                        for kid in kids {
                            let k_len = kid.byte_len();
                            let k_end = k_base + k_len;
                            if let SyntaxChild::Node(sub_node) = kid
                                && sub_node.can_isolate_descent()
                                && del.start > k_base
                                && del.end < k_end
                            {
                                descend_to = Some((Arc::clone(sub_node), k_base));
                                break 'chunk_walk;
                            }
                            k_base = k_end;
                        }
                    }
                }
            }
        }
        if let Some((next_node, k_base)) = descend_to {
            path.push(ZipperFrame {
                container: Arc::clone(&next_node),
                prev_abs_start: k_base,
            });
            cur = next_node;
            cur_base = k_base;
        } else {
            break;
        }
    }
    path
}

/// Splits `container.chunks` around `rel_del` in $O(\log N)$, expanding across bidirectional
/// lexical token-coalescing (`ControlWord`, `Comment`, `Whitespace`, `$$`), optional `[`/`*`
/// lookahead followers, `PEEKED_AHEAD | RECOVERED_AT_END | OPAQUE_LEX`, and `NucleusModifier`/macro seams!
fn split_chunk_btree(
    container: &Arc<SyntaxNode>,
    container_prev_abs: u32,
    rel_del: Range<u32>,
    ins_len: u32,
    next_rope: &TextRope,
    env: &BindingEnv,
    registry: &ElementRegistry,
) -> (ChunkSplitWindow, Vec<LexAtom>) {
    let mode = container.entry_mode;
    let del_len = rel_del.end - rel_del.start;
    let exp_start = rel_del.start.saturating_sub(1);
    let exp_end = rel_del.end.saturating_add(1).min(container.byte_len);

    let (mut left_tree, mut left_bytes, mut mid_leaves, mut right_tree) =
        SyntaxChunk::split_around_byte_range(&container.chunks, exp_start, exp_end);
    let mut replaced_bytes: u32 = mid_leaves.iter().map(|c| c.summary.byte_len).sum();

    // 1. Pull trailing leaves of `left_tree` while the rightmost leaf has
    //    `RECOVERED_AT_END | PEEKED_AHEAD | OPAQUE_LEX`, coalesces lexically across `win_start`,
    //    or precedes a `NucleusModifier` / user macro at `win_start`!
    let mut satisfied_left_modifier = false;
    while let Some(lt) = &left_tree {
        let win_start = container_prev_abs.saturating_add(left_bytes);
        let need_reparse = rightmost_leaf_needs_reparse(lt);
        let need_lex =
            left_lexical_seam_coalesces(lt, next_rope, container_prev_abs, win_start, mode);
        let need_mod = !satisfied_left_modifier
            && starts_with_nucleus_modifier_or_macro(next_rope, win_start, mode, env, registry);
        if !need_reparse && !need_lex && !need_mod {
            break;
        }
        let last_pos = lt.summary.byte_len.saturating_sub(1);
        let (new_l, new_l_bytes, mut pulled, _) =
            SyntaxChunk::split_around_byte_range(lt, last_pos, lt.summary.byte_len);
        if pulled.is_empty() {
            break;
        }
        let pulled_bytes: u32 = pulled.iter().map(|c| c.summary.byte_len).sum();
        let pulled_has_non_trivia = pulled.iter().any(|c| chunk_has_non_trivia(c));
        if need_mod && pulled_has_non_trivia {
            satisfied_left_modifier = true;
        }
        left_tree = new_l;
        left_bytes = new_l_bytes;
        replaced_bytes = replaced_bytes.saturating_add(pulled_bytes);
        pulled.append(&mut mid_leaves);
        mid_leaves = pulled;
    }

    let next_win_start = container_prev_abs.saturating_add(left_bytes);
    let mut next_win_end = next_win_start
        .saturating_add(
            replaced_bytes
                .saturating_add(ins_len)
                .saturating_sub(del_len),
        )
        .min(next_rope.byte_len());
    let mut dirty_atoms =
        AtomScanner::scan_rope_slice(next_rope, next_win_start..next_win_end, mode);

    // 2. Pull leading leaves of `right_tree` while the dirty window's final token coalesces across
    //    `next_win_end` (`\q` + `t` -> `\qt`, `\` + char, `%` comment without `\n`, `%..\r` + `\n`,
    //    contiguous whitespace, `$` + `$`), precedes an optional `[`/`*` command follower, or
    //    `right_tree` starts with a `NucleusModifier` / user macro (`Claude #4875408168`)!
    while let Some(rt) = &right_tree {
        let need_lex = right_lexical_seam_coalesces(&dirty_atoms, next_rope, next_win_end, mode);
        let need_opt = right_optional_follower_seam(&dirty_atoms, next_rope, next_win_end, mode);
        let need_mod =
            starts_with_nucleus_modifier_or_macro(next_rope, next_win_end, mode, env, registry);
        if !need_lex && !need_opt && !need_mod {
            break;
        }
        let (first_r, _, mut pulled, rem_r) = SyntaxChunk::split_around_byte_range(rt, 0, 0);
        debug_assert!(first_r.is_none());
        if pulled.is_empty() {
            break;
        }
        let pulled_bytes: u32 = pulled.iter().map(|c| c.summary.byte_len).sum();
        replaced_bytes = replaced_bytes.saturating_add(pulled_bytes);
        mid_leaves.append(&mut pulled);
        right_tree = rem_r;

        next_win_end = next_win_start
            .saturating_add(
                replaced_bytes
                    .saturating_add(ins_len)
                    .saturating_sub(del_len),
            )
            .min(next_rope.byte_len());
        let rescan_rel_start = dirty_atoms.pop().map_or(0, |last| last.rel_start);
        let rescan_abs_start = next_win_start.saturating_add(rescan_rel_start);
        let mut tail_atoms =
            AtomScanner::scan_rope_slice(next_rope, rescan_abs_start..next_win_end, mode);
        for a in &mut tail_atoms {
            a.rel_start += rescan_rel_start;
        }
        dirty_atoms.extend(tail_atoms);
    }

    let mut replaced_flags = NodeFlags::NONE;
    for c in &mid_leaves {
        replaced_flags = replaced_flags.union(c.flags());
    }

    (
        ChunkSplitWindow {
            left_tree,
            left_byte_len: left_bytes,
            replaced_leaves: mid_leaves,
            replaced_byte_len: replaced_bytes,
            replaced_flags,
            right_tree,
            next_abs_bytes: next_win_start..next_win_end,
        },
        dirty_atoms,
    )
}

#[inline]
fn token_coalesces_across_seam(
    kind: LexAtomKind,
    len: u32,
    prev_b: Option<u8>,
    next_b: Option<u8>,
    mode: LexMode,
) -> bool {
    let Some(nb) = next_b else {
        return false;
    };
    // Never split across UTF-8 continuation bytes:
    if (nb & 0b1100_0000) == 0b1000_0000 {
        return true;
    }
    match kind {
        LexAtomKind::Comment => match prev_b {
            Some(b'\n') => false,
            Some(b'\r') => nb == b'\n',
            _ => true,
        },
        LexAtomKind::Whitespace => matches!(nb, b' ' | b'\t' | b'\r' | b'\n'),
        LexAtomKind::ControlWord => {
            len == 1
                || nb.is_ascii_alphabetic()
                || (mode == LexMode::InternalAtLetter && nb == b'@')
        }
        LexAtomKind::DollarMark => nb == b'$',
        _ => false,
    }
}

fn rightmost_syntax_token(chunk: &SyntaxChunk) -> Option<SyntaxToken> {
    let mut stack: Vec<&SyntaxChunk> = vec![chunk];
    while let Some(cur) = stack.pop() {
        match &cur.payload {
            ChunkPayload::Internal { children, .. } => {
                for c in children.iter() {
                    if c.summary.byte_len > 0 {
                        stack.push(c.as_ref());
                    }
                }
            }
            ChunkPayload::Leaf(kids) => {
                for k in kids.iter().rev() {
                    if k.byte_len() == 0 {
                        continue;
                    }
                    match k {
                        SyntaxChild::Token(t) => return Some(*t),
                        SyntaxChild::Node(n) => {
                            stack.push(n.chunks.as_ref());
                            break;
                        }
                    }
                }
            }
        }
    }
    None
}

fn left_lexical_seam_coalesces(
    left_tree: &SyntaxChunk,
    rope: &TextRope,
    container_abs_start: u32,
    seam_abs: u32,
    mode: LexMode,
) -> bool {
    if seam_abs <= container_abs_start || seam_abs >= rope.byte_len() {
        return false;
    }
    let Some(tok) = rightmost_syntax_token(left_tree) else {
        return false;
    };
    token_coalesces_across_seam(
        tok.kind,
        tok.len,
        rope.byte_at(seam_abs - 1),
        rope.byte_at(seam_abs),
        mode,
    )
}

fn right_lexical_seam_coalesces(
    dirty_atoms: &[LexAtom],
    rope: &TextRope,
    seam_abs: u32,
    mode: LexMode,
) -> bool {
    if seam_abs == 0 || seam_abs >= rope.byte_len() {
        return false;
    }
    let Some(last) = dirty_atoms.last() else {
        return false;
    };
    token_coalesces_across_seam(
        last.kind,
        last.len,
        rope.byte_at(seam_abs - 1),
        rope.byte_at(seam_abs),
        mode,
    )
}

fn right_optional_follower_seam(
    dirty_atoms: &[LexAtom],
    rope: &TextRope,
    seam_abs: u32,
    mode: LexMode,
) -> bool {
    if seam_abs >= rope.byte_len() {
        return false;
    }
    let ends_with_cs = dirty_atoms
        .iter()
        .rev()
        .find(|a| !a.kind.is_trivia())
        .is_some_and(|a| matches!(a.kind, LexAtomKind::ControlWord | LexAtomKind::ControlChar));
    if !ends_with_cs {
        return false;
    }
    if rope.byte_at(seam_abs) == Some(b'*') {
        return true;
    }
    AtomScanner::first_non_trivia_atom(rope, seam_abs, mode).is_some_and(|(s, first)| {
        first.kind == LexAtomKind::OpenBracket
            || (first.kind == LexAtomKind::CharTok && rope.byte_at(s) == Some(b'*'))
    })
}

fn chunk_has_non_trivia(chunk: &SyntaxChunk) -> bool {
    match &chunk.payload {
        ChunkPayload::Leaf(kids) => kids.iter().any(|k| match k {
            SyntaxChild::Token(t) => !t.kind.is_trivia(),
            SyntaxChild::Node(_) => true,
        }),
        ChunkPayload::Internal { .. } => true,
    }
}

fn rightmost_leaf_needs_reparse(tree: &SyntaxChunk) -> bool {
    let mut cur = tree;
    loop {
        match &cur.payload {
            ChunkPayload::Leaf(_) => {
                return cur.summary.flags.intersects(
                    NodeFlags::RECOVERED_AT_END
                        .union(NodeFlags::PEEKED_AHEAD)
                        .union(NodeFlags::OPAQUE_LEX),
                );
            }
            ChunkPayload::Internal { children, .. } => {
                let Some(last) = children.last() else {
                    return false;
                };
                cur = last.as_ref();
            }
        }
    }
}

fn starts_with_nucleus_modifier_or_macro(
    rope: &TextRope,
    abs_start: u32,
    mode: LexMode,
    env: &BindingEnv,
    registry: &ElementRegistry,
) -> bool {
    if !mode.recognizes_math_specials() || abs_start >= rope.byte_len() {
        return false;
    }
    let Some((s, first)) = AtomScanner::first_non_trivia_atom(rope, abs_start, mode) else {
        return false;
    };
    let cow = rope.slice_to_cow(s..s + first.len);
    match first.kind {
        LexAtomKind::ControlWord | LexAtomKind::ControlChar => {
            let cs = cow.strip_prefix('\\').unwrap_or(&cow);
            if env.peek_control_seq_unrecorded(cs).is_some() {
                return true;
            }
            registry
                .resolve_control_seq(cs, mode, env.pkg_ranks(), env.active_pkgs())
                .is_some_and(|(spec, _)| spec.role == ElementRole::NucleusModifier)
        }
        _ => cow
            .chars()
            .next()
            .and_then(|ch| registry.resolve_char(ch, mode, env.pkg_ranks(), env.active_pkgs()))
            .is_some_and(|(spec, _)| spec.role == ElementRole::NucleusModifier),
    }
}

/// Evaluates which of the 4 recombination regimes (`§5.2`) applies to `(container, win, algebra)`.
fn plan_recombination(
    container: &Arc<SyntaxNode>,
    win: &ChunkSplitWindow,
    algebra: &DirtyAlgebraSummary,
    registry: &ElementRegistry,
) -> Recomb {
    let style_or_impure = NodeFlags::IMPURE_SHAPE.union(NodeFlags::HAS_STYLE_WRITE);
    if win.replaced_flags.intersects(style_or_impure)
        || algebra.has_impure_shape()
        || algebra.flags.contains(NodeFlags::HAS_STYLE_WRITE)
    {
        return Recomb::AscendContainer;
    }
    if algebra.dyck.crossed {
        return Recomb::AscendContainer;
    }

    let body_kind = registry
        .element_by_id(container.elem_id)
        .map_or(BodyStructure::Sequence, |s| s.algebra.body);

    if algebra.dyck.is_neutral() && algebra.barriers_depth0.is_empty() {
        return Recomb::BalancedWindow;
    }

    if algebra.dyck.closes.is_empty()
        && !algebra.dyck.opens.is_empty()
        && win.right_tree.is_none()
        && algebra.barriers_depth0.is_empty()
    {
        return Recomb::UnclosedTailHorizon;
    }

    if let BodyStructure::Grid { cell_sep, row_sep } = body_kind {
        let allowed = cell_sep.union(row_sep);
        if algebra.dyck.is_neutral() && (algebra.barriers_depth0.0 & !allowed.0) == 0 {
            return Recomb::GridRowSlice;
        }
    }

    Recomb::AscendContainer
}

fn can_splice_root_window(
    prev: &ParsedFormula,
    win: &ChunkSplitWindow,
    env_in: &BindingEnv,
    math_level: MathLevel,
    next_total_len: u32,
) -> bool {
    // Reject direct root-window splice whenever the caller supplies a modified incoming
    // `BindingEnv` or `MathLevel`, routing through `rewalk_root_with_chunk_cache` so retained
    // sibling chunks validate their `CompactReadSet`s against `env_in` (`Codex #4876095537`)!
    if prev.entry_math_level != math_level
        || prev.entry_env_witness128 != env_in.state_witness128()
        || env_in.has_any_bindings_in(NamespaceId::ACTIVE_CHAR)
    {
        return false;
    }
    // Reject direct root-window splice whenever `prev` had notices (`Claude #4872751323`),
    // `IMPURE_SHAPE`, or unbraced top-level style mutations (`HAS_STYLE_WRITE`, `Claude #4872751275`)!
    let root_disallow = NodeFlags::IMPURE_SHAPE
        .union(NodeFlags::HAS_STYLE_WRITE)
        .union(NodeFlags::HAS_NOTICE);
    if prev.syntax_root.flags.intersects(root_disallow) || !prev.notices.is_empty() {
        return false;
    }
    if !prev.syntax_root.chunks.summary.dyck.is_neutral() {
        return false;
    }
    let left_pure = win
        .left_tree
        .as_ref()
        .is_none_or(|lt| !lt.flags().intersects(root_disallow) && lt.summary.dyck.is_neutral());
    let right_pure = win
        .right_tree
        .as_ref()
        .is_none_or(|rt| !rt.flags().intersects(root_disallow) && rt.summary.dyck.is_neutral());
    if !left_pure || !right_pure {
        return false;
    }

    // Reject upfront if retained `left_tree` / `right_tree` expansions already exceed formula-wide
    // `max_macros` or `max_buffer` against `next_total_len` (`Codex #4875411264`, `#4875411281`)!
    let max_macros = env_in.max_macros();
    let max_buffer = env_in.max_buffer();
    let left_exp = win.left_tree.as_ref().map_or(0, |lt| lt.summary.expansions);
    let right_exp = win
        .right_tree
        .as_ref()
        .map_or(0, |rt| rt.summary.expansions);
    if left_exp.saturating_add(right_exp) > max_macros {
        return false;
    }
    if let Some(lt) = &win.left_tree
        && let Some(peak) = lt.summary.peak_splice_buffer
    {
        let tail_after_left = next_total_len.saturating_sub(win.next_abs_bytes.start);
        if peak.saturating_add(tail_after_left) > max_buffer {
            return false;
        }
    }
    if let Some(rt) = &win.right_tree
        && rt
            .summary
            .peak_splice_buffer
            .is_some_and(|p| p > max_buffer)
    {
        return false;
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn splice_root_window(
    prev: &ParsedFormula,
    next_rope: &TextRope,
    del: &Range<u32>,
    ins_len: u32,
    win: &ChunkSplitWindow,
    dirty_atoms: Vec<LexAtom>,
    registry: &ElementRegistry,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
    math_level: MathLevel,
) -> ParsedFormula {
    let Some(prev_items) = (registry.hooks.extract_root_items)(&prev.program.root) else {
        return rewalk_root_with_chunk_cache(next_rope, win, registry, env_in, cache, math_level);
    };

    let calls = Calls::new();
    let mut working_env = env_in.clone();
    working_env.compact_interner_if_needed();
    let entry_style = ScopeStyle::for_math_level(math_level);
    let win_start = win.next_abs_bytes.start;
    let win_end = win.next_abs_bytes.end;

    let cursor = CoreCursor::new(
        next_rope,
        win_start,
        win_end,
        LexMode::Math,
        Some(dirty_atoms),
    );
    let left_scopes = win
        .left_tree
        .as_ref()
        .map_or(0, |lt| lt.summary.scopes_opened);
    let left_expansions = win.left_tree.as_ref().map_or(0, |lt| lt.summary.expansions);
    let right_expansions = win
        .right_tree
        .as_ref()
        .map_or(0, |rt| rt.summary.expansions);
    let replaced_scopes: u32 = win
        .replaced_leaves
        .iter()
        .map(|c| c.summary.scopes_opened)
        .sum();
    let mut mid_builder = FullBuilder::new();
    mid_builder.set_initial_next_scope_id(1u32.saturating_add(left_scopes));

    let (
        mut mid_items,
        ir_rebuilt,
        exit_style,
        reached_left,
        used_expansions_after_mid,
        max_macros,
        max_buffer,
        hit_construct_eof,
    ) = calls.run(async {
        let mut host = Host::new(
            calls.clone(),
            next_rope,
            registry,
            cursor,
            &mut working_env,
            Some(cache),
            entry_style,
            &mut mid_builder,
        );
        // Charge macro expansions already executed in `win.left_tree` (`Codex #4875411264`):
        host.budget.used_expansions = left_expansions;
        let root_m = host.open_isolating_node(ElementId::ROOT, RoleTag::ROOT, LexMode::Math);
        let _ = host.run_sequence_loop(StopCond::Eof).await;
        let ex_st = host.active_style();
        let reached_left = host
            .groups
            .last()
            .is_some_and(|g| g.reached_before_empty_start);
        let built_items = host
            .groups
            .pop()
            .map_or_else(Vec::new, |mut g| g.finalize_items(registry));
        // Pass `clears_scoped_flags: false` so `mid_root.flags` retains `HAS_STYLE_WRITE | IMPURE_SHAPE`!
        let _ = host.builder.close_node(root_m, None, &built_items, false);
        (
            built_items,
            host.ir_rebuilt,
            ex_st,
            reached_left,
            host.budget.used_expansions,
            host.budget.max_macros,
            host.budget.max_buffer,
            host.hit_construct_eof,
        )
    });

    let mid_root = mid_builder.take_root();
    if mid_root.flags.intersects(NodeFlags::IMPURE_SHAPE)
        || used_expansions_after_mid.saturating_add(right_expansions) > max_macros
        || (win.left_tree.is_some() && reached_left)
        || (win.right_tree.is_some()
            && (hit_construct_eof
                || exit_style != entry_style
                || mid_root
                    .flags
                    .intersects(NodeFlags::HAS_STYLE_WRITE.union(NodeFlags::RECOVERED_AT_END))
                || !mid_root.chunks.summary.dyck.is_neutral()))
    {
        return rewalk_root_with_chunk_cache(next_rope, win, registry, env_in, cache, math_level);
    }

    for it in &mut mid_items {
        it.rel_src_start = it.rel_src_start.saturating_add(win_start);
    }

    let mut cst_reused = 0u32;
    let joined_left_mid = match &win.left_tree {
        Some(lt) => {
            cst_reused += lt.summary.child_count;
            SyntaxChunk::join(Arc::clone(lt), Arc::clone(&mid_root.chunks))
        }
        None => Arc::clone(&mid_root.chunks),
    };
    let joined_all = match &win.right_tree {
        Some(rt) => {
            cst_reused += rt.summary.child_count;
            SyntaxChunk::join(joined_left_mid, Arc::clone(rt))
        }
        None => joined_left_mid,
    };
    if joined_all.summary.expansions > max_macros
        || joined_all
            .summary
            .peak_splice_buffer
            .is_some_and(|p| p > max_buffer)
    {
        return rewalk_root_with_chunk_cache(next_rope, win, registry, env_in, cache, math_level);
    }
    let next_syntax_root = SyntaxNode::new(
        ElementId::ROOT,
        RoleTag::ROOT,
        LexMode::Math,
        NodeFlags::ISOLATING_CONTAINER.union(mid_root.flags),
        joined_all,
    );

    let prev_right_start = win.left_byte_len.saturating_add(win.replaced_byte_len);
    let byte_delta = (ins_len as i64) - ((del.end - del.start) as i64);
    let mut final_items = Vec::new();
    let mut ir_reused = 0u32;

    for it in prev_items.iter() {
        let it_end = it.rel_src_start.saturating_add(it.src_len);
        if it_end <= win.left_byte_len && (win.left_byte_len > 0) {
            ir_reused += 1;
            final_items.push(it.clone());
        }
    }
    final_items.extend(mid_items);
    if win.right_tree.is_some() {
        for it in prev_items.iter() {
            if it.rel_src_start >= prev_right_start {
                ir_reused += 1;
                let shifted_start = ((it.rel_src_start as i64) + byte_delta).max(0) as u32;
                final_items.push(SemanticItem {
                    rel_src_start: shifted_start,
                    src_len: it.src_len,
                    node: Arc::clone(&it.node),
                });
            }
        }
    }

    // Route root finalization through the single `GrammarHooks::finalize_root_program` entry point
    // (`Claude #4912511893`):
    let mut fin_builder = FullBuilder::new();
    let program = calls.run(async {
        let fin_cursor = CoreCursor::new(next_rope, 0, 0, LexMode::Math, Some(Vec::new()));
        let mut fin_host = Host::new(
            calls.clone(),
            next_rope,
            registry,
            fin_cursor,
            &mut working_env,
            None,
            entry_style,
            &mut fin_builder,
        );
        calls
            .call_with(|out| {
                (registry.hooks.finalize_root_program)(
                    &mut fin_host,
                    next_rope.byte_len(),
                    &final_items,
                    out,
                )
            })
            .await
    });

    // Because `can_splice_root_window` rejected `prev` with any notices, `mid_builder.notices`
    // plus any root-finalizer notices form the complete notice list for the spliced formula!
    let mut merged_notices: Vec<Notice> = mid_builder.notices;
    merged_notices.extend(fin_builder.notices);
    resequence_strict_notices(&mut merged_notices);

    let mid_scopes = mid_root.chunks.summary.scopes_opened;
    let right_scope_delta = (mid_scopes as i64) - (replaced_scopes as i64);
    let symbols = if prev.symbols.is_empty() && mid_builder.symbols.is_empty() {
        Arc::new(mid_builder.symbols)
    } else {
        Arc::new(SymbolTable::splice_window(
            &prev.symbols,
            &prev.env_after_recovered,
            &mid_builder.symbols,
            &mut working_env,
            win.left_byte_len,
            prev_right_start,
            win.right_tree.is_some(),
            byte_delta,
            right_scope_delta,
        ))
    };

    let mut sem_index = (*prev.sem_index).clone();
    sem_index.remove_node(&prev.syntax_root);
    for replaced in &win.replaced_leaves {
        sem_index.remove_chunk_subtree(replaced);
    }
    sem_index.extend_from(mid_builder.sem_index);
    sem_index.record(&next_syntax_root, Arc::clone(&program.root));

    let env_at_err = merged_notices
        .iter()
        .any(|n| matches!(n.source, NoticeSource::Strict { seq: 0, .. }))
        .then(|| {
            mid_builder
                .env_at_first_error
                .or(fin_builder.env_at_first_error)
                .unwrap_or_else(|| env_in.clone())
        });

    ParsedFormula {
        rope: next_rope.clone(),
        syntax_root: next_syntax_root,
        program,
        sem_index: Arc::new(sem_index),
        symbols,
        entry_env_witness128: env_in.state_witness128(),
        entry_math_level: math_level,
        env_at_first_error: env_at_err,
        env_after_recovered: working_env,
        notices: merged_notices.into(),
        stats: StepStats {
            cst_rebuilt: mid_builder.cst_rebuilt,
            cst_reused,
            ir_rebuilt,
            ir_reused,
            frame_hits: 0,
            frame_misses: 0,
            cells_computed: 0,
            cells_reused: 0,
        },
    }
}

fn resequence_strict_notices(notices: &mut [Notice]) {
    let mut seq = 0u32;
    for n in notices.iter_mut() {
        if let NoticeSource::Strict { strict_offset, .. } = n.source {
            n.source = NoticeSource::Strict { seq, strict_offset };
            seq += 1;
        }
    }
}

/// Re-walks the root container using `ParseCache` on every untouched left & right leaf chunk
/// (replaying `ChunkEnvDelta` and `exit_style` on cache hits, while bypassing `ParseCache` on
/// `HAS_CONTAINER_STATE | HAS_ROOT_STATE | HAS_NOTICE` chunks so state and strict errors execute live).
fn rewalk_root_with_chunk_cache(
    next_rope: &TextRope,
    win: &ChunkSplitWindow,
    registry: &ElementRegistry,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
    math_level: MathLevel,
) -> ParsedFormula {
    let left_neutral = win.left_tree.as_ref().is_none_or(|lt| {
        lt.summary.dyck.is_neutral()
            && !lt
                .flags()
                .intersects(NodeFlags::HAS_GROUP_SPLIT.union(NodeFlags::DELIMITED_ARGS))
    });
    let right_neutral = win.right_tree.as_ref().is_none_or(|rt| {
        rt.summary.dyck.is_neutral() && !rt.flags().contains(NodeFlags::HAS_GROUP_SPLIT)
    });
    if !left_neutral || !right_neutral {
        return drive_full(next_rope, registry, env_in, cache, math_level);
    }

    let mut probe_env = env_in.clone();
    let mid_atoms =
        AtomScanner::scan_rope_slice(next_rope, win.next_abs_bytes.clone(), LexMode::Math);
    let mid_alg = evaluate_dirty_algebra(
        next_rope,
        win.next_abs_bytes.start,
        win.next_abs_bytes.end,
        &mid_atoms,
        LexMode::Math,
        &mut probe_env,
        registry,
    );
    if !mid_alg.dyck.is_neutral()
        || mid_alg.barriers_depth0.intersects(BarrierMask::OVER_SPLIT)
        || mid_alg.flags.contains(NodeFlags::DELIMITED_ARGS)
    {
        return drive_full(next_rope, registry, env_in, cache, math_level);
    }

    let mut left_leaves = Vec::new();
    if let Some(lt) = &win.left_tree {
        collect_all_leaf_chunks(lt, &mut left_leaves);
    }
    let mut right_leaves = Vec::new();
    if let Some(rt) = &win.right_tree {
        collect_all_leaf_chunks(rt, &mut right_leaves);
    }

    let calls = Calls::new();
    let mut working_env = env_in.clone();
    working_env.compact_interner_if_needed();
    let entry_style = ScopeStyle::for_math_level(math_level);
    let total_len = next_rope.byte_len();
    let cursor = CoreCursor::new(next_rope, 0, total_len, LexMode::Math, None);
    let mut builder = FullBuilder::new();

    let outcome = calls.run(async {
        let mut host = Host::new(
            calls.clone(),
            next_rope,
            registry,
            cursor,
            &mut working_env,
            Some(cache),
            entry_style,
            &mut builder,
        );
        let root_m = host.open_isolating_node(ElementId::ROOT, RoleTag::ROOT, LexMode::Math);
        let mut cur_abs = 0u32;

        // 1. Evaluate or reuse `left_leaves` (replaying `ChunkEnvDelta` on hits):
        for leaf in &left_leaves {
            let items = host
                .eval_or_reuse_leaf_chunk(leaf, cur_abs, LexMode::Math)
                .await?;
            for it in items {
                if let Some(g) = host.groups.last_mut() {
                    g.entries.push(ListEntry::Atom(AtomEntry::plain(it)));
                }
            }
            cur_abs += leaf.summary.byte_len;
        }

        // 2. Parse & memoize dirty window `[win.next_abs_bytes.start .. win.next_abs_bytes.end]`:
        let mid_len = win
            .next_abs_bytes
            .end
            .saturating_sub(win.next_abs_bytes.start);
        if mid_len > 0 {
            let items = host
                .parse_and_memoize_slice(win.next_abs_bytes.start, mid_len, LexMode::Math)
                .await?;
            for it in items {
                if let Some(g) = host.groups.last_mut() {
                    g.entries.push(ListEntry::Atom(AtomEntry::plain(it)));
                }
            }
        }
        cur_abs = win.next_abs_bytes.end;

        // 3. Evaluate or reuse `right_leaves` against updated `host.env` & `host.active_style()`:
        for leaf in &right_leaves {
            let items = host
                .eval_or_reuse_leaf_chunk(leaf, cur_abs, LexMode::Math)
                .await?;
            for it in items {
                if let Some(g) = host.groups.last_mut() {
                    g.entries.push(ListEntry::Atom(AtomEntry::plain(it)));
                }
            }
            cur_abs += leaf.summary.byte_len;
        }

        if host
            .groups
            .last()
            .is_some_and(|g| g.pending_split.is_some())
        {
            return None;
        }

        let final_items = host
            .groups
            .first_mut()
            .map_or_else(Vec::new, |g| g.finalize_items(registry));
        let program = calls
            .call_with(|out| {
                (registry.hooks.finalize_root_program)(&mut host, total_len, &final_items, out)
            })
            .await;
        // Pass `clears_scoped_flags: false` so `syntax_root.flags` preserves `HAS_STYLE_WRITE`!
        let _ = host
            .builder
            .close_node(root_m, Some(&program.root), &final_items, false);
        Some((program, host.ir_rebuilt, host.ir_reused))
    });

    let Some((program, ir_rebuilt, ir_reused)) = outcome else {
        return drive_full(next_rope, registry, env_in, cache, math_level);
    };

    resequence_strict_notices(&mut builder.notices);

    let syntax_root = builder.take_root();
    ParsedFormula {
        rope: next_rope.clone(),
        syntax_root,
        program,
        sem_index: Arc::new(builder.sem_index),
        symbols: Arc::new(builder.symbols),
        entry_env_witness128: env_in.state_witness128(),
        entry_math_level: math_level,
        env_at_first_error: builder.env_at_first_error,
        env_after_recovered: working_env,
        notices: builder.notices.into(),
        stats: StepStats {
            cst_rebuilt: builder.cst_rebuilt,
            cst_reused: builder.cst_reused,
            ir_rebuilt,
            ir_reused,
            frame_hits: 0,
            frame_misses: 0,
            cells_computed: 0,
            cells_reused: 0,
        },
    }
}
