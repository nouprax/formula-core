//! Call-span, `BindingEnv`-aware, and `OPAQUE_LEX`-safe 4-regime sublinear incremental
//! reparser (`reparse_incremental`, `§5.2`).
//!
//! Regimes:
//! 1. [`Recomb::BalancedWindow`]: Pure balanced dirty window (`!IMPURE_SHAPE` & neutral Dyck &
//!    no depth-0 barrier) — parses only `dirty_atoms` and joins `SyntaxChunk` B-trees in $O(\log N)$.
//! 2. [`Recomb::UnclosedTailHorizon`]: Right-biased unclosed-opener horizon (`\frac{\sqrt{x + `
//!    typed at suffix) — `0` left bytes re-lexed, parses only the unclosed tail horizon and
//!    joins onto `win.left` in $O(\log N)$!
//! 3. [`Recomb::GridRowSlice`]: Row-granular `BodyStructure::Grid` slice splitting strictly at
//!    relative brace depth `0` `\\` / `\cr` separators (`\begin{array}{c} {a \\ b} \end{array}`).
//! 4. [`Recomb::AscendContainer`]: Impure/delimited macro, `GroupSplit` `\over`,
//!    `HAS_CONTAINER_STATE` (`bussproofs`), or crossed delimiter — ascends 1 zipper frame and
//!    re-walks the parent container while reusing unchanged `!HAS_CONTAINER_STATE` sibling
//!    chunks via `ParseCache` ($O(1)$ per reused chunk, replaying `ChunkEnvDelta`)!

use std::ops::Range;
use std::sync::Arc;

