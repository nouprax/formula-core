//! Built-in TeX / MathJax / `amsmath` command handlers, macro definition/expansion,
//! script attachment, and design-token `PaintToken` resolution.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{
    ColPlacement, DefPatPart, EmUnit, FontChoice, Hasher128, LowerCtx, MacroDef, MathLevel, ONE_EM,
    ONE_PT, PaintToken, PendingInfix, SLANT_CROSS, SLANT_DOWN, SLANT_UP, ScopeMode, ScopeOut,
    SemAtomClass, SemDim, SemLimits, SemanticItem, SemanticKind, SemanticNode, StopCond,
    StopReason, StreamItem, SymKind, ThemeSlot, TokenStream, UserEnvDef, Variant, accent_command,
    classify_char, collect_expanded_brace_group, collect_expanded_cmd_group, em_from_f32, em_ratio,
    is_empty_brace_row, large_operator, lower_scope_cached, lower_stream_until, negated,
    operator_name, space_command, style_char, symbol_command,
};
use crate::ast::{AtomClass, Length, LengthUnit, Limits};
use crate::cst::{
    CstElement, CstToken, NodeKind, TokenKind, lex_tokens, parse_cst, parse_cst_tokens,
};
use crate::semantic::{DimUnit, TableRow, TableSpec, VertAnchor};

#[inline]
pub(super) fn split_control_word_name(raw: &str) -> (&str, bool) {
    let rest = raw.strip_prefix('\\').unwrap_or(raw);
    if let Some(prim) = rest.strip_prefix("@builtin@") {
        (prim, true)
    } else {
        (rest, false)
    }
}

pub(super) fn conv_atom_class(cls: AtomClass) -> SemAtomClass {
    match cls {
        AtomClass::Ord => SemAtomClass::Ord,
        AtomClass::Op => SemAtomClass::Op,
        AtomClass::Bin => SemAtomClass::Bin,
        AtomClass::Rel => SemAtomClass::Rel,
        AtomClass::Open => SemAtomClass::Open,
        AtomClass::Close => SemAtomClass::Close,
        AtomClass::Punct => SemAtomClass::Punct,
        AtomClass::Inner => SemAtomClass::Inner,
    }
}

pub(super) fn conv_limits(lim: Limits) -> SemLimits {
    match lim {
        Limits::Display => SemLimits::AutoDisp,
        Limits::Always => SemLimits::AboveBelow,
        Limits::Never => SemLimits::Side,
    }
}

pub(super) fn conv_ast_length(len: Length) -> SemDim {
    let val = em_from_f32(len.em);
    let unit = match len.unit {
        LengthUnit::Font => DimUnit::FontEm,
        LengthUnit::Math => DimUnit::MathMu,
        LengthUnit::Absolute => DimUnit::FixedEm,
    };
    SemDim { value: val, unit }
}

pub(super) fn font_choice_to_variant(fc: FontChoice) -> Option<Variant> {
    Some(match fc {
        FontChoice::DefaultMath => return None,
        FontChoice::Roman => Variant::Normal,
        FontChoice::Bold => Variant::Bold,
        FontChoice::Italic => Variant::Italic,
        FontChoice::BoldItalic => Variant::BoldItalic,
        FontChoice::Cal | FontChoice::ScriptFont => Variant::Script,
        FontChoice::BoldCal => Variant::BoldScript,
        FontChoice::Frak => Variant::Fraktur,
        FontChoice::BoldFrak => Variant::BoldFraktur,
        FontChoice::DoubleStruck => Variant::DoubleStruck,
        FontChoice::Sans => Variant::SansSerif,
        FontChoice::SansBold => Variant::SansSerifBold,
        FontChoice::SansItalic => Variant::SansSerifItalic,
        FontChoice::Mono => Variant::Monospace,
    })
}

pub(super) fn make_math_char_item(
    ch: char,
    rel_start: u32,
    src_len: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let (mapped_ch, ac, kind) = classify_char(ch);
    make_symbol_item(
        mapped_ch,
        conv_atom_class(ac),
        kind,
        rel_start,
        src_len,
        mode,
        ctx,
    )
}

pub(super) fn make_symbol_item(
    ch: char,
    class: SemAtomClass,
    kind: SymKind,
    rel_start: u32,
    src_len: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let var = font_choice_to_variant(mode.font);
    let styled_ch = style_char(ch, kind, var, mode.bold_mode);
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Sym {
                raw_ch: ch,
                styled_ch,
                font: mode.font,
                bold_mode: mode.bold_mode,
                in_text: false,
                class,
            },
        )),
    }
}

fn extract_verb_body_and_prefix(span: &str) -> (&str, u32) {
    let Some(after_verb) = span.strip_prefix("\\verb") else {
        return ("", 0);
    };
    let (starred, rest) = if let Some(s) = after_verb.strip_prefix('*') {
        (true, s)
    } else {
        (false, after_verb)
    };
    let mut chars = rest.chars();
    let Some(delim) = chars.next() else {
        return ("", span.len() as u32);
    };
    let prefix_len = 5 + u32::from(starred) + (delim.len_utf8() as u32);
    let body = chars.as_str();
    let body = body.strip_suffix(delim).unwrap_or(body);
    (body, prefix_len)
}

pub(super) fn build_verb_text_run(
    raw_verb_span: &str,
    rel_start: u32,
    src_len: u32,
    is_expanded: bool,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let (text, prefix_len) = extract_verb_body_and_prefix(raw_verb_span);
    let map_1to1 = !is_expanded && prefix_len.saturating_add(text.len() as u32) <= src_len;
    let mut children = Vec::with_capacity(text.len());
    let mut byte_off = prefix_len;
    for ch in text.chars() {
        let clen = ch.len_utf8() as u32;
        let (ch_rel, ch_len) = if map_1to1 {
            (byte_off, clen)
        } else {
            (0, src_len)
        };
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        children.push(SemanticItem {
            rel_src_start: ch_rel,
            src_len: ch_len,
            node: Arc::new(SemanticNode::new(
                ch_len,
                SemanticKind::Sym {
                    raw_ch: ch,
                    styled_ch: crate::variants::styled(ch, Variant::Monospace),
                    font: FontChoice::Mono,
                    bold_mode: false,
                    in_text: true,
                    class: SemAtomClass::Ord,
                },
            )),
        });
        byte_off = byte_off.saturating_add(clen);
    }
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Row {
                items: children.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    }
}

pub(super) fn build_mono_text_run(
    text: &str,
    rel_start: u32,
    src_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let mut children = Vec::with_capacity(text.len());
    for ch in text.chars() {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        children.push(SemanticItem {
            rel_src_start: 0,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::Sym {
                    raw_ch: ch,
                    styled_ch: crate::variants::styled(ch, Variant::Monospace),
                    font: FontChoice::Mono,
                    bold_mode: false,
                    in_text: true,
                    class: SemAtomClass::Ord,
                },
            )),
        });
    }
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Row {
                items: children.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    }
}

// ============================================================================
// Text Mode Token Lowering (`\text{...}`, `$...$` inline math, CJK `TextFallback`)
// ============================================================================

#[allow(clippy::too_many_arguments)]
pub(super) fn lower_text_token(
    tok: CstToken,
    rel_start: u32,
    src_len: u32,
    is_expanded: bool,
    stream: &mut TokenStream,
    mode: &mut ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    items: &mut Vec<SemanticItem>,
) {
    match tok.kind() {
        TokenKind::Comment => {}
        TokenKind::OpenBrace => {
            let group_toks = collect_expanded_brace_group(stream);
            let mut sub_stream = TokenStream::from_expanded_tokens(&group_toks, 0, src_len);
            let sub_env = ctx.env.clone();
            let mut saved_local = ctx.local_delta.clone();
            let saved_global = std::mem::take(&mut ctx.global_delta);
            let (sub_items, _) = lower_stream_until(&mut sub_stream, *mode, ctx, StopCond::None);
            let inner_global = std::mem::replace(&mut ctx.global_delta, saved_global);
            *ctx.env = sub_env;
            if inner_global.has_entries() {
                ctx.env.merge_from(&inner_global);
                ctx.global_delta.merge_from(&inner_global);
                saved_local.merge_from(&inner_global);
            }
            ctx.local_delta = saved_local;
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            items.push(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Row {
                        items: sub_items.into(),
                        is_brace_scope: true,
                        edit_zone: false,
                    },
                )),
            });
        }
        TokenKind::CloseBrace => {
            ctx.issue("stray-brace", "unexpected '}'", rel_start, src_len);
        }
        TokenKind::DollarMark => {
            // Inline `$...$` math inside `\text{...}` — preserve individual item spans!
            let delim = tok.as_str();
            let mut math_stream_items = Vec::new();
            let mut end_rel = rel_start.saturating_add(src_len);
            while let Some(next_it) = stream.next() {
                end_rel = next_it.rel_start().saturating_add(next_it.src_len());
                if next_it
                    .as_token()
                    .is_some_and(|t| t.kind() == TokenKind::DollarMark && t.as_str() == delim)
                {
                    break;
                }
                math_stream_items.push(next_it.rebased(rel_start));
            }
            let math_mode = ScopeMode {
                in_text: false,
                font: FontChoice::DefaultMath,
                bold_mode: false,
            };
            let span_len = end_rel.saturating_sub(rel_start);
            if ctx.depth > super::MAX_NESTING {
                ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                ctx.issue(
                    "max-depth",
                    "maximum TeX nesting depth exceeded",
                    rel_start,
                    span_len,
                );
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: span_len,
                    node: Arc::new(SemanticNode::new(
                        span_len,
                        SemanticKind::Malformed {
                            label: "max nesting exceeded".into(),
                        },
                    )),
                });
                return;
            }
            let mut math_stream = TokenStream::from_items(math_stream_items);
            let saved_abs = ctx.scope_abs_base;
            let issue_mark = ctx.rel_issues.len();
            ctx.scope_abs_base = saved_abs.saturating_add(rel_start);
            let saved_env = ctx.env.clone();
            let mut saved_local = ctx.local_delta.clone();
            let saved_global = std::mem::take(&mut ctx.global_delta);
            ctx.depth += 1;
            ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
            let (math_items, _) =
                lower_stream_until(&mut math_stream, math_mode, ctx, StopCond::None);
            ctx.depth -= 1;
            let inner_global = std::mem::replace(&mut ctx.global_delta, saved_global);
            *ctx.env = saved_env;
            if inner_global.has_entries() {
                ctx.env.merge_from(&inner_global);
                ctx.global_delta.merge_from(&inner_global);
                saved_local.merge_from(&inner_global);
            }
            ctx.local_delta = saved_local;
            ctx.scope_abs_base = saved_abs;
            for iss in &mut ctx.rel_issues[issue_mark..] {
                iss.utf8_offset = iss.utf8_offset.saturating_add(rel_start);
            }
            let init_style = if delim == "$$" {
                MathLevel::Disp
            } else {
                MathLevel::Inline
            };
            let mut row_items = Vec::with_capacity(math_items.len() + 1);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            row_items.push(SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::StyleChange {
                        style: Some(init_style),
                        cramped: Some(false),
                        scale_factor: None,
                        ink: None,
                        non_script: false,
                    },
                )),
            });
            row_items.extend(math_items);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            items.push(SemanticItem {
                rel_src_start: rel_start,
                src_len: span_len,
                node: Arc::new(SemanticNode::new(
                    span_len,
                    SemanticKind::Row {
                        items: row_items.into(),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                )),
            });
        }
        TokenKind::Whitespace | TokenKind::TildeSpace => {
            let breakable = tok.kind() == TokenKind::Whitespace;
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            items.push(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::WordSpace { breakable },
                )),
            });
        }
        TokenKind::ControlChar => {
            let (s, is_frozen_builtin) = split_control_word_name(tok.as_str());
            if !is_frozen_builtin
                && !s.is_empty()
                && let Some(mac) = ctx.probe_macro(s)
            {
                if ctx.budget.expansions >= super::MAX_EXPANSIONS {
                    ctx.issue(
                        "macro-loop",
                        format!("macro expansion limit exceeded at \\{s}"),
                        rel_start,
                        src_len,
                    );
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    items.push(SemanticItem {
                        rel_src_start: rel_start,
                        src_len,
                        node: Arc::new(SemanticNode::new(
                            src_len,
                            SemanticKind::Malformed {
                                label: format!("\\{s}"),
                            },
                        )),
                    });
                    return;
                }
                ctx.budget.expansions += 1;
                let Some((expanded_toks, total_end)) =
                    expand_macro_invocation(&mac, stream, rel_start, src_len, ctx)
                else {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    items.push(SemanticItem {
                        rel_src_start: rel_start,
                        src_len,
                        node: Arc::new(SemanticNode::new(
                            src_len,
                            SemanticKind::Malformed {
                                label: format!("\\{s}"),
                            },
                        )),
                    });
                    return;
                };
                stream.push_expanded_tokens(
                    &expanded_toks,
                    rel_start,
                    total_end.saturating_sub(rel_start),
                );
                return;
            }
            if s == " " {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node: Arc::new(SemanticNode::new(
                        src_len,
                        SemanticKind::Kern(SemDim::font_em(ONE_EM / 4)),
                    )),
                });
            } else if matches!(s, "(" | "[") {
                let close_suffix = if s == "(" { ")" } else { "]" };
                let init_style = if s == "[" {
                    MathLevel::Disp
                } else {
                    MathLevel::Inline
                };
                let mut end_rel = rel_start.saturating_add(src_len);
                let mut math_stream_items = Vec::new();
                while let Some(next_it) = stream.next() {
                    end_rel = next_it.rel_start().saturating_add(next_it.src_len());
                    if next_it.as_token().is_some_and(|t| {
                        t.kind() == TokenKind::ControlChar
                            && split_control_word_name(t.as_str()).0 == close_suffix
                    }) {
                        break;
                    }
                    math_stream_items.push(next_it.rebased(rel_start));
                }
                let span_len = end_rel.saturating_sub(rel_start);
                if ctx.depth > super::MAX_NESTING {
                    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                    ctx.issue(
                        "max-depth",
                        "maximum TeX nesting depth exceeded",
                        rel_start,
                        span_len,
                    );
                    return;
                }
                let math_mode = ScopeMode {
                    in_text: false,
                    font: FontChoice::DefaultMath,
                    bold_mode: false,
                };
                let mut math_stream = TokenStream::from_items(math_stream_items);
                let saved_abs = ctx.scope_abs_base;
                let issue_mark = ctx.rel_issues.len();
                ctx.scope_abs_base = saved_abs.saturating_add(rel_start);
                ctx.depth += 1;
                ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                let (math_items, _) = ctx.with_local_group(|ctx| {
                    lower_stream_until(&mut math_stream, math_mode, ctx, StopCond::None)
                });
                ctx.depth -= 1;
                ctx.scope_abs_base = saved_abs;
                for iss in &mut ctx.rel_issues[issue_mark..] {
                    iss.utf8_offset = iss.utf8_offset.saturating_add(rel_start);
                }
                let mut row_items = Vec::with_capacity(math_items.len() + 1);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                row_items.push(SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::StyleChange {
                            style: Some(init_style),
                            cramped: Some(false),
                            scale_factor: None,
                            ink: None,
                            non_script: false,
                        },
                    )),
                });
                row_items.extend(math_items);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: span_len,
                    node: Arc::new(SemanticNode::new(
                        span_len,
                        SemanticKind::Row {
                            items: row_items.into(),
                            is_brace_scope: true,
                            edit_zone: true,
                        },
                    )),
                });
            } else if s == "\\" {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node: Arc::new(SemanticNode::new(src_len, SemanticKind::LineBreak)),
                });
            } else if let Some(sp) = space_command(s) {
                let dim = conv_ast_length(sp);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node: Arc::new(SemanticNode::new(src_len, SemanticKind::Kern(dim))),
                });
            } else if let Some(ch) = s.chars().next() {
                items.push(make_text_char_item(ch, rel_start, src_len, *mode, ctx));
            }
        }
        TokenKind::ControlWord => {
            let (name, is_frozen_builtin) = split_control_word_name(tok.as_str());
            if !is_frozen_builtin && let Some(mac) = ctx.probe_macro(name) {
                if ctx.budget.expansions >= super::MAX_EXPANSIONS {
                    ctx.issue(
                        "macro-loop",
                        format!("macro expansion limit exceeded at \\{name}"),
                        rel_start,
                        src_len,
                    );
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    items.push(SemanticItem {
                        rel_src_start: rel_start,
                        src_len,
                        node: Arc::new(SemanticNode::new(
                            src_len,
                            SemanticKind::Malformed {
                                label: format!("\\{name}"),
                            },
                        )),
                    });
                    return;
                }
                ctx.budget.expansions += 1;
                let Some((expanded_toks, total_end)) =
                    expand_macro_invocation(&mac, stream, rel_start, src_len, ctx)
                else {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    items.push(SemanticItem {
                        rel_src_start: rel_start,
                        src_len,
                        node: Arc::new(SemanticNode::new(
                            src_len,
                            SemanticKind::Malformed {
                                label: format!("\\{name}"),
                            },
                        )),
                    });
                    return;
                };
                stream.push_expanded_tokens(
                    &expanded_toks,
                    rel_start,
                    total_end.saturating_sub(rel_start),
                );
                return;
            }
            if let Some(decl_font) = match_font_declaration(name) {
                mode.font = decl_font;
                if stream
                    .peek()
                    .and_then(StreamItem::as_token)
                    .is_some_and(|t| t.kind() == TokenKind::Whitespace)
                {
                    stream.next();
                }
                return;
            }
            if let Some(sw) = match_style_or_size_switch(name) {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node: Arc::new(SemanticNode::new(src_len, sw)),
                });
                if stream
                    .peek()
                    .and_then(StreamItem::as_token)
                    .is_some_and(|t| t.kind() == TokenKind::Whitespace)
                {
                    stream.next();
                }
                return;
            }
            if let Some(sp) = space_command(name) {
                let dim = conv_ast_length(sp);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node: Arc::new(SemanticNode::new(src_len, SemanticKind::Kern(dim))),
                });
                if stream
                    .peek()
                    .and_then(StreamItem::as_token)
                    .is_some_and(|t| t.kind() == TokenKind::Whitespace)
                {
                    stream.next();
                }
                return;
            }
            match name {
                "textbf" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::Bold,
                        bold_mode: false,
                    };
                    if let Some(arg) = read_math_arg(stream, sub_mode, ctx, rel_start + src_len) {
                        items.push(arg);
                    }
                }
                "textit" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::Italic,
                        bold_mode: false,
                    };
                    if let Some(arg) = read_math_arg(stream, sub_mode, ctx, rel_start + src_len) {
                        items.push(arg);
                    }
                }
                "emph" => {
                    let next_font = if mode.font == FontChoice::Italic {
                        FontChoice::Roman
                    } else {
                        FontChoice::Italic
                    };
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: next_font,
                        bold_mode: false,
                    };
                    if let Some(arg) = read_math_arg(stream, sub_mode, ctx, rel_start + src_len) {
                        items.push(arg);
                    }
                }
                "textrm" | "textnormal" | "textup" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::Roman,
                        bold_mode: false,
                    };
                    if let Some(arg) = read_math_arg(stream, sub_mode, ctx, rel_start + src_len) {
                        items.push(arg);
                    }
                }
                "text" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: if mode.font == FontChoice::DefaultMath {
                            FontChoice::Roman
                        } else {
                            mode.font
                        },
                        bold_mode: false,
                    };
                    if let Some(arg) = read_math_arg(stream, sub_mode, ctx, rel_start + src_len) {
                        items.push(arg);
                    }
                }
                "textsf" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::Sans,
                        bold_mode: false,
                    };
                    if let Some(arg) = read_math_arg(stream, sub_mode, ctx, rel_start + src_len) {
                        items.push(arg);
                    }
                }
                "texttt" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::Mono,
                        bold_mode: false,
                    };
                    if let Some(arg) = read_math_arg(stream, sub_mode, ctx, rel_start + src_len) {
                        items.push(arg);
                    }
                }
                "newline" | "break" | "cr" => {
                    if stream
                        .peek()
                        .and_then(StreamItem::as_token)
                        .is_some_and(|t| t.kind() == TokenKind::Whitespace)
                    {
                        stream.next();
                    }
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    items.push(SemanticItem {
                        rel_src_start: rel_start,
                        src_len,
                        node: Arc::new(SemanticNode::new(src_len, SemanticKind::LineBreak)),
                    });
                }
                "textcolor" | "color" | "colorbox" | "fcolorbox" | "fbox" | "framebox"
                | "makebox" | "mbox" | "hbox" | "hspace" | "kern" | "hskip" | "phantom"
                | "hphantom" | "vphantom" | "smash" | "llap" | "rlap" | "clap" | "textllap"
                | "textrlap" | "textclap" | "rule" | "Rule" | "Space" | "strut" | "TeX"
                | "LaTeX" | "ce" | "pu" | "href" | "class" | "cssId" | "data" | "style"
                | "texttip" | "mathtip" | "toggle" | "unicode" | "U" | "char" => {
                    if let Some(it) =
                        dispatch_math_command(name, rel_start, src_len, stream, *mode, ctx)
                    {
                        items.push(it);
                    }
                }
                _ => {
                    // Skip spaces after control word in text mode per TeX lexical rule.
                    if stream
                        .peek()
                        .and_then(StreamItem::as_token)
                        .is_some_and(|t| t.kind() == TokenKind::Whitespace)
                    {
                        stream.next();
                    }
                    if let Some((ch, _, _)) = symbol_command(name) {
                        items.push(make_text_char_item(ch, rel_start, src_len, *mode, ctx));
                    }
                }
            }
        }
        TokenKind::VerbSpan => {
            items.push(build_verb_text_run(
                tok.as_str(),
                rel_start,
                src_len,
                is_expanded,
                ctx,
            ));
        }
        _ => {
            for ch in tok.as_str().chars() {
                items.push(make_text_char_item(ch, rel_start, src_len, *mode, ctx));
            }
        }
    }
}

fn make_text_char_item(
    ch: char,
    rel_start: u32,
    src_len: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let font = if mode.font == FontChoice::DefaultMath {
        FontChoice::Roman
    } else {
        mode.font
    };
    let styled_ch = match font_choice_to_variant(font) {
        Some(v) if v != Variant::Normal => crate::variants::styled(ch, v),
        _ => ch,
    };
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Sym {
                raw_ch: ch,
                styled_ch,
                font,
                bold_mode: false,
                in_text: true,
                class: SemAtomClass::Ord,
            },
        )),
    }
}

// ============================================================================
// Post-Atom Script & Limit Attachment (`^`, `_`, `'`, `\limits`, `\nolimits`)
// ============================================================================

pub(super) fn attach_trailing_scripts(
    mut base: SemanticItem,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let mut sup: Option<SemanticItem> = None;
    let mut sub: Option<SemanticItem> = None;
    let mut prime_chars: Vec<(u32, u32)> = Vec::new();
    let script_mode = ScopeMode {
        in_text: false,
        font: mode.font,
        bold_mode: mode.bold_mode,
    };

    loop {
        stream.skip_ws_and_comments();
        let Some(peek) = stream.peek() else {
            break;
        };
        let Some(tok) = peek.as_token() else {
            break;
        };

        match tok.kind() {
            TokenKind::PrimeMark => {
                let it = stream.next().unwrap();
                prime_chars.push((it.rel_start(), it.src_len()));
            }
            TokenKind::ControlWord | TokenKind::ControlChar => {
                let (peek_cs, peek_frozen) = split_control_word_name(tok.as_str());
                let is_def_cmd =
                    tok.kind() == TokenKind::ControlWord && is_macro_def_command(peek_cs);
                if !peek_frozen
                    && !peek_cs.is_empty()
                    && !is_def_cmd
                    && let Some(mac) = ctx.probe_macro(peek_cs)
                {
                    if ctx.budget.expansions >= super::MAX_EXPANSIONS {
                        break;
                    }
                    let call_it = stream.next().unwrap();
                    let call_start = call_it.rel_start();
                    let call_len = call_it.src_len();
                    ctx.budget.expansions += 1;
                    let Some((expanded_toks, total_end)) =
                        expand_macro_invocation(&mac, stream, call_start, call_len, ctx)
                    else {
                        break;
                    };
                    stream.push_expanded_tokens(
                        &expanded_toks,
                        call_start,
                        total_end.saturating_sub(call_start),
                    );
                    continue;
                }
                let limits_override = if tok.kind() == TokenKind::ControlWord {
                    match peek_cs {
                        "limits" => Some(SemLimits::AboveBelow),
                        "nolimits" => Some(SemLimits::Side),
                        "displaylimits" => Some(SemLimits::AutoDisp),
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(new_lim) = limits_override {
                    let kw_it = stream.next().unwrap();
                    base = apply_limits_override(
                        base,
                        new_lim,
                        kw_it.rel_start() + kw_it.src_len(),
                        ctx,
                    );
                } else {
                    break;
                }
            }
            TokenKind::SuperMark | TokenKind::SubMark => {
                let is_sup = tok.kind() == TokenKind::SuperMark;
                let mark_it = stream.next().unwrap();
                let mark_end = mark_it.rel_start().saturating_add(mark_it.src_len());
                let arg = read_script_arg(stream, script_mode, ctx, mark_end);
                if is_sup {
                    if sup.is_some() {
                        ctx.issue(
                            "double-superscript",
                            "double superscript; wrap base in braces",
                            mark_it.rel_start(),
                            mark_it.src_len(),
                        );
                    }
                    sup = Some(arg);
                } else {
                    if sub.is_some() {
                        ctx.issue(
                            "double-subscript",
                            "double subscript; wrap base in braces",
                            mark_it.rel_start(),
                            mark_it.src_len(),
                        );
                    }
                    sub = Some(arg);
                }
            }
            _ => break,
        }
    }

    if !prime_chars.is_empty() {
        let p_start = prime_chars[0].0;
        let last_p = prime_chars[prime_chars.len() - 1];
        let p_end = last_p.0.saturating_add(last_p.1);
        let mut prime_items = Vec::with_capacity(prime_chars.len() + 1);
        let combined_prime = match prime_chars.len() {
            1 => Some('\u{2032}'),
            2 => Some('\u{2033}'),
            3 => Some('\u{2034}'),
            4 => Some('\u{2057}'),
            _ => None,
        };
        if let Some(pch) = combined_prime {
            prime_items.push(make_symbol_item(
                pch,
                SemAtomClass::Ord,
                SymKind::Fixed,
                0,
                p_end.saturating_sub(p_start),
                script_mode,
                ctx,
            ));
        } else {
            for (ps, pl) in &prime_chars {
                prime_items.push(make_symbol_item(
                    '\u{2032}',
                    SemAtomClass::Ord,
                    SymKind::Fixed,
                    ps.saturating_sub(p_start),
                    *pl,
                    script_mode,
                    ctx,
                ));
            }
        }
        if let Some(existing_sup) = sup.take() {
            let s_end = existing_sup
                .rel_src_start
                .saturating_add(existing_sup.src_len);
            let total_start = p_start.min(existing_sup.rel_src_start);
            let total_len = p_end.max(s_end).saturating_sub(total_start);
            prime_items.push(SemanticItem {
                rel_src_start: existing_sup.rel_src_start.saturating_sub(total_start),
                src_len: existing_sup.src_len,
                node: existing_sup.node,
            });
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            sup = Some(SemanticItem {
                rel_src_start: total_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: prime_items.into(),
                        is_brace_scope: false,
                        edit_zone: true,
                    },
                )),
            });
        } else {
            let plen = p_end.saturating_sub(p_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            sup = Some(SemanticItem {
                rel_src_start: p_start,
                src_len: plen,
                node: Arc::new(SemanticNode::new(
                    plen,
                    SemanticKind::Row {
                        items: prime_items.into(),
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            });
        }
    }

    if sup.is_none() && sub.is_none() {
        return base;
    }

    let group_start = base.rel_src_start;
    let mut group_end = base.rel_src_start.saturating_add(base.src_len);
    if let Some(ref s) = sup {
        group_end = group_end.max(s.rel_src_start.saturating_add(s.src_len));
    }
    if let Some(ref s) = sub {
        group_end = group_end.max(s.rel_src_start.saturating_add(s.src_len));
    }
    let total_len = group_end.saturating_sub(group_start);

    let reb_base = SemanticItem {
        rel_src_start: 0,
        src_len: base.src_len,
        node: base.node,
    };
    let reb_sup = sup.map(|s| SemanticItem {
        rel_src_start: s.rel_src_start.saturating_sub(group_start),
        src_len: s.src_len,
        node: s.node,
    });
    let reb_sub = sub.map(|s| SemanticItem {
        rel_src_start: s.rel_src_start.saturating_sub(group_start),
        src_len: s.src_len,
        node: s.node,
    });

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: group_start,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Scripts {
                base: reb_base,
                sup: reb_sup,
                sub: reb_sub,
                is_prescript: false,
            },
        )),
    }
}

fn apply_limits_override(
    base: SemanticItem,
    new_lim: SemLimits,
    end_rel: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let span_len = end_rel.saturating_sub(base.rel_src_start);
    let updated_kind = match &base.node.kind {
        SemanticKind::OpAtom {
            large_ch,
            small_ch,
            label,
            body,
            ..
        } => SemanticKind::OpAtom {
            large_ch: *large_ch,
            small_ch: *small_ch,
            label: label.clone(),
            body: body.clone(),
            limits: new_lim,
        },
        SemanticKind::Row {
            items,
            is_brace_scope: false,
            edit_zone,
        } if items.len() == 1 => {
            let inner_end = span_len.max(items[0].rel_src_start.saturating_add(items[0].src_len));
            let updated_inner = apply_limits_override(items[0].clone(), new_lim, inner_end, ctx);
            SemanticKind::Row {
                items: Arc::from([updated_inner]),
                is_brace_scope: false,
                edit_zone: *edit_zone,
            }
        }
        _ => SemanticKind::OpAtom {
            large_ch: None,
            small_ch: None,
            label: None,
            body: Some(SemanticItem {
                rel_src_start: 0,
                src_len: base.src_len,
                node: base.node,
            }),
            limits: new_lim,
        },
    };
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: base.rel_src_start,
        src_len: span_len,
        node: Arc::new(SemanticNode::new(span_len, updated_kind)),
    }
}

/// Reads a single TeX primitive script argument (`{...}` group or next expanded atom on `stream`,
/// e.g. `\def\a{xy} x^\a` attaches `'x'` and leaves `'y'` on `stream`).
fn read_script_arg(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
) -> SemanticItem {
    if let Some(arg) = read_math_arg_scoped(stream, mode, ctx, fallback_rel, false) {
        arg
    } else {
        ctx.issue("missing-script", "missing script argument", fallback_rel, 0);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        SemanticItem {
            rel_src_start: fallback_rel,
            src_len: 0,
            node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
        }
    }
}

/// Reads a single TeX/MathJax command field argument (`{...}` group or single unexpanded token,
/// lowering all expanded tokens of an unbraced macro inside the argument scope).
fn read_field_arg(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
) -> SemanticItem {
    if let Some(arg) = read_math_arg_scoped(stream, mode, ctx, fallback_rel, true) {
        arg
    } else {
        ctx.issue("missing-arg", "missing command argument", fallback_rel, 0);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        SemanticItem {
            rel_src_start: fallback_rel,
            src_len: 0,
            node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
        }
    }
}

/// Reads one mandatory TeX math argument from `stream` (`{...}` scope or next token/command).
pub(super) fn read_math_arg(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
) -> Option<SemanticItem> {
    read_math_arg_scoped(stream, mode, ctx, fallback_rel, true)
}

fn read_math_arg_scoped(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
    expand_in_arg_scope: bool,
) -> Option<SemanticItem> {
    if ctx.depth > super::MAX_NESTING {
        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
        ctx.issue(
            "max-depth",
            "maximum TeX nesting depth exceeded",
            fallback_rel,
            0,
        );
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: fallback_rel,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Malformed {
                    label: "max nesting exceeded".into(),
                },
            )),
        });
    }
    ctx.depth += 1;
    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
    let out = read_math_arg_inner(stream, mode, ctx, fallback_rel, expand_in_arg_scope);
    ctx.depth -= 1;
    out
}

#[inline(always)]
fn lower_unbraced_macro_arg(
    tok: CstToken,
    rel_start: u32,
    src_len: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let mut sub_stream =
        TokenStream::from_expanded_tokens(std::slice::from_ref(&tok), rel_start, src_len);
    let saved_env = ctx.env.clone();
    let mut saved_local = ctx.local_delta.clone();
    let saved_global = std::mem::take(&mut ctx.global_delta);
    ctx.depth += 1;
    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
    let (mut sub_items, _) = lower_stream_until(&mut sub_stream, mode, ctx, StopCond::None);
    ctx.depth -= 1;
    let inner_global = std::mem::replace(&mut ctx.global_delta, saved_global);
    *ctx.env = saved_env;
    if inner_global.has_entries() {
        ctx.env.merge_from(&inner_global);
        ctx.global_delta.merge_from(&inner_global);
        saved_local.merge_from(&inner_global);
    }
    ctx.local_delta = saved_local;

    if sub_items.len() == 1 {
        return sub_items.pop().unwrap();
    }
    for it in &mut sub_items {
        it.rel_src_start = it.rel_src_start.saturating_sub(rel_start);
    }
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Row {
                items: sub_items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    }
}

