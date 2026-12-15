//! Radicals (`\sqrt`, `\uproot`, `\leftroot`, `\root..\of`), math accents (narrow, wide, AMS double,
//! `\skew`), horizontal lines & braces (`\overline`, `\underline`, `\overbrace`..`\underleftrightarrow`),
//! stacks (`\overset`, `\underset`, `\overunderset`, `\stackrel`, `\stackbin`, `\buildrel..\over`),
//! extensible arrows (`\xrightarrow`, `\xleftarrow`), `\sideset`, and `centernot` (`\centernot`, `\centerOver`)
//! (`ElementId` `140..240`).

use std::sync::Arc;

use crate::enclose_util::centered_class;
use crate::ir::{ONE_EM, em_ratio};
use crate::parse::element::{
    BarrierMask, ElementAlgebra, ElementDispatch, ElementDoc, ElementId, ElementLspHooks,
    ElementRole, ElementSpec, LexMode, ModeMask, RoleTag, SemTokClass, TriggerPattern, TriggerSite,
    stacked_element,
};
use crate::parse::host::{Host, HostSpliceFrame, ScopeStyle, StopCond, StopOutcome};
use crate::parse::notice::{ErrorId, RelSpan};
use crate::parse::{CompactAtomText, LexAtomKind, VirtualAtom};
use crate::semantic::{
    FontChoice, MathLevel, SemAtomClass, SemDim, SemanticItem, SemanticKind, SemanticNode,
};
use crate::symbols::Kind as SymKind;

use super::{
    PKG_AMS, PKG_BASE, PKG_CENTERNOT, SLOT_ARG_0, SLOT_ARG_1, SLOT_ARG_2, SLOT_OPT_0,
    make_sym_item, parse_tex_dimen_str, read_raw_arg_text_checked, read_raw_undelimited_atoms,
    rebind_child,
};

const ID_SQRT: ElementId = ElementId(140);
const ID_UPROOT: ElementId = ElementId(141);
const ID_LEFTROOT: ElementId = ElementId(142);
const ID_ROOT: ElementId = ElementId(143);
const ID_OF: ElementId = ElementId(144);
const ID_SKEW: ElementId = ElementId(145);

const ID_OVERLINE: ElementId = ElementId(146);
const ID_UNDERLINE: ElementId = ElementId(147);
const ID_OVERBRACE: ElementId = ElementId(148);
const ID_UNDERBRACE: ElementId = ElementId(149);
const ID_OVERPAREN: ElementId = ElementId(150);
const ID_UNDERPAREN: ElementId = ElementId(151);
const ID_UNDERLEFTARROW: ElementId = ElementId(152);
const ID_UNDERRIGHTARROW: ElementId = ElementId(153);
const ID_UNDERLEFTRIGHTARROW: ElementId = ElementId(154);

const ID_OVERSET: ElementId = ElementId(155);
const ID_UNDERSET: ElementId = ElementId(156);
const ID_OVERUNDERSET: ElementId = ElementId(157);
const ID_STACKREL: ElementId = ElementId(158);
const ID_STACKBIN: ElementId = ElementId(159);
const ID_BUILDREL: ElementId = ElementId(160);
const ID_XRIGHTARROW: ElementId = ElementId(161);
const ID_XLEFTARROW: ElementId = ElementId(162);
const ID_SIDESET: ElementId = ElementId(163);
const ID_CENTERNOT: ElementId = ElementId(164);
const ID_CENTEROVER: ElementId = ElementId(165);

// Base accents (`170..190`) & AMS accents (`195..215`):
const ID_HAT: ElementId = ElementId(170);
const ID_CHECK: ElementId = ElementId(171);
const ID_TILDE: ElementId = ElementId(172);
const ID_ACUTE: ElementId = ElementId(173);
const ID_GRAVE: ElementId = ElementId(174);
const ID_DOT: ElementId = ElementId(175);
const ID_DDOT: ElementId = ElementId(176);
const ID_BREVE: ElementId = ElementId(177);
const ID_BAR: ElementId = ElementId(178);
const ID_VEC: ElementId = ElementId(179);
const ID_DDDOT_BASE: ElementId = ElementId(180);
const ID_DDDDOT_BASE: ElementId = ElementId(181);
const ID_WIDEHAT: ElementId = ElementId(182);
const ID_WIDETILDE: ElementId = ElementId(183);
const ID_OVERRIGHTARROW: ElementId = ElementId(184);
const ID_OVERLEFTARROW: ElementId = ElementId(185);
const ID_OVERLEFTRIGHTARROW: ElementId = ElementId(186);

const ID_MATHRING: ElementId = ElementId(195);
const ID_DDDOT_AMS: ElementId = ElementId(196);
const ID_DDDDOT_AMS: ElementId = ElementId(197);
const ID_CAP_HAT: ElementId = ElementId(198);
const ID_CAP_CHECK: ElementId = ElementId(199);
const ID_CAP_TILDE: ElementId = ElementId(200);
const ID_CAP_ACUTE: ElementId = ElementId(201);
const ID_CAP_GRAVE: ElementId = ElementId(202);
const ID_CAP_DOT: ElementId = ElementId(203);
const ID_CAP_DDOT: ElementId = ElementId(204);
const ID_CAP_BREVE: ElementId = ElementId(205);
const ID_CAP_BAR: ElementId = ElementId(206);
const ID_CAP_VEC: ElementId = ElementId(207);

// ============================================================================
// 1. Radicals (`\sqrt`, `\uproot`, `\leftroot`, `\root ... \of`)
// ============================================================================

