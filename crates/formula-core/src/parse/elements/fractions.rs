//! Prefix fractions (`\frac`, `\dfrac`, `\tfrac`, `\cfrac`, `\binom`, `\dbinom`, `\tbinom`, `\genfrac`)
//! and TeX infix `GroupSplit` primitives (`\over`, `\atop`, `\choose`, `\brack`, `\brace`, `\above`,
//! `\overwithdelims`, `\atopwithdelims`, `\abovewithdelims`) (`ElementId` `100..140`).

use std::sync::Arc;

use crate::ir::em_from_f32;
use crate::parse::element::{
    BarrierMask, ElementAlgebra, ElementDispatch, ElementDoc, ElementId, ElementLspHooks,
    ElementRole, ElementSpec, GroupSplitRecord, LexMode, ModeMask, RoleTag, SemTokClass, SlotKind,
    SlotSpec, TriggerPattern, TriggerSite, stacked_element, tex_fraction_split_finalizer,
};
use crate::parse::host::{Host, ScopeStyle};
use crate::parse::notice::ErrorId;
use crate::semantic::{ColPlacement, MathLevel, SemDim, SemanticItem, SemanticKind, SemanticNode};

use super::{
    PKG_AMS, PKG_BASE, SLOT_ARG_0, SLOT_ARG_1, SLOT_OPT_0, parse_tex_dimen_str,
    read_delimiter_token_checked, read_dimen_checked, read_genfrac_delimiter_arg,
    read_raw_arg_text_checked, read_raw_opt_bracket_checked, rebind_child,
};

const ID_FRAC_BASE: ElementId = ElementId(100);
const ID_FRAC_AMS: ElementId = ElementId(101);
const ID_DFRAC: ElementId = ElementId(102);
const ID_TFRAC: ElementId = ElementId(103);
const ID_CFRAC: ElementId = ElementId(104);
const ID_BINOM: ElementId = ElementId(105);
const ID_DBINOM: ElementId = ElementId(106);
const ID_TBINOM: ElementId = ElementId(107);
const ID_GENFRAC: ElementId = ElementId(108);

const ID_OVER: ElementId = ElementId(115);
const ID_ATOP: ElementId = ElementId(116);
const ID_CHOOSE: ElementId = ElementId(117);
const ID_BRACK: ElementId = ElementId(118);
const ID_BRACE: ElementId = ElementId(119);
const ID_ABOVE: ElementId = ElementId(120);
const ID_OVER_WITH_DELIMS: ElementId = ElementId(121);
const ID_ATOP_WITH_DELIMS: ElementId = ElementId(122);
const ID_ABOVE_WITH_DELIMS: ElementId = ElementId(123);

const SLOTS_GENFRAC: &[SlotSpec] = &[
    SlotSpec {
        role: RoleTag::OPEN,
        name: "left_delim",
        kind: SlotKind::DelimToken,
        optional: false,
    },
    SlotSpec {
        role: RoleTag::CLOSE,
        name: "right_delim",
        kind: SlotKind::DelimToken,
        optional: false,
    },
    SlotSpec {
        role: RoleTag::OPT_0,
        name: "thickness",
        kind: SlotKind::Dimen,
        optional: false,
    },
    SlotSpec {
        role: RoleTag::OPT_1,
        name: "mathstyle",
        kind: SlotKind::MandBraceText,
        optional: false,
    },
    SLOT_ARG_0,
    SLOT_ARG_1,
];

fn frac_child_style(parent: ScopeStyle, forced: Option<MathLevel>) -> ScopeStyle {
    let eff = forced.unwrap_or(parent.math_level);
    let next_lvl = match eff {
        MathLevel::Disp => MathLevel::Inline,
        MathLevel::Inline => MathLevel::Script,
        MathLevel::Script | MathLevel::SubScript => MathLevel::SubScript,
    };
    ScopeStyle {
        in_text: false,
        math_level: next_lvl,
        ..parent
    }
}

