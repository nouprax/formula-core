//! Grid, tabular, alignment, equation, and `\newenvironment` elements (`ElementId` `850..979`).
//!
//! Covers:
//! - `\begin{...}...\end{...}` (built-in environments + Tier-2 user `\newenvironment` with
//!   `isolated_eof` close-code expansion and `open_count` nesting matching MathJax `BeginEnvItem`)
//! - `\\[*][dim]`, `\cr`, `\newline`, `\hline`, `\hdashline`, `\newcolumntype`, `\breakAlign`
//! - Plain TeX brace-grid commands: `\array`, `\matrix`, `\pmatrix`, `\cases`, `\eqalign`,
//!   `\eqalignno`, `\leqalignno`, `\displaylines`
//! - `amsmath` grid commands & environments: `\substack`, `\hdotsfor`, `\intertext`, `\shoveleft`,
//!   `\shoveright`, `matrix`, `pmatrix`, `bmatrix`, `Bmatrix`, `vmatrix`, `Vmatrix`, `smallmatrix`,
//!   `cases`, `subarray`, `equation[*]`, `displaymath`, `math`, `indentalign`, `align[*]`,
//!   `flalign[*]`, `aligned`, `split`, `alignat[*]`, `alignedat`, `xalignat[*]`, `xxalignat`,
//!   `gather[*]`, `gathered`, `multline[*]`, `eqnarray[*]`

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::ir::{EmUnit, ONE_EM, ONE_PT, PaintToken, em_from_f32, em_ratio};
use crate::options::OptValue;
use crate::parse::element::{
    BarrierMask, DyckContribution, ElementAlgebra, ElementDispatch, ElementDoc, ElementId,
    ElementLspHooks, ElementRole, ElementSpec, LexMode, ModeMask, NamedCloseAction, RoleTag,
    SemTokClass, TriggerPattern, TriggerSite, stacked_element,
};
use crate::parse::host::{
    BindingDecl, DelimiterDiagnostics, Host, HostSpliceFrame, StopCond, StopOutcome,
};
use crate::parse::notice::{ErrorId, RelSpan};
use crate::parse::symbol::{GroupOpenTag, NamespaceId, SymbolId};
use crate::parse::{
    BindingValue, CompactAtomText, LexAtomKind, MacroBodyPiece, UserEnvDef, VirtualAtom,
    tokenize_virtual_atoms,
};
use crate::semantic::{
    ColPlacement, ColSpec, EquationEnvSpec, EquationKindSpec, FontChoice, MathLevel,
    PairSpacingSpec, RowTagSpec, SemAtomClass, SemDim, SemanticItem, SemanticKind, SemanticNode,
    StrokeKind, TableRow, TableSlot, TableSpec, TagFormSpec, VertAnchor,
};

use super::refs_tags::{
    ActiveRowTagState, DirectParentNestAllow, EquationNestGuard, RootEquationState,
    resolve_active_tag_form_spec_recording_reads,
};
use super::{
    DYCK_ENV_NAMED, PKG_AMS, PKG_BASE, SLOT_ARG_0, SLOT_ARG_1, SLOT_OPT_0, eat_optional_star,
    expand_leading_macros_for_arg, parse_tex_dimen_str, read_raw_arg_text_checked,
    read_raw_opt_bracket_checked,
};

const STRICT_MAX_COLUMNS: usize = 10_000;
const STRICT_MAX_TEMPLATE: usize = 1 << 20;

const ID_BEGIN: ElementId = ElementId(850);
const ID_END: ElementId = ElementId(851);
const ID_ROW_BREAK: ElementId = ElementId(852);
const ID_CR: ElementId = ElementId(853);
const ID_NEWLINE: ElementId = ElementId(854);
const ID_HLINE: ElementId = ElementId(855);
const ID_HDASHLINE: ElementId = ElementId(856);
const ID_NEWCOLUMNTYPE: ElementId = ElementId(857);
const ID_BREAK_ALIGN: ElementId = ElementId(858);

const ID_PLAIN_ARRAY: ElementId = ElementId(860);
const ID_PLAIN_MATRIX: ElementId = ElementId(861);
const ID_PLAIN_PMATRIX: ElementId = ElementId(862);
const ID_PLAIN_CASES: ElementId = ElementId(863);
const ID_EQALIGN: ElementId = ElementId(864);
const ID_EQALIGNNO: ElementId = ElementId(865);
const ID_LEQALIGNNO: ElementId = ElementId(866);
const ID_DISPLAYLINES: ElementId = ElementId(867);

const ID_SUBSTACK: ElementId = ElementId(870);
const ID_HDOTSFOR: ElementId = ElementId(871);
const ID_INTERTEXT: ElementId = ElementId(872);
const ID_SHOVELEFT: ElementId = ElementId(873);
const ID_SHOVERIGHT: ElementId = ElementId(874);

const ID_ENV_ARRAY: ElementId = ElementId(880);
const ID_ENV_DARRAY: ElementId = ElementId(881);
const ID_ENV_DISPLAYMATH: ElementId = ElementId(882);
const ID_ENV_EQNARRAY: ElementId = ElementId(883);
const ID_ENV_EQUATION: ElementId = ElementId(884);
const ID_ENV_INDENTALIGN: ElementId = ElementId(885);
const ID_ENV_MATH: ElementId = ElementId(886);

const ID_ENV_BMATRIX_BRACE: ElementId = ElementId(890);
const ID_ENV_VMATRIX_DBL: ElementId = ElementId(891);
const ID_ENV_ALIGN: ElementId = ElementId(892);
const ID_ENV_ALIGN_STAR: ElementId = ElementId(893);
const ID_ENV_ALIGNAT: ElementId = ElementId(894);
const ID_ENV_ALIGNAT_STAR: ElementId = ElementId(895);
const ID_ENV_ALIGNED: ElementId = ElementId(896);
const ID_ENV_ALIGNEDAT: ElementId = ElementId(897);
const ID_ENV_BMATRIX_BRACK: ElementId = ElementId(898);
const ID_ENV_CASES: ElementId = ElementId(899);
const ID_ENV_EQNARRAY_STAR: ElementId = ElementId(900);
const ID_ENV_EQUATION_STAR: ElementId = ElementId(901);
const ID_ENV_FLALIGN: ElementId = ElementId(902);
const ID_ENV_FLALIGN_STAR: ElementId = ElementId(903);
const ID_ENV_GATHER: ElementId = ElementId(904);
const ID_ENV_GATHER_STAR: ElementId = ElementId(905);
const ID_ENV_GATHERED: ElementId = ElementId(906);
const ID_ENV_MATRIX: ElementId = ElementId(907);
const ID_ENV_MULTLINE: ElementId = ElementId(908);
const ID_ENV_MULTLINE_STAR: ElementId = ElementId(909);
const ID_ENV_PMATRIX: ElementId = ElementId(910);
const ID_ENV_SMALLMATRIX: ElementId = ElementId(911);
const ID_ENV_SPLIT: ElementId = ElementId(912);
const ID_ENV_SUBARRAY: ElementId = ElementId(913);
const ID_ENV_VMATRIX_PIPE: ElementId = ElementId(914);
const ID_ENV_XALIGNAT: ElementId = ElementId(915);
const ID_ENV_XALIGNAT_STAR: ElementId = ElementId(916);
const ID_ENV_XXALIGNAT: ElementId = ElementId(917);

// ============================================================================
// 1. Typed Container & Row Extension States (`GroupExtState`, `RowExtState`)
// ============================================================================

/// Formula-root open user-environment counter matching MathJax `beginEnv` (`suite.tsv:1808-1818`).
#[derive(Clone, Debug, Default)]
struct RootUserEnvState {
    open_count: u32,
}

/// Active grid/alignment container state attached to the grid's outer `GroupFrame`.
#[derive(Clone, Debug, Default)]
pub(crate) struct ActiveGridEnvState {
    pub(crate) env_name: Arc<str>,
    pub(crate) is_alignment: bool,
    pub(crate) is_array: bool,
    pub(crate) takes_intertext: bool,
    pub(crate) row_idx: usize,
    pub(crate) col_idx: usize,
    pub(crate) col_limit: Option<usize>,
}

/// Active per-row state on a grid `RowFrame` (`\shoveleft`, `\shoveright`, `\hdotsfor`, `\intertext`).
#[derive(Clone, Debug, Default)]
pub(crate) struct ActiveGridRowState {
    pub(crate) shove: Option<ColPlacement>,
    pub(crate) spanned_cols: Option<usize>,
    pub(crate) pending_intertext: Option<String>,
}

// ============================================================================
// 2. Named Environment Diagnostics & `\end{...}` Hook (`on_tex_named_close`)
// ============================================================================

fn on_env_missing_closer(host: &mut Host<'_, '_>, expected: GroupOpenTag, span: RelSpan) {
    let name = match expected {
        GroupOpenTag::Named(_, sym) => host.resolve_symbol_arc(sym),
        _ => Arc::from("environment"),
    };
    host.emit_strict_error(
        ErrorId::ENV_MISSING_END,
        format!("Missing \\end{{{name}}}"),
        span,
        host.last_rel_end(),
    );
}

fn on_env_stray_close_brace(host: &mut Host<'_, '_>, _expected: GroupOpenTag, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::EXTRA_CLOSE_MISSING_OPEN,
        "Extra close brace or missing open brace",
        span,
        span.end(),
    );
}

fn on_env_named_mismatch(
    host: &mut Host<'_, '_>,
    expected_sym: SymbolId,
    actual_name: &str,
    span: RelSpan,
) {
    let expected_name = host.resolve_symbol_arc(expected_sym);
    host.emit_strict_error(
        ErrorId::ENV_BAD_END,
        format!("\\begin{{{expected_name}}} ended with \\end{{{actual_name}}}"),
        span,
        span.end(),
    );
}

const ENV_DELIM_DIAG: DelimiterDiagnostics = DelimiterDiagnostics {
    on_missing_closer: on_env_missing_closer,
    on_stray_close_brace: on_env_stray_close_brace,
    on_named_mismatch: Some(on_env_named_mismatch),
};

/// Reads `{env_name}` after `\begin` or `\end` without expanding tokens inside `{...}`,
/// validating `MissingArgFor`, `MissingCloseBrace`, and `InvalidEnv` (`\begin{\ff}`).
fn read_env_name_braced(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    cmd_sp: RelSpan,
) -> Result<(String, RelSpan, RelSpan), RelSpan> {
    host.skip_trivia();
    let Some(peek) = host.peek_atom(0) else {
        let off = host.last_rel_end();
        let err_sp = RelSpan::new(off, 0);
        host.emit_strict_error(
            ErrorId::MISSING_ARG_FOR,
            format!("Missing argument for {caller_display}"),
            cmd_sp,
            off,
        );
        return Err(cmd_sp.cover(err_sp));
    };
    if peek.kind == LexAtomKind::CloseBrace {
        let sp = peek.span;
        host.emit_strict_error(
            ErrorId::EXTRA_CLOSE_LOOKING,
            format!("Extra close brace while looking for {caller_display}"),
            sp,
            sp.end(),
        );
        return Err(cmd_sp.cover(sp));
    }
    if peek.kind != LexAtomKind::OpenBrace {
        let tok_txt = peek.text.to_owned();
        let sp = host.eat_atom(RoleTag::ARG_0, SemTokClass::Environment);
        let trimmed = tok_txt.trim();
        if trimmed.contains('\\') {
            host.emit_strict_error(
                ErrorId::ENV_INVALID_NAME,
                format!("Invalid environment name '{trimmed}'"),
                cmd_sp.cover(sp),
                sp.end(),
            );
            return Err(cmd_sp.cover(sp));
        }
        return Ok((trimmed.to_owned(), sp, cmd_sp.cover(sp)));
    }

    let ob = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
    let mut tot_sp = cmd_sp.cover(ob);
    let mut name_buf = String::new();
    let mut brace_depth = 1u32;
    let mut closed = false;
    let inner_start = ob.end();
    let mut inner_end = inner_start;

    while let Some(p) = host.peek_raw_atom(0) {
        match p.kind {
            LexAtomKind::OpenBrace => {
                brace_depth += 1;
                name_buf.push('{');
                let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Environment);
                inner_end = sp.end();
                tot_sp = tot_sp.cover(sp);
            }
            LexAtomKind::CloseBrace => {
                brace_depth -= 1;
                if brace_depth == 0 {
                    let cb = host.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                    tot_sp = tot_sp.cover(cb);
                    closed = true;
                    break;
                }
                name_buf.push('}');
                let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Environment);
                inner_end = sp.end();
                tot_sp = tot_sp.cover(sp);
            }
            LexAtomKind::Comment => {
                let _ = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Comment);
            }
            _ => {
                name_buf.push_str(p.text);
                let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Environment);
                inner_end = sp.end();
                tot_sp = tot_sp.cover(sp);
            }
        }
    }

    if !closed {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_CLOSE_BRACE,
            "Missing close brace",
            tot_sp,
            off,
        );
        return Err(tot_sp);
    }

    let trimmed = name_buf.trim().to_owned();
    if trimmed.contains('\\') {
        host.emit_strict_error(
            ErrorId::ENV_INVALID_NAME,
            format!("Invalid environment name '{trimmed}'"),
            tot_sp,
            tot_sp.end(),
        );
        return Err(tot_sp);
    }
    let name_sp = RelSpan::new(inner_start, inner_end.saturating_sub(inner_start));
    Ok((trimmed, name_sp, tot_sp))
}