fn read_math_arg_inner(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
    expand_in_arg_scope: bool,
) -> Option<SemanticItem> {
    loop {
        stream.skip_ws_and_comments();
        let next_it = stream.next()?;
        let rel_start = next_it.rel_start();
        let src_len = next_it.src_len();

        let is_expanded = matches!(next_it, StreamItem::Expanded { .. });

        match next_it {
            StreamItem::Cst {
                elem: CstElement::Node(cst_sub),
                ..
            } => {
                let sub_out = lower_scope_cached(
                    &cst_sub,
                    ctx.scope_abs_base.saturating_add(rel_start),
                    mode,
                    ctx.env,
                    ctx.cache,
                    ctx.counts,
                    ctx.budget,
                    ctx.depth + 1,
                    false,
                );
                ctx.merge_child_scope(&sub_out);

                // Empty `{}` argument (`\frac{}{x}`, `x^{}`): emit interactive `Placeholder`!
                let node =
                    if is_empty_brace_row(&sub_out.node) && cst_sub.kind == NodeKind::BraceScope {
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        let ph = Arc::new(SemanticNode::new(0, SemanticKind::Placeholder));
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        Arc::new(SemanticNode::new(
                            src_len,
                            SemanticKind::Row {
                                items: Arc::from([SemanticItem {
                                    rel_src_start: src_len / 2,
                                    src_len: 0,
                                    node: ph,
                                }]),
                                is_brace_scope: true,
                                edit_zone: true,
                            },
                        ))
                    } else {
                        sub_out.node
                    };
                return Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node,
                });
            }
            StreamItem::Cst {
                elem: CstElement::Token(tok),
                ..
            }
            | StreamItem::Expanded { tok, .. } => match tok.kind() {
                TokenKind::OpenBrace => {
                    let group_toks = collect_expanded_brace_group(stream);
                    let mut sub_stream = TokenStream::from_expanded_tokens(&group_toks, 0, src_len);
                    let saved_env = ctx.env.clone();
                    let mut saved_local = ctx.local_delta.clone();
                    let saved_global = std::mem::take(&mut ctx.global_delta);
                    ctx.depth += 1;
                    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                    let (sub_items, _) =
                        lower_stream_until(&mut sub_stream, mode, ctx, StopCond::None);
                    ctx.depth -= 1;
                    let inner_global = std::mem::replace(&mut ctx.global_delta, saved_global);
                    *ctx.env = saved_env;
                    if inner_global.has_entries() {
                        ctx.env.merge_from(&inner_global);
                        ctx.global_delta.merge_from(&inner_global);
                        saved_local.merge_from(&inner_global);
                    }
                    ctx.local_delta = saved_local;

                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    return Some(SemanticItem {
                        rel_src_start: rel_start,
                        src_len,
                        node: Arc::new(SemanticNode::new(
                            src_len,
                            SemanticKind::Row {
                                items: sub_items.into(),
                                is_brace_scope: true,
                                edit_zone: false,
                            },
                        )),
                    });
                }
                TokenKind::CloseBrace => {
                    ctx.issue(
                        "missing-arg",
                        "unexpected '}' instead of argument",
                        rel_start,
                        src_len,
                    );
                    return None;
                }
                TokenKind::VerbSpan => {
                    return Some(build_verb_text_run(
                        tok.as_str(),
                        rel_start,
                        src_len,
                        is_expanded,
                        ctx,
                    ));
                }
                TokenKind::ControlWord => {
                    let (name, is_frozen_builtin) = split_control_word_name(tok.as_str());
                    if !is_frozen_builtin
                        && !is_macro_def_command(name)
                        && let Some(mac) = ctx.probe_macro(name)
                    {
                        if ctx.budget.expansions >= super::MAX_EXPANSIONS {
                            ctx.issue(
                                "macro-loop",
                                format!("macro expansion limit exceeded at \\{name}"),
                                rel_start,
                                src_len,
                            );
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            return Some(SemanticItem {
                                rel_src_start: rel_start,
                                src_len,
                                node: Arc::new(SemanticNode::new(
                                    src_len,
                                    SemanticKind::Malformed {
                                        label: format!("\\{name}"),
                                    },
                                )),
                            });
                        }
                        if expand_in_arg_scope {
                            return Some(lower_unbraced_macro_arg(
                                tok, rel_start, src_len, mode, ctx,
                            ));
                        }
                        ctx.budget.expansions += 1;
                        let Some((expanded_toks, total_end)) =
                            expand_macro_invocation(&mac, stream, rel_start, src_len, ctx)
                        else {
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            return Some(SemanticItem {
                                rel_src_start: rel_start,
                                src_len,
                                node: Arc::new(SemanticNode::new(
                                    src_len,
                                    SemanticKind::Malformed {
                                        label: format!("\\{name}"),
                                    },
                                )),
                            });
                        };
                        stream.push_expanded_tokens(
                            &expanded_toks,
                            rel_start,
                            total_end.saturating_sub(rel_start),
                        );
                        continue;
                    }
                    if name == "begingroup" {
                        let (group_toks, group_end) =
                            collect_expanded_cmd_group(stream, rel_start.saturating_add(src_len));
                        let span_len = group_end.saturating_sub(rel_start).max(src_len);
                        let mut sub_stream =
                            TokenStream::from_expanded_tokens(&group_toks, 0, span_len);
                        let saved_env = ctx.env.clone();
                        let mut saved_local = ctx.local_delta.clone();
                        let saved_global = std::mem::take(&mut ctx.global_delta);
                        ctx.depth += 1;
                        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                        let (sub_items, _) =
                            lower_stream_until(&mut sub_stream, mode, ctx, StopCond::None);
                        ctx.depth -= 1;
                        let inner_global = std::mem::replace(&mut ctx.global_delta, saved_global);
                        *ctx.env = saved_env;
                        if inner_global.has_entries() {
                            ctx.env.merge_from(&inner_global);
                            ctx.global_delta.merge_from(&inner_global);
                            saved_local.merge_from(&inner_global);
                        }
                        ctx.local_delta = saved_local;
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        return Some(SemanticItem {
                            rel_src_start: rel_start,
                            src_len: span_len,
                            node: Arc::new(SemanticNode::new(
                                span_len,
                                SemanticKind::Row {
                                    items: sub_items.into(),
                                    is_brace_scope: true,
                                    edit_zone: false,
                                },
                            )),
                        });
                    }
                    if mode.in_text {
                        let mut local_mode = mode;
                        let mut tmp = Vec::new();
                        lower_text_token(
                            tok,
                            rel_start,
                            src_len,
                            is_expanded,
                            stream,
                            &mut local_mode,
                            ctx,
                            &mut tmp,
                        );
                        return tmp.into_iter().next();
                    }
                    return dispatch_math_command(name, rel_start, src_len, stream, mode, ctx);
                }
                TokenKind::ControlChar => {
                    let (s, is_frozen_builtin) = split_control_word_name(tok.as_str());
                    if !is_frozen_builtin
                        && !s.is_empty()
                        && let Some(mac) = ctx.probe_macro(s)
                    {
                        if ctx.budget.expansions >= super::MAX_EXPANSIONS {
                            ctx.issue(
                                "macro-loop",
                                format!("macro expansion limit exceeded at \\{s}"),
                                rel_start,
                                src_len,
                            );
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            return Some(SemanticItem {
                                rel_src_start: rel_start,
                                src_len,
                                node: Arc::new(SemanticNode::new(
                                    src_len,
                                    SemanticKind::Malformed {
                                        label: format!("\\{s}"),
                                    },
                                )),
                            });
                        }
                        if expand_in_arg_scope {
                            return Some(lower_unbraced_macro_arg(
                                tok, rel_start, src_len, mode, ctx,
                            ));
                        }
                        ctx.budget.expansions += 1;
                        let Some((expanded_toks, total_end)) =
                            expand_macro_invocation(&mac, stream, rel_start, src_len, ctx)
                        else {
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            return Some(SemanticItem {
                                rel_src_start: rel_start,
                                src_len,
                                node: Arc::new(SemanticNode::new(
                                    src_len,
                                    SemanticKind::Malformed {
                                        label: format!("\\{s}"),
                                    },
                                )),
                            });
                        };
                        stream.push_expanded_tokens(
                            &expanded_toks,
                            rel_start,
                            total_end.saturating_sub(rel_start),
                        );
                        continue;
                    }
                    if mode.in_text {
                        let mut local_mode = mode;
                        let mut tmp = Vec::new();
                        lower_text_token(
                            tok,
                            rel_start,
                            src_len,
                            is_expanded,
                            stream,
                            &mut local_mode,
                            ctx,
                            &mut tmp,
                        );
                        return tmp.into_iter().next();
                    }
                    if s == "\\" {
                        consume_optional_star(stream);
                        let mut end_rel = rel_start.saturating_add(src_len);
                        if let Some((_, b_end)) = read_optional_bracket_str(stream) {
                            end_rel = end_rel.max(b_end);
                        }
                        let total_len = end_rel.saturating_sub(rel_start);
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        return Some(SemanticItem {
                            rel_src_start: rel_start,
                            src_len: total_len,
                            node: Arc::new(SemanticNode::new(total_len, SemanticKind::LineBreak)),
                        });
                    }
                    if let Some(sp) = space_command(s) {
                        let dim = conv_ast_length(sp);
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        return Some(SemanticItem {
                            rel_src_start: rel_start,
                            src_len,
                            node: Arc::new(SemanticNode::new(src_len, SemanticKind::Kern(dim))),
                        });
                    }
                    if let Some((ch, ac, kind)) = symbol_command(s) {
                        return Some(make_symbol_item(
                            ch,
                            conv_atom_class(ac),
                            kind,
                            rel_start,
                            src_len,
                            mode,
                            ctx,
                        ));
                    }
                    let ch = s.chars().next().unwrap_or('?');
                    return Some(make_math_char_item(ch, rel_start, src_len, mode, ctx));
                }
                _ => {
                    if mode.in_text {
                        let ch = tok.as_str().chars().next().unwrap_or(' ');
                        return Some(make_text_char_item(ch, rel_start, src_len, mode, ctx));
                    }
                    let ch = tok.as_str().chars().next().unwrap_or('?');
                    let item = make_math_char_item(ch, rel_start, src_len, mode, ctx);
                    let _ = fallback_rel;
                    return Some(item);
                }
            },
        }
    }
}

/// Reads an optional `[...]` math argument if the next non-ws token is `[`.
fn read_optional_bracket_math_arg(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    stream.skip_ws_and_comments();
    let is_open = stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| t.kind() == TokenKind::OpenBracket);
    if !is_open {
        return None;
    }
    let open_it = stream.next().unwrap();
    let start_rel = open_it.rel_start();
    let mut end_rel = start_rel.saturating_add(open_it.src_len());
    let mut bracket_items: Vec<StreamItem> = Vec::new();
    let mut brace_depth = 0usize;

    while let Some(it) = stream.next() {
        end_rel = end_rel.max(it.rel_start().saturating_add(it.src_len()));
        if let Some(tok) = it.as_token() {
            match tok.kind() {
                TokenKind::OpenBrace => brace_depth += 1,
                TokenKind::CloseBrace => brace_depth = brace_depth.saturating_sub(1),
                TokenKind::CloseBracket if brace_depth == 0 => break,
                _ => {}
            }
        }
        bracket_items.push(it.rebased(start_rel));
    }

    let mut inner_stream = TokenStream::from_items(bracket_items);
    let saved_abs = ctx.scope_abs_base;
    let issue_mark = ctx.rel_issues.len();
    ctx.scope_abs_base = saved_abs.saturating_add(start_rel);
    ctx.depth += 1;
    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
    let (inner_items, _) = ctx
        .with_local_group(|ctx| lower_stream_until(&mut inner_stream, mode, ctx, StopCond::None));
    ctx.depth -= 1;
    ctx.scope_abs_base = saved_abs;
    for iss in &mut ctx.rel_issues[issue_mark..] {
        iss.utf8_offset = iss.utf8_offset.saturating_add(start_rel);
    }
    let span_len = end_rel.saturating_sub(start_rel);
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Some(SemanticItem {
        rel_src_start: start_rel,
        src_len: span_len,
        node: Arc::new(SemanticNode::new(
            span_len,
            SemanticKind::Row {
                items: inner_items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        )),
    })
}

/// Reads an optional `[...]` radical degree (`\sqrt[n]{x}`): returns `None` when `[...]` is empty
/// (`\sqrt[]{x}` == `\sqrt{x}`) and supports `\uproot{k}` / `\leftroot{k}` shifts inside `[...]`.
fn read_radical_bracket_deg(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    stream.skip_ws_and_comments();
    let is_open = stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| t.kind() == TokenKind::OpenBracket);
    if !is_open {
        return None;
    }
    let open_it = stream.next().unwrap();
    let start_rel = open_it.rel_start();
    let mut end_rel = start_rel.saturating_add(open_it.src_len());
    let mut bracket_items: Vec<StreamItem> = Vec::new();
    let mut brace_depth = 0usize;

    while let Some(it) = stream.next() {
        end_rel = end_rel.max(it.rel_start().saturating_add(it.src_len()));
        if let Some(tok) = it.as_token() {
            match tok.kind() {
                TokenKind::OpenBrace => brace_depth += 1,
                TokenKind::CloseBrace => brace_depth = brace_depth.saturating_sub(1),
                TokenKind::CloseBracket if brace_depth == 0 => break,
                _ => {}
            }
        }
        bracket_items.push(it.rebased(start_rel));
    }

    let has_non_ws = bracket_items.iter().any(|it| match it {
        StreamItem::Cst {
            elem: CstElement::Node(_),
            ..
        } => true,
        _ => it
            .as_token()
            .is_some_and(|t| !matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment)),
    });
    if !has_non_ws {
        return None;
    }

    let mut inner_stream = TokenStream::from_items(bracket_items);
    let saved_abs = ctx.scope_abs_base;
    let issue_mark = ctx.rel_issues.len();
    ctx.scope_abs_base = saved_abs.saturating_add(start_rel);
    ctx.depth += 1;
    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
    let (inner_items, up_mu, left_mu) = ctx.with_local_group(|ctx| {
        ctx.install_macro(
            "@in_root".into(),
            MacroDef::simple(0, None, Arc::from(&[][..])),
            false,
        );
        let (items, _) = lower_stream_until(&mut inner_stream, mode, ctx, StopCond::None);
        let read_shift = |ctx: &mut LowerCtx<'_, '_>, k: &str| -> i32 {
            ctx.local_delta
                .macros
                .get(k)
                .and_then(|m| {
                    let s: String = m.body.iter().map(CstToken::as_str).collect();
                    s.trim().parse::<i32>().ok()
                })
                .unwrap_or(0)
        };
        let up = read_shift(ctx, "@uproot");
        let left = read_shift(ctx, "@leftroot");
        (items, up, left)
    });
    ctx.depth -= 1;
    ctx.scope_abs_base = saved_abs;
    for iss in &mut ctx.rel_issues[issue_mark..] {
        iss.utf8_offset = iss.utf8_offset.saturating_add(start_rel);
    }
    let span_len = end_rel.saturating_sub(start_rel);
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let mut deg_node = Arc::new(SemanticNode::new(
        span_len,
        SemanticKind::Row {
            items: inner_items.into(),
            is_brace_scope: false,
            edit_zone: true,
        },
    ));
    if up_mu != 0 || left_mu != 0 {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        deg_node = Arc::new(SemanticNode::new(
            span_len,
            SemanticKind::Shift {
                du: SemDim::math_mu(em_ratio(ONE_EM, i64::from(-left_mu), 18)),
                dv: SemDim::math_mu(em_ratio(ONE_EM, i64::from(up_mu), 18)),
                body: SemanticItem {
                    rel_src_start: 0,
                    src_len: span_len,
                    node: deg_node,
                },
            },
        ));
    }
    Some(SemanticItem {
        rel_src_start: start_rel,
        src_len: span_len,
        node: deg_node,
    })
}

/// Reads an optional `[...]` argument as raw trimmed text (e.g. `[RGB]`, `[2]`, `[l]`, `[4pt]`).
pub(super) fn read_optional_bracket_str(stream: &mut TokenStream) -> Option<(String, u32)> {
    stream.skip_ws_and_comments();
    let is_open = stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| t.kind() == TokenKind::OpenBracket);
    if !is_open {
        return None;
    }
    let open_it = stream.next().unwrap();
    let mut end_rel = open_it.rel_start().saturating_add(open_it.src_len());
    let mut out = String::new();
    let mut brace_depth = 0usize;

    while let Some(it) = stream.next() {
        end_rel = it.rel_start().saturating_add(it.src_len());
        if let Some(tok) = it.as_token() {
            match tok.kind() {
                TokenKind::OpenBrace => brace_depth += 1,
                TokenKind::CloseBrace => brace_depth = brace_depth.saturating_sub(1),
                TokenKind::CloseBracket if brace_depth == 0 => break,
                _ => {}
            }
            out.push_str(tok.as_str());
        } else if let StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } = it
        {
            out.push_str(&n.reconstruct_text());
        }
    }
    Some((out, end_rel))
}

/// Reads a mandatory `{...}` (or single token) argument as plain string + end offset.
pub(super) fn read_braced_str(stream: &mut TokenStream) -> Option<(String, u32)> {
    read_braced_str_with_inner_start(stream).map(|(s, end_rel, _)| (s, end_rel))
}

/// Reads a mandatory `{...}` (or single token) argument along with its 1-to-1 inner CST offset
/// (`None` if produced by macro token expansion).
pub(super) fn read_braced_str_with_inner_start(
    stream: &mut TokenStream,
) -> Option<(String, u32, Option<u32>)> {
    stream.skip_ws_and_comments();
    let it = stream.next()?;
    let arg_start = it.rel_start();
    let end_rel = arg_start.saturating_add(it.src_len());
    match it {
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } => {
            if n.kind == NodeKind::BraceScope && n.children.len() >= 2 {
                let open_len = n.children[0].text_len();
                let mut s = String::new();
                for c in &n.children[1..n.children.len() - 1] {
                    match c {
                        CstElement::Token(t) => s.push_str(t.as_str()),
                        CstElement::Node(sub) => s.push_str(&sub.reconstruct_text()),
                    }
                }
                Some((s, end_rel, Some(arg_start.saturating_add(open_len))))
            } else {
                Some((n.reconstruct_text(), end_rel, Some(arg_start)))
            }
        }
        StreamItem::Cst {
            elem: CstElement::Token(tok),
            ..
        } => {
            if tok.kind() == TokenKind::OpenBrace {
                let group = collect_expanded_brace_group(stream);
                let mut s = String::new();
                for t in &group {
                    s.push_str(t.as_str());
                }
                Some((s, end_rel, None))
            } else {
                Some((tok.as_str().to_owned(), end_rel, Some(arg_start)))
            }
        }
        StreamItem::Expanded { tok, .. } => {
            if tok.kind() == TokenKind::OpenBrace {
                let group = collect_expanded_brace_group(stream);
                let mut s = String::new();
                for t in &group {
                    s.push_str(t.as_str());
                }
                Some((s, end_rel, None))
            } else {
                Some((tok.as_str().to_owned(), end_rel, None))
            }
        }
    }
}

/// Reads a mandatory `{...}` (or single token) argument as raw `Vec<CstToken>` for macro bodies.
pub(super) fn read_raw_token_group(stream: &mut TokenStream) -> Option<(Vec<CstToken>, u32)> {
    stream.skip_ws_and_comments();
    let it = stream.next()?;
    let end_rel = it.rel_start().saturating_add(it.src_len());
    match it {
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } => {
            if n.kind == NodeKind::BraceScope && n.children.len() >= 2 {
                let mut toks = Vec::new();
                flatten_elements_to_tokens(&n.children[1..n.children.len() - 1], &mut toks);
                Some((toks, end_rel))
            } else {
                let mut toks = Vec::new();
                flatten_elements_to_tokens(&n.children, &mut toks);
                Some((toks, end_rel))
            }
        }
        StreamItem::Cst {
            elem: CstElement::Token(tok),
            ..
        }
        | StreamItem::Expanded { tok, .. } => {
            if tok.kind() == TokenKind::OpenBrace {
                Some((collect_expanded_brace_group(stream), end_rel))
            } else {
                Some((vec![tok], end_rel))
            }
        }
    }
}

fn flatten_elements_to_tokens(elems: &[CstElement], out: &mut Vec<CstToken>) {
    let mut stack: Vec<&[CstElement]> = Vec::with_capacity(16);
    stack.push(elems);
    while let Some(slice) = stack.pop() {
        if let Some((first, rest)) = slice.split_first() {
            if !rest.is_empty() {
                stack.push(rest);
            }
            match first {
                CstElement::Token(t) => out.push(t.clone()),
                CstElement::Node(n) => {
                    if !n.children.is_empty() {
                        stack.push(&n.children);
                    }
                }
            }
        }
    }
}

// ============================================================================
// Scoped Macro Definitions & Parameterized Stream Expansion (INV-3)
// ============================================================================

pub(super) fn is_macro_def_command(name: &str) -> bool {
    matches!(
        name,
        "newcommand"
            | "renewcommand"
            | "providecommand"
            | "def"
            | "edef"
            | "gdef"
            | "xdef"
            | "let"
            | "global"
            | "DeclareMathOperator"
            | "DeclarePairedDelimiter"
            | "DeclarePairedDelimiters"
            | "DeclarePairedDelimiterX"
            | "DeclarePairedDelimitersX"
            | "DeclarePairedDelimiterXPP"
            | "DeclarePairedDelimitersXPP"
            | "Newextarrow"
            | "MakeAboxedCommand"
            | "newcolumntype"
            | "newtagform"
            | "renewtagform"
            | "usetagform"
            | "mathtoolsset"
            | "newenvironment"
            | "renewenvironment"
            | "definecolor"
    )
}

fn is_builtin_control_sequence(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let default_mode = ScopeMode {
        in_text: false,
        font: FontChoice::DefaultMath,
        bold_mode: false,
    };
    is_macro_def_command(name)
        || space_command(name).is_some()
        || symbol_command(name).is_some()
        || large_operator(name).is_some()
        || operator_name(name).is_some()
        || lookup_accent_any(name).is_some()
        || match_style_or_size_switch(name).is_some()
        || match_font_declaration(name).is_some()
        || match_math_alphabet(name, default_mode).is_some()
        || match_text_box_command(name, default_mode).is_some()
        || match_fixed_delim_size(name).is_some()
        || match_horiz_brace(name).is_some()
        || match_extensible_arrow(name).is_some()
        || match_atom_class_cmd(name).is_some()
        || match_mathtools_colon(name).is_some()
        || match_mhchem_char(name).is_some()
        || matches!(
            name,
            "frac"
                | "pmb"
                | "dfrac"
                | "tfrac"
                | "cfrac"
                | "binom"
                | "dbinom"
                | "tbinom"
                | "genfrac"
                | "nicefrac"
                | "unitfrac"
                | "unit"
                | "units"
                | "splitfrac"
                | "splitdfrac"
                | "over"
                | "atop"
                | "choose"
                | "brack"
                | "brace"
                | "above"
                | "overwithdelims"
                | "atopwithdelims"
                | "abovewithdelims"
                | "sqrt"
                | "root"
                | "of"
                | "uproot"
                | "leftroot"
                | "left"
                | "right"
                | "middle"
                | "lparen"
                | "rparen"
                | "begin"
                | "end"
                | "begingroup"
                | "endgroup"
                | "limits"
                | "nolimits"
                | "displaylimits"
                | "noexpand"
                | "verb"
                | "smallint"
                | "operatorname"
                | "overset"
                | "underset"
                | "stackrel"
                | "overunderset"
                | "stackbin"
                | "buildrel"
                | "not"
                | "centernot"
                | "centerOver"
                | "bmod"
                | "pmod"
                | "mod"
                | "pod"
                | "mathchoice"
                | "cramped"
                | "prescript"
                | "sideset"
                | "substack"
                | "crampedsubstack"
                | "bra"
                | "ket"
                | "Bra"
                | "Ket"
                | "braket"
                | "Braket"
                | "ketbra"
                | "Ketbra"
                | "set"
                | "Set"
                | "mhchemtextchoice"
                | "ce"
                | "pu"
                | "matrix"
                | "pmatrix"
                | "cases"
                | "eqalign"
                | "eqalignno"
                | "leqalignno"
                | "displaylines"
                | "color"
                | "textcolor"
                | "colorbox"
                | "fcolorbox"
                | "boxed"
                | "fbox"
                | "framebox"
                | "makebox"
                | "mathmakebox"
                | "mathmbox"
                | "bbox"
                | "href"
                | "class"
                | "cssId"
                | "data"
                | "style"
                | "mathtip"
                | "texttip"
                | "toggle"
                | "endtoggle"
                | "unicode"
                | "U"
                | "char"
                | "shoveleft"
                | "shoveright"
                | "phantom"
                | "hphantom"
                | "vphantom"
                | "smash"
                | "llap"
                | "rlap"
                | "clap"
                | "mathllap"
                | "mathrlap"
                | "mathclap"
                | "crampedllap"
                | "crampedrlap"
                | "crampedclap"
                | "textllap"
                | "textrlap"
                | "textclap"
                | "raise"
                | "lower"
                | "moveright"
                | "moveleft"
                | "kern"
                | "mkern"
                | "mskip"
                | "hskip"
                | "hspace"
                | "mspace"
                | "strut"
                | "mathstrut"
                | "xmathstrut"
                | "vbox"
                | "vtop"
                | "vcenter"
                | "hsize"
                | "parbox"
                | "rule"
                | "Rule"
                | "Space"
                | "cancel"
                | "bcancel"
                | "xcancel"
                | "cancelto"
                | "enclose"
                | "dots"
                | "DOTSB"
                | "DOTSI"
                | "DOTSX"
                | "relax"
                | "allowbreak"
                | "goodbreak"
                | "badbreak"
                | "nobreak"
                | "break"
                | "newline"
                | "notag"
                | "nonumber"
                | "tag"
                | "eqref"
                | "label"
                | "ref"
                | "refeq"
                | "implies"
                | "impliedby"
                | "iff"
                | "idotsint"
                | "negmedspace"
                | "negthickspace"
                | "nobreakspace"
                | "space"
                | "And"
                | "varliminf"
                | "varlimsup"
                | "varinjlim"
                | "varprojlim"
                | "injlim"
                | "projlim"
                | "bigtimes"
                | "nuparrow"
                | "ndownarrow"
                | "TeX"
                | "LaTeX"
                | "skew"
                | "vdotswithin"
                | "shortvdotswithin"
                | "MoveEqLeft"
                | "Aboxed"
                | "ArrowBetweenLines"
                | "longrightleftharpoons"
                | "hline"
                | "hdashline"
                | "rowcolor"
                | "cellcolor"
                | "columncolor"
                | "cline"
                | "multicolumn"
                | "cr"
                | "\\"
                | "{"
                | "}"
                | "%"
                | "&"
                | "#"
                | "$"
                | "_"
                | "*"
        )
}

