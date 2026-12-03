//! `amsmath`, `mathtools`, LaTeX `array`, and user `\newenvironment` lowering (**INV-6**).

use std::sync::Arc;

use super::commands::{
    SynSpanMap, merge_synthetic_scope_deps, parse_dim_str, read_optional_bracket_str,
    read_raw_token_group, remap_synthetic_node_with_map, resolve_paint_spec,
    substitute_macro_params_bounded,
};
use super::{
    AlignmentCtx, ColPlacement, DimUnit, EnclosingBoundary, EquationEnvSpec, EquationKindSpec,
    FontChoice, LowerCtx, MacroDef, MathLevel, ONE_EM, ONE_PT, PaintToken, PairSpacingSpec,
    RowTagSpec, ScopeMode, SemAtomClass, SemDim, SemanticItem, SemanticKind, SemanticNode,
    StopCond, StopReason, StreamItem, TagFormSpec, TokenStream, em_from_f32, em_ratio,
    is_empty_brace_row, lower_scope_cached, lower_stream_until_scoped,
};
use crate::cst::{CstElement, CstNode, CstToken, NodeKind, TokenKind, lex_tokens, parse_cst};
use crate::ir::{EmUnit, em_to_f32};
use crate::semantic::{ColSpec, StrokeKind, TableRow, TableSlot, TableSpec, VertAnchor};

/// Extracts `(env_name, header_bytes)` from `\begin{env_name}` at the start of an `EnvScope` CST node,
/// where `header_bytes` is the exact UTF-8 byte length up to and including the closing `}` of `\begin{env_name}`.
pub(super) fn peek_env_scope_name(cst_node: &CstNode) -> Option<(String, u32)> {
    if cst_node.kind != NodeKind::EnvScope {
        return None;
    }
    let elems = &cst_node.children;
    let first = elems.first()?.as_token()?;
    if first.kind() != TokenKind::ControlWord || first.as_str() != "\\begin" {
        return None;
    }
    let mut hdr_bytes = first.text_len();
    let mut j = 1;
    while j < elems.len() {
        let tok = elems[j].as_token()?;
        if matches!(tok.kind(), TokenKind::Whitespace | TokenKind::Comment) {
            hdr_bytes = hdr_bytes.saturating_add(tok.text_len());
            j += 1;
        } else {
            break;
        }
    }
    let open_tok = elems.get(j)?.as_token()?;
    if open_tok.kind() != TokenKind::OpenBrace {
        return None;
    }
    hdr_bytes = hdr_bytes.saturating_add(open_tok.text_len());
    j += 1;
    let mut name = String::new();
    while j < elems.len() {
        match &elems[j] {
            CstElement::Token(tok) => {
                hdr_bytes = hdr_bytes.saturating_add(tok.text_len());
                if tok.kind() == TokenKind::CloseBrace {
                    return Some((name.trim().to_owned(), hdr_bytes));
                }
                name.push_str(tok.as_str());
            }
            CstElement::Node(n) => {
                hdr_bytes = hdr_bytes.saturating_add(n.text_len);
                name.push_str(&n.reconstruct_text());
            }
        }
        j += 1;
    }
    None
}

pub(super) async fn lower_env_scope_strict(
    cst_node: &CstNode,
    owner_pkg: &'static str,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    fn frame<'f, 'a, 'b>(
        calls: &crate::stack::Calls,
        cst_node: &'f CstNode,
        owner_pkg: &'static str,
        mode: ScopeMode,
        ctx: &'f mut LowerCtx<'a, 'b>,
        out: crate::stack::Out<Arc<SemanticNode>>,
    ) -> crate::stack::Frame<'f> {
        calls.frame(|| async move {
            out.set(lower_env_scope_strict_body(cst_node, owner_pkg, mode, ctx).await)
        })
    }
    let calls = ctx.calls.clone();
    calls
        .call_with(|out| frame(&calls, cst_node, owner_pkg, mode, ctx, out))
        .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn lower_strict_synthetic_brace_env(
    env_name: &str,
    prepend_col_c: bool,
    inner_elems: &[CstElement],
    total_len: u32,
    hdr_bytes: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    #[allow(clippy::too_many_arguments)]
    fn frame<'f, 'a, 'b>(
        calls: &crate::stack::Calls,
        env_name: &'f str,
        prepend_col_c: bool,
        inner_elems: &'f [CstElement],
        total_len: u32,
        hdr_bytes: u32,
        mode: ScopeMode,
        ctx: &'f mut LowerCtx<'a, 'b>,
        out: crate::stack::Out<Arc<SemanticNode>>,
    ) -> crate::stack::Frame<'f> {
        calls.frame(|| async move {
            if let Some(s) = ctx.strict.as_deref_mut() {
                s.tag_scope.produced_equation_node = false;
            }
            if ctx.depth >= super::MAX_NESTING {
                let end_off = strict_offset(ctx, ctx.scope_abs_base.saturating_add(total_len));
                ctx.strict_err_at(
                    "MaxMacroSub1",
                    "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
                    end_off,
                );
                out.set(empty_strict_node(total_len, ctx));
                return;
            }
            let mut interior = Vec::with_capacity(inner_elems.len() + usize::from(prepend_col_c) * 3);
            if prepend_col_c {
                for tok in lex_tokens("{c}") {
                    interior.push(StreamItem::Expanded {
                        tok,
                        rel_start: 0,
                        src_len: 0,
                        origin_start: 0,
                        origin_end: 0,
                    });
                }
            }
            flatten_strict_env_interior(inner_elems, hdr_bytes, &mut interior);
            let hdr_abs_end = ctx.scope_abs_base.saturating_add(hdr_bytes);
            let end_abs_end = ctx.scope_abs_base.saturating_add(total_len);
            let mut body_stream = TokenStream::from_items_with_end(interior, hdr_abs_end);
            body_stream.scope_abs_base = ctx.scope_abs_base;
            out.set(
                lower_strict_named_env(
                    env_name,
                    "base",
                    total_len,
                    hdr_bytes,
                    hdr_abs_end,
                    end_abs_end,
                    body_stream,
                    mode,
                    ctx,
                )
                .await,
            )
        })
    }
    let calls = ctx.calls.clone();
    calls
        .call_with(|out| {
            frame(
                &calls,
                env_name,
                prepend_col_c,
                inner_elems,
                total_len,
                hdr_bytes,
                mode,
                ctx,
                out,
            )
        })
        .await
}

pub(super) async fn lower_env_scope_node(
    cst_node: &CstNode,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    fn frame<'f, 'a, 'b>(
        calls: &crate::stack::Calls,
        cst_node: &'f CstNode,
        mode: ScopeMode,
        ctx: &'f mut LowerCtx<'a, 'b>,
        out: crate::stack::Out<Arc<SemanticNode>>,
    ) -> crate::stack::Frame<'f> {
        calls.frame(|| async move { out.set(lower_env_scope_body(cst_node, mode, ctx).await) })
    }
    let calls = ctx.calls.clone();
    calls
        .call_with(|out| frame(&calls, cst_node, mode, ctx, out))
        .await
}

async fn lower_env_scope_body(
    cst_node: &CstNode,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    let env_name = cst_node.env_name().unwrap_or_default();

    // 1. Always probe `MacroEnv` user-environment namespace (records positive & negative probe!).
    if let Some(user_env) = ctx.probe_env(&env_name) {
        return lower_user_env(cst_node, &env_name, &user_env, mode, ctx).await;
    }

    // 2. Single-formula wrapper environments (`equation`, `equation*`, `displaymath`, `math`, `subequations`, `spreadlines`).
    if matches!(
        env_name.as_str(),
        "equation" | "equation*" | "displaymath" | "math" | "subequations" | "spreadlines"
    ) {
        return lower_wrapper_env(cst_node, &env_name, mode, ctx).await;
    }

    // 3. `bussproofs` (`prooftree`) and `amscd` (`CD`) environments.
    if env_name == "prooftree" {
        return super::extra_pkgs::lower_prooftree_env_body(cst_node, mode, ctx).await;
    }
    if env_name == "CD" {
        return super::extra_pkgs::lower_cd_env_body(cst_node, mode, ctx).await;
    }

    // 4. Grid / tabular / alignment environments!
    lower_grid_env(cst_node, &env_name, mode, ctx).await
}

async fn lower_user_env(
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
    let mut body_stream = TokenStream::from_expanded_tokens_with_origin(
        &body_toks,
        0,
        cst_node.text_len,
        ctx.scope_abs_base,
        ctx.scope_abs_base.saturating_add(cst_node.text_len),
    );
    body_stream.scope_abs_base = ctx.scope_abs_base;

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
    let calls = ctx.calls.clone();
    let sub_out = lower_scope_cached(
        &calls,
        &expanded_cst,
        0,
        mode,
        ctx.env,
        ctx.cache,
        ctx.counts,
        ctx.budget,
        ctx.depth + 1,
        true,
    )
    .await;
    let span_map = SynSpanMap {
        outer_len: cst_node.text_len,
        inner_1to1: None,
    };
    merge_synthetic_scope_deps(ctx, &sub_out, 0, span_map);
    let remapped =
        remap_synthetic_node_with_map(&calls, &sub_out.node, 0, 0, cst_node.text_len, span_map);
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

async fn lower_wrapper_env(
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
                    let calls = ctx.calls.clone();
                    let cell_out = lower_scope_cached(
                        &calls,
                        cell_cst,
                        ctx.scope_abs_base.saturating_add(cell_off),
                        mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.budget,
                        ctx.depth + 1,
                        false,
                    )
                    .await;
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

async fn lower_grid_env(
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
    let mut smallmatrix_fences: Option<(Option<char>, Option<char>)> = None;
    let mut is_smallmatrix = false;
    let mut is_plain_matrix = false;
    let mut mathstrut = false;
    let mut cell_style = Some(MathLevel::Inline);
    let mut cell_cramped = false;
    let mut anchor = VertAnchor::Axis;
    let mut row_baseline_em = 0; // `Interline::NONE` for standard LaTeX/amsmath matrices & arrays
    let mut row_line_gap_em = 0;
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
    let mut row_jot_extra_em: EmUnit = 0;

    match env_name {
        "plainmatrix" | "plainpmatrix" => {
            is_plain_matrix = true;
            mathstrut = true;
            row_baseline_em = em_from_f32(1.2);
            row_line_gap_em = em_from_f32(0.1);
            strut_ascent_em = 0;
            strut_descent_em = 0;
        }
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
            is_smallmatrix = true;
            cell_style = Some(MathLevel::Script);
            row_baseline_em = em_from_f32(0.6);
            row_line_gap_em = em_from_f32(0.15);
            strut_ascent_em = 0;
            strut_descent_em = 0;
            default_col_gap = SemDim::math_mu(em_ratio(ONE_EM, 5, 18));
            match env_name.trim_end_matches('*') {
                "psmallmatrix" => smallmatrix_fences = Some((Some('('), Some(')'))),
                "bsmallmatrix" => smallmatrix_fences = Some((Some('['), Some(']'))),
                "Bsmallmatrix" => smallmatrix_fences = Some((Some('{'), Some('}'))),
                "vsmallmatrix" => smallmatrix_fences = Some((Some('|'), Some('|'))),
                "Vsmallmatrix" => smallmatrix_fences = Some((Some('\u{2016}'), Some('\u{2016}'))),
                _ => {}
            }
        }
        "plaincases" => {
            cell_style = Some(MathLevel::Inline);
            strut_ascent_em = 0;
            strut_descent_em = 0;
            row_baseline_em = em_from_f32(1.2);
            row_line_gap_em = em_from_f32(0.1);
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::font_em(ONE_EM),
            });
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::ZERO,
            });
        }
        "cases" | "cases*" => {
            open_delim = Some('{');
            close_delim = None;
            cell_style = Some(MathLevel::Inline);
            row_baseline_em = em_from_f32(1.44); // `1.2 * 1.2`
            strut_ascent_em = em_from_f32(1.008); // `1.2 * 0.84`
            strut_descent_em = em_from_f32(0.432); // `1.2 * 0.36`
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::font_em(ONE_EM),
            });
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::ZERO,
            });
        }
        "dcases" | "dcases*" => {
            open_delim = Some('{');
            close_delim = None;
            cell_style = Some(MathLevel::Disp);
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::font_em(ONE_EM),
            });
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::ZERO,
            });
        }
        "numcases" | "subnumcases" => {
            open_delim = Some('{');
            close_delim = None;
            cell_style = Some(MathLevel::Disp);
            strut_ascent_em = 0;
            strut_descent_em = 0;
            row_baseline_em = em_from_f32(1.2);
            row_line_gap_em = em_from_f32(0.1);
            row_jot_extra_em = em_from_f32(0.3);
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
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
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
                    parse_array_preamble(pre, pre_inner_off, ctx);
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
            row_baseline_em = 0;
            row_line_gap_em = 0;
            strut_ascent_em = em_from_f32(0.49);
            strut_descent_em = em_from_f32(0.21);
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
        "eqalign" => {
            is_plain_matrix = true;
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            uses_spread_jot = true;
            strut_ascent_em = em_from_f32(0.85);
            strut_descent_em = em_from_f32(0.35);
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
        }
        "alignat" | "alignat*" | "alignedat" | "xalignat" | "xalignat*" | "xxalignat"
        | "eqalignno" | "leqalignno" => {
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            uses_spread_jot = true;
            if matches!(env_name, "eqalignno" | "leqalignno") {
                strut_ascent_em = 0;
                strut_descent_em = 0;
            }
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
            if env_name == "alignedat"
                && let Some(ref pos) = opt_bracket
            {
                anchor = parse_vert_anchor(pos);
            }
        }
        "displaylines" => {
            cell_style = Some(MathLevel::Disp);
            uses_spread_jot = true;
            strut_ascent_em = 0;
            strut_descent_em = 0;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = ColPlacement::Mid;
            default_col_gap = SemDim::ZERO;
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
            default_col_gap = SemDim::ZERO;
            if matches!(env_name, "gathered" | "lgathered" | "rgathered")
                && let Some(ref pos) = opt_bracket
            {
                anchor = parse_vert_anchor(pos);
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
            strut_ascent_em = 0;
            strut_descent_em = 0;
            row_baseline_em = em_from_f32(1.2);
            row_line_gap_em = em_from_f32(0.1);
            row_jot_extra_em = em_from_f32(0.3);
            cols = vec![
                ColSpec {
                    align: ColPlacement::End,
                    gap_after: SemDim::font_em(ONE_EM),
                },
                ColSpec {
                    align: ColPlacement::Mid,
                    gap_after: SemDim::font_em(ONE_EM),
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

    if uses_spread_jot {
        if let Some(mac) = ctx.probe_macro("@spread_jot") {
            let jot_str: String = mac.body.iter().map(CstToken::as_str).collect();
            if let Ok(new_jot) = jot_str.trim().parse::<i32>() {
                // Default `\jot` is 0.3em; replace the 0.3em openup with `new_jot`.
                let base_jot = em_from_f32(0.3);
                row_line_gap_em = (row_line_gap_em - base_jot + new_jot).max(0);
                row_baseline_em = (row_baseline_em - base_jot + new_jot).max(0);
            }
        }
    } else if row_jot_extra_em != 0
        && let Some(mac) = ctx.probe_macro("@spread_jot")
    {
        let jot_str: String = mac.body.iter().map(CstToken::as_str).collect();
        if let Ok(new_jot) = jot_str.trim().parse::<i32>() {
            row_jot_extra_em = new_jot;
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
    let mut row_intertexts: Vec<bool> = Vec::new();
    let mut h_rules: Vec<StrokeKind> = vec![StrokeKind::None];
    let mut h_runs: Vec<Vec<StrokeKind>> = vec![Vec::new()];
    let mut max_cols = 0usize;
    let is_multline_env = matches!(env_name, "multline" | "multline*" | "multlined");
    let is_eqnarray_env = matches!(env_name, "eqnarray" | "eqnarray*");

    let mut elem_off = 0u32;
    let mut idx = 0usize;
    if cst_has_physics_grid_macro(&cst_node.children[first_row_idx..]) {
        stream_non_strict_physics_grid_rows(
            cst_node,
            first_row_idx,
            row_jot_extra_em,
            is_eqnarray_env,
            mode,
            ctx,
            &mut rows_out,
            &mut row_intertexts,
            &mut h_rules,
            &mut h_runs,
            &mut max_cols,
        )
        .await;
        idx = cst_node.children.len();
    }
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
                if row_jot_extra_em != 0 {
                    extra_space = SemDim {
                        value: extra_space.value.saturating_add(row_jot_extra_em),
                        unit: extra_space.unit,
                    };
                }
            }

            let second_col_is_text = matches!(
                env_name,
                "plaincases"
                    | "cases*"
                    | "dcases*"
                    | "rcases*"
                    | "drcases*"
                    | "numcases"
                    | "subnumcases"
            );
            let (
                mut cell_items,
                cell_bgs,
                lead_rules,
                row_bg,
                trail_rule,
                row_shove,
                row_is_intertext,
            ) = lower_table_row_cells(row_cst, elem_off, mode, second_col_is_text, &col_meta, ctx)
                .await;

            if !lead_rules.is_empty() {
                if let Some(slot) = h_rules.last_mut()
                    && let Some(&last_rk) = lead_rules.last()
                {
                    *slot = last_rk;
                }
                if let Some(run_slot) = h_runs.last_mut() {
                    run_slot.extend(lead_rules);
                }
            }

            // Skip completely empty trailing row after trailing `\\` (standard LaTeX table rule),
            // while recording any `\hline` inside that trailing row onto the bottom `h_rules` slot!
            let is_trailing_empty = !has_another_row
                && rows_out.last().is_some()
                && cell_items.len() == 1
                && is_empty_cell(&cell_items[0].node);

            if !is_trailing_empty {
                // `eqnarray`: middle column (`col_idx == 1`) is set in `\textstyle` (`MathLevel::Inline`).
                if is_eqnarray_env
                    && let Some(mid_cell) = cell_items.get_mut(1)
                    && !is_empty_brace_row(&mid_cell.node)
                {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                    let tsw = SemanticItem {
                        rel_src_start: 0,
                        src_len: 0,
                        node: Arc::new(SemanticNode::new(
                            0,
                            SemanticKind::StyleChange {
                                style: Some(MathLevel::Inline),
                                cramped: Some(false),
                                scale_factor: None,
                                ink: None,
                                non_script: false,
                            },
                        )),
                    };
                    let inner = Arc::clone(&mid_cell.node);
                    let len = mid_cell.src_len;
                    mid_cell.node = Arc::new(SemanticNode::new(
                        len,
                        SemanticKind::Row {
                            items: Arc::from([
                                tsw,
                                SemanticItem {
                                    rel_src_start: 0,
                                    src_len: len,
                                    node: inner,
                                },
                            ]),
                            is_brace_scope: false,
                            edit_zone: true,
                        },
                    ));
                }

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
                if !row_is_intertext {
                    max_cols = max_cols.max(cell_items.len());
                }
                row_intertexts.push(row_is_intertext);
                rows_out.push(TableRow {
                    cells: cell_items.into(),
                    extra_space,
                    row_surface: row_bg,
                    cell_surfaces: cell_bgs.into(),
                    col0_placement: if is_multline_env { row_shove } else { None },
                });
                h_rules.push(trail_rule);
                h_runs.push(if trail_rule != StrokeKind::None {
                    vec![trail_rule]
                } else {
                    Vec::new()
                });
            }

            let _ = sep_bytes;
        }

        elem_off = elem_off.saturating_add(el_len);
        idx += 1;
    }

    if is_multline_env {
        let num_rows = rows_out.len();
        let is_multlined = env_name == "multlined";
        for (r, row) in rows_out.iter_mut().enumerate() {
            if row.col0_placement.is_none() {
                row.col0_placement = Some(if num_rows == 1 || r == 0 {
                    ColPlacement::Start
                } else if r + 1 == num_rows {
                    ColPlacement::End
                } else {
                    ColPlacement::Mid
                });
            }
            // Prepend virtual `{}` (`Ord`) so leading binary operators (`+ x`) get binary spacing!
            let _ = is_multlined;
            if let Some(cells_mut) = Arc::get_mut(&mut row.cells)
                && let Some(col0) = cells_mut.first_mut()
            {
                let empty_ord = SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::Row {
                            items: Arc::from(&[][..]),
                            is_brace_scope: true,
                            edit_zone: false,
                        },
                    )),
                };
                let wrapped = vec![
                    empty_ord,
                    SemanticItem {
                        rel_src_start: 0,
                        src_len: col0.src_len,
                        node: Arc::clone(&col0.node),
                    },
                ];
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                col0.node = Arc::new(SemanticNode::new(
                    col0.src_len,
                    SemanticKind::Row {
                        items: wrapped.into(),
                        is_brace_scope: false,
                        edit_zone: true,
                    },
                ));
            }
        }
        // If trailing non-final rows lacked `row_jot_extra_em` when the final row was stripped as empty,
        // ensure the new last row has zero trailing `row_jot_extra_em`.
    } else if row_jot_extra_em != 0
        && let Some(last_row) = rows_out.last_mut()
    {
        // Note: if the source ended with trailing `\\`, `has_another_row` was true before the empty row was dropped!
        // Subtract `row_jot_extra_em` back off the final retained row so no spurious bottom jot is added.
        if cst_node
            .children
            .iter()
            .rev()
            .find_map(|e| e.as_node().filter(|n| n.kind == NodeKind::EnvRow))
            .is_some_and(|last_cst| {
                last_cst.children.len() == 1
                    && last_cst.children[0]
                        .as_node()
                        .is_some_and(|c| c.children.is_empty())
            })
        {
            last_row.extra_space.value =
                last_row.extra_space.value.saturating_sub(row_jot_extra_em);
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
        let dbl_half = em_from_f32(0.12);
        let mut pads: Vec<(EmUnit, EmUnit)> = raw_slots
            .iter()
            .map(|s| match s {
                RawPreambleSlot::UserCol { .. } => (colsep, colsep),
                RawPreambleSlot::ExtraCol {
                    double_rule_gap: true,
                    ..
                } => (dbl_half, dbl_half),
                RawPreambleSlot::ExtraCol { .. } => (0, 0),
            })
            .collect();
        for (k, s) in raw_slots.iter().enumerate() {
            if matches!(
                s,
                RawPreambleSlot::ExtraCol {
                    unspaced: true,
                    double_rule_gap: false,
                    ..
                }
            ) {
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
                        let calls = ctx.calls.clone();
                        let sub_out = if let Some(cached) = sep_memo
                            .get(&src)
                            .filter(|c| ctx.budget.can_reuse_with_entry(&c.cost))
                            .cloned()
                        {
                            ctx.budget.apply_with_entry(&cached.cost);
                            ctx.counts.ir_reused = ctx
                                .counts
                                .ir_reused
                                .saturating_add(super::count_semantic_nodes(&cached.node));
                            cached
                        } else {
                            let (sep_cst, _) = parse_cst(&src);
                            let built = lower_scope_cached(
                                &calls,
                                &sep_cst,
                                0,
                                mode,
                                ctx.env,
                                ctx.cache,
                                ctx.counts,
                                ctx.budget,
                                ctx.depth + 1,
                                true,
                            )
                            .await;
                            let hit_limit = built.issues.iter().any(|iss| {
                                matches!(iss.code, "max-depth" | "macro-loop" | "macro-buffer")
                            });
                            if !built.global_delta.has_entries() && !hit_limit {
                                sep_memo.insert(src.clone(), built.clone());
                            }
                            built
                        };
                        merge_synthetic_scope_deps(ctx, &sub_out, rel_start, span_map);
                        let remapped = remap_synthetic_node_with_map(
                            &calls,
                            &sub_out.node,
                            0,
                            0,
                            src_len,
                            span_map,
                        );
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
                if matches!(
                    env_name,
                    "split"
                        | "alignat"
                        | "alignat*"
                        | "alignedat"
                        | "eqalign"
                        | "eqalignno"
                        | "leqalignno"
                ) {
                    SemDim::ZERO
                } else {
                    SemDim::font_em(ONE_EM) // `\minalignsep` (10pt == 1em) between alignment pairs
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

    let h_rule_runs = h_runs
        .iter()
        .any(|r| r.len() > 1)
        .then(|| h_runs.into_iter().map(Arc::from).collect::<Vec<_>>().into());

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
        h_rule_runs,
        v_rules: v_rules.into(),
        is_pair_alignment,
        mathstrut,
        intertexts: if row_intertexts.iter().any(|&b| b) {
            row_intertexts.into()
        } else {
            Arc::from([])
        },
        sides: None,
    };

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let table_node = Arc::new(SemanticNode::new(
        cst_node.text_len,
        SemanticKind::Table(Box::new(spec)),
    ));

    if env_name == "plaincases" {
        let thin_dim = SemDim::math_mu(em_ratio(ONE_EM, 3, 18));
        let thin_left = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(thin_dim))),
        };
        let tbl_item = SemanticItem {
            rel_src_start: 0,
            src_len: cst_node.text_len,
            node: table_node,
        };
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
        let seg_row = Arc::new(SemanticNode::new(
            cst_node.text_len,
            SemanticKind::Row {
                items: Arc::from([thin_left, tbl_item]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        return Arc::new(SemanticNode::new(
            cst_node.text_len,
            SemanticKind::DelimGroup {
                open_delim: Some('{'),
                open_span: (0, 0),
                segments: Arc::from([SemanticItem {
                    rel_src_start: 0,
                    src_len: cst_node.text_len,
                    node: seg_row,
                }]),
                middles: Arc::from(&[][..]),
                close_delim: None,
                close_span: (cst_node.text_len, 0),
            },
        ));
    }

    if is_smallmatrix || is_plain_matrix {
        // `amsmath` `smallmatrix` & plain TeX `\matrix` / `\pmatrix` / `\eqalign`: `\null\,\vcenter{...}\,`!
        let thin_dim = SemDim::math_mu(em_ratio(ONE_EM, 3, 18));
        let empty_ord = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Row {
                    items: Arc::from(&[][..]),
                    is_brace_scope: true,
                    edit_zone: false,
                },
            )),
        };
        let thin_left = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(thin_dim))),
        };
        let thin_right = SemanticItem {
            rel_src_start: cst_node.text_len,
            src_len: 0,
            node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(thin_dim))),
        };
        let tbl_item = SemanticItem {
            rel_src_start: 0,
            src_len: cst_node.text_len,
            node: table_node,
        };
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(4);
        let small_row = Arc::new(SemanticNode::new(
            cst_node.text_len,
            SemanticKind::Row {
                items: Arc::from([empty_ord, thin_left, tbl_item, thin_right]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        if env_name == "plainpmatrix" {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            return Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::DelimGroup {
                    open_delim: Some('('),
                    open_span: (0, 0),
                    segments: Arc::from([SemanticItem {
                        rel_src_start: 0,
                        src_len: cst_node.text_len,
                        node: small_row,
                    }]),
                    middles: Arc::from(&[][..]),
                    close_delim: Some(')'),
                    close_span: (cst_node.text_len, 0),
                },
            ));
        }
        if let Some((sm_open, sm_close)) = smallmatrix_fences {
            let delim_node = Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::DelimGroup {
                    open_delim: sm_open,
                    open_span: (0, 0),
                    segments: Arc::from([SemanticItem {
                        rel_src_start: 0,
                        src_len: cst_node.text_len,
                        node: small_row,
                    }]),
                    middles: Arc::from(&[][..]),
                    close_delim: sm_close,
                    close_span: (cst_node.text_len, 0),
                },
            ));
            let open_atom = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::ClassOverride {
                        class: SemAtomClass::Open,
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: Arc::new(SemanticNode::new(
                                0,
                                SemanticKind::Row {
                                    items: Arc::from(&[][..]),
                                    is_brace_scope: true,
                                    edit_zone: false,
                                },
                            )),
                        },
                    },
                )),
            };
            let close_atom = SemanticItem {
                rel_src_start: 0,
                src_len: cst_node.text_len,
                node: Arc::new(SemanticNode::new(
                    cst_node.text_len,
                    SemanticKind::ClassOverride {
                        class: SemAtomClass::Close,
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: cst_node.text_len,
                            node: delim_node,
                        },
                    },
                )),
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(4);
            return Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::Row {
                    items: Arc::from([open_atom, close_atom]),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            ));
        }
        return small_row;
    }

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
        let calls = ctx.calls.clone();
        let lhs_out = lower_scope_cached(
            &calls,
            &lhs_cst,
            0,
            mode,
            ctx.env,
            ctx.cache,
            ctx.counts,
            ctx.budget,
            ctx.depth + 1,
            true,
        )
        .await;
        merge_synthetic_scope_deps(ctx, &lhs_out, lhs_off, span_map);
        let lhs_remapped =
            remap_synthetic_node_with_map(&calls, &lhs_out.node, 0, 0, lhs_len, span_map);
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