/// Shared `\end{name}` processor invoked both by `GrammarHooks::on_named_close` (inside an open
/// named environment) and by `eval_end` (at root or inside `{...}` / `\left...\right`).
pub(crate) fn on_tex_named_close(
    host: &mut Host<'_, '_>,
    _kind: u16,
    frozen_closer: bool,
) -> NamedCloseAction {
    let cmd_sp = host.eat_atom(RoleTag::CLOSE, SemTokClass::BuiltinCommand);
    let (env_name, name_sp, tot_sp) = match read_env_name_braced(host, "\\end", cmd_sp) {
        Ok(triple) => triple,
        Err(err_sp) => return NamedCloseAction::Errored(err_sp),
    };

    let env_sym = host.intern_symbol(&env_name);

    // 1. Synthetic post-close sentinel after user-env `end_body` finishes: close directly!
    if frozen_closer {
        return NamedCloseAction::Close {
            actual_sym: env_sym,
            actual_name: env_name,
            span: tot_sp,
        };
    }

    // 2. Tier-2 user environment (`\newenvironment`):
    if let Some(BindingValue::Environment(uenv)) = host
        .resolve_symbol(NamespaceId::ENVIRONMENT, env_sym, name_sp)
        .value
    {
        let open_cnt = host
            .root_state::<RootUserEnvState>()
            .map_or(0, |st| st.open_count);
        if open_cnt > 0 {
            host.root_state_mut::<RootUserEnvState>().open_count = open_cnt - 1;
            let mut end_atoms: Vec<VirtualAtom> = Vec::with_capacity(uenv.end_body.len());
            let mut preview = String::new();
            let zero_end_sp = RelSpan::new(tot_sp.end(), 0);
            for va in uenv.end_body.iter() {
                preview.push_str(va.text.as_str());
                end_atoms.push(VirtualAtom {
                    origin_span: zero_end_sp,
                    ..va.clone()
                });
            }
            if end_atoms.is_empty() {
                let empty_frame =
                    HostSpliceFrame::from_virtual_atoms(Arc::from(&[][..]), tot_sp, uenv.def_id);
                if !host.push_env_splice(empty_frame, None) {
                    return NamedCloseAction::Errored(tot_sp);
                }
                return NamedCloseAction::Close {
                    actual_sym: env_sym,
                    actual_name: env_name,
                    span: tot_sp,
                };
            }

            let post_close_atoms: Arc<[VirtualAtom]> = Arc::from([
                VirtualAtom {
                    kind: LexAtomKind::ControlWord,
                    text: CompactAtomText::from_str_slice("\\end"),
                    origin_span: tot_sp,
                    frozen_elem: Some(ID_END),
                    alias_sym: None,
                },
                VirtualAtom::plain(LexAtomKind::OpenBrace, "{", tot_sp),
                VirtualAtom::plain(LexAtomKind::CharTok, &env_name, tot_sp),
                VirtualAtom::plain(LexAtomKind::CloseBrace, "}", tot_sp),
            ]);
            let post_frame =
                HostSpliceFrame::from_virtual_atoms(post_close_atoms, tot_sp, uenv.def_id);
            let close_frame = HostSpliceFrame::from_isolated_virtual_atoms(
                end_atoms.into(),
                tot_sp,
                uenv.def_id,
                None,
            );
            host.push_continuation_splice(post_frame);
            if !host.push_env_splice(close_frame, Some(&preview)) {
                return NamedCloseAction::Errored(tot_sp);
            }
            return NamedCloseAction::Expanded;
        }

        // `open_cnt == 0`: still charge env macro check, then close/mismatch!
        let empty_frame =
            HostSpliceFrame::from_virtual_atoms(Arc::from(&[][..]), tot_sp, uenv.def_id);
        if !host.push_env_splice(empty_frame, None) {
            return NamedCloseAction::Errored(tot_sp);
        }
        return NamedCloseAction::Close {
            actual_sym: env_sym,
            actual_name: env_name,
            span: tot_sp,
        };
    }

    // 3. Active / autoload built-in environment check:
    if host.resolve_builtin_environment(&env_name).is_none() {
        let empty_frame = HostSpliceFrame::from_virtual_atoms(Arc::from(&[][..]), tot_sp, None);
        if !host.push_env_splice(empty_frame, None) {
            return NamedCloseAction::Errored(tot_sp);
        }
        host.emit_strict_error(
            ErrorId::ENV_UNKNOWN,
            format!("Unknown environment '{env_name}'"),
            tot_sp,
            tot_sp.end(),
        );
        return NamedCloseAction::Errored(tot_sp);
    }

    NamedCloseAction::Close {
        actual_sym: env_sym,
        actual_name: env_name,
        span: tot_sp,
    }
}

/// Dispatched when `\end{...}` appears outside a `GroupOpenTag::Named` frame (at root, inside `{...}`,
/// or inside `\left...\right` opened by a user environment!).
fn eval_end(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_END, RoleTag::ROOT, host.lex_mode());
    match on_tex_named_close(
        host,
        DYCK_ENV_NAMED,
        site.frozen_builtin && host.in_splice(),
    ) {
        NamedCloseAction::Expanded | NamedCloseAction::Errored(_) => {
            host.close_node(marker, None);
            None
        }
        NamedCloseAction::Close {
            actual_name, span, ..
        } => {
            host.emit_strict_error(
                ErrorId::MISSING_BEGIN_EXTRA_END,
                format!("Missing \\begin{{{actual_name}}} or extra \\end{{{actual_name}}}"),
                span,
                span.end(),
            );
            host.close_node(marker, None);
            None
        }
    }
}

// ============================================================================
// 3. `\begin{...}` Dispatcher (User Environments + Built-in Environments)
// ============================================================================

async fn eval_begin(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_BEGIN, host);
    let was_at_root = host.is_at_root_group();
    let root_had_items = host.active_group_has_items();
    let parent_nest_guard = host.group_state::<DirectParentNestAllow>().cloned();

    let marker = host.open_node(ID_BEGIN, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::OPEN, SemTokClass::BuiltinCommand);

    let Ok((env_name, name_sp, hdr_sp)) = read_env_name_braced(host, &cs_display, cmd_sp) else {
        host.close_node(marker, None);
        return None;
    };
    let env_sym = host.intern_symbol(&env_name);
    host.record_dyck(crate::parse::host::DyckSummary::open(GroupOpenTag::Named(
        DYCK_ENV_NAMED,
        env_sym,
    )));

    // Tier-2 user environment (`\newenvironment`):
    if let Some(BindingValue::Environment(uenv)) = host
        .resolve_symbol(NamespaceId::ENVIRONMENT, env_sym, name_sp)
        .value
    {
        let res = eval_user_environment(host, &env_name, env_sym, &uenv, hdr_sp).await;
        host.close_container_node(marker, res.as_ref().map(|it| &it.node));
        return res;
    }

    // Tier-3 / Tier-4 built-in environment:
    let Some((env_spec, _)) = host.resolve_builtin_environment(&env_name) else {
        let empty_frame = HostSpliceFrame::from_virtual_atoms(Arc::from(&[][..]), hdr_sp, None);
        if host.push_env_splice(empty_frame, None) {
            host.emit_strict_error(
                ErrorId::ENV_UNKNOWN,
                format!("Unknown environment '{env_name}'"),
                hdr_sp,
                hdr_sp.end(),
            );
        }
        host.close_node(marker, None);
        return None;
    };

    let ctx = EnvEntryContext {
        env_name: &env_name,
        env_sym,
        hdr_sp,
        was_at_root,
        parent_had_items: root_had_items,
        parent_nest_guard,
    };
    let res = eval_builtin_environment(host, env_spec.id, ctx).await;
    host.close_container_node(marker, res.as_ref().map(|it| &it.node));
    res
}

async fn eval_user_environment(
    host: &mut Host<'_, '_>,
    env_name: &str,
    env_sym: SymbolId,
    uenv: &Arc<UserEnvDef>,
    hdr_sp: RelSpan,
) -> Option<SemanticItem> {
    let caller_label = format!("\\begin{{{env_name}}}");
    let mut args: Vec<Vec<VirtualAtom>> = Vec::with_capacity(usize::from(uenv.arity));
    let mut opt_used_default = false;
    let mut total_hdr_sp = hdr_sp;

    for p_idx in 0..uenv.arity {
        if p_idx == 0
            && let Some(def_toks) = &uenv.opt_default
        {
            let Ok(opt_res) = read_raw_opt_bracket_checked(host, &caller_label, RoleTag::OPT_0)
            else {
                return None;
            };
            if let Some((raw_opt, opt_sp)) = opt_res {
                total_hdr_sp = total_hdr_sp.cover(opt_sp);
                args.push(tokenize_virtual_atoms(&raw_opt, LexMode::Math, opt_sp));
            } else {
                opt_used_default = true;
                args.push(def_toks.to_vec());
            }
            continue;
        }
        let (raw_arg, arg_sp) =
            read_raw_arg_text_checked(host, &caller_label, RoleTag::ARG_0, SemTokClass::Plain)
                .await?;
        total_hdr_sp = total_hdr_sp.cover(arg_sp);
        args.push(tokenize_virtual_atoms(&raw_arg, LexMode::Math, arg_sp));
    }

    let mut open_atoms: Vec<VirtualAtom> = Vec::with_capacity(uenv.begin_body.len() + 8);
    let mut preview = String::new();
    for piece in uenv.begin_body.iter() {
        match piece {
            MacroBodyPiece::Atom(va) => {
                preview.push_str(va.text.as_str());
                open_atoms.push(VirtualAtom {
                    origin_span: total_hdr_sp,
                    ..va.clone()
                });
            }
            MacroBodyPiece::Param(idx) => {
                if let Some(arg) = args.get(usize::from(*idx)) {
                    let rebase_def = *idx == 0 && opt_used_default;
                    for a in arg {
                        preview.push_str(a.text.as_str());
                        if rebase_def {
                            open_atoms.push(VirtualAtom {
                                origin_span: total_hdr_sp,
                                ..a.clone()
                            });
                        } else {
                            open_atoms.push(a.clone());
                        }
                    }
                }
            }
            MacroBodyPiece::IllegalParam => {
                host.emit_strict_error(
                    ErrorId::ILLEGAL_MACRO_PARAM,
                    format!("Illegal macro parameter reference in {caller_label}"),
                    total_hdr_sp,
                    total_hdr_sp.end(),
                );
                return None;
            }
        }
    }

    if host.will_exceed_nesting_depth(1) {
        host.emit_strict_error(
            ErrorId::MAX_MACRO_SUB_2,
            "MathJax maximum substitution count exceeded; is there a recursive latex environment?",
            total_hdr_sp,
            total_hdr_sp.end(),
        );
        return None;
    }

    let open_frame =
        HostSpliceFrame::from_virtual_atoms(open_atoms.into(), total_hdr_sp, uenv.def_id);
    if !host.push_env_splice(open_frame, Some(&preview)) {
        return None;
    }

    host.root_state_mut::<RootUserEnvState>().open_count += 1;

    let entry_style = host.active_style();
    let prev_mode = host.enter_scoped_group(entry_style, LexMode::Math, true, false);
    let stop = StopCond::ClosingTag {
        tag: GroupOpenTag::Named(DYCK_ENV_NAMED, env_sym),
        diag: ENV_DELIM_DIAG,
    };
    let outcome = host.continue_group_until(stop).await;
    let mut items = host.exit_scoped_group(prev_mode, true);

    // If recovery terminated without running `on_tex_named_close`, balance `open_count`:
    if !matches!(outcome, StopOutcome::Closed(_)) {
        let st = host.root_state_mut::<RootUserEnvState>();
        st.open_count = st.open_count.saturating_sub(1);
    }

    let end_rel = match outcome {
        StopOutcome::Closed(close_sp) => close_sp.end(),
        StopOutcome::UnclosedRecovered { at_rel, .. } => at_rel,
        _ => host.last_rel_end(),
    }
    .max(total_hdr_sp.end());
    let total_len = end_rel.saturating_sub(hdr_sp.rel_start);
    rebase_items_in_place(&mut items, hdr_sp.rel_start, total_len);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: true,
            edit_zone: false,
        },
    ));
    Some(SemanticItem {
        rel_src_start: hdr_sp.rel_start,
        src_len: total_len,
        node,
    })
}

// ============================================================================
// 4. Built-in Wrapper & Grid Environments + Plain TeX Brace Grids
// ============================================================================

struct EnvEntryContext<'a> {
    env_name: &'a str,
    env_sym: SymbolId,
    hdr_sp: RelSpan,
    was_at_root: bool,
    parent_had_items: bool,
    parent_nest_guard: Option<DirectParentNestAllow>,
}

fn check_equation_nesting(
    host: &mut Host<'_, '_>,
    ctx: &EnvEntryContext<'_>,
    inner_is_nestable: bool,
    err_off: u32,
) -> bool {
    let allowed_at_root = ctx.was_at_root && !ctx.parent_had_items;
    let allowed_in_parent = !ctx.parent_had_items
        && ctx.parent_nest_guard.as_ref().is_some_and(|g| {
            g.is_subequations_body || (g.allow_nestable_inner_eqn && inner_is_nestable)
        });
    if !allowed_at_root && !allowed_in_parent {
        host.emit_strict_error(
            ErrorId::ERRONEOUS_NESTING_EQ,
            "Erroneous nesting of equation structures",
            ctx.hdr_sp,
            err_off,
        );
        return false;
    }
    true
}

fn rebase_items_in_place(items: &mut [SemanticItem], outer_start: u32, outer_len: u32) {
    for it in items {
        let r = it.rel_src_start.saturating_sub(outer_start).min(outer_len);
        let max_l = outer_len.saturating_sub(r);
        it.rel_src_start = r;
        if it.src_len > max_l {
            it.src_len = max_l;
        }
    }
}