#[derive(Default, Debug)]
struct RadicalDegreeState {
    active: bool,
    uproot_mu: Option<i32>,
    leftroot_mu: Option<i32>,
}

fn wrap_degree_with_shift(
    mut deg_items: Vec<SemanticItem>,
    fallback_start: u32,
    fallback_end: u32,
    up_mu: i32,
    left_mu: i32,
) -> SemanticItem {
    let d_start = deg_items
        .first()
        .map_or(fallback_start, |f| f.rel_src_start);
    let d_end = deg_items
        .last()
        .map_or(fallback_end, |l| l.rel_src_start + l.src_len)
        .max(d_start);
    let d_len = d_end.saturating_sub(d_start);
    for it in &mut deg_items {
        it.rel_src_start = it.rel_src_start.saturating_sub(d_start);
    }
    let mut deg_node = Arc::new(SemanticNode::new(
        d_len,
        SemanticKind::Row {
            items: deg_items.into(),
            is_brace_scope: false,
            edit_zone: true,
        },
    ));
    if up_mu != 0 || left_mu != 0 {
        deg_node = Arc::new(SemanticNode::new(
            d_len,
            SemanticKind::Shift {
                du: SemDim::math_mu(em_ratio(ONE_EM, i64::from(-left_mu), 18)),
                dv: SemDim::math_mu(em_ratio(ONE_EM, i64::from(up_mu), 18)),
                body: SemanticItem {
                    rel_src_start: 0,
                    src_len: d_len,
                    node: deg_node,
                },
            },
        ));
    }
    SemanticItem {
        rel_src_start: d_start,
        src_len: d_len,
        node: deg_node,
    }
}

async fn eval_sqrt(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_SQRT, host);
    let marker = host.open_node(ID_SQRT, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    host.skip_trivia();
    let has_bracket = host
        .peek_atom(0)
        .is_some_and(|p| p.kind == LexAtomKind::OpenBracket);

    let deg_opt = if has_bracket {
        // Parse `[...]` inside an active `RadicalDegreeState` group so `\uproot`/`\leftroot` work!
        let deg_style = ScopeStyle {
            in_text: false,
            math_level: MathLevel::SubScript,
            ..host.active_style()
        };
        let prev_mode = host.enter_scoped_group(deg_style, LexMode::Math, true, false);
        host.group_state_mut::<RadicalDegreeState>().active = true;
        let bracket_res = host
            .parse_opt_bracket_checked(&SLOT_OPT_0, &cs_display)
            .await;
        let (up_mu, left_mu) = host
            .group_state::<RadicalDegreeState>()
            .map_or((0, 0), |st| {
                (st.uproot_mu.unwrap_or(0), st.leftroot_mu.unwrap_or(0))
            });
        let _ = host.exit_scoped_group(prev_mode, true);
        let Ok(Some(bs)) = bracket_res else {
            host.close_node(marker, None);
            return None;
        };
        Some(wrap_degree_with_shift(
            bs.items,
            bs.inner_span.rel_start,
            bs.inner_span.end(),
            up_mu,
            left_mu,
        ))
    } else {
        None
    };

    let body_st = ScopeStyle {
        in_text: false,
        cramped: true,
        ..host.active_style()
    };
    let body = host
        .parse_math_field(&SLOT_ARG_0, &cs_display, Some(body_st))
        .await;

    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let sem_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Radical {
            deg: deg_opt.map(|d| rebind_child(d, cmd_sp.rel_start)),
            body: rebind_child(body, cmd_sp.rel_start),
        },
    ));
    host.close_node(marker, Some(&sem_node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node: sem_node,
    })
}

async fn eval_move_root(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_up = site.elem_id == ID_UPROOT;
    let spec = if is_up { &ELEM_UPROOT } else { &ELEM_LEFTROOT };
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let (in_root, already_set) = match host.enclosing_group_state::<RadicalDegreeState>() {
        Some(st) if st.active => {
            let dup = if is_up {
                st.uproot_mu.is_some()
            } else {
                st.leftroot_mu.is_some()
            };
            (true, dup)
        }
        _ => (false, false),
    };

    if !in_root {
        host.emit_strict_error(
            ErrorId::MISPLACED_MOVE_ROOT,
            format!("{cs_display} can appear only within a root"),
            cmd_sp,
            cmd_sp.end(),
        );
        host.close_node(marker, None);
        return None;
    }
    if already_set {
        host.emit_strict_error(
            ErrorId::MULTIPLE_MOVE_ROOT,
            format!("Multiple use of {cs_display}"),
            cmd_sp,
            cmd_sp.end(),
        );
        host.close_node(marker, None);
        return None;
    }

    let Some((raw_n, n_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Number).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let trimmed = raw_n.trim();
    let parsed_int = (!trimmed.is_empty()
        && trimmed
            .strip_prefix(['+', '-'])
            .unwrap_or(trimmed)
            .bytes()
            .all(|b| b.is_ascii_digit()))
    .then(|| trimmed.parse::<i32>().ok())
    .flatten();

    let Some(val) = parsed_int else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::INTEGER_ARG,
            format!("The argument to {cs_display} must be an integer"),
            n_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    };

    if let Some(st) = host.enclosing_group_state_mut::<RadicalDegreeState>() {
        if is_up {
            st.uproot_mu = Some(val);
        } else {
            st.leftroot_mu = Some(val);
        }
    }
    host.close_node(marker, None);
    None
}