fn cst_has_physics_grid_macro(elems: &[CstElement]) -> bool {
    let mut stack: Vec<&[CstElement]> = vec![elems];
    while let Some(slice) = stack.pop() {
        for el in slice {
            match el {
                CstElement::Token(t) if t.kind() == TokenKind::ControlWord => {
                    let name = t.as_str().trim_start_matches('\\').trim();
                    if matches!(
                        name,
                        "imat"
                            | "identitymatrix"
                            | "xmat"
                            | "xmatrix"
                            | "zmat"
                            | "zeromatrix"
                            | "pmat"
                            | "paulimatrix"
                            | "dmat"
                            | "diagonalmatrix"
                            | "admat"
                            | "antidiagonalmatrix"
                    ) {
                        return true;
                    }
                }
                CstElement::Node(n) if matches!(n.kind, NodeKind::EnvRow | NodeKind::EnvCell) => {
                    stack.push(&n.children);
                }
                _ => {}
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
async fn stream_non_strict_physics_grid_rows(
    cst_node: &CstNode,
    first_row_idx: usize,
    row_jot_extra_em: EmUnit,
    is_eqnarray_env: bool,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    rows_out: &mut Vec<TableRow>,
    row_intertexts: &mut Vec<bool>,
    h_rules: &mut Vec<StrokeKind>,
    h_runs: &mut Vec<Vec<StrokeKind>>,
    max_cols: &mut usize,
) {
    let Some(last_row_idx) = cst_node
        .children
        .iter()
        .rposition(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
    else {
        return;
    };
    if first_row_idx > last_row_idx {
        return;
    }
    let total_len = cst_node.text_len;
    let hdr_bytes: u32 = cst_node.children[..first_row_idx]
        .iter()
        .map(CstElement::text_len)
        .sum();
    let mut interior = Vec::new();
    flatten_strict_env_interior(
        &cst_node.children[first_row_idx..=last_row_idx],
        hdr_bytes,
        &mut interior,
    );
    let mut body_stream =
        TokenStream::from_items_with_end(interior, ctx.scope_abs_base.saturating_add(hdr_bytes));
    body_stream.scope_abs_base = ctx.scope_abs_base;

    let mut row_cells: Vec<SemanticItem> = Vec::new();
    let build_cell = |mut items: Vec<SemanticItem>,
                      col_idx: usize,
                      ctx: &mut LowerCtx<'_, '_>|
     -> (SemanticItem, bool) {
        let was_empty = items.is_empty();
        for it in &mut items {
            *it = clamp_item_span(it.clone(), total_len);
        }
        let (cell_rel, cell_len) = match (items.first(), items.last()) {
            (Some(f), Some(l)) => {
                let start = f.rel_src_start;
                let end = l
                    .rel_src_start
                    .saturating_add(l.src_len)
                    .max(start)
                    .min(total_len);
                (start, end.saturating_sub(start))
            }
            _ => (0, 0),
        };
        for it in &mut items {
            let rel_in_cell = it.rel_src_start.saturating_sub(cell_rel);
            let clamped_len = it.src_len.min(cell_len.saturating_sub(rel_in_cell));
            *it = super::rebase_item_span(it.clone(), rel_in_cell, clamped_len);
        }
        if was_empty {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            items.push(SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
            });
        } else if is_eqnarray_env && col_idx == 1 {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            items.insert(
                0,
                SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::StyleChange {
                            style: Some(MathLevel::Inline),
                            cramped: Some(false),
                            scale_factor: None,
                            ink: None,
                            non_script: false,
                        },
                    )),
                },
            );
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        let node = Arc::new(SemanticNode::new(
            cell_len,
            SemanticKind::Row {
                items: items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        (
            SemanticItem {
                rel_src_start: cell_rel,
                src_len: cell_len,
                node,
            },
            was_empty,
        )
    };

    loop {
        let col_idx = row_cells.len();
        let (cell_items, stop, _) =
            lower_stream_until_scoped(&mut body_stream, mode, ctx, StopCond::TableCell, true).await;
        match stop {
            StopReason::HLine { kind, .. } if row_cells.is_empty() && cell_items.is_empty() => {
                if let Some(slot) = h_rules.last_mut() {
                    *slot = kind;
                }
                if let Some(run_slot) = h_runs.last_mut() {
                    run_slot.push(kind);
                }
            }
            StopReason::HLine { .. } => {}
            StopReason::CellSep { .. } => {
                let (built, _) = build_cell(cell_items, col_idx, ctx);
                row_cells.push(built);
            }
            StopReason::RowBreak { extra_space, .. } => {
                let (built, _) = build_cell(cell_items, col_idx, ctx);
                row_cells.push(built);
                let mut ex = extra_space.unwrap_or(SemDim::ZERO);
                if row_jot_extra_em != 0 {
                    ex.value = ex.value.saturating_add(row_jot_extra_em);
                }
                *max_cols = (*max_cols).max(row_cells.len());
                let bgs = vec![PaintToken::Inherit; row_cells.len()];
                row_intertexts.push(false);
                rows_out.push(TableRow {
                    cells: std::mem::take(&mut row_cells).into(),
                    extra_space: ex,
                    row_surface: PaintToken::Inherit,
                    cell_surfaces: bgs.into(),
                    col0_placement: None,
                });
                h_rules.push(StrokeKind::None);
                h_runs.push(Vec::new());
            }
            _ => {
                let (built, was_empty) = build_cell(cell_items, col_idx, ctx);
                let is_trailing_empty = !rows_out.is_empty() && row_cells.is_empty() && was_empty;
                if !is_trailing_empty {
                    row_cells.push(built);
                    *max_cols = (*max_cols).max(row_cells.len());
                    let bgs = vec![PaintToken::Inherit; row_cells.len()];
                    row_intertexts.push(false);
                    rows_out.push(TableRow {
                        cells: std::mem::take(&mut row_cells).into(),
                        extra_space: SemDim::ZERO,
                        row_surface: PaintToken::Inherit,
                        cell_surfaces: bgs.into(),
                        col0_placement: None,
                    });
                    h_rules.push(StrokeKind::None);
                    h_runs.push(Vec::new());
                }
                break;
            }
        }
    }
}

async fn lower_table_row_cells(
    row_cst: &CstNode,
    row_rel_offset: u32,
    mode: ScopeMode,
    second_col_is_text: bool,
    col_meta: &[UserColMeta],
    ctx: &mut LowerCtx<'_, '_>,
) -> (
    Vec<SemanticItem>,
    Vec<PaintToken>,
    Vec<StrokeKind>,
    PaintToken,
    StrokeKind,
    Option<ColPlacement>,
    bool,
) {
    let mut cells = Vec::new();
    let mut cell_bgs = Vec::new();
    let mut lead_rules = Vec::new();
    let mut trail_rule = StrokeKind::None;
    let mut row_bg = PaintToken::Inherit;
    let mut row_shove = None;
    let mut is_intertext = false;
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
            let (strip_elems, rules_found, bg_found, cell_bg_found, shove_found) =
                scan_cell_directives(&cell_cst.children, col_idx == 0, ctx, cur_off);
            if !rules_found.is_empty() {
                lead_rules.extend(rules_found);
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

            // Check `\intertext{...}` / `\shortintertext{...}` at start of col 0!
            if col_idx == 0 {
                let mut non_ws = start_el;
                while non_ws < end_el && is_ws_tok(&cell_cst.children[non_ws]) {
                    non_ws += 1;
                }
                if non_ws < end_el
                    && cell_cst.children[non_ws].as_token().is_some_and(|t| {
                        t.kind() == TokenKind::ControlWord
                            && matches!(
                                t.as_str().trim_start_matches('\\').trim(),
                                "intertext" | "shortintertext"
                            )
                    })
                {
                    let mut after_kw = non_ws + 1;
                    while after_kw < end_el && is_ws_tok(&cell_cst.children[after_kw]) {
                        after_kw += 1;
                    }
                    if let Some(b_node) = cell_cst
                        .children
                        .get(after_kw)
                        .and_then(CstElement::as_node)
                        .filter(|n| n.kind == NodeKind::BraceScope)
                    {
                        is_intertext = true;
                        let skip_bytes: u32 = cell_cst.children[..after_kw]
                            .iter()
                            .map(CstElement::text_len)
                            .sum();
                        let inner_elems = if b_node.children.len() >= 2 {
                            &b_node.children[1..b_node.children.len() - 1]
                        } else {
                            &[][..]
                        };
                        let inner_len: u32 = inner_elems.iter().map(CstElement::text_len).sum();
                        let inner_cst =
                            Arc::new(CstNode::new(NodeKind::EnvCell, inner_elems.to_vec().into()));
                        let t_mode = ScopeMode {
                            in_text: true,
                            font: FontChoice::Roman,
                            bold_mode: false,
                        };
                        let calls = ctx.calls.clone();
                        let it_out = lower_scope_cached(
                            &calls,
                            &inner_cst,
                            ctx.scope_abs_base.saturating_add(cur_off + skip_bytes + 1),
                            t_mode,
                            ctx.env,
                            ctx.cache,
                            ctx.counts,
                            ctx.budget,
                            ctx.depth + 1,
                            false,
                        )
                        .await;
                        ctx.merge_child_scope(&it_out);
                        cells.push(SemanticItem {
                            rel_src_start: cur_off.saturating_add(skip_bytes + 1),
                            src_len: inner_len,
                            node: it_out.node,
                        });
                        break;
                    }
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
                    let calls = ctx.calls.clone();
                    let b_out = lower_scope_cached(
                        &calls,
                        &b_cst,
                        ctx.scope_abs_base.saturating_add(cur_off + skip_before),
                        cell_mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.budget,
                        ctx.depth + 1,
                        false,
                    )
                    .await;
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
                    let calls = ctx.calls.clone();
                    let a_out = lower_scope_cached(
                        &calls,
                        &a_cst,
                        ctx.scope_abs_base.saturating_add(right_start_off),
                        cell_mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.budget,
                        ctx.depth + 1,
                        false,
                    )
                    .await;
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
                let calls = ctx.calls.clone();
                let cell_out = lower_scope_cached(
                    &calls,
                    &syn_cst,
                    0,
                    cell_mode,
                    ctx.env,
                    ctx.cache,
                    ctx.counts,
                    ctx.budget,
                    ctx.depth + 1,
                    true,
                )
                .await;
                let cell_rel_start = cur_off.saturating_add(skip_bytes);
                merge_synthetic_scope_deps(ctx, &cell_out, cell_rel_start, span_map);
                let remapped = remap_synthetic_node_with_map(
                    &calls,
                    &cell_out.node,
                    0,
                    pre_len,
                    rem_bytes,
                    span_map,
                );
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
                    let calls = ctx.calls.clone();
                    let cell_out = lower_scope_cached(
                        &calls,
                        &rem_cell,
                        cell_abs,
                        cell_mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.budget,
                        ctx.depth + 1,
                        false,
                    )
                    .await;
                    ctx.merge_child_scope(&cell_out);
                    cells.push(SemanticItem {
                        rel_src_start: cur_off.saturating_add(skip_bytes),
                        src_len: rem_bytes,
                        node: cell_out.node,
                    });
                }
            } else {
                let calls = ctx.calls.clone();
                let cell_out = lower_scope_cached(
                    &calls,
                    cell_cst,
                    ctx.scope_abs_base.saturating_add(cur_off),
                    cell_mode,
                    ctx.env,
                    ctx.cache,
                    ctx.counts,
                    ctx.budget,
                    ctx.depth + 1,
                    false,
                )
                .await;
                ctx.merge_child_scope(&cell_out);
                cells.push(SemanticItem {
                    rel_src_start: cur_off,
                    src_len: c_len,
                    node: cell_out.node,
                });
            }

            // Expand `\hdotsfor[spread]{columns}` into `columns - 1` spanned empty cells!
            let spanned_extra = cells.last().and_then(|last_c| match &last_c.node.kind {
                SemanticKind::DotsFor { columns, .. } => Some(*columns),
                SemanticKind::Row { items, .. } if items.len() == 1 => match &items[0].node.kind {
                    SemanticKind::DotsFor { columns, .. } => Some(*columns),
                    _ => None,
                },
                _ => None,
            });
            if let Some(cols_spanned) = spanned_extra
                && cols_spanned > 1
            {
                let extra = (cols_spanned - 1).min(MAX_ARRAY_PREAMBLE_COLS as u32) as usize;
                for _ in 0..extra {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    cells.push(SemanticItem {
                        rel_src_start: cur_off.saturating_add(c_len),
                        src_len: 0,
                        node: Arc::new(SemanticNode::new(
                            0,
                            SemanticKind::Row {
                                items: Arc::from(&[][..]),
                                is_brace_scope: false,
                                edit_zone: false,
                            },
                        )),
                    });
                    cell_bgs.push(PaintToken::Inherit);
                }
            } else if let Some(m) = meta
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
    (
        cells,
        cell_bgs,
        lead_rules,
        row_bg,
        trail_rule,
        row_shove,
        is_intertext,
    )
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
    Vec<StrokeKind>,
    PaintToken,
    PaintToken,
    Option<ColPlacement>,
) {
    let mut i = 0usize;
    let mut rules = Vec::new();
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
                        rules.push(StrokeKind::Solid);
                        i += 1;
                        continue;
                    }
                    "\\hdashline" if is_col0 => {
                        rules.push(StrokeKind::Dashed);
                        i += 1;
                        continue;
                    }
                    "\\cline" if is_col0 => {
                        rules.push(StrokeKind::Solid);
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

    (i, rules, row_bg, cell_bg, shove)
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
const MAX_ARRAY_PREAMBLE_DEPTH: usize = 64;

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
        double_rule_gap: bool,
    },
}

fn push_preamble_vrule(
    v_rules: &mut Vec<StrokeKind>,
    slots: &mut Vec<RawPreambleSlot>,
    max_slots: usize,
    exceeded: &mut bool,
    kind: StrokeKind,
) {
    if kind == StrokeKind::None {
        return;
    }
    if let Some(last_v) = v_rules.last_mut() {
        if *last_v == StrokeKind::None {
            *last_v = kind;
        } else if slots.len() < max_slots {
            slots.push(RawPreambleSlot::ExtraCol {
                src: String::new(),
                rel_start: 0,
                src_len: 0,
                span_is_1to1: false,
                unspaced: false,
                double_rule_gap: true,
            });
            v_rules.push(kind);
        } else {
            *exceeded = true;
        }
    }
}

fn parse_array_preamble(
    preamble: &str,
    pre_inner_off: u32,
    ctx: &mut LowerCtx<'_, '_>,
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
        ctx,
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
    ctx: &mut LowerCtx<'_, '_>,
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
                push_preamble_vrule(
                    &mut v_rules,
                    &mut slots,
                    max_slots,
                    exceeded,
                    StrokeKind::Solid,
                );
                pos += 1;
            }
            ':' => {
                push_preamble_vrule(
                    &mut v_rules,
                    &mut slots,
                    max_slots,
                    exceeded,
                    StrokeKind::Dashed,
                );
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
                    double_rule_gap: false,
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
                    ctx,
                );
                if sub_slots.is_empty() {
                    if let Some(&first_v) = sub_v.first()
                        && first_v != StrokeKind::None
                    {
                        for _ in 0..rep {
                            push_preamble_vrule(
                                &mut v_rules,
                                &mut slots,
                                max_slots,
                                exceeded,
                                first_v,
                            );
                        }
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
                    if let Some(&first_v) = sub_v.first() {
                        push_preamble_vrule(&mut v_rules, &mut slots, max_slots, exceeded, first_v);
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
                            RawPreambleSlot::ExtraCol {
                                src,
                                unspaced,
                                double_rule_gap,
                                ..
                            } => {
                                slots.push(RawPreambleSlot::ExtraCol {
                                    src: src.clone(),
                                    rel_start: star_rel_start,
                                    src_len: star_src_len,
                                    span_is_1to1: false,
                                    unspaced: *unspaced,
                                    double_rule_gap: *double_rule_gap,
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
                        ctx,
                    );
                    if let Some(&first_v) = sub_v.first() {
                        push_preamble_vrule(&mut v_rules, &mut slots, max_slots, exceeded, first_v);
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
                if !ch.is_whitespace()
                    && let Some(mac) = ctx.probe_macro(&format!("@coltype@{ch}"))
                {
                    let mut col_args: [String; 9] = Default::default();
                    for p in 0..mac.num_params.min(9) {
                        let (a_str, _, _, _) =
                            read_preamble_arg(preamble, &mut pos, pre_inner_off, depth);
                        col_args[usize::from(p)] = a_str;
                    }
                    let mut expanded_pre = String::new();
                    let mut ti = 0usize;
                    while ti < mac.body.len() {
                        let ts = mac.body[ti].as_str();
                        if ts == "#"
                            && let Some(next_t) = mac.body.get(ti + 1)
                            && let Some(d) = next_t.as_str().chars().next()
                            && ('1'..='9').contains(&d)
                        {
                            let slot = (d as usize) - ('1' as usize);
                            expanded_pre.push_str(&col_args[slot]);
                            ti += 2;
                            continue;
                        }
                        expanded_pre.push_str(ts);
                        ti += 1;
                    }
                    let remaining = max_slots.saturating_sub(slots.len());
                    let (mut sub_slots, sub_v) = parse_array_preamble_bounded(
                        &expanded_pre,
                        pre_inner_off,
                        remaining,
                        user_cols,
                        exceeded,
                        depth + 1,
                        ctx,
                    );
                    if !pending_pre.is_empty()
                        && let Some(RawPreambleSlot::UserCol { pre_decl, .. }) = sub_slots
                            .iter_mut()
                            .find(|s| matches!(s, RawPreambleSlot::UserCol { .. }))
                    {
                        let outer_pre = std::mem::take(&mut pending_pre);
                        *pre_decl = format!("{outer_pre}{pre_decl}");
                    }
                    if let Some(&first_v) = sub_v.first() {
                        push_preamble_vrule(&mut v_rules, &mut slots, max_slots, exceeded, first_v);
                    }
                    for (si, s_slot) in sub_slots.into_iter().enumerate() {
                        slots.push(s_slot);
                        v_rules.push(*sub_v.get(si + 1).unwrap_or(&StrokeKind::None));
                    }
                }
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

// ============================================================================
// Strict Mode (`compile_cst_strict` / `RenderEngine`) Environment Lowering
// ============================================================================

const STRICT_MAX_COLUMNS: usize = 10_000;
const STRICT_MAX_TEMPLATE: usize = 1 << 20;

#[inline]
fn strict_offset(ctx: &LowerCtx<'_, '_>, abs_off: u32) -> usize {
    if let Some(s) = ctx.strict.as_ref() {
        if let Some(fb) = s.fallback_err_offset {
            return fb.min(s.source_len);
        }
        return (abs_off as usize).min(s.source_len);
    }
    abs_off as usize
}

#[inline]
fn clamp_item_span(item: SemanticItem, max_len: u32) -> SemanticItem {
    if item.rel_src_start.saturating_add(item.src_len) <= max_len
        && item.node.src_len == item.src_len
    {
        return item;
    }
    let c_start = item.rel_src_start.min(max_len);
    let c_len = item.src_len.min(max_len.saturating_sub(c_start));
    super::rebase_item_span(item, c_start, c_len)
}

fn empty_strict_node(src_len: u32, ctx: &mut LowerCtx<'_, '_>) -> Arc<SemanticNode> {
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Arc::new(SemanticNode::new(
        src_len,
        SemanticKind::Row {
            items: Arc::from(&[][..]),
            is_brace_scope: false,
            edit_zone: false,
        },
    ))
}

fn make_zero_span_empty_ord(ctx: &mut LowerCtx<'_, '_>) -> SemanticItem {
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::Row {
                items: Arc::from(&[][..]),
                is_brace_scope: true,
                edit_zone: false,
            },
        )),
    }
}

fn default_tag_form_fallback(ctx: &mut LowerCtx<'_, '_>) -> TagFormSpec {
    let mk_sym = |ch: char, cls: SemAtomClass, ctx: &mut LowerCtx<'_, '_>| -> SemanticItem {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Sym {
                    raw_ch: ch,
                    styled_ch: ch,
                    font: FontChoice::Roman,
                    bold_mode: false,
                    in_text: true,
                    class: cls,
                },
            )),
        }
    };
    TagFormSpec {
        left_source: "(".into(),
        left: mk_sym('(', SemAtomClass::Open, ctx),
        right_source: ")".into(),
        right: mk_sym(')', SemAtomClass::Close, ctx),
        format: String::new(),
    }
}

fn current_strict_tag_form(ctx: &mut LowerCtx<'_, '_>) -> TagFormSpec {
    if let Some(eng) = ctx.engine.as_ref() {
        eng.current_tag_form()
    } else {
        default_tag_form_fallback(ctx)
    }
}

fn flatten_strict_env_interior(elems: &[CstElement], base_rel: u32, out: &mut Vec<StreamItem>) {
    let mut stack: Vec<(&[CstElement], usize, u32)> = vec![(elems, 0, base_rel)];
    while let Some((slice, idx, cur)) = stack.last_mut() {
        if *idx >= slice.len() {
            stack.pop();
            continue;
        }
        let el = &slice[*idx];
        let start = *cur;
        let len = el.text_len();
        *cur = start.saturating_add(len);
        *idx += 1;
        match el {
            CstElement::Node(n)
                if matches!(
                    n.kind,
                    NodeKind::EnvRow
                        | NodeKind::EnvCell
                        | NodeKind::CmdScope
                        | NodeKind::MalformedScope
                ) =>
            {
                stack.push((&n.children, 0, start));
            }
            _ => out.push(StreamItem::Cst {
                elem: el.clone(),
                rel_start: start,
                src_len: len,
            }),
        }
    }
}

fn extract_strict_env_interior(
    cst_node: &CstNode,
    scope_abs_base: u32,
) -> Option<(String, u32, TokenStream, u32, u32)> {
    let elems = &cst_node.children;
    let first = elems.first()?.as_token()?;
    if first.kind() != TokenKind::ControlWord || first.as_str() != "\\begin" {
        return None;
    }
    let mut hdr_bytes = first.text_len();
    let mut j = 1usize;
    while j < elems.len() {
        let tok = elems[j].as_token()?;
        if matches!(tok.kind(), TokenKind::Whitespace | TokenKind::Comment) {
            hdr_bytes = hdr_bytes.saturating_add(tok.text_len());
            j += 1;
        } else {
            break;
        }
    }
    let open_tok = elems.get(j)?.as_token()?;
    if open_tok.kind() != TokenKind::OpenBrace {
        return None;
    }
    hdr_bytes = hdr_bytes.saturating_add(open_tok.text_len());
    j += 1;
    let mut name = String::new();
    let mut hdr_end_idx = None;
    while j < elems.len() {
        match &elems[j] {
            CstElement::Token(tok) => {
                hdr_bytes = hdr_bytes.saturating_add(tok.text_len());
                if tok.kind() == TokenKind::CloseBrace {
                    hdr_end_idx = Some(j + 1);
                    break;
                }
                name.push_str(tok.as_str());
            }
            CstElement::Node(n) => {
                hdr_bytes = hdr_bytes.saturating_add(n.text_len);
                name.push_str(&n.reconstruct_text());
            }
        }
        j += 1;
    }
    let hdr_elem_idx = hdr_end_idx?;
    let env_name = name.trim().to_owned();

    // Locate the closing `\end{env_name}` tokens at the tail of `cst_node.children`.
    let mut end_elem_idx = elems.len();
    for k in (hdr_elem_idx..elems.len()).rev() {
        if elems[k]
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::ControlWord && t.as_str() == "\\end")
        {
            end_elem_idx = k;
            break;
        }
    }

    let mut interior = Vec::new();
    if hdr_elem_idx < end_elem_idx {
        flatten_strict_env_interior(&elems[hdr_elem_idx..end_elem_idx], hdr_bytes, &mut interior);
    }
    let hdr_abs_end = scope_abs_base.saturating_add(hdr_bytes);
    let end_abs_end = scope_abs_base.saturating_add(cst_node.text_len);
    let mut body_stream = TokenStream::from_items_with_end(interior, hdr_abs_end);
    body_stream.scope_abs_base = scope_abs_base;
    Some((env_name, hdr_bytes, body_stream, hdr_abs_end, end_abs_end))
}

async fn lower_env_scope_strict_body(
    cst_node: &CstNode,
    owner_pkg: &'static str,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    if let Some(s) = ctx.strict.as_deref_mut() {
        s.tag_scope.produced_equation_node = false;
    }
    if ctx.depth >= super::MAX_NESTING {
        let end_off = strict_offset(ctx, ctx.scope_abs_base.saturating_add(cst_node.text_len));
        ctx.strict_err_at(
            "MaxMacroSub1",
            "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
            end_off,
        );
        return empty_strict_node(cst_node.text_len, ctx);
    }

    let raw_name = cst_node.env_name().unwrap_or_default();
    if raw_name == "prooftree" {
        return super::extra_pkgs::lower_prooftree_env_body(cst_node, mode, ctx).await;
    }
    if raw_name == "CD" {
        return super::extra_pkgs::lower_cd_env_body(cst_node, mode, ctx).await;
    }
    if raw_name == "bordermatrix" {
        return lower_grid_env(cst_node, &raw_name, mode, ctx).await;
    }

    let Some((env_name, hdr_bytes, body_stream, hdr_abs_end, end_abs_end)) =
        extract_strict_env_interior(cst_node, ctx.scope_abs_base)
    else {
        return empty_strict_node(cst_node.text_len, ctx);
    };

    if env_name == "empheq" {
        return lower_strict_empheq_env(
            owner_pkg,
            cst_node.text_len,
            hdr_bytes,
            hdr_abs_end,
            end_abs_end,
            body_stream,
            mode,
            ctx,
        )
        .await;
    }

    lower_strict_named_env(
        &env_name,
        owner_pkg,
        cst_node.text_len,
        hdr_bytes,
        hdr_abs_end,
        end_abs_end,
        body_stream,
        mode,
        ctx,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn lower_strict_named_env(
    env_name: &str,
    owner_pkg: &'static str,
    total_len: u32,
    hdr_bytes: u32,
    hdr_abs_end: u32,
    end_abs_end: u32,
    mut body_stream: TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    let _ = owner_pkg;
    match env_name {
        "math" => {
            ctx.depth += 1;
            let saved = ctx.strict.as_deref_mut().map(|s| {
                let ps = s.current_size_scale;
                let po = s.operator_letters;
                let pb = std::mem::replace(
                    &mut s.enclosing_boundary,
                    EnclosingBoundary::EndEnv {
                        name: "math".into(),
                        end_off: end_abs_end,
                    },
                );
                (ps, po, pb)
            });
            let mut items =
                lower_stream_until_scoped(&mut body_stream, mode, ctx, StopCond::None, true)
                    .await
                    .0;
            ctx.depth = ctx.depth.saturating_sub(1);
            if let (Some((ps, po, pb)), Some(s)) = (saved, ctx.strict.as_deref_mut()) {
                s.current_size_scale = ps;
                s.operator_letters = po;
                s.enclosing_boundary = pb;
                s.tag_scope.produced_equation_node = false;
            }
            if ctx.has_strict_err() {
                return empty_strict_node(total_len, ctx);
            }
            let mut out = Vec::with_capacity(items.len() + 1);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            out.push(SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::StyleChange {
                        style: Some(MathLevel::Inline),
                        cramped: Some(false),
                        scale_factor: None,
                        ink: None,
                        non_script: false,
                    },
                )),
            });
            for it in items.drain(..) {
                out.push(clamp_item_span(it, total_len));
            }
            Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: out.into(),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            ))
        }
        "equation" | "equation*" | "displaymath" => {
            let numbered = env_name == "equation";
            if !ctx.check_eqn_env(true, strict_offset(ctx, hdr_abs_end)) {
                return empty_strict_node(total_len, ctx);
            }
            ctx.depth += 1;
            let saved = ctx.strict.as_deref_mut().map(|s| {
                s.tag_scope.start_env(env_name, true, numbered);
                let ps = s.current_size_scale;
                let po = s.operator_letters;
                let pnp = std::mem::replace(&mut s.tag_scope.eqn_nestable_parent, false);
                let pns = std::mem::replace(&mut s.tag_scope.eqn_nest_start, false);
                let prs = std::mem::replace(&mut s.tag_scope.eqn_at_root_start, false);
                let pb = std::mem::replace(
                    &mut s.enclosing_boundary,
                    EnclosingBoundary::EndEnv {
                        name: env_name.to_owned(),
                        end_off: end_abs_end,
                    },
                );
                (ps, po, pnp, pns, prs, pb)
            });
            let mut items =
                lower_stream_until_scoped(&mut body_stream, mode, ctx, StopCond::None, true)
                    .await
                    .0;
            ctx.depth = ctx.depth.saturating_sub(1);
            let form = current_strict_tag_form(ctx);
            if let (Some((ps, po, pnp, pns, prs, pb)), Some(s)) = (saved, ctx.strict.as_deref_mut())
            {
                s.current_size_scale = ps;
                s.operator_letters = po;
                s.tag_scope.eqn_nestable_parent = pnp;
                s.tag_scope.eqn_nest_start = pns;
                s.tag_scope.eqn_at_root_start = prs;
                s.enclosing_boundary = pb;
                let row_tag = s.tag_scope.take_row_tag();
                s.tag_scope.end_env();
                if s.first_err.is_none() {
                    s.tag_scope.top_equation = Some(EquationEnvSpec {
                        kind: EquationKindSpec::Equation,
                        numbered,
                        sub_numbered: s.tag_scope.subequations_depth > 0,
                        tags_left: false,
                        spacing: PairSpacingSpec::Natural,
                        table: None,
                        tags: vec![row_tag],
                        tag_forms: vec![form],
                        shoves: Vec::new(),
                    });
                    s.tag_scope.produced_equation_node = true;
                }
            }
            if ctx.has_strict_err() {
                return empty_strict_node(total_len, ctx);
            }
            let mut out = Vec::with_capacity(items.len() + 1);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            out.push(SemanticItem {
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
            });
            for it in items.drain(..) {
                out.push(clamp_item_span(it, total_len));
            }
            Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: out.into(),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            ))
        }
        "subequations" => {
            ctx.depth += 1;
            let saved = ctx.strict.as_deref_mut().map(|s| {
                s.tag_scope.subequations_depth = s.tag_scope.subequations_depth.saturating_add(1);
                let ps = s.current_size_scale;
                let po = s.operator_letters;
                let pns = std::mem::replace(&mut s.tag_scope.eqn_nest_start, true);
                let pb = std::mem::replace(
                    &mut s.enclosing_boundary,
                    EnclosingBoundary::EndEnv {
                        name: "subequations".into(),
                        end_off: end_abs_end,
                    },
                );
                (ps, po, pns, pb)
            });
            let items =
                lower_stream_until_scoped(&mut body_stream, mode, ctx, StopCond::None, true)
                    .await
                    .0;
            ctx.depth = ctx.depth.saturating_sub(1);
            let mut too_many = false;
            if let (Some((ps, po, pns, pb)), Some(s)) = (saved, ctx.strict.as_deref_mut()) {
                s.tag_scope.subequations_depth = s.tag_scope.subequations_depth.saturating_sub(1);
                s.current_size_scale = ps;
                s.operator_letters = po;
                s.tag_scope.eqn_nest_start = pns;
                s.enclosing_boundary = pb;
                if s.tag_scope.produced_equation_node && items.len() > 1 {
                    too_many = true;
                }
            }
            if too_many {
                ctx.strict_err_at(
                    "EquationsNotWhole",
                    "a numbered environment must be the whole formula",
                    strict_offset(ctx, end_abs_end),
                );
                return empty_strict_node(total_len, ctx);
            }
            if ctx.has_strict_err() {
                return empty_strict_node(total_len, ctx);
            }
            let clamped: Vec<SemanticItem> = items
                .into_iter()
                .map(|it| clamp_item_span(it, total_len))
                .collect();
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: clamped.into(),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            ))
        }
        "spreadlines" => {
            let Some((dim, _)) = super::commands::read_dimen_for_cmd(
                "\\begin",
                false,
                &mut body_stream,
                ctx,
                hdr_bytes,
            ) else {
                return empty_strict_node(total_len, ctx);
            };
            ctx.depth += 1;
            let saved = ctx.strict.as_deref_mut().map(|s| {
                let sz = s.current_size_scale.max(0.01);
                let jot = if dim.unit == DimUnit::FixedEm {
                    em_to_f32(dim.value) / sz
                } else {
                    em_to_f32(dim.value)
                };
                s.tag_scope.spread_stack.push(jot);
                let ps = s.current_size_scale;
                let po = s.operator_letters;
                let pns = std::mem::replace(&mut s.tag_scope.eqn_nest_start, true);
                let pb = std::mem::replace(
                    &mut s.enclosing_boundary,
                    EnclosingBoundary::EndEnv {
                        name: "spreadlines".into(),
                        end_off: end_abs_end,
                    },
                );
                (ps, po, pns, pb)
            });
            let items =
                lower_stream_until_scoped(&mut body_stream, mode, ctx, StopCond::None, true)
                    .await
                    .0;
            ctx.depth = ctx.depth.saturating_sub(1);
            let mut single_eqn = false;
            if let (Some((ps, po, pns, pb)), Some(s)) = (saved, ctx.strict.as_deref_mut()) {
                let _ = s.tag_scope.spread_stack.pop();
                s.current_size_scale = ps;
                s.operator_letters = po;
                s.tag_scope.eqn_nest_start = pns;
                s.enclosing_boundary = pb;
                if s.tag_scope.produced_equation_node && items.len() == 1 {
                    single_eqn = true;
                } else {
                    s.tag_scope.produced_equation_node = false;
                    s.tag_scope.top_equation = None;
                }
            }
            if ctx.has_strict_err() {
                return empty_strict_node(total_len, ctx);
            }
            if single_eqn {
                return super::commands::remap_synthetic_node(&items[0].node, total_len);
            }
            let clamped: Vec<SemanticItem> = items
                .into_iter()
                .map(|it| clamp_item_span(it, total_len))
                .collect();
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: clamped.into(),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            ))
        }
        "indentalign" => {
            let cmd_label = "\\begin{indentalign}";
            let mut cur_end = hdr_bytes;
            let mut parsed_shifts: [Option<SemDim>; 3] = [None, None, None];
            for slot in &mut parsed_shifts {
                if let Some((raw_d, b_end)) =
                    super::commands::read_optional_bracket_checked(&mut body_stream, cur_end, ctx)
                {
                    cur_end = b_end;
                    if !raw_d.is_empty() {
                        match super::commands::parse_tex_dimen(raw_d.trim()) {
                            Some(d) => *slot = Some(d),
                            None => {
                                ctx.strict_err_at(
                                    "BracketMustBeDimension",
                                    format!("Bracket argument to {cmd_label} must be a dimension"),
                                    body_stream.err_offset(ctx),
                                );
                                return empty_strict_node(total_len, ctx);
                            }
                        }
                    }
                } else if ctx.has_strict_err() {
                    return empty_strict_node(total_len, ctx);
                } else {
                    break;
                }
            }
            let Some((lcr, _)) = super::commands::read_raw_arg_text_checked(
                &mut body_stream,
                cur_end,
                cmd_label,
                ctx,
            ) else {
                return empty_strict_node(total_len, ctx);
            };
            if lcr.len() > 3 || !lcr.chars().all(|c| matches!(c, 'l' | 'c' | 'r')) {
                ctx.strict_err_at(
                    "BadAlignment",
                    "Alignment must be one to three copies of l, c, or r",
                    body_stream.err_offset(ctx),
                );
                return empty_strict_node(total_len, ctx);
            }
            let mut al_vec: Vec<ColPlacement> = lcr
                .chars()
                .map(|c| match c {
                    'l' => ColPlacement::Start,
                    'r' => ColPlacement::End,
                    _ => ColPlacement::Mid,
                })
                .collect();
            if al_vec.len() == 1 {
                al_vec.push(al_vec[0]);
            }
            let a0 = al_vec.first().copied().unwrap_or(ColPlacement::Mid);
            let a1 = al_vec.get(1).copied().unwrap_or(a0);
            let a2 = al_vec.get(2).copied().unwrap_or(a1);
            let [first_s, mid_s, last_s] = parsed_shifts;
            let s1 = mid_s.or(first_s).unwrap_or(SemDim::ZERO);
            let s0 = first_s.unwrap_or(s1);
            let s2 = last_s.unwrap_or(s1);

            ctx.depth += 1;
            let saved = ctx.strict.as_deref_mut().map(|s| {
                let ps = s.current_size_scale;
                let po = s.operator_letters;
                let pb = std::mem::replace(
                    &mut s.enclosing_boundary,
                    EnclosingBoundary::EndEnv {
                        name: "indentalign".into(),
                        end_off: end_abs_end,
                    },
                );
                (ps, po, pb)
            });
            let items =
                lower_stream_until_scoped(&mut body_stream, mode, ctx, StopCond::None, true)
                    .await
                    .0;
            ctx.depth = ctx.depth.saturating_sub(1);
            if let (Some((ps, po, pb)), Some(s)) = (saved, ctx.strict.as_deref_mut()) {
                s.current_size_scale = ps;
                s.operator_letters = po;
                s.enclosing_boundary = pb;
                s.tag_scope.produced_equation_node = false;
            }
            if ctx.has_strict_err() {
                return empty_strict_node(total_len, ctx);
            }
            let clamped: Vec<SemanticItem> = items
                .into_iter()
                .map(|it| clamp_item_span(it, total_len))
                .collect();
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            let inner_row = Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: clamped.into(),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            ));
            Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::IndentAlign {
                    body: SemanticItem {
                        rel_src_start: 0,
                        src_len: total_len,
                        node: inner_row,
                    },
                    aligns: [a0, a1, a2],
                    shifts: [s0, s1, s2],
                },
            ))
        }
        _ => {
            lower_strict_grid_env(
                env_name,
                total_len,
                hdr_bytes,
                hdr_abs_end,
                end_abs_end,
                body_stream,
                mode,
                ctx,
            )
            .await
        }
    }
}