pub(super) fn expand_macro_invocation(
    mac: &MacroDef,
    stream: &mut TokenStream,
    call_start: u32,
    call_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<(Vec<CstToken>, u32)> {
    let mut end_rel = call_start.saturating_add(call_len);
    let mut args: [Vec<CstToken>; 9] = Default::default();

    if let Some(ref pat) = mac.pattern {
        // Delimited `\def` template matching (`\def\pair(#1,#2){...}`).
        let mut p_idx = 0usize;
        while p_idx < pat.len() {
            match &pat[p_idx] {
                DefPatPart::Literal(lit) => {
                    // Consume matching literal from stream if present.
                    stream.skip_ws_and_comments();
                    if let Some(it) = stream.peek()
                        && it.as_token().is_some_and(|t| t.as_str() == lit)
                    {
                        let consumed = stream.next().unwrap();
                        end_rel = end_rel.max(consumed.rel_start() + consumed.src_len());
                    }
                    p_idx += 1;
                }
                DefPatPart::Param(slot) => {
                    let slot_idx = usize::from(slot.saturating_sub(1)).min(8);
                    // Collect the complete consecutive literal delimiter sequence following `#slot`!
                    let mut delim_seq: Vec<&str> = Vec::new();
                    let mut look = p_idx + 1;
                    while let Some(DefPatPart::Literal(lit)) = pat.get(look) {
                        delim_seq.push(lit.as_str());
                        look += 1;
                    }
                    if !delim_seq.is_empty() {
                        let k = delim_seq.len();
                        let mut collected: Vec<CstToken> = Vec::new();
                        let mut top_level: Vec<bool> = Vec::new();
                        let mut brace_depth = 0usize;
                        while let Some(it) = stream.next() {
                            end_rel = end_rel.max(it.rel_start() + it.src_len());
                            match it {
                                StreamItem::Cst {
                                    elem: CstElement::Node(n),
                                    ..
                                } => {
                                    flatten_elements_to_tokens(
                                        &[CstElement::Node(n)],
                                        &mut collected,
                                    );
                                    top_level.resize(collected.len(), false);
                                }
                                StreamItem::Cst {
                                    elem: CstElement::Token(tok),
                                    ..
                                }
                                | StreamItem::Expanded { tok, .. } => {
                                    let is_top = brace_depth == 0
                                        && !matches!(
                                            tok.kind(),
                                            TokenKind::OpenBrace | TokenKind::CloseBrace
                                        );
                                    match tok.kind() {
                                        TokenKind::OpenBrace => brace_depth += 1,
                                        TokenKind::CloseBrace => {
                                            brace_depth = brace_depth.saturating_sub(1);
                                        }
                                        _ => {}
                                    }
                                    collected.push(tok);
                                    top_level.push(is_top);

                                    if collected.len() >= k {
                                        let base = collected.len() - k;
                                        let matched = (0..k).all(|j| {
                                            top_level[base + j]
                                                && collected[base + j].as_str() == delim_seq[j]
                                        });
                                        if matched {
                                            collected.truncate(base);
                                            p_idx += k; // consumed all `k` delimiter literals!
                                            break;
                                        }
                                    }
                                }
                            }
                            if collected.len() > super::MAX_SUBST_TOKENS {
                                ctx.issue(
                                    "macro-buffer",
                                    "macro argument token buffer limit exceeded",
                                    call_start,
                                    call_len,
                                );
                                return None;
                            }
                        }
                        args[slot_idx] = unwrap_single_outer_brace_group(collected);
                    } else if let Some((toks, arg_end)) = read_raw_token_group(stream) {
                        end_rel = end_rel.max(arg_end);
                        if toks.len() > super::MAX_SUBST_TOKENS {
                            ctx.issue(
                                "macro-buffer",
                                "macro argument token buffer limit exceeded",
                                call_start,
                                call_len,
                            );
                            return None;
                        }
                        args[slot_idx] = toks;
                    } else {
                        ctx.issue("macro-arg", "missing macro argument", call_start, call_len);
                    }
                    p_idx += 1;
                }
            }
        }
    } else if mac.num_params > 0 {
        let mut start_param = 0u8;
        if let Some(ref default_arg1) = mac.opt_default {
            if let Some((opt_str, opt_end)) = read_optional_bracket_str(stream) {
                end_rel = end_rel.max(opt_end);
                if opt_str.len() > super::MAX_SUBST_BYTES {
                    ctx.issue(
                        "macro-buffer",
                        "macro argument buffer limit exceeded",
                        call_start,
                        call_len,
                    );
                    return None;
                }
                args[0] = lex_tokens(&opt_str);
            } else {
                args[0] = default_arg1.to_vec();
            }
            start_param = 1;
        }
        for p in start_param..mac.num_params.min(9) {
            if let Some((toks, arg_end)) = read_raw_token_group(stream) {
                end_rel = end_rel.max(arg_end);
                if toks.len() > super::MAX_SUBST_TOKENS {
                    ctx.issue(
                        "macro-buffer",
                        "macro argument token buffer limit exceeded",
                        call_start,
                        call_len,
                    );
                    return None;
                }
                args[usize::from(p)] = toks;
            } else {
                ctx.issue("macro-arg", "missing macro argument", call_start, call_len);
            }
        }
    }

    let rem_toks = super::MAX_EXPANDED_TOKENS
        .saturating_sub(ctx.budget.expanded_tokens)
        .min(super::MAX_SUBST_TOKENS);
    let rem_bytes = super::MAX_EXPANDED_BYTES
        .saturating_sub(ctx.budget.expanded_bytes)
        .min(super::MAX_SUBST_BYTES);
    let Some((subst_toks, subst_bytes)) =
        substitute_macro_params_bounded(&mac.body, &args, rem_toks, rem_bytes)
    else {
        ctx.issue(
            "macro-buffer",
            "macro expansion buffer limit exceeded",
            call_start,
            call_len,
        );
        return None;
    };
    if stream.rev_queue.len().saturating_add(subst_toks.len()) > super::MAX_EXPANDED_TOKENS {
        ctx.issue(
            "macro-buffer",
            "macro expansion buffer limit exceeded",
            call_start,
            call_len,
        );
        return None;
    }
    ctx.budget.expanded_tokens = ctx.budget.expanded_tokens.saturating_add(subst_toks.len());
    ctx.budget.expanded_bytes = ctx.budget.expanded_bytes.saturating_add(subst_bytes);
    Some((subst_toks, end_rel))
}

/// Per TeX's delimited-parameter rule, if an entire delimited argument is enclosed in a single
/// balanced `{ ... }` brace group, strip that outer brace pair while preserving nested braces.
fn unwrap_single_outer_brace_group(toks: Vec<CstToken>) -> Vec<CstToken> {
    if toks.len() >= 2
        && toks.first().map(CstToken::kind) == Some(TokenKind::OpenBrace)
        && toks.last().map(CstToken::kind) == Some(TokenKind::CloseBrace)
    {
        let mut depth = 1usize;
        let mut closed_early = false;
        for t in &toks[1..toks.len() - 1] {
            match t.kind() {
                TokenKind::OpenBrace => depth += 1,
                TokenKind::CloseBrace => {
                    depth -= 1;
                    if depth == 0 {
                        closed_early = true;
                        break;
                    }
                }
                _ => {}
            }
        }
        if !closed_early && depth == 1 {
            return toks[1..toks.len() - 1].to_vec();
        }
    }
    toks
}

/// Computes exact `(token_count, byte_count)` before allocating, returning `None` if `max_toks`
/// or `max_bytes` would be exceeded, and substitutes `#1`..`#9` (and `##` -> `#`) into `template`.
pub(super) fn substitute_macro_params_bounded(
    template: &[CstToken],
    args: &[Vec<CstToken>; 9],
    max_toks: usize,
    max_bytes: usize,
) -> Option<(Vec<CstToken>, usize)> {
    let mut arg_stats = [(0usize, 0usize); 9];
    for (slot, arg) in args.iter().enumerate() {
        let mut bytes = 0usize;
        for t in arg {
            bytes = bytes.saturating_add(t.as_str().len());
        }
        arg_stats[slot] = (arg.len(), bytes);
    }

    let mut total_toks = 0usize;
    let mut total_bytes = 0usize;
    let mut i = 0usize;
    while i < template.len() {
        if template[i].kind() == TokenKind::HashMark && i + 1 < template.len() {
            let next = &template[i + 1];
            if next.kind() == TokenKind::HashMark {
                total_toks = total_toks.checked_add(1)?;
                total_bytes = total_bytes.checked_add(next.as_str().len())?;
                if total_toks > max_toks || total_bytes > max_bytes {
                    return None;
                }
                i += 2;
                continue;
            }
            if next.kind() == TokenKind::CharTok
                && let Some(digit) = next.as_str().chars().next().and_then(|c| c.to_digit(10))
                && (1..=9).contains(&digit)
            {
                let (at, ab) = arg_stats[(digit - 1) as usize];
                total_toks = total_toks.checked_add(at)?;
                total_bytes = total_bytes.checked_add(ab)?;
                if total_toks > max_toks || total_bytes > max_bytes {
                    return None;
                }
                i += 2;
                continue;
            }
        }
        total_toks = total_toks.checked_add(1)?;
        total_bytes = total_bytes.checked_add(template[i].as_str().len())?;
        if total_toks > max_toks || total_bytes > max_bytes {
            return None;
        }
        i += 1;
    }

    let mut out = Vec::with_capacity(total_toks);
    let mut j = 0usize;
    while j < template.len() {
        if template[j].kind() == TokenKind::HashMark && j + 1 < template.len() {
            let next = &template[j + 1];
            if next.kind() == TokenKind::HashMark {
                out.push(next.clone());
                j += 2;
                continue;
            }
            if next.kind() == TokenKind::CharTok
                && let Some(digit) = next.as_str().chars().next().and_then(|c| c.to_digit(10))
                && (1..=9).contains(&digit)
            {
                out.extend_from_slice(&args[(digit - 1) as usize]);
                j += 2;
                continue;
            }
        }
        out.push(template[j].clone());
        j += 1;
    }
    Some((out, total_bytes))
}

fn handle_macro_def_command(
    initial_name: &str,
    mut rel_start: u32,
    mut src_len: u32,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    mut force_global: bool,
) {
    let owned_tok: CstToken;
    let mut name: &str = initial_name;
    while name == "global" {
        force_global = true;
        stream.skip_ws_and_comments();
        let Some(next_it) = stream.next() else {
            return;
        };
        let next_rel = next_it.rel_start();
        let next_len = next_it.src_len();
        let Some(tok) = next_it.as_token() else {
            stream.push_front(next_it);
            return;
        };
        if tok.kind() != TokenKind::ControlWord {
            stream.push_front(next_it);
            return;
        }
        let (sub_cs, sub_frozen) = split_control_word_name(tok.as_str());
        if sub_cs == "global" && (sub_frozen || ctx.probe_macro("global").is_none()) {
            rel_start = next_rel;
            src_len = next_len;
            continue;
        }
        if is_macro_def_command(sub_cs) {
            rel_start = next_rel;
            src_len = next_len;
            owned_tok = tok.clone();
            name = split_control_word_name(owned_tok.as_str()).0;
            break;
        }
        if !sub_frozen
            && !sub_cs.is_empty()
            && let Some(mac) = ctx.probe_macro(sub_cs)
            && ctx.budget.expansions < super::MAX_EXPANSIONS
        {
            ctx.budget.expansions += 1;
            let Some((exp_toks, tot_end)) =
                expand_macro_invocation(&mac, stream, next_rel, next_len, ctx)
            else {
                return;
            };
            stream.push_expanded_tokens(&exp_toks, next_rel, tot_end.saturating_sub(next_rel));
            continue;
        }
        stream.push_front(next_it);
        return;
    }

    match name {
        "newcommand" | "renewcommand" | "providecommand" => {
            // Optional `*`
            consume_optional_star(stream);
            let Some(cs_name) = read_control_sequence_name(stream) else {
                ctx.issue(
                    "bad-macro-def",
                    "expected macro name after \\newcommand",
                    rel_start,
                    src_len,
                );
                return;
            };
            // Probe first for `providecommand` / dependency tracking!
            let already_exists =
                ctx.probe_macro(&cs_name).is_some() || is_builtin_control_sequence(&cs_name);
            let mut num_params = 0u8;
            let mut opt_default = None;
            if let Some((n_str, _)) = read_optional_bracket_str(stream) {
                num_params = n_str.trim().parse::<u8>().unwrap_or(0).min(9);
                if let Some((def_str, _)) = read_optional_bracket_str(stream) {
                    opt_default = Some(Arc::from(lex_tokens(&def_str)));
                }
            }
            let Some((body_toks, _)) = read_raw_token_group(stream) else {
                ctx.issue(
                    "bad-macro-def",
                    "missing replacement body in \\newcommand",
                    rel_start,
                    src_len,
                );
                return;
            };
            if name == "providecommand" && already_exists {
                return;
            }
            let hash = MacroDef::compute_hash(num_params, &opt_default, &None, &body_toks);
            let def = MacroDef {
                num_params,
                opt_default,
                pattern: None,
                body: body_toks.into(),
                def_hash128: hash,
            };
            ctx.install_macro(cs_name, def, force_global);
        }
        "def" | "edef" | "gdef" | "xdef" => {
            let is_global = force_global || matches!(name, "gdef" | "xdef");
            let Some(cs_name) = read_control_sequence_name(stream) else {
                ctx.issue(
                    "bad-def",
                    "expected control sequence after \\def",
                    rel_start,
                    src_len,
                );
                return;
            };
            // Read parameter template up to `{`!
            let mut pat_parts: Vec<DefPatPart> = Vec::new();
            let mut max_param = 0u8;
            let mut has_literals = false;
            while let Some(peek) = stream.peek() {
                let is_brace = match peek {
                    StreamItem::Cst {
                        elem: CstElement::Node(n),
                        ..
                    } => n.kind == NodeKind::BraceScope,
                    _ => peek
                        .as_token()
                        .is_some_and(|t| t.kind() == TokenKind::OpenBrace),
                };
                if is_brace {
                    break;
                }
                let it = stream.next().unwrap();
                if let Some(tok) = it.as_token() {
                    if tok.kind() == TokenKind::Whitespace || tok.kind() == TokenKind::Comment {
                        continue;
                    }
                    if tok.kind() == TokenKind::HashMark {
                        if let Some(next_it) = stream.next()
                            && let Some(nt) = next_it.as_token()
                            && let Some(d) = nt.as_str().chars().next().and_then(|c| c.to_digit(10))
                            && (1..=9).contains(&d)
                        {
                            let p = d as u8;
                            max_param = max_param.max(p);
                            pat_parts.push(DefPatPart::Param(p));
                            continue;
                        }
                    } else {
                        has_literals = true;
                        pat_parts.push(DefPatPart::Literal(tok.as_str().to_owned()));
                    }
                }
            }
            let Some((raw_body_toks, _)) = read_raw_token_group(stream) else {
                ctx.issue(
                    "bad-def",
                    "missing replacement body after \\def",
                    rel_start,
                    src_len,
                );
                return;
            };
            let body_toks = if matches!(name, "edef" | "xdef") {
                expand_edef_tokens(raw_body_toks, rel_start, src_len, ctx)
            } else {
                raw_body_toks
            };
            let pattern = if has_literals {
                Some(Arc::from(pat_parts))
            } else {
                None
            };
            let hash = MacroDef::compute_hash(max_param, &None, &pattern, &body_toks);
            let def = MacroDef {
                num_params: max_param,
                opt_default: None,
                pattern,
                body: body_toks.into(),
                def_hash128: hash,
            };
            ctx.install_macro(cs_name, def, is_global);
        }
        "let" => {
            let Some(cs_name) = read_control_sequence_name(stream) else {
                return;
            };
            stream.skip_ws_and_comments();
            if stream
                .peek()
                .and_then(StreamItem::as_token)
                .is_some_and(|t| t.as_str() == "=")
            {
                stream.next();
                stream.skip_ws_and_comments();
            }
            if let Some(rhs_it) = stream.next()
                && let Some(rhs_tok) = rhs_it.as_token()
            {
                let frozen_tok = if matches!(
                    rhs_tok.kind(),
                    TokenKind::ControlWord | TokenKind::ControlChar
                ) {
                    let (target_name, already_frozen) = split_control_word_name(rhs_tok.as_str());
                    if !already_frozen && let Some(existing_def) = ctx.probe_macro(target_name) {
                        ctx.install_macro(cs_name, existing_def, force_global);
                        return;
                    }
                    // Freeze built-in meaning at definition time so subsequent `\def\<target>`
                    // cannot retroactively alter `\cs_name`!
                    CstToken::new(rhs_tok.kind(), &format!("\\@builtin@{target_name}"))
                } else {
                    rhs_tok.clone()
                };
                let body = vec![frozen_tok];
                let hash = MacroDef::compute_hash(0, &None, &None, &body);
                ctx.install_macro(
                    cs_name,
                    MacroDef {
                        num_params: 0,
                        opt_default: None,
                        pattern: None,
                        body: body.into(),
                        def_hash128: hash,
                    },
                    force_global,
                );
            }
        }
        "DeclareMathOperator" => {
            let starred = consume_optional_star(stream);
            let Some(cs_name) = read_control_sequence_name(stream) else {
                return;
            };
            let Some((op_toks, _)) = read_raw_token_group(stream) else {
                return;
            };
            let mut body = Vec::with_capacity(op_toks.len() + 4);
            body.push(CstToken::new(TokenKind::ControlWord, "\\operatorname"));
            if starred {
                body.push(CstToken::new(TokenKind::CharTok, "*"));
            }
            body.push(CstToken::new(TokenKind::OpenBrace, "{"));
            body.extend(op_toks);
            body.push(CstToken::new(TokenKind::CloseBrace, "}"));
            let hash = MacroDef::compute_hash(0, &None, &None, &body);
            ctx.install_macro(
                cs_name,
                MacroDef {
                    num_params: 0,
                    opt_default: None,
                    pattern: None,
                    body: body.into(),
                    def_hash128: hash,
                },
                force_global,
            );
        }
        "DeclarePairedDelimiter" | "DeclarePairedDelimiters" => {
            let Some(cs_name) = read_control_sequence_name(stream) else {
                return;
            };
            let Some((open_toks, _)) = read_raw_token_group(stream) else {
                return;
            };
            let Some((close_toks, _)) = read_raw_token_group(stream) else {
                return;
            };
            let mut body = Vec::new();
            body.push(CstToken::new(TokenKind::ControlWord, "\\__paired"));
            body.push(CstToken::new(TokenKind::OpenBrace, "{"));
            body.extend(open_toks);
            body.push(CstToken::new(TokenKind::CloseBrace, "}"));
            body.push(CstToken::new(TokenKind::OpenBrace, "{"));
            body.extend(close_toks);
            body.push(CstToken::new(TokenKind::CloseBrace, "}"));
            let hash = MacroDef::compute_hash(0, &None, &None, &body);
            ctx.install_macro(
                cs_name,
                MacroDef {
                    num_params: 0,
                    opt_default: None,
                    pattern: None,
                    body: body.into(),
                    def_hash128: hash,
                },
                force_global,
            );
        }
        "DeclarePairedDelimiterX"
        | "DeclarePairedDelimitersX"
        | "DeclarePairedDelimiterXPP"
        | "DeclarePairedDelimitersXPP" => {
            let is_xpp = name.ends_with("XPP");
            let Some(cs_name) = read_control_sequence_name(stream) else {
                return;
            };
            let n_params = read_optional_bracket_str(stream)
                .and_then(|(s, _)| s.trim().parse::<u8>().ok())
                .unwrap_or(0)
                .min(9);
            let pre_toks = if is_xpp {
                read_raw_token_group(stream).map_or_else(Vec::new, |(t, _)| t)
            } else {
                Vec::new()
            };
            let Some((open_toks, _)) = read_raw_token_group(stream) else {
                return;
            };
            let Some((close_toks, _)) = read_raw_token_group(stream) else {
                return;
            };
            let post_toks = if is_xpp {
                read_raw_token_group(stream).map_or_else(Vec::new, |(t, _)| t)
            } else {
                Vec::new()
            };
            let Some((tmpl_toks, _)) = read_raw_token_group(stream) else {
                return;
            };
            let mut body = Vec::new();
            body.push(CstToken::new(TokenKind::ControlWord, "\\__pairedx"));
            for grp in [
                vec![CstToken::new(TokenKind::CharTok, &n_params.to_string())],
                pre_toks,
                open_toks,
                close_toks,
                post_toks,
                tmpl_toks,
            ] {
                body.push(CstToken::new(TokenKind::OpenBrace, "{"));
                body.extend(grp);
                body.push(CstToken::new(TokenKind::CloseBrace, "}"));
            }
            let hash = MacroDef::compute_hash(0, &None, &None, &body);
            ctx.install_macro(
                cs_name,
                MacroDef {
                    num_params: 0,
                    opt_default: None,
                    pattern: None,
                    body: body.into(),
                    def_hash128: hash,
                },
                force_global,
            );
        }
        "Newextarrow" => {
            let Some(cs_name) = read_control_sequence_name(stream) else {
                return;
            };
            let _ = read_braced_str(stream); // `{l,r}` or `{l,r,u}`
            let (code_str, _) = read_braced_str(stream).unwrap_or_default();
            let trimmed = code_str.trim();
            let code_u32 = if let Some(hex) = trimmed
                .strip_prefix("0x")
                .or_else(|| trimmed.strip_prefix("0X"))
                .or_else(|| trimmed.strip_prefix('"'))
            {
                u32::from_str_radix(hex, 16).ok()
            } else {
                trimmed.parse::<u32>().ok()
            };
            let ch = code_u32.and_then(char::from_u32).unwrap_or('\u{2192}');
            let mut body = Vec::new();
            body.push(CstToken::new(TokenKind::ControlWord, "\\__extarrow"));
            body.push(CstToken::new(TokenKind::OpenBrace, "{"));
            body.extend(lex_tokens(&ch.to_string()));
            body.push(CstToken::new(TokenKind::CloseBrace, "}"));
            let hash = MacroDef::compute_hash(0, &None, &None, &body);
            ctx.install_macro(
                cs_name,
                MacroDef {
                    num_params: 0,
                    opt_default: None,
                    pattern: None,
                    body: body.into(),
                    def_hash128: hash,
                },
                force_global,
            );
        }
        "MakeAboxedCommand" => {
            let _star = consume_optional_star(stream);
            let Some(cs_name) = read_control_sequence_name(stream) else {
                return;
            };
            let Some(boxer_name) = read_control_sequence_name(stream) else {
                return;
            };
            let expanded = format!("\\{boxer_name}{{#1}}");
            let body = lex_tokens(&expanded);
            ctx.install_macro(
                cs_name,
                MacroDef::simple(1, None, body.into()),
                force_global,
            );
        }
        "newcolumntype" => {
            let _ = read_braced_str(stream);
            let _ = read_optional_bracket_str(stream);
            let _ = read_raw_token_group(stream);
        }
        "newtagform" | "renewtagform" => {
            let _ = read_braced_str(stream);
            let _ = read_optional_bracket_str(stream);
            let _ = read_braced_str(stream);
            let _ = read_braced_str(stream);
        }
        "usetagform" | "mathtoolsset" => {
            let _ = read_braced_str(stream);
        }
        "newenvironment" | "renewenvironment" => {
            consume_optional_star(stream);
            let Some((env_name, _)) = read_braced_str(stream) else {
                return;
            };
            let mut num_params = 0u8;
            let mut opt_default: Option<Arc<[CstToken]>> = None;
            if let Some((n_str, _)) = read_optional_bracket_str(stream) {
                num_params = n_str.trim().parse::<u8>().unwrap_or(0).min(9);
                if let Some((def_str, _)) = read_optional_bracket_str(stream) {
                    opt_default = Some(Arc::from(lex_tokens(&def_str)));
                }
            }
            let Some((open_toks, _)) = read_raw_token_group(stream) else {
                return;
            };
            let Some((close_toks, _)) = read_raw_token_group(stream) else {
                return;
            };
            let mut h = Hasher128::new(0x5553_4552_454E_5632);
            h.write_u8(num_params);
            if let Some(ref def_toks) = opt_default {
                h.write_u8(1);
                h.write_u64(def_toks.len() as u64);
                for t in def_toks.iter() {
                    h.write_u128(t.hash128());
                }
            } else {
                h.write_u8(0);
            }
            h.write_u64(open_toks.len() as u64);
            for t in &open_toks {
                h.write_u128(t.hash128());
            }
            h.write_u64(close_toks.len() as u64);
            for t in &close_toks {
                h.write_u128(t.hash128());
            }
            let def = UserEnvDef {
                num_params,
                opt_default,
                open_toks: open_toks.into(),
                close_toks: close_toks.into(),
                def_hash128: h.finish(),
            };
            let trimmed = env_name.trim().to_owned();
            ctx.env.define_env(trimmed.clone(), def.clone());
            ctx.local_delta.envs.insert(trimmed.clone(), def.clone());
            if force_global {
                ctx.global_delta.envs.insert(trimmed, def);
            }
        }
        "definecolor" => {
            let Some((cname, _)) = read_braced_str(stream) else {
                return;
            };
            let Some((model, _)) = read_braced_str(stream) else {
                return;
            };
            let Some((spec, _)) = read_braced_str(stream) else {
                return;
            };
            let paint = resolve_paint_spec(model.trim(), spec.trim(), ctx, rel_start, src_len);
            ctx.install_color(cname.trim().to_owned(), paint);
        }
        _ => {}
    }
}

/// Expands macros inside `\edef` / `\xdef` replacement token lists against the definition-time
/// [`MacroEnv`] while leaving parameters (`#1`..`#9`), `\noexpand`, and primitives unexpanded.
fn expand_edef_tokens(
    raw_toks: Vec<CstToken>,
    call_start: u32,
    call_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Vec<CstToken> {
    let mut s = TokenStream::from_expanded_tokens(&raw_toks, call_start, call_len);
    let mut out = Vec::with_capacity(raw_toks.len());
    while let Some(it) = s.next() {
        let Some(tok) = it.as_token().cloned() else {
            continue;
        };
        if matches!(tok.kind(), TokenKind::ControlWord | TokenKind::ControlChar) {
            let (cs, cs_frozen) = split_control_word_name(tok.as_str());
            if tok.kind() == TokenKind::ControlWord
                && cs == "noexpand"
                && (cs_frozen || ctx.probe_macro("noexpand").is_none())
            {
                if let Some(next_it) = s.next()
                    && let Some(next_tok) = next_it.as_token()
                {
                    if out.len() >= super::MAX_SUBST_TOKENS {
                        ctx.issue(
                            "macro-buffer",
                            "macro expansion buffer limit exceeded in \\edef",
                            call_start,
                            call_len,
                        );
                        break;
                    }
                    out.push(next_tok.clone());
                }
                continue;
            }
            if !cs_frozen
                && !cs.is_empty()
                && !(tok.kind() == TokenKind::ControlWord && is_macro_def_command(cs))
                && let Some(mac) = ctx.probe_macro(cs)
            {
                if ctx.budget.expansions >= super::MAX_EXPANSIONS {
                    ctx.issue(
                        "macro-loop",
                        format!("macro expansion limit exceeded in \\edef at \\{cs}"),
                        call_start,
                        call_len,
                    );
                    out.push(tok);
                    continue;
                }
                ctx.budget.expansions += 1;
                let Some((expanded, _)) =
                    expand_macro_invocation(&mac, &mut s, call_start, call_len, ctx)
                else {
                    break;
                };
                s.push_expanded_tokens(&expanded, call_start, call_len);
                continue;
            }
        }
        if out.len() >= super::MAX_SUBST_TOKENS {
            ctx.issue(
                "macro-buffer",
                "macro expansion buffer limit exceeded in \\edef",
                call_start,
                call_len,
            );
            break;
        }
        out.push(tok);
    }
    out
}

fn consume_optional_star(stream: &mut TokenStream) -> bool {
    stream.skip_ws_and_comments();
    if stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| t.kind() == TokenKind::CharTok && t.as_str() == "*")
    {
        stream.next();
        true
    } else {
        false
    }
}

fn read_control_sequence_name(stream: &mut TokenStream) -> Option<String> {
    let (toks, _) = read_raw_token_group(stream)?;
    for t in toks {
        if t.kind() == TokenKind::ControlWord {
            return Some(
                t.as_str()
                    .strip_prefix('\\')
                    .unwrap_or(t.as_str())
                    .to_owned(),
            );
        }
        if t.kind() == TokenKind::ControlChar {
            return Some(
                t.as_str()
                    .strip_prefix('\\')
                    .unwrap_or(t.as_str())
                    .to_owned(),
            );
        }
    }
    None
}

// ============================================================================
// Design-Token Color Resolution (`PaintToken` & `ThemeSlot`)
// ============================================================================

pub(super) fn resolve_paint_spec(
    model: &str,
    spec: &str,
    ctx: &mut LowerCtx<'_, '_>,
    rel_start: u32,
    src_len: u32,
) -> PaintToken {
    let model_trim = model.trim();
    let spec_trim = spec.trim();

    if model_trim.is_empty() || model_trim == "named" {
        // 1. Check `\definecolor` custom table first (with positive/negative probe!).
        if let Some(custom) = ctx.probe_color(spec_trim) {
            return custom;
        }
        // 2. Explicit hex literal `#RGB` / `#RRGGBB` / `#RRGGBBAA` -> `FixedSrgb`!
        if spec_trim.starts_with('#') {
            if let Some(c) = crate::display::Color::from_hex(spec_trim) {
                return PaintToken::FixedSrgb(c.r, c.g, c.b, c.a);
            }
            ctx.issue(
                "bad-color",
                format!("invalid hex color '{spec_trim}'"),
                rel_start,
                src_len,
            );
            return PaintToken::Semantic(ThemeSlot::ErrorStroke);
        }
        // 3. Semantic named colors -> host-themeable `ThemeSlot` design tokens!
        if let Some(slot) = match_theme_slot(spec_trim) {
            return PaintToken::Semantic(slot);
        }
    }

    // 4. Explicit numeric models (`rgb`, `RGB`, `gray`) or exotic dvips/CSS shades -> `FixedSrgb`.
    match crate::color::color(model_trim, spec_trim, &BTreeMap::new()) {
        Ok(c) => PaintToken::FixedSrgb(c.r, c.g, c.b, c.a),
        Err(msg) => {
            ctx.issue("bad-color", msg, rel_start, src_len);
            PaintToken::Semantic(ThemeSlot::ErrorStroke)
        }
    }
}

fn match_theme_slot(name: &str) -> Option<ThemeSlot> {
    let lower = name.to_ascii_lowercase();
    Some(match lower.as_str() {
        "red" | "brickred" | "crimson" | "maroon" | "darkred" | "orangered" | "salmon" => {
            ThemeSlot::TokenRed
        }
        "blue" | "navyblue" | "royalblue" | "midnightblue" | "darkblue" | "dodgerblue"
        | "cornflowerblue" => ThemeSlot::TokenBlue,
        "green" | "forestgreen" | "olivegreen" | "olive" | "teal" | "tealblue" | "lime"
        | "darkgreen" | "emerald" | "seagreen" => ThemeSlot::TokenGreen,
        "orange" | "burntorange" | "brown" | "tan" | "sepia" | "amber" | "coral" => {
            ThemeSlot::TokenOrange
        }
        "purple" | "violet" | "magenta" | "plum" | "orchid" | "indigo" | "pink" | "fuchsia" => {
            ThemeSlot::TokenPurple
        }
        "cyan" | "turquoise" | "skyblue" | "aqua" | "cerulean" => ThemeSlot::TokenCyan,
        "yellow" | "goldenrod" | "dandelion" | "gold" | "apricot" => ThemeSlot::TokenYellow,
        "black" | "white" | "gray" | "grey" | "darkgray" | "lightgray" | "silver" => {
            ThemeSlot::TokenNeutral
        }
        _ => return None,
    })
}

// ============================================================================
// Infix Fractions (`\over`, `\atop`, `\choose`, `\brace`, `\brack`, `\above`)
// ============================================================================

pub(super) fn try_parse_infix_fraction(
    name: &str,
    rel_start: u32,
    src_len: u32,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<PendingInfix> {
    match name {
        "over" => Some(PendingInfix {
            rel_start,
            src_len,
            rule_thickness: None,
            open_delim: None,
            close_delim: None,
        }),
        "atop" => Some(PendingInfix {
            rel_start,
            src_len,
            rule_thickness: Some(SemDim::ZERO),
            open_delim: None,
            close_delim: None,
        }),
        "choose" => Some(PendingInfix {
            rel_start,
            src_len,
            rule_thickness: Some(SemDim::ZERO),
            open_delim: Some('('),
            close_delim: Some(')'),
        }),
        "brack" => Some(PendingInfix {
            rel_start,
            src_len,
            rule_thickness: Some(SemDim::ZERO),
            open_delim: Some('['),
            close_delim: Some(']'),
        }),
        "brace" => Some(PendingInfix {
            rel_start,
            src_len,
            rule_thickness: Some(SemDim::ZERO),
            open_delim: Some('{'),
            close_delim: Some('}'),
        }),
        "above" => {
            let (mut dim, dim_end) = read_inline_dimen_spanned(stream, ctx, rel_start + src_len);
            dim.value = dim.value.max(0);
            Some(PendingInfix {
                rel_start,
                src_len: dim_end.saturating_sub(rel_start).max(src_len),
                rule_thickness: Some(dim),
                open_delim: None,
                close_delim: None,
            })
        }
        "overwithdelims" | "atopwithdelims" | "abovewithdelims" => {
            let (open_delim, p1) = read_delimiter_token(stream, ctx, rel_start + src_len);
            let (close_delim, p2) = read_delimiter_token(stream, ctx, p1);
            let mut end_p = p2;
            let rule_thickness = if name == "abovewithdelims" {
                let (mut dim, p3) = read_inline_dimen_spanned(stream, ctx, p2);
                end_p = p3.max(p2);
                dim.value = dim.value.max(0);
                Some(dim)
            } else if name == "atopwithdelims" {
                Some(SemDim::ZERO)
            } else {
                None
            };
            Some(PendingInfix {
                rel_start,
                src_len: end_p.saturating_sub(rel_start),
                rule_thickness,
                open_delim,
                close_delim,
            })
        }
        _ => None,
    }
}

pub(super) fn build_infix_frac_item(
    mut num_items: Vec<SemanticItem>,
    mut den_items: Vec<SemanticItem>,
    inf: PendingInfix,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let start_rel = num_items
        .first()
        .map_or(inf.rel_start, |f| f.rel_src_start.min(inf.rel_start));
    let end_rel = den_items
        .last()
        .map(|l| l.rel_src_start.saturating_add(l.src_len))
        .unwrap_or(inf.rel_start.saturating_add(inf.src_len));
    let total_len = end_rel.saturating_sub(start_rel);

    // TeX `OverItem`: font size and color switches in `num` before `\over` persist onto
    // the fraction rule, denominator, and closing delimiter (while `\displaystyle` stays in `num`)!
    let size_factor = num_items.iter().rev().find_map(|it| match &it.node.kind {
        SemanticKind::StyleChange {
            scale_factor: Some(sf),
            ..
        } => Some(*sf),
        _ => None,
    });
    let frac_ink = num_items.iter().rev().find_map(|it| match &it.node.kind {
        SemanticKind::StyleChange { ink: Some(p), .. } => Some(*p),
        _ => None,
    });

    let num_start = num_items.first().map_or(start_rel, |f| f.rel_src_start);
    let num_end = num_items
        .last()
        .map_or(inf.rel_start, |l| l.rel_src_start + l.src_len);
    for it in &mut num_items {
        it.rel_src_start = it.rel_src_start.saturating_sub(num_start);
    }
    let den_start = den_items
        .first()
        .map_or(inf.rel_start + inf.src_len, |f| f.rel_src_start);
    let den_end = den_items
        .last()
        .map_or(end_rel, |l| l.rel_src_start + l.src_len);
    for it in &mut den_items {
        it.rel_src_start = it.rel_src_start.saturating_sub(den_start);
    }

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
    let num_item = SemanticItem {
        rel_src_start: num_start.saturating_sub(start_rel),
        src_len: num_end.saturating_sub(num_start),
        node: Arc::new(SemanticNode::new(
            num_end.saturating_sub(num_start),
            SemanticKind::Row {
                items: num_items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        )),
    };
    let den_item = SemanticItem {
        rel_src_start: den_start.saturating_sub(start_rel),
        src_len: den_end.saturating_sub(den_start),
        node: Arc::new(SemanticNode::new(
            den_end.saturating_sub(den_start),
            SemanticKind::Row {
                items: den_items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        )),
    };
    SemanticItem {
        rel_src_start: start_rel,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Frac {
                num: num_item,
                den: den_item,
                rule_thickness: inf.rule_thickness,
                forced_style: None,
                size_factor,
                frac_ink,
                open_delim: inf.open_delim,
                close_delim: inf.close_delim,
                num_align: ColPlacement::Mid,
                den_align: ColPlacement::Mid,
                nice: false,
            },
        )),
    }
}

// ============================================================================
// Delimiter & Dimension Parsing Helpers
// ============================================================================

pub(super) fn read_delimiter_token(
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_end: u32,
) -> (Option<char>, u32) {
    read_delimiter_token_inner(stream, ctx, fallback_end, false)
}

pub(super) fn read_optional_delimiter_token(
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_end: u32,
) -> (Option<char>, u32) {
    read_delimiter_token_inner(stream, ctx, fallback_end, true)
}

fn read_delimiter_token_inner(
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_end: u32,
    allow_empty_group: bool,
) -> (Option<char>, u32) {
    let mut local_stream: Option<TokenStream> = None;
    let mut outer_end_override: Option<u32> = None;
    let mut in_arg_scope = false;
    loop {
        let has_local = local_stream.is_some();
        let cur_stream = local_stream.as_mut().unwrap_or(stream);
        cur_stream.skip_ws_and_comments();
        let Some(it) = cur_stream.next() else {
            let end_pos = outer_end_override.unwrap_or(fallback_end);
            if allow_empty_group && in_arg_scope {
                return (None, end_pos);
            }
            ctx.issue("missing-delim", "missing delimiter", end_pos, 0);
            return (None, end_pos);
        };
        let rel_start = it.rel_start();
        let src_len = it.src_len();
        let end_rel = outer_end_override.unwrap_or_else(|| rel_start.saturating_add(src_len));

        if let StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } = &it
            && n.kind == NodeKind::BraceScope
            && n.children.len() >= 2
        {
            // `{ ( }` or `{}` braced delimiter argument — unwrap iteratively without C stack recursion!
            outer_end_override.get_or_insert(rel_start.saturating_add(src_len));
            in_arg_scope = true;
            local_stream = Some(TokenStream::from_elements(
                &n.children[1..n.children.len() - 1],
                rel_start + 1,
            ));
            continue;
        }

        let Some(tok) = it.as_token() else {
            return (None, end_rel);
        };

        if tok.kind() == TokenKind::OpenBrace {
            let group = collect_expanded_brace_group(cur_stream);
            outer_end_override.get_or_insert(end_rel);
            in_arg_scope = true;
            local_stream = Some(TokenStream::from_expanded_tokens(
                &group,
                rel_start,
                end_rel.saturating_sub(rel_start),
            ));
            continue;
        }

        if tok.kind() == TokenKind::ControlWord {
            let (name, is_frozen_builtin) = split_control_word_name(tok.as_str());
            if !is_frozen_builtin
                && let Some(mac) = ctx.probe_macro(name)
                && ctx.budget.expansions < super::MAX_EXPANSIONS
            {
                ctx.budget.expansions += 1;
                let Some((exp_toks, tot_end)) =
                    expand_macro_invocation(&mac, cur_stream, rel_start, src_len, ctx)
                else {
                    return (None, end_rel);
                };
                if allow_empty_group && !has_local {
                    outer_end_override.get_or_insert(tot_end);
                    in_arg_scope = true;
                    local_stream = Some(TokenStream::from_expanded_tokens(
                        &exp_toks,
                        rel_start,
                        tot_end.saturating_sub(rel_start),
                    ));
                } else {
                    cur_stream.push_expanded_tokens(
                        &exp_toks,
                        rel_start,
                        tot_end.saturating_sub(rel_start),
                    );
                }
                continue;
            }
            let ch = match name {
                "lvert" | "rvert" | "vert" => Some('|'),
                "lVert" | "rVert" | "Vert" => Some('\u{2016}'),
                "langle" => Some('\u{27E8}'),
                "rangle" => Some('\u{27E9}'),
                "lfloor" => Some('\u{230A}'),
                "rfloor" => Some('\u{230B}'),
                "lceil" => Some('\u{2308}'),
                "rceil" => Some('\u{2309}'),
                "lbrace" => Some('{'),
                "rbrace" => Some('}'),
                "lbrack" => Some('['),
                "rbrack" => Some(']'),
                "lparen" => Some('('),
                "rparen" => Some(')'),
                "lgroup" => Some('\u{27EE}'),
                "rgroup" => Some('\u{27EF}'),
                "lmoustache" => Some('\u{23B0}'),
                "rmoustache" => Some('\u{23B1}'),
                "ulcorner" => Some('\u{231C}'),
                "urcorner" => Some('\u{231D}'),
                "llcorner" => Some('\u{231E}'),
                "lrcorner" => Some('\u{231F}'),
                "uparrow" => Some('\u{2191}'),
                "downarrow" => Some('\u{2193}'),
                "updownarrow" => Some('\u{2195}'),
                "Uparrow" => Some('\u{21D1}'),
                "Downarrow" => Some('\u{21D3}'),
                "Updownarrow" => Some('\u{21D5}'),
                "backslash" => Some('\\'),
                _ => symbol_command(name).map(|(c, _, _)| c),
            };
            return (ch, end_rel);
        }

        if tok.kind() == TokenKind::ControlChar {
            let (s, is_frozen_builtin) = split_control_word_name(tok.as_str());
            if !is_frozen_builtin
                && !s.is_empty()
                && let Some(mac) = ctx.probe_macro(s)
                && ctx.budget.expansions < super::MAX_EXPANSIONS
            {
                ctx.budget.expansions += 1;
                let Some((exp_toks, tot_end)) =
                    expand_macro_invocation(&mac, cur_stream, rel_start, src_len, ctx)
                else {
                    return (None, end_rel);
                };
                if allow_empty_group && !has_local {
                    outer_end_override.get_or_insert(tot_end);
                    in_arg_scope = true;
                    local_stream = Some(TokenStream::from_expanded_tokens(
                        &exp_toks,
                        rel_start,
                        tot_end.saturating_sub(rel_start),
                    ));
                } else {
                    cur_stream.push_expanded_tokens(
                        &exp_toks,
                        rel_start,
                        tot_end.saturating_sub(rel_start),
                    );
                }
                continue;
            }
            let ch = match s {
                "{" => Some('{'),
                "}" => Some('}'),
                "|" => Some('\u{2016}'),
                _ => s.chars().next(),
            };
            return (ch, end_rel);
        }

        let s = tok.as_str();
        if s == "." {
            return (None, end_rel);
        }
        return (s.chars().next(), end_rel);
    }
}

pub(super) fn parse_dim_str(raw: &str) -> Option<SemDim> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    // TeX `true` prefix (`2truept`, `1trueem`, `3truecm`, ...): always physical/unscaled (`FixedEm`)!
    for &(u_str, _) in &crate::tex::unit_util::UNIT_CASES {
        let true_unit = format!("true{u_str}");
        if let Some(num_part) = s.strip_suffix(&true_unit) {
            let with_unit = format!("{num_part}{u_str}");
            if let Some(len) = crate::tex::unit_util::length(&with_unit) {
                return Some(SemDim {
                    value: em_from_f32(len.em),
                    unit: DimUnit::FixedEm,
                });
            }
        }
    }
    let len = crate::tex::unit_util::length(s)?;
    Some(conv_ast_length(len))
}

fn read_braced_dimen(
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback: u32,
) -> (SemDim, u32) {
    if let Some((s, end_rel)) = read_braced_str(stream) {
        if let Some(d) = parse_dim_str(&s) {
            return (d, end_rel);
        }
        ctx.issue("bad-dimen", format!("invalid dimension '{s}'"), fallback, 0);
        return (SemDim::ZERO, end_rel);
    }
    ctx.issue("missing-dimen", "missing dimension argument", fallback, 0);
    (SemDim::ZERO, fallback)
}