async fn eval_root_of(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_ROOT, host);
    let marker = host.open_node(ID_ROOT, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    // MathJax `BaseMethods.Root`: scan raw tokens up to depth-0 `\of` first so `{3] \of 5`
    // reports `Could not find \of for \root` and `[3} \of 5` reports `Extra close brace while looking for \of`!
    let mut raw_deg_atoms: Vec<VirtualAtom> = Vec::new();
    let mut brace_depth = 0u32;
    let mut of_span: Option<RelSpan> = None;
    while let Some(p) = host.peek_raw_atom(0) {
        let kind = p.kind;
        let txt = p.text.to_owned();
        let frozen = p.frozen_elem;
        let alias = p.alias_sym;
        if kind == LexAtomKind::Comment {
            let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
            continue;
        }
        if kind == LexAtomKind::OpenBrace {
            brace_depth += 1;
        } else if kind == LexAtomKind::CloseBrace {
            if brace_depth == 0 {
                let close_sp = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                host.emit_strict_error(
                    ErrorId::EXTRA_CLOSE_LOOKING,
                    "Extra close brace while looking for \\of",
                    close_sp,
                    close_sp.end(),
                );
                host.close_node(marker, None);
                return None;
            }
            brace_depth -= 1;
        } else if brace_depth == 0 && kind == LexAtomKind::ControlWord && txt == "\\of" {
            of_span = Some(host.eat_raw_atom(RoleTag::SEP, SemTokClass::BuiltinCommand));
            break;
        }
        let sp = host.eat_raw_atom(RoleTag::OPT_0, SemTokClass::Plain);
        raw_deg_atoms.push(VirtualAtom {
            kind,
            text: CompactAtomText::from_str_slice(&txt),
            origin_span: sp,
            frozen_elem: frozen,
            alias_sym: alias,
        });
    }

    let Some(of_sp) = of_span else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::TOKEN_NOT_FOUND_FOR_COMMAND,
            format!("Could not find \\of for {cs_display}"),
            cmd_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    };

    // Parse collected `raw_deg_atoms` inside an isolated `SpliceFrame` + `RadicalDegreeState`:
    let deg_style = ScopeStyle {
        in_text: false,
        math_level: MathLevel::SubScript,
        ..host.active_style()
    };
    let prev_mode = host.enter_scoped_group(deg_style, LexMode::Math, true, false);
    host.group_state_mut::<RadicalDegreeState>().active = true;
    let deg_call_sp = RelSpan::new(cmd_sp.end(), of_sp.rel_start.saturating_sub(cmd_sp.end()));
    let fence = host.enter_isolated_splice(raw_deg_atoms.into(), deg_call_sp);
    let _ = host.continue_group_until(StopCond::Eof).await;
    host.unwind_isolated_splice(fence);
    let (up_mu, left_mu) = host
        .group_state::<RadicalDegreeState>()
        .map_or((0, 0), |st| {
            (st.uproot_mu.unwrap_or(0), st.leftroot_mu.unwrap_or(0))
        });
    let deg_items = host.exit_scoped_group(prev_mode, true);
    let deg_item = wrap_degree_with_shift(deg_items, cmd_sp.end(), of_sp.rel_start, up_mu, left_mu);

    let body_st = ScopeStyle {
        in_text: false,
        cramped: true,
        ..host.active_style()
    };
    let body = host
        .parse_math_field(&SLOT_ARG_0, "\\of", Some(body_st))
        .await;
    let end_rel = (body.rel_src_start + body.src_len).max(of_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let sem_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Radical {
            deg: Some(rebind_child(deg_item, cmd_sp.rel_start)),
            body: rebind_child(body, cmd_sp.rel_start),
        },
    ));
    host.close_node(marker, Some(&sem_node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node: sem_node,
    })
}

fn eval_stray_of(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    // Outside `\root`, `\of` is not a defined command in MathJax (`Undefined control sequence \of`).
    let cs_display = site.display_name(&ELEM_OF, host);
    let bare = cs_display.strip_prefix('\\').unwrap_or(&cs_display);
    let marker = host.open_node(ID_OF, RoleTag::ROOT, host.lex_mode());
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    (host.registry().hooks.on_undefined_control_seq)(host, bare, sp);
    let item = (host.registry().hooks.malformed_recovery)(&cs_display, sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

// ============================================================================
// 2. Math Accents (Narrow, Wide, AMS Double `Hat`..`Vec`, and `\skew`)
// ============================================================================

fn lookup_accent_by_id(id: ElementId) -> (char, bool, bool) {
    // `(accent_ch, wide, is_double_ams)`
    match id {
        ID_HAT => ('\u{0302}', false, false),
        ID_CHECK => ('\u{030C}', false, false),
        ID_TILDE => ('\u{0303}', false, false),
        ID_ACUTE => ('\u{0301}', false, false),
        ID_GRAVE => ('\u{0300}', false, false),
        ID_DOT => ('\u{0307}', false, false),
        ID_DDOT => ('\u{0308}', false, false),
        ID_BREVE => ('\u{0306}', false, false),
        ID_BAR => ('\u{0304}', false, false),
        ID_VEC => ('\u{20D7}', false, false),
        ID_DDDOT_BASE | ID_DDDOT_AMS => ('\u{20DB}', false, false),
        ID_DDDDOT_BASE | ID_DDDDOT_AMS => ('\u{20DC}', false, false),
        ID_MATHRING => ('\u{030A}', false, false),
        ID_WIDEHAT => ('\u{0302}', true, false),
        ID_WIDETILDE => ('\u{0303}', true, false),
        ID_OVERRIGHTARROW => ('\u{20D7}', true, false),
        ID_OVERLEFTARROW => ('\u{20D6}', true, false),
        ID_OVERLEFTRIGHTARROW => ('\u{20E1}', true, false),
        ID_CAP_HAT => ('\u{0302}', false, true),
        ID_CAP_CHECK => ('\u{030C}', false, true),
        ID_CAP_TILDE => ('\u{0303}', false, true),
        ID_CAP_ACUTE => ('\u{0301}', false, true),
        ID_CAP_GRAVE => ('\u{0300}', false, true),
        ID_CAP_DOT => ('\u{0307}', false, true),
        ID_CAP_DDOT => ('\u{0308}', false, true),
        ID_CAP_BREVE => ('\u{0306}', false, true),
        ID_CAP_BAR => ('\u{0304}', false, true),
        ID_CAP_VEC => ('\u{20D7}', false, true),
        _ => ('\u{0302}', false, false),
    }
}

fn lookup_accent_by_cs(cs: &str) -> Option<(char, bool)> {
    crate::symbols::accent_command(cs).or_else(|| {
        Some(match cs {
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
    })
}

async fn eval_accent(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_HAT);
    let cs_display = site.display_name(spec, host);
    let (accent_ch, wide, is_double) = lookup_accent_by_id(site.elem_id);

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let body = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let mut inner_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Accent {
            accent_ch,
            wide,
            body: rebind_child(body, cmd_sp.rel_start),
        },
    ));
    if is_double {
        inner_node = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Accent {
                accent_ch,
                wide: false,
                body: SemanticItem {
                    rel_src_start: 0,
                    src_len: total_len,
                    node: inner_node,
                },
            },
        ));
    }

    host.close_node(marker, Some(&inner_node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node: inner_node,
    })
}