fn parse_empheq_keyval_value(
    s: &str,
    stop: &[char],
    drop_brace: bool,
) -> Result<(String, Option<char>, String), &'static str> {
    let mut braces = 0usize;
    let mut start = 0usize;
    let mut count_braces = true;
    let strip_outer = |raw: &str, cnt: usize| -> String {
        if cnt == 0 {
            let trimmed_start = raw.trim_start();
            // Preserve trailing control-space `\ ` while trimming trailing unescaped spaces!
            let bytes = trimmed_start.as_bytes();
            let mut end = bytes.len();
            while end > 0 && bytes[end - 1].is_ascii_whitespace() {
                // Check if preceded by an odd run of backslashes (escaped space `\ `)
                let mut bs = 0usize;
                let mut k = end - 1;
                while k > 0 && bytes[k - 1] == b'\\' {
                    bs += 1;
                    k -= 1;
                }
                if bs % 2 == 1 {
                    break;
                }
                end -= 1;
            }
            return trimmed_start[..end].to_owned();
        }
        let mut cur = raw.to_owned();
        for _ in 0..cnt {
            let t = cur.trim();
            if t.len() >= 2 && t.starts_with('{') && t.ends_with('}') {
                cur = t[1..t.len() - 1].to_owned();
            } else {
                break;
            }
        }
        cur
    };

    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                let _ = chars.next();
                start = start.min(braces);
                count_braces = false;
            }
            ' ' | '\t' | '\r' | '\n' => {}
            '{' => {
                if count_braces {
                    start += 1;
                } else {
                    start = start.min(braces);
                }
                braces += 1;
            }
            '}' => {
                if braces == 0 {
                    return Err("ExtraCloseMissingOpen");
                }
                braces -= 1;
                count_braces = false;
            }
            other => {
                if braces == 0 && stop.contains(&other) {
                    let val = strip_outer(&s[..i], start);
                    return Ok((val, Some(other), s[i + other.len_utf8()..].to_owned()));
                }
                if start > braces {
                    start = braces;
                }
                count_braces = false;
            }
        }
    }
    if braces > 0 {
        return Err("ExtraOpenMissingClose");
    }
    if drop_brace && start > 0 {
        Ok((String::new(), None, strip_outer(s, 1)))
    } else {
        Ok((strip_outer(s, start), None, String::new()))
    }
}