fn make_zero_span_empty_ord() -> SemanticItem {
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

fn parse_vert_anchor(s: &str) -> VertAnchor {
    match s.trim() {
        "t" => VertAnchor::Top,
        "b" => VertAnchor::Bot,
        _ => VertAnchor::Axis,
    }
}

async fn eval_builtin_environment(
    host: &mut Host<'_, '_>,
    elem_id: ElementId,
    ctx: EnvEntryContext<'_>,
) -> Option<SemanticItem> {
    match elem_id {
        ID_ENV_MATH => eval_math_wrapper_env(host, ctx).await,
        ID_ENV_EQUATION | ID_ENV_EQUATION_STAR | ID_ENV_DISPLAYMATH => {
            eval_equation_wrapper_env(host, ctx).await
        }
        ID_ENV_INDENTALIGN => eval_indentalign_env(host, ctx).await,
        _ => eval_grid_environment(host, ctx, GridClosureKind::NamedEnv).await,
    }
}

async fn eval_math_wrapper_env(
    host: &mut Host<'_, '_>,
    ctx: EnvEntryContext<'_>,
) -> Option<SemanticItem> {
    let mut entry_st = host.active_style();
    entry_st.math_level = MathLevel::Inline;
    entry_st.cramped = false;

    let prev_mode = host.enter_scoped_group(entry_st, LexMode::Math, true, false);
    let outcome = host
        .continue_group_until(StopCond::ClosingTag {
            tag: GroupOpenTag::Named(DYCK_ENV_NAMED, ctx.env_sym),
            diag: ENV_DELIM_DIAG,
        })
        .await;
    let mut items = host.exit_scoped_group(prev_mode, true);

    let end_rel = match outcome {
        StopOutcome::Closed(sp) => sp.end(),
        StopOutcome::UnclosedRecovered { at_rel, .. } => at_rel,
        _ => host.last_rel_end(),
    }
    .max(ctx.hdr_sp.end());
    let total_len = end_rel.saturating_sub(ctx.hdr_sp.rel_start);
    rebase_items_in_place(&mut items, ctx.hdr_sp.rel_start, total_len);

    let mut out = Vec::with_capacity(items.len() + 1);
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
    out.extend(items);

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: out.into(),
            is_brace_scope: true,
            edit_zone: true,
        },
    ));
    Some(SemanticItem {
        rel_src_start: ctx.hdr_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_equation_wrapper_env(
    host: &mut Host<'_, '_>,
    ctx: EnvEntryContext<'_>,
) -> Option<SemanticItem> {
    let numbered = ctx.env_name == "equation";
    if !check_equation_nesting(host, &ctx, true, ctx.hdr_sp.end()) {
        return None;
    }

    let mut entry_st = host.active_style();
    entry_st.math_level = MathLevel::Disp;
    entry_st.cramped = false;

    let prev_mode = host.enter_scoped_group(entry_st, LexMode::Math, true, true);
    {
        let guard = host.group_state_mut::<EquationNestGuard>();
        guard.owns_row_tags = true;
        guard.env_is_numbered = numbered;
    }
    let outcome = host
        .continue_group_until(StopCond::ClosingTag {
            tag: GroupOpenTag::Named(DYCK_ENV_NAMED, ctx.env_sym),
            diag: ENV_DELIM_DIAG,
        })
        .await;
    let row_tag = host
        .row_state::<ActiveRowTagState>()
        .map(|s| s.spec.clone())
        .unwrap_or_default();
    let mut items = host.exit_scoped_group(prev_mode, true);

    let is_top_eqn = ctx.was_at_root
        || ctx
            .parent_nest_guard
            .as_ref()
            .is_some_and(|g| g.is_subequations_body);
    if is_top_eqn && !host.strict_errored() {
        let tagging = resolve_active_tag_form_spec_recording_reads(host).await;
        let sub_num = host
            .root_state::<RootEquationState>()
            .is_some_and(|st| st.in_subequations);
        let root_st = host.root_state_mut::<RootEquationState>();
        root_st.top_equation = Some(EquationEnvSpec {
            kind: EquationKindSpec::Equation,
            numbered,
            sub_numbered: sub_num,
            tags_left: false,
            spacing: PairSpacingSpec::Natural,
            table: None,
            tags: vec![row_tag],
            tag_forms: vec![tagging.form],
            shoves: Vec::new(),
        });
        root_st.produced_equation_node = true;
    }

    let end_rel = match outcome {
        StopOutcome::Closed(sp) => sp.end(),
        StopOutcome::UnclosedRecovered { at_rel, .. } => at_rel,
        _ => host.last_rel_end(),
    }
    .max(ctx.hdr_sp.end());
    let total_len = end_rel.saturating_sub(ctx.hdr_sp.rel_start);
    rebase_items_in_place(&mut items, ctx.hdr_sp.rel_start, total_len);

    let mut out = Vec::with_capacity(items.len() + 1);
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
    out.extend(items);

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: out.into(),
            is_brace_scope: true,
            edit_zone: true,
        },
    ));
    Some(SemanticItem {
        rel_src_start: ctx.hdr_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_indentalign_env(
    host: &mut Host<'_, '_>,
    ctx: EnvEntryContext<'_>,
) -> Option<SemanticItem> {
    let cmd_label = "\\begin{indentalign}";
    let mut parsed_shifts: [Option<SemDim>; 3] = [None, None, None];
    for slot in &mut parsed_shifts {
        let Ok(opt_res) = read_raw_opt_bracket_checked(host, cmd_label, RoleTag::OPT_0) else {
            return None;
        };
        let Some((raw_d, d_sp)) = opt_res else {
            break;
        };
        if !raw_d.is_empty() {
            match parse_tex_dimen_str(raw_d.trim()) {
                Some(d) => *slot = Some(d),
                None => {
                    let off = host.last_rel_end();
                    host.emit_strict_error(
                        ErrorId::BRACKET_MUST_BE_DIMEN,
                        format!("Bracket argument to {cmd_label} must be a dimension"),
                        d_sp,
                        off,
                    );
                    return None;
                }
            }
        }
    }

    let (lcr, lcr_sp) =
        read_raw_arg_text_checked(host, cmd_label, RoleTag::ARG_0, SemTokClass::Plain).await?;
    if lcr.len() > 3 || !lcr.chars().all(|c| matches!(c, 'l' | 'c' | 'r')) {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::BAD_ALIGNMENT,
            "Alignment must be one to three copies of l, c, or r",
            lcr_sp,
            off,
        );
        return None;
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

    let entry_st = host.active_style();
    let prev_mode = host.enter_scoped_group(entry_st, LexMode::Math, true, false);
    let outcome = host
        .continue_group_until(StopCond::ClosingTag {
            tag: GroupOpenTag::Named(DYCK_ENV_NAMED, ctx.env_sym),
            diag: ENV_DELIM_DIAG,
        })
        .await;
    let mut items = host.exit_scoped_group(prev_mode, true);

    let end_rel = match outcome {
        StopOutcome::Closed(sp) => sp.end(),
        StopOutcome::UnclosedRecovered { at_rel, .. } => at_rel,
        _ => host.last_rel_end(),
    }
    .max(lcr_sp.end());
    let total_len = end_rel.saturating_sub(ctx.hdr_sp.rel_start);
    rebase_items_in_place(&mut items, ctx.hdr_sp.rel_start, total_len);

    let inner_row = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: false,
            edit_zone: true,
        },
    ));
    let node = Arc::new(SemanticNode::new(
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
    ));
    Some(SemanticItem {
        rel_src_start: ctx.hdr_sp.rel_start,
        src_len: total_len,
        node,
    })
}

// ============================================================================
// 5. Strict Array `ColumnParser` (`array`, `darray`, `subarray`, `\newcolumntype`)
// ============================================================================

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
        unspaced: bool,
        double_rule_gap: bool,
    },
}

#[derive(Clone, Debug, Default)]
struct UserColMeta {
    is_text_col: bool,
    par_spec: Option<(SemDim, VertAnchor)>,
    fixed_box: Option<(SemDim, ColPlacement)>,
    pre_decl: String,
    post_decl: String,
}

struct StrictColParseState {
    template: String,
    i: usize,
    cur_c: char,
    slots: Vec<RawPreambleSlot>,
    v_rules: Vec<StrokeKind>,
    pending_pre: String,
    steps: usize,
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
                unspaced: false,
                double_rule_gap: true,
            });
            v_rules.push(kind);
        } else {
            *exceeded = true;
        }
    }
}

