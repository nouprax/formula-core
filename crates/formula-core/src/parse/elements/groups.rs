//! Paired groups, `begingroup` persistent scope controls, `\left..\middle..\right`
//! (`etex.ch` `[48.1191]` Two-Tier style scoping), and fixed-size delimiters `\big`..`\Bigg` (`ElementId` `20..80`).

use std::sync::Arc;

use crate::ir::{EmUnit, ONE_EM, em_ratio};
use crate::parse::element::{
    ARG_BRACE_DELIMITER_DIAG, BarrierMask, BodyStructure, DyckContribution, ElementAlgebra,
    ElementDispatch, ElementDoc, ElementId, ElementLspHooks, ElementRole, ElementSpec, LexMode,
    ModeMask, RoleTag, SemTokClass, SlotKind, SlotSpec, TriggerPattern, TriggerSite,
    stacked_element,
};
use crate::parse::host::{DelimiterDiagnostics, DyckSummary, Host, StopCond, StopOutcome};
use crate::parse::notice::{ErrorId, RelSpan};
use crate::parse::symbol::{GroupOpenTag, SymbolId};
use crate::semantic::{SemAtomClass, SemanticItem, SemanticKind, SemanticNode};

use super::{
    DYCK_LEFT_RIGHT, PKG_BASE, PKG_BEGINGROUP, defs, read_delimiter_token_checked, rebind_child,
};

const ID_OPEN_BRACE: ElementId = ElementId(20);
const ID_CLOSE_BRACE: ElementId = ElementId(21);
const ID_BEGINGROUP: ElementId = ElementId(22);
const ID_ENDGROUP: ElementId = ElementId(23);
const ID_BEGINGROUP_RESET: ElementId = ElementId(24);
const ID_BEGINGROUP_SANDBOX: ElementId = ElementId(25);
const ID_LEFT: ElementId = ElementId(26);
const ID_MIDDLE: ElementId = ElementId(27);
const ID_RIGHT: ElementId = ElementId(28);

const ID_BIG: ElementId = ElementId(30);
const ID_BIGL: ElementId = ElementId(31);
const ID_BIGR: ElementId = ElementId(32);
const ID_BIGM: ElementId = ElementId(33);
const ID_CAP_BIG: ElementId = ElementId(34);
const ID_CAP_BIGL: ElementId = ElementId(35);
const ID_CAP_BIGR: ElementId = ElementId(36);
const ID_CAP_BIGM: ElementId = ElementId(37);
const ID_BIGG: ElementId = ElementId(38);
const ID_BIGGL: ElementId = ElementId(39);
const ID_BIGGR: ElementId = ElementId(40);
const ID_BIGGM: ElementId = ElementId(41);
const ID_CAP_BIGG: ElementId = ElementId(42);
const ID_CAP_BIGGL: ElementId = ElementId(43);
const ID_CAP_BIGGR: ElementId = ElementId(44);
const ID_CAP_BIGGM: ElementId = ElementId(45);

const SLOT_DELIM_OPEN: SlotSpec = SlotSpec {
    role: RoleTag::OPEN,
    name: "open_delim",
    kind: SlotKind::DelimToken,
    optional: false,
};
const SLOT_DELIM_BODY: SlotSpec = SlotSpec {
    role: RoleTag::BODY,
    name: "body",
    kind: SlotKind::MandMath,
    optional: false,
};
const SLOT_DELIM_CLOSE: SlotSpec = SlotSpec {
    role: RoleTag::CLOSE,
    name: "close_delim",
    kind: SlotKind::DelimToken,
    optional: false,
};

// ============================================================================
// 1. `{ ... }` Brace Scope & Stray `}`
// ============================================================================

const BRACE_GROUP_DIAG: DelimiterDiagnostics = DelimiterDiagnostics {
    on_missing_closer: on_missing_close_brace,
    on_stray_close_brace: ARG_BRACE_DELIMITER_DIAG.on_stray_close_brace,
    on_named_mismatch: None,
};

fn on_missing_close_brace(host: &mut Host<'_, '_>, _expected: GroupOpenTag, at: RelSpan) {
    host.emit_strict_error(
        ErrorId::EXTRA_OPEN_MISSING_CLOSE,
        "Extra open brace or missing close brace",
        at,
        at.end(),
    );
}