fn parse_empheq_options(
    opts_raw: &str,
    err_off: usize,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<[Option<String>; 2]> {
    let mut sides: [Option<String>; 2] = [None, None];
    let mut rest = opts_raw.to_owned();
    let mut drop_brace = true;
    while !rest.is_empty() {
        let (key, sep, after) = match parse_empheq_keyval_value(&rest, &['=', ','], drop_brace) {
            Ok(v) => v,
            Err("ExtraCloseMissingOpen") => {
                ctx.strict_err_at(
                    "ExtraCloseMissingOpen",
                    "Extra close brace or missing open brace",
                    err_off,
                );
                return None;
            }
            Err(_) => {
                ctx.strict_err_at(
                    "ExtraOpenMissingClose",
                    "Extra open brace or missing close brace",
                    err_off,
                );
                return None;
            }
        };
        rest = after;
        drop_brace = false;
        let val = if sep == Some('=') {
            match parse_empheq_keyval_value(&rest, &[','], false) {
                Ok((v, _, after_v)) => {
                    rest = after_v;
                    v
                }
                Err("ExtraCloseMissingOpen") => {
                    ctx.strict_err_at(
                        "ExtraCloseMissingOpen",
                        "Extra close brace or missing open brace",
                        err_off,
                    );
                    return None;
                }
                Err(_) => {
                    ctx.strict_err_at(
                        "ExtraOpenMissingClose",
                        "Extra open brace or missing close brace",
                        err_off,
                    );
                    return None;
                }
            }
        } else if !key.is_empty() {
            "true".to_owned()
        } else {
            continue;
        };

        if key != "left" && key != "right" {
            ctx.strict_err_at("InvalidOption", format!("Invalid option: {key}"), err_off);
            return None;
        }
        sides[usize::from(key == "right")] = Some(val);
    }
    Some(sides)
}

async fn lower_strict_math_snippet(
    tex: &str,
    err_off: usize,
    ctx: &mut LowerCtx<'_, '_>,
) -> Vec<SemanticItem> {
    if tex.trim().is_empty() {
        return Vec::new();
    }
    let toks = lex_tokens(tex);
    let mut sub_stream =
        TokenStream::from_expanded_tokens_with_origin(&toks, 0, 0, err_off as u32, err_off as u32);
    ctx.depth += 1;
    let saved = ctx.strict.as_deref_mut().map(|s| {
        let ps = s.current_size_scale;
        let po = s.operator_letters;
        let pi = std::mem::replace(&mut s.is_inner, true);
        let pb = std::mem::replace(&mut s.enclosing_boundary, EnclosingBoundary::Stop);
        let pfb = s.fallback_err_offset.replace(err_off);
        (ps, po, pi, pb, pfb)
    });
    let mut items = lower_stream_until_scoped(
        &mut sub_stream,
        ScopeMode::default(),
        ctx,
        StopCond::None,
        true,
    )
    .await
    .0;
    ctx.depth = ctx.depth.saturating_sub(1);
    if let (Some((ps, po, pi, pb, pfb)), Some(s)) = (saved, ctx.strict.as_deref_mut()) {
        s.current_size_scale = ps;
        s.operator_letters = po;
        s.is_inner = pi;
        s.enclosing_boundary = pb;
        s.fallback_err_offset = pfb;
    }
    for it in &mut items {
        *it = super::rebase_item_span(it.clone(), 0, 0);
    }
    items
}

#[allow(clippy::too_many_arguments)]
async fn lower_strict_empheq_env(
    owner_pkg: &'static str,
    total_len: u32,
    hdr_bytes: u32,
    hdr_abs_end: u32,
    end_abs_end: u32,
    mut body_stream: TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    if !ctx.check_eqn_env(true, strict_offset(ctx, hdr_abs_end)) {
        return empty_strict_node(total_len, ctx);
    }
    let cmd_label = "\\begin{empheq}";
    let mut cur_end = hdr_bytes;
    let opts_opt = super::commands::read_optional_bracket_checked(&mut body_stream, cur_end, ctx);
    if ctx.has_strict_err() {
        return empty_strict_node(total_len, ctx);
    }
    let opts_err_off = body_stream.err_offset(ctx);
    if let Some((_, b_end)) = &opts_opt {
        cur_end = *b_end;
    }
    let Some((arg_str, arg_end)) =
        super::commands::read_raw_arg_text_checked(&mut body_stream, cur_end, cmd_label, ctx)
    else {
        return empty_strict_node(total_len, ctx);
    };
    let arg_err_off = body_stream.err_offset(ctx);
    let mut split_eq = arg_str.split('=');
    let inner_env = split_eq.next().unwrap_or("").to_owned();
    let inner_n = split_eq.next().map(str::to_owned);

    let base_inner = inner_env.strip_suffix('*').unwrap_or(&inner_env);
    let allowed = matches!(
        base_inner,
        "equation" | "align" | "gather" | "flalign" | "alignat" | "multline"
    );
    if !allowed {
        ctx.strict_err_at(
            "EmpheqInvalidEnv",
            format!("Invalid environment \"{inner_env}\" for empheq"),
            arg_err_off,
        );
        return empty_strict_node(total_len, ctx);
    }

    let mut side_tex: [Option<String>; 2] = [None, None];
    if let Some((opts_str, _)) = opts_opt.filter(|(s, _)| !s.is_empty()) {
        let Some(parsed_sides) = parse_empheq_options(&opts_str, opts_err_off, ctx) else {
            return empty_strict_node(total_len, ctx);
        };
        side_tex = parsed_sides;
    }

    if let Some(n_str) = inner_n.filter(|s| !s.is_empty()) {
        let n_toks = lex_tokens(&format!("{{{n_str}}}"));
        let origin_off = ctx.scope_abs_base.saturating_add(arg_end);
        body_stream.push_expanded_tokens_with_origin(&n_toks, arg_end, 0, origin_off, origin_off);
    }

    let saved_empheq = ctx.strict.as_deref_mut().map(|s| {
        let pe = std::mem::replace(&mut s.tag_scope.in_empheq, true);
        let pns = std::mem::replace(&mut s.tag_scope.eqn_nest_start, true);
        (pe, pns)
    });

    let mut inner_node = lower_strict_named_env(
        &inner_env,
        owner_pkg,
        total_len,
        arg_end,
        ctx.scope_abs_base.saturating_add(arg_end),
        end_abs_end,
        body_stream,
        mode,
        ctx,
    )
    .await;

    if let (Some((pe, pns)), Some(s)) = (saved_empheq, ctx.strict.as_deref_mut()) {
        s.tag_scope.in_empheq = pe;
        s.tag_scope.eqn_nest_start = pns;
    }
    if ctx.has_strict_err() {
        return empty_strict_node(total_len, ctx);
    }

    if side_tex[0].is_some() || side_tex[1].is_some() {
        let side_err_off = strict_offset(ctx, end_abs_end);
        let mut left_items = match &side_tex[0] {
            Some(src) => lower_strict_math_snippet(src, side_err_off, ctx).await,
            None => Vec::new(),
        };
        if ctx.has_strict_err() {
            return empty_strict_node(total_len, ctx);
        }
        let mut right_items = match &side_tex[1] {
            Some(src) => lower_strict_math_snippet(src, side_err_off, ctx).await,
            None => Vec::new(),
        };
        if ctx.has_strict_err() {
            return empty_strict_node(total_len, ctx);
        }

        if !left_items.is_empty() {
            left_items.push(make_zero_span_empty_ord(ctx));
        }
        if !right_items.is_empty() {
            right_items.insert(0, make_zero_span_empty_ord(ctx));
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
        let left_side = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Row {
                    items: left_items.into(),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            )),
        };
        let right_side = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Row {
                    items: right_items.into(),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            )),
        };
        let sides_box = Box::new([left_side, right_side]);

        if let Some(s) = ctx.strict.as_deref_mut()
            && let Some(eq) = s.tag_scope.top_equation.as_mut()
            && let Some(tbl) = eq.table.as_mut()
        {
            tbl.sides = Some(sides_box.clone());
        }

        match &inner_node.kind {
            SemanticKind::Table(existing_tbl) => {
                let mut cloned = (**existing_tbl).clone();
                cloned.sides = Some(sides_box);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                inner_node = Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Table(Box::new(cloned)),
                ));
            }
            _ => {
                // `empheq` around `equation` / `equation*`: wrap the equation body into a 1x1 `TableSpec` with `sides`!
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                let cell_item = SemanticItem {
                    rel_src_start: 0,
                    src_len: total_len,
                    node: inner_node,
                };
                let one_row = TableRow {
                    cells: Arc::from([cell_item]),
                    extra_space: SemDim::ZERO,
                    row_surface: PaintToken::Inherit,
                    cell_surfaces: Arc::from([PaintToken::Inherit]),
                    col0_placement: None,
                };
                let wrapper_spec = TableSpec {
                    env_name: "empheq".into(),
                    rows: Arc::from([one_row]),
                    cols: Arc::from([ColSpec {
                        align: ColPlacement::Mid,
                        gap_after: SemDim::ZERO,
                    }]),
                    array_slots: None,
                    cell_style: Some(MathLevel::Disp),
                    cell_cramped: false,
                    anchor: VertAnchor::Axis,
                    open_delim: None,
                    close_delim: None,
                    row_baseline_em: 0,
                    row_line_gap_em: 0,
                    strut_ascent_em: 0,
                    strut_descent_em: 0,
                    edge_pad_em: 0,
                    min_width: None,
                    col_surfaces: Arc::from([]),
                    h_rules: Arc::from([StrokeKind::None, StrokeKind::None]),
                    h_rule_runs: None,
                    v_rules: Arc::from([StrokeKind::None, StrokeKind::None]),
                    is_pair_alignment: false,
                    mathstrut: false,
                    intertexts: Arc::from([]),
                    sides: Some(sides_box),
                };
                inner_node = Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Table(Box::new(wrapper_spec)),
                ));
            }
        }
    }

    inner_node
}

// ----------------------------------------------------------------------------
// Strict `ColumnParser` (`array`, `darray`, `subarray`, `crampedsubarray`)
// ----------------------------------------------------------------------------

struct StrictColParseState {
    template: String,
    i: usize,
    cur_c: char,
    slots: Vec<RawPreambleSlot>,
    v_rules: Vec<StrokeKind>,
    pending_pre: String,
    steps: usize,
}

fn strict_col_get_braces(st: &mut StrictColParseState) -> Result<String, (&'static str, String)> {
    while st.template[st.i..].starts_with(|c: char| c.is_ascii_whitespace()) {
        st.i += 1;
    }
    if st.i >= st.template.len() {
        return Err((
            "MissingArgForColumn",
            format!("Missing argument for {} column declaration", st.cur_c),
        ));
    }
    if !st.template[st.i..].starts_with('{') {
        let c = st.template[st.i..].chars().next().expect("in range");
        st.i += c.len_utf8();
        return Ok(c.to_string());
    }
    st.i += 1;
    let start = st.i;
    let mut braces = 1usize;
    let mut chars = st.template[start..].char_indices();
    while let Some((k, c)) = chars.next() {
        match c {
            '\\' => {
                let _ = chars.next();
            }
            '{' => braces += 1,
            '}' => {
                braces -= 1;
                if braces == 0 {
                    st.i = start + k + 1;
                    return Ok(st.template[start..start + k].to_owned());
                }
            }
            _ => {}
        }
    }
    st.i = st.template.len();
    Err(("MissingCloseBrace", "Missing close brace".into()))
}

