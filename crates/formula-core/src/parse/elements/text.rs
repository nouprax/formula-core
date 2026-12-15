//! Text-mode (`\text`, `\mbox`, `\hbox`, `\textrm`..`\texttt`, `\emph`, `\parbox`, `textmacros`,
//! `text-base`, `textcomp`, `text-textcomp`, `text-bboldx`), `\verb[*]` (`OpaqueScanRule::VerbDelimiter`),
//! and `unicode` (`\unicode`, `\U`, `\char`) elements (`ElementId` `300..700`).

use std::sync::Arc;

use crate::parse::element::{
    ARG_BRACE_DELIMITER_DIAG, BarrierMask, DyckContribution, ElementAlgebra, ElementDispatch,
    ElementDoc, ElementId, ElementLspHooks, ElementRole, ElementSpec, LexMode, ModeMask, RoleTag,
    SemTokClass, TriggerPattern, TriggerSite, build_text_mode_sym, stacked_element,
};
use crate::parse::host::{
    DelimiterDiagnostics, DyckSummary, Host, HostOpaqueRule, HostSpliceFrame, ScopeStyle, StopCond,
    StopOutcome, SubBufferCloser,
};
use crate::parse::notice::{ErrorId, RelSpan};
use crate::parse::symbol::GroupOpenTag;
use crate::parse::{LexAtomKind, tokenize_virtual_atoms};
use crate::semantic::{
    FontChoice, MathLevel, SemAtomClass, SemanticItem, SemanticKind, SemanticNode, VertAnchor,
};
use crate::symbols::Kind as SymKind;
use crate::variants::Variant;

use super::{
    DYCK_TEXT_DOLLAR, DYCK_TEXT_PAREN, PKG_BASE, PKG_TEXT_BASE, PKG_TEXT_BBOLDX, PKG_TEXT_TEXTCOMP,
    PKG_TEXTCOMP, PKG_TEXTMACROS, PKG_UNICODE, PKG_VERB, SLOT_ARG_0, SLOT_OPT_0, SLOT_OPT_1,
    expand_leading_macros_for_arg, read_braced_dimen_checked, read_raw_arg_text_checked,
    read_raw_opt_bracket_checked, rebind_child, refs_tags,
};

const ID_TEXT: ElementId = ElementId(300);
const ID_MBOX: ElementId = ElementId(301);
const ID_HBOX: ElementId = ElementId(302);
const ID_TEXTRM: ElementId = ElementId(303);
const ID_TEXTNORMAL: ElementId = ElementId(304);
const ID_TEXTUP: ElementId = ElementId(305);
const ID_TEXTIT: ElementId = ElementId(306);
const ID_TEXTBF: ElementId = ElementId(307);
const ID_TEXTSF: ElementId = ElementId(308);
const ID_TEXTTT: ElementId = ElementId(309);
const ID_EMPH: ElementId = ElementId(310);
const ID_PARBOX: ElementId = ElementId(311);

const ID_TEXT_DOLLAR: ElementId = ElementId(312);
const ID_TEXT_LPAREN_MATH: ElementId = ElementId(313);
const ID_TEXT_LINEBREAK: ElementId = ElementId(314);
const ID_TEXT_TILDE_SPACE: ElementId = ElementId(315);
const ID_TEXT_SUPER_ERR: ElementId = ElementId(316);
const ID_TEXT_SUB_ERR: ElementId = ElementId(317);
const ID_TEXT_AMP_ERR: ElementId = ElementId(318);
const ID_TEXT_HASH_ERR: ElementId = ElementId(319);
const ID_TEXT_QUOTE_BACKTICK: ElementId = ElementId(320);
const ID_TEXT_QUOTE_APOS: ElementId = ElementId(321);
const ID_TEXT_DASH: ElementId = ElementId(322);
const ID_TEXT_COMMENT_CHAR: ElementId = ElementId(323);

const ID_TEXT_ACCENT_ACUTE: ElementId = ElementId(325);
const ID_TEXT_ACCENT_GRAVE: ElementId = ElementId(326);
const ID_TEXT_ACCENT_CIRC: ElementId = ElementId(327);
const ID_TEXT_ACCENT_UML: ElementId = ElementId(328);
const ID_TEXT_ACCENT_TILDE: ElementId = ElementId(329);
const ID_TEXT_ACCENT_BAR: ElementId = ElementId(330);
const ID_TEXT_ACCENT_DOT: ElementId = ElementId(331);
const ID_TEXT_ACCENT_BREVE: ElementId = ElementId(332);
const ID_TEXT_ACCENT_CHECK: ElementId = ElementId(333);
const ID_TEXT_ACCENT_HUNG: ElementId = ElementId(334);

const ID_VERB: ElementId = ElementId(340);
const ID_UNICODE: ElementId = ElementId(341);
const ID_RAW_U: ElementId = ElementId(342);
const ID_CHAR: ElementId = ElementId(343);

const ID_TEXTBB: ElementId = ElementId(345);
const ID_TEXTBFBB: ElementId = ElementId(346);
const ID_MATH_RPAREN_CLOSER: ElementId = ElementId(348);

const BASE_ID_TEXTCOMP_MATH: u16 = 360; // 360..477 (117 items)
const BASE_ID_TEXTCOMP_TEXT: u16 = 480; // 480..597 (117 items)
const BASE_ID_TEXT_BBOLDX_SYMS: u16 = 600; // 600..688 (88 items)

// ============================================================================
// 1. Streaming `LexMode::Text` Argument & Base `internalMath` Parsers
// ============================================================================

fn on_missing_text_arg_brace(host: &mut Host<'_, '_>, _expected: GroupOpenTag, at: RelSpan) {
    host.emit_strict_error(
        ErrorId::MISSING_CLOSE_BRACE,
        "Missing close brace",
        at,
        host.last_rel_end(),
    );
}

const TEXT_ARG_BRACE_DIAG: DelimiterDiagnostics = DelimiterDiagnostics {
    on_missing_closer: on_missing_text_arg_brace,
    on_stray_close_brace: ARG_BRACE_DELIMITER_DIAG.on_stray_close_brace,
    on_named_mismatch: None,
};

fn on_inline_math_missing_closer(host: &mut Host<'_, '_>, _expected: GroupOpenTag, at: RelSpan) {
    host.emit_strict_error(
        ErrorId::MATH_NOT_TERMINATED,
        "Math mode is not properly terminated",
        at,
        host.last_rel_end(),
    );
}

fn on_inline_math_stray_close_in_plain_brace(
    host: &mut Host<'_, '_>,
    _expected: GroupOpenTag,
    span: RelSpan,
) {
    host.emit_strict_error(
        ErrorId::EXTRA_CLOSE_MISSING_OPEN,
        "Extra close brace or missing open brace",
        span,
        span.end(),
    );
}

const INLINE_MATH_OUTER_DIAG: DelimiterDiagnostics = DelimiterDiagnostics {
    on_missing_closer: on_inline_math_missing_closer,
    on_stray_close_brace: on_inline_math_missing_closer,
    on_named_mismatch: None,
};

const INLINE_MATH_PLAIN_BRACE_DIAG: DelimiterDiagnostics = DelimiterDiagnostics {
    on_missing_closer: on_inline_math_missing_closer,
    on_stray_close_brace: on_inline_math_stray_close_in_plain_brace,
    on_named_mismatch: None,
};

fn wrap_inline_math_items(math_items: Vec<SemanticItem>, tot_sp: RelSpan) -> SemanticItem {
    let mut row_items = Vec::with_capacity(math_items.len() + 1);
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
    for it in math_items {
        row_items.push(rebind_child(it, tot_sp.rel_start));
    }
    SemanticItem {
        rel_src_start: tot_sp.rel_start,
        src_len: tot_sp.len,
        node: Arc::new(SemanticNode::new(
            tot_sp.len,
            SemanticKind::Row {
                items: row_items.into(),
                is_brace_scope: true,
                edit_zone: false,
            },
        )),
    }
}

async fn run_streaming_inline_math(
    host: &mut Host<'_, '_>,
    elem_id: ElementId,
    is_paren: bool,
    in_plain_brace: bool,
) -> Option<SemanticItem> {
    let custom_tag = if is_paren {
        DYCK_TEXT_PAREN
    } else {
        DYCK_TEXT_DOLLAR
    };
    let stop_at_outer_brace = !in_plain_brace;
    let closer = if is_paren {
        SubBufferCloser::ControlToken {
            raw_cs_text: "\\)",
            stop_at_outer_brace,
        }
    } else {
        SubBufferCloser::Dollar {
            stop_at_outer_brace,
        }
    };
    let h_pushed = host.push_sub_buffer_horizon(closer);

    let marker = host.open_isolating_node(elem_id, RoleTag::ROOT, LexMode::Text);
    let open_sp = if is_paren {
        host.eat_atom_with_dyck(
            RoleTag::OPEN,
            SemTokClass::BuiltinCommand,
            DyckSummary::open(GroupOpenTag::Custom(custom_tag)),
        )
    } else {
        host.eat_single_char_atom_with_dyck(
            RoleTag::OPEN,
            SemTokClass::Delimiter,
            DyckSummary::open(GroupOpenTag::Custom(custom_tag)),
        )
    };

    let math_style = ScopeStyle {
        in_text: false,
        math_level: MathLevel::Inline,
        cramped: false,
        font: FontChoice::DefaultMath,
        bold_mode: false,
        ..host.active_style()
    };
    let stop = if in_plain_brace {
        StopCond::ClosingTag {
            tag: GroupOpenTag::Custom(custom_tag),
            diag: INLINE_MATH_PLAIN_BRACE_DIAG,
        }
    } else {
        StopCond::ClosingTagLeaveBrace {
            tag: GroupOpenTag::Custom(custom_tag),
            diag: INLINE_MATH_OUTER_DIAG,
        }
    };

    let prev_mode = host.enter_scoped_group(math_style, LexMode::Math, true, false);
    let outcome = host.continue_group_until(stop).await;
    let math_items = host.exit_scoped_group(prev_mode, true);
    host.pop_sub_buffer_horizon(h_pushed);

    if host.strict_errored() && !host.is_full_sink() {
        host.close_container_node(marker, None);
        return None;
    }

    let end_rel = match outcome {
        StopOutcome::Closed(c_sp) => c_sp.end(),
        StopOutcome::UnclosedRecovered { at_rel, .. } => at_rel.max(open_sp.end()),
        _ => host.last_rel_end().max(open_sp.end()),
    };
    let tot_sp = RelSpan::new(open_sp.rel_start, end_rel.saturating_sub(open_sp.rel_start));
    let item = wrap_inline_math_items(math_items, tot_sp);
    host.close_container_node(marker, Some(&item.node));
    Some(item)
}

fn push_base_plain_char(
    host: &mut Host<'_, '_>,
    ch: char,
    text_font: FontChoice,
    sp: RelSpan,
    prev_was_space: &mut bool,
) {
    if ch == '\u{00A0}' {
        let item = (host.registry().hooks.build_word_space)(false, sp);
        host.push_item(item);
        *prev_was_space = false;
    } else if matches!(ch, ' ' | '\t' | '\r' | '\n') {
        if !*prev_was_space {
            let item = (host.registry().hooks.build_word_space)(true, sp);
            host.push_item(item);
            *prev_was_space = true;
        }
    } else {
        host.push_item(build_text_mode_sym(ch, text_font, sp));
        *prev_was_space = false;
    }
}