fn read_inline_dimen_spanned(
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback: u32,
) -> (SemDim, u32) {
    stream.skip_ws_and_comments();
    // If braced (`\kern{2pt}`), read braced!
    if stream.peek().is_some_and(|it| match it {
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } => n.kind == NodeKind::BraceScope,
        _ => it
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::OpenBrace),
    }) {
        return read_braced_dimen(stream, ctx, fallback);
    }

    // Unbraced TeX dimen: optional `+`/`-` sign runs, digits/`.`/`,`, optional `true`, then 2-letter unit!
    let mut buf = String::new();
    let mut end_rel = fallback;
    let mut saw_digit = false;
    while let Some(it) = stream.peek() {
        let Some(tok) = it.as_token() else {
            break;
        };
        if tok.kind() == TokenKind::Whitespace && !saw_digit {
            stream.next();
            continue;
        }
        let s = tok.as_str();
        if s.len() == 1 {
            let b = s.as_bytes()[0];
            if b.is_ascii_digit() {
                saw_digit = true;
                buf.push(b as char);
                let consumed = stream.next().unwrap();
                end_rel = end_rel.max(consumed.rel_start().saturating_add(consumed.src_len()));
                continue;
            }
            if matches!(b, b'.' | b',') || (!saw_digit && matches!(b, b'+' | b'-')) {
                buf.push(b as char);
                let consumed = stream.next().unwrap();
                end_rel = end_rel.max(consumed.rel_start().saturating_add(consumed.src_len()));
                continue;
            }
        }
        break;
    }
    stream.skip_ws_and_comments();
    let mut unit_letters = String::new();
    while unit_letters.len() < 6 {
        if let Some(it) = stream.peek()
            && let Some(tok) = it.as_token()
            && tok.kind() == TokenKind::CharTok
            && tok.as_str().len() == 1
            && tok.as_str().as_bytes()[0].is_ascii_alphabetic()
        {
            unit_letters.push_str(tok.as_str());
            let consumed = stream.next().unwrap();
            end_rel = end_rel.max(consumed.rel_start().saturating_add(consumed.src_len()));
            // Stop once we matched a complete 2-letter unit (or `true` + 2-letter unit)!
            let ul = unit_letters.as_str();
            let matched_unit = if let Some(after_true) = ul.strip_prefix("true") {
                after_true.len() == 2
            } else {
                !"true".starts_with(ul) && ul.len() == 2
            };
            if matched_unit {
                break;
            }
        } else {
            break;
        }
    }
    buf.push_str(&unit_letters);
    let dim = parse_dim_str(&buf).unwrap_or_else(|| {
        ctx.issue(
            "bad-dimen",
            format!("invalid inline dimension '{buf}'"),
            fallback,
            0,
        );
        SemDim::ZERO
    });
    (dim, end_rel)
}

/// Consumes optional `plus <dimen|num fil[l][l]>` and `minus <dimen|num fil[l][l]>` glue components
/// after `\hskip` / `\mskip` so stretch/shrink specs are never set as stray math letters.
fn skip_glue_spec(stream: &mut TokenStream, cur_end: u32) -> u32 {
    let mut end_rel = cur_end;
    for kw in ["plus", "minus"] {
        let mut saved: Vec<StreamItem> = Vec::new();
        while let Some(it) = stream.peek() {
            if it
                .as_token()
                .is_some_and(|t| matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
            {
                saved.push(stream.next().unwrap());
            } else {
                break;
            }
        }
        let mut matched_kw = true;
        for kw_ch in kw.chars() {
            if let Some(it) = stream.peek()
                && it.as_token().is_some_and(|t| {
                    t.kind() == TokenKind::CharTok
                        && t.as_str().len() == 1
                        && t.as_str()
                            .chars()
                            .next()
                            .is_some_and(|c| c.eq_ignore_ascii_case(&kw_ch))
                })
            {
                saved.push(stream.next().unwrap());
            } else {
                matched_kw = false;
                break;
            }
        }
        if !matched_kw {
            for it in saved.into_iter().rev() {
                stream.push_front(it);
            }
            continue;
        }
        // Read number + unit (`pt`, `em`, `fil`, `fill`, `filll`, ...).
        stream.skip_ws_and_comments();
        while let Some(it) = stream.peek() {
            if it.as_token().is_some_and(|t| {
                t.as_str().len() == 1
                    && (t.as_str().as_bytes()[0].is_ascii_digit()
                        || matches!(t.as_str().as_bytes()[0], b'+' | b'-' | b'.' | b','))
            }) {
                let c = stream.next().unwrap();
                end_rel = end_rel.max(c.rel_start().saturating_add(c.src_len()));
            } else {
                break;
            }
        }
        stream.skip_ws_and_comments();
        let mut unit_s = String::new();
        while unit_s.len() < 6 {
            if let Some(it) = stream.peek()
                && it.as_token().is_some_and(|t| {
                    t.kind() == TokenKind::CharTok
                        && t.as_str().len() == 1
                        && t.as_str().as_bytes()[0].is_ascii_alphabetic()
                })
            {
                let c = stream.next().unwrap();
                unit_s.push_str(c.as_token().unwrap().as_str());
                end_rel = end_rel.max(c.rel_start().saturating_add(c.src_len()));
                let u = unit_s.to_ascii_lowercase();
                if u.starts_with("fil") {
                    while let Some(l_it) = stream.peek() {
                        if l_it.as_token().is_some_and(|t| {
                            t.kind() == TokenKind::CharTok && t.as_str().eq_ignore_ascii_case("l")
                        }) {
                            let lc = stream.next().unwrap();
                            end_rel = end_rel.max(lc.rel_start().saturating_add(lc.src_len()));
                        } else {
                            break;
                        }
                    }
                    break;
                }
                let done = if let Some(after_true) = u.strip_prefix("true") {
                    after_true.len() == 2
                } else {
                    !"true".starts_with(&u) && !"fil".starts_with(&u) && u.len() == 2
                };
                if done {
                    break;
                }
            } else {
                break;
            }
        }
    }
    end_rel
}

// ============================================================================
// Main Built-In Command Dispatcher (`dispatch_math_command`)
// ============================================================================

pub(super) fn dispatch_math_command(
    name: &str,
    rel_start: u32,
    src_len: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    let cmd_end = rel_start.saturating_add(src_len);

    // 1. Scoped macro/env/color definition commands & zero-item directives.
    if is_macro_def_command(name) {
        handle_macro_def_command(name, rel_start, src_len, stream, ctx, false);
        return None;
    }
    if matches!(
        name,
        "relax"
            | "DOTSB"
            | "DOTSI"
            | "DOTSX"
            | "allowbreak"
            | "goodbreak"
            | "badbreak"
            | "nobreak"
            | "notag"
            | "nonumber"
    ) {
        return None;
    }
    if matches!(name, "break" | "newline" | "cr") {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(src_len, SemanticKind::LineBreak)),
        });
    }
    if matches!(name, "tag" | "label") {
        consume_optional_star(stream);
        let _ = read_braced_str(stream);
        return None;
    }
    if name == "hsize" {
        stream.skip_ws_and_comments();
        if stream
            .peek()
            .and_then(StreamItem::as_token)
            .is_some_and(|t| t.as_str() == "=")
        {
            stream.next();
        }
        let (dim, _) = read_inline_dimen_spanned(stream, ctx, cmd_end);
        let encoded = format!("{}:{}", dim.value, dim.unit as u8);
        ctx.install_macro(
            "@hsize".into(),
            MacroDef::simple(0, None, lex_tokens(&encoded).into()),
            false,
        );
        return None;
    }

    // 2. Paired delimiter & custom extensible arrow helpers (`\DeclarePairedDelimiter*`, `\Newextarrow`).
    if name == "__extarrow" {
        let (ch_str, _) = read_braced_str(stream).unwrap_or_default();
        let arrow_ch = ch_str.chars().next().unwrap_or('\u{2192}');
        let under = read_optional_bracket_math_arg(stream, mode, ctx);
        let over = read_field_arg(stream, mode, ctx, cmd_end);
        let end_rel = over.rel_src_start.saturating_add(over.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        let over_opt = (!is_empty_or_placeholder(&over.node)).then(|| SemanticItem {
            rel_src_start: over.rel_src_start.saturating_sub(rel_start),
            src_len: over.src_len,
            node: over.node,
        });
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::ExtArrow {
                    arrow_ch,
                    over: over_opt,
                    under: under.map(|u| SemanticItem {
                        rel_src_start: u.rel_src_start.saturating_sub(rel_start),
                        src_len: u.src_len,
                        node: u.node,
                    }),
                    min_width_em: ONE_EM,
                },
            )),
        });
    }
    if name == "__pairedx" {
        let (n_str, _) = read_braced_str(stream).unwrap_or_default();
        let (pre_toks, _) = read_raw_token_group(stream).unwrap_or_default();
        let (open_str, _) = read_braced_str(stream).unwrap_or_default();
        let (close_str, _) = read_braced_str(stream).unwrap_or_default();
        let (post_toks, _) = read_raw_token_group(stream).unwrap_or_default();
        let (tmpl_toks, _) = read_raw_token_group(stream).unwrap_or_default();
        let n_params = n_str.trim().parse::<usize>().unwrap_or(0).min(9);
        let starred = consume_optional_star(stream);
        let size_opt = if !starred {
            read_optional_bracket_str(stream).map(|(s, _)| s)
        } else {
            None
        };
        let mut args: [Vec<CstToken>; 9] = Default::default();
        let mut max_end = cmd_end;
        for slot in args.iter_mut().take(n_params) {
            if let Some((toks, e)) = read_raw_token_group(stream) {
                max_end = max_end.max(e);
                *slot = toks;
            }
        }
        let total_len = max_end.saturating_sub(rel_start);
        let delim_toks = if starred {
            lex_tokens("\\middle")
        } else if let Some(ref sz) = size_opt {
            lex_tokens(sz.trim())
        } else {
            Vec::new()
        };
        let subst_delimsize = |toks: Vec<CstToken>| -> Vec<CstToken> {
            let mut out = Vec::with_capacity(toks.len());
            for t in toks {
                if t.kind() == TokenKind::ControlWord && t.as_str() == "\\delimsize" {
                    out.extend(delim_toks.iter().cloned());
                } else {
                    out.push(t);
                }
            }
            out
        };
        let rem_toks = super::MAX_EXPANDED_TOKENS
            .saturating_sub(ctx.budget.expanded_tokens)
            .min(super::MAX_SUBST_TOKENS);
        let rem_bytes = super::MAX_EXPANDED_BYTES
            .saturating_sub(ctx.budget.expanded_bytes)
            .min(super::MAX_SUBST_BYTES);
        let Some((pre_sub, pre_b)) =
            substitute_macro_params_bounded(&pre_toks, &args, rem_toks, rem_bytes)
        else {
            ctx.issue(
                "macro-buffer",
                "macro expansion buffer limit exceeded",
                rel_start,
                total_len,
            );
            return Some(make_malformed_cmd_item(
                "\\DeclarePairedDelimiterXPP",
                rel_start,
                total_len,
                ctx,
            ));
        };
        let rem_toks2 = rem_toks.saturating_sub(pre_sub.len());
        let rem_bytes2 = rem_bytes.saturating_sub(pre_b);
        let Some((raw_body_sub, body_b)) =
            substitute_macro_params_bounded(&tmpl_toks, &args, rem_toks2, rem_bytes2)
        else {
            ctx.issue(
                "macro-buffer",
                "macro expansion buffer limit exceeded",
                rel_start,
                total_len,
            );
            return Some(make_malformed_cmd_item(
                "\\DeclarePairedDelimiterXPP",
                rel_start,
                total_len,
                ctx,
            ));
        };
        let body_sub = subst_delimsize(raw_body_sub);
        let rem_toks3 = rem_toks2.saturating_sub(body_sub.len());
        let rem_bytes3 = rem_bytes2.saturating_sub(body_b);
        let Some((post_sub, post_b)) =
            substitute_macro_params_bounded(&post_toks, &args, rem_toks3, rem_bytes3)
        else {
            ctx.issue(
                "macro-buffer",
                "macro expansion buffer limit exceeded",
                rel_start,
                total_len,
            );
            return Some(make_malformed_cmd_item(
                "\\DeclarePairedDelimiterXPP",
                rel_start,
                total_len,
                ctx,
            ));
        };
        let added_toks = pre_sub.len() + body_sub.len() + post_sub.len();
        let added_bytes = pre_b + body_b + post_b;
        if ctx.budget.expanded_tokens.saturating_add(added_toks) > super::MAX_EXPANDED_TOKENS
            || ctx.budget.expanded_bytes.saturating_add(added_bytes) > super::MAX_EXPANDED_BYTES
        {
            ctx.issue(
                "macro-buffer",
                "macro expansion buffer limit exceeded",
                rel_start,
                total_len,
            );
            return Some(make_malformed_cmd_item(
                "\\DeclarePairedDelimiterXPP",
                rel_start,
                total_len,
                ctx,
            ));
        }
        ctx.budget.expanded_tokens = ctx.budget.expanded_tokens.saturating_add(added_toks);
        ctx.budget.expanded_bytes = ctx.budget.expanded_bytes.saturating_add(added_bytes);
        let (before, after) = if starred {
            (
                format!("\\mathopen{{}}\\mathclose{{\\left{open_str}"),
                format!("\\right{close_str}}}"),
            )
        } else if let Some(sz) = size_opt.filter(|s| !s.trim().is_empty()) {
            let sz = sz.trim();
            (
                format!("\\mathopen{{{sz}l{open_str}}}"),
                format!("\\mathclose{{{sz}r{close_str}}}"),
            )
        } else {
            (
                if open_str.trim().is_empty() || open_str.trim() == "." {
                    String::new()
                } else {
                    format!("\\mathopen{{{open_str}}}")
                },
                if close_str.trim().is_empty() || close_str.trim() == "." {
                    String::new()
                } else {
                    format!("\\mathclose{{{close_str}}}")
                },
            )
        };
        let mut full_toks = pre_sub;
        full_toks.extend(lex_tokens(&before));
        full_toks.extend(body_sub);
        full_toks.extend(lex_tokens(&after));
        full_toks.extend(post_sub);
        let mut sub_s = TokenStream::from_expanded_tokens(&full_toks, 0, total_len);
        let (seq, _) = lower_stream_until(&mut sub_s, mode, ctx, StopCond::None);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: seq.into(),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            )),
        });
    }
    if name == "__paired" {
        let (open_str, _) = read_braced_str(stream).unwrap_or_default();
        let (close_str, _) = read_braced_str(stream).unwrap_or_default();
        let starred = consume_optional_star(stream);
        let size_opt = if !starred {
            read_optional_bracket_str(stream).map(|(s, _)| s)
        } else {
            None
        };
        let body = read_field_arg(stream, mode, ctx, cmd_end);
        let end_rel = body.rel_src_start.saturating_add(body.src_len);
        let total_len = end_rel.saturating_sub(rel_start);
        if starred {
            let od = if open_str.trim().is_empty() {
                None
            } else {
                let mut o_stream =
                    TokenStream::from_expanded_tokens(&lex_tokens(&open_str), rel_start, 0);
                read_optional_delimiter_token(&mut o_stream, ctx, cmd_end).0
            };
            let cd = if close_str.trim().is_empty() {
                None
            } else {
                let mut c_stream =
                    TokenStream::from_expanded_tokens(&lex_tokens(&close_str), rel_start, 0);
                read_optional_delimiter_token(&mut c_stream, ctx, cmd_end).0
            };
            let body_rel = body.rel_src_start.saturating_sub(rel_start);
            let close_span = if total_len > body_rel && total_len > 0 {
                (total_len - 1, 1)
            } else {
                (0, total_len)
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            return Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::DelimGroup {
                        open_delim: od,
                        open_span: (0, body_rel.max(u32::from(total_len > 0))),
                        segments: Arc::from([SemanticItem {
                            rel_src_start: body_rel,
                            src_len: body.src_len,
                            node: body.node,
                        }]),
                        middles: Arc::from(&[][..]),
                        close_delim: cd,
                        close_span,
                    },
                )),
            });
        }
        let (open_tex, close_tex) = if let Some(sz) = size_opt {
            let trimmed = sz.trim();
            let o = if open_str.trim().is_empty() {
                String::new()
            } else {
                format!("{trimmed}l{open_str}")
            };
            let c = if close_str.trim().is_empty() {
                String::new()
            } else {
                format!("{trimmed}r{close_str}")
            };
            (o, c)
        } else {
            let o = if open_str.trim().is_empty() || open_str.trim() == "." {
                String::new()
            } else {
                format!("\\mathopen{{{open_str}}}")
            };
            let c = if close_str.trim().is_empty() || close_str.trim() == "." {
                String::new()
            } else {
                format!("\\mathclose{{{close_str}}}")
            };
            (o, c)
        };
        let mut open_stream = TokenStream::from_expanded_tokens(&lex_tokens(&open_tex), 0, 0);
        let (mut seq, _) = lower_stream_until(&mut open_stream, mode, ctx, StopCond::None);
        seq.push(SemanticItem {
            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
            src_len: body.src_len,
            node: body.node,
        });
        let mut close_stream = TokenStream::from_expanded_tokens(&lex_tokens(&close_tex), 0, 0);
        let (close_seq, _) = lower_stream_until(&mut close_stream, mode, ctx, StopCond::None);
        seq.extend(close_seq);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: seq.into(),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            )),
        });
    }

    // 3. Explicit spacing commands (`\quad`, `\qquad`, `\,`, `\thinspace`, etc.).
    if let Some(sp) = space_command(name) {
        let dim = conv_ast_length(sp);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(src_len, SemanticKind::Kern(dim))),
        });
    }

    // 4. Style, size, cramped, and `\nonscript` inline switches.
    if let Some(sw) = match_style_or_size_switch(name) {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(src_len, sw)),
        });
    }

    // 5. Math alphabet wrappers (`\mathrm`, `\mathbf`, `\mathcal`, `\mathbb`, `\mathfrak`, `\mathsf`, `\mathtt`, `\mathscr`, `\boldsymbol`).
    if let Some((next_font, next_bold)) = match_math_alphabet(name, mode) {
        let sub_mode = ScopeMode {
            in_text: false,
            font: next_font,
            bold_mode: next_bold,
        };
        let arg = read_field_arg(stream, sub_mode, ctx, cmd_end);
        let end_rel = arg.rel_src_start.saturating_add(arg.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: Arc::from([SemanticItem {
                        rel_src_start: arg.rel_src_start.saturating_sub(rel_start),
                        src_len: arg.src_len,
                        node: arg.node,
                    }]),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            )),
        });
    }

    // 6. Text boxes (`\text`, `\textrm`, `\textup`, `\textbf`, `\textit`, `\emph`, `\textsf`, `\texttt`, `\mbox`, `\hbox`).
    if let Some(t_font) = match_text_box_command(name, mode) {
        let sub_mode = ScopeMode {
            in_text: true,
            font: t_font,
            bold_mode: false,
        };
        let arg = read_field_arg(stream, sub_mode, ctx, cmd_end);
        let end_rel = arg.rel_src_start.saturating_add(arg.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: Arc::from([SemanticItem {
                        rel_src_start: arg.rel_src_start.saturating_sub(rel_start),
                        src_len: arg.src_len,
                        node: arg.node,
                    }]),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            )),
        });
    }

    // 7. Fractions & Binomials (`\frac`, `\dfrac`, `\tfrac`, `\cfrac`, `\binom`, `\dbinom`, `\tbinom`, `\genfrac`, `\nicefrac`, `\splitfrac`, `\unit`, `\units`, `\unitfrac`).
    if matches!(
        name,
        "frac"
            | "dfrac"
            | "tfrac"
            | "cfrac"
            | "binom"
            | "dbinom"
            | "tbinom"
            | "genfrac"
            | "nicefrac"
            | "unitfrac"
            | "splitfrac"
            | "splitdfrac"
    ) {
        return Some(lower_fraction_command(
            name, rel_start, cmd_end, stream, mode, ctx,
        ));
    }

    // 8. Radicals (`\sqrt`, `\root ... \of`, `\uproot`, `\leftroot`).
    if matches!(name, "uproot" | "leftroot") {
        let key = if name == "uproot" {
            "@uproot"
        } else {
            "@leftroot"
        };
        if ctx.probe_macro("@in_root").is_none() {
            ctx.issue(
                "misplaced-root",
                format!("\\{name} can appear only within a radical degree"),
                rel_start,
                src_len,
            );
            let _ = read_braced_str(stream);
            return None;
        }
        if ctx.local_delta.macros.contains_key(key) {
            ctx.issue(
                "multiple-root",
                format!("multiple use of \\{name} in radical degree"),
                rel_start,
                src_len,
            );
            let _ = read_braced_str(stream);
            return None;
        }
        let (n_str, _) = read_braced_str(stream).unwrap_or_default();
        let trimmed = n_str.trim();
        if let Ok(val) = trimmed.parse::<i32>() {
            let encoded = lex_tokens(&val.to_string());
            ctx.install_macro(key.into(), MacroDef::simple(0, None, encoded.into()), false);
        } else {
            ctx.issue(
                "bad-int",
                format!("argument to \\{name} must be an integer"),
                rel_start,
                src_len,
            );
        }
        return None;
    }
    if name == "sqrt" {
        let deg = read_radical_bracket_deg(stream, mode, ctx);
        let body = read_field_arg(stream, mode, ctx, cmd_end);
        let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        let reb_deg = deg.map(|d| SemanticItem {
            rel_src_start: d.rel_src_start.saturating_sub(rel_start),
            src_len: d.src_len,
            node: d.node,
        });
        let reb_body = SemanticItem {
            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
            src_len: body.src_len,
            node: body.node,
        };
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Radical {
                    deg: reb_deg,
                    body: reb_body,
                },
            )),
        });
    }
    if name == "root" {
        ctx.depth += 1;
        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
        let (mut deg_items, reason, up_mu, left_mu) = ctx.with_local_group(|ctx| {
            ctx.install_macro(
                "@in_root".into(),
                MacroDef::simple(0, None, Arc::from(&[][..])),
                false,
            );
            let (items, r) = lower_stream_until(stream, mode, ctx, StopCond::OfKeyword);
            let read_shift = |ctx: &mut LowerCtx<'_, '_>, k: &str| -> i32 {
                ctx.local_delta
                    .macros
                    .get(k)
                    .and_then(|m| {
                        let s: String = m.body.iter().map(CstToken::as_str).collect();
                        s.trim().parse::<i32>().ok()
                    })
                    .unwrap_or(0)
            };
            let up = read_shift(ctx, "@uproot");
            let left = read_shift(ctx, "@leftroot");
            (items, r, up, left)
        });
        ctx.depth -= 1;
        let of_end = match reason {
            StopReason::OfKeyword { end_rel } => end_rel,
            _ => {
                ctx.issue(
                    "missing-of",
                    "expected \\of after \\root",
                    rel_start,
                    src_len,
                );
                cmd_end
            }
        };
        let deg_start = deg_items.first().map_or(cmd_end, |f| f.rel_src_start);
        let deg_end = deg_items
            .last()
            .map_or(of_end, |l| l.rel_src_start + l.src_len);
        for it in &mut deg_items {
            it.rel_src_start = it.rel_src_start.saturating_sub(deg_start);
        }
        let body = read_field_arg(stream, mode, ctx, of_end);
        let end_rel = body.rel_src_start.saturating_add(body.src_len).max(of_end);
        let total_len = end_rel.saturating_sub(rel_start);
        let deg_len = deg_end.saturating_sub(deg_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
        let mut deg_node = Arc::new(SemanticNode::new(
            deg_len,
            SemanticKind::Row {
                items: deg_items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        if up_mu != 0 || left_mu != 0 {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            deg_node = Arc::new(SemanticNode::new(
                deg_len,
                SemanticKind::Shift {
                    du: SemDim::math_mu(em_ratio(ONE_EM, i64::from(-left_mu), 18)),
                    dv: SemDim::math_mu(em_ratio(ONE_EM, i64::from(up_mu), 18)),
                    body: SemanticItem {
                        rel_src_start: 0,
                        src_len: deg_len,
                        node: deg_node,
                    },
                },
            ));
        }
        let deg_item = SemanticItem {
            rel_src_start: deg_start.saturating_sub(rel_start),
            src_len: deg_len,
            node: deg_node,
        };
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Radical {
                    deg: Some(deg_item),
                    body: SemanticItem {
                        rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                        src_len: body.src_len,
                        node: body.node,
                    },
                },
            )),
        });
    }

    // 9. Auto-sized `\left ... \middle ... \right` (forms a TeX group; cannot escape `{...}`, INV-2).
    if name == "left" {
        let (open_delim, after_open) = read_delimiter_token(stream, ctx, cmd_end);
        let open_span = (0, after_open.saturating_sub(rel_start));
        let mut segments: Vec<SemanticItem> = Vec::new();
        let mut middles: Vec<(Option<char>, u32, u32)> = Vec::new();
        let mut seg_hint_start = after_open;
        let close_delim;
        let close_span;
        let final_end;

        let saved_env = ctx.env.clone();
        let mut saved_local = ctx.local_delta.clone();
        let saved_global = std::mem::take(&mut ctx.global_delta);

        let mut seg_mode = mode;

        loop {
            let (mut seg_items, reason, end_mode) =
                super::lower_stream_until_mode(stream, seg_mode, ctx, StopCond::RightDelim);
            seg_mode = end_mode;
            let seg_s = seg_items
                .first()
                .map_or(seg_hint_start, |f| f.rel_src_start);
            let seg_e = seg_items
                .last()
                .map_or(seg_s, |l| l.rel_src_start.saturating_add(l.src_len));
            for it in &mut seg_items {
                it.rel_src_start = it.rel_src_start.saturating_sub(seg_s);
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            segments.push(SemanticItem {
                rel_src_start: seg_s.saturating_sub(rel_start),
                src_len: seg_e.saturating_sub(seg_s),
                node: Arc::new(SemanticNode::new(
                    seg_e.saturating_sub(seg_s),
                    SemanticKind::Row {
                        items: seg_items.into(),
                        is_brace_scope: false,
                        edit_zone: true,
                    },
                )),
            });

            match reason {
                StopReason::MiddleDelim {
                    delim,
                    rel_start: ms,
                    src_len: ml,
                } => {
                    middles.push((delim, ms.saturating_sub(rel_start), ml));
                    seg_hint_start = ms.saturating_add(ml);
                }
                StopReason::RightDelim {
                    delim,
                    rel_start: rs,
                    end_rel,
                } => {
                    close_delim = delim;
                    close_span = (rs.saturating_sub(rel_start), end_rel.saturating_sub(rs));
                    final_end = end_rel;
                    break;
                }
                StopReason::Eof | StopReason::OfKeyword { .. } | StopReason::OverKeyword { .. } => {
                    ctx.issue(
                        "unmatched-left",
                        "missing \\right for \\left delimiter",
                        rel_start,
                        src_len,
                    );
                    close_delim = None;
                    final_end = seg_e.max(after_open);
                    close_span = (final_end.saturating_sub(rel_start), 0);
                    break;
                }
            }
        }

        let inner_global = std::mem::replace(&mut ctx.global_delta, saved_global);
        *ctx.env = saved_env;
        if inner_global.has_entries() {
            ctx.env.merge_from(&inner_global);
            ctx.global_delta.merge_from(&inner_global);
            saved_local.merge_from(&inner_global);
        }
        ctx.local_delta = saved_local;

        let total_len = final_end.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::DelimGroup {
                    open_delim,
                    open_span,
                    segments: segments.into(),
                    middles: middles.into(),
                    close_delim,
                    close_span,
                },
            )),
        });
    }
    if matches!(name, "right" | "middle") {
        ctx.issue(
            "stray-right",
            format!("unexpected \\{name} without matching \\left"),
            rel_start,
            src_len,
        );
        let (_, end_rel) = read_delimiter_token(stream, ctx, cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Malformed {
                    label: format!("\\{name}"),
                },
            )),
        });
    }

    // 10. Fixed delimiter sizing chains (`\big`, `\Big`, `\bigg`, `\Bigg` + `l`, `r`, `m`).
    if let Some((target_em, d_class)) = match_fixed_delim_size(name) {
        let (delim, end_rel) = read_delimiter_token(stream, ctx, cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::FixedDelim {
                    delim,
                    target_total_em: target_em,
                    class: d_class,
                },
            )),
        });
    }

    // 11. Accents (`\hat`, `\Hat`, `\widehat`, `\tilde`, `\widetilde`, `\vec`, `\dot`, `\ddot`, ...).
    if let Some((accent_ch, wide)) = lookup_accent_any(name) {
        let body = read_field_arg(stream, mode, ctx, cmd_end);
        let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Accent {
                    accent_ch,
                    wide,
                    body: SemanticItem {
                        rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                        src_len: body.src_len,
                        node: body.node,
                    },
                },
            )),
        });
    }

    // 12. Over/under lines, braces, brackets, stacks, extensible arrows.
    if matches!(name, "overline" | "underline") {
        let body = read_field_arg(stream, mode, ctx, cmd_end);
        let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::BarLine {
                    over: name == "overline",
                    body: SemanticItem {
                        rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                        src_len: body.src_len,
                        node: body.node,
                    },
                },
            )),
        });
    }
    if let Some((b_ch, over, sq, lims)) = match_horiz_brace(name) {
        let mut rule_thickness = None;
        let mut arm_len = None;
        if sq && let Some((th_str, _)) = read_optional_bracket_str(stream) {
            if !th_str.trim().is_empty() {
                if let Some(mut d) = parse_dim_str(&th_str) {
                    d.value = d.value.max(0);
                    rule_thickness = Some(d);
                } else {
                    ctx.issue(
                        "bad-dim",
                        format!("invalid dimension '{th_str}' for \\{name}"),
                        rel_start,
                        src_len,
                    );
                }
            }
            if let Some((arm_str, _)) = read_optional_bracket_str(stream)
                && !arm_str.trim().is_empty()
            {
                if let Some(mut d) = parse_dim_str(&arm_str) {
                    d.value = d.value.max(0);
                    arm_len = Some(d);
                } else {
                    ctx.issue(
                        "bad-dim",
                        format!("invalid dimension '{arm_str}' for \\{name}"),
                        rel_start,
                        src_len,
                    );
                }
            }
        }
        let body = read_field_arg(stream, mode, ctx, cmd_end);
        let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::HorizBrace {
                    ch: b_ch,
                    over,
                    is_square_bracket: sq,
                    limits: lims,
                    rule_thickness,
                    arm_len,
                    body: SemanticItem {
                        rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                        src_len: body.src_len,
                        node: body.node,
                    },
                },
            )),
        });
    }
    if matches!(
        name,
        "overset" | "underset" | "stackrel" | "overunderset" | "stackbin"
    ) {
        if name == "overunderset" {
            let over_arg = read_field_arg(stream, mode, ctx, cmd_end);
            let after_o = over_arg.rel_src_start.saturating_add(over_arg.src_len);
            let under_arg = read_field_arg(stream, mode, ctx, after_o);
            let after_u = under_arg.rel_src_start.saturating_add(under_arg.src_len);
            let base = read_field_arg(stream, mode, ctx, after_u);
            let end_rel = base.rel_src_start.saturating_add(base.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let cls = infer_semantic_class(&base.node);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            return Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Stack {
                        base: SemanticItem {
                            rel_src_start: base.rel_src_start.saturating_sub(rel_start),
                            src_len: base.src_len,
                            node: base.node,
                        },
                        over: Some(SemanticItem {
                            rel_src_start: over_arg.rel_src_start.saturating_sub(rel_start),
                            src_len: over_arg.src_len,
                            node: over_arg.node,
                        }),
                        under: Some(SemanticItem {
                            rel_src_start: under_arg.rel_src_start.saturating_sub(rel_start),
                            src_len: under_arg.src_len,
                            node: under_arg.node,
                        }),
                        class: cls,
                    },
                )),
            });
        }
        let opt_sub = if matches!(name, "stackrel" | "stackbin") {
            read_optional_bracket_math_arg(stream, mode, ctx)
        } else {
            None
        };
        let label = read_field_arg(stream, mode, ctx, cmd_end);
        let base = read_field_arg(
            stream,
            mode,
            ctx,
            label.rel_src_start.saturating_add(label.src_len),
        );
        let end_rel = base.rel_src_start.saturating_add(base.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        let cls = match name {
            "stackrel" => SemAtomClass::Rel,
            "stackbin" => SemAtomClass::Bin,
            _ => infer_semantic_class(&base.node),
        };
        let reb_label = SemanticItem {
            rel_src_start: label.rel_src_start.saturating_sub(rel_start),
            src_len: label.src_len,
            node: label.node,
        };
        let reb_base = SemanticItem {
            rel_src_start: base.rel_src_start.saturating_sub(rel_start),
            src_len: base.src_len,
            node: base.node,
        };
        let (over, under) = if name == "underset" {
            (None, Some(reb_label))
        } else {
            (
                Some(reb_label),
                opt_sub.map(|u| SemanticItem {
                    rel_src_start: u.rel_src_start.saturating_sub(rel_start),
                    src_len: u.src_len,
                    node: u.node,
                }),
            )
        };
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Stack {
                    base: reb_base,
                    over,
                    under,
                    class: cls,
                },
            )),
        });
    }
    if name == "buildrel" {
        let (mut over_items, reason) = ctx
            .with_local_group(|ctx| lower_stream_until(stream, mode, ctx, StopCond::OverKeyword));
        let over_end = match reason {
            StopReason::OverKeyword { end_rel } => end_rel,
            _ => {
                ctx.issue(
                    "missing-over",
                    "expected \\over after \\buildrel",
                    rel_start,
                    src_len,
                );
                cmd_end
            }
        };
        let o_start = over_items.first().map_or(cmd_end, |f| f.rel_src_start);
        let o_end = over_items
            .last()
            .map_or(over_end, |l| l.rel_src_start + l.src_len);
        for it in &mut over_items {
            it.rel_src_start = it.rel_src_start.saturating_sub(o_start);
        }
        let base = read_field_arg(stream, mode, ctx, over_end);
        let end_rel = base
            .rel_src_start
            .saturating_add(base.src_len)
            .max(over_end);
        let total_len = end_rel.saturating_sub(rel_start);
        let o_len = o_end.saturating_sub(o_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
        let over_node = Arc::new(SemanticNode::new(
            o_len,
            SemanticKind::Row {
                items: over_items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Stack {
                    base: SemanticItem {
                        rel_src_start: base.rel_src_start.saturating_sub(rel_start),
                        src_len: base.src_len,
                        node: base.node,
                    },
                    over: Some(SemanticItem {
                        rel_src_start: o_start.saturating_sub(rel_start),
                        src_len: o_len,
                        node: over_node,
                    }),
                    under: None,
                    class: SemAtomClass::Rel,
                },
            )),
        });
    }
    if let Some((arrow_ch, min_w)) = match_extensible_arrow(name) {
        let under = read_optional_bracket_math_arg(stream, mode, ctx);
        let over = read_field_arg(stream, mode, ctx, cmd_end);
        let end_rel = over.rel_src_start.saturating_add(over.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        let over_opt = (!is_empty_or_placeholder(&over.node)).then(|| SemanticItem {
            rel_src_start: over.rel_src_start.saturating_sub(rel_start),
            src_len: over.src_len,
            node: over.node,
        });
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::ExtArrow {
                    arrow_ch,
                    over: over_opt,
                    under: under.map(|u| SemanticItem {
                        rel_src_start: u.rel_src_start.saturating_sub(rel_start),
                        src_len: u.src_len,
                        node: u.node,
                    }),
                    min_width_em: min_w,
                },
            )),
        });
    }

    // 13. Color & Box commands (`\color`, `\textcolor`, `\colorbox`, `\fcolorbox`, `\boxed`, `\fbox`, `\framebox`, `\makebox`, `\bbox`, `\style`).
    if let Some(item) = try_lower_color_or_box(name, rel_start, src_len, cmd_end, stream, mode, ctx)
    {
        return Some(item);
    }

    // 14. Phantoms, Smash, Lap, Raise/Lower, Kerns, Rules, Cancel, Enclose.
    if let Some(item) =
        try_lower_box_adjustment(name, rel_start, src_len, cmd_end, stream, mode, ctx)
    {
        return Some(item);
    }

    // 15. Large operators (`\sum`, `\int`, ...), named operators (`\sin`, `\lim`, `\operatorname`), class wrappers (`\mathbin`, `\mathop`, ...).
    if let Some((op_ch, lims)) = large_operator(name) {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::OpAtom {
                    large_ch: Some(op_ch),
                    small_ch: None,
                    label: None,
                    body: None,
                    limits: conv_limits(lims),
                },
            )),
        });
    }
    if name == "smallint" {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::OpAtom {
                    large_ch: None,
                    small_ch: Some('\u{222B}'),
                    label: None,
                    body: None,
                    limits: SemLimits::Side,
                },
            )),
        });
    }
    if let Some((op_text, lims)) = operator_name(name) {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::OpAtom {
                    large_ch: None,
                    small_ch: None,
                    label: Some(op_text.to_owned()),
                    body: None,
                    limits: conv_limits(lims),
                },
            )),
        });
    }
    if name == "operatorname" {
        let starred = consume_optional_star(stream);
        let lims = if starred {
            SemLimits::AutoDisp
        } else {
            SemLimits::Side
        };
        let op_mode = ScopeMode {
            in_text: false,
            font: FontChoice::Roman,
            bold_mode: mode.bold_mode,
        };
        let body = read_field_arg(stream, op_mode, ctx, cmd_end);
        let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::OpAtom {
                    large_ch: None,
                    small_ch: None,
                    label: None,
                    body: Some(SemanticItem {
                        rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                        src_len: body.src_len,
                        node: body.node,
                    }),
                    limits: lims,
                },
            )),
        });
    }
    if let Some(override_cls) = match_atom_class_cmd(name) {
        let body = read_field_arg(stream, mode, ctx, cmd_end);
        let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        let kind = if override_cls == SemAtomClass::Op {
            SemanticKind::OpAtom {
                large_ch: None,
                small_ch: None,
                label: None,
                body: Some(SemanticItem {
                    rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                    src_len: body.src_len,
                    node: body.node,
                }),
                limits: SemLimits::AutoDisp,
            }
        } else {
            SemanticKind::ClassOverride {
                class: override_cls,
                body: SemanticItem {
                    rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                    src_len: body.src_len,
                    node: body.node,
                },
            }
        };
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(total_len, kind)),
        });
    }

    // 16. Special constructs: `\not`, `\centernot`, `\pmod`/`\bmod`/`\mod`/`\pod`, `\substack`, `\sideset`, `\prescript`, `\mathchoice`, `braket`, `\ce`/`\pu`.
    if let Some(special) =
        try_lower_special_command(name, rel_start, src_len, cmd_end, stream, mode, ctx)
    {
        return Some(special);
    }

    // 17. Symbol lookup (`\alpha`, `\beta`, `\leq`, `\infty`, `\cdots`, `\partial`, ...).
    if let Some((ch, cls, kind)) = symbol_command(name) {
        return Some(make_symbol_item(
            ch,
            conv_atom_class(cls),
            kind,
            rel_start,
            src_len,
            mode,
            ctx,
        ));
    }

    // 17b. Environment delimiters produced via macro expansion (`\def\a{\begin{matrix}...\end{matrix}}\a`).
    if name == "begin" {
        return Some(lower_expanded_begin_env(
            rel_start, src_len, cmd_end, stream, mode, ctx,
        ));
    }
    if name == "end" {
        let end_pos = read_braced_str(stream).map_or(cmd_end, |(_, e)| e.max(cmd_end));
        let span_len = end_pos.saturating_sub(rel_start).max(src_len);
        ctx.issue(
            "unbalanced-scope",
            "unexpected \\end without matching \\begin",
            rel_start,
            span_len,
        );
        return None;
    }
    if name == "endgroup" {
        ctx.issue(
            "unbalanced-scope",
            "unexpected \\endgroup without matching \\begingroup",
            rel_start,
            src_len,
        );
        return None;
    }

    // 18. Unknown / half-typed control sequence during live editing: emit `Malformed` (`ErrorBox`) without panicking!
    ctx.issue(
        "undefined-cs",
        format!("undefined control sequence \\{name}"),
        rel_start,
        src_len,
    );
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Some(SemanticItem {
        rel_src_start: rel_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Malformed {
                label: format!("\\{name}"),
            },
        )),
    })
}

