//! `amsmath`, `mathtools`, LaTeX `array`, and user `\newenvironment` lowering (**INV-6**).

use std::sync::Arc;

use super::commands::{
    SynSpanMap, merge_synthetic_scope_deps, parse_dim_str, read_optional_bracket_str,
    read_raw_token_group, remap_synthetic_node, resolve_paint_spec,
    substitute_macro_params_bounded,
};
use super::{
    ColPlacement, FontChoice, LowerCtx, MathLevel, ONE_EM, ONE_PT, PaintToken, ScopeMode, SemDim,
    SemanticItem, SemanticKind, SemanticNode, StreamItem, TokenStream, em_from_f32, em_ratio,
    is_empty_brace_row, lower_scope_cached,
};
use crate::cst::{CstElement, CstNode, CstToken, NodeKind, TokenKind, lex_tokens, parse_cst};
use crate::semantic::{ColSpec, StrokeKind, TableRow, TableSpec, VertAnchor};

pub(super) fn lower_env_scope_node(
    cst_node: &CstNode,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    let env_name = cst_node.env_name().unwrap_or_default();

    // 1. Always probe `MacroEnv` user-environment namespace (records positive & negative probe!).
    if let Some(user_env) = ctx.probe_env(&env_name) {
        return lower_user_env(cst_node, &env_name, &user_env, mode, ctx);
    }

    // 2. Single-formula wrapper environments (`equation`, `equation*`, `displaymath`, `math`, `subequations`).
    if matches!(
        env_name.as_str(),
        "equation" | "equation*" | "displaymath" | "math" | "subequations"
    ) {
        return lower_wrapper_env(cst_node, &env_name, mode, ctx);
    }

    // 3. Grid / tabular / alignment environments!
    lower_grid_env(cst_node, &env_name, mode, ctx)
}