fn strict_substitute_col_macro(body: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '#' {
            match chars.peek().copied() {
                Some('#') => {
                    let _ = chars.next();
                    out.push('#');
                }
                Some(d) if ('1'..='9').contains(&d) => {
                    let idx = (d as usize) - ('1' as usize);
                    if let Some(val) = args.get(idx) {
                        let _ = chars.next();
                        out.push_str(val);
                    } else {
                        out.push('#');
                    }
                }
                _ => out.push('#'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

type StrictPreambleResult = Result<(Vec<RawPreambleSlot>, Vec<StrokeKind>), (&'static str, String)>;

fn parse_strict_array_preamble(preamble: &str, ctx: &mut LowerCtx<'_, '_>) -> StrictPreambleResult {
    let mut defined_cols = ctx
        .engine
        .as_ref()
        .map(|e| e.collect_defined_cols())
        .unwrap_or_default();
    if let Some(s) = ctx.strict.as_ref() {
        for (&ch, val) in &s.defined_cols {
            defined_cols.insert(ch, val.clone());
        }
    }
    let mut st = StrictColParseState {
        template: preamble.to_owned(),
        i: 0,
        cur_c: ' ',
        slots: Vec::new(),
        v_rules: vec![StrokeKind::None],
        pending_pre: String::new(),
        steps: 0,
    };
    if preamble.starts_with('{') && preamble.ends_with('}') {
        let braced = strict_col_get_braces(&mut st)?;
        if braced.len() + 2 == preamble.len() {
            st.template = braced;
        }
        st.i = 0;
    }
    let too_many = || -> (&'static str, String) {
        (
            "MaxColumns",
            "Too many column specifiers (perhaps looping column definitions?)".into(),
        )
    };
    let mut dummy_exceeded = false;

    while st.i < st.template.len() {
        st.steps += 1;
        if st.steps > STRICT_MAX_COLUMNS * 8 || st.slots.len() > STRICT_MAX_COLUMNS {
            return Err(too_many());
        }
        let c = st.template[st.i..].chars().next().expect("in range");
        st.cur_c = c;
        st.i += c.len_utf8();

        if let Some((n_args, body)) = defined_cols.get(&c) {
            let mut args = Vec::with_capacity(*n_args);
            for _ in 0..*n_args {
                args.push(strict_col_get_braces(&mut st)?);
            }
            let sub = strict_substitute_col_macro(body, &args);
            let rest = &st.template[st.i..];
            if sub.len().saturating_add(rest.len()) > STRICT_MAX_TEMPLATE {
                return Err(too_many());
            }
            st.template = format!("{sub}{rest}");
            st.i = 0;
            continue;
        }

        match c {
            ' ' | '\n' => {}
            'l' | 'c' | 'r' => {
                if st.slots.len() >= STRICT_MAX_COLUMNS {
                    return Err(too_many());
                }
                let align = match c {
                    'l' => ColPlacement::Start,
                    'r' => ColPlacement::End,
                    _ => ColPlacement::Mid,
                };
                let pre_decl = std::mem::take(&mut st.pending_pre);
                st.slots.push(RawPreambleSlot::UserCol {
                    align,
                    is_text_col: false,
                    par_spec: None,
                    fixed_box: None,
                    pre_decl,
                    post_decl: String::new(),
                });
                st.v_rules.push(StrokeKind::None);
            }
            'p' | 'm' | 'b' => {
                let dim_s = strict_col_get_braces(&mut st)?;
                let Some(dim) = parse_dim_str(dim_s.trim()) else {
                    return Err((
                        "MissingColumnDimOrUnits",
                        format!("Missing dimension or its units for {c} column declaration"),
                    ));
                };
                if st.slots.len() >= STRICT_MAX_COLUMNS {
                    return Err(too_many());
                }
                let anc = match c {
                    'p' => VertAnchor::Top,
                    'm' => VertAnchor::Axis,
                    _ => VertAnchor::Bot,
                };
                let pre_decl = std::mem::take(&mut st.pending_pre);
                st.slots.push(RawPreambleSlot::UserCol {
                    align: ColPlacement::Start,
                    is_text_col: true,
                    par_spec: Some((dim, anc)),
                    fixed_box: None,
                    pre_decl,
                    post_decl: String::new(),
                });
                st.v_rules.push(StrokeKind::None);
            }
            'P' | 'M' | 'B' => {
                let arg = strict_col_get_braces(&mut st)?;
                let low = c.to_ascii_lowercase();
                let Some(dim) = parse_dim_str(arg.trim()) else {
                    return Err((
                        "MissingColumnDimOrUnits",
                        format!("Missing dimension or its units for {low} column declaration"),
                    ));
                };
                if st.slots.len() >= STRICT_MAX_COLUMNS {
                    return Err(too_many());
                }
                let anc = match low {
                    'p' => VertAnchor::Top,
                    'm' => VertAnchor::Axis,
                    _ => VertAnchor::Bot,
                };
                let pre_decl = std::mem::take(&mut st.pending_pre);
                st.slots.push(RawPreambleSlot::UserCol {
                    align: ColPlacement::Start,
                    is_text_col: false,
                    par_spec: Some((dim, anc)),
                    fixed_box: None,
                    pre_decl,
                    post_decl: String::new(),
                });
                st.v_rules.push(StrokeKind::None);
            }
            'w' | 'W' => {
                let al_s = strict_col_get_braces(&mut st)?;
                let dim_s = strict_col_get_braces(&mut st)?;
                let Some(dim) = parse_dim_str(dim_s.trim()) else {
                    return Err((
                        "MissingColumnDimOrUnits",
                        format!("Missing dimension or its units for {c} column declaration"),
                    ));
                };
                if st.slots.len() >= STRICT_MAX_COLUMNS {
                    return Err(too_many());
                }
                let al = match al_s.trim().to_ascii_lowercase().as_str() {
                    "l" => ColPlacement::Start,
                    "r" => ColPlacement::End,
                    _ => ColPlacement::Mid,
                };
                let pre_decl = std::mem::take(&mut st.pending_pre);
                st.slots.push(RawPreambleSlot::UserCol {
                    align: al,
                    is_text_col: false,
                    par_spec: None,
                    fixed_box: Some((dim, al)),
                    pre_decl,
                    post_decl: String::new(),
                });
                st.v_rules.push(StrokeKind::None);
            }
            '|' => {
                push_preamble_vrule(
                    &mut st.v_rules,
                    &mut st.slots,
                    STRICT_MAX_COLUMNS,
                    &mut dummy_exceeded,
                    StrokeKind::Solid,
                );
                if dummy_exceeded {
                    return Err(too_many());
                }
            }
            ':' => {
                push_preamble_vrule(
                    &mut st.v_rules,
                    &mut st.slots,
                    STRICT_MAX_COLUMNS,
                    &mut dummy_exceeded,
                    StrokeKind::Dashed,
                );
                if dummy_exceeded {
                    return Err(too_many());
                }
            }
            '>' => {
                let decl = strict_col_get_braces(&mut st)?;
                st.pending_pre.push_str(&decl);
            }
            '<' => {
                let decl = strict_col_get_braces(&mut st)?;
                if let Some(RawPreambleSlot::UserCol { post_decl, .. }) = st
                    .slots
                    .iter_mut()
                    .rev()
                    .find(|s| matches!(s, RawPreambleSlot::UserCol { .. }))
                {
                    post_decl.push_str(&decl);
                }
            }
            '@' | '!' => {
                let expr = strict_col_get_braces(&mut st)?;
                if st.slots.len() >= STRICT_MAX_COLUMNS {
                    return Err(too_many());
                }
                let _ = std::mem::take(&mut st.pending_pre);
                st.slots.push(RawPreambleSlot::ExtraCol {
                    src: expr,
                    rel_start: 0,
                    src_len: 0,
                    span_is_1to1: false,
                    unspaced: c == '@',
                    double_rule_gap: false,
                });
                st.v_rules.push(StrokeKind::None);
            }
            '*' => {
                let num = strict_col_get_braces(&mut st)?;
                let cols = strict_col_get_braces(&mut st)?;
                let n: usize = match num.parse::<u64>() {
                    Ok(v) if v.to_string() == num && v <= (1u64 << 53) => v as usize,
                    _ => {
                        return Err((
                            "ColArgNotNum",
                            "First argument to * column specifier must be a number".into(),
                        ));
                    }
                };
                if !cols.is_empty() && n > STRICT_MAX_COLUMNS {
                    return Err(too_many());
                }
                let rest = &st.template[st.i..];
                if cols.len().saturating_mul(n).saturating_add(rest.len()) > STRICT_MAX_TEMPLATE {
                    return Err(too_many());
                }
                st.template = cols.repeat(n) + rest;
                st.i = 0;
            }
            '{' => {
                st.i -= 1;
                let braces = strict_col_get_braces(&mut st)?;
                let mut chars = braces.chars();
                match (chars.next(), chars.next()) {
                    (Some(single), None) => {
                        let rest = &st.template[st.i..];
                        st.template = format!("{single}{rest}");
                        st.i = 0;
                    }
                    _ => {
                        return Err(("BadPreamToken", format!("Illegal pream-token ({braces})")));
                    }
                }
            }
            other => {
                return Err(("BadPreamToken", format!("Illegal pream-token ({other})")));
            }
        }
    }

    if st.slots.len() > STRICT_MAX_COLUMNS {
        return Err(too_many());
    }
    Ok((st.slots, st.v_rules))
}

// ----------------------------------------------------------------------------
// Cell Template Splicing (`>{...}`, `<{...}`, `p{w}`) & Cases Col-2 Scanners
// ----------------------------------------------------------------------------

fn split_table_colors_in_text_cell(raw: &str) -> (String, String) {
    let mut cmds = String::new();
    let mut rest = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let mut in_math = false;
    let mut brace_depth = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            rest.push('$');
            i += 1;
            if i < bytes.len() && bytes[i] == b'$' {
                rest.push('$');
                i += 1;
            }
            in_math = !in_math;
            continue;
        }
        if bytes[i] == b'{' {
            brace_depth += 1;
            rest.push('{');
            i += 1;
            continue;
        }
        if bytes[i] == b'}' {
            brace_depth = brace_depth.saturating_sub(1);
            rest.push('}');
            i += 1;
            continue;
        }
        if bytes[i] == b'\\' {
            if !in_math && brace_depth == 0 {
                let after = &raw[i + 1..];
                let matched = ["cellcolor", "rowcolor", "columncolor"]
                    .into_iter()
                    .find(|kw| {
                        after.starts_with(kw)
                            && !after[kw.len()..].starts_with(|c: char| c.is_ascii_alphabetic())
                    });
                if let Some(kw) = matched {
                    let start_i = i;
                    i += 1 + kw.len();
                    let skip_ws = |p: &mut usize| {
                        while *p < bytes.len() && bytes[*p].is_ascii_whitespace() {
                            *p += 1;
                        }
                    };
                    let skip_brk = |p: &mut usize| -> bool {
                        if *p < bytes.len() && bytes[*p] == b'[' {
                            if let Some(close) = raw[*p + 1..].find(']') {
                                *p += 1 + close + 1;
                                return true;
                            }
                        }
                        false
                    };
                    skip_ws(&mut i);
                    let _ = skip_brk(&mut i);
                    skip_ws(&mut i);
                    if i < bytes.len() && bytes[i] == b'{' {
                        let mut depth = 1usize;
                        i += 1;
                        while i < bytes.len() && depth > 0 {
                            match bytes[i] {
                                b'\\' => i = (i + 2).min(bytes.len()),
                                b'{' => {
                                    depth += 1;
                                    i += 1;
                                }
                                b'}' => {
                                    depth -= 1;
                                    i += 1;
                                }
                                _ => i += 1,
                            }
                        }
                        cmds.push_str(&raw[start_i..i]);
                        cmds.push(' ');
                        continue;
                    }
                    i = start_i;
                }
            } else if i + 1 < bytes.len() {
                rest.push('\\');
                let esc = raw[i + 1..].chars().next().expect("i + 1 < len");
                rest.push(esc);
                i += 1 + esc.len_utf8();
                continue;
            }
        }
        let ch = raw[i..].chars().next().expect("i < len");
        rest.push(ch);
        i += ch.len_utf8();
    }
    (cmds, rest)
}

fn splice_strict_array_cell_template(
    body_stream: &mut TokenStream,
    meta: &UserColMeta,
    col_idx: usize,
    rows_len: usize,
    template_subs: &mut usize,
    end_abs_end: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> bool {
    let has_template = !meta.pre_decl.is_empty()
        || !meta.post_decl.is_empty()
        || meta.is_text_col
        || meta.par_spec.is_some();
    if !has_template {
        return true;
    }
    if meta.pre_decl.is_empty() && meta.post_decl.is_empty() && !meta.is_text_col {
        // `P`/`M`/`B` without `>{...}`/`<{...}` still counts as a template sub in ColumnParser (`>{$}p{w}<{$}`).
        // Check if cell is found before incrementing.
    }

    // Scan `body_stream` from front (`rev_queue` from back) up to top-level `&`, `\\`, `\cr`, `\newline`, or EOF.
    let mut prefix_items: Vec<StreamItem> = Vec::new();
    let mut entry_items: Vec<StreamItem> = Vec::new();
    let mut brace_depth = 0usize;
    let mut env_depth = 0usize;
    let mut hit_term = false;
    let mut scanning_prefix = true;

    while let Some(peek) = body_stream.peek() {
        let is_term = if brace_depth == 0 && env_depth == 0 {
            match peek.as_token() {
                Some(t) if t.kind() == TokenKind::CellSep => true,
                Some(t) if t.kind() == TokenKind::ControlChar && t.as_str() == "\\\\" => true,
                Some(t)
                    if t.kind() == TokenKind::ControlWord
                        && matches!(t.as_str(), "\\cr" | "\\newline") =>
                {
                    true
                }
                _ => false,
            }
        } else {
            false
        };
        if is_term {
            hit_term = true;
            break;
        }

        let item = body_stream.next().expect("peeked");
        if scanning_prefix && brace_depth == 0 && env_depth == 0 {
            if item.is_ws_or_comment() {
                prefix_items.push(item);
                continue;
            }
            if col_idx == 0
                && item.as_token().is_some_and(|t| {
                    t.kind() == TokenKind::ControlWord
                        && matches!(t.as_str(), "\\hline" | "\\hdashline")
                })
            {
                prefix_items.push(item);
                continue;
            }
            scanning_prefix = false;
        }

        if let Some(t) = item.as_token() {
            match t.kind() {
                TokenKind::OpenBrace => brace_depth += 1,
                TokenKind::CloseBrace => brace_depth = brace_depth.saturating_sub(1),
                TokenKind::ControlWord if t.as_str() == "\\begin" => env_depth += 1,
                TokenKind::ControlWord if t.as_str() == "\\end" => {
                    env_depth = env_depth.saturating_sub(1)
                }
                _ => {}
            }
        }
        entry_items.push(item);
    }

    let mut raw_entry = String::new();
    let mut prev_cw = false;
    for it in &entry_items {
        let piece = match it {
            StreamItem::Cst { elem, .. } => match elem {
                CstElement::Token(t) => t.as_str().to_owned(),
                CstElement::Node(n) => n.reconstruct_text(),
            },
            StreamItem::Expanded { tok, .. } => tok.as_str().to_owned(),
        };
        if prev_cw
            && piece
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
        {
            raw_entry.push(' ');
        }
        prev_cw = it
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::ControlWord);
        raw_entry.push_str(&piece);
    }

    let trimmed = raw_entry.trim();
    let is_dots = trimmed
        .strip_prefix("\\hdotsfor")
        .is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic()));
    let found = !trimmed.is_empty() || col_idx > 0 || hit_term || rows_len == 0;

    if !found || is_dots {
        for it in entry_items.into_iter().rev() {
            body_stream.push_front(it);
        }
        for it in prefix_items.into_iter().rev() {
            body_stream.push_front(it);
        }
        return true;
    }

    *template_subs += 1;
    let max_subs = ctx
        .engine
        .as_ref()
        .map_or(10_000, |e| e.max_template_subs());
    if *template_subs > max_subs {
        ctx.strict_err_at(
            "MaxTemplateSubs",
            "Maximum template substitutions exceeded; is there an invalid use of \\\\ in the template?",
            strict_offset(ctx, end_abs_end),
        );
        return false;
    }

    let cell_rel = entry_items.first().map_or(0, StreamItem::rel_start);
    let origin_off = entry_items.first().map_or(body_stream.last_abs_end, |it| {
        it.abs_start(ctx.scope_abs_base)
    });

    if !meta.post_decl.is_empty() {
        let post_toks = lex_tokens(&meta.post_decl);
        body_stream
            .push_expanded_tokens_with_origin(&post_toks, cell_rel, 0, origin_off, origin_off);
    }

    if meta.is_text_col {
        let (color_cmds, text_rest) = split_table_colors_in_text_cell(trimmed);
        let close_toks = lex_tokens("}");
        body_stream.push_expanded_tokens_with_origin(
            &close_toks,
            cell_rel,
            0,
            origin_off,
            origin_off,
        );
        let text_toks = lex_tokens(&text_rest);
        body_stream
            .push_expanded_tokens_with_origin(&text_toks, cell_rel, 0, origin_off, origin_off);
        let open_toks = lex_tokens(&format!("{color_cmds}\\text{{"));
        body_stream
            .push_expanded_tokens_with_origin(&open_toks, cell_rel, 0, origin_off, origin_off);
    } else {
        for it in entry_items.into_iter().rev() {
            body_stream.push_front(it);
        }
    }

    if !meta.pre_decl.is_empty() {
        let pre_toks = lex_tokens(&meta.pre_decl);
        body_stream
            .push_expanded_tokens_with_origin(&pre_toks, cell_rel, 0, origin_off, origin_off);
    }

    for it in prefix_items.into_iter().rev() {
        body_stream.push_front(it);
    }
    true
}

async fn scan_numcases_col2_text(
    body_stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<Option<SemanticItem>> {
    let mut raw = String::new();
    let mut prev_cw = false;
    let mut brace_depth = 0usize;
    let mut err_off = body_stream.err_offset(ctx);

    while let Some(peek) = body_stream.peek() {
        if brace_depth == 0 {
            if let Some(tok) = peek.as_token() {
                match tok.kind() {
                    TokenKind::CellSep => {
                        let amp = body_stream.next().unwrap();
                        let off = strict_offset(ctx, amp.abs_end(ctx.scope_abs_base));
                        ctx.strict_err_at(
                            "ExtraCasesAlignTab",
                            "Extra alignment tab in text for numcase environment",
                            off,
                        );
                        return None;
                    }
                    TokenKind::CloseBrace => break,
                    TokenKind::ControlChar if tok.as_str() == "\\\\" => break,
                    TokenKind::ControlWord
                        if matches!(tok.as_str(), "\\cr" | "\\newline" | "\\end" | "\\label") =>
                    {
                        break;
                    }
                    _ => {}
                }
            }
        }
        let it = body_stream.next().expect("peeked");
        err_off = strict_offset(ctx, it.abs_end(ctx.scope_abs_base));
        if let Some(t) = it.as_token() {
            match t.kind() {
                TokenKind::OpenBrace => brace_depth += 1,
                TokenKind::CloseBrace => brace_depth = brace_depth.saturating_sub(1),
                _ => {}
            }
        }
        let piece = match &it {
            StreamItem::Cst { elem, .. } => match elem {
                CstElement::Token(t) => t.as_str().to_owned(),
                CstElement::Node(n) => n.reconstruct_text(),
            },
            StreamItem::Expanded { tok, .. } => tok.as_str().to_owned(),
        };
        if prev_cw
            && piece
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
        {
            raw.push(' ');
        }
        prev_cw = it
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::ControlWord);
        raw.push_str(&piece);
    }

    let trimmed_start = raw.trim_start();
    if trimmed_start.is_empty() {
        return Some(None);
    }
    let lowered =
        super::commands::lower_strict_text_piece(trimmed_start, FontChoice::Roman, err_off, ctx)
            .await;
    if ctx.has_strict_err() {
        return None;
    }
    Some(lowered.map(|it| super::rebase_item_span(it, 0, 0)))
}

async fn scan_starred_cases_col2_text(
    body_stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<Option<SemanticItem>> {
    let mut consumed: Vec<StreamItem> = Vec::new();
    let mut raw = String::new();
    let mut prev_cw = false;
    let mut brace_depth = 0usize;
    let mut err_off = body_stream.err_offset(ctx);

    while let Some(peek) = body_stream.peek() {
        if brace_depth == 0 {
            if let Some(tok) = peek.as_token() {
                match tok.kind() {
                    TokenKind::CellSep => {
                        let amp = body_stream.next().unwrap();
                        let off = strict_offset(ctx, amp.abs_end(ctx.scope_abs_base));
                        ctx.strict_err_at(
                            "ExtraAlignTab",
                            "Extra alignment tab in \\cases text",
                            off,
                        );
                        return None;
                    }
                    TokenKind::CloseBrace => break,
                    TokenKind::ControlChar if tok.as_str() == "\\\\" => break,
                    TokenKind::ControlWord
                        if matches!(tok.as_str(), "\\cr" | "\\newline" | "\\end") =>
                    {
                        break;
                    }
                    _ => {}
                }
            }
        }
        let it = body_stream.next().expect("peeked");
        err_off = strict_offset(ctx, it.abs_end(ctx.scope_abs_base));
        if let Some(t) = it.as_token() {
            match t.kind() {
                TokenKind::OpenBrace => brace_depth += 1,
                TokenKind::CloseBrace => brace_depth = brace_depth.saturating_sub(1),
                _ => {}
            }
        }
        let piece = match &it {
            StreamItem::Cst { elem, .. } => match elem {
                CstElement::Token(t) => t.as_str().to_owned(),
                CstElement::Node(n) => n.reconstruct_text(),
            },
            StreamItem::Expanded { tok, .. } => tok.as_str().to_owned(),
        };
        if prev_cw
            && piece
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
        {
            raw.push(' ');
        }
        prev_cw = it
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::ControlWord);
        raw.push_str(&piece);
        consumed.push(it);
    }

    // Check if the whole cell is already wrapped in a single `\text{...}` call (`base/methods.rs:1102`)!
    let t_trim = raw.trim();
    if let Some(after_text) = t_trim.strip_prefix("\\text")
        && !after_text.starts_with(|c: char| c.is_ascii_alphabetic())
    {
        let arg = after_text.trim_start();
        if arg.starts_with('{') && arg.ends_with('}') {
            let mut d = 0usize;
            let mut first_close = None;
            let mut chs = arg.char_indices();
            while let Some((idx, ch)) = chs.next() {
                match ch {
                    '\\' => {
                        let _ = chs.next();
                    }
                    '{' => d += 1,
                    '}' => {
                        d -= 1;
                        if d == 0 {
                            first_close = Some(idx);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if first_close == Some(arg.len() - 1) {
                for it in consumed.into_iter().rev() {
                    body_stream.push_front(it);
                }
                return Some(None);
            }
        }
    }

    if t_trim.is_empty() {
        return Some(None);
    }
    let lowered =
        super::commands::lower_strict_text_piece(t_trim, FontChoice::Roman, err_off, ctx).await;
    if ctx.has_strict_err() {
        return None;
    }
    Some(lowered.map(|it| super::rebase_item_span(it, 0, 0)))
}

// ----------------------------------------------------------------------------
// Strict Grid & Equation-Array Lowering (`lower_strict_grid_env`)
// ----------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
async fn lower_strict_grid_env(
    env_name: &str,
    total_len: u32,
    hdr_bytes: u32,
    hdr_abs_end: u32,
    end_abs_end: u32,
    mut body_stream: TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    let cmd_label = format!("\\begin{{{env_name}}}");
    let cur_end = hdr_bytes;

    let mut open_delim = None;
    let mut close_delim = None;
    let mut smallmatrix_fences: Option<(Option<char>, Option<char>)> = None;
    let mut is_smallmatrix = false;
    let mut is_plain_matrix = false;
    let mut mathstrut = false;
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
    let mut default_col_gap = SemDim::font_em(ONE_EM);
    let mut cols: Vec<ColSpec> = Vec::new();
    let mut raw_array_slots: Option<Vec<RawPreambleSlot>> = None;
    let mut v_rules: Vec<StrokeKind> = Vec::new();
    let mut is_pair_alignment = false;
    let mut uses_spread_jot = false;
    let mut row_jot_extra_em: EmUnit = 0;

    // Strict equation / tag / alignment classification
    let mut is_eqn_display = false;
    let mut eqn_kind = EquationKindSpec::Align;
    let mut eqn_numbered = false;
    let mut eqn_spacing = PairSpacingSpec::Natural;
    let mut eqn_tags_left = false;
    let mut tags_started = false;
    let mut taggable = false;
    let mut single_tag = false;
    let mut is_alignment_ctx = false;
    let mut is_array_ctx = false;
    let mut takes_intertext = false;
    let mut pairs_limit: Option<usize> = None;
    let mut is_xalignat_err = false;
    let mut col_limit: Option<usize> = None;
    let mut multlined_gaps: (SemDim, SemDim) = (SemDim::fixed_em(ONE_EM), SemDim::fixed_em(ONE_EM));
    let mut numcases_lhs: Option<String> = None;

    // 1. Parse strict header arguments & check_eqn_env in exact MathJax order!
    let parse_strict_star_matrix_align =
        |al: &str, err_off: usize, ctx: &mut LowerCtx<'_, '_>| -> Option<ColPlacement> {
            match al.trim() {
                "l" => Some(ColPlacement::Start),
                "c" => Some(ColPlacement::Mid),
                "r" => Some(ColPlacement::End),
                other => {
                    ctx.strict_err_at(
                        "BadPreamToken",
                        format!("Illegal pream-token ({other})"),
                        err_off,
                    );
                    None
                }
            }
        };

    match env_name {
        "plainmatrix" | "plainpmatrix" => {
            is_plain_matrix = true;
            is_array_ctx = true;
            cell_style = Some(MathLevel::Inline);
            mathstrut = true;
            row_baseline_em = em_from_f32(1.2);
            row_line_gap_em = em_from_f32(0.1);
            strut_ascent_em = 0;
            strut_descent_em = 0;
        }
        "matrix" | "pmatrix" | "bmatrix" | "Bmatrix" | "vmatrix" | "Vmatrix" => {
            is_array_ctx = true;
            cell_style = Some(MathLevel::Inline);
            match env_name {
                "pmatrix" => {
                    open_delim = Some('(');
                    close_delim = Some(')');
                }
                "bmatrix" => {
                    open_delim = Some('[');
                    close_delim = Some(']');
                }
                "Bmatrix" => {
                    open_delim = Some('{');
                    close_delim = Some('}');
                }
                "vmatrix" => {
                    open_delim = Some('|');
                    close_delim = Some('|');
                }
                "Vmatrix" => {
                    open_delim = Some('\u{2016}');
                    close_delim = Some('\u{2016}');
                }
                _ => {}
            }
        }
        "matrix*" | "pmatrix*" | "bmatrix*" | "Bmatrix*" | "vmatrix*" | "Vmatrix*" => {
            is_array_ctx = true;
            cell_style = Some(MathLevel::Inline);
            let opt =
                super::commands::read_optional_bracket_checked(&mut body_stream, cur_end, ctx);
            if ctx.has_strict_err() {
                return empty_strict_node(total_len, ctx);
            }
            if let Some((al_s, _)) = opt {
                let err_off = body_stream.err_offset(ctx);
                let Some(al) = parse_strict_star_matrix_align(&al_s, err_off, ctx) else {
                    return empty_strict_node(total_len, ctx);
                };
                default_col_align = al;
            }
            match env_name {
                "pmatrix*" => {
                    open_delim = Some('(');
                    close_delim = Some(')');
                }
                "bmatrix*" => {
                    open_delim = Some('[');
                    close_delim = Some(']');
                }
                "Bmatrix*" => {
                    open_delim = Some('{');
                    close_delim = Some('}');
                }
                "vmatrix*" => {
                    open_delim = Some('|');
                    close_delim = Some('|');
                }
                "Vmatrix*" => {
                    open_delim = Some('\u{2016}');
                    close_delim = Some('\u{2016}');
                }
                _ => {}
            }
        }
        "smallmatrix" | "smallmatrix*" | "psmallmatrix" | "psmallmatrix*" | "bsmallmatrix"
        | "bsmallmatrix*" | "Bsmallmatrix" | "Bsmallmatrix*" | "vsmallmatrix" | "vsmallmatrix*"
        | "Vsmallmatrix" | "Vsmallmatrix*" => {
            is_array_ctx = true;
            is_smallmatrix = true;
            cell_style = Some(MathLevel::Script);
            row_baseline_em = em_from_f32(0.6);
            row_line_gap_em = em_from_f32(0.15);
            strut_ascent_em = 0;
            strut_descent_em = 0;
            default_col_gap = SemDim::math_mu(em_ratio(ONE_EM, 5, 18));
            let accepts_align_opt = env_name.ends_with('*');
            if accepts_align_opt {
                let def_al = ctx
                    .engine
                    .as_ref()
                    .map(|e| e.mathtools_str("smallmatrix-align").to_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "c".into());
                let opt =
                    super::commands::read_optional_bracket_checked(&mut body_stream, cur_end, ctx);
                if ctx.has_strict_err() {
                    return empty_strict_node(total_len, ctx);
                }
                let chosen = opt.map(|(s, _)| s).unwrap_or(def_al);
                let err_off = body_stream.err_offset(ctx);
                let Some(al) = parse_strict_star_matrix_align(&chosen, err_off, ctx) else {
                    return empty_strict_node(total_len, ctx);
                };
                default_col_align = al;
            }
            match env_name.trim_end_matches('*') {
                "psmallmatrix" => smallmatrix_fences = Some((Some('('), Some(')'))),
                "bsmallmatrix" => smallmatrix_fences = Some((Some('['), Some(']'))),
                "Bsmallmatrix" => smallmatrix_fences = Some((Some('{'), Some('}'))),
                "vsmallmatrix" => smallmatrix_fences = Some((Some('|'), Some('|'))),
                "Vsmallmatrix" => smallmatrix_fences = Some((Some('\u{2016}'), Some('\u{2016}'))),
                _ => {}
            }
        }
        "plaincases" => {
            is_array_ctx = true;
            cell_style = Some(MathLevel::Inline);
            strut_ascent_em = 0;
            strut_descent_em = 0;
            row_baseline_em = em_from_f32(1.2);
            row_line_gap_em = em_from_f32(0.1);
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::font_em(ONE_EM),
            });
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::ZERO,
            });
        }
        "cases" | "cases*" => {
            is_array_ctx = true;
            open_delim = Some('{');
            close_delim = None;
            cell_style = Some(MathLevel::Inline);
            if env_name == "cases*" {
                uses_spread_jot = true;
                row_baseline_em = em_from_f32(1.5);
                row_line_gap_em = em_from_f32(0.4);
            } else {
                row_baseline_em = em_from_f32(1.44);
                strut_ascent_em = em_from_f32(1.008);
                strut_descent_em = em_from_f32(0.432);
            }
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::font_em(ONE_EM),
            });
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::ZERO,
            });
        }
        "dcases" | "dcases*" | "rcases" | "rcases*" | "drcases" | "drcases*" => {
            is_array_ctx = true;
            if env_name.starts_with("dcases") {
                open_delim = Some('{');
            } else {
                close_delim = Some('}');
            }
            cell_style = Some(
                if env_name.starts_with("dcases") || env_name.starts_with("dr") {
                    MathLevel::Disp
                } else {
                    MathLevel::Inline
                },
            );
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::font_em(ONE_EM),
            });
            cols.push(ColSpec {
                align: ColPlacement::Start,
                gap_after: SemDim::ZERO,
            });
        }
        "numcases" | "subnumcases" => {
            let Some((lhs_s, _)) = super::commands::read_raw_arg_text_checked(
                &mut body_stream,
                cur_end,
                &cmd_label,
                ctx,
            ) else {
                return empty_strict_node(total_len, ctx);
            };
            if !ctx.check_eqn_env(true, strict_offset(ctx, hdr_abs_end)) {
                return empty_strict_node(total_len, ctx);
            }
            numcases_lhs = Some(lhs_s);
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Align;
            eqn_numbered = true;
            eqn_spacing = PairSpacingSpec::Natural;
            tags_started = true;
            taggable = true;
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            strut_ascent_em = 0;
            strut_descent_em = 0;
            row_baseline_em = em_from_f32(1.2);
            row_line_gap_em = em_from_f32(0.1);
            row_jot_extra_em = em_from_f32(0.3);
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
            is_array_ctx = true;
            cell_style = Some(if env_name == "darray" {
                MathLevel::Disp
            } else {
                MathLevel::Inline
            });
            edge_pad_em = 5 * ONE_PT;
            default_col_gap = SemDim::fixed_em(10 * ONE_PT);
            let mut h_end = cur_end;
            if let Some((pos_s, b_end)) =
                super::commands::read_optional_bracket_checked(&mut body_stream, h_end, ctx)
            {
                h_end = b_end;
                anchor = parse_vert_anchor(&pos_s);
            } else if ctx.has_strict_err() {
                return empty_strict_node(total_len, ctx);
            }
            let Some((pre_s, _)) = super::commands::read_raw_arg_text_checked(
                &mut body_stream,
                h_end,
                &cmd_label,
                ctx,
            ) else {
                return empty_strict_node(total_len, ctx);
            };
            let pre_err_off = body_stream.err_offset(ctx);
            match parse_strict_array_preamble(&pre_s, ctx) {
                Ok((p_slots, p_v)) => {
                    raw_array_slots = Some(p_slots);
                    v_rules = p_v;
                }
                Err((err_id, err_msg)) => {
                    ctx.strict_err_at(err_id, err_msg, pre_err_off);
                    return empty_strict_node(total_len, ctx);
                }
            }
        }
        "subarray" | "crampedsubarray" => {
            is_array_ctx = true;
            cell_style = Some(MathLevel::Script);
            cell_cramped = env_name == "crampedsubarray";
            row_baseline_em = 0;
            row_line_gap_em = 0;
            strut_ascent_em = em_from_f32(0.49);
            strut_descent_em = em_from_f32(0.21);
            default_col_gap = SemDim::ZERO;
            let Some((pre_s, _)) = super::commands::read_raw_arg_text_checked(
                &mut body_stream,
                cur_end,
                &cmd_label,
                ctx,
            ) else {
                return empty_strict_node(total_len, ctx);
            };
            let pre_err_off = body_stream.err_offset(ctx);
            match parse_strict_array_preamble(&pre_s, ctx) {
                Ok((p_slots, p_v)) => {
                    raw_array_slots = Some(p_slots);
                    v_rules = p_v;
                }
                Err((err_id, err_msg)) => {
                    ctx.strict_err_at(err_id, err_msg, pre_err_off);
                    return empty_strict_node(total_len, ctx);
                }
            }
        }
        "align" | "align*" | "flalign" | "flalign*" => {
            if !ctx.check_eqn_env(true, strict_offset(ctx, hdr_abs_end)) {
                return empty_strict_node(total_len, ctx);
            }
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Align;
            eqn_numbered = !env_name.ends_with('*');
            eqn_spacing = if env_name.starts_with("flalign") {
                PairSpacingSpec::Flush
            } else {
                PairSpacingSpec::Spread
            };
            tags_started = true;
            taggable = true;
            is_alignment_ctx = true;
            takes_intertext = true;
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
        }
        "aligned" | "split" => {
            tags_started = true;
            taggable = false;
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            if env_name == "aligned" {
                if let Some((pos_s, _)) =
                    super::commands::read_optional_bracket_checked(&mut body_stream, cur_end, ctx)
                {
                    anchor = parse_vert_anchor(&pos_s);
                } else if ctx.has_strict_err() {
                    return empty_strict_node(total_len, ctx);
                }
            }
        }
        "alignat" | "alignat*" | "alignedat" => {
            let is_inner_at = env_name == "alignedat";
            let mut h_end = cur_end;
            if is_inner_at {
                if let Some((pos_s, b_end)) =
                    super::commands::read_optional_bracket_checked(&mut body_stream, h_end, ctx)
                {
                    h_end = b_end;
                    anchor = parse_vert_anchor(&pos_s);
                } else if ctx.has_strict_err() {
                    return empty_strict_node(total_len, ctx);
                }
            }
            let Some((n_s, _)) = super::commands::read_raw_arg_text_checked(
                &mut body_stream,
                h_end,
                &cmd_label,
                ctx,
            ) else {
                return empty_strict_node(total_len, ctx);
            };
            if n_s.bytes().any(|b| !b.is_ascii_digit()) {
                ctx.strict_err_at(
                    "PositiveIntegerArg",
                    format!("Argument to {cmd_label} must be a positive integer"),
                    body_stream.err_offset(ctx),
                );
                return empty_strict_node(total_len, ctx);
            }
            pairs_limit = Some(n_s.parse::<usize>().unwrap_or(0));
            if !is_inner_at {
                if !ctx.check_eqn_env(true, body_stream.err_offset(ctx)) {
                    return empty_strict_node(total_len, ctx);
                }
                is_eqn_display = true;
                eqn_kind = EquationKindSpec::Align;
                eqn_numbered = env_name == "alignat";
                eqn_spacing = PairSpacingSpec::Fixed;
                taggable = true;
                takes_intertext = true;
            }
            tags_started = true;
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
        }
        "xalignat" | "xalignat*" | "xxalignat" => {
            let Some((n_s, _)) = super::commands::read_raw_arg_text_checked(
                &mut body_stream,
                cur_end,
                &cmd_label,
                ctx,
            ) else {
                return empty_strict_node(total_len, ctx);
            };
            if n_s.bytes().any(|b| !b.is_ascii_digit()) {
                ctx.strict_err_at(
                    "PositiveIntegerArg",
                    format!("Argument to {cmd_label} must be a positive integer"),
                    body_stream.err_offset(ctx),
                );
                return empty_strict_node(total_len, ctx);
            }
            if !ctx.check_eqn_env(true, body_stream.err_offset(ctx)) {
                return empty_strict_node(total_len, ctx);
            }
            pairs_limit = Some(n_s.parse::<usize>().unwrap_or(0));
            is_xalignat_err = true;
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Align;
            eqn_numbered = env_name == "xalignat";
            eqn_spacing = if env_name == "xxalignat" {
                PairSpacingSpec::Flush
            } else {
                PairSpacingSpec::Spread
            };
            tags_started = true;
            // Note: in `ams/methods.rs:226`, `xalign_at` passes `taggable = numbered`, so `xalignat*` and `xxalignat` disallow `\tag`!
            taggable = eqn_numbered;
            is_alignment_ctx = true;
            takes_intertext = true;
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
        }
        "gather" | "gather*" => {
            if !ctx.check_eqn_env(false, strict_offset(ctx, hdr_abs_end)) {
                return empty_strict_node(total_len, ctx);
            }
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Gather;
            eqn_numbered = env_name == "gather";
            tags_started = true;
            taggable = true;
            is_alignment_ctx = true;
            takes_intertext = true;
            cell_style = Some(MathLevel::Disp);
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = ColPlacement::Mid;
            default_col_gap = SemDim::ZERO;
        }
        "gathered" | "lgathered" | "rgathered" => {
            tags_started = true;
            taggable = false;
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = match env_name {
                "lgathered" => ColPlacement::Start,
                "rgathered" => ColPlacement::End,
                _ => ColPlacement::Mid,
            };
            default_col_gap = SemDim::ZERO;
            if let Some((pos_s, _)) =
                super::commands::read_optional_bracket_checked(&mut body_stream, cur_end, ctx)
            {
                anchor = parse_vert_anchor(&pos_s);
            } else if ctx.has_strict_err() {
                return empty_strict_node(total_len, ctx);
            }
        }
        "multline" | "multline*" => {
            if !ctx.check_eqn_env(true, strict_offset(ctx, hdr_abs_end)) {
                return empty_strict_node(total_len, ctx);
            }
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Multline;
            eqn_numbered = env_name == "multline";
            tags_started = true;
            taggable = true;
            single_tag = true;
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = ColPlacement::Mid;
            default_col_gap = SemDim::ZERO;
        }
        "multlined" => {
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            uses_spread_jot = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = ColPlacement::Mid;
            default_col_gap = SemDim::ZERO;

            let mut pos_opt = ctx
                .engine
                .as_ref()
                .map(|e| e.mathtools_str("multlined-pos").to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "c".into());
            let mut width_opt = ctx
                .engine
                .as_ref()
                .map(|e| e.mathtools_str("multlined-width").to_owned())
                .unwrap_or_default();

            // `mathtools.sty`: `[pos][width]` ONLY when `[` follows immediately with NO space!
            let next_is_immediate_brk = body_stream
                .peek()
                .and_then(StreamItem::as_token)
                .is_some_and(|t| t.kind() == TokenKind::OpenBracket);
            if next_is_immediate_brk {
                let mut h_end = cur_end;
                if let Some((arg1, b_end)) =
                    super::commands::read_optional_bracket_checked(&mut body_stream, h_end, ctx)
                {
                    h_end = b_end;
                    if matches!(arg1.as_str(), "c" | "t" | "b") {
                        pos_opt = arg1;
                        let second_immediate = body_stream
                            .peek()
                            .and_then(StreamItem::as_token)
                            .is_some_and(|t| t.kind() == TokenKind::OpenBracket);
                        if second_immediate {
                            if let Some((arg2, _)) = super::commands::read_optional_bracket_checked(
                                &mut body_stream,
                                h_end,
                                ctx,
                            ) {
                                width_opt = arg2;
                            } else if ctx.has_strict_err() {
                                return empty_strict_node(total_len, ctx);
                            }
                        }
                    } else {
                        width_opt = arg1;
                    }
                    if !width_opt.is_empty() && parse_dim_str(width_opt.trim()).is_none() {
                        ctx.strict_err_at(
                            "BadWidth",
                            format!("Width for {cmd_label} must be a dimension"),
                            body_stream.err_offset(ctx),
                        );
                        return empty_strict_node(total_len, ctx);
                    }
                } else if ctx.has_strict_err() {
                    return empty_strict_node(total_len, ctx);
                }
            }
            anchor = parse_vert_anchor(&pos_opt);
            if !width_opt.trim().is_empty() {
                min_width = parse_dim_str(width_opt.trim());
            }
            let gap_def = ctx
                .engine
                .as_ref()
                .and_then(|e| parse_dim_str(e.mathtools_str("multlined-gap")))
                .unwrap_or(SemDim::fixed_em(ONE_EM));
            let first_skip = ctx
                .engine
                .as_ref()
                .and_then(|e| parse_dim_str(e.mathtools_str("firstline-afterskip")))
                .unwrap_or(gap_def);
            let last_skip = ctx
                .engine
                .as_ref()
                .and_then(|e| parse_dim_str(e.mathtools_str("lastline-preskip")))
                .unwrap_or(gap_def);
            multlined_gaps = (first_skip, last_skip);
        }
        "eqnarray" | "eqnarray*" => {
            if !ctx.check_eqn_env(true, strict_offset(ctx, hdr_abs_end)) {
                return empty_strict_node(total_len, ctx);
            }
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Align;
            eqn_numbered = env_name == "eqnarray";
            eqn_spacing = PairSpacingSpec::Natural;
            tags_started = true;
            taggable = true;
            is_alignment_ctx = true;
            col_limit = Some(3);
            cell_style = Some(MathLevel::Disp);
            strut_ascent_em = 0;
            strut_descent_em = 0;
            row_baseline_em = em_from_f32(1.2);
            row_line_gap_em = em_from_f32(0.1);
            row_jot_extra_em = em_from_f32(0.3);
            cols = vec![
                ColSpec {
                    align: ColPlacement::End,
                    gap_after: SemDim::font_em(ONE_EM),
                },
                ColSpec {
                    align: ColPlacement::Mid,
                    gap_after: SemDim::font_em(ONE_EM),
                },
                ColSpec {
                    align: ColPlacement::Start,
                    gap_after: SemDim::ZERO,
                },
            ];
        }
        "eqalign" => {
            is_plain_matrix = true;
            is_alignment_ctx = true;
            col_limit = Some(2);
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            uses_spread_jot = true;
            strut_ascent_em = em_from_f32(0.85);
            strut_descent_em = em_from_f32(0.35);
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
        }
        "eqalignno" | "leqalignno" => {
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Align;
            eqn_numbered = false;
            eqn_spacing = PairSpacingSpec::Natural;
            eqn_tags_left = env_name == "leqalignno";
            is_alignment_ctx = true;
            col_limit = Some(3);
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            uses_spread_jot = true;
            strut_ascent_em = 0;
            strut_descent_em = 0;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
        }
        "displaylines" => {
            is_alignment_ctx = true;
            col_limit = Some(1);
            cell_style = Some(MathLevel::Disp);
            uses_spread_jot = true;
            strut_ascent_em = 0;
            strut_descent_em = 0;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = ColPlacement::Mid;
            default_col_gap = SemDim::ZERO;
        }
        _ => {
            is_array_ctx = true;
        }
    }

    // Apply `spreadlines` `\jot` override to row spacing!
    let eff_jot = ctx
        .strict
        .as_ref()
        .map_or(0.3, |s| s.tag_scope.effective_jot());
    if uses_spread_jot {
        let base_jot = em_from_f32(0.3);
        let new_jot = em_from_f32(eff_jot);
        row_line_gap_em = (row_line_gap_em - base_jot + new_jot).max(0);
        row_baseline_em = (row_baseline_em - base_jot + new_jot).max(0);
    } else if row_jot_extra_em != 0 {
        row_jot_extra_em = em_from_f32(eff_jot);
    }

    // Extract per-column preamble metadata (`p`/`m`/`b` text mode, `>{...}`, `<{...}`).
    let mut col_meta: Vec<UserColMeta> = Vec::new();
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
                col_meta.push(UserColMeta {
                    is_text_col: *is_text_col,
                    par_spec: *par_spec,
                    fixed_box: *fixed_box,
                    pre_decl: pre_decl.clone(),
                    post_decl: post_decl.clone(),
                });
            }
        }
    }

    // Push strict state frames (`tag_scope`, `align_stack`, `colortbl_open_cells`, `enclosing_boundary`).
    ctx.depth += 1;
    let is_gather = matches!(env_name, "gather" | "gather*");
    let saved_state = ctx.strict.as_deref_mut().map(|s| {
        if tags_started {
            s.tag_scope.start_env(env_name, taggable, eqn_numbered);
        }
        if is_array_ctx {
            s.colortbl_open_cells = s.colortbl_open_cells.saturating_add(1);
        }
        s.align_stack.push(AlignmentCtx {
            env_kind: env_name.to_owned(),
            is_alignment: is_alignment_ctx,
            is_array: is_array_ctx,
            row_idx: 0,
            col_idx: 0,
            cell_has_items: false,
            row_shove: None,
            row_adjust: (0.0, 0.0, 1.0),
            spanned_cols: None,
            col_limit,
            col_colors: Vec::new(),
            row_color: None,
        });
        let ps = s.current_size_scale;
        let po = s.operator_letters;
        let pi = std::mem::replace(&mut s.is_inner, !is_eqn_display);
        let pnp = std::mem::replace(&mut s.tag_scope.eqn_nestable_parent, is_gather);
        let pns = std::mem::replace(&mut s.tag_scope.eqn_nest_start, false);
        let prs = std::mem::replace(&mut s.tag_scope.eqn_at_root_start, false);
        let pcell = std::mem::take(&mut s.colortbl_pending_cell);
        let pb = std::mem::replace(
            &mut s.enclosing_boundary,
            EnclosingBoundary::EndEnv {
                name: env_name.to_owned(),
                end_off: end_abs_end,
            },
        );
        (ps, po, pi, pnp, pns, prs, pb, pcell)
    });

    // 2. Stream cells & rows!
    let mut rows_out: Vec<TableRow> = Vec::new();
    let mut row_abs_gaps: Vec<bool> = Vec::new();
    let mut row_intertexts: Vec<bool> = Vec::new();
    let mut row_tags: Vec<RowTagSpec> = Vec::new();
    let mut row_forms: Vec<TagFormSpec> = Vec::new();
    let mut row_shoves: Vec<Option<ColPlacement>> = Vec::new();
    let mut h_rules: Vec<StrokeKind> = vec![StrokeKind::None];
    let mut h_runs: Vec<Vec<StrokeKind>> = vec![Vec::new()];
    let mut max_cols = 0usize;

    let mut row_cells: Vec<SemanticItem> = Vec::new();
    let mut row_cell_bgs: Vec<PaintToken> = Vec::new();
    let mut template_subs = 0usize;
    let is_numcases = matches!(env_name, "numcases" | "subnumcases");
    let is_starred_cases = matches!(
        env_name,
        "plaincases" | "cases*" | "dcases*" | "rcases*" | "drcases*"
    );
    let is_multline_strict = matches!(env_name, "multline" | "multline*");
    let is_multline_any = matches!(env_name, "multline" | "multline*" | "multlined");
    let is_eqnarray_env = matches!(env_name, "eqnarray" | "eqnarray*");
    let is_plain_eqalignno = matches!(env_name, "eqalignno" | "leqalignno");

    let finalize_cell_item = |mut cell_items: Vec<SemanticItem>,
                              col_idx: usize,
                              meta: Option<&UserColMeta>,
                              total_len: u32,
                              ctx: &mut LowerCtx<'_, '_>|
     -> SemanticItem {
        for it in &mut cell_items {
            *it = clamp_item_span(it.clone(), total_len);
        }
        let (cell_rel, cell_len) = match (cell_items.first(), cell_items.last()) {
            (Some(f), Some(l)) => {
                let start = f.rel_src_start;
                let end = l
                    .rel_src_start
                    .saturating_add(l.src_len)
                    .max(start)
                    .min(total_len);
                (start, end.saturating_sub(start))
            }
            _ => (0, 0),
        };
        for it in &mut cell_items {
            let rel_in_cell = it.rel_src_start.saturating_sub(cell_rel);
            let clamped_len = it.src_len.min(cell_len.saturating_sub(rel_in_cell));
            *it = super::rebase_item_span(it.clone(), rel_in_cell, clamped_len);
        }
        if is_eqnarray_env && col_idx == 1 && !cell_items.is_empty() {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            cell_items.insert(
                0,
                SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::StyleChange {
                            style: Some(MathLevel::Inline),
                            cramped: Some(false),
                            scale_factor: None,
                            ink: None,
                            non_script: false,
                        },
                    )),
                },
            );
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        let mut node = Arc::new(SemanticNode::new(
            cell_len,
            SemanticKind::Row {
                items: cell_items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));

        let is_dots = matches!(&node.kind, SemanticKind::Row { items, .. }
            if items.len() == 1 && matches!(items[0].node.kind, SemanticKind::DotsFor { .. }));
        if !is_dots && let Some(m) = meta {
            if let Some((w, anc)) = m.par_spec {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                node = Arc::new(SemanticNode::new(
                    cell_len,
                    SemanticKind::VBox {
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: cell_len,
                            node,
                        },
                        anchor: anc,
                        width: Some(w),
                        is_text_par: m.is_text_col,
                    },
                ));
            } else if let Some((w, al)) = m.fixed_box {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                node = Arc::new(SemanticNode::new(
                    cell_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: cell_len,
                            node,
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
        SemanticItem {
            rel_src_start: cell_rel,
            src_len: cell_len,
            node,
        }
    };

    loop {
        if ctx.has_strict_err() {
            break;
        }
        let col_idx = row_cells.len();
        if let Some(s) = ctx.strict.as_deref_mut() {
            s.colortbl_pending_cell = None;
            if let Some(al) = s.align_stack.last_mut() {
                al.row_idx = rows_out.len();
                al.col_idx = col_idx;
                al.cell_has_items = false;
                al.spanned_cols = None;
            }
        }

        if is_array_ctx
            && let Some(meta) = col_meta.get(col_idx)
            && !splice_strict_array_cell_template(
                &mut body_stream,
                meta,
                col_idx,
                rows_out.len(),
                &mut template_subs,
                end_abs_end,
                ctx,
            )
        {
            break;
        }

        let mut pre_cell_items: Vec<SemanticItem> = Vec::new();
        if col_idx == 1 {
            if is_numcases {
                let Some(scanned) = scan_numcases_col2_text(&mut body_stream, ctx).await else {
                    break;
                };
                if let Some(txt_it) = scanned {
                    pre_cell_items.push(txt_it);
                    if let Some(al) = ctx
                        .strict
                        .as_deref_mut()
                        .and_then(|s| s.align_stack.last_mut())
                    {
                        al.cell_has_items = true;
                    }
                }
            } else if is_starred_cases {
                let Some(scanned) = scan_starred_cases_col2_text(&mut body_stream, ctx).await
                else {
                    break;
                };
                if let Some(txt_it) = scanned {
                    pre_cell_items.push(txt_it);
                }
            }
        }

        // Reset `current_size_scale` & `operator_letters` per cell (`cell` clears env!).
        let saved_cell_env = ctx
            .strict
            .as_ref()
            .map(|s| (s.current_size_scale, s.operator_letters));
        let (mut cell_items, stop, _) =
            lower_stream_until_scoped(&mut body_stream, mode, ctx, StopCond::TableCell, true).await;
        if let (Some((ps, po)), Some(s)) = (saved_cell_env, ctx.strict.as_deref_mut()) {
            s.current_size_scale = ps;
            s.operator_letters = po;
        }
        if !pre_cell_items.is_empty() {
            pre_cell_items.extend(cell_items);
            cell_items = pre_cell_items;
        }
        if ctx.has_strict_err() {
            break;
        }

        match stop {
            StopReason::HLine { kind, .. } if row_cells.is_empty() && cell_items.is_empty() => {
                if let Some(slot) = h_rules.last_mut() {
                    *slot = kind;
                }
                if let Some(run_slot) = h_runs.last_mut() {
                    run_slot.push(kind);
                }
                continue;
            }
            StopReason::HLine { abs_end, .. } => {
                // `\hline` mid-row or after cell content: treat as misplaced or ignore in non-col0
                let _ = abs_end;
                continue;
            }
            StopReason::CellSep { abs_end, .. } => {
                let sep_off = strict_offset(ctx, abs_end);
                if let Some(lim) = col_limit
                    && row_cells.len() + 1 >= lim
                {
                    ctx.strict_err_at(
                        "ExtraAlignTab",
                        "Extra alignment tab has been changed to \\cr",
                        sep_off,
                    );
                    break;
                }

                let (cell_bg, spanned) = ctx
                    .strict
                    .as_deref_mut()
                    .map(|s| {
                        let cbg = s
                            .colortbl_pending_cell
                            .take()
                            .map_or(PaintToken::Inherit, |(_, p)| p);
                        let sp = s
                            .align_stack
                            .last_mut()
                            .and_then(|al| al.spanned_cols.take());
                        (cbg, sp)
                    })
                    .unwrap_or((PaintToken::Inherit, None));

                let built =
                    finalize_cell_item(cell_items, col_idx, col_meta.get(col_idx), total_len, ctx);
                row_cells.push(built);
                row_cell_bgs.push(cell_bg);
                if let Some(n_span) = spanned
                    && n_span > 1
                {
                    let extra = (n_span - 1).min(STRICT_MAX_COLUMNS);
                    for _ in 0..extra {
                        row_cells.push(SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: empty_strict_node(0, ctx),
                        });
                        row_cell_bgs.push(PaintToken::Inherit);
                    }
                }
            }
            StopReason::Intertext {
                text,
                abs_end,
                cs_display,
                ..
            } => {
                let it_off = strict_offset(ctx, abs_end);
                if !takes_intertext {
                    ctx.strict_err_at("InvalidUse", format!("Invalid use of {cs_display}"), it_off);
                    break;
                }
                let in_empheq = ctx.strict.as_ref().is_some_and(|s| s.tag_scope.in_empheq);
                if in_empheq {
                    ctx.strict_err_at(
                        "EmpheqIntertext",
                        format!(
                            "You cannot use {cs_display} inside the `empheq' environment, as `empheq' creates an unbreakable box"
                        ),
                        it_off,
                    );
                    break;
                }

                // If the current row is non-empty (`!row_cells.is_empty() || !cell_items.is_empty()`),
                // finalize it as a row BEFORE inserting the intertext row (`ams/methods.rs:1049`)!
                if !row_cells.is_empty() || !cell_items.is_empty() {
                    let (cell_bg, spanned, r_color, shove, adj) = ctx
                        .strict
                        .as_deref_mut()
                        .map(|s| {
                            let cbg = s
                                .colortbl_pending_cell
                                .take()
                                .map_or(PaintToken::Inherit, |(_, p)| p);
                            let (sp, rc, sh, ad) = s
                                .align_stack
                                .last_mut()
                                .map(|al| {
                                    (
                                        al.spanned_cols.take(),
                                        al.row_color.take().unwrap_or(PaintToken::Inherit),
                                        al.row_shove.take(),
                                        std::mem::take(&mut al.row_adjust),
                                    )
                                })
                                .unwrap_or((None, PaintToken::Inherit, None, (0.0, 0.0, 1.0)));
                            (cbg, sp, rc, sh, ad)
                        })
                        .unwrap_or((
                            PaintToken::Inherit,
                            None,
                            PaintToken::Inherit,
                            None,
                            (0.0, 0.0, 1.0),
                        ));
                    let built = finalize_cell_item(
                        cell_items,
                        col_idx,
                        col_meta.get(col_idx),
                        total_len,
                        ctx,
                    );
                    row_cells.push(built);
                    row_cell_bgs.push(cell_bg);
                    if let Some(n_span) = spanned
                        && n_span > 1
                    {
                        let extra = (n_span - 1).min(STRICT_MAX_COLUMNS);
                        for _ in 0..extra {
                            row_cells.push(SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: empty_strict_node(0, ctx),
                            });
                            row_cell_bgs.push(PaintToken::Inherit);
                        }
                    }
                    if let Some(p) = pairs_limit
                        && row_cells.len() > 2 * p
                    {
                        if is_xalignat_err {
                            ctx.strict_err_at(
                                "XalignOverflow",
                                format!("Extra & in row of {env_name}"),
                                it_off,
                            );
                        } else {
                            ctx.strict_err_at("ExtraAmp", "Extra & on this line", it_off);
                        }
                        break;
                    }
                    let r_idx = rows_out.len();
                    if r_idx > 0 && adj.0 != 0.0 {
                        let prev_abs = row_abs_gaps[r_idx - 1];
                        let add = if prev_abs { adj.0 * adj.2 } else { adj.0 };
                        rows_out[r_idx - 1].extra_space.value = rows_out[r_idx - 1]
                            .extra_space
                            .value
                            .saturating_add(em_from_f32(add));
                    }
                    max_cols = max_cols.max(row_cells.len());
                    row_intertexts.push(false);
                    row_abs_gaps.push(false);
                    row_shoves.push(shove);
                    rows_out.push(TableRow {
                        cells: std::mem::take(&mut row_cells).into(),
                        extra_space: SemDim::font_em(
                            em_from_f32(adj.1).saturating_add(row_jot_extra_em),
                        ),
                        row_surface: r_color,
                        cell_surfaces: std::mem::take(&mut row_cell_bgs).into(),
                        col0_placement: if is_multline_any { shove } else { None },
                    });
                    h_rules.push(StrokeKind::None);
                    h_runs.push(Vec::new());
                    if taggable && !single_tag {
                        let t_form = current_strict_tag_form(ctx);
                        if let Some(s) = ctx.strict.as_deref_mut() {
                            row_tags.push(s.tag_scope.take_row_tag());
                            row_forms.push(t_form);
                        }
                    }
                }

                // Lower `\intertext{text}` / `\shortintertext{text}` via `lower_strict_text_piece`!
                let it_node = match super::commands::lower_strict_text_piece(
                    &text,
                    FontChoice::Roman,
                    it_off,
                    ctx,
                )
                .await
                {
                    Some(it) => super::rebase_item_span(it, 0, 0).node,
                    None if ctx.has_strict_err() => break,
                    None => empty_strict_node(0, ctx),
                };
                let it_cell = SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: it_node,
                };
                if let Some(prev_row) = rows_out.last_mut() {
                    prev_row.extra_space.value = prev_row.extra_space.value.saturating_add(ONE_EM);
                }
                row_intertexts.push(true);
                row_abs_gaps.push(false);
                row_shoves.push(None);
                rows_out.push(TableRow {
                    cells: Arc::from([it_cell]),
                    extra_space: SemDim::font_em(ONE_EM),
                    row_surface: PaintToken::Inherit,
                    cell_surfaces: Arc::from([PaintToken::Inherit]),
                    col0_placement: None,
                });
                h_rules.push(StrokeKind::None);
                h_runs.push(Vec::new());
                if taggable && !single_tag {
                    let t_form = current_strict_tag_form(ctx);
                    row_tags.push(RowTagSpec {
                        no_tag: true,
                        ..RowTagSpec::default()
                    });
                    row_forms.push(t_form);
                }
            }
            StopReason::RowBreak {
                extra_space: brk_gap,
                abs_end,
                ..
            } => {
                let brk_off = strict_offset(ctx, abs_end);
                let (cell_bg, spanned, r_color, shove, adj) = ctx
                    .strict
                    .as_deref_mut()
                    .map(|s| {
                        let cbg = s
                            .colortbl_pending_cell
                            .take()
                            .map_or(PaintToken::Inherit, |(_, p)| p);
                        let (sp, rc, sh, ad) = s
                            .align_stack
                            .last_mut()
                            .map(|al| {
                                (
                                    al.spanned_cols.take(),
                                    al.row_color.take().unwrap_or(PaintToken::Inherit),
                                    al.row_shove.take(),
                                    std::mem::take(&mut al.row_adjust),
                                )
                            })
                            .unwrap_or((None, PaintToken::Inherit, None, (0.0, 0.0, 1.0)));
                        (cbg, sp, rc, sh, ad)
                    })
                    .unwrap_or((
                        PaintToken::Inherit,
                        None,
                        PaintToken::Inherit,
                        None,
                        (0.0, 0.0, 1.0),
                    ));

                let built =
                    finalize_cell_item(cell_items, col_idx, col_meta.get(col_idx), total_len, ctx);
                row_cells.push(built);
                row_cell_bgs.push(cell_bg);
                if let Some(n_span) = spanned
                    && n_span > 1
                {
                    let extra = (n_span - 1).min(STRICT_MAX_COLUMNS);
                    for _ in 0..extra {
                        row_cells.push(SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: empty_strict_node(0, ctx),
                        });
                        row_cell_bgs.push(PaintToken::Inherit);
                    }
                }

                // Plain TeX `\eqalignno` / `\leqalignno`: 3rd column (`col_idx == 2`) is the row's tag!
                if is_plain_eqalignno {
                    let tag_cell = if row_cells.len() == 3 {
                        row_cells.pop()
                    } else {
                        None
                    };
                    if row_cells.len() < row_cell_bgs.len() {
                        row_cell_bgs.truncate(row_cells.len());
                    }
                    let r_tag = if let Some(tc) = tag_cell
                        && !is_empty_cell(&tc.node)
                    {
                        let zero_tc = super::rebase_item_span(tc, 0, 0);
                        RowTagSpec {
                            explicit_tag: Some((String::new(), zero_tc, true)),
                            ..RowTagSpec::default()
                        }
                    } else {
                        RowTagSpec {
                            no_tag: true,
                            ..RowTagSpec::default()
                        }
                    };
                    row_tags.push(r_tag);
                    row_forms.push(current_strict_tag_form(ctx));
                }

                if let Some(p) = pairs_limit
                    && row_cells.len() > 2 * p
                {
                    if is_xalignat_err {
                        ctx.strict_err_at(
                            "XalignOverflow",
                            format!("Extra & in row of {env_name}"),
                            brk_off,
                        );
                    } else {
                        ctx.strict_err_at("ExtraAmp", "Extra & on this line", brk_off);
                    }
                    break;
                }
                if is_multline_strict && row_cells.len() != 1 {
                    ctx.strict_err_at(
                        "MultlineRowsOneCol",
                        "The rows within the multline environment must have exactly one column",
                        brk_off,
                    );
                    break;
                }

                let r_idx = rows_out.len();
                if r_idx > 0 && adj.0 != 0.0 {
                    let prev_abs = row_abs_gaps[r_idx - 1];
                    let add = if prev_abs { adj.0 * adj.2 } else { adj.0 };
                    rows_out[r_idx - 1].extra_space.value = rows_out[r_idx - 1]
                        .extra_space
                        .value
                        .saturating_add(em_from_f32(add));
                }

                let (row_extra, is_abs) = match brk_gap {
                    Some(g) => {
                        let abs = g.unit == DimUnit::FixedEm;
                        let b_add = if abs { adj.1 * adj.2 } else { adj.1 };
                        let val = g
                            .value
                            .saturating_add(em_from_f32(b_add))
                            .saturating_add(row_jot_extra_em);
                        (
                            SemDim {
                                value: val,
                                unit: g.unit,
                            },
                            abs,
                        )
                    }
                    None => (
                        SemDim::font_em(em_from_f32(adj.1).saturating_add(row_jot_extra_em)),
                        false,
                    ),
                };

                max_cols = max_cols.max(row_cells.len());
                row_intertexts.push(false);
                row_abs_gaps.push(is_abs);
                row_shoves.push(shove);
                rows_out.push(TableRow {
                    cells: std::mem::take(&mut row_cells).into(),
                    extra_space: row_extra,
                    row_surface: r_color,
                    cell_surfaces: std::mem::take(&mut row_cell_bgs).into(),
                    col0_placement: if is_multline_any { shove } else { None },
                });
                h_rules.push(StrokeKind::None);
                h_runs.push(Vec::new());

                if taggable && !single_tag {
                    let t_form = current_strict_tag_form(ctx);
                    if let Some(s) = ctx.strict.as_deref_mut() {
                        row_tags.push(s.tag_scope.take_row_tag());
                        row_forms.push(t_form);
                    }
                }
            }
            StopReason::Eof
            | StopReason::RightDelim { .. }
            | StopReason::MiddleDelim { .. }
            | StopReason::OfKeyword { .. }
            | StopReason::OverKeyword { .. } => {
                let eof_off = strict_offset(ctx, end_abs_end);
                let (cell_bg, spanned, r_color, shove, adj, tag_touched) = ctx
                    .strict
                    .as_deref_mut()
                    .map(|s| {
                        let cbg = s
                            .colortbl_pending_cell
                            .take()
                            .map_or(PaintToken::Inherit, |(_, p)| p);
                        let (sp, rc, sh, ad) = s
                            .align_stack
                            .last_mut()
                            .map(|al| {
                                (
                                    al.spanned_cols.take(),
                                    al.row_color.take().unwrap_or(PaintToken::Inherit),
                                    al.row_shove.take(),
                                    std::mem::take(&mut al.row_adjust),
                                )
                            })
                            .unwrap_or((None, PaintToken::Inherit, None, (0.0, 0.0, 1.0)));
                        let tt = taggable && !single_tag && s.tag_scope.row_tag_touched();
                        (cbg, sp, rc, sh, ad, tt)
                    })
                    .unwrap_or((
                        PaintToken::Inherit,
                        None,
                        PaintToken::Inherit,
                        None,
                        (0.0, 0.0, 1.0),
                        false,
                    ));

                let need_empty_placeholder_row = rows_out.is_empty()
                    && (raw_array_slots.is_some()
                        || open_delim.is_some()
                        || close_delim.is_some()
                        || smallmatrix_fences.is_some()
                        || h_rules.iter().any(|&r| r != StrokeKind::None));
                let has_row = !row_cells.is_empty()
                    || !cell_items.is_empty()
                    || r_color.is_explicit()
                    || cell_bg.is_explicit()
                    || shove.is_some()
                    || tag_touched
                    || need_empty_placeholder_row;

                if has_row {
                    let built = finalize_cell_item(
                        cell_items,
                        col_idx,
                        col_meta.get(col_idx),
                        total_len,
                        ctx,
                    );
                    row_cells.push(built);
                    row_cell_bgs.push(cell_bg);
                    if let Some(n_span) = spanned
                        && n_span > 1
                    {
                        let extra = (n_span - 1).min(STRICT_MAX_COLUMNS);
                        for _ in 0..extra {
                            row_cells.push(SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: empty_strict_node(0, ctx),
                            });
                            row_cell_bgs.push(PaintToken::Inherit);
                        }
                    }

                    if is_plain_eqalignno {
                        let tag_cell = if row_cells.len() == 3 {
                            row_cells.pop()
                        } else {
                            None
                        };
                        if row_cells.len() < row_cell_bgs.len() {
                            row_cell_bgs.truncate(row_cells.len());
                        }
                        let r_tag = if let Some(tc) = tag_cell
                            && !is_empty_cell(&tc.node)
                        {
                            let zero_tc = super::rebase_item_span(tc, 0, 0);
                            RowTagSpec {
                                explicit_tag: Some((String::new(), zero_tc, true)),
                                ..RowTagSpec::default()
                            }
                        } else {
                            RowTagSpec {
                                no_tag: true,
                                ..RowTagSpec::default()
                            }
                        };
                        row_tags.push(r_tag);
                        row_forms.push(current_strict_tag_form(ctx));
                    }

                    if let Some(p) = pairs_limit
                        && row_cells.len() > 2 * p
                    {
                        if is_xalignat_err {
                            ctx.strict_err_at(
                                "XalignOverflow",
                                format!("Extra & in row of {env_name}"),
                                eof_off,
                            );
                        } else {
                            ctx.strict_err_at("ExtraAmp", "Extra & on this line", eof_off);
                        }
                        break;
                    }
                    if is_multline_strict && row_cells.len() != 1 {
                        ctx.strict_err_at(
                            "MultlineRowsOneCol",
                            "The rows within the multline environment must have exactly one column",
                            eof_off,
                        );
                        break;
                    }

                    let r_idx = rows_out.len();
                    if r_idx > 0 && adj.0 != 0.0 {
                        let prev_abs = row_abs_gaps[r_idx - 1];
                        let add = if prev_abs { adj.0 * adj.2 } else { adj.0 };
                        rows_out[r_idx - 1].extra_space.value = rows_out[r_idx - 1]
                            .extra_space
                            .value
                            .saturating_add(em_from_f32(add));
                    }

                    max_cols = max_cols.max(row_cells.len());
                    row_intertexts.push(false);
                    row_abs_gaps.push(false);
                    row_shoves.push(shove);
                    rows_out.push(TableRow {
                        cells: std::mem::take(&mut row_cells).into(),
                        extra_space: SemDim::font_em(em_from_f32(adj.1)),
                        row_surface: r_color,
                        cell_surfaces: std::mem::take(&mut row_cell_bgs).into(),
                        col0_placement: if is_multline_any { shove } else { None },
                    });
                    h_rules.push(StrokeKind::None);
                    h_runs.push(Vec::new());

                    if taggable && !single_tag {
                        let t_form = current_strict_tag_form(ctx);
                        if let Some(s) = ctx.strict.as_deref_mut() {
                            row_tags.push(s.tag_scope.take_row_tag());
                            row_forms.push(t_form);
                        }
                    }
                } else if row_jot_extra_em != 0
                    && let Some(last_r) = rows_out.last_mut()
                {
                    // Trailing `\\` added `row_jot_extra_em` to the final row; strip it back off!
                    last_r.extra_space.value =
                        last_r.extra_space.value.saturating_sub(row_jot_extra_em);
                }

                if taggable && single_tag {
                    let t_form = current_strict_tag_form(ctx);
                    if let Some(s) = ctx.strict.as_deref_mut() {
                        row_tags.push(s.tag_scope.take_row_tag());
                        row_forms.push(t_form);
                    }
                }
                break;
            }
        }
    }

    // Pop strict state frames (`align_stack`, `colortbl_open_cells`, `tag_scope`)!
    let mut extracted_col_colors: Vec<PaintToken> = Vec::new();
    ctx.depth = ctx.depth.saturating_sub(1);
    if let (Some((ps, po, pi, pnp, pns, prs, pb, pcell)), Some(s)) =
        (saved_state, ctx.strict.as_deref_mut())
    {
        if let Some(popped_al) = s.align_stack.pop() {
            extracted_col_colors = popped_al
                .col_colors
                .into_iter()
                .map(|c| c.unwrap_or(PaintToken::Inherit))
                .collect();
        }
        if is_array_ctx {
            s.colortbl_open_cells = s.colortbl_open_cells.saturating_sub(1);
        }
        if tags_started {
            s.tag_scope.end_env();
        }
        s.current_size_scale = ps;
        s.operator_letters = po;
        s.is_inner = pi;
        s.tag_scope.eqn_nestable_parent = pnp;
        s.tag_scope.eqn_nest_start = pns;
        s.tag_scope.eqn_at_root_start = prs;
        s.enclosing_boundary = pb;
        s.colortbl_pending_cell = pcell;
    }

    if ctx.has_strict_err() {
        return empty_strict_node(total_len, ctx);
    }

    // 3. Post-process `multline` / `multlined` row placements, leading empty `Ord`, and `multlined` kerns!
    if is_multline_any {
        let num_rows = rows_out.len();
        let is_multlined = env_name == "multlined";
        for (r, row) in rows_out.iter_mut().enumerate() {
            if row.col0_placement.is_none() {
                row.col0_placement = Some(if num_rows == 1 || r == 0 {
                    ColPlacement::Start
                } else if r + 1 == num_rows {
                    ColPlacement::End
                } else {
                    ColPlacement::Mid
                });
            }
            if let Some(cells_mut) = Arc::get_mut(&mut row.cells)
                && let Some(col0) = cells_mut.first_mut()
            {
                let mut wrapped = Vec::with_capacity(4);
                wrapped.push(make_zero_span_empty_ord(ctx));
                if is_multlined && num_rows > 1 && r + 1 == num_rows {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    wrapped.push(SemanticItem {
                        rel_src_start: 0,
                        src_len: 0,
                        node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(multlined_gaps.1))),
                    });
                }
                wrapped.push(SemanticItem {
                    rel_src_start: 0,
                    src_len: col0.src_len,
                    node: Arc::clone(&col0.node),
                });
                if is_multlined && num_rows > 1 && r == 0 {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    wrapped.push(SemanticItem {
                        rel_src_start: col0.src_len,
                        src_len: 0,
                        node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(multlined_gaps.0))),
                    });
                }
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                col0.node = Arc::new(SemanticNode::new(
                    col0.src_len,
                    SemanticKind::Row {
                        items: wrapped.into(),
                        is_brace_scope: false,
                        edit_zone: true,
                    },
                ));
            }
        }
    }

    // 4. Assemble `array_slots` / `cols` / `v_rules`!
    let is_subarray = matches!(env_name, "subarray" | "crampedsubarray");
    let mut array_slots: Option<Arc<[TableSlot]>> = None;
    if let Some(mut raw_slots) = raw_array_slots {
        let orig_user_cols = raw_slots
            .iter()
            .filter(|s| matches!(s, RawPreambleSlot::UserCol { .. }))
            .count();
        let mut user_col_count = orig_user_cols;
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

        let colsep = if is_subarray { 0 } else { 5 * ONE_PT };
        let dbl_half = em_from_f32(0.12);
        let mut pads: Vec<(EmUnit, EmUnit)> = Vec::with_capacity(raw_slots.len());
        let mut seen_u = 0usize;
        for s in &raw_slots {
            match s {
                RawPreambleSlot::UserCol { .. } => {
                    let p = if seen_u >= orig_user_cols && orig_user_cols == 0 {
                        (0, 0)
                    } else {
                        (colsep, colsep)
                    };
                    seen_u += 1;
                    pads.push(p);
                }
                RawPreambleSlot::ExtraCol {
                    double_rule_gap: true,
                    ..
                } => pads.push((dbl_half, dbl_half)),
                RawPreambleSlot::ExtraCol { .. } => pads.push((0, 0)),
            }
        }
        for (k, s) in raw_slots.iter().enumerate() {
            if matches!(
                s,
                RawPreambleSlot::ExtraCol {
                    unspaced: true,
                    double_rule_gap: false,
                    ..
                }
            ) {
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
        let mut table_slots = Vec::with_capacity(raw_slots.len());
        let sep_err_off = strict_offset(ctx, hdr_abs_end);

        for (k, raw_slot) in raw_slots.into_iter().enumerate() {
            let (lpad, rpad) = pads[k];
            match raw_slot {
                RawPreambleSlot::UserCol { align, .. } => {
                    let c_idx = seen_user_cols;
                    seen_user_cols += 1;
                    cols.push(ColSpec {
                        align,
                        gap_after: SemDim::ZERO,
                    });
                    table_slots.push(TableSlot::UserCol {
                        col_idx: c_idx,
                        align,
                        left_pad_em: lpad,
                        right_pad_em: rpad,
                    });
                }
                RawPreambleSlot::ExtraCol { src, .. } => {
                    let min_user_cols = seen_user_cols.max(1);
                    let item = if src.trim().is_empty() {
                        None
                    } else {
                        let slot_active = !rows_out.is_empty()
                            && (seen_user_cols == 0
                                || rows_out.iter().any(|r| r.cells.len() >= seen_user_cols));
                        if slot_active && template_has_unbraced_rowbreak(&src) {
                            ctx.strict_err_at(
                                "MaxTemplateSubs",
                                "Maximum template substitutions exceeded; is there an invalid use of \\\\ in the template?",
                                sep_err_off,
                            );
                            return empty_strict_node(total_len, ctx);
                        }
                        let sep_items = lower_strict_math_snippet(&src, sep_err_off, ctx).await;
                        if ctx.has_strict_err() {
                            return empty_strict_node(total_len, ctx);
                        }
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        Some(SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: Arc::new(SemanticNode::new(
                                0,
                                SemanticKind::Row {
                                    items: sep_items.into(),
                                    is_brace_scope: true,
                                    edit_zone: false,
                                },
                            )),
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
                if matches!(
                    env_name,
                    "split"
                        | "alignat"
                        | "alignat*"
                        | "alignedat"
                        | "eqalign"
                        | "eqalignno"
                        | "leqalignno"
                ) {
                    SemDim::ZERO
                } else {
                    SemDim::font_em(ONE_EM)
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

    // 5. `numcases` / `subnumcases` left-hand side + display brace (`cases/configuration.rs:95-122`)!
    let mut sides: Option<Box<[SemanticItem; 2]>> = None;
    if let Some(lhs_src) = numcases_lhs {
        let lhs_err_off = strict_offset(ctx, end_abs_end);
        let lhs_items = lower_strict_math_snippet(&lhs_src, lhs_err_off, ctx).await;
        if ctx.has_strict_err() {
            return empty_strict_node(total_len, ctx);
        }
        if let Some(s) = ctx.strict.as_deref_mut() {
            let lhs_label = std::mem::take(&mut s.tag_scope.current.label);
            if !lhs_label.is_empty() {
                s.tag_scope.formula_labels.insert(lhs_label.clone());
                if let Some(first_unlabeled) =
                    row_tags.iter_mut().find(|t| !t.no_tag && t.label.is_none())
                {
                    first_unlabeled.label = Some(lhs_label);
                }
            }
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(5);
        let mut lhs_group = Vec::with_capacity(lhs_items.len() + 2);
        lhs_group.push(SemanticItem {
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
        });
        lhs_group.extend(lhs_items);
        lhs_group.push(make_zero_span_empty_ord(ctx));

        let lhs_group_item = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Row {
                    items: lhs_group.into(),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            )),
        };
        let brace_item = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::DisplayDelimiter {
                    delim: Some('{'),
                    open: true,
                    numcases: true,
                },
            )),
        };
        let left_side = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Row {
                    items: Arc::from([lhs_group_item, brace_item]),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            )),
        };
        let right_side = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: empty_strict_node(0, ctx),
        };
        open_delim = None;
        sides = Some(Box::new([left_side, right_side]));
    }

    let h_rule_runs = h_runs
        .iter()
        .any(|r| r.len() > 1)
        .then(|| h_runs.into_iter().map(Arc::from).collect::<Vec<_>>().into());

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
        col_surfaces: extracted_col_colors.into(),
        h_rules: h_rules.into(),
        h_rule_runs,
        v_rules: v_rules.into(),
        is_pair_alignment,
        mathstrut,
        intertexts: if row_intertexts.iter().any(|&b| b) {
            row_intertexts.into()
        } else {
            Arc::from([])
        },
        sides,
    };

    if is_eqn_display && let Some(s) = ctx.strict.as_deref_mut() {
        let sub_numbered = env_name == "subnumcases" || s.tag_scope.subequations_depth > 0;
        s.tag_scope.top_equation = Some(EquationEnvSpec {
            kind: eqn_kind,
            numbered: eqn_numbered,
            sub_numbered,
            tags_left: eqn_tags_left,
            spacing: eqn_spacing,
            table: Some(Box::new(spec.clone())),
            tags: row_tags,
            tag_forms: row_forms,
            shoves: row_shoves,
        });
        s.tag_scope.produced_equation_node = true;
    }

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let table_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Table(Box::new(spec)),
    ));

    if env_name == "plaincases" {
        let thin_dim = SemDim::math_mu(em_ratio(ONE_EM, 3, 18));
        let thin_left = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(thin_dim))),
        };
        let tbl_item = SemanticItem {
            rel_src_start: 0,
            src_len: total_len,
            node: table_node,
        };
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
        let seg_row = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([thin_left, tbl_item]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        return Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::DelimGroup {
                open_delim: Some('{'),
                open_span: (0, 0),
                segments: Arc::from([SemanticItem {
                    rel_src_start: 0,
                    src_len: total_len,
                    node: seg_row,
                }]),
                middles: Arc::from(&[][..]),
                close_delim: None,
                close_span: (total_len, 0),
            },
        ));
    }

    if is_smallmatrix || is_plain_matrix {
        let thin_dim = SemDim::math_mu(em_ratio(ONE_EM, 3, 18));
        let empty_ord = make_zero_span_empty_ord(ctx);
        let thin_left = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(thin_dim))),
        };
        let thin_right = SemanticItem {
            rel_src_start: total_len,
            src_len: 0,
            node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(thin_dim))),
        };
        let tbl_item = SemanticItem {
            rel_src_start: 0,
            src_len: total_len,
            node: table_node,
        };
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
        let small_row = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([empty_ord, thin_left, tbl_item, thin_right]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        if env_name == "plainpmatrix" {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            return Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::DelimGroup {
                    open_delim: Some('('),
                    open_span: (0, 0),
                    segments: Arc::from([SemanticItem {
                        rel_src_start: 0,
                        src_len: total_len,
                        node: small_row,
                    }]),
                    middles: Arc::from(&[][..]),
                    close_delim: Some(')'),
                    close_span: (total_len, 0),
                },
            ));
        }
        if let Some((sm_open, sm_close)) = smallmatrix_fences {
            let delim_node = Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::DelimGroup {
                    open_delim: sm_open,
                    open_span: (0, 0),
                    segments: Arc::from([SemanticItem {
                        rel_src_start: 0,
                        src_len: total_len,
                        node: small_row,
                    }]),
                    middles: Arc::from(&[][..]),
                    close_delim: sm_close,
                    close_span: (total_len, 0),
                },
            ));
            let empty_ord2 = make_zero_span_empty_ord(ctx);
            let open_atom = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::ClassOverride {
                        class: SemAtomClass::Open,
                        body: empty_ord2,
                    },
                )),
            };
            let close_atom = SemanticItem {
                rel_src_start: 0,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::ClassOverride {
                        class: SemAtomClass::Close,
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: total_len,
                            node: delim_node,
                        },
                    },
                )),
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
            return Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: Arc::from([open_atom, close_atom]),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            ));
        }
        return small_row;
    }

    table_node
}