/// Streams base `internalMath` (`!host.is_pkg_active(PKG_TEXTMACROS)`) directly on the live
/// `CoreCursor` in `LexMode::Text` in strict $O(N)$ time with real UTF-8 source spans
/// (`Claude #4915252082`): interprets `$...$`, `\(...\)`, `\ref{...}`, `\eqref{...}`, `\U{hex}`,
/// `~`, silent `{...}` grouping, and escaped `\$`, `\{`, `\}`, `\\`, while treating all other
/// tokens as literal plain text.
async fn stream_base_text_items_on_cursor(
    host: &mut Host<'_, '_>,
    text_font: FontChoice,
    outer_open_brace: Option<(RelSpan, bool)>,
    single_token_only: bool,
) -> Option<RelSpan> {
    let mut brace_depth = 0u32;
    let mut prev_was_space = false;
    let mut prev_was_cw = false;

    while let Some((kind, span, raw_txt)) = host
        .peek_raw_atom(0)
        .map(|p| (p.kind, p.span, p.text.to_owned()))
    {
        match kind {
            LexAtomKind::Comment => {
                let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
                prev_was_cw = false;
                continue;
            }
            LexAtomKind::Whitespace => {
                let mut ws_sp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                prev_was_cw = false;
                if !single_token_only {
                    loop {
                        if host
                            .peek_raw_atom(0)
                            .is_some_and(|p| p.kind == LexAtomKind::Comment)
                        {
                            let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
                            continue;
                        }
                        if host
                            .peek_raw_atom(0)
                            .is_some_and(|p| p.kind == LexAtomKind::Whitespace)
                        {
                            let next_sp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                            ws_sp = ws_sp.cover(next_sp);
                        } else {
                            break;
                        }
                    }
                }
                if !prev_was_space {
                    let item = (host.registry().hooks.build_word_space)(true, ws_sp);
                    host.push_item(item);
                    prev_was_space = true;
                }
            }
            LexAtomKind::OpenBrace => {
                let _ = host.eat_raw_atom(RoleTag::OPEN, SemTokClass::Delimiter);
                brace_depth += 1;
                prev_was_space = false;
                prev_was_cw = false;
                continue;
            }
            LexAtomKind::CloseBrace => {
                if brace_depth > 0 {
                    let _ = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                    brace_depth -= 1;
                    prev_was_space = false;
                    prev_was_cw = false;
                    if single_token_only && brace_depth == 0 {
                        return None;
                    }
                    continue;
                }
                if let Some((_, open_from_source)) = outer_open_brace
                    && (!open_from_source || !host.in_splice())
                {
                    let close_sp = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                    return Some(close_sp);
                }
                let _ = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                prev_was_space = false;
                prev_was_cw = false;
            }
            LexAtomKind::TildeSpace => {
                let sp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::BuiltinCommand);
                let item = (host.registry().hooks.build_word_space)(false, sp);
                host.push_item(item);
                prev_was_space = false;
                prev_was_cw = false;
            }
            LexAtomKind::DollarMark | LexAtomKind::DoubleDollar => {
                prev_was_space = false;
                prev_was_cw = false;
                if let Some(math_item) =
                    run_streaming_inline_math(host, ID_TEXT_DOLLAR, false, false).await
                {
                    host.push_item(math_item);
                } else if host.strict_errored() && !host.is_full_sink() {
                    return None;
                }
            }
            LexAtomKind::ControlChar => {
                prev_was_cw = false;
                match raw_txt.as_str() {
                    "\\(" => {
                        prev_was_space = false;
                        if let Some(math_item) =
                            run_streaming_inline_math(host, ID_TEXT_LPAREN_MATH, true, false).await
                        {
                            host.push_item(math_item);
                        } else if host.strict_errored() && !host.is_full_sink() {
                            return None;
                        }
                    }
                    "\\$" | "\\{" | "\\}" | "\\\\" => {
                        let sp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::BuiltinCommand);
                        let ch = raw_txt.as_bytes()[1] as char;
                        host.push_item(build_text_mode_sym(ch, text_font, sp));
                        prev_was_space = false;
                    }
                    _ => {
                        let sp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                        let exact = sp.len as usize == raw_txt.len() && sp.len >= 2;
                        let sp_slash = if exact {
                            RelSpan::new(sp.rel_start, 1)
                        } else {
                            sp
                        };
                        host.push_item(build_text_mode_sym('\\', text_font, sp_slash));
                        if let Some(ch) = raw_txt.strip_prefix('\\').and_then(|s| s.chars().next())
                        {
                            let norm = if matches!(ch, '\n' | '\r' | '\t') {
                                ' '
                            } else {
                                ch
                            };
                            let sp_ch = if exact {
                                RelSpan::new(sp.rel_start + 1, sp.len - 1)
                            } else {
                                sp
                            };
                            host.push_item(build_text_mode_sym(norm, text_font, sp_ch));
                        }
                        prev_was_space = false;
                    }
                }
            }
            LexAtomKind::ControlWord => {
                let cs_name = raw_txt.strip_prefix('\\').unwrap_or(&raw_txt);
                if matches!(cs_name, "ref" | "eqref") {
                    let mut look = 1usize;
                    while host
                        .peek_raw_atom(look)
                        .is_some_and(|np| np.kind.is_trivia())
                    {
                        look += 1;
                    }
                    let has_brace_arg = host
                        .peek_raw_atom(look)
                        .is_some_and(|np| np.kind == LexAtomKind::OpenBrace);
                    if has_brace_arg {
                        prev_was_space = false;
                        prev_was_cw = false;
                        let math_style = ScopeStyle {
                            in_text: false,
                            math_level: MathLevel::Inline,
                            cramped: false,
                            font: FontChoice::DefaultMath,
                            bold_mode: false,
                            ..host.active_style()
                        };
                        let prev_m =
                            host.enter_scoped_group(math_style, LexMode::Math, true, false);
                        let _ = host.step_single_item().await;
                        let ref_items = host.exit_scoped_group(prev_m, true);
                        if host.strict_errored() && !host.is_full_sink() {
                            return None;
                        }
                        let end_rel = host.last_rel_end().max(span.end());
                        let tot_sp =
                            RelSpan::new(span.rel_start, end_rel.saturating_sub(span.rel_start));
                        host.push_item(wrap_inline_math_items(ref_items, tot_sp));
                        if single_token_only && brace_depth == 0 {
                            return None;
                        }
                        continue;
                    }
                }

                if cs_name == "U" {
                    let u_sp = host.eat_raw_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
                    let mut u_tot = u_sp;
                    while host.peek_raw_atom(0).is_some_and(|np| np.kind.is_trivia()) {
                        let s = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Plain);
                        u_tot = u_tot.cover(s);
                    }
                    let parsed_u: Option<char> = match host
                        .peek_raw_atom(0)
                        .map(|np| (np.kind, np.text.to_owned()))
                    {
                        Some((LexAtomKind::OpenBrace, _)) => {
                            let open_s = host.eat_raw_atom(RoleTag::OPEN, SemTokClass::Delimiter);
                            u_tot = u_tot.cover(open_s);
                            let mut hex_buf = String::new();
                            let mut closed_u = false;
                            while let Some(hp) = host.peek_raw_atom(0) {
                                if hp.kind == LexAtomKind::CloseBrace {
                                    let close_s =
                                        host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                                    u_tot = u_tot.cover(close_s);
                                    closed_u = true;
                                    break;
                                }
                                if hp.kind == LexAtomKind::OpenBrace || hex_buf.len() > 16 {
                                    break;
                                }
                                hex_buf.push_str(hp.text);
                                let hs = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
                                u_tot = u_tot.cover(hs);
                            }
                            let hex = hex_buf.trim();
                            if closed_u
                                && (1..=6).contains(&hex.len())
                                && hex.bytes().all(|b| b.is_ascii_hexdigit())
                            {
                                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                            } else {
                                None
                            }
                        }
                        Some((_, ref d_txt))
                            if d_txt.chars().next().is_some_and(|c| c.is_ascii_hexdigit()) =>
                        {
                            let c = d_txt.chars().next().unwrap();
                            let ds = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
                            u_tot = u_tot.cover(ds);
                            let mut c_buf = [0u8; 4];
                            let decoded = u32::from_str_radix(c.encode_utf8(&mut c_buf), 16)
                                .ok()
                                .and_then(char::from_u32);
                            for rem_c in d_txt[c.len_utf8()..].chars() {
                                push_base_plain_char(
                                    host,
                                    rem_c,
                                    text_font,
                                    ds,
                                    &mut prev_was_space,
                                );
                            }
                            decoded
                        }
                        _ => None,
                    };
                    let Some(uch) = parsed_u else {
                        let err_sp = outer_open_brace.map_or(u_tot, |(osp, _)| osp.cover(u_tot));
                        host.emit_strict_error(
                            ErrorId::BAD_RAW_UNICODE,
                            "Argument to \\U must a hexadecimal number with 1 to 6 digits",
                            err_sp,
                            host.last_rel_end(),
                        );
                        return None;
                    };
                    push_base_plain_char(host, uch, text_font, u_tot, &mut prev_was_space);
                    prev_was_cw = false;
                } else if cs_name.starts_with('U') && cs_name.len() >= 2 {
                    let sp = host.eat_raw_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
                    let hex_b = cs_name.as_bytes()[1];
                    if !hex_b.is_ascii_hexdigit() {
                        let err_sp = outer_open_brace.map_or(sp, |(osp, _)| osp.cover(sp));
                        host.emit_strict_error(
                            ErrorId::BAD_RAW_UNICODE,
                            "Argument to \\U must a hexadecimal number with 1 to 6 digits",
                            err_sp,
                            host.last_rel_end(),
                        );
                        return None;
                    }
                    let c_str = &cs_name[1..2];
                    let uch = u32::from_str_radix(c_str, 16)
                        .ok()
                        .and_then(char::from_u32)
                        .unwrap_or('\u{FFFD}');
                    let exact = sp.len as usize == raw_txt.len();
                    let u_sp = if exact {
                        RelSpan::new(sp.rel_start, 3)
                    } else {
                        sp
                    };
                    push_base_plain_char(host, uch, text_font, u_sp, &mut prev_was_space);
                    for (off, ch) in cs_name[2..].char_indices() {
                        let ch_sp = if exact {
                            RelSpan::new(sp.rel_start + 3 + (off as u32), ch.len_utf8() as u32)
                        } else {
                            sp
                        };
                        push_base_plain_char(host, ch, text_font, ch_sp, &mut prev_was_space);
                    }
                    prev_was_cw = false;
                } else {
                    let sp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                    let exact = sp.len as usize == raw_txt.len();
                    for (off, ch) in raw_txt.char_indices() {
                        let ch_sp = if exact {
                            RelSpan::new(sp.rel_start + (off as u32), ch.len_utf8() as u32)
                        } else {
                            sp
                        };
                        host.push_item(build_text_mode_sym(ch, text_font, ch_sp));
                    }
                    prev_was_space = false;
                    prev_was_cw = true;
                }
            }
            _ => {
                let sp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                if prev_was_cw
                    && !host.in_splice()
                    && sp.len == 0
                    && raw_txt
                        .bytes()
                        .next()
                        .is_some_and(|b| b.is_ascii_alphabetic())
                    && !prev_was_space
                {
                    let ws_it = (host.registry().hooks.build_word_space)(true, sp);
                    host.push_item(ws_it);
                    prev_was_space = true;
                }
                let exact = sp.len as usize == raw_txt.len();
                for (off, ch) in raw_txt.char_indices() {
                    let ch_sp = if exact {
                        RelSpan::new(sp.rel_start + (off as u32), ch.len_utf8() as u32)
                    } else {
                        sp
                    };
                    push_base_plain_char(host, ch, text_font, ch_sp, &mut prev_was_space);
                }
                prev_was_cw = false;
            }
        }

        if single_token_only && brace_depth == 0 {
            return None;
        }
    }

    if let Some((open_sp, _)) = outer_open_brace {
        on_missing_text_arg_brace(host, GroupOpenTag::Brace, open_sp);
    } else if brace_depth > 0 {
        on_missing_text_arg_brace(
            host,
            GroupOpenTag::Brace,
            RelSpan::new(host.last_rel_end(), 0),
        );
    }
    None
}