fn lower_user_env(
    cst_node: &CstNode,
    env_name: &str,
    user_env: &super::UserEnvDef,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    if ctx.expansions >= super::MAX_EXPANSIONS {
        ctx.issue(
            "macro-loop",
            format!("environment expansion limit exceeded at \\begin{{{env_name}}}"),
            0,
            cst_node.text_len,
        );
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Arc::new(SemanticNode::new(
            cst_node.text_len,
            SemanticKind::Malformed {
                label: format!("\\begin{{{env_name}}}"),
            },
        ));
    }
    ctx.expansions += 1;

    // Flatten interior tokens between `\begin{name}` and `\end{name}`.
    let first_row = cst_node
        .children
        .iter()
        .position(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
        .unwrap_or(usize::MAX);
    let last_row = cst_node
        .children
        .iter()
        .rposition(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
        .unwrap_or(0);

    let mut body_src = String::new();
    if first_row <= last_row && last_row < cst_node.children.len() {
        for el in &cst_node.children[first_row..=last_row] {
            match el {
                CstElement::Token(t) => body_src.push_str(t.as_str()),
                CstElement::Node(n) => body_src.push_str(&n.reconstruct_text()),
            }
        }
    }

    let body_toks = lex_tokens(&body_src);
    let mut body_stream = TokenStream::from_expanded_tokens(&body_toks, 0, cst_node.text_len);

    // Consume declared `[default]` and `{arg1}..{argN}` parameters from the start of the body.
    let mut args: [Vec<CstToken>; 9] = Default::default();
    if user_env.num_params > 0 {
        let mut start_param = 0u8;
        if let Some(ref default_arg1) = user_env.opt_default {
            if let Some((opt_str, _)) = read_optional_bracket_str(&mut body_stream) {
                args[0] = lex_tokens(&opt_str);
            } else {
                args[0] = default_arg1.to_vec();
            }
            start_param = 1;
        }
        for p in start_param..user_env.num_params.min(9) {
            if let Some((toks, _)) = read_raw_token_group(&mut body_stream) {
                args[usize::from(p)] = toks;
            } else {
                ctx.issue(
                    "env-arg",
                    format!("missing argument for environment '{env_name}'"),
                    0,
                    cst_node.text_len,
                );
            }
        }
    }

    let rem_toks = super::MAX_EXPANDED_TOKENS
        .saturating_sub(ctx.expanded_tokens)
        .min(super::MAX_SUBST_TOKENS);
    let rem_bytes = super::MAX_EXPANDED_BYTES
        .saturating_sub(ctx.expanded_bytes)
        .min(super::MAX_SUBST_BYTES);
    let Some((open_expanded, open_bytes)) =
        substitute_macro_params_bounded(&user_env.open_toks, &args, rem_toks, rem_bytes)
    else {
        ctx.issue(
            "macro-buffer",
            format!("macro expansion buffer limit exceeded in \\begin{{{env_name}}}"),
            0,
            cst_node.text_len,
        );
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Arc::new(SemanticNode::new(
            cst_node.text_len,
            SemanticKind::Malformed {
                label: format!("\\begin{{{env_name}}}"),
            },
        ));
    };
    let rem_toks2 = rem_toks.saturating_sub(open_expanded.len());
    let rem_bytes2 = rem_bytes.saturating_sub(open_bytes);
    let Some((close_expanded, close_bytes)) =
        substitute_macro_params_bounded(&user_env.close_toks, &args, rem_toks2, rem_bytes2)
    else {
        ctx.issue(
            "macro-buffer",
            format!("macro expansion buffer limit exceeded in \\end{{{env_name}}}"),
            0,
            cst_node.text_len,
        );
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Arc::new(SemanticNode::new(
            cst_node.text_len,
            SemanticKind::Malformed {
                label: format!("\\begin{{{env_name}}}"),
            },
        ));
    };
    ctx.expanded_tokens = ctx
        .expanded_tokens
        .saturating_add(open_expanded.len() + close_expanded.len());
    ctx.expanded_bytes = ctx.expanded_bytes.saturating_add(open_bytes + close_bytes);

    let mut all_toks =
        Vec::with_capacity(open_expanded.len() + body_toks.len() + close_expanded.len());
    all_toks.extend(open_expanded);
    while let Some(rem) = body_stream.next() {
        match rem {
            StreamItem::Expanded { tok, .. }
            | StreamItem::Cst {
                elem: CstElement::Token(tok),
                ..
            } => all_toks.push(tok),
            StreamItem::Cst {
                elem: CstElement::Node(n),
                ..
            } => all_toks.extend(lex_tokens(&n.reconstruct_text())),
        }
        if all_toks.len() > super::MAX_EXPANDED_TOKENS {
            ctx.issue(
                "macro-buffer",
                format!("macro expansion buffer limit exceeded in \\begin{{{env_name}}}"),
                0,
                cst_node.text_len,
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            return Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::Malformed {
                    label: format!("\\begin{{{env_name}}}"),
                },
            ));
        }
    }
    all_toks.extend(close_expanded);

    // Join safely without fusing a trailing `\controlword` into a leading ASCII letter,
    // then parse as CST so nested `\begin{matrix}...\end{matrix}` or `{...}` scopes in
    // `open_toks` / `close_toks` form structured CST scopes.
    let combined_src = join_tokens_safely(&all_toks);
    if combined_src.len() > super::MAX_EXPANDED_BYTES {
        ctx.issue(
            "macro-buffer",
            format!("macro expansion buffer limit exceeded in \\begin{{{env_name}}}"),
            0,
            cst_node.text_len,
        );
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Arc::new(SemanticNode::new(
            cst_node.text_len,
            SemanticKind::Malformed {
                label: format!("\\begin{{{env_name}}}"),
            },
        ));
    }
    let (expanded_cst, _) = parse_cst(&combined_src);
    let sub_out = lower_scope_cached(
        &expanded_cst,
        0,
        mode,
        ctx.env,
        ctx.cache,
        ctx.counts,
        ctx.depth + 1,
        true,
    );
    let span_map = SynSpanMap {
        outer_len: cst_node.text_len,
        inner_1to1: None,
    };
    merge_synthetic_scope_deps(ctx, &sub_out, 0, span_map);
    let remapped = remap_synthetic_node(&sub_out.node, 0, 0, cst_node.text_len, span_map);
    let items: Arc<[SemanticItem]> = match &remapped.kind {
        SemanticKind::Row { items, .. } => Arc::clone(items),
        _ => Arc::from([SemanticItem {
            rel_src_start: 0,
            src_len: cst_node.text_len,
            node: remapped,
        }]),
    };
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Arc::new(SemanticNode::new(
        cst_node.text_len,
        SemanticKind::Row {
            items,
            is_brace_scope: true,
            edit_zone: false,
        },
    ))
}

pub(super) fn join_tokens_safely(toks: &[CstToken]) -> String {
    let mut out = String::new();
    let mut prev_was_ctrl_word = false;
    for t in toks {
        let s = t.as_str();
        if prev_was_ctrl_word && s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) {
            out.push(' ');
        }
        out.push_str(s);
        prev_was_ctrl_word = t.kind() == TokenKind::ControlWord;
    }
    out
}