fn lower_expanded_begin_env(
    rel_start: u32,
    src_len: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let Some((raw_env_name, hdr_end)) = read_braced_str(stream) else {
        ctx.issue(
            "unbalanced-scope",
            "expected {environment} after \\begin",
            rel_start,
            src_len,
        );
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::Malformed {
                    label: "\\begin".into(),
                },
            )),
        };
    };

    let env_name = raw_env_name.trim().to_owned();
    let mut max_end = cmd_end.max(hdr_end);
    let mut env_stack: Vec<String> = vec![env_name.clone()];
    let mut body_toks: Vec<CstToken> = Vec::new();
    let mut matched_close = false;

    while let Some(it) = stream.next() {
        max_end = max_end.max(it.rel_start().saturating_add(it.src_len()));
        match it {
            StreamItem::Cst {
                elem: CstElement::Node(n),
                ..
            } => {
                body_toks.extend(lex_tokens(&n.reconstruct_text()));
            }
            StreamItem::Cst {
                elem: CstElement::Token(tok),
                ..
            }
            | StreamItem::Expanded { tok, .. } => {
                if tok.kind() == TokenKind::ControlWord {
                    let (cs, _) = split_control_word_name(tok.as_str());
                    if cs == "begin"
                        && let Some((sub_raw, sub_end)) = read_braced_str(stream)
                    {
                        max_end = max_end.max(sub_end);
                        let sub_trimmed = sub_raw.trim().to_owned();
                        env_stack.push(sub_trimmed.clone());
                        body_toks.push(CstToken::new(TokenKind::ControlWord, "\\begin"));
                        body_toks.push(CstToken::new(TokenKind::OpenBrace, "{"));
                        body_toks.extend(lex_tokens(&sub_trimmed));
                        body_toks.push(CstToken::new(TokenKind::CloseBrace, "}"));
                        continue;
                    }
                    if cs == "end"
                        && let Some((end_raw, end_end)) = read_braced_str(stream)
                    {
                        max_end = max_end.max(end_end);
                        let end_trimmed = end_raw.trim();
                        if env_stack.last().is_some_and(|open| open == end_trimmed) {
                            env_stack.pop();
                            if env_stack.is_empty() {
                                matched_close = true;
                                break;
                            }
                            body_toks.push(CstToken::new(TokenKind::ControlWord, "\\end"));
                            body_toks.push(CstToken::new(TokenKind::OpenBrace, "{"));
                            body_toks.extend(lex_tokens(end_trimmed));
                            body_toks.push(CstToken::new(TokenKind::CloseBrace, "}"));
                            continue;
                        }
                        ctx.issue(
                            "unbalanced-scope",
                            format!("mismatched \\end{{{end_trimmed}}} in \\begin{{{env_name}}}"),
                            rel_start,
                            max_end.saturating_sub(rel_start).max(src_len),
                        );
                        break;
                    }
                }
                body_toks.push(tok);
            }
        }
    }

    let total_len = max_end.saturating_sub(rel_start).max(src_len);
    if !matched_close && env_stack.len() == 1 {
        ctx.issue(
            "unbalanced-scope",
            format!("unclosed \\begin{{{env_name}}}"),
            rel_start,
            total_len,
        );
    }

    let name_toks = lex_tokens(&env_name);
    let mut env_toks = Vec::with_capacity(body_toks.len() + name_toks.len() * 2 + 6);
    env_toks.push(CstToken::new(TokenKind::ControlWord, "\\begin"));
    env_toks.push(CstToken::new(TokenKind::OpenBrace, "{"));
    env_toks.extend(name_toks.iter().cloned());
    env_toks.push(CstToken::new(TokenKind::CloseBrace, "}"));
    env_toks.extend(body_toks);
    env_toks.push(CstToken::new(TokenKind::ControlWord, "\\end"));
    env_toks.push(CstToken::new(TokenKind::OpenBrace, "{"));
    env_toks.extend(name_toks);
    env_toks.push(CstToken::new(TokenKind::CloseBrace, "}"));

    let sub_cst = parse_cst_tokens(&env_toks);
    let sub_out = lower_scope_cached(
        &sub_cst,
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
        outer_len: total_len,
        inner_1to1: None,
    };
    merge_synthetic_scope_deps(ctx, &sub_out, rel_start, span_map);
    let remapped = remap_synthetic_node(&sub_out.node, 0, 0, total_len, span_map);
    let unwrapped = match &remapped.kind {
        SemanticKind::Row {
            items,
            is_brace_scope: false,
            ..
        } if items.len() == 1 => Arc::clone(&items[0].node),
        _ => remapped,
    };
    SemanticItem {
        rel_src_start: rel_start,
        src_len: total_len,
        node: unwrapped,
    }
}

fn match_style_or_size_switch(name: &str) -> Option<SemanticKind> {
    Some(match name {
        "displaystyle" => SemanticKind::StyleChange {
            style: Some(MathLevel::Disp),
            cramped: Some(false),
            scale_factor: None,
            ink: None,
            non_script: false,
        },
        "textstyle" => SemanticKind::StyleChange {
            style: Some(MathLevel::Inline),
            cramped: Some(false),
            scale_factor: None,
            ink: None,
            non_script: false,
        },
        "scriptstyle" => SemanticKind::StyleChange {
            style: Some(MathLevel::Script),
            cramped: Some(false),
            scale_factor: None,
            ink: None,
            non_script: false,
        },
        "scriptscriptstyle" => SemanticKind::StyleChange {
            style: Some(MathLevel::SubScript),
            cramped: Some(false),
            scale_factor: None,
            ink: None,
            non_script: false,
        },
        "crampeddisplaystyle" => SemanticKind::StyleChange {
            style: Some(MathLevel::Disp),
            cramped: Some(true),
            scale_factor: None,
            ink: None,
            non_script: false,
        },
        "crampedtextstyle" => SemanticKind::StyleChange {
            style: Some(MathLevel::Inline),
            cramped: Some(true),
            scale_factor: None,
            ink: None,
            non_script: false,
        },
        "crampedscriptstyle" => SemanticKind::StyleChange {
            style: Some(MathLevel::Script),
            cramped: Some(true),
            scale_factor: None,
            ink: None,
            non_script: false,
        },
        "crampedscriptscriptstyle" => SemanticKind::StyleChange {
            style: Some(MathLevel::SubScript),
            cramped: Some(true),
            scale_factor: None,
            ink: None,
            non_script: false,
        },
        "nonscript" => SemanticKind::StyleChange {
            style: None,
            cramped: None,
            scale_factor: None,
            ink: None,
            non_script: true,
        },
        "tiny" | "Tiny" => size_change(0.5),
        "scriptsize" | "SMALL" => size_change(0.7),
        "footnotesize" | "Small" => size_change(0.8),
        "small" => size_change(0.9),
        "normalsize" => size_change(1.0),
        "large" => size_change(1.2),
        "Large" => size_change(1.44),
        "LARGE" => size_change(1.728),
        "huge" => size_change(2.074),
        "Huge" | "HUGE" => size_change(2.488),
        _ => return None,
    })
}

fn size_change(factor: f32) -> SemanticKind {
    SemanticKind::StyleChange {
        style: None,
        cramped: None,
        scale_factor: Some(em_from_f32(factor)),
        ink: None,
        non_script: false,
    }
}

pub(super) fn match_font_declaration(name: &str) -> Option<FontChoice> {
    Some(match name {
        "rm" | "rmfamily" | "normalfont" | "upshape" | "mdseries" | "oldstyle" => FontChoice::Roman,
        "bf" | "bfseries" => FontChoice::Bold,
        "it" | "mit" | "itshape" => FontChoice::Italic,
        "cal" => FontChoice::Cal,
        "scr" => FontChoice::ScriptFont,
        "sf" | "sffamily" => FontChoice::Sans,
        "tt" | "ttfamily" => FontChoice::Mono,
        _ => return None,
    })
}

fn match_math_alphabet(name: &str, mode: ScopeMode) -> Option<(FontChoice, bool)> {
    Some(match name {
        "mathrm" | "mathup" | "symrm" | "symup" | "symnormal" => {
            (FontChoice::Roman, mode.bold_mode)
        }
        "mathbf" | "mathbfup" | "symbf" | "symbfup" => (FontChoice::Bold, mode.bold_mode),
        "mathit" | "symit" => (FontChoice::Italic, mode.bold_mode),
        "mathbfit" | "symbfit" => (FontChoice::BoldItalic, mode.bold_mode),
        "mathcal" | "symcal" => (FontChoice::Cal, mode.bold_mode),
        "mathbfcal" | "symbfcal" | "mathbfscr" | "symbfscr" => {
            (FontChoice::BoldCal, mode.bold_mode)
        }
        "mathscr" | "symscr" => (FontChoice::ScriptFont, mode.bold_mode),
        "mathfrak" | "frak" | "symfrak" => (FontChoice::Frak, mode.bold_mode),
        "mathbffrak" | "symbffrak" => (FontChoice::BoldFrak, mode.bold_mode),
        "mathbb" | "Bbb" | "mathds" | "symbb" => (FontChoice::DoubleStruck, mode.bold_mode),
        "mathsf" | "mathsfup" | "symsf" | "symsfup" => (FontChoice::Sans, mode.bold_mode),
        "mathbfsf" | "mathbfsfup" | "symbfsf" | "symbfsfup" | "mathbfsfit" | "symbfsfit" => {
            (FontChoice::SansBold, mode.bold_mode)
        }
        "mathsfit" | "symsfit" => (FontChoice::SansItalic, mode.bold_mode),
        "mathtt" | "symtt" => (FontChoice::Mono, mode.bold_mode),
        "mathnormal" => (FontChoice::DefaultMath, mode.bold_mode),
        "boldsymbol" | "bm" => (mode.font.to_bold(), true),
        _ => return None,
    })
}

fn lookup_accent_any(name: &str) -> Option<(char, bool)> {
    if let Some(a) = accent_command(name) {
        return Some(a);
    }
    Some(match name {
        "Hat" => ('\u{0302}', false),
        "Check" => ('\u{030C}', false),
        "Tilde" => ('\u{0303}', false),
        "Acute" => ('\u{0301}', false),
        "Grave" => ('\u{0300}', false),
        "Dot" => ('\u{0307}', false),
        "Ddot" => ('\u{0308}', false),
        "Breve" => ('\u{0306}', false),
        "Bar" => ('\u{0304}', false),
        "Vec" => ('\u{20D7}', false),
        _ => return None,
    })
}

fn match_text_box_command(name: &str, mode: ScopeMode) -> Option<FontChoice> {
    Some(match name {
        "text" | "mbox" | "hbox" => {
            if mode.font == FontChoice::DefaultMath {
                FontChoice::Roman
            } else {
                mode.font
            }
        }
        "textrm" | "textnormal" | "textup" => FontChoice::Roman,
        "textbf" => FontChoice::Bold,
        "textit" => FontChoice::Italic,
        "emph" => {
            if mode.font == FontChoice::Italic {
                FontChoice::Roman
            } else {
                FontChoice::Italic
            }
        }
        "textsf" => FontChoice::Sans,
        "texttt" => FontChoice::Mono,
        _ => return None,
    })
}

fn lower_fraction_command(
    name: &str,
    rel_start: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let mut open_delim = None;
    let mut close_delim = None;
    let mut rule_thickness = None;
    let mut forced_style = None;
    let mut num_align = ColPlacement::Mid;
    let mut den_align = ColPlacement::Mid;
    let mut nice = false;
    let mut arg_mode = mode;
    let mut unit_prefix: Option<SemanticItem> = None;

    match name {
        "dfrac" => forced_style = Some(MathLevel::Disp),
        "tfrac" => forced_style = Some(MathLevel::Inline),
        "cfrac" => {
            forced_style = Some(MathLevel::Disp);
            if let Some((al, _)) = read_optional_bracket_str(stream) {
                num_align = match al.trim() {
                    "l" => ColPlacement::Start,
                    "r" => ColPlacement::End,
                    _ => ColPlacement::Mid,
                };
            }
        }
        "binom" => {
            rule_thickness = Some(SemDim::ZERO);
            open_delim = Some('(');
            close_delim = Some(')');
        }
        "dbinom" => {
            rule_thickness = Some(SemDim::ZERO);
            forced_style = Some(MathLevel::Disp);
            open_delim = Some('(');
            close_delim = Some(')');
        }
        "tbinom" => {
            rule_thickness = Some(SemDim::ZERO);
            forced_style = Some(MathLevel::Inline);
            open_delim = Some('(');
            close_delim = Some(')');
        }
        "nicefrac" => {
            nice = true;
            if let Some((font_spec, _)) = read_optional_bracket_str(stream) {
                let fn_name = font_spec.trim().trim_start_matches('\\');
                if let Some((fc, bm)) = match_math_alphabet(fn_name, mode) {
                    arg_mode.font = fc;
                    arg_mode.bold_mode = bm;
                } else if let Some(fc) = match_font_declaration(fn_name) {
                    arg_mode.font = fc;
                } else if let Some(fc) = match_text_box_command(fn_name, mode) {
                    arg_mode.font = fc;
                }
            }
        }
        "unitfrac" => {
            nice = true;
            arg_mode.font = FontChoice::Roman;
            if let Some(val_item) = read_optional_bracket_math_arg(stream, mode, ctx)
                && !is_empty_brace_row(&val_item.node)
            {
                unit_prefix = Some(val_item);
            }
        }
        "splitfrac" | "splitdfrac" => {
            rule_thickness = Some(SemDim::ZERO);
            num_align = ColPlacement::Start;
            den_align = ColPlacement::End;
            forced_style = Some(if name == "splitdfrac" {
                MathLevel::Disp
            } else {
                MathLevel::Inline
            });
        }
        "genfrac" => {
            let (od, p1) = read_optional_delimiter_token(stream, ctx, cmd_end);
            let (cd, p2) = read_optional_delimiter_token(stream, ctx, p1);
            open_delim = od;
            close_delim = cd;
            if let Some((th_str, _)) = read_braced_str(stream)
                && !th_str.trim().is_empty()
            {
                let mut d = parse_dim_str(&th_str).unwrap_or(SemDim::ZERO);
                d.value = d.value.max(0);
                rule_thickness = Some(d);
            }
            if let Some((st_str, _)) = read_braced_str(stream) {
                forced_style = match st_str.trim() {
                    "0" => Some(MathLevel::Disp),
                    "1" => Some(MathLevel::Inline),
                    "2" => Some(MathLevel::Script),
                    "3" => Some(MathLevel::SubScript),
                    _ => None,
                };
            }
            let _ = p2;
        }
        _ => {}
    }

    let mut num = read_field_arg(stream, arg_mode, ctx, cmd_end);
    let after_num = num.rel_src_start.saturating_add(num.src_len).max(cmd_end);
    let mut den = read_field_arg(stream, arg_mode, ctx, after_num);
    let end_rel = den.rel_src_start.saturating_add(den.src_len).max(after_num);
    let total_len = end_rel.saturating_sub(rel_start);

    if matches!(name, "splitfrac" | "splitdfrac") {
        // `mathtools`: `num\quad` over `\quad\mathstrut den`, with `\textstyle` inside `\splitfrac`!
        let quad = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Kern(SemDim::font_em(ONE_EM)),
            )),
        };
        let paren = make_math_char_item('(', 0, 0, mode, ctx);
        let mstrut = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Phantom {
                    body: paren,
                    keep_w: false,
                    keep_v: true,
                },
            )),
        };
        let mut n_seq = Vec::with_capacity(3);
        let mut d_seq = Vec::with_capacity(4);
        if name == "splitfrac" {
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
            n_seq.push(tsw.clone());
            d_seq.push(tsw);
        }
        n_seq.push(SemanticItem {
            rel_src_start: 0,
            src_len: num.src_len,
            node: num.node,
        });
        n_seq.push(quad.clone());
        d_seq.push(quad);
        d_seq.push(mstrut);
        d_seq.push(SemanticItem {
            rel_src_start: 0,
            src_len: den.src_len,
            node: den.node,
        });
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(4);
        num.node = Arc::new(SemanticNode::new(
            num.src_len,
            SemanticKind::Row {
                items: n_seq.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        den.node = Arc::new(SemanticNode::new(
            den.src_len,
            SemanticKind::Row {
                items: d_seq.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
    }

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let frac_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Frac {
            num: SemanticItem {
                rel_src_start: num.rel_src_start.saturating_sub(rel_start),
                src_len: num.src_len,
                node: num.node,
            },
            den: SemanticItem {
                rel_src_start: den.rel_src_start.saturating_sub(rel_start),
                src_len: den.src_len,
                node: den.node,
            },
            rule_thickness,
            forced_style,
            size_factor: None,
            frac_ink: None,
            open_delim,
            close_delim,
            num_align,
            den_align,
            nice,
        },
    ));

    if let Some(val_it) = unit_prefix {
        let thin = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Kern(SemDim::math_mu(em_ratio(ONE_EM, 3, 18))),
            )),
        };
        let reb_val = SemanticItem {
            rel_src_start: val_it.rel_src_start.saturating_sub(rel_start),
            src_len: val_it.src_len,
            node: val_it.node,
        };
        let reb_frac = SemanticItem {
            rel_src_start: 0,
            src_len: total_len,
            node: frac_node,
        };
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
        return SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: Arc::from([reb_val, thin, reb_frac]),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            )),
        };
    }

    SemanticItem {
        rel_src_start: rel_start,
        src_len: total_len,
        node: frac_node,
    }
}

fn match_fixed_delim_size(name: &str) -> Option<(EmUnit, SemAtomClass)> {
    // Plain TeX / amsmath `\big` (0.85 * 1.2em = 1.02em -> 1.2em total), `\Big` (1.8em), `\bigg` (2.4em), `\Bigg` (3.0em).
    let (mult_num, mult_den, cls) = match name {
        "big" => (6, 5, SemAtomClass::Ord),
        "bigl" => (6, 5, SemAtomClass::Open),
        "bigr" => (6, 5, SemAtomClass::Close),
        "bigm" => (6, 5, SemAtomClass::Rel),
        "Big" => (9, 5, SemAtomClass::Ord),
        "Bigl" => (9, 5, SemAtomClass::Open),
        "Bigr" => (9, 5, SemAtomClass::Close),
        "Bigm" => (9, 5, SemAtomClass::Rel),
        "bigg" => (12, 5, SemAtomClass::Ord),
        "biggl" => (12, 5, SemAtomClass::Open),
        "biggr" => (12, 5, SemAtomClass::Close),
        "biggm" => (12, 5, SemAtomClass::Rel),
        "Bigg" => (15, 5, SemAtomClass::Ord),
        "Biggl" => (15, 5, SemAtomClass::Open),
        "Biggr" => (15, 5, SemAtomClass::Close),
        "Biggm" => (15, 5, SemAtomClass::Rel),
        _ => return None,
    };
    Some((em_ratio(ONE_EM, mult_num, mult_den), cls))
}

fn match_horiz_brace(name: &str) -> Option<(char, bool, bool, bool)> {
    Some(match name {
        "overbrace" => ('\u{23DE}', true, false, true),
        "underbrace" => ('\u{23DF}', false, false, true),
        "overparen" => ('\u{23DC}', true, false, false),
        "underparen" => ('\u{23DD}', false, false, false),
        "overbracket" => ('[', true, true, true),
        "underbracket" => (']', false, true, true),
        "overrightarrow" => ('\u{2192}', true, false, false),
        "overleftarrow" => ('\u{2190}', true, false, false),
        "overleftrightarrow" => ('\u{2194}', true, false, false),
        "underrightarrow" => ('\u{2192}', false, false, false),
        "underleftarrow" => ('\u{2190}', false, false, false),
        "underleftrightarrow" => ('\u{2194}', false, false, false),
        _ => return None,
    })
}

fn match_extensible_arrow(name: &str) -> Option<(char, EmUnit)> {
    let std_min = ONE_EM;
    let long_min = em_from_f32(1.45);
    Some(match name {
        "xrightarrow" => ('\u{2192}', std_min),
        "xleftarrow" => ('\u{2190}', std_min),
        "xleftrightarrow" => ('\u{2194}', std_min),
        "xRightarrow" => ('\u{21D2}', std_min),
        "xLeftarrow" => ('\u{21D0}', std_min),
        "xLeftrightarrow" => ('\u{21D4}', std_min),
        "xlongrightarrow" => ('\u{2192}', long_min),
        "xlongleftarrow" => ('\u{2190}', long_min),
        "xLongrightarrow" => ('\u{21D2}', long_min),
        "xLongleftarrow" => ('\u{21D0}', long_min),
        "xhookrightarrow" => ('\u{21AA}', std_min),
        "xhookleftarrow" => ('\u{21A9}', std_min),
        "xmapsto" => ('\u{21A6}', std_min),
        "xrightharpoonup" => ('\u{21C0}', std_min),
        "xrightharpoondown" => ('\u{21C1}', std_min),
        "xleftharpoonup" => ('\u{21BC}', std_min),
        "xleftharpoondown" => ('\u{21BD}', std_min),
        "xrightleftharpoons" => ('\u{21CC}', std_min),
        "xleftrightharpoons" => ('\u{21CB}', std_min),
        "xlongequal" => ('=', std_min),
        "xtwoheadrightarrow" => ('\u{21A0}', std_min),
        "xtwoheadleftarrow" => ('\u{219E}', std_min),
        "xtofrom" => ('\u{21C4}', std_min),
        "mhchemxrightarrow" => ('\u{E429}', long_min),
        "mhchemxleftarrow" => ('\u{E428}', long_min),
        "mhchemxleftrightarrow" => ('\u{E42A}', long_min),
        "mhchemxleftrightarrows" => ('\u{E42B}', long_min),
        "mhchemxrightleftharpoons" => ('\u{E408}', long_min),
        "mhchemxRightleftharpoons" => ('\u{E409}', long_min),
        "mhchemxLeftrightharpoons" => ('\u{E40A}', long_min),
        _ => return None,
    })
}

fn match_atom_class_cmd(name: &str) -> Option<SemAtomClass> {
    Some(match name {
        "mathord" => SemAtomClass::Ord,
        "mathop" => SemAtomClass::Op,
        "mathbin" => SemAtomClass::Bin,
        "mathrel" => SemAtomClass::Rel,
        "mathopen" => SemAtomClass::Open,
        "mathclose" => SemAtomClass::Close,
        "mathpunct" => SemAtomClass::Punct,
        "mathinner" => SemAtomClass::Inner,
        _ => return None,
    })
}

fn infer_semantic_class(node: &SemanticNode) -> SemAtomClass {
    let target = match &node.kind {
        SemanticKind::Row { items, .. } if items.len() == 1 => &items[0].node,
        _ => node,
    };
    infer_unwrapped_semantic_class(target)
}

fn infer_unwrapped_semantic_class(mut node: &SemanticNode) -> SemAtomClass {
    while let SemanticKind::Row {
        items,
        is_brace_scope: false,
        ..
    } = &node.kind
        && items.len() == 1
    {
        node = &items[0].node;
    }
    match &node.kind {
        SemanticKind::Sym { class, .. } => *class,
        SemanticKind::OpAtom { .. } | SemanticKind::HorizBrace { limits: true, .. } => {
            SemAtomClass::Op
        }
        SemanticKind::ClassOverride { class, .. }
        | SemanticKind::Stack { class, .. }
        | SemanticKind::Boxed { class, .. }
        | SemanticKind::Strike { class, .. }
        | SemanticKind::CenterOver { class, .. } => *class,
        SemanticKind::Scripts {
            base,
            is_prescript: false,
            ..
        } => infer_unwrapped_semantic_class(&base.node),
        SemanticKind::Frac { .. } | SemanticKind::DelimGroup { .. } => SemAtomClass::Inner,
        SemanticKind::FixedDelim { class, .. } => *class,
        SemanticKind::ExtArrow { .. } => SemAtomClass::Rel,
        _ => SemAtomClass::Ord,
    }
}

#[derive(Clone, Copy)]
struct CssBoxStyle {
    ink: PaintToken,
    surface: PaintToken,
    border_ink: PaintToken,
    border_thickness: SemDim,
    border_dashed: bool,
    padding: SemDim,
}

impl Default for CssBoxStyle {
    fn default() -> Self {
        Self {
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border_ink: PaintToken::Inherit,
            border_thickness: SemDim::ZERO,
            border_dashed: false,
            padding: SemDim::ZERO,
        }
    }
}

fn parse_css_border_tokens(
    val: &str,
    style: &mut CssBoxStyle,
    ctx: &mut LowerCtx<'_, '_>,
    rel_start: u32,
    src_len: u32,
) {
    let mut has_none = false;
    let mut explicit_th: Option<SemDim> = None;
    for tok in val.split_whitespace() {
        let t = tok.trim_matches(|c: char| c == ';' || c == ',');
        if t.is_empty() {
            continue;
        }
        let lower = t.to_ascii_lowercase();
        match lower.as_str() {
            "none" | "hidden" => has_none = true,
            "solid" | "double" | "groove" | "ridge" | "inset" | "outset" => {
                style.border_dashed = false;
            }
            "dashed" | "dotted" => {
                style.border_dashed = true;
            }
            "thin" => explicit_th = Some(SemDim::fixed_em(ONE_PT)),
            "medium" => explicit_th = Some(SemDim::fixed_em(2 * ONE_PT)),
            "thick" => explicit_th = Some(SemDim::fixed_em(3 * ONE_PT)),
            _ => {
                if let Some(mut d) = parse_dim_str(t) {
                    d.value = d.value.max(0);
                    explicit_th = Some(d);
                } else {
                    style.border_ink = resolve_paint_spec("", t, ctx, rel_start, src_len);
                }
            }
        }
    }
    if has_none {
        style.border_thickness = SemDim::ZERO;
    } else {
        style.border_thickness = explicit_th.unwrap_or(SemDim::fixed_em(ONE_PT));
    }
}

fn apply_css_decl(
    key: &str,
    val: &str,
    style: &mut CssBoxStyle,
    ctx: &mut LowerCtx<'_, '_>,
    rel_start: u32,
    src_len: u32,
) {
    let k = key.trim().to_ascii_lowercase();
    let v = val.trim();
    if v.is_empty() {
        return;
    }
    match k.as_str() {
        "color" => style.ink = resolve_paint_spec("", v, ctx, rel_start, src_len),
        "background" | "background-color" => {
            style.surface = resolve_paint_spec("", v, ctx, rel_start, src_len);
        }
        "border" => parse_css_border_tokens(v, style, ctx, rel_start, src_len),
        "border-width" => match v.to_ascii_lowercase().as_str() {
            "thin" => style.border_thickness = SemDim::fixed_em(ONE_PT),
            "medium" => style.border_thickness = SemDim::fixed_em(2 * ONE_PT),
            "thick" => style.border_thickness = SemDim::fixed_em(3 * ONE_PT),
            _ => {
                if let Some(mut d) = parse_dim_str(v) {
                    d.value = d.value.max(0);
                    style.border_thickness = d;
                }
            }
        },
        "border-style" => match v.to_ascii_lowercase().as_str() {
            "none" | "hidden" => style.border_thickness = SemDim::ZERO,
            "dashed" | "dotted" => {
                style.border_dashed = true;
                if style.border_thickness.value == 0 {
                    style.border_thickness = SemDim::fixed_em(ONE_PT);
                }
            }
            "solid" | "double" => {
                style.border_dashed = false;
                if style.border_thickness.value == 0 {
                    style.border_thickness = SemDim::fixed_em(ONE_PT);
                }
            }
            _ => {}
        },
        "border-color" => style.border_ink = resolve_paint_spec("", v, ctx, rel_start, src_len),
        "padding" => {
            if let Some(mut d) = parse_dim_str(v) {
                d.value = d.value.max(0);
                style.padding = d;
            }
        }
        _ => {}
    }
}

#[derive(Default)]
struct EncloseAttrs {
    stroke_ink: PaintToken,
    surface: PaintToken,
    thickness: Option<SemDim>,
    padding: Option<SemDim>,
}

fn parse_enclose_attrs(
    raw: &str,
    ctx: &mut LowerCtx<'_, '_>,
    rel_start: u32,
    src_len: u32,
) -> EncloseAttrs {
    let mut out = EncloseAttrs::default();
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in raw.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                cur.push(ch);
            }
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
        } else if ch == ',' {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur);
    }
    for part in parts {
        let Some((k_raw, v_raw)) = part.split_once('=') else {
            continue;
        };
        let k = k_raw
            .trim()
            .trim_matches(|c: char| c == '\'' || c == '"')
            .to_ascii_lowercase();
        let v = v_raw.trim().trim_matches(|c: char| c == '\'' || c == '"');
        if v.is_empty() {
            continue;
        }
        match k.as_str() {
            "color" | "mathcolor" => {
                out.stroke_ink = resolve_paint_spec("", v, ctx, rel_start, src_len);
            }
            "background" | "mathbackground" => {
                out.surface = resolve_paint_spec("", v, ctx, rel_start, src_len);
            }
            "data-thickness" => {
                if let Some(mut d) = parse_dim_str(v) {
                    d.value = d.value.max(0);
                    out.thickness = Some(d);
                } else if let Ok(num) = v.parse::<f32>() {
                    out.thickness = Some(SemDim::fixed_em(em_from_f32((num * 0.075).max(0.0))));
                }
            }
            "data-padding" => {
                if let Some(mut d) = parse_dim_str(v) {
                    d.value = d.value.max(0);
                    out.padding = Some(d);
                } else if let Ok(num) = v.parse::<f32>() {
                    out.padding = Some(SemDim::fixed_em(em_from_f32((num * 0.075).max(0.0))));
                }
            }
            _ => {}
        }
    }
    out
}