async fn eval_open_brace(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let cur_mode = host.lex_mode();
    let marker = host.open_isolating_node(ID_OPEN_BRACE, RoleTag::ROOT, cur_mode);
    let open_sp = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
    let entry_st = host.active_style();
    let prev_mode = host.enter_scoped_group(entry_st, cur_mode, true, false);
    host.mark_active_group_plain_brace();
    let outcome = host
        .continue_group_until(StopCond::ClosingTag {
            tag: GroupOpenTag::Brace,
            diag: BRACE_GROUP_DIAG,
        })
        .await;
    let mut items = host.exit_scoped_group(prev_mode, true);

    let end_rel = match outcome {
        StopOutcome::Closed(close_sp) => close_sp.end(),
        _ => items
            .last()
            .map_or(open_sp.end(), |l| l.rel_src_start + l.src_len),
    };
    let total_len = end_rel.saturating_sub(open_sp.rel_start);
    for it in &mut items {
        it.rel_src_start = it.rel_src_start.saturating_sub(open_sp.rel_start);
    }

    if cur_mode == LexMode::Math && items.is_empty() {
        items.push((host.registry().hooks.empty_placeholder)(total_len / 2));
    }
    let node = (host.registry().hooks.wrap_brace_group_row)(total_len, items);
    host.close_container_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: open_sp.rel_start,
        src_len: total_len,
        node,
    })
}

fn eval_stray_close_brace(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_CLOSE_BRACE, RoleTag::ROOT, host.lex_mode());
    let sp = host.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
    (host.registry().hooks.on_stray_close_brace)(host, sp);
    let item = (host.registry().hooks.malformed_recovery)("}", sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

pub(crate) static ELEM_OPEN_BRACE: ElementSpec = ElementSpec {
    id: ID_OPEN_BRACE,
    debug_name: "{",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('{')],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::OpenBrace,
        body: BodyStructure::Sequence,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_DELIM_BODY],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_open_brace),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_CLOSE_BRACE: ElementSpec = ElementSpec {
    id: ID_CLOSE_BRACE,
    debug_name: "}",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('}')],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::CloseBrace,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_stray_close_brace),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ============================================================================
// 2. `[tex]/begingroup` Persistent Scope Commands (`PKG_BEGINGROUP`)
// ============================================================================

fn eval_begingroup(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_BEGINGROUP, RoleTag::ROOT, host.lex_mode());
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.push_begingroup();
    host.close_node(marker, None);
    None
}

fn eval_endgroup(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_ENDGROUP, RoleTag::ROOT, host.lex_mode());
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    if !host.pop_endgroup() {
        host.emit_strict_error(
            ErrorId::MISSING_BEGINGROUP,
            "Missing \\begingroup or extra \\endgroup",
            sp,
            sp.end(),
        );
    }
    host.close_node(marker, None);
    None
}

fn eval_begingroup_reset(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_BEGINGROUP_RESET, RoleTag::ROOT, host.lex_mode());
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.begingroup_reset();
    host.close_node(marker, None);
    None
}

fn eval_begingroup_sandbox(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_BEGINGROUP_SANDBOX, RoleTag::ROOT, host.lex_mode());
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.begingroup_sandbox();
    host.close_node(marker, None);
    None
}