fn lower_wrapper_env(
    cst_node: &CstNode,
    env_name: &str,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    let mut seq = Vec::new();
    let target_style = if env_name == "math" {
        MathLevel::Inline
    } else {
        MathLevel::Disp
    };
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    seq.push(SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::StyleChange {
                style: Some(target_style),
                cramped: Some(false),
                scale_factor: None,
                ink: None,
                non_script: false,
            },
        )),
    });

    let mut rel_off = 0u32;
    for el in cst_node.children.iter() {
        let len = el.text_len();
        if let Some(row_node) = el.as_node().filter(|n| n.kind == NodeKind::EnvRow) {
            let mut cell_off = rel_off;
            for c_el in row_node.children.iter() {
                let c_len = c_el.text_len();
                if let Some(cell_cst) = c_el.as_node().filter(|n| n.kind == NodeKind::EnvCell) {
                    let cell_out = lower_scope_cached(
                        cell_cst,
                        ctx.scope_abs_base.saturating_add(cell_off),
                        mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.depth + 1,
                        false,
                    );
                    ctx.merge_child_scope(&cell_out);
                    seq.push(SemanticItem {
                        rel_src_start: cell_off,
                        src_len: c_len,
                        node: cell_out.node,
                    });
                }
                cell_off = cell_off.saturating_add(c_len);
            }
        }
        rel_off = rel_off.saturating_add(len);
    }

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Arc::new(SemanticNode::new(
        cst_node.text_len,
        SemanticKind::Row {
            items: seq.into(),
            is_brace_scope: true,
            edit_zone: true,
        },
    ))
}