// ============================================================================
// 1. Prefix Fractions & Binomials
// ============================================================================

async fn eval_prefix_frac(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_FRAC_BASE);
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let mut num_align = ColPlacement::Mid;
    if site.elem_id == ID_CFRAC {
        let Ok(opt_align) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
            host.close_node(marker, None);
            return None;
        };
        if let Some((raw_al, al_sp)) = opt_align {
            match raw_al.trim() {
                // `differences.tsv` row 1: `[l]`, `[r]`, AND `[c]` accepted!
                "l" => num_align = ColPlacement::Start,
                "r" => num_align = ColPlacement::End,
                "c" | "" => num_align = ColPlacement::Mid,
                other => {
                    let off = host.last_rel_end();
                    host.emit_strict_error(
                        ErrorId::ILLEGAL_ALIGN,
                        format!("Illegal alignment specified in {cs_display}"),
                        al_sp,
                        off,
                    );
                    let _ = other;
                    host.close_node(marker, None);
                    return None;
                }
            }
        }
    }

    let (forced_style, rule_thickness, open_delim, close_delim, is_cfrac) = match site.elem_id {
        ID_DFRAC => (Some(MathLevel::Disp), None, None, None, false),
        ID_TFRAC => (Some(MathLevel::Inline), None, None, None, false),
        ID_CFRAC => (Some(MathLevel::Disp), None, None, None, true),
        ID_BINOM => (None, Some(SemDim::ZERO), Some('('), Some(')'), false),
        ID_DBINOM => (
            Some(MathLevel::Disp),
            Some(SemDim::ZERO),
            Some('('),
            Some(')'),
            false,
        ),
        ID_TBINOM => (
            Some(MathLevel::Inline),
            Some(SemDim::ZERO),
            Some('('),
            Some(')'),
            false,
        ),
        _ => (None, None, None, None, false),
    };

    let parent_st = host.active_style();
    let child_st = frac_child_style(parent_st, forced_style);

    let mut num = host
        .parse_math_field(&SLOT_ARG_0, &cs_display, Some(child_st))
        .await;
    let den = host
        .parse_math_field(&SLOT_ARG_1, &cs_display, Some(child_st))
        .await;

    let end_rel = (den.rel_src_start + den.src_len)
        .max(num.rel_src_start + num.src_len)
        .max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    if is_cfrac {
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

    let mut sem_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Frac {
            num: rebind_child(num, cmd_sp.rel_start),
            den: rebind_child(den, cmd_sp.rel_start),
            rule_thickness,
            forced_style,
            size_factor: None,
            frac_ink: None,
            open_delim,
            close_delim,
            num_align,
            den_align: ColPlacement::Mid,
            nice: false,
        },
    ));

    if is_cfrac {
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
            node: sem_node,
        };
        sem_node = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([frac_item, neg_nulldelim]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
    }

    host.close_node(marker, Some(&sem_node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node: sem_node,
    })
}