/// Streams a text argument (`{...}` or single token) directly on `CoreCursor` in `LexMode::Text`
/// for BOTH `PKG_TEXTMACROS` and base `!PKG_TEXTMACROS` (`0` raw-string re-lexing, `0` `push_splice`,
/// bounded sub-parser buffer horizon, and real UTF-8 source spans, `Claude #4912511921`,
/// `#4915252082`, `#4915252103`), returning `(item, was_braced, arg_end_rel)`.
async fn parse_text_field_streaming(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    text_font: FontChoice,
    _role: RoleTag,
) -> Option<(SemanticItem, bool, u32)> {
    if !expand_leading_macros_for_arg(host).await {
        return None;
    }
    host.skip_trivia();
    let Some(peek) = host.peek_atom(0) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_ARG_FOR,
            format!("Missing argument for {caller_display}"),
            RelSpan::new(off, 0),
            off,
        );
        return None;
    };
    let peek_kind = peek.kind;
    let peek_sp = peek.span;
    if peek_kind == LexAtomKind::CloseBrace {
        let sp = host.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
        host.emit_strict_error(
            ErrorId::EXTRA_CLOSE_MISSING_OPEN,
            "Extra close brace or missing open brace",
            sp,
            sp.end(),
        );
        return None;
    }

    let text_style = ScopeStyle {
        in_text: true,
        font: text_font,
        bold_mode: false,
        ..host.active_style()
    };
    let use_textmacros = host.is_pkg_active(PKG_TEXTMACROS);

    if peek_kind == LexAtomKind::OpenBrace {
        let h_pushed = host.push_sub_buffer_horizon(SubBufferCloser::MatchingBrace);
        let open_from_source = !host.in_splice();
        let open_sp = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
        let prev_mode = host.enter_scoped_group(text_style, LexMode::Text, true, false);
        host.forbid_active_group_inner_splice_close();
        let end_rel = if use_textmacros {
            let outcome = host
                .continue_group_until(StopCond::ClosingTag {
                    tag: GroupOpenTag::Brace,
                    diag: TEXT_ARG_BRACE_DIAG,
                })
                .await;
            match outcome {
                StopOutcome::Closed(close_sp) => close_sp.end(),
                _ => host.last_rel_end().max(open_sp.end()),
            }
        } else {
            let closed_sp = stream_base_text_items_on_cursor(
                host,
                text_font,
                Some((open_sp, open_from_source)),
                false,
            )
            .await;
            match closed_sp {
                Some(close_sp) => close_sp.end(),
                None => host.last_rel_end().max(open_sp.end()),
            }
        };
        let mut sub_items = host.exit_scoped_group(prev_mode, true);
        host.pop_sub_buffer_horizon(h_pushed);
        if host.strict_errored() && !host.is_full_sink() {
            return None;
        }
        let arg_len = end_rel.saturating_sub(open_sp.rel_start);
        for it in &mut sub_items {
            it.rel_src_start = it.rel_src_start.saturating_sub(open_sp.rel_start);
            if it.rel_src_start.saturating_add(it.src_len) > arg_len {
                it.rel_src_start = 0;
                it.src_len = 0;
            }
        }
        let item = SemanticItem {
            rel_src_start: open_sp.rel_start,
            src_len: arg_len,
            node: Arc::new(SemanticNode::new(
                arg_len,
                SemanticKind::Row {
                    items: sub_items.into(),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            )),
        };
        return Some((item, true, end_rel));
    }

    // Unbraced single token in `LexMode::Text` (`\textit a`, `\textbf\x`, `\'e`, `\text a`):
    let prev_mode = host.enter_scoped_group(text_style, LexMode::Text, true, false);
    if use_textmacros {
        let _ = host.step_single_item().await;
    } else {
        let _ = stream_base_text_items_on_cursor(host, text_font, None, true).await;
    }
    let mut sub_items = host.exit_scoped_group(prev_mode, true);
    if host.strict_errored() && !host.is_full_sink() {
        return None;
    }
    let end_rel = host.last_rel_end().max(peek_sp.end());
    if sub_items.len() == 1 && use_textmacros {
        let single = sub_items.pop().unwrap();
        let e = (single.rel_src_start + single.src_len).max(end_rel);
        return Some((single, false, e));
    }
    let arg_len = end_rel.saturating_sub(peek_sp.rel_start);
    for it in &mut sub_items {
        it.rel_src_start = it.rel_src_start.saturating_sub(peek_sp.rel_start);
        if it.rel_src_start.saturating_add(it.src_len) > arg_len {
            it.rel_src_start = 0;
            it.src_len = 0;
        }
    }
    let item = SemanticItem {
        rel_src_start: peek_sp.rel_start,
        src_len: arg_len,
        node: Arc::new(SemanticNode::new(
            arg_len,
            SemanticKind::Row {
                items: sub_items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    };
    Some((item, false, end_rel))
}

/// Parses a math-mode text-box argument (`\text`, `\mbox`, `\hbox`, `\textrm`..`\texttt`, `\fbox`,
/// `\framebox`, `\makebox`, `\colorbox`, `\fcolorbox`), matching `lower_strict_text_arg_from_stream`.
pub(crate) async fn parse_math_text_arg(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    text_font: FontChoice,
    role: RoleTag,
    outer_rel_start: u32,
) -> Option<(SemanticItem, u32)> {
    let (item, was_braced, txt_end) =
        parse_text_field_streaming(host, caller_display, text_font, role).await?;
    let total_len = txt_end.saturating_sub(outer_rel_start);

    if host.is_pkg_active(PKG_TEXTMACROS) && was_braced {
        let shift = item.rel_src_start.saturating_sub(outer_rel_start);
        let shifted = match &item.node.kind {
            SemanticKind::Row { items, .. } => items
                .iter()
                .map(|it| {
                    let mut c = it.clone();
                    c.rel_src_start = c.rel_src_start.saturating_add(shift).min(total_len);
                    c.src_len = c.src_len.min(total_len.saturating_sub(c.rel_src_start));
                    c
                })
                .collect::<Vec<_>>(),
            _ => {
                let mut c = rebind_child(item, outer_rel_start);
                c.rel_src_start = c.rel_src_start.min(total_len);
                c.src_len = c.src_len.min(total_len.saturating_sub(c.rel_src_start));
                vec![c]
            }
        };
        return Some((
            SemanticItem {
                rel_src_start: 0,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: shifted.into(),
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            },
            txt_end,
        ));
    }

    // `!PKG_TEXTMACROS || !was_braced`: preserve real child source spans inside `inner_row`
    // while keeping `main`'s exact two-level `Row` shape (`Claude #4921446855`).
    let inner_rel = item
        .rel_src_start
        .saturating_sub(outer_rel_start)
        .min(total_len);
    let inner_len = item.src_len.min(total_len.saturating_sub(inner_rel));
    let mut lowered = match &item.node.kind {
        SemanticKind::Row { items, .. } => {
            let clamped_kids: Arc<[SemanticItem]> = if inner_len < item.src_len {
                items
                    .iter()
                    .map(|it| {
                        let mut c = it.clone();
                        if c.rel_src_start.saturating_add(c.src_len) > inner_len {
                            c.rel_src_start = 0;
                            c.src_len = 0;
                        }
                        c
                    })
                    .collect::<Vec<_>>()
                    .into()
            } else {
                items.clone()
            };
            SemanticItem {
                rel_src_start: inner_rel,
                src_len: inner_len,
                node: Arc::new(SemanticNode::new(
                    inner_len,
                    SemanticKind::Row {
                        items: clamped_kids,
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            }
        }
        _ => {
            let mut inner_sym = item;
            inner_sym.rel_src_start = 0;
            let sl = inner_sym.src_len.min(inner_len);
            inner_sym.src_len = sl;
            SemanticItem {
                rel_src_start: inner_rel,
                src_len: sl,
                node: Arc::new(SemanticNode::new(
                    sl,
                    SemanticKind::Row {
                        items: Arc::from([inner_sym]),
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            }
        }
    };
    if total_len > 0 {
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
    } else {
        lowered.rel_src_start = 0;
    }
    Some((lowered, txt_end))
}

/// Parses a single `{text}` argument for text accents (`\'`, `\"`, etc.).
pub(crate) async fn parse_text_argument(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    text_font: FontChoice,
    role: RoleTag,
) -> Option<SemanticItem> {
    let (item, _, _) = parse_text_field_streaming(host, caller_display, text_font, role).await?;
    Some(item)
}

/// Parses a raw string fragment in text mode (used by `\intertext`, `\tag`, `\newtagform`, and text columns)
/// via an isolated splice without charging `maxMacros` or outer `maxBuffer` (`Claude #4912511921`, `#4915252103`).
pub(crate) async fn parse_raw_str_in_text_mode(
    host: &mut Host<'_, '_>,
    raw_str: &str,
    text_font: FontChoice,
    span: RelSpan,
) -> Option<SemanticItem> {
    let errs_before = host.strict_error_count();
    let atoms = tokenize_virtual_atoms(raw_str, LexMode::Text, RelSpan::new(span.rel_start, 0));
    let text_style = ScopeStyle {
        in_text: true,
        font: text_font,
        bold_mode: false,
        ..host.active_style()
    };
    let use_textmacros = host.is_pkg_active(PKG_TEXTMACROS);
    let prev_mode = host.enter_scoped_group(text_style, LexMode::Text, true, false);
    let fence = host.enter_isolated_splice(atoms.into(), span);
    if use_textmacros {
        let _ = host.continue_group_until(StopCond::Eof).await;
    } else {
        let _ = stream_base_text_items_on_cursor(host, text_font, None, false).await;
    }
    host.unwind_isolated_splice(fence);
    let mut sub_items = host.exit_scoped_group(prev_mode, true);
    if host.strict_error_count() > errs_before && !host.is_full_sink() {
        return None;
    }
    for it in &mut sub_items {
        it.rel_src_start = 0;
        it.src_len = 0;
    }
    Some(SemanticItem {
        rel_src_start: span.rel_start,
        src_len: span.len,
        node: Arc::new(SemanticNode::new(
            span.len,
            SemanticKind::Row {
                items: sub_items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    })
}

// ============================================================================
// 2. Text-Box Commands (`\text`, `\mbox`, `\hbox`, `\textrm`..`\texttt`, `\emph`, `\parbox`)
// ============================================================================

fn text_box_font(id: ElementId, cur_font: FontChoice) -> FontChoice {
    match id {
        ID_TEXT | ID_MBOX | ID_HBOX => {
            if cur_font == FontChoice::DefaultMath {
                FontChoice::Roman
            } else {
                cur_font
            }
        }
        ID_TEXTRM | ID_TEXTNORMAL | ID_TEXTUP => FontChoice::Roman,
        ID_TEXTBF => FontChoice::Bold,
        ID_TEXTIT => FontChoice::Italic,
        ID_EMPH => {
            if cur_font == FontChoice::Italic {
                FontChoice::Roman
            } else {
                FontChoice::Italic
            }
        }
        ID_TEXTSF => FontChoice::Sans,
        ID_TEXTTT => FontChoice::Mono,
        _ => FontChoice::Roman,
    }
}

fn rebase_single_item_to_span(item: SemanticItem, start_rel: u32, total_len: u32) -> SemanticItem {
    let shift = item.rel_src_start.saturating_sub(start_rel);
    match &item.node.kind {
        SemanticKind::Row {
            items,
            is_brace_scope,
            edit_zone,
        } => {
            let shifted: Vec<SemanticItem> = items
                .iter()
                .map(|it| {
                    let mut c = it.clone();
                    c.rel_src_start = c.rel_src_start.saturating_add(shift).min(total_len);
                    c.src_len = c.src_len.min(total_len.saturating_sub(c.rel_src_start));
                    c
                })
                .collect();
            SemanticItem {
                rel_src_start: start_rel,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::Row {
                        items: shifted.into(),
                        is_brace_scope: *is_brace_scope,
                        edit_zone: *edit_zone,
                    },
                )),
            }
        }
        other_kind => SemanticItem {
            rel_src_start: start_rel,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(total_len, other_kind.clone())),
        },
    }
}

async fn eval_text_box(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_TEXT);
    let cs_display = site.display_name(spec, host);
    let cur_mode = host.lex_mode();
    let target_font = text_box_font(site.elem_id, host.active_style().font);

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, cur_mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    // Inside `LexMode::Text`, `\textbf`, `\textit`, `\emph`, `\textrm`..`\texttt`, `\text`
    // return `read_field_arg_named` directly (single `Row { is_brace_scope: true }` or single `Sym`).
    if cur_mode == LexMode::Text && !matches!(site.elem_id, ID_MBOX | ID_HBOX) {
        let Some((arg, _, end_rel)) =
            parse_text_field_streaming(host, &cs_display, target_font, RoleTag::ARG_0).await
        else {
            host.close_node(marker, None);
            return None;
        };
        let total_len = end_rel.max(cmd_sp.end()).saturating_sub(cmd_sp.rel_start);
        let item = rebase_single_item_to_span(arg, cmd_sp.rel_start, total_len);
        host.close_node(marker, Some(&item.node));
        return Some(item);
    }

    // In `LexMode::Math` (or `\mbox` / `\hbox`), wrap `[body_item]` in an outer `Ord` subformula
    // `Row { items: [body_item], is_brace_scope: true, edit_zone: true }`.
    let Some((body_item, txt_end)) = parse_math_text_arg(
        host,
        &cs_display,
        target_font,
        RoleTag::ARG_0,
        cmd_sp.rel_start,
    )
    .await
    else {
        host.close_node(marker, None);
        return None;
    };
    let total_len = txt_end.max(cmd_sp.end()).saturating_sub(cmd_sp.rel_start);
    let out = SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([body_item]),
                is_brace_scope: true,
                edit_zone: true,
            },
        )),
    };
    host.close_node(marker, Some(&out.node));
    Some(out)
}

async fn eval_parbox(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_PARBOX, host);
    let marker = host.open_node(ID_PARBOX, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Ok(pos_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let mut anchor = VertAnchor::Axis;
    if let Some((pos_raw, pos_sp)) = pos_opt {
        let compact: String = pos_raw.chars().filter(|c| !c.is_whitespace()).collect();
        if let Some(bad_ch) = compact
            .chars()
            .find(|&c| !matches!(c, 't' | 'b' | 'm' | 'c'))
        {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::INVALID_ALIGN_CHAR,
                format!("Invalid alignment character: {bad_ch}"),
                pos_sp,
                off,
            );
            host.close_node(marker, None);
            return None;
        }
        if compact.chars().count() > 1 {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::TOO_MANY_ALIGN_CHARS,
                format!("Too many alignment characters: {pos_raw}"),
                pos_sp,
                off,
            );
            host.close_node(marker, None);
            return None;
        }
        match compact.as_str() {
            "t" => anchor = VertAnchor::Top,
            "b" => anchor = VertAnchor::Bot,
            _ => anchor = VertAnchor::Axis,
        }
    }

    let Some((width, _)) = read_braced_dimen_checked(host, &cs_display, RoleTag::ARG_0).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Some((mut body, was_braced, end_rel)) =
        parse_text_field_streaming(host, &cs_display, FontChoice::Roman, RoleTag::ARG_1).await
    else {
        host.close_node(marker, None);
        return None;
    };
    if !was_braced
        && let SemanticKind::Row { items, .. } = &body.node.kind
        && items.len() == 1
    {
        let mut single = items[0].clone();
        single.rel_src_start = body.rel_src_start;
        single.src_len = body.src_len;
        body = single;
    }

    let total_len = end_rel.max(cmd_sp.end()).saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::VBox {
            body: rebind_child(body, cmd_sp.rel_start),
            anchor,
            width: Some(width),
            is_text_par: true,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

// ============================================================================
// 3. `text-base` Streaming Inline Math (`$...$`, `\(...\)`), Accents, Quotes, Dashes & Specials
// ============================================================================

async fn eval_text_inline_math(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_paren = site.elem_id == ID_TEXT_LPAREN_MATH;
    let in_plain_brace = host.active_group_is_plain_brace();
    run_streaming_inline_math(host, site.elem_id, is_paren, in_plain_brace).await
}

fn eval_math_rparen_fallback(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_MATH_RPAREN_CLOSER, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom_with_dyck(
        RoleTag::CMD,
        SemTokClass::BuiltinCommand,
        DyckSummary::neutral(),
    );
    (host.registry().hooks.on_undefined_control_seq)(host, ")", sp);
    let item = (host.registry().hooks.malformed_recovery)(")", sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

fn eval_text_linebreak(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_TEXT_LINEBREAK, RoleTag::ROOT, LexMode::Text);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let node = Arc::new(SemanticNode::new(sp.len, SemanticKind::LineBreak));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node,
    })
}

fn eval_text_tilde(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_TEXT_TILDE_SPACE, RoleTag::ROOT, LexMode::Text);
    let sp = host.eat_raw_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let node = Arc::new(SemanticNode::new(
        sp.len,
        SemanticKind::WordSpace { breakable: false },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node,
    })
}

fn eval_text_special_err(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Text);
    let sp = host.eat_raw_atom(RoleTag::CMD, SemTokClass::Operator);
    let (err_id, msg, lbl) = match site.elem_id {
        ID_TEXT_SUPER_ERR => (
            ErrorId::MATH_MODE_ONLY,
            "'^' allowed only in math mode",
            "^",
        ),
        ID_TEXT_SUB_ERR => (
            ErrorId::MATH_MODE_ONLY,
            "'_' allowed only in math mode",
            "_",
        ),
        ID_TEXT_AMP_ERR => (ErrorId::MISPLACED, "Misplaced '&'", "&"),
        _ => (ErrorId::MISPLACED, "Misplaced '#'", "#"),
    };
    host.emit_strict_error(err_id, msg, sp, sp.end());
    let item = (host.registry().hooks.malformed_recovery)(lbl, sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

fn make_text_sym(host: &Host<'_, '_>, ch: char, sp: RelSpan) -> SemanticItem {
    build_text_mode_sym(ch, host.active_style().font, sp)
}

fn eval_text_quotes_or_dashes(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Text);
    let first_sp = host.eat_raw_atom(RoleTag::CMD, SemTokClass::Plain);
    let mut tot_sp = first_sp;

    let out_ch = match site.elem_id {
        ID_TEXT_QUOTE_BACKTICK => {
            if host
                .peek_raw_atom(0)
                .is_some_and(|p| p.kind == LexAtomKind::CharTok && p.text == "`")
            {
                let s2 = host.eat_raw_atom(RoleTag::CMD, SemTokClass::Plain);
                tot_sp = tot_sp.cover(s2);
                '\u{201C}' // “
            } else {
                '\u{2018}' // ‘
            }
        }
        ID_TEXT_QUOTE_APOS => {
            if host
                .peek_raw_atom(0)
                .is_some_and(|p| p.kind == LexAtomKind::PrimeMark || p.text == "'")
            {
                let s2 = host.eat_raw_atom(RoleTag::CMD, SemTokClass::Plain);
                tot_sp = tot_sp.cover(s2);
                '\u{201D}' // ”
            } else {
                '\u{2019}' // ’
            }
        }
        _ => {
            // `-` / `--` (en-dash `–`) / `---` (em-dash `—`)
            if host
                .peek_raw_atom(0)
                .is_some_and(|p| p.kind == LexAtomKind::CharTok && p.text == "-")
            {
                let s2 = host.eat_raw_atom(RoleTag::CMD, SemTokClass::Plain);
                tot_sp = tot_sp.cover(s2);
                if host
                    .peek_raw_atom(0)
                    .is_some_and(|p| p.kind == LexAtomKind::CharTok && p.text == "-")
                {
                    let s3 = host.eat_raw_atom(RoleTag::CMD, SemTokClass::Plain);
                    tot_sp = tot_sp.cover(s3);
                    '\u{2014}' // —
                } else {
                    '\u{2013}' // –
                }
            } else {
                '-'
            }
        }
    };

    let item = make_text_sym(host, out_ch, tot_sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

/// Canonical NFC composition table for TeX text accents (`\'`, `` \` ``, `\^`, `\"`, `\~`, `\=`, `\.`, `\u`, `\v`, `\H`).
fn compose_nfc_text_accent(base: char, combining: char) -> Option<char> {
    Some(match (combining, base) {
        // Acute U+0301
        ('\u{0301}', 'A') => 'Á',
        ('\u{0301}', 'E') => 'É',
        ('\u{0301}', 'I') => 'Í',
        ('\u{0301}', 'O') => 'Ó',
        ('\u{0301}', 'U') => 'Ú',
        ('\u{0301}', 'Y') => 'Ý',
        ('\u{0301}', 'a') => 'á',
        ('\u{0301}', 'e') => 'é',
        ('\u{0301}', 'i' | 'ı') => 'í',
        ('\u{0301}', 'o') => 'ó',
        ('\u{0301}', 'u') => 'ú',
        ('\u{0301}', 'y') => 'ý',
        ('\u{0301}', 'C') => 'Ć',
        ('\u{0301}', 'c') => 'ć',
        ('\u{0301}', 'L') => 'Ĺ',
        ('\u{0301}', 'l') => 'ĺ',
        ('\u{0301}', 'N') => 'Ń',
        ('\u{0301}', 'n') => 'ń',
        ('\u{0301}', 'R') => 'Ŕ',
        ('\u{0301}', 'r') => 'ŕ',
        ('\u{0301}', 'S') => 'Ś',
        ('\u{0301}', 's') => 'ś',
        ('\u{0301}', 'Z') => 'Ź',
        ('\u{0301}', 'z') => 'ź',
        // Grave U+0300
        ('\u{0300}', 'A') => 'À',
        ('\u{0300}', 'E') => 'È',
        ('\u{0300}', 'I') => 'Ì',
        ('\u{0300}', 'O') => 'Ò',
        ('\u{0300}', 'U') => 'Ù',
        ('\u{0300}', 'a') => 'à',
        ('\u{0300}', 'e') => 'è',
        ('\u{0300}', 'i' | 'ı') => 'ì',
        ('\u{0300}', 'o') => 'ò',
        ('\u{0300}', 'u') => 'ù',
        ('\u{0300}', 'N') => 'Ǹ',
        ('\u{0300}', 'n') => 'ǹ',
        // Circumflex U+0302
        ('\u{0302}', 'A') => 'Â',
        ('\u{0302}', 'E') => 'Ê',
        ('\u{0302}', 'I') => 'Î',
        ('\u{0302}', 'O') => 'Ô',
        ('\u{0302}', 'U') => 'Û',
        ('\u{0302}', 'a') => 'â',
        ('\u{0302}', 'e') => 'ê',
        ('\u{0302}', 'i' | 'ı') => 'î',
        ('\u{0302}', 'o') => 'ô',
        ('\u{0302}', 'u') => 'û',
        ('\u{0302}', 'C') => 'Ĉ',
        ('\u{0302}', 'c') => 'ĉ',
        ('\u{0302}', 'G') => 'Ĝ',
        ('\u{0302}', 'g') => 'ĝ',
        ('\u{0302}', 'H') => 'Ĥ',
        ('\u{0302}', 'h') => 'ĥ',
        ('\u{0302}', 'J') => 'Ĵ',
        ('\u{0302}', 'j' | 'ȷ') => 'ĵ',
        ('\u{0302}', 'S') => 'Ŝ',
        ('\u{0302}', 's') => 'ŝ',
        ('\u{0302}', 'W') => 'Ŵ',
        ('\u{0302}', 'w') => 'ŵ',
        ('\u{0302}', 'Y') => 'Ŷ',
        ('\u{0302}', 'y') => 'ŷ',
        // Diaeresis U+0308
        ('\u{0308}', 'A') => 'Ä',
        ('\u{0308}', 'E') => 'Ë',
        ('\u{0308}', 'I') => 'Ï',
        ('\u{0308}', 'O') => 'Ö',
        ('\u{0308}', 'U') => 'Ü',
        ('\u{0308}', 'Y') => 'Ÿ',
        ('\u{0308}', 'a') => 'ä',
        ('\u{0308}', 'e') => 'ë',
        ('\u{0308}', 'i' | 'ı') => 'ï',
        ('\u{0308}', 'o') => 'ö',
        ('\u{0308}', 'u') => 'ü',
        ('\u{0308}', 'y') => 'ÿ',
        // Tilde U+0303
        ('\u{0303}', 'A') => 'Ã',
        ('\u{0303}', 'N') => 'Ñ',
        ('\u{0303}', 'O') => 'Õ',
        ('\u{0303}', 'I') => 'Ĩ',
        ('\u{0303}', 'U') => 'Ũ',
        ('\u{0303}', 'a') => 'ã',
        ('\u{0303}', 'n') => 'ñ',
        ('\u{0303}', 'o') => 'õ',
        ('\u{0303}', 'i' | 'ı') => 'ĩ',
        ('\u{0303}', 'u') => 'ũ',
        // Macron U+0304
        ('\u{0304}', 'A') => 'Ā',
        ('\u{0304}', 'E') => 'Ē',
        ('\u{0304}', 'I') => 'Ī',
        ('\u{0304}', 'O') => 'Ō',
        ('\u{0304}', 'U') => 'Ū',
        ('\u{0304}', 'a') => 'ā',
        ('\u{0304}', 'e') => 'ē',
        ('\u{0304}', 'i' | 'ı') => 'ī',
        ('\u{0304}', 'o') => 'ō',
        ('\u{0304}', 'u') => 'ū',
        ('\u{0304}', 'Y') => 'Ȳ',
        ('\u{0304}', 'y') => 'ȳ',
        // Dot above U+0307
        ('\u{0307}', 'C') => 'Ċ',
        ('\u{0307}', 'c') => 'ċ',
        ('\u{0307}', 'E') => 'Ė',
        ('\u{0307}', 'e') => 'ė',
        ('\u{0307}', 'G') => 'Ġ',
        ('\u{0307}', 'g') => 'ġ',
        ('\u{0307}', 'I') => 'İ',
        ('\u{0307}', 'Z') => 'Ż',
        ('\u{0307}', 'z') => 'ż',
        // Breve U+0306
        ('\u{0306}', 'A') => 'Ă',
        ('\u{0306}', 'a') => 'ă',
        ('\u{0306}', 'E') => 'Ĕ',
        ('\u{0306}', 'e') => 'ĕ',
        ('\u{0306}', 'G') => 'Ğ',
        ('\u{0306}', 'g') => 'ğ',
        ('\u{0306}', 'I') => 'Ĭ',
        ('\u{0306}', 'i' | 'ı') => 'ĭ',
        ('\u{0306}', 'O') => 'Ŏ',
        ('\u{0306}', 'o') => 'ŏ',
        ('\u{0306}', 'U') => 'Ŭ',
        ('\u{0306}', 'u') => 'ŭ',
        // Caron U+030C
        ('\u{030C}', 'C') => 'Č',
        ('\u{030C}', 'c') => 'č',
        ('\u{030C}', 'D') => 'Ď',
        ('\u{030C}', 'd') => 'ď',
        ('\u{030C}', 'E') => 'Ě',
        ('\u{030C}', 'e') => 'ě',
        ('\u{030C}', 'L') => 'Ľ',
        ('\u{030C}', 'l') => 'ľ',
        ('\u{030C}', 'N') => 'Ň',
        ('\u{030C}', 'n') => 'ň',
        ('\u{030C}', 'R') => 'Ř',
        ('\u{030C}', 'r') => 'ř',
        ('\u{030C}', 'S') => 'Š',
        ('\u{030C}', 's') => 'š',
        ('\u{030C}', 'T') => 'Ť',
        ('\u{030C}', 't') => 'ť',
        ('\u{030C}', 'Z') => 'Ž',
        ('\u{030C}', 'z') => 'ž',
        // Double acute U+030B (`\H`)
        ('\u{030B}', 'O') => 'Ő',
        ('\u{030B}', 'o') => 'ő',
        ('\u{030B}', 'U') => 'Ű',
        ('\u{030B}', 'u') => 'ű',
        _ => return None,
    })
}

fn text_accent_combining(id: ElementId) -> (char, char) {
    // `(combining_ch, standalone_fallback_ch)`
    match id {
        ID_TEXT_ACCENT_ACUTE => ('\u{0301}', '\u{00B4}'),
        ID_TEXT_ACCENT_GRAVE => ('\u{0300}', '`'),
        ID_TEXT_ACCENT_CIRC => ('\u{0302}', '^'),
        ID_TEXT_ACCENT_UML => ('\u{0308}', '\u{00A8}'),
        ID_TEXT_ACCENT_TILDE => ('\u{0303}', '~'),
        ID_TEXT_ACCENT_BAR => ('\u{0304}', '\u{00AF}'),
        ID_TEXT_ACCENT_DOT => ('\u{0307}', '\u{02D9}'),
        ID_TEXT_ACCENT_BREVE => ('\u{0306}', '\u{02D8}'),
        ID_TEXT_ACCENT_CHECK => ('\u{030C}', '\u{02C7}'),
        _ => ('\u{030B}', '\u{02DD}'),
    }
}

async fn eval_text_accent(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_TEXT_ACCENT_ACUTE);
    let cs_display = site.display_name(spec, host);
    let (combining_ch, standalone_ch) = text_accent_combining(site.elem_id);

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Text);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let font = match host.active_style().font {
        FontChoice::DefaultMath => FontChoice::Roman,
        other => other,
    };
    let Some(arg) = parse_text_argument(host, &cs_display, font, RoleTag::ARG_0).await else {
        host.close_node(marker, None);
        return None;
    };
    let tot_sp = cmd_sp.cover(RelSpan::new(arg.rel_src_start, arg.src_len));

    // Extract single base character if `arg` is empty or 1+ characters:
    let mut extracted_chars: Vec<char> = Vec::new();
    if let SemanticKind::Row { items, .. } = &arg.node.kind {
        for it in items.iter() {
            if let SemanticKind::Sym { styled_ch, .. } = it.node.kind {
                extracted_chars.push(styled_ch);
            }
        }
    } else if let SemanticKind::Sym { styled_ch, .. } = arg.node.kind {
        extracted_chars.push(styled_ch);
    }

    let item = if extracted_chars.is_empty() {
        make_text_sym(host, standalone_ch, tot_sp)
    } else if let Some(nfc) = compose_nfc_text_accent(extracted_chars[0], combining_ch) {
        if extracted_chars.len() == 1 {
            make_text_sym(host, nfc, tot_sp)
        } else {
            let mut seq = Vec::with_capacity(extracted_chars.len());
            seq.push(make_text_sym(host, nfc, RelSpan::new(0, 0)));
            for &ch in &extracted_chars[1..] {
                seq.push(make_text_sym(host, ch, RelSpan::new(0, 0)));
            }
            SemanticItem {
                rel_src_start: tot_sp.rel_start,
                src_len: tot_sp.len,
                node: Arc::new(SemanticNode::new(
                    tot_sp.len,
                    SemanticKind::Row {
                        items: seq.into(),
                        is_brace_scope: false,
                        edit_zone: false,
                    },
                )),
            }
        }
    } else {
        let mut seq = Vec::with_capacity(extracted_chars.len() + 1);
        seq.push(make_text_sym(host, extracted_chars[0], RelSpan::new(0, 0)));
        seq.push(make_text_sym(host, combining_ch, RelSpan::new(0, 0)));
        for &ch in &extracted_chars[1..] {
            seq.push(make_text_sym(host, ch, RelSpan::new(0, 0)));
        }
        SemanticItem {
            rel_src_start: tot_sp.rel_start,
            src_len: tot_sp.len,
            node: Arc::new(SemanticNode::new(
                tot_sp.len,
                SemanticKind::Row {
                    items: seq.into(),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            )),
        }
    };

    host.close_node(marker, Some(&item.node));
    Some(item)
}

// ============================================================================
// 4. `\verb` / `\verb*` & `unicode` (`\unicode`, `\U`, `\char`)
// ============================================================================

fn eval_verb(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_VERB, host);
    let marker = host.open_node(ID_VERB, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Ok(matched) = host.scan_opaque_until_for(
        HostOpaqueRule::VerbDelimiter { allow_star: true },
        RoleTag::ARG_0,
        &cs_display,
    ) else {
        host.close_node(marker, None);
        return None;
    };

    let tot_sp = cmd_sp.cover(matched.total_span);
    let payload = matched.as_str(host).to_owned();
    let mut items = Vec::with_capacity(payload.len());
    for ch in payload.chars() {
        let disp_ch = if ch == ' ' {
            if matched.starred {
                '\u{2423}' // `␣` visible space for `\verb*`
            } else {
                '\u{00A0}' // non-collapsing space in monospace `\verb`
            }
        } else {
            ch
        };
        if disp_ch == '\u{00A0}' {
            items.push(SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::WordSpace { breakable: false },
                )),
            });
        } else {
            let styled = crate::variants::styled(disp_ch, Variant::Monospace);
            items.push(SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Sym {
                        raw_ch: disp_ch,
                        styled_ch: styled,
                        font: FontChoice::Mono,
                        bold_mode: false,
                        in_text: true,
                        class: SemAtomClass::Ord,
                    },
                )),
            });
        }
    }

    let node = Arc::new(SemanticNode::new(
        tot_sp.len,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: false,
            edit_zone: false,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: tot_sp.rel_start,
        src_len: tot_sp.len,
        node,
    })
}