async fn eval_skew(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_SKEW, host);
    let marker = host.open_node(ID_SKEW, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((mu_raw, mu_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Number).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let mu_trimmed = mu_raw.trim();
    let Some(mu_dim) = parse_tex_dimen_str(&format!("{mu_trimmed}mu")) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_DIM_OR_UNITS,
            "Missing dimension or its units for \\mkern",
            mu_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    };
    let neg_mu_dim = SemDim {
        value: -mu_dim.value,
        unit: mu_dim.unit,
    };

    let Some((acc_atoms, acc_sp)) = read_raw_undelimited_atoms(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };
    let sig_acc: Vec<&VirtualAtom> = acc_atoms.iter().filter(|a| !a.kind.is_trivia()).collect();
    let mut direct_accents: Option<Vec<(char, bool)>> = (!sig_acc.is_empty()).then(Vec::new);
    if let Some(ref mut acc_vec) = direct_accents {
        for a in &sig_acc {
            if a.kind == LexAtomKind::ControlWord {
                let cs = a
                    .text
                    .as_str()
                    .strip_prefix('\\')
                    .unwrap_or(a.text.as_str());
                if let Some(pair) = lookup_accent_by_cs(cs) {
                    acc_vec.push(pair);
                    continue;
                }
            }
            direct_accents = None;
            break;
        }
    }

    if let Some(acc_chain) = direct_accents {
        let arg3 = host.parse_math_field(&SLOT_ARG_2, &cs_display, None).await;
        let end_rel = (arg3.rel_src_start + arg3.src_len)
            .max(acc_sp.end())
            .max(cmd_sp.end());
        let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
        let arg3_rel = arg3.rel_src_start.saturating_sub(cmd_sp.rel_start);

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
        let node = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([cur_item, neg_kern]),
                is_brace_scope: true,
                edit_zone: true,
            },
        ));
        host.close_node(marker, Some(&node));
        return Some(SemanticItem {
            rel_src_start: cmd_sp.rel_start,
            src_len: total_len,
            node,
        });
    }

    // General TeX fallback (`{{#2{#3\mkern#1mu}\mkern-#1mu}}` via `SpliceFrame`):
    let Some((arg3_atoms, arg3_sp)) = read_raw_undelimited_atoms(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };
    let tot_sp = cmd_sp.cover(mu_sp).cover(acc_sp).cover(arg3_sp);
    let mut spliced = Vec::with_capacity(acc_atoms.len() + arg3_atoms.len() + 10);
    spliced.push(VirtualAtom::plain(LexAtomKind::OpenBrace, "{", tot_sp));
    spliced.push(VirtualAtom::plain(LexAtomKind::OpenBrace, "{", tot_sp));
    spliced.extend(acc_atoms);
    spliced.push(VirtualAtom::plain(LexAtomKind::OpenBrace, "{", tot_sp));
    spliced.extend(arg3_atoms);
    spliced.extend(crate::parse::tokenize_virtual_atoms(
        &format!("\\mkern{{{mu_trimmed}mu}}"),
        LexMode::Math,
        tot_sp,
    ));
    spliced.push(VirtualAtom::plain(LexAtomKind::CloseBrace, "}", tot_sp));
    spliced.extend(crate::parse::tokenize_virtual_atoms(
        &format!("\\mkern{{-{mu_trimmed}mu}}"),
        LexMode::Math,
        tot_sp,
    ));
    spliced.push(VirtualAtom::plain(LexAtomKind::CloseBrace, "}", tot_sp));
    spliced.push(VirtualAtom::plain(LexAtomKind::CloseBrace, "}", tot_sp));

    let byte_len: u32 = spliced.iter().map(|a| a.text.as_str().len() as u32).sum();
    host.close_node(marker, None);
    host.push_continuation_splice(HostSpliceFrame {
        atoms: spliced.into(),
        idx: 0,
        call_span: tot_sp,
        def_id: None,
        byte_len,
        isolated_eof: false,
        after_eof_atom: None,
    });
    None
}

// ============================================================================
// 3. Horizontal Lines & Braces (`\overline`, `\underline`, `\overbrace`..`\underleftrightarrow`)
// ============================================================================