fn lower_grid_env(
    cst_node: &CstNode,
    env_name: &str,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    let first_row_idx = cst_node
        .children
        .iter()
        .position(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
        .unwrap_or(cst_node.children.len());

    // Extract optional `[...]` and `{...}` header args from `cst_node.children[..first_row_idx]`.
    let (opt_bracket, hdr_brace) = extract_header_args(&cst_node.children[..first_row_idx]);

    // Configure environment defaults matching TeX / `amsmath` / `mathtools`.
    let mut open_delim = None;
    let mut close_delim = None;
    let mut cell_style = Some(MathLevel::Inline);
    let mut anchor = VertAnchor::Axis;
    let mut row_baseline_em = em_from_f32(1.2);
    let mut row_line_gap_em = em_from_f32(0.1);
    let mut strut_ascent_em = em_from_f32(0.84);
    let mut strut_descent_em = em_from_f32(0.36);
    let mut edge_pad_em = 0;
    let mut default_col_align = ColPlacement::Mid;
    let mut default_col_gap = SemDim::font_em(ONE_EM); // `\quad` (1em) in matrix
    let mut cols: Vec<ColSpec> = Vec::new();
    let mut v_rules: Vec<StrokeKind> = Vec::new();
    let mut is_pair_alignment = false;

    match env_name {
        "pmatrix" | "pmatrix*" => {
            open_delim = Some('(');
            close_delim = Some(')');
        }
        "bmatrix" | "bmatrix*" => {
            open_delim = Some('[');
            close_delim = Some(']');
        }
        "Bmatrix" | "Bmatrix*" => {
            open_delim = Some('{');
            close_delim = Some('}');
        }
        "vmatrix" | "vmatrix*" => {
            open_delim = Some('|');
            close_delim = Some('|');
        }
        "Vmatrix" | "Vmatrix*" => {
            open_delim = Some('\u{2016}');
            close_delim = Some('\u{2016}');
        }
        "smallmatrix" | "smallmatrix*" => {
            cell_style = Some(MathLevel::Script);
            row_baseline_em = em_from_f32(0.9);
            row_line_gap_em = em_from_f32(0.08);
            strut_ascent_em = em_from_f32(0.6);
            strut_descent_em = em_from_f32(0.25);
            default_col_gap = SemDim::math_mu(em_ratio(ONE_EM, 6, 18)); // `\thickspace`
        }
        "cases" | "cases*" | "dcases" | "dcases*" | "numcases" | "subnumcases" => {
            open_delim = Some('{');
            close_delim = None;
            cell_style = Some(if env_name.starts_with("dcases") {
                MathLevel::Disp
            } else {
                MathLevel::Inline
            });
            row_baseline_em = em_from_f32(1.44);
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::font_em(ONE_EM),
            });
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::ZERO,
            });
        }
        "rcases" | "rcases*" | "drcases" | "drcases*" => {
            open_delim = None;
            close_delim = Some('}');
            cell_style = Some(if env_name.starts_with("dr") {
                MathLevel::Disp
            } else {
                MathLevel::Inline
            });
            row_baseline_em = em_from_f32(1.44);
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::font_em(ONE_EM),
            });
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::ZERO,
            });
        }
        "array" | "darray" => {
            cell_style = Some(if env_name == "darray" {
                MathLevel::Disp
            } else {
                MathLevel::Inline
            });
            edge_pad_em = 5 * ONE_PT; // `\arraycolsep` (5pt)
            default_col_gap = SemDim::fixed_em(10 * ONE_PT); // `2\arraycolsep`
            if let Some(ref pos) = opt_bracket {
                anchor = parse_vert_anchor(pos);
            }
            if let Some(ref pre) = hdr_brace {
                let (parsed_cols, parsed_v, preamble_exceeded) = parse_array_preamble(pre);
                if preamble_exceeded {
                    ctx.issue(
                        "preamble-limit",
                        "array preamble exceeded maximum column count",
                        0,
                        cst_node.text_len,
                    );
                }
                cols = parsed_cols;
                v_rules = parsed_v;
            }
        }
        "subarray" => {
            cell_style = Some(MathLevel::Script);
            row_baseline_em = em_from_f32(0.85);
            row_line_gap_em = em_from_f32(0.08);
            strut_ascent_em = em_from_f32(0.58);
            strut_descent_em = em_from_f32(0.22);
            default_col_gap = SemDim::ZERO;
            if let Some(ref pre) = hdr_brace {
                default_col_align = match pre.trim() {
                    "l" => ColPlacement::Start,
                    "r" => ColPlacement::End,
                    _ => ColPlacement::Mid,
                };
            }
        }
        "align" | "align*" | "aligned" | "flalign" | "flalign*" | "split" => {
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            if env_name == "aligned"
                && let Some(ref pos) = opt_bracket
            {
                anchor = parse_vert_anchor(pos);
            }
        }
        "alignat" | "alignat*" | "alignedat" | "xalignat" | "xalignat*" | "xxalignat" => {
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
            if env_name == "alignedat"
                && let Some(ref pos) = opt_bracket
            {
                anchor = parse_vert_anchor(pos);
            }
        }
        "gather" | "gather*" | "gathered" | "multline" | "multline*" | "multlined" => {
            cell_style = Some(MathLevel::Disp);
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = ColPlacement::Mid;
            if matches!(env_name, "gathered" | "multlined")
                && let Some(ref pos) = opt_bracket
            {
                anchor = parse_vert_anchor(pos);
            }
        }
        "eqnarray" | "eqnarray*" => {
            cell_style = Some(MathLevel::Disp);
            row_baseline_em = em_from_f32(1.5);
            cols = vec![
                ColSpec {
                    align: ColPlacement::End,
                    gap_after: SemDim::math_mu(em_ratio(ONE_EM, 5, 18)),
                },
                ColSpec {
                    align: ColPlacement::Mid,
                    gap_after: SemDim::math_mu(em_ratio(ONE_EM, 5, 18)),
                },
                ColSpec {
                    align: ColPlacement::Start,
                    gap_after: SemDim::ZERO,
                },
            ];
        }
        _ => {}
    }

    // `*`-matrix optional `[l/c/r]` column alignment override
    if env_name.ends_with("matrix*")
        && let Some(ref al) = opt_bracket
    {
        default_col_align = match al.trim() {
            "l" => ColPlacement::Start,
            "r" => ColPlacement::End,
            _ => ColPlacement::Mid,
        };
    }

    // Lower each `EnvRow` and `EnvCell` via `lower_scope_cached` so untouched cells hit `SemanticCache`!
    let mut rows_out: Vec<TableRow> = Vec::new();
    let mut h_rules: Vec<StrokeKind> = vec![StrokeKind::None];
    let mut max_cols = 0usize;

    let mut elem_off = 0u32;
    let mut idx = 0usize;
    while idx < cst_node.children.len() {
        let el = &cst_node.children[idx];
        let el_len = el.text_len();

        if let Some(row_cst) = el.as_node().filter(|n| n.kind == NodeKind::EnvRow) {
            // Check following separator for optional `\\[extra_space]`.
            let mut extra_space = SemDim::ZERO;
            let mut next_idx = idx + 1;
            let mut sep_bytes = 0u32;
            while next_idx < cst_node.children.len()
                && !cst_node.children[next_idx]
                    .as_node()
                    .is_some_and(|n| n.kind == NodeKind::EnvRow)
            {
                sep_bytes = sep_bytes.saturating_add(cst_node.children[next_idx].text_len());
                next_idx += 1;
            }
            let has_another_row = next_idx < cst_node.children.len()
                && cst_node.children[next_idx]
                    .as_node()
                    .is_some_and(|n| n.kind == NodeKind::EnvRow);
            if has_another_row {
                extra_space = extract_row_break_extra(&cst_node.children[idx + 1..next_idx]);
            }

            let second_col_is_text = matches!(
                env_name,
                "cases*" | "dcases*" | "rcases*" | "drcases*" | "numcases" | "subnumcases"
            );
            let (mut cell_items, lead_rule, row_bg, trail_rule) =
                lower_table_row_cells(row_cst, elem_off, mode, second_col_is_text, ctx);

            if lead_rule != StrokeKind::None
                && let Some(slot) = h_rules.last_mut()
            {
                *slot = lead_rule;
            }

            // Skip completely empty trailing row after trailing `\\` (standard LaTeX table rule),
            // while recording any `\hline` inside that trailing row onto the bottom `h_rules` slot!
            let is_trailing_empty = !has_another_row
                && rows_out.last().is_some()
                && cell_items.len() == 1
                && is_empty_cell(&cell_items[0].node);

            if !is_trailing_empty {
                // Ensure empty cells have a `Placeholder` so carets can land inside every matrix cell!
                for c_it in &mut cell_items {
                    if is_empty_brace_row(&c_it.node) {
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                        let ph = Arc::new(SemanticNode::new(0, SemanticKind::Placeholder));
                        c_it.node = Arc::new(SemanticNode::new(
                            c_it.src_len,
                            SemanticKind::Row {
                                items: Arc::from([SemanticItem {
                                    rel_src_start: 0,
                                    src_len: 0,
                                    node: ph,
                                }]),
                                is_brace_scope: false,
                                edit_zone: true,
                            },
                        ));
                    }
                }
                max_cols = max_cols.max(cell_items.len());
                rows_out.push(TableRow {
                    cells: cell_items.into(),
                    extra_space,
                    row_surface: row_bg,
                });
                h_rules.push(trail_rule);
            }

            let _ = sep_bytes;
        }

        elem_off = elem_off.saturating_add(el_len);
        idx += 1;
    }

    // Populate column specs up to `max_cols`.
    if is_pair_alignment {
        cols.clear();
        for c in 0..max_cols {
            let align = if c % 2 == 0 {
                ColPlacement::End
            } else {
                ColPlacement::Start
            };
            let gap = if c % 2 == 1 && c + 1 < max_cols {
                if env_name.contains("alignat") {
                    SemDim::ZERO
                } else {
                    SemDim::font_em(2 * ONE_EM) // `\qquad` between alignment pairs
                }
            } else {
                SemDim::ZERO
            };
            cols.push(ColSpec {
                align,
                gap_after: gap,
            });
        }
    } else {
        while cols.len() < max_cols {
            let is_last = cols.len() + 1 == max_cols;
            cols.push(ColSpec {
                align: default_col_align,
                gap_after: if is_last {
                    SemDim::ZERO
                } else {
                    default_col_gap
                },
            });
        }
        if let Some(last) = cols.last_mut() {
            last.gap_after = SemDim::ZERO;
        }
    }
    while v_rules.len() <= cols.len() {
        v_rules.push(StrokeKind::None);
    }

    let spec = TableSpec {
        env_name: env_name.to_owned(),
        rows: rows_out.into(),
        cols: cols.into(),
        cell_style,
        anchor,
        open_delim,
        close_delim,
        row_baseline_em,
        row_line_gap_em,
        strut_ascent_em,
        strut_descent_em,
        edge_pad_em,
        h_rules: h_rules.into(),
        v_rules: v_rules.into(),
        is_pair_alignment,
    };

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Arc::new(SemanticNode::new(
        cst_node.text_len,
        SemanticKind::Table(Box::new(spec)),
    ))
}