static ELEM_BEGINGROUP: ElementSpec = ElementSpec {
    id: ID_BEGINGROUP,
    debug_name: "begingroup",
    package: PKG_BEGINGROUP,
    triggers: &[TriggerPattern::ControlSeq("begingroup")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_begingroup),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_ENDGROUP: ElementSpec = ElementSpec {
    id: ID_ENDGROUP,
    debug_name: "endgroup",
    package: PKG_BEGINGROUP,
    triggers: &[TriggerPattern::ControlSeq("endgroup")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_endgroup),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_BEGINGROUP_RESET: ElementSpec = ElementSpec {
    id: ID_BEGINGROUP_RESET,
    debug_name: "begingroupReset",
    package: PKG_BEGINGROUP,
    triggers: &[TriggerPattern::ControlSeq("begingroupReset")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_begingroup_reset),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_BEGINGROUP_SANDBOX: ElementSpec = ElementSpec {
    id: ID_BEGINGROUP_SANDBOX,
    debug_name: "begingroupSandbox",
    package: PKG_BEGINGROUP,
    triggers: &[TriggerPattern::ControlSeq("begingroupSandbox")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_begingroup_sandbox),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static BEGINGROUP_ELEMENTS: &[&ElementSpec] = &[
    &ELEM_BEGINGROUP,
    &ELEM_ENDGROUP,
    &ELEM_BEGINGROUP_RESET,
    &ELEM_BEGINGROUP_SANDBOX,
    &defs::ELEM_GDEF,
    &defs::ELEM_XDEF,
    &defs::ELEM_GLOBAL,
];

// ============================================================================
// 3. `\left ... \middle ... \right` (`etex.ch` `[48.1191]` Two-Tier Scoping)
// ============================================================================

const LEFT_RIGHT_DIAG: DelimiterDiagnostics = DelimiterDiagnostics {
    on_missing_closer: on_missing_right,
    on_stray_close_brace: on_stray_brace_in_left_right,
    on_named_mismatch: Some(on_env_mismatch_in_left_right),
};

fn on_missing_right(host: &mut Host<'_, '_>, _expected: GroupOpenTag, at: RelSpan) {
    host.emit_strict_error(
        ErrorId::EXTRA_LEFT_MISSING_RIGHT,
        "Extra \\left or missing \\right",
        at,
        at.end(),
    );
}

fn on_stray_brace_in_left_right(host: &mut Host<'_, '_>, _expected: GroupOpenTag, sp: RelSpan) {
    host.emit_strict_error(
        ErrorId::EXTRA_LEFT_MISSING_RIGHT,
        "Extra \\left or missing \\right",
        sp,
        sp.end(),
    );
}

fn on_env_mismatch_in_left_right(
    host: &mut Host<'_, '_>,
    _expected: SymbolId,
    _actual: &str,
    sp: RelSpan,
) {
    host.emit_strict_error(
        ErrorId::EXTRA_LEFT_MISSING_RIGHT,
        "Extra \\left or missing \\right",
        sp,
        sp.end(),
    );
}

fn wrap_segment_row(mut items: Vec<SemanticItem>, seg_start: u32, seg_end: u32) -> SemanticItem {
    let s = items
        .first()
        .map_or(seg_start, |f| f.rel_src_start)
        .min(seg_end);
    let e = items
        .last()
        .map_or(s, |l| l.rel_src_start + l.src_len)
        .max(s);
    let len = e.saturating_sub(s);
    for it in &mut items {
        it.rel_src_start = it.rel_src_start.saturating_sub(s);
    }
    SemanticItem {
        rel_src_start: s,
        src_len: len,
        node: Arc::new(SemanticNode::new(
            len,
            SemanticKind::Row {
                items: items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        )),
    }
}

async fn eval_left(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_LEFT, host);
    let marker = host.open_isolating_node(ID_LEFT, RoleTag::ROOT, LexMode::Math);
    let left_cmd_sp = host.eat_atom_with_dyck(
        RoleTag::CMD,
        SemTokClass::BuiltinCommand,
        DyckSummary::open(GroupOpenTag::Custom(DYCK_LEFT_RIGHT)),
    );
    let Some((open_delim, open_delim_sp)) =
        read_delimiter_token_checked(host, &cs_display, false, RoleTag::OPEN).await
    else {
        host.close_container_node(marker, None);
        return None;
    };
    let open_total_sp = left_cmd_sp.cover(open_delim_sp);
    let base_start = left_cmd_sp.rel_start;

    let mut entry_style = host.active_style();
    entry_style.in_text = false;
    let prev_mode = host.enter_scoped_group(entry_style, LexMode::Math, true, false);

    let mut segments: Vec<SemanticItem> = Vec::new();
    let mut middles: Vec<(Option<char>, u32, u32)> = Vec::new();
    let mut cur_seg_start = open_total_sp.end();
    let mut close_delim: Option<char> = None;
    let close_total_sp: RelSpan;

    loop {
        let outcome = host
            .continue_group_until(StopCond::ClosingOrBarrier {
                closing: Some((GroupOpenTag::Custom(DYCK_LEFT_RIGHT), LEFT_RIGHT_DIAG)),
                barriers: BarrierMask::MIDDLE.union(BarrierMask::END_ENV),
            })
            .await;

        match outcome {
            StopOutcome::Barrier {
                mask,
                span: bar_sp,
                cs_name,
            } if mask.intersects(BarrierMask::MIDDLE) => {
                // `etex.ch` `[48.1191]`: finish current `\middle` segment, resetting group-scoped
                // declarations (`\color`, `\large`, `\bf`, local `\def`) while persisting mlist
                // `style_node` (`\scriptstyle`, `\displaystyle`) into the next segment!
                let (seg_items, _) = host.finish_middle_segment();
                segments.push(wrap_segment_row(seg_items, cur_seg_start, bar_sp.rel_start));

                let mid_display = format!("\\{cs_name}");
                let Some((mid_d, mid_d_sp)) =
                    read_delimiter_token_checked(host, &mid_display, false, RoleTag::SEP).await
                else {
                    let _ = host.exit_scoped_group(prev_mode, true);
                    host.close_container_node(marker, None);
                    return None;
                };
                let mid_tot = bar_sp.cover(mid_d_sp);
                middles.push((
                    mid_d,
                    mid_tot.rel_start.saturating_sub(base_start),
                    mid_tot.len,
                ));
                cur_seg_start = mid_tot.end();
            }
            StopOutcome::Barrier { span: end_sp, .. } => {
                // Hit `\end{...}` inside unclosed `\left`: `\end` was consumed as barrier;
                // consume `{env}` if present so `Extra \left or missing \right` reports cleanly!
                let mut err_end = end_sp.end();
                if host
                    .peek_atom(0)
                    .is_some_and(|p| p.kind == crate::parse::LexAtomKind::OpenBrace)
                    && let Some((_, arg_sp)) = super::read_raw_arg_text_no_expand(
                        host,
                        "\\end",
                        RoleTag::ARG_0,
                        SemTokClass::Environment,
                    )
                {
                    err_end = arg_sp.end();
                }
                host.emit_strict_error(
                    ErrorId::EXTRA_LEFT_MISSING_RIGHT,
                    "Extra \\left or missing \\right",
                    end_sp,
                    err_end,
                );
                let tail_items = host.exit_scoped_group(prev_mode, true);
                segments.push(wrap_segment_row(
                    tail_items,
                    cur_seg_start,
                    end_sp.rel_start,
                ));
                close_total_sp = RelSpan::new(err_end, 0);
                break;
            }
            StopOutcome::Closed(right_cmd_sp) => {
                let tail_items = host.exit_scoped_group(prev_mode, true);
                segments.push(wrap_segment_row(
                    tail_items,
                    cur_seg_start,
                    right_cmd_sp.rel_start,
                ));
                // Determine display name of `\right` (or alias if `\let\myright=\right`):
                let right_txt = host.slice_rel_str(right_cmd_sp);
                let right_disp = if right_txt.starts_with('\\') {
                    right_txt.to_owned()
                } else {
                    "\\right".to_owned()
                };
                let Some((cd, cd_sp)) =
                    read_delimiter_token_checked(host, &right_disp, false, RoleTag::CLOSE).await
                else {
                    host.close_container_node(marker, None);
                    return None;
                };
                close_delim = cd;
                close_total_sp = right_cmd_sp.cover(cd_sp);
                break;
            }
            StopOutcome::Eof | StopOutcome::UnclosedRecovered { .. } => {
                let end_at = host.last_rel_end();
                let tail_items = host.exit_scoped_group(prev_mode, true);
                segments.push(wrap_segment_row(tail_items, cur_seg_start, end_at));
                close_total_sp = RelSpan::new(end_at, 0);
                break;
            }
        }
    }

    let total_end = close_total_sp.end().max(open_total_sp.end());
    let total_len = total_end.saturating_sub(base_start);
    let reb_segments: Vec<SemanticItem> = segments
        .into_iter()
        .map(|s| rebind_child(s, base_start))
        .collect();

    let sem_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::DelimGroup {
            open_delim,
            open_span: (0, open_total_sp.len),
            segments: reb_segments.into(),
            middles: middles.into(),
            close_delim,
            close_span: (
                close_total_sp.rel_start.saturating_sub(base_start),
                close_total_sp.len,
            ),
        },
    ));
    host.close_container_node(marker, Some(&sem_node));
    Some(SemanticItem {
        rel_src_start: base_start,
        src_len: total_len,
        node: sem_node,
    })
}

fn eval_stray_middle(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_MIDDLE, host);
    let marker = host.open_node(ID_MIDDLE, RoleTag::ROOT, host.lex_mode());
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.emit_strict_error(
        ErrorId::EXTRA_MIDDLE,
        format!("Extra {cs_display}"),
        sp,
        sp.end(),
    );
    let item = (host.registry().hooks.malformed_recovery)(&cs_display, sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

fn eval_stray_right(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_RIGHT, host);
    let marker = host.open_node(ID_RIGHT, RoleTag::ROOT, host.lex_mode());
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.emit_strict_error(
        ErrorId::EXTRA_RIGHT_MISSING_LEFT,
        format!("Missing \\left or extra {cs_display}"),
        sp,
        sp.end(),
    );
    let item = (host.registry().hooks.malformed_recovery)(&cs_display, sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

pub(crate) static ELEM_LEFT: ElementSpec = ElementSpec {
    id: ID_LEFT,
    debug_name: "left",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("left")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::OpenCustom(DYCK_LEFT_RIGHT),
        body: BodyStructure::Sequence,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_DELIM_OPEN, SLOT_DELIM_BODY, SLOT_DELIM_CLOSE],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_left),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_MIDDLE: ElementSpec = ElementSpec {
    id: ID_MIDDLE,
    debug_name: "middle",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("middle")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::MIDDLE,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_DELIM_OPEN],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_stray_middle),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_RIGHT: ElementSpec = ElementSpec {
    id: ID_RIGHT,
    debug_name: "right",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("right")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::CloseCustom(DYCK_LEFT_RIGHT),
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_DELIM_CLOSE],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_stray_right),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ============================================================================
// 4. Fixed-Size Delimiters (`\big`..`\Bigg` + `l`, `r`, `m`)
// ============================================================================

fn fixed_delim_params(id: ElementId) -> (EmUnit, SemAtomClass) {
    let (mult_num, cls) = match id {
        ID_BIG => (6, SemAtomClass::Ord),
        ID_BIGL => (6, SemAtomClass::Open),
        ID_BIGR => (6, SemAtomClass::Close),
        ID_BIGM => (6, SemAtomClass::Rel),
        ID_CAP_BIG => (9, SemAtomClass::Ord),
        ID_CAP_BIGL => (9, SemAtomClass::Open),
        ID_CAP_BIGR => (9, SemAtomClass::Close),
        ID_CAP_BIGM => (9, SemAtomClass::Rel),
        ID_BIGG => (12, SemAtomClass::Ord),
        ID_BIGGL => (12, SemAtomClass::Open),
        ID_BIGGR => (12, SemAtomClass::Close),
        ID_BIGGM => (12, SemAtomClass::Rel),
        _ => (
            15,
            match id {
                ID_CAP_BIGGL => SemAtomClass::Open,
                ID_CAP_BIGGR => SemAtomClass::Close,
                ID_CAP_BIGGM => SemAtomClass::Rel,
                _ => SemAtomClass::Ord,
            },
        ),
    };
    (em_ratio(ONE_EM, mult_num, 5), cls)
}

async fn eval_fixed_delim(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_BIG);
    let cs_display = site.display_name(spec, host);
    let (target_total_em, class) = fixed_delim_params(site.elem_id);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let Some((delim, delim_sp)) =
        read_delimiter_token_checked(host, &cs_display, true, RoleTag::ARG_0).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let total = cmd_sp.cover(delim_sp);
    let node = Arc::new(SemanticNode::new(
        total.len,
        SemanticKind::FixedDelim {
            delim,
            target_total_em,
            class,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: total.rel_start,
        src_len: total.len,
        node,
    })
}

macro_rules! def_fixed_delim_spec {
    ($static_ident:ident, $id:expr, $cs:literal) => {
        pub(crate) static $static_ident: ElementSpec = ElementSpec {
            id: $id,
            debug_name: $cs,
            package: PKG_BASE,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_DELIM_OPEN],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_fixed_delim),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_fixed_delim_spec!(ELEM_BIG, ID_BIG, "big");
def_fixed_delim_spec!(ELEM_BIGL, ID_BIGL, "bigl");
def_fixed_delim_spec!(ELEM_BIGR, ID_BIGR, "bigr");
def_fixed_delim_spec!(ELEM_BIGM, ID_BIGM, "bigm");
def_fixed_delim_spec!(ELEM_CAP_BIG, ID_CAP_BIG, "Big");
def_fixed_delim_spec!(ELEM_CAP_BIGL, ID_CAP_BIGL, "Bigl");
def_fixed_delim_spec!(ELEM_CAP_BIGR, ID_CAP_BIGR, "Bigr");
def_fixed_delim_spec!(ELEM_CAP_BIGM, ID_CAP_BIGM, "Bigm");
def_fixed_delim_spec!(ELEM_BIGG, ID_BIGG, "bigg");
def_fixed_delim_spec!(ELEM_BIGGL, ID_BIGGL, "biggl");
def_fixed_delim_spec!(ELEM_BIGGR, ID_BIGGR, "biggr");
def_fixed_delim_spec!(ELEM_BIGGM, ID_BIGGM, "biggm");
def_fixed_delim_spec!(ELEM_CAP_BIGG, ID_CAP_BIGG, "Bigg");
def_fixed_delim_spec!(ELEM_CAP_BIGGL, ID_CAP_BIGGL, "Biggl");
def_fixed_delim_spec!(ELEM_CAP_BIGGR, ID_CAP_BIGGR, "Biggr");
def_fixed_delim_spec!(ELEM_CAP_BIGGM, ID_CAP_BIGGM, "Biggm");