async fn eval_genfrac(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_GENFRAC, host);
    let marker = host.open_node(ID_GENFRAC, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((open_delim, _)) = read_genfrac_delimiter_arg(host, &cs_display, RoleTag::OPEN).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Some((close_delim, _)) =
        read_genfrac_delimiter_arg(host, &cs_display, RoleTag::CLOSE).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Some((thick_raw, thick_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::OPT_0, SemTokClass::Number).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let rule_thickness = if thick_raw.trim().is_empty() {
        None
    } else {
        let Some(mut d) = parse_tex_dimen_str(&thick_raw) else {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::MISSING_DIM_OR_UNITS,
                format!("Missing dimension or its units for {cs_display}"),
                thick_sp,
                off,
            );
            host.close_node(marker, None);
            return None;
        };
        d.value = d.value.max(0);
        Some(d)
    };

    let Some((style_raw, style_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::OPT_1, SemTokClass::Number).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let forced_style = match style_raw.trim() {
        "" => None,
        "0" => Some(MathLevel::Disp),
        "1" => Some(MathLevel::Inline),
        "2" => Some(MathLevel::Script),
        "3" => Some(MathLevel::SubScript),
        _ => {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::BAD_MATH_STYLE_FOR,
                format!("Bad math style for {cs_display}"),
                style_sp,
                off,
            );
            host.close_node(marker, None);
            return None;
        }
    };

    let child_st = frac_child_style(host.active_style(), forced_style);
    let num = host
        .parse_math_field(&SLOT_ARG_0, &cs_display, Some(child_st))
        .await;
    let den = host
        .parse_math_field(&SLOT_ARG_1, &cs_display, Some(child_st))
        .await;

    let end_rel = (den.rel_src_start + den.src_len)
        .max(num.rel_src_start + num.src_len)
        .max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let sem_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Frac {
            num: rebind_child(num, cmd_sp.rel_start),
            den: rebind_child(den, cmd_sp.rel_start),
            rule_thickness,
            forced_style,
            size_factor: None,
            frac_ink: None,
            open_delim,
            close_delim,
            num_align: ColPlacement::Mid,
            den_align: ColPlacement::Mid,
            nice: false,
        },
    ));
    host.close_node(marker, Some(&sem_node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node: sem_node,
    })
}

// ============================================================================
// 2. TeX Infix `GroupSplit` Fractions (`\over`, `\atop`, `\choose`, `\above`, `\*withdelims`)
// ============================================================================

fn eval_simple_infix_split(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_OVER);
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let (rule_thickness, open_delim, close_delim) = match site.elem_id {
        ID_ATOP => (Some(SemDim::ZERO), None, None),
        ID_CHOOSE => (Some(SemDim::ZERO), Some('('), Some(')')),
        ID_BRACK => (Some(SemDim::ZERO), Some('['), Some(']')),
        ID_BRACE => (Some(SemDim::ZERO), Some('{'), Some('}')),
        _ => (None, None, None),
    };
    let _ = host.record_group_split(
        GroupSplitRecord {
            elem_id: site.elem_id,
            span: sp,
            rule_thickness,
            open_delim,
            close_delim,
            finalize: tex_fraction_split_finalizer,
        },
        &cs_display,
    );
    host.close_node(marker, None);
    None
}

async fn eval_param_infix_split(
    host: &mut Host<'_, '_>,
    site: TriggerSite,
) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_ABOVE);
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let mut total_sp = cmd_sp;

    let (open_delim, close_delim) = if matches!(
        site.elem_id,
        ID_OVER_WITH_DELIMS | ID_ATOP_WITH_DELIMS | ID_ABOVE_WITH_DELIMS
    ) {
        let Some((d1, s1)) =
            read_delimiter_token_checked(host, &cs_display, false, RoleTag::OPEN).await
        else {
            host.close_node(marker, None);
            return None;
        };
        let Some((d2, s2)) =
            read_delimiter_token_checked(host, &cs_display, false, RoleTag::CLOSE).await
        else {
            host.close_node(marker, None);
            return None;
        };
        total_sp = total_sp.cover(s1).cover(s2);
        (d1, d2)
    } else {
        (None, None)
    };

    let rule_thickness = if matches!(site.elem_id, ID_ABOVE | ID_ABOVE_WITH_DELIMS) {
        let Some((mut dim, dim_sp)) =
            read_dimen_checked(host, &cs_display, false, RoleTag::ARG_0).await
        else {
            host.close_node(marker, None);
            return None;
        };
        dim.value = dim.value.max(0);
        total_sp = total_sp.cover(dim_sp);
        Some(dim)
    } else if site.elem_id == ID_ATOP_WITH_DELIMS {
        Some(SemDim::ZERO)
    } else {
        None
    };

    let _ = host.record_group_split(
        GroupSplitRecord {
            elem_id: site.elem_id,
            span: total_sp,
            rule_thickness,
            open_delim,
            close_delim,
            finalize: tex_fraction_split_finalizer,
        },
        &cs_display,
    );
    host.close_node(marker, None);
    None
}