fn lower_table_row_cells(
    row_cst: &CstNode,
    row_rel_offset: u32,
    mode: ScopeMode,
    second_col_is_text: bool,
    ctx: &mut LowerCtx<'_, '_>,
) -> (Vec<SemanticItem>, StrokeKind, PaintToken, StrokeKind) {
    let mut cells = Vec::new();
    let mut lead_rule = StrokeKind::None;
    let mut trail_rule = StrokeKind::None;
    let mut row_bg = PaintToken::Inherit;
    let mut cur_off = row_rel_offset;

    for child in row_cst.children.iter() {
        let c_len = child.text_len();
        if let Some(cell_cst) = child.as_node().filter(|n| n.kind == NodeKind::EnvCell) {
            let col_idx = cells.len();
            let cell_mode = if second_col_is_text && col_idx == 1 {
                ScopeMode {
                    in_text: true,
                    font: FontChoice::Roman,
                    bold_mode: false,
                }
            } else {
                mode
            };

            // Check for leading `\hline` / `\hdashline` / `\rowcolor{...}` at the start of cell 0!
            let (strip_elems, rule_found, bg_found) = if col_idx == 0 {
                scan_row_directives(&cell_cst.children, ctx, cur_off)
            } else {
                (0, StrokeKind::None, PaintToken::Inherit)
            };
            if rule_found != StrokeKind::None {
                lead_rule = rule_found;
            }
            if bg_found.is_explicit() {
                row_bg = bg_found;
            }

            let is_ws_tok = |el: &CstElement| {
                el.as_token()
                    .is_some_and(|t| matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
            };

            let mut start_el = strip_elems;
            let mut end_el = cell_cst.children.len();
            if cell_mode.in_text {
                while start_el < end_el && is_ws_tok(&cell_cst.children[start_el]) {
                    start_el += 1;
                }
                while end_el > start_el && is_ws_tok(&cell_cst.children[end_el - 1]) {
                    end_el -= 1;
                }
            }

            if start_el > 0 || end_el < cell_cst.children.len() {
                let skip_bytes: u32 = cell_cst.children[..start_el]
                    .iter()
                    .map(CstElement::text_len)
                    .sum();
                let rem = &cell_cst.children[start_el..end_el];
                let rem_bytes: u32 = rem.iter().map(CstElement::text_len).sum();
                if rem.iter().all(is_ws_tok) {
                    let _ = trail_rule;
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    cells.push(SemanticItem {
                        rel_src_start: cur_off.saturating_add(skip_bytes),
                        src_len: rem_bytes,
                        node: Arc::new(SemanticNode::new(
                            rem_bytes,
                            SemanticKind::Row {
                                items: Arc::from(&[][..]),
                                is_brace_scope: false,
                                edit_zone: true,
                            },
                        )),
                    });
                } else {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    let rem_cell = Arc::new(CstNode::new(NodeKind::EnvCell, rem.into()));
                    let cell_abs = ctx
                        .scope_abs_base
                        .saturating_add(cur_off)
                        .saturating_add(skip_bytes);
                    let cell_out = lower_scope_cached(
                        &rem_cell,
                        cell_abs,
                        cell_mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.depth + 1,
                        false,
                    );
                    ctx.merge_child_scope(&cell_out);
                    cells.push(SemanticItem {
                        rel_src_start: cur_off.saturating_add(skip_bytes),
                        src_len: rem_bytes,
                        node: cell_out.node,
                    });
                }
            } else {
                let cell_out = lower_scope_cached(
                    cell_cst,
                    ctx.scope_abs_base.saturating_add(cur_off),
                    cell_mode,
                    ctx.env,
                    ctx.cache,
                    ctx.counts,
                    ctx.depth + 1,
                    false,
                );
                ctx.merge_child_scope(&cell_out);
                cells.push(SemanticItem {
                    rel_src_start: cur_off,
                    src_len: c_len,
                    node: cell_out.node,
                });
            }
        }
        cur_off = cur_off.saturating_add(c_len);
    }

    trail_rule = StrokeKind::None;
    (cells, lead_rule, row_bg, trail_rule)
}

fn is_empty_cell(node: &SemanticNode) -> bool {
    match &node.kind {
        SemanticKind::Row { items, .. } => {
            items.is_empty()
                || (items.len() == 1 && matches!(items[0].node.kind, SemanticKind::Placeholder))
        }
        SemanticKind::Placeholder => true,
        _ => false,
    }
}

fn scan_row_directives(
    elems: &[CstElement],
    ctx: &mut LowerCtx<'_, '_>,
    rel_off: u32,
) -> (usize, StrokeKind, PaintToken) {
    let mut i = 0usize;
    let mut rule = StrokeKind::None;
    let mut bg = PaintToken::Inherit;

    while i < elems.len() {
        if let Some(tok) = elems[i].as_token() {
            if matches!(tok.kind(), TokenKind::Whitespace | TokenKind::Comment) {
                i += 1;
                continue;
            }
            if tok.kind() == TokenKind::ControlWord {
                match tok.as_str() {
                    "\\hline" => {
                        rule = StrokeKind::Solid;
                        i += 1;
                        continue;
                    }
                    "\\hdashline" => {
                        rule = StrokeKind::Dashed;
                        i += 1;
                        continue;
                    }
                    "\\rowcolor" => {
                        i += 1;
                        while i < elems.len()
                            && elems[i].as_token().is_some_and(|t| {
                                matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment)
                            })
                        {
                            i += 1;
                        }
                        // Optional `[model]`
                        let mut model = String::new();
                        if i < elems.len()
                            && elems[i]
                                .as_token()
                                .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
                        {
                            i += 1;
                            while i < elems.len() {
                                if elems[i]
                                    .as_token()
                                    .is_some_and(|t| t.kind() == TokenKind::CloseBracket)
                                {
                                    i += 1;
                                    break;
                                }
                                if let Some(t) = elems[i].as_token() {
                                    model.push_str(t.as_str());
                                }
                                i += 1;
                            }
                        }
                        while i < elems.len()
                            && elems[i].as_token().is_some_and(|t| {
                                matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment)
                            })
                        {
                            i += 1;
                        }
                        if i < elems.len()
                            && let Some(b_node) = elems[i]
                                .as_node()
                                .filter(|n| n.kind == NodeKind::BraceScope)
                        {
                            let raw = b_node.reconstruct_text();
                            let inner = raw
                                .strip_prefix('{')
                                .and_then(|s| s.strip_suffix('}'))
                                .unwrap_or(&raw);
                            bg = resolve_paint_spec(&model, inner, ctx, rel_off, 0);
                            i += 1;
                            continue;
                        }
                    }
                    _ => break,
                }
            }
        }
        break;
    }

    (i, rule, bg)
}

