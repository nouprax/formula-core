//! Box, color-box, phantom/smash, `bbox`, `cancel`, and `enclose` elements (`ElementId` `240..300`).

use std::sync::Arc;

use crate::enclose_util::{BboxOptions, EncloseError, EncloseOptions};
use crate::ir::{ONE_PT, PaintToken, SLANT_CROSS, SLANT_DOWN, SLANT_UP, em_from_f32, em_ratio};
use crate::parse::element::{
    ElementAlgebra, ElementDoc, ElementId, ElementLspHooks, ElementRole, ElementSpec, LexMode,
    ModeMask, RoleTag, SemTokClass, TriggerPattern, TriggerSite, stacked_element,
};
use crate::parse::host::{Host, ScopeStyle};
use crate::parse::notice::{ErrorId, RelSpan};
use crate::semantic::{
    ColPlacement, EncloseSpec, FontChoice, MathLevel, SemAtomClass, SemDim, SemanticItem,
    SemanticKind, SemanticNode, StrokeKind,
};

use super::radicals_accents::infer_item_atom_class;
use super::{
    PKG_AMS, PKG_BASE, PKG_BBOX, PKG_CANCEL, PKG_COLOR, PKG_ENCLOSE, SLOT_ARG_0, SLOT_ARG_1,
    SLOT_ARG_2, SLOT_OPT_0, SLOT_OPT_1, color_to_paint_token, defs, parse_tex_dimen_str,
    read_raw_arg_text_checked, read_raw_opt_bracket_checked, rebind_child,
    resolve_color_spec_checked, symbols_switches,
};

const ID_BOXED_BASE: ElementId = ElementId(240);
const ID_BOXED_AMS: ElementId = ElementId(241);
const ID_FBOX: ElementId = ElementId(242);
const ID_FRAMEBOX: ElementId = ElementId(243);
const ID_MAKEBOX: ElementId = ElementId(244);

const ID_COLORBOX: ElementId = ElementId(245);
const ID_FCOLORBOX: ElementId = ElementId(246);
const ID_BBOX: ElementId = ElementId(247);

const ID_SMASH: ElementId = ElementId(250);
const ID_PHANTOM: ElementId = ElementId(251);
const ID_HPHANTOM: ElementId = ElementId(252);
const ID_VPHANTOM: ElementId = ElementId(253);

const ID_CANCEL: ElementId = ElementId(255);
const ID_BCANCEL: ElementId = ElementId(256);
const ID_XCANCEL: ElementId = ElementId(257);
const ID_CANCELTO: ElementId = ElementId(258);
const ID_ENCLOSE: ElementId = ElementId(259);

fn map_enclose_error_id(id_str: &'static str) -> ErrorId {
    match id_str {
        "MissingDimOrUnits" => ErrorId::MISSING_DIM_OR_UNITS,
        "ExtraCloseMissingOpen" => ErrorId::EXTRA_CLOSE_MISSING_OPEN,
        "ExtraOpenMissingClose" => ErrorId::EXTRA_OPEN_MISSING_CLOSE,
        "MultipleBBoxProperty" => ErrorId::MULTIPLE_BBOX_PROPERTY,
        "BBox" => ErrorId::BBOX_STYLE,
        _ => ErrorId(id_str),
    }
}

fn emit_enclose_err(host: &mut Host<'_, '_>, err: EncloseError, sp: RelSpan) {
    let off = host.last_rel_end();
    host.emit_strict_error(map_enclose_error_id(err.id), err.message, sp, off);
}

// ============================================================================
// 1. `\boxed`, `\fbox`, `\framebox`, `\makebox`
// ============================================================================

