//! Built-in TeX / MathJax / `amsmath` command handlers, macro definition/expansion,
//! script attachment, and design-token `PaintToken` resolution.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{
    ColPlacement, DefPatPart, EmUnit, FontChoice, Hasher128, LowerCtx, MAX_EXPANSIONS, MAX_NESTING,
    MacroDef, MathLevel, ONE_EM, ONE_PT, PaintToken, PendingInfix, SLANT_CROSS, SLANT_DOWN,
    SLANT_UP, ScopeMode, ScopeOut, SemAtomClass, SemDim, SemLimits, SemanticItem, SemanticKind,
    SemanticNode, StopCond, StopReason, StreamItem, SymKind, ThemeSlot, TokenStream, UserEnvDef,
    Variant, accent_command, classify_char, collect_expanded_brace_group,
    collect_expanded_brace_substream, collect_expanded_cmd_substream, em_from_f32, em_ratio,
    is_empty_brace_row, large_operator, lower_scope_cached, lower_stream_until, negated,
    operator_name, space_command, style_char, symbol_command,
};
use crate::cst::{
    CstElement, CstToken, NodeKind, TokenKind, lex_tokens, parse_cst, parse_cst_tokens,
};
use crate::semantic::{DimUnit, TableRow, TableSpec, VertAnchor};
use crate::symbols::{AtomClass, Length, LengthUnit, Limits};

#[inline]
pub(super) fn split_control_word_name(raw: &str) -> (&str, bool) {
    let (name, frozen, _) = split_control_word_with_alias(raw);
    (name, frozen)
}

#[inline]
pub(super) fn split_control_word_with_alias(raw: &str) -> (&str, bool, Option<&str>) {
    let rest = raw.strip_prefix('\\').unwrap_or(raw);
    if let Some(prim) = rest.strip_prefix("@builtin@") {
        match prim.split_once('\x1F') {
            Some((target, alias)) => (target, true, Some(alias)),
            None => (prim, true, None),
        }
    } else {
        (rest, false, None)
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

fn extract_verb_body_and_prefix(span: &str) -> (&str, u32, bool) {
    let Some(mut after_verb) = span.strip_prefix("\\verb") else {
        return ("", 0, false);
    };
    let mut base_len = 5u32;
    let mut starred = false;
    if let Some(after_star) = after_verb.strip_prefix('*')
        && after_star
            .as_bytes()
            .first()
            .is_some_and(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
    {
        after_verb = after_star;
        base_len = 6;
        starred = true;
    }
    let mut chars = after_verb.chars();
    let Some(delim) = chars.next() else {
        return ("", span.len() as u32, starred);
    };
    let prefix_len = base_len + (delim.len_utf8() as u32);
    let body = chars.as_str();
    let body = body.strip_suffix(delim).unwrap_or(body);
    (body, prefix_len, starred)
}

pub(super) fn build_verb_text_run(
    raw_verb_span: &str,
    rel_start: u32,
    src_len: u32,
    is_expanded: bool,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let (text, prefix_len, starred) = extract_verb_body_and_prefix(raw_verb_span);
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
        let kind = if ch == ' ' || ch == '\u{00A0}' {
            if starred {
                SemanticKind::Sym {
                    raw_ch: '\u{2423}',
                    styled_ch: '\u{2423}',
                    font: FontChoice::Mono,
                    bold_mode: false,
                    in_text: true,
                    class: SemAtomClass::Ord,
                }
            } else {
                SemanticKind::WordSpace { breakable: false }
            }
        } else {
            SemanticKind::Sym {
                raw_ch: ch,
                styled_ch: crate::variants::styled(ch, Variant::Monospace),
                font: FontChoice::Mono,
                bold_mode: false,
                in_text: true,
                class: SemAtomClass::Ord,
            }
        };
        children.push(SemanticItem {
            rel_src_start: ch_rel,
            src_len: ch_len,
            node: Arc::new(SemanticNode::new(ch_len, kind)),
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
        let kind = if ch == ' ' || ch == '\u{00A0}' {
            SemanticKind::WordSpace { breakable: false }
        } else {
            SemanticKind::Sym {
                raw_ch: ch,
                styled_ch: crate::variants::styled(ch, Variant::Monospace),
                font: FontChoice::Mono,
                bold_mode: false,
                in_text: true,
                class: SemAtomClass::Ord,
            }
        };
        children.push(SemanticItem {
            rel_src_start: 0,
            src_len,
            node: Arc::new(SemanticNode::new(src_len, kind)),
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
// Text Mode Token Lowering (`\text{...}`, `$...$` inline math, `textmacros`)
// ============================================================================

fn textmacros_accent_char(cmd: &str) -> Option<char> {
    Some(match cmd {
        "'" | "\u{2019}" => '\u{00B4}',
        "`" | "\u{2018}" => '\u{0060}',
        "^" => '\u{005E}',
        "\"" => '\u{00A8}',
        "~" => '\u{007E}',
        "=" => '\u{00AF}',
        "." => '\u{02D9}',
        "u" => '\u{02D8}',
        "v" => '\u{02C7}',
        "H" => '\u{02DD}',
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn lower_text_token(
    tok: CstToken,
    rel_start: u32,
    src_len: u32,
    item_abs_start: u32,
    item_abs_end: u32,
    is_expanded: bool,
    stream: &mut TokenStream,
    mode: &mut ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    items: &mut Vec<SemanticItem>,
) {
    match tok.kind() {
        TokenKind::Comment => {}
        TokenKind::OpenBrace => {
            let mut sub_stream =
                collect_expanded_brace_substream(stream, src_len, item_abs_end, ctx.scope_abs_base);
            let saved_grp = ctx.enter_local_group();
            let saved_strict = ctx
                .strict
                .as_ref()
                .map(|s| (s.current_size_scale, s.operator_letters, s.is_inner));
            let (sub_items, _) =
                lower_stream_until(&mut sub_stream, *mode, ctx, StopCond::None).await;
            if let (Some((sz, op_l, is_in)), Some(s)) = (saved_strict, ctx.strict.as_deref_mut()) {
                s.current_size_scale = sz;
                s.operator_letters = op_l;
                s.is_inner = is_in;
            }
            ctx.exit_local_group(saved_grp);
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
            if ctx.is_strict() {
                ctx.strict_err_at(
                    "ExtraCloseMissingOpen",
                    "Extra close brace or missing open brace",
                    item_abs_end as usize,
                );
                return;
            }
            ctx.issue("stray-brace", "unexpected '}'", rel_start, src_len);
        }
        TokenKind::SuperMark | TokenKind::SubMark => {
            if ctx.is_strict() {
                ctx.strict_err_at(
                    "MathModeOnly",
                    format!("'{}' allowed only in math mode", tok.as_str()),
                    item_abs_end as usize,
                );
                return;
            }
            for ch in tok.as_str().chars() {
                items.push(make_text_char_item(ch, rel_start, src_len, *mode, ctx));
            }
        }
        TokenKind::CellSep | TokenKind::HashMark => {
            if ctx.is_strict() {
                ctx.strict_err_at(
                    "Misplaced",
                    format!("Misplaced '{}'", tok.as_str()),
                    item_abs_end as usize,
                );
                return;
            }
            for ch in tok.as_str().chars() {
                items.push(make_text_char_item(ch, rel_start, src_len, *mode, ctx));
            }
        }
        TokenKind::DollarMark => {
            let delim = tok.as_str();
            if ctx.is_strict() && delim == "$$" {
                // In `textmacros`, `$$` is an empty inline `$` + `$`.
                return;
            }
            let mut math_stream_items = Vec::new();
            let mut end_rel = rel_start.saturating_add(src_len);
            let mut brace_depth = 0usize;
            let mut closed = false;
            while let Some(next_it) = stream.next() {
                end_rel = next_it.rel_start().saturating_add(next_it.src_len());
                if let StreamItem::Cst {
                    elem: CstElement::Node(n),
                    rel_start: ns,
                    src_len: nl,
                } = &next_it
                    && n.kind == NodeKind::MalformedScope
                {
                    let mut flat = Vec::new();
                    flatten_elements_to_tokens(&[CstElement::Node(Arc::clone(n))], &mut flat);
                    stream.push_expanded_tokens(&flat, *ns, *nl);
                    continue;
                }
                if let Some(t) = next_it.as_token() {
                    match t.kind() {
                        TokenKind::OpenBrace => brace_depth += 1,
                        TokenKind::CloseBrace => {
                            if brace_depth == 0 && ctx.is_strict() {
                                ctx.strict_err_at(
                                    "ExtraCloseMissingOpen",
                                    "Extra close brace or missing open brace",
                                    stream.err_offset(ctx),
                                );
                                return;
                            }
                            brace_depth = brace_depth.saturating_sub(1);
                        }
                        TokenKind::DollarMark if brace_depth == 0 => {
                            if t.as_str() == delim {
                                closed = true;
                                break;
                            }
                            if ctx.is_strict() && t.as_str() == "$$" {
                                // First `$` closes inline math; push remaining `$` back!
                                let single = [CstToken::new(TokenKind::DollarMark, "$")];
                                stream.push_expanded_tokens(&single, end_rel.saturating_sub(1), 1);
                                closed = true;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                math_stream_items.push(next_it.rebased(rel_start));
            }
            if ctx.is_strict() && !closed {
                if let Some(super::EnclosingBoundary::CloseBrace { end_off }) =
                    ctx.strict.as_ref().map(|s| &s.enclosing_boundary)
                {
                    let off = *end_off as usize;
                    ctx.strict_err_at(
                        "ExtraCloseMissingOpen",
                        "Extra close brace or missing open brace",
                        off,
                    );
                    return;
                }
                ctx.strict_err_at(
                    "MathNotTerminated",
                    "Math mode is not properly terminated",
                    stream.err_offset(ctx),
                );
                return;
            }
            let math_mode = ScopeMode {
                in_text: false,
                font: FontChoice::DefaultMath,
                bold_mode: false,
            };
            let span_len = end_rel.saturating_sub(rel_start);
            if ctx.depth > MAX_NESTING {
                ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "MaxNesting",
                        "TeX capacity exceeded, sorry",
                        stream.err_offset(ctx),
                    );
                    return;
                }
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
            math_stream.scope_abs_base = ctx.scope_abs_base;
            let saved_env = ctx.env.clone();
            let mut saved_local = ctx.local_delta.clone();
            let saved_global = std::mem::take(&mut ctx.global_delta);
            let (math_items, _) =
                lower_stream_until(&mut math_stream, math_mode, ctx, StopCond::None).await;
            if !ctx.is_strict() {
                let inner_global = std::mem::replace(&mut ctx.global_delta, saved_global);
                *ctx.env = saved_env;
                if inner_global.has_entries() {
                    ctx.env.merge_from(&inner_global);
                    ctx.global_delta.merge_from(&inner_global);
                    saved_local.merge_from(&inner_global);
                }
                ctx.local_delta = saved_local;
            }
            ctx.scope_abs_base = saved_abs;
            for iss in &mut ctx.rel_issues[issue_mark..] {
                iss.utf8_offset = iss.utf8_offset.saturating_add(rel_start);
            }
            if ctx.has_strict_err() {
                return;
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
            if ctx.is_strict() && breakable {
                // Collapse consecutive whitespace runs in `textmacros` (`parser.get_next()`).
                while stream
                    .peek()
                    .and_then(StreamItem::as_token)
                    .is_some_and(|t| t.kind() == TokenKind::Whitespace)
                {
                    stream.next();
                }
            }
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
            let (raw_s, is_frozen_builtin) = split_control_word_name(tok.as_str());
            let s = if raw_s.is_empty()
                || matches!(raw_s, "\n" | "\r" | "\t" | "\u{2028}" | "\u{2029}")
            {
                " "
            } else {
                raw_s
            };
            if ctx.is_strict() && !is_frozen_builtin {
                let lookup = ctx
                    .engine
                    .as_deref_mut()
                    .map(|eng| eng.resolve_text_cmd(s, item_abs_end as usize));
                match lookup {
                    Some(Err(e)) => {
                        ctx.record_strict_error(e);
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::UserMacro(mac))) => {
                        if mac.is_undefined_tombstone() {
                            if let Some(it) = try_render_noundefined(s, rel_start, src_len, ctx) {
                                items.push(it);
                            } else {
                                ctx.strict_err_at(
                                    "UndefinedControlSequence",
                                    format!("Undefined control sequence \\{s}"),
                                    item_abs_end as usize,
                                );
                            }
                            return;
                        }
                        if !ctx.check_max_macros(true, item_abs_end as usize) {
                            return;
                        }
                        ctx.budget.expansions += 1;
                        let cs_disp = format!("\\{s}");
                        let Some((expanded_toks, total_end)) = expand_macro_invocation_named(
                            &mac, &cs_disp, stream, rel_start, src_len, ctx,
                        ) else {
                            return;
                        };
                        let exp_bytes: usize = expanded_toks.iter().map(|t| t.as_str().len()).sum();
                        if !ctx.check_buffer_len(
                            exp_bytes.saturating_add(stream.remaining_byte_len()),
                            stream.err_offset(ctx),
                        ) {
                            return;
                        }
                        stream.push_expanded_tokens_with_origin(
                            &expanded_toks,
                            rel_start,
                            total_end.saturating_sub(rel_start),
                            item_abs_start,
                            stream.last_abs_end,
                        );
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::MathOnlyError)) => {
                        ctx.strict_err_at(
                            "MathMacro",
                            format!("\\{s} is only supported in math mode"),
                            item_abs_end as usize,
                        );
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::Undefined)) => {
                        if let Some(it) = try_render_noundefined(s, rel_start, src_len, ctx) {
                            items.push(it);
                        } else {
                            ctx.strict_err_at(
                                "UndefinedControlSequence",
                                format!("Undefined control sequence \\{s}"),
                                item_abs_end as usize,
                            );
                        }
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::TextBuiltin(_))) | None => {}
                }
            } else if !is_frozen_builtin
                && !s.is_empty()
                && let Some(mac) = ctx.probe_macro(s)
            {
                if ctx.budget.expansions >= MAX_EXPANSIONS {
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
            if ctx.is_strict()
                && let Some(acc_ch) = textmacros_accent_char(s)
            {
                let cs_disp = format!("\\{s}");
                let body =
                    read_field_arg_named(&cs_disp, stream, *mode, ctx, rel_start + src_len).await;
                if ctx.has_strict_err() {
                    return;
                }
                let end_rel = body
                    .rel_src_start
                    .saturating_add(body.src_len)
                    .max(rel_start + src_len);
                let total_len = end_rel.saturating_sub(rel_start);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Accent {
                            accent_ch: acc_ch,
                            wide: false,
                            body: SemanticItem {
                                rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                                src_len: body.src_len,
                                node: body.node,
                            },
                        },
                    )),
                });
                return;
            }
            if s == " " {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                let kind = if ctx.is_strict() {
                    SemanticKind::WordSpace { breakable: true }
                } else {
                    SemanticKind::Kern(SemDim::font_em(ONE_EM / 4))
                };
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node: Arc::new(SemanticNode::new(src_len, kind)),
                });
            } else if s == "(" || (!ctx.is_strict() && s == "[") {
                let close_suffix = if s == "(" { ")" } else { "]" };
                let init_style = if s == "[" {
                    MathLevel::Disp
                } else {
                    MathLevel::Inline
                };
                let mut end_rel = rel_start.saturating_add(src_len);
                let mut math_stream_items = Vec::new();
                let mut brace_depth = 0usize;
                let mut closed = false;
                while let Some(next_it) = stream.next() {
                    end_rel = next_it.rel_start().saturating_add(next_it.src_len());
                    if let StreamItem::Cst {
                        elem: CstElement::Node(n),
                        rel_start: ns,
                        src_len: nl,
                    } = &next_it
                        && n.kind == NodeKind::MalformedScope
                    {
                        let mut flat = Vec::new();
                        flatten_elements_to_tokens(&[CstElement::Node(Arc::clone(n))], &mut flat);
                        stream.push_expanded_tokens(&flat, *ns, *nl);
                        continue;
                    }
                    if let Some(t) = next_it.as_token() {
                        match t.kind() {
                            TokenKind::OpenBrace => brace_depth += 1,
                            TokenKind::CloseBrace => {
                                if brace_depth == 0 && ctx.is_strict() {
                                    ctx.strict_err_at(
                                        "ExtraCloseMissingOpen",
                                        "Extra close brace or missing open brace",
                                        stream.err_offset(ctx),
                                    );
                                    return;
                                }
                                brace_depth = brace_depth.saturating_sub(1);
                            }
                            TokenKind::ControlChar
                                if brace_depth == 0
                                    && split_control_word_name(t.as_str()).0 == close_suffix =>
                            {
                                closed = true;
                                break;
                            }
                            _ => {}
                        }
                    }
                    math_stream_items.push(next_it.rebased(rel_start));
                }
                if ctx.is_strict() && !closed {
                    ctx.strict_err_at(
                        "MathNotTerminated",
                        "Math mode is not properly terminated",
                        stream.err_offset(ctx),
                    );
                    return;
                }
                let span_len = end_rel.saturating_sub(rel_start);
                if ctx.depth > MAX_NESTING {
                    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                    if ctx.is_strict() {
                        ctx.strict_err_at(
                            "MaxNesting",
                            "TeX capacity exceeded, sorry",
                            stream.err_offset(ctx),
                        );
                        return;
                    }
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
                let saved_grp = ctx.enter_local_group();
                let (math_items, _) =
                    lower_stream_until(&mut math_stream, math_mode, ctx, StopCond::None).await;
                ctx.exit_local_group(saved_grp);
                ctx.scope_abs_base = saved_abs;
                for iss in &mut ctx.rel_issues[issue_mark..] {
                    iss.utf8_offset = iss.utf8_offset.saturating_add(rel_start);
                }
                if ctx.has_strict_err() {
                    return;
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
            let (name, is_frozen_builtin, alias) = split_control_word_with_alias(tok.as_str());
            if ctx.is_strict() && !is_frozen_builtin {
                let lookup = ctx
                    .engine
                    .as_deref_mut()
                    .map(|eng| eng.resolve_text_cmd(name, item_abs_end as usize));
                match lookup {
                    Some(Err(e)) => {
                        ctx.record_strict_error(e);
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::UserMacro(mac))) => {
                        if mac.is_undefined_tombstone() {
                            if let Some(it) = try_render_noundefined(name, rel_start, src_len, ctx)
                            {
                                items.push(it);
                            } else {
                                ctx.strict_err_at(
                                    "UndefinedControlSequence",
                                    format!("Undefined control sequence \\{name}"),
                                    item_abs_end as usize,
                                );
                            }
                            return;
                        }
                        if !ctx.check_max_macros(true, item_abs_end as usize) {
                            return;
                        }
                        ctx.budget.expansions += 1;
                        let cs_disp = format!("\\{name}");
                        let Some((expanded_toks, total_end)) = expand_macro_invocation_named(
                            &mac, &cs_disp, stream, rel_start, src_len, ctx,
                        ) else {
                            return;
                        };
                        let exp_bytes: usize = expanded_toks.iter().map(|t| t.as_str().len()).sum();
                        if !ctx.check_buffer_len(
                            exp_bytes.saturating_add(stream.remaining_byte_len()),
                            stream.err_offset(ctx),
                        ) {
                            return;
                        }
                        stream.push_expanded_tokens_with_origin(
                            &expanded_toks,
                            rel_start,
                            total_end.saturating_sub(rel_start),
                            item_abs_start,
                            stream.last_abs_end,
                        );
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::MathOnlyError)) => {
                        ctx.strict_err_at(
                            "MathMacro",
                            format!("\\{name} is only supported in math mode"),
                            item_abs_end as usize,
                        );
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::Undefined)) => {
                        if let Some(it) = try_render_noundefined(name, rel_start, src_len, ctx) {
                            items.push(it);
                        } else {
                            ctx.strict_err_at(
                                "UndefinedControlSequence",
                                format!("Undefined control sequence \\{name}"),
                                item_abs_end as usize,
                            );
                        }
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::TextBuiltin(_))) | None => {}
                }
            } else if !is_frozen_builtin && let Some(mac) = ctx.probe_macro(name) {
                if ctx.budget.expansions >= MAX_EXPANSIONS {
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

            let cs_disp_buf = match alias {
                Some(a) if !a.is_empty() => format!("\\{a}"),
                _ => format!("\\{name}"),
            };
            let cs_disp = cs_disp_buf.as_str();

            if ctx.is_strict()
                && let Some(acc_ch) = textmacros_accent_char(name)
            {
                let body =
                    read_field_arg_named(cs_disp, stream, *mode, ctx, rel_start + src_len).await;
                if ctx.has_strict_err() {
                    return;
                }
                let end_rel = body
                    .rel_src_start
                    .saturating_add(body.src_len)
                    .max(rel_start + src_len);
                let total_len = end_rel.saturating_sub(rel_start);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Accent {
                            accent_ch: acc_ch,
                            wide: false,
                            body: SemanticItem {
                                rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                                src_len: body.src_len,
                                node: body.node,
                            },
                        },
                    )),
                });
                return;
            }

            // In `text-base`, `\frak{...}` and `\Bbb{...}` take 1 argument (`text_font`), whereas
            // `\rm`, `\bf`, `\it`, `\sf`, `\tt`, `\cal`, `\mit`, `\oldstyle` are declarations!
            if ctx.is_strict() && matches!(name, "frak" | "Bbb") {
                let sub_mode = ScopeMode {
                    in_text: true,
                    font: if name == "frak" {
                        FontChoice::Frak
                    } else {
                        FontChoice::DoubleStruck
                    },
                    bold_mode: false,
                };
                let arg =
                    read_field_arg_named(cs_disp, stream, sub_mode, ctx, rel_start + src_len).await;
                if !ctx.has_strict_err() {
                    items.push(arg);
                }
                return;
            }

            // `text-bboldx`: `\textbb`, `\textbfbb`, `\txtbb*`, `\itextbb`, ...
            if super::font_pkgs::is_font_pkg_text_cmd(name) {
                let (bfbb, light) = ctx
                    .engine
                    .as_ref()
                    .map_or((false, false), |e| e.bboldx_opts());
                if matches!(name, "textbb" | "textbfbb") {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::DoubleStruck,
                        bold_mode: false,
                    };
                    let mut arg =
                        read_field_arg_named(cs_disp, stream, sub_mode, ctx, rel_start + src_len)
                            .await;
                    if ctx.has_strict_err() {
                        return;
                    }
                    fn remap_textbb(
                        node: &Arc<SemanticNode>,
                        force_b: bool,
                        bfbb: bool,
                        light: bool,
                        ctx: &mut LowerCtx<'_, '_>,
                    ) -> Arc<SemanticNode> {
                        match &node.kind {
                            SemanticKind::Sym {
                                raw_ch,
                                in_text: true,
                                class,
                                ..
                            } => {
                                let styled = super::font_pkgs::map_bboldx_textbb_char(
                                    *raw_ch, force_b, bfbb, light,
                                );
                                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                                Arc::new(SemanticNode::new(
                                    node.src_len,
                                    SemanticKind::Sym {
                                        raw_ch: *raw_ch,
                                        styled_ch: styled,
                                        font: FontChoice::DoubleStruck,
                                        bold_mode: false,
                                        in_text: true,
                                        class: *class,
                                    },
                                ))
                            }
                            SemanticKind::Row {
                                items,
                                is_brace_scope,
                                edit_zone,
                            } => {
                                let next_items: Vec<SemanticItem> = items
                                    .iter()
                                    .map(|it| SemanticItem {
                                        rel_src_start: it.rel_src_start,
                                        src_len: it.src_len,
                                        node: remap_textbb(&it.node, force_b, bfbb, light, ctx),
                                    })
                                    .collect();
                                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                                Arc::new(SemanticNode::new(
                                    node.src_len,
                                    SemanticKind::Row {
                                        items: next_items.into(),
                                        is_brace_scope: *is_brace_scope,
                                        edit_zone: *edit_zone,
                                    },
                                ))
                            }
                            _ => Arc::clone(node),
                        }
                    }
                    arg.node = remap_textbb(&arg.node, name == "textbfbb", bfbb, light, ctx);
                    items.push(arg);
                    return;
                }
                if let Some(sym_s) = super::font_pkgs::lookup_bboldx_text_symbol(name, bfbb, light)
                {
                    if stream
                        .peek()
                        .and_then(StreamItem::as_token)
                        .is_some_and(|t| t.kind() == TokenKind::Whitespace)
                    {
                        stream.next();
                    }
                    for c in sym_s.chars() {
                        items.push(make_text_char_item(c, rel_start, src_len, *mode, ctx));
                    }
                    return;
                }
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
            let fsv3 = ctx
                .engine
                .as_ref()
                .is_some_and(|e| e.is_pkg_active("fontsizev3"));
            if let Some(scale) = super::font_pkgs::lookup_size_scale(name, fsv3) {
                ctx.local_size_scale = Some(scale);
                if let Some(s) = ctx.strict.as_mut() {
                    s.current_size_scale = (scale as f32) / (ONE_EM as f32);
                }
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                items.push(SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node: Arc::new(SemanticNode::new(
                        src_len,
                        SemanticKind::StyleChange {
                            style: None,
                            cramped: None,
                            scale_factor: Some(scale),
                            ink: None,
                            non_script: false,
                        },
                    )),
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
                    let arg =
                        read_field_arg_named(cs_disp, stream, sub_mode, ctx, rel_start + src_len)
                            .await;
                    if !ctx.has_strict_err() {
                        items.push(arg);
                    }
                }
                "textit" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::Italic,
                        bold_mode: false,
                    };
                    let arg =
                        read_field_arg_named(cs_disp, stream, sub_mode, ctx, rel_start + src_len)
                            .await;
                    if !ctx.has_strict_err() {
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
                    let arg =
                        read_field_arg_named(cs_disp, stream, sub_mode, ctx, rel_start + src_len)
                            .await;
                    if !ctx.has_strict_err() {
                        items.push(arg);
                    }
                }
                "textrm" | "textnormal" | "textup" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::Roman,
                        bold_mode: false,
                    };
                    let arg =
                        read_field_arg_named(cs_disp, stream, sub_mode, ctx, rel_start + src_len)
                            .await;
                    if !ctx.has_strict_err() {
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
                    let arg =
                        read_field_arg_named(cs_disp, stream, sub_mode, ctx, rel_start + src_len)
                            .await;
                    if !ctx.has_strict_err() {
                        items.push(arg);
                    }
                }
                "textsf" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::Sans,
                        bold_mode: false,
                    };
                    let arg =
                        read_field_arg_named(cs_disp, stream, sub_mode, ctx, rel_start + src_len)
                            .await;
                    if !ctx.has_strict_err() {
                        items.push(arg);
                    }
                }
                "texttt" => {
                    let sub_mode = ScopeMode {
                        in_text: true,
                        font: FontChoice::Mono,
                        bold_mode: false,
                    };
                    let arg =
                        read_field_arg_named(cs_disp, stream, sub_mode, ctx, rel_start + src_len)
                            .await;
                    if !ctx.has_strict_err() {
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
                | "makebox" | "mbox" | "hbox" | "hspace" | "kern" | "hskip" | "mskip"
                | "mspace" | "mkern" | "phantom" | "hphantom" | "vphantom" | "smash" | "llap"
                | "rlap" | "clap" | "textllap" | "textrlap" | "textclap" | "rule" | "Rule"
                | "Space" | "strut" | "TeX" | "LaTeX" | "ce" | "pu" | "href" | "class"
                | "cssId" | "data" | "style" | "texttip" | "mathtip" | "toggle" | "unicode"
                | "U" | "char" | "underline" | "ref" | "eqref" | "mmlToken" => {
                    if let Some(a) = alias
                        && !a.is_empty()
                        && let Some(s) = ctx.strict.as_mut()
                    {
                        s.let_alias = Some(a.to_owned());
                    }
                    if let Some(it) = dispatch_math_command(
                        name,
                        true,
                        rel_start,
                        src_len,
                        item_abs_start,
                        item_abs_end,
                        stream,
                        mode,
                        ctx,
                        items,
                    )
                    .await
                    {
                        items.push(it);
                    }
                }
                _ => {
                    if stream
                        .peek()
                        .and_then(StreamItem::as_token)
                        .is_some_and(|t| t.kind() == TokenKind::Whitespace)
                    {
                        stream.next();
                    }
                    let text_insert = match name {
                        "dagger" => Some("\u{2020}"),
                        "ddagger" => Some("\u{2021}"),
                        "S" => Some("\u{00A7}"),
                        "AA" => Some("\u{212B}"),
                        "ldots" => Some("\u{2026}"),
                        "vdots" => Some("\u{22EE}"),
                        _ => None,
                    };
                    if let Some(ins) = text_insert {
                        for c in ins.chars() {
                            items.push(make_text_char_item(c, rel_start, src_len, *mode, ctx));
                        }
                    } else if let Some(tc_str) = extra_pkgs::textcomp_symbol(name) {
                        for c in tc_str.chars() {
                            items.push(make_text_char_item(c, rel_start, src_len, *mode, ctx));
                        }
                    } else if let Some((ch, _, _)) = symbol_command(name) {
                        items.push(make_text_char_item(ch, rel_start, src_len, *mode, ctx));
                    }
                }
            }
        }
        TokenKind::VerbSpan => {
            if ctx.is_strict() {
                let verb_ok = ctx
                    .engine
                    .as_deref_mut()
                    .map(|eng| eng.resolve_text_cmd("verb", (item_abs_start + 5) as usize));
                match verb_ok {
                    Some(Err(e)) => {
                        ctx.record_strict_error(e);
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::MathOnlyError)) => {
                        ctx.strict_err_at(
                            "MathMacro",
                            "\\verb is only supported in math mode",
                            (item_abs_start + 5) as usize,
                        );
                        return;
                    }
                    Some(Ok(super::pkg_catalog::TextCmdLookup::Undefined)) => {
                        ctx.strict_err_at(
                            "UndefinedControlSequence",
                            "Undefined control sequence \\verb",
                            (item_abs_start + 5) as usize,
                        );
                        return;
                    }
                    _ => {}
                }
            }
            items.push(build_verb_text_run(
                tok.as_str(),
                rel_start,
                src_len,
                is_expanded,
                ctx,
            ));
        }
        TokenKind::PrimeMark if ctx.is_strict() => {
            // `textmacros` `CloseQuote`: `'` -> `’`, `''` -> `”` (only when two ASCII `'` are adjacent).
            if tok.as_str() == "'"
                && stream
                    .peek()
                    .and_then(StreamItem::as_token)
                    .is_some_and(|nt| nt.as_str() == "'")
            {
                let next_it = stream.next().unwrap();
                let tot_len = next_it
                    .rel_start()
                    .saturating_add(next_it.src_len())
                    .saturating_sub(rel_start);
                items.push(make_text_char_item(
                    '\u{201D}', rel_start, tot_len, *mode, ctx,
                ));
            } else if tok.as_str() == "'" {
                items.push(make_text_char_item(
                    '\u{2019}', rel_start, src_len, *mode, ctx,
                ));
            } else {
                for ch in tok.as_str().chars() {
                    items.push(make_text_char_item(ch, rel_start, src_len, *mode, ctx));
                }
            }
        }
        _ => {
            if ctx.is_strict() && tok.as_str() == "`" {
                if stream
                    .peek()
                    .and_then(StreamItem::as_token)
                    .is_some_and(|nt| nt.as_str() == "`")
                {
                    let next_it = stream.next().unwrap();
                    let tot_len = next_it
                        .rel_start()
                        .saturating_add(next_it.src_len())
                        .saturating_sub(rel_start);
                    items.push(make_text_char_item(
                        '\u{201C}', rel_start, tot_len, *mode, ctx,
                    ));
                } else {
                    items.push(make_text_char_item(
                        '\u{2018}', rel_start, src_len, *mode, ctx,
                    ));
                }
                return;
            }
            for ch in tok.as_str().chars() {
                items.push(make_text_char_item(ch, rel_start, src_len, *mode, ctx));
            }
        }
    }
}

pub(super) fn make_text_char_item(
    ch: char,
    rel_start: u32,
    src_len: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    if ch == '\u{00A0}' {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::WordSpace { breakable: false },
            )),
        };
    }
    if ch == ' ' {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::WordSpace { breakable: true },
            )),
        };
    }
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

/// Unwraps transparent `\style` [`SemanticKind::Boxed`] and `\class`/`\cssId`/`\href`/`\data`
/// single-item non-brace [`SemanticKind::Row`] wrappers around [`SemanticKind::Scripts`]
/// (`\style{color:red}{x_i}^2`, `\class{foo}{x_i}^2`) while preserving each part's source span
/// so outer scripts merge onto the same `Scripts` node and detect double scripts in strict mode.
fn distribute_unframed_boxed_scripts(
    item: &SemanticItem,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<(SemanticItem, Option<SemanticItem>, Option<SemanticItem>)> {
    let mut cur = &item.node;
    let mut acc_rel = 0u32;
    let mut peeled_row = false;
    let mut boxed_spec: Option<BoxedWrapSpec> = None;

    loop {
        match &cur.kind {
            SemanticKind::Row {
                items,
                is_brace_scope: false,
                ..
            } if items.len() == 1 => {
                peeled_row = true;
                acc_rel = acc_rel.saturating_add(items[0].rel_src_start);
                cur = &items[0].node;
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
                width_override: None,
                placement,
                class,
            } if boxed_spec.is_none() && border_thickness.value == 0 && padding.value == 0 => {
                boxed_spec = Some(BoxedWrapSpec {
                    ink: *ink,
                    surface: *surface,
                    border_ink: *border_ink,
                    border_thickness: *border_thickness,
                    border_dashed: *border_dashed,
                    border_sides: *border_sides,
                    padding: *padding,
                    width_override: None,
                    placement: *placement,
                    class: *class,
                });
                acc_rel = acc_rel.saturating_add(body.rel_src_start);
                cur = &body.node;
            }
            _ => break,
        }
    }

    if !peeled_row && boxed_spec.is_none() {
        return None;
    }

    let SemanticKind::Scripts {
        base: inner_b,
        sup: inner_sup,
        sub: inner_sub,
        is_prescript: false,
    } = &cur.kind
    else {
        return None;
    };

    let base_rel_in_item = acc_rel
        .saturating_add(inner_b.rel_src_start)
        .min(item.src_len);
    let base_len_in_item = inner_b
        .src_len
        .min(item.src_len.saturating_sub(base_rel_in_item));
    let rebased_inner_b =
        super::rebase_item_span(inner_b.clone(), base_rel_in_item, base_len_in_item);

    let wrapped_b = if let Some(spec) = boxed_spec {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        SemanticItem {
            rel_src_start: item.rel_src_start,
            src_len: item.src_len,
            node: Arc::new(SemanticNode::new(
                item.src_len,
                SemanticKind::Boxed {
                    body: rebased_inner_b,
                    ink: spec.ink,
                    surface: spec.surface,
                    border_ink: spec.border_ink,
                    border_thickness: spec.border_thickness,
                    border_dashed: spec.border_dashed,
                    border_sides: spec.border_sides,
                    padding: spec.padding,
                    width_override: None,
                    placement: spec.placement,
                    class: spec.class,
                },
            )),
        }
    } else {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        SemanticItem {
            rel_src_start: item.rel_src_start,
            src_len: item.src_len,
            node: Arc::new(SemanticNode::new(
                item.src_len,
                SemanticKind::Row {
                    items: Arc::from([rebased_inner_b]),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            )),
        }
    };

    let mut wrap_script_part = |part: &SemanticItem| -> SemanticItem {
        let part_rel = item
            .rel_src_start
            .saturating_add(acc_rel)
            .saturating_add(part.rel_src_start);
        let raw_part = SemanticItem {
            rel_src_start: part_rel,
            src_len: part.src_len,
            node: Arc::clone(&part.node),
        };
        if let Some(spec) = boxed_spec {
            spec.apply_item(raw_part, ctx)
        } else {
            raw_part
        }
    };

    let wrapped_sup = inner_sup.as_ref().map(&mut wrap_script_part);
    let wrapped_sub = inner_sub.as_ref().map(&mut wrap_script_part);
    Some((wrapped_b, wrapped_sup, wrapped_sub))
}

fn build_prime_sup_item(
    prime_chars: &[(u32, u32)],
    script_mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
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
        for (ps, pl) in prime_chars {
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
    let plen = p_end.saturating_sub(p_start);
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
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
    }
}

pub(super) async fn attach_trailing_scripts(
    base: SemanticItem,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    attach_trailing_scripts_with(base, None, None, stream, mode, ctx).await
}

async fn attach_trailing_scripts_with(
    mut base: SemanticItem,
    mut sup: Option<SemanticItem>,
    mut sub: Option<SemanticItem>,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let mut prime_sup_open: Option<SemanticItem> = None;
    let mut max_kw_end: u32 = 0;
    let mut unpacked_boxed = false;
    let script_mode = ScopeMode {
        in_text: false,
        font: mode.font,
        bold_mode: mode.bold_mode,
    };

    let ensure_unpacked = |base: &mut SemanticItem,
                           sup: &mut Option<SemanticItem>,
                           sub: &mut Option<SemanticItem>,
                           unpacked_boxed: &mut bool,
                           ctx: &mut LowerCtx<'_, '_>| {
        if !*unpacked_boxed {
            *unpacked_boxed = true;
            if let Some((wb, ws, wsub)) = distribute_unframed_boxed_scripts(base, ctx) {
                *base = wb;
                *sup = ws;
                *sub = wsub;
            }
        }
    };

    loop {
        stream.skip_ws_and_comments();
        let Some(peek) = stream.peek() else {
            break;
        };
        if let StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } = peek
            && n.kind == NodeKind::MalformedScope
        {
            let consumed = stream.next().unwrap();
            let ns = consumed.rel_start();
            let nl = consumed.src_len();
            if let StreamItem::Cst {
                elem: CstElement::Node(node),
                ..
            } = consumed
            {
                let mut flat = Vec::new();
                flatten_elements_to_tokens(&[CstElement::Node(node)], &mut flat);
                stream.push_expanded_tokens(&flat, ns, nl);
                continue;
            }
        }
        let Some(peek) = stream.peek() else {
            break;
        };
        let Some(tok) = peek.as_token() else {
            break;
        };

        // Check active character in strict mode before giving up on trailing scripts!
        if ctx.is_strict()
            && !matches!(
                tok.kind(),
                TokenKind::ControlWord
                    | TokenKind::ControlChar
                    | TokenKind::Comment
                    | TokenKind::VerbSpan
            )
            && tok.as_str().chars().count() == 1
        {
            let ch = tok.as_str().chars().next().unwrap();
            if let Some(act_mac) = ctx
                .engine
                .as_ref()
                .and_then(|e| e.lookup_active_char(ch))
                .cloned()
            {
                let call_it = stream.next().unwrap();
                let call_start = call_it.rel_start();
                let call_len = call_it.src_len();
                let abs_s = call_it.abs_start(ctx.scope_abs_base);
                let abs_e = call_it.abs_end(ctx.scope_abs_base);
                if !ctx.check_max_macros(true, abs_e as usize) {
                    break;
                }
                ctx.budget.expansions += 1;
                let ch_s = ch.to_string();
                let Some((exp_toks, tot_end)) = expand_macro_invocation_named(
                    &act_mac, &ch_s, stream, call_start, call_len, ctx,
                ) else {
                    break;
                };
                let exp_b: usize = exp_toks.iter().map(|t| t.as_str().len()).sum();
                if !ctx.check_buffer_len(
                    exp_b.saturating_add(stream.remaining_byte_len()),
                    stream.err_offset(ctx),
                ) {
                    break;
                }
                stream.push_expanded_tokens_with_origin(
                    &exp_toks,
                    call_start,
                    tot_end.saturating_sub(call_start),
                    abs_s,
                    stream.last_abs_end,
                );
                continue;
            }
        }

        match tok.kind() {
            TokenKind::PrimeMark => {
                ensure_unpacked(&mut base, &mut sup, &mut sub, &mut unpacked_boxed, ctx);
                let first_it = stream.next().unwrap();
                let first_end_off = first_it.abs_end(ctx.scope_abs_base) as usize;
                if (sup.is_some() || prime_sup_open.is_some()) && ctx.is_strict() {
                    ctx.strict_err_at(
                        "DoubleExponentPrime",
                        "Prime causes double exponent: use braces to clarify",
                        first_end_off,
                    );
                    return base;
                }
                let mut run = vec![(first_it.rel_start(), first_it.src_len())];
                loop {
                    stream.skip_ws_and_comments();
                    if stream
                        .peek()
                        .and_then(StreamItem::as_token)
                        .is_some_and(|t| t.kind() == TokenKind::PrimeMark)
                    {
                        let p_it = stream.next().unwrap();
                        run.push((p_it.rel_start(), p_it.src_len()));
                    } else {
                        break;
                    }
                }
                let p_item = build_prime_sup_item(&run, script_mode, ctx);
                if sup.is_none() {
                    prime_sup_open = Some(p_item);
                }
            }
            TokenKind::ControlWord | TokenKind::ControlChar => {
                let tok_kind = tok.kind();
                let tok_raw = tok.as_str().to_owned();
                let abs_e = peek.abs_end(ctx.scope_abs_base) as usize;
                let (peek_cs, peek_frozen, peek_alias) = split_control_word_with_alias(&tok_raw);
                let is_def_cmd =
                    tok_kind == TokenKind::ControlWord && is_macro_def_command(peek_cs);
                if ctx.is_strict() && !peek_frozen && !peek_cs.is_empty() && !is_def_cmd {
                    let maybe_user = ctx.engine.as_deref_mut().and_then(|eng| {
                        match eng.resolve_math_cmd(peek_cs, abs_e) {
                            Ok(super::pkg_catalog::CmdLookup::UserMacro(m))
                                if !m.is_undefined_tombstone() =>
                            {
                                Some(Ok(m))
                            }
                            Err(e) => Some(Err(e)),
                            _ => None,
                        }
                    });
                    match maybe_user {
                        Some(Err(e)) => {
                            let _ = stream.next();
                            ctx.record_strict_error(e);
                            break;
                        }
                        Some(Ok(mac)) => {
                            let call_it = stream.next().unwrap();
                            let call_start = call_it.rel_start();
                            let call_len = call_it.src_len();
                            let abs_s = call_it.abs_start(ctx.scope_abs_base);
                            let abs_e = call_it.abs_end(ctx.scope_abs_base);
                            if !ctx.check_max_macros(true, abs_e as usize) {
                                break;
                            }
                            ctx.budget.expansions += 1;
                            let cs_disp = format!("\\{peek_cs}");
                            let Some((expanded_toks, total_end)) = expand_macro_invocation_named(
                                &mac, &cs_disp, stream, call_start, call_len, ctx,
                            ) else {
                                break;
                            };
                            let exp_b: usize = expanded_toks.iter().map(|t| t.as_str().len()).sum();
                            if !ctx.check_buffer_len(
                                exp_b.saturating_add(stream.remaining_byte_len()),
                                stream.err_offset(ctx),
                            ) {
                                break;
                            }
                            stream.push_expanded_tokens_with_origin(
                                &expanded_toks,
                                call_start,
                                total_end.saturating_sub(call_start),
                                abs_s,
                                stream.last_abs_end,
                            );
                            continue;
                        }
                        None => {}
                    }
                } else if !peek_frozen
                    && !peek_cs.is_empty()
                    && !is_def_cmd
                    && let Some(mac) = ctx.probe_macro(peek_cs)
                {
                    if ctx.budget.expansions >= MAX_EXPANSIONS {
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
                let limits_override = if tok_kind == TokenKind::ControlWord {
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
                    let kw_abs_end = kw_it.abs_end(ctx.scope_abs_base) as usize;
                    let lim_disp = match peek_alias {
                        Some(a) if !a.is_empty() => format!("\\{a}"),
                        _ => format!("\\{peek_cs}"),
                    };
                    if ctx.is_strict() && !is_limits_capable_operator(&base.node) {
                        ctx.strict_err_at(
                            "MisplacedLimits",
                            format!("{lim_disp} is allowed only on operators"),
                            kw_abs_end,
                        );
                        return base;
                    }
                    let kw_end = kw_it.rel_start().saturating_add(kw_it.src_len());
                    max_kw_end = max_kw_end.max(kw_end);
                    let base_end = if sup.is_some() || sub.is_some() || prime_sup_open.is_some() {
                        base.rel_src_start.saturating_add(base.src_len)
                    } else {
                        kw_end
                    };
                    base = apply_limits_override(base, new_lim, base_end, ctx);
                } else {
                    break;
                }
            }
            TokenKind::SuperMark | TokenKind::SubMark => {
                ensure_unpacked(&mut base, &mut sup, &mut sub, &mut unpacked_boxed, ctx);
                let is_sup = tok.kind() == TokenKind::SuperMark;
                let mark_it = stream.next().unwrap();
                let mark_rel = mark_it.rel_start();
                let mark_len = mark_it.src_len();
                let mark_end = mark_rel.saturating_add(mark_len);
                let mark_abs_end = mark_it.abs_end(ctx.scope_abs_base) as usize;

                if is_sup {
                    if sup.is_some() {
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "DoubleExponent",
                                "Double exponent: use braces to clarify",
                                mark_abs_end,
                            );
                            return base;
                        }
                        ctx.issue(
                            "double-superscript",
                            "double superscript; wrap base in braces",
                            mark_rel,
                            mark_len,
                        );
                    }
                    let arg = read_script_arg(stream, script_mode, ctx, mark_end).await;
                    if ctx.has_strict_err() {
                        return base;
                    }
                    if let Some(p_sup) = prime_sup_open.take() {
                        let p_start = p_sup.rel_src_start;
                        let p_end = p_start.saturating_add(p_sup.src_len);
                        let a_end = arg.rel_src_start.saturating_add(arg.src_len);
                        let tot_start = p_start.min(arg.rel_src_start);
                        let tot_len = p_end.max(a_end).saturating_sub(tot_start);
                        let comb = [
                            SemanticItem {
                                rel_src_start: p_sup.rel_src_start.saturating_sub(tot_start),
                                src_len: p_sup.src_len,
                                node: p_sup.node,
                            },
                            SemanticItem {
                                rel_src_start: arg.rel_src_start.saturating_sub(tot_start),
                                src_len: arg.src_len,
                                node: arg.node,
                            },
                        ];
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        sup = Some(SemanticItem {
                            rel_src_start: tot_start,
                            src_len: tot_len,
                            node: Arc::new(SemanticNode::new(
                                tot_len,
                                SemanticKind::Row {
                                    items: Arc::from(comb),
                                    is_brace_scope: false,
                                    edit_zone: true,
                                },
                            )),
                        });
                    } else {
                        sup = Some(arg);
                    }
                } else {
                    if let Some(p_sup) = prime_sup_open.take() {
                        sup = Some(p_sup);
                    }
                    if sub.is_some() {
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "DoubleSubscripts",
                                "Double subscripts: use braces to clarify",
                                mark_abs_end,
                            );
                            return base;
                        }
                        ctx.issue(
                            "double-subscript",
                            "double subscript; wrap base in braces",
                            mark_rel,
                            mark_len,
                        );
                    }
                    let arg = read_script_arg(stream, script_mode, ctx, mark_end).await;
                    if ctx.has_strict_err() {
                        return base;
                    }
                    sub = Some(arg);
                }
            }
            _ => break,
        }
    }

    if let Some(p_sup) = prime_sup_open.take() {
        sup = Some(p_sup);
    }

    if sup.is_none() && sub.is_none() {
        return base;
    }

    let group_start = base.rel_src_start;
    let mut group_end = base
        .rel_src_start
        .saturating_add(base.src_len)
        .max(max_kw_end);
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

fn is_limits_capable_operator(node: &SemanticNode) -> bool {
    match &node.kind {
        SemanticKind::OpAtom { .. } => true,
        SemanticKind::Sym { class, .. } => *class == SemAtomClass::Op,
        SemanticKind::ClassOverride { class, .. } => *class == SemAtomClass::Op,
        SemanticKind::Stack { class, .. } | SemanticKind::CenterOver { class, .. } => {
            *class == SemAtomClass::Op
        }
        SemanticKind::Row {
            items,
            is_brace_scope: false,
            ..
        } if items.len() == 1 => is_limits_capable_operator(&items[0].node),
        SemanticKind::Boxed {
            body,
            border_thickness,
            padding,
            width_override: None,
            ..
        } if border_thickness.value == 0 && padding.value == 0 => {
            is_limits_capable_operator(&body.node)
        }
        _ => false,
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
        SemanticKind::Boxed {
            body,
            ink,
            surface,
            border_ink,
            border_thickness,
            border_dashed,
            border_sides,
            padding,
            width_override: None,
            placement,
            class,
        } if border_thickness.value == 0 && padding.value == 0 => {
            let inner_end = span_len.max(body.rel_src_start.saturating_add(body.src_len));
            let updated_body = apply_limits_override(body.clone(), new_lim, inner_end, ctx);
            SemanticKind::Boxed {
                body: updated_body,
                ink: *ink,
                surface: *surface,
                border_ink: *border_ink,
                border_thickness: *border_thickness,
                border_dashed: *border_dashed,
                border_sides: *border_sides,
                padding: *padding,
                width_override: None,
                placement: *placement,
                class: *class,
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
async fn read_script_arg(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
) -> SemanticItem {
    if ctx.is_strict() {
        stream.skip_ws_and_comments();
        if let Some(peek) = stream.peek()
            && let Some(tok) = peek.as_token()
        {
            if matches!(tok.kind(), TokenKind::SuperMark | TokenKind::PrimeMark) {
                let bad = stream.next().unwrap();
                ctx.strict_err_at(
                    "MissingOpenForSup",
                    "Missing open brace for superscript",
                    bad.abs_end(ctx.scope_abs_base) as usize,
                );
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return SemanticItem {
                    rel_src_start: fallback_rel,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
                };
            }
            if tok.kind() == TokenKind::SubMark {
                let bad = stream.next().unwrap();
                ctx.strict_err_at(
                    "MissingOpenForSub",
                    "Missing open brace for subscript",
                    bad.abs_end(ctx.scope_abs_base) as usize,
                );
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return SemanticItem {
                    rel_src_start: fallback_rel,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
                };
            }
        }
    }
    if let Some(arg) = read_math_arg_scoped(None, stream, mode, ctx, fallback_rel, false).await {
        arg
    } else {
        if ctx.is_strict() && !ctx.has_strict_err() {
            let boundary = ctx
                .strict
                .as_ref()
                .map(|s| s.enclosing_boundary.clone())
                .unwrap_or_default();
            match boundary {
                super::EnclosingBoundary::Stop => {
                    let off = ctx
                        .strict
                        .as_ref()
                        .map_or(stream.last_abs_end as usize, |s| {
                            s.fallback_err_offset.unwrap_or(s.source_len)
                        });
                    ctx.strict_err_at(
                        "MissingScript",
                        "Missing superscript or subscript argument",
                        off,
                    );
                }
                super::EnclosingBoundary::CloseBrace { end_off } => {
                    ctx.strict_err_at(
                        "ExtraCloseMissingOpen",
                        "Extra close brace or missing open brace",
                        end_off as usize,
                    );
                }
                super::EnclosingBoundary::EndEnv { name, end_off } => {
                    ctx.strict_err_at(
                        "MissingBeginExtraEnd",
                        format!("Missing \\begin{{{name}}} or extra \\end{{{name}}}"),
                        end_off as usize,
                    );
                }
            }
        } else if !ctx.is_strict() {
            ctx.issue("missing-script", "missing script argument", fallback_rel, 0);
        }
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
async fn read_field_arg(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
) -> SemanticItem {
    read_field_arg_named("\\command", stream, mode, ctx, fallback_rel).await
}

pub(super) async fn read_field_arg_named(
    cs_display: &str,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
) -> SemanticItem {
    read_field_arg_capturing_hsize(cs_display, stream, mode, ctx, fallback_rel)
        .await
        .0
}

async fn read_field_arg_capturing_hsize(
    cs_display: &str,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
) -> (SemanticItem, Option<SemDim>) {
    let mut captured_hsize = ctx
        .probe_macro("@hsize")
        .and_then(|m| decode_hsize_macro(&m));
    if let Some(arg) = read_math_arg_capturing_hsize(
        Some(cs_display),
        stream,
        mode,
        ctx,
        fallback_rel,
        true,
        Some(&mut captured_hsize),
    )
    .await
    {
        (arg, captured_hsize)
    } else {
        if ctx.is_strict() && !ctx.has_strict_err() {
            ctx.strict_err_at(
                "MissingArgFor",
                format!("Missing argument for {cs_display}"),
                stream.err_offset(ctx),
            );
        } else if !ctx.is_strict() {
            ctx.issue("missing-arg", "missing command argument", fallback_rel, 0);
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        (
            SemanticItem {
                rel_src_start: fallback_rel,
                src_len: 0,
                node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
            },
            captured_hsize,
        )
    }
}

/// Reads one mandatory TeX math argument from `stream` (`{...}` scope or next token/command).
pub(super) async fn read_math_arg(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
) -> Option<SemanticItem> {
    read_math_arg_scoped(None, stream, mode, ctx, fallback_rel, true).await
}

async fn read_math_arg_scoped(
    caller_cs: Option<&str>,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
    expand_in_arg_scope: bool,
) -> Option<SemanticItem> {
    read_math_arg_capturing_hsize(
        caller_cs,
        stream,
        mode,
        ctx,
        fallback_rel,
        expand_in_arg_scope,
        None,
    )
    .await
}

async fn read_math_arg_capturing_hsize(
    caller_cs: Option<&str>,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
    expand_in_arg_scope: bool,
    capture_hsize: Option<&mut Option<SemDim>>,
) -> Option<SemanticItem> {
    #[allow(clippy::too_many_arguments)]
    fn frame<'f, 'a, 'b>(
        calls: &crate::stack::Calls,
        caller_cs: Option<&'f str>,
        stream: &'f mut TokenStream,
        mode: ScopeMode,
        ctx: &'f mut LowerCtx<'a, 'b>,
        fallback_rel: u32,
        expand_in_arg_scope: bool,
        capture_hsize: Option<&'f mut Option<SemDim>>,
        out: crate::stack::Out<Option<SemanticItem>>,
    ) -> crate::stack::Frame<'f> {
        calls.frame(|| async move {
            out.set(
                read_math_arg_inner(
                    caller_cs,
                    stream,
                    mode,
                    ctx,
                    fallback_rel,
                    expand_in_arg_scope,
                    capture_hsize,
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
                caller_cs,
                stream,
                mode,
                ctx,
                fallback_rel,
                expand_in_arg_scope,
                capture_hsize,
                out,
            )
        })
        .await
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
async fn lower_unbraced_macro_arg(
    tok: CstToken,
    rel_start: u32,
    src_len: u32,
    abs_start: u32,
    abs_end: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    capture_hsize: Option<&mut Option<SemDim>>,
) -> SemanticItem {
    let mut sub_stream = TokenStream::from_expanded_tokens_with_origin(
        std::slice::from_ref(&tok),
        rel_start,
        src_len,
        abs_start,
        abs_end,
    );
    sub_stream.scope_abs_base = ctx.scope_abs_base;
    let saved_grp = ctx.enter_local_group();
    let saved_scale = ctx.strict.as_ref().map_or(1.0, |s| s.current_size_scale);
    let (mut sub_items, _) = lower_stream_until(&mut sub_stream, mode, ctx, StopCond::None).await;
    if let Some(slot) = capture_hsize {
        *slot = ctx
            .probe_macro("@hsize")
            .and_then(|m| decode_hsize_macro(&m));
    }
    if let Some(s) = ctx.strict.as_mut() {
        s.current_size_scale = saved_scale;
    }
    ctx.exit_local_group(saved_grp);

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

async fn read_math_arg_inner(
    caller_cs: Option<&str>,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_rel: u32,
    expand_in_arg_scope: bool,
    mut capture_hsize: Option<&mut Option<SemDim>>,
) -> Option<SemanticItem> {
    loop {
        stream.skip_ws_and_comments();
        let next_it = stream.next()?;
        let rel_start = next_it.rel_start();
        let src_len = next_it.src_len();
        let item_abs_start = next_it.abs_start(ctx.scope_abs_base);
        let item_abs_end = next_it.abs_end(ctx.scope_abs_base);
        stream.last_abs_end = item_abs_end;

        let is_expanded = matches!(next_it, StreamItem::Expanded { .. });

        match next_it {
            StreamItem::Cst {
                elem: CstElement::Node(cst_sub),
                ..
            } => {
                if ctx.is_strict() {
                    if cst_sub.kind == NodeKind::BraceScope && cst_sub.children.len() >= 2 {
                        if ctx.depth >= MAX_NESTING {
                            ctx.strict_err_at(
                                "MaxNesting",
                                "TeX capacity exceeded, sorry",
                                item_abs_end as usize,
                            );
                            return None;
                        }
                        ctx.depth += 1;
                        let open_len = cst_sub.children[0].text_len();
                        let close_off = ctx.scope_abs_base + rel_start + src_len;
                        let saved_abs = ctx.scope_abs_base;
                        let saved_grp = ctx.enter_local_group();
                        let saved_scale = ctx.strict.as_ref().map_or(1.0, |s| s.current_size_scale);
                        let saved_boundary = ctx
                            .strict
                            .as_ref()
                            .map(|s| s.enclosing_boundary.clone())
                            .unwrap_or_default();
                        ctx.scope_abs_base = saved_abs.saturating_add(rel_start + open_len);
                        if let Some(s) = ctx.strict.as_mut() {
                            s.enclosing_boundary =
                                super::EnclosingBoundary::CloseBrace { end_off: close_off };
                        }
                        let mut inner_s = TokenStream::from_elements_with_abs(
                            &cst_sub.children[1..cst_sub.children.len() - 1],
                            0,
                            ctx.scope_abs_base,
                        );
                        inner_s.last_abs_end = ctx.scope_abs_base;
                        let (mut sub_items, _, _) = super::lower_stream_until_scoped(
                            &mut inner_s,
                            mode,
                            ctx,
                            StopCond::None,
                            false,
                        )
                        .await;
                        if let Some(slot) = capture_hsize.as_deref_mut() {
                            *slot = ctx
                                .probe_macro("@hsize")
                                .and_then(|m| decode_hsize_macro(&m));
                        }
                        ctx.exit_local_group(saved_grp);
                        ctx.scope_abs_base = saved_abs;
                        if let Some(s) = ctx.strict.as_mut() {
                            s.current_size_scale = saved_scale;
                            s.enclosing_boundary = saved_boundary;
                        }
                        ctx.depth -= 1;
                        if ctx.has_strict_err() {
                            return None;
                        }
                        for it in &mut sub_items {
                            it.rel_src_start = it.rel_src_start.saturating_add(open_len);
                        }
                        let node = if sub_items.is_empty() && !mode.in_text {
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                            let ph = Arc::new(SemanticNode::new(0, SemanticKind::Placeholder));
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
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            Arc::new(SemanticNode::new(
                                src_len,
                                SemanticKind::Row {
                                    items: sub_items.into(),
                                    is_brace_scope: true,
                                    edit_zone: true,
                                },
                            ))
                        };
                        return Some(SemanticItem {
                            rel_src_start: rel_start,
                            src_len,
                            node,
                        });
                    }
                    // `EnvScope`, `CmdScope`, or `MalformedScope` in strict mode: push elements onto `stream`!
                    stream.push_cst_elements(&cst_sub.children, rel_start);
                    continue;
                }

                let calls = ctx.calls.clone();
                let sub_out = lower_scope_cached(
                    &calls,
                    &cst_sub,
                    ctx.scope_abs_base.saturating_add(rel_start),
                    mode,
                    ctx.env,
                    ctx.cache,
                    ctx.counts,
                    ctx.budget,
                    ctx.depth + 1,
                    false,
                )
                .await;
                ctx.merge_child_scope(&sub_out);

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
                    if ctx.is_strict() {
                        let mut group_toks = Vec::new();
                        let mut depth = 1usize;
                        let mut cur_end = rel_start.saturating_add(src_len);
                        let mut closed = false;
                        while let Some(sub_it) = stream.next() {
                            cur_end =
                                cur_end.max(sub_it.rel_start().saturating_add(sub_it.src_len()));
                            match sub_it {
                                StreamItem::Cst {
                                    elem: CstElement::Node(n),
                                    ..
                                } => flatten_elements_to_tokens(&n.children, &mut group_toks),
                                StreamItem::Cst {
                                    elem: CstElement::Token(t),
                                    ..
                                }
                                | StreamItem::Expanded { tok: t, .. } => {
                                    match t.kind() {
                                        TokenKind::OpenBrace => depth += 1,
                                        TokenKind::CloseBrace => {
                                            depth -= 1;
                                            if depth == 0 {
                                                closed = true;
                                                break;
                                            }
                                        }
                                        _ => {}
                                    }
                                    group_toks.push(t);
                                }
                            }
                        }
                        if !closed {
                            let off = ctx
                                .strict
                                .as_ref()
                                .map_or(stream.last_abs_end as usize, |s| {
                                    s.fallback_err_offset.unwrap_or(s.source_len)
                                });
                            if caller_cs.is_some() {
                                ctx.strict_err_at("MissingCloseBrace", "Missing close brace", off);
                            } else {
                                ctx.strict_err_at(
                                    "ExtraOpenMissingClose",
                                    "Extra open brace or missing close brace",
                                    off,
                                );
                            }
                            return None;
                        }
                        if ctx.depth >= MAX_NESTING {
                            ctx.strict_err_at(
                                "MaxNesting",
                                "TeX capacity exceeded, sorry",
                                stream.err_offset(ctx),
                            );
                            return None;
                        }
                        ctx.depth += 1;
                        let span_len = cur_end.saturating_sub(rel_start);
                        let mut sub_stream = TokenStream::from_expanded_tokens_with_origin(
                            &group_toks,
                            0,
                            span_len,
                            item_abs_start,
                            stream.last_abs_end,
                        );
                        sub_stream.scope_abs_base = ctx.scope_abs_base;
                        let saved_grp = ctx.enter_local_group();
                        let saved_scale = ctx.strict.as_ref().map_or(1.0, |s| s.current_size_scale);
                        let (sub_items, _) =
                            lower_stream_until(&mut sub_stream, mode, ctx, StopCond::None).await;
                        if let Some(slot) = capture_hsize.as_deref_mut() {
                            *slot = ctx
                                .probe_macro("@hsize")
                                .and_then(|m| decode_hsize_macro(&m));
                        }
                        if let Some(s) = ctx.strict.as_mut() {
                            s.current_size_scale = saved_scale;
                        }
                        ctx.exit_local_group(saved_grp);
                        ctx.depth -= 1;
                        if ctx.has_strict_err() {
                            return None;
                        }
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
                    let mut sub_stream = collect_expanded_brace_substream(
                        stream,
                        src_len,
                        item_abs_end,
                        ctx.scope_abs_base,
                    );
                    let saved_grp = ctx.enter_local_group();
                    let (sub_items, _) =
                        lower_stream_until(&mut sub_stream, mode, ctx, StopCond::None).await;
                    if let Some(slot) = capture_hsize.as_deref_mut() {
                        *slot = ctx
                            .probe_macro("@hsize")
                            .and_then(|m| decode_hsize_macro(&m));
                    }
                    ctx.exit_local_group(saved_grp);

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
                    if ctx.is_strict() {
                        ctx.strict_err_at(
                            "ExtraCloseMissingOpen",
                            "Extra close brace or missing open brace",
                            item_abs_end as usize,
                        );
                        return None;
                    }
                    ctx.issue(
                        "missing-arg",
                        "unexpected '}' instead of argument",
                        rel_start,
                        src_len,
                    );
                    return None;
                }
                TokenKind::CellSep if ctx.is_strict() && caller_cs.is_none() => {
                    ctx.strict_err_at("Misplaced", "Misplaced &", item_abs_end as usize);
                    return None;
                }
                TokenKind::HashMark if ctx.is_strict() => {
                    ctx.strict_err_at(
                        "CantUseHash1",
                        "You can't use 'macro parameter character #' in math mode",
                        item_abs_end as usize,
                    );
                    return None;
                }
                TokenKind::VerbSpan => {
                    if ctx.is_strict() {
                        let verb_ok = ctx
                            .engine
                            .as_deref_mut()
                            .map(|eng| eng.resolve_math_cmd("verb", (item_abs_start + 5) as usize));
                        match verb_ok {
                            Some(Err(e)) => {
                                ctx.record_strict_error(e);
                                return None;
                            }
                            Some(Ok(super::pkg_catalog::CmdLookup::Undefined)) => {
                                ctx.strict_err_at(
                                    "UndefinedControlSequence",
                                    "Undefined control sequence \\verb",
                                    (item_abs_start + 5) as usize,
                                );
                                return None;
                            }
                            _ => {}
                        }
                    }
                    return Some(build_verb_text_run(
                        tok.as_str(),
                        rel_start,
                        src_len,
                        is_expanded,
                        ctx,
                    ));
                }
                TokenKind::ControlWord => {
                    let (name, is_frozen_builtin, alias) =
                        split_control_word_with_alias(tok.as_str());
                    if ctx.is_strict() && !is_frozen_builtin && !is_macro_def_command(name) {
                        let maybe_user = ctx.engine.as_deref_mut().and_then(|eng| {
                            match eng.resolve_math_cmd(name, item_abs_end as usize) {
                                Ok(super::pkg_catalog::CmdLookup::UserMacro(m))
                                    if !m.is_undefined_tombstone() =>
                                {
                                    Some(Ok(m))
                                }
                                Err(e) => Some(Err(e)),
                                _ => None,
                            }
                        });
                        match maybe_user {
                            Some(Err(e)) => {
                                ctx.record_strict_error(e);
                                return None;
                            }
                            Some(Ok(mac)) => {
                                if expand_in_arg_scope {
                                    return Some(
                                        lower_unbraced_macro_arg(
                                            tok,
                                            rel_start,
                                            src_len,
                                            item_abs_start,
                                            item_abs_end,
                                            mode,
                                            ctx,
                                            capture_hsize,
                                        )
                                        .await,
                                    );
                                }
                                if !ctx.check_max_macros(true, item_abs_end as usize) {
                                    return None;
                                }
                                ctx.budget.expansions += 1;
                                let cs_disp = format!("\\{name}");
                                let (expanded_toks, total_end) = expand_macro_invocation_named(
                                    &mac, &cs_disp, stream, rel_start, src_len, ctx,
                                )?;
                                let exp_b: usize =
                                    expanded_toks.iter().map(|t| t.as_str().len()).sum();
                                if !ctx.check_buffer_len(
                                    exp_b.saturating_add(stream.remaining_byte_len()),
                                    stream.err_offset(ctx),
                                ) {
                                    return None;
                                }
                                stream.push_expanded_tokens_with_origin(
                                    &expanded_toks,
                                    rel_start,
                                    total_end.saturating_sub(rel_start),
                                    item_abs_start,
                                    stream.last_abs_end,
                                );
                                continue;
                            }
                            None => {}
                        }
                    } else if !is_frozen_builtin
                        && !is_macro_def_command(name)
                        && let Some(mac) = ctx.probe_macro(name)
                    {
                        if ctx.budget.expansions >= MAX_EXPANSIONS {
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
                            return Some(
                                lower_unbraced_macro_arg(
                                    tok,
                                    rel_start,
                                    src_len,
                                    item_abs_start,
                                    item_abs_end,
                                    mode,
                                    ctx,
                                    capture_hsize,
                                )
                                .await,
                            );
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
                    if name == "begingroup" && !ctx.is_strict() {
                        let (mut sub_stream, span_len) = collect_expanded_cmd_substream(
                            stream,
                            rel_start,
                            src_len,
                            item_abs_end,
                            ctx.scope_abs_base,
                        );
                        let saved_env = ctx.env.clone();
                        let mut saved_local = ctx.local_delta.clone();
                        let saved_global = std::mem::take(&mut ctx.global_delta);
                        let (sub_items, _) =
                            lower_stream_until(&mut sub_stream, mode, ctx, StopCond::None).await;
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
                    if ctx.depth >= MAX_NESTING {
                        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth + 1);
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "MaxNesting",
                                "TeX capacity exceeded, sorry",
                                item_abs_end as usize,
                            );
                            return None;
                        }
                        ctx.issue(
                            "max-depth",
                            "maximum TeX nesting depth exceeded",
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
                                    label: "max nesting exceeded".into(),
                                },
                            )),
                        });
                    }
                    ctx.depth += 1;
                    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                    let out = if mode.in_text {
                        let mut local_mode = mode;
                        let mut tmp = Vec::new();
                        lower_text_token(
                            tok.clone(),
                            rel_start,
                            src_len,
                            item_abs_start,
                            item_abs_end,
                            is_expanded,
                            stream,
                            &mut local_mode,
                            ctx,
                            &mut tmp,
                        )
                        .await;
                        tmp.into_iter().next()
                    } else {
                        if let Some(a) = alias
                            && !a.is_empty()
                            && let Some(s) = ctx.strict.as_mut()
                        {
                            s.let_alias = Some(a.to_owned());
                        }
                        let mut local_mode = mode;
                        let mut tmp = Vec::new();
                        dispatch_math_command(
                            name,
                            is_frozen_builtin,
                            rel_start,
                            src_len,
                            item_abs_start,
                            item_abs_end,
                            stream,
                            &mut local_mode,
                            ctx,
                            &mut tmp,
                        )
                        .await
                        .or_else(|| tmp.into_iter().next())
                    };
                    ctx.depth -= 1;
                    if out.is_none() && !ctx.has_strict_err() && expand_in_arg_scope {
                        // Macro expanded onto `stream` or zero-item directive (`\relax`) — if macro expanded, loop!
                        if matches!(
                            name,
                            "relax"
                                | "DOTSB"
                                | "DOTSI"
                                | "DOTSX"
                                | "begingroup"
                                | "endgroup"
                                | "begingroupReset"
                                | "begingroupSandbox"
                        ) {
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            return Some(SemanticItem {
                                rel_src_start: rel_start,
                                src_len,
                                node: Arc::new(SemanticNode::new(
                                    src_len,
                                    SemanticKind::Row {
                                        items: Arc::from(&[][..]),
                                        is_brace_scope: false,
                                        edit_zone: false,
                                    },
                                )),
                            });
                        }
                        if !stream.rev_queue.is_empty() {
                            continue;
                        }
                    }
                    return out;
                }
                TokenKind::ControlChar => {
                    let (raw_s, is_frozen_builtin) = split_control_word_name(tok.as_str());
                    let s = if raw_s.is_empty()
                        || matches!(raw_s, "\n" | "\r" | "\u{2028}" | "\u{2029}")
                    {
                        " "
                    } else {
                        raw_s
                    };
                    if ctx.is_strict() && !is_frozen_builtin && !s.is_empty() {
                        let maybe_user = ctx.engine.as_deref_mut().and_then(|eng| {
                            match eng.resolve_math_cmd(s, item_abs_end as usize) {
                                Ok(super::pkg_catalog::CmdLookup::UserMacro(m))
                                    if !m.is_undefined_tombstone() =>
                                {
                                    Some(Ok(m))
                                }
                                Err(e) => Some(Err(e)),
                                _ => None,
                            }
                        });
                        match maybe_user {
                            Some(Err(e)) => {
                                ctx.record_strict_error(e);
                                return None;
                            }
                            Some(Ok(mac)) => {
                                if expand_in_arg_scope {
                                    return Some(
                                        lower_unbraced_macro_arg(
                                            tok,
                                            rel_start,
                                            src_len,
                                            item_abs_start,
                                            item_abs_end,
                                            mode,
                                            ctx,
                                            capture_hsize,
                                        )
                                        .await,
                                    );
                                }
                                if !ctx.check_max_macros(true, item_abs_end as usize) {
                                    return None;
                                }
                                ctx.budget.expansions += 1;
                                let cs_disp = format!("\\{s}");
                                let (expanded_toks, total_end) = expand_macro_invocation_named(
                                    &mac, &cs_disp, stream, rel_start, src_len, ctx,
                                )?;
                                stream.push_expanded_tokens_with_origin(
                                    &expanded_toks,
                                    rel_start,
                                    total_end.saturating_sub(rel_start),
                                    item_abs_start,
                                    stream.last_abs_end,
                                );
                                continue;
                            }
                            None => {}
                        }
                    } else if !is_frozen_builtin
                        && !s.is_empty()
                        && let Some(mac) = ctx.probe_macro(s)
                    {
                        if ctx.budget.expansions >= MAX_EXPANSIONS {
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
                            return Some(
                                lower_unbraced_macro_arg(
                                    tok,
                                    rel_start,
                                    src_len,
                                    item_abs_start,
                                    item_abs_end,
                                    mode,
                                    ctx,
                                    capture_hsize,
                                )
                                .await,
                            );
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
                            item_abs_start,
                            item_abs_end,
                            is_expanded,
                            stream,
                            &mut local_mode,
                            ctx,
                            &mut tmp,
                        )
                        .await;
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
                            node: Arc::new(SemanticNode::new(
                                total_len,
                                SemanticKind::Penalty(-10_000),
                            )),
                        });
                    }
                    if s == "*" {
                        let times_item = make_symbol_item(
                            '\u{00D7}',
                            SemAtomClass::Bin,
                            SymKind::Fixed,
                            0,
                            src_len,
                            mode,
                            ctx,
                        );
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        return Some(SemanticItem {
                            rel_src_start: rel_start,
                            src_len,
                            node: Arc::new(SemanticNode::new(
                                src_len,
                                SemanticKind::Discretionary(times_item),
                            )),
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
                    if ctx.is_strict() {
                        if let Some(it) = try_render_noundefined(s, rel_start, src_len, ctx) {
                            return Some(it);
                        }
                        ctx.strict_err_at(
                            "UndefinedControlSequence",
                            format!("Undefined control sequence \\{s}"),
                            item_abs_end as usize,
                        );
                        return None;
                    }
                    let ch = s.chars().next().unwrap_or('?');
                    return Some(make_math_char_item(ch, rel_start, src_len, mode, ctx));
                }
                _ => {
                    if ctx.is_strict() && !mode.in_text && tok.as_str().chars().count() == 1 {
                        let ch = tok.as_str().chars().next().unwrap();
                        if let Some(act_mac) = ctx
                            .engine
                            .as_ref()
                            .and_then(|e| e.lookup_active_char(ch))
                            .cloned()
                        {
                            if expand_in_arg_scope {
                                return Some(
                                    lower_unbraced_macro_arg(
                                        tok,
                                        rel_start,
                                        src_len,
                                        item_abs_start,
                                        item_abs_end,
                                        mode,
                                        ctx,
                                        capture_hsize,
                                    )
                                    .await,
                                );
                            }
                            if !ctx.check_max_macros(true, item_abs_end as usize) {
                                return None;
                            }
                            ctx.budget.expansions += 1;
                            let ch_s = ch.to_string();
                            let (exp_toks, tot_end) = expand_macro_invocation_named(
                                &act_mac, &ch_s, stream, rel_start, src_len, ctx,
                            )?;
                            stream.push_expanded_tokens_with_origin(
                                &exp_toks,
                                rel_start,
                                tot_end.saturating_sub(rel_start),
                                item_abs_start,
                                stream.last_abs_end,
                            );
                            continue;
                        }
                    }
                    if mode.in_text {
                        let ch = tok.as_str().chars().next().unwrap_or(' ');
                        return Some(make_text_char_item(ch, rel_start, src_len, mode, ctx));
                    }
                    if tok.as_str() == ":" && ctx.engine.as_ref().is_some_and(|e| e.centercolon()) {
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                        let colon_sym = make_symbol_item(
                            ':',
                            SemAtomClass::Ord,
                            SymKind::Fixed,
                            0,
                            src_len,
                            mode,
                            ctx,
                        );
                        let op_node = Arc::new(SemanticNode::new(
                            src_len,
                            SemanticKind::OpAtom {
                                large_ch: None,
                                small_ch: None,
                                label: None,
                                body: Some(colon_sym),
                                limits: SemLimits::AutoDisp,
                            },
                        ));
                        return Some(SemanticItem {
                            rel_src_start: rel_start,
                            src_len,
                            node: Arc::new(SemanticNode::new(
                                src_len,
                                SemanticKind::ClassOverride {
                                    class: SemAtomClass::Rel,
                                    body: SemanticItem {
                                        rel_src_start: 0,
                                        src_len,
                                        node: op_node,
                                    },
                                },
                            )),
                        });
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
async fn read_optional_bracket_math_arg(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    read_optional_bracket_math_arg_checked("\\command", stream, mode, ctx).await
}

async fn read_optional_bracket_math_arg_checked(
    cs_display: &str,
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
    let mut closed = false;

    while let Some(it) = stream.next() {
        end_rel = end_rel.max(it.rel_start().saturating_add(it.src_len()));
        if let StreamItem::Cst {
            elem: CstElement::Node(n),
            rel_start: ns,
            src_len: nl,
        } = &it
            && n.kind == NodeKind::MalformedScope
        {
            let mut flat = Vec::new();
            flatten_elements_to_tokens(&[CstElement::Node(Arc::clone(n))], &mut flat);
            stream.push_expanded_tokens(&flat, *ns, *nl);
            continue;
        }
        if let Some(tok) = it.as_token() {
            match tok.kind() {
                TokenKind::OpenBrace => brace_depth += 1,
                TokenKind::CloseBrace => {
                    if brace_depth == 0 && ctx.is_strict() {
                        ctx.strict_err_at(
                            "ExtraCloseLooking",
                            "Extra close brace while looking for ']'",
                            stream.err_offset(ctx),
                        );
                        return None;
                    }
                    brace_depth = brace_depth.saturating_sub(1);
                }
                TokenKind::CloseBracket if brace_depth == 0 => {
                    closed = true;
                    break;
                }
                _ => {}
            }
        }
        bracket_items.push(it.rebased(start_rel));
    }

    if ctx.is_strict() && !closed {
        ctx.strict_err_at(
            "MissingCloseBracket",
            format!("Could not find closing ']' for argument to {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
    }

    let mut inner_stream = TokenStream::from_items(bracket_items);
    let saved_abs = ctx.scope_abs_base;
    let issue_mark = ctx.rel_issues.len();
    ctx.scope_abs_base = saved_abs.saturating_add(start_rel);
    let saved_grp = ctx.enter_local_group();
    let (inner_items, _) = lower_stream_until(&mut inner_stream, mode, ctx, StopCond::None).await;
    ctx.exit_local_group(saved_grp);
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
async fn read_radical_bracket_deg(
    cs_display: &str,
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
    let mut bracket_depth = 0usize;
    let mut closed = false;

    while let Some(it) = stream.next() {
        end_rel = end_rel.max(it.rel_start().saturating_add(it.src_len()));
        if let StreamItem::Cst {
            elem: CstElement::Node(n),
            rel_start: ns,
            src_len: nl,
        } = &it
            && n.kind == NodeKind::MalformedScope
        {
            let mut flat = Vec::new();
            flatten_elements_to_tokens(&[CstElement::Node(Arc::clone(n))], &mut flat);
            stream.push_expanded_tokens(&flat, *ns, *nl);
            continue;
        }
        if let Some(tok) = it.as_token() {
            match tok.kind() {
                TokenKind::OpenBrace => brace_depth += 1,
                TokenKind::CloseBrace => {
                    if brace_depth == 0 && ctx.is_strict() {
                        ctx.strict_err_at(
                            "ExtraCloseLooking",
                            "Extra close brace while looking for ']'",
                            stream.err_offset(ctx),
                        );
                        return None;
                    }
                    brace_depth = brace_depth.saturating_sub(1);
                }
                TokenKind::OpenBracket if brace_depth == 0 && ctx.is_strict() => {
                    bracket_depth += 1;
                }
                TokenKind::CloseBracket if brace_depth == 0 => {
                    if bracket_depth == 0 {
                        closed = true;
                        break;
                    }
                    bracket_depth -= 1;
                }
                _ => {}
            }
        }
        bracket_items.push(it.rebased(start_rel));
    }

    if ctx.is_strict() && !closed {
        ctx.strict_err_at(
            "MissingCloseBracket",
            format!("Could not find closing ']' for argument to {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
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
    let saved_grp = ctx.enter_local_group();
    ctx.install_macro(
        "@in_root".into(),
        MacroDef::simple(0, None, Arc::from(&[][..])),
        false,
    );
    let (inner_items, _) = lower_stream_until(&mut inner_stream, mode, ctx, StopCond::None).await;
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
    let up_mu = read_shift(ctx, "@uproot");
    let left_mu = read_shift(ctx, "@leftroot");
    ctx.exit_local_group(saved_grp);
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
        || extra_pkgs::is_extra_pkg_command(name)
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
        || match_mathtools_colon(name, false).is_some()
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
                | "array"
                | "matrix"
                | "pmatrix"
                | "cases"
                | "eqalign"
                | "eqalignno"
                | "leqalignno"
                | "displaylines"
                | "notChar"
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
    expand_macro_invocation_named(mac, "\\macro", stream, call_start, call_len, ctx)
}

pub(super) fn expand_macro_invocation_named(
    mac: &MacroDef,
    cs_display: &str,
    stream: &mut TokenStream,
    call_start: u32,
    call_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<(Vec<CstToken>, u32)> {
    let mut end_rel = call_start.saturating_add(call_len);
    let mut args: [Vec<CstToken>; 9] = Default::default();

    if let Some(ref pat) = mac.pattern {
        // Delimited `\def` template matching (`\def\pair(#1,#2){...}`).
        stream.skip_ws_and_comments();
        let mut p_idx = 0usize;
        while p_idx < pat.len() {
            match &pat[p_idx] {
                DefPatPart::Literal(lit) => {
                    if !ctx.is_strict() {
                        stream.skip_ws_and_comments();
                    }
                    if let Some(StreamItem::Cst {
                        elem: CstElement::Node(n),
                        ..
                    }) = stream.peek()
                        && n.kind == NodeKind::MalformedScope
                    {
                        let consumed = stream.next().unwrap();
                        let n_start = consumed.rel_start();
                        let n_len = consumed.src_len();
                        if let StreamItem::Cst {
                            elem: CstElement::Node(node),
                            ..
                        } = consumed
                        {
                            let mut node_toks = Vec::new();
                            flatten_elements_to_tokens(&[CstElement::Node(node)], &mut node_toks);
                            stream.push_expanded_tokens(&node_toks, n_start, n_len);
                        }
                    }
                    if lit == " " {
                        if let Some(it) = stream.peek()
                            && it
                                .as_token()
                                .is_some_and(|t| t.kind() == TokenKind::Whitespace)
                        {
                            let consumed = stream.next().unwrap();
                            end_rel = end_rel.max(consumed.rel_start() + consumed.src_len());
                            p_idx += 1;
                            continue;
                        }
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "MismatchUseDef",
                                format!("Use of {cs_display} doesn't match its definition"),
                                stream.err_offset(ctx),
                            );
                            return None;
                        }
                        p_idx += 1;
                        continue;
                    }
                    let matches_lit =
                        stream
                            .peek()
                            .and_then(StreamItem::as_token)
                            .is_some_and(|t| {
                                if t.as_str() == lit {
                                    return true;
                                }
                                if lit == "\\ " && t.kind() == TokenKind::ControlChar {
                                    let suf = t.as_str().strip_prefix('\\').unwrap_or("");
                                    return suf.is_empty()
                                        || matches!(
                                            suf,
                                            " " | "\n" | "\r" | "\u{2028}" | "\u{2029}"
                                        );
                                }
                                false
                            });
                    if matches_lit {
                        let consumed = stream.next().unwrap();
                        end_rel = end_rel.max(consumed.rel_start() + consumed.src_len());
                    } else if ctx.is_strict() {
                        ctx.strict_err_at(
                            "MismatchUseDef",
                            format!("Use of {cs_display} doesn't match its definition"),
                            stream.err_offset(ctx),
                        );
                        return None;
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
                        let mut matched_delim = false;
                        while let Some(it) = stream.next() {
                            end_rel = end_rel.max(it.rel_start() + it.src_len());
                            match it {
                                StreamItem::Cst {
                                    elem: CstElement::Node(n),
                                    rel_start: n_start,
                                    src_len: n_len,
                                } => {
                                    let mut node_toks = Vec::new();
                                    flatten_elements_to_tokens(
                                        &[CstElement::Node(n)],
                                        &mut node_toks,
                                    );
                                    stream.push_expanded_tokens(&node_toks, n_start, n_len);
                                    continue;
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
                                                && (collected[base + j].as_str() == delim_seq[j]
                                                    || (delim_seq[j] == " "
                                                        && collected[base + j].kind()
                                                            == TokenKind::Whitespace))
                                        });
                                        if matched {
                                            collected.truncate(base);
                                            p_idx += k; // consumed all `k` delimiter literals!
                                            matched_delim = true;
                                            break;
                                        }
                                    }
                                }
                            }
                            if !ctx.is_strict() && collected.len() > super::MAX_SUBST_TOKENS {
                                ctx.issue(
                                    "macro-buffer",
                                    "macro argument token buffer limit exceeded",
                                    call_start,
                                    call_len,
                                );
                                return None;
                            }
                        }
                        if ctx.is_strict() && !matched_delim {
                            if brace_depth > 0 {
                                let off = ctx
                                    .strict
                                    .as_ref()
                                    .map_or(stream.last_abs_end as usize, |s| {
                                        s.fallback_err_offset.unwrap_or(s.source_len)
                                    });
                                ctx.strict_err_at("MissingCloseBrace", "Missing close brace", off);
                            } else {
                                ctx.strict_err_at(
                                    "RunawayArgument",
                                    format!("Runaway argument for {cs_display}?"),
                                    stream.err_offset(ctx),
                                );
                            }
                            return None;
                        }
                        args[slot_idx] = unwrap_single_outer_brace_group(collected);
                    } else if ctx.is_strict() {
                        let (toks, arg_end) =
                            read_braced_or_single_tokens_checked(cs_display, stream, end_rel, ctx)?;
                        end_rel = end_rel.max(arg_end);
                        args[slot_idx] = toks;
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
            if ctx.is_strict() {
                let opt = read_optional_bracket_checked(stream, end_rel, ctx);
                if ctx.has_strict_err() {
                    return None;
                }
                if let Some((opt_str, opt_end)) = opt {
                    end_rel = end_rel.max(opt_end);
                    args[0] = lex_tokens(&opt_str);
                } else {
                    args[0] = default_arg1.to_vec();
                }
            } else if let Some((opt_str, opt_end)) = read_optional_bracket_str(stream) {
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
            if ctx.is_strict() {
                let (toks, arg_end) =
                    read_braced_or_single_tokens_checked(cs_display, stream, end_rel, ctx)?;
                end_rel = end_rel.max(arg_end);
                args[usize::from(p)] = toks;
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
                args[usize::from(p)] = toks;
            } else {
                ctx.issue("macro-arg", "missing macro argument", call_start, call_len);
            }
        }
    }

    if ctx.is_strict() {
        let count = usize::from(mac.num_params.min(9));
        let subst_toks =
            substitute_macro_tokens_strict(&mac.body, &args[..count], ctx, stream.err_offset(ctx))?;
        return Some((subst_toks, end_rel));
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

/// Strict equivalent of `read_braced_or_single_tokens` that reports `MissingArgFor`,
/// `ExtraCloseMissingOpen`, or `MissingCloseBrace` with exact MathJax offsets.
pub(super) fn read_braced_or_single_tokens_checked(
    caller_cs: &str,
    stream: &mut TokenStream,
    fallback_end: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<(Vec<CstToken>, u32)> {
    stream.skip_ws_and_comments();
    let Some(peek) = stream.peek() else {
        ctx.strict_err_at(
            "MissingArgFor",
            format!("Missing argument for {caller_cs}"),
            stream.err_offset(ctx),
        );
        return None;
    };
    if let StreamItem::Cst {
        elem: CstElement::Node(n),
        ..
    } = peek
        && n.kind == NodeKind::MalformedScope
    {
        let consumed = stream.next().unwrap();
        let n_start = consumed.rel_start();
        let n_len = consumed.src_len();
        if let StreamItem::Cst {
            elem: CstElement::Node(node),
            ..
        } = consumed
        {
            let mut node_toks = Vec::new();
            flatten_elements_to_tokens(&[CstElement::Node(node)], &mut node_toks);
            stream.push_expanded_tokens(&node_toks, n_start, n_len);
        }
    }
    let Some(peek2) = stream.peek() else {
        ctx.strict_err_at(
            "MissingArgFor",
            format!("Missing argument for {caller_cs}"),
            stream.err_offset(ctx),
        );
        return None;
    };
    let is_open_brace = peek2
        .as_token()
        .is_some_and(|t| t.kind() == TokenKind::OpenBrace);
    let is_close_brace = peek2
        .as_token()
        .is_some_and(|t| t.kind() == TokenKind::CloseBrace);
    if is_close_brace {
        let close = stream.next().unwrap();
        ctx.strict_err_at(
            "ExtraCloseMissingOpen",
            "Extra close brace or missing open brace",
            close.abs_end(ctx.scope_abs_base) as usize,
        );
        return None;
    }
    let res = read_braced_or_single_tokens(stream, fallback_end);
    if res.is_none() && is_open_brace {
        let off = ctx
            .strict
            .as_ref()
            .map_or(stream.last_abs_end as usize, |s| {
                s.fallback_err_offset.unwrap_or(s.source_len)
            });
        ctx.strict_err_at("MissingCloseBrace", "Missing close brace", off);
    }
    res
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

fn read_strict_cs_name_argument(
    cs_display: &str,
    cmd_end: u32,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<String> {
    let (raw, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
    let err_off = stream.err_offset(ctx);
    let trimmed = raw.trim();
    let cs = trimmed.strip_prefix('\\').unwrap_or(trimmed);
    let valid =
        cs.chars().count() == 1 || (!cs.is_empty() && cs.bytes().all(|b| b.is_ascii_alphabetic()));
    if !valid {
        ctx.strict_err_at(
            "IllegalControlSequenceName",
            format!("Illegal control sequence name for {cs_display}"),
            err_off,
        );
        return None;
    }
    if ctx
        .engine
        .as_ref()
        .is_some_and(|e| e.is_protected_macro(cs))
    {
        ctx.strict_err_at(
            "ProtectedMacro",
            format!("The control sequence \\{cs} can't be redefined"),
            err_off,
        );
        return None;
    }
    Some(cs.to_owned())
}

fn read_strict_direct_cs_name(
    cmd_label: &str,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<String> {
    stream.skip_ws_and_comments();
    let starts_with_cs = stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| matches!(t.kind(), TokenKind::ControlWord | TokenKind::ControlChar));
    if !starts_with_cs {
        ctx.strict_err_at(
            "MissingCS",
            format!("{cmd_label} must be followed by a control sequence"),
            stream.err_offset(ctx),
        );
        return None;
    }
    let it = stream.next().unwrap();
    let err_off = stream.err_offset(ctx);
    let raw = it.as_token().unwrap().as_str();
    let after_bs = raw.strip_prefix('\\').unwrap_or(raw);
    let cs = if after_bs.is_empty() || matches!(after_bs, "\n" | "\r" | "\u{2028}" | "\u{2029}") {
        " ".to_owned()
    } else {
        split_control_word_name(raw).0.to_owned()
    };
    if ctx
        .engine
        .as_ref()
        .is_some_and(|e| e.is_protected_macro(&cs))
    {
        ctx.strict_err_at(
            "ProtectedMacro",
            format!("The control sequence \\{cs} can't be redefined"),
            err_off,
        );
        return None;
    }
    Some(cs)
}

fn read_strict_arg_count(
    cs_display: &str,
    cmd_end: u32,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<Option<u8>> {
    let opt = read_optional_bracket_checked(stream, cmd_end, ctx);
    if ctx.has_strict_err() {
        return None;
    }
    let Some((raw_n, _)) = opt else {
        return Some(None);
    };
    let trimmed = raw_n.trim();
    if trimmed.is_empty() {
        return Some(Some(0));
    }
    if !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        ctx.strict_err_at(
            "IllegalParamNumber",
            format!("Illegal number of parameters specified in {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
    }
    Some(Some(trimmed.parse::<u8>().unwrap_or(9).min(9)))
}

fn is_cs_currently_defined_strict(cs: &str, err_off: usize, ctx: &mut LowerCtx<'_, '_>) -> bool {
    let Some(eng) = ctx.engine.as_deref_mut() else {
        return false;
    };
    match eng.resolve_math_cmd(cs, err_off) {
        Ok(super::pkg_catalog::CmdLookup::UserMacro(m)) => !m.is_undefined_tombstone(),
        Ok(super::pkg_catalog::CmdLookup::Builtin(_)) => true,
        _ => false,
    }
}

async fn handle_macro_def_command(
    initial_name: &str,
    cs_display: &str,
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
            && ctx.budget.expansions < MAX_EXPANSIONS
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

    let cmd_end = rel_start.saturating_add(src_len);

    match name {
        "newcommand" | "renewcommand" | "providecommand" => {
            if ctx.is_strict() {
                let Some(cs_name) = read_strict_cs_name_argument(cs_display, cmd_end, stream, ctx)
                else {
                    return;
                };
                let Some(n_opt) = read_strict_arg_count(cs_display, cmd_end, stream, ctx) else {
                    return;
                };
                let default_opt = if n_opt.is_some() {
                    let d = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                    if ctx.has_strict_err() {
                        return;
                    }
                    d
                } else {
                    None
                };
                let Some((body_toks, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                let num_params = n_opt.unwrap_or(0);
                let opt_default = default_opt.map(|s| Arc::from(lex_tokens(&s)));
                let hash = MacroDef::compute_hash(num_params, &opt_default, &None, &body_toks);
                let def = MacroDef {
                    num_params,
                    opt_default,
                    pattern: None,
                    body: body_toks.into(),
                    def_hash128: hash,
                };
                ctx.install_macro(cs_name, def, force_global);
                return;
            }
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
            if ctx.is_strict() {
                let Some(cs_name) = read_strict_direct_cs_name(cs_display, stream, ctx) else {
                    return;
                };
                stream.skip_ws_and_comments();
                let mut pat_parts: Vec<DefPatPart> = Vec::new();
                let mut expected_param = 0u8;
                let mut prior_has_literals = false;
                let mut trailing_ws = false;
                let mut found_open_brace = false;
                while let Some(peek) = stream.peek() {
                    if let StreamItem::Cst {
                        elem: CstElement::Node(n),
                        ..
                    } = peek
                    {
                        if n.kind == NodeKind::BraceScope {
                            found_open_brace = true;
                            break;
                        }
                        let consumed = stream.next().unwrap();
                        let n_start = consumed.rel_start();
                        let n_len = consumed.src_len();
                        if let StreamItem::Cst {
                            elem: CstElement::Node(node),
                            ..
                        } = consumed
                        {
                            let mut node_toks = Vec::new();
                            flatten_elements_to_tokens(&[CstElement::Node(node)], &mut node_toks);
                            stream.push_expanded_tokens(&node_toks, n_start, n_len);
                        }
                        continue;
                    }
                    if peek
                        .as_token()
                        .is_some_and(|t| t.kind() == TokenKind::OpenBrace)
                    {
                        found_open_brace = true;
                        break;
                    }
                    let it = stream.next().unwrap();
                    let Some(tok) = it.as_token() else {
                        continue;
                    };
                    if tok.kind() == TokenKind::Comment {
                        continue;
                    }
                    if tok.kind() == TokenKind::Whitespace {
                        trailing_ws = true;
                        continue;
                    }
                    if tok.kind() == TokenKind::HashMark {
                        if trailing_ws {
                            prior_has_literals = true;
                            pat_parts.push(DefPatPart::Literal(" ".into()));
                            trailing_ws = false;
                        }
                        let next_digit = stream
                            .peek()
                            .and_then(StreamItem::as_token)
                            .filter(|nt| nt.kind() == TokenKind::CharTok && nt.as_str().len() == 1)
                            .and_then(|nt| nt.as_str().chars().next())
                            .and_then(|c| c.to_digit(10))
                            .filter(|&d| (1..=9).contains(&d));
                        let Some(d) = next_digit else {
                            let _ = stream.next();
                            ctx.strict_err_at(
                                "CantUseHash2",
                                format!("Illegal use of # in template for \\{cs_name}"),
                                stream.err_offset(ctx),
                            );
                            return;
                        };
                        stream.next();
                        expected_param += 1;
                        if d as u8 != expected_param {
                            ctx.strict_err_at(
                                "SequentialParam",
                                format!("Parameters for \\{cs_name} must be numbered sequentially"),
                                stream.err_offset(ctx),
                            );
                            return;
                        }
                        pat_parts.push(DefPatPart::Param(expected_param));
                        continue;
                    }
                    if trailing_ws {
                        pat_parts.push(DefPatPart::Literal(" ".into()));
                        trailing_ws = false;
                    }
                    prior_has_literals = true;
                    pat_parts.push(DefPatPart::Literal(tok.as_str().to_owned()));
                }
                if !found_open_brace {
                    ctx.strict_err_at(
                        "MissingReplacementString",
                        format!("Missing replacement string for definition of {cs_display}"),
                        stream.err_offset(ctx),
                    );
                    return;
                }
                if trailing_ws && prior_has_literals {
                    pat_parts.push(DefPatPart::Literal(" ".into()));
                }
                let Some((body_toks, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                let pattern = if prior_has_literals {
                    Some(Arc::from(pat_parts))
                } else {
                    None
                };
                let hash = MacroDef::compute_hash(expected_param, &None, &pattern, &body_toks);
                let def = MacroDef {
                    num_params: expected_param,
                    opt_default: None,
                    pattern,
                    body: body_toks.into(),
                    def_hash128: hash,
                };
                ctx.install_macro(cs_name, def, is_global);
                return;
            }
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
            if ctx.is_strict() {
                let Some(cs_name) = read_strict_direct_cs_name(cs_display, stream, ctx) else {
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
                if let Some(StreamItem::Cst {
                    elem: CstElement::Node(n),
                    ..
                }) = stream.peek()
                {
                    if matches!(n.kind, NodeKind::BraceScope | NodeKind::MalformedScope) {
                        let consumed = stream.next().unwrap();
                        let n_start = consumed.rel_start();
                        let n_len = consumed.src_len();
                        if let StreamItem::Cst {
                            elem: CstElement::Node(node),
                            ..
                        } = consumed
                        {
                            let mut node_toks = Vec::new();
                            flatten_elements_to_tokens(&[CstElement::Node(node)], &mut node_toks);
                            stream.push_expanded_tokens(&node_toks, n_start, n_len);
                        }
                    }
                }
                let next_is_cs = stream
                    .peek()
                    .and_then(StreamItem::as_token)
                    .is_some_and(|t| {
                        matches!(t.kind(), TokenKind::ControlWord | TokenKind::ControlChar)
                    });
                if next_is_cs {
                    let Some(other_cs) = read_strict_direct_cs_name(cs_display, stream, ctx) else {
                        return;
                    };
                    if cs_name == other_cs {
                        return;
                    }
                    let err_off = stream.err_offset(ctx);
                    let lookup = ctx
                        .engine
                        .as_deref_mut()
                        .map(|eng| eng.resolve_math_cmd(&other_cs, err_off));
                    match lookup {
                        Some(Err(e)) => {
                            ctx.record_strict_error(e);
                            return;
                        }
                        Some(Ok(super::pkg_catalog::CmdLookup::UserMacro(mac)))
                            if !mac.is_undefined_tombstone() =>
                        {
                            if let Some(dch) = ctx
                                .engine
                                .as_ref()
                                .and_then(|e| e.resolve_delim(&format!("\\{other_cs}")))
                            {
                                if let Some(eng) = ctx.engine.as_deref_mut() {
                                    eng.define_user_delim(
                                        format!("\\{cs_name}"),
                                        Some(dch),
                                        force_global,
                                    );
                                }
                                ctx.sync_env_from_engine();
                            } else if mac.num_params == 0
                                && mac.opt_default.is_none()
                                && mac.pattern.is_none()
                                && mac.body.len() == 1
                                && let (orig_builtin, true, _) =
                                    split_control_word_with_alias(mac.body[0].as_str())
                            {
                                let rebound = CstToken::new(
                                    mac.body[0].kind(),
                                    &format!("\\@builtin@{orig_builtin}\x1F{cs_name}"),
                                );
                                let body = vec![rebound];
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
                            } else {
                                ctx.install_macro(cs_name, mac, force_global);
                            }
                            return;
                        }
                        Some(Ok(super::pkg_catalog::CmdLookup::Builtin(_))) => {
                            let is_delim_only = matches!(
                                other_cs.as_str(),
                                "lvert"
                                    | "rvert"
                                    | "vert"
                                    | "lVert"
                                    | "rVert"
                                    | "Vert"
                                    | "langle"
                                    | "rangle"
                                    | "lfloor"
                                    | "rfloor"
                                    | "lceil"
                                    | "rceil"
                                    | "lbrace"
                                    | "rbrace"
                                    | "lbrack"
                                    | "rbrack"
                                    | "lparen"
                                    | "rparen"
                                    | "lgroup"
                                    | "rgroup"
                                    | "lmoustache"
                                    | "rmoustache"
                                    | "ulcorner"
                                    | "urcorner"
                                    | "llcorner"
                                    | "lrcorner"
                                    | "{"
                                    | "}"
                                    | "|"
                            );
                            if is_delim_only
                                && let Some(dch) = ctx
                                    .engine
                                    .as_ref()
                                    .and_then(|e| e.resolve_delim(&format!("\\{other_cs}")))
                            {
                                if let Some(eng) = ctx.engine.as_deref_mut() {
                                    eng.define_user_delim(
                                        format!("\\{cs_name}"),
                                        Some(dch),
                                        force_global,
                                    );
                                }
                                ctx.sync_env_from_engine();
                                return;
                            }
                            let tok_kind = if other_cs.chars().count() == 1
                                && !other_cs.as_bytes()[0].is_ascii_alphabetic()
                            {
                                TokenKind::ControlChar
                            } else {
                                TokenKind::ControlWord
                            };
                            let frozen = CstToken::new(
                                tok_kind,
                                &format!("\\@builtin@{other_cs}\x1F{cs_name}"),
                            );
                            let body = vec![frozen];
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
                            return;
                        }
                        _ => {
                            if let Some(dch) = ctx
                                .engine
                                .as_ref()
                                .and_then(|e| e.resolve_delim(&format!("\\{other_cs}")))
                            {
                                if let Some(eng) = ctx.engine.as_deref_mut() {
                                    eng.define_user_delim(
                                        format!("\\{cs_name}"),
                                        Some(dch),
                                        force_global,
                                    );
                                }
                                ctx.sync_env_from_engine();
                                return;
                            }
                            ctx.install_macro(
                                cs_name.clone(),
                                MacroDef::undefined_tombstone(),
                                force_global,
                            );
                            if let Some(eng) = ctx.engine.as_deref_mut() {
                                eng.define_user_delim(format!("\\{cs_name}"), None, force_global);
                            }
                            ctx.sync_env_from_engine();
                            return;
                        }
                    }
                }
                let rhs_tok = stream
                    .next()
                    .and_then(|it| it.as_token().cloned())
                    .unwrap_or_else(|| CstToken::new(TokenKind::Whitespace, " "));
                let ch = rhs_tok.as_str().chars().next().unwrap_or(' ');
                let ch_s = ch.to_string();
                let rest_s = &rhs_tok.as_str()[ch.len_utf8()..];
                if !rest_s.is_empty() {
                    let rem_toks = lex_tokens(rest_s);
                    stream.push_expanded_tokens(&rem_toks, cmd_end, 0);
                }
                if let Some(dch) = ctx.engine.as_ref().and_then(|e| e.resolve_delim(&ch_s)) {
                    if let Some(eng) = ctx.engine.as_deref_mut() {
                        eng.define_user_delim(format!("\\{cs_name}"), Some(dch), force_global);
                    }
                    ctx.sync_env_from_engine();
                    return;
                }
                let body = lex_tokens(&ch_s);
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
                return;
            }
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
            let cs_name = if ctx.is_strict() {
                let Some(c) = read_strict_cs_name_argument(cs_display, cmd_end, stream, ctx) else {
                    return;
                };
                c
            } else {
                let Some(c) = read_control_sequence_name(stream) else {
                    return;
                };
                c
            };
            let op_toks = if ctx.is_strict() {
                let Some((t, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                t
            } else {
                let Some((t, _)) = read_raw_token_group(stream) else {
                    return;
                };
                t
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
            if ctx.is_strict() {
                let Some(cs_name) = read_strict_cs_name_argument(cs_display, cmd_end, stream, ctx)
                else {
                    return;
                };
                let Some((open_toks, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                let Some((close_toks, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                let err_off = stream.err_offset(ctx);
                if is_cs_currently_defined_strict(&cs_name, err_off, ctx) {
                    ctx.strict_err_at(
                        "CommadExists",
                        format!("Command \\{cs_name} already defined"),
                        err_off,
                    );
                    return;
                }
                let mut body = Vec::new();
                body.push(CstToken::new(
                    TokenKind::ControlWord,
                    &format!("\\@builtin@__paired\x1F{cs_name}"),
                ));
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
                return;
            }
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
            if ctx.is_strict() {
                let Some(cs_name) = read_strict_cs_name_argument(cs_display, cmd_end, stream, ctx)
                else {
                    return;
                };
                let Some(n_opt) = read_strict_arg_count(cs_display, cmd_end, stream, ctx) else {
                    return;
                };
                let n_params = n_opt.unwrap_or(0);
                let pre_toks = if is_xpp {
                    let Some((t, _)) =
                        read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                    else {
                        return;
                    };
                    t
                } else {
                    Vec::new()
                };
                let Some((open_toks, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                let Some((close_toks, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                let post_toks = if is_xpp {
                    let Some((t, _)) =
                        read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                    else {
                        return;
                    };
                    t
                } else {
                    Vec::new()
                };
                let Some((tmpl_toks, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                let err_off = stream.err_offset(ctx);
                if is_cs_currently_defined_strict(&cs_name, err_off, ctx) {
                    ctx.strict_err_at(
                        "CommadExists",
                        format!("Command \\{cs_name} already defined"),
                        err_off,
                    );
                    return;
                }
                let escape_hashes = |toks: Vec<CstToken>| -> Vec<CstToken> {
                    let mut out = Vec::with_capacity(toks.len() + 2);
                    for t in toks {
                        if t.kind() == TokenKind::HashMark {
                            out.push(t.clone());
                        }
                        out.push(t);
                    }
                    out
                };
                let mut body = Vec::new();
                body.push(CstToken::new(
                    TokenKind::ControlWord,
                    &format!("\\@builtin@__pairedx\x1F{cs_name}"),
                ));
                for grp in [
                    vec![CstToken::new(TokenKind::CharTok, &n_params.to_string())],
                    escape_hashes(pre_toks),
                    open_toks,
                    close_toks,
                    escape_hashes(post_toks),
                    escape_hashes(tmpl_toks),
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
                return;
            }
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
            let escape_hashes = |toks: Vec<CstToken>| -> Vec<CstToken> {
                let mut out = Vec::with_capacity(toks.len() + 2);
                for t in toks {
                    if t.kind() == TokenKind::HashMark {
                        out.push(t.clone());
                    }
                    out.push(t);
                }
                out
            };
            let mut body = Vec::new();
            body.push(CstToken::new(TokenKind::ControlWord, "\\__pairedx"));
            for grp in [
                vec![CstToken::new(TokenKind::CharTok, &n_params.to_string())],
                escape_hashes(pre_toks),
                open_toks,
                close_toks,
                escape_hashes(post_toks),
                escape_hashes(tmpl_toks),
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
            if ctx.is_strict() {
                let Some((cs_raw, _)) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let Some((space_raw, _)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let Some((chr_raw, _)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let err_off = stream.err_offset(ctx);
                let cs_rest = cs_raw.strip_prefix('\\');
                let cs_valid = cs_rest.is_some_and(|r| {
                    r.chars().count() == 1
                        || (!r.is_empty() && r.bytes().all(|b| b.is_ascii_alphabetic()))
                });
                if !cs_valid {
                    ctx.strict_err_at(
                        "NewextarrowArg1",
                        format!("First argument to {cs_display} must be a control sequence name"),
                        err_off,
                    );
                    return;
                }
                let cs_name = cs_rest.unwrap().to_owned();
                let sp_ok = space_raw.split_once(',').and_then(|(a, b)| {
                    (!a.is_empty()
                        && !b.is_empty()
                        && a.bytes().all(|x| x.is_ascii_digit())
                        && b.bytes().all(|x| x.is_ascii_digit()))
                    .then(|| {
                        (
                            a.parse::<f32>().unwrap_or(0.0) as u16,
                            b.parse::<f32>().unwrap_or(0.0) as u16,
                        )
                    })
                });
                let Some((l_mu, r_mu)) = sp_ok else {
                    ctx.strict_err_at(
                        "NewextarrowArg2",
                        format!("Second argument to {cs_display} must be two integers separated by a comma"),
                        err_off,
                    );
                    return;
                };
                let code_u32 = if let Some(hex) = chr_raw
                    .strip_prefix("0x")
                    .or_else(|| chr_raw.strip_prefix("0X"))
                {
                    (!hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
                        .then(|| u32::from_str_radix(hex, 16).ok())
                        .flatten()
                } else {
                    (!chr_raw.is_empty() && chr_raw.bytes().all(|b| b.is_ascii_digit()))
                        .then(|| chr_raw.parse::<u32>().ok())
                        .flatten()
                };
                let Some(code) = code_u32 else {
                    ctx.strict_err_at(
                        "NewextarrowArg3",
                        format!(
                            "Third argument to {cs_display} must be a unicode character number"
                        ),
                        err_off,
                    );
                    return;
                };
                if ctx
                    .engine
                    .as_ref()
                    .is_some_and(|e| e.is_protected_macro(&cs_name))
                {
                    ctx.strict_err_at(
                        "ProtectedMacro",
                        format!("The control sequence \\{cs_name} can't be redefined"),
                        err_off,
                    );
                    return;
                }
                let ch = char::from_u32(code).unwrap_or('\u{2192}');
                let mut body = Vec::new();
                body.push(CstToken::new(
                    TokenKind::ControlWord,
                    &format!("\\@builtin@__extarrow\x1F{cs_name}"),
                ));
                body.push(CstToken::new(TokenKind::OpenBrace, "{"));
                body.extend(lex_tokens(&format!("{ch}@{l_mu},{r_mu}")));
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
                return;
            }
            let Some(cs_name) = read_control_sequence_name(stream) else {
                return;
            };
            let (space_str, _) = read_braced_str(stream).unwrap_or_default();
            let mut sp_parts = space_str.split(',');
            let l_mu = sp_parts
                .next()
                .and_then(|s| s.trim().parse::<f32>().ok())
                .unwrap_or(0.0) as u16;
            let r_mu = sp_parts
                .next()
                .and_then(|s| s.trim().parse::<f32>().ok())
                .unwrap_or(0.0) as u16;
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
            body.extend(lex_tokens(&format!("{ch}@{l_mu},{r_mu}")));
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
            let star = consume_optional_star(stream);
            if ctx.is_strict() {
                let Some(cs_name) = read_strict_direct_cs_name(cs_display, stream, ctx) else {
                    return;
                };
                let second_label = format!("{cs_display}\\{cs_name}");
                let Some(boxer_name) = read_strict_direct_cs_name(&second_label, stream, ctx)
                else {
                    return;
                };
                let err_off = stream.err_offset(ctx);
                if is_cs_currently_defined_strict(&cs_name, err_off, ctx) {
                    ctx.strict_err_at(
                        "AlreadyDefined",
                        format!("\\{cs_name} is already defined"),
                        err_off,
                    );
                    return;
                }
                let star_s = if star { "1" } else { "0" };
                let mut body = Vec::new();
                body.push(CstToken::new(
                    TokenKind::ControlWord,
                    &format!("\\@builtin@__aboxed\x1F{cs_name}"),
                ));
                body.push(CstToken::new(TokenKind::OpenBrace, "{"));
                body.extend(lex_tokens(&boxer_name));
                body.push(CstToken::new(TokenKind::CloseBrace, "}"));
                body.push(CstToken::new(TokenKind::OpenBrace, "{"));
                body.push(CstToken::new(TokenKind::CharTok, star_s));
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
                return;
            }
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
            if ctx.is_strict() {
                let Some((col_str, _)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let n_opt = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                if ctx.has_strict_err() {
                    return;
                }
                let n_str = n_opt.unwrap_or_else(|| "0".into());
                let Some((spec_str, _)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let err_off = stream.err_offset(ctx);
                let mut chars = col_str.chars();
                let (Some(ch), None) = (chars.next(), chars.next()) else {
                    ctx.strict_err_at(
                        "BadColumnName",
                        format!("Column specifier must be exactly one character: {col_str}"),
                        err_off,
                    );
                    return;
                };
                let Some(count) = (!n_str.is_empty() && n_str.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| n_str.parse::<usize>().ok())
                    .flatten()
                else {
                    ctx.strict_err_at(
                        "PositiveIntegerArg",
                        format!("Argument to {n_str} must be a positive integer"),
                        err_off,
                    );
                    return;
                };
                if let Some(eng) = ctx.engine.as_deref_mut() {
                    eng.define_col(ch, count, spec_str.clone(), force_global);
                }
                if let Some(s) = ctx.strict.as_mut() {
                    s.defined_cols.insert(ch, (count, spec_str.clone()));
                }
                ctx.install_macro(
                    format!("@coltype@{ch}"),
                    MacroDef::simple(count.min(9) as u8, None, lex_tokens(&spec_str).into()),
                    force_global,
                );
                return;
            }
            let Some((col_str, _)) = read_braced_str(stream) else {
                return;
            };
            let n_params = read_optional_bracket_str(stream)
                .and_then(|(s, _)| s.trim().parse::<u8>().ok())
                .unwrap_or(0)
                .min(9);
            let Some((body_toks, _)) = read_raw_token_group(stream) else {
                return;
            };
            if let Some(ch) = col_str.trim().chars().next() {
                ctx.install_macro(
                    format!("@coltype@{ch}"),
                    MacroDef::simple(n_params, None, body_toks.into()),
                    force_global,
                );
            }
        }
        "newtagform" | "renewtagform" => {
            if ctx.is_strict() {
                let renew = name == "renewtagform";
                let Some((tf_raw, _)) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let id = tf_raw.trim().to_owned();
                if id.is_empty() {
                    ctx.strict_err_at(
                        "InvalidTagFormID",
                        "Tag form name can't be empty",
                        stream.err_offset(ctx),
                    );
                    return;
                }
                let fmt_opt = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                if ctx.has_strict_err() {
                    return;
                }
                let fmt_str = fmt_opt.unwrap_or_default().trim().to_owned();
                let Some((left_str, _)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let Some((right_str, _)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let err_off = stream.err_offset(ctx);
                let exists = id == "default"
                    || ctx
                        .engine
                        .as_ref()
                        .is_some_and(|e| e.tag_forms.contains_key(&id));
                if !renew && exists {
                    ctx.strict_err_at(
                        "DuplicateTagForm",
                        format!("Duplicate tag form: {id}"),
                        err_off,
                    );
                    return;
                }
                if renew && !exists {
                    ctx.strict_err_at(
                        "UndefinedTagForm",
                        format!("Undefined tag form: {id}"),
                        err_off,
                    );
                    return;
                }
                let Some(left_item) =
                    lower_strict_text_piece(&left_str, FontChoice::Roman, err_off, ctx).await
                else {
                    return;
                };
                let Some(right_item) =
                    lower_strict_text_piece(&right_str, FontChoice::Roman, err_off, ctx).await
                else {
                    return;
                };
                if let Some(eng) = ctx.engine.as_deref_mut() {
                    eng.tag_forms.insert(
                        id,
                        crate::semantic::TagFormSpec {
                            left_source: left_str,
                            left: left_item,
                            right_source: right_str,
                            right: right_item,
                            format: fmt_str,
                        },
                    );
                }
                return;
            }
            let Some((tf_name, _)) = read_braced_str(stream) else {
                return;
            };
            let fmt_str = read_optional_bracket_str(stream)
                .map(|(s, _)| s.trim().to_string())
                .unwrap_or_default();
            let (left_str, _) = read_braced_str(stream).unwrap_or_default();
            let (right_str, _) = read_braced_str(stream).unwrap_or_default();
            let encoded = format!("{fmt_str}\x1F{left_str}\x1F{right_str}");
            ctx.install_macro(
                format!("@tagform@{}", tf_name.trim()),
                MacroDef::simple(0, None, lex_tokens(&encoded).into()),
                force_global,
            );
        }
        "usetagform" => {
            if ctx.is_strict() {
                let Some((tf_raw, _)) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let err_off = stream.err_offset(ctx);
                let id = tf_raw.trim();
                let known = ctx
                    .engine
                    .as_ref()
                    .is_some_and(|e| e.tag_forms.contains_key(id));
                if !id.is_empty() && id != "default" && !known {
                    ctx.strict_err_at(
                        "UndefinedTagForm",
                        format!("Undefined tag form: {id}"),
                        err_off,
                    );
                    return;
                }
                if let Some(eng) = ctx.engine.as_deref_mut() {
                    eng.active_tag_form = if id.is_empty() {
                        "default".into()
                    } else {
                        id.to_owned()
                    };
                }
                return;
            }
            if let Some((tf_name, _)) = read_braced_str(stream) {
                let name_trimmed = tf_name.trim();
                let target = if name_trimmed.is_empty() {
                    "default"
                } else {
                    name_trimmed
                };
                ctx.install_macro(
                    "@active_tagform".to_string(),
                    MacroDef::simple(0, None, lex_tokens(target).into()),
                    force_global,
                );
            }
        }
        "mathtoolsset" => {
            let _ = read_braced_str(stream);
        }
        "newenvironment" | "renewenvironment" => {
            if ctx.is_strict() {
                let Some((env_raw, _)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let Some(n_opt) = read_strict_arg_count(cs_display, cmd_end, stream, ctx) else {
                    return;
                };
                let default_opt = if n_opt.is_some() {
                    let d = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                    if ctx.has_strict_err() {
                        return;
                    }
                    d
                } else {
                    None
                };
                let Some((open_toks, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                let Some((close_toks, _)) =
                    read_braced_or_single_tokens_checked(cs_display, stream, cmd_end, ctx)
                else {
                    return;
                };
                let num_params = n_opt.unwrap_or(0);
                let opt_default: Option<Arc<[CstToken]>> =
                    default_opt.map(|s| lex_tokens(&s).into());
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
                ctx.install_env(env_raw.trim().to_owned(), def, force_global);
                return;
            }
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
            ctx.install_env(env_name.trim().to_owned(), def, force_global);
        }
        "definecolor" => {
            if ctx.is_strict() {
                let Some((cname, _)) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let Some((model, _)) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let Some((spec, _)) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return;
                };
                let err_off = stream.err_offset(ctx);
                let Some(paint) =
                    resolve_strict_color_paint(model.trim(), spec.trim(), true, err_off, ctx)
                else {
                    return;
                };
                ctx.install_color(cname.trim().to_owned(), paint);
                return;
            }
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
                if ctx.budget.expansions >= MAX_EXPANSIONS {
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

pub(super) fn consume_optional_star(stream: &mut TokenStream) -> bool {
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
        if let Some(custom) = ctx.probe_color(spec_trim) {
            return custom;
        }
        if spec_trim.starts_with('#') {
            if let Some(c) = crate::color::Color::from_hex(spec_trim) {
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
        if let Some(slot) = match_theme_slot(spec_trim) {
            return PaintToken::Semantic(slot);
        }
    }

    match crate::color::color(model_trim, spec_trim, &BTreeMap::new()) {
        Ok(c) => PaintToken::FixedSrgb(c.r, c.g, c.b, c.a),
        Err(msg) => {
            ctx.issue("bad-color", msg, rel_start, src_len);
            PaintToken::Semantic(ThemeSlot::ErrorStroke)
        }
    }
}

fn match_theme_slot(name: &str) -> Option<ThemeSlot> {
    Some(match name {
        "red" => ThemeSlot::TokenRed,
        "blue" => ThemeSlot::TokenBlue,
        "green" => ThemeSlot::TokenGreen,
        "orange" => ThemeSlot::TokenOrange,
        "purple" => ThemeSlot::TokenPurple,
        "cyan" => ThemeSlot::TokenCyan,
        "yellow" => ThemeSlot::TokenYellow,
        "black" => ThemeSlot::TokenNeutral,
        _ => return None,
    })
}

// ============================================================================
// Infix Fractions (`\over`, `\atop`, `\choose`, `\brace`, `\brack`, `\above`)
// ============================================================================

pub(super) fn try_parse_infix_fraction(
    raw_name: &str,
    rel_start: u32,
    src_len: u32,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<PendingInfix> {
    let (name, inline_alias) = match raw_name.split_once('\x1F') {
        Some((prim, alias)) => (prim, Some(alias)),
        None => (raw_name, None),
    };
    let is_infix = matches!(
        name,
        "over"
            | "atop"
            | "choose"
            | "brack"
            | "brace"
            | "above"
            | "overwithdelims"
            | "atopwithdelims"
            | "abovewithdelims"
    );
    if !is_infix {
        return None;
    }
    let cs_buf =
        match inline_alias.or_else(|| ctx.strict.as_ref().and_then(|s| s.let_alias.as_deref())) {
            Some(a) if !a.is_empty() => format!("\\{a}"),
            _ => format!("\\{name}"),
        };
    let cs_display = cs_buf.as_str();
    if let Some(s) = ctx.strict.as_mut() {
        s.let_alias = None;
    }

    // In strict mode, check `resolve_math_cmd` first so package gating applies (e.g. `\choose` is in `base`).
    if ctx.is_strict()
        && let Some(eng) = ctx.engine.as_deref_mut()
    {
        let err_off = (ctx.scope_abs_base + rel_start + src_len) as usize;
        match eng.resolve_math_cmd(name, err_off) {
            Err(e) => {
                ctx.record_strict_error(e);
                return None;
            }
            Ok(super::pkg_catalog::CmdLookup::Undefined) => {
                ctx.strict_err_at(
                    "UndefinedControlSequence",
                    format!("Undefined control sequence {cs_display}"),
                    err_off,
                );
                return None;
            }
            _ => {}
        }
    }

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
            let (mut dim, dim_end) =
                read_dimen_for_cmd(cs_display, false, stream, ctx, rel_start + src_len)?;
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
            let (open_delim, p1) = if ctx.is_strict() {
                read_strict_delimiter_token(cs_display, false, stream, ctx, rel_start + src_len)?
            } else {
                read_delimiter_token(stream, ctx, rel_start + src_len)
            };
            let (close_delim, p2) = if ctx.is_strict() {
                read_strict_delimiter_token(cs_display, false, stream, ctx, p1)?
            } else {
                read_delimiter_token(stream, ctx, p1)
            };
            let mut end_p = p2;
            let rule_thickness = if name == "abovewithdelims" {
                let (mut dim, p3) = read_dimen_for_cmd(cs_display, false, stream, ctx, p2)?;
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

/// Resolves a delimiter string (`"("`, `"."`, `"\\langle"`, `"\\bbLparen"`, user `\let\lp=(`) in strict mode.
/// Returns `Some(None)` for the null delimiter `"."` (or `'\0'`), `Some(Some(ch))` for a real delimiter,
/// or `None` when unrecognized.
pub(super) fn lookup_strict_delim_str(
    token: &str,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<Option<char>> {
    if token.is_empty() {
        return None;
    }
    if token == "." {
        return Some(None);
    }
    if let Some(eng) = ctx.engine.as_ref()
        && let Some(ch) = eng.resolve_delim(token)
    {
        return Some((ch != '\0').then_some(ch));
    }
    if ctx
        .engine
        .as_ref()
        .is_some_and(|e| e.is_pkg_active("bboldx"))
        && let Some(ch) = super::font_pkgs::lookup_bboldx_delim(token)
    {
        return Some(Some(ch));
    }
    None
}

/// MathJax `GetDelimiter(name, braceOK)` for `\left`, `\right`, `\middle`, `*withdelims` (`brace_ok = false`)
/// and `\big*` (`brace_ok = true`).
pub(super) fn read_strict_delimiter_token(
    cs_display: &str,
    brace_ok: bool,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_end: u32,
) -> Option<(Option<char>, u32)> {
    stream.skip_ws_and_comments();
    let Some(peek) = stream.peek() else {
        ctx.strict_err_at(
            "MissingOrUnrecognizedDelim",
            format!("Missing or unrecognized delimiter for {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
    };
    let is_brace_node = matches!(
        peek,
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } if n.kind == NodeKind::BraceScope
    );
    let is_open_brace_tok = peek
        .as_token()
        .is_some_and(|t| t.kind() == TokenKind::OpenBrace);
    if is_brace_node || is_open_brace_tok {
        if !brace_ok {
            let bad = stream.next().unwrap();
            let bad_off = if is_brace_node {
                (ctx.scope_abs_base + bad.rel_start() + 1) as usize
            } else {
                stream.err_offset(ctx)
            };
            ctx.strict_err_at(
                "MissingOrUnrecognizedDelim",
                format!("Missing or unrecognized delimiter for {cs_display}"),
                bad_off,
            );
            return None;
        }
        let (raw, end_rel) = read_raw_arg_text_checked(stream, fallback_end, cs_display, ctx)?;
        let trimmed = raw.trim();
        let Some(delim) = lookup_strict_delim_str(trimmed, ctx) else {
            ctx.strict_err_at(
                "MissingOrUnrecognizedDelim",
                format!("Missing or unrecognized delimiter for {cs_display}"),
                stream.err_offset(ctx),
            );
            return None;
        };
        return Some((delim, end_rel));
    }

    if let StreamItem::Cst {
        elem: CstElement::Node(n),
        ..
    } = peek
    {
        if n.kind == NodeKind::MalformedScope {
            let consumed = stream.next().unwrap();
            let n_start = consumed.rel_start();
            let n_len = consumed.src_len();
            if let StreamItem::Cst {
                elem: CstElement::Node(node),
                ..
            } = consumed
            {
                let mut node_toks = Vec::new();
                flatten_elements_to_tokens(&[CstElement::Node(node)], &mut node_toks);
                stream.push_expanded_tokens(&node_toks, n_start, n_len);
            }
            return read_strict_delimiter_token(cs_display, brace_ok, stream, ctx, fallback_end);
        }
    }

    let it = stream.next().unwrap();
    let end_rel = it
        .rel_start()
        .saturating_add(it.src_len())
        .max(fallback_end);
    let Some(tok) = it.as_token() else {
        ctx.strict_err_at(
            "MissingOrUnrecognizedDelim",
            format!("Missing or unrecognized delimiter for {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
    };
    let tok_str = match tok.kind() {
        TokenKind::ControlWord | TokenKind::ControlChar => {
            let (cs, _) = split_control_word_name(tok.as_str());
            let cs_norm = if cs.is_empty() || matches!(cs, "\n" | "\r" | "\u{2028}" | "\u{2029}") {
                " "
            } else {
                cs
            };
            format!("\\{cs_norm}")
        }
        _ => {
            let s = tok.as_str();
            let mut chars = s.chars();
            let first = chars.next().map_or_else(String::new, |c| c.to_string());
            let rest = chars.as_str();
            if !rest.is_empty() {
                let rem = lex_tokens(rest);
                stream.push_expanded_tokens(&rem, end_rel, 0);
            }
            first
        }
    };
    let Some(delim) = lookup_strict_delim_str(&tok_str, ctx) else {
        ctx.strict_err_at(
            "MissingOrUnrecognizedDelim",
            format!("Missing or unrecognized delimiter for {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
    };
    Some((delim, end_rel))
}

/// MathJax `GetDelimiterArg(name)` for `\genfrac`: reads braced or single-token arg, allows empty `{}` -> `None`.
pub(super) fn read_strict_delimiter_arg(
    cs_display: &str,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback_end: u32,
) -> Option<(Option<char>, u32)> {
    let (raw, end_rel) = read_raw_arg_text_checked(stream, fallback_end, cs_display, ctx)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some((None, end_rel));
    }
    let Some(delim) = lookup_strict_delim_str(trimmed, ctx) else {
        ctx.strict_err_at(
            "MissingOrUnrecognizedDelim",
            format!("Missing or unrecognized delimiter for {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
    };
    Some((delim, end_rel))
}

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
                && ctx.budget.expansions < MAX_EXPANSIONS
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
            if let Some(dch) = super::font_pkgs::lookup_bboldx_delim(name) {
                return (Some(dch), end_rel);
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
                && ctx.budget.expansions < MAX_EXPANSIONS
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
    for &(u_str, _) in &crate::unit_util::UNIT_CASES {
        let true_unit = format!("true{u_str}");
        if let Some(num_part) = s.strip_suffix(&true_unit) {
            let with_unit = format!("{num_part}{u_str}");
            if let Some(d) = crate::unit_util::parse_sem_dim(&with_unit) {
                return Some(SemDim {
                    value: d.value,
                    unit: DimUnit::FixedEm,
                });
            }
        }
    }
    crate::unit_util::parse_sem_dim(s)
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

/// Reads a mandatory braced/single-token dimension (`\hspace{2em}`, `\mspace{5mu}`, `\parbox{4em}{...}`, `\Rule{w}{h}{d}`).
pub(super) fn read_braced_dimen_for_cmd(
    cs_display: &str,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback: u32,
) -> Option<(SemDim, u32)> {
    if !ctx.is_strict() {
        return Some(read_braced_dimen(stream, ctx, fallback));
    }
    let (s, end_rel) = read_raw_arg_text_checked(stream, fallback, cs_display, ctx)?;
    let Some(d) = parse_dim_str(&s) else {
        ctx.strict_err_at(
            "MissingDimOrUnits",
            format!("Missing dimension or its units for {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
    };
    Some((d, end_rel))
}

/// Reads an inline or braced TeX dimension (`\kern 2pt`, `\mkern 3mu`, `\raise 1ex\hbox{...}`, `\above 1pt`),
/// enforcing `mu_only` (`MuDimension`: `"Invalid unit '%1' in %2; must be 'mu'"` or `MissingDimOrUnits`) in strict mode.
pub(super) fn read_dimen_for_cmd(
    cs_display: &str,
    mu_only: bool,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback: u32,
) -> Option<(SemDim, u32)> {
    if !ctx.is_strict() {
        return Some(read_inline_dimen_spanned(stream, ctx, fallback));
    }
    stream.skip_ws_and_comments();
    let is_braced = stream.peek().is_some_and(|it| match it {
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } => n.kind == NodeKind::BraceScope,
        _ => it
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::OpenBrace),
    });
    if is_braced {
        let (s, end_rel) = read_raw_arg_text_checked(stream, fallback, cs_display, ctx)?;
        let Some(d) = parse_dim_str(&s) else {
            ctx.strict_err_at(
                "MissingDimOrUnits",
                format!("Missing dimension or its units for {cs_display}"),
                stream.err_offset(ctx),
            );
            return None;
        };
        if mu_only && d.unit != DimUnit::MathMu {
            ctx.strict_err_at(
                "MissingDimOrUnits",
                format!("Missing dimension or its units for {cs_display}"),
                stream.err_offset(ctx),
            );
            return None;
        }
        return Some((d, end_rel));
    }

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
    let Some(dim) = parse_dim_str(&buf) else {
        ctx.strict_err_at(
            "MissingDimOrUnits",
            format!("Missing dimension or its units for {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
    };
    if mu_only && dim.unit != DimUnit::MathMu {
        ctx.strict_err_at(
            "MissingDimOrUnits",
            format!("Missing dimension or its units for {cs_display}"),
            stream.err_offset(ctx),
        );
        return None;
    }
    Some((dim, end_rel))
}

fn read_inline_dimen_spanned(
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    fallback: u32,
) -> (SemDim, u32) {
    stream.skip_ws_and_comments();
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

#[allow(clippy::too_many_arguments)]
pub(super) async fn dispatch_math_command(
    name: &str,
    is_frozen_builtin: bool,
    rel_start: u32,
    src_len: u32,
    item_abs_start: u32,
    item_abs_end: u32,
    stream: &mut TokenStream,
    mode: &mut ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    out_items: &mut Vec<SemanticItem>,
) -> Option<SemanticItem> {
    #[allow(clippy::too_many_arguments)]
    fn frame<'f, 'a, 'b>(
        calls: &crate::stack::Calls,
        name: &'f str,
        is_frozen_builtin: bool,
        rel_start: u32,
        src_len: u32,
        item_abs_start: u32,
        item_abs_end: u32,
        stream: &'f mut TokenStream,
        mode: &'f mut ScopeMode,
        ctx: &'f mut LowerCtx<'a, 'b>,
        out_items: &'f mut Vec<SemanticItem>,
        out: crate::stack::Out<Option<SemanticItem>>,
    ) -> crate::stack::Frame<'f> {
        calls.frame(|| async move {
            out.set(
                dispatch_math_command_inner(
                    name,
                    is_frozen_builtin,
                    rel_start,
                    src_len,
                    item_abs_start,
                    item_abs_end,
                    stream,
                    mode,
                    ctx,
                    out_items,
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
                name,
                is_frozen_builtin,
                rel_start,
                src_len,
                item_abs_start,
                item_abs_end,
                stream,
                mode,
                ctx,
                out_items,
                out,
            )
        })
        .await
}

#[allow(clippy::too_many_arguments)]
async fn dispatch_math_command_inner(
    raw_name: &str,
    is_frozen_builtin: bool,
    rel_start: u32,
    src_len: u32,
    item_abs_start: u32,
    item_abs_end: u32,
    stream: &mut TokenStream,
    mode: &mut ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    out_items: &mut Vec<SemanticItem>,
) -> Option<SemanticItem> {
    let (name, inline_alias) = match raw_name.split_once('\x1F') {
        Some((prim, alias)) => (prim, Some(alias.to_owned())),
        None => (raw_name, None),
    };
    let let_alias = inline_alias.or_else(|| ctx.strict.as_mut().and_then(|s| s.let_alias.take()));
    let cs_buf = match let_alias.as_deref() {
        Some(a) if !a.is_empty() => format!("\\{a}"),
        _ => format!("\\{name}"),
    };
    let cs_display = cs_buf.as_str();
    let cmd_end = rel_start.saturating_add(src_len);

    // 0. Strict package/macro resolution (`EngineState`).
    let mut owner_pkg: &'static str = "base";
    let is_synthetic_helper = matches!(
        name,
        "__paired"
            | "__pairedx"
            | "__extarrow"
            | "__aboxed"
            | "MTAboxedphantom"
            | "MTAboxedcut"
            | "MTAboxedhalf"
    );
    if ctx.is_strict() {
        if is_synthetic_helper {
            owner_pkg = "mathtools";
        } else if is_frozen_builtin {
            if let Some(eng) = ctx.engine.as_deref_mut() {
                if let Ok(super::pkg_catalog::CmdLookup::Builtin(pkg)) =
                    eng.resolve_math_cmd(name, item_abs_end as usize)
                {
                    owner_pkg = pkg;
                } else if eng.is_pkg_active("physics") && extra_pkgs::is_extra_pkg_command(name) {
                    owner_pkg = "physics";
                } else if eng.is_pkg_active("bboldx") && name == "mathbb" {
                    owner_pkg = "bboldx";
                }
            }
        } else if let Some(eng) = ctx.engine.as_deref_mut() {
            match eng.resolve_math_cmd(name, item_abs_end as usize) {
                Err(e) => {
                    ctx.record_strict_error(e);
                    return None;
                }
                Ok(super::pkg_catalog::CmdLookup::UserMacro(mac)) => {
                    if mac.is_undefined_tombstone() {
                        if let Some(item) = try_render_noundefined(name, rel_start, src_len, ctx) {
                            return Some(item);
                        }
                        ctx.strict_err_at(
                            "UndefinedControlSequence",
                            format!("Undefined control sequence {cs_display}"),
                            item_abs_end as usize,
                        );
                        return None;
                    }
                    if !ctx.check_max_macros(true, item_abs_end as usize) {
                        return None;
                    }
                    ctx.budget.expansions += 1;
                    let (expanded_toks, total_end) = expand_macro_invocation_named(
                        &mac, cs_display, stream, rel_start, src_len, ctx,
                    )?;
                    let exp_bytes: usize = expanded_toks.iter().map(|t| t.as_str().len()).sum();
                    let rem_bytes = stream.remaining_byte_len();
                    let err_off = stream.err_offset(ctx);
                    if !ctx.check_buffer_len(exp_bytes.saturating_add(rem_bytes), err_off) {
                        return None;
                    }
                    stream.push_expanded_tokens_with_origin(
                        &expanded_toks,
                        rel_start,
                        total_end.saturating_sub(rel_start),
                        item_abs_start,
                        stream.last_abs_end,
                    );
                    return None;
                }
                Ok(super::pkg_catalog::CmdLookup::Undefined) => {
                    if let Some(item) = try_render_noundefined(name, rel_start, src_len, ctx) {
                        return Some(item);
                    }
                    ctx.strict_err_at(
                        "UndefinedControlSequence",
                        format!("Undefined control sequence {cs_display}"),
                        item_abs_end as usize,
                    );
                    return None;
                }
                Ok(super::pkg_catalog::CmdLookup::Builtin(pkg)) => {
                    owner_pkg = pkg;
                }
            }
        }
    }

    // Consume pending `\global` flag if this command is not `\global` itself.
    let is_global = if name != "global" {
        ctx.take_global_prefix()
    } else {
        false
    };

    // 0b. Strict `begingroup`, `require`, `setoptions`, `mathtoolsset`, tagging, and misplaced array/limits/verb checks.
    if ctx.is_strict() {
        match name {
            "global" => {
                stream.skip_ws_and_comments();
                let next_cs = stream.peek().and_then(|it| match it {
                    StreamItem::Cst {
                        elem: CstElement::Node(n),
                        ..
                    } => n.children.first().and_then(|c| match c {
                        CstElement::Token(t)
                            if matches!(
                                t.kind(),
                                TokenKind::ControlWord | TokenKind::ControlChar
                            ) =>
                        {
                            Some(split_control_word_name(t.as_str()).0.to_owned())
                        }
                        _ => None,
                    }),
                    _ => it.as_token().and_then(|t| {
                        matches!(t.kind(), TokenKind::ControlWord | TokenKind::ControlChar)
                            .then(|| split_control_word_name(t.as_str()).0.to_owned())
                    }),
                });
                let allowed = next_cs
                    .as_deref()
                    .and_then(|cs| ctx.engine.as_ref().map(|e| e.is_global_allowed(cs)))
                    .unwrap_or(false);
                if !allowed {
                    ctx.strict_err_at(
                        "IllegalGlobal",
                        format!("Invalid use of {cs_display}"),
                        item_abs_end as usize,
                    );
                    return None;
                }
                ctx.set_global_prefix();
                return None;
            }
            "gdef" => {
                // In MathJax `begingroup`, `\gdef` expands to `\global\def`.
                let exp = [
                    CstToken::new(TokenKind::ControlWord, "\\global"),
                    CstToken::new(TokenKind::ControlWord, "\\def"),
                ];
                stream.push_expanded_tokens_with_origin(
                    &exp,
                    rel_start,
                    src_len,
                    item_abs_start,
                    item_abs_end,
                );
                return None;
            }
            "begingroup" => {
                if let Some(eng) = ctx.engine.as_deref_mut() {
                    eng.push_begingroup();
                }
                return None;
            }
            "endgroup" => {
                if let Some(eng) = ctx.engine.as_deref_mut()
                    && let Err(e) = eng.pop_endgroup(item_abs_end as usize)
                {
                    ctx.record_strict_error(e);
                }
                ctx.sync_env_from_engine();
                return None;
            }
            "begingroupReset" => {
                if let Some(eng) = ctx.engine.as_deref_mut() {
                    eng.begingroup_reset();
                }
                ctx.sync_env_from_engine();
                return None;
            }
            "begingroupSandbox" => {
                if let Some(eng) = ctx.engine.as_deref_mut() {
                    eng.begingroup_sandbox();
                }
                ctx.sync_env_from_engine();
                return None;
            }
            "require" | "Require" => {
                let opt_kv = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                if ctx.has_strict_err() {
                    return None;
                }
                let (pkg_raw, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
                let err_off = stream.err_offset(ctx);
                if let Some(eng) = ctx.engine.as_deref_mut()
                    && let Err(e) =
                        eng.exec_require(cs_display, opt_kv.as_deref(), &pkg_raw, err_off)
                {
                    ctx.record_strict_error(e);
                }
                ctx.sync_env_from_engine();
                return None;
            }
            "setOptions" => {
                let ext_opt = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                if ctx.has_strict_err() {
                    return None;
                }
                let (kv_raw, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
                let err_off = stream.err_offset(ctx);
                if let Some(eng) = ctx.engine.as_deref_mut()
                    && let Err(e) = eng.exec_set_options(ext_opt.as_deref(), &kv_raw, err_off)
                {
                    ctx.record_strict_error(e);
                }
                return None;
            }
            "mathtoolsset" => {
                let (kv_raw, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
                let err_off = stream.err_offset(ctx);
                if let Some(eng) = ctx.engine.as_deref_mut()
                    && let Err(e) = eng.exec_mathtoolsset(&kv_raw, err_off)
                {
                    ctx.record_strict_error(e);
                }
                return None;
            }
            "tag" => {
                let star = consume_optional_star(stream);
                let after_star = stream.err_offset(ctx);
                if let Some(cur) = ctx.strict.as_ref().and_then(|s| s.tag_scope.current()) {
                    if !cur.taggable && !cur.env.is_empty() {
                        let env_name = cur.env.clone();
                        ctx.strict_err_at(
                            "CommandNotAllowedInEnv",
                            format!("{cs_display} not allowed in {env_name} environment"),
                            after_star,
                        );
                        return None;
                    }
                    if cur.explicit_tag.is_some() {
                        ctx.strict_err_at(
                            "MultipleCommand",
                            format!("Multiple {cs_display}"),
                            after_star,
                        );
                        return None;
                    }
                }
                let (raw_tag, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
                let after_arg = stream.err_offset(ctx);
                let trimmed = raw_tag.trim().to_owned();
                let placeholder_item = SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::Row {
                            items: Arc::from(&[][..]),
                            is_brace_scope: false,
                            edit_zone: false,
                        },
                    )),
                };
                if let Some(cur) = ctx.strict.as_mut().and_then(|s| s.tag_scope.current_mut()) {
                    cur.explicit_tag = Some((trimmed.clone(), placeholder_item, star));
                    cur.no_tag = false;
                    cur.touched = true;
                }
                if let Some(eng) = ctx.engine.as_deref_mut() {
                    eng.push_begingroup();
                }
                let saved_cols = ctx
                    .strict
                    .as_ref()
                    .map(|s| s.defined_cols.clone())
                    .unwrap_or_default();
                let saved_scale = ctx.strict.as_ref().map_or(1.0, |s| s.current_size_scale);
                let saved_local_sz = std::mem::take(&mut ctx.local_size_scale);
                let saved_local = ctx.local_delta.clone();
                let saved_boundary = ctx
                    .strict
                    .as_ref()
                    .map(|s| s.enclosing_boundary.clone())
                    .unwrap_or_default();
                let saved_fallback = ctx.strict.as_ref().and_then(|s| s.fallback_err_offset);
                if let Some(s) = ctx.strict.as_mut() {
                    s.current_size_scale = 1.0;
                    s.enclosing_boundary = super::EnclosingBoundary::Stop;
                    s.fallback_err_offset = Some(after_arg);
                }
                let lowered_opt =
                    lower_strict_text_piece(&trimmed, FontChoice::Roman, after_arg, ctx).await;
                ctx.local_size_scale = saved_local_sz;
                ctx.local_delta = saved_local;
                if let Some(s) = ctx.strict.as_mut() {
                    s.defined_cols = saved_cols;
                    s.current_size_scale = saved_scale;
                    s.enclosing_boundary = saved_boundary;
                    s.fallback_err_offset = saved_fallback;
                }
                if let Some(eng) = ctx.engine.as_deref_mut() {
                    let _ = eng.pop_endgroup(after_arg);
                }
                ctx.sync_env_from_engine();
                if let Some(tag_item) = lowered_opt
                    && let Some(cur) = ctx.strict.as_mut().and_then(|s| s.tag_scope.current_mut())
                {
                    cur.explicit_tag = Some((trimmed, tag_item, star));
                    cur.no_tag = false;
                }
                return None;
            }
            "notag" | "nonumber" => {
                if let Some(cur) = ctx.strict.as_mut().and_then(|s| s.tag_scope.current_mut()) {
                    cur.explicit_tag = None;
                    cur.no_tag = true;
                    cur.touched = true;
                }
                return None;
            }
            "label" => {
                let (raw_lbl, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
                let after_arg = stream.err_offset(ctx);
                let lbl = raw_lbl.trim();
                if !lbl.is_empty()
                    && let Some(s) = ctx.strict.as_mut()
                {
                    let already_in_row = s
                        .tag_scope
                        .current()
                        .is_some_and(|cur| !cur.label.is_empty());
                    if already_in_row {
                        ctx.strict_err_at(
                            "MultipleCommand",
                            format!("Multiple {cs_display}"),
                            after_arg,
                        );
                        return None;
                    }
                    if s.tag_scope.formula_labels.contains(lbl) {
                        ctx.strict_err_at(
                            "MultipleLabel",
                            format!("Label '{lbl}' multiply defined"),
                            after_arg,
                        );
                        return None;
                    }
                    s.tag_scope.formula_labels.insert(lbl.to_owned());
                    if let Some(cur) = s.tag_scope.current_mut() {
                        cur.label = lbl.to_owned();
                        cur.touched = true;
                    }
                }
                return None;
            }
            "raisetag" => {
                let (dim_s, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
                let after_arg = stream.err_offset(ctx);
                let Some(d) = parse_dim_str(&dim_s) else {
                    ctx.strict_err_at(
                        "MissingDimOrUnits",
                        format!("Missing dimension or its units for {cs_display}"),
                        after_arg,
                    );
                    return None;
                };
                if let Some(cur) = ctx.strict.as_mut().and_then(|s| s.tag_scope.current_mut()) {
                    cur.raise = Some(SemDim::fixed_em(d.value));
                    cur.touched = true;
                }
                return None;
            }
            "limits" | "nolimits" | "displaylimits" => {
                ctx.strict_err_at(
                    "MisplacedLimits",
                    format!("{cs_display} is allowed only on operators"),
                    item_abs_end as usize,
                );
                return None;
            }
            "verb" => {
                // Reached when `\verb` was followed by whitespace or EOF (not lexed as `VerbSpan`).
                let Some(first_it) = stream.next() else {
                    ctx.strict_err_at(
                        "MissingArgFor",
                        format!("Missing argument for {cs_display}"),
                        stream.err_offset(ctx),
                    );
                    return None;
                };
                let mut rem = String::new();
                let mut end_rel = first_it.rel_start().saturating_add(first_it.src_len());
                let append_item = |it: StreamItem, buf: &mut String| match it {
                    StreamItem::Cst {
                        elem: CstElement::Node(n),
                        ..
                    } => buf.push_str(&n.reconstruct_text()),
                    StreamItem::Cst {
                        elem: CstElement::Token(t),
                        ..
                    }
                    | StreamItem::Expanded { tok: t, .. } => buf.push_str(t.as_str()),
                };
                append_item(first_it, &mut rem);
                let trimmed_start = rem.trim_start_matches([' ', '\t', '\r', '\n']);
                if trimmed_start.is_empty() {
                    while let Some(it) = stream.next() {
                        end_rel = end_rel.max(it.rel_start().saturating_add(it.src_len()));
                        append_item(it, &mut rem);
                        if !rem.trim_start_matches([' ', '\t', '\r', '\n']).is_empty() {
                            break;
                        }
                    }
                }
                let after_ws = rem.trim_start_matches([' ', '\t', '\r', '\n']).to_owned();
                let mut chars = after_ws.chars();
                let Some(delim) = chars.next() else {
                    ctx.strict_err_at(
                        "MissingArgFor",
                        format!("Missing argument for {cs_display}"),
                        stream.err_offset(ctx),
                    );
                    return None;
                };
                let mut body_acc = chars.as_str().to_owned();
                loop {
                    if let Some(pos) = body_acc.find(delim) {
                        let body = body_acc[..pos].replace(' ', "\u{00A0}");
                        let leftover = &body_acc[pos + delim.len_utf8()..];
                        if !leftover.is_empty() {
                            let left_toks = lex_tokens(leftover);
                            stream.push_expanded_tokens(&left_toks, end_rel, 0);
                        }
                        let total_len = end_rel.saturating_sub(rel_start);
                        return Some(build_mono_text_run(&body, rel_start, total_len, ctx));
                    }
                    let Some(next_it) = stream.next() else {
                        ctx.strict_err_at(
                            "NoClosingDelim",
                            format!("Can't find closing delimiter for {cs_display}"),
                            stream.err_offset(ctx),
                        );
                        return None;
                    };
                    end_rel = end_rel.max(next_it.rel_start().saturating_add(next_it.src_len()));
                    append_item(next_it, &mut body_acc);
                }
            }
            "breakAlign" => {
                let align_ctx = ctx
                    .strict
                    .as_ref()
                    .and_then(|s| s.align_stack.last().cloned())
                    .filter(|a| a.is_alignment || a.is_array);
                let Some(actx) = align_ctx else {
                    ctx.strict_err_at(
                        "BreakNotInArray",
                        format!("{cs_display} must be used in an alignment environment"),
                        item_abs_end as usize,
                    );
                    return None;
                };
                let entry_not_first = actx.cell_has_items || !out_items.is_empty();
                let (kind_raw, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
                let after_kind = stream.err_offset(ctx);
                let kind = kind_raw.trim();
                let max_groups = match kind {
                    "c" => {
                        if entry_not_first {
                            ctx.strict_err_at(
                                "BreakFirstInEntry",
                                format!("{cs_display}{{c}} must be at the beginning of an alignment entry"),
                                after_kind,
                            );
                            return None;
                        }
                        1usize
                    }
                    "r" => {
                        if actx.col_idx > 0 || entry_not_first {
                            ctx.strict_err_at(
                                "BreakFirstInRow",
                                format!(
                                    "{cs_display}{{r}} must be at the beginning of an alignment row"
                                ),
                                after_kind,
                            );
                            return None;
                        }
                        usize::MAX
                    }
                    "t" => {
                        if actx.row_idx > 0 || actx.col_idx > 0 || entry_not_first {
                            ctx.strict_err_at(
                                "BreakFirstInTable",
                                format!(
                                    "{cs_display}{{t}} must be at the beginning of an alignment"
                                ),
                                after_kind,
                            );
                            return None;
                        }
                        usize::MAX
                    }
                    _ => {
                        ctx.strict_err_at(
                            "BreakType",
                            format!("First argument to {cs_display} must be one of c, r, or t"),
                            after_kind,
                        );
                        return None;
                    }
                };
                let (spec_raw, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
                let after_spec = stream.err_offset(ctx);
                let mut align_count = 0usize;
                for ch in spec_raw.chars().filter(|c| !c.is_whitespace()) {
                    if !matches!(ch, 't' | 'b' | 'm' | 'c') {
                        ctx.strict_err_at(
                            "BadBreakAlign",
                            format!("Invalid alignment character: {ch}"),
                            after_spec,
                        );
                        return None;
                    }
                    align_count += 1;
                }
                if align_count > max_groups {
                    ctx.strict_err_at(
                        "TooManyAligns",
                        format!("Too many alignment characters: {spec_raw}"),
                        after_spec,
                    );
                    return None;
                }
                return None;
            }
            "intertext" | "shortintertext" => {
                ctx.strict_err_at(
                    "InvalidUse",
                    format!("Invalid use of {cs_display}"),
                    item_abs_end as usize,
                );
                return None;
            }
            "hline" | "hdashline" | "cline" | "multicolumn" | "cr" => {
                ctx.strict_err_at(
                    "Misplaced",
                    format!("Misplaced {cs_display}"),
                    item_abs_end as usize,
                );
                return None;
            }
            "rowcolor" | "cellcolor" | "columncolor" => {
                let model_opt = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                if ctx.has_strict_err() {
                    return None;
                }
                let (spec_str, _) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
                let color_err_off = stream.err_offset(ctx);
                let paint = resolve_strict_color_paint(
                    model_opt.as_deref().unwrap_or(""),
                    &spec_str,
                    true,
                    color_err_off,
                    ctx,
                )?;

                // Locate enclosing alignment/array item on `align_stack` (walking past `{` / `\left` barriers).
                let (enclosing_info, open_cells) = ctx
                    .strict
                    .as_ref()
                    .map(|s| {
                        let mut in_sub_group = false;
                        let mut found = None;
                        for a in s.align_stack.iter().rev() {
                            if a.env_kind == "{" || a.env_kind == "\\left" {
                                in_sub_group = true;
                                continue;
                            }
                            if !a.env_kind.is_empty() {
                                found = Some((a.clone(), in_sub_group));
                                break;
                            }
                        }
                        (found, s.colortbl_open_cells)
                    })
                    .unwrap_or((None, 0));

                match enclosing_info {
                    Some((actx, in_sub_group)) => {
                        if !actx.is_array {
                            ctx.strict_err_at(
                                "UnsupportedTableColor",
                                format!("Unsupported use of {cs_display}"),
                                color_err_off,
                            );
                            return None;
                        }
                        match name {
                            "columncolor" => {
                                let existing = actx.col_colors.get(actx.col_idx).copied().flatten();
                                if actx.row_idx > 0 && existing != Some(paint) {
                                    ctx.strict_err_at(
                                        "ColumnColorNotTop",
                                        "\\columncolor must be in the top row or preamble"
                                            .to_string(),
                                        color_err_off,
                                    );
                                    return None;
                                }
                                if let Some(s) = ctx.strict.as_deref_mut()
                                    && let Some(al) =
                                        s.align_stack.iter_mut().rev().find(|a| a.is_array)
                                {
                                    if al.col_colors.len() <= actx.col_idx {
                                        al.col_colors.resize(actx.col_idx + 1, None);
                                    }
                                    al.col_colors[actx.col_idx] = Some(paint);
                                }
                                if let Some((ov1, _)) =
                                    read_optional_bracket_checked(stream, cmd_end, ctx)
                                {
                                    if !ov1.is_empty() {
                                        let _ = read_optional_bracket_checked(stream, cmd_end, ctx);
                                    }
                                }
                                if ctx.has_strict_err() {
                                    return None;
                                }
                            }
                            "rowcolor" => {
                                if actx.col_idx > 0
                                    || actx.cell_has_items
                                    || !out_items.is_empty()
                                    || in_sub_group
                                {
                                    ctx.strict_err_at(
                                        "RowColorNotFirst",
                                        "\\rowcolor must be at the beginning of a row",
                                        color_err_off,
                                    );
                                    return None;
                                }
                                if let Some(s) = ctx.strict.as_deref_mut()
                                    && let Some(al) =
                                        s.align_stack.iter_mut().rev().find(|a| a.is_array)
                                {
                                    al.row_color = Some(paint);
                                }
                            }
                            _ => {
                                if let Some(s) = ctx.strict.as_mut() {
                                    s.colortbl_pending_cell = Some((false, paint));
                                }
                            }
                        }
                    }
                    None => {
                        if name != "cellcolor" || open_cells == 0 {
                            ctx.strict_err_at(
                                "UnsupportedTableColor",
                                format!("Unsupported use of {cs_display}"),
                                color_err_off,
                            );
                            return None;
                        }
                        if let Some(s) = ctx.strict.as_mut() {
                            s.colortbl_pending_cell = Some((false, paint));
                        }
                    }
                }
                return None;
            }
            _ => {}
        }
    }

    // 1. Scoped macro/env/color definition commands & zero-item directives.
    if is_macro_def_command(name) {
        handle_macro_def_command(name, cs_display, rel_start, src_len, stream, ctx, is_global)
            .await;
        return None;
    }
    if matches!(
        name,
        "relax" | "DOTSB" | "DOTSI" | "DOTSX" | "notag" | "nonumber" | "retry"
    ) {
        return None;
    }
    if let Some(pen) = match name {
        "allowbreak" => Some(0),
        "nobreak" => Some(10_000),
        "goodbreak" => Some(-500),
        "badbreak" => Some(500),
        "break" | "newline" | "cr" => Some(-10_000),
        _ => None,
    } {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(src_len, SemanticKind::Penalty(pen))),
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
        let (mut dim, _) = read_inline_dimen_spanned(stream, ctx, cmd_end);
        if dim.unit == DimUnit::FontEm
            && let Some(sc) = ctx.local_size_scale
        {
            dim = SemDim {
                value: crate::ir::em_mul(dim.value, sc),
                unit: DimUnit::FixedEm,
            };
        }
        let encoded = format!("{}:{}", dim.value, dim.unit as u8);
        ctx.install_macro(
            "@hsize".into(),
            MacroDef::simple(0, None, lex_tokens(&encoded).into()),
            false,
        );
        return None;
    }

    // 1b. Priority dispatch for `physics` when `physics` owns `name` (`\div`, `\curl`, `\Re`, `\Im`, `\op`, `\bra`, `\ket`, `\braket`, `\ketbra`, ...).
    if owner_pkg == "physics"
        && let Some(ext) = extra_pkgs::try_lower_extra_command(
            name, rel_start, src_len, cmd_end, stream, *mode, ctx,
        )
        .await
    {
        return match ext {
            extra_pkgs::ExtraCmdOut::Item(item) => Some(item),
            extra_pkgs::ExtraCmdOut::Expanded => None,
        };
    }

    // 1c. Font packages (`bbm`, `dsfont`, `bboldx`, `fontsizev3`).
    if matches!(owner_pkg, "bbm" | "dsfont" | "bboldx")
        || (!ctx.is_strict() && super::font_pkgs::is_font_pkg_math_cmd(name))
    {
        if name == "mathversion" {
            let ver = if ctx.is_strict() {
                read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?.0
            } else {
                read_braced_str(stream).map(|(v, _)| v).unwrap_or_default()
            };
            if let Some(eng) = ctx.engine.as_deref_mut() {
                eng.set_bbm_bold(ver.trim() == "bold");
            }
            return None;
        }
        if matches!(
            name,
            "mathbbm" | "mathbbmss" | "mathbbmtt" | "mathds" | "mathbfbb"
        ) || (owner_pkg == "bboldx" && name == "mathbb")
        {
            let sub_mode = ScopeMode {
                in_text: false,
                font: FontChoice::DoubleStruck,
                bold_mode: mode.bold_mode,
            };
            let mut arg = read_field_arg_named(cs_display, stream, sub_mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return None;
            }
            let bbm_bold = ctx.engine.as_ref().is_some_and(|e| e.bbm_bold());
            let ds_sans = ctx.engine.as_ref().is_some_and(|e| e.dsfont_sans());
            let (bfbb, light) = ctx
                .engine
                .as_ref()
                .map_or((false, false), |e| e.bboldx_opts());
            fn remap_ds_node(
                node: &Arc<SemanticNode>,
                cmd_name: &str,
                bbm_bold: bool,
                ds_sans: bool,
                bfbb: bool,
                light: bool,
                ctx: &mut LowerCtx<'_, '_>,
            ) -> Arc<SemanticNode> {
                match &node.kind {
                    SemanticKind::Sym {
                        raw_ch,
                        in_text: false,
                        class,
                        ..
                    } => {
                        let (styled_ch, font, bold_m) = match cmd_name {
                            "mathbbm" | "mathbbmss" | "mathbbmtt" => {
                                super::font_pkgs::map_bbm_char(cmd_name, *raw_ch, bbm_bold)
                            }
                            "mathds" => super::font_pkgs::map_dsfont_char(*raw_ch, ds_sans),
                            _ => super::font_pkgs::map_bboldx_mathbb_char(
                                *raw_ch,
                                cmd_name == "mathbfbb",
                                bfbb,
                                light,
                            ),
                        };
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        Arc::new(SemanticNode::new(
                            node.src_len,
                            SemanticKind::Sym {
                                raw_ch: *raw_ch,
                                styled_ch,
                                font,
                                bold_mode: bold_m,
                                in_text: false,
                                class: *class,
                            },
                        ))
                    }
                    SemanticKind::Row {
                        items,
                        is_brace_scope,
                        edit_zone,
                    } => {
                        let next_items: Vec<SemanticItem> = items
                            .iter()
                            .map(|it| SemanticItem {
                                rel_src_start: it.rel_src_start,
                                src_len: it.src_len,
                                node: remap_ds_node(
                                    &it.node, cmd_name, bbm_bold, ds_sans, bfbb, light, ctx,
                                ),
                            })
                            .collect();
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        Arc::new(SemanticNode::new(
                            node.src_len,
                            SemanticKind::Row {
                                items: next_items.into(),
                                is_brace_scope: *is_brace_scope,
                                edit_zone: *edit_zone,
                            },
                        ))
                    }
                    _ => Arc::clone(node),
                }
            }
            arg.node = remap_ds_node(&arg.node, name, bbm_bold, ds_sans, bfbb, light, ctx);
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
        let (bfbb, light) = ctx
            .engine
            .as_ref()
            .map_or((false, false), |e| e.bboldx_opts());
        if let Some((sym_str, sym_cls, _)) =
            super::font_pkgs::lookup_bboldx_math_symbol(name, bfbb, light)
        {
            let ch = sym_str.chars().next().unwrap_or('?');
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            return Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Sym {
                        raw_ch: ch,
                        styled_ch: ch,
                        font: FontChoice::DoubleStruck,
                        bold_mode: false,
                        in_text: false,
                        class: sym_cls,
                    },
                )),
            });
        }
    }

    // 2. Paired delimiter & custom extensible arrow helpers (`\DeclarePairedDelimiter*`, `\Newextarrow`).
    if name == "__extarrow" {
        let (ch_str, _) = read_braced_str(stream).unwrap_or_default();
        let (arrow_ch, min_w, custom_kerns_mu) =
            if let Some((ch_part, lr_part)) = ch_str.split_once('@') {
                let c = ch_part.chars().next().unwrap_or('\u{2192}');
                let (l, r) = lr_part
                    .split_once(',')
                    .map(|(ls, rs)| {
                        (
                            ls.parse::<u16>().unwrap_or(0),
                            rs.parse::<u16>().unwrap_or(0),
                        )
                    })
                    .unwrap_or((0, 0));
                (c, 0, Some((l, r)))
            } else if let Some((ch_part, mw_part)) = ch_str.split_once(':') {
                let c = ch_part.chars().next().unwrap_or('\u{2192}');
                let mw = mw_part.parse::<i32>().unwrap_or(ONE_EM);
                (c, mw, None)
            } else {
                (ch_str.chars().next().unwrap_or('\u{2192}'), ONE_EM, None)
            };
        let under = read_optional_bracket_math_arg(stream, *mode, ctx).await;
        let over = read_field_arg_named(cs_display, stream, *mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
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
                    custom_kerns_mu,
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
            if ctx.is_strict() {
                let opt = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                if ctx.has_strict_err() {
                    return None;
                }
                opt
            } else {
                read_optional_bracket_str(stream).map(|(s, _)| s)
            }
        } else {
            None
        };
        let mut args: [Vec<CstToken>; 9] = Default::default();
        let mut strict_args: Vec<Vec<CstToken>> = Vec::with_capacity(n_params);
        let mut max_end = cmd_end;
        for slot in args.iter_mut().take(n_params) {
            if ctx.is_strict() {
                let Some((toks, e)) = read_braced_or_single_tokens(stream, max_end) else {
                    ctx.strict_err_at(
                        "MissingArgFor",
                        format!("Missing argument for {cs_display}"),
                        stream.err_offset(ctx),
                    );
                    return None;
                };
                max_end = max_end.max(e);
                strict_args.push(toks.clone());
                *slot = toks;
            } else if let Some((toks, e)) = read_raw_token_group(stream) {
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
        if ctx.is_strict() {
            let err_off = stream.err_offset(ctx);
            let pre_sub = substitute_macro_tokens_strict(&pre_toks, &strict_args, ctx, err_off)?;
            let raw_body_sub =
                substitute_macro_tokens_strict(&tmpl_toks, &strict_args, ctx, err_off)?;
            let body_sub = subst_delimsize(raw_body_sub);
            let post_sub = substitute_macro_tokens_strict(&post_toks, &strict_args, ctx, err_off)?;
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
            let exp_bytes: usize = full_toks.iter().map(|t| t.as_str().len()).sum();
            if !ctx.check_buffer_len(
                exp_bytes.saturating_add(stream.remaining_byte_len()),
                err_off,
            ) {
                return None;
            }
            stream.push_expanded_tokens_with_origin(
                &full_toks,
                rel_start,
                total_len,
                item_abs_start,
                stream.last_abs_end,
            );
            return None;
        }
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
        let abs_s = ctx.scope_abs_base.saturating_add(rel_start);
        let mut sub_s = TokenStream::from_expanded_tokens_with_origin(
            &full_toks,
            0,
            total_len,
            abs_s,
            abs_s.saturating_add(total_len),
        );
        sub_s.scope_abs_base = ctx.scope_abs_base;
        let (seq, _) = lower_stream_until(&mut sub_s, *mode, ctx, StopCond::None).await;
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
            if ctx.is_strict() {
                let opt = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                if ctx.has_strict_err() {
                    return None;
                }
                opt
            } else {
                read_optional_bracket_str(stream).map(|(s, _)| s)
            }
        } else {
            None
        };
        if ctx.is_strict() {
            let Some((body_toks, body_end)) = read_braced_or_single_tokens(stream, cmd_end) else {
                ctx.strict_err_at(
                    "MissingArgFor",
                    format!("Missing argument for {cs_display}"),
                    stream.err_offset(ctx),
                );
                return None;
            };
            let total_len = body_end.saturating_sub(rel_start);
            let (before, after) = if starred {
                (
                    format!("\\mathopen{{}}\\mathclose{{\\left{open_str}"),
                    format!("\\right{close_str}}}"),
                )
            } else if let Some(sz) = size_opt.filter(|s| !s.trim().is_empty()) {
                let sz = sz.trim();
                (
                    if open_str.trim().is_empty() {
                        String::new()
                    } else {
                        format!("\\mathopen{{{sz}l{open_str}}}")
                    },
                    if close_str.trim().is_empty() {
                        String::new()
                    } else {
                        format!("\\mathclose{{{sz}r{close_str}}}")
                    },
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
            let mut full_toks = lex_tokens(&before);
            full_toks.push(CstToken::new(TokenKind::OpenBrace, "{"));
            full_toks.extend(body_toks);
            full_toks.push(CstToken::new(TokenKind::CloseBrace, "}"));
            full_toks.extend(lex_tokens(&after));
            let err_off = stream.err_offset(ctx);
            let exp_bytes: usize = full_toks.iter().map(|t| t.as_str().len()).sum();
            if !ctx.check_buffer_len(
                exp_bytes.saturating_add(stream.remaining_byte_len()),
                err_off,
            ) {
                return None;
            }
            stream.push_expanded_tokens_with_origin(
                &full_toks,
                rel_start,
                total_len,
                item_abs_start,
                stream.last_abs_end,
            );
            return None;
        }
        let body = read_field_arg(stream, *mode, ctx, cmd_end).await;
        let end_rel = body.rel_src_start.saturating_add(body.src_len);
        let total_len = end_rel.saturating_sub(rel_start);
        let abs_s = ctx.scope_abs_base.saturating_add(rel_start);
        if starred {
            let od = if open_str.trim().is_empty() {
                None
            } else {
                let mut o_stream = TokenStream::from_expanded_tokens_with_origin(
                    &lex_tokens(&open_str),
                    rel_start,
                    0,
                    abs_s,
                    abs_s,
                );
                o_stream.scope_abs_base = ctx.scope_abs_base;
                read_optional_delimiter_token(&mut o_stream, ctx, cmd_end).0
            };
            let cd = if close_str.trim().is_empty() {
                None
            } else {
                let mut c_stream = TokenStream::from_expanded_tokens_with_origin(
                    &lex_tokens(&close_str),
                    rel_start,
                    0,
                    abs_s,
                    abs_s,
                );
                c_stream.scope_abs_base = ctx.scope_abs_base;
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
        let mut open_stream = TokenStream::from_expanded_tokens_with_origin(
            &lex_tokens(&open_tex),
            0,
            0,
            abs_s,
            abs_s,
        );
        open_stream.scope_abs_base = ctx.scope_abs_base;
        let (mut seq, _) = lower_stream_until(&mut open_stream, *mode, ctx, StopCond::None).await;
        seq.push(SemanticItem {
            rel_src_start: body.rel_src_start.saturating_sub(rel_start),
            src_len: body.src_len,
            node: body.node,
        });
        let abs_e = abs_s.saturating_add(total_len);
        let mut close_stream = TokenStream::from_expanded_tokens_with_origin(
            &lex_tokens(&close_tex),
            0,
            0,
            abs_e,
            abs_e,
        );
        close_stream.scope_abs_base = ctx.scope_abs_base;
        let (close_seq, _) =
            lower_stream_until(&mut close_stream, *mode, ctx, StopCond::None).await;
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

    // 4. Style, size (`fontsizev3`-aware), cramped, and `\nonscript` inline switches.
    let fsv3 = ctx
        .engine
        .as_ref()
        .is_some_and(|e| e.is_pkg_active("fontsizev3"));
    if let Some(scale) = super::font_pkgs::lookup_size_scale(name, fsv3) {
        ctx.local_size_scale = Some(scale);
        if let Some(s) = ctx.strict.as_mut() {
            s.current_size_scale = (scale as f32) / (ONE_EM as f32);
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::StyleChange {
                    style: None,
                    cramped: None,
                    scale_factor: Some(scale),
                    ink: None,
                    non_script: false,
                },
            )),
        });
    }
    if let Some(sw) = match_style_or_size_switch(name) {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(src_len, sw)),
        });
    }

    // 5. Math alphabet wrappers (`\mathrm`, `\mathbf`, `\mathcal`, `\mathbb`, `\mathfrak`, `\mathsf`, `\mathtt`, `\mathscr`, `\boldsymbol`).
    if let Some((next_font, next_bold)) = match_math_alphabet(name, *mode) {
        let sub_mode = ScopeMode {
            in_text: false,
            font: next_font,
            bold_mode: next_bold,
        };
        let arg = read_field_arg_named(cs_display, stream, sub_mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
        let end_rel = arg.rel_src_start.saturating_add(arg.src_len).max(cmd_end);
        let total_len = end_rel.saturating_sub(rel_start);
        let arg_is_braced = matches!(
            arg.node.kind,
            SemanticKind::Row {
                is_brace_scope: true,
                ..
            }
        );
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
                    edit_zone: arg_is_braced,
                },
            )),
        });
    }

    // 6. Text boxes (`\text`, `\textrm`, `\textup`, `\textbf`, `\textit`, `\emph`, `\textsf`, `\texttt`, `\mbox`, `\hbox`).
    if let Some(t_font) = match_text_box_command(name, *mode) {
        if ctx.is_strict() {
            let (body_item, txt_end) = lower_strict_text_arg_from_stream(
                stream, cmd_end, cs_display, t_font, rel_start, ctx,
            )
            .await?;
            let total_len = txt_end.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            return Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([body_item]),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                )),
            });
        }
        let sub_mode = ScopeMode {
            in_text: true,
            font: t_font,
            bold_mode: false,
        };
        let arg = read_field_arg(stream, sub_mode, ctx, cmd_end).await;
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

    // 7. Fractions & Binomials (`\frac`, `\dfrac`, `\tfrac`, `\cfrac`, `\binom`, `\dbinom`, `\tbinom`, `\genfrac`, `\nicefrac`, `\splitfrac`, `\unitfrac`).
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
        return lower_fraction_command(
            name,
            cs_display,
            rel_start,
            cmd_end,
            item_abs_start,
            stream,
            *mode,
            ctx,
        )
        .await;
    }

    // 8. Radicals (`\sqrt`, `\root ... \of`, `\uproot`, `\leftroot`).
    if matches!(name, "uproot" | "leftroot") {
        let key = if name == "uproot" {
            "@uproot"
        } else {
            "@leftroot"
        };
        if ctx.probe_macro("@in_root").is_none() {
            if ctx.is_strict() {
                ctx.strict_err_at(
                    "MisplacedMoveRoot",
                    format!("{cs_display} can appear only within a root"),
                    item_abs_end as usize,
                );
            } else {
                ctx.issue(
                    "misplaced-root",
                    format!("\\{name} can appear only within a radical degree"),
                    rel_start,
                    src_len,
                );
                let _ = read_braced_str(stream);
            }
            return None;
        }
        if ctx.local_delta.macros.contains_key(key) {
            if ctx.is_strict() {
                ctx.strict_err_at(
                    "MultipleMoveRoot",
                    format!("Multiple use of {cs_display}"),
                    item_abs_end as usize,
                );
            } else {
                ctx.issue(
                    "multiple-root",
                    format!("multiple use of \\{name} in radical degree"),
                    rel_start,
                    src_len,
                );
                let _ = read_braced_str(stream);
            }
            return None;
        }
        let n_str = if ctx.is_strict() {
            read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?.0
        } else {
            read_braced_str(stream).map(|(s, _)| s).unwrap_or_default()
        };
        let trimmed = n_str.trim();
        if !trimmed.is_empty()
            && trimmed
                .strip_prefix(['+', '-'])
                .unwrap_or(trimmed)
                .bytes()
                .all(|b| b.is_ascii_digit())
            && let Ok(val) = trimmed.parse::<i32>()
        {
            let encoded = lex_tokens(&val.to_string());
            ctx.install_macro(key.into(), MacroDef::simple(0, None, encoded.into()), false);
        } else if ctx.is_strict() {
            ctx.strict_err_at(
                "IntegerArg",
                format!("The argument to {cs_display} must be an integer"),
                stream.err_offset(ctx),
            );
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
        let deg = read_radical_bracket_deg(cs_display, stream, *mode, ctx).await;
        if ctx.has_strict_err() {
            return None;
        }
        let body = read_field_arg_named(cs_display, stream, *mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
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
        if ctx.is_strict() {
            let mut raw_deg_items: Vec<StreamItem> = Vec::new();
            let mut brace_depth = 0usize;
            let mut found_of_end: Option<u32> = None;
            while let Some(it) = stream.next() {
                let it_end = it.rel_start().saturating_add(it.src_len());
                if let StreamItem::Cst {
                    elem: CstElement::Node(n),
                    rel_start: ns,
                    src_len: nl,
                } = &it
                    && n.kind == NodeKind::MalformedScope
                {
                    let mut flat = Vec::new();
                    flatten_elements_to_tokens(&[CstElement::Node(Arc::clone(n))], &mut flat);
                    stream.push_expanded_tokens(&flat, *ns, *nl);
                    continue;
                }
                if let Some(tok) = it.as_token() {
                    match tok.kind() {
                        TokenKind::OpenBrace => brace_depth += 1,
                        TokenKind::CloseBrace => {
                            if brace_depth == 0 {
                                ctx.strict_err_at(
                                    "ExtraCloseLooking",
                                    "Extra close brace while looking for \\of",
                                    stream.err_offset(ctx),
                                );
                                return None;
                            }
                            brace_depth -= 1;
                        }
                        TokenKind::ControlWord
                            if brace_depth == 0
                                && split_control_word_name(tok.as_str()).0 == "of" =>
                        {
                            found_of_end = Some(it_end);
                            break;
                        }
                        _ => {}
                    }
                }
                raw_deg_items.push(it);
            }
            let Some(of_end) = found_of_end else {
                ctx.strict_err_at(
                    "TokenNotFoundForCommand",
                    format!("Could not find \\of for {cs_display}"),
                    stream.err_offset(ctx),
                );
                return None;
            };
            ctx.depth += 1;
            ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
            let saved = ctx.enter_local_group();
            ctx.install_macro(
                "@in_root".into(),
                MacroDef::simple(0, None, Arc::from(&[][..])),
                false,
            );
            let mut deg_stream =
                TokenStream::from_items_with_end(raw_deg_items, stream.last_abs_end);
            deg_stream.scope_abs_base = ctx.scope_abs_base;
            let (mut deg_items, _) =
                lower_stream_until(&mut deg_stream, *mode, ctx, StopCond::None).await;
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
            let up_mu = read_shift(ctx, "@uproot");
            let left_mu = read_shift(ctx, "@leftroot");
            ctx.exit_local_group(saved);
            ctx.depth -= 1;
            if ctx.has_strict_err() {
                return None;
            }
            let deg_start = deg_items.first().map_or(cmd_end, |f| f.rel_src_start);
            let deg_end = deg_items
                .last()
                .map_or(of_end, |l| l.rel_src_start + l.src_len);
            for it in &mut deg_items {
                it.rel_src_start = it.rel_src_start.saturating_sub(deg_start);
            }
            let body = read_field_arg_named("\\of", stream, *mode, ctx, of_end).await;
            if ctx.has_strict_err() {
                return None;
            }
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
        ctx.depth += 1;
        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
        let saved = ctx.enter_local_group();
        ctx.install_macro(
            "@in_root".into(),
            MacroDef::simple(0, None, Arc::from(&[][..])),
            false,
        );
        let (mut deg_items, reason) =
            lower_stream_until(stream, *mode, ctx, StopCond::OfKeyword).await;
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
        let up_mu = read_shift(ctx, "@uproot");
        let left_mu = read_shift(ctx, "@leftroot");
        ctx.exit_local_group(saved);
        ctx.depth -= 1;
        if ctx.has_strict_err() {
            return None;
        }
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
        let body = read_field_arg_named("\\of", stream, *mode, ctx, of_end).await;
        if ctx.has_strict_err() {
            return None;
        }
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
        let (open_delim, after_open) = if ctx.is_strict() {
            read_strict_delimiter_token(cs_display, false, stream, ctx, cmd_end)?
        } else {
            read_delimiter_token(stream, ctx, cmd_end)
        };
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
        let saved_scale = ctx.strict.as_deref_mut().map_or(1.0, |s| {
            if !out_items.is_empty()
                && let Some(al) = s.align_stack.last_mut()
            {
                al.cell_has_items = true;
            }
            s.align_stack.push(super::AlignmentCtx {
                env_kind: "\\left".into(),
                ..super::AlignmentCtx::default()
            });
            s.current_size_scale
        });

        let mut seg_mode = *mode;

        loop {
            let (mut seg_items, reason, end_mode) =
                super::lower_stream_until_mode(stream, seg_mode, ctx, StopCond::RightDelim).await;
            if ctx.has_strict_err() {
                if let Some(s) = ctx.strict.as_deref_mut() {
                    let _ = s.align_stack.pop();
                    s.current_size_scale = saved_scale;
                }
                return None;
            }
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
                    seg_hint_start = ms.saturating_sub(0).saturating_add(ml);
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
                _ => {
                    if ctx.is_strict() {
                        super::report_unclosed_left_at_boundary(stream, ctx);
                        if let Some(s) = ctx.strict.as_deref_mut() {
                            let _ = s.align_stack.pop();
                            s.current_size_scale = saved_scale;
                        }
                        return None;
                    }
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

        if let Some(s) = ctx.strict.as_deref_mut() {
            let _ = s.align_stack.pop();
            s.current_size_scale = saved_scale;
        }
        if !ctx.is_strict() {
            let inner_global = std::mem::replace(&mut ctx.global_delta, saved_global);
            *ctx.env = saved_env;
            if inner_global.has_entries() {
                ctx.env.merge_from(&inner_global);
                ctx.global_delta.merge_from(&inner_global);
                saved_local.merge_from(&inner_global);
            }
            ctx.local_delta = saved_local;
        }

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
        if ctx.is_strict() {
            let _ = read_strict_delimiter_token(cs_display, false, stream, ctx, cmd_end)?;
            let err_off = stream.err_offset(ctx);
            if name == "right" {
                ctx.strict_err_at(
                    "MissingLeftExtraRight",
                    "Missing \\left or extra \\right",
                    err_off,
                );
            } else {
                ctx.strict_err_at("ExtraMiddle", format!("Extra {cs_display}"), err_off);
            }
            return None;
        }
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
        let (delim, end_rel) = if ctx.is_strict() {
            read_strict_delimiter_token(cs_display, true, stream, ctx, cmd_end)?
        } else {
            read_delimiter_token(stream, ctx, cmd_end)
        };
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
        let body = read_field_arg_named(cs_display, stream, *mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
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
        let body = read_field_arg_named(cs_display, stream, *mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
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
        if sq {
            let th_opt = if ctx.is_strict() {
                let o = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                if ctx.has_strict_err() {
                    return None;
                }
                o
            } else {
                read_optional_bracket_str(stream).map(|(s, _)| s)
            };
            if let Some(th_str) = th_opt {
                if !th_str.trim().is_empty() {
                    if let Some(mut d) = parse_dim_str(&th_str) {
                        d.value = d.value.max(0);
                        rule_thickness = Some(d);
                    } else if ctx.is_strict() {
                        ctx.strict_err_at(
                            "BracketMustBeDimension",
                            format!("Bracket argument to {cs_display} must be a dimension"),
                            stream.err_offset(ctx),
                        );
                        return None;
                    } else {
                        ctx.issue(
                            "bad-dim",
                            format!("invalid dimension '{th_str}' for \\{name}"),
                            rel_start,
                            src_len,
                        );
                    }
                }
                let arm_opt = if ctx.is_strict() {
                    let o = read_optional_bracket_checked(stream, cmd_end, ctx).map(|(s, _)| s);
                    if ctx.has_strict_err() {
                        return None;
                    }
                    o
                } else {
                    read_optional_bracket_str(stream).map(|(s, _)| s)
                };
                if let Some(arm_str) = arm_opt
                    && !arm_str.trim().is_empty()
                {
                    if let Some(mut d) = parse_dim_str(&arm_str) {
                        d.value = d.value.max(0);
                        arm_len = Some(d);
                    } else if ctx.is_strict() {
                        ctx.strict_err_at(
                            "BracketMustBeDimension",
                            format!("Bracket argument to {cs_display} must be a dimension"),
                            stream.err_offset(ctx),
                        );
                        return None;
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
        }
        let body = read_field_arg_named(cs_display, stream, *mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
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
            let over_arg = read_field_arg_named(cs_display, stream, *mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return None;
            }
            let after_o = over_arg.rel_src_start.saturating_add(over_arg.src_len);
            let under_arg = read_field_arg_named(cs_display, stream, *mode, ctx, after_o).await;
            if ctx.has_strict_err() {
                return None;
            }
            let after_u = under_arg.rel_src_start.saturating_add(under_arg.src_len);
            let base = read_field_arg_named(cs_display, stream, *mode, ctx, after_u).await;
            if ctx.has_strict_err() {
                return None;
            }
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
            let sub = read_optional_bracket_math_arg_checked(cs_display, stream, *mode, ctx).await;
            if ctx.has_strict_err() {
                return None;
            }
            sub
        } else {
            None
        };
        let label = read_field_arg_named(cs_display, stream, *mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
        let base = read_field_arg_named(
            cs_display,
            stream,
            *mode,
            ctx,
            label.rel_src_start.saturating_add(label.src_len),
        )
        .await;
        if ctx.has_strict_err() {
            return None;
        }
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
        let saved_grp = ctx.enter_local_group();
        let (mut over_items, reason) =
            lower_stream_until(stream, *mode, ctx, StopCond::OverKeyword).await;
        ctx.exit_local_group(saved_grp);
        if ctx.has_strict_err() {
            return None;
        }
        let over_end = match reason {
            StopReason::OverKeyword { end_rel } => end_rel,
            _ => {
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "MissingOverForBuildrel",
                        "Missing \\over for \\buildrel",
                        stream.err_offset(ctx),
                    );
                    return None;
                }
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
        let base = read_field_arg_named("\\over", stream, *mode, ctx, over_end).await;
        if ctx.has_strict_err() {
            return None;
        }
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
        let under = read_optional_bracket_math_arg_checked(cs_display, stream, *mode, ctx).await;
        if ctx.has_strict_err() {
            return None;
        }
        let over = read_field_arg_named(cs_display, stream, *mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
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
                    custom_kerns_mu: None,
                },
            )),
        });
    }

    // 13. Color & Box commands (`\color`, `\textcolor`, `\colorbox`, `\fcolorbox`, `\boxed`, `\fbox`, `\framebox`, `\makebox`, `\bbox`, `\style`).
    if let Some(res) = try_lower_color_or_box(
        name, owner_pkg, cs_display, rel_start, src_len, cmd_end, stream, *mode, ctx,
    )
    .await
    {
        return res;
    }

    // 14. Phantoms, Smash, Lap, Raise/Lower, Kerns, Rules, Cancel, Enclose.
    if let Some(res) = try_lower_box_adjustment(
        name, owner_pkg, cs_display, rel_start, src_len, cmd_end, stream, *mode, ctx, out_items,
    )
    .await
    {
        return res;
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
        if !mode.bold_mode
            && let Some((word_label, arg_end)) = try_consume_plain_opname(stream)
        {
            let total_len = arg_end.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            return Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::OpAtom {
                        large_ch: None,
                        small_ch: None,
                        label: Some(word_label),
                        body: None,
                        limits: lims,
                    },
                )),
            });
        }
        let op_mode = ScopeMode {
            in_text: false,
            font: FontChoice::Roman,
            bold_mode: mode.bold_mode,
        };
        let mut body = read_field_arg_named(cs_display, stream, op_mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
        // Inside `\operatorname`, `amsopn` maps `*` -> `∗` (`\u{2217}`) and `-` -> `−` (`\u{2212}`) with `Ord` class!
        fn map_opname_node(
            node: &Arc<SemanticNode>,
            ctx: &mut LowerCtx<'_, '_>,
        ) -> Arc<SemanticNode> {
            match &node.kind {
                SemanticKind::Sym {
                    raw_ch: c @ ('*' | '-'),
                    font,
                    bold_mode,
                    in_text: false,
                    ..
                } => {
                    let mapped = if *c == '*' { '\u{2217}' } else { '\u{2212}' };
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    Arc::new(SemanticNode::new(
                        node.src_len,
                        SemanticKind::Sym {
                            raw_ch: mapped,
                            styled_ch: mapped,
                            font: *font,
                            bold_mode: *bold_mode,
                            in_text: false,
                            class: SemAtomClass::Ord,
                        },
                    ))
                }
                SemanticKind::Sym {
                    raw_ch: c @ ('\u{2217}' | '\u{2212}'),
                    styled_ch,
                    font,
                    bold_mode,
                    in_text: false,
                    class,
                } if *class != SemAtomClass::Ord => {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    Arc::new(SemanticNode::new(
                        node.src_len,
                        SemanticKind::Sym {
                            raw_ch: *c,
                            styled_ch: *styled_ch,
                            font: *font,
                            bold_mode: *bold_mode,
                            in_text: false,
                            class: SemAtomClass::Ord,
                        },
                    ))
                }
                SemanticKind::Row {
                    items,
                    is_brace_scope,
                    edit_zone,
                } => {
                    let mut changed = false;
                    let mut next_items = Vec::with_capacity(items.len());
                    for it in items.iter() {
                        let mapped_n = map_opname_node(&it.node, ctx);
                        if !Arc::ptr_eq(&mapped_n, &it.node) {
                            changed = true;
                        }
                        next_items.push(SemanticItem {
                            rel_src_start: it.rel_src_start,
                            src_len: it.src_len,
                            node: mapped_n,
                        });
                    }
                    if changed {
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        Arc::new(SemanticNode::new(
                            node.src_len,
                            SemanticKind::Row {
                                items: next_items.into(),
                                is_brace_scope: *is_brace_scope,
                                edit_zone: *edit_zone,
                            },
                        ))
                    } else {
                        Arc::clone(node)
                    }
                }
                _ => Arc::clone(node),
            }
        }
        body.node = map_opname_node(&body.node, ctx);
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
        let body = read_field_arg_named(cs_display, stream, *mode, ctx, cmd_end).await;
        if ctx.has_strict_err() {
            return None;
        }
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
    if let Some(special) = try_lower_special_command(
        name,
        cs_display,
        rel_start,
        src_len,
        cmd_end,
        item_abs_start,
        stream,
        *mode,
        ctx,
        out_items,
    )
    .await
    {
        return special;
    }

    if matches!(name, "displaybreak" | "allowdisplaybreaks") {
        if ctx.is_strict() {
            if let Some((opt_s, _)) = read_optional_bracket_checked(stream, cmd_end, ctx) {
                let err_off = stream.err_offset(ctx);
                let parse_ams_int = |s: &str| -> Option<i64> {
                    let t = s.trim();
                    let digits = t.trim_start_matches(['+', '-']);
                    let neg = t[..t.len() - digits.len()].matches('-').count() % 2 == 1;
                    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                        return None;
                    }
                    let val: i64 = match digits.trim_start_matches('0') {
                        "" => 0,
                        d if d.len() > 10 => return None,
                        d => d.parse().ok()?,
                    };
                    if val > i64::from(i32::MAX) {
                        return None;
                    }
                    Some(if neg { -val } else { val })
                };
                match parse_ams_int(&opt_s) {
                    Some(n) if name != "allowdisplaybreaks" || (0..=4).contains(&n) => {}
                    _ => {
                        ctx.strict_err_at("InvalidNumber", "Invalid number", err_off);
                    }
                }
            }
            return None;
        }
        let _ = read_optional_bracket_str(stream);
        return None;
    }

    if name == "hdotsfor" && ctx.is_strict() {
        let parse_ams_int = |s: &str| -> Option<i64> {
            let t = s.trim();
            let digits = t.trim_start_matches(['+', '-']);
            let neg = t[..t.len() - digits.len()].matches('-').count() % 2 == 1;
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let val: i64 = match digits.trim_start_matches('0') {
                "" => 0,
                d if d.len() > 10 => return None,
                d => d.parse().ok()?,
            };
            if val > i64::from(i32::MAX) {
                return None;
            }
            Some(if neg { -val } else { val })
        };
        let parse_ams_factor = |s: &str| -> Option<f32> {
            let t = s.trim();
            let num_part = t.trim_start_matches(['+', '-']);
            let neg = t[..t.len() - num_part.len()].matches('-').count() % 2 == 1;
            let norm = num_part.replace(',', ".");
            let valid = !norm.is_empty()
                && norm != "."
                && norm.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                && norm.matches('.').count() <= 1;
            let v: f32 = valid.then(|| norm.parse().ok()).flatten()?;
            if !v.is_finite() || v >= 16384.0 {
                return None;
            }
            Some(if neg { -v } else { v })
        };

        let mut end_pos = cmd_end;
        let spread =
            if let Some((sp_str, sp_end)) = read_optional_bracket_checked(stream, cmd_end, ctx) {
                end_pos = sp_end;
                let Some(f) = parse_ams_factor(&sp_str) else {
                    ctx.strict_err_at("InvalidNumber", "Invalid number", stream.err_offset(ctx));
                    return None;
                };
                f
            } else {
                if ctx.has_strict_err() {
                    return None;
                }
                1.0f32
            };

        let (cols_raw, cols_end) = read_raw_arg_text_checked(stream, end_pos, cs_display, ctx)?;
        end_pos = end_pos.max(cols_end);
        let after_arg = stream.err_offset(ctx);
        let Some(n_i64) = parse_ams_int(&cols_raw).filter(|&v| v >= 1) else {
            ctx.strict_err_at("InvalidNumber", "Invalid number", after_arg);
            return None;
        };
        let n = n_i64 as usize;
        if n > ctx.max_buffer() {
            ctx.strict_err_at(
                "MaxBufferSize",
                "MathJax internal buffer size exceeded; is there a recursive macro call?",
                after_arg,
            );
            return None;
        }
        let check_res = ctx.strict.as_deref_mut().and_then(|s| {
            let al = s.align_stack.last_mut()?;
            if (!al.is_alignment && !al.is_array)
                || al.cell_has_items
                || !out_items.is_empty()
                || al.spanned_cols.is_some()
            {
                return Some(Err("Misplaced"));
            }
            if let Some(lim) = al.col_limit
                && al.col_idx.saturating_add(n) > lim
            {
                return Some(Err("ExtraAlignTab"));
            }
            al.spanned_cols = Some(n);
            Some(Ok(()))
        });
        match check_res {
            Some(Ok(())) => {}
            Some(Err("ExtraAlignTab")) => {
                ctx.strict_err_at(
                    "ExtraAlignTab",
                    "Extra alignment tab has been changed to \\cr",
                    after_arg,
                );
                return None;
            }
            _ => {
                ctx.strict_err_at("Misplaced", format!("Misplaced {cs_display}"), after_arg);
                return None;
            }
        }
        let total_len = end_pos.saturating_sub(rel_start).max(src_len);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::DotsFor {
                    columns: n as u32,
                    spread_em: em_from_f32(spread.max(0.0)),
                },
            )),
        });
    }

    // 16b. Extra package constructs (`physics`, `empheq`, `textcomp`, `\mmlToken`, `\penalty`, `\hdotsfor`, `\minCDarrowwidth`).
    let allow_extra = !ctx.is_strict()
        || owner_pkg != "base"
        || matches!(name, "mmlToken" | "penalty" | "hdotsfor");
    if allow_extra
        && let Some(ext) = extra_pkgs::try_lower_extra_command(
            name, rel_start, src_len, cmd_end, stream, *mode, ctx,
        )
        .await
    {
        if ctx.has_strict_err() {
            return None;
        }
        return match ext {
            extra_pkgs::ExtraCmdOut::Item(item) => Some(item),
            extra_pkgs::ExtraCmdOut::Expanded => None,
        };
    }

    // 17. Symbol lookup (`\alpha`, `\beta`, `\leq`, `\infty`, `\cdots`, `\partial`, ...).
    if let Some((ch, cls, kind)) = symbol_command(name) {
        return Some(make_symbol_item(
            ch,
            conv_atom_class(cls),
            kind,
            rel_start,
            src_len,
            *mode,
            ctx,
        ));
    }

    // 17b. Environment delimiters produced via macro expansion (`\def\a{\begin{matrix}...\end{matrix}}\a`).
    if name == "begin" {
        return Some(
            lower_expanded_begin_env(rel_start, src_len, cmd_end, stream, *mode, ctx).await,
        );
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
    if ctx.is_strict() {
        ctx.strict_err_at(
            "UndefinedControlSequence",
            format!("Undefined control sequence {cs_display}"),
            item_abs_end as usize,
        );
        return None;
    }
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

/// Lowers raw text content inside `\text{...}`, `\tag{...}`, `\newtagform`, or `numcases` Col-2
/// in strict mode, matching MathJax's `internalMath` both without and with `textmacros`.
async fn lower_strict_text_arg_from_stream(
    stream: &mut TokenStream,
    cmd_end: u32,
    cs_display: &str,
    font: FontChoice,
    outer_rel_start: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<(SemanticItem, u32)> {
    let text_font = if font == FontChoice::DefaultMath {
        FontChoice::Roman
    } else {
        font
    };
    let textmacros = ctx.engine.as_ref().is_some_and(|e| e.textmacros_active());
    if textmacros {
        stream.skip_ws_and_comments();
        let is_cst_brace = matches!(
            stream.peek(),
            Some(StreamItem::Cst {
                elem: CstElement::Node(n),
                ..
            }) if n.kind == NodeKind::BraceScope && n.children.len() >= 2
        );
        if is_cst_brace {
            let next_it = stream.next().unwrap();
            let b_rel = next_it.rel_start();
            let b_len = next_it.src_len();
            let b_end = b_rel.saturating_add(b_len);
            let close_abs = next_it.abs_end(ctx.scope_abs_base);
            stream.last_abs_end = close_abs;
            let StreamItem::Cst {
                elem: CstElement::Node(cst_sub),
                ..
            } = next_it
            else {
                unreachable!()
            };
            if ctx.depth >= MAX_NESTING {
                ctx.strict_err_at(
                    "MaxNesting",
                    "TeX capacity exceeded, sorry",
                    close_abs as usize,
                );
                return None;
            }
            ctx.depth += 1;
            let open_len = cst_sub.children[0].text_len();
            let saved_abs = ctx.scope_abs_base;
            let saved_boundary = ctx
                .strict
                .as_ref()
                .map(|s| s.enclosing_boundary.clone())
                .unwrap_or_default();
            let saved_fallback = ctx.strict.as_ref().and_then(|s| s.fallback_err_offset);
            let saved_scale = ctx.strict.as_ref().map_or(1.0, |s| s.current_size_scale);
            let saved_local_sz = ctx.local_size_scale;
            ctx.scope_abs_base = saved_abs.saturating_add(b_rel + open_len);
            if let Some(s) = ctx.strict.as_mut() {
                s.enclosing_boundary = super::EnclosingBoundary::Stop;
                s.fallback_err_offset = Some(close_abs as usize);
            }
            let inner_slice = &cst_sub.children[1..cst_sub.children.len() - 1];
            let mut sub_stream_items = Vec::with_capacity(inner_slice.len() + 2);
            super::flatten_cst_for_strict(inner_slice, 0, &mut sub_stream_items);
            let mut sub_stream = TokenStream::from_items_with_end(sub_stream_items, close_abs);
            sub_stream.scope_abs_base = ctx.scope_abs_base;
            let text_mode = ScopeMode {
                in_text: true,
                font: text_font,
                bold_mode: false,
            };
            let (mut sub_items, _, _) = super::lower_stream_until_scoped(
                &mut sub_stream,
                text_mode,
                ctx,
                StopCond::None,
                false,
            )
            .await;
            ctx.scope_abs_base = saved_abs;
            ctx.local_size_scale = saved_local_sz;
            if let Some(s) = ctx.strict.as_mut() {
                s.enclosing_boundary = saved_boundary;
                s.fallback_err_offset = saved_fallback;
                s.current_size_scale = saved_scale;
            }
            ctx.depth -= 1;
            if ctx.has_strict_err() {
                return None;
            }
            let total_len = b_end.max(cmd_end).saturating_sub(outer_rel_start);
            let shift = b_rel
                .saturating_add(open_len)
                .saturating_sub(outer_rel_start);
            for it in &mut sub_items {
                let rs = it.rel_src_start.saturating_add(shift).min(total_len);
                let sl = it.src_len.min(total_len.saturating_sub(rs));
                if sl != it.src_len {
                    *it = super::rebase_item_span(it.clone(), rs, sl);
                } else {
                    it.rel_src_start = rs;
                }
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            return Some((
                SemanticItem {
                    rel_src_start: 0,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Row {
                            items: sub_items.into(),
                            is_brace_scope: false,
                            edit_zone: false,
                        },
                    )),
                },
                b_end,
            ));
        }
    }

    let (raw_txt, txt_end) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
    let err_off = stream.err_offset(ctx);
    let total_len = txt_end.max(cmd_end).saturating_sub(outer_rel_start);
    let mut lowered = lower_strict_text_piece(&raw_txt, text_font, err_off, ctx).await?;
    if lowered.node.src_len != total_len {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        lowered = SemanticItem {
            rel_src_start: 0,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: Arc::from([lowered]),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            )),
        };
    }
    Some((lowered, txt_end))
}

pub(super) async fn lower_strict_text_piece(
    raw: &str,
    font: FontChoice,
    err_off: usize,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    fn frame<'f, 'a, 'b>(
        calls: &crate::stack::Calls,
        raw: &'f str,
        font: FontChoice,
        err_off: usize,
        ctx: &'f mut LowerCtx<'a, 'b>,
        out: crate::stack::Out<Option<SemanticItem>>,
    ) -> crate::stack::Frame<'f> {
        calls.frame(|| async move {
            out.set(lower_strict_text_piece_inner(raw, font, err_off, ctx).await)
        })
    }
    let calls = ctx.calls.clone();
    calls
        .call_with(|out| frame(&calls, raw, font, err_off, ctx, out))
        .await
}

async fn lower_strict_text_piece_inner(
    raw: &str,
    font: FontChoice,
    err_off: usize,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    let text_font = if font == FontChoice::DefaultMath {
        FontChoice::Roman
    } else {
        font
    };
    let textmacros = ctx.engine.as_ref().is_some_and(|e| e.textmacros_active());

    if textmacros {
        if ctx.depth >= MAX_NESTING {
            ctx.strict_err_at("MaxNesting", "TeX capacity exceeded, sorry", err_off);
            return None;
        }
        ctx.depth += 1;
        let saved_boundary = ctx
            .strict
            .as_ref()
            .map(|s| s.enclosing_boundary.clone())
            .unwrap_or_default();
        let saved_fallback = ctx.strict.as_ref().and_then(|s| s.fallback_err_offset);
        let saved_scale = ctx.strict.as_ref().map_or(1.0, |s| s.current_size_scale);
        if let Some(s) = ctx.strict.as_mut() {
            s.enclosing_boundary = super::EnclosingBoundary::Stop;
            s.fallback_err_offset = Some(err_off);
        }
        let toks = lex_tokens(raw);
        let mut sub_stream = TokenStream::from_expanded_tokens_with_origin(
            &toks,
            0,
            0,
            err_off as u32,
            err_off as u32,
        );
        let text_mode = ScopeMode {
            in_text: true,
            font: text_font,
            bold_mode: false,
        };
        let (sub_items, _, _) = super::lower_stream_until_scoped(
            &mut sub_stream,
            text_mode,
            ctx,
            StopCond::None,
            false,
        )
        .await;
        if let Some(s) = ctx.strict.as_mut() {
            s.enclosing_boundary = saved_boundary;
            s.fallback_err_offset = saved_fallback;
            s.current_size_scale = saved_scale;
        }
        ctx.depth -= 1;
        if ctx.has_strict_err() {
            return None;
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Row {
                    items: sub_items.into(),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            )),
        });
    }

    // Base `internalMath` (`!textmacros`): only `$...$`, `\(...\)`, `\ref{...}`, `\eqref{...}`,
    // `\U{hex}`, and escaped `\$`, `\{`, `\}`, `\\` are interpreted; everything else is plain text!
    let mut chars: Vec<char> = raw.chars().collect();
    let mut items: Vec<SemanticItem> = Vec::new();
    let emit_plain = |slice: &[char],
                      text_font: FontChoice,
                      items: &mut Vec<SemanticItem>,
                      ctx: &mut LowerCtx<'_, '_>| {
        let mode = ScopeMode {
            in_text: true,
            font: text_font,
            bold_mode: false,
        };
        let mut escaped = false;
        let mut prev_ws = false;
        for &ch in slice {
            let norm = if matches!(ch, '\n' | '\r' | '\t') {
                ' '
            } else {
                ch
            };
            if !escaped {
                if matches!(norm, '{' | '}') {
                    prev_ws = false;
                    continue;
                }
                if norm == '~' {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    items.push(SemanticItem {
                        rel_src_start: 0,
                        src_len: 0,
                        node: Arc::new(SemanticNode::new(
                            0,
                            SemanticKind::WordSpace { breakable: false },
                        )),
                    });
                    prev_ws = false;
                    continue;
                }
                if norm == ' ' {
                    if !prev_ws {
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        items.push(SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: Arc::new(SemanticNode::new(
                                0,
                                SemanticKind::WordSpace { breakable: true },
                            )),
                        });
                    }
                    prev_ws = true;
                    continue;
                }
            }
            prev_ws = false;
            items.push(make_text_char_item(norm, 0, 0, mode, ctx));
            escaped = norm == '\\' && !escaped;
        }
    };

    let mut i = 0usize;
    let mut k = 0usize;
    let mut matching: &str = "";
    let mut braces = 0usize;

    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '$' => {
                if matching == "$" && braces == 0 {
                    let math_src: String = chars[k..i - 1].iter().collect();
                    let sub_it = lower_strict_inline_math_in_text(&math_src, err_off, ctx).await?;
                    items.push(sub_it);
                    matching = "";
                    k = i;
                } else if matching.is_empty() {
                    if k + 1 < i {
                        emit_plain(&chars[k..i - 1], text_font, &mut items, ctx);
                    }
                    matching = "$";
                    k = i;
                }
            }
            '{' if !matching.is_empty() => braces += 1,
            '}' => {
                if matching == "}" && braces == 0 {
                    let math_src: String = chars[k..i].iter().collect();
                    let sub_it = lower_strict_inline_math_in_text(&math_src, err_off, ctx).await?;
                    items.push(sub_it);
                    matching = "";
                    k = i;
                } else if !matching.is_empty() && braces > 0 {
                    braces -= 1;
                }
            }
            '\\' => {
                if matching.is_empty() {
                    let rest: String = chars[i..].iter().collect();
                    let ref_kw = rest
                        .strip_prefix("eqref")
                        .or_else(|| rest.strip_prefix("ref"));
                    if let Some(after_kw) = ref_kw {
                        let ws_trimmed = after_kw.trim_start();
                        if ws_trimmed.starts_with('{') {
                            let consumed_bytes = rest.len() - ws_trimmed.len() + 1;
                            let consumed_chars = rest[..consumed_bytes].chars().count();
                            if k + 1 < i {
                                emit_plain(&chars[k..i - 1], text_font, &mut items, ctx);
                            }
                            matching = "}";
                            k = i - 1;
                            i += consumed_chars;
                            continue;
                        }
                    }
                }
                let Some(&nc) = chars.get(i) else {
                    continue;
                };
                i += 1;
                if nc == '(' && matching.is_empty() {
                    if k + 2 < i {
                        emit_plain(&chars[k..i - 2], text_font, &mut items, ctx);
                    }
                    matching = ")";
                    k = i;
                } else if nc == ')' && matching == ")" && braces == 0 {
                    let math_src: String = chars[k..i - 2].iter().collect();
                    let sub_it = lower_strict_inline_math_in_text(&math_src, err_off, ctx).await?;
                    items.push(sub_it);
                    matching = "";
                    k = i;
                } else if matches!(nc, '$' | '{' | '}' | '\\') && matching.is_empty() {
                    i -= 1;
                    chars.remove(i - 1);
                } else if nc == 'U' {
                    let rest: String = chars[i..].iter().collect();
                    let trimmed = rest.trim_start();
                    let ws_len = rest.len() - trimmed.len();
                    let parsed = if let Some(after_open) = trimmed.strip_prefix('{') {
                        after_open.find('}').and_then(|close_idx| {
                            let hex = after_open[..close_idx].trim();
                            ((1..=6).contains(&hex.len())
                                && hex.bytes().all(|b| b.is_ascii_hexdigit()))
                            .then(|| {
                                u32::from_str_radix(hex, 16)
                                    .ok()
                                    .and_then(char::from_u32)
                                    .map(|ch| (ch, ws_len + 1 + close_idx + 1))
                            })
                            .flatten()
                        })
                    } else {
                        trimmed
                            .chars()
                            .next()
                            .filter(|c| c.is_ascii_hexdigit())
                            .and_then(|c| {
                                u32::from_str_radix(&c.to_string(), 16)
                                    .ok()
                                    .and_then(char::from_u32)
                                    .map(|ch| (ch, ws_len + c.len_utf8()))
                            })
                    };
                    let Some((uch, byte_len)) = parsed else {
                        ctx.strict_err_at(
                            "BadRawUnicode",
                            "Argument to \\U must a hexadecimal number with 1 to 6 digits",
                            err_off,
                        );
                        return None;
                    };
                    let ch_count = rest[..byte_len].chars().count();
                    chars.splice(i - 2..i + ch_count, [uch]);
                    i -= 1;
                }
            }
            _ => {}
        }
    }

    if !matching.is_empty() {
        ctx.strict_err_at(
            "MathNotTerminated",
            "Math mode is not properly terminated",
            err_off,
        );
        return None;
    }
    if k < chars.len() {
        emit_plain(&chars[k..], text_font, &mut items, ctx);
    }

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Some(SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::Row {
                items: items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    })
}

async fn lower_strict_inline_math_in_text(
    math_src: &str,
    err_off: usize,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    if ctx.depth >= MAX_NESTING {
        ctx.strict_err_at("MaxNesting", "TeX capacity exceeded, sorry", err_off);
        return None;
    }
    ctx.depth += 1;
    let saved_boundary = ctx
        .strict
        .as_ref()
        .map(|s| s.enclosing_boundary.clone())
        .unwrap_or_default();
    let saved_fallback = ctx.strict.as_ref().and_then(|s| s.fallback_err_offset);
    let saved_scale = ctx.strict.as_ref().map_or(1.0, |s| s.current_size_scale);
    if let Some(s) = ctx.strict.as_mut() {
        s.enclosing_boundary = super::EnclosingBoundary::Stop;
        s.fallback_err_offset = Some(err_off);
    }
    let toks = lex_tokens(math_src);
    let mut sub_stream =
        TokenStream::from_expanded_tokens_with_origin(&toks, 0, 0, err_off as u32, err_off as u32);
    let math_mode = ScopeMode {
        in_text: false,
        font: FontChoice::DefaultMath,
        bold_mode: false,
    };
    let (math_items, _, _) =
        super::lower_stream_until_scoped(&mut sub_stream, math_mode, ctx, StopCond::None, false)
            .await;
    if let Some(s) = ctx.strict.as_mut() {
        s.enclosing_boundary = saved_boundary;
        s.fallback_err_offset = saved_fallback;
        s.current_size_scale = saved_scale;
    }
    ctx.depth -= 1;
    if ctx.has_strict_err() {
        return None;
    }
    let mut row_items = Vec::with_capacity(math_items.len() + 1);
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    row_items.push(SemanticItem {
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
    for mut it in math_items {
        it.rel_src_start = 0;
        it.src_len = 0;
        it.node = remap_synthetic_node(&it.node, 0);
        row_items.push(it);
    }
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Some(SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::Row {
                items: row_items.into(),
                is_brace_scope: true,
                edit_zone: false,
            },
        )),
    })
}

async fn lower_expanded_begin_env(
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
    let calls = ctx.calls.clone();
    let sub_out = lower_scope_cached(
        &calls,
        &sub_cst,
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
        outer_len: total_len,
        inner_1to1: None,
    };
    merge_synthetic_scope_deps(ctx, &sub_out, rel_start, span_map);
    let remapped = remap_synthetic_node_with_map(&calls, &sub_out.node, 0, 0, total_len, span_map);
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
        "boldsymbol" | "bm" => (
            if mode.font == FontChoice::DefaultMath {
                FontChoice::DefaultMath
            } else {
                mode.font.to_bold()
            },
            true,
        ),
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

#[allow(clippy::too_many_arguments)]
async fn lower_fraction_command(
    name: &str,
    cs_display: &str,
    rel_start: u32,
    cmd_end: u32,
    item_abs_start: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    // In strict mode, `\unitfrac` and `\nicefrac` follow `units/configuration.rs` (`loose`, `ugly`)!
    if ctx.is_strict() && name == "unitfrac" {
        if !ctx.check_max_macros(true, (ctx.scope_abs_base + cmd_end) as usize) {
            return None;
        }
        let val_opt = read_optional_bracket_checked(stream, cmd_end, ctx);
        if ctx.has_strict_err() {
            return None;
        }
        let (num_s, e1) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
        let (den_s, e2) = read_raw_arg_text_checked(stream, e1, cs_display, ctx)?;
        let (loose, _) = ctx
            .engine
            .as_ref()
            .map_or((false, false), |e| e.units_opts());
        let mut syn = String::new();
        if let Some((v, _)) = val_opt.filter(|(v, _)| !v.is_empty()) {
            syn.push_str(&v);
            syn.push_str(if loose { "~" } else { "\\," });
        }
        syn.push_str(&format!("\\nicefrac[\\mathrm]{{{num_s}}}{{{den_s}}}"));
        let total_len = e2.max(cmd_end).saturating_sub(rel_start);
        let toks = lex_tokens(&syn);
        let exp_b: usize = toks.iter().map(|t| t.as_str().len()).sum();
        if !ctx.check_buffer_len(
            exp_b.saturating_add(stream.remaining_byte_len()),
            stream.err_offset(ctx),
        ) {
            return None;
        }
        stream.push_expanded_tokens_with_origin(
            &toks,
            rel_start,
            total_len,
            item_abs_start,
            stream.last_abs_end,
        );
        return None;
    }
    if ctx.is_strict() && name == "nicefrac" {
        let font_opt = read_optional_bracket_checked(stream, cmd_end, ctx)
            .map(|(f, _)| f)
            .unwrap_or_default();
        if ctx.has_strict_err() {
            return None;
        }
        let (num_s, e1) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)?;
        let (den_s, e2) = read_raw_arg_text_checked(stream, e1, cs_display, ctx)?;
        let total_len = e2.max(cmd_end).saturating_sub(rel_start);
        let (_, ugly) = ctx
            .engine
            .as_ref()
            .map_or((false, false), |e| e.units_opts());
        if ugly {
            if !ctx.check_max_macros(true, (ctx.scope_abs_base + cmd_end) as usize) {
                return None;
            }
            let syn = format!("\\frac{{{font_opt}{{{num_s}}}}}{{{font_opt}{{{den_s}}}}}");
            let toks = lex_tokens(&syn);
            let exp_b: usize = toks.iter().map(|t| t.as_str().len()).sum();
            if !ctx.check_buffer_len(
                exp_b.saturating_add(stream.remaining_byte_len()),
                stream.err_offset(ctx),
            ) {
                return None;
            }
            stream.push_expanded_tokens_with_origin(
                &toks,
                rel_start,
                total_len,
                item_abs_start,
                stream.last_abs_end,
            );
            return None;
        }
        let num_tex = format!("{{{font_opt}{{{num_s}}}}}");
        let den_tex = format!("{{{font_opt}{{{den_s}}}}}");
        let num_it = lower_inline_macro_tex(&num_tex, 0, total_len, mode, ctx).await;
        if ctx.has_strict_err() {
            return None;
        }
        let den_it = lower_inline_macro_tex(&den_tex, 0, total_len, mode, ctx).await;
        if ctx.has_strict_err() {
            return None;
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Frac {
                    num: wrap_as_ord_box(num_it.node, 0, total_len, ctx),
                    den: wrap_as_ord_box(den_it.node, 0, total_len, ctx),
                    rule_thickness: None,
                    forced_style: None,
                    size_factor: None,
                    frac_ink: None,
                    open_delim: None,
                    close_delim: None,
                    num_align: ColPlacement::Mid,
                    den_align: ColPlacement::Mid,
                    nice: true,
                },
            )),
        });
    }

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
            if let Some((al, _)) = read_optional_bracket_checked(stream, cmd_end, ctx) {
                num_align = match al.trim() {
                    "l" => ColPlacement::Start,
                    "r" => ColPlacement::End,
                    _ => ColPlacement::Mid,
                };
            }
            if ctx.has_strict_err() {
                return None;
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
            if let Some(val_item) = read_optional_bracket_math_arg(stream, mode, ctx).await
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
            if ctx.is_strict() {
                let (od, p1) = read_strict_delimiter_arg(cs_display, stream, ctx, cmd_end)?;
                let (cd, p2) = read_strict_delimiter_arg(cs_display, stream, ctx, p1)?;
                open_delim = od;
                close_delim = cd;
                let (th_str, p3) = read_raw_arg_text_checked(stream, p2, cs_display, ctx)?;
                if !th_str.trim().is_empty() {
                    let mut d = parse_dim_str(&th_str).unwrap_or(SemDim::ZERO);
                    d.value = d.value.max(0);
                    rule_thickness = Some(d);
                }
                let (st_str, _) = read_raw_arg_text_checked(stream, p3, cs_display, ctx)?;
                forced_style = match st_str.trim() {
                    "" => None,
                    "0" => Some(MathLevel::Disp),
                    "1" => Some(MathLevel::Inline),
                    "2" => Some(MathLevel::Script),
                    "3" => Some(MathLevel::SubScript),
                    _ => {
                        ctx.strict_err_at(
                            "BadMathStyleFor",
                            format!("Bad math style for {cs_display}"),
                            stream.err_offset(ctx),
                        );
                        return None;
                    }
                };
            } else {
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
        }
        _ => {}
    }

    let mut num = read_field_arg_named(cs_display, stream, arg_mode, ctx, cmd_end).await;
    if ctx.has_strict_err() {
        return None;
    }
    let after_num = num.rel_src_start.saturating_add(num.src_len).max(cmd_end);
    let mut den = read_field_arg_named(cs_display, stream, arg_mode, ctx, after_num).await;
    if ctx.has_strict_err() {
        return None;
    }
    let end_rel = den.rel_src_start.saturating_add(den.src_len).max(after_num);
    let total_len = end_rel.saturating_sub(rel_start);

    if matches!(name, "splitfrac" | "splitdfrac") {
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
        let splice_arg_into = |seq: &mut Vec<SemanticItem>, arg: &SemanticItem| match &arg.node.kind
        {
            SemanticKind::Row {
                items,
                is_brace_scope: true,
                ..
            } => {
                if !(items.len() == 1
                    && items[0].src_len == 0
                    && matches!(items[0].node.kind, SemanticKind::Placeholder))
                {
                    seq.extend(items.iter().cloned());
                }
            }
            _ => seq.push(SemanticItem {
                rel_src_start: 0,
                src_len: arg.src_len,
                node: Arc::clone(&arg.node),
            }),
        };
        splice_arg_into(&mut n_seq, &num);
        n_seq.push(quad.clone());
        d_seq.push(quad);
        d_seq.push(mstrut);
        splice_arg_into(&mut d_seq, &den);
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

    if name == "cfrac" {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
        let strut_item = SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Rule {
                    width: SemDim::ZERO,
                    ascent: SemDim::math_mu(em_from_f32(0.84)),
                    descent: SemDim::math_mu(em_from_f32(0.36)),
                    raise: SemDim::ZERO,
                    visible: false,
                },
            )),
        };
        let num_body = SemanticItem {
            rel_src_start: 0,
            src_len: num.src_len,
            node: num.node,
        };
        num.node = Arc::new(SemanticNode::new(
            num.src_len,
            SemanticKind::Row {
                items: Arc::from([strut_item, num_body]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
    }

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let mut frac_node = Arc::new(SemanticNode::new(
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

    if name == "cfrac" {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
        let neg_nulldelim = SemanticItem {
            rel_src_start: total_len,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Kern(SemDim::math_mu(em_from_f32(-0.12))),
            )),
        };
        let frac_item = SemanticItem {
            rel_src_start: 0,
            src_len: total_len,
            node: frac_node,
        };
        frac_node = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([frac_item, neg_nulldelim]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
    }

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
        return Some(SemanticItem {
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
        });
    }

    Some(SemanticItem {
        rel_src_start: rel_start,
        src_len: total_len,
        node: frac_node,
    })
}

fn match_fixed_delim_size(name: &str) -> Option<(EmUnit, SemAtomClass)> {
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
        SemanticKind::Enclose(enc) => enc.class,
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

fn css_style_colors(style: &str) -> (PaintToken, PaintToken) {
    let (mut fg, mut bg) = (None, None);
    for decl in style.split(';') {
        let Some((prop, val)) = decl.split_once(':') else {
            continue;
        };
        let val = val.trim();
        let val = val.strip_suffix("!important").map_or(val, str::trim_end);
        match prop.trim().to_ascii_lowercase().as_str() {
            "color" => fg = crate::color::css(val),
            "background-color" => bg = crate::color::css(val),
            "background" => {
                bg = val.split_whitespace().rev().find_map(crate::color::css);
            }
            _ => {}
        }
    }
    let to_paint = |opt: Option<crate::color::Color>| {
        opt.map_or(PaintToken::Inherit, |c| {
            PaintToken::FixedSrgb(c.r, c.g, c.b, c.a)
        })
    };
    (to_paint(fg), to_paint(bg))
}

fn is_legal_html_attr_name(name: &str) -> bool {
    for c in name.chars() {
        let u = c as u32;
        if u <= 0x1F
            || (0x7F..=0x9F).contains(&u)
            || matches!(c, ' ' | '"' | '\'' | '>' | '/' | '=')
            || (0xFDD0..=0xFDEF).contains(&u)
            || (u & 0xFFFE) == 0xFFFE
        {
            return false;
        }
    }
    true
}

fn resolve_strict_color_paint(
    model: &str,
    spec: &str,
    capitalize_err: bool,
    err_off: usize,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<PaintToken> {
    let mut custom = BTreeMap::new();
    for (k, (v, _)) in ctx.env.colors.iter() {
        if let PaintToken::FixedSrgb(r, g, b, a) = *v {
            custom.insert(k.clone(), crate::color::Color { r, g, b, a });
        } else if let Some(c) = crate::color::css(k) {
            custom.insert(k.clone(), c);
        }
    }
    let m = model.trim();
    let s = spec.trim();
    if (m.is_empty() || m == "named")
        && let Some(pt) = ctx.probe_color(s)
    {
        return Some(pt);
    }
    if (m.is_empty() || m == "named")
        && !capitalize_err
        && crate::color::color("", s, &BTreeMap::new()).is_ok()
        && let Some(slot) = match_theme_slot(s)
    {
        return Some(PaintToken::Semantic(slot));
    }
    match crate::color::color(m, s, &custom) {
        Ok(c) => {
            if (m.is_empty() || m == "named")
                && let Some(slot) = match_theme_slot(s)
            {
                Some(PaintToken::Semantic(slot))
            } else {
                Some(PaintToken::FixedSrgb(c.r, c.g, c.b, c.a))
            }
        }
        Err(e) => {
            let msg = if capitalize_err {
                let mut chs = e.chars();
                chs.next()
                    .map(|c| c.to_uppercase().chain(chs).collect())
                    .unwrap_or_default()
            } else {
                e
            };
            ctx.strict_err_at("BadColor", msg, err_off);
            None
        }
    }
}

#[derive(Default)]
struct EncloseAttrs {
    stroke_ink: PaintToken,
    surface: PaintToken,
    thickness: Option<SemDim>,
    padding: Option<SemDim>,
    arrowhead: [EmUnit; 3],
}

fn parse_enclose_attrs_checked(
    raw: &str,
    ctx: &mut LowerCtx<'_, '_>,
    err_off: usize,
    rel_start: u32,
    src_len: u32,
) -> Option<EncloseAttrs> {
    match crate::enclose_util::EncloseOptions::read(raw) {
        Ok(opts) => {
            let mut stroke_ink = opts.color.map_or(PaintToken::Inherit, |c| {
                PaintToken::FixedSrgb(c.r, c.g, c.b, c.a)
            });
            let mut surface = opts.background.map_or(PaintToken::Inherit, |c| {
                PaintToken::FixedSrgb(c.r, c.g, c.b, c.a)
            });
            if !ctx.is_strict()
                && let Ok(pairs) = crate::enclose_util::keyval(raw)
            {
                for (key, val) in pairs {
                    let v = val.trim();
                    if matches!(key.as_str(), "mathcolor" | "color" | "data-color") {
                        if let Some(custom) = ctx.probe_color(v) {
                            stroke_ink = custom;
                        } else if let Some(slot) = match_theme_slot(v) {
                            stroke_ink = PaintToken::Semantic(slot);
                        }
                    } else if matches!(
                        key.as_str(),
                        "mathbackground" | "background" | "data-background"
                    ) {
                        if let Some(custom) = ctx.probe_color(v) {
                            surface = custom;
                        } else if let Some(slot) = match_theme_slot(v) {
                            surface = PaintToken::Semantic(slot);
                        }
                    }
                }
            }
            let ah = opts.arrowhead();
            Some(EncloseAttrs {
                stroke_ink,
                surface,
                thickness: opts.thickness,
                padding: opts.padding,
                arrowhead: [em_from_f32(ah[0]), em_from_f32(ah[1]), em_from_f32(ah[2])],
            })
        }
        Err(e) => {
            if ctx.is_strict() {
                ctx.strict_err_at(e.id, e.message, err_off);
                None
            } else {
                ctx.issue("bad-enclose-opt", e.message, rel_start, src_len);
                Some(EncloseAttrs {
                    arrowhead: [em_from_f32(4.0), em_from_f32(2.0), em_from_f32(1.0)],
                    ..Default::default()
                })
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn try_lower_color_or_box(
    name: &str,
    owner_pkg: &str,
    cs_display: &str,
    rel_start: u32,
    src_len: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<Option<SemanticItem>> {
    match name {
        "color" => {
            if ctx.is_strict() && owner_pkg == "colorv2" {
                // `colorv2`: `\color{spec}{math}` — CSS/dvips color, NO `[model]` bracket, scoped to `{math}`!
                let Some((spec, after_spec)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return Some(None);
                };
                let spec_err_off = stream.err_offset(ctx);
                let paint = resolve_strict_color_paint("", &spec, false, spec_err_off, ctx)?;
                let body =
                    read_field_arg_named(cs_display, stream, mode, ctx, after_spec.max(cmd_end))
                        .await;
                if ctx.has_strict_err() {
                    return Some(None);
                }
                let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
                let total_len = end_rel.saturating_sub(rel_start);
                let cls = infer_semantic_class(&body.node);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return Some(Some(SemanticItem {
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
                            border_sides: 0,
                            padding: SemDim::ZERO,
                            width_override: None,
                            placement: ColPlacement::Mid,
                            class: cls,
                        },
                    )),
                }));
            }
            let model = read_optional_bracket_checked(stream, cmd_end, ctx)
                .map(|(m, _)| m)
                .unwrap_or_default();
            if ctx.has_strict_err() {
                return Some(None);
            }
            let (spec, spec_end) = if ctx.is_strict() {
                let Some(pair) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx) else {
                    return Some(None);
                };
                pair
            } else {
                read_braced_str(stream).unwrap_or_default()
            };
            let paint = if ctx.is_strict() {
                let Some(p) =
                    resolve_strict_color_paint(&model, &spec, true, stream.err_offset(ctx), ctx)
                else {
                    return Some(None);
                };
                p
            } else {
                resolve_paint_spec(&model, &spec, ctx, rel_start, src_len)
            };
            let total_len = spec_end.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "textcolor" => {
            let model = read_optional_bracket_checked(stream, cmd_end, ctx)
                .map(|(m, _)| m)
                .unwrap_or_default();
            if ctx.has_strict_err() {
                return Some(None);
            }
            let (spec, after_spec) = if ctx.is_strict() {
                let Some(p) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx) else {
                    return Some(None);
                };
                p
            } else {
                read_braced_str(stream).unwrap_or_default()
            };
            let paint = if ctx.is_strict() {
                let Some(p) =
                    resolve_strict_color_paint(&model, &spec, true, stream.err_offset(ctx), ctx)
                else {
                    return Some(None);
                };
                p
            } else {
                resolve_paint_spec(&model, &spec, ctx, rel_start, src_len)
            };
            let body =
                read_field_arg_named(cs_display, stream, mode, ctx, after_spec.max(cmd_end)).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "colorbox" => {
            let model = read_optional_bracket_checked(stream, cmd_end, ctx)
                .map(|(m, _)| m)
                .unwrap_or_default();
            if ctx.has_strict_err() {
                return Some(None);
            }
            let (spec, after_spec) = if ctx.is_strict() {
                let Some(p) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx) else {
                    return Some(None);
                };
                p
            } else {
                read_braced_str(stream).unwrap_or_default()
            };
            // Note: in `ColorBox` (`color/methods.rs:124`), MathJax reads `{text}` BEFORE calling `get_color`,
            // so `\colorbox{bad}` at EOF reports `MissingArgFor` before `BadColor`!
            let text_mode = ScopeMode {
                in_text: true,
                font: FontChoice::Roman,
                bold_mode: false,
            };
            if ctx.is_strict() {
                stream.skip_ws_and_comments();
                let has_cst_brace = matches!(
                    stream.peek(),
                    Some(StreamItem::Cst {
                        elem: CstElement::Node(n),
                        ..
                    }) if n.kind == NodeKind::BraceScope && n.children.len() >= 2
                );
                let (body, total_len, bg) = if has_cst_brace {
                    let Some(bg) = resolve_strict_color_paint(
                        &model,
                        &spec,
                        true,
                        stream.err_offset(ctx),
                        ctx,
                    ) else {
                        return Some(None);
                    };
                    let Some((body, txt_end)) = lower_strict_text_arg_from_stream(
                        stream,
                        after_spec.max(cmd_end),
                        cs_display,
                        FontChoice::Roman,
                        rel_start,
                        ctx,
                    )
                    .await
                    else {
                        return Some(None);
                    };
                    (body, txt_end.max(cmd_end).saturating_sub(rel_start), bg)
                } else {
                    let Some((txt_raw, txt_end)) =
                        read_raw_arg_text_checked(stream, after_spec.max(cmd_end), cs_display, ctx)
                    else {
                        return Some(None);
                    };
                    let Some(bg) = resolve_strict_color_paint(
                        &model,
                        &spec,
                        true,
                        stream.err_offset(ctx),
                        ctx,
                    ) else {
                        return Some(None);
                    };
                    let total_len = txt_end.max(cmd_end).saturating_sub(rel_start);
                    let err_off = stream.err_offset(ctx);
                    let Some(mut body) =
                        lower_strict_text_piece(&txt_raw, FontChoice::Roman, err_off, ctx).await
                    else {
                        return Some(None);
                    };
                    body.rel_src_start = 0;
                    body.src_len = total_len;
                    body.node = remap_synthetic_node(&body.node, total_len);
                    (body, total_len, bg)
                };
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return Some(Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Boxed {
                            body,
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
                }));
            }
            let bg = resolve_paint_spec(&model, &spec, ctx, rel_start, src_len);
            let body = read_field_arg(stream, text_mode, ctx, after_spec.max(cmd_end)).await;
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "fcolorbox" => {
            let f_model = read_optional_bracket_checked(stream, cmd_end, ctx)
                .map(|(m, _)| m)
                .unwrap_or_default();
            if ctx.has_strict_err() {
                return Some(None);
            }
            let text_mode = ScopeMode {
                in_text: true,
                font: FontChoice::Roman,
                bold_mode: false,
            };
            if ctx.is_strict() {
                let Some((f_spec, e1)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return Some(None);
                };
                let bg_model = read_optional_bracket_checked(stream, e1, ctx)
                    .map(|(m, _)| m)
                    .unwrap_or_else(|| f_model.clone());
                if ctx.has_strict_err() {
                    return Some(None);
                };
                let Some((bg_spec, e2)) = read_raw_arg_text_checked(stream, e1, cs_display, ctx)
                else {
                    return Some(None);
                };
                stream.skip_ws_and_comments();
                let has_cst_brace = matches!(
                    stream.peek(),
                    Some(StreamItem::Cst {
                        elem: CstElement::Node(n),
                        ..
                    }) if n.kind == NodeKind::BraceScope && n.children.len() >= 2
                );
                let (body, total_len, border_paint, bg_paint) = if has_cst_brace {
                    let err_off = stream.err_offset(ctx);
                    let Some(border_paint) =
                        resolve_strict_color_paint(&f_model, &f_spec, true, err_off, ctx)
                    else {
                        return Some(None);
                    };
                    let Some(bg_paint) =
                        resolve_strict_color_paint(&bg_model, &bg_spec, true, err_off, ctx)
                    else {
                        return Some(None);
                    };
                    let Some((body, txt_end)) = lower_strict_text_arg_from_stream(
                        stream,
                        e2,
                        cs_display,
                        FontChoice::Roman,
                        rel_start,
                        ctx,
                    )
                    .await
                    else {
                        return Some(None);
                    };
                    (
                        body,
                        txt_end.max(cmd_end).saturating_sub(rel_start),
                        border_paint,
                        bg_paint,
                    )
                } else {
                    let Some((txt_raw, txt_end)) =
                        read_raw_arg_text_checked(stream, e2, cs_display, ctx)
                    else {
                        return Some(None);
                    };
                    let err_off = stream.err_offset(ctx);
                    let Some(border_paint) =
                        resolve_strict_color_paint(&f_model, &f_spec, true, err_off, ctx)
                    else {
                        return Some(None);
                    };
                    let Some(bg_paint) =
                        resolve_strict_color_paint(&bg_model, &bg_spec, true, err_off, ctx)
                    else {
                        return Some(None);
                    };
                    let total_len = txt_end.max(cmd_end).saturating_sub(rel_start);
                    let Some(mut body) =
                        lower_strict_text_piece(&txt_raw, FontChoice::Roman, err_off, ctx).await
                    else {
                        return Some(None);
                    };
                    body.rel_src_start = 0;
                    body.src_len = total_len;
                    body.node = remap_synthetic_node(&body.node, total_len);
                    (body, total_len, border_paint, bg_paint)
                };
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return Some(Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::Boxed {
                            body,
                            ink: PaintToken::Inherit,
                            surface: bg_paint,
                            border_ink: border_paint,
                            border_thickness: SemDim::fixed_em(em_ratio(ONE_PT, 2, 5)),
                            border_dashed: false,
                            border_sides: 0x0F,
                            padding: SemDim::fixed_em(3 * ONE_PT),
                            width_override: None,
                            placement: ColPlacement::Mid,
                            class: SemAtomClass::Ord,
                        },
                    )),
                }));
            }
            let (f_spec, _) = read_braced_str(stream).unwrap_or_default();
            let bg_model = read_optional_bracket_str(stream)
                .map(|(m, _)| m)
                .unwrap_or_else(|| f_model.clone());
            let (bg_spec, after_bg) = read_braced_str(stream).unwrap_or_default();
            let border_paint = resolve_paint_spec(&f_model, &f_spec, ctx, rel_start, src_len);
            let bg_paint = resolve_paint_spec(&bg_model, &bg_spec, ctx, rel_start, src_len);
            let body = read_field_arg(stream, text_mode, ctx, after_bg.max(cmd_end)).await;
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
                        border_thickness: SemDim::fixed_em(em_ratio(ONE_PT, 2, 5)),
                        border_dashed: false,
                        border_sides: 0x0F,
                        padding: SemDim::fixed_em(3 * ONE_PT),
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: SemAtomClass::Ord,
                    },
                )),
            }))
        }
        "boxed" | "fbox" | "framebox" | "makebox" | "mathmakebox" | "mathmbox" => {
            let mut width_override = None;
            let mut placement = ColPlacement::Mid;
            if matches!(name, "framebox" | "makebox" | "mathmakebox")
                && let Some((w_str, w_end)) = read_optional_bracket_checked(stream, cmd_end, ctx)
            {
                if ctx.has_strict_err() {
                    return Some(None);
                }
                let pos_opt = read_optional_bracket_checked(stream, w_end, ctx);
                if ctx.has_strict_err() {
                    return Some(None);
                }
                let w_trimmed = w_str.trim();
                if !w_trimmed.is_empty() {
                    if let Some(dim) = parse_dim_str(w_trimmed) {
                        width_override = Some(dim);
                    } else if name != "mathmakebox" {
                        // In `base/methods.rs` (`makebox` / `framebox`), invalid `[width]` is `MissingDimOrUnits`?
                        // Wait: in `mathtools/methods.rs:274` (`mathmakebox`), `unit_util::length(&w)` returns `None` without erroring!
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "MissingDimOrUnits",
                                format!("Missing dimension or its units for {cs_display}"),
                                stream.err_offset(ctx),
                            );
                            return Some(None);
                        }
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
            if ctx.has_strict_err() {
                return Some(None);
            }
            let sub_mode = if name == "boxed" {
                ScopeMode {
                    in_text: false,
                    font: FontChoice::DefaultMath,
                    bold_mode: false,
                }
            } else if matches!(name, "mathmakebox" | "mathmbox") {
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
            let (mut body, end_rel) =
                if ctx.is_strict() && matches!(name, "fbox" | "framebox" | "makebox") {
                    let Some((mut b, txt_end)) = lower_strict_text_arg_from_stream(
                        stream,
                        cmd_end,
                        cs_display,
                        sub_mode.font,
                        rel_start,
                        ctx,
                    )
                    .await
                    else {
                        return Some(None);
                    };
                    let e_rel = txt_end.max(cmd_end);
                    b.rel_src_start = rel_start;
                    (b, e_rel)
                } else {
                    let b = read_field_arg_named(cs_display, stream, sub_mode, ctx, cmd_end).await;
                    if ctx.has_strict_err() {
                        return Some(None);
                    }
                    let e_rel = b.rel_src_start.saturating_add(b.src_len).max(cmd_end);
                    (b, e_rel)
                };
            let total_len = end_rel.saturating_sub(rel_start);
            if name == "boxed" {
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
            Some(Some(SemanticItem {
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
            }))
        }
        "bbox" => {
            let mut padding = SemDim::ZERO;
            let mut surface = PaintToken::Inherit;
            let mut border_ink = PaintToken::Inherit;
            let mut border_thickness = SemDim::ZERO;
            let mut border_dashed = false;
            if let Some((opts_raw, _)) = read_optional_bracket_checked(stream, cmd_end, ctx) {
                let opts_err_off = stream.err_offset(ctx);
                let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
                if ctx.has_strict_err() {
                    return Some(None);
                }
                match crate::enclose_util::BboxOptions::read(&opts_raw) {
                    Ok(parsed) => {
                        padding = parsed.padding;
                        surface = parsed.background.map_or(PaintToken::Inherit, |c| {
                            PaintToken::FixedSrgb(c.r, c.g, c.b, c.a)
                        });
                        if parsed.border.style != crate::semantic::StrokeKind::None {
                            border_thickness = parsed.border.width;
                            border_dashed =
                                parsed.border.style == crate::semantic::StrokeKind::Dashed;
                            border_ink = parsed.border.color.map_or(PaintToken::Inherit, |c| {
                                PaintToken::FixedSrgb(c.r, c.g, c.b, c.a)
                            });
                        }
                    }
                    Err(e) => {
                        if ctx.is_strict() {
                            ctx.strict_err_at(e.id, e.message, opts_err_off);
                            return Some(None);
                        }
                        ctx.issue("bad-bbox", e.message, rel_start, src_len);
                    }
                }
                let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
                let total_len = end_rel.saturating_sub(rel_start);
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                return Some(Some(SemanticItem {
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
                            surface,
                            border_ink,
                            border_thickness,
                            border_dashed,
                            border_sides: 0x0F,
                            padding,
                            width_override: None,
                            placement: ColPlacement::Mid,
                            class: SemAtomClass::Ord,
                        },
                    )),
                }));
            }
            if ctx.has_strict_err() {
                return Some(None);
            }
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            let _ = (
                padding,
                surface,
                border_ink,
                border_thickness,
                border_dashed,
            );
            Some(Some(SemanticItem {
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
                        border_sides: 0x0F,
                        padding: SemDim::ZERO,
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: SemAtomClass::Ord,
                    },
                )),
            }))
        }
        "href" | "class" | "cssId" | "data" => {
            let (meta_raw, after_meta) = if ctx.is_strict() {
                let Some(p) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx) else {
                    return Some(None);
                };
                p
            } else {
                read_braced_str(stream).unwrap_or_default()
            };
            let body =
                read_field_arg_named(cs_display, stream, mode, ctx, after_meta.max(cmd_end)).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            if name == "data" && ctx.is_strict() {
                let err_off = stream.err_offset(ctx);
                match crate::enclose_util::keyval(&meta_raw) {
                    Ok(pairs) => {
                        for (key, _) in pairs {
                            if !is_legal_html_attr_name(&key) {
                                ctx.strict_err_at(
                                    "InvalidHTMLAttr",
                                    format!("Invalid HTML attribute: data-{key}"),
                                    err_off,
                                );
                                return Some(None);
                            }
                        }
                    }
                    Err(e) => {
                        ctx.strict_err_at(e.id, e.message, err_off);
                        return Some(None);
                    }
                }
            }
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            Some(Some(wrap_preserved_arg_item(
                body, rel_start, total_len, ctx,
            )))
        }
        "style" => {
            let (css_raw, after_css) = if ctx.is_strict() {
                let Some(p) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx) else {
                    return Some(None);
                };
                p
            } else {
                read_braced_str(stream).unwrap_or_default()
            };
            let raw_body =
                read_field_arg_named(cs_display, stream, mode, ctx, after_css.max(cmd_end)).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let end_rel = raw_body
                .rel_src_start
                .saturating_add(raw_body.src_len)
                .max(cmd_end);
            let body = unwrap_single_parsed_arg(raw_body);
            let (ink, surface) = css_style_colors(&css_raw);
            let border = crate::enclose_util::css_border(&css_raw, false).unwrap_or_default();
            let has_border = border.style != crate::semantic::StrokeKind::None;
            let border_thickness = if has_border {
                border.width
            } else {
                SemDim::ZERO
            };
            let border_dashed = border.style == crate::semantic::StrokeKind::Dashed;
            let border_ink = border.color.map_or(PaintToken::Inherit, |c| {
                PaintToken::FixedSrgb(c.r, c.g, c.b, c.a)
            });
            let total_len = end_rel.saturating_sub(rel_start);
            let cls = infer_semantic_class(&body.node);
            let rebased_body = rebase_arg_within_cmd(body, rel_start, total_len);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Boxed {
                        body: rebased_body,
                        ink,
                        surface,
                        border_ink,
                        border_thickness,
                        border_dashed,
                        border_sides: if has_border { 0x0F } else { 0 },
                        padding: SemDim::ZERO,
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: cls,
                    },
                )),
            }))
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
async fn try_lower_box_adjustment(
    name: &str,
    owner_pkg: &str,
    cs_display: &str,
    rel_start: u32,
    src_len: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    out_items: &[SemanticItem],
) -> Option<Option<SemanticItem>> {
    match name {
        "shoveleft" | "shoveright" => {
            let shove_align = if name == "shoveleft" {
                ColPlacement::Start
            } else {
                ColPlacement::End
            };
            if ctx.is_strict() {
                let err_off = (ctx.scope_abs_base + cmd_end) as usize;
                let top_info = ctx.strict.as_ref().and_then(|s| {
                    s.align_stack.last().map(|a| {
                        (
                            a.env_kind.clone(),
                            a.cell_has_items || !out_items.is_empty(),
                        )
                    })
                });
                if owner_pkg == "ams" {
                    // `ams` `\shoveleft` / `\shoveright`: ONLY in `multline`, NO `[shift]` or `{body}`!
                    let is_multline = matches!(
                        top_info.as_ref().map(|(k, _)| k.as_str()),
                        Some("multline" | "multline*")
                    );
                    if !is_multline {
                        ctx.strict_err_at(
                            "CommandOnlyAllowedInEnv",
                            format!("{cs_display} only allowed in multline environment"),
                            err_off,
                        );
                        return Some(None);
                    }
                    if top_info.is_some_and(|(_, has_it)| has_it) {
                        ctx.strict_err_at(
                            "CommandAtTheBeginingOfLine",
                            format!("{cs_display} must come at the beginning of the line"),
                            err_off,
                        );
                        return Some(None);
                    }
                    if let Some(al) = ctx
                        .strict
                        .as_deref_mut()
                        .and_then(|s| s.align_stack.last_mut())
                    {
                        al.row_shove = Some(shove_align);
                    }
                    return Some(None);
                }
                // `mathtools` `\shoveleft[dimen]{math}` / `\shoveright[dimen]{math}`:
                let in_ml = matches!(
                    top_info.as_ref().map(|(k, _)| k.as_str()),
                    Some("multline" | "multline*" | "multlined")
                );
                if !in_ml {
                    ctx.strict_err_at(
                        "CommandInMultlined",
                        format!(
                            "{cs_display} can only appear within the multline or multlined environments"
                        ),
                        err_off,
                    );
                    return Some(None);
                }
                if top_info.is_some_and(|(_, has_it)| has_it) {
                    ctx.strict_err_at(
                        "CommandAtTheBeginingOfLine",
                        format!("{cs_display} must come at the beginning of the line"),
                        err_off,
                    );
                    return Some(None);
                }
                if let Some(al) = ctx
                    .strict
                    .as_deref_mut()
                    .and_then(|s| s.align_stack.last_mut())
                {
                    al.row_shove = Some(shove_align);
                }
            }
            let shift = read_optional_bracket_checked(stream, cmd_end, ctx)
                .and_then(|(s, _)| parse_dim_str(&s));
            if ctx.has_strict_err() {
                return Some(None);
            }
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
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
            Some(Some(SemanticItem {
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
            }))
        }
        "phantom" | "hphantom" | "vphantom" => {
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "smash" => {
            let (z_asc, z_desc) =
                if let Some((opt, opt_end)) = read_optional_bracket_checked(stream, cmd_end, ctx) {
                    match opt.trim() {
                        "t" => (true, false),
                        "b" => (false, true),
                        "" | "tb" | "bt" => (true, true),
                        other => {
                            if !ctx.is_strict() {
                                ctx.issue(
                                    "bad-opt",
                                    format!("invalid \\smash option '{other}'"),
                                    rel_start,
                                    opt_end.saturating_sub(rel_start),
                                );
                            }
                            (true, true)
                        }
                    }
                } else {
                    (true, true)
                };
            if ctx.has_strict_err() {
                return Some(None);
            }
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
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
                read_optional_bracket_checked(stream, cmd_end, ctx).and_then(|(s, _)| {
                    match s.trim() {
                        "\\displaystyle" => Some(MathLevel::Disp),
                        "\\textstyle" => Some(MathLevel::Inline),
                        "\\scriptstyle" => Some(MathLevel::Script),
                        "\\scriptscriptstyle" => Some(MathLevel::SubScript),
                        _ => None,
                    }
                })
            } else {
                None
            };
            if ctx.has_strict_err() {
                return Some(None);
            }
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
            let mut body = read_field_arg_named(cs_display, stream, sub_mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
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
            Some(Some(SemanticItem {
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
            }))
        }
        "raise" | "lower" | "moveright" | "moveleft" => {
            let (dim, dim_end) = read_dimen_for_cmd(cs_display, false, stream, ctx, cmd_end)?;
            // `PositionItem` (`base/items.rs:730`): if the next item is a closing delimiter / EOF / `&` / `\\` / `}`,
            // report `MissingBoxFor`: `"Missing box for \raise"`!
            stream.skip_ws_and_comments();
            let missing_box = match stream.peek() {
                None => true,
                Some(it) => it.as_token().is_some_and(|t| match t.kind() {
                    TokenKind::CloseBrace | TokenKind::CellSep => true,
                    TokenKind::ControlChar => split_control_word_name(t.as_str()).0 == "\\",
                    TokenKind::ControlWord => matches!(
                        split_control_word_name(t.as_str()).0,
                        "right" | "middle" | "end" | "cr" | "over" | "atop" | "choose" | "above"
                    ),
                    _ => false,
                }),
            };
            if missing_box && ctx.is_strict() {
                let off = match stream.peek() {
                    Some(it) => it.abs_end(ctx.scope_abs_base) as usize,
                    None => ctx
                        .strict
                        .as_ref()
                        .map_or(stream.last_abs_end as usize, |s| {
                            s.fallback_err_offset.unwrap_or(s.source_len)
                        }),
                };
                ctx.strict_err_at(
                    "MissingBoxFor",
                    format!("Missing box for {cs_display}"),
                    off,
                );
                return Some(None);
            }
            let body =
                read_field_arg_named(cs_display, stream, mode, ctx, dim_end.max(cmd_end)).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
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
            Some(Some(SemanticItem {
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
            }))
        }
        "kern" | "mkern" | "mskip" | "hskip" => {
            let (dim, mut end_rel) = read_dimen_for_cmd(cs_display, false, stream, ctx, cmd_end)?;
            if matches!(name, "mskip" | "hskip") {
                end_rel = skip_glue_spec(stream, end_rel);
            }
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(total_len, SemanticKind::Kern(dim))),
            }))
        }
        "hspace" | "mspace" => {
            if name == "hspace" {
                consume_optional_star(stream);
            }
            let (dim, end_rel) = read_braced_dimen_for_cmd(cs_display, stream, ctx, cmd_end)?;
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(total_len, SemanticKind::Kern(dim))),
            }))
        }
        "strut" => {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "mathstrut" => {
            let paren = make_math_char_item('(', 0, 0, mode, ctx);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "xmathstrut" => {
            let down_opt = read_optional_bracket_checked(stream, cmd_end, ctx);
            if ctx.has_strict_err() {
                return Some(None);
            }
            let (up_raw, end_rel) = if ctx.is_strict() {
                let Some(p) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx) else {
                    return Some(None);
                };
                p
            } else {
                read_braced_str(stream).unwrap_or_default()
            };
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let is_valid_num = |s: &str| -> Option<f32> {
                let t = s.trim();
                let s_nosign = t
                    .strip_prefix('+')
                    .or_else(|| t.strip_prefix('-'))
                    .unwrap_or(t);
                if !is_nonneg_dec_num(s_nosign) {
                    return None;
                }
                t.parse::<f64>()
                    .ok()
                    .filter(|v| !v.is_nan())
                    .map(|v| v.clamp(-1638.3999, 1638.3999) as f32)
            };
            let Some(up_v) = is_valid_num(&up_raw) else {
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "NotANumber",
                        format!("Argument to {cs_display} is not a number"),
                        stream.err_offset(ctx),
                    );
                    return Some(None);
                }
                ctx.issue(
                    "bad-num",
                    "expected numeric factor in \\xmathstrut",
                    rel_start,
                    total_len,
                );
                return Some(Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: Arc::new(SemanticNode::new(
                        total_len,
                        SemanticKind::XMathStrut {
                            up_scale: 0,
                            down_scale: 0,
                        },
                    )),
                }));
            };
            let up_scale = em_from_f32(up_v);
            let down_scale = match down_opt {
                Some((ref d_str, _)) => {
                    if let Some(dv) = is_valid_num(d_str) {
                        em_from_f32(dv)
                    } else {
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "NotANumber",
                                format!("Argument to {cs_display} is not a number"),
                                stream.err_offset(ctx),
                            );
                            return Some(None);
                        }
                        ctx.issue(
                            "bad-num",
                            "expected numeric factor in \\xmathstrut",
                            rel_start,
                            total_len,
                        );
                        0
                    }
                }
                None => up_scale,
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::XMathStrut {
                        up_scale,
                        down_scale,
                    },
                )),
            }))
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
                if ctx.depth >= MAX_NESTING {
                    if ctx.is_strict() {
                        let off = (ctx.scope_abs_base + b_start + b_len) as usize;
                        ctx.strict_err_at(
                            "MaxMacroSub1",
                            "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
                            off,
                        );
                        return Some(None);
                    }
                    ctx.issue(
                        "max-nesting",
                        "maximum nesting depth exceeded",
                        b_start,
                        b_len,
                    );
                }
                let has_open = cst_sub
                    .children
                    .first()
                    .and_then(CstElement::as_token)
                    .is_some_and(|t| t.kind() == TokenKind::OpenBrace);
                let has_close = cst_sub
                    .children
                    .last()
                    .and_then(CstElement::as_token)
                    .is_some_and(|t| t.kind() == TokenKind::CloseBrace);
                if ctx.is_strict() && (!has_open || !has_close) {
                    let off = (ctx.scope_abs_base + b_start + b_len) as usize;
                    ctx.strict_err_at("MissingCloseBrace", "Missing close brace", off);
                    return Some(None);
                }
                let start_i = usize::from(has_open);
                let end_i = cst_sub
                    .children
                    .len()
                    .saturating_sub(usize::from(has_close));
                let inner_slice = if start_i <= end_i {
                    &cst_sub.children[start_i..end_i]
                } else {
                    &[][..]
                };
                let saved_abs = ctx.scope_abs_base;
                let issue_mark = ctx.rel_issues.len();
                ctx.scope_abs_base = saved_abs.saturating_add(b_start);
                ctx.depth += 1;
                ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                let saved_grp = ctx.enter_local_group();
                let inner_items = if ctx.is_strict() {
                    let close_abs = saved_abs.saturating_add(b_start).saturating_add(b_len);
                    let saved_bound = ctx.strict.as_deref_mut().map(|s| {
                        std::mem::replace(
                            &mut s.enclosing_boundary,
                            super::EnclosingBoundary::CloseBrace { end_off: close_abs },
                        )
                    });
                    let mut sub_stream_items = Vec::with_capacity(inner_slice.len() + 2);
                    super::flatten_cst_for_strict(
                        inner_slice,
                        start_i as u32,
                        &mut sub_stream_items,
                    );
                    let mut inner_stream = TokenStream::from_items_with_end(
                        sub_stream_items,
                        ctx.scope_abs_base.saturating_add(start_i as u32),
                    );
                    inner_stream.scope_abs_base = ctx.scope_abs_base;
                    let its = super::lower_stream_until_scoped(
                        &mut inner_stream,
                        mode,
                        ctx,
                        StopCond::None,
                        true,
                    )
                    .await
                    .0;
                    if let (Some(pb), Some(s)) = (saved_bound, ctx.strict.as_deref_mut()) {
                        s.enclosing_boundary = pb;
                    }
                    its
                } else {
                    let mut inner_stream = TokenStream::from_elements(inner_slice, start_i as u32);
                    lower_stream_until(&mut inner_stream, mode, ctx, StopCond::None)
                        .await
                        .0
                };
                let hsize_opt = ctx
                    .probe_macro("@hsize")
                    .and_then(|m| decode_hsize_macro(&m));
                ctx.exit_local_group(saved_grp);
                ctx.depth = ctx.depth.saturating_sub(1);
                ctx.scope_abs_base = saved_abs;
                if ctx.has_strict_err() {
                    return Some(None);
                }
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
                let (b, captured_hs) =
                    read_field_arg_capturing_hsize(cs_display, stream, mode, ctx, cmd_end).await;
                if ctx.has_strict_err() {
                    return Some(None);
                }
                (b, captured_hs)
            };
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "parbox" => {
            let mut anchor = VertAnchor::Axis;
            let mut after_opt = cmd_end;
            if let Some((pos_raw, opt_end)) = read_optional_bracket_checked(stream, cmd_end, ctx) {
                after_opt = after_opt.max(opt_end);
                let compact: String = pos_raw.chars().filter(|c| !c.is_whitespace()).collect();
                if let Some(bad_ch) = compact
                    .chars()
                    .find(|&c| !matches!(c, 't' | 'b' | 'm' | 'c'))
                {
                    if ctx.is_strict() {
                        ctx.strict_err_at(
                            "BadBreakAlign",
                            format!("Invalid alignment character: {bad_ch}"),
                            stream.err_offset(ctx),
                        );
                        return Some(None);
                    }
                    ctx.issue(
                        "bad-opt",
                        format!("Invalid alignment character in \\parbox: {pos_raw}"),
                        rel_start,
                        after_opt.saturating_sub(rel_start),
                    );
                } else if compact.chars().count() > 1 {
                    if ctx.is_strict() {
                        ctx.strict_err_at(
                            "TooManyAligns",
                            format!("Too many alignment characters: {pos_raw}"),
                            stream.err_offset(ctx),
                        );
                        return Some(None);
                    }
                } else {
                    match compact.as_str() {
                        "t" => anchor = VertAnchor::Top,
                        "b" => anchor = VertAnchor::Bot,
                        _ => anchor = VertAnchor::Axis,
                    }
                }
            }
            if ctx.has_strict_err() {
                return Some(None);
            }
            let (width, after_w) = read_braced_dimen_for_cmd(cs_display, stream, ctx, after_opt)?;
            let text_mode = ScopeMode {
                in_text: true,
                font: FontChoice::Roman,
                bold_mode: false,
            };
            let body =
                read_field_arg_named(cs_display, stream, text_mode, ctx, after_w.max(after_opt))
                    .await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(after_w);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "rule" | "Rule" | "Space" => {
            let raise = if name == "rule" {
                if let Some((s, r_end)) = read_optional_bracket_checked(stream, cmd_end, ctx) {
                    let st = s.trim();
                    if st.is_empty() {
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "MissingDimOrUnits",
                                format!("Missing dimension or its units for {cs_display}"),
                                stream.err_offset(ctx),
                            );
                            return Some(None);
                        }
                        SemDim::ZERO
                    } else if let Some(d) = parse_dim_str(st) {
                        d
                    } else {
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "MissingDimOrUnits",
                                format!("Missing dimension or its units for {cs_display}"),
                                stream.err_offset(ctx),
                            );
                            return Some(None);
                        }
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
            if ctx.has_strict_err() {
                return Some(None);
            }
            let (width, p1) = if name == "rule" {
                read_braced_dimen_for_cmd(cs_display, stream, ctx, cmd_end)?
            } else {
                read_dimen_for_cmd(cs_display, false, stream, ctx, cmd_end)?
            };
            let (ascent, p2) = if name == "rule" {
                read_braced_dimen_for_cmd(cs_display, stream, ctx, p1)?
            } else {
                read_dimen_for_cmd(cs_display, false, stream, ctx, p1)?
            };
            let (descent, end_rel) = if matches!(name, "Rule" | "Space") {
                read_dimen_for_cmd(cs_display, false, stream, ctx, p2)?
            } else {
                (SemDim::ZERO, p2)
            };
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "cancel" | "bcancel" | "xcancel" | "cancelto" => {
            let opt_raw = read_optional_bracket_checked(stream, cmd_end, ctx);
            if ctx.has_strict_err() {
                return Some(None);
            }
            let opt_err_off = stream.err_offset(ctx);
            let tip = if name == "cancelto" {
                let t = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
                if ctx.has_strict_err() {
                    return Some(None);
                }
                Some(t)
            } else {
                None
            };
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let attrs = match opt_raw {
                Some((s, _)) => {
                    parse_enclose_attrs_checked(&s, ctx, opt_err_off, rel_start, src_len)?
                }
                None => EncloseAttrs {
                    arrowhead: [em_from_f32(4.0), em_from_f32(2.0), em_from_f32(1.0)],
                    ..Default::default()
                },
            };
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let dir_mask = match name {
                "cancel" | "cancelto" => SLANT_UP,
                "bcancel" => SLANT_DOWN,
                _ => SLANT_CROSS,
            };
            let cls = SemAtomClass::Ord;
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "enclose" => {
            let (notations_raw, _) = if ctx.is_strict() {
                let Some(p) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx) else {
                    return Some(None);
                };
                p
            } else {
                read_braced_str(stream).unwrap_or_default()
            };
            let opt_raw = read_optional_bracket_checked(stream, cmd_end, ctx);
            if ctx.has_strict_err() {
                return Some(None);
            }
            let opt_err_off = stream.err_offset(ctx);
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let attrs = match opt_raw {
                Some((s, _)) => {
                    parse_enclose_attrs_checked(&s, ctx, opt_err_off, rel_start, src_len)?
                }
                None => EncloseAttrs {
                    arrowhead: [em_from_f32(4.0), em_from_f32(2.0), em_from_f32(1.0)],
                    ..Default::default()
                },
            };
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let cls = infer_semantic_class(&body.node);
            let parsed_notations = crate::enclose_util::notations(&notations_raw);
            let reb_body = SemanticItem {
                rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                src_len: body.src_len,
                node: body.node,
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Enclose(Box::new(crate::semantic::EncloseSpec {
                        notations: parsed_notations.into(),
                        body: reb_body,
                        padding: attrs.padding,
                        thickness: attrs.thickness,
                        arrowhead: attrs.arrowhead,
                        stroke_ink: attrs.stroke_ink,
                        surface: attrs.surface,
                        class: cls,
                    })),
                )),
            }))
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

fn match_mathtools_colon(name: &str, legacy: bool) -> Option<&'static str> {
    let eff = if legacy {
        match name {
            "coloneq" => "colondash",
            "Coloneq" => "Colondash",
            "eqcolon" => "dashcolon",
            "Eqcolon" => "Dashcolon",
            _ => name,
        }
    } else {
        name
    };
    Some(match eff {
        "vcentcolon" | "vcentercolon" | "MTThinColon" => r"\mathrel{\mathop{\mathord{:}}}",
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

fn match_mathtools_colon_unicode(name: &str, legacy: bool) -> Option<char> {
    if legacy && matches!(name, "coloneq" | "Coloneq" | "eqcolon" | "Eqcolon") {
        return None;
    }
    Some(match name {
        "dblcolon" => '\u{2237}',
        "coloneqq" | "coloneq" => '\u{2254}',
        "Coloneqq" | "Coloneq" => '\u{2A74}',
        "eqqcolon" | "eqcolon" => '\u{2255}',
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

async fn lower_inline_macro_tex(
    tex: &str,
    rel_start: u32,
    total_len: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let abs_origin = ctx.scope_abs_base.saturating_add(rel_start);
    let mut sub_s = TokenStream::from_expanded_tokens(&lex_tokens(tex), 0, total_len);
    for it in &mut sub_s.rev_queue {
        if let StreamItem::Expanded {
            origin_start,
            origin_end,
            ..
        } = it
        {
            *origin_start = abs_origin;
            *origin_end = abs_origin.saturating_add(total_len);
        }
    }
    sub_s.last_abs_end = abs_origin.saturating_add(total_len);
    let (mut items, _) = lower_stream_until(&mut sub_s, mode, ctx, StopCond::None).await;
    if items.len() == 1 {
        let mut only = items.pop().unwrap();
        only.rel_src_start = rel_start;
        if only.src_len != total_len {
            only.node = remap_synthetic_node(&only.node, total_len);
            only.src_len = total_len;
        }
        return only;
    }
    for it in &mut items {
        it.rel_src_start = 0;
        if it.src_len > total_len {
            it.node = remap_synthetic_node(&it.node, total_len);
            it.src_len = total_len;
        }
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

#[derive(Copy, Clone, PartialEq, Eq)]
enum DotsKind {
    Centered,
    Low,
    LowThinSpace,
}

fn unwrap_single_parsed_arg(item: SemanticItem) -> SemanticItem {
    if let SemanticKind::Row {
        items,
        is_brace_scope: true,
        ..
    } = &item.node.kind
        && items.len() == 1
    {
        return SemanticItem {
            rel_src_start: item.rel_src_start.saturating_add(items[0].rel_src_start),
            src_len: items[0].src_len,
            node: Arc::clone(&items[0].node),
        };
    }
    item
}

fn rebase_arg_within_cmd(body: SemanticItem, rel_start: u32, total_len: u32) -> SemanticItem {
    let rel_in_cmd = body.rel_src_start.saturating_sub(rel_start).min(total_len);
    let max_len = total_len.saturating_sub(rel_in_cmd);
    let clamped_len = body.src_len.min(max_len);
    super::rebase_item_span(body, rel_in_cmd, clamped_len)
}

fn wrap_preserved_arg_item(
    body: SemanticItem,
    rel_start: u32,
    total_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let child = rebase_arg_within_cmd(unwrap_single_parsed_arg(body), rel_start, total_len);
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([child]),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    }
}

fn token_triggers_dots(
    tok: &CstToken,
    env: &crate::semantic::MacroEnv,
    depth: u8,
) -> Option<DotsKind> {
    if matches!(
        tok.kind(),
        TokenKind::Whitespace | TokenKind::Comment | TokenKind::OpenBrace
    ) {
        return None;
    }
    match tok.kind() {
        TokenKind::ControlWord => {
            let (cs, is_frozen) = split_control_word_name(tok.as_str());
            if !is_frozen
                && depth < 8
                && let Some(mac) = env.lookup_macro(cs)
                && !mac.is_undefined_tombstone()
                && mac.num_params == 0
            {
                for body_tok in mac.body.iter() {
                    if let Some(res) = token_triggers_dots(body_tok, env, depth + 1) {
                        return Some(res);
                    }
                }
                return None;
            }
            if matches!(cs, "DOTSB" | "DOTSI" | "implies" | "impliedby" | "iff") {
                return Some(DotsKind::Centered);
            }
            if cs == "DOTSX" {
                return Some(DotsKind::LowThinSpace);
            }
            if matches!(cs, "left" | "relax") {
                return None;
            }
            if large_operator(cs).is_some()
                || match_extensible_arrow(cs).is_some()
                || match_mathtools_colon(cs, false).is_some()
                || match_mhchem_char(cs).is_some()
            {
                return Some(DotsKind::Centered);
            }
            if let Some((_, ac, _)) = symbol_command(cs) {
                return Some(
                    if matches!(ac, AtomClass::Bin | AtomClass::Rel | AtomClass::Op) {
                        DotsKind::Centered
                    } else {
                        DotsKind::Low
                    },
                );
            }
            Some(DotsKind::Low)
        }
        _ => {
            let s = tok.as_str();
            if matches!(s, "," | ";" | "." | ":") {
                return Some(DotsKind::Low);
            }
            if let Some(ch) = s.chars().next() {
                let (_, ac, _) = classify_char(ch);
                return Some(if matches!(ac, AtomClass::Bin | AtomClass::Rel) {
                    DotsKind::Centered
                } else {
                    DotsKind::Low
                });
            }
            Some(DotsKind::Low)
        }
    }
}

fn peek_dots_kind(stream: &TokenStream, env: &crate::semantic::MacroEnv) -> DotsKind {
    for it in stream.rev_queue.iter().rev() {
        if it.is_ws_or_comment() {
            continue;
        }
        match it {
            StreamItem::Cst {
                elem: CstElement::Node(n),
                ..
            } if n.kind == NodeKind::BraceScope => {
                let mut inner_toks = Vec::new();
                flatten_elements_to_tokens(&n.children, &mut inner_toks);
                for t in &inner_toks {
                    if let Some(res) = token_triggers_dots(t, env, 0) {
                        return res;
                    }
                }
                return DotsKind::Low;
            }
            _ => {
                let Some(tok) = it.as_token() else {
                    return DotsKind::Low;
                };
                if let Some(res) = token_triggers_dots(tok, env, 0) {
                    return res;
                }
            }
        }
    }
    DotsKind::Low
}

/// Attempts to negate the inner `Sym` of `node` in-place (preserving any outer `\style` / `Boxed`
/// or 1-item `Row` wrappers so `\not\style{color:red}{=}` stays red and becomes `'≠'`).
fn try_negate_styled_node_in_place(
    node: &Arc<SemanticNode>,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<Arc<SemanticNode>> {
    match &node.kind {
        SemanticKind::Sym {
            raw_ch,
            class,
            in_text: false,
            ..
        } => {
            let neg_ch = negated(*raw_ch)?;
            let var = font_choice_to_variant(mode.font);
            let styled_ch = style_char(neg_ch, SymKind::Fixed, var, mode.bold_mode);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Sym {
                    raw_ch: neg_ch,
                    styled_ch,
                    font: mode.font,
                    bold_mode: mode.bold_mode,
                    in_text: false,
                    class: *class,
                },
            )))
        }
        SemanticKind::Row {
            items,
            is_brace_scope,
            edit_zone,
        } if items.len() == 1 => {
            let inner = try_negate_styled_node_in_place(&items[0].node, mode, ctx)?;
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Row {
                    items: Arc::from([SemanticItem {
                        rel_src_start: items[0].rel_src_start,
                        src_len: items[0].src_len,
                        node: inner,
                    }]),
                    is_brace_scope: *is_brace_scope,
                    edit_zone: *edit_zone,
                },
            )))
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
            let inner = try_negate_styled_node_in_place(&body.node, mode, ctx)?;
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Boxed {
                    body: SemanticItem {
                        rel_src_start: body.rel_src_start,
                        src_len: body.src_len,
                        node: inner,
                    },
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
            )))
        }
        _ => None,
    }
}

fn split_at_top_level_tabs(arg: &str) -> (String, String) {
    let mut tabs = Vec::new();
    let mut depth = 0usize;
    let mut chars = arg.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                let _ = chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '&' if depth == 0 => tabs.push(i),
            _ => {}
        }
    }
    match tabs.as_slice() {
        [] => (arg.to_owned(), String::new()),
        [a] => (arg[..*a].to_owned(), arg[a + 1..].to_owned()),
        [a, b, ..] => (arg[..*a].to_owned(), arg[a + 1..*b].to_owned()),
    }
}

fn ends_with_ctrl_word(s: &str) -> bool {
    let letters = s.len() - s.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len();
    let before = &s[..s.len() - letters];
    letters > 0 && (before.len() - before.trim_end_matches('\\').len()) % 2 == 1
}

fn push_tex_joined(out: &mut String, piece: &str) {
    if ends_with_ctrl_word(out) && piece.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out.push(' ');
    }
    out.push_str(piece);
}

#[allow(clippy::too_many_arguments)]
async fn try_lower_special_command(
    name: &str,
    cs_display: &str,
    rel_start: u32,
    src_len: u32,
    cmd_end: u32,
    item_abs_start: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    out_items: &mut Vec<SemanticItem>,
) -> Option<Option<SemanticItem>> {
    let legacy_colons = ctx
        .engine
        .as_ref()
        .is_some_and(|e| e.mathtools_bool("legacycolonsymbols"));
    let use_unicode_colons = ctx
        .engine
        .as_ref()
        .is_some_and(|e| e.mathtools_bool("use-unicode"));
    if use_unicode_colons && let Some(uch) = match_mathtools_colon_unicode(name, legacy_colons) {
        return Some(Some(make_symbol_item(
            uch,
            SemAtomClass::Rel,
            SymKind::Fixed,
            rel_start,
            src_len,
            mode,
            ctx,
        )));
    }
    if matches!(name, "vcentcolon" | "vcentercolon" | "MTThinColon") {
        return Some(Some(super::make_centered_colon_item(
            rel_start, src_len, ctx,
        )));
    }
    if name == "ordinarycolon" {
        return Some(Some(make_symbol_item(
            ':',
            SemAtomClass::Rel,
            SymKind::Fixed,
            rel_start,
            src_len,
            mode,
            ctx,
        )));
    }
    if let Some(colon_tex) = match_mathtools_colon(name, legacy_colons) {
        return Some(Some(
            lower_inline_macro_tex(colon_tex, rel_start, src_len, mode, ctx).await,
        ));
    }
    if let Some((mh_ch, mh_cls)) = match_mhchem_char(name) {
        return Some(Some(make_symbol_item(
            mh_ch,
            mh_cls,
            SymKind::Fixed,
            rel_start,
            src_len,
            mode,
            ctx,
        )));
    }
    match name {
        "lparen" => Some(Some(make_symbol_item(
            '(',
            SemAtomClass::Open,
            SymKind::Fixed,
            rel_start,
            src_len,
            mode,
            ctx,
        ))),
        "rparen" => Some(Some(make_symbol_item(
            ')',
            SemAtomClass::Close,
            SymKind::Fixed,
            rel_start,
            src_len,
            mode,
            ctx,
        ))),
        "dots" => {
            let kind = peek_dots_kind(stream, ctx.env);
            let ch = match kind {
                DotsKind::Centered => '\u{22EF}',
                DotsKind::Low | DotsKind::LowThinSpace => '\u{2026}',
            };
            if kind == DotsKind::LowThinSpace {
                stream.push_expanded_tokens(
                    &[CstToken::new(TokenKind::ControlChar, "\\,")],
                    rel_start.saturating_add(src_len),
                    0,
                );
            }
            Some(Some(make_symbol_item(
                ch,
                SemAtomClass::Inner,
                SymKind::Fixed,
                rel_start,
                src_len,
                mode,
                ctx,
            )))
        }
        "not" => {
            stream.skip_ws_and_comments();
            // Check if `\not` is at EOF or before a closing boundary (`}`, `&`, `\\`, `\right`, `\end`, `\middle`):
            // MathJax `NotItem` emits standalone `'\u{29F8}'` (`Rel`) rather than erroring!
            let at_boundary = match stream.peek() {
                None => true,
                Some(it) => it.as_token().is_some_and(|t| match t.kind() {
                    TokenKind::CloseBrace | TokenKind::CellSep => true,
                    TokenKind::ControlChar => split_control_word_name(t.as_str()).0 == "\\",
                    TokenKind::ControlWord => matches!(
                        split_control_word_name(t.as_str()).0,
                        "right" | "middle" | "end" | "cr" | "over" | "atop" | "choose" | "above"
                    ),
                    _ => false,
                }),
            };
            if at_boundary {
                return Some(Some(make_symbol_item(
                    '\u{29F8}',
                    SemAtomClass::Rel,
                    SymKind::Fixed,
                    rel_start,
                    src_len,
                    mode,
                    ctx,
                )));
            }
            let Some(target) = read_math_arg_scoped(None, stream, mode, ctx, cmd_end, false).await
            else {
                return Some(Some(make_symbol_item(
                    '\u{29F8}',
                    SemAtomClass::Rel,
                    SymKind::Fixed,
                    rel_start,
                    src_len,
                    mode,
                    ctx,
                )));
            };
            let end_rel = target
                .rel_src_start
                .saturating_add(target.src_len)
                .max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            if let Some(neg_node) = try_negate_styled_node_in_place(&target.node, mode, ctx) {
                let remapped = remap_synthetic_node(&neg_node, total_len);
                return Some(Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: remapped,
                }));
            }
            let slash = make_symbol_item(
                '\u{0338}',
                SemAtomClass::Rel,
                SymKind::Fixed,
                0,
                0,
                mode,
                ctx,
            );
            let cls = infer_semantic_class(&target.node);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "centernot" => {
            let target = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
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
            Some(Some(SemanticItem {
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
            }))
        }
        "centerOver" => {
            let base = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            let after_b = base.rel_src_start.saturating_add(base.src_len).max(cmd_end);
            let over = read_field_arg_named(cs_display, stream, mode, ctx, after_b).await;
            let end_rel = over.rel_src_start.saturating_add(over.src_len).max(after_b);
            let total_len = end_rel.saturating_sub(rel_start);
            let cls = crate::enclose_util::centered_class(&base.node);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "bmod" => {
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
            let k1 = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Kern(SemDim::math_mu(em_ratio(ONE_EM, 1, 18))),
                )),
            };
            let k5 = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Kern(SemDim::math_mu(em_ratio(ONE_EM, 5, 18))),
                )),
            };
            let mc = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::MathChoice {
                        choices: Box::new([k1.clone(), k1, k5.clone(), k5]),
                    },
                )),
            };
            let mod_word = SemanticItem {
                rel_src_start: 0,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Row {
                        items: mod_letters.into(),
                        is_brace_scope: true,
                        edit_zone: false,
                    },
                )),
            };
            let bin_mod = SemanticItem {
                rel_src_start: 0,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::ClassOverride {
                        class: SemAtomClass::Bin,
                        body: mod_word,
                    },
                )),
            };
            let pen900 = SemanticItem {
                rel_src_start: src_len,
                src_len: 0,
                node: Arc::new(SemanticNode::new(0, SemanticKind::Penalty(900))),
            };
            let mc_end = SemanticItem {
                rel_src_start: src_len,
                src_len: 0,
                node: mc.node.clone(),
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(7);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Row {
                        items: Arc::from([mc, bin_mod, pen900, mc_end]),
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            }))
        }
        "pmod" | "mod" | "pod" => {
            let arg = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            let end_rel = arg.rel_src_start.saturating_add(arg.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let mut seq = Vec::with_capacity(7);
            let (disp_mu, non_disp_mu) = if name == "mod" { (18, 12) } else { (18, 8) };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(4);
            seq.push(SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(0, SemanticKind::Penalty(0))),
            });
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
            Some(Some(SemanticItem {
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
            }))
        }
        "mathchoice" => {
            let d = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            let t = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            let s = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            let ss = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            let end_rel = ss.rel_src_start.saturating_add(ss.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let reb = |it: SemanticItem| SemanticItem {
                rel_src_start: it.rel_src_start.saturating_sub(rel_start),
                src_len: it.src_len,
                node: it.node,
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::MathChoice {
                        choices: Box::new([reb(d), reb(t), reb(s), reb(ss)]),
                    },
                )),
            }))
        }
        "cramped" => {
            let opt_st = read_optional_bracket_checked(stream, cmd_end, ctx).and_then(|(s, _)| {
                match s.trim() {
                    "\\displaystyle" => Some(MathLevel::Disp),
                    "\\textstyle" => Some(MathLevel::Inline),
                    "\\scriptstyle" => Some(MathLevel::Script),
                    "\\scriptscriptstyle" => Some(MathLevel::SubScript),
                    _ => None,
                }
            });
            if ctx.has_strict_err() {
                return Some(None);
            }
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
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
            Some(Some(SemanticItem {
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
            }))
        }
        "prescript" => {
            let read_pre_part = async |pos: &str,
                                       fb: u32,
                                       stream: &mut TokenStream,
                                       ctx: &mut LowerCtx<'_, '_>|
                   -> Option<SemanticItem> {
                let fmt = ctx
                    .engine
                    .as_ref()
                    .map(|e| {
                        e.mathtools_str(&format!("prescript-{pos}-format"))
                            .trim()
                            .to_owned()
                    })
                    .filter(|s| !s.is_empty());
                if let Some(fmt_cmd) = fmt {
                    let (raw_part, end_rel) =
                        read_raw_arg_text_checked(stream, fb, cs_display, ctx)?;
                    let span_len = end_rel.saturating_sub(fb);
                    let syn = format!("{{{fmt_cmd}{{{raw_part}}}}}");
                    Some(lower_inline_macro_tex(&syn, fb, span_len, mode, ctx).await)
                } else {
                    Some(read_field_arg_named(cs_display, stream, mode, ctx, fb).await)
                }
            };
            let Some(sup) = read_pre_part("sup", cmd_end, stream, ctx).await else {
                return Some(None);
            };
            let after_sup = sup.rel_src_start.saturating_add(sup.src_len).max(cmd_end);
            let Some(sub) = read_pre_part("sub", after_sup, stream, ctx).await else {
                return Some(None);
            };
            let after_sub = sub.rel_src_start.saturating_add(sub.src_len).max(after_sup);
            let Some(raw_base) = read_pre_part("arg", after_sub, stream, ctx).await else {
                return Some(None);
            };
            let bare_base_node = Arc::clone(&raw_base.node);
            let base = attach_trailing_scripts(raw_base, stream, mode, ctx).await;
            let end_rel = base.rel_src_start.saturating_add(base.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let pre_len = base.rel_src_start.saturating_sub(rel_start);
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
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(5);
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
            let vphantom_base = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Phantom {
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: bare_base_node,
                        },
                        keep_w: false,
                        keep_v: true,
                    },
                )),
            };
            let pre_scripts_node = Arc::new(SemanticNode::new(
                pre_len,
                SemanticKind::Scripts {
                    base: vphantom_base,
                    sup: sup_opt,
                    sub: sub_opt,
                    is_prescript: true,
                },
            ));
            let open_prescripts = SemanticItem {
                rel_src_start: 0,
                src_len: pre_len,
                node: Arc::new(SemanticNode::new(
                    pre_len,
                    SemanticKind::ClassOverride {
                        class: SemAtomClass::Open,
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: pre_len,
                            node: pre_scripts_node,
                        },
                    },
                )),
            };
            let reb_base = SemanticItem {
                rel_src_start: base.rel_src_start.saturating_sub(rel_start),
                src_len: base.src_len,
                node: base.node,
            };
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([lead_op, open_prescripts, reb_base]),
                        is_brace_scope: false,
                        edit_zone: true,
                    },
                )),
            }))
        }
        "adjustlimits" => {
            // `\adjustlimits{op1}_{lim1}{op2}_{lim2}`
            let op1 = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            stream.skip_ws_and_comments();
            let has_sub1 = stream
                .peek()
                .and_then(StreamItem::as_token)
                .is_some_and(|t| t.kind() == TokenKind::SubMark);
            if !has_sub1 {
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "MismatchUseDef",
                        format!("Use of {cs_display} doesn't match its definition"),
                        stream.err_offset(ctx),
                    );
                }
                return Some(None);
            }
            let sub1_tok = stream.next().unwrap();
            let lim1 = read_field_arg_named(
                cs_display,
                stream,
                mode,
                ctx,
                sub1_tok.rel_start().saturating_add(sub1_tok.src_len()),
            )
            .await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let op2 = read_field_arg_named(
                cs_display,
                stream,
                mode,
                ctx,
                lim1.rel_src_start.saturating_add(lim1.src_len),
            )
            .await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            stream.skip_ws_and_comments();
            let has_sub2 = stream
                .peek()
                .and_then(StreamItem::as_token)
                .is_some_and(|t| t.kind() == TokenKind::SubMark);
            if !has_sub2 {
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "MismatchUseDef",
                        format!("Use of {cs_display} doesn't match its definition"),
                        stream.err_offset(ctx),
                    );
                }
                return Some(None);
            }
            let sub2_tok = stream.next().unwrap();
            let lim2 = read_field_arg_named(
                cs_display,
                stream,
                mode,
                ctx,
                sub2_tok.rel_start().saturating_add(sub2_tok.src_len()),
            )
            .await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let end_rel = lim2.rel_src_start.saturating_add(lim2.src_len).max(cmd_end);

            let make_vph = |node: &Arc<SemanticNode>,
                            rel_pos: u32,
                            ctx: &mut LowerCtx<'_, '_>|
             -> SemanticItem {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                SemanticItem {
                    rel_src_start: rel_pos,
                    src_len: 0,
                    node: Arc::new(SemanticNode::new(
                        0,
                        SemanticKind::Phantom {
                            body: SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: Arc::clone(node),
                            },
                            keep_w: false,
                            keep_v: true,
                        },
                    )),
                }
            };
            let vph_op2 = make_vph(&op2.node, op1.src_len, ctx);
            let vph_op1 = make_vph(&op1.node, op2.src_len, ctx);
            let vph_lim2 = make_vph(&lim2.node, lim1.src_len, ctx);
            let vph_lim1 = make_vph(&lim1.node, lim2.src_len, ctx);

            let wrap_mathop_pair =
                |op: SemanticItem, vph: SemanticItem, ctx: &mut LowerCtx<'_, '_>| -> SemanticItem {
                    let s_len = op.src_len;
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
                    let row = Arc::new(SemanticNode::new(
                        s_len,
                        SemanticKind::Row {
                            items: Arc::from([
                                SemanticItem {
                                    rel_src_start: 0,
                                    src_len: s_len,
                                    node: op.node,
                                },
                                vph,
                            ]),
                            is_brace_scope: false,
                            edit_zone: false,
                        },
                    ));
                    SemanticItem {
                        rel_src_start: 0,
                        src_len: s_len,
                        node: Arc::new(SemanticNode::new(
                            s_len,
                            SemanticKind::OpAtom {
                                large_ch: None,
                                small_ch: None,
                                label: None,
                                body: Some(SemanticItem {
                                    rel_src_start: 0,
                                    src_len: s_len,
                                    node: row,
                                }),
                                limits: SemLimits::AboveBelow,
                            },
                        )),
                    }
                };
            let wrap_lim_pair = |lim: SemanticItem,
                                 rel_in_scripts: u32,
                                 vph: SemanticItem,
                                 ctx: &mut LowerCtx<'_, '_>|
             -> SemanticItem {
                let s_len = lim.src_len;
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                SemanticItem {
                    rel_src_start: rel_in_scripts,
                    src_len: s_len,
                    node: Arc::new(SemanticNode::new(
                        s_len,
                        SemanticKind::Row {
                            items: Arc::from([
                                SemanticItem {
                                    rel_src_start: 0,
                                    src_len: s_len,
                                    node: lim.node,
                                },
                                vph,
                            ]),
                            is_brace_scope: true,
                            edit_zone: false,
                        },
                    )),
                }
            };

            let s1_start = op1.rel_src_start.max(rel_start);
            let s1_end = lim1
                .rel_src_start
                .saturating_add(lim1.src_len)
                .max(op1.rel_src_start.saturating_add(op1.src_len))
                .max(s1_start);
            let s1_len = s1_end.saturating_sub(s1_start);
            let sub1_rel = lim1.rel_src_start.saturating_sub(s1_start);

            let s2_start = op2.rel_src_start.max(s1_end);
            let sub2_scope_start = lim2.rel_src_start.max(s2_start);

            let base1 = wrap_mathop_pair(op1, vph_op2, ctx);
            let sub1 = wrap_lim_pair(lim1, sub1_rel, vph_lim2, ctx);
            let mut base2 = wrap_mathop_pair(op2, vph_op1, ctx);
            base2.rel_src_start = s2_start;
            let sub2_in_scope = wrap_lim_pair(lim2, sub2_scope_start, vph_lim1, ctx);

            let s2_in_scope =
                attach_trailing_scripts_with(base2, None, Some(sub2_in_scope), stream, mode, ctx)
                    .await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let final_end = end_rel.max(
                s2_in_scope
                    .rel_src_start
                    .saturating_add(s2_in_scope.src_len),
            );
            let total_len = final_end.saturating_sub(rel_start);

            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            let s1 = SemanticItem {
                rel_src_start: s1_start.saturating_sub(rel_start),
                src_len: s1_len,
                node: Arc::new(SemanticNode::new(
                    s1_len,
                    SemanticKind::Scripts {
                        base: base1,
                        sup: None,
                        sub: Some(sub1),
                        is_prescript: false,
                    },
                )),
            };
            let s2 = SemanticItem {
                rel_src_start: s2_in_scope.rel_src_start.saturating_sub(rel_start),
                src_len: s2_in_scope.src_len,
                node: s2_in_scope.node,
            };
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: Arc::from([s1, s2]),
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            }))
        }
        "sideset" => {
            let (l_sup, l_sub) = read_sideset_scripts(stream, mode, ctx, rel_start).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let (r_sup, r_sub) = read_sideset_scripts(stream, mode, ctx, rel_start).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let op = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let end_rel = op.rel_src_start.saturating_add(op.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "substack" => Some(Some(
            lower_synthetic_env_command(
                "\\begin{subarray}{c}",
                "\\end{subarray}",
                rel_start,
                cmd_end,
                stream,
                mode,
                ctx,
            )
            .await,
        )),
        "crampedsubstack" => Some(Some(
            lower_synthetic_env_command(
                "\\begin{crampedsubarray}{c}",
                "\\end{crampedsubarray}",
                rel_start,
                cmd_end,
                stream,
                mode,
                ctx,
            )
            .await,
        )),
        "bra" | "ket" | "braket" => {
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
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
            Some(Some(SemanticItem {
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
            }))
        }
        "Bra" | "Ket" => {
            let Some((raw, end_rel, inner_start_opt)) = read_braced_str_with_inner_start(stream)
            else {
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "MissingArgFor",
                        format!("Missing argument for {cs_display}"),
                        stream.err_offset(ctx),
                    );
                }
                return Some(None);
            };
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
            let saved_grp = ctx.enter_local_group();
            {
                let mut cur_mode = mode;
                loop {
                    let (mut seg_items, reason, end_m) = super::lower_stream_until_mode(
                        &mut sub_s,
                        cur_mode,
                        ctx,
                        StopCond::RightDelim,
                    )
                    .await;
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
                            remap_synthetic_node_with_map(
                                &ctx.calls,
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
            }
            ctx.exit_local_group(saved_grp);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "ketbra" => {
            let first = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            let after_first = first
                .rel_src_start
                .saturating_add(first.src_len)
                .max(cmd_end);
            let second = read_field_arg_named(cs_display, stream, mode, ctx, after_first).await;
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
            Some(Some(SemanticItem {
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
            }))
        }
        "Ketbra" => {
            let first = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            let after_first = first
                .rel_src_start
                .saturating_add(first.src_len)
                .max(cmd_end);
            let second = read_field_arg_named(cs_display, stream, mode, ctx, after_first).await;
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
            Some(Some(SemanticItem {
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
            }))
        }
        "Braket" | "set" | "Set" => {
            stream.skip_ws_and_comments();
            let has_cst_brace = matches!(
                stream.peek(),
                Some(StreamItem::Cst {
                    elem: CstElement::Node(n),
                    ..
                }) if n.kind == NodeKind::BraceScope && n.children.len() >= 2
            );
            let parsed_holder: Arc<crate::cst::CstNode>;
            let (cst_elems, inner_byte_len, end_rel, inner_start_opt): (
                &[CstElement],
                u32,
                u32,
                Option<u32>,
            ) = if has_cst_brace {
                let next_it = stream.next().unwrap();
                let b_rel = next_it.rel_start();
                let b_len = next_it.src_len();
                let b_end = b_rel.saturating_add(b_len);
                stream.last_abs_end = next_it.abs_end(ctx.scope_abs_base);
                let StreamItem::Cst {
                    elem: CstElement::Node(cst_sub),
                    ..
                } = next_it
                else {
                    unreachable!()
                };
                let open_len = cst_sub.children[0].text_len();
                let close_len = cst_sub.children.last().unwrap().text_len();
                let inner_len = b_len.saturating_sub(open_len).saturating_sub(close_len);
                parsed_holder = cst_sub;
                (
                    &parsed_holder.children[1..parsed_holder.children.len() - 1],
                    inner_len,
                    b_end,
                    Some(b_rel.saturating_add(open_len)),
                )
            } else {
                let Some((raw, end_rel, inner_start_opt)) =
                    read_braced_str_with_inner_start(stream)
                else {
                    if ctx.is_strict() {
                        ctx.strict_err_at(
                            "MissingArgFor",
                            format!("Missing argument for {cs_display}"),
                            stream.err_offset(ctx),
                        );
                    }
                    return Some(None);
                };
                let raw_len = raw.len() as u32;
                parsed_holder = parse_cst(&raw).0;
                (&parsed_holder.children, raw_len, end_rel, inner_start_opt)
            };
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let inner_rel_opt = inner_start_opt.and_then(|istart| {
                let r = istart.saturating_sub(rel_start);
                (r.saturating_add(inner_byte_len) <= total_len).then_some(r)
            });
            let (open_span, close_span) = if let Some(ir) = inner_rel_opt {
                let close_rel = ir.saturating_add(inner_byte_len);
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
            let (raw_segs, raw_mids) = split_braket_cst_elements(cst_elems, allow_double);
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

            let saved_grp = ctx.enter_local_group();
            {
                for (seg_idx, (s_el_start, s_el_end, seg_off, part_len)) in
                    raw_segs.into_iter().enumerate()
                {
                    let seg_elems = &cst_elems[s_el_start..s_el_end];
                    let mut sub_s = TokenStream::from_elements(seg_elems, 0);
                    let (seg_rel, seg_len) = inner_rel_opt
                        .map_or((0, total_len), |ir| (ir.saturating_add(seg_off), part_len));

                    let p_items = if ctx.depth >= MAX_NESTING {
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "MaxNesting",
                                "TeX capacity exceeded, sorry",
                                stream.err_offset(ctx),
                            );
                            ctx.exit_local_group(saved_grp);
                            return Some(None);
                        }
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
                            sub_s.scope_abs_base = ctx.scope_abs_base;
                        }
                        let (items, _) =
                            lower_stream_until(&mut sub_s, mode, ctx, StopCond::None).await;
                        ctx.scope_abs_base = saved_abs;
                        if ctx.has_strict_err() {
                            ctx.exit_local_group(saved_grp);
                            return Some(None);
                        }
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
                        remap_synthetic_node_with_map(
                            &ctx.calls,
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
            }
            ctx.exit_local_group(saved_grp);

            if is_lowercase_set {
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
                Some(Some(SemanticItem {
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
                }))
            } else {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                Some(Some(SemanticItem {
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
                }))
            }
        }
        "mhchemtextchoice" => {
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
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
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::MathChoice {
                        choices: Box::new([d_row, reb.clone(), reb.clone(), reb]),
                    },
                )),
            }))
        }
        "ce" | "pu" => {
            let Some((chem_src, end_rel)) =
                read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
            else {
                return Some(None);
            };
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let mach = crate::mhchem::machines::named(if name == "pu" { "pu" } else { "ce" });
            let chem_mode = ScopeMode {
                in_text: false,
                font: FontChoice::DefaultMath,
                bold_mode: mode.bold_mode,
            };
            let max_buf = ctx.max_buffer();
            let src_tot = ctx.strict.as_ref().map_or(chem_src.len(), |s| s.source_len);
            let total_limit = max_buf.max(src_tot.saturating_mul(256));
            let rem_limit = total_limit.saturating_sub(ctx.budget.mhchem_tex_written);
            let rem_depth = MAX_NESTING.saturating_sub(ctx.depth);
            match crate::mhchem::texify::to_tex_compact(&chem_src, mach, rem_limit, rem_depth) {
                Ok(parsed) => {
                    ctx.budget.mhchem_tex_written =
                        ctx.budget.mhchem_tex_written.saturating_add(parsed.len());
                    let replaced = crate::mhchem::replace(&parsed);
                    let abs_s = ctx.scope_abs_base.saturating_add(rel_start);
                    let mut sub_s = TokenStream::from_expanded_tokens_with_origin(
                        &lex_tokens(&replaced),
                        0,
                        total_len,
                        abs_s,
                        abs_s.saturating_add(total_len),
                    );
                    sub_s.scope_abs_base = ctx.scope_abs_base;
                    let saved_grp = ctx.enter_local_group();
                    let (items, _) =
                        lower_stream_until(&mut sub_s, chem_mode, ctx, StopCond::None).await;
                    ctx.exit_local_group(saved_grp);
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    Some(Some(SemanticItem {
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
                    }))
                }
                Err((err_id, msg)) => {
                    if ctx.is_strict() {
                        ctx.strict_err_at(err_id, msg, stream.err_offset(ctx));
                        return Some(None);
                    }
                    ctx.issue("mhchem-err", msg, rel_start, total_len);
                    Some(Some(build_mono_text_run(
                        &chem_src, rel_start, total_len, ctx,
                    )))
                }
            }
        }
        "array" | "matrix" | "pmatrix" | "bordermatrix" | "cases" | "eqalign" | "eqalignno"
        | "leqalignno" | "displaylines" => {
            if matches!(name, "eqalignno" | "leqalignno")
                && ctx.is_strict()
                && !ctx.check_eqn_env(false, (ctx.scope_abs_base + cmd_end) as usize)
            {
                return Some(None);
            }
            let mapped_env = match name {
                "array" => "plainarray",
                "pmatrix" => "plainpmatrix",
                "bordermatrix" => "bordermatrix",
                "cases" => "plaincases",
                "eqalign" => "eqalign",
                "eqalignno" => "eqalignno",
                "leqalignno" => "leqalignno",
                "displaylines" => "displaylines",
                _ => "plainmatrix",
            };
            let prefix = format!("\\begin{{{mapped_env}}}");
            let suffix = format!("\\end{{{mapped_env}}}");
            Some(Some(
                lower_synthetic_env_command(
                    &prefix, &suffix, rel_start, cmd_end, stream, mode, ctx,
                )
                .await,
            ))
        }
        "implies" => Some(Some(
            lower_inline_macro_tex(r"\;\Longrightarrow\;", rel_start, src_len, mode, ctx).await,
        )),
        "impliedby" => Some(Some(
            lower_inline_macro_tex(r"\;\Longleftarrow\;", rel_start, src_len, mode, ctx).await,
        )),
        "iff" => Some(Some(
            lower_inline_macro_tex(r"\;\Longleftrightarrow\;", rel_start, src_len, mode, ctx).await,
        )),
        "idotsint" => {
            let inner = lower_inline_macro_tex(r"\int\cdots\int", 0, src_len, mode, ctx).await;
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::OpAtom {
                        large_ch: None,
                        small_ch: None,
                        label: None,
                        body: Some(inner),
                        limits: SemLimits::Side,
                    },
                )),
            }))
        }
        "notChar" => Some(Some(make_symbol_item(
            '\u{29F8}',
            SemAtomClass::Rel,
            SymKind::Fixed,
            rel_start,
            src_len,
            mode,
            ctx,
        ))),
        "negmedspace" => {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Kern(SemDim::math_mu(-em_ratio(ONE_EM, 4, 18))),
                )),
            }))
        }
        "negthickspace" => {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Kern(SemDim::math_mu(-em_ratio(ONE_EM, 5, 18))),
                )),
            }))
        }
        "nobreakspace" | "space" => {
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Kern(SemDim::font_em(ONE_EM / 4)),
                )),
            }))
        }
        "And" => Some(Some(
            lower_inline_macro_tex(r"\;\text{\&}\;", rel_start, src_len, mode, ctx).await,
        )),
        "injlim" => Some(Some(
            lower_inline_macro_tex(r"\operatorname*{inj\,lim}", rel_start, src_len, mode, ctx)
                .await,
        )),
        "projlim" => Some(Some(
            lower_inline_macro_tex(r"\operatorname*{proj\,lim}", rel_start, src_len, mode, ctx)
                .await,
        )),
        "varliminf" => Some(Some(
            lower_inline_macro_tex(
                r"\mathop{\underline{\mathrm{lim}}}",
                rel_start,
                src_len,
                mode,
                ctx,
            )
            .await,
        )),
        "varlimsup" => Some(Some(
            lower_inline_macro_tex(
                r"\mathop{\overline{\mathrm{lim}}}",
                rel_start,
                src_len,
                mode,
                ctx,
            )
            .await,
        )),
        "varinjlim" => Some(Some(
            lower_inline_macro_tex(
                r"\mathop{\underrightarrow{\mathrm{lim}}}",
                rel_start,
                src_len,
                mode,
                ctx,
            )
            .await,
        )),
        "varprojlim" => Some(Some(
            lower_inline_macro_tex(
                r"\mathop{\underleftarrow{\mathrm{lim}}}",
                rel_start,
                src_len,
                mode,
                ctx,
            )
            .await,
        )),
        "bigtimes" => Some(Some(
            lower_inline_macro_tex(
                r"\mathop{\Large\kern-.1em\boldsymbol{\times}\kern-.1em}",
                rel_start,
                src_len,
                mode,
                ctx,
            )
            .await,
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
            Some(Some(SemanticItem {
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
            }))
        }
        "TeX" => Some(Some(
            lower_inline_macro_tex(
                r"\mathrm{T\kern-.14em\lower.5ex{E}\kern-.115em X}",
                rel_start,
                src_len,
                mode,
                ctx,
            )
            .await,
        )),
        "LaTeX" => Some(Some(
            lower_inline_macro_tex(
                r"\mathrm{L\kern-.325em\raise.21em{\scriptstyle{A}}\kern-.17em\TeX}",
                rel_start,
                src_len,
                mode,
                ctx,
            )
            .await,
        )),
        "colon" => Some(Some(
            lower_inline_macro_tex(
                r"\mskip2mu\mathpunct{}\nonscript\mkern-3mu{:}\mskip6mu",
                rel_start,
                src_len,
                mode,
                ctx,
            )
            .await,
        )),
        "pmb" => {
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let class = match crate::enclose_util::centered_class(&body.node) {
                c @ (SemAtomClass::Rel | SemAtomClass::Bin) => c,
                _ => SemAtomClass::Ord,
            };
            let shadow_node = remap_synthetic_node_with_map(
                &ctx.calls,
                &body.node,
                0,
                0,
                0,
                SynSpanMap {
                    outer_len: 0,
                    inner_1to1: None,
                },
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(5);
            let make_lap = |node: Arc<SemanticNode>| SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Lap {
                        align: ColPlacement::Start,
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node,
                        },
                    },
                )),
            };
            let copy1 = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Shift {
                        du: SemDim::math_mu(em_from_f32(-0.8 / 18.0)),
                        dv: SemDim::ZERO,
                        body: make_lap(Arc::clone(&shadow_node)),
                    },
                )),
            };
            let copy2 = SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Shift {
                        du: SemDim::math_mu(em_from_f32(-0.4 / 18.0)),
                        dv: SemDim::math_mu(em_from_f32(0.5 / 18.0)),
                        body: make_lap(shadow_node),
                    },
                )),
            };
            let rebased_body = rebase_arg_within_cmd(body, rel_start, total_len);
            let real_body = wrap_as_ord_box(
                rebased_body.node,
                rebased_body.rel_src_start,
                rebased_body.src_len,
                ctx,
            );
            let row_node = Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: Arc::from([copy1, copy2, real_body]),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            ));
            let final_node = if class == SemAtomClass::Ord {
                row_node
            } else {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::ClassOverride {
                        class,
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: total_len,
                            node: row_node,
                        },
                    },
                ))
            };
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: final_node,
            }))
        }
        "skew" => {
            let Some((mu_toks, after_mu)) = read_raw_token_group(stream) else {
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "MissingArgFor",
                        format!("Missing argument for {cs_display}"),
                        stream.err_offset(ctx),
                    );
                    return Some(None);
                }
                ctx.issue(
                    "missing-arg",
                    "missing skew amount for \\skew",
                    rel_start,
                    src_len,
                );
                return Some(Some(make_malformed_cmd_item(
                    "\\skew", rel_start, src_len, ctx,
                )));
            };
            let mu_raw: String = mu_toks.iter().map(CstToken::as_str).collect();
            let mu_trimmed = mu_raw.trim();
            let mu_dim = parse_dim_str(&format!("{mu_trimmed}mu")).unwrap_or_else(|| {
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "MissingDimOrUnits",
                        "Missing dimension or its units for \\mkern",
                        stream.err_offset(ctx),
                    );
                } else {
                    ctx.issue(
                        "bad-dimen",
                        format!("invalid \\skew amount '{mu_trimmed}'"),
                        rel_start,
                        after_mu.max(cmd_end).saturating_sub(rel_start),
                    );
                }
                SemDim::ZERO
            });
            if ctx.has_strict_err() {
                return Some(None);
            }
            let neg_mu_dim = SemDim {
                value: -mu_dim.value,
                unit: mu_dim.unit,
            };

            let Some((acc_toks, after_acc)) = read_raw_token_group(stream) else {
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "MissingArgFor",
                        format!("Missing argument for {cs_display}"),
                        stream.err_offset(ctx),
                    );
                    return Some(None);
                }
                let cur_len = after_mu.max(cmd_end).saturating_sub(rel_start);
                ctx.issue(
                    "missing-arg",
                    "missing accent command for \\skew",
                    rel_start,
                    cur_len,
                );
                return Some(Some(make_malformed_cmd_item(
                    "\\skew", rel_start, cur_len, ctx,
                )));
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
                let arg3 =
                    read_field_arg_named(cs_display, stream, mode, ctx, after_acc.max(cmd_end))
                        .await;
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
                return Some(Some(SemanticItem {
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
                }));
            }

            let Some((arg3_toks, after_arg3)) = read_raw_token_group(stream) else {
                if ctx.is_strict() {
                    ctx.strict_err_at(
                        "MissingArgFor",
                        format!("Missing argument for {cs_display}"),
                        stream.err_offset(ctx),
                    );
                    return Some(None);
                }
                let cur_len = after_acc.max(cmd_end).saturating_sub(rel_start);
                ctx.issue(
                    "missing-arg",
                    "missing base argument for \\skew",
                    rel_start,
                    cur_len,
                );
                return Some(Some(make_malformed_cmd_item(
                    "\\skew", rel_start, cur_len, ctx,
                )));
            };
            let end_rel = after_arg3.max(after_acc).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            let acc_src: String = acc_toks.iter().map(CstToken::as_str).collect();
            let arg3_src: String = arg3_toks.iter().map(CstToken::as_str).collect();
            let syn_tex = format!(
                "{{{{{acc_src}{{{arg3_src}\\mkern{mu_trimmed}mu}}\\mkern-{mu_trimmed}mu}}{{}}}}"
            );
            Some(Some(
                lower_inline_macro_tex(&syn_tex, rel_start, total_len, mode, ctx).await,
            ))
        }
        "unit" | "units" => {
            if ctx.is_strict() {
                if !ctx.check_max_macros(true, (ctx.scope_abs_base + cmd_end) as usize) {
                    return Some(None);
                }
                let val_opt = read_optional_bracket_checked(stream, cmd_end, ctx);
                if ctx.has_strict_err() {
                    return Some(None);
                }
                let Some((u_str, end_rel)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return Some(None);
                };
                let (loose, _) = ctx
                    .engine
                    .as_ref()
                    .map_or((false, false), |e| e.units_opts());
                let mut syn = String::new();
                if let Some((v, _)) = val_opt.filter(|(v, _)| !v.is_empty()) {
                    syn.push_str(&v);
                    syn.push_str(if loose { "~" } else { "\\," });
                }
                syn.push_str("\\mathrm{");
                syn.push_str(&u_str);
                syn.push('}');
                let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
                let toks = lex_tokens(&syn);
                let exp_b: usize = toks.iter().map(|t| t.as_str().len()).sum();
                if !ctx.check_buffer_len(
                    exp_b.saturating_add(stream.remaining_byte_len()),
                    stream.err_offset(ctx),
                ) {
                    return Some(None);
                }
                stream.push_expanded_tokens_with_origin(
                    &toks,
                    rel_start,
                    total_len,
                    item_abs_start,
                    stream.last_abs_end,
                );
                return Some(None);
            }
            let val_opt = read_optional_bracket_math_arg(stream, mode, ctx).await;
            let rm_mode = ScopeMode {
                in_text: false,
                font: FontChoice::Roman,
                bold_mode: false,
            };
            let u_body = read_field_arg(stream, rm_mode, ctx, cmd_end).await;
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
                return Some(Some(SemanticItem {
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
                }));
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "vdotswithin" => {
            let Some((sym_raw, end_rel)) =
                read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
            else {
                return Some(None);
            };
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let width_src = format!("{{}}{sym_raw}{{}}");
            let sym = lower_inline_macro_tex(&width_src, rel_start, total_len, mode, ctx).await;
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
                rel_src_start: 0,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Phantom {
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: total_len,
                            node: remap_synthetic_node(&sym.node, total_len),
                        },
                        keep_w: true,
                        keep_v: false,
                    },
                )),
            };
            Some(Some(SemanticItem {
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
            }))
        }
        "shortvdotswithin" => {
            let star = consume_optional_star(stream);
            let Some((sym_raw, end_rel)) =
                read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
            else {
                return Some(None);
            };
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let in_table = ctx
                .strict
                .as_ref()
                .is_some_and(|s| !s.align_stack.is_empty());
            let mut syn = String::new();
            if in_table {
                syn.push_str(if star {
                    "\\MTFlushSpaceAbove"
                } else {
                    "\\MTFlushSpaceAbove&"
                });
            }
            push_tex_joined(&mut syn, &format!("\\vdotswithin{{{sym_raw}}}"));
            if in_table {
                push_tex_joined(
                    &mut syn,
                    if star {
                        "&\\MTFlushSpaceBelow"
                    } else {
                        "\\MTFlushSpaceBelow"
                    },
                );
            }
            let toks = lex_tokens(&syn);
            stream.push_expanded_tokens_with_origin(
                &toks,
                rel_start,
                total_len,
                item_abs_start,
                stream.last_abs_end,
            );
            Some(None)
        }
        "MTFlushSpaceAbove" | "MTFlushSpaceBelow" => {
            let is_above = name == "MTFlushSpaceAbove";
            if ctx.is_strict() {
                let in_align = ctx
                    .strict
                    .as_ref()
                    .and_then(|s| s.align_stack.last())
                    .is_some_and(|a| a.is_alignment);
                if !in_align {
                    ctx.strict_err_at(
                        "NotInAlignment",
                        format!("{cs_display} can only be used in aligment environments"),
                        (ctx.scope_abs_base + cmd_end) as usize,
                    );
                    return Some(None);
                }
                let opt_key = if is_above {
                    "shortvdotsadjustabove"
                } else {
                    "shortvdotsadjustbelow"
                };
                let parsed_dim = ctx
                    .engine
                    .as_ref()
                    .and_then(|e| parse_dim_str(e.mathtools_str(opt_key)));
                if let Some(s) = ctx.strict.as_deref_mut() {
                    let sz = s.current_size_scale;
                    let adj = match parsed_dim {
                        Some(d) => {
                            let base_em = (d.value as f32) / (ONE_EM as f32);
                            if d.unit == DimUnit::FixedEm {
                                base_em / sz.max(0.01)
                            } else {
                                base_em
                            }
                        }
                        None => 0.2,
                    };
                    if let Some(al) = s.align_stack.last_mut() {
                        if is_above {
                            al.row_adjust.0 = -adj;
                        } else {
                            al.row_adjust.1 = -adj;
                        }
                        al.row_adjust.2 = sz;
                    }
                    if is_above && let Some(cur_t) = s.tag_scope.current_mut() {
                        cur_t.no_tag = true;
                        cur_t.touched = true;
                    }
                }
            }
            if !is_above {
                let toks = lex_tokens("\\cr");
                stream.push_expanded_tokens_with_origin(
                    &toks,
                    rel_start,
                    src_len,
                    item_abs_start,
                    stream.last_abs_end,
                );
            }
            Some(None)
        }
        "MoveEqLeft" => {
            if ctx.is_strict() {
                if !ctx.check_max_macros(true, (ctx.scope_abs_base + cmd_end) as usize) {
                    return Some(None);
                }
                let (arg_str, end_rel) = read_optional_bracket_checked(stream, cmd_end, ctx)
                    .unwrap_or_else(|| ("2".to_owned(), cmd_end));
                if ctx.has_strict_err() {
                    return Some(None);
                }
                let syn = format!("\\hspace{{{arg_str}em}}&\\hspace{{-{arg_str}em}}");
                let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
                let toks = lex_tokens(&syn);
                stream.push_expanded_tokens_with_origin(
                    &toks,
                    rel_start,
                    total_len,
                    item_abs_start,
                    stream.last_abs_end,
                );
                return Some(None);
            }
            let factor = read_optional_bracket_str(stream)
                .and_then(|(s, _)| s.trim().parse::<f32>().ok())
                .unwrap_or(2.0);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Kern(SemDim::font_em(em_from_f32(factor))),
                )),
            }))
        }
        "Aboxed" | "__aboxed" => {
            let (boxer, is_math) = if name == "__aboxed" {
                let (b, _) = read_braced_str(stream).unwrap_or_default();
                let (star_s, _) = read_braced_str(stream).unwrap_or_default();
                (format!("\\{}", b.trim()), star_s.trim() == "1")
            } else {
                ("\\fbox".to_owned(), false)
            };
            if ctx.is_strict() {
                let in_align = ctx
                    .strict
                    .as_ref()
                    .and_then(|s| s.align_stack.last())
                    .is_some_and(|a| a.is_alignment);
                if !in_align {
                    ctx.strict_err_at(
                        "NotInAlignment",
                        format!("{cs_display} can only be used in aligment environments"),
                        (ctx.scope_abs_base + cmd_end) as usize,
                    );
                    return Some(None);
                }
                let Some((arg_raw, end_rel)) =
                    read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
                else {
                    return Some(None);
                };
                let (left, right) = split_at_top_level_tabs(&arg_raw);
                let space = format!("\\MTAboxedhalf{{{boxer}{{}}}}");
                let mut tex = String::new();
                push_tex_joined(&mut tex, &space);
                push_tex_joined(&mut tex, "\\MTAboxedphantom*{");
                tex.push_str(&left);
                push_tex_joined(&mut tex, "{}}&\\MTAboxedphantom[{");
                tex.push_str(&left);
                push_tex_joined(&mut tex, "}]{{}");
                tex.push_str(&right);
                push_tex_joined(&mut tex, "}");
                push_tex_joined(&mut tex, &space);
                push_tex_joined(&mut tex, &format!("\\mathllap{{{boxer}{{"));
                if is_math {
                    push_tex_joined(&mut tex, &left);
                    push_tex_joined(&mut tex, "{}");
                    push_tex_joined(&mut tex, &right);
                } else {
                    push_tex_joined(&mut tex, "$\\displaystyle ");
                    push_tex_joined(&mut tex, &left);
                    push_tex_joined(&mut tex, "{}");
                    push_tex_joined(&mut tex, &right);
                    push_tex_joined(&mut tex, "$");
                }
                push_tex_joined(&mut tex, "}}");
                let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
                let toks = lex_tokens(&tex);
                stream.push_expanded_tokens_with_origin(
                    &toks,
                    rel_start,
                    total_len,
                    item_abs_start,
                    stream.last_abs_end,
                );
                return Some(None);
            }
            let body = read_field_arg(stream, mode, ctx, cmd_end).await;
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "MTAboxedphantom" => {
            let counts = consume_optional_star(stream);
            let before = read_optional_bracket_text(stream, cmd_end).map(|(b, _)| b);
            let Some((body_raw, end_rel)) =
                read_raw_arg_text_checked(stream, cmd_end, "\\MTAboxedphantom", ctx)
            else {
                return Some(None);
            };
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let mut tex = String::new();
            if let Some(b) = before {
                let unwrapped = match (b.find('{'), b.rfind('}')) {
                    (Some(i), Some(j))
                        if b[..i].trim().is_empty() && b[j + 1..].trim().is_empty() && i < j =>
                    {
                        &b[i + 1..j]
                    }
                    _ => b.as_str(),
                };
                tex.push_str(unwrapped);
                push_tex_joined(&mut tex, "\\MTAboxedcut ");
            }
            tex.push_str(&body_raw);
            if let Some(eng) = ctx.engine.as_deref_mut() {
                eng.push_begingroup();
            }
            let saved_tags = (!counts)
                .then(|| {
                    ctx.strict.as_ref().map(|s| {
                        (
                            s.tag_scope.formula_labels.clone(),
                            s.tag_scope.current.clone(),
                            s.tag_scope.tag_stack.clone(),
                        )
                    })
                })
                .flatten();
            let parsed_item = lower_inline_macro_tex(&tex, 0, total_len, mode, ctx).await;
            if let (Some((lbls, cur, stk)), Some(s)) = (saved_tags, ctx.strict.as_deref_mut()) {
                s.tag_scope.formula_labels = lbls;
                s.tag_scope.current = cur;
                s.tag_scope.tag_stack = stk;
            }
            if let Some(eng) = ctx.engine.as_deref_mut() {
                let _ = eng.pop_endgroup(0);
            }
            ctx.sync_env_from_engine();
            if ctx.has_strict_err() {
                return Some(None);
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(3);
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
            let ph_row = Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: Arc::from([
                        dsw,
                        SemanticItem {
                            rel_src_start: 0,
                            src_len: total_len,
                            node: remap_synthetic_node(&parsed_item.node, total_len),
                        },
                    ]),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            ));
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Phantom {
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: total_len,
                            node: ph_row,
                        },
                        keep_w: true,
                        keep_v: true,
                    },
                )),
            }))
        }
        "MTAboxedcut" => {
            out_items.clear();
            Some(None)
        }
        "MTAboxedhalf" => {
            let body = read_field_arg_named("\\MTAboxedhalf", stream, mode, ctx, cmd_end).await;
            let end_rel = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::HalfPhantom(SemanticItem {
                        rel_src_start: body.rel_src_start.saturating_sub(rel_start),
                        src_len: body.src_len,
                        node: body.node,
                    }),
                )),
            }))
        }
        "ArrowBetweenLines" => {
            if ctx.is_strict() {
                let align_check = ctx
                    .strict
                    .as_ref()
                    .and_then(|s| s.align_stack.last())
                    .map(|a| {
                        (
                            a.is_alignment,
                            a.col_idx == 0 && !a.cell_has_items && out_items.is_empty(),
                        )
                    });
                match align_check {
                    Some((true, true)) => {}
                    Some((true, false)) => {
                        ctx.strict_err_at(
                            "BetweenLines",
                            format!("{cs_display} must be on a row by itself"),
                            (ctx.scope_abs_base + cmd_end) as usize,
                        );
                        return Some(None);
                    }
                    _ => {
                        ctx.strict_err_at(
                            "NotInAlignment",
                            format!("{cs_display} can only be used in aligment environments"),
                            (ctx.scope_abs_base + cmd_end) as usize,
                        );
                        return Some(None);
                    }
                }
                let star = consume_optional_star(stream);
                let (sym_raw, end_rel) = read_optional_bracket_checked(stream, cmd_end, ctx)
                    .unwrap_or_else(|| ("\\Updownarrow".to_owned(), cmd_end));
                if ctx.has_strict_err() {
                    return Some(None);
                }
                if let Some(s) = ctx.strict.as_deref_mut() {
                    let jot = s.tag_scope.effective_jot();
                    let lineskip = 0.1 + jot;
                    let sz = s.current_size_scale;
                    if let Some(al) = s.align_stack.last_mut() {
                        al.row_adjust = (-lineskip, -lineskip, sz);
                    }
                }
                let mut tex = String::new();
                if star {
                    push_tex_joined(&mut tex, "\\notag&&\\quad");
                    push_tex_joined(&mut tex, &sym_raw);
                } else {
                    push_tex_joined(&mut tex, &sym_raw);
                    push_tex_joined(&mut tex, "\\quad\\notag");
                }
                push_tex_joined(&mut tex, "\\cr");
                let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
                let toks = lex_tokens(&tex);
                stream.push_expanded_tokens_with_origin(
                    &toks,
                    rel_start,
                    total_len,
                    item_abs_start,
                    stream.last_abs_end,
                );
                return Some(None);
            }
            let starred = consume_optional_star(stream);
            if let Some(sym) = read_optional_bracket_math_arg(stream, mode, ctx).await {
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
                return Some(Some(SemanticItem {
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
                }));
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
            Some(Some(SemanticItem {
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
            }))
        }
        "eqref" | "ref" | "refeq" => {
            let Some((lbl, end_rel)) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
            else {
                return Some(None);
            };
            let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
            let eq_form = if ctx.is_strict() {
                if name == "eqref" {
                    ctx.engine
                        .as_ref()
                        .map(|e| Box::new(e.current_eqref_form()))
                } else {
                    None
                }
            } else if matches!(name, "eqref" | "refeq") {
                let active_name = ctx
                    .probe_macro("@active_tagform")
                    .map(|m| m.body.iter().map(CstToken::as_str).collect::<String>())
                    .unwrap_or_else(|| "default".to_string());
                let spec = if active_name != "default"
                    && let Some(tf_mac) = ctx.probe_macro(&format!("@tagform@{active_name}"))
                {
                    let encoded: String = tf_mac.body.iter().map(CstToken::as_str).collect();
                    let mut parts = encoded.splitn(3, '\x1F');
                    let fmt_cmd = parts.next().unwrap_or("");
                    let left_src = parts.next().unwrap_or("(");
                    let right_src = parts.next().unwrap_or(")");
                    let left_node =
                        crate::semantic::packages::lower_text_fragment(left_src, fmt_cmd, ctx.env);
                    let right_node =
                        crate::semantic::packages::lower_text_fragment(right_src, fmt_cmd, ctx.env);
                    crate::semantic::TagFormSpec {
                        left_source: left_src.to_string(),
                        left: SemanticItem {
                            rel_src_start: 0,
                            src_len: left_node.src_len,
                            node: left_node,
                        },
                        right_source: right_src.to_string(),
                        right: SemanticItem {
                            rel_src_start: 0,
                            src_len: right_node.src_len,
                            node: right_node,
                        },
                        format: fmt_cmd.to_string(),
                    }
                } else {
                    crate::semantic::packages::default_tag_form_spec()
                };
                Some(Box::new(spec))
            } else {
                None
            };
            let label_val = if ctx.is_strict() {
                lbl
            } else {
                lbl.trim().to_owned()
            };
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Ref {
                        label: label_val,
                        eq_form,
                        env_snapshot: ctx.env.clone(),
                    },
                )),
            }))
        }
        "mathtip" | "texttip" => {
            let body = read_field_arg_named(cs_display, stream, mode, ctx, cmd_end).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let after_b = body.rel_src_start.saturating_add(body.src_len).max(cmd_end);
            let tip_mode = if name == "texttip" {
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
                mode
            };
            let tip = read_field_arg_named(cs_display, stream, tip_mode, ctx, after_b).await;
            if ctx.has_strict_err() {
                return Some(None);
            }
            let total_len = tip
                .rel_src_start
                .saturating_add(tip.src_len)
                .max(after_b)
                .saturating_sub(rel_start);
            Some(Some(wrap_preserved_arg_item(
                body, rel_start, total_len, ctx,
            )))
        }
        "toggle" => {
            let mut first_state: Option<SemanticItem> = None;
            let mut cur_end = cmd_end;
            loop {
                let Some((arg_raw, arg_end)) =
                    read_raw_arg_text_checked(stream, cur_end, cs_display, ctx)
                else {
                    return Some(None);
                };
                cur_end = cur_end.max(arg_end);
                if arg_raw.trim() == "\\endtoggle" {
                    break;
                }
                let branch = lower_inline_macro_tex(
                    &arg_raw,
                    0,
                    cur_end.saturating_sub(rel_start),
                    mode,
                    ctx,
                )
                .await;
                if ctx.has_strict_err() {
                    return Some(None);
                }
                if first_state.is_none() {
                    first_state = Some(branch);
                }
            }
            let total_len = cur_end.max(cmd_end).saturating_sub(rel_start);
            if let Some(first) = first_state {
                let remapped = remap_synthetic_node(&first.node, total_len);
                return Some(Some(SemanticItem {
                    rel_src_start: rel_start,
                    src_len: total_len,
                    node: remapped,
                }));
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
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
            }))
        }
        "endtoggle" => {
            ctx.issue(
                "stray-endtoggle",
                "unexpected \\endtoggle without matching \\toggle",
                rel_start,
                src_len,
            );
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(Some(SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node: Arc::new(SemanticNode::new(
                    src_len,
                    SemanticKind::Malformed {
                        label: "\\endtoggle".into(),
                    },
                )),
            }))
        }
        "unicode" => Some(lower_unicode_command(
            cs_display, rel_start, cmd_end, stream, mode, ctx,
        )),
        "U" => Some(lower_raw_unicode_command(
            cs_display,
            rel_start,
            cmd_end,
            item_abs_start,
            stream,
            mode,
            ctx,
        )),
        "char" => Some(lower_char_command(
            cs_display,
            rel_start,
            cmd_end,
            item_abs_start,
            stream,
            mode,
            ctx,
        )),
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

async fn lower_synthetic_env_command(
    prefix: &str,
    suffix: &str,
    rel_start: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    let label = match prefix {
        "\\begin{subarray}{c}" => "\\substack",
        "\\begin{crampedsubarray}{c}" => "\\crampedsubstack",
        "\\begin{plainpmatrix}" => "\\pmatrix",
        "\\begin{bordermatrix}" => "\\bordermatrix",
        "\\begin{plaincases}" => "\\cases",
        "\\begin{eqalign}" => "\\eqalign",
        "\\begin{eqalignno}" => "\\eqalignno",
        "\\begin{leqalignno}" => "\\leqalignno",
        "\\begin{displaylines}" => "\\displaylines",
        "\\begin{plainarray}" => "\\array",
        _ => "\\matrix",
    };
    let effective_prefix = if prefix == "\\begin{plainarray}" {
        "\\begin{plainmatrix}"
    } else {
        prefix
    };
    let effective_suffix = if prefix == "\\begin{plainarray}" {
        "\\end{plainmatrix}"
    } else {
        suffix
    };
    if ctx.is_strict() && effective_prefix != "\\begin{bordermatrix}" {
        stream.skip_ws_and_comments();
        let can_unwrap_brace = matches!(
            stream.peek(),
            Some(StreamItem::Cst {
                elem: CstElement::Node(n),
                ..
            }) if n.kind == NodeKind::BraceScope
                && n.children.len() >= 2
                && n.children
                    .first()
                    .and_then(CstElement::as_token)
                    .is_some_and(|t| t.kind() == TokenKind::OpenBrace)
                && n.children
                    .last()
                    .and_then(CstElement::as_token)
                    .is_some_and(|t| t.kind() == TokenKind::CloseBrace)
                && n.children[1..n.children.len() - 1].iter().all(|c| match c {
                    CstElement::Node(sn) => sn.kind != NodeKind::MalformedScope,
                    CstElement::Token(t) => t.as_str() != "\\end",
                })
        );
        if can_unwrap_brace {
            let StreamItem::Cst {
                elem: CstElement::Node(brace_node),
                rel_start: b_rel,
                src_len: b_len,
            } = stream.next().unwrap()
            else {
                unreachable!()
            };
            stream.last_abs_end = ctx
                .scope_abs_base
                .saturating_add(b_rel)
                .saturating_add(b_len);
            let total_len = b_rel
                .saturating_add(b_len)
                .max(cmd_end)
                .saturating_sub(rel_start);
            let hdr_bytes = b_rel.saturating_add(1).saturating_sub(rel_start);
            let (fast_env_name, prepend_col_c) = match effective_prefix {
                "\\begin{subarray}{c}" => ("subarray", true),
                "\\begin{crampedsubarray}{c}" => ("crampedsubarray", true),
                "\\begin{plainpmatrix}" => ("plainpmatrix", false),
                "\\begin{plaincases}" => ("plaincases", false),
                "\\begin{eqalign}" => ("eqalign", false),
                "\\begin{eqalignno}" => ("eqalignno", false),
                "\\begin{leqalignno}" => ("leqalignno", false),
                "\\begin{displaylines}" => ("displaylines", false),
                _ => ("plainmatrix", false),
            };
            let prev_abs = ctx.scope_abs_base;
            let err_end_off = (prev_abs + rel_start + total_len) as usize;
            ctx.scope_abs_base = prev_abs.saturating_add(rel_start);
            let prev_fb = ctx
                .strict
                .as_deref_mut()
                .and_then(|s| s.fallback_err_offset.replace(err_end_off));
            let lowered = super::env_grid::lower_strict_synthetic_brace_env(
                fast_env_name,
                prepend_col_c,
                &brace_node.children[1..brace_node.children.len() - 1],
                total_len,
                hdr_bytes,
                mode,
                ctx,
            )
            .await;
            if let Some(s) = ctx.strict.as_deref_mut() {
                s.fallback_err_offset = prev_fb;
            }
            ctx.scope_abs_base = prev_abs;
            return SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: lowered,
            };
        }
    }
    let (body_str, end_rel, inner_start_opt) = if ctx.is_strict() {
        let Some((raw_s, e_rel)) = read_raw_arg_text_checked(stream, cmd_end, label, ctx) else {
            let total_len = cmd_end.saturating_sub(rel_start);
            return make_malformed_cmd_item(label, rel_start, total_len, ctx);
        };
        (raw_s, e_rel, None)
    } else {
        let Some(res) = read_braced_str_with_inner_start(stream) else {
            let total_len = cmd_end.saturating_sub(rel_start);
            return make_malformed_cmd_item(label, rel_start, total_len, ctx);
        };
        res
    };
    let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
    let prefix_len = effective_prefix.len() as u32;
    let body_len = body_str.len() as u32;
    let env_src = format!("{effective_prefix}{body_str}{effective_suffix}");
    let (sub_cst, _) = parse_cst(&env_src);
    let calls = ctx.calls.clone();
    let inner_1to1 = inner_start_opt.and_then(|istart| {
        let orig_rel = istart.saturating_sub(rel_start);
        (orig_rel.saturating_add(body_len) <= total_len).then_some((prefix_len, body_len, orig_rel))
    });
    let span_map = SynSpanMap {
        outer_len: total_len,
        inner_1to1,
    };

    if ctx.is_strict() {
        let err_end_off = (ctx.scope_abs_base + rel_start + total_len) as usize;
        if let Some(env_cst) = sub_cst.children.first().and_then(CstElement::as_node)
            && env_cst.kind == NodeKind::EnvScope
        {
            let prev_fb = ctx
                .strict
                .as_deref_mut()
                .and_then(|s| s.fallback_err_offset.replace(err_end_off));
            let lowered = super::env_grid::lower_env_scope_strict(env_cst, "base", mode, ctx).await;
            if let Some(s) = ctx.strict.as_deref_mut() {
                s.fallback_err_offset = prev_fb;
            }
            let remapped =
                remap_synthetic_node_with_map(&calls, &lowered, 0, 0, total_len, span_map);
            return SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: remapped,
            };
        }
        ctx.strict_err_at("MissingCloseBrace", "Missing close brace", err_end_off);
        return make_malformed_cmd_item(label, rel_start, total_len, ctx);
    }

    let sub_out = lower_scope_cached(
        &calls,
        &sub_cst,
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
    merge_synthetic_scope_deps(ctx, &sub_out, rel_start, span_map);
    let remapped = remap_synthetic_node_with_map(&calls, &sub_out.node, 0, 0, total_len, span_map);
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

pub(super) fn remap_synthetic_node(node: &Arc<SemanticNode>, target_len: u32) -> Arc<SemanticNode> {
    let calls = crate::stack::Calls::new();
    remap_synthetic_node_with_map(
        &calls,
        node,
        0,
        0,
        target_len,
        SynSpanMap {
            outer_len: target_len,
            inner_1to1: None,
        },
    )
}

pub(super) fn remap_synthetic_node_with_map(
    _calls: &crate::stack::Calls,
    node: &Arc<SemanticNode>,
    syn_abs: u32,
    orig_start: u32,
    orig_len: u32,
    map: SynSpanMap,
) -> Arc<SemanticNode> {
    let memo: RemapMemo = std::cell::RefCell::new(std::collections::HashMap::new());
    let mut stack: Vec<(Arc<SemanticNode>, u32, u32, u32, bool)> =
        vec![(Arc::clone(node), syn_abs, orig_start, orig_len, false)];
    let push_it = |it: &SemanticItem,
                   p_syn: u32,
                   p_ostart: u32,
                   p_olen: u32,
                   stk: &mut Vec<(Arc<SemanticNode>, u32, u32, u32, bool)>| {
        let s_start = p_syn.saturating_add(it.rel_src_start);
        let (mo_start, mo_len) = map.map_span(s_start, it.src_len, p_ostart, p_olen);
        stk.push((Arc::clone(&it.node), s_start, mo_start, mo_len, false));
    };
    while let Some((cur, c_syn, c_ostart, c_olen, ready)) = stack.pop() {
        let key = (
            Arc::as_ptr(&cur) as usize,
            if map.inner_1to1.is_some() { c_syn } else { 0 },
            c_ostart,
            c_olen,
        );
        if memo.borrow().contains_key(&key) {
            continue;
        }
        if ready {
            let _ = remap_synthetic_node_memo(&cur, c_syn, c_ostart, c_olen, map, &memo);
            continue;
        }
        stack.push((Arc::clone(&cur), c_syn, c_ostart, c_olen, true));
        match &cur.kind {
            SemanticKind::Row { items, .. }
            | SemanticKind::DelimGroup {
                segments: items, ..
            } => {
                for it in items.iter() {
                    push_it(it, c_syn, c_ostart, c_olen, &mut stack);
                }
            }
            SemanticKind::OpAtom { body: Some(b), .. } => {
                push_it(b, c_syn, c_ostart, c_olen, &mut stack);
            }
            SemanticKind::Scripts { base, sup, sub, .. } => {
                push_it(base, c_syn, c_ostart, c_olen, &mut stack);
                if let Some(s) = sup {
                    push_it(s, c_syn, c_ostart, c_olen, &mut stack);
                }
                if let Some(s) = sub {
                    push_it(s, c_syn, c_ostart, c_olen, &mut stack);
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
                    push_it(s, c_syn, c_ostart, c_olen, &mut stack);
                }
                push_it(op, c_syn, c_ostart, c_olen, &mut stack);
            }
            SemanticKind::Frac { num, den, .. }
            | SemanticKind::CenterOver {
                base: num,
                over: den,
                ..
            } => {
                push_it(num, c_syn, c_ostart, c_olen, &mut stack);
                push_it(den, c_syn, c_ostart, c_olen, &mut stack);
            }
            SemanticKind::Radical { deg, body } => {
                if let Some(d) = deg {
                    push_it(d, c_syn, c_ostart, c_olen, &mut stack);
                }
                push_it(body, c_syn, c_ostart, c_olen, &mut stack);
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
            | SemanticKind::ClassOverride { body, .. } => {
                push_it(body, c_syn, c_ostart, c_olen, &mut stack);
            }
            SemanticKind::Enclose(enc) => {
                push_it(&enc.body, c_syn, c_ostart, c_olen, &mut stack);
            }
            SemanticKind::Stack {
                base, over, under, ..
            } => {
                push_it(base, c_syn, c_ostart, c_olen, &mut stack);
                if let Some(o) = over {
                    push_it(o, c_syn, c_ostart, c_olen, &mut stack);
                }
                if let Some(u) = under {
                    push_it(u, c_syn, c_ostart, c_olen, &mut stack);
                }
            }
            SemanticKind::ExtArrow { over, under, .. } => {
                if let Some(o) = over {
                    push_it(o, c_syn, c_ostart, c_olen, &mut stack);
                }
                if let Some(u) = under {
                    push_it(u, c_syn, c_ostart, c_olen, &mut stack);
                }
            }
            SemanticKind::Strike { body, tip, .. } => {
                push_it(body, c_syn, c_ostart, c_olen, &mut stack);
                if let Some(t) = tip {
                    push_it(t, c_syn, c_ostart, c_olen, &mut stack);
                }
            }
            SemanticKind::MathChoice { choices } => {
                for ch_it in choices.iter() {
                    push_it(ch_it, c_syn, c_ostart, c_olen, &mut stack);
                }
            }
            SemanticKind::Table(spec) => {
                for row in spec.rows.iter() {
                    for cell in row.cells.iter() {
                        push_it(cell, c_syn, c_ostart, c_olen, &mut stack);
                    }
                }
                if let Some(slots) = &spec.array_slots {
                    for slot in slots.iter() {
                        if let crate::semantic::TableSlot::ExtraCol { item: Some(it), .. } = slot {
                            push_it(it, c_syn, c_ostart, c_olen, &mut stack);
                        }
                    }
                }
                if let Some(sd) = &spec.sides {
                    push_it(&sd[0], c_syn, c_ostart, c_olen, &mut stack);
                    push_it(&sd[1], c_syn, c_ostart, c_olen, &mut stack);
                }
            }
            SemanticKind::ProofTree { proofs } => {
                for pr in proofs.iter() {
                    push_it(pr, c_syn, c_ostart, c_olen, &mut stack);
                }
            }
            SemanticKind::Inference(inf) => {
                for pr in inf.premises.iter() {
                    push_it(pr, c_syn, c_ostart, c_olen, &mut stack);
                }
                push_it(&inf.conclusion, c_syn, c_ostart, c_olen, &mut stack);
                if let Some(l) = &inf.left {
                    push_it(l, c_syn, c_ostart, c_olen, &mut stack);
                }
                if let Some(ri) = &inf.right {
                    push_it(ri, c_syn, c_ostart, c_olen, &mut stack);
                }
            }
            SemanticKind::Sequent { parts } => {
                for pt in parts.iter() {
                    push_it(pt, c_syn, c_ostart, c_olen, &mut stack);
                }
            }
            SemanticKind::Discretionary(b) | SemanticKind::IndentAlign { body: b, .. } => {
                push_it(b, c_syn, c_ostart, c_olen, &mut stack);
            }
            SemanticKind::Ref {
                eq_form: Some(tf), ..
            } => {
                push_it(&tf.left, c_syn, c_ostart, c_olen, &mut stack);
                push_it(&tf.right, c_syn, c_ostart, c_olen, &mut stack);
            }
            _ => {}
        }
    }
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
            custom_kerns_mu,
        } => SemanticKind::ExtArrow {
            arrow_ch: *arrow_ch,
            over: ro(over),
            under: ro(under),
            min_width_em: *min_width_em,
            custom_kerns_mu: *custom_kerns_mu,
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
        SemanticKind::HalfPhantom(body) => SemanticKind::HalfPhantom(r(body)),
        SemanticKind::Enclose(enc) => {
            SemanticKind::Enclose(Box::new(crate::semantic::EncloseSpec {
                notations: Arc::clone(&enc.notations),
                body: r(&enc.body),
                padding: enc.padding,
                thickness: enc.thickness,
                arrowhead: enc.arrowhead,
                stroke_ink: enc.stroke_ink,
                surface: enc.surface,
                class: enc.class,
            }))
        }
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
            let new_sides = spec
                .sides
                .as_ref()
                .map(|sd| Box::new([r(&sd[0]), r(&sd[1])]));
            SemanticKind::Table(Box::new(TableSpec {
                rows: new_rows.into(),
                array_slots: new_slots,
                sides: new_sides,
                ..(**spec).clone()
            }))
        }
        SemanticKind::Discretionary(body) => SemanticKind::Discretionary(r(body)),
        SemanticKind::IndentAlign {
            body,
            aligns,
            shifts,
        } => SemanticKind::IndentAlign {
            body: r(body),
            aligns: *aligns,
            shifts: *shifts,
        },
        SemanticKind::Ref {
            label,
            eq_form,
            env_snapshot,
        } => SemanticKind::Ref {
            label: label.clone(),
            eq_form: eq_form.as_ref().map(|tf| {
                Box::new(crate::semantic::TagFormSpec {
                    left_source: tf.left_source.clone(),
                    left: r(&tf.left),
                    right_source: tf.right_source.clone(),
                    right: r(&tf.right),
                    format: tf.format.clone(),
                })
            }),
            env_snapshot: env_snapshot.clone(),
        },
        SemanticKind::ProofTree { proofs } => SemanticKind::ProofTree {
            proofs: proofs.iter().map(&r).collect::<Vec<_>>().into(),
        },
        SemanticKind::Inference(inf) => {
            SemanticKind::Inference(Box::new(crate::semantic::InferenceSpec {
                premises: inf.premises.iter().map(&r).collect::<Vec<_>>().into(),
                conclusion: r(&inf.conclusion),
                left: ro(&inf.left),
                right: ro(&inf.right),
                line: inf.line,
                root_at_top: inf.root_at_top,
            }))
        }
        SemanticKind::Sequent { parts } => SemanticKind::Sequent {
            parts: Box::new([r(&parts[0]), r(&parts[1]), r(&parts[2])]),
        },
        leaf @ (SemanticKind::Sym { .. }
        | SemanticKind::FixedDelim { .. }
        | SemanticKind::StyleChange { .. }
        | SemanticKind::Kern(_)
        | SemanticKind::Rule { .. }
        | SemanticKind::XMathStrut { .. }
        | SemanticKind::Penalty(_)
        | SemanticKind::DotsFor { .. }
        | SemanticKind::DisplayDelimiter { .. }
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

#[derive(Clone, Copy)]
struct BoxedWrapSpec {
    ink: PaintToken,
    surface: PaintToken,
    border_ink: PaintToken,
    border_thickness: SemDim,
    border_dashed: bool,
    border_sides: u8,
    padding: SemDim,
    width_override: Option<SemDim>,
    placement: ColPlacement,
    class: SemAtomClass,
}

impl BoxedWrapSpec {
    fn is_noop(&self) -> bool {
        self.ink == PaintToken::Inherit
            && self.surface == PaintToken::Inherit
            && self.border_thickness.value == 0
            && self.padding.value == 0
            && self.width_override.is_none()
    }

    fn apply_item(&self, item: SemanticItem, ctx: &mut LowerCtx<'_, '_>) -> SemanticItem {
        if self.is_noop() {
            return item;
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        SemanticItem {
            rel_src_start: item.rel_src_start,
            src_len: item.src_len,
            node: Arc::new(SemanticNode::new(
                item.src_len,
                SemanticKind::Boxed {
                    body: SemanticItem {
                        rel_src_start: 0,
                        src_len: item.src_len,
                        node: item.node,
                    },
                    ink: self.ink,
                    surface: self.surface,
                    border_ink: self.border_ink,
                    border_thickness: self.border_thickness,
                    border_dashed: self.border_dashed,
                    border_sides: self.border_sides,
                    padding: self.padding,
                    width_override: self.width_override,
                    placement: self.placement,
                    class: self.class,
                },
            )),
        }
    }
}

type FirstScriptsFound<'a> = (
    &'a Option<SemanticItem>,
    &'a Option<SemanticItem>,
    u32,
    Vec<BoxedWrapSpec>,
);

fn find_first_scripts_in_node(
    mut cur: &SemanticNode,
    mut acc_off: u32,
) -> Option<FirstScriptsFound<'_>> {
    let mut wraps = Vec::new();
    loop {
        match &cur.kind {
            SemanticKind::Scripts { sup, sub, .. } => return Some((sup, sub, acc_off, wraps)),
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
                wraps.push(BoxedWrapSpec {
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
                });
                acc_off = acc_off.saturating_add(body.rel_src_start);
                cur = &body.node;
            }
            SemanticKind::Row { items, .. } => {
                if items.len() == 1 {
                    acc_off = acc_off.saturating_add(items[0].rel_src_start);
                    cur = &items[0].node;
                    continue;
                }
                return None;
            }
            _ => return None,
        }
    }
}

async fn read_sideset_scripts(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    base_rel: u32,
) -> (Option<SemanticItem>, Option<SemanticItem>) {
    let Some(grp) = read_math_arg(stream, mode, ctx, base_rel).await else {
        if ctx.is_strict() {
            ctx.strict_err_at(
                "MissingArgFor",
                "Missing argument for \\sideset",
                stream.err_offset(ctx),
            );
        }
        return (None, None);
    };
    if is_empty_or_placeholder(&grp.node) {
        return (None, None);
    }
    let grp_rel = grp.rel_src_start.saturating_sub(base_rel);
    if let Some((sup, sub, extra, wraps)) = find_first_scripts_in_node(&grp.node, 0) {
        let mut shift = |opt: &Option<SemanticItem>| {
            opt.as_ref().map(|s| {
                let mut item = SemanticItem {
                    rel_src_start: grp_rel
                        .saturating_add(extra)
                        .saturating_add(s.rel_src_start),
                    src_len: s.src_len,
                    node: Arc::clone(&s.node),
                };
                for w in wraps.iter().rev() {
                    item = w.apply_item(item, ctx);
                }
                item
            })
        };
        return (shift(sup), shift(sub));
    }
    if !ctx.is_strict() {
        ctx.issue(
            "sideset-scripts",
            "\\sideset pre/post argument must contain a single script group",
            grp.rel_src_start,
            grp.src_len,
        );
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
                CstElement::Node(sub)
                    if !matches!(
                        sub.kind,
                        NodeKind::BraceScope | NodeKind::CmdScope | NodeKind::EnvScope
                    ) =>
                {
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
    cs_display: &str,
    rel_start: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    let mut font = String::new();
    let mut opt_end = cmd_end;
    if let Some((hd, e1)) = read_optional_bracket_text(stream, cmd_end) {
        opt_end = opt_end.max(e1);
        let compact: String = hd.chars().filter(|&c| c != ' ').collect();
        if is_unicode_hd_spec(&compact) {
            if let Some((f2, e2)) = read_optional_bracket_text(stream, opt_end) {
                font = f2;
                opt_end = opt_end.max(e2);
            }
        } else {
            font = hd;
        }
    }
    if ctx.has_strict_err() {
        return None;
    }
    let Some((raw_arg, end_rel)) = read_raw_arg_text_checked(stream, opt_end, cs_display, ctx)
    else {
        let total_len = opt_end.saturating_sub(rel_start);
        return Some(make_malformed_cmd_item(
            cs_display, rel_start, total_len, ctx,
        ));
    };
    let total_len = end_rel.max(opt_end).saturating_sub(rel_start);
    if font.contains(';') {
        if ctx.is_strict() {
            ctx.strict_err_at(
                "BadFont",
                format!("Font name for {cs_display} can't contain semicolons"),
                stream.err_offset(ctx),
            );
            return None;
        }
        ctx.issue(
            "bad-font",
            format!("Font name for {cs_display} can't contain semicolons"),
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item(
            cs_display, rel_start, total_len, ctx,
        ));
    }
    let arg = raw_arg.trim();
    let code = if let Some(hex) = arg
        .strip_prefix("0x")
        .or_else(|| arg.strip_prefix("0X"))
        .or_else(|| arg.strip_prefix('x'))
        .or_else(|| arg.strip_prefix('X'))
    {
        (!hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| u32::from_str_radix(hex, 16).ok())
            .flatten()
    } else if !arg.is_empty() && arg.bytes().all(|b| b.is_ascii_digit()) {
        arg.parse::<u32>().ok()
    } else {
        None
    };
    let Some(c) = code else {
        if ctx.is_strict() {
            ctx.strict_err_at(
                "BadUnicode",
                format!("Argument to {cs_display} must be a number"),
                stream.err_offset(ctx),
            );
            return None;
        }
        ctx.issue(
            "bad-unicode",
            format!("Argument to {cs_display} must be a number"),
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item(
            cs_display, rel_start, total_len, ctx,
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
    cs_display: &str,
    rel_start: u32,
    cmd_end: u32,
    item_abs_start: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    let Some((raw_arg, end_rel)) = read_raw_arg_text_checked(stream, cmd_end, cs_display, ctx)
    else {
        let total_len = cmd_end.saturating_sub(rel_start);
        return Some(make_malformed_cmd_item(
            cs_display, rel_start, total_len, ctx,
        ));
    };
    let total_len = end_rel.max(cmd_end).saturating_sub(rel_start);
    let hex = raw_arg.trim();
    if !(1..=6).contains(&hex.len()) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        if ctx.is_strict() {
            ctx.strict_err_at(
                "BadRawUnicode",
                format!("Argument to {cs_display} must a hexadecimal number with 1 to 6 digits"),
                stream.err_offset(ctx),
            );
            return None;
        }
        ctx.issue(
            "bad-unicode",
            format!("Argument to {cs_display} must a hexadecimal number with 1 to 6 digits"),
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item(
            cs_display, rel_start, total_len, ctx,
        ));
    }
    let ch = u32::from_str_radix(hex, 16)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or('\u{FFFD}');
    if ctx.is_strict() && !mode.in_text {
        let s = ch.to_string();
        let toks = lex_tokens(&s);
        stream.push_expanded_tokens_with_origin(
            &toks,
            rel_start,
            total_len,
            item_abs_start,
            stream.last_abs_end,
        );
        return None;
    }
    if mode.in_text {
        Some(make_text_char_item(ch, rel_start, total_len, mode, ctx))
    } else {
        Some(make_math_char_item(ch, rel_start, total_len, mode, ctx))
    }
}

fn lower_char_command(
    cs_display: &str,
    rel_start: u32,
    cmd_end: u32,
    item_abs_start: u32,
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
                                if ctx.is_strict() {
                                    ctx.strict_err_at(
                                        "InvalidAlphanumeric",
                                        format!("Invalid alphanumeric constant for {cs_display}"),
                                        stream.err_offset(ctx),
                                    );
                                    return None;
                                }
                                ctx.issue(
                                    "bad-alpha",
                                    format!("Invalid alphanumeric constant for {cs_display}"),
                                    rel_start,
                                    total_len,
                                );
                                return Some(make_malformed_cmd_item(
                                    cs_display, rel_start, total_len, ctx,
                                ));
                            }
                            consume_opt_space(stream, &mut end_rel);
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
                        _ => {
                            let c = next_tok.as_str().chars().next();
                            consume_opt_space(stream, &mut end_rel);
                            c
                        }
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
        if ctx.is_strict() {
            ctx.strict_err_at(
                "MissingNumber",
                format!("Missing numeric constant for {cs_display}"),
                stream.err_offset(ctx),
            );
            return None;
        }
        ctx.issue(
            "missing-num",
            format!("Missing numeric constant for {cs_display}"),
            rel_start,
            total_len,
        );
        return Some(make_malformed_cmd_item(
            cs_display, rel_start, total_len, ctx,
        ));
    };

    if ctx.is_strict() && !mode.in_text {
        let s = ch.to_string();
        let toks = lex_tokens(&s);
        stream.push_expanded_tokens_with_origin(
            &toks,
            rel_start,
            total_len,
            item_abs_start,
            stream.last_abs_end,
        );
        return None;
    }
    if mode.in_text {
        Some(make_text_char_item(ch, rel_start, total_len, mode, ctx))
    } else {
        Some(make_math_char_item(ch, rel_start, total_len, mode, ctx))
    }
}

// ============================================================================
// Strict Cross-Module Stream & `noundefined` Helpers
// ============================================================================

pub(super) fn try_render_noundefined(
    name: &str,
    rel_start: u32,
    src_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    let (fg_str, bg_str, size_str) = ctx.engine.as_ref()?.noundefined_opts()?;
    let label = format!("\\{name}");
    let tmode = ScopeMode {
        in_text: true,
        font: FontChoice::Roman,
        bold_mode: false,
    };
    let mut seq = Vec::with_capacity(label.len() + 1);
    if !size_str.trim().is_empty()
        && let Some(dim) = crate::enclose_util::mathml_length(size_str.trim(), 1.0)
    {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        seq.push(SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::StyleChange {
                    style: None,
                    cramped: None,
                    scale_factor: Some(dim.value),
                    ink: None,
                    non_script: false,
                },
            )),
        });
    }
    for ch in label.chars() {
        seq.push(make_text_char_item(ch, 0, src_len, tmode, ctx));
    }
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
    let inner_row = SemanticItem {
        rel_src_start: 0,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Row {
                items: seq.into(),
                is_brace_scope: true,
                edit_zone: false,
            },
        )),
    };
    let ink = crate::color::css(fg_str.trim()).map_or(PaintToken::Inherit, |c| {
        PaintToken::FixedSrgb(c.r, c.g, c.b, c.a)
    });
    let surface = crate::color::css(bg_str.trim()).map_or(PaintToken::Inherit, |c| {
        PaintToken::FixedSrgb(c.r, c.g, c.b, c.a)
    });
    Some(SemanticItem {
        rel_src_start: rel_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Boxed {
                body: inner_row,
                ink,
                surface,
                border_ink: PaintToken::Inherit,
                border_thickness: SemDim::ZERO,
                border_dashed: false,
                border_sides: 0,
                padding: SemDim::ZERO,
                width_override: None,
                placement: ColPlacement::Mid,
                class: SemAtomClass::Ord,
            },
        )),
    })
}

pub(super) fn parse_tex_dimen(s: &str) -> Option<SemDim> {
    parse_dim_str(s)
}

pub(super) fn read_optional_bracket_text(
    stream: &mut TokenStream,
    fallback_end: u32,
) -> Option<(String, u32)> {
    stream.skip_ws_and_comments();
    let is_open = stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| t.kind() == TokenKind::OpenBracket);
    if !is_open {
        return None;
    }
    // Check if there is actually a matching `]` at brace_depth == 0 before EOF:
    // MathJax `get_brackets`: if no closing `]` is found (and no stray `}`), returns `None` without consuming!
    let mut scan_depth = 0usize;
    let mut has_close_bracket = false;
    for it in stream.rev_queue.iter().rev().skip(1) {
        if let Some(tok) = it.as_token() {
            match tok.kind() {
                TokenKind::OpenBrace => scan_depth += 1,
                TokenKind::CloseBrace => {
                    if scan_depth == 0 {
                        // Consume up to the stray `}` so the caller's `last_abs_end` sits on `}`!
                        has_close_bracket = true;
                        break;
                    }
                    scan_depth -= 1;
                }
                TokenKind::CloseBracket if scan_depth == 0 => {
                    has_close_bracket = true;
                    break;
                }
                _ => {}
            }
        }
    }
    if !has_close_bracket {
        return None;
    }

    let open_it = stream.next().unwrap();
    let mut end_rel = open_it
        .rel_start()
        .saturating_add(open_it.src_len())
        .max(fallback_end);
    let mut out = String::new();
    let mut brace_depth = 0usize;
    let mut prev_ctrl_word = false;

    while let Some(it) = stream.next() {
        end_rel = end_rel.max(it.rel_start().saturating_add(it.src_len()));
        if let Some(tok) = it.as_token() {
            match tok.kind() {
                TokenKind::OpenBrace => brace_depth += 1,
                TokenKind::CloseBrace => {
                    if brace_depth == 0 {
                        // Push stray `}` back so caller or stream sees `ExtraCloseMissingOpen`!
                        stream.push_front(it);
                        return None;
                    }
                    brace_depth -= 1;
                }
                TokenKind::CloseBracket if brace_depth == 0 => break,
                _ => {}
            }
            if prev_ctrl_word
                && tok
                    .as_str()
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphabetic)
            {
                out.push(' ');
            }
            prev_ctrl_word = tok.kind() == TokenKind::ControlWord;
            out.push_str(tok.as_str());
        } else if let StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } = it
        {
            let piece = n.reconstruct_text();
            if prev_ctrl_word
                && piece
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphabetic)
            {
                out.push(' ');
            }
            prev_ctrl_word = false;
            out.push_str(&piece);
        }
    }
    Some((out, end_rel))
}

/// Strict-checked optional `[...]` reader (`get_brackets`): reports `ExtraCloseMissingOpen` if a
/// stray `}` occurs inside `[...]`!
pub(super) fn read_optional_bracket_checked(
    stream: &mut TokenStream,
    fallback_end: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<(String, u32)> {
    let res = read_optional_bracket_text(stream, fallback_end);
    if res.is_none()
        && ctx.is_strict()
        && stream
            .peek()
            .and_then(StreamItem::as_token)
            .is_some_and(|t| t.kind() == TokenKind::CloseBrace)
    {
        let brace = stream.next().unwrap();
        ctx.strict_err_at(
            "ExtraCloseMissingOpen",
            "Extra close brace or missing open brace",
            brace.abs_end(ctx.scope_abs_base) as usize,
        );
    }
    res
}

fn collect_plain_opname_node(node: &crate::cst::CstNode, out: &mut String) -> bool {
    let check_brace = |n: &crate::cst::CstNode| {
        n.kind == NodeKind::BraceScope
            && n.children.len() >= 2
            && matches!(
                n.children.last(),
                Some(CstElement::Token(t)) if t.kind() == TokenKind::CloseBrace
            )
    };
    if !check_brace(node) {
        return false;
    }
    let mut stack: Vec<(&[CstElement], usize)> =
        vec![(&node.children[1..node.children.len() - 1], 0)];
    while let Some((slice, idx)) = stack.last_mut() {
        if *idx >= slice.len() {
            stack.pop();
            continue;
        }
        let c = &slice[*idx];
        *idx += 1;
        match c {
            CstElement::Node(sub) => {
                if stack.len() >= MAX_NESTING || !check_brace(sub) {
                    return false;
                }
                stack.push((&sub.children[1..sub.children.len() - 1], 0));
            }
            CstElement::Token(t) => match t.kind() {
                TokenKind::Comment => {}
                TokenKind::Whitespace => out.push(' '),
                TokenKind::CharTok => out.push_str(t.as_str()),
                _ => return false,
            },
        }
    }
    true
}

fn try_consume_plain_opname(stream: &mut TokenStream) -> Option<(String, u32)> {
    let q_len = stream.rev_queue.len();
    let mut consumed = 0usize;
    while consumed < q_len && stream.rev_queue[q_len - 1 - consumed].is_ws_or_comment() {
        consumed += 1;
    }
    if consumed >= q_len {
        return None;
    }

    let mut raw = String::new();
    let first = &stream.rev_queue[q_len - 1 - consumed];
    let mut end_rel = first.rel_start().saturating_add(first.src_len());

    match first {
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } => {
            if !collect_plain_opname_node(n, &mut raw) {
                return None;
            }
            consumed += 1;
        }
        other => {
            let tok = other.as_token()?;
            match tok.kind() {
                TokenKind::OpenBrace => {
                    consumed += 1;
                    let mut depth = 1usize;
                    while depth > 0 {
                        if consumed >= q_len {
                            return None;
                        }
                        let sub = &stream.rev_queue[q_len - 1 - consumed];
                        end_rel = end_rel.max(sub.rel_start().saturating_add(sub.src_len()));
                        consumed += 1;
                        match sub {
                            StreamItem::Cst {
                                elem: CstElement::Node(n),
                                ..
                            } => {
                                if !collect_plain_opname_node(n, &mut raw) {
                                    return None;
                                }
                            }
                            _ => {
                                let t = sub.as_token()?;
                                match t.kind() {
                                    TokenKind::OpenBrace => depth += 1,
                                    TokenKind::CloseBrace => depth -= 1,
                                    TokenKind::Comment => {}
                                    TokenKind::Whitespace => raw.push(' '),
                                    TokenKind::CharTok => raw.push_str(t.as_str()),
                                    _ => return None,
                                }
                            }
                        }
                    }
                }
                TokenKind::CharTok => {
                    raw.push_str(tok.as_str());
                    consumed += 1;
                }
                _ => return None,
            }
        }
    }

    let trimmed = crate::unit_util::trim_spaces(&raw);
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '*' | ' '))
    {
        return None;
    }

    let mapped: String = trimmed
        .chars()
        .map(|c| match c {
            '-' => '\u{2212}',
            '*' => '\u{2217}',
            other => other,
        })
        .collect();

    for _ in 0..consumed {
        let _ = stream.next();
    }
    Some((mapped, end_rel))
}

pub(super) fn read_raw_arg_text(
    stream: &mut TokenStream,
    fallback_end: u32,
) -> Option<(String, u32)> {
    stream.skip_ws_and_comments();
    let it = stream.next()?;
    let end_rel = it
        .rel_start()
        .saturating_add(it.src_len())
        .max(fallback_end);
    match it {
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } => {
            if n.kind == NodeKind::BraceScope && n.children.len() >= 2 {
                let mut s = String::new();
                for c in &n.children[1..n.children.len() - 1] {
                    match c {
                        CstElement::Token(t) => s.push_str(t.as_str()),
                        CstElement::Node(sub) => s.push_str(&sub.reconstruct_text()),
                    }
                }
                Some((s, end_rel))
            } else {
                Some((n.reconstruct_text(), end_rel))
            }
        }
        StreamItem::Cst {
            elem: CstElement::Token(tok),
            ..
        }
        | StreamItem::Expanded { tok, .. } => match tok.kind() {
            TokenKind::CloseBrace => None,
            TokenKind::OpenBrace => {
                let mut out = String::new();
                let mut depth = 1usize;
                let mut cur_end = end_rel;
                let mut prev_ctrl = false;
                while let Some(sub_it) = stream.next() {
                    cur_end = cur_end.max(sub_it.rel_start().saturating_add(sub_it.src_len()));
                    match sub_it {
                        StreamItem::Cst {
                            elem: CstElement::Node(n),
                            ..
                        } => {
                            let piece = n.reconstruct_text();
                            if prev_ctrl
                                && piece
                                    .as_bytes()
                                    .first()
                                    .is_some_and(u8::is_ascii_alphabetic)
                            {
                                out.push(' ');
                            }
                            prev_ctrl = false;
                            out.push_str(&piece);
                        }
                        StreamItem::Cst {
                            elem: CstElement::Token(t),
                            ..
                        }
                        | StreamItem::Expanded { tok: t, .. } => {
                            if t.kind() == TokenKind::Comment {
                                let raw_c = t.as_str();
                                let mut ci = 0usize;
                                while ci < raw_c.len() {
                                    let ch = raw_c[ci..].chars().next().unwrap();
                                    let next_ci = ci + ch.len_utf8();
                                    match ch {
                                        '\\' => {
                                            if let Some(esc) = raw_c[next_ci..].chars().next() {
                                                out.push('\\');
                                                out.push(esc);
                                                ci = next_ci + esc.len_utf8();
                                                prev_ctrl = false;
                                                continue;
                                            }
                                        }
                                        '{' => depth += 1,
                                        '}' => {
                                            depth -= 1;
                                            if depth == 0 {
                                                let rem = &raw_c[next_ci..];
                                                if !rem.is_empty() {
                                                    let rem_toks = lex_tokens(rem);
                                                    stream.push_expanded_tokens(
                                                        &rem_toks, cur_end, 0,
                                                    );
                                                }
                                                return Some((out, cur_end));
                                            }
                                        }
                                        _ => {}
                                    }
                                    out.push(ch);
                                    prev_ctrl = false;
                                    ci = next_ci;
                                }
                                continue;
                            }
                            match t.kind() {
                                TokenKind::OpenBrace => depth += 1,
                                TokenKind::CloseBrace => {
                                    depth -= 1;
                                    if depth == 0 {
                                        return Some((out, cur_end));
                                    }
                                }
                                _ => {}
                            }
                            if prev_ctrl
                                && t.as_str()
                                    .as_bytes()
                                    .first()
                                    .is_some_and(u8::is_ascii_alphabetic)
                            {
                                out.push(' ');
                            }
                            prev_ctrl = t.kind() == TokenKind::ControlWord;
                            out.push_str(t.as_str());
                        }
                    }
                }
                None
            }
            _ => Some((tok.as_str().to_owned(), end_rel)),
        },
    }
}

pub(super) fn read_raw_arg_text_checked(
    stream: &mut TokenStream,
    fallback_end: u32,
    caller_cs: &str,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<(String, u32)> {
    stream.skip_ws_and_comments();
    let Some(peek) = stream.peek() else {
        if ctx.is_strict() {
            ctx.strict_err_at(
                "MissingArgFor",
                format!("Missing argument for {caller_cs}"),
                stream.err_offset(ctx),
            );
        } else {
            ctx.issue(
                "missing-arg",
                format!("Missing argument for {caller_cs}"),
                fallback_end,
                0,
            );
        }
        return None;
    };
    let starts_with_open_brace = peek
        .as_token()
        .is_some_and(|t| t.kind() == TokenKind::OpenBrace);
    let starts_with_close_brace = peek
        .as_token()
        .is_some_and(|t| t.kind() == TokenKind::CloseBrace);
    if starts_with_close_brace {
        let close = stream.next().unwrap();
        if ctx.is_strict() {
            ctx.strict_err_at(
                "ExtraCloseMissingOpen",
                "Extra close brace or missing open brace",
                close.abs_end(ctx.scope_abs_base) as usize,
            );
        } else {
            ctx.issue(
                "missing-arg",
                format!("Missing argument for {caller_cs}"),
                fallback_end,
                0,
            );
        }
        return None;
    }
    let res = read_raw_arg_text(stream, fallback_end);
    if res.is_none() && starts_with_open_brace {
        if ctx.is_strict() {
            let off = ctx
                .strict
                .as_ref()
                .map_or(stream.last_abs_end as usize, |s| {
                    s.fallback_err_offset.unwrap_or(s.source_len)
                });
            ctx.strict_err_at("MissingCloseBrace", "Missing close brace", off);
        } else {
            ctx.issue("unclosed-brace", "Missing close brace", fallback_end, 0);
        }
    }
    res
}

pub(super) fn read_optional_bracket_tokens(
    stream: &mut TokenStream,
) -> Option<(Vec<CstToken>, u32)> {
    let (s, end_rel) = read_optional_bracket_text(stream, 0)?;
    Some((lex_tokens(&s), end_rel))
}

pub(super) fn read_braced_or_single_tokens(
    stream: &mut TokenStream,
    fallback_end: u32,
) -> Option<(Vec<CstToken>, u32)> {
    stream.skip_ws_and_comments();
    let it = stream.next()?;
    let end_rel = it
        .rel_start()
        .saturating_add(it.src_len())
        .max(fallback_end);
    match it {
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } => {
            let mut toks = Vec::new();
            if n.kind == NodeKind::BraceScope && n.children.len() >= 2 {
                flatten_elements_to_tokens(&n.children[1..n.children.len() - 1], &mut toks);
            } else {
                flatten_elements_to_tokens(&n.children, &mut toks);
            }
            Some((toks, end_rel))
        }
        StreamItem::Cst {
            elem: CstElement::Token(tok),
            ..
        }
        | StreamItem::Expanded { tok, .. } => match tok.kind() {
            TokenKind::CloseBrace => None,
            TokenKind::OpenBrace => {
                let mut out = Vec::new();
                let mut depth = 1usize;
                let mut cur_end = end_rel;
                while let Some(sub_it) = stream.next() {
                    cur_end = cur_end.max(sub_it.rel_start().saturating_add(sub_it.src_len()));
                    match sub_it {
                        StreamItem::Cst {
                            elem: CstElement::Node(n),
                            ..
                        } => flatten_elements_to_tokens(&n.children, &mut out),
                        StreamItem::Cst {
                            elem: CstElement::Token(t),
                            ..
                        }
                        | StreamItem::Expanded { tok: t, .. } => {
                            match t.kind() {
                                TokenKind::OpenBrace => depth += 1,
                                TokenKind::CloseBrace => {
                                    depth -= 1;
                                    if depth == 0 {
                                        return Some((out, cur_end));
                                    }
                                }
                                _ => {}
                            }
                            out.push(t);
                        }
                    }
                }
                None
            }
            _ => Some((vec![tok], end_rel)),
        },
    }
}

pub(super) fn substitute_macro_tokens(
    template: &[CstToken],
    args: &[Vec<CstToken>],
) -> Option<Vec<CstToken>> {
    let mut fixed: [Vec<CstToken>; 9] = Default::default();
    for (i, a) in args.iter().take(9).enumerate() {
        fixed[i] = a.clone();
    }
    substitute_macro_params_bounded(
        template,
        &fixed,
        super::MAX_SUBST_TOKENS,
        super::MAX_SUBST_BYTES,
    )
    .map(|(t, _)| t)
}

pub(super) fn substitute_macro_tokens_strict(
    template: &[CstToken],
    args: &[Vec<CstToken>],
    ctx: &mut LowerCtx<'_, '_>,
    err_off: usize,
) -> Option<Vec<CstToken>> {
    let mut out: Vec<CstToken> = Vec::with_capacity(template.len());
    let mut bytes = 0usize;
    let mut i = 0usize;
    while i < template.len() {
        if template[i].kind() == TokenKind::HashMark {
            let Some(next) = template.get(i + 1) else {
                ctx.strict_err_at(
                    "IllegalMacroParam",
                    "Illegal macro parameter reference",
                    err_off,
                );
                return None;
            };
            if next.kind() == TokenKind::HashMark {
                bytes = bytes.saturating_add(next.as_str().len());
                if !ctx.check_buffer_len(bytes, err_off) {
                    return None;
                }
                out.push(next.clone());
                i += 2;
                continue;
            }
            if next.kind() == TokenKind::CharTok
                && next.as_str().len() == 1
                && let Some(d) = next.as_str().chars().next().and_then(|c| c.to_digit(10))
                && (1..=9).contains(&d)
                && (d as usize) <= args.len()
            {
                let rep = &args[(d - 1) as usize];
                for rt in rep {
                    bytes = bytes.saturating_add(rt.as_str().len());
                }
                if !ctx.check_buffer_len(bytes, err_off) {
                    return None;
                }
                out.extend_from_slice(rep);
                i += 2;
                continue;
            }
            ctx.strict_err_at(
                "IllegalMacroParam",
                "Illegal macro parameter reference",
                err_off,
            );
            return None;
        }
        bytes = bytes.saturating_add(template[i].as_str().len());
        if !ctx.check_buffer_len(bytes, err_off) {
            return None;
        }
        out.push(template[i].clone());
        i += 1;
    }
    Some(out)
}

#[path = "extra_pkgs.rs"]
pub(super) mod extra_pkgs;