fn template_has_unbraced_rowbreak(src: &str) -> bool {
    let mut depth = 0isize;
    for tok in lex_tokens(src) {
        match tok.kind() {
            TokenKind::OpenBrace => depth += 1,
            TokenKind::CloseBrace => depth = (depth - 1).max(0),
            TokenKind::ControlChar if depth == 0 && tok.as_str() == "\\\\" => return true,
            TokenKind::ControlWord
                if depth == 0 && matches!(tok.as_str(), "\\cr" | "\\newline") =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Validates and consumes header arguments of a built-in environment on `stream` before scanning
/// for `\end{env_name}`, returning `(reconstructed_header_args, new_end_rel)` on success.
pub(super) fn validate_strict_builtin_env_header(
    env_name: &str,
    mut cur_end: u32,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<(String, u32)> {
    let cmd_label = format!("\\begin{{{env_name}}}");
    let mut hdr_out = String::new();

    match env_name {
        "array" | "darray" => {
            if let Some((pos_s, b_end)) =
                super::commands::read_optional_bracket_checked(stream, cur_end, ctx)
            {
                cur_end = b_end;
                let compact: String = pos_s.chars().filter(|c| !c.is_whitespace()).collect();
                if let Some(bad_c) = compact
                    .chars()
                    .find(|&c| !matches!(c, 't' | 'b' | 'm' | 'c'))
                {
                    ctx.strict_err_at(
                        "BadBreakAlign",
                        format!("Invalid alignment character: {bad_c}"),
                        stream.err_offset(ctx),
                    );
                    return None;
                }
                if compact.chars().count() > 1 {
                    ctx.strict_err_at(
                        "TooManyAligns",
                        format!("Too many alignment characters: {pos_s}"),
                        stream.err_offset(ctx),
                    );
                    return None;
                }
                hdr_out.push('[');
                hdr_out.push_str(&pos_s);
                hdr_out.push(']');
            } else if ctx.has_strict_err() {
                return None;
            }
            let (pre_s, p_end) =
                super::commands::read_raw_arg_text_checked(stream, cur_end, &cmd_label, ctx)?;
            cur_end = p_end;
            let pre_err_off = stream.err_offset(ctx);
            if let Err((err_id, err_msg)) = parse_strict_array_preamble(&pre_s, ctx) {
                ctx.strict_err_at(err_id, err_msg, pre_err_off);
                return None;
            }
            hdr_out.push('{');
            hdr_out.push_str(&pre_s);
            hdr_out.push('}');
        }
        "subarray" | "crampedsubarray" => {
            let (pre_s, p_end) =
                super::commands::read_raw_arg_text_checked(stream, cur_end, &cmd_label, ctx)?;
            cur_end = p_end;
            let pre_err_off = stream.err_offset(ctx);
            if let Err((err_id, err_msg)) = parse_strict_array_preamble(&pre_s, ctx) {
                ctx.strict_err_at(err_id, err_msg, pre_err_off);
                return None;
            }
            hdr_out.push('{');
            hdr_out.push_str(&pre_s);
            hdr_out.push('}');
        }
        "alignat" | "alignat*" | "alignedat" => {
            if env_name == "alignedat" {
                if let Some((pos_s, b_end)) =
                    super::commands::read_optional_bracket_checked(stream, cur_end, ctx)
                {
                    cur_end = b_end;
                    hdr_out.push('[');
                    hdr_out.push_str(&pos_s);
                    hdr_out.push(']');
                } else if ctx.has_strict_err() {
                    return None;
                }
            }
            let (n_s, n_end) =
                super::commands::read_raw_arg_text_checked(stream, cur_end, &cmd_label, ctx)?;
            cur_end = n_end;
            if n_s.bytes().any(|b| !b.is_ascii_digit()) {
                ctx.strict_err_at(
                    "PositiveIntegerArg",
                    format!("Argument to {cmd_label} must be a positive integer"),
                    stream.err_offset(ctx),
                );
                return None;
            }
            hdr_out.push('{');
            hdr_out.push_str(&n_s);
            hdr_out.push('}');
        }
        "xalignat" | "xalignat*" | "xxalignat" => {
            let (n_s, n_end) =
                super::commands::read_raw_arg_text_checked(stream, cur_end, &cmd_label, ctx)?;
            cur_end = n_end;
            if n_s.bytes().any(|b| !b.is_ascii_digit()) {
                ctx.strict_err_at(
                    "PositiveIntegerArg",
                    format!("Argument to {cmd_label} must be a positive integer"),
                    stream.err_offset(ctx),
                );
                return None;
            }
            hdr_out.push('{');
            hdr_out.push_str(&n_s);
            hdr_out.push('}');
        }
        "numcases" | "subnumcases" => {
            let (lhs_s, l_end) =
                super::commands::read_raw_arg_text_checked(stream, cur_end, &cmd_label, ctx)?;
            cur_end = l_end;
            hdr_out.push('{');
            hdr_out.push_str(&lhs_s);
            hdr_out.push('}');
        }
        _ => {}
    }

    Some((hdr_out, cur_end))
}