async fn eval_bar_line(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_over = site.elem_id == ID_OVERLINE;
    let spec = if is_over {
        &ELEM_OVERLINE
    } else {
        &ELEM_UNDERLINE
    };
    let cs_display = site.display_name(spec, host);
    let cur_mode = host.lex_mode();
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, cur_mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let body = if cur_mode == LexMode::Text {
        let font = match host.active_style().font {
            FontChoice::DefaultMath => FontChoice::Roman,
            other => other,
        };
        let Some(b) =
            super::text::parse_text_argument(host, &cs_display, font, RoleTag::ARG_0).await
        else {
            host.close_node(marker, None);
            return None;
        };
        b
    } else {
        let child_st = if is_over {
            Some(ScopeStyle {
                in_text: false,
                cramped: true,
                ..host.active_style()
            })
        } else {
            None
        };
        host.parse_math_field(&SLOT_ARG_0, &cs_display, child_st)
            .await
    };

    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::BarLine {
            over: is_over,
            body: rebind_child(body, cmd_sp.rel_start),
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_horiz_brace(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_OVERBRACE);
    let cs_display = site.display_name(spec, host);
    let (ch, over, limits) = match site.elem_id {
        ID_OVERBRACE => ('\u{23DE}', true, true),
        ID_UNDERBRACE => ('\u{23DF}', false, true),
        ID_OVERPAREN => ('\u{23DC}', true, false),
        ID_UNDERPAREN => ('\u{23DD}', false, false),
        ID_UNDERRIGHTARROW => ('\u{2192}', false, false),
        ID_UNDERLEFTARROW => ('\u{2190}', false, false),
        _ => ('\u{2194}', false, false),
    };
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let body = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::HorizBrace {
            ch,
            over,
            is_square_bracket: false,
            limits,
            rule_thickness: None,
            arm_len: None,
            body: rebind_child(body, cmd_sp.rel_start),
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
// 4. Stacks, `\buildrel..\over`, Extensible Arrows, `\sideset`, `centernot`
// ============================================================================

fn script_level_style(host: &Host<'_, '_>) -> ScopeStyle {
    let cur = host.active_style();
    ScopeStyle {
        in_text: false,
        math_level: match cur.math_level {
            MathLevel::Disp | MathLevel::Inline => MathLevel::Script,
            MathLevel::Script | MathLevel::SubScript => MathLevel::SubScript,
        },
        ..cur
    }
}

pub(crate) fn infer_item_atom_class(node: &SemanticNode) -> SemAtomClass {
    match &node.kind {
        SemanticKind::Sym { class, .. }
        | SemanticKind::FixedDelim { class, .. }
        | SemanticKind::Stack { class, .. }
        | SemanticKind::Boxed { class, .. }
        | SemanticKind::Strike { class, .. }
        | SemanticKind::ClassOverride { class, .. }
        | SemanticKind::CenterOver { class, .. } => *class,
        SemanticKind::Enclose(enc) => enc.class,
        SemanticKind::OpAtom { .. }
        | SemanticKind::SideSet { .. }
        | SemanticKind::HorizBrace { limits: true, .. } => SemAtomClass::Op,
        SemanticKind::ExtArrow { .. } => SemAtomClass::Rel,
        SemanticKind::Frac { .. } | SemanticKind::DelimGroup { .. } => SemAtomClass::Inner,
        SemanticKind::Scripts {
            base,
            is_prescript: false,
            ..
        } => infer_item_atom_class(&base.node),
        SemanticKind::Row {
            items,
            is_brace_scope: false,
            ..
        } if items.len() == 1 => infer_item_atom_class(&items[0].node),
        _ => SemAtomClass::Ord,
    }
}

async fn eval_stack(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_OVERSET);
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let sub_st = script_level_style(host);

    let (over, under, base, forced_cls) = match site.elem_id {
        ID_OVERSET => {
            let o = host
                .parse_math_field(&SLOT_ARG_0, &cs_display, Some(sub_st))
                .await;
            let b = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;
            let cls = infer_item_atom_class(&b.node);
            (Some(o), None, b, cls)
        }
        ID_UNDERSET => {
            let u = host
                .parse_math_field(&SLOT_ARG_0, &cs_display, Some(sub_st))
                .await;
            let b = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;
            let cls = infer_item_atom_class(&b.node);
            (None, Some(u), b, cls)
        }
        ID_OVERUNDERSET => {
            let o = host
                .parse_math_field(&SLOT_ARG_0, &cs_display, Some(sub_st))
                .await;
            let u = host
                .parse_math_field(&SLOT_ARG_1, &cs_display, Some(sub_st))
                .await;
            let b = host.parse_math_field(&SLOT_ARG_2, &cs_display, None).await;
            let cls = infer_item_atom_class(&b.node);
            (Some(o), Some(u), b, cls)
        }
        ID_STACKREL => {
            let o = host
                .parse_math_field(&SLOT_ARG_0, &cs_display, Some(sub_st))
                .await;
            let b = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;
            (Some(o), None, b, SemAtomClass::Rel)
        }
        _ => {
            // `ID_STACKBIN`
            let o = host
                .parse_math_field(&SLOT_ARG_0, &cs_display, Some(sub_st))
                .await;
            let b = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;
            (Some(o), None, b, SemAtomClass::Bin)
        }
    };

    let mut end_rel = (base.rel_src_start + base.src_len).max(cmd_sp.end());
    if let Some(ref o) = over {
        end_rel = end_rel.max(o.rel_src_start + o.src_len);
    }
    if let Some(ref u) = under {
        end_rel = end_rel.max(u.rel_src_start + u.src_len);
    }
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Stack {
            base: rebind_child(base, cmd_sp.rel_start),
            over: over.map(|o| rebind_child(o, cmd_sp.rel_start)),
            under: under.map(|u| rebind_child(u, cmd_sp.rel_start)),
            class: forced_cls,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_buildrel(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_BUILDREL, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let sub_st = script_level_style(host);

    let prev_mode = host.enter_scoped_group(sub_st, LexMode::Math, true, false);
    let outcome = host
        .continue_group_until(StopCond::ClosingOrBarrier {
            closing: None,
            barriers: BarrierMask::OVER_SPLIT,
        })
        .await;
    let mut over_items = host.exit_scoped_group(prev_mode, true);

    let over_bar_sp = match outcome {
        StopOutcome::Barrier { span, cs_name, .. } if cs_name.as_ref() == "over" => span,
        _ => {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::TOKEN_NOT_FOUND_FOR_COMMAND,
                "Could not find \\over for \\buildrel",
                cmd_sp,
                off,
            );
            host.close_node(marker, None);
            return None;
        }
    };

    let o_start = over_items.first().map_or(cmd_sp.end(), |f| f.rel_src_start);
    let o_end = over_items
        .last()
        .map_or(over_bar_sp.rel_start, |l| l.rel_src_start + l.src_len)
        .max(o_start);
    let o_len = o_end.saturating_sub(o_start);
    for it in &mut over_items {
        it.rel_src_start = it.rel_src_start.saturating_sub(o_start);
    }
    let over_item = SemanticItem {
        rel_src_start: o_start,
        src_len: o_len,
        node: Arc::new(SemanticNode::new(
            o_len,
            SemanticKind::Row {
                items: over_items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        )),
    };

    let base = host.parse_math_field(&SLOT_ARG_1, "\\over", None).await;
    let end_rel = (base.rel_src_start + base.src_len).max(over_bar_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Stack {
            base: rebind_child(base, cmd_sp.rel_start),
            over: Some(rebind_child(over_item, cmd_sp.rel_start)),
            under: None,
            class: SemAtomClass::Rel,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_ext_arrow(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_right = site.elem_id == ID_XRIGHTARROW;
    let spec = if is_right {
        &ELEM_XRIGHTARROW
    } else {
        &ELEM_XLEFTARROW
    };
    let cs_display = site.display_name(spec, host);
    let arrow_ch = if is_right { '\u{2192}' } else { '\u{2190}' };

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let sub_st = script_level_style(host);

    let prev_mode = host.enter_scoped_group(sub_st, LexMode::Math, true, false);
    let opt_res = host
        .parse_opt_bracket_checked(&SLOT_OPT_0, &cs_display)
        .await;
    let _ = host.exit_scoped_group(prev_mode, true);
    let Ok(under_bs) = opt_res else {
        host.close_node(marker, None);
        return None;
    };

    let under_opt = under_bs.map(|mut bs| {
        let u_start = bs.inner_span.rel_start;
        let u_len = bs.inner_span.len;
        for it in &mut bs.items {
            it.rel_src_start = it.rel_src_start.saturating_sub(u_start);
        }
        SemanticItem {
            rel_src_start: u_start,
            src_len: u_len,
            node: Arc::new(SemanticNode::new(
                u_len,
                SemanticKind::Row {
                    items: bs.items.into(),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            )),
        }
    });

    let over = host
        .parse_math_field(&SLOT_ARG_0, &cs_display, Some(sub_st))
        .await;
    let end_rel = (over.rel_src_start + over.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::ExtArrow {
            arrow_ch,
            over: Some(rebind_child(over, cmd_sp.rel_start)),
            under: under_opt.map(|u| rebind_child(u, cmd_sp.rel_start)),
            min_width_em: ONE_EM,
            custom_kerns_mu: None,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

fn extract_first_scripts(
    mut cur: &SemanticNode,
    mut acc_rel: u32,
) -> Option<(Option<SemanticItem>, Option<SemanticItem>)> {
    #[derive(Copy, Clone)]
    struct BoxWrap {
        ink: crate::ir::PaintToken,
        surface: crate::ir::PaintToken,
        border_ink: crate::ir::PaintToken,
        border_thickness: SemDim,
        border_dashed: bool,
        border_sides: u8,
        padding: SemDim,
        width_override: Option<SemDim>,
        placement: crate::semantic::ColPlacement,
        class: SemAtomClass,
    }
    let mut wraps: Vec<BoxWrap> = Vec::new();
    loop {
        match &cur.kind {
            SemanticKind::Scripts { sup, sub, .. } => {
                let shift = |opt: &Option<SemanticItem>| {
                    opt.as_ref().map(|s| {
                        let mut item = SemanticItem {
                            rel_src_start: acc_rel.saturating_add(s.rel_src_start),
                            src_len: s.src_len,
                            node: Arc::clone(&s.node),
                        };
                        for w in wraps.iter().rev() {
                            let rel = item.rel_src_start;
                            let len = item.src_len;
                            let mut inner = item;
                            inner.rel_src_start = 0;
                            item = SemanticItem {
                                rel_src_start: rel,
                                src_len: len,
                                node: Arc::new(SemanticNode::new(
                                    len,
                                    SemanticKind::Boxed {
                                        body: inner,
                                        ink: w.ink,
                                        surface: w.surface,
                                        border_ink: w.border_ink,
                                        border_thickness: w.border_thickness,
                                        border_dashed: w.border_dashed,
                                        border_sides: w.border_sides,
                                        padding: w.padding,
                                        width_override: w.width_override,
                                        placement: w.placement,
                                        class: w.class,
                                    },
                                )),
                            };
                        }
                        item
                    })
                };
                return Some((shift(sup), shift(sub)));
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
                wraps.push(BoxWrap {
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
                acc_rel = acc_rel.saturating_add(body.rel_src_start);
                cur = &body.node;
            }
            SemanticKind::Row { items, .. } if items.len() == 1 => {
                acc_rel = acc_rel.saturating_add(items[0].rel_src_start);
                cur = &items[0].node;
            }
            _ => return None,
        }
    }
}

async fn eval_sideset(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_SIDESET, host);
    let marker = host.open_node(ID_SIDESET, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let left_grp = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let right_grp = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;
    let op = host.parse_math_field(&SLOT_ARG_2, &cs_display, None).await;

    let end_rel = (op.rel_src_start + op.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let (left_sup, left_sub) = extract_first_scripts(
        &left_grp.node,
        left_grp.rel_src_start.saturating_sub(cmd_sp.rel_start),
    )
    .unwrap_or((None, None));
    let (right_sup, right_sub) = extract_first_scripts(
        &right_grp.node,
        right_grp.rel_src_start.saturating_sub(cmd_sp.rel_start),
    )
    .unwrap_or((None, None));

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::SideSet {
            left_sup,
            left_sub,
            right_sup,
            right_sub,
            op: rebind_child(op, cmd_sp.rel_start),
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_center_over(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_not = site.elem_id == ID_CENTERNOT;
    let spec = if is_not {
        &ELEM_CENTERNOT
    } else {
        &ELEM_CENTEROVER
    };
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let base = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let over = if is_not {
        make_sym_item(
            host,
            '\u{29F8}',
            SemAtomClass::Ord,
            SymKind::Fixed,
            RelSpan::new(cmd_sp.rel_start, 0),
        )
    } else {
        host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await
    };

    let end_rel = (over.rel_src_start + over.src_len)
        .max(base.rel_src_start + base.src_len)
        .max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let class = if is_not {
        SemAtomClass::Rel
    } else {
        centered_class(&base.node)
    };

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::CenterOver {
            base: rebind_child(base, cmd_sp.rel_start),
            over: rebind_child(over, cmd_sp.rel_start),
            class,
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
// Static `ElementSpec` Descriptors
// ============================================================================

pub(crate) static ELEM_SQRT: ElementSpec = ElementSpec {
    id: ID_SQRT,
    debug_name: "sqrt",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("sqrt")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_sqrt),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_UPROOT: ElementSpec = ElementSpec {
    id: ID_UPROOT,
    debug_name: "uproot",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("uproot")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_move_root),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_LEFTROOT: ElementSpec = ElementSpec {
    id: ID_LEFTROOT,
    debug_name: "leftroot",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("leftroot")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_move_root),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_ROOT: ElementSpec = ElementSpec {
    id: ID_ROOT,
    debug_name: "root",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("root")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_root_of),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_OF: ElementSpec = ElementSpec {
    id: ID_OF,
    debug_name: "of",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("of")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::OF,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_stray_of),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_SKEW: ElementSpec = ElementSpec {
    id: ID_SKEW,
    debug_name: "skew",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("skew")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_skew),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_OVERLINE: ElementSpec = ElementSpec {
    id: ID_OVERLINE,
    debug_name: "overline",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("overline")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_bar_line),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_UNDERLINE: ElementSpec = ElementSpec {
    id: ID_UNDERLINE,
    debug_name: "underline",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("underline")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_bar_line),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

macro_rules! def_horiz_brace_spec {
    ($static_ident:ident, $id:expr, $cs:literal) => {
        pub(crate) static $static_ident: ElementSpec = ElementSpec {
            id: $id,
            debug_name: $cs,
            package: PKG_BASE,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_horiz_brace),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_horiz_brace_spec!(ELEM_OVERBRACE, ID_OVERBRACE, "overbrace");
def_horiz_brace_spec!(ELEM_UNDERBRACE, ID_UNDERBRACE, "underbrace");
def_horiz_brace_spec!(ELEM_OVERPAREN, ID_OVERPAREN, "overparen");
def_horiz_brace_spec!(ELEM_UNDERPAREN, ID_UNDERPAREN, "underparen");
def_horiz_brace_spec!(ELEM_UNDERLEFTARROW, ID_UNDERLEFTARROW, "underleftarrow");
def_horiz_brace_spec!(ELEM_UNDERRIGHTARROW, ID_UNDERRIGHTARROW, "underrightarrow");
def_horiz_brace_spec!(
    ELEM_UNDERLEFTRIGHTARROW,
    ID_UNDERLEFTRIGHTARROW,
    "underleftrightarrow"
);

macro_rules! def_stack_spec {
    ($static_ident:ident, $id:expr, $cs:literal, $slots:expr) => {
        pub(crate) static $static_ident: ElementSpec = ElementSpec {
            id: $id,
            debug_name: $cs,
            package: PKG_BASE,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: $slots,
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_stack),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_stack_spec!(
    ELEM_OVERSET,
    ID_OVERSET,
    "overset",
    &[SLOT_ARG_0, SLOT_ARG_1]
);
def_stack_spec!(
    ELEM_UNDERSET,
    ID_UNDERSET,
    "underset",
    &[SLOT_ARG_0, SLOT_ARG_1]
);
def_stack_spec!(
    ELEM_OVERUNDERSET,
    ID_OVERUNDERSET,
    "overunderset",
    &[SLOT_ARG_0, SLOT_ARG_1, SLOT_ARG_2]
);
def_stack_spec!(
    ELEM_STACKREL,
    ID_STACKREL,
    "stackrel",
    &[SLOT_ARG_0, SLOT_ARG_1]
);
def_stack_spec!(
    ELEM_STACKBIN,
    ID_STACKBIN,
    "stackbin",
    &[SLOT_ARG_0, SLOT_ARG_1]
);

pub(crate) static ELEM_BUILDREL: ElementSpec = ElementSpec {
    id: ID_BUILDREL,
    debug_name: "buildrel",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("buildrel")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_buildrel),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_XRIGHTARROW: ElementSpec = ElementSpec {
    id: ID_XRIGHTARROW,
    debug_name: "xrightarrow",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("xrightarrow")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_ext_arrow),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_XLEFTARROW: ElementSpec = ElementSpec {
    id: ID_XLEFTARROW,
    debug_name: "xleftarrow",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("xleftarrow")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_ext_arrow),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_SIDESET: ElementSpec = ElementSpec {
    id: ID_SIDESET,
    debug_name: "sideset",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("sideset")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_sideset),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_CENTERNOT: ElementSpec = ElementSpec {
    id: ID_CENTERNOT,
    debug_name: "centernot",
    package: PKG_CENTERNOT,
    triggers: &[TriggerPattern::ControlSeq("centernot")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_center_over),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_CENTEROVER: ElementSpec = ElementSpec {
    id: ID_CENTEROVER,
    debug_name: "centerOver",
    package: PKG_CENTERNOT,
    triggers: &[TriggerPattern::ControlSeq("centerOver")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_center_over),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static CENTERNOT_ELEMENTS: &[&ElementSpec] = &[&ELEM_CENTERNOT, &ELEM_CENTEROVER];

macro_rules! def_accent_spec {
    ($static_ident:ident, $id:expr, $pkg:expr, $cs:literal) => {
        pub(crate) static $static_ident: ElementSpec = ElementSpec {
            id: $id,
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_accent),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_accent_spec!(ELEM_HAT, ID_HAT, PKG_BASE, "hat");
def_accent_spec!(ELEM_CHECK, ID_CHECK, PKG_BASE, "check");
def_accent_spec!(ELEM_TILDE, ID_TILDE, PKG_BASE, "tilde");
def_accent_spec!(ELEM_ACUTE, ID_ACUTE, PKG_BASE, "acute");
def_accent_spec!(ELEM_GRAVE, ID_GRAVE, PKG_BASE, "grave");
def_accent_spec!(ELEM_DOT, ID_DOT, PKG_BASE, "dot");
def_accent_spec!(ELEM_DDOT, ID_DDOT, PKG_BASE, "ddot");
def_accent_spec!(ELEM_BREVE, ID_BREVE, PKG_BASE, "breve");
def_accent_spec!(ELEM_BAR, ID_BAR, PKG_BASE, "bar");
def_accent_spec!(ELEM_VEC, ID_VEC, PKG_BASE, "vec");
def_accent_spec!(ELEM_DDDOT_BASE, ID_DDDOT_BASE, PKG_BASE, "dddot");
def_accent_spec!(ELEM_DDDDOT_BASE, ID_DDDDOT_BASE, PKG_BASE, "ddddot");
def_accent_spec!(ELEM_WIDEHAT, ID_WIDEHAT, PKG_BASE, "widehat");
def_accent_spec!(ELEM_WIDETILDE, ID_WIDETILDE, PKG_BASE, "widetilde");
def_accent_spec!(
    ELEM_OVERRIGHTARROW,
    ID_OVERRIGHTARROW,
    PKG_BASE,
    "overrightarrow"
);
def_accent_spec!(
    ELEM_OVERLEFTARROW,
    ID_OVERLEFTARROW,
    PKG_BASE,
    "overleftarrow"
);
def_accent_spec!(
    ELEM_OVERLEFTRIGHTARROW,
    ID_OVERLEFTRIGHTARROW,
    PKG_BASE,
    "overleftrightarrow"
);

def_accent_spec!(ELEM_MATHRING, ID_MATHRING, PKG_AMS, "mathring");
def_accent_spec!(ELEM_DDDOT_AMS, ID_DDDOT_AMS, PKG_AMS, "dddot");
def_accent_spec!(ELEM_DDDDOT_AMS, ID_DDDDOT_AMS, PKG_AMS, "ddddot");
def_accent_spec!(ELEM_CAP_HAT, ID_CAP_HAT, PKG_AMS, "Hat");
def_accent_spec!(ELEM_CAP_CHECK, ID_CAP_CHECK, PKG_AMS, "Check");
def_accent_spec!(ELEM_CAP_TILDE, ID_CAP_TILDE, PKG_AMS, "Tilde");
def_accent_spec!(ELEM_CAP_ACUTE, ID_CAP_ACUTE, PKG_AMS, "Acute");
def_accent_spec!(ELEM_CAP_GRAVE, ID_CAP_GRAVE, PKG_AMS, "Grave");
def_accent_spec!(ELEM_CAP_DOT, ID_CAP_DOT, PKG_AMS, "Dot");
def_accent_spec!(ELEM_CAP_DDOT, ID_CAP_DDOT, PKG_AMS, "Ddot");
def_accent_spec!(ELEM_CAP_BREVE, ID_CAP_BREVE, PKG_AMS, "Breve");
def_accent_spec!(ELEM_CAP_BAR, ID_CAP_BAR, PKG_AMS, "Bar");
def_accent_spec!(ELEM_CAP_VEC, ID_CAP_VEC, PKG_AMS, "Vec");