fn strict_col_get_braces(st: &mut StrictColParseState) -> Result<String, (ErrorId, String)> {
    while st.template[st.i..].starts_with(|c: char| c.is_ascii_whitespace()) {
        st.i += 1;
    }
    if st.i >= st.template.len() {
        return Err((
            ErrorId::MISSING_ARG_FOR_COLUMN,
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
    Err((ErrorId::MISSING_CLOSE_BRACE, "Missing close brace".into()))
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

fn parse_strict_array_preamble(
    host: &mut Host<'_, '_>,
    preamble: &str,
    pre_sp: RelSpan,
) -> Result<(Vec<RawPreambleSlot>, Vec<StrokeKind>), (ErrorId, String)> {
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
    let too_many = || -> (ErrorId, String) {
        (
            ErrorId::TOO_MANY_COLS,
            "Too many column specifiers (perhaps looping column definitions?)".into(),
        )
    };
    let mut dummy_exceeded = false;
    let mut col_cache: BTreeMap<char, Option<(u8, Arc<str>)>> = BTreeMap::new();

    while st.i < st.template.len() {
        st.steps += 1;
        if st.steps > STRICT_MAX_COLUMNS * 8 || st.slots.len() > STRICT_MAX_COLUMNS {
            return Err(too_many());
        }
        let c = st.template[st.i..].chars().next().expect("in range");
        st.cur_c = c;
        st.i += c.len_utf8();

        let defined = if let Some(cached) = col_cache.get(&c) {
            cached.clone()
        } else {
            let mut buf = [0u8; 4];
            let c_str = c.encode_utf8(&mut buf);
            let sym = host.intern_symbol(c_str);
            let found = match host
                .resolve_symbol(NamespaceId::COLUMN_SPEC, sym, pre_sp)
                .value
            {
                Some(BindingValue::ColumnSpec { arity, template }) => Some((arity, template)),
                _ => None,
            };
            col_cache.insert(c, found.clone());
            found
        };

        if let Some((n_args, body)) = defined {
            let mut args = Vec::with_capacity(usize::from(n_args));
            for _ in 0..n_args {
                args.push(strict_col_get_braces(&mut st)?);
            }
            let sub = strict_substitute_col_macro(&body, &args);
            let rest = &st.template[st.i..];
            if sub.len().saturating_add(rest.len()) > STRICT_MAX_TEMPLATE {
                return Err(too_many());
            }
            st.template = format!("{sub}{rest}");
            st.i = 0;
            continue;
        }

        match c {
            ' ' | '\n' | '\r' | '\t' => {}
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
                let Some(dim) = parse_tex_dimen_str(dim_s.trim()) else {
                    return Err((
                        ErrorId::MISSING_COL_DIM_OR_UNITS,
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
                let Some(dim) = parse_tex_dimen_str(arg.trim()) else {
                    return Err((
                        ErrorId::MISSING_COL_DIM_OR_UNITS,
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
                let Some(dim) = parse_tex_dimen_str(dim_s.trim()) else {
                    return Err((
                        ErrorId::MISSING_COL_DIM_OR_UNITS,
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
                            ErrorId::COL_ARG_NOT_NUM,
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
                        return Err((
                            ErrorId::ILLEGAL_PREAM_TOKEN,
                            format!("Illegal pream-token ({braces})"),
                        ));
                    }
                }
            }
            other => {
                return Err((
                    ErrorId::ILLEGAL_PREAM_TOKEN,
                    format!("Illegal pream-token ({other})"),
                ));
            }
        }
    }

    if st.slots.len() > STRICT_MAX_COLUMNS {
        return Err(too_many());
    }
    Ok((st.slots, st.v_rules))
}

fn template_has_unbraced_rowbreak(src: &str) -> bool {
    let mut depth = 0isize;
    for atom in tokenize_virtual_atoms(src, LexMode::Math, RelSpan::new(0, 0)).iter() {
        match atom.kind {
            LexAtomKind::OpenBrace => depth += 1,
            LexAtomKind::CloseBrace => depth = (depth - 1).max(0),
            LexAtomKind::ControlChar if depth == 0 && atom.text.as_str() == "\\\\" => return true,
            LexAtomKind::ControlWord
                if depth == 0 && matches!(atom.text.as_str(), "\\cr" | "\\newline") =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

async fn parse_math_snippet(
    host: &mut Host<'_, '_>,
    src: &str,
    span: RelSpan,
) -> Vec<SemanticItem> {
    let atoms = tokenize_virtual_atoms(src, LexMode::Math, span);
    if atoms.is_empty() {
        return Vec::new();
    }
    let fence = host.enter_isolated_splice(atoms.into(), span);
    let (items, _) = host
        .parse_group_until(StopCond::Eof, LexMode::Math, true)
        .await;
    host.unwind_isolated_splice(fence);
    items
}

// ============================================================================
// 6. Unified Streaming Grid & Equation-Array Parser
// ============================================================================

#[derive(Copy, Clone, PartialEq, Eq)]
enum GridClosureKind {
    NamedEnv,
    BracedArg,
    SingleTokenArg,
}

fn on_brace_grid_missing_closer(host: &mut Host<'_, '_>, _expected: GroupOpenTag, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::MISSING_CLOSE_BRACE,
        "Missing close brace",
        span,
        host.last_rel_end(),
    );
}

const BRACE_GRID_DIAG: DelimiterDiagnostics = DelimiterDiagnostics {
    on_missing_closer: on_brace_grid_missing_closer,
    on_stray_close_brace: on_env_stray_close_brace,
    on_named_mismatch: None,
};

fn is_empty_cell_node(node: &SemanticNode) -> bool {
    match &node.kind {
        SemanticKind::Row { items, .. } => {
            items.is_empty()
                || (items.len() == 1 && matches!(items[0].node.kind, SemanticKind::Placeholder))
        }
        SemanticKind::VBox { body, .. } | SemanticKind::Boxed { body, .. } => {
            is_empty_cell_node(&body.node)
        }
        SemanticKind::Placeholder => true,
        _ => false,
    }
}

fn trim_text_cell_whitespace(items: &mut Vec<SemanticItem>) {
    while items
        .first()
        .is_some_and(|it| matches!(it.node.kind, SemanticKind::WordSpace { breakable: true }))
    {
        items.remove(0);
    }
    while items
        .last()
        .is_some_and(|it| matches!(it.node.kind, SemanticKind::WordSpace { breakable: true }))
    {
        items.pop();
    }
}

/// Reads optional `*` and `[dim]` immediately following a `\\` row-break barrier inside a grid!
fn read_row_break_extra_dim(
    host: &mut Host<'_, '_>,
    cs_name: &str,
    brk_sp: RelSpan,
) -> Result<Option<SemDim>, ()> {
    if cs_name != "\\" {
        return Ok(None);
    }
    let _ = eat_optional_star(host);
    let Ok(opt_res) = read_raw_opt_bracket_checked(host, "\\\\", RoleTag::OPT_0) else {
        return Err(());
    };
    let Some((raw_d, d_sp)) = opt_res else {
        return Ok(None);
    };
    let trimmed = raw_d.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    match parse_tex_dimen_str(trimmed) {
        Some(d) => Ok(Some(d)),
        None => {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::BRACKET_MUST_BE_DIMEN,
                "Bracket argument to \\\\ must be a dimension",
                brk_sp.cover(d_sp),
                off,
            );
            Err(())
        }
    }
}

async fn eval_grid_environment(
    host: &mut Host<'_, '_>,
    ctx: EnvEntryContext<'_>,
    closure: GridClosureKind,
) -> Option<SemanticItem> {
    let env_name = ctx.env_name;
    let cmd_label = format!("\\begin{{{env_name}}}");

    let mut open_delim = None;
    let mut close_delim = None;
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
    let mut default_col_align = ColPlacement::Mid;
    let mut default_col_gap = SemDim::font_em(ONE_EM);
    let mut cols: Vec<ColSpec> = Vec::new();
    let mut raw_array_slots: Option<Vec<RawPreambleSlot>> = None;
    let mut v_rules: Vec<StrokeKind> = Vec::new();
    let mut is_pair_alignment = false;
    let mut row_jot_extra_em: EmUnit = 0;

    let mut is_eqn_display = false;
    let mut eqn_kind = EquationKindSpec::Align;
    let mut eqn_numbered = false;
    let mut eqn_spacing = PairSpacingSpec::Natural;
    let mut eqn_tags_left = false;
    let mut taggable = false;
    let mut forbid_tag = false;
    let mut single_tag = false;
    let mut is_alignment_ctx = false;
    let mut is_array_ctx = false;
    let mut takes_intertext = false;
    let mut pairs_limit: Option<usize> = None;
    let mut is_xalignat_err = false;
    let mut col_limit: Option<usize> = None;
    let mut hdr_end_rel = ctx.hdr_sp.end();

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
        "plainarray" => {
            is_array_ctx = true;
            cell_style = Some(MathLevel::Inline);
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
        "smallmatrix" => {
            is_array_ctx = true;
            is_smallmatrix = true;
            cell_style = Some(MathLevel::Script);
            row_baseline_em = em_from_f32(0.6);
            row_line_gap_em = em_from_f32(0.15);
            strut_ascent_em = 0;
            strut_descent_em = 0;
            default_col_gap = SemDim::math_mu(em_ratio(ONE_EM, 5, 18));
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
        "cases" => {
            is_array_ctx = true;
            open_delim = Some('{');
            close_delim = None;
            cell_style = Some(MathLevel::Inline);
            row_baseline_em = em_from_f32(1.44);
            strut_ascent_em = em_from_f32(1.008);
            strut_descent_em = em_from_f32(0.432);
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
            let Ok(pos_opt) = read_raw_opt_bracket_checked(host, &cmd_label, RoleTag::OPT_0) else {
                return None;
            };
            if let Some((pos_s, pos_sp)) = pos_opt {
                hdr_end_rel = hdr_end_rel.max(pos_sp.end());
                anchor = parse_vert_anchor(&pos_s);
            }
            let (pre_s, pre_sp) =
                read_raw_arg_text_checked(host, &cmd_label, RoleTag::ARG_0, SemTokClass::Plain)
                    .await?;
            hdr_end_rel = hdr_end_rel.max(pre_sp.end());
            match parse_strict_array_preamble(host, &pre_s, pre_sp) {
                Ok((p_slots, p_v)) => {
                    raw_array_slots = Some(p_slots);
                    v_rules = p_v;
                }
                Err((err_id, err_msg)) => {
                    let off = host.last_rel_end();
                    host.emit_strict_error(err_id, err_msg, pre_sp, off);
                    return None;
                }
            }
        }
        "subarray" | "substack_c" => {
            is_array_ctx = true;
            cell_style = Some(MathLevel::Script);
            cell_cramped = false;
            row_baseline_em = 0;
            row_line_gap_em = 0;
            strut_ascent_em = em_from_f32(0.49);
            strut_descent_em = em_from_f32(0.21);
            default_col_gap = SemDim::ZERO;
            let (pre_s, pre_sp) = if env_name == "substack_c" {
                ("c".to_owned(), ctx.hdr_sp)
            } else {
                let pair =
                    read_raw_arg_text_checked(host, &cmd_label, RoleTag::ARG_0, SemTokClass::Plain)
                        .await?;
                hdr_end_rel = hdr_end_rel.max(pair.1.end());
                pair
            };
            match parse_strict_array_preamble(host, &pre_s, pre_sp) {
                Ok((p_slots, p_v)) => {
                    raw_array_slots = Some(p_slots);
                    v_rules = p_v;
                }
                Err((err_id, err_msg)) => {
                    let off = host.last_rel_end();
                    host.emit_strict_error(err_id, err_msg, pre_sp, off);
                    return None;
                }
            }
        }
        "align" | "align*" | "flalign" | "flalign*" => {
            if !check_equation_nesting(host, &ctx, true, ctx.hdr_sp.end()) {
                return None;
            }
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Align;
            eqn_numbered = !env_name.ends_with('*');
            eqn_spacing = if env_name.starts_with("flalign") {
                PairSpacingSpec::Flush
            } else {
                PairSpacingSpec::Spread
            };
            taggable = true;
            is_alignment_ctx = true;
            takes_intertext = true;
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
        }
        "aligned" | "split" => {
            forbid_tag = true;
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            if env_name == "aligned" {
                let Ok(pos_opt) = read_raw_opt_bracket_checked(host, &cmd_label, RoleTag::OPT_0)
                else {
                    return None;
                };
                if let Some((pos_s, pos_sp)) = pos_opt {
                    hdr_end_rel = hdr_end_rel.max(pos_sp.end());
                    anchor = parse_vert_anchor(&pos_s);
                }
            }
        }
        "alignat" | "alignat*" | "alignedat" => {
            let is_inner_at = env_name == "alignedat";
            if is_inner_at {
                let Ok(pos_opt) = read_raw_opt_bracket_checked(host, &cmd_label, RoleTag::OPT_0)
                else {
                    return None;
                };
                if let Some((pos_s, pos_sp)) = pos_opt {
                    hdr_end_rel = hdr_end_rel.max(pos_sp.end());
                    anchor = parse_vert_anchor(&pos_s);
                }
            }
            let (n_s, n_sp) =
                read_raw_arg_text_checked(host, &cmd_label, RoleTag::ARG_0, SemTokClass::Number)
                    .await?;
            hdr_end_rel = hdr_end_rel.max(n_sp.end());
            if n_s.is_empty() || n_s.bytes().any(|b| !b.is_ascii_digit()) {
                let off = host.last_rel_end();
                host.emit_strict_error(
                    ErrorId::POSITIVE_INTEGER_ARG,
                    format!("Argument to {cmd_label} must be a positive integer"),
                    n_sp,
                    off,
                );
                return None;
            }
            pairs_limit = Some(n_s.parse::<usize>().unwrap_or(0));
            if !is_inner_at {
                if !check_equation_nesting(host, &ctx, true, host.last_rel_end()) {
                    return None;
                }
                is_eqn_display = true;
                eqn_kind = EquationKindSpec::Align;
                eqn_numbered = env_name == "alignat";
                eqn_spacing = PairSpacingSpec::Fixed;
                taggable = true;
                takes_intertext = true;
            } else {
                forbid_tag = true;
            }
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
        }
        "xalignat" | "xalignat*" | "xxalignat" => {
            let (n_s, n_sp) =
                read_raw_arg_text_checked(host, &cmd_label, RoleTag::ARG_0, SemTokClass::Number)
                    .await?;
            hdr_end_rel = hdr_end_rel.max(n_sp.end());
            if n_s.is_empty() || n_s.bytes().any(|b| !b.is_ascii_digit()) {
                let off = host.last_rel_end();
                host.emit_strict_error(
                    ErrorId::POSITIVE_INTEGER_ARG,
                    format!("Argument to {cmd_label} must be a positive integer"),
                    n_sp,
                    off,
                );
                return None;
            }
            if !check_equation_nesting(host, &ctx, true, host.last_rel_end()) {
                return None;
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
            taggable = eqn_numbered;
            forbid_tag = !eqn_numbered;
            is_alignment_ctx = true;
            takes_intertext = true;
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
        }
        "gather" | "gather*" => {
            if !check_equation_nesting(host, &ctx, false, ctx.hdr_sp.end()) {
                return None;
            }
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Gather;
            eqn_numbered = env_name == "gather";
            taggable = true;
            is_alignment_ctx = true;
            takes_intertext = true;
            cell_style = Some(MathLevel::Disp);
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = ColPlacement::Mid;
            default_col_gap = SemDim::ZERO;
        }
        "gathered" => {
            forbid_tag = true;
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = ColPlacement::Mid;
            default_col_gap = SemDim::ZERO;
            let Ok(pos_opt) = read_raw_opt_bracket_checked(host, &cmd_label, RoleTag::OPT_0) else {
                return None;
            };
            if let Some((pos_s, pos_sp)) = pos_opt {
                hdr_end_rel = hdr_end_rel.max(pos_sp.end());
                anchor = parse_vert_anchor(&pos_s);
            }
        }
        "multline" | "multline*" => {
            if !check_equation_nesting(host, &ctx, true, ctx.hdr_sp.end()) {
                return None;
            }
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Multline;
            eqn_numbered = env_name == "multline";
            taggable = true;
            single_tag = true;
            is_alignment_ctx = true;
            cell_style = Some(MathLevel::Disp);
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_align = ColPlacement::Mid;
            default_col_gap = SemDim::ZERO;
        }
        "eqnarray" | "eqnarray*" => {
            if !check_equation_nesting(host, &ctx, true, ctx.hdr_sp.end()) {
                return None;
            }
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Align;
            eqn_numbered = env_name == "eqnarray";
            eqn_spacing = PairSpacingSpec::Natural;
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
            strut_ascent_em = em_from_f32(0.85);
            strut_descent_em = em_from_f32(0.35);
            row_baseline_em = em_from_f32(1.5);
            row_line_gap_em = em_from_f32(0.4);
            default_col_gap = SemDim::ZERO;
        }
        "eqalignno" | "leqalignno" => {
            if !check_equation_nesting(host, &ctx, false, ctx.hdr_sp.end()) {
                return None;
            }
            is_eqn_display = true;
            eqn_kind = EquationKindSpec::Align;
            eqn_numbered = false;
            eqn_spacing = PairSpacingSpec::Natural;
            eqn_tags_left = env_name == "leqalignno";
            is_alignment_ctx = true;
            col_limit = Some(3);
            cell_style = Some(MathLevel::Disp);
            is_pair_alignment = true;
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

    let is_gather = matches!(env_name, "gather" | "gather*");
    let is_multline = matches!(env_name, "multline" | "multline*");
    let is_eqnarray_env = matches!(env_name, "eqnarray" | "eqnarray*");
    let is_plain_eqalignno = matches!(env_name, "eqalignno" | "leqalignno");
    let is_plaincases = env_name == "plaincases";

    let mut base_cell_style = host.active_style();
    if let Some(st) = cell_style {
        base_cell_style.math_level = st;
        base_cell_style.cramped = cell_cramped;
    }

    let max_template_subs = host
        .config_options()
        .get("maxTemplateSubtitutions")
        .and_then(OptValue::as_num)
        .map_or(10_000usize, |v| v.max(0.0) as usize);

    // Enter outer grid `GroupFrame` (`is_grid_row: true` so `ActiveRowTagState` & `ActiveGridRowState` live here!):
    let outer_prev_mode = host.enter_scoped_group(base_cell_style, LexMode::Math, true, true);
    {
        let guard = host.group_state_mut::<EquationNestGuard>();
        guard.owns_row_tags = taggable;
        guard.env_is_numbered = eqn_numbered;
        if forbid_tag {
            guard.forbid_tag_env_name = Some(Arc::from(env_name));
        }
    }
    {
        let gst = host.group_state_mut::<ActiveGridEnvState>();
        gst.env_name = Arc::from(env_name);
        gst.is_alignment = is_alignment_ctx;
        gst.is_array = is_array_ctx;
        gst.takes_intertext = takes_intertext;
        gst.col_limit = col_limit;
    }

    let mut rows_out: Vec<TableRow> = Vec::new();
    let mut row_intertexts: Vec<bool> = Vec::new();
    let mut row_tags: Vec<RowTagSpec> = Vec::new();
    let mut row_forms: Vec<TagFormSpec> = Vec::new();
    let mut row_shoves: Vec<Option<ColPlacement>> = Vec::new();
    let mut h_rules: Vec<StrokeKind> = vec![StrokeKind::None];
    let mut h_runs: Vec<Vec<StrokeKind>> = vec![Vec::new()];
    let mut max_cols = 0usize;
    let mut row_cells: Vec<SemanticItem> = Vec::new();
    let mut template_subs = 0usize;
    let mut grid_end_rel = hdr_end_rel;

    let closing_pair = match closure {
        GridClosureKind::NamedEnv => Some((
            GroupOpenTag::Named(DYCK_ENV_NAMED, ctx.env_sym),
            ENV_DELIM_DIAG,
        )),
        GridClosureKind::BracedArg => Some((GroupOpenTag::Brace, BRACE_GRID_DIAG)),
        GridClosureKind::SingleTokenArg => None,
    };
    let cell_barriers = BarrierMask::CELL_AMP
        .union(BarrierMask::ROW_BRK)
        .union(BarrierMask::TABLE_HLINE)
        .union(BarrierMask::INTERTEXT);

    if closure == GridClosureKind::SingleTokenArg {
        let single = host
            .parse_math_field(&SLOT_ARG_0, env_name, Some(base_cell_style))
            .await;
        grid_end_rel = grid_end_rel.max(single.rel_src_start + single.src_len);
        let cell_len = single.src_len;
        let cell_rel = single.rel_src_start;
        let mut rebased = single;
        rebased.rel_src_start = 0;
        let cell_node = Arc::new(SemanticNode::new(
            cell_len,
            SemanticKind::Row {
                items: Arc::from([rebased]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        rows_out.push(TableRow {
            cells: Arc::from([SemanticItem {
                rel_src_start: cell_rel,
                src_len: cell_len,
                node: cell_node,
            }]),
            extra_space: SemDim::ZERO,
            row_surface: PaintToken::Inherit,
            cell_surfaces: Arc::from([PaintToken::Inherit]),
            col0_placement: None,
        });
        row_intertexts.push(false);
        h_rules.push(StrokeKind::None);
        h_runs.push(Vec::new());
        max_cols = 1;
    } else {
        loop {
            let col_idx = row_cells.len();
            if let Some(gst) = host.group_state_mut::<ActiveGridEnvState>().into() {
                gst.row_idx = rows_out.len();
                gst.col_idx = col_idx;
            }
            if let Some(rst) = host.row_state_mut::<ActiveGridRowState>() {
                rst.spanned_cols = None;
            }

            // Consume leading col-0 `\hline` / `\hdashline` before splicing column `>{...}` templates!
            if col_idx == 0 {
                let mut hit_hline = false;
                loop {
                    host.skip_trivia();
                    let is_hl = host.peek_atom(0).and_then(|p| {
                        if p.kind == LexAtomKind::ControlWord {
                            match p.text {
                                "\\hline" => Some(StrokeKind::Solid),
                                "\\hdashline" => Some(StrokeKind::Dashed),
                                _ => None,
                            }
                        } else {
                            None
                        }
                    });
                    let Some(rk) = is_hl else {
                        break;
                    };
                    let sp = host.eat_atom(RoleTag::SEP, SemTokClass::BuiltinCommand);
                    grid_end_rel = grid_end_rel.max(sp.end());
                    if let Some(slot) = h_rules.last_mut() {
                        *slot = rk;
                    }
                    if let Some(run_slot) = h_runs.last_mut() {
                        run_slot.push(rk);
                    }
                    hit_hline = true;
                }
                if hit_hline {
                    continue;
                }
            }

            let meta = col_meta.get(col_idx);
            let is_cases_col2 = is_plaincases && col_idx == 1;
            let cell_is_text = is_cases_col2 || meta.is_some_and(|m| m.is_text_col);

            // Check if at immediate closing boundary on a trailing empty row so `>{...}` isn't spliced onto nothing!
            let mut skip_template = false;
            if col_idx == 0 && !rows_out.is_empty() {
                host.skip_trivia();
                if let Some(p) = host.peek_atom(0) {
                    if (closure == GridClosureKind::BracedArg && p.kind == LexAtomKind::CloseBrace)
                        || (closure == GridClosureKind::NamedEnv
                            && p.kind == LexAtomKind::ControlWord
                            && p.text == "\\end")
                    {
                        skip_template = true;
                    }
                } else {
                    skip_template = true;
                }
            }

            host.skip_trivia();
            let next_is_hdotsfor = host
                .peek_atom(0)
                .is_some_and(|p| p.kind == LexAtomKind::ControlWord && p.text == "\\hdotsfor");
            let run_as_text_cell = cell_is_text && !next_is_hdotsfor;

            if !skip_template
                && is_array_ctx
                && let Some(m) = meta
                && (!m.pre_decl.is_empty()
                    || !m.post_decl.is_empty()
                    || m.is_text_col
                    || m.par_spec.is_some())
                && !next_is_hdotsfor
            {
                if template_has_unbraced_rowbreak(&m.pre_decl)
                    || template_has_unbraced_rowbreak(&m.post_decl)
                {
                    let off = host.last_rel_end();
                    host.emit_strict_error(
                        ErrorId::MAX_TEMPLATE_SUB,
                        "Maximum template substitutions exceeded; is there an invalid use of \\\\ in the template?",
                        ctx.hdr_sp,
                        off,
                    );
                    break;
                }
                template_subs += 1;
                if template_subs > max_template_subs {
                    let off = host.last_rel_end();
                    host.emit_strict_error(
                        ErrorId::MAX_TEMPLATE_SUB,
                        "Maximum template substitutions exceeded; is there an invalid use of \\\\ in the template?",
                        ctx.hdr_sp,
                        off,
                    );
                    break;
                }
                if !run_as_text_cell && !m.pre_decl.is_empty() {
                    let at_sp = RelSpan::new(host.last_rel_end(), 0);
                    let atoms = tokenize_virtual_atoms(&m.pre_decl, LexMode::Math, at_sp);
                    let frame = HostSpliceFrame::from_virtual_atoms(atoms.into(), at_sp, None);
                    host.push_continuation_splice(frame);
                }
            }

            let cell_prev_mode =
                host.enter_scoped_group(base_cell_style, LexMode::Math, true, false);
            if is_gather && col_idx == 0 {
                host.group_state_mut::<DirectParentNestAllow>()
                    .allow_nestable_inner_eqn = true;
            }

            if run_as_text_cell {
                if !skip_template
                    && is_array_ctx
                    && let Some(m) = meta
                    && !m.pre_decl.is_empty()
                {
                    let at_sp = RelSpan::new(host.last_rel_end(), 0);
                    let atoms = tokenize_virtual_atoms(&m.pre_decl, LexMode::Math, at_sp);
                    let fence = host.enter_isolated_splice(atoms.into(), at_sp);
                    let _ = host.continue_group_until(StopCond::Eof).await;
                    host.unwind_isolated_splice(fence);
                }

                // Scan raw cell tokens up to depth-0 `&`, `\\`, `\cr`, `\newline`, `\end`, or `}`:
                let mut raw_text = String::new();
                let mut scanned_atoms: Vec<VirtualAtom> = Vec::new();
                let mut brace_depth = 0usize;
                let mut env_depth = 0usize;
                let mut prev_cw = false;
                let mut cell_span: Option<RelSpan> = None;

                while let Some(p) = host.peek_raw_atom(0) {
                    let kind = p.kind;
                    let txt = p.text.to_owned();
                    let frozen = p.frozen_elem;
                    let alias = p.alias_sym;
                    if brace_depth == 0 && env_depth == 0 {
                        let is_term = match kind {
                            LexAtomKind::CellSep => true,
                            LexAtomKind::CloseBrace => closure == GridClosureKind::BracedArg,
                            LexAtomKind::ControlChar => txt == "\\\\",
                            LexAtomKind::ControlWord => {
                                matches!(txt.as_str(), "\\cr" | "\\newline" | "\\end")
                            }
                            _ => false,
                        };
                        if is_term {
                            break;
                        }
                    }
                    if kind == LexAtomKind::Comment {
                        let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
                        prev_cw = false;
                        continue;
                    }
                    match kind {
                        LexAtomKind::OpenBrace => brace_depth += 1,
                        LexAtomKind::CloseBrace => brace_depth = brace_depth.saturating_sub(1),
                        LexAtomKind::ControlWord if txt == "\\begin" => env_depth += 1,
                        LexAtomKind::ControlWord if txt == "\\end" => {
                            env_depth = env_depth.saturating_sub(1);
                        }
                        _ => {}
                    }
                    let sp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                    cell_span = Some(match cell_span {
                        Some(acc) => acc.cover(sp),
                        None => sp,
                    });
                    if prev_cw
                        && !host.in_splice()
                        && sp.len == 0
                        && txt.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                    {
                        raw_text.push(' ');
                    }
                    prev_cw = kind == LexAtomKind::ControlWord;
                    raw_text.push_str(&txt);
                    scanned_atoms.push(VirtualAtom {
                        kind,
                        text: CompactAtomText::from_str_slice(&txt),
                        origin_span: sp,
                        frozen_elem: frozen,
                        alias_sym: alias,
                    });
                }

                let trimmed = raw_text.trim();
                let sp_for_text = cell_span.unwrap_or_else(|| RelSpan::new(host.last_rel_end(), 0));
                let is_already_text_cmd = is_cases_col2 && {
                    if let Some(after_t) = trimmed.strip_prefix("\\text")
                        && !after_t.starts_with(|c: char| c.is_ascii_alphabetic())
                    {
                        let arg = after_t.trim_start();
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
                            first_close == Some(arg.len() - 1)
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                };

                if is_already_text_cmd {
                    host.push_continuation_splice(HostSpliceFrame::from_virtual_atoms(
                        scanned_atoms.into(),
                        sp_for_text,
                        None,
                    ));
                } else if !is_cases_col2 {
                    // `p{w}` / `m{w}` / `b{w}` text columns wrap cell content in `\text{...}`
                    // (`Row { items: [inner_row], is_brace_scope: true }`):
                    if let Some(mut txt_it) = super::text::parse_raw_str_in_text_mode(
                        host,
                        trimmed,
                        FontChoice::Roman,
                        sp_for_text,
                    )
                    .await
                    {
                        let sl = txt_it.src_len;
                        let rs = txt_it.rel_src_start;
                        txt_it.rel_src_start = 0;
                        host.push_item(SemanticItem {
                            rel_src_start: rs,
                            src_len: sl,
                            node: Arc::new(SemanticNode::new(
                                sl,
                                SemanticKind::Row {
                                    items: Arc::from([txt_it]),
                                    is_brace_scope: true,
                                    edit_zone: true,
                                },
                            )),
                        });
                    }
                } else if !trimmed.is_empty()
                    && let Some(txt_it) = super::text::parse_raw_str_in_text_mode(
                        host,
                        trimmed,
                        FontChoice::Roman,
                        sp_for_text,
                    )
                    .await
                {
                    host.push_item(txt_it);
                }
            }

            let outcome = host
                .continue_group_until(StopCond::ClosingOrBarrier {
                    closing: closing_pair,
                    barriers: cell_barriers,
                })
                .await;

            // If this column had a `<{post}` declaration and actually produced or terminated a cell,
            // run `post_decl` inside the same cell `GroupFrame` before exiting!
            if !skip_template
                && is_array_ctx
                && let Some(m) = meta
                && !m.post_decl.is_empty()
                && !host.strict_errored()
            {
                let at_sp = RelSpan::new(host.last_rel_end(), 0);
                let atoms = tokenize_virtual_atoms(&m.post_decl, LexMode::Math, at_sp);
                let fence = host.enter_isolated_splice(atoms.into(), at_sp);
                let _ = host.continue_group_until(StopCond::Eof).await;
                host.unwind_isolated_splice(fence);
            }

            let mut cell_items = host.exit_scoped_group(cell_prev_mode, true);
            if run_as_text_cell {
                trim_text_cell_whitespace(&mut cell_items);
            }

            let finalize_cell = |mut items: Vec<SemanticItem>,
                                 c_idx: usize,
                                 m_opt: Option<&UserColMeta>|
             -> SemanticItem {
                let (c_rel, c_len) = match (items.first(), items.last()) {
                    (Some(f), Some(l)) => {
                        let s = f.rel_src_start;
                        let e = (l.rel_src_start + l.src_len).max(s);
                        (s, e.saturating_sub(s))
                    }
                    _ => (0, 0),
                };
                for it in &mut items {
                    it.rel_src_start = it.rel_src_start.saturating_sub(c_rel);
                }
                if is_eqnarray_env && c_idx == 1 && !items.is_empty() {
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
                let mut node = Arc::new(SemanticNode::new(
                    c_len,
                    SemanticKind::Row {
                        items: items.into(),
                        is_brace_scope: false,
                        edit_zone: true,
                    },
                ));
                let is_dots = matches!(&node.kind, SemanticKind::Row { items, .. }
                    if items.len() == 1 && matches!(items[0].node.kind, SemanticKind::DotsFor { .. }));
                if !is_dots && let Some(m) = m_opt {
                    if let Some((w, anc)) = m.par_spec {
                        node = Arc::new(SemanticNode::new(
                            c_len,
                            SemanticKind::VBox {
                                body: SemanticItem {
                                    rel_src_start: 0,
                                    src_len: c_len,
                                    node,
                                },
                                anchor: anc,
                                width: Some(w),
                                is_text_par: m.is_text_col,
                            },
                        ));
                    } else if let Some((w, al)) = m.fixed_box {
                        node = Arc::new(SemanticNode::new(
                            c_len,
                            SemanticKind::Boxed {
                                body: SemanticItem {
                                    rel_src_start: 0,
                                    src_len: c_len,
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
                    rel_src_start: c_rel,
                    src_len: c_len,
                    node,
                }
            };

            match outcome {
                StopOutcome::Barrier {
                    mask,
                    span: bar_sp,
                    cs_name,
                } if mask.intersects(BarrierMask::TABLE_HLINE) => {
                    grid_end_rel = grid_end_rel.max(bar_sp.end());
                    let rk = if cs_name.as_ref() == "hdashline" {
                        StrokeKind::Dashed
                    } else {
                        StrokeKind::Solid
                    };
                    if row_cells.is_empty() && cell_items.is_empty() {
                        if let Some(slot) = h_rules.last_mut() {
                            *slot = rk;
                        }
                        if let Some(run_slot) = h_runs.last_mut() {
                            run_slot.push(rk);
                        }
                    } else {
                        host.emit_strict_error(
                            ErrorId::MISPLACED,
                            format!("Misplaced \\{cs_name}"),
                            bar_sp,
                            bar_sp.end(),
                        );
                        break;
                    }
                }
                StopOutcome::Barrier {
                    mask, span: bar_sp, ..
                } if mask.intersects(BarrierMask::CELL_AMP) => {
                    grid_end_rel = grid_end_rel.max(bar_sp.end());
                    if is_cases_col2 {
                        host.emit_strict_error(
                            ErrorId::EXTRA_ALIGN_TAB,
                            "Extra alignment tab in \\cases text",
                            bar_sp,
                            bar_sp.end(),
                        );
                        break;
                    }
                    if let Some(lim) = col_limit
                        && row_cells.len() + 1 >= lim
                    {
                        host.emit_strict_error(
                            ErrorId::EXTRA_ALIGN_TAB,
                            "Extra alignment tab has been changed to \\cr",
                            bar_sp,
                            bar_sp.end(),
                        );
                        break;
                    }
                    let spanned = host
                        .row_state_mut::<ActiveGridRowState>()
                        .and_then(|r| r.spanned_cols.take());
                    let built = finalize_cell(cell_items, col_idx, meta);
                    row_cells.push(built);
                    if let Some(n_span) = spanned
                        && n_span > 1
                    {
                        for _ in 0..(n_span - 1).min(STRICT_MAX_COLUMNS) {
                            row_cells.push(SemanticItem {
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
                            });
                        }
                    }
                }
                StopOutcome::Barrier {
                    mask,
                    span: bar_sp,
                    cs_name,
                } if mask.intersects(BarrierMask::INTERTEXT) => {
                    let cs_disp = format!("\\{cs_name}");
                    let Some((it_raw, it_sp)) = read_raw_arg_text_checked(
                        host,
                        &cs_disp,
                        RoleTag::ARG_0,
                        SemTokClass::Plain,
                    )
                    .await
                    else {
                        break;
                    };
                    let tot_it_sp = bar_sp.cover(it_sp);
                    grid_end_rel = grid_end_rel.max(tot_it_sp.end());
                    if !takes_intertext {
                        host.emit_strict_error(
                            ErrorId::INVALID_USE,
                            format!("Invalid use of {cs_disp}"),
                            tot_it_sp,
                            tot_it_sp.end(),
                        );
                        break;
                    }
                    if !row_cells.is_empty() || !cell_items.is_empty() {
                        let built = finalize_cell(cell_items, col_idx, meta);
                        row_cells.push(built);
                        if let Some(p) = pairs_limit
                            && row_cells.len() > 2 * p
                        {
                            if is_xalignat_err {
                                host.emit_strict_error(
                                    ErrorId::XALIGN_OVERFLOW,
                                    format!("Extra & in row of {env_name}"),
                                    tot_it_sp,
                                    tot_it_sp.end(),
                                );
                            } else {
                                host.emit_strict_error(
                                    ErrorId::EXTRA_ALIGN_TAB,
                                    "Extra & on this line",
                                    tot_it_sp,
                                    tot_it_sp.end(),
                                );
                            }
                            break;
                        }
                        let bgs = vec![PaintToken::Inherit; row_cells.len()];
                        let shove = host.row_state::<ActiveGridRowState>().and_then(|r| r.shove);
                        max_cols = max_cols.max(row_cells.len());
                        row_intertexts.push(false);
                        row_shoves.push(shove);
                        rows_out.push(TableRow {
                            cells: std::mem::take(&mut row_cells).into(),
                            extra_space: SemDim::font_em(row_jot_extra_em),
                            row_surface: PaintToken::Inherit,
                            cell_surfaces: bgs.into(),
                            col0_placement: if is_multline { shove } else { None },
                        });
                        h_rules.push(StrokeKind::None);
                        h_runs.push(Vec::new());
                        if taggable && !single_tag {
                            let r_tag = host
                                .row_state::<ActiveRowTagState>()
                                .map(|s| s.spec.clone())
                                .unwrap_or_default();
                            row_tags.push(r_tag);
                            row_forms.push(
                                resolve_active_tag_form_spec_recording_reads(host)
                                    .await
                                    .form,
                            );
                        }
                        host.reset_active_row_states();
                    }

                    let it_node = match super::text::parse_raw_str_in_text_mode(
                        host,
                        &it_raw,
                        FontChoice::Roman,
                        RelSpan::new(0, 0),
                    )
                    .await
                    {
                        Some(it) => it.node,
                        None if host.strict_errored() => break,
                        None => Arc::new(SemanticNode::new(
                            0,
                            SemanticKind::Row {
                                items: Arc::from(&[][..]),
                                is_brace_scope: false,
                                edit_zone: false,
                            },
                        )),
                    };
                    if let Some(prev_row) = rows_out.last_mut() {
                        prev_row.extra_space.value =
                            prev_row.extra_space.value.saturating_add(ONE_EM);
                    }
                    row_intertexts.push(true);
                    row_shoves.push(None);
                    rows_out.push(TableRow {
                        cells: Arc::from([SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: it_node,
                        }]),
                        extra_space: SemDim::font_em(ONE_EM),
                        row_surface: PaintToken::Inherit,
                        cell_surfaces: Arc::from([PaintToken::Inherit]),
                        col0_placement: None,
                    });
                    h_rules.push(StrokeKind::None);
                    h_runs.push(Vec::new());
                    if taggable && !single_tag {
                        row_tags.push(RowTagSpec {
                            no_tag: true,
                            ..RowTagSpec::default()
                        });
                        row_forms.push(
                            resolve_active_tag_form_spec_recording_reads(host)
                                .await
                                .form,
                        );
                    }
                    host.reset_active_row_states();
                }
                StopOutcome::Barrier {
                    mask,
                    span: bar_sp,
                    cs_name,
                } if mask.intersects(BarrierMask::ROW_BRK) => {
                    grid_end_rel = grid_end_rel.max(bar_sp.end());
                    let Ok(brk_gap) = read_row_break_extra_dim(host, &cs_name, bar_sp) else {
                        break;
                    };
                    grid_end_rel = grid_end_rel.max(host.last_rel_end());

                    let spanned = host
                        .row_state_mut::<ActiveGridRowState>()
                        .and_then(|r| r.spanned_cols.take());
                    let shove = host.row_state::<ActiveGridRowState>().and_then(|r| r.shove);

                    let built = finalize_cell(cell_items, col_idx, meta);
                    row_cells.push(built);
                    if let Some(n_span) = spanned
                        && n_span > 1
                    {
                        for _ in 0..(n_span - 1).min(STRICT_MAX_COLUMNS) {
                            row_cells.push(SemanticItem {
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
                            });
                        }
                    }

                    if is_plain_eqalignno {
                        let tag_cell = if row_cells.len() == 3 {
                            row_cells.pop()
                        } else {
                            None
                        };
                        let r_tag = if let Some(mut tc) = tag_cell
                            && !is_empty_cell_node(&tc.node)
                        {
                            tc.rel_src_start = 0;
                            tc.src_len = 0;
                            RowTagSpec {
                                explicit_tag: Some((String::new(), tc, true)),
                                ..RowTagSpec::default()
                            }
                        } else {
                            RowTagSpec {
                                no_tag: true,
                                ..RowTagSpec::default()
                            }
                        };
                        row_tags.push(r_tag);
                        row_forms.push(
                            resolve_active_tag_form_spec_recording_reads(host)
                                .await
                                .form,
                        );
                    }

                    if let Some(p) = pairs_limit
                        && row_cells.len() > 2 * p
                    {
                        if is_xalignat_err {
                            host.emit_strict_error(
                                ErrorId::XALIGN_OVERFLOW,
                                format!("Extra & in row of {env_name}"),
                                bar_sp,
                                bar_sp.end(),
                            );
                        } else {
                            host.emit_strict_error(
                                ErrorId::EXTRA_ALIGN_TAB,
                                "Extra & on this line",
                                bar_sp,
                                bar_sp.end(),
                            );
                        }
                        break;
                    }
                    if is_multline && row_cells.len() != 1 {
                        host.emit_strict_error(
                            ErrorId::MULTLINE_ONE_COL,
                            "The rows within the multline environment must have exactly one column",
                            bar_sp,
                            bar_sp.end(),
                        );
                        break;
                    }

                    let row_extra = match brk_gap {
                        Some(g) => SemDim {
                            value: g.value.saturating_add(row_jot_extra_em),
                            unit: g.unit,
                        },
                        None => SemDim::font_em(row_jot_extra_em),
                    };
                    let bgs = vec![PaintToken::Inherit; row_cells.len()];
                    max_cols = max_cols.max(row_cells.len());
                    row_intertexts.push(false);
                    row_shoves.push(shove);
                    rows_out.push(TableRow {
                        cells: std::mem::take(&mut row_cells).into(),
                        extra_space: row_extra,
                        row_surface: PaintToken::Inherit,
                        cell_surfaces: bgs.into(),
                        col0_placement: if is_multline { shove } else { None },
                    });
                    h_rules.push(StrokeKind::None);
                    h_runs.push(Vec::new());

                    if taggable && !single_tag {
                        let r_tag = host
                            .row_state::<ActiveRowTagState>()
                            .map(|s| s.spec.clone())
                            .unwrap_or_default();
                        row_tags.push(r_tag);
                        row_forms.push(
                            resolve_active_tag_form_spec_recording_reads(host)
                                .await
                                .form,
                        );
                        host.reset_active_row_states();
                    } else if let Some(rst) = host.row_state_mut::<ActiveGridRowState>() {
                        *rst = ActiveGridRowState::default();
                    }
                }
                end_outcome => {
                    let close_end = match end_outcome {
                        StopOutcome::Closed(sp) => sp.end(),
                        StopOutcome::UnclosedRecovered { at_rel, .. } => at_rel,
                        _ => host.last_rel_end(),
                    };
                    grid_end_rel = grid_end_rel.max(close_end);

                    let spanned = host
                        .row_state_mut::<ActiveGridRowState>()
                        .and_then(|r| r.spanned_cols.take());
                    let shove = host.row_state::<ActiveGridRowState>().and_then(|r| r.shove);
                    let tag_touched = taggable
                        && !single_tag
                        && host.row_state::<ActiveRowTagState>().is_some_and(|s| {
                            s.spec.explicit_tag.is_some()
                                || s.spec.no_tag
                                || s.spec.label.is_some()
                                || s.spec.raise.is_some()
                        });

                    let need_empty_placeholder_row = rows_out.is_empty()
                        && (raw_array_slots.is_some()
                            || open_delim.is_some()
                            || close_delim.is_some()
                            || h_rules.iter().any(|&r| r != StrokeKind::None));
                    let has_row = !row_cells.is_empty()
                        || !cell_items.is_empty()
                        || shove.is_some()
                        || tag_touched
                        || need_empty_placeholder_row;

                    if has_row {
                        let built = finalize_cell(cell_items, col_idx, meta);
                        row_cells.push(built);
                        if let Some(n_span) = spanned
                            && n_span > 1
                        {
                            for _ in 0..(n_span - 1).min(STRICT_MAX_COLUMNS) {
                                row_cells.push(SemanticItem {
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
                                });
                            }
                        }

                        if is_plain_eqalignno {
                            let tag_cell = if row_cells.len() == 3 {
                                row_cells.pop()
                            } else {
                                None
                            };
                            let r_tag = if let Some(mut tc) = tag_cell
                                && !is_empty_cell_node(&tc.node)
                            {
                                tc.rel_src_start = 0;
                                tc.src_len = 0;
                                RowTagSpec {
                                    explicit_tag: Some((String::new(), tc, true)),
                                    ..RowTagSpec::default()
                                }
                            } else {
                                RowTagSpec {
                                    no_tag: true,
                                    ..RowTagSpec::default()
                                }
                            };
                            row_tags.push(r_tag);
                            row_forms.push(
                                resolve_active_tag_form_spec_recording_reads(host)
                                    .await
                                    .form,
                            );
                        }

                        if let Some(p) = pairs_limit
                            && row_cells.len() > 2 * p
                        {
                            let err_sp = RelSpan::new(close_end, 0);
                            if is_xalignat_err {
                                host.emit_strict_error(
                                    ErrorId::XALIGN_OVERFLOW,
                                    format!("Extra & in row of {env_name}"),
                                    err_sp,
                                    close_end,
                                );
                            } else {
                                host.emit_strict_error(
                                    ErrorId::EXTRA_ALIGN_TAB,
                                    "Extra & on this line",
                                    err_sp,
                                    close_end,
                                );
                            }
                            break;
                        }
                        if is_multline && row_cells.len() != 1 {
                            let err_sp = RelSpan::new(close_end, 0);
                            host.emit_strict_error(
                                ErrorId::MULTLINE_ONE_COL,
                                "The rows within the multline environment must have exactly one column",
                                err_sp,
                                close_end,
                            );
                            break;
                        }

                        let bgs = vec![PaintToken::Inherit; row_cells.len()];
                        max_cols = max_cols.max(row_cells.len());
                        row_intertexts.push(false);
                        row_shoves.push(shove);
                        rows_out.push(TableRow {
                            cells: std::mem::take(&mut row_cells).into(),
                            extra_space: SemDim::ZERO,
                            row_surface: PaintToken::Inherit,
                            cell_surfaces: bgs.into(),
                            col0_placement: if is_multline { shove } else { None },
                        });
                        h_rules.push(StrokeKind::None);
                        h_runs.push(Vec::new());

                        if taggable && !single_tag {
                            let r_tag = host
                                .row_state::<ActiveRowTagState>()
                                .map(|s| s.spec.clone())
                                .unwrap_or_default();
                            row_tags.push(r_tag);
                            row_forms.push(
                                resolve_active_tag_form_spec_recording_reads(host)
                                    .await
                                    .form,
                            );
                        }
                    } else if row_jot_extra_em != 0
                        && let Some(last_r) = rows_out.last_mut()
                    {
                        last_r.extra_space.value =
                            last_r.extra_space.value.saturating_sub(row_jot_extra_em);
                    }

                    if taggable && single_tag {
                        let r_tag = host
                            .row_state::<ActiveRowTagState>()
                            .map(|s| s.spec.clone())
                            .unwrap_or_default();
                        row_tags.push(r_tag);
                        row_forms.push(
                            resolve_active_tag_form_spec_recording_reads(host)
                                .await
                                .form,
                        );
                    }
                    break;
                }
            }
        }
    }

    let _ = host.exit_scoped_group(outer_prev_mode, true);

    let total_len = grid_end_rel.saturating_sub(ctx.hdr_sp.rel_start);

    // Rebase each cell's `rel_src_start` relative to `ctx.hdr_sp.rel_start`:
    for row in &mut rows_out {
        if let Some(cells_mut) = Arc::get_mut(&mut row.cells) {
            rebase_items_in_place(cells_mut, ctx.hdr_sp.rel_start, total_len);
        }
    }

    // Post-process `multline[*]`:
    if is_multline {
        let num_rows = rows_out.len();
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
                let wrapped = vec![
                    make_zero_span_empty_ord(),
                    SemanticItem {
                        rel_src_start: 0,
                        src_len: col0.src_len,
                        node: Arc::clone(&col0.node),
                    },
                ];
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

    // Assemble `array_slots` / `cols` / `v_rules`:
    let is_subarray = matches!(env_name, "subarray" | "substack_c");
    let canonical_env_name = if env_name == "substack_c" {
        "subarray"
    } else {
        env_name
    };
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
        let sep_sp = RelSpan::new(hdr_end_rel, 0);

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
                            host.emit_strict_error(
                                ErrorId::MAX_TEMPLATE_SUB,
                                "Maximum template substitutions exceeded; is there an invalid use of \\\\ in the template?",
                                ctx.hdr_sp,
                                hdr_end_rel,
                            );
                            return None;
                        }
                        let mut sep_items = parse_math_snippet(host, &src, sep_sp).await;
                        for si in &mut sep_items {
                            si.rel_src_start = 0;
                            si.src_len = 0;
                        }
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
                    canonical_env_name,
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

    let h_rule_runs = h_runs
        .iter()
        .any(|r| r.len() > 1)
        .then(|| h_runs.into_iter().map(Arc::from).collect::<Vec<_>>().into());

    let spec = TableSpec {
        env_name: canonical_env_name.to_owned(),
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
        min_width: None,
        col_surfaces: Arc::from([]),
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

    let is_top_eqn = ctx.was_at_root
        || ctx
            .parent_nest_guard
            .as_ref()
            .is_some_and(|g| g.is_subequations_body);
    if is_eqn_display && is_top_eqn && !host.strict_errored() {
        let sub_num = host
            .root_state::<RootEquationState>()
            .is_some_and(|st| st.in_subequations);
        let root_st = host.root_state_mut::<RootEquationState>();
        root_st.top_equation = Some(EquationEnvSpec {
            kind: eqn_kind,
            numbered: eqn_numbered,
            sub_numbered: sub_num,
            tags_left: eqn_tags_left,
            spacing: eqn_spacing,
            table: Some(Box::new(spec.clone())),
            tags: row_tags,
            tag_forms: row_forms,
            shoves: row_shoves,
        });
        root_st.produced_equation_node = true;
    }

    let table_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Table(Box::new(spec)),
    ));

    let final_node = if canonical_env_name == "plaincases" {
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
        let seg_row = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([thin_left, tbl_item]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        Arc::new(SemanticNode::new(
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
        ))
    } else if is_smallmatrix || is_plain_matrix {
        let thin_dim = SemDim::math_mu(em_ratio(ONE_EM, 3, 18));
        let empty_ord = make_zero_span_empty_ord();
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
        let small_row = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([empty_ord, thin_left, tbl_item, thin_right]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        if canonical_env_name == "plainpmatrix" {
            Arc::new(SemanticNode::new(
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
            ))
        } else {
            small_row
        }
    } else {
        table_node
    };

    Some(SemanticItem {
        rel_src_start: ctx.hdr_sp.rel_start,
        src_len: total_len,
        node: final_node,
    })
}

/// Evaluates plain TeX brace-grid commands (`\matrix`, `\pmatrix`, `\array`, `\cases`, `\eqalign`,
/// `\eqalignno`, `\leqalignno`, `\displaylines`) and `amsmath` `\substack`.
async fn eval_brace_grid_cmd(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let (spec, mapped_env): (&ElementSpec, &str) = match site.elem_id {
        ID_PLAIN_ARRAY => (&ELEM_PLAIN_ARRAY, "plainmatrix"),
        ID_PLAIN_MATRIX => (&ELEM_PLAIN_MATRIX, "plainmatrix"),
        ID_PLAIN_PMATRIX => (&ELEM_PLAIN_PMATRIX, "plainpmatrix"),
        ID_PLAIN_CASES => (&ELEM_PLAIN_CASES, "plaincases"),
        ID_EQALIGN => (&ELEM_EQALIGN, "eqalign"),
        ID_EQALIGNNO => (&ELEM_EQALIGNNO, "eqalignno"),
        ID_LEQALIGNNO => (&ELEM_LEQALIGNNO, "leqalignno"),
        ID_DISPLAYLINES => (&ELEM_DISPLAYLINES, "displaylines"),
        _ => (&ELEM_SUBSTACK, "substack_c"),
    };
    let cs_display = site.display_name(spec, host);
    let was_at_root = host.is_at_root_group();
    let parent_had_items = host.active_group_has_items();
    let parent_nest_guard = host.group_state::<DirectParentNestAllow>().cloned();

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    if !expand_leading_macros_for_arg(host).await {
        host.close_node(marker, None);
        return None;
    }
    let Some(peek) = host.peek_atom(0) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_ARG_FOR,
            format!("Missing argument for {cs_display}"),
            cmd_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    };
    if peek.kind == LexAtomKind::CloseBrace {
        let sp = peek.span;
        host.emit_strict_error(
            ErrorId::EXTRA_CLOSE_LOOKING,
            format!("Extra close brace while looking for {cs_display}"),
            sp,
            sp.end(),
        );
        host.close_node(marker, None);
        return None;
    }

    let (hdr_sp, closure) = if peek.kind == LexAtomKind::OpenBrace {
        let ob = host.eat_atom_with_dyck(
            RoleTag::OPEN,
            SemTokClass::Delimiter,
            crate::parse::host::DyckSummary::open(GroupOpenTag::Brace),
        );
        (cmd_sp.cover(ob), GridClosureKind::BracedArg)
    } else {
        (cmd_sp, GridClosureKind::SingleTokenArg)
    };

    let dummy_sym = host.intern_symbol(mapped_env);
    let ctx = EnvEntryContext {
        env_name: mapped_env,
        env_sym: dummy_sym,
        hdr_sp,
        was_at_root,
        parent_had_items,
        parent_nest_guard,
    };
    let res = eval_grid_environment(host, ctx, closure).await;
    host.close_container_node(marker, res.as_ref().map(|it| &it.node));
    res
}

// ============================================================================
// 7. Standalone Grid Directives (`\\`, `\cr`, `\newline`, `\hline`, `\newcolumntype`,
//    `\breakAlign`, `\hdotsfor`, `\intertext`, `\shoveleft`, `\shoveright`)
// ============================================================================

fn eval_top_row_break(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let mut tot_sp = cmd_sp;

    if site.elem_id == ID_ROW_BREAK {
        if let Some(star_sp) = eat_optional_star(host) {
            tot_sp = tot_sp.cover(star_sp);
        }
        let Ok(opt_res) = read_raw_opt_bracket_checked(host, "\\\\", RoleTag::OPT_0) else {
            host.close_node(marker, None);
            return None;
        };
        if let Some((raw_d, d_sp)) = opt_res {
            tot_sp = tot_sp.cover(d_sp);
            let trimmed = raw_d.trim();
            if !trimmed.is_empty() && parse_tex_dimen_str(trimmed).is_none() {
                let off = host.last_rel_end();
                host.emit_strict_error(
                    ErrorId::BRACKET_MUST_BE_DIMEN,
                    "Bracket argument to \\\\ must be a dimension",
                    tot_sp,
                    off,
                );
                host.close_node(marker, None);
                return None;
            }
        }
    }

    let node = Arc::new(SemanticNode::new(
        tot_sp.len,
        SemanticKind::Penalty(-10_000),
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: tot_sp.rel_start,
        src_len: tot_sp.len,
        node,
    })
}

fn eval_misplaced_table_cmd(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = match site.elem_id {
        ID_CR => &ELEM_CR,
        ID_HDASHLINE => &ELEM_HDASHLINE,
        _ => &ELEM_HLINE,
    };
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, host.lex_mode());
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.emit_strict_error(
        ErrorId::MISPLACED,
        format!("Misplaced {cs_display}"),
        sp,
        sp.end(),
    );
    host.close_node(marker, None);
    None
}

fn eval_misplaced_intertext(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_INTERTEXT, host);
    let marker = host.open_node(ID_INTERTEXT, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.emit_strict_error(
        ErrorId::INVALID_USE,
        format!("Invalid use of {cs_display}"),
        sp,
        sp.end(),
    );
    host.close_node(marker, None);
    None
}

async fn eval_newcolumntype(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_NEWCOLUMNTYPE, host);
    let marker = host.open_node(ID_NEWCOLUMNTYPE, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((col_str, col_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::MacroDef).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Ok(n_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let n_str = n_opt
        .as_ref()
        .map_or_else(|| "0".to_owned(), |(s, _)| s.clone());
    let Some((spec_str, spec_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_1, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let tot_sp = cmd_sp.cover(spec_sp);
    let err_off = host.last_rel_end();

    let mut chars = col_str.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        host.emit_strict_error(
            ErrorId::COL_SPEC_ONE_CHAR,
            format!("Column specifier must be exactly one character: {col_str}"),
            col_sp,
            err_off,
        );
        host.close_node(marker, None);
        return None;
    };

    let Some(count) = (!n_str.is_empty() && n_str.bytes().all(|b| b.is_ascii_digit()))
        .then(|| n_str.parse::<u8>().ok())
        .flatten()
    else {
        host.emit_strict_error(
            ErrorId::POSITIVE_INTEGER_ARG,
            format!("Argument to {n_str} must be a positive integer"),
            tot_sp,
            err_off,
        );
        host.close_node(marker, None);
        return None;
    };

    let mut ch_buf = [0u8; 4];
    let ch_txt = ch.encode_utf8(&mut ch_buf);
    let sym = host.intern_symbol(ch_txt);
    let is_global = super::defs::take_pending_global(host);
    host.define_symbol(BindingDecl {
        namespace: NamespaceId::COLUMN_SPEC,
        symbol: sym,
        value: BindingValue::ColumnSpec {
            arity: count,
            template: Arc::from(spec_str.as_str()),
        },
        name_span: col_sp,
        decl_span: tot_sp,
        is_global,
        preview: Arc::from(format!("\\newcolumntype{{{ch}}}")),
    });

    host.close_node(marker, None);
    None
}

async fn eval_break_align(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_BREAK_ALIGN, host);
    let entry_not_first = host.active_group_has_items();
    let grid_info = host
        .enclosing_group_state::<ActiveGridEnvState>()
        .filter(|a| a.is_alignment || a.is_array)
        .map(|a| (a.row_idx, a.col_idx));

    let marker = host.open_node(ID_BREAK_ALIGN, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((row_idx, col_idx)) = grid_info else {
        host.emit_strict_error(
            ErrorId::BREAK_ALIGN_CONTEXT,
            format!("{cs_display} must be used in an alignment environment"),
            cmd_sp,
            cmd_sp.end(),
        );
        host.close_node(marker, None);
        return None;
    };

    let Some((kind_raw, kind_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let after_kind = host.last_rel_end();
    let kind = kind_raw.trim();
    let max_groups = match kind {
        "c" => {
            if entry_not_first {
                host.emit_strict_error(
                    ErrorId::BREAK_ALIGN_CONTEXT,
                    format!("{cs_display}{{c}} must be at the beginning of an alignment entry"),
                    kind_sp,
                    after_kind,
                );
                host.close_node(marker, None);
                return None;
            }
            1usize
        }
        "r" => {
            if col_idx > 0 || entry_not_first {
                host.emit_strict_error(
                    ErrorId::BREAK_ALIGN_CONTEXT,
                    format!("{cs_display}{{r}} must be at the beginning of an alignment row"),
                    kind_sp,
                    after_kind,
                );
                host.close_node(marker, None);
                return None;
            }
            usize::MAX
        }
        "t" => {
            if row_idx > 0 || col_idx > 0 || entry_not_first {
                host.emit_strict_error(
                    ErrorId::BREAK_ALIGN_CONTEXT,
                    format!("{cs_display}{{t}} must be at the beginning of an alignment"),
                    kind_sp,
                    after_kind,
                );
                host.close_node(marker, None);
                return None;
            }
            usize::MAX
        }
        _ => {
            host.emit_strict_error(
                ErrorId::BREAK_ALIGN_CONTEXT,
                format!("First argument to {cs_display} must be one of c, r, or t"),
                kind_sp,
                after_kind,
            );
            host.close_node(marker, None);
            return None;
        }
    };

    let Some((spec_raw, spec_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_1, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let after_spec = host.last_rel_end();
    let mut align_count = 0usize;
    for ch in spec_raw.chars().filter(|c| !c.is_whitespace()) {
        if !matches!(ch, 't' | 'b' | 'm' | 'c') {
            host.emit_strict_error(
                ErrorId::INVALID_ALIGN_CHAR,
                format!("Invalid alignment character: {ch}"),
                spec_sp,
                after_spec,
            );
            host.close_node(marker, None);
            return None;
        }
        align_count += 1;
    }
    if align_count > max_groups {
        host.emit_strict_error(
            ErrorId::TOO_MANY_ALIGN_CHARS,
            format!("Too many alignment characters: {spec_raw}"),
            spec_sp,
            after_spec,
        );
        host.close_node(marker, None);
        return None;
    }

    host.close_node(marker, None);
    None
}

fn eval_shove_ams(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_left = site.elem_id == ID_SHOVELEFT;
    let spec = if is_left {
        &ELEM_SHOVELEFT
    } else {
        &ELEM_SHOVERIGHT
    };
    let cs_display = site.display_name(spec, host);
    let cell_has_items = host.active_group_has_items();
    let in_multline = host
        .enclosing_group_state::<ActiveGridEnvState>()
        .is_some_and(|a| matches!(a.env_name.as_ref(), "multline" | "multline*"));

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    if !in_multline {
        host.emit_strict_error(
            ErrorId::SHOVE_ENV_ONLY,
            format!("{cs_display} only allowed in multline environment"),
            cmd_sp,
            cmd_sp.end(),
        );
        host.close_node(marker, None);
        return None;
    }
    if cell_has_items {
        host.emit_strict_error(
            ErrorId::SHOVE_AT_START,
            format!("{cs_display} must come at the beginning of the line"),
            cmd_sp,
            cmd_sp.end(),
        );
        host.close_node(marker, None);
        return None;
    }
    if let Some(rst) = host.row_state_mut::<ActiveGridRowState>() {
        rst.shove = Some(if is_left {
            ColPlacement::Start
        } else {
            ColPlacement::End
        });
    }

    host.close_node(marker, None);
    None
}

async fn eval_hdotsfor(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_HDOTSFOR, host);
    let cell_has_items = host.active_group_has_items();
    let marker = host.open_node(ID_HDOTSFOR, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let mut tot_sp = cmd_sp;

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

    let Ok(sp_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let spread = if let Some((sp_str, sp_sp)) = sp_opt {
        tot_sp = tot_sp.cover(sp_sp);
        let Some(f) = parse_ams_factor(&sp_str) else {
            let off = host.last_rel_end();
            host.emit_strict_error(ErrorId::INVALID_NUMBER, "Invalid number", sp_sp, off);
            host.close_node(marker, None);
            return None;
        };
        f
    } else {
        1.0f32
    };

    let Some((cols_raw, cols_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Number).await
    else {
        host.close_node(marker, None);
        return None;
    };
    tot_sp = tot_sp.cover(cols_sp);
    let after_arg = host.last_rel_end();

    let Some(n_i64) = parse_ams_int(&cols_raw).filter(|&v| v >= 1) else {
        host.emit_strict_error(
            ErrorId::INVALID_NUMBER,
            "Invalid number",
            cols_sp,
            after_arg,
        );
        host.close_node(marker, None);
        return None;
    };
    let n = n_i64 as usize;
    let max_buf = host
        .config_options()
        .get("maxBuffer")
        .and_then(OptValue::as_num)
        .map_or(5120usize, |v| v.max(0.0) as usize);
    if n > max_buf {
        host.emit_strict_error(
            ErrorId::BUFFER_EXCEEDED,
            "MathJax internal buffer size exceeded; is there a recursive macro call?",
            tot_sp,
            after_arg,
        );
        host.close_node(marker, None);
        return None;
    }

    let grid_check = host
        .enclosing_group_state::<ActiveGridEnvState>()
        .map(|a| (a.is_alignment || a.is_array, a.col_idx, a.col_limit));
    let already_spanned = host
        .row_state::<ActiveGridRowState>()
        .is_some_and(|r| r.spanned_cols.is_some());

    match grid_check {
        Some((true, col_idx, col_lim)) if !cell_has_items && !already_spanned => {
            if let Some(lim) = col_lim
                && col_idx.saturating_add(n) > lim
            {
                host.emit_strict_error(
                    ErrorId::EXTRA_ALIGN_TAB,
                    "Extra alignment tab has been changed to \\cr",
                    tot_sp,
                    after_arg,
                );
                host.close_node(marker, None);
                return None;
            }
            if let Some(rst) = host.row_state_mut::<ActiveGridRowState>() {
                rst.spanned_cols = Some(n);
            }
        }
        _ => {
            host.emit_strict_error(
                ErrorId::MISPLACED,
                format!("Misplaced {cs_display}"),
                tot_sp,
                after_arg,
            );
            host.close_node(marker, None);
            return None;
        }
    }

    let node = Arc::new(SemanticNode::new(
        tot_sp.len,
        SemanticKind::DotsFor {
            columns: n as u32,
            spread_em: em_from_f32(spread.max(0.0)),
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: tot_sp.rel_start,
        src_len: tot_sp.len,
        node,
    })
}

// ============================================================================
// 8. Static `ElementSpec` Descriptors (`BASE_GRID_ELEMENTS`, `AMS_GRID_ELEMENTS`)
// ============================================================================

macro_rules! def_env_spec {
    ($static_name:ident, $id:expr, $pkg:expr, $env_str:literal) => {
        static $static_name: ElementSpec = ElementSpec {
            id: $id,
            debug_name: $env_str,
            package: $pkg,
            triggers: &[TriggerPattern::Environment($env_str)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra {
                mutates_container_state: true,
                ..ElementAlgebra::PURE_ATOM
            },
            slots: &[],
            doc: ElementDoc::EMPTY,
            dispatch: ElementDispatch::Sync(eval_unreachable_env),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

fn eval_unreachable_env(_host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    None
}

pub(crate) static ELEM_BEGIN: ElementSpec = ElementSpec {
    id: ID_BEGIN,
    debug_name: "begin",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("begin")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::OpenNamed(DYCK_ENV_NAMED),
        mutates_container_state: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_begin),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_END: ElementSpec = ElementSpec {
    id: ID_END,
    debug_name: "end",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("end")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::CloseNamed(DYCK_ENV_NAMED),
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_end),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_ROW_BREAK: ElementSpec = ElementSpec {
    id: ID_ROW_BREAK,
    debug_name: "\\",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("\\")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::ROW_BRK,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_top_row_break),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_CR: ElementSpec = ElementSpec {
    id: ID_CR,
    debug_name: "cr",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("cr")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::ROW_BRK,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_misplaced_table_cmd),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_NEWLINE: ElementSpec = ElementSpec {
    id: ID_NEWLINE,
    debug_name: "newline",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("newline")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::ROW_BRK,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_top_row_break),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_HLINE: ElementSpec = ElementSpec {
    id: ID_HLINE,
    debug_name: "hline",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("hline")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::TABLE_HLINE,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_misplaced_table_cmd),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_HDASHLINE: ElementSpec = ElementSpec {
    id: ID_HDASHLINE,
    debug_name: "hdashline",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("hdashline")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::TABLE_HLINE,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_misplaced_table_cmd),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_NEWCOLUMNTYPE: ElementSpec = ElementSpec {
    id: ID_NEWCOLUMNTYPE,
    debug_name: "newcolumntype",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("newcolumntype")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_newcolumntype),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_BREAK_ALIGN: ElementSpec = ElementSpec {
    id: ID_BREAK_ALIGN,
    debug_name: "breakAlign",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("breakAlign")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_break_align),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

macro_rules! def_brace_grid_cmd {
    ($static_name:ident, $id:expr, $pkg:expr, $cs:literal) => {
        pub(crate) static $static_name: ElementSpec = ElementSpec {
            id: $id,
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra {
                mutates_container_state: true,
                ..ElementAlgebra::PURE_ATOM
            },
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_brace_grid_cmd),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_brace_grid_cmd!(ELEM_PLAIN_ARRAY, ID_PLAIN_ARRAY, PKG_BASE, "array");
def_brace_grid_cmd!(ELEM_PLAIN_MATRIX, ID_PLAIN_MATRIX, PKG_BASE, "matrix");
def_brace_grid_cmd!(ELEM_PLAIN_PMATRIX, ID_PLAIN_PMATRIX, PKG_BASE, "pmatrix");
def_brace_grid_cmd!(ELEM_PLAIN_CASES, ID_PLAIN_CASES, PKG_BASE, "cases");
def_brace_grid_cmd!(ELEM_EQALIGN, ID_EQALIGN, PKG_BASE, "eqalign");
def_brace_grid_cmd!(ELEM_EQALIGNNO, ID_EQALIGNNO, PKG_BASE, "eqalignno");
def_brace_grid_cmd!(ELEM_LEQALIGNNO, ID_LEQALIGNNO, PKG_BASE, "leqalignno");
def_brace_grid_cmd!(ELEM_DISPLAYLINES, ID_DISPLAYLINES, PKG_BASE, "displaylines");
def_brace_grid_cmd!(ELEM_SUBSTACK, ID_SUBSTACK, PKG_AMS, "substack");

pub(crate) static ELEM_HDOTSFOR: ElementSpec = ElementSpec {
    id: ID_HDOTSFOR,
    debug_name: "hdotsfor",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("hdotsfor")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_hdotsfor),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_INTERTEXT: ElementSpec = ElementSpec {
    id: ID_INTERTEXT,
    debug_name: "intertext",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("intertext")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::INTERTEXT,
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_misplaced_intertext),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_SHOVELEFT: ElementSpec = ElementSpec {
    id: ID_SHOVELEFT,
    debug_name: "shoveleft",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("shoveleft")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_shove_ams),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_SHOVERIGHT: ElementSpec = ElementSpec {
    id: ID_SHOVERIGHT,
    debug_name: "shoveright",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("shoveright")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_shove_ams),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// Base environments (`ENVS_BASE`):
def_env_spec!(ELEM_ENV_ARRAY, ID_ENV_ARRAY, PKG_BASE, "array");
def_env_spec!(ELEM_ENV_DARRAY, ID_ENV_DARRAY, PKG_BASE, "darray");
def_env_spec!(
    ELEM_ENV_DISPLAYMATH,
    ID_ENV_DISPLAYMATH,
    PKG_BASE,
    "displaymath"
);
def_env_spec!(ELEM_ENV_EQNARRAY, ID_ENV_EQNARRAY, PKG_BASE, "eqnarray");
def_env_spec!(ELEM_ENV_EQUATION, ID_ENV_EQUATION, PKG_BASE, "equation");
def_env_spec!(
    ELEM_ENV_INDENTALIGN,
    ID_ENV_INDENTALIGN,
    PKG_BASE,
    "indentalign"
);
def_env_spec!(ELEM_ENV_MATH, ID_ENV_MATH, PKG_BASE, "math");

// AMS environments (`ENVS_AMS`):
def_env_spec!(
    ELEM_ENV_BMATRIX_BRACE,
    ID_ENV_BMATRIX_BRACE,
    PKG_AMS,
    "Bmatrix"
);
def_env_spec!(ELEM_ENV_VMATRIX_DBL, ID_ENV_VMATRIX_DBL, PKG_AMS, "Vmatrix");
def_env_spec!(ELEM_ENV_ALIGN, ID_ENV_ALIGN, PKG_AMS, "align");
def_env_spec!(ELEM_ENV_ALIGN_STAR, ID_ENV_ALIGN_STAR, PKG_AMS, "align*");
def_env_spec!(ELEM_ENV_ALIGNAT, ID_ENV_ALIGNAT, PKG_AMS, "alignat");
def_env_spec!(
    ELEM_ENV_ALIGNAT_STAR,
    ID_ENV_ALIGNAT_STAR,
    PKG_AMS,
    "alignat*"
);
def_env_spec!(ELEM_ENV_ALIGNED, ID_ENV_ALIGNED, PKG_AMS, "aligned");
def_env_spec!(ELEM_ENV_ALIGNEDAT, ID_ENV_ALIGNEDAT, PKG_AMS, "alignedat");
def_env_spec!(
    ELEM_ENV_BMATRIX_BRACK,
    ID_ENV_BMATRIX_BRACK,
    PKG_AMS,
    "bmatrix"
);
def_env_spec!(ELEM_ENV_CASES, ID_ENV_CASES, PKG_AMS, "cases");
def_env_spec!(
    ELEM_ENV_EQNARRAY_STAR,
    ID_ENV_EQNARRAY_STAR,
    PKG_AMS,
    "eqnarray*"
);
def_env_spec!(
    ELEM_ENV_EQUATION_STAR,
    ID_ENV_EQUATION_STAR,
    PKG_AMS,
    "equation*"
);
def_env_spec!(ELEM_ENV_FLALIGN, ID_ENV_FLALIGN, PKG_AMS, "flalign");
def_env_spec!(
    ELEM_ENV_FLALIGN_STAR,
    ID_ENV_FLALIGN_STAR,
    PKG_AMS,
    "flalign*"
);
def_env_spec!(ELEM_ENV_GATHER, ID_ENV_GATHER, PKG_AMS, "gather");
def_env_spec!(ELEM_ENV_GATHER_STAR, ID_ENV_GATHER_STAR, PKG_AMS, "gather*");
def_env_spec!(ELEM_ENV_GATHERED, ID_ENV_GATHERED, PKG_AMS, "gathered");
def_env_spec!(ELEM_ENV_MATRIX, ID_ENV_MATRIX, PKG_AMS, "matrix");
def_env_spec!(ELEM_ENV_MULTLINE, ID_ENV_MULTLINE, PKG_AMS, "multline");
def_env_spec!(
    ELEM_ENV_MULTLINE_STAR,
    ID_ENV_MULTLINE_STAR,
    PKG_AMS,
    "multline*"
);
def_env_spec!(ELEM_ENV_PMATRIX, ID_ENV_PMATRIX, PKG_AMS, "pmatrix");
def_env_spec!(
    ELEM_ENV_SMALLMATRIX,
    ID_ENV_SMALLMATRIX,
    PKG_AMS,
    "smallmatrix"
);
def_env_spec!(ELEM_ENV_SPLIT, ID_ENV_SPLIT, PKG_AMS, "split");
def_env_spec!(ELEM_ENV_SUBARRAY, ID_ENV_SUBARRAY, PKG_AMS, "subarray");
def_env_spec!(
    ELEM_ENV_VMATRIX_PIPE,
    ID_ENV_VMATRIX_PIPE,
    PKG_AMS,
    "vmatrix"
);
def_env_spec!(ELEM_ENV_XALIGNAT, ID_ENV_XALIGNAT, PKG_AMS, "xalignat");
def_env_spec!(
    ELEM_ENV_XALIGNAT_STAR,
    ID_ENV_XALIGNAT_STAR,
    PKG_AMS,
    "xalignat*"
);
def_env_spec!(ELEM_ENV_XXALIGNAT, ID_ENV_XXALIGNAT, PKG_AMS, "xxalignat");

pub(crate) static BASE_GRID_ELEMENTS: &[&ElementSpec] = &[
    &ELEM_BEGIN,
    &ELEM_END,
    &ELEM_ROW_BREAK,
    &ELEM_CR,
    &ELEM_NEWLINE,
    &ELEM_HLINE,
    &ELEM_HDASHLINE,
    &ELEM_NEWCOLUMNTYPE,
    &ELEM_BREAK_ALIGN,
    &ELEM_PLAIN_ARRAY,
    &ELEM_PLAIN_MATRIX,
    &ELEM_PLAIN_PMATRIX,
    &ELEM_PLAIN_CASES,
    &ELEM_EQALIGN,
    &ELEM_EQALIGNNO,
    &ELEM_LEQALIGNNO,
    &ELEM_DISPLAYLINES,
    &ELEM_ENV_ARRAY,
    &ELEM_ENV_DARRAY,
    &ELEM_ENV_DISPLAYMATH,
    &ELEM_ENV_EQNARRAY,
    &ELEM_ENV_EQUATION,
    &ELEM_ENV_INDENTALIGN,
    &ELEM_ENV_MATH,
];

pub(crate) static AMS_GRID_ELEMENTS: &[&ElementSpec] = &[
    &ELEM_SUBSTACK,
    &ELEM_HDOTSFOR,
    &ELEM_INTERTEXT,
    &ELEM_SHOVELEFT,
    &ELEM_SHOVERIGHT,
    &ELEM_ENV_BMATRIX_BRACE,
    &ELEM_ENV_VMATRIX_DBL,
    &ELEM_ENV_ALIGN,
    &ELEM_ENV_ALIGN_STAR,
    &ELEM_ENV_ALIGNAT,
    &ELEM_ENV_ALIGNAT_STAR,
    &ELEM_ENV_ALIGNED,
    &ELEM_ENV_ALIGNEDAT,
    &ELEM_ENV_BMATRIX_BRACK,
    &ELEM_ENV_CASES,
    &ELEM_ENV_EQNARRAY_STAR,
    &ELEM_ENV_EQUATION_STAR,
    &ELEM_ENV_FLALIGN,
    &ELEM_ENV_FLALIGN_STAR,
    &ELEM_ENV_GATHER,
    &ELEM_ENV_GATHER_STAR,
    &ELEM_ENV_GATHERED,
    &ELEM_ENV_MATRIX,
    &ELEM_ENV_MULTLINE,
    &ELEM_ENV_MULTLINE_STAR,
    &ELEM_ENV_PMATRIX,
    &ELEM_ENV_SMALLMATRIX,
    &ELEM_ENV_SPLIT,
    &ELEM_ENV_SUBARRAY,
    &ELEM_ENV_VMATRIX_PIPE,
    &ELEM_ENV_XALIGNAT,
    &ELEM_ENV_XALIGNAT_STAR,
    &ELEM_ENV_XXALIGNAT,
];