async fn eval_standard_box(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_BOXED_BASE);
    let cs_display = site.display_name(spec, host);
    let is_boxed = matches!(site.elem_id, ID_BOXED_BASE | ID_BOXED_AMS);
    let has_border = matches!(
        site.elem_id,
        ID_BOXED_BASE | ID_BOXED_AMS | ID_FBOX | ID_FRAMEBOX
    );
    let has_opts = matches!(site.elem_id, ID_FRAMEBOX | ID_MAKEBOX);

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let mut width_override = None;
    let mut placement = ColPlacement::Mid;
    if has_opts {
        let Ok(w_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
            host.close_node(marker, None);
            return None;
        };
        if let Some((w_raw, w_sp)) = w_opt {
            let Ok(pos_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_1)
            else {
                host.close_node(marker, None);
                return None;
            };
            let w_trimmed = w_raw.trim();
            if !w_trimmed.is_empty() {
                let Some(dim) = parse_tex_dimen_str(w_trimmed) else {
                    let off = host.last_rel_end();
                    host.emit_strict_error(
                        ErrorId::MISSING_DIM_OR_UNITS,
                        format!("Missing dimension or its units for {cs_display}"),
                        w_sp,
                        off,
                    );
                    host.close_node(marker, None);
                    return None;
                };
                width_override = Some(dim);
            }
            if let Some((pos_raw, _)) = pos_opt {
                placement = match pos_raw.trim() {
                    "l" => ColPlacement::Start,
                    "r" => ColPlacement::End,
                    _ => ColPlacement::Mid,
                };
            }
        }
    }

    let mut body = if is_boxed {
        let child_st = ScopeStyle {
            in_text: false,
            math_level: MathLevel::Disp,
            cramped: false,
            font: FontChoice::DefaultMath,
            bold_mode: false,
            ..host.active_style()
        };
        host.parse_math_field(&SLOT_ARG_0, &cs_display, Some(child_st))
            .await
    } else {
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
    };

    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    if is_boxed {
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
        let mut seq = Vec::new();
        match &body.node.kind {
            SemanticKind::Row { items, .. } => {
                seq.push(dsw);
                seq.extend(items.iter().cloned());
            }
            _ => {
                seq.push(dsw);
                seq.push(SemanticItem {
                    rel_src_start: 0,
                    src_len: body.src_len,
                    node: Arc::clone(&body.node),
                });
            }
        }
        body.node = Arc::new(SemanticNode::new(
            body.src_len,
            SemanticKind::Row {
                items: seq.into(),
                is_brace_scope: true,
                edit_zone: true,
            },
        ));
    }

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Boxed {
            body: rebind_child(body, cmd_sp.rel_start),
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
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

// ============================================================================
// 2. `\colorbox`, `\fcolorbox`, `\bbox`
// ============================================================================

async fn eval_colorbox(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_framed = site.elem_id == ID_FCOLORBOX;
    let spec = if is_framed {
        &ELEM_FCOLORBOX
    } else {
        &ELEM_COLORBOX
    };
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Ok(m1_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let Some((c1_raw, c1_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::ColorName).await
    else {
        host.close_node(marker, None);
        return None;
    };

    let (border_paint, bg_paint, border_thickness) = if is_framed {
        let Ok(m2_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_1) else {
            host.close_node(marker, None);
            return None;
        };
        let Some((c2_raw, c2_sp)) =
            read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_1, SemTokClass::ColorName)
                .await
        else {
            host.close_node(marker, None);
            return None;
        };
        let m1_str = m1_opt.as_ref().map(|(s, _)| s.as_str());
        let m2_str = m2_opt.as_ref().map(|(s, _)| s.as_str()).or(m1_str);
        let Some(bp) = resolve_color_spec_checked(host, m1_str, &c1_raw, c1_sp) else {
            host.close_node(marker, None);
            return None;
        };
        let Some(bgp) = resolve_color_spec_checked(host, m2_str, &c2_raw, c2_sp) else {
            host.close_node(marker, None);
            return None;
        };
        (bp, bgp, SemDim::fixed_em(em_ratio(ONE_PT, 2, 5)))
    } else {
        let m1_str = m1_opt.as_ref().map(|(s, _)| s.as_str());
        let Some(bgp) = resolve_color_spec_checked(host, m1_str, &c1_raw, c1_sp) else {
            host.close_node(marker, None);
            return None;
        };
        (PaintToken::Inherit, bgp, SemDim::ZERO)
    };

    let Some(body) =
        super::text::parse_text_argument(host, &cs_display, FontChoice::Roman, RoleTag::ARG_2)
            .await
    else {
        host.close_node(marker, None);
        return None;
    };

    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Boxed {
            body: rebind_child(body, cmd_sp.rel_start),
            ink: PaintToken::Inherit,
            surface: bg_paint,
            border_ink: border_paint,
            border_thickness,
            border_dashed: false,
            border_sides: 0x0F,
            padding: SemDim::fixed_em(3 * ONE_PT),
            width_override: None,
            placement: ColPlacement::Mid,
            class: SemAtomClass::Ord,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_bbox(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_BBOX, host);
    let marker = host.open_node(ID_BBOX, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Ok(opt_res) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let mut bbox_opts = BboxOptions::default();
    if let Some((raw_opts, opt_sp)) = opt_res {
        // Note: MathJax parses `[options]` after reading `{math}` OR before? Wait: if `[options]` is invalid AND `{math}` is present:
        // Let's check: in MathJax `BboxMethods.BBox`, `GetBrackets` runs, then `ParseArg`, then option validation!
        let body = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
        match BboxOptions::read(&raw_opts) {
            Ok(parsed) => bbox_opts = parsed,
            Err(e) => {
                emit_enclose_err(host, e, opt_sp);
                host.close_node(marker, None);
                return None;
            }
        }
        return finish_bbox_item(host, marker, cmd_sp, bbox_opts, body);
    }

    let body = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    finish_bbox_item(host, marker, cmd_sp, bbox_opts, body)
}

fn finish_bbox_item(
    host: &mut Host<'_, '_>,
    marker: crate::parse::host::HostNodeMarker,
    cmd_sp: RelSpan,
    bbox_opts: BboxOptions,
    body: SemanticItem,
) -> Option<SemanticItem> {
    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let surface = bbox_opts
        .background
        .map_or(PaintToken::Inherit, color_to_paint_token);
    let (border_thickness, border_dashed, border_ink) = match bbox_opts.border.style {
        StrokeKind::None => (SemDim::ZERO, false, PaintToken::Inherit),
        StrokeKind::Solid => (
            bbox_opts.border.width,
            false,
            bbox_opts
                .border
                .color
                .map_or(PaintToken::Inherit, color_to_paint_token),
        ),
        StrokeKind::Dashed => (
            bbox_opts.border.width,
            true,
            bbox_opts
                .border
                .color
                .map_or(PaintToken::Inherit, color_to_paint_token),
        ),
    };
    let cls = infer_item_atom_class(&body.node);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Boxed {
            body: rebind_child(body, cmd_sp.rel_start),
            ink: PaintToken::Inherit,
            surface,
            border_ink,
            border_thickness,
            border_dashed,
            border_sides: 0x0F,
            padding: bbox_opts.padding,
            width_override: None,
            placement: ColPlacement::Mid,
            class: cls,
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
// 3. `\smash` & `\phantom` / `\hphantom` / `\vphantom` (`MATH_AND_TEXT`)
// ============================================================================

async fn parse_dual_mode_body(
    host: &mut Host<'_, '_>,
    cs_display: &str,
    slot: &crate::parse::element::SlotSpec,
) -> Option<SemanticItem> {
    if host.lex_mode() == LexMode::Text {
        let font = match host.active_style().font {
            FontChoice::DefaultMath => FontChoice::Roman,
            other => other,
        };
        super::text::parse_text_argument(host, cs_display, font, slot.role).await
    } else {
        Some(host.parse_math_field(slot, cs_display, None).await)
    }
}

async fn eval_smash(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_SMASH, host);
    let marker = host.open_node(ID_SMASH, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Ok(opt_res) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let (zero_ascent, zero_descent) = match opt_res {
        None => (true, true),
        Some((raw_flag, flag_sp)) => match raw_flag.trim() {
            "t" => (true, false),
            "b" => (false, true),
            "tb" | "bt" | "" => {
                if raw_flag.trim().is_empty() {
                    (false, false)
                } else {
                    (true, true)
                }
            }
            _ => {
                let off = host.last_rel_end();
                host.emit_strict_error(
                    ErrorId::INVALID_SMASH_ARG,
                    format!("Invalid argument to {cs_display}"),
                    flag_sp,
                    off,
                );
                host.close_node(marker, None);
                return None;
            }
        },
    };

    let Some(body) = parse_dual_mode_body(host, &cs_display, &SLOT_ARG_0).await else {
        host.close_node(marker, None);
        return None;
    };
    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Smash {
            body: rebind_child(body, cmd_sp.rel_start),
            zero_ascent,
            zero_descent,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_phantom(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_PHANTOM);
    let cs_display = site.display_name(spec, host);
    let (keep_w, keep_v) = match site.elem_id {
        ID_HPHANTOM => (true, false),
        ID_VPHANTOM => (false, true),
        _ => (true, true),
    };
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some(body) = parse_dual_mode_body(host, &cs_display, &SLOT_ARG_0).await else {
        host.close_node(marker, None);
        return None;
    };
    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Phantom {
            body: rebind_child(body, cmd_sp.rel_start),
            keep_w,
            keep_v,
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
// 4. `\cancel`, `\bcancel`, `\xcancel`, `\cancelto`, `\enclose`
// ============================================================================

async fn eval_cancel(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_CANCEL);
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Ok(opt_res) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };

    let tip = if site.elem_id == ID_CANCELTO {
        Some(host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await)
    } else {
        None
    };
    let body_slot = if site.elem_id == ID_CANCELTO {
        &SLOT_ARG_1
    } else {
        &SLOT_ARG_0
    };
    let body = host.parse_math_field(body_slot, &cs_display, None).await;

    let enc_opts = match opt_res {
        Some((raw_kv, kv_sp)) => match EncloseOptions::read(&raw_kv) {
            Ok(o) => o,
            Err(e) => {
                emit_enclose_err(host, e, kv_sp);
                host.close_node(marker, None);
                return None;
            }
        },
        None => EncloseOptions::default(),
    };

    let dir_mask = match site.elem_id {
        ID_CANCEL | ID_CANCELTO => SLANT_UP,
        ID_BCANCEL => SLANT_DOWN,
        _ => SLANT_CROSS,
    };

    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Strike {
            dir_mask,
            body: rebind_child(body, cmd_sp.rel_start),
            tip: tip.map(|t| rebind_child(t, cmd_sp.rel_start)),
            stroke_thickness: enc_opts.thickness,
            stroke_ink: enc_opts
                .color
                .map_or(PaintToken::Inherit, color_to_paint_token),
            surface: enc_opts
                .background
                .map_or(PaintToken::Inherit, color_to_paint_token),
            padding: enc_opts.padding,
            class: SemAtomClass::Ord,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_enclose(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_ENCLOSE, host);
    let marker = host.open_node(ID_ENCLOSE, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((notations_raw, _)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Ok(opt_res) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let body = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;

    let enc_opts = match opt_res {
        Some((raw_kv, kv_sp)) => match EncloseOptions::read(&raw_kv) {
            Ok(o) => o,
            Err(e) => {
                emit_enclose_err(host, e, kv_sp);
                host.close_node(marker, None);
                return None;
            }
        },
        None => EncloseOptions::default(),
    };

    let ah = enc_opts.arrowhead();
    let arrowhead = [em_from_f32(ah[0]), em_from_f32(ah[1]), em_from_f32(ah[2])];
    let parsed_notations = crate::enclose_util::notations(&notations_raw);
    let cls = infer_item_atom_class(&body.node);

    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Enclose(Box::new(EncloseSpec {
            notations: parsed_notations.into(),
            body: rebind_child(body, cmd_sp.rel_start),
            padding: enc_opts.padding,
            thickness: enc_opts.thickness,
            arrowhead,
            stroke_ink: enc_opts
                .color
                .map_or(PaintToken::Inherit, color_to_paint_token),
            surface: enc_opts
                .background
                .map_or(PaintToken::Inherit, color_to_paint_token),
            class: cls,
        })),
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

pub(crate) static ELEM_BOXED_BASE: ElementSpec = ElementSpec {
    id: ID_BOXED_BASE,
    debug_name: "boxed",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("boxed")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_standard_box),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_BOXED_AMS: ElementSpec = ElementSpec {
    id: ID_BOXED_AMS,
    debug_name: "boxed",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("boxed")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_standard_box),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_FBOX: ElementSpec = ElementSpec {
    id: ID_FBOX,
    debug_name: "fbox",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("fbox")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_standard_box),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_FRAMEBOX: ElementSpec = ElementSpec {
    id: ID_FRAMEBOX,
    debug_name: "framebox",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("framebox")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_OPT_1, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_standard_box),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_MAKEBOX: ElementSpec = ElementSpec {
    id: ID_MAKEBOX,
    debug_name: "makebox",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("makebox")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_OPT_1, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_standard_box),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_COLORBOX: ElementSpec = ElementSpec {
    id: ID_COLORBOX,
    debug_name: "colorbox",
    package: PKG_COLOR,
    triggers: &[TriggerPattern::ControlSeq("colorbox")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_colorbox),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_FCOLORBOX: ElementSpec = ElementSpec {
    id: ID_FCOLORBOX,
    debug_name: "fcolorbox",
    package: PKG_COLOR,
    triggers: &[TriggerPattern::ControlSeq("fcolorbox")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0, SLOT_OPT_1, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_colorbox),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static COLOR_ELEMENTS: &[&ElementSpec] = &[
    &symbols_switches::ELEM_COLOR_V1,
    &symbols_switches::ELEM_TEXTCOLOR,
    &defs::ELEM_DEFINECOLOR,
    &ELEM_COLORBOX,
    &ELEM_FCOLORBOX,
];

static ELEM_BBOX: ElementSpec = ElementSpec {
    id: ID_BBOX,
    debug_name: "bbox",
    package: PKG_BBOX,
    triggers: &[TriggerPattern::ControlSeq("bbox")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_bbox),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static BBOX_ELEMENTS: &[&ElementSpec] = &[&ELEM_BBOX];

pub(crate) static ELEM_SMASH: ElementSpec = ElementSpec {
    id: ID_SMASH,
    debug_name: "smash",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("smash")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_smash),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_PHANTOM: ElementSpec = ElementSpec {
    id: ID_PHANTOM,
    debug_name: "phantom",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("phantom")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_phantom),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_HPHANTOM: ElementSpec = ElementSpec {
    id: ID_HPHANTOM,
    debug_name: "hphantom",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("hphantom")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_phantom),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_VPHANTOM: ElementSpec = ElementSpec {
    id: ID_VPHANTOM,
    debug_name: "vphantom",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("vphantom")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_phantom),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_CANCEL: ElementSpec = ElementSpec {
    id: ID_CANCEL,
    debug_name: "cancel",
    package: PKG_CANCEL,
    triggers: &[TriggerPattern::ControlSeq("cancel")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_cancel),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_BCANCEL: ElementSpec = ElementSpec {
    id: ID_BCANCEL,
    debug_name: "bcancel",
    package: PKG_CANCEL,
    triggers: &[TriggerPattern::ControlSeq("bcancel")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_cancel),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_XCANCEL: ElementSpec = ElementSpec {
    id: ID_XCANCEL,
    debug_name: "xcancel",
    package: PKG_CANCEL,
    triggers: &[TriggerPattern::ControlSeq("xcancel")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_cancel),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_CANCELTO: ElementSpec = ElementSpec {
    id: ID_CANCELTO,
    debug_name: "cancelto",
    package: PKG_CANCEL,
    triggers: &[TriggerPattern::ControlSeq("cancelto")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_cancel),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static CANCEL_ELEMENTS: &[&ElementSpec] =
    &[&ELEM_CANCEL, &ELEM_BCANCEL, &ELEM_XCANCEL, &ELEM_CANCELTO];

static ELEM_ENCLOSE: ElementSpec = ElementSpec {
    id: ID_ENCLOSE,
    debug_name: "enclose",
    package: PKG_ENCLOSE,
    triggers: &[TriggerPattern::ControlSeq("enclose")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_enclose),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ENCLOSE_ELEMENTS: &[&ElementSpec] = &[&ELEM_ENCLOSE];