// ============================================================================
// Static `ElementSpec` Descriptors
// ============================================================================

const GROUP_SPLIT_ALGEBRA: ElementAlgebra = ElementAlgebra {
    barrier: BarrierMask::OVER_SPLIT,
    mutates_container_state: true,
    ..ElementAlgebra::PURE_ATOM
};

pub(crate) static ELEM_FRAC_BASE: ElementSpec = ElementSpec {
    id: ID_FRAC_BASE,
    debug_name: "frac",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("frac")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_prefix_frac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_FRAC_AMS: ElementSpec = ElementSpec {
    id: ID_FRAC_AMS,
    debug_name: "frac",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("frac")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_prefix_frac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_DFRAC: ElementSpec = ElementSpec {
    id: ID_DFRAC,
    debug_name: "dfrac",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("dfrac")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_prefix_frac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_TFRAC: ElementSpec = ElementSpec {
    id: ID_TFRAC,
    debug_name: "tfrac",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("tfrac")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_prefix_frac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_CFRAC: ElementSpec = ElementSpec {
    id: ID_CFRAC,
    debug_name: "cfrac",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("cfrac")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_prefix_frac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_BINOM: ElementSpec = ElementSpec {
    id: ID_BINOM,
    debug_name: "binom",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("binom")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_prefix_frac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_DBINOM: ElementSpec = ElementSpec {
    id: ID_DBINOM,
    debug_name: "dbinom",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("dbinom")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_prefix_frac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_TBINOM: ElementSpec = ElementSpec {
    id: ID_TBINOM,
    debug_name: "tbinom",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("tbinom")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_prefix_frac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_GENFRAC: ElementSpec = ElementSpec {
    id: ID_GENFRAC,
    debug_name: "genfrac",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("genfrac")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: SLOTS_GENFRAC,
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_genfrac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_OVER: ElementSpec = ElementSpec {
    id: ID_OVER,
    debug_name: "over",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("over")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: GROUP_SPLIT_ALGEBRA,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_simple_infix_split),
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_ATOP: ElementSpec = ElementSpec {
    id: ID_ATOP,
    debug_name: "atop",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("atop")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: GROUP_SPLIT_ALGEBRA,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_simple_infix_split),
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_CHOOSE: ElementSpec = ElementSpec {
    id: ID_CHOOSE,
    debug_name: "choose",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("choose")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: GROUP_SPLIT_ALGEBRA,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_simple_infix_split),
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_BRACK: ElementSpec = ElementSpec {
    id: ID_BRACK,
    debug_name: "brack",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("brack")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: GROUP_SPLIT_ALGEBRA,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_simple_infix_split),
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_BRACE: ElementSpec = ElementSpec {
    id: ID_BRACE,
    debug_name: "brace",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("brace")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: GROUP_SPLIT_ALGEBRA,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_simple_infix_split),
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_ABOVE: ElementSpec = ElementSpec {
    id: ID_ABOVE,
    debug_name: "above",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("above")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: GROUP_SPLIT_ALGEBRA,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_param_infix_split),
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_OVER_WITH_DELIMS: ElementSpec = ElementSpec {
    id: ID_OVER_WITH_DELIMS,
    debug_name: "overwithdelims",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("overwithdelims")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: GROUP_SPLIT_ALGEBRA,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_param_infix_split),
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_ATOP_WITH_DELIMS: ElementSpec = ElementSpec {
    id: ID_ATOP_WITH_DELIMS,
    debug_name: "atopwithdelims",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("atopwithdelims")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: GROUP_SPLIT_ALGEBRA,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_param_infix_split),
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_ABOVE_WITH_DELIMS: ElementSpec = ElementSpec {
    id: ID_ABOVE_WITH_DELIMS,
    debug_name: "abovewithdelims",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("abovewithdelims")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: GROUP_SPLIT_ALGEBRA,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_param_infix_split),
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};