fn parse_unicode_codepoint_number(raw: &str) -> Option<char> {
    let t = raw.trim();
    let code = if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(hex, 16).ok()?
    } else if let Some(hex) = t.strip_prefix('x').or_else(|| t.strip_prefix('X')) {
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(hex, 16).ok()?
    } else {
        if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        t.parse::<u32>().ok()?
    };
    if !(0x0..=0x10_FFFF).contains(&code) {
        return None;
    }
    char::from_u32(code)
}

async fn eval_unicode_cmd(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_UNICODE, host);
    let cur_mode = host.lex_mode();
    let marker = host.open_node(ID_UNICODE, RoleTag::ROOT, cur_mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Ok(hd_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let Ok(font_opt) = (if hd_opt.is_some() {
        read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_1)
    } else {
        Ok(None)
    }) else {
        host.close_node(marker, None);
        return None;
    };

    // Validate optional `[height,depth]` or `[font]`:
    let mut font_str_opt: Option<(String, RelSpan)> = None;
    if let Some((first_opt, first_sp)) = hd_opt {
        if let Some((second_opt, second_sp)) = font_opt {
            // Both `[h,d][font]` provided:
            let parts: Vec<&str> = first_opt.split(',').collect();
            let valid_hd = parts.len() == 2
                && parts[0].trim().parse::<f32>().is_ok_and(|h| h.is_finite())
                && parts[1].trim().parse::<f32>().is_ok_and(|d| d.is_finite());
            if !valid_hd && !first_opt.trim().is_empty() {
                let off = host.last_rel_end();
                host.emit_strict_error(
                    ErrorId::BAD_UNICODE_DIMEN,
                    format!("Dimension for {cs_display} must be two numbers separated by a comma"),
                    first_sp,
                    off,
                );
                host.close_node(marker, None);
                return None;
            }
            font_str_opt = Some((second_opt, second_sp));
        } else {
            // Single `[...]` may be `h,d` OR a font family name!
            let parts: Vec<&str> = first_opt.split(',').collect();
            let valid_hd = parts.len() == 2
                && parts[0].trim().parse::<f32>().is_ok_and(|h| h.is_finite())
                && parts[1].trim().parse::<f32>().is_ok_and(|d| d.is_finite());
            if !valid_hd {
                font_str_opt = Some((first_opt, first_sp));
            }
        }
    }

    if let Some((ref f_name, f_sp)) = font_str_opt
        && f_name.contains(';')
    {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::BAD_FONT,
            format!("Font name for {cs_display} can't contain semicolons"),
            f_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    }

    let Some((code_raw, code_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Number).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Some(ch) = parse_unicode_codepoint_number(&code_raw) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::BAD_UNICODE,
            format!("Argument to {cs_display} must be a number"),
            code_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    };

    let tot_sp = cmd_sp.cover(code_sp);
    let item = make_text_sym(host, ch, tot_sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

async fn eval_raw_u(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_RAW_U, host);
    let cur_mode = host.lex_mode();
    let marker = host.open_node(ID_RAW_U, RoleTag::ROOT, cur_mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((raw_arg, arg_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Number).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let hex = raw_arg.trim();
    if !(1..=6).contains(&hex.len()) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::BAD_RAW_UNICODE,
            format!("Argument to {cs_display} must a hexadecimal number with 1 to 6 digits"),
            arg_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    }
    let ch = u32::from_str_radix(hex, 16)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or('\u{FFFD}');
    let tot_sp = cmd_sp.cover(arg_sp);

    // In math mode, `\U{hex}` pushes the decoded character back onto the token stream (`\U{005E}2` == `^2`)!
    if cur_mode != LexMode::Text && !host.active_style().in_text {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let atoms = tokenize_virtual_atoms(s, LexMode::Math, tot_sp);
        let byte_len = s.len() as u32;
        host.close_node(marker, None);
        host.push_continuation_splice(HostSpliceFrame {
            atoms: atoms.into(),
            idx: 0,
            call_span: tot_sp,
            def_id: None,
            byte_len,
            isolated_eof: false,
            after_eof_atom: None,
        });
        return None;
    }

    let item = make_text_sym(host, ch, tot_sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

fn eval_char_cmd(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_CHAR, host);
    let cur_mode = host.lex_mode();
    let marker = host.open_node(ID_CHAR, RoleTag::ROOT, cur_mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.skip_trivia();

    let mut last_sp = cmd_sp;
    let consume_opt_space = |host: &mut Host<'_, '_>, last_sp: &mut RelSpan| {
        if host
            .peek_raw_atom(0)
            .is_some_and(|p| p.kind == LexAtomKind::Whitespace)
        {
            *last_sp = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Plain);
        }
    };
    let scan_digits = |host: &mut Host<'_, '_>,
                       last_sp: &mut RelSpan,
                       max_len: usize,
                       pred: fn(u8) -> bool| {
        let mut buf = String::new();
        while buf.len() < max_len {
            let ok = host.peek_raw_atom(0).is_some_and(|p| {
                p.kind == LexAtomKind::CharTok && p.text.len() == 1 && pred(p.text.as_bytes()[0])
            });
            if !ok {
                break;
            }
            let d = host.peek_raw_atom(0).unwrap().text.to_owned();
            *last_sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
            buf.push_str(&d);
        }
        buf
    };

    let first_peek = host.peek_raw_atom(0).map(|p| (p.kind, p.text.to_owned()));
    let decoded: Option<char> = match first_peek {
        Some((k, ref t))
            if (k == LexAtomKind::PrimeMark || k == LexAtomKind::CharTok) && t == "'" =>
        {
            last_sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
            let digits = scan_digits(host, &mut last_sp, 7, |b| matches!(b, b'0'..=b'7'));
            if digits.is_empty() {
                None
            } else {
                consume_opt_space(host, &mut last_sp);
                u32::from_str_radix(&digits, 8)
                    .ok()
                    .and_then(char::from_u32)
            }
        }
        Some((LexAtomKind::CharTok, ref t)) if t == "\"" => {
            last_sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
            let digits = scan_digits(
                host,
                &mut last_sp,
                6,
                |b| matches!(b, b'0'..=b'9' | b'A'..=b'F'),
            );
            if digits.is_empty() {
                None
            } else {
                consume_opt_space(host, &mut last_sp);
                u32::from_str_radix(&digits, 16)
                    .ok()
                    .and_then(char::from_u32)
            }
        }
        Some((LexAtomKind::CharTok, ref t)) if t == "`" => {
            last_sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
            match host.peek_raw_atom(0).map(|p| (p.kind, p.text.to_owned())) {
                None => None,
                Some((nk, ntxt)) => {
                    last_sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
                    match nk {
                        LexAtomKind::ControlWord | LexAtomKind::ControlChar => {
                            let cs_name = ntxt.strip_prefix('\\').unwrap_or(&ntxt).trim_end();
                            let mut chars = cs_name.chars();
                            let first = chars.next();
                            if first.is_none() || chars.next().is_some() {
                                let off = host.last_rel_end();
                                host.emit_strict_error(
                                    ErrorId::INVALID_ALPHANUMERIC,
                                    format!("Invalid alphanumeric constant for {cs_display}"),
                                    cmd_sp.cover(last_sp),
                                    off,
                                );
                                host.close_node(marker, None);
                                return None;
                            }
                            consume_opt_space(host, &mut last_sp);
                            first
                        }
                        LexAtomKind::Whitespace => {
                            if ntxt.starts_with(['\n', '\r']) {
                                None
                            } else {
                                Some(' ')
                            }
                        }
                        _ => {
                            let c = ntxt.chars().next();
                            consume_opt_space(host, &mut last_sp);
                            c
                        }
                    }
                }
            }
        }
        Some((LexAtomKind::CharTok, ref t)) if t.len() == 1 && t.as_bytes()[0].is_ascii_digit() => {
            let digits = scan_digits(host, &mut last_sp, 7, |b| b.is_ascii_digit());
            if digits.is_empty() {
                None
            } else {
                consume_opt_space(host, &mut last_sp);
                digits.parse::<u32>().ok().and_then(char::from_u32)
            }
        }
        _ => None,
    };

    let tot_sp = cmd_sp.cover(last_sp);
    let Some(ch) = decoded else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_NUMBER,
            format!("Missing numeric constant for {cs_display}"),
            tot_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    };

    if cur_mode != LexMode::Text && !host.active_style().in_text {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let atoms = tokenize_virtual_atoms(s, LexMode::Math, tot_sp);
        let byte_len = s.len() as u32;
        host.close_node(marker, None);
        host.push_continuation_splice(HostSpliceFrame {
            atoms: atoms.into(),
            idx: 0,
            call_span: tot_sp,
            def_id: None,
            byte_len,
            isolated_eof: false,
            after_eof_atom: None,
        });
        return None;
    }

    let item = make_text_sym(host, ch, tot_sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

// ============================================================================
// 5. `textcomp` (117 symbols) & `text-bboldx` (`\textbb`, `\textbfbb` + 88 symbols)
// ============================================================================

const TEXTCOMP_ROWS: [(&str, char); 117] = [
    ("textacutedbl", '˝'),
    ("textasciiacute", '´'),
    ("textasciibreve", '˘'),
    ("textasciicaron", 'ˇ'),
    ("textasciicircum", '^'),
    ("textasciidieresis", '¨'),
    ("textasciimacron", '¯'),
    ("textasciitilde", '~'),
    ("textasteriskcentered", '*'),
    ("textbackslash", '\\'),
    ("textbaht", '฿'),
    ("textbar", '|'),
    ("textbardbl", '‖'),
    ("textbigcircle", '◯'),
    ("textblank", '␢'),
    ("textborn", '*'),
    ("textbraceleft", '{'),
    ("textbraceright", '}'),
    ("textbrokenbar", '¦'),
    ("textbullet", '•'),
    ("textcelsius", '℃'),
    ("textcent", '¢'),
    ("textcentoldstyle", '¢'),
    ("textcircledP", '℗'),
    ("textcolonmonetary", '₡'),
    ("textcompwordmark", '\u{200c}'),
    ("textcopyleft", '🄯'),
    ("textcopyright", '©'),
    ("textcurrency", '¤'),
    ("textdagger", '†'),
    ("textdaggerdbl", '‡'),
    ("textdegree", '°'),
    ("textdied", '†'),
    ("textdiscount", '⁒'),
    ("textdiv", '÷'),
    ("textdivorced", '⚮'),
    ("textdollar", '$'),
    ("textdollaroldstyle", '$'),
    ("textdong", '₫'),
    ("textdownarrow", '↓'),
    ("texteightoldstyle", '8'),
    ("textellipsis", '…'),
    ("textemdash", '—'),
    ("textendash", '–'),
    ("textestimated", '℮'),
    ("texteuro", '€'),
    ("textexclamdown", '¡'),
    ("textfiveoldstyle", '5'),
    ("textflorin", 'ƒ'),
    ("textfouroldstyle", '4'),
    ("textfractionsolidus", '⁄'),
    ("textgravedbl", '˵'),
    ("textgreater", '>'),
    ("textguarani", '₲'),
    ("textinterrobang", '‽'),
    ("textinterrobangdown", '⸘'),
    ("textlangle", '〈'),
    ("textlbrackdbl", '⟦'),
    ("textleftarrow", '←'),
    ("textless", '<'),
    ("textlira", '₤'),
    ("textlnot", '¬'),
    ("textlquill", '⁅'),
    ("textmarried", '⚭'),
    ("textmho", '℧'),
    ("textminus", '−'),
    ("textmu", 'µ'),
    ("textmusicalnote", '♪'),
    ("textnaira", '₦'),
    ("textnineoldstyle", '9'),
    ("textnumero", '№'),
    ("textohm", 'Ω'),
    ("textonehalf", '½'),
    ("textoneoldstyle", '1'),
    ("textonequarter", '¼'),
    ("textonesuperior", '¹'),
    ("textopenbullet", '◦'),
    ("textordfeminine", 'ª'),
    ("textordmasculine", 'º'),
    ("textparagraph", '¶'),
    ("textperiodcentered", '·'),
    ("textpertenthousand", '‱'),
    ("textperthousand", '‰'),
    ("textpeso", '₱'),
    ("textpm", '±'),
    ("textquestiondown", '¿'),
    ("textquotedblleft", '“'),
    ("textquotedblright", '”'),
    ("textquoteleft", '‘'),
    ("textquoteright", '’'),
    ("textrangle", '〉'),
    ("textrbrackdbl", '⟧'),
    ("textrecipe", '℞'),
    ("textreferencemark", '※'),
    ("textregistered", '®'),
    ("textrightarrow", '→'),
    ("textrquill", '⁆'),
    ("textsection", '§'),
    ("textservicemark", '℠'),
    ("textsevenoldstyle", '7'),
    ("textsixoldstyle", '6'),
    ("textsterling", '£'),
    ("textsurd", '√'),
    ("textthreeoldstyle", '3'),
    ("textthreequarters", '¾'),
    ("textthreesuperior", '³'),
    ("texttildelow", '˷'),
    ("texttimes", '×'),
    ("texttrademark", '™'),
    ("texttwooldstyle", '2'),
    ("texttwosuperior", '²'),
    ("textunderscore", '_'),
    ("textuparrow", '↑'),
    ("textvisiblespace", '␣'),
    ("textwon", '₩'),
    ("textyen", '¥'),
    ("textzerooldstyle", '0'),
];

const TEXT_BBOLDX_ROWS: [(&str, char); 88] = [
    ("itextbb", '\u{0131}'),
    ("itextbfbb", '\u{0131}'),
    ("jtextbb", '\u{0237}'),
    ("jtextbfbb", '\u{0237}'),
    ("txtbbDelta", '\u{2206}'),
    ("txtbbGamma", '\u{213E}'),
    ("txtbbLambda", '\u{039B}'),
    ("txtbbLangle", '\u{27EA}'),
    ("txtbbLbrack", '\u{27E6}'),
    ("txtbbLparen", '\u{2985}'),
    ("txtbbOmega", '\u{2126}'),
    ("txtbbPhi", '\u{03A6}'),
    ("txtbbPi", '\u{213F}'),
    ("txtbbPsi", '\u{03A8}'),
    ("txtbbRangle", '\u{27EB}'),
    ("txtbbRbrack", '\u{27E7}'),
    ("txtbbRparen", '\u{2986}'),
    ("txtbbSigma", '\u{2140}'),
    ("txtbbTheta", '\u{0398}'),
    ("txtbbUpsilon", '\u{03A5}'),
    ("txtbbXi", '\u{039E}'),
    ("txtbbalpha", '\u{03B1}'),
    ("txtbbbeta", '\u{03B2}'),
    ("txtbbchi", '\u{03C7}'),
    ("txtbbdelta", '\u{03B4}'),
    ("txtbbdotlessi", '\u{0131}'),
    ("txtbbdotlessj", '\u{0237}'),
    ("txtbbepsilon", '\u{03B5}'),
    ("txtbbeta", '\u{03B7}'),
    ("txtbbgamma", '\u{213D}'),
    ("txtbbiota", '\u{03B9}'),
    ("txtbbkappa", '\u{03BA}'),
    ("txtbblambda", '\u{03BB}'),
    ("txtbbmu", '\u{00B5}'),
    ("txtbbnu", '\u{03BD}'),
    ("txtbbomega", '\u{03C9}'),
    ("txtbbphi", '\u{03C6}'),
    ("txtbbpi", '\u{213C}'),
    ("txtbbpsi", '\u{03C8}'),
    ("txtbbrho", '\u{03C1}'),
    ("txtbbsigma", '\u{03C3}'),
    ("txtbbtau", '\u{03C4}'),
    ("txtbbtheta", '\u{03B8}'),
    ("txtbbupsilon", '\u{03C5}'),
    ("txtbbxi", '\u{03BE}'),
    ("txtbbzeta", '\u{03B6}'),
    ("txtbfbbDelta", '\u{2206}'),
    ("txtbfbbGamma", '\u{213E}'),
    ("txtbfbbLambda", '\u{039B}'),
    ("txtbfbbLangle", '\u{27EA}'),
    ("txtbfbbLbrack", '\u{27E6}'),
    ("txtbfbbLparen", '\u{2985}'),
    ("txtbfbbOmega", '\u{2126}'),
    ("txtbfbbPhi", '\u{03A6}'),
    ("txtbfbbPi", '\u{213F}'),
    ("txtbfbbPsi", '\u{03A8}'),
    ("txtbfbbRangle", '\u{27EB}'),
    ("txtbfbbRbrack", '\u{27E7}'),
    ("txtbfbbRparen", '\u{2986}'),
    ("txtbfbbSigma", '\u{2140}'),
    ("txtbfbbTheta", '\u{0398}'),
    ("txtbfbbUpsilon", '\u{03A5}'),
    ("txtbfbbXi", '\u{039E}'),
    ("txtbfbbalpha", '\u{03B1}'),
    ("txtbfbbbeta", '\u{03B2}'),
    ("txtbfbbchi", '\u{03C7}'),
    ("txtbfbbdelta", '\u{03B4}'),
    ("txtbfbbdotlessi", '\u{0131}'),
    ("txtbfbbdotlessj", '\u{0237}'),
    ("txtbfbbepsilon", '\u{03B5}'),
    ("txtbfbbeta", '\u{03B7}'),
    ("txtbfbbgamma", '\u{213D}'),
    ("txtbfbbiota", '\u{03B9}'),
    ("txtbfbbkappa", '\u{03BA}'),
    ("txtbfbblambda", '\u{03BB}'),
    ("txtbfbbmu", '\u{00B5}'),
    ("txtbfbbnu", '\u{03BD}'),
    ("txtbfbbomega", '\u{03C9}'),
    ("txtbfbbphi", '\u{03C6}'),
    ("txtbfbbpi", '\u{213C}'),
    ("txtbfbbpsi", '\u{03C8}'),
    ("txtbfbbrho", '\u{03C1}'),
    ("txtbfbbsigma", '\u{03C3}'),
    ("txtbfbbtau", '\u{03C4}'),
    ("txtbfbbtheta", '\u{03B8}'),
    ("txtbfbbupsilon", '\u{03C5}'),
    ("txtbfbbxi", '\u{03BE}'),
    ("txtbfbbzeta", '\u{03B6}'),
];

fn map_double_struck_text_tree(node: &Arc<SemanticNode>) -> Arc<SemanticNode> {
    match &node.kind {
        SemanticKind::Sym {
            raw_ch,
            styled_ch,
            bold_mode,
            in_text,
            class,
            ..
        } => {
            let ds = crate::variants::styled(*styled_ch, Variant::DoubleStruck);
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Sym {
                    raw_ch: *raw_ch,
                    styled_ch: ds,
                    font: FontChoice::DoubleStruck,
                    bold_mode: *bold_mode,
                    in_text: *in_text,
                    class: *class,
                },
            ))
        }
        SemanticKind::Row {
            items,
            is_brace_scope,
            edit_zone,
        } => {
            let mapped: Vec<SemanticItem> = items
                .iter()
                .map(|it| SemanticItem {
                    rel_src_start: it.rel_src_start,
                    src_len: it.src_len,
                    node: map_double_struck_text_tree(&it.node),
                })
                .collect();
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Row {
                    items: mapped.into(),
                    is_brace_scope: *is_brace_scope,
                    edit_zone: *edit_zone,
                },
            ))
        }
        _ => Arc::clone(node),
    }
}