fn try_lower_color_or_box(
    name: &str,
    rel_start: u32,
    src_len: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    match name {
        "color" => {
            let model = read_optional_bracket_str(stream)
                .map(|(m, _)| m)
                .unwrap_or_default();
            let (spec, spec_end) = read_braced_str(stream).unwrap_or_default();
            let paint = resolve_paint_spec(&model, &spec, ctx, rel_start, src_len);
            let total_len = spec_end.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::StyleChange {
                        style: None,
                        cramped: None,
                        scale_factor: None,
                        ink: Some(paint),
                        non_script: false,
                    },
                )),
            })
        }
        "textcolor" => {
            let model = read_optional_bracket_str(stream)
                .map(|(m, _)| m)
                .unwrap_or_default();
            let (spec, after_spec) = read_braced_str(stream).unwrap_or_default();
            let paint = resolve_paint_spec(&model, &spec, ctx, rel_start, src_len);
            let body = read_field_arg(stream, mode, ctx, after_spec.max(cmd_end));
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        ink: paint,
                        surface: PaintToken::Inherit,
                        border_ink: PaintToken::Inherit,
                        border_thickness: SemDim::ZERO,
                        border_dashed: false,
                        border_sides: 0x0F,
                        padding: SemDim::ZERO,
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: SemAtomClass::Ord,
                    },
                )),
            })
        }
        "colorbox" => {
            let model = read_optional_bracket_str(stream)
                .map(|(m, _)| m)
                .unwrap_or_default();
            let (spec, after_spec) = read_braced_str(stream).unwrap_or_default();
            let bg = resolve_paint_spec(&model, &spec, ctx, rel_start, src_len);
            let text_mode = ScopeMode {
                in_text: true,
                font: FontChoice::Roman,
                bold_mode: false,
            };
            let body = read_field_arg(stream, text_mode, ctx, after_spec.max(cmd_end));
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        ink: PaintToken::Inherit,
                        surface: bg,
                        border_ink: PaintToken::Inherit,
                        border_thickness: SemDim::ZERO,
                        border_dashed: false,
                        border_sides: 0x0F,
                        padding: SemDim::fixed_em(3 * ONE_PT),
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: SemAtomClass::Ord,
                    },
                )),
            })
        }
        "fcolorbox" => {
            let f_model = read_optional_bracket_str(stream)
                .map(|(m, _)| m)
                .unwrap_or_default();
            let (f_spec, _) = read_braced_str(stream).unwrap_or_default();
            let bg_model = read_optional_bracket_str(stream)
                .map(|(m, _)| m)
                .unwrap_or_else(|| f_model.clone());
            let (bg_spec, after_bg) = read_braced_str(stream).unwrap_or_default();
            let border_paint = resolve_paint_spec(&f_model, &f_spec, ctx, rel_start, src_len);
            let bg_paint = resolve_paint_spec(&bg_model, &bg_spec, ctx, rel_start, src_len);
            let text_mode = ScopeMode {
                in_text: true,
                font: FontChoice::Roman,
                bold_mode: false,
            };
            let body = read_field_arg(stream, text_mode, ctx, after_bg.max(cmd_end));
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        ink: PaintToken::Inherit,
                        surface: bg_paint,
                        border_ink: border_paint,
                        border_thickness: SemDim::fixed_em(em_ratio(ONE_PT, 2, 5)), // 0.4pt \fboxrule
                        border_dashed: false,
                        border_sides: 0x0F,
                        padding: SemDim::fixed_em(3 * ONE_PT), // 3pt \fboxsep
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: SemAtomClass::Ord,
                    },
                )),
            })
        }
        "boxed" | "fbox" | "framebox" | "makebox" | "mathmakebox" | "mathmbox" => {
            let mut width_override = None;
            let mut placement = ColPlacement::Mid;
            if matches!(name, "framebox" | "makebox" | "mathmakebox")
                && let Some((w_str, w_end)) = read_optional_bracket_str(stream)
            {
                let pos_opt = read_optional_bracket_str(stream);
                let w_trimmed = w_str.trim();
                if !w_trimmed.is_empty() {
                    if let Some(dim) = parse_dim_str(w_trimmed) {
                        width_override = Some(dim);
                    } else {
                        ctx.issue(
                            "bad-dim",
                            format!("invalid dimension in \\{name}"),
                            rel_start,
                            w_end.saturating_sub(rel_start),
                        );
                    }
                }
                placement = match pos_opt.as_ref().map(|(s, _)| s.trim()) {
                    Some("l") => ColPlacement::Start,
                    Some("r") => ColPlacement::End,
                    _ => ColPlacement::Mid,
                };
            }
            let sub_mode = if matches!(name, "boxed" | "mathmakebox" | "mathmbox") {
                mode
            } else {
                ScopeMode {
                    in_text: true,
                    font: if mode.font == FontChoice::DefaultMath {
                        FontChoice::Roman
                    } else {
                        mode.font
                    },
                    bold_mode: false,
                }
            };
            let mut body = read_field_arg(stream, sub_mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            if name == "boxed" {
                // `amsmath`: `\boxed{#1}` == `\fbox{\m@th$\displaystyle#1$}`!
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                let dsw = SemanticItem {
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
                body.node = Arc::new(SemanticNode::new(
                    body.src_len,
                    SemanticKind::Row {
                        items: Arc::from([
                            dsw,
                            SemanticItem {
                                rel_src_start: 0,
                                src_len: body.src_len,
                                node: body.node,
                            },
                        ]),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                ));
            }
            let has_border = matches!(name, "boxed" | "fbox" | "framebox");
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Inherit,
                        border_ink: PaintToken::Inherit,
                        border_thickness: if has_border {
                            SemDim::fixed_em(em_ratio(ONE_PT, 2, 5))
                        } else {
                            SemDim::ZERO
                        },
                        border_dashed: false,
                        border_sides: 0x0F,
                        padding: if has_border {
                            SemDim::fixed_em(3 * ONE_PT)
                        } else {
                            SemDim::ZERO
                        },
                        width_override,
                        placement,
                        class: SemAtomClass::Ord,
                    },
                )),
            })
        }
        "bbox" => {
            let mut css = CssBoxStyle::default();
            if let Some((opts, _)) = read_optional_bracket_str(stream) {
                for comma_part in opts.split(',') {
                    for semi_part in comma_part.split(';') {
                        let p = semi_part.trim();
                        if p.is_empty() {
                            continue;
                        }
                        if let Some((k, v)) = p.split_once(':') {
                            apply_css_decl(k, v, &mut css, ctx, rel_start, src_len);
                        } else if let Some(mut d) = parse_dim_str(p) {
                            d.value = d.value.max(0);
                            css.padding = d;
                        } else {
                            css.surface = resolve_paint_spec("", p, ctx, rel_start, src_len);
                        }
                    }
                }
            }
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        ink: css.ink,
                        surface: css.surface,
                        border_ink: css.border_ink,
                        border_thickness: css.border_thickness,
                        border_dashed: css.border_dashed,
                        border_sides: 0x0F,
                        padding: css.padding,
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: SemAtomClass::Ord,
                    },
                )),
            })
        }
        "href" | "class" | "cssId" | "data" => {
            let (_, after_meta) = read_braced_str(stream).unwrap_or_default();
            let body = read_field_arg(stream, mode, ctx, after_meta.max(cmd_end));
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let cls = infer_semantic_class(&body.node);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Inherit,
                        border_ink: PaintToken::Inherit,
                        border_thickness: SemDim::ZERO,
                        border_dashed: false,
                        border_sides: 0,
                        padding: SemDim::ZERO,
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: cls,
                    },
                )),
            })
        }
        "style" => {
            let (css_raw, after_css) = read_braced_str(stream).unwrap_or_default();
            let mut css = CssBoxStyle::default();
            for decl in css_raw.split(';') {
                if let Some((k, v)) = decl.split_once(':') {
                    apply_css_decl(k, v, &mut css, ctx, rel_start, src_len);
                }
            }
            let body = read_field_arg(stream, mode, ctx, after_css.max(cmd_end));
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let cls = infer_semantic_class(&body.node);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        ink: css.ink,
                        surface: css.surface,
                        border_ink: css.border_ink,
                        border_thickness: css.border_thickness,
                        border_dashed: css.border_dashed,
                        border_sides: 0x0F,
                        padding: css.padding,
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: cls,
                    },
                )),
            })
        }
        _ => None,
    }
}

fn try_lower_box_adjustment(
    name: &str,
    rel_start: u32,
    src_len: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    match name {
        "shoveleft" | "shoveright" => {
            let shift = read_optional_bracket_str(stream).and_then(|(s, _)| parse_dim_str(&s));
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let reb_body = SemanticItem {
                rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                src_len: body.src_len,
                node: body.node,
            };
            let items = if let Some(sh) = shift {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                let kern = SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(sh))),
                };
                if name == "shoveleft" {
                    vec![kern, reb_body]
                } else {
                    vec![reb_body, kern]
                }
            } else {
                vec![reb_body]
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: items.into(),
                        is_brace_scope: false,
                        edit_zone: true,
                    },
                )),
            })
        }
        "phantom" | "hphantom" | "vphantom" => {
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Phantom {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        keep_w: name != "vphantom",
                        keep_v: name != "hphantom",
                    },
                )),
            })
        }
        "smash" => {
            let (z_asc, z_desc) = if let Some((opt, opt_end)) = read_optional_bracket_str(stream) {
                match opt.trim() {
                    "t" => (true, false),
                    "b" => (false, true),
                    "" | "tb" | "bt" => (true, true),
                    other => {
                        ctx.issue(
                            "bad-opt",
                            format!("invalid \\smash option '{other}'"),
                            rel_start,
                            opt_end.saturating_sub(rel_start),
                        );
                        (true, true)
                    }
                }
            } else {
                (true, true)
            };
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Smash {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        zero_ascent: z_asc,
                        zero_descent: z_desc,
                    },
                )),
            })
        }
        "llap" | "rlap" | "clap" | "mathllap" | "mathrlap" | "mathclap" | "crampedllap"
        | "crampedrlap" | "crampedclap" | "textllap" | "textrlap" | "textclap" => {
            let is_math_lap = matches!(
                name,
                "mathllap"
                    | "mathrlap"
                    | "mathclap"
                    | "crampedllap"
                    | "crampedrlap"
                    | "crampedclap"
            );
            let is_cramped = name.starts_with("cramped");
            let opt_style = if is_math_lap {
                read_optional_bracket_str(stream).and_then(|(s, _)| match s.trim() {
                    "\\displaystyle" => Some(MathLevel::Disp),
                    "\\textstyle" => Some(MathLevel::Inline),
                    "\\scriptstyle" => Some(MathLevel::Script),
                    "\\scriptscriptstyle" => Some(MathLevel::SubScript),
                    _ => None,
                })
            } else {
                None
            };
            let align = if name.ends_with("llap") {
                ColPlacement::End
            } else if name.ends_with("rlap") {
                ColPlacement::Start
            } else {
                ColPlacement::Mid
            };
            let use_text = matches!(name, "clap" | "textllap" | "textrlap" | "textclap");
            let sub_mode = if use_text {
                ScopeMode {
                    in_text: true,
                    font: if mode.font == FontChoice::DefaultMath {
                        FontChoice::Roman
                    } else {
                        mode.font
                    },
                    bold_mode: false,
                }
            } else {
                ScopeMode {
                    in_text: false,
                    font: if mode.in_text {
                        FontChoice::DefaultMath
                    } else {
                        mode.font
                    },
                    bold_mode: mode.bold_mode,
                }
            };
            let mut body = read_field_arg(stream, sub_mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            if is_cramped || opt_style.is_some() {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                let sw = SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::StyleChange {
                            style: opt_style,
                            cramped: if is_cramped {
                                Some(true)
                            } else {
                                opt_style.map(|_| false)
                            },
                            scale_factor: None,
                            ink: None,
                            non_script: false,
                        },
                    )),
                };
                body.node = Arc::new(SemanticNode::new(
                    body.src_len,
                    SemanticKind::Row {
                        items: Arc::from([
                            sw,
                            SemanticItem {
                                rel_src_start: 0,
                                src_len: body.src_len,
                                node: body.node,
                            },
                        ]),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                ));
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Lap {
                        align,
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                    },
                )),
            })
        }
        "raise" | "lower" | "moveright" | "moveleft" => {
            let (dim, dim_end) = read_inline_dimen_spanned(stream, ctx, cmd_end);
            let body = read_field_arg(stream, mode, ctx, dim_end.max(cmd_end));
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(dim_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let (du, dv) = match name {
                "raise" => (SemDim::ZERO, dim),
                "lower" => (
                    SemDim::ZERO,
                    SemDim {
                        value: -dim.value,
                        unit: dim.unit,
                    },
                ),
                "moveright" => (dim, SemDim::ZERO),
                _ => (
                    SemDim {
                        value: -dim.value,
                        unit: dim.unit,
                    },
                    SemDim::ZERO,
                ),
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Shift {
                        du,
                        dv,
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                    },
                )),
            })
        }
        "kern" | "mkern" | "mskip" | "hskip" => {
            let (dim, mut end_rel) = read_inline_dimen_spanned(stream, ctx, cmd_end);
            if matches!(name, "mskip" | "hskip") {
                end_rel = skip_glue_spec(stream, end_rel);
            }
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(total_len, SemanticKind::Kern(dim))),
            })
        }
        "hspace" | "mspace" => {
            consume_optional_star(stream);
            let (dim, end_rel) = read_braced_dimen(stream, ctx, cmd_end);
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(total_len, SemanticKind::Kern(dim))),
            })
        }
        "strut" => {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: cmd_end.saturating_sub(rel_start),
                node: Arc::new(SemanticNode::new(
                    cmd_end.saturating_sub(rel_start),
                    SemanticKind::Rule {
                        width: SemDim::ZERO,
                        ascent: SemDim::math_mu(em_from_f32(0.84)),
                        descent: SemDim::math_mu(em_from_f32(0.36)),
                        raise: SemDim::ZERO,
                        visible: false,
                    },
                )),
            })
        }
        "mathstrut" => {
            // `\vphantom{(}`
            let paren = make_math_char_item('(', 0, 0, mode, ctx);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: cmd_end.saturating_sub(rel_start),
                node: Arc::new(SemanticNode::new(
                    cmd_end.saturating_sub(rel_start),
                    SemanticKind::Phantom {
                        body: paren,
                        keep_w: false,
                        keep_v: true,
                    },
                )),
            })
        }
        "xmathstrut" => {
            let down_opt = read_optional_bracket_str(stream);
            let (up_raw, end_rel) = read_braced_str(stream).unwrap_or_default();
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let parse_factor =
                |s: &str, ctx: &mut LowerCtx<'_, '_>, off: u32, len: u32| -> EmUnit {
                    if let Ok(v) = s.trim().parse::<f32>()
                        && v.is_finite()
                    {
                        em_from_f32(v.clamp(-16_383.0, 16_383.0))
                    } else {
                        ctx.issue(
                            "bad-num",
                            "expected numeric factor in \\xmathstrut",
                            off,
                            len,
                        );
                        0
                    }
                };
            let up_scale = parse_factor(&up_raw, ctx, rel_start, total_len);
            let down_scale = match down_opt {
                Some((ref d_str, _)) if !d_str.trim().is_empty() => {
                    parse_factor(d_str, ctx, rel_start, total_len)
                }
                _ => up_scale,
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::XMathStrut {
                        up_scale,
                        down_scale,
                    },
                )),
            })
        }
        "vbox" | "vtop" | "vcenter" => {
            let anchor = match name {
                "vtop" => VertAnchor::Top,
                "vcenter" => VertAnchor::Axis,
                _ => VertAnchor::Bot,
            };
            stream.skip_ws_and_comments();
            let braced_has_hsize = stream.peek().is_some_and(|it| {
                matches!(
                    it,
                    StreamItem::Cst {
                        elem: CstElement::Node(n),
                        ..
                    } if n.kind == NodeKind::BraceScope && cst_brace_may_set_hsize(n, ctx.env)
                )
            });
            let (body, inner_hsize) = if braced_has_hsize {
                let StreamItem::Cst {
                    elem: CstElement::Node(cst_sub),
                    rel_start: b_start,
                    src_len: b_len,
                } = stream.next().unwrap()
                else {
                    unreachable!()
                };
                let start_i = usize::from(
                    cst_sub
                        .children
                        .first()
                        .and_then(CstElement::as_token)
                        .is_some_and(|t| t.kind() == TokenKind::OpenBrace),
                );
                let end_i = cst_sub.children.len().saturating_sub(usize::from(
                    cst_sub
                        .children
                        .last()
                        .and_then(CstElement::as_token)
                        .is_some_and(|t| t.kind() == TokenKind::CloseBrace),
                ));
                let inner_slice = if start_i <= end_i {
                    &cst_sub.children[start_i..end_i]
                } else {
                    &[][..]
                };
                let mut inner_stream = TokenStream::from_elements(inner_slice, start_i as u32);
                let saved_abs = ctx.scope_abs_base;
                let issue_mark = ctx.rel_issues.len();
                ctx.scope_abs_base = saved_abs.saturating_add(b_start);
                ctx.depth += 1;
                ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                let (inner_items, hsize_opt) = ctx.with_local_group(|ctx| {
                    let (items, _) =
                        lower_stream_until(&mut inner_stream, mode, ctx, StopCond::None);
                    let hs = ctx
                        .probe_macro("@hsize")
                        .and_then(|m| decode_hsize_macro(&m));
                    (items, hs)
                });
                ctx.depth -= 1;
                ctx.scope_abs_base = saved_abs;
                for iss in &mut ctx.rel_issues[issue_mark..] {
                    iss.utf8_offset = iss.utf8_offset.saturating_add(b_start);
                }
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                let row_node = Arc::new(SemanticNode::new(
                    b_len,
                    SemanticKind::Row {
                        items: inner_items.into(),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                ));
                (
                    SemanticItem {
                        rel_src_start: b_start,
                        src_len: b_len,
                        node: row_node,
                    },
                    hsize_opt,
                )
            } else {
                let outer_hs = ctx
                    .probe_macro("@hsize")
                    .and_then(|m| decode_hsize_macro(&m));
                let b = read_field_arg(stream, mode, ctx, cmd_end);
                (b, outer_hs)
            };
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::VBox {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        anchor,
                        width: inner_hsize,
                        is_text_par: mode.in_text,
                    },
                )),
            })
        }
        "parbox" => {
            let mut anchor = VertAnchor::Axis;
            let mut after_opt = cmd_end;
            if let Some((pos_raw, opt_end)) = read_optional_bracket_str(stream) {
                after_opt = after_opt.max(opt_end);
                let compact: String = pos_raw.chars().filter(|c| !c.is_whitespace()).collect();
                match compact.as_str() {
                    "" | "c" | "m" => anchor = VertAnchor::Axis,
                    "t" => anchor = VertAnchor::Top,
                    "b" => anchor = VertAnchor::Bot,
                    _ => {
                        ctx.issue(
                            "bad-opt",
                            format!("Invalid alignment character in \\parbox: {pos_raw}"),
                            rel_start,
                            after_opt.saturating_sub(rel_start),
                        );
                    }
                }
            }
            let (width, after_w) = read_braced_dimen(stream, ctx, after_opt);
            let text_mode = ScopeMode {
                in_text: true,
                font: FontChoice::Roman,
                bold_mode: false,
            };
            let body = read_field_arg(stream, text_mode, ctx, after_w.max(after_opt));
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(after_w);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::VBox {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        anchor,
                        width: Some(width),
                        is_text_par: true,
                    },
                )),
            })
        }
        "rule" | "Rule" | "Space" => {
            let raise = if name == "rule" {
                if let Some((s, r_end)) = read_optional_bracket_str(stream) {
                    let st = s.trim();
                    if st.is_empty() {
                        SemDim::ZERO
                    } else if let Some(d) = parse_dim_str(st) {
                        d
                    } else {
                        ctx.issue(
                            "bad-dimen",
                            format!("invalid raise dimension '{st}' in \\rule"),
                            rel_start,
                            r_end.saturating_sub(rel_start),
                        );
                        SemDim::ZERO
                    }
                } else {
                    SemDim::ZERO
                }
            } else {
                SemDim::ZERO
            };
            let (width, p1) = read_inline_dimen_spanned(stream, ctx, cmd_end);
            let (ascent, p2) = read_inline_dimen_spanned(stream, ctx, p1);
            let (descent, end_rel) = if matches!(name, "Rule" | "Space") {
                read_inline_dimen_spanned(stream, ctx, p2)
            } else {
                (SemDim::ZERO, p2)
            };
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Rule {
                        width,
                        ascent,
                        descent,
                        raise,
                        visible: name != "Space",
                    },
                )),
            })
        }
        "cancel" | "bcancel" | "xcancel" | "cancelto" => {
            let attrs = read_optional_bracket_str(stream)
                .map(|(s, _)| parse_enclose_attrs(&s, ctx, rel_start, src_len))
                .unwrap_or_default();
            let tip = if name == "cancelto" {
                Some(read_field_arg(stream, mode, ctx, cmd_end))
            } else {
                None
            };
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let dir_mask = match name {
                "cancel" | "cancelto" => SLANT_UP,
                "bcancel" => SLANT_DOWN,
                _ => SLANT_CROSS,
            };
            let cls = if name == "cancelto" {
                SemAtomClass::Ord
            } else {
                infer_semantic_class(&body.node)
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Strike {
                        dir_mask,
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        tip: tip.map(|t| SemanticItem {
                            rel_src_start: t.rel_src_start.saturating_sub(rel_start),
                            src_len: t.src_len,
                            node: t.node,
                        }),
                        stroke_thickness: attrs.thickness,
                        stroke_ink: attrs.stroke_ink,
                        surface: attrs.surface,
                        padding: None,
                        class: cls,
                    },
                )),
            })
        }
        "enclose" => {
            let (notations, _) = read_braced_str(stream).unwrap_or_default();
            let attrs = read_optional_bracket_str(stream)
                .map(|(s, _)| parse_enclose_attrs(&s, ctx, rel_start, src_len))
                .unwrap_or_default();
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let cls = infer_semantic_class(&body.node);
            let mut strike_mask = 0u8;
            let mut border_sides = 0u8;
            for tok in notations.split(|c: char| c.is_ascii_whitespace() || c == ',') {
                match tok.trim() {
                    "updiagonalstrike" | "updiagonalarrow" => strike_mask |= SLANT_UP,
                    "downdiagonalstrike" => strike_mask |= SLANT_DOWN,
                    "horizontalstrike" => strike_mask |= 0x04,
                    "verticalstrike" => strike_mask |= 0x08,
                    "box" | "roundedbox" | "circle" | "ovalbox" => border_sides |= 0x0F,
                    "top" => border_sides |= 0x01,
                    "right" => border_sides |= 0x02,
                    "bottom" => border_sides |= 0x04,
                    "left" => border_sides |= 0x08,
                    "actuarial" => border_sides |= 0x01 | 0x02,
                    "madruwb" => border_sides |= 0x02 | 0x04,
                    "longdiv" => border_sides |= 0x01 | 0x08,
                    _ => {}
                }
            }
            let reb_body = SemanticItem {
                rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                src_len: body.src_len,
                node: body.node,
            };
            let default_enclose_th = SemDim::font_em(em_from_f32(0.067));
            let default_enclose_pad = SemDim::font_em(em_from_f32(0.2));
            if strike_mask != 0 && border_sides == 0 {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Strike {
                            dir_mask: strike_mask,
                            body: reb_body,
                            tip: None,
                            stroke_thickness: Some(attrs.thickness.unwrap_or(default_enclose_th)),
                            stroke_ink: attrs.stroke_ink,
                            surface: attrs.surface,
                            padding: Some(attrs.padding.unwrap_or(default_enclose_pad)),
                            class: cls,
                        },
                    )),
                });
            }
            let inner_for_box = if strike_mask != 0 {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                SemanticItem {
                    rel_src_start: 0,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Strike {
                            dir_mask: strike_mask,
                            body: reb_body,
                            tip: None,
                            stroke_thickness: Some(attrs.thickness.unwrap_or(default_enclose_th)),
                            stroke_ink: attrs.stroke_ink,
                            surface: PaintToken::Inherit,
                            padding: Some(SemDim::ZERO),
                            class: cls,
                        },
                    )),
                }
            } else {
                reb_body
            };
            let b_th = if border_sides != 0 {
                attrs.thickness.unwrap_or(default_enclose_th)
            } else {
                SemDim::ZERO
            };
            let b_pad = if border_sides != 0 || attrs.surface.is_explicit() {
                attrs.padding.unwrap_or(default_enclose_pad)
            } else {
                attrs.padding.unwrap_or(SemDim::ZERO)
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: inner_for_box,
                        ink: PaintToken::Inherit,
                        surface: attrs.surface,
                        border_ink: attrs.stroke_ink,
                        border_thickness: b_th,
                        border_dashed: false,
                        border_sides,
                        padding: b_pad,
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: cls,
                    },
                )),
            })
        }
        _ => None,
    }
}

fn is_empty_or_placeholder(node: &SemanticNode) -> bool {
    match &node.kind {
        SemanticKind::Placeholder => true,
        SemanticKind::Row { items, .. } => {
            items.is_empty()
                || (items.len() == 1 && matches!(items[0].node.kind, SemanticKind::Placeholder))
        }
        _ => false,
    }
}

fn match_mathtools_colon(name: &str) -> Option<&'static str> {
    Some(match name {
        "vcentcolon" | "vcentercolon" | "MTThinColon" => r"\mathrel{\mathop{:}}",
        "ordinarycolon" => ":",
        "dblcolon" => r"\mathrel{\vcentcolon\mathrel{\mkern-.9mu}\vcentcolon}",
        "coloneqq" | "coloneq" => r"\mathrel{\vcentcolon\mathrel{\mkern-1.2mu}=}",
        "Coloneqq" | "Coloneq" => r"\mathrel{\dblcolon\mathrel{\mkern-1.2mu}=}",
        "eqqcolon" | "eqcolon" => r"\mathrel{=\mathrel{\mkern-1.2mu}\vcentcolon}",
        "Eqqcolon" | "Eqcolon" => r"\mathrel{=\mathrel{\mkern-1.2mu}\dblcolon}",
        "colonapprox" => r"\mathrel{\vcentcolon\mathrel{\mkern-1.2mu}\approx}",
        "Colonapprox" => r"\mathrel{\dblcolon\mathrel{\mkern-1.2mu}\approx}",
        "colonsim" => r"\mathrel{\vcentcolon\mathrel{\mkern-1.2mu}\sim}",
        "Colonsim" => r"\mathrel{\dblcolon\mathrel{\mkern-1.2mu}\sim}",
        "approxcolon" => r"\mathrel{\approx\mathrel{\mkern-1.2mu}\vcentcolon}",
        "Approxcolon" => r"\mathrel{\approx\mathrel{\mkern-1.2mu}\dblcolon}",
        "simcolon" => r"\mathrel{\sim\mathrel{\mkern-1.2mu}\vcentcolon}",
        "Simcolon" => r"\mathrel{\sim\mathrel{\mkern-1.2mu}\dblcolon}",
        "colondash" => r"\mathrel{\vcentcolon\mathrel{\mkern-1.2mu}\mathrel{-}}",
        "Colondash" => r"\mathrel{\dblcolon\mathrel{\mkern-1.2mu}\mathrel{-}}",
        "dashcolon" => r"\mathrel{\mathrel{-}\mathrel{\mkern-1.2mu}\vcentcolon}",
        "Dashcolon" => r"\mathrel{\mathrel{-}\mathrel{\mkern-1.2mu}\dblcolon}",
        _ => return None,
    })
}

fn match_mhchem_char(name: &str) -> Option<(char, SemAtomClass)> {
    Some(match name {
        "tripledash" => ('\u{E410}', SemAtomClass::Rel),
        "mhchemBondTD" => ('\u{E411}', SemAtomClass::Rel),
        "mhchemBondTDD" => ('\u{E412}', SemAtomClass::Rel),
        "mhchemBondDTD" => ('\u{E413}', SemAtomClass::Rel),
        "mhchemlongleftarrow" => ('\u{E428}', SemAtomClass::Rel),
        "mhchemlongrightarrow" => ('\u{E429}', SemAtomClass::Rel),
        "mhchemlongleftrightarrow" => ('\u{E42A}', SemAtomClass::Rel),
        "mhchemlongrightleftharpoons" | "longrightleftharpoons" => ('\u{E408}', SemAtomClass::Rel),
        "mhchemlongRightleftharpoons" => ('\u{E409}', SemAtomClass::Rel),
        "mhchemlongLeftrightharpoons" => ('\u{E40A}', SemAtomClass::Rel),
        "mhchemlongleftrightarrows" => ('\u{E42B}', SemAtomClass::Rel),
        "mhchemrightarrow" => ('\u{E42D}', SemAtomClass::Rel),
        "mhchemleftarrow" => ('\u{E42C}', SemAtomClass::Rel),
        "mhchemleftrightarrow" => ('\u{E42E}', SemAtomClass::Rel),
        _ => return None,
    })
}

fn lower_inline_macro_tex(
    tex: &str,
    rel_start: u32,
    total_len: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let mut sub_s = TokenStream::from_expanded_tokens(&lex_tokens(tex), 0, total_len);
    let (mut items, _) = lower_stream_until(&mut sub_s, mode, ctx, StopCond::None);
    if items.len() == 1 {
        let mut only = items.pop().unwrap();
        only.rel_src_start = rel_start;
        only.src_len = total_len;
        return only;
    }
    for it in &mut items {
        it.rel_src_start = 0;
    }
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    }
}

fn peek_dots_centered(stream: &TokenStream) -> bool {
    for it in stream.rev_queue.iter().rev() {
        if it.is_ws_or_comment() {
            continue;
        }
        let Some(tok) = it.as_token() else {
            return false;
        };
        match tok.kind() {
            TokenKind::ControlWord => {
                let (cs, _) = split_control_word_name(tok.as_str());
                if matches!(cs, "DOTSB" | "DOTSI" | "implies" | "impliedby" | "iff") {
                    return true;
                }
                if cs == "DOTSX" {
                    return false;
                }
                if large_operator(cs).is_some()
                    || match_extensible_arrow(cs).is_some()
                    || match_mathtools_colon(cs).is_some()
                    || match_mhchem_char(cs).is_some()
                {
                    return true;
                }
                if let Some((_, ac, _)) = symbol_command(cs) {
                    return matches!(ac, AtomClass::Bin | AtomClass::Rel | AtomClass::Op);
                }
                return false;
            }
            _ => {
                let s = tok.as_str();
                if matches!(s, "," | ";" | "." | ":") {
                    return false;
                }
                if let Some(ch) = s.chars().next() {
                    let (_, ac, _) = classify_char(ch);
                    return matches!(ac, AtomClass::Bin | AtomClass::Rel);
                }
                return false;
            }
        }
    }
    false
}