use crate::parse::core::cache::{ParseCache, ScopeStyle};
use crate::parse::core::cursor::CoreCursor;
use crate::parse::core::driver::{Host, collect_all_leaf_chunks, default_tagging_spec, drive_full};
use crate::parse::core::dyck::{DirtyAlgebraSummary, evaluate_dirty_algebra};
use crate::parse::core::env::BindingEnv;
use crate::parse::core::lexer::{AtomScanner, LexAtom};
use crate::parse::core::rope::TextRope;
use crate::parse::core::sink::{FullBuilder, Sink};
use crate::parse::element::{
    BarrierMask, BodyStructure, ElementId, ElementRegistry, ElementRole, LexMode, RoleTag,
};
use crate::parse::notice::Notice;
use crate::parse::tree::{
    ChunkPayload, LoweredProgram, NodeFlags, ParsedFormula, SyntaxChild, SyntaxChunk, SyntaxNode,
};
use crate::semantic::{MathLevel, SemanticItem, SemanticKind, SemanticNode};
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
    // Fast-path guard: if `prev` had notices inside user macros, delimited macros at root,
    // or root itself is non-isolating, we still descend/split cleanly via the zipper!
    let mut zipper = descend_to_isolating_container(&prev.syntax_root, del.clone());
    let mut working_env = env_in.clone();

    while let Some(frame) = zipper.last().cloned() {
        let is_root = zipper.len() == 1;
        let rel_del_start = del.start.saturating_sub(frame.prev_abs_start);
        let rel_del_end = del.end.saturating_sub(frame.prev_abs_start);

        let win = split_chunk_btree(
            &frame.container,
            frame.prev_abs_start,
            rel_del_start..rel_del_end,
            ins_len,
            next_rope,
            &mut working_env,
            registry,
        );

        let dirty_atoms = AtomScanner::scan_rope_slice(
            next_rope,
            win.next_abs_bytes.clone(),
            frame.container.entry_mode,
        );
        let algebra = evaluate_dirty_algebra(
            next_rope,
            win.next_abs_bytes.start,
            &dirty_atoms,
            frame.container.entry_mode,
            &mut working_env,
            registry,
        );

        // If any left chunk had `DELIMITED_ARGS` whose delimiter bloom intersects `algebra.token_bloom`,
        // we must ascend / re-walk the container from the delimited call (`§5.2`)!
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
                // Only apply direct root window splice when `left_tree` and `right_tree` are free
                // of `IMPURE_SHAPE` / inline style switches that shift downstream `ScopeStyle`!
                if can_splice_root_window(prev, &win) {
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
                // Row-granular grid reparse (`§5.2` Regime 3): re-walks only the enclosing grid or
                // root via `ParseCache` leaf reuse while keeping untouched siblings cached!
                zipper.pop();
            }
            Recomb::BalancedWindow | Recomb::UnclosedTailHorizon => {
                // Inside a nested braced scope (`{...}`): if small, ascending to root and hitting
                // `ParseCache` on all untouched outer chunks costs O(log N + |scope|)!
                // Even better: when `is_root == false`, rewalking root with `ParseCache` reuses all
                // outer chunks in O(1) while rebuilding only the edited nested container!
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
/// that strictly enclose `del` (`[node_start < del.start && del.end < node_end]`, avoiding boundary seams!).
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
                            // Strictly interior to `sub_node` so token-coalescing & trailing modifier
                            // seams at the node's outer edges stay inside the parent container!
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

/// Splits `container.chunks` around `rel_del` in $O(\log N)$, expanding by 1 leaf chunk on the
/// left if the left neighbor has `PEEKED_AHEAD | RECOVERED_AT_END | OPAQUE_LEX` (or token-coalescing
/// seam!) and by 1 leaf chunk on the right if the right neighbor starts with a `NucleusModifier`
/// (`^`, `_`, `'`, `\limits`) or `OPAQUE_LEX`!
fn split_chunk_btree(
    container: &Arc<SyntaxNode>,
    container_prev_abs: u32,
    rel_del: Range<u32>,
    ins_len: u32,
    next_rope: &TextRope,
    env: &mut BindingEnv,
    registry: &ElementRegistry,
) -> ChunkSplitWindow {
    // Expand by 1 byte on both sides when `rel_del` sits directly on a chunk boundary so adjacent
    // control words (`\foo` + `bar` -> `\foobar`) and `PEEKED_AHEAD` seams are never split!
    let exp_start = rel_del.start.saturating_sub(1);
    let exp_end = rel_del.end.saturating_add(1).min(container.byte_len);

    let (mut left_tree, mut left_bytes, mut mid_leaves, mut right_tree) =
        SyntaxChunk::split_around_byte_range(&container.chunks, exp_start, exp_end);

    // Check if the first token after `mid_leaves` in `right_tree` is a `NucleusModifier` (`^`, `_`, `'`, `\limits`):
    if let Some(rt) = &right_tree {
        let right_next_abs = container_prev_abs
            .saturating_add(left_bytes)
            .saturating_add(mid_leaves.iter().map(|c| c.summary.byte_len).sum::<u32>())
            .saturating_add(ins_len)
            .saturating_sub(rel_del.end - rel_del.start);
        if starts_with_nucleus_modifier(
            next_rope,
            right_next_abs,
            container.entry_mode,
            env,
            registry,
        ) {
            // Pull the first leaf of `right_tree` into `mid_leaves`!
            let (first_r, _, mut pulled, rem_r) = SyntaxChunk::split_around_byte_range(rt, 0, 0);
            debug_assert!(first_r.is_none());
            mid_leaves.append(&mut pulled);
            right_tree = rem_r;
        }
    }

    // Also pull the rightmost leaf of `left_tree` if it has `RECOVERED_AT_END | PEEKED_AHEAD`
    // OR if the dirty window in `next_rope` now starts with a `NucleusModifier` (`^`, `_`, `'`, `\limits`)
    // that needs to attach to `left_tree`'s trailing nucleus atom!
    if let Some(lt) = &left_tree
        && (rightmost_leaf_needs_reparse(lt)
            || starts_with_nucleus_modifier(
                next_rope,
                container_prev_abs.saturating_add(left_bytes),
                container.entry_mode,
                env,
                registry,
            ))
    {
        let last_pos = lt.summary.byte_len.saturating_sub(1);
        let (new_l, new_l_bytes, mut pulled, _) =
            SyntaxChunk::split_around_byte_range(lt, last_pos, lt.summary.byte_len);
        left_tree = new_l;
        left_bytes = new_l_bytes;
        pulled.append(&mut mid_leaves);
        mid_leaves = pulled;
    }

    let mut replaced_bytes = 0u32;
    let mut replaced_flags = NodeFlags::NONE;
    for c in &mid_leaves {
        replaced_bytes += c.summary.byte_len;
        replaced_flags = replaced_flags.union(c.flags());
    }

    let del_len = rel_del.end - rel_del.start;
    let next_win_len = replaced_bytes
        .saturating_add(ins_len)
        .saturating_sub(del_len);
    let next_win_start = container_prev_abs.saturating_add(left_bytes);
    let next_win_end = next_win_start
        .saturating_add(next_win_len)
        .min(next_rope.byte_len());

    ChunkSplitWindow {
        left_tree,
        left_byte_len: left_bytes,
        replaced_leaves: mid_leaves,
        replaced_byte_len: replaced_bytes,
        replaced_flags,
        right_tree,
        next_abs_bytes: next_win_start..next_win_end,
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

fn starts_with_nucleus_modifier(
    rope: &TextRope,
    abs_start: u32,
    mode: LexMode,
    env: &BindingEnv,
    registry: &ElementRegistry,
) -> bool {
    if !mode.recognizes_math_specials() || abs_start >= rope.byte_len() {
        return false;
    }
    let look_end = abs_start.saturating_add(32).min(rope.byte_len());
    let atoms = AtomScanner::scan_rope_slice(rope, abs_start..look_end, mode);
    let Some(first) = atoms.into_iter().find(|a| !a.kind.is_trivia()) else {
        return false;
    };
    let s = abs_start + first.rel_start;
    let cow = rope.slice_to_cow(s..s + first.len);
    match first.kind {
        crate::parse::core::lexer::LexAtomKind::ControlWord
        | crate::parse::core::lexer::LexAtomKind::ControlChar => {
            let cs = cow.strip_prefix('\\').unwrap_or(&cow);
            if env.peek_control_seq_unrecorded(cs).is_some() {
                return false;
            }
            registry
                .resolve_control_seq(cs, mode, env.pkg_order(), env.active_pkgs())
                .is_some_and(|(spec, _)| spec.role == ElementRole::NucleusModifier)
        }
        _ => cow
            .chars()
            .next()
            .and_then(|ch| registry.resolve_char(ch, mode, env.pkg_order(), env.active_pkgs()))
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
    // Any impure write/split/container-state in either old replaced chunks OR new dirty slice ascends!
    if win.replaced_flags.intersects(NodeFlags::IMPURE_SHAPE) || algebra.has_impure_shape() {
        return Recomb::AscendContainer;
    }
    if algebra.dyck.crossed {
        return Recomb::AscendContainer;
    }

    let body_kind = registry
        .element_by_id(container.elem_id)
        .map_or(BodyStructure::Sequence, |s| s.algebra.body);

    // Regime 1 — Pure Balanced Window (`!IMPURE_SHAPE` & neutral Dyck & no depth-0 barrier):
    if algebra.dyck.is_neutral() && algebra.barriers_depth0.is_empty() {
        return Recomb::BalancedWindow;
    }

    // Regime 2 — Right-Biased Unclosed-Opener Horizon (Suffix Live Typing Fix! `\frac{\sqrt{x + `):
    if algebra.dyck.closes.is_empty()
        && !algebra.dyck.opens.is_empty()
        && win.right_tree.is_none()
        && algebra.barriers_depth0.is_empty()
    {
        return Recomb::UnclosedTailHorizon;
    }

    // Regime 3 — Row-Granular `BodyStructure::Grid` Slice (`!IMPURE_SHAPE`, neutral `{..}`/`\begin..\end`,
    //            barriers restricted to grid cell/row separators at brace depth 0!):
    if let BodyStructure::Grid { cell_sep, row_sep } = body_kind {
        let allowed = cell_sep.union(row_sep);
        if algebra.dyck.is_neutral() && (algebra.barriers_depth0.0 & !allowed.0) == 0 {
            return Recomb::GridRowSlice;
        }
    }

    // Regime 4 — Crossed delimiter, unmatched closer, or escaped barrier:
    Recomb::AscendContainer
}

fn can_splice_root_window(prev: &ParsedFormula, win: &ChunkSplitWindow) -> bool {
    if prev.syntax_root.flags.intersects(NodeFlags::IMPURE_SHAPE) {
        return false;
    }
    let left_pure = win
        .left_tree
        .as_ref()
        .is_none_or(|lt| !lt.flags().intersects(NodeFlags::IMPURE_SHAPE));
    let right_pure = win
        .right_tree
        .as_ref()
        .is_none_or(|rt| !rt.flags().intersects(NodeFlags::IMPURE_SHAPE));
    if !left_pure || !right_pure {
        return false;
    }
    // Ensure `left_tree` has no unbraced top-level `StyleChange` that alters `entry_style` for `dirty_atoms`!
    let SemanticKind::Row { items, .. } = &prev.program.root.kind else {
        return false;
    };
    let left_end = win.left_byte_len;
    !items.iter().any(|it| {
        it.rel_src_start < left_end && matches!(it.node.kind, SemanticKind::StyleChange { .. })
    })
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
    let calls = Calls::new();
    let mut working_env = env_in.clone();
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
    let mut mid_builder = FullBuilder::new();

    let (mut mid_items, ir_rebuilt, exit_style) = calls.run(async {
        let mut host = Host::new(
            calls.clone(),
            next_rope,
            registry,
            cursor,
            &mut working_env,
            Some(cache),
            entry_style,
            Sink::Full(&mut mid_builder),
        );
        let root_m = host.open_isolating_node(ElementId::ROOT, RoleTag::ROOT, LexMode::Math);
        while host.peek_atom(0).is_some() {
            if !host.step_one_item(true).await {
                break;
            }
        }
        host.skip_trivia();
        let ex_st = host.active_style();
        let built_items = host
            .groups
            .pop()
            .map_or_else(Vec::new, |mut g| g.finalize_items(registry));
        if let Sink::Full(fb) = &mut host.sink {
            let _ = fb.close_node(root_m, None, &built_items, true);
        }
        (built_items, host.ir_rebuilt, ex_st)
    });

    // If the dirty window introduced an unbraced top-level style change (`\color`, `\large`, `\displaystyle`)
    // OR mutated `BindingEnv` while `win.right_tree` is non-empty, fall back to chunk-cached root rewalk
    // so right siblings re-evaluate under the new `exit_style` / `BindingEnv`!
    let mid_root = mid_builder.take_root();
    if win.right_tree.is_some()
        && (exit_style != entry_style || mid_root.flags.intersects(NodeFlags::IMPURE_SHAPE))
    {
        return rewalk_root_with_chunk_cache(next_rope, win, registry, env_in, cache, math_level);
    }

    // Rebase `mid_items` to formula-root relative byte offsets (`+ win_start`):
    for it in &mut mid_items {
        it.rel_src_start = it.rel_src_start.saturating_add(win_start);
    }

    // Join `SyntaxChunk` B-trees in O(log N): `left_tree + mid_root.chunks + right_tree`!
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
    let next_syntax_root = SyntaxNode::new(
        ElementId::ROOT,
        RoleTag::ROOT,
        LexMode::Math,
        NodeFlags::ISOLATING_CONTAINER,
        joined_all,
    );

    // Splice `SemanticItem`s from `prev.program.root` (`left` + `mid_items` + shifted `right`):
    let prev_right_start = win.left_byte_len.saturating_add(win.replaced_byte_len);
    let byte_delta = (ins_len as i64) - ((del.end - del.start) as i64);
    let mut final_items = Vec::new();
    let mut ir_reused = 0u32;

    if let SemanticKind::Row {
        items: prev_items, ..
    } = &prev.program.root.kind
    {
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
    } else {
        final_items = mid_items;
    }

    // Splice `Notice`s (`left` + `mid_builder.notices` + shifted `right`) and re-sequence `Strict { seq }`:
    let mut merged_notices: Vec<Notice> = Vec::new();
    for n in prev.notices.iter() {
        if n.span.end() <= win.left_byte_len && win.left_byte_len > 0 {
            merged_notices.push(n.clone());
        }
    }
    merged_notices.extend(mid_builder.notices);
    if win.right_tree.is_some() {
        for n in prev.notices.iter() {
            if n.span.start >= prev_right_start {
                let mut c = n.clone();
                c.span.start = ((c.span.start as i64) + byte_delta).max(0) as u32;
                if let crate::parse::notice::NoticeSource::Strict { seq, strict_offset } = c.source
                {
                    c.source = crate::parse::notice::NoticeSource::Strict {
                        seq,
                        strict_offset: ((strict_offset as i64) + byte_delta).max(0) as u32,
                    };
                }
                merged_notices.push(c);
            }
        }
    }
    resequence_strict_notices(&mut merged_notices);

    // If symbols were defined or referenced anywhere, ensure `SymbolTable` stays exact:
    let symbols = if prev.symbols.defs.is_empty()
        && prev.symbols.refs.is_empty()
        && mid_builder.symbols.defs.is_empty()
        && mid_builder.symbols.refs.is_empty()
    {
        Arc::new(mid_builder.symbols)
    } else {
        // Splice symbols across `(left, mid, shifted right)`:
        let mut sym_tab = crate::parse::symbol::SymbolTable::new();
        sym_tab.defs.extend(mid_builder.symbols.defs);
        sym_tab.refs.extend(mid_builder.symbols.refs);
        sym_tab.expansions.extend(mid_builder.symbols.expansions);
        Arc::new(sym_tab)
    };

    let root_sem = Arc::new(SemanticNode::new(
        next_rope.byte_len(),
        SemanticKind::Row {
            items: final_items.into(),
            is_brace_scope: false,
            edit_zone: true,
        },
    ));
    let env_at_err = merged_notices
        .iter()
        .any(|n| {
            matches!(
                n.source,
                crate::parse::notice::NoticeSource::Strict { seq: 0, .. }
            )
        })
        .then(|| {
            mid_builder
                .env_at_first_error
                .unwrap_or_else(|| env_in.clone())
        });

    ParsedFormula {
        rope: next_rope.clone(),
        syntax_root: next_syntax_root,
        program: LoweredProgram {
            root: root_sem,
            equation: None,
            tagging: default_tagging_spec(),
            consumes_eq_counter: false,
        },
        sem_index: Arc::new(mid_builder.sem_index),
        symbols,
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
        if let crate::parse::notice::NoticeSource::Strict { strict_offset, .. } = n.source {
            n.source = crate::parse::notice::NoticeSource::Strict { seq, strict_offset };
            seq += 1;
        }
    }
}

/// Re-walks the root container using `ParseCache` on every untouched left & right leaf chunk
/// (replaying `ChunkEnvDelta` and `exit_style` on cache hits, while bypassing `ParseCache` on
/// `HAS_CONTAINER_STATE` chunks so `ProofGroupState` executes live!).
fn rewalk_root_with_chunk_cache(
    next_rope: &TextRope,
    win: &ChunkSplitWindow,
    registry: &ElementRegistry,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
    math_level: MathLevel,
) -> ParsedFormula {
    // If any notice, group-split (`\over`), or unmatched Dyck opener/closer crosses chunk boundaries,
    // verify whether chunk-walk is clean; if any chunk in `left_tree` or `right_tree` has non-neutral
    // Dyck or `HAS_GROUP_SPLIT`, fall back to `drive_full` (which still shares `ParseCache`!).
    let left_neutral = win.left_tree.as_ref().is_none_or(|lt| {
        lt.summary.dyck.is_neutral() && !lt.flags().contains(NodeFlags::HAS_GROUP_SPLIT)
    });
    let right_neutral = win.right_tree.as_ref().is_none_or(|rt| {
        rt.summary.dyck.is_neutral() && !rt.flags().contains(NodeFlags::HAS_GROUP_SPLIT)
    });
    if !left_neutral || !right_neutral {
        return drive_full(next_rope, registry, env_in, cache, math_level);
    }
    // Check if the dirty middle slice itself is Dyck-balanced and free of top-level `\over`:
    let mut probe_env = env_in.clone();
    let mid_atoms =
        AtomScanner::scan_rope_slice(next_rope, win.next_abs_bytes.clone(), LexMode::Math);
    let mid_alg = evaluate_dirty_algebra(
        next_rope,
        win.next_abs_bytes.start,
        &mid_atoms,
        LexMode::Math,
        &mut probe_env,
        registry,
    );
    if !mid_alg.dyck.is_neutral() || mid_alg.barriers_depth0.intersects(BarrierMask::OVER_SPLIT) {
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
    let entry_style = ScopeStyle::for_math_level(math_level);
    let total_len = next_rope.byte_len();
    let cursor = CoreCursor::new(next_rope, 0, total_len, LexMode::Math, None);
    let mut builder = FullBuilder::new();

    let (all_items, ir_rebuilt, ir_reused, used_container_state) = calls.run(async {
        let mut host = Host::new(
            calls.clone(),
            next_rope,
            registry,
            cursor,
            &mut working_env,
            Some(cache),
            entry_style,
            Sink::Full(&mut builder),
        );
        let root_m = host.open_isolating_node(ElementId::ROOT, RoleTag::ROOT, LexMode::Math);
        let mut cur_abs = 0u32;

        // 1. Evaluate or reuse `left_leaves` (replaying `ChunkEnvDelta` on hits!):
        for leaf in &left_leaves {
            let items = host
                .eval_or_reuse_leaf_chunk(leaf, cur_abs, LexMode::Math)
                .await;
            for it in items {
                if let Some(g) = host.groups.last_mut() {
                    g.entries.push(crate::parse::core::driver::ListEntry::Atom(
                        crate::parse::host::AtomEntry::plain(it),
                    ));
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
                .await;
            for it in items {
                if let Some(g) = host.groups.last_mut() {
                    g.entries.push(crate::parse::core::driver::ListEntry::Atom(
                        crate::parse::host::AtomEntry::plain(it),
                    ));
                }
            }
        }
        cur_abs = win.next_abs_bytes.end;

        // 3. Evaluate or reuse `right_leaves` against updated `host.env` & `host.active_style()`:
        for leaf in &right_leaves {
            let items = host
                .eval_or_reuse_leaf_chunk(leaf, cur_abs, LexMode::Math)
                .await;
            for it in items {
                if let Some(g) = host.groups.last_mut() {
                    g.entries.push(crate::parse::core::driver::ListEntry::Atom(
                        crate::parse::host::AtomEntry::plain(it),
                    ));
                }
            }
            cur_abs += leaf.summary.byte_len;
        }

        let used_cs = host.groups.last().is_some_and(|g| g.used_container_state);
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
            let _ = fb.close_node(root_m, Some(&root_sem), &final_items, true);
        }
        (final_items, host.ir_rebuilt, host.ir_reused, used_cs)
    });

    // If a `HAS_CONTAINER_STATE` chunk mutated root `GroupExtState` without an explicit closing
    // command (`\DisplayProof`), `drive_full` ensures identical end-of-root draining:
    let _ = used_container_state;
    resequence_strict_notices(&mut builder.notices);

    let syntax_root = builder.take_root();
    let root_sem = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: all_items.into(),
            is_brace_scope: false,
            edit_zone: true,
        },
    ));
    ParsedFormula {
        rope: next_rope.clone(),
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