async fn eval_textbb(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = if site.elem_id == ID_TEXTBFBB {
        &ELEM_TEXTBFBB
    } else {
        &ELEM_TEXTBB
    };
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Text);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let Some((mut body, _, end_rel)) =
        parse_text_field_streaming(host, &cs_display, FontChoice::Roman, RoleTag::ARG_0).await
    else {
        host.close_node(marker, None);
        return None;
    };
    body.node = map_double_struck_text_tree(&body.node);
    let total_len = end_rel.max(cmd_sp.end()).saturating_sub(cmd_sp.rel_start);
    let item = rebase_single_item_to_span(body, cmd_sp.rel_start, total_len);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

fn eval_textcomp_math_sym(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let idx = usize::from(site.elem_id.0.saturating_sub(BASE_ID_TEXTCOMP_MATH));
    let ch = TEXTCOMP_ROWS
        .get(idx)
        .map_or('\u{FFFD}', |&(_, sym_ch)| sym_ch);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let item = make_text_sym(host, ch, sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

const fn build_fixed_char_trigs<const N: usize>(
    rows: &[(&'static str, char); N],
) -> [[TriggerPattern; 1]; N] {
    let mut out = [[TriggerPattern::ControlSeq(""); 1]; N];
    let mut i = 0;
    while i < N {
        out[i] = [TriggerPattern::ControlSeq(rows[i].0)];
        i += 1;
    }
    out
}

const fn dummy_fixed_char_spec() -> ElementSpec {
    ElementSpec {
        id: ElementId::ROOT,
        debug_name: "",
        package: PKG_BASE,
        triggers: &[],
        active_modes: ModeMask(0),
        role: ElementRole::Atom,
        algebra: ElementAlgebra::PURE_ATOM,
        slots: &[],
        doc: ElementDoc::EMPTY,
        dispatch: ElementDispatch::FastSymbol {
            ch: '\0',
            class: SemAtomClass::Ord,
            sym_kind: SymKind::Fixed,
        },
        finalize_split: None,
        lsp: ElementLspHooks::NONE,
    }
}

const fn build_textcomp_math_specs<const N: usize>(
    base_id: u16,
    pkg: crate::parse::element::PkgId,
    rows: &[(&'static str, char); N],
    trigs: &'static [[TriggerPattern; 1]; N],
) -> [ElementSpec; N] {
    let mut out = [const { dummy_fixed_char_spec() }; N];
    let mut i = 0;
    while i < N {
        out[i] = ElementSpec {
            id: ElementId(base_id + (i as u16)),
            debug_name: rows[i].0,
            package: pkg,
            triggers: &trigs[i],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[],
            doc: ElementDoc::EMPTY,
            dispatch: ElementDispatch::Sync(eval_textcomp_math_sym),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
        i += 1;
    }
    out
}

const fn build_fixed_char_specs<const N: usize>(
    base_id: u16,
    pkg: crate::parse::element::PkgId,
    modes: ModeMask,
    rows: &[(&'static str, char); N],
    trigs: &'static [[TriggerPattern; 1]; N],
) -> [ElementSpec; N] {
    let mut out = [const { dummy_fixed_char_spec() }; N];
    let mut i = 0;
    while i < N {
        out[i] = ElementSpec {
            id: ElementId(base_id + (i as u16)),
            debug_name: rows[i].0,
            package: pkg,
            triggers: &trigs[i],
            active_modes: modes,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[],
            doc: ElementDoc::EMPTY,
            dispatch: ElementDispatch::FastSymbol {
                ch: rows[i].1,
                class: SemAtomClass::Ord,
                sym_kind: SymKind::Fixed,
            },
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
        i += 1;
    }
    out
}

const fn make_spec_ref_array<const N: usize>(
    specs: &'static [ElementSpec; N],
) -> [&'static ElementSpec; N] {
    let mut out = [&ELEM_TEXT; N];
    let mut i = 0;
    while i < N {
        out[i] = &specs[i];
        i += 1;
    }
    out
}

static TEXTCOMP_TRIGS: [[TriggerPattern; 1]; 117] = build_fixed_char_trigs(&TEXTCOMP_ROWS);
static TEXTCOMP_MATH_SPECS: [ElementSpec; 117] = build_textcomp_math_specs(
    BASE_ID_TEXTCOMP_MATH,
    PKG_TEXTCOMP,
    &TEXTCOMP_ROWS,
    &TEXTCOMP_TRIGS,
);
static TEXTCOMP_MATH_REFS: [&ElementSpec; 117] = make_spec_ref_array(&TEXTCOMP_MATH_SPECS);
pub(crate) static TEXTCOMP_MATH_ELEMENTS: &[&ElementSpec] = &TEXTCOMP_MATH_REFS;

static TEXTCOMP_TEXT_SPECS: [ElementSpec; 117] = build_fixed_char_specs(
    BASE_ID_TEXTCOMP_TEXT,
    PKG_TEXT_TEXTCOMP,
    ModeMask::TEXT,
    &TEXTCOMP_ROWS,
    &TEXTCOMP_TRIGS,
);
static TEXTCOMP_TEXT_REFS: [&ElementSpec; 117] = make_spec_ref_array(&TEXTCOMP_TEXT_SPECS);
pub(crate) static TEXTCOMP_TEXT_ELEMENTS: &[&ElementSpec] = &TEXTCOMP_TEXT_REFS;

static TEXT_BBOLDX_TRIGS: [[TriggerPattern; 1]; 88] = build_fixed_char_trigs(&TEXT_BBOLDX_ROWS);
static TEXT_BBOLDX_SYM_SPECS: [ElementSpec; 88] = build_fixed_char_specs(
    BASE_ID_TEXT_BBOLDX_SYMS,
    PKG_TEXT_BBOLDX,
    ModeMask::TEXT,
    &TEXT_BBOLDX_ROWS,
    &TEXT_BBOLDX_TRIGS,
);

const fn build_text_bboldx_elements() -> [&'static ElementSpec; 90] {
    let mut out = [&ELEM_TEXT; 90];
    out[0] = &ELEM_TEXTBB;
    out[1] = &ELEM_TEXTBFBB;
    let mut i = 0;
    while i < 88 {
        out[2 + i] = &TEXT_BBOLDX_SYM_SPECS[i];
        i += 1;
    }
    out
}

static TEXT_BBOLDX_REFS: [&ElementSpec; 90] = build_text_bboldx_elements();
pub(crate) static TEXT_BBOLDX_ELEMENTS: &[&ElementSpec] = &TEXT_BBOLDX_REFS;

// ============================================================================
// 6. Static `ElementSpec` Descriptors
// ============================================================================

macro_rules! def_text_box_spec {
    ($static_ident:ident, $id:expr, $pkg:expr, $cs:literal, $modes:expr) => {
        pub(crate) static $static_ident: ElementSpec = ElementSpec {
            id: $id,
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: $modes,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_text_box),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_text_box_spec!(
    ELEM_TEXT,
    ID_TEXT,
    PKG_BASE,
    "text",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(
    ELEM_MBOX,
    ID_MBOX,
    PKG_BASE,
    "mbox",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(
    ELEM_HBOX,
    ID_HBOX,
    PKG_BASE,
    "hbox",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(
    ELEM_TEXTRM,
    ID_TEXTRM,
    PKG_BASE,
    "textrm",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(
    ELEM_TEXTNORMAL,
    ID_TEXTNORMAL,
    PKG_BASE,
    "textnormal",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(
    ELEM_TEXTUP,
    ID_TEXTUP,
    PKG_BASE,
    "textup",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(
    ELEM_TEXTIT,
    ID_TEXTIT,
    PKG_BASE,
    "textit",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(
    ELEM_TEXTBF,
    ID_TEXTBF,
    PKG_BASE,
    "textbf",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(
    ELEM_TEXTSF,
    ID_TEXTSF,
    PKG_BASE,
    "textsf",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(
    ELEM_TEXTTT,
    ID_TEXTTT,
    PKG_BASE,
    "texttt",
    ModeMask::MATH_AND_TEXT
);
def_text_box_spec!(ELEM_EMPH, ID_EMPH, PKG_TEXT_BASE, "emph", ModeMask::TEXT);

pub(crate) static ELEM_PARBOX: ElementSpec = ElementSpec {
    id: ID_PARBOX,
    debug_name: "parbox",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("parbox")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_parbox),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_DOLLAR: ElementSpec = ElementSpec {
    id: ID_TEXT_DOLLAR,
    debug_name: "$",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::Char('$')],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::OpenCustom(DYCK_TEXT_DOLLAR),
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_text_inline_math),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_LPAREN_MATH: ElementSpec = ElementSpec {
    id: ID_TEXT_LPAREN_MATH,
    debug_name: "(",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::ControlSeq("(")],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::OpenCustom(DYCK_TEXT_PAREN),
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_text_inline_math),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_MATH_RPAREN_CLOSER: ElementSpec = ElementSpec {
    id: ID_MATH_RPAREN_CLOSER,
    debug_name: ")",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq(")")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::CloseCustom(DYCK_TEXT_PAREN),
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_math_rparen_fallback),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_LINEBREAK: ElementSpec = ElementSpec {
    id: ID_TEXT_LINEBREAK,
    debug_name: "\\",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::ControlSeq("\\")],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::ROW_BRK,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_text_linebreak),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_SUPER_ERR: ElementSpec = ElementSpec {
    id: ID_TEXT_SUPER_ERR,
    debug_name: "^",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::Char('^')],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_text_special_err),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_SUB_ERR: ElementSpec = ElementSpec {
    id: ID_TEXT_SUB_ERR,
    debug_name: "_",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::Char('_')],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_text_special_err),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_AMP_ERR: ElementSpec = ElementSpec {
    id: ID_TEXT_AMP_ERR,
    debug_name: "&",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::Char('&')],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_text_special_err),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_HASH_ERR: ElementSpec = ElementSpec {
    id: ID_TEXT_HASH_ERR,
    debug_name: "#",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::Char('#')],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_text_special_err),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_QUOTE_BACKTICK: ElementSpec = ElementSpec {
    id: ID_TEXT_QUOTE_BACKTICK,
    debug_name: "`",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::Char('`')],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_text_quotes_or_dashes),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_QUOTE_APOS: ElementSpec = ElementSpec {
    id: ID_TEXT_QUOTE_APOS,
    debug_name: "'",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::Char('\'')],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_text_quotes_or_dashes),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXT_DASH: ElementSpec = ElementSpec {
    id: ID_TEXT_DASH,
    debug_name: "-",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::Char('-')],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_text_quotes_or_dashes),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

fn eval_noop_text_comment(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_TEXT_COMMENT_CHAR, RoleTag::ROOT, LexMode::Text);
    let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
    host.close_node(marker, None);
    None
}

#[allow(dead_code)]
static ELEM_TEXT_COMMENT_CHAR: ElementSpec = ElementSpec {
    id: ID_TEXT_COMMENT_CHAR,
    debug_name: "%_comment",
    package: PKG_TEXT_BASE,
    triggers: &[],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_noop_text_comment),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

macro_rules! def_text_accent_spec {
    ($static_ident:ident, $id:expr, $trigs:expr, $dbg:literal) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: $id,
            debug_name: $dbg,
            package: PKG_TEXT_BASE,
            triggers: $trigs,
            active_modes: ModeMask::TEXT,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_text_accent),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_text_accent_spec!(
    ELEM_TEXT_ACCENT_ACUTE,
    ID_TEXT_ACCENT_ACUTE,
    &[
        TriggerPattern::ControlSeq("'"),
        TriggerPattern::ControlSeq("’")
    ],
    "'"
);
def_text_accent_spec!(
    ELEM_TEXT_ACCENT_GRAVE,
    ID_TEXT_ACCENT_GRAVE,
    &[
        TriggerPattern::ControlSeq("`"),
        TriggerPattern::ControlSeq("‘")
    ],
    "`"
);
def_text_accent_spec!(
    ELEM_TEXT_ACCENT_CIRC,
    ID_TEXT_ACCENT_CIRC,
    &[TriggerPattern::ControlSeq("^")],
    "^"
);
def_text_accent_spec!(
    ELEM_TEXT_ACCENT_UML,
    ID_TEXT_ACCENT_UML,
    &[TriggerPattern::ControlSeq("\"")],
    "\""
);
def_text_accent_spec!(
    ELEM_TEXT_ACCENT_TILDE,
    ID_TEXT_ACCENT_TILDE,
    &[TriggerPattern::ControlSeq("~")],
    "~"
);
def_text_accent_spec!(
    ELEM_TEXT_ACCENT_BAR,
    ID_TEXT_ACCENT_BAR,
    &[TriggerPattern::ControlSeq("=")],
    "="
);
def_text_accent_spec!(
    ELEM_TEXT_ACCENT_DOT,
    ID_TEXT_ACCENT_DOT,
    &[TriggerPattern::ControlSeq(".")],
    "."
);
def_text_accent_spec!(
    ELEM_TEXT_ACCENT_BREVE,
    ID_TEXT_ACCENT_BREVE,
    &[TriggerPattern::ControlSeq("u")],
    "u"
);
def_text_accent_spec!(
    ELEM_TEXT_ACCENT_CHECK,
    ID_TEXT_ACCENT_CHECK,
    &[TriggerPattern::ControlSeq("v")],
    "v"
);
def_text_accent_spec!(
    ELEM_TEXT_ACCENT_HUNG,
    ID_TEXT_ACCENT_HUNG,
    &[TriggerPattern::ControlSeq("H")],
    "H"
);

static ELEM_TEXT_TILDE_CHAR_ONLY: ElementSpec = ElementSpec {
    id: ID_TEXT_TILDE_SPACE,
    debug_name: "~",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::Char('~')],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_text_tilde),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static TEXT_BASE_ELEMENTS: &[&ElementSpec] = &[
    &ELEM_EMPH,
    &ELEM_TEXT_DOLLAR,
    &ELEM_TEXT_LPAREN_MATH,
    &ELEM_TEXT_LINEBREAK,
    &ELEM_TEXT_TILDE_CHAR_ONLY,
    &ELEM_TEXT_SUPER_ERR,
    &ELEM_TEXT_SUB_ERR,
    &ELEM_TEXT_AMP_ERR,
    &ELEM_TEXT_HASH_ERR,
    &ELEM_TEXT_QUOTE_BACKTICK,
    &ELEM_TEXT_QUOTE_APOS,
    &ELEM_TEXT_DASH,
    &ELEM_TEXT_ACCENT_ACUTE,
    &ELEM_TEXT_ACCENT_GRAVE,
    &ELEM_TEXT_ACCENT_CIRC,
    &ELEM_TEXT_ACCENT_UML,
    &ELEM_TEXT_ACCENT_TILDE,
    &ELEM_TEXT_ACCENT_BAR,
    &ELEM_TEXT_ACCENT_DOT,
    &ELEM_TEXT_ACCENT_BREVE,
    &ELEM_TEXT_ACCENT_CHECK,
    &ELEM_TEXT_ACCENT_HUNG,
    &refs_tags::ELEM_TEXT_EQREF,
];

static ELEM_VERB: ElementSpec = ElementSpec {
    id: ID_VERB,
    debug_name: "verb",
    package: PKG_VERB,
    triggers: &[TriggerPattern::ControlSeq("verb")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        opaque_lex: true,
        opaque_rule: Some(HostOpaqueRule::VerbDelimiter { allow_star: true }),
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_verb),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static VERB_ELEMENTS: &[&ElementSpec] = &[&ELEM_VERB];

static ELEM_UNICODE: ElementSpec = ElementSpec {
    id: ID_UNICODE,
    debug_name: "unicode",
    package: PKG_UNICODE,
    triggers: &[TriggerPattern::ControlSeq("unicode")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_OPT_1, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_unicode_cmd),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_RAW_U: ElementSpec = ElementSpec {
    id: ID_RAW_U,
    debug_name: "U",
    package: PKG_UNICODE,
    triggers: &[TriggerPattern::ControlSeq("U")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_raw_u),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_CHAR: ElementSpec = ElementSpec {
    id: ID_CHAR,
    debug_name: "char",
    package: PKG_UNICODE,
    triggers: &[TriggerPattern::ControlSeq("char")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_char_cmd),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static UNICODE_ELEMENTS: &[&ElementSpec] = &[&ELEM_UNICODE, &ELEM_RAW_U, &ELEM_CHAR];

static ELEM_TEXTBB: ElementSpec = ElementSpec {
    id: ID_TEXTBB,
    debug_name: "textbb",
    package: PKG_TEXT_BBOLDX,
    triggers: &[TriggerPattern::ControlSeq("textbb")],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_textbb),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_TEXTBFBB: ElementSpec = ElementSpec {
    id: ID_TEXTBFBB,
    debug_name: "textbfbb",
    package: PKG_TEXT_BBOLDX,
    triggers: &[TriggerPattern::ControlSeq("textbfbb")],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_textbb),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};