fn try_lower_special_command(
    name: &str,
    rel_start: u32,
    src_len: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    if let Some(colon_tex) = match_mathtools_colon(name) {
        return Some(lower_inline_macro_tex(
            colon_tex, rel_start, src_len, mode, ctx,
        ));
    }
    if let Some((mh_ch, mh_cls)) = match_mhchem_char(name) {
        return Some(make_symbol_item(
            mh_ch,
            mh_cls,
            SymKind::Fixed,
            rel_start,
            src_len,
            mode,
            ctx,
        ));
    }
    match name {
        "lparen" => Some(make_symbol_item(
            '(',
            SemAtomClass::Open,
            SymKind::Fixed,
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "rparen" => Some(make_symbol_item(
            ')',
            SemAtomClass::Close,
            SymKind::Fixed,
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "dots" => {
            let ch = if peek_dots_centered(stream) {
                '\u{22EF}'
            } else {
                '\u{2026}'
            };
            Some(make_symbol_item(
                ch,
                SemAtomClass::Inner,
                SymKind::Fixed,
                rel_start,
                src_len,
                mode,
                ctx,
            ))
        }
        "not" => {
            let target = read_script_arg(stream, mode, ctx, cmd_end);
            let end_rel = target
                .rel_src_start
                .saturating_add(target.src_len)
                .max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let mut inner_sym = &target.node;
            while let SemanticKind::Row { items, .. } = &inner_sym.kind
                && items.len() == 1
            {
                inner_sym = &items[0].node;
            }
            if let SemanticKind::Sym { raw_ch, class, .. } = &inner_sym.kind
                && let Some(neg_ch) = negated(*raw_ch)
            {
                return Some(make_symbol_item(
                    neg_ch,
                    *class,
                    SymKind::Fixed,
                    rel_start,
                    total_len,
                    mode,
                    ctx,
                ));
            }
            let slash = make_symbol_item(
                '\u{0338}',
                SemAtomClass::Ord,
                SymKind::Fixed,
                0,
                0,
                mode,
                ctx,
            );
            let cls = infer_semantic_class(&target.node);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::CenterOver {
                        base: SemanticItem {
                            rel_src_start: target.rel_src_start.saturating_sub(rel_start),
                            src_len: target.src_len,
                            node: target.node,
                        },
                        over: slash,
                        class: cls,
                    },
                )),
            })
        }
        "centernot" => {
            let target = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = target
                .rel_src_start
                .saturating_add(target.src_len)
                .max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let slash = make_symbol_item(
                '\u{29F8}',
                SemAtomClass::Ord,
                SymKind::Fixed,
                0,
                0,
                mode,
                ctx,
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::CenterOver {
                        base: SemanticItem {
                            rel_src_start: target.rel_src_start.saturating_sub(rel_start),
                            src_len: target.src_len,
                            node: target.node,
                        },
                        over: slash,
                        class: SemAtomClass::Rel,
                    },
                )),
            })
        }
        "centerOver" => {
            let base = read_field_arg(stream, mode, ctx, cmd_end);
            let after_b = base.rel_src_start.saturating_add(base.src_len).max(cmd_end);
            let over = read_field_arg(stream, mode, ctx, after_b);
            let end_rel = over.rel_src_start.saturating_add(over.src_len).max(after_b);
            let total_len = end_rel.saturating_sub(rel_start);
            let cls = infer_semantic_class(&base.node);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::CenterOver {
                        base: SemanticItem {
                            rel_src_start: base.rel_src_start.saturating_sub(rel_start),
                            src_len: base.src_len,
                            node: base.node,
                        },
                        over: SemanticItem {
                            rel_src_start: over.rel_src_start.saturating_sub(rel_start),
                            src_len: over.src_len,
                            node: over.node,
                        },
                        class: cls,
                    },
                )),
            })
        }
        "bmod" => {
            // Exact `amsmath` `\bmod` (`\nonscript\mskip-4mu\mkern5mu\mathbin{\mathrm{mod}}\mkern5mu\nonscript\mskip-4mu`):
            Some(lower_inline_macro_tex(
                r"\nonscript\mskip-4mu\mkern5mu\mathbin{\mathrm{mod}}\mkern5mu\nonscript\mskip-4mu",
                rel_start,
                src_len,
                mode,
                ctx,
            ))
        }
        "pmod" | "mod" | "pod" => {
            let arg = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = arg.rel_src_start.saturating_add(arg.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let mut seq = Vec::with_capacity(6);
            // `amsmath`: `\allowbreak\mkern18mu` (`12mu` for `\mod`) in `\displaystyle`, `\mkern8mu` (`6mu` for `\mod`) otherwise!
            let (disp_mu, non_disp_mu) = if name == "mod" { (12, 6) } else { (18, 8) };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
            let d_kern = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Kern(SemDim::math_mu(em_ratio(ONE_EM, disp_mu, 18))),
                )),
            };
            let t_kern = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Kern(SemDim::math_mu(em_ratio(ONE_EM, non_disp_mu, 18))),
                )),
            };
            seq.push(SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::MathChoice {
                        choices: Box::new([d_kern, t_kern.clone(), t_kern.clone(), t_kern]),
                    },
                )),
            });
            if matches!(name, "pmod" | "pod") {
                seq.push(make_math_char_item('(', 0, 0, mode, ctx));
            }
            if name != "pod" {
                let rm_mode = ScopeMode {
                    in_text: false,
                    font: FontChoice::Roman,
                    bold_mode: mode.bold_mode,
                };
                let mod_letters: Vec<SemanticItem> = "mod"
                    .chars()
                    .map(|ch| {
                        make_symbol_item(ch, SemAtomClass::Ord, SymKind::Letter, 0, 0, rm_mode, ctx)
                    })
                    .collect();
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                seq.push(SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::Row {
                            items: mod_letters.into(),
                            is_brace_scope: true,
                            edit_zone: false,
                        },
                    )),
                });
                seq.push(SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::Kern(SemDim::math_mu(em_ratio(ONE_EM, 6, 18))),
                    )),
                });
            }
            seq.push(SemanticItem {
                rel_src_start: arg.rel_src_start.saturating_sub(rel_start),
                src_len: arg.src_len,
                node: arg.node,
            });
            if matches!(name, "pmod" | "pod") {
                seq.push(make_math_char_item(')', 0, 0, mode, ctx));
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: seq.into(),
                        is_brace_scope: false,
                        edit_zone: true,
                    },
                )),
            })
        }
        "mathchoice" => {
            let d = read_field_arg(stream, mode, ctx, cmd_end);
            let t = read_field_arg(stream, mode, ctx, cmd_end);
            let s = read_field_arg(stream, mode, ctx, cmd_end);
            let ss = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = ss.rel_src_start.saturating_add(ss.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let reb = |it: SemanticItem| SemanticItem {
                rel_src_start: it.rel_src_start.saturating_sub(rel_start),
                src_len: it.src_len,
                node: it.node,
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::MathChoice {
                        choices: Box::new([reb(d), reb(t), reb(s), reb(ss)]),
                    },
                )),
            })
        }
        "cramped" => {
            let opt_st = read_optional_bracket_str(stream).and_then(|(s, _)| match s.trim() {
                "\\displaystyle" => Some(MathLevel::Disp),
                "\\textstyle" => Some(MathLevel::Inline),
                "\\scriptstyle" => Some(MathLevel::Script),
                "\\scriptscriptstyle" => Some(MathLevel::SubScript),
                _ => None,
            });
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            let sw = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::StyleChange {
                        style: opt_st,
                        cramped: Some(true),
                        scale_factor: None,
                        ink: None,
                        non_script: false,
                    },
                )),
            };
            let reb_body = SemanticItem {
                rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                src_len: body.src_len,
                node: body.node,
            };
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([sw, reb_body]),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                )),
            })
        }
        "prescript" => {
            let sup = read_field_arg(stream, mode, ctx, cmd_end);
            let sub = read_field_arg(stream, mode, ctx, cmd_end);
            let raw_base = read_field_arg(stream, mode, ctx, cmd_end);
            let base = attach_trailing_scripts(raw_base, stream, mode, ctx);
            let end_rel = base.rel_src_start.saturating_add(base.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let sup_opt = (!is_empty_or_placeholder(&sup.node)).then(|| SemanticItem {
                rel_src_start: sup.rel_src_start.saturating_sub(rel_start),
                src_len: sup.src_len,
                node: sup.node,
            });
            let sub_opt = (!is_empty_or_placeholder(&sub.node)).then(|| SemanticItem {
                rel_src_start: sub.rel_src_start.saturating_sub(rel_start),
                src_len: sub.src_len,
                node: sub.node,
            });
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
            let lead_op = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::OpAtom {
                        large_ch: None,
                        small_ch: None,
                        label: None,
                        body: None,
                        limits: SemLimits::Side,
                    },
                )),
            };
            let pre_node = SemanticItem {
                rel_src_start: 0,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Scripts {
                        base: SemanticItem {
                            rel_src_start: base.rel_src_start.saturating_sub(rel_start),
                            src_len: base.src_len,
                            node: base.node,
                        },
                        sup: sup_opt,
                        sub: sub_opt,
                        is_prescript: true,
                    },
                )),
            };
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([lead_op, pre_node]),
                        is_brace_scope: false,
                        edit_zone: true,
                    },
                )),
            })
        }
        "sideset" => {
            let (l_sup, l_sub) = read_sideset_scripts(stream, mode, ctx, rel_start);
            let (r_sup, r_sub) = read_sideset_scripts(stream, mode, ctx, rel_start);
            let op = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = op.rel_src_start.saturating_add(op.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::SideSet {
                        left_sup: l_sup,
                        left_sub: l_sub,
                        right_sup: r_sup,
                        right_sub: r_sub,
                        op: SemanticItem {
                            rel_src_start: op.rel_src_start.saturating_sub(rel_start),
                            src_len: op.src_len,
                            node: op.node,
                        },
                    },
                )),
            })
        }
        "substack" => Some(lower_synthetic_env_command(
            "\\begin{subarray}{c}",
            "\\end{subarray}",
            rel_start,
            cmd_end,
            stream,
            mode,
            ctx,
        )),
        "crampedsubstack" => Some(lower_synthetic_env_command(
            "\\begin{crampedsubarray}{c}",
            "\\end{crampedsubarray}",
            rel_start,
            cmd_end,
            stream,
            mode,
            ctx,
        )),
        "bra" | "ket" | "braket" => {
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let cmd_len = cmd_end.saturating_sub(rel_start).min(total_len);
            let close_span = if total_len > cmd_len {
                (total_len - 1, 1)
            } else {
                (0, total_len)
            };
            let ((od_ch, od_cls), (cd_ch, cd_cls)) = match name {
                "bra" => (('\u{27E8}', SemAtomClass::Open), ('|', SemAtomClass::Ord)),
                "ket" => (('|', SemAtomClass::Ord), ('\u{27E9}', SemAtomClass::Close)),
                _ => (
                    ('\u{27E8}', SemAtomClass::Open),
                    ('\u{27E9}', SemAtomClass::Close),
                ),
            };
            let open_sym = make_symbol_item(od_ch, od_cls, SymKind::Fixed, 0, cmd_len, mode, ctx);
            let body_box = wrap_as_ord_box(
                body.node,
                body.rel_src_start.saturating_sub(rel_start),
                body.src_len,
                ctx,
            );
            let close_sym = make_symbol_item(
                cd_ch,
                cd_cls,
                SymKind::Fixed,
                close_span.0,
                close_span.1,
                mode,
                ctx,
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            let inner_row = Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: Arc::from([open_sym, body_box, close_sym]),
                    is_brace_scope: true,
                    edit_zone: false,
                },
            ));
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::ClassOverride {
                        class: SemAtomClass::Inner,
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: total_len,
                            node: inner_row,
                        },
                    },
                )),
            })
        }
        "Bra" | "Ket" => {
            let (raw, end_rel, inner_start_opt) =
                read_braced_str_with_inner_start(stream).unwrap_or_default();
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let cmd_len = cmd_end.saturating_sub(rel_start).min(total_len);
            let close_span = if total_len > cmd_len {
                (total_len - 1, 1)
            } else {
                (0, total_len)
            };
            let (od, cd) = if name == "Bra" {
                (Some('\u{27E8}'), Some('|'))
            } else {
                (Some('|'), Some('\u{27E9}'))
            };
            let inner_rel_opt = inner_start_opt.and_then(|istart| {
                let r = istart.saturating_sub(rel_start);
                (r.saturating_add(raw.len() as u32) <= total_len).then_some(r)
            });
            let (p_cst, _) = parse_cst(&raw);
            let mut sub_s = TokenStream::from_elements(&p_cst.children, 0);
            let mut segments: Vec<SemanticItem> = Vec::new();
            let mut middles: Vec<(Option<char>, u32, u32)> = Vec::new();
            let mut seg_hint = 0u32;
            ctx.with_local_group(|ctx| {
                let mut cur_mode = mode;
                loop {
                    let (mut seg_items, reason, end_m) = super::lower_stream_until_mode(
                        &mut sub_s,
                        cur_mode,
                        ctx,
                        StopCond::RightDelim,
                    );
                    cur_mode = end_m;
                    let s_start = seg_items.first().map_or(seg_hint, |f| f.rel_src_start);
                    let s_end = match &reason {
                        StopReason::MiddleDelim { rel_start: mr, .. } => *mr,
                        _ => seg_items
                            .last()
                            .map_or(raw.len() as u32, |l| l.rel_src_start + l.src_len),
                    };
                    let part_len = s_end.saturating_sub(s_start);
                    for it in &mut seg_items {
                        it.rel_src_start = it.rel_src_start.saturating_sub(s_start);
                    }
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    let raw_row = Arc::new(SemanticNode::new(
                        part_len,
                        SemanticKind::Row {
                            items: seg_items.into(),
                            is_brace_scope: true,
                            edit_zone: inner_rel_opt.is_some(),
                        },
                    ));
                    let (seg_rel, seg_len, seg_node) = if let Some(ir) = inner_rel_opt {
                        (ir.saturating_add(s_start), part_len, raw_row)
                    } else {
                        (
                            0,
                            total_len,
                            remap_synthetic_node(
                                &raw_row,
                                0,
                                0,
                                total_len,
                                SynSpanMap {
                                    outer_len: total_len,
                                    inner_1to1: None,
                                },
                            ),
                        )
                    };
                    segments.push(SemanticItem {
                        rel_src_start: seg_rel,
                        src_len: seg_len,
                        node: seg_node,
                    });
                    match reason {
                        StopReason::MiddleDelim {
                            delim,
                            rel_start: m_rel,
                            src_len: m_len,
                        } => {
                            let (mr, ml) = inner_rel_opt
                                .map_or((0, total_len), |ir| (ir.saturating_add(m_rel), m_len));
                            middles.push((delim, mr, ml));
                            seg_hint = m_rel.saturating_add(m_len);
                        }
                        _ => break,
                    }
                }
            });
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::DelimGroup {
                        open_delim: od,
                        open_span: (0, cmd_len),
                        segments: segments.into(),
                        middles: middles.into(),
                        close_delim: cd,
                        close_span,
                    },
                )),
            })
        }
        "ketbra" => {
            let first = read_field_arg(stream, mode, ctx, cmd_end);
            let after_first = first
                .rel_src_start
                .saturating_add(first.src_len)
                .max(cmd_end);
            let second = read_field_arg(stream, mode, ctx, after_first);
            let end_rel = second
                .rel_src_start
                .saturating_add(second.src_len)
                .max(after_first);
            let total_len = end_rel.saturating_sub(rel_start);
            let f_rel = first.rel_src_start.saturating_sub(rel_start);
            let f_tot = f_rel.saturating_add(first.src_len);
            let s_rel = second.rel_src_start.saturating_sub(rel_start);
            let s_tot = total_len.saturating_sub(s_rel);
            let close1_span = if f_tot > f_rel && f_tot > 0 {
                (f_tot - 1, 1)
            } else {
                (0, f_tot)
            };
            let close2_span = if total_len > 0 {
                (total_len - 1, 1)
            } else {
                (0, 0)
            };
            let open1 = make_symbol_item(
                '|',
                SemAtomClass::Ord,
                SymKind::Fixed,
                0,
                cmd_end.saturating_sub(rel_start).min(f_tot),
                mode,
                ctx,
            );
            let first_box = wrap_as_ord_box(first.node, f_rel, first.src_len, ctx);
            let close1 = make_symbol_item(
                '\u{27E9}',
                SemAtomClass::Close,
                SymKind::Fixed,
                close1_span.0,
                close1_span.1,
                mode,
                ctx,
            );
            let open2 = make_symbol_item(
                '\u{27E8}',
                SemAtomClass::Open,
                SymKind::Fixed,
                s_rel,
                u32::from(s_tot > 0),
                mode,
                ctx,
            );
            let second_box = wrap_as_ord_box(second.node, s_rel, second.src_len, ctx);
            let close2 = make_symbol_item(
                '|',
                SemAtomClass::Ord,
                SymKind::Fixed,
                close2_span.0,
                close2_span.1,
                mode,
                ctx,
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([open1, first_box, close1, open2, second_box, close2]),
                        is_brace_scope: true,
                        edit_zone: false,
                    },
                )),
            })
        }
        "Ketbra" => {
            let first = read_field_arg(stream, mode, ctx, cmd_end);
            let after_first = first
                .rel_src_start
                .saturating_add(first.src_len)
                .max(cmd_end);
            let second = read_field_arg(stream, mode, ctx, after_first);
            let end_rel = second
                .rel_src_start
                .saturating_add(second.src_len)
                .max(after_first);
            let total_len = end_rel.saturating_sub(rel_start);
            let f_rel = first.rel_src_start.saturating_sub(rel_start);
            let f_tot = f_rel.saturating_add(first.src_len);
            let s_rel = second.rel_src_start.saturating_sub(rel_start);
            let s_tot = total_len.saturating_sub(s_rel);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
            let ket_part = SemanticItem {
                rel_src_start: 0,
                src_len: f_tot,
                node: Arc::new(SemanticNode::new(
                    f_tot,
                    SemanticKind::DelimGroup {
                        open_delim: Some('|'),
                        open_span: (0, cmd_end.saturating_sub(rel_start).min(f_tot)),
                        segments: Arc::from([SemanticItem {
                            rel_src_start: f_rel,
                            src_len: first.src_len,
                            node: first.node,
                        }]),
                        middles: Arc::from(&[][..]),
                        close_delim: Some('\u{27E9}'),
                        close_span: if f_tot > f_rel && f_tot > 0 {
                            (f_tot - 1, 1)
                        } else {
                            (0, f_tot)
                        },
                    },
                )),
            };
            let bra_part = SemanticItem {
                rel_src_start: s_rel,
                src_len: s_tot,
                node: Arc::new(SemanticNode::new(
                    s_tot,
                    SemanticKind::DelimGroup {
                        open_delim: Some('\u{27E8}'),
                        open_span: (0, u32::from(s_tot > 0)),
                        segments: Arc::from([SemanticItem {
                            rel_src_start: 0,
                            src_len: second.src_len,
                            node: second.node,
                        }]),
                        middles: Arc::from(&[][..]),
                        close_delim: Some('|'),
                        close_span: if s_tot > 0 { (s_tot - 1, 1) } else { (0, 0) },
                    },
                )),
            };
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([ket_part, bra_part]),
                        is_brace_scope: true,
                        edit_zone: false,
                    },
                )),
            })
        }
        "Braket" | "set" | "Set" => {
            let (raw, end_rel, inner_start_opt) =
                read_braced_str_with_inner_start(stream).unwrap_or_default();
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let inner_rel_opt = inner_start_opt.and_then(|istart| {
                let r = istart.saturating_sub(rel_start);
                (r.saturating_add(raw.len() as u32) <= total_len).then_some(r)
            });
            let (open_span, close_span) = if let Some(ir) = inner_rel_opt {
                let close_rel = ir.saturating_add(raw.len() as u32);
                ((0, ir), (close_rel, total_len.saturating_sub(close_rel)))
            } else {
                ((0, total_len), (0, total_len))
            };
            let (od, cd) = if matches!(name, "set" | "Set") {
                ('{', '}')
            } else {
                ('\u{27E8}', '\u{27E9}')
            };
            let is_lowercase_set = name == "set";
            let is_uppercase_set = name == "Set";
            let allow_double = matches!(name, "Braket" | "Set");
            let (p_cst, _) = parse_cst(&raw);
            let (raw_segs, raw_mids) = split_braket_cst_elements(&p_cst.children, allow_double);
            let seg_count = raw_segs.len();

            let mut segs = Vec::with_capacity(seg_count);
            let mut mids = Vec::with_capacity(raw_mids.len());
            for (mid_ch, m_off, m_len) in raw_mids {
                let (m_rel, mapped_m_len) =
                    inner_rel_opt.map_or((0, total_len), |ir| (ir.saturating_add(m_off), m_len));
                mids.push((mid_ch, m_rel, mapped_m_len));
            }

            let make_mu_kern = |mu: i64, ctx: &mut LowerCtx<'_, '_>| -> SemanticItem {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::Kern(SemDim::math_mu(em_ratio(ONE_EM, mu, 18))),
                    )),
                }
            };

            ctx.with_local_group(|ctx| {
                for (seg_idx, (s_el_start, s_el_end, seg_off, part_len)) in
                    raw_segs.into_iter().enumerate()
                {
                    let seg_elems = &p_cst.children[s_el_start..s_el_end];
                    let mut sub_s = TokenStream::from_elements(seg_elems, 0);
                    let (seg_rel, seg_len) = inner_rel_opt
                        .map_or((0, total_len), |ir| (ir.saturating_add(seg_off), part_len));

                    let p_items = if ctx.depth + 1 > super::MAX_NESTING {
                        ctx.issue(
                            "max-depth",
                            "maximum TeX nesting depth exceeded",
                            seg_rel,
                            seg_len,
                        );
                        Vec::new()
                    } else {
                        let saved_abs = ctx.scope_abs_base;
                        let issue_mark = ctx.rel_issues.len();
                        if inner_rel_opt.is_some() {
                            ctx.scope_abs_base = saved_abs.saturating_add(rel_start + seg_rel);
                        }
                        ctx.depth += 1;
                        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                        let (items, _) = lower_stream_until(&mut sub_s, mode, ctx, StopCond::None);
                        ctx.depth -= 1;
                        ctx.scope_abs_base = saved_abs;
                        for iss in &mut ctx.rel_issues[issue_mark..] {
                            if inner_rel_opt.is_some() {
                                iss.utf8_offset =
                                    iss.utf8_offset.saturating_add(rel_start + seg_rel);
                            } else {
                                iss.utf8_offset = rel_start;
                                iss.src_len = total_len;
                            }
                        }
                        items
                    };

                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    let inner_brace_row = Arc::new(SemanticNode::new(
                        part_len,
                        SemanticKind::Row {
                            items: p_items.into(),
                            is_brace_scope: true,
                            edit_zone: inner_rel_opt.is_some(),
                        },
                    ));

                    // `braket.sty`: `\Braket` has no outer kern and pads middles with `\,` (3mu);
                    // `\Set` pads outer with `\:` (4mu) and middles with `\;` (5mu).
                    let raw_row = if is_lowercase_set {
                        inner_brace_row
                    } else {
                        let outer_mu = if is_uppercase_set { 4 } else { 0 };
                        let mid_mu = if is_uppercase_set { 5 } else { 3 };
                        let lead_mu = if seg_idx == 0 { outer_mu } else { mid_mu };
                        let trail_mu = if seg_idx + 1 == seg_count {
                            outer_mu
                        } else {
                            mid_mu
                        };
                        if lead_mu == 0 && trail_mu == 0 {
                            inner_brace_row
                        } else {
                            let mut padded = Vec::with_capacity(3);
                            if lead_mu > 0 {
                                padded.push(make_mu_kern(lead_mu, ctx));
                            }
                            padded.push(SemanticItem {
                                rel_src_start: 0,
                                src_len: part_len,
                                node: inner_brace_row,
                            });
                            if trail_mu > 0 {
                                let mut trailing = make_mu_kern(trail_mu, ctx);
                                trailing.rel_src_start = part_len;
                                padded.push(trailing);
                            }
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            Arc::new(SemanticNode::new(
                                part_len,
                                SemanticKind::Row {
                                    items: padded.into(),
                                    is_brace_scope: false,
                                    edit_zone: false,
                                },
                            ))
                        }
                    };
                    let seg_node = if inner_rel_opt.is_some() {
                        raw_row
                    } else {
                        remap_synthetic_node(
                            &raw_row,
                            0,
                            0,
                            total_len,
                            SynSpanMap {
                                outer_len: total_len,
                                inner_1to1: None,
                            },
                        )
                    };
                    segs.push(SemanticItem {
                        rel_src_start: seg_rel,
                        src_len: seg_len,
                        node: seg_node,
                    });
                }
            });

            if is_lowercase_set {
                // `braket.sty`: `\mathinner{\lbrace\,{seg_0}\mid{seg_1}\,\rbrace}` (natural-size!).
                let thin_dim = conv_ast_length(space_command(",").unwrap());
                let mut row_items = Vec::with_capacity(segs.len() + mids.len() + 4);
                row_items.push(make_symbol_item(
                    '{',
                    SemAtomClass::Open,
                    SymKind::Fixed,
                    open_span.0,
                    open_span.1,
                    mode,
                    ctx,
                ));
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                row_items.push(SemanticItem {
                    rel_src_start: open_span.0.saturating_add(open_span.1),
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(thin_dim))),
                });
                for (idx, seg_it) in segs.into_iter().enumerate() {
                    if idx > 0
                        && let Some(&(_, m_rel, m_len)) = mids.get(idx - 1)
                    {
                        row_items.push(make_symbol_item(
                            '\u{2223}',
                            SemAtomClass::Rel,
                            SymKind::Fixed,
                            m_rel,
                            m_len,
                            mode,
                            ctx,
                        ));
                    }
                    row_items.push(seg_it);
                }
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                row_items.push(SemanticItem {
                    rel_src_start: close_span.0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(thin_dim))),
                });
                row_items.push(make_symbol_item(
                    '}',
                    SemAtomClass::Close,
                    SymKind::Fixed,
                    close_span.0,
                    close_span.1,
                    mode,
                    ctx,
                ));
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                let inner_row = Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: row_items.into(),
                        is_brace_scope: true,
                        edit_zone: false,
                    },
                ));
                Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::ClassOverride {
                            class: SemAtomClass::Inner,
                            body: SemanticItem {
                                rel_src_start: 0,
                                src_len: total_len,
                                node: inner_row,
                            },
                        },
                    )),
                })
            } else {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::DelimGroup {
                            open_delim: Some(od),
                            open_span,
                            segments: segs.into(),
                            middles: mids.into(),
                            close_delim: Some(cd),
                            close_span,
                        },
                    )),
                })
            }
        }
        "mhchemtextchoice" => {
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            let sw = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::StyleChange {
                        style: Some(MathLevel::Inline),
                        cramped: None,
                        scale_factor: None,
                        ink: None,
                        non_script: false,
                    },
                )),
            };
            let reb = SemanticItem {
                rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                src_len: body.src_len,
                node: body.node,
            };
            let d_row = SemanticItem {
                rel_src_start: 0,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([sw, reb.clone()]),
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::MathChoice {
                        choices: Box::new([d_row, reb.clone(), reb.clone(), reb]),
                    },
                )),
            })
        }
        "ce" | "pu" => {
            let (chem_src, end_rel) = read_braced_str(stream).unwrap_or_default();
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let mach = crate::tex::mhchem::machines::named(if name == "pu" { "pu" } else { "ce" });
            let chem_mode = ScopeMode {
                in_text: false,
                font: FontChoice::DefaultMath,
                bold_mode: mode.bold_mode,
            };
            match crate::tex::mhchem::texify::to_tex_compact(&chem_src, mach, 16_384, 64) {
                Ok(parsed) => {
                    let replaced = crate::tex::mhchem::configuration::replace(&parsed);
                    let mut sub_s =
                        TokenStream::from_expanded_tokens(&lex_tokens(&replaced), 0, total_len);
                    let (items, _) = ctx.with_local_group(|ctx| {
                        lower_stream_until(&mut sub_s, chem_mode, ctx, StopCond::None)
                    });
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    Some(SemanticItem {
                        rel_src_start: rel_start,
                        src_len: total_len,
                        node: Arc::new(SemanticNode::new(
                            total_len,
                            SemanticKind::Row {
                                items: items.into(),
                                is_brace_scope: true,
                                edit_zone: false,
                            },
                        )),
                    })
                }
                Err((_, msg)) => {
                    ctx.issue("mhchem-err", msg, rel_start, total_len);
                    Some(build_mono_text_run(&chem_src, rel_start, total_len, ctx))
                }
            }
        }
        "matrix" | "pmatrix" | "cases" | "eqalign" | "eqalignno" | "leqalignno"
        | "displaylines" => {
            // Plain TeX `\pmatrix{ a & b \cr c & d }` & `\cases{ x & if $x>0$ \cr }` (`cases*` sets col 2 in text mode!)
            let mapped_env = match name {
                "pmatrix" => "pmatrix",
                "cases" => "cases*",
                "eqalign" => "aligned",
                "eqalignno" => "eqalignno",
                "leqalignno" => "leqalignno",
                "displaylines" => "gathered",
                _ => "matrix",
            };
            let prefix = format!("\\begin{{{mapped_env}}}");
            let suffix = format!("\\end{{{mapped_env}}}");
            Some(lower_synthetic_env_command(
                &prefix, &suffix, rel_start, cmd_end, stream, mode, ctx,
            ))
        }
        "implies" => Some(lower_inline_macro_tex(
            r"\;\Longrightarrow\;",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "impliedby" => Some(lower_inline_macro_tex(
            r"\;\Longleftarrow\;",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "iff" => Some(lower_inline_macro_tex(
            r"\;\Longleftrightarrow\;",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "idotsint" => Some(lower_inline_macro_tex(
            r"\int\cdots\int",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "negmedspace" => {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Kern(SemDim::math_mu(-em_ratio(ONE_EM, 4, 18))),
                )),
            })
        }
        "negthickspace" => {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Kern(SemDim::math_mu(-em_ratio(ONE_EM, 5, 18))),
                )),
            })
        }
        "nobreakspace" | "space" => {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Kern(SemDim::font_em(ONE_EM / 4)),
                )),
            })
        }
        "And" => Some(lower_inline_macro_tex(
            r"\;\text{\&}\;",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "injlim" => Some(lower_inline_macro_tex(
            r"\operatorname*{inj\,lim}",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "projlim" => Some(lower_inline_macro_tex(
            r"\operatorname*{proj\,lim}",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "varliminf" => Some(lower_inline_macro_tex(
            r"\mathop{\underline{\mathrm{lim}}}",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "varlimsup" => Some(lower_inline_macro_tex(
            r"\mathop{\overline{\mathrm{lim}}}",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "varinjlim" => Some(lower_inline_macro_tex(
            r"\mathop{\underrightarrow{\mathrm{lim}}}",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "varprojlim" => Some(lower_inline_macro_tex(
            r"\mathop{\underleftarrow{\mathrm{lim}}}",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "bigtimes" => Some(lower_inline_macro_tex(
            r"\mathop{\Large\kern-.1em\boldsymbol{\times}\kern-.1em}",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "nuparrow" | "ndownarrow" => {
            let ch = if name == "nuparrow" {
                '\u{2191}'
            } else {
                '\u{2193}'
            };
            let arrow = make_symbol_item(ch, SemAtomClass::Rel, SymKind::Fixed, 0, 0, mode, ctx);
            let slash = make_symbol_item('/', SemAtomClass::Ord, SymKind::Fixed, 0, 0, mode, ctx);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::CenterOver {
                        base: arrow,
                        over: slash,
                        class: SemAtomClass::Rel,
                    },
                )),
            })
        }
        "TeX" => Some(lower_inline_macro_tex(
            r"\mathrm{T\kern-.14em\lower.5ex{E}\kern-.115em X}",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "LaTeX" => Some(lower_inline_macro_tex(
            r"\mathrm{L\kern-.325em\raise.21em{\scriptstyle{A}}\kern-.17em\TeX}",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "colon" => Some(lower_inline_macro_tex(
            r"\mskip2mu\mathpunct{}\nonscript\mkern-3mu{:}\mskip6mu",
            rel_start,
            src_len,
            mode,
            ctx,
        )),
        "pmb" => {
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let shadow_node = remap_synthetic_node(
                &body.node,
                0,
                0,
                0,
                SynSpanMap {
                    outer_len: 0,
                    inner_1to1: None,
                },
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
            let shadow_lap = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Lap {
                        align: ColPlacement::Start,
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: shadow_node,
                        },
                    },
                )),
            };
            let px_kern = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Kern(parse_dim_str("1px").unwrap_or(SemDim::fixed_em(ONE_PT))),
                )),
            };
            let real_body = wrap_as_ord_box(
                body.node,
                body.rel_src_start.saturating_sub(rel_start),
                body.src_len,
                ctx,
            );
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([shadow_lap, px_kern, real_body]),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                )),
            })
        }
        "skew" => {
            // TeX `plain.tex` / `tex/base/mappings.rs`: `{{#2{#3\mkern#1mu}\mkern-#1mu}{}}` (3 args!).
            let Some((mu_toks, after_mu)) = read_raw_token_group(stream) else {
                ctx.issue(
                    "missing-arg",
                    "missing skew amount for \\skew",
                    rel_start,
                    src_len,
                );
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node: Arc::new(SemanticNode::new(
                        src_len,
                        SemanticKind::Malformed {
                            label: "\\skew".into(),
                        },
                    )),
                });
            };
            let mu_raw: String = mu_toks.iter().map(CstToken::as_str).collect();
            let mu_trimmed = mu_raw.trim();
            let mu_dim = parse_dim_str(&format!("{mu_trimmed}mu")).unwrap_or_else(|| {
                ctx.issue(
                    "bad-dimen",
                    format!("invalid \\skew amount '{mu_trimmed}'"),
                    rel_start,
                    after_mu.max(cmd_end).saturating_sub(rel_start),
                );
                SemDim::ZERO
            });
            let neg_mu_dim = SemDim {
                value: -mu_dim.value,
                unit: mu_dim.unit,
            };

            let Some((acc_toks, after_acc)) = read_raw_token_group(stream) else {
                let cur_len = after_mu.max(cmd_end).saturating_sub(rel_start);
                ctx.issue(
                    "missing-arg",
                    "missing accent command for \\skew",
                    rel_start,
                    cur_len,
                );
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: cur_len,
                    node: Arc::new(SemanticNode::new(
                        cur_len,
                        SemanticKind::Malformed {
                            label: "\\skew".into(),
                        },
                    )),
                });
            };

            let non_ws_acc: Vec<&CstToken> = acc_toks
                .iter()
                .filter(|t| !matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
                .collect();
            let mut direct_accents: Option<Vec<(char, bool)>> =
                (!non_ws_acc.is_empty()).then(Vec::new);
            if let Some(ref mut acc_vec) = direct_accents {
                for &t in &non_ws_acc {
                    if t.kind() == TokenKind::ControlWord {
                        let (cs, _) = split_control_word_name(t.as_str());
                        if let Some(pair) = lookup_accent_any(cs) {
                            acc_vec.push(pair);
                            continue;
                        }
                    }
                    direct_accents = None;
                    break;
                }
            }

            if let Some(acc_chain) = direct_accents {
                let arg3 = read_field_arg(stream, mode, ctx, after_acc.max(cmd_end));
                let end_rel = arg3
                    .rel_src_start
                    .saturating_add(arg3.src_len)
                    .max(after_acc)
                    .max(cmd_end);
                let total_len = end_rel.saturating_sub(rel_start);
                let arg3_rel = arg3.rel_src_start.saturating_sub(rel_start);

                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
                let pos_kern = SemanticItem {
                    rel_src_start: arg3.src_len,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(mu_dim))),
                };
                let skewed_base = Arc::new(SemanticNode::new(
                    arg3.src_len,
                    SemanticKind::Row {
                        items: Arc::from([
                            SemanticItem {
                                rel_src_start: 0,
                                src_len: arg3.src_len,
                                node: arg3.node,
                            },
                            pos_kern,
                        ]),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                ));

                let cur_len = arg3_rel.saturating_add(arg3.src_len);
                let mut cur_item = SemanticItem {
                    rel_src_start: arg3_rel,
                    src_len: arg3.src_len,
                    node: skewed_base,
                };
                for &(acc_ch, wide) in acc_chain.iter().rev() {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    let wrapped = Arc::new(SemanticNode::new(
                        cur_len,
                        SemanticKind::Accent {
                            accent_ch: acc_ch,
                            wide,
                            body: cur_item,
                        },
                    ));
                    cur_item = SemanticItem {
                        rel_src_start: 0,
                        src_len: cur_len,
                        node: wrapped,
                    };
                }

                let neg_kern = SemanticItem {
                    rel_src_start: total_len,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(neg_mu_dim))),
                };
                return Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Row {
                            items: Arc::from([cur_item, neg_kern]),
                            is_brace_scope: true,
                            edit_zone: true,
                        },
                    )),
                });
            }

            // Fallback when `#2` is a general macro / box command (e.g. `\overline` or user macro):
            let Some((arg3_toks, after_arg3)) = read_raw_token_group(stream) else {
                let cur_len = after_acc.max(cmd_end).saturating_sub(rel_start);
                ctx.issue(
                    "missing-arg",
                    "missing base argument for \\skew",
                    rel_start,
                    cur_len,
                );
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: cur_len,
                    node: Arc::new(SemanticNode::new(
                        cur_len,
                        SemanticKind::Malformed {
                            label: "\\skew".into(),
                        },
                    )),
                });
            };
            let end_rel = after_arg3.max(after_acc).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let acc_src: String = acc_toks.iter().map(CstToken::as_str).collect();
            let arg3_src: String = arg3_toks.iter().map(CstToken::as_str).collect();
            let syn_tex = format!(
                "{{{{{acc_src}{{{arg3_src}\\mkern{mu_trimmed}mu}}\\mkern-{mu_trimmed}mu}}{{}}}}"
            );
            Some(lower_inline_macro_tex(
                &syn_tex, rel_start, total_len, mode, ctx,
            ))
        }
        "unit" | "units" => {
            let val_opt = read_optional_bracket_math_arg(stream, mode, ctx);
            let rm_mode = ScopeMode {
                in_text: false,
                font: FontChoice::Roman,
                bold_mode: false,
            };
            let u_body = read_field_arg(stream, rm_mode, ctx, cmd_end);
            let end_rel = u_body
                .rel_src_start
                .saturating_add(u_body.src_len)
                .max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let rebased_unit = SemanticItem {
                rel_src_start: u_body.rel_src_start.saturating_sub(rel_start),
                src_len: u_body.src_len,
                node: u_body.node,
            };
            if let Some(val_it) = val_opt.filter(|v| !is_empty_or_placeholder(&v.node)) {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                let thin = SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::Kern(SemDim::math_mu(em_ratio(ONE_EM, 3, 18))),
                    )),
                };
                return Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Row {
                            items: Arc::from([
                                SemanticItem {
                                    rel_src_start: val_it.rel_src_start.saturating_sub(rel_start),
                                    src_len: val_it.src_len,
                                    node: val_it.node,
                                },
                                thin,
                                rebased_unit,
                            ]),
                            is_brace_scope: true,
                            edit_zone: true,
                        },
                    )),
                });
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([rebased_unit]),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                )),
            })
        }
        "vdotswithin" | "shortvdotswithin" => {
            consume_optional_star(stream);
            let sym = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = sym.rel_src_start.saturating_add(sym.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let vdots = make_symbol_item(
                '\u{22EE}',
                SemAtomClass::Ord,
                SymKind::Fixed,
                0,
                0,
                mode,
                ctx,
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            let hph = SemanticItem {
                rel_src_start: sym.rel_src_start.saturating_sub(rel_start),
                src_len: sym.src_len,
                node: Arc::new(SemanticNode::new(
                    sym.src_len,
                    SemanticKind::Phantom {
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: sym.src_len,
                            node: sym.node,
                        },
                        keep_w: true,
                        keep_v: false,
                    },
                )),
            };
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::CenterOver {
                        base: hph,
                        over: vdots,
                        class: SemAtomClass::Ord,
                    },
                )),
            })
        }
        "MoveEqLeft" => {
            let factor = read_optional_bracket_str(stream)
                .and_then(|(s, _)| s.trim().parse::<f32>().ok())
                .unwrap_or(2.0);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Kern(SemDim::font_em(em_from_f32(factor))),
                )),
            })
        }
        "Aboxed" => {
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Inherit,
                        border_ink: PaintToken::Inherit,
                        border_thickness: SemDim::fixed_em(em_ratio(ONE_PT, 2, 5)),
                        border_dashed: false,
                        border_sides: 0x0F,
                        padding: SemDim::fixed_em(3 * ONE_PT),
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: SemAtomClass::Ord,
                    },
                )),
            })
        }
        "ArrowBetweenLines" => {
            let starred = consume_optional_star(stream);
            if let Some(sym) = read_optional_bracket_math_arg(stream, mode, ctx) {
                let total_len = sym
                    .rel_src_start
                    .saturating_add(sym.src_len)
                    .max(cmd_end)
                    .saturating_sub(rel_start);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                let quad = SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::Kern(SemDim::font_em(ONE_EM)),
                    )),
                };
                let rebased_sym = SemanticItem {
                    rel_src_start: sym.rel_src_start.saturating_sub(rel_start),
                    src_len: sym.src_len,
                    node: sym.node,
                };
                let row_items = if starred {
                    [quad, rebased_sym]
                } else {
                    [rebased_sym, quad]
                };
                return Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Row {
                            items: Arc::from(row_items),
                            is_brace_scope: false,
                            edit_zone: true,
                        },
                    )),
                });
            }
            let sym = make_symbol_item(
                '\u{21D5}',
                SemAtomClass::Rel,
                SymKind::Fixed,
                0,
                src_len,
                mode,
                ctx,
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            let quad = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Kern(SemDim::font_em(ONE_EM)),
                )),
            };
            let row_items = if starred { [quad, sym] } else { [sym, quad] };
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Row {
                        items: Arc::from(row_items),
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            })
        }
        "eqref" | "ref" | "refeq" => {
            let (lbl, end_rel) = read_braced_str(stream).unwrap_or_default();
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let shown = if name == "eqref" {
                format!("({})", lbl.trim())
            } else {
                lbl.trim().to_owned()
            };
            let tmode = ScopeMode {
                in_text: true,
                font: FontChoice::Roman,
                bold_mode: false,
            };
            let chars: Vec<SemanticItem> = shown
                .chars()
                .map(|c| make_text_char_item(c, 0, total_len, tmode, ctx))
                .collect();
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: chars.into(),
                        is_brace_scope: true,
                        edit_zone: false,
                    },
                )),
            })
        }
        "mathtip" | "texttip" => {
            let body = read_field_arg(stream, mode, ctx, cmd_end);
            let (_, end_tip) = read_braced_str(stream).unwrap_or_default();
            let total_len = end_tip
                .max(body.rel_src_start.saturating_add(body.src_len))
                .max(cmd_end)
                .saturating_sub(rel_start);
            let cls = infer_semantic_class(&body.node);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::ClassOverride {
                        class: cls,
                        body: SemanticItem {
                            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                            src_len: body.src_len,
                            node: body.node,
                        },
                    },
                )),
            })
        }
        "toggle" => {
            let mut first_state: Option<SemanticItem> = None;
            let mut cur_end = cmd_end;
            loop {
                stream.skip_ws_and_comments();
                let Some(peeked) = stream.peek() else {
                    ctx.issue(
                        "missing-endtoggle",
                        "expected \\endtoggle after \\toggle",
                        rel_start,
                        src_len,
                    );
                    break;
                };
                if peeked.as_token().is_some_and(|t| {
                    t.kind() == TokenKind::ControlWord
                        && t.as_str().trim_start_matches('\\').trim() == "endtoggle"
                }) {
                    let consumed = stream.next().unwrap();
                    cur_end = cur_end.max(consumed.rel_start().saturating_add(consumed.src_len()));
                    break;
                }
                let state = ctx.with_local_group(|ctx| read_field_arg(stream, mode, ctx, cur_end));
                cur_end = cur_end.max(state.rel_src_start.saturating_add(state.src_len));
                if first_state.is_none() {
                    first_state = Some(state);
                }
            }
            let total_len = cur_end.max(cmd_end).saturating_sub(rel_start);
            if let Some(first) = first_state {
                let cls = infer_semantic_class(&first.node);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::ClassOverride {
                            class: cls,
                            body: SemanticItem {
                                rel_src_start: first.rel_src_start.saturating_sub(rel_start),
                                src_len: first.src_len,
                                node: first.node,
                            },
                        },
                    )),
                });
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from(&[][..]),
                        is_brace_scope: true,
                        edit_zone: false,
                    },
                )),
            })
        }
        "endtoggle" => {
            ctx.issue(
                "stray-endtoggle",
                "unexpected \\endtoggle without matching \\toggle",
                rel_start,
                src_len,
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Malformed {
                        label: "\\endtoggle".into(),
                    },
                )),
            })
        }
        "unicode" => lower_unicode_command(rel_start, cmd_end, stream, mode, ctx),
        "U" => lower_raw_unicode_command(rel_start, cmd_end, stream, mode, ctx),
        "char" => lower_char_command(rel_start, cmd_end, stream, mode, ctx),
        _ => None,
    }
}

