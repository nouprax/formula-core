//! `amsmath`, `mathtools`, LaTeX `array`, and user `\newenvironment` lowering (**INV-6**).

use std::sync::Arc;

use super::commands::{
    SynSpanMap, merge_synthetic_scope_deps, parse_dim_str, read_optional_bracket_str,
    read_raw_token_group, remap_synthetic_node, resolve_paint_spec,
    substitute_macro_params_bounded,
};
use super::{
    ColPlacement, FontChoice, LowerCtx, MacroDef, MathLevel, ONE_EM, ONE_PT, PaintToken, ScopeMode,
    SemAtomClass, SemDim, SemanticItem, SemanticKind, SemanticNode, StreamItem, TokenStream,
    em_from_f32, em_ratio, is_empty_brace_row, lower_scope_cached,
};
use crate::cst::{CstElement, CstNode, CstToken, NodeKind, TokenKind, lex_tokens, parse_cst};
use crate::ir::EmUnit;
use crate::semantic::{ColSpec, StrokeKind, TableRow, TableSlot, TableSpec, VertAnchor};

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

    // 2. Single-formula wrapper environments (`equation`, `equation*`, `displaymath`, `math`, `subequations`, `spreadlines`).
    if matches!(
        env_name.as_str(),
        "equation" | "equation*" | "displaymath" | "math" | "subequations" | "spreadlines"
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
    if ctx.budget.expansions >= super::MAX_EXPANSIONS {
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
    ctx.budget.expansions += 1;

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
        .saturating_sub(ctx.budget.expanded_tokens)
        .min(super::MAX_SUBST_TOKENS);
    let rem_bytes = super::MAX_EXPANDED_BYTES
        .saturating_sub(ctx.budget.expanded_bytes)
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
        if ctx.budget.expanded_tokens.saturating_add(all_toks.len()) > super::MAX_EXPANDED_TOKENS {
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
    if ctx
        .budget
        .expanded_tokens
        .saturating_add(all_toks.len())
        .saturating_add(close_expanded.len())
        > super::MAX_EXPANDED_TOKENS
    {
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
    all_toks.extend(close_expanded);

    // Join safely without fusing a trailing `\controlword` into a leading ASCII letter,
    // then parse as CST so nested `\begin{matrix}...\end{matrix}` or `{...}` scopes in
    // `open_toks` / `close_toks` form structured CST scopes.
    let combined_src = join_tokens_safely(&all_toks);
    if ctx.budget.expanded_bytes.saturating_add(combined_src.len()) > super::MAX_EXPANDED_BYTES {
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
    ctx.budget.expanded_tokens = ctx.budget.expanded_tokens.saturating_add(all_toks.len());
    ctx.budget.expanded_bytes = ctx.budget.expanded_bytes.saturating_add(combined_src.len());
    let _ = (open_bytes, close_bytes);

    let (expanded_cst, _) = parse_cst(&combined_src);
    let sub_out = lower_scope_cached(
        &expanded_cst,
        0,
        mode,
        ctx.env,
        ctx.cache,
        ctx.counts,
        ctx.budget,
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
    if env_name == "spreadlines" {
        let first_row_idx = cst_node
            .children
            .iter()
            .position(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
            .unwrap_or(cst_node.children.len());
        let (_, _, hdr_brace) = extract_header_args(&cst_node.children[..first_row_idx]);
        if let Some((ref dim_str, dim_off)) = hdr_brace {
            if let Some(d) = parse_dim_str(dim_str.trim()) {
                let encoded = lex_tokens(&d.value.to_string());
                ctx.install_macro(
                    "@spread_jot".into(),
                    MacroDef::simple(0, None, encoded.into()),
                    false,
                );
            } else {
                ctx.issue(
                    "bad-dimen",
                    format!("invalid dimension '{dim_str}' for \\begin{{spreadlines}}"),
                    dim_off,
                    dim_str.len() as u32,
                );
            }
        }
    } else {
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
    }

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
                        ctx.budget,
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

fn parse_empheq_delim(spec: &str) -> Option<char> {
    let s = spec.trim();
    match s {
        r"\empheqlbrace" | r"\empheqbiglbrace" | r"\{" | "{" => Some('{'),
        r"\empheqrbrace" | r"\empheqbigrbrace" | r"\}" | "}" => Some('}'),
        r"\empheqlbrack" | r"\empheqbiglbrack" | "[" => Some('['),
        r"\empheqrbrack" | r"\empheqbigrbrack" | "]" => Some(']'),
        r"\empheqlparen" | r"\empheqbiglparen" | "(" => Some('('),
        r"\empheqrparen" | r"\empheqbigrparen" | ")" => Some(')'),
        r"\empheqlvert" | r"\empheqrvert" | r"\empheqbiglvert" | r"\empheqbigrvert" | "|"
        | r"\vert" => Some('|'),
        r"\empheqlVert" | r"\empheqrVert" | r"\empheqbiglVert" | r"\empheqbigrVert" | r"\|"
        | r"\Vert" => Some('\u{2016}'),
        r"\empheqlangle" | r"\empheqbiglangle" | r"\langle" => Some('\u{27E8}'),
        r"\empheqrangle" | r"\empheqbigrangle" | r"\rangle" => Some('\u{27E9}'),
        r"\empheqlceil" | r"\lceil" => Some('\u{2308}'),
        r"\empheqrceil" | r"\rceil" => Some('\u{2309}'),
        r"\empheqlfloor" | r"\lfloor" => Some('\u{230A}'),
        r"\empheqrfloor" | r"\rfloor" => Some('\u{230B}'),
        "." | "" => None,
        _ => s.chars().last(),
    }
}

fn parse_empheq_opts(opts: &str) -> (Option<char>, Option<char>) {
    let (mut left, mut right) = (None, None);
    for kv in opts.split(',') {
        if let Some((k, v)) = kv.split_once('=') {
            match k.trim() {
                "left" => left = parse_empheq_delim(v),
                "right" => right = parse_empheq_delim(v),
                _ => {}
            }
        }
    }
    (left, right)
}

fn lower_grid_env(
    cst_node: &CstNode,
    raw_env_name: &str,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    let first_row_idx = cst_node
        .children
        .iter()
        .position(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
        .unwrap_or(cst_node.children.len());

    // Extract optional `[...]` and `{...}` header args from `cst_node.children[..first_row_idx]`.
    let (opt_bracket, opt_bracket2, hdr_brace) =
        extract_header_args(&cst_node.children[..first_row_idx]);

    let mut effective_env_buf = String::new();
    let mut empheq_delims: Option<(Option<char>, Option<char>)> = None;
    let env_name: &str = if raw_env_name == "empheq" {
        if let Some(ref opts) = opt_bracket {
            empheq_delims = Some(parse_empheq_opts(opts));
        }
        if let Some((ref inner, _)) = hdr_brace {
            let inner_name = inner.split('=').next().unwrap_or("align").trim();
            effective_env_buf.push_str(inner_name);
            effective_env_buf.as_str()
        } else {
            "align"
        }
    } else {
        raw_env_name
    };

    // Configure environment defaults matching TeX / `amsmath` / `mathtools`.
    let mut open_delim = None;
    let mut close_delim = None;
    let mut cell_style = Some(MathLevel::Inline);
    let mut cell_cramped = false;
    let mut anchor = VertAnchor::Axis;
    let mut row_baseline_em = em_from_f32(1.2);
    let mut row_line_gap_em = em_from_f32(0.1);
    let mut strut_ascent_em = em_from_f32(0.84);
    let mut strut_descent_em = em_from_f32(0.36);
    let mut edge_pad_em = 0;
    let mut min_width = None;
    let mut default_col_align = ColPlacement::Mid;
    let mut default_col_gap = SemDim::font_em(ONE_EM); // `\quad` (1em) in matrix
    let mut cols: Vec<ColSpec> = Vec::new();
    let mut raw_array_slots: Option<Vec<RawPreambleSlot>> = None;
    let mut v_rules: Vec<StrokeKind> = Vec::new();
    let mut is_pair_alignment = false;
    let mut uses_spread_jot = false;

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
        "smallmatrix" | "smallmatrix*" | "psmallmatrix" | "psmallmatrix*" | "bsmallmatrix"
        | "bsmallmatrix*" | "Bsmallmatrix" | "Bsmallmatrix*" | "vsmallmatrix" | "vsmallmatrix*"
        | "Vsmallmatrix" | "Vsmallmatrix*" => {
            cell_style = Some(MathLevel::Script);
            row_baseline_em = em_from_f32(0.9);
            row_line_gap_em = em_from_f32(0.08);
            strut_ascent_em = em_from_f32(0.6);
            strut_descent_em = em_from_f32(0.25);
            default_col_gap = SemDim::math_mu(em_ratio(ONE_EM, 5, 18));
            match env_name.trim_end_matches('*') {
                "psmallmatrix" => {
                    open_delim = Some('(');
                    close_delim = Some(')');
                }
                "bsmallmatrix" => {
                    open_delim = Some('[');
                    close_delim = Some(']');
                }
                "Bsmallmatrix" => {
                    open_delim = Some('{');
                    close_delim = Some('}');
                }
                "vsmallmatrix" => {
                    open_delim = Some('|');
                    close_delim = Some('|');
                }
                "Vsmallmatrix" => {
                    open_delim = Some('\u{2016}');
                    close_delim = Some('\u{2016}');
                }
                _ => {}
            }
        }
        "cases" | "cases*" | "dcases" | "dcases*" | "numcases" | "subnumcases" => {
            open_delim = Some('{');
            close_delim = None;
            cell_style = Some(
                if env_name.starts_with("dcases") || matches!(env_name, "numcases" | "subnumcases")
                {
                    MathLevel::Disp
                } else {
                    MathLevel::Inline
                },
            );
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
            if let Some((ref pre, pre_inner_off)) = hdr_brace {
                let (parsed_slots, parsed_v, preamble_exceeded) =
                    parse_array_preamble(pre, pre_inner_off);
                if preamble_exceeded {
                    ctx.issue(
                        "preamble-limit",
                        "array preamble exceeded maximum column count",
                        0,
                        cst_node.text_len,
                    );
                }
                raw_array_slots = Some(parsed_slots);
                v_rules = parsed_v;
            }
        }
        "subarray" | "crampedsubarray" => {
            cell_style = Some(MathLevel::Script);
            cell_cramped = env_name == "crampedsubarray";
            row_baseline_em = em_from_f32(0.85);
            row_line_gap_em = em_from_f32(0.08);
            strut_ascent_em = em_from_f32(0.58);
            strut_descent_em = em_from_f32(0.22);
            default_col_gap = SemDim::ZERO;
            if let Some((ref pre, _)) = hdr_brace {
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
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            if env_name == "aligned"
                && let Some(ref pos) = opt_bracket
            {
                anchor = parse_vert_anchor(pos);
            }
        }
        "alignat" | "alignat*" | "alignedat" | "xalignat" | "xalignat*" | "xxalignat"
        | "eqalignno" | "leqalignno" => {
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
            if env_name == "alignedat"
                && let Some(ref pos) = opt_bracket
            {
                anchor = parse_vert_anchor(pos);
            }
        }
        "gather" | "gather*" | "gathered" | "lgathered" | "rgathered" | "multline"
        | "multline*" | "multlined" => {
            cell_style = Some(MathLevel::Disp);
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = match env_name {
                "lgathered" => ColPlacement::Start,
                "rgathered" => ColPlacement::End,
                _ => ColPlacement::Mid,
            };
            if env_name == "gathered"
                && let Some(ref pos) = opt_bracket
            {
                anchor = parse_vert_anchor(pos);
            } else if matches!(env_name, "lgathered" | "rgathered") {
                anchor = opt_bracket
                    .as_deref()
                    .map_or(VertAnchor::Top, parse_vert_anchor);
            } else if env_name == "multlined"
                && let Some(ref first_opt) = opt_bracket
            {
                let trimmed = first_opt.trim();
                if matches!(trimmed, "t" | "c" | "b") {
                    anchor = parse_vert_anchor(trimmed);
                    if let Some(ref w_str) = opt_bracket2
                        && !w_str.trim().is_empty()
                    {
                        min_width = parse_dim_str(w_str.trim());
                    }
                } else if !trimmed.is_empty() {
                    min_width = parse_dim_str(trimmed);
                }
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

    if let Some((e_open, e_close)) = empheq_delims {
        open_delim = e_open;
        close_delim = e_close;
    }

    if uses_spread_jot && let Some(mac) = ctx.probe_macro("@spread_jot") {
        let jot_str: String = mac.body.iter().map(CstToken::as_str).collect();
        if let Ok(extra_em) = jot_str.trim().parse::<i32>() {
            row_line_gap_em = (row_line_gap_em.saturating_add(extra_em)).max(0);
            row_baseline_em = (row_baseline_em.saturating_add(extra_em)).max(0);
        }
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

    // Extract per-column preamble metadata (`p`/`m`/`b` text mode, `>{...}`, `<{...}`, `>{\columncolor...}`).
    let mut col_meta: Vec<UserColMeta> = Vec::new();
    let mut col_surfaces: Vec<PaintToken> = Vec::new();
    if let Some(ref raw_slots) = raw_array_slots {
        for s in raw_slots {
            if let RawPreambleSlot::UserCol {
                is_text_col,
                par_spec,
                fixed_box,
                pre_decl,
                post_decl,
                ..
            } = s
            {
                let (clean_pre, col_bg) = extract_columncolor_from_decl(pre_decl, ctx);
                col_surfaces.push(col_bg);
                col_meta.push(UserColMeta {
                    is_text_col: *is_text_col,
                    par_spec: *par_spec,
                    fixed_box: *fixed_box,
                    pre_decl: clean_pre,
                    post_decl: post_decl.clone(),
                });
            }
        }
    }

    // Lower each `EnvRow` and `EnvCell` via `lower_scope_cached` so untouched cells hit `SemanticCache`!
    let mut rows_out: Vec<TableRow> = Vec::new();
    let mut h_rules: Vec<StrokeKind> = vec![StrokeKind::None];
    let mut max_cols = 0usize;
    let is_multline_env = matches!(env_name, "multline" | "multline*" | "multlined");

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
            let (mut cell_items, cell_bgs, lead_rule, row_bg, trail_rule, row_shove) =
                lower_table_row_cells(row_cst, elem_off, mode, second_col_is_text, &col_meta, ctx);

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
                    cell_surfaces: cell_bgs.into(),
                    col0_placement: if is_multline_env { row_shove } else { None },
                });
                h_rules.push(trail_rule);
            }

            let _ = sep_bytes;
        }

        elem_off = elem_off.saturating_add(el_len);
        idx += 1;
    }

    if is_multline_env {
        let num_rows = rows_out.len();
        for (r, row) in rows_out.iter_mut().enumerate() {
            if row.col0_placement.is_none() {
                row.col0_placement = Some(if r == 0 {
                    ColPlacement::Start
                } else if r + 1 == num_rows {
                    ColPlacement::End
                } else {
                    ColPlacement::Mid
                });
            }
        }
    }

    // Populate column specs (and `array_slots` when an `array`/`darray` preamble is present) up to `max_cols`.
    let mut array_slots: Option<Arc<[TableSlot]>> = None;
    if let Some(mut raw_slots) = raw_array_slots {
        let mut user_col_count = raw_slots
            .iter()
            .filter(|s| matches!(s, RawPreambleSlot::UserCol { .. }))
            .count();
        let target_user_cols = max_cols.max(1);
        while user_col_count < target_user_cols {
            raw_slots.push(RawPreambleSlot::UserCol {
                align: default_col_align,
                is_text_col: false,
                par_spec: None,
                fixed_box: None,
                pre_decl: String::new(),
                post_decl: String::new(),
            });
            v_rules.push(StrokeKind::None);
            user_col_count += 1;
        }
        while v_rules.len() <= raw_slots.len() {
            v_rules.push(StrokeKind::None);
        }

        let colsep = 5 * ONE_PT;
        let mut pads: Vec<(EmUnit, EmUnit)> = raw_slots
            .iter()
            .map(|s| match s {
                RawPreambleSlot::UserCol { .. } => (colsep, colsep),
                RawPreambleSlot::ExtraCol { .. } => (0, 0),
            })
            .collect();
        for (k, s) in raw_slots.iter().enumerate() {
            if matches!(s, RawPreambleSlot::ExtraCol { unspaced: true, .. }) {
                if k > 0 && v_rules[k] == StrokeKind::None {
                    pads[k - 1].1 = 0;
                }
                if k + 1 < raw_slots.len() && v_rules[k + 1] == StrokeKind::None {
                    pads[k + 1].0 = 0;
                }
            }
        }

        cols.clear();
        let mut seen_user_cols = 0usize;
        let mut sep_memo: std::collections::BTreeMap<String, super::ScopeOut> =
            std::collections::BTreeMap::new();
        let mut table_slots = Vec::with_capacity(raw_slots.len());

        for (k, raw_slot) in raw_slots.into_iter().enumerate() {
            let (lpad, rpad) = pads[k];
            match raw_slot {
                RawPreambleSlot::UserCol { align, .. } => {
                    let col_idx = seen_user_cols;
                    seen_user_cols += 1;
                    cols.push(ColSpec {
                        align,
                        gap_after: SemDim::ZERO,
                    });
                    table_slots.push(TableSlot::UserCol {
                        col_idx,
                        align,
                        left_pad_em: lpad,
                        right_pad_em: rpad,
                    });
                }
                RawPreambleSlot::ExtraCol {
                    src,
                    rel_start,
                    src_len,
                    span_is_1to1,
                    ..
                } => {
                    let min_user_cols = seen_user_cols.max(1);
                    let item = if src.trim().is_empty() {
                        None
                    } else {
                        let span_map = SynSpanMap {
                            outer_len: src_len,
                            inner_1to1: span_is_1to1.then_some((0, src_len, 0)),
                        };
                        let sub_out = if let Some(cached) = sep_memo.get(&src) {
                            if cached.expanded_weight > 0
                                && ctx.budget.expansions.saturating_add(cached.expanded_weight)
                                    > super::MAX_EXPANSIONS
                            {
                                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                                super::ScopeOut {
                                    node: Arc::new(SemanticNode::new(
                                        src_len,
                                        SemanticKind::Malformed {
                                            label: "expansion budget exceeded".into(),
                                        },
                                    )),
                                    read_set: cached.read_set.clone(),
                                    global_delta: super::MacroDelta::default(),
                                    issues: Arc::from([crate::ParseIssue {
                                        code: "macro-loop",
                                        reason: "macro/environment expansion limit exceeded".into(),
                                        utf8_offset: 0,
                                        src_len,
                                    }]),
                                    max_rel_depth: 0,
                                    expanded_weight: cached.expanded_weight,
                                }
                            } else {
                                ctx.budget.expansions =
                                    ctx.budget.expansions.saturating_add(cached.expanded_weight);
                                ctx.counts.ir_reused = ctx
                                    .counts
                                    .ir_reused
                                    .saturating_add(super::count_semantic_nodes(&cached.node));
                                cached.clone()
                            }
                        } else {
                            let (sep_cst, _) = parse_cst(&src);
                            let built = lower_scope_cached(
                                &sep_cst,
                                0,
                                mode,
                                ctx.env,
                                ctx.cache,
                                ctx.counts,
                                ctx.budget,
                                ctx.depth + 1,
                                true,
                            );
                            let hit_limit = built.issues.iter().any(|iss| {
                                matches!(iss.code, "max-depth" | "macro-loop" | "macro-buffer")
                            });
                            if !built.global_delta.has_entries() && !hit_limit {
                                sep_memo.insert(src.clone(), built.clone());
                            }
                            built
                        };
                        merge_synthetic_scope_deps(ctx, &sub_out, rel_start, span_map);
                        let remapped = remap_synthetic_node(&sub_out.node, 0, 0, src_len, span_map);
                        let sep_node = match &remapped.kind {
                            SemanticKind::Row { items, .. } => {
                                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                                Arc::new(SemanticNode::new(
                                    remapped.src_len,
                                    SemanticKind::Row {
                                        items: Arc::clone(items),
                                        is_brace_scope: true,
                                        edit_zone: false,
                                    },
                                ))
                            }
                            _ => remapped,
                        };
                        Some(SemanticItem {
                            rel_src_start: rel_start,
                            src_len,
                            node: sep_node,
                        })
                    };
                    table_slots.push(TableSlot::ExtraCol {
                        min_user_cols,
                        item,
                        left_pad_em: lpad,
                        right_pad_em: rpad,
                    });
                }
            }
        }
        array_slots = Some(table_slots.into());
    } else if is_pair_alignment {
        cols.clear();
        for c in 0..max_cols {
            let align = if c % 2 == 0 {
                ColPlacement::End
            } else {
                ColPlacement::Start
            };
            let gap = if c % 2 == 1 && c + 1 < max_cols {
                if matches!(env_name, "alignat" | "alignat*" | "alignedat") {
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
        while v_rules.len() <= cols.len() {
            v_rules.push(StrokeKind::None);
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
        while v_rules.len() <= cols.len() {
            v_rules.push(StrokeKind::None);
        }
    }

    let spec = TableSpec {
        env_name: env_name.to_owned(),
        rows: rows_out.into(),
        cols: cols.into(),
        array_slots,
        cell_style,
        cell_cramped,
        anchor,
        open_delim,
        close_delim,
        row_baseline_em,
        row_line_gap_em,
        strut_ascent_em,
        strut_descent_em,
        edge_pad_em,
        min_width,
        col_surfaces: col_surfaces.into(),
        h_rules: h_rules.into(),
        v_rules: v_rules.into(),
        is_pair_alignment,
    };

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let table_node = Arc::new(SemanticNode::new(
        cst_node.text_len,
        SemanticKind::Table(Box::new(spec)),
    ));

    // `cases` package `numcases` / `subnumcases`: prepend mandatory `{lhs}` before the `{` cases grid!
    if matches!(raw_env_name, "numcases" | "subnumcases")
        && let Some((ref lhs_src, lhs_off)) = hdr_brace
        && !lhs_src.trim().is_empty()
    {
        let lhs_len = lhs_src.len() as u32;
        let span_map = SynSpanMap {
            outer_len: lhs_len,
            inner_1to1: Some((0, lhs_len, 0)),
        };
        let (lhs_cst, _) = parse_cst(lhs_src);
        let lhs_out = lower_scope_cached(
            &lhs_cst,
            0,
            mode,
            ctx.env,
            ctx.cache,
            ctx.counts,
            ctx.budget,
            ctx.depth + 1,
            true,
        );
        merge_synthetic_scope_deps(ctx, &lhs_out, lhs_off, span_map);
        let lhs_remapped = remap_synthetic_node(&lhs_out.node, 0, 0, lhs_len, span_map);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
        let disp_switch = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::StyleChange {
                    style: Some(MathLevel::Disp),
                    cramped: Some(false),
                    scale_factor: None,
                    ink: None,
                    non_script: false,
                },
            )),
        };
        let lhs_item = SemanticItem {
            rel_src_start: lhs_off,
            src_len: lhs_len,
            node: lhs_remapped,
        };
        let tbl_item = SemanticItem {
            rel_src_start: 0,
            src_len: cst_node.text_len,
            node: table_node,
        };
        return Arc::new(SemanticNode::new(
            cst_node.text_len,
            SemanticKind::Row {
                items: Arc::from([disp_switch, lhs_item, tbl_item]),
                is_brace_scope: true,
                edit_zone: true,
            },
        ));
    }

    table_node
}

#[derive(Clone, Debug, Default)]
struct UserColMeta {
    is_text_col: bool,
    par_spec: Option<(SemDim, VertAnchor)>,
    fixed_box: Option<(SemDim, ColPlacement)>,
    pre_decl: String,
    post_decl: String,
}

fn extract_columncolor_from_decl(decl: &str, ctx: &mut LowerCtx<'_, '_>) -> (String, PaintToken) {
    let trimmed = decl.trim();
    let Some(rest) = trimmed.strip_prefix(r"\columncolor") else {
        return (decl.to_owned(), PaintToken::Inherit);
    };
    if rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
        return (decl.to_owned(), PaintToken::Inherit);
    }
    let mut pos = 0usize;
    let skip_ws = |s: &str, p: &mut usize| {
        while *p < s.len() && s[*p..].starts_with(char::is_whitespace) {
            *p += s[*p..].chars().next().map_or(1, char::len_utf8);
        }
    };
    skip_ws(rest, &mut pos);
    let mut model = String::new();
    if rest[pos..].starts_with('[')
        && let Some(end_b) = rest[pos + 1..].find(']')
    {
        model.push_str(&rest[pos + 1..pos + 1 + end_b]);
        pos += 1 + end_b + 1;
    }
    skip_ws(rest, &mut pos);
    let (color_str, _, _, _) = read_preamble_arg(rest, &mut pos, 0, 0);
    // Skip up to two optional `[left_overhang][right_overhang]` brackets!
    for _ in 0..2 {
        skip_ws(rest, &mut pos);
        if rest[pos..].starts_with('[')
            && let Some(end_b) = rest[pos + 1..].find(']')
        {
            pos += 1 + end_b + 1;
        } else {
            break;
        }
    }
    let paint = resolve_paint_spec(&model, &color_str, ctx, 0, 0);
    (rest[pos..].to_owned(), paint)
}

fn lower_table_row_cells(
    row_cst: &CstNode,
    row_rel_offset: u32,
    mode: ScopeMode,
    second_col_is_text: bool,
    col_meta: &[UserColMeta],
    ctx: &mut LowerCtx<'_, '_>,
) -> (
    Vec<SemanticItem>,
    Vec<PaintToken>,
    StrokeKind,
    PaintToken,
    StrokeKind,
    Option<ColPlacement>,
) {
    let mut cells = Vec::new();
    let mut cell_bgs = Vec::new();
    let mut lead_rule = StrokeKind::None;
    let mut trail_rule = StrokeKind::None;
    let mut row_bg = PaintToken::Inherit;
    let mut row_shove = None;
    let mut cur_off = row_rel_offset;

    for child in row_cst.children.iter() {
        let c_len = child.text_len();
        if let Some(cell_cst) = child.as_node().filter(|n| n.kind == NodeKind::EnvCell) {
            let col_idx = cells.len();
            let meta = col_meta.get(col_idx);
            let is_text =
                (second_col_is_text && col_idx == 1) || meta.is_some_and(|m| m.is_text_col);
            let cell_mode = if is_text {
                ScopeMode {
                    in_text: true,
                    font: FontChoice::Roman,
                    bold_mode: false,
                }
            } else {
                mode
            };

            // Check leading `\hline` / `\hdashline` / `\cline` / `\rowcolor` / `\shove*` (col 0) and `\cellcolor` (any col)!
            let (strip_elems, rule_found, bg_found, cell_bg_found, shove_found) =
                scan_cell_directives(&cell_cst.children, col_idx == 0, ctx, cur_off);
            if rule_found != StrokeKind::None {
                lead_rule = rule_found;
            }
            if bg_found.is_explicit() {
                row_bg = bg_found;
            }
            if shove_found.is_some() {
                row_shove = shove_found;
            }
            cell_bgs.push(cell_bg_found);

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

            // `mathtools` `\MoveEqLeft[n]` (`\hspace{#1em}&\hspace{-#1em}`, default `n = 2`):
            // split the cell across the implicit `&` boundary while preserving exact source offsets!
            if let Some(rel_mel) = cell_cst.children[start_el..end_el].iter().position(|el| {
                el.as_token().is_some_and(|t| {
                    t.kind() == TokenKind::ControlWord
                        && t.as_str().trim_start_matches('\\').trim() == "MoveEqLeft"
                })
            }) {
                let mel_abs_idx = start_el + rel_mel;
                let skip_before: u32 = cell_cst.children[..start_el]
                    .iter()
                    .map(CstElement::text_len)
                    .sum();
                let before_elems = &cell_cst.children[start_el..mel_abs_idx];
                let before_bytes: u32 = before_elems.iter().map(CstElement::text_len).sum();
                let mel_tok_len = cell_cst.children[mel_abs_idx].text_len();

                let tail_slice = &cell_cst.children[mel_abs_idx + 1..end_el];
                let mut probe_stream = TokenStream::from_elements(tail_slice, 0);
                let (factor, opt_consumed_bytes) =
                    if let Some((opt_s, opt_end)) = read_optional_bracket_str(&mut probe_stream) {
                        let f = opt_s.trim().parse::<f32>().unwrap_or(2.0);
                        (f, opt_end)
                    } else {
                        (2.0, 0)
                    };

                // Count how many elements in `tail_slice` belong to the optional `[...]` bracket.
                let mut acc_b = 0u32;
                let mut after_rel_idx = 0usize;
                while after_rel_idx < tail_slice.len() && acc_b < opt_consumed_bytes {
                    acc_b = acc_b.saturating_add(tail_slice[after_rel_idx].text_len());
                    after_rel_idx += 1;
                }
                let after_elems = &tail_slice[after_rel_idx..];
                let after_bytes: u32 = after_elems.iter().map(CstElement::text_len).sum();

                let left_span_len = before_bytes
                    .saturating_add(mel_tok_len)
                    .saturating_add(acc_b);
                let pos_em = em_from_f32(factor);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(4);
                let mut left_items = Vec::new();
                if !before_elems.is_empty() {
                    let b_cst = Arc::new(CstNode::new(
                        NodeKind::EnvCell,
                        before_elems.to_vec().into(),
                    ));
                    let b_out = lower_scope_cached(
                        &b_cst,
                        ctx.scope_abs_base.saturating_add(cur_off + skip_before),
                        cell_mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.budget,
                        ctx.depth + 1,
                        false,
                    );
                    ctx.merge_child_scope(&b_out);
                    left_items.push(SemanticItem {
                        rel_src_start: 0,
                        src_len: before_bytes,
                        node: b_out.node,
                    });
                }
                left_items.push(SemanticItem {
                    rel_src_start: before_bytes,
                    src_len: mel_tok_len.saturating_add(acc_b),
                    node: Arc::new(SemanticNode::new(
                        mel_tok_len.saturating_add(acc_b),
                        SemanticKind::Kern(SemDim::font_em(pos_em)),
                    )),
                });
                cells.push(SemanticItem {
                    rel_src_start: cur_off.saturating_add(skip_before),
                    src_len: left_span_len,
                    node: Arc::new(SemanticNode::new(
                        left_span_len,
                        SemanticKind::Row {
                            items: left_items.into(),
                            is_brace_scope: false,
                            edit_zone: true,
                        },
                    )),
                });

                cell_bgs.push(PaintToken::Inherit);
                let right_start_off = cur_off
                    .saturating_add(skip_before)
                    .saturating_add(left_span_len);
                let mut right_items = vec![SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::Kern(SemDim::font_em(-pos_em)),
                    )),
                }];
                if !after_elems.is_empty() {
                    let a_cst =
                        Arc::new(CstNode::new(NodeKind::EnvCell, after_elems.to_vec().into()));
                    let a_out = lower_scope_cached(
                        &a_cst,
                        ctx.scope_abs_base.saturating_add(right_start_off),
                        cell_mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.budget,
                        ctx.depth + 1,
                        false,
                    );
                    ctx.merge_child_scope(&a_out);
                    right_items.push(SemanticItem {
                        rel_src_start: 0,
                        src_len: after_bytes,
                        node: a_out.node,
                    });
                }
                cells.push(SemanticItem {
                    rel_src_start: right_start_off,
                    src_len: after_bytes,
                    node: Arc::new(SemanticNode::new(
                        after_bytes,
                        SemanticKind::Row {
                            items: right_items.into(),
                            is_brace_scope: false,
                            edit_zone: true,
                        },
                    )),
                });

                cur_off = cur_off.saturating_add(c_len);
                continue;
            }

            let has_col_decl = meta
                .is_some_and(|m| !m.pre_decl.trim().is_empty() || !m.post_decl.trim().is_empty());

            if has_col_decl {
                let m = meta.expect("checked Some");
                let skip_bytes: u32 = cell_cst.children[..start_el]
                    .iter()
                    .map(CstElement::text_len)
                    .sum();
                let rem = &cell_cst.children[start_el..end_el];
                let rem_bytes: u32 = rem.iter().map(CstElement::text_len).sum();
                let mut cell_body = String::new();
                for el in rem {
                    match el {
                        CstElement::Token(t) => cell_body.push_str(t.as_str()),
                        CstElement::Node(n) => cell_body.push_str(&n.reconstruct_text()),
                    }
                }
                let pre_len = m.pre_decl.len() as u32;
                let syn_src = format!("{}{}{}", m.pre_decl, cell_body, m.post_decl);
                let span_map = SynSpanMap {
                    outer_len: rem_bytes,
                    inner_1to1: Some((pre_len, rem_bytes, 0)),
                };
                let (syn_cst, _) = parse_cst(&syn_src);
                let cell_out = lower_scope_cached(
                    &syn_cst,
                    0,
                    cell_mode,
                    ctx.env,
                    ctx.cache,
                    ctx.counts,
                    ctx.budget,
                    ctx.depth + 1,
                    true,
                );
                let cell_rel_start = cur_off.saturating_add(skip_bytes);
                merge_synthetic_scope_deps(ctx, &cell_out, cell_rel_start, span_map);
                let remapped =
                    remap_synthetic_node(&cell_out.node, 0, pre_len, rem_bytes, span_map);
                cells.push(SemanticItem {
                    rel_src_start: cell_rel_start,
                    src_len: rem_bytes,
                    node: remapped,
                });
            } else if start_el > 0 || end_el < cell_cst.children.len() {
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
                        ctx.budget,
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
                    ctx.budget,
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
            if let Some(m) = meta
                && let Some(last_cell) = cells.last_mut()
            {
                if let Some((w, anc)) = m.par_spec {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    let inner_node = Arc::clone(&last_cell.node);
                    let span_len = last_cell.src_len;
                    last_cell.node = Arc::new(SemanticNode::new(
                        span_len,
                        SemanticKind::VBox {
                            body: SemanticItem {
                                rel_src_start: 0,
                                src_len: span_len,
                                node: inner_node,
                            },
                            anchor: anc,
                            width: Some(w),
                            is_text_par: m.is_text_col,
                        },
                    ));
                } else if let Some((w, al)) = m.fixed_box {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    let inner_node = Arc::clone(&last_cell.node);
                    let span_len = last_cell.src_len;
                    last_cell.node = Arc::new(SemanticNode::new(
                        span_len,
                        SemanticKind::Boxed {
                            body: SemanticItem {
                                rel_src_start: 0,
                                src_len: span_len,
                                node: inner_node,
                            },
                            ink: PaintToken::Inherit,
                            surface: PaintToken::Inherit,
                            border_ink: PaintToken::Inherit,
                            border_thickness: SemDim::ZERO,
                            border_dashed: false,
                            border_sides: 0,
                            padding: SemDim::ZERO,
                            width_override: Some(w),
                            placement: al,
                            class: SemAtomClass::Ord,
                        },
                    ));
                }
            }
        }
        cur_off = cur_off.saturating_add(c_len);
    }

    trail_rule = StrokeKind::None;
    (cells, cell_bgs, lead_rule, row_bg, trail_rule, row_shove)
}

fn is_empty_cell(node: &SemanticNode) -> bool {
    match &node.kind {
        SemanticKind::Row { items, .. } => {
            items.is_empty()
                || (items.len() == 1 && matches!(items[0].node.kind, SemanticKind::Placeholder))
        }
        SemanticKind::VBox { body, .. } | SemanticKind::Boxed { body, .. } => {
            is_empty_cell(&body.node)
        }
        SemanticKind::Placeholder => true,
        _ => false,
    }
}

fn consume_table_color_args(
    elems: &[CstElement],
    i: &mut usize,
    ctx: &mut LowerCtx<'_, '_>,
    rel_off: u32,
) -> Option<PaintToken> {
    let skip_ws = |i: &mut usize| {
        while *i < elems.len()
            && elems[*i]
                .as_token()
                .is_some_and(|t| matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
        {
            *i += 1;
        }
    };
    let skip_bracket = |i: &mut usize| -> Option<String> {
        if *i < elems.len()
            && elems[*i]
                .as_token()
                .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
        {
            *i += 1;
            let mut s = String::new();
            while *i < elems.len() {
                if elems[*i]
                    .as_token()
                    .is_some_and(|t| t.kind() == TokenKind::CloseBracket)
                {
                    *i += 1;
                    return Some(s);
                }
                if let Some(t) = elems[*i].as_token() {
                    s.push_str(t.as_str());
                } else if let Some(n) = elems[*i].as_node() {
                    s.push_str(&n.reconstruct_text());
                }
                *i += 1;
            }
            return Some(s);
        }
        None
    };

    skip_ws(i);
    let model = skip_bracket(i).unwrap_or_default();
    skip_ws(i);
    let b_node = elems
        .get(*i)?
        .as_node()
        .filter(|n| n.kind == NodeKind::BraceScope)?;
    let raw = b_node.reconstruct_text();
    let inner = raw
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or(&raw);
    let paint = resolve_paint_spec(&model, inner, ctx, rel_off, 0);
    *i += 1;
    // Strip optional `[left_overhang][right_overhang]` brackets!
    for _ in 0..2 {
        let saved = *i;
        skip_ws(i);
        if skip_bracket(i).is_none() {
            *i = saved;
            break;
        }
    }
    Some(paint)
}

fn scan_cell_directives(
    elems: &[CstElement],
    is_col0: bool,
    ctx: &mut LowerCtx<'_, '_>,
    rel_off: u32,
) -> (
    usize,
    StrokeKind,
    PaintToken,
    PaintToken,
    Option<ColPlacement>,
) {
    let mut i = 0usize;
    let mut rule = StrokeKind::None;
    let mut row_bg = PaintToken::Inherit;
    let mut cell_bg = PaintToken::Inherit;
    let mut shove = None;

    while i < elems.len() {
        if let Some(tok) = elems[i].as_token() {
            if matches!(tok.kind(), TokenKind::Whitespace | TokenKind::Comment) {
                i += 1;
                continue;
            }
            if tok.kind() == TokenKind::ControlWord {
                match tok.as_str() {
                    "\\hline" if is_col0 => {
                        rule = StrokeKind::Solid;
                        i += 1;
                        continue;
                    }
                    "\\hdashline" if is_col0 => {
                        rule = StrokeKind::Dashed;
                        i += 1;
                        continue;
                    }
                    "\\cline" if is_col0 => {
                        rule = StrokeKind::Solid;
                        i += 1;
                        while i < elems.len()
                            && elems[i].as_token().is_some_and(|t| {
                                matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment)
                            })
                        {
                            i += 1;
                        }
                        if i < elems.len()
                            && elems[i]
                                .as_node()
                                .is_some_and(|n| n.kind == NodeKind::BraceScope)
                        {
                            i += 1;
                        }
                        continue;
                    }
                    "\\shoveleft" if is_col0 => {
                        shove = Some(ColPlacement::Start);
                        break;
                    }
                    "\\shoveright" if is_col0 => {
                        shove = Some(ColPlacement::End);
                        break;
                    }
                    "\\rowcolor" if is_col0 => {
                        let saved = i;
                        i += 1;
                        if let Some(p) = consume_table_color_args(elems, &mut i, ctx, rel_off) {
                            row_bg = p;
                            continue;
                        }
                        i = saved;
                        break;
                    }
                    "\\cellcolor" => {
                        let saved = i;
                        i += 1;
                        if let Some(p) = consume_table_color_args(elems, &mut i, ctx, rel_off) {
                            cell_bg = p;
                            continue;
                        }
                        i = saved;
                        break;
                    }
                    _ => break,
                }
            }
        }
        break;
    }

    (i, rule, row_bg, cell_bg, shove)
}

fn extract_header_args(
    hdr_elems: &[CstElement],
) -> (Option<String>, Option<String>, Option<(String, u32)>) {
    // Skip `\begin { name }` first!
    let mut pos = 0usize;
    let mut rel_off = 0u32;
    let mut saw_close_brace = false;
    while pos < hdr_elems.len() {
        rel_off = rel_off.saturating_add(hdr_elems[pos].text_len());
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
        return (None, None, None);
    }

    let mut opt_bracket = None;
    let mut opt_bracket2 = None;
    let mut hdr_brace = None;

    while pos < hdr_elems.len() {
        if let Some(tok) = hdr_elems[pos].as_token() {
            if matches!(tok.kind(), TokenKind::Whitespace | TokenKind::Comment) {
                rel_off = rel_off.saturating_add(tok.text_len());
                pos += 1;
                continue;
            }
            if tok.kind() == TokenKind::OpenBracket
                && (opt_bracket.is_none() || opt_bracket2.is_none())
            {
                rel_off = rel_off.saturating_add(tok.text_len());
                pos += 1;
                let mut s = String::new();
                let mut brace_depth = 0usize;
                while pos < hdr_elems.len() {
                    rel_off = rel_off.saturating_add(hdr_elems[pos].text_len());
                    if let Some(t) = hdr_elems[pos].as_token() {
                        match t.kind() {
                            TokenKind::OpenBrace => brace_depth += 1,
                            TokenKind::CloseBrace => brace_depth = brace_depth.saturating_sub(1),
                            TokenKind::CloseBracket if brace_depth == 0 => {
                                pos += 1;
                                break;
                            }
                            _ => {}
                        }
                        s.push_str(t.as_str());
                    } else if let Some(n) = hdr_elems[pos].as_node() {
                        s.push_str(&n.reconstruct_text());
                    }
                    pos += 1;
                }
                if opt_bracket.is_none() {
                    opt_bracket = Some(s);
                } else {
                    opt_bracket2 = Some(s);
                }
                continue;
            }
        }
        if let Some(n) = hdr_elems[pos]
            .as_node()
            .filter(|n| n.kind == NodeKind::BraceScope)
        {
            let full = n.reconstruct_text();
            let (inner, inner_off) =
                if let Some(s) = full.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                    (s.to_owned(), rel_off.saturating_add(1))
                } else {
                    (full, rel_off)
                };
            hdr_brace = Some((inner, inner_off));
            break;
        }
        rel_off = rel_off.saturating_add(hdr_elems[pos].text_len());
        pos += 1;
    }

    (opt_bracket, opt_bracket2, hdr_brace)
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
const MAX_ARRAY_PREAMBLE_SLOTS: usize = 512;
const MAX_ARRAY_PREAMBLE_DEPTH: usize = 16;

#[derive(Clone, Debug)]
enum RawPreambleSlot {
    UserCol {
        align: ColPlacement,
        is_text_col: bool,
        par_spec: Option<(SemDim, VertAnchor)>,
        fixed_box: Option<(SemDim, ColPlacement)>,
        pre_decl: String,
        post_decl: String,
    },
    ExtraCol {
        src: String,
        rel_start: u32,
        src_len: u32,
        span_is_1to1: bool,
        unspaced: bool,
    },
}

fn parse_array_preamble(
    preamble: &str,
    pre_inner_off: u32,
) -> (Vec<RawPreambleSlot>, Vec<StrokeKind>, bool) {
    let mut exceeded = false;
    let mut user_cols = 0usize;
    let (slots, v_rules) = parse_array_preamble_bounded(
        preamble,
        pre_inner_off,
        MAX_ARRAY_PREAMBLE_SLOTS,
        &mut user_cols,
        &mut exceeded,
        0,
    );
    (slots, v_rules, exceeded)
}

fn parse_array_preamble_bounded(
    preamble: &str,
    pre_inner_off: u32,
    max_slots: usize,
    user_cols: &mut usize,
    exceeded: &mut bool,
    depth: usize,
) -> (Vec<RawPreambleSlot>, Vec<StrokeKind>) {
    let mut slots: Vec<RawPreambleSlot> = Vec::new();
    let mut v_rules: Vec<StrokeKind> = vec![StrokeKind::None];
    if depth > MAX_ARRAY_PREAMBLE_DEPTH {
        *exceeded = true;
        return (slots, v_rules);
    }
    let mut pos = 0usize;
    let mut pending_pre = String::new();

    while pos < preamble.len() {
        let ch = preamble[pos..].chars().next().expect("pos < len");
        match ch {
            'l' | 'c' | 'r' | 'p' | 'm' | 'b' | 'P' | 'M' | 'B' | 'w' | 'W' => {
                pos += ch.len_utf8();
                let is_text_col = matches!(ch, 'p' | 'm' | 'b');
                let mut par_spec = None;
                let mut fixed_box = None;
                let align = match ch {
                    'w' | 'W' => {
                        let (al_str, _, _, _) =
                            read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                        let (w_str, _, _, _) =
                            read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                        let al = match al_str.trim().to_ascii_lowercase().as_str() {
                            "l" => ColPlacement::Start,
                            "r" => ColPlacement::End,
                            _ => ColPlacement::Mid,
                        };
                        if let Some(dim) = parse_dim_str(w_str.trim()) {
                            fixed_box = Some((dim, al));
                        }
                        al
                    }
                    'p' | 'm' | 'b' | 'P' | 'M' | 'B' => {
                        let (w_str, _, _, _) =
                            read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                        let anc = match ch {
                            'p' | 'P' => VertAnchor::Top,
                            'm' | 'M' => VertAnchor::Axis,
                            _ => VertAnchor::Bot,
                        };
                        if let Some(dim) = parse_dim_str(w_str.trim()) {
                            par_spec = Some((dim, anc));
                        }
                        ColPlacement::Start
                    }
                    'l' => ColPlacement::Start,
                    'r' => ColPlacement::End,
                    _ => ColPlacement::Mid,
                };
                if slots.len() >= max_slots || *user_cols >= MAX_ARRAY_PREAMBLE_COLS {
                    *exceeded = true;
                    break;
                }
                *user_cols += 1;
                let pre_decl = std::mem::take(&mut pending_pre);
                slots.push(RawPreambleSlot::UserCol {
                    align,
                    is_text_col,
                    par_spec,
                    fixed_box,
                    pre_decl,
                    post_decl: String::new(),
                });
                v_rules.push(StrokeKind::None);
            }
            '|' => {
                if let Some(last_v) = v_rules.last_mut() {
                    *last_v = StrokeKind::Solid;
                }
                pos += 1;
            }
            ':' => {
                if let Some(last_v) = v_rules.last_mut() {
                    *last_v = StrokeKind::Dashed;
                }
                pos += 1;
            }
            '@' | '!' => {
                let unspaced = ch == '@';
                pos += 1;
                let (src, rel_start, src_len, span_is_1to1) =
                    read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                if slots.len() >= max_slots {
                    *exceeded = true;
                    break;
                }
                slots.push(RawPreambleSlot::ExtraCol {
                    src,
                    rel_start,
                    src_len,
                    span_is_1to1,
                    unspaced,
                });
                v_rules.push(StrokeKind::None);
            }
            '*' => {
                let star_start = pos;
                pos += 1;
                let (count_str, _, _, _) =
                    read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                let (sub_pre, sub_inner_off, _, _) =
                    read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                let star_end = pos;
                let raw_rep = count_str.trim().parse::<usize>().unwrap_or(0);
                if raw_rep == 0 {
                    continue;
                }
                let remaining = max_slots.saturating_sub(slots.len());
                if remaining == 0 || *user_cols >= MAX_ARRAY_PREAMBLE_COLS {
                    *exceeded = true;
                    break;
                }
                let rep = if raw_rep > MAX_ARRAY_PREAMBLE_SLOTS {
                    *exceeded = true;
                    MAX_ARRAY_PREAMBLE_SLOTS
                } else {
                    raw_rep
                };
                let mut sub_user_cols = 0usize;
                let (sub_slots, sub_v) = parse_array_preamble_bounded(
                    &sub_pre,
                    sub_inner_off,
                    remaining,
                    &mut sub_user_cols,
                    exceeded,
                    depth + 1,
                );
                if sub_slots.is_empty() {
                    if let Some(&first_v) = sub_v.first()
                        && first_v != StrokeKind::None
                        && let Some(last_v) = v_rules.last_mut()
                    {
                        *last_v = first_v;
                    }
                    continue;
                }
                let star_rel_start = pre_inner_off.saturating_add(star_start as u32);
                let star_src_len = star_end.saturating_sub(star_start) as u32;
                'rep_loop: for _ in 0..rep {
                    if slots.len() >= max_slots {
                        *exceeded = true;
                        break;
                    }
                    if let Some(&first_v) = sub_v.first()
                        && first_v != StrokeKind::None
                        && let Some(last_v) = v_rules.last_mut()
                    {
                        *last_v = first_v;
                    }
                    for (si, s_slot) in sub_slots.iter().enumerate() {
                        if slots.len() >= max_slots {
                            *exceeded = true;
                            break 'rep_loop;
                        }
                        match s_slot {
                            RawPreambleSlot::UserCol {
                                align,
                                is_text_col,
                                par_spec,
                                fixed_box,
                                pre_decl,
                                post_decl,
                            } => {
                                if *user_cols >= MAX_ARRAY_PREAMBLE_COLS {
                                    *exceeded = true;
                                    break 'rep_loop;
                                }
                                *user_cols += 1;
                                slots.push(RawPreambleSlot::UserCol {
                                    align: *align,
                                    is_text_col: *is_text_col,
                                    par_spec: *par_spec,
                                    fixed_box: *fixed_box,
                                    pre_decl: pre_decl.clone(),
                                    post_decl: post_decl.clone(),
                                });
                            }
                            RawPreambleSlot::ExtraCol { src, unspaced, .. } => {
                                slots.push(RawPreambleSlot::ExtraCol {
                                    src: src.clone(),
                                    rel_start: star_rel_start,
                                    src_len: star_src_len,
                                    span_is_1to1: false,
                                    unspaced: *unspaced,
                                });
                            }
                        }
                        v_rules.push(*sub_v.get(si + 1).unwrap_or(&StrokeKind::None));
                    }
                }
            }
            '{' => {
                let (braced, braced_off, _, _) =
                    read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                let trimmed = braced.trim();
                let mut cs = trimmed.chars();
                if let (Some(_), None) = (cs.next(), cs.next()) {
                    let remaining = max_slots.saturating_sub(slots.len());
                    let (sub_slots, sub_v) = parse_array_preamble_bounded(
                        trimmed,
                        braced_off,
                        remaining,
                        user_cols,
                        exceeded,
                        depth + 1,
                    );
                    if let Some(&first_v) = sub_v.first()
                        && first_v != StrokeKind::None
                        && let Some(last_v) = v_rules.last_mut()
                    {
                        *last_v = first_v;
                    }
                    for (si, s_slot) in sub_slots.into_iter().enumerate() {
                        slots.push(s_slot);
                        v_rules.push(*sub_v.get(si + 1).unwrap_or(&StrokeKind::None));
                    }
                }
            }
            '>' => {
                pos += 1;
                let (decl, _, _, _) = read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                pending_pre.push_str(&decl);
            }
            '<' => {
                pos += 1;
                let (decl, _, _, _) = read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                if let Some(RawPreambleSlot::UserCol { post_decl, .. }) = slots
                    .iter_mut()
                    .rev()
                    .find(|s| matches!(s, RawPreambleSlot::UserCol { .. }))
                {
                    post_decl.push_str(&decl);
                }
            }
            _ => {
                pos += ch.len_utf8();
            }
        }
    }

    (slots, v_rules)
}

fn read_preamble_arg(
    pre: &str,
    pos: &mut usize,
    pre_inner_off: u32,
    depth: usize,
) -> (String, u32, u32, bool) {
    while *pos < pre.len() {
        let c = pre[*pos..].chars().next().expect("pos < len");
        if c.is_whitespace() {
            *pos += c.len_utf8();
        } else {
            break;
        }
    }
    if *pos >= pre.len() {
        return (
            String::new(),
            pre_inner_off.saturating_add(*pos as u32),
            0,
            false,
        );
    }
    if pre[*pos..].starts_with('{') {
        *pos += 1;
        let inner_start = *pos;
        let mut brace_depth = 1usize;
        let mut iter = pre[inner_start..].char_indices();
        while let Some((rel_k, c)) = iter.next() {
            match c {
                '\\' => {
                    let _ = iter.next();
                }
                '{' => brace_depth += 1,
                '}' => {
                    brace_depth -= 1;
                    if brace_depth == 0 {
                        *pos = inner_start + rel_k + 1;
                        return (
                            pre[inner_start..inner_start + rel_k].to_owned(),
                            pre_inner_off.saturating_add(inner_start as u32),
                            rel_k as u32,
                            depth == 0,
                        );
                    }
                }
                _ => {}
            }
        }
        let rest = &pre[inner_start..];
        *pos = pre.len();
        return (
            rest.to_owned(),
            pre_inner_off.saturating_add(inner_start as u32),
            rest.len() as u32,
            depth == 0,
        );
    }
    if pre[*pos..].starts_with('\\') {
        let tok_start = *pos;
        *pos += 1;
        if *pos < pre.len() {
            let first = pre[*pos..].chars().next().expect("pos < len");
            *pos += first.len_utf8();
            if first.is_ascii_alphabetic() {
                while *pos < pre.len() && pre.as_bytes()[*pos].is_ascii_alphabetic() {
                    *pos += 1;
                }
            }
        }
        let len = *pos - tok_start;
        return (
            pre[tok_start..*pos].to_owned(),
            pre_inner_off.saturating_add(tok_start as u32),
            len as u32,
            depth == 0,
        );
    }
    let tok_start = *pos;
    let c = pre[tok_start..].chars().next().expect("pos < len");
    *pos += c.len_utf8();
    (
        pre[tok_start..*pos].to_owned(),
        pre_inner_off.saturating_add(tok_start as u32),
        c.len_utf8() as u32,
        depth == 0,
    )
}