fn extract_header_args(hdr_elems: &[CstElement]) -> (Option<String>, Option<String>) {
    // Skip `\begin { name }` first!
    let mut pos = 0usize;
    let mut saw_close_brace = false;
    while pos < hdr_elems.len() {
        if hdr_elems[pos]
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::CloseBrace)
        {
            pos += 1;
            saw_close_brace = true;
            break;
        }
        pos += 1;
    }
    if !saw_close_brace {
        return (None, None);
    }

    let mut opt_bracket = None;
    let mut hdr_brace = None;

    while pos < hdr_elems.len() {
        if let Some(tok) = hdr_elems[pos].as_token() {
            if matches!(tok.kind(), TokenKind::Whitespace | TokenKind::Comment) {
                pos += 1;
                continue;
            }
            if tok.kind() == TokenKind::OpenBracket && opt_bracket.is_none() {
                pos += 1;
                let mut s = String::new();
                let mut depth = 1usize;
                while pos < hdr_elems.len() {
                    if let Some(t) = hdr_elems[pos].as_token() {
                        match t.kind() {
                            TokenKind::OpenBracket => depth += 1,
                            TokenKind::CloseBracket => {
                                depth -= 1;
                                if depth == 0 {
                                    pos += 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                        s.push_str(t.as_str());
                    } else if let Some(n) = hdr_elems[pos].as_node() {
                        s.push_str(&n.reconstruct_text());
                    }
                    pos += 1;
                }
                opt_bracket = Some(s);
                continue;
            }
        }
        if let Some(n) = hdr_elems[pos]
            .as_node()
            .filter(|n| n.kind == NodeKind::BraceScope)
        {
            let full = n.reconstruct_text();
            let inner = full
                .strip_prefix('{')
                .and_then(|s| s.strip_suffix('}'))
                .unwrap_or(&full)
                .to_owned();
            hdr_brace = Some(inner);
            break;
        }
        pos += 1;
    }

    (opt_bracket, hdr_brace)
}

fn extract_row_break_extra(sep_elems: &[CstElement]) -> SemDim {
    let mut pos = 0usize;
    while pos < sep_elems.len() {
        if sep_elems[pos]
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
        {
            pos += 1;
            let mut s = String::new();
            while pos < sep_elems.len() {
                if sep_elems[pos]
                    .as_token()
                    .is_some_and(|t| t.kind() == TokenKind::CloseBracket)
                {
                    break;
                }
                if let Some(t) = sep_elems[pos].as_token() {
                    s.push_str(t.as_str());
                }
                pos += 1;
            }
            return parse_dim_str(&s).unwrap_or(SemDim::ZERO);
        }
        pos += 1;
    }
    SemDim::ZERO
}

fn parse_vert_anchor(s: &str) -> VertAnchor {
    match s.trim() {
        "t" => VertAnchor::Top,
        "b" => VertAnchor::Bot,
        _ => VertAnchor::Axis,
    }
}

const MAX_ARRAY_PREAMBLE_COLS: usize = 256;
const MAX_ARRAY_PREAMBLE_DEPTH: usize = 16;

fn parse_array_preamble(preamble: &str) -> (Vec<ColSpec>, Vec<StrokeKind>, bool) {
    let mut exceeded = false;
    let (cols, v_rules) =
        parse_array_preamble_bounded(preamble, MAX_ARRAY_PREAMBLE_COLS, &mut exceeded, 0);
    (cols, v_rules, exceeded)
}

fn parse_array_preamble_bounded(
    preamble: &str,
    max_cols: usize,
    exceeded: &mut bool,
    depth: usize,
) -> (Vec<ColSpec>, Vec<StrokeKind>) {
    let mut cols: Vec<ColSpec> = Vec::new();
    let mut v_rules: Vec<StrokeKind> = vec![StrokeKind::None];
    if depth > MAX_ARRAY_PREAMBLE_DEPTH {
        *exceeded = true;
        return (cols, v_rules);
    }
    let chars: Vec<char> = preamble.chars().collect();
    let mut i = 0usize;

    while i < chars.len() {
        match chars[i] {
            'l' | 'c' | 'r' | 'p' | 'm' | 'b' => {
                let align = match chars[i] {
                    'l' | 'p' | 'm' | 'b' => ColPlacement::Start,
                    'r' => ColPlacement::End,
                    _ => ColPlacement::Mid,
                };
                if matches!(chars[i], 'p' | 'm' | 'b') {
                    i += 1;
                    skip_braced_chars(&chars, &mut i);
                } else {
                    i += 1;
                }
                if cols.len() >= max_cols {
                    *exceeded = true;
                    break;
                }
                cols.push(ColSpec {
                    align,
                    gap_after: SemDim::fixed_em(10 * ONE_PT),
                });
                v_rules.push(StrokeKind::None);
            }
            '|' => {
                if let Some(last_v) = v_rules.last_mut() {
                    *last_v = StrokeKind::Solid;
                }
                i += 1;
            }
            ':' => {
                if let Some(last_v) = v_rules.last_mut() {
                    *last_v = StrokeKind::Dashed;
                }
                i += 1;
            }
            '@' => {
                i += 1;
                skip_braced_chars(&chars, &mut i);
                if let Some(last_col) = cols.last_mut() {
                    last_col.gap_after = SemDim::ZERO;
                }
            }
            '*' => {
                // `*{num}{sub_preamble}` repetition bounded by shared `max_cols` budget!
                i += 1;
                let count_str = read_braced_chars(&chars, &mut i);
                let sub_pre = read_braced_chars(&chars, &mut i);
                let raw_rep = count_str.trim().parse::<usize>().unwrap_or(0);
                if raw_rep == 0 {
                    continue;
                }
                let remaining = max_cols.saturating_sub(cols.len());
                if remaining == 0 {
                    *exceeded = true;
                    break;
                }
                let rep = if raw_rep > MAX_ARRAY_PREAMBLE_COLS {
                    *exceeded = true;
                    MAX_ARRAY_PREAMBLE_COLS
                } else {
                    raw_rep
                };
                let (sub_cols, sub_v) =
                    parse_array_preamble_bounded(&sub_pre, remaining, exceeded, depth + 1);
                if sub_cols.is_empty() {
                    if let Some(&first_v) = sub_v.first()
                        && first_v != StrokeKind::None
                        && let Some(last_v) = v_rules.last_mut()
                    {
                        *last_v = first_v;
                    }
                    continue;
                }
                'rep_loop: for _ in 0..rep {
                    if cols.len() >= max_cols {
                        *exceeded = true;
                        break;
                    }
                    if let Some(&first_v) = sub_v.first()
                        && first_v != StrokeKind::None
                        && let Some(last_v) = v_rules.last_mut()
                    {
                        *last_v = first_v;
                    }
                    for (ci, c_spec) in sub_cols.iter().enumerate() {
                        if cols.len() >= max_cols {
                            *exceeded = true;
                            break 'rep_loop;
                        }
                        cols.push(c_spec.clone());
                        v_rules.push(*sub_v.get(ci + 1).unwrap_or(&StrokeKind::None));
                    }
                }
            }
            '>' | '<' => {
                i += 1;
                skip_braced_chars(&chars, &mut i);
            }
            _ => {
                i += 1;
            }
        }
    }

    (cols, v_rules)
}

fn skip_braced_chars(chars: &[char], i: &mut usize) {
    let _ = read_braced_chars(chars, i);
}

fn read_braced_chars(chars: &[char], i: &mut usize) -> String {
    while *i < chars.len() && chars[*i].is_whitespace() {
        *i += 1;
    }
    if *i >= chars.len() || chars[*i] != '{' {
        return String::new();
    }
    *i += 1;
    let mut depth = 1usize;
    let mut out = String::new();
    while *i < chars.len() {
        let c = chars[*i];
        *i += 1;
        match c {
            '{' => {
                depth += 1;
                out.push(c);
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}