/// Source-span remapper for synthetic CST wrappers (`\substack{...}`, plain-TeX `\matrix{...}`,
/// and `\newenvironment` expansions).
#[derive(Copy, Clone, Debug)]
pub(super) struct SynSpanMap {
    pub(super) outer_len: u32,
    /// `(syn_body_start, syn_body_len, orig_body_rel_start)` when the synthetic string wraps
    /// a verbatim substring of the original CST scope.
    pub(super) inner_1to1: Option<(u32, u32, u32)>,
}

impl SynSpanMap {
    fn map_span(
        self,
        syn_start: u32,
        syn_len: u32,
        parent_orig_start: u32,
        parent_orig_len: u32,
    ) -> (u32, u32) {
        let parent_orig_end = parent_orig_start.saturating_add(parent_orig_len);
        if let Some((sb_start, sb_len, ob_start)) = self.inner_1to1 {
            let sb_end = sb_start.saturating_add(sb_len);
            if syn_start >= sb_start && syn_start.saturating_add(syn_len) <= sb_end {
                let raw_start = ob_start.saturating_add(syn_start - sb_start);
                let c_start = raw_start.clamp(parent_orig_start, parent_orig_end);
                let c_end = raw_start
                    .saturating_add(syn_len)
                    .clamp(c_start, parent_orig_end);
                return (c_start, c_end - c_start);
            }
        }
        if syn_len == 0 {
            (parent_orig_start, 0)
        } else {
            (parent_orig_start, parent_orig_len)
        }
    }
}

pub(super) fn merge_synthetic_scope_deps(
    ctx: &mut LowerCtx<'_, '_>,
    sub_out: &ScopeOut,
    base_rel_start: u32,
    span_map: SynSpanMap,
) {
    ctx.max_abs_depth = ctx.max_abs_depth.max(
        ctx.depth
            .saturating_add(1)
            .saturating_add(sub_out.max_rel_depth),
    );
    ctx.read_set
        .extend_outer(&sub_out.read_set, &ctx.local_delta);
    if sub_out.global_delta.has_entries() {
        ctx.local_delta.merge_from(&sub_out.global_delta);
        ctx.global_delta.merge_from(&sub_out.global_delta);
    }
    for iss in sub_out.issues.iter() {
        let (m_start, m_len) =
            span_map.map_span(iss.utf8_offset, iss.src_len, 0, span_map.outer_len);
        ctx.issue(
            iss.code,
            iss.reason.clone(),
            base_rel_start.saturating_add(m_start),
            m_len,
        );
    }
}

fn lower_synthetic_env_command(
    prefix: &str,
    suffix: &str,
    rel_start: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let (body_str, end_rel, inner_start_opt) =
        read_braced_str_with_inner_start(stream).unwrap_or_default();
    let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
    let prefix_len = prefix.len() as u32;
    let body_len = body_str.len() as u32;
    let env_src = format!("{prefix}{body_str}{suffix}");
    let (sub_cst, _) = parse_cst(&env_src);
    let sub_out = lower_scope_cached(
        &sub_cst,
        0,
        mode,
        ctx.env,
        ctx.cache,
        ctx.counts,
        ctx.budget,
        ctx.depth + 1,
        true,
    );
    let inner_1to1 = inner_start_opt.and_then(|istart| {
        let orig_rel = istart.saturating_sub(rel_start);
        (orig_rel.saturating_add(body_len) <= total_len).then_some((prefix_len, body_len, orig_rel))
    });
    let span_map = SynSpanMap {
        outer_len: total_len,
        inner_1to1,
    };
    merge_synthetic_scope_deps(ctx, &sub_out, rel_start, span_map);
    let remapped = remap_synthetic_node(&sub_out.node, 0, 0, total_len, span_map);
    SemanticItem {
        rel_src_start: rel_start,
        src_len: total_len,
        node: remapped,
    }
}

type RemapMemo =
    std::cell::RefCell<std::collections::HashMap<(usize, u32, u32, u32), Arc<SemanticNode>>>;

fn remap_item(
    it: &SemanticItem,
    parent_syn_abs: u32,
    parent_orig_start: u32,
    parent_orig_len: u32,
    map: SynSpanMap,
    memo: &RemapMemo,
) -> SemanticItem {
    let syn_start = parent_syn_abs.saturating_add(it.rel_src_start);
    let (my_orig_start, my_orig_len) =
        map.map_span(syn_start, it.src_len, parent_orig_start, parent_orig_len);
    SemanticItem {
        rel_src_start: my_orig_start.saturating_sub(parent_orig_start),
        src_len: my_orig_len,
        node: remap_synthetic_node_memo(&it.node, syn_start, my_orig_start, my_orig_len, map, memo),
    }
}

pub(super) fn remap_synthetic_node(
    node: &Arc<SemanticNode>,
    syn_abs: u32,
    orig_start: u32,
    orig_len: u32,
    map: SynSpanMap,
) -> Arc<SemanticNode> {
    let memo: RemapMemo = std::cell::RefCell::new(std::collections::HashMap::new());
    remap_synthetic_node_memo(node, syn_abs, orig_start, orig_len, map, &memo)
}

fn remap_synthetic_node_memo(
    node: &Arc<SemanticNode>,
    syn_abs: u32,
    orig_start: u32,
    orig_len: u32,
    map: SynSpanMap,
    memo: &RemapMemo,
) -> Arc<SemanticNode> {
    let key = (
        Arc::as_ptr(node) as usize,
        if map.inner_1to1.is_some() { syn_abs } else { 0 },
        orig_start,
        orig_len,
    );
    if let Some(cached) = memo.borrow().get(&key).cloned() {
        return cached;
    }

    let r = |it: &SemanticItem| remap_item(it, syn_abs, orig_start, orig_len, map, memo);
    let ro = |opt: &Option<SemanticItem>| opt.as_ref().map(&r);

    let new_kind = match &node.kind {
        SemanticKind::Row {
            items,
            is_brace_scope,
            edit_zone,
        } => SemanticKind::Row {
            items: items.iter().map(&r).collect::<Vec<_>>().into(),
            is_brace_scope: *is_brace_scope,
            edit_zone: *edit_zone,
        },
        SemanticKind::OpAtom {
            large_ch,
            small_ch,
            label,
            body,
            limits,
        } => SemanticKind::OpAtom {
            large_ch: *large_ch,
            small_ch: *small_ch,
            label: label.clone(),
            body: ro(body),
            limits: *limits,
        },
        SemanticKind::Scripts {
            base,
            sup,
            sub,
            is_prescript,
        } => SemanticKind::Scripts {
            base: r(base),
            sup: ro(sup),
            sub: ro(sub),
            is_prescript: *is_prescript,
        },
        SemanticKind::SideSet {
            left_sup,
            left_sub,
            right_sup,
            right_sub,
            op,
        } => SemanticKind::SideSet {
            left_sup: ro(left_sup),
            left_sub: ro(left_sub),
            right_sup: ro(right_sup),
            right_sub: ro(right_sub),
            op: r(op),
        },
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
        } => SemanticKind::Frac {
            num: r(num),
            den: r(den),
            rule_thickness: *rule_thickness,
            forced_style: *forced_style,
            size_factor: *size_factor,
            frac_ink: *frac_ink,
            open_delim: *open_delim,
            close_delim: *close_delim,
            num_align: *num_align,
            den_align: *den_align,
            nice: *nice,
        },
        SemanticKind::Radical { deg, body } => SemanticKind::Radical {
            deg: ro(deg),
            body: r(body),
        },
        SemanticKind::DelimGroup {
            open_delim,
            open_span,
            segments,
            middles,
            close_delim,
            close_span,
        } => {
            let map_rel = |(s_rel, s_len): (u32, u32)| {
                let s_syn = syn_abs.saturating_add(s_rel);
                let (so, sl) = map.map_span(s_syn, s_len, orig_start, orig_len);
                (so.saturating_sub(orig_start), sl)
            };
            let new_mids: Vec<(Option<char>, u32, u32)> = middles
                .iter()
                .map(|&(ch, m_rel, m_len)| {
                    let (mr, ml) = map_rel((m_rel, m_len));
                    (ch, mr, ml)
                })
                .collect();
            SemanticKind::DelimGroup {
                open_delim: *open_delim,
                open_span: map_rel(*open_span),
                segments: segments.iter().map(&r).collect::<Vec<_>>().into(),
                middles: new_mids.into(),
                close_delim: *close_delim,
                close_span: map_rel(*close_span),
            }
        }
        SemanticKind::Accent {
            accent_ch,
            wide,
            body,
        } => SemanticKind::Accent {
            accent_ch: *accent_ch,
            wide: *wide,
            body: r(body),
        },
        SemanticKind::BarLine { over, body } => SemanticKind::BarLine {
            over: *over,
            body: r(body),
        },
        SemanticKind::HorizBrace {
            ch,
            over,
            is_square_bracket,
            limits,
            rule_thickness,
            arm_len,
            body,
        } => SemanticKind::HorizBrace {
            ch: *ch,
            over: *over,
            is_square_bracket: *is_square_bracket,
            limits: *limits,
            rule_thickness: *rule_thickness,
            arm_len: *arm_len,
            body: r(body),
        },
        SemanticKind::Stack {
            base,
            over,
            under,
            class,
        } => SemanticKind::Stack {
            base: r(base),
            over: ro(over),
            under: ro(under),
            class: *class,
        },
        SemanticKind::ExtArrow {
            arrow_ch,
            over,
            under,
            min_width_em,
        } => SemanticKind::ExtArrow {
            arrow_ch: *arrow_ch,
            over: ro(over),
            under: ro(under),
            min_width_em: *min_width_em,
        },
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
        } => SemanticKind::Boxed {
            body: r(body),
            ink: *ink,
            surface: *surface,
            border_ink: *border_ink,
            border_thickness: *border_thickness,
            border_dashed: *border_dashed,
            border_sides: *border_sides,
            padding: *padding,
            width_override: *width_override,
            placement: *placement,
            class: *class,
        },
        SemanticKind::Phantom {
            body,
            keep_w,
            keep_v,
        } => SemanticKind::Phantom {
            body: r(body),
            keep_w: *keep_w,
            keep_v: *keep_v,
        },
        SemanticKind::Smash {
            body,
            zero_ascent,
            zero_descent,
        } => SemanticKind::Smash {
            body: r(body),
            zero_ascent: *zero_ascent,
            zero_descent: *zero_descent,
        },
        SemanticKind::Lap { align, body } => SemanticKind::Lap {
            align: *align,
            body: r(body),
        },
        SemanticKind::Shift { du, dv, body } => SemanticKind::Shift {
            du: *du,
            dv: *dv,
            body: r(body),
        },
        SemanticKind::VBox {
            body,
            anchor,
            width,
            is_text_par,
        } => SemanticKind::VBox {
            body: r(body),
            anchor: *anchor,
            width: *width,
            is_text_par: *is_text_par,
        },
        SemanticKind::LineBreak => SemanticKind::LineBreak,
        SemanticKind::WordSpace { breakable } => SemanticKind::WordSpace {
            breakable: *breakable,
        },
        SemanticKind::Strike {
            dir_mask,
            body,
            tip,
            stroke_thickness,
            stroke_ink,
            surface,
            padding,
            class,
        } => SemanticKind::Strike {
            dir_mask: *dir_mask,
            body: r(body),
            tip: ro(tip),
            stroke_thickness: *stroke_thickness,
            stroke_ink: *stroke_ink,
            surface: *surface,
            padding: *padding,
            class: *class,
        },
        SemanticKind::ClassOverride { class, body } => SemanticKind::ClassOverride {
            class: *class,
            body: r(body),
        },
        SemanticKind::MathChoice { choices } => SemanticKind::MathChoice {
            choices: Box::new([
                r(&choices[0]),
                r(&choices[1]),
                r(&choices[2]),
                r(&choices[3]),
            ]),
        },
        SemanticKind::CenterOver { base, over, class } => SemanticKind::CenterOver {
            base: r(base),
            over: r(over),
            class: *class,
        },
        SemanticKind::Table(spec) => {
            let new_rows: Vec<TableRow> = spec
                .rows
                .iter()
                .map(|row| TableRow {
                    cells: row.cells.iter().map(&r).collect::<Vec<_>>().into(),
                    extra_space: row.extra_space,
                    row_surface: row.row_surface,
                    cell_surfaces: Arc::clone(&row.cell_surfaces),
                    col0_placement: row.col0_placement,
                })
                .collect();
            let new_slots = spec.array_slots.as_ref().map(|slots| {
                slots
                    .iter()
                    .map(|slot| match slot {
                        crate::semantic::TableSlot::UserCol { .. } => slot.clone(),
                        crate::semantic::TableSlot::ExtraCol {
                            min_user_cols,
                            item,
                            left_pad_em,
                            right_pad_em,
                        } => crate::semantic::TableSlot::ExtraCol {
                            min_user_cols: *min_user_cols,
                            item: item.as_ref().map(&r),
                            left_pad_em: *left_pad_em,
                            right_pad_em: *right_pad_em,
                        },
                    })
                    .collect::<Vec<_>>()
                    .into()
            });
            SemanticKind::Table(Box::new(TableSpec {
                rows: new_rows.into(),
                array_slots: new_slots,
                ..(**spec).clone()
            }))
        }
        leaf @ (SemanticKind::Sym { .. }
        | SemanticKind::FixedDelim { .. }
        | SemanticKind::StyleChange { .. }
        | SemanticKind::Kern(_)
        | SemanticKind::Rule { .. }
        | SemanticKind::XMathStrut { .. }
        | SemanticKind::Placeholder
        | SemanticKind::Malformed { .. }) => {
            if node.src_len == orig_len {
                return Arc::clone(node);
            }
            leaf.clone()
        }
    };

    let built = Arc::new(SemanticNode::new(orig_len, new_kind));
    memo.borrow_mut().insert(key, Arc::clone(&built));
    built
}

fn find_first_scripts_in_node(
    mut cur: &SemanticNode,
    mut acc_off: u32,
) -> Option<(&Option<SemanticItem>, &Option<SemanticItem>, u32)> {
    loop {
        match &cur.kind {
            SemanticKind::Scripts { sup, sub, .. } => return Some((sup, sub, acc_off)),
            SemanticKind::Boxed { body, .. } => {
                acc_off = acc_off.saturating_add(body.rel_src_start);
                cur = &body.node;
            }
            SemanticKind::Row { items, .. } => {
                if items.len() == 1 {
                    acc_off = acc_off.saturating_add(items[0].rel_src_start);
                    cur = &items[0].node;
                    continue;
                }
                for it in items.iter() {
                    if let Some(found) = find_first_scripts_in_node(
                        &it.node,
                        acc_off.saturating_add(it.rel_src_start),
                    ) {
                        return Some(found);
                    }
                }
                return None;
            }
            _ => return None,
        }
    }
}

fn read_sideset_scripts(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    base_rel: u32,
) -> (Option<SemanticItem>, Option<SemanticItem>) {
    let Some(grp) = read_math_arg(stream, mode, ctx, base_rel) else {
        return (None, None);
    };
    let grp_rel = grp.rel_src_start.saturating_sub(base_rel);
    if let Some((sup, sub, extra)) = find_first_scripts_in_node(&grp.node, 0) {
        let shift = |opt: &Option<SemanticItem>| {
            opt.as_ref().map(|s| SemanticItem {
                rel_src_start: grp_rel
                    .saturating_add(extra)
                    .saturating_add(s.rel_src_start),
                src_len: s.src_len,
                node: Arc::clone(&s.node),
            })
        };
        return (shift(sup), shift(sub));
    }
    (None, None)
}

type BraketSegSlice = (usize, usize, u32, u32);
type BraketMidSlice = (Option<char>, u32, u32);

fn split_braket_cst_elements(
    elems: &[CstElement],
    allow_double: bool,
) -> (Vec<BraketSegSlice>, Vec<BraketMidSlice>) {
    let mut segs: Vec<BraketSegSlice> = Vec::new();
    let mut mids: Vec<BraketMidSlice> = Vec::new();
    let mut seg_start_idx = 0usize;
    let mut seg_start_byte = 0u32;
    let mut cur_byte = 0u32;
    let mut lr_depth = 0usize;
    let mut idx = 0usize;

    while idx < elems.len() {
        let el = &elems[idx];
        let el_len = el.text_len();

        if let Some(tok) = el.as_token() {
            if tok.kind() == TokenKind::ControlWord {
                let (cw, _) = split_control_word_name(tok.as_str());
                if cw == "left" {
                    lr_depth += 1;
                } else if cw == "right" {
                    lr_depth = lr_depth.saturating_sub(1);
                }
                if matches!(
                    cw,
                    "left"
                        | "right"
                        | "middle"
                        | "big"
                        | "Big"
                        | "bigg"
                        | "Bigg"
                        | "bigl"
                        | "Bigl"
                        | "biggl"
                        | "Biggl"
                        | "bigr"
                        | "Bigr"
                        | "biggr"
                        | "Biggr"
                        | "bigm"
                        | "Bigm"
                        | "biggm"
                        | "Biggm"
                ) {
                    cur_byte = cur_byte.saturating_add(el_len);
                    idx += 1;
                    while idx < elems.len()
                        && elems[idx].as_token().is_some_and(|t| {
                            matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment)
                        })
                    {
                        cur_byte = cur_byte.saturating_add(elems[idx].text_len());
                        idx += 1;
                    }
                    if idx < elems.len() {
                        cur_byte = cur_byte.saturating_add(elems[idx].text_len());
                        idx += 1;
                    }
                    continue;
                }
            }

            if lr_depth == 0 {
                if allow_double && tok.kind() == TokenKind::ControlChar && tok.as_str() == "\\|" {
                    segs.push((
                        seg_start_idx,
                        idx,
                        seg_start_byte,
                        cur_byte.saturating_sub(seg_start_byte),
                    ));
                    mids.push((Some('\u{2016}'), cur_byte, el_len));
                    cur_byte = cur_byte.saturating_add(el_len);
                    idx += 1;
                    seg_start_idx = idx;
                    seg_start_byte = cur_byte;
                    continue;
                }
                if tok.as_str() == "|" {
                    if allow_double {
                        let mut look = idx + 1;
                        while look < elems.len()
                            && elems[look].as_token().is_some_and(|t| {
                                matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment)
                            })
                        {
                            look += 1;
                        }
                        if look < elems.len()
                            && elems[look].as_token().is_some_and(|t| t.as_str() == "|")
                        {
                            let sep_len: u32 =
                                elems[idx..=look].iter().map(CstElement::text_len).sum();
                            segs.push((
                                seg_start_idx,
                                idx,
                                seg_start_byte,
                                cur_byte.saturating_sub(seg_start_byte),
                            ));
                            mids.push((Some('\u{2016}'), cur_byte, sep_len));
                            cur_byte = cur_byte.saturating_add(sep_len);
                            idx = look + 1;
                            seg_start_idx = idx;
                            seg_start_byte = cur_byte;
                            continue;
                        }
                    }
                    segs.push((
                        seg_start_idx,
                        idx,
                        seg_start_byte,
                        cur_byte.saturating_sub(seg_start_byte),
                    ));
                    mids.push((Some('|'), cur_byte, el_len));
                    cur_byte = cur_byte.saturating_add(el_len);
                    idx += 1;
                    seg_start_idx = idx;
                    seg_start_byte = cur_byte;
                    continue;
                }
            }
        }

        cur_byte = cur_byte.saturating_add(el_len);
        idx += 1;
    }

    segs.push((
        seg_start_idx,
        elems.len(),
        seg_start_byte,
        cur_byte.saturating_sub(seg_start_byte),
    ));
    (segs, mids)
}

fn wrap_as_ord_box(
    node: Arc<SemanticNode>,
    rel_src_start: u32,
    src_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    if matches!(
        &node.kind,
        SemanticKind::Row {
            is_brace_scope: true,
            ..
        }
    ) {
        return SemanticItem {
            rel_src_start,
            src_len,
            node,
        };
    }
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Row {
                items: Arc::from([SemanticItem {
                    rel_src_start: 0,
                    src_len,
                    node,
                }]),
                is_brace_scope: true,
                edit_zone: false,
            },
        )),
    }
}

fn cst_brace_may_set_hsize(node: &crate::cst::CstNode, env: &crate::semantic::MacroEnv) -> bool {
    let mut stack: Vec<&crate::cst::CstNode> = vec![node];
    while let Some(cur) = stack.pop() {
        for el in cur.children.iter() {
            match el {
                CstElement::Token(t) if t.kind() == TokenKind::ControlWord => {
                    let (cs, frozen) = split_control_word_name(t.as_str());
                    if cs == "hsize" || (!frozen && env.lookup_macro(cs).is_some()) {
                        return true;
                    }
                }
                CstElement::Node(sub) if sub.kind != NodeKind::EnvScope => {
                    stack.push(sub);
                }
                _ => {}
            }
        }
    }
    false
}

fn decode_hsize_macro(mac: &MacroDef) -> Option<SemDim> {
    let s: String = mac.body.iter().map(CstToken::as_str).collect();
    let (val_s, unit_s) = s.trim().split_once(':')?;
    let value = val_s.trim().parse::<i32>().ok()?;
    let unit = match unit_s.trim() {
        "0" => DimUnit::FontEm,
        "1" => DimUnit::MathMu,
        "2" => DimUnit::FixedEm,
        _ => return None,
    };
    Some(SemDim { value, unit })
}

fn is_nonneg_dec_num(s: &str) -> bool {
    if let Some(frac) = s.strip_prefix('.') {
        !frac.is_empty() && frac.bytes().all(|b| b.is_ascii_digit())
    } else {
        let (int_p, frac_p) = s.split_once('.').unwrap_or((s, ""));
        !int_p.is_empty()
            && int_p.bytes().all(|b| b.is_ascii_digit())
            && !frac_p.contains('.')
            && frac_p.bytes().all(|b| b.is_ascii_digit())
    }
}

fn is_unicode_hd_spec(compact: &str) -> bool {
    let Some((a, b)) = compact.split_once(',') else {
        return false;
    };
    !b.contains(',') && is_nonneg_dec_num(a) && is_nonneg_dec_num(b)
}

fn make_malformed_cmd_item(
    label: &str,
    rel_start: u32,
    total_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Malformed {
                label: label.to_owned(),
            },
        )),
    }
}

fn lower_unicode_command(
    rel_start: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    let mut font = String::new();
    let mut opt_end = cmd_end;
    if let Some((hd, e1)) = read_optional_bracket_str(stream) {
        opt_end = opt_end.max(e1);
        let compact: String = hd.chars().filter(|&c| c != ' ').collect();
        if is_unicode_hd_spec(&compact) {
            if let Some((f2, e2)) = read_optional_bracket_str(stream) {
                font = f2;
                opt_end = opt_end.max(e2);
            }
        } else {
            font = hd;
        }
    }
    if font.contains(';') {
        let total_len = opt_end.saturating_sub(rel_start);
        ctx.issue(
            "bad-font",
            "Font name for \\unicode can't contain semicolons",
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item(
            "\\unicode",
            rel_start,
            total_len,
            ctx,
        ));
    }
    let Some((raw_arg, end_rel)) = read_braced_str(stream) else {
        let total_len = opt_end.saturating_sub(rel_start);
        ctx.issue(
            "missing-arg",
            "Missing argument for \\unicode",
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item(
            "\\unicode",
            rel_start,
            total_len,
            ctx,
        ));
    };
    let total_len = end_rel.max(opt_end).saturating_sub(rel_start);
    let arg = raw_arg.trim();
    let code = if let Some(hex) = arg.strip_prefix("0x").or_else(|| arg.strip_prefix('x')) {
        (!hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| u32::from_str_radix(hex, 16).ok())
            .flatten()
    } else if !arg.is_empty() && arg.bytes().all(|b| b.is_ascii_digit()) {
        arg.parse::<u32>().ok()
    } else {
        None
    };
    let Some(c) = code else {
        ctx.issue(
            "bad-unicode",
            "Argument to \\unicode must be a number",
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item(
            "\\unicode",
            rel_start,
            total_len,
            ctx,
        ));
    };
    let ch = char::from_u32(c).unwrap_or('\u{FFFD}');
    let text_mode = ScopeMode {
        in_text: true,
        font: if mode.font == FontChoice::DefaultMath {
            FontChoice::Roman
        } else {
            mode.font
        },
        bold_mode: mode.bold_mode,
    };
    Some(make_text_char_item(
        ch, rel_start, total_len, text_mode, ctx,
    ))
}

fn lower_raw_unicode_command(
    rel_start: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    let Some((raw_arg, end_rel)) = read_braced_str(stream) else {
        let total_len = cmd_end.saturating_sub(rel_start);
        ctx.issue(
            "missing-arg",
            "Missing argument for \\U",
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item("\\U", rel_start, total_len, ctx));
    };
    let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
    let hex = raw_arg.trim();
    if !(1..=6).contains(&hex.len()) || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F'))
    {
        ctx.issue(
            "bad-unicode",
            "Argument to \\U must a hexadecimal number with 1 to 6 digits",
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item("\\U", rel_start, total_len, ctx));
    }
    let ch = u32::from_str_radix(hex, 16)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or('\u{FFFD}');
    if mode.in_text {
        Some(make_text_char_item(ch, rel_start, total_len, mode, ctx))
    } else {
        Some(make_math_char_item(ch, rel_start, total_len, mode, ctx))
    }
}

fn lower_char_command(
    rel_start: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    stream.skip_ws_and_comments();
    let mut end_rel = cmd_end;

    let consume_opt_space = |s: &mut TokenStream, e: &mut u32| {
        if s.peek()
            .and_then(StreamItem::as_token)
            .is_some_and(|t| t.kind() == TokenKind::Whitespace)
        {
            let sp = s.next().unwrap();
            *e = (*e).max(sp.rel_start().saturating_add(sp.src_len()));
        }
    };

    let scan_digits =
        |s: &mut TokenStream, e: &mut u32, max_len: usize, pred: fn(u8) -> bool| -> String {
            let mut buf = String::new();
            while buf.len() < max_len {
                let is_valid = s.peek().and_then(StreamItem::as_token).is_some_and(|t| {
                    t.kind() == TokenKind::CharTok
                        && t.as_str().len() == 1
                        && pred(t.as_str().as_bytes()[0])
                });
                if !is_valid {
                    break;
                }
                let consumed = s.next().unwrap();
                buf.push_str(consumed.as_token().unwrap().as_str());
                *e = (*e).max(consumed.rel_start().saturating_add(consumed.src_len()));
            }
            buf
        };

    let first_tok = stream.peek().and_then(StreamItem::as_token).cloned();
    let decoded: Option<char> = match first_tok {
        Some(ref t)
            if (t.kind() == TokenKind::PrimeMark || t.kind() == TokenKind::CharTok)
                && t.as_str().starts_with('\'') =>
        {
            if t.as_str() != "'" {
                // Multiple consecutive primes `''`: 0 octal digits immediately follow `'`.
                None
            } else {
                let lead = stream.next().unwrap();
                end_rel = end_rel.max(lead.rel_start().saturating_add(lead.src_len()));
                let digits = scan_digits(stream, &mut end_rel, 7, |b| matches!(b, b'0'..=b'7'));
                if digits.is_empty() {
                    None
                } else {
                    consume_opt_space(stream, &mut end_rel);
                    u32::from_str_radix(&digits, 8)
                        .ok()
                        .and_then(char::from_u32)
                }
            }
        }
        Some(ref t) if t.kind() == TokenKind::CharTok && t.as_str() == "\"" => {
            let lead = stream.next().unwrap();
            end_rel = end_rel.max(lead.rel_start().saturating_add(lead.src_len()));
            let digits = scan_digits(
                stream,
                &mut end_rel,
                6,
                |b| matches!(b, b'0'..=b'9' | b'A'..=b'F'),
            );
            if digits.is_empty() {
                None
            } else {
                consume_opt_space(stream, &mut end_rel);
                u32::from_str_radix(&digits, 16)
                    .ok()
                    .and_then(char::from_u32)
            }
        }
        Some(ref t) if t.kind() == TokenKind::CharTok && t.as_str() == "`" => {
            let lead = stream.next().unwrap();
            end_rel = end_rel.max(lead.rel_start().saturating_add(lead.src_len()));
            match stream.peek() {
                None
                | Some(StreamItem::Cst {
                    elem: CstElement::Node(_),
                    ..
                }) => None,
                Some(_) => {
                    let next_it = stream.next().unwrap();
                    let next_tok = next_it.as_token().unwrap().clone();
                    end_rel = end_rel.max(next_it.rel_start().saturating_add(next_it.src_len()));
                    match next_tok.kind() {
                        TokenKind::ControlWord | TokenKind::ControlChar => {
                            let cs_name = next_tok
                                .as_str()
                                .strip_prefix('\\')
                                .unwrap_or(next_tok.as_str())
                                .trim_end();
                            let mut chars = cs_name.chars();
                            let first = chars.next();
                            if first.is_none() || chars.next().is_some() {
                                let total_len = end_rel.saturating_sub(rel_start);
                                ctx.issue(
                                    "bad-alpha",
                                    "Invalid alphanumeric constant for \\char",
                                    rel_start,
                                    total_len,
                                );
                                return Some(make_malformed_cmd_item(
                                    "\\char", rel_start, total_len, ctx,
                                ));
                            }
                            first
                        }
                        TokenKind::PrimeMark if next_tok.as_str().len() > 1 => {
                            let rem = &next_tok.as_str()[1..];
                            let rem_toks = lex_tokens(rem);
                            stream.push_expanded_tokens(
                                &rem_toks,
                                next_it.rel_start().saturating_add(1),
                                next_it.src_len().saturating_sub(1),
                            );
                            end_rel = cmd_end.max(next_it.rel_start().saturating_add(1));
                            Some('\'')
                        }
                        TokenKind::Whitespace => {
                            if next_tok.as_str().starts_with(['\n', '\r']) {
                                None
                            } else {
                                Some(' ')
                            }
                        }
                        _ => next_tok.as_str().chars().next(),
                    }
                }
            }
        }
        Some(ref t)
            if t.kind() == TokenKind::CharTok
                && t.as_str().len() == 1
                && t.as_str().as_bytes()[0].is_ascii_digit() =>
        {
            let digits = scan_digits(stream, &mut end_rel, 7, |b| b.is_ascii_digit());
            if digits.is_empty() {
                None
            } else {
                consume_opt_space(stream, &mut end_rel);
                digits.parse::<u32>().ok().and_then(char::from_u32)
            }
        }
        _ => None,
    };

    let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
    let Some(ch) = decoded else {
        ctx.issue(
            "missing-num",
            "Missing numeric constant for \\char",
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item("\\char", rel_start, total_len, ctx));
    };

    if mode.in_text {
        Some(make_text_char_item(ch, rel_start, total_len, mode, ctx))
    } else {
        Some(make_math_char_item(ch, rel_start, total_len, mode, ctx))
    }
}
