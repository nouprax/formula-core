//! Macro, environment, operator, color, and package-loading definition elements (`\def`, `\gdef`,
//! `\edef`, `\xdef`, `\global`, `\let`, `\futurelet`, `\newcommand[*]`, `\renewcommand[*]`,
//! `\providecommand[*]`, `\DeclareMathOperator[*]`, `\definecolor`, `\newenvironment`,
//! `\renewenvironment`, `\require`, `\retry`) (`ElementId` `750..800`).

use std::sync::Arc;

use crate::options::OptValue;
use crate::parse::element::{
    ElementAlgebra, ElementDispatch, ElementDoc, ElementId, ElementLspHooks, ElementRole,
    ElementSpec, LexMode, ModeMask, RawArgScanRule, RoleTag, SemTokClass, TriggerPattern,
    TriggerSite, stacked_element,
};
use crate::parse::host::{BindingDecl, Host, HostSpliceFrame};
use crate::parse::notice::{ErrorId, RelSpan};
use crate::parse::symbol::{MacroShapeSummary, NamespaceId};
use crate::parse::{
    BindingValue, ColorBinding, CompactAtomText, LexAtomKind, UserControlSeqDef, UserEnvDef,
    VirtualAtom, tokenize_virtual_atoms,
};
use crate::semantic::SemanticItem;

use super::{
    PKG_AMS, PKG_BBOLDX, PKG_BEGINGROUP, PKG_COLOR, PKG_NEWCOMMAND, PKG_REQUIRE, PKG_RETRY,
    PKG_TEXT_BBOLDX, PKG_TEXT_TEXTCOMP, PKG_TEXTCOMP, PKG_TEXTMACROS, SLOT_ARG_0, SLOT_ARG_1,
    SLOT_ARG_2, SLOT_OPT_0, SLOT_OPT_1, check_protected_macro, check_require_allowed,
    compile_macro_body_pieces, eat_optional_star, expand_user_def_inline, is_text_only_package,
    lookup_builtin_delimiter_raw, lookup_package_by_name, read_raw_arg_text_checked,
    read_raw_arg_text_no_expand, read_raw_opt_bracket_checked, read_raw_undelimited_atoms,
    resolve_color_spec_checked,
};

const ID_DEF: ElementId = ElementId(750);
const ID_GDEF: ElementId = ElementId(751);
const ID_EDEF: ElementId = ElementId(752);
const ID_XDEF: ElementId = ElementId(753);
const ID_GLOBAL: ElementId = ElementId(754);
const ID_LET: ElementId = ElementId(755);
const ID_FUTURELET: ElementId = ElementId(756);
const ID_NEWCOMMAND: ElementId = ElementId(757);
const ID_RENEWCOMMAND: ElementId = ElementId(758);
const ID_PROVIDECOMMAND: ElementId = ElementId(759);
const ID_DECLARE_MATH_OP: ElementId = ElementId(760);
const ID_DEFINECOLOR: ElementId = ElementId(761);
const ID_NEWENVIRONMENT: ElementId = ElementId(762);
const ID_RENEWENVIRONMENT: ElementId = ElementId(763);
const ID_REQUIRE: ElementId = ElementId(764);
const ID_RETRY: ElementId = ElementId(765);

/// Per-formula transient flag set by `\global` for the immediately following definition command.
#[derive(Clone, Debug, Default)]
struct PendingGlobalState {
    pending: bool,
}

pub(crate) fn take_pending_global(host: &mut Host<'_, '_>) -> bool {
    if host
        .root_state::<PendingGlobalState>()
        .is_some_and(|st| st.pending)
    {
        host.root_state_mut::<PendingGlobalState>().pending = false;
        true
    } else {
        false
    }
}

fn is_global_allowed_for_cmd(host: &mut Host<'_, '_>, cs_bare: &str) -> bool {
    let opts = host.config_options();
    if let Some(list) = opts
        .get("begingroup")
        .and_then(OptValue::as_map)
        .and_then(|b| b.get("allowGlobal"))
        .and_then(OptValue::as_list)
    {
        return list.iter().any(|v| v.as_str() == Some(cs_bare));
    }
    matches!(
        cs_bare,
        "let"
            | "futurelet"
            | "def"
            | "gdef"
            | "edef"
            | "xdef"
            | "newcommand"
            | "renewcommand"
            | "providecommand"
            | "newenvironment"
            | "renewenvironment"
            | "DeclareMathOperator"
            | "Newextarrow"
    )
}

#[allow(clippy::too_many_arguments)]
fn install_user_cs_and_delim(
    host: &mut Host<'_, '_>,
    _cs_bare: &str,
    def: UserControlSeqDef,
    delim_binding: Option<char>,
    name_sp: RelSpan,
    decl_sp: RelSpan,
    is_global: bool,
    preview_str: String,
) {
    let sym = def.name_sym;
    let preview: Arc<str> = Arc::from(preview_str);
    host.define_symbol(BindingDecl {
        namespace: NamespaceId::CONTROL_SEQ,
        symbol: sym,
        value: BindingValue::ControlSeq(Arc::new(def)),
        name_span: name_sp,
        decl_span: decl_sp,
        is_global,
        preview: Arc::clone(&preview),
    });
    host.define_symbol(BindingDecl {
        namespace: NamespaceId::DELIMITER,
        symbol: sym,
        value: BindingValue::Delimiter(delim_binding),
        name_span: name_sp,
        decl_span: decl_sp,
        is_global,
        preview,
    });
}

/// Reads a direct control sequence token after `\def`, `\gdef`, `\edef`, `\xdef`, `\let`, `\futurelet`.
fn read_direct_cs_name_checked(
    host: &mut Host<'_, '_>,
    caller_display: &str,
) -> Option<(String, RelSpan)> {
    host.skip_trivia();
    let is_cs = host
        .peek_atom(0)
        .is_some_and(|p| matches!(p.kind, LexAtomKind::ControlWord | LexAtomKind::ControlChar));
    if !is_cs {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_CS,
            format!("{caller_display} must be followed by a control sequence"),
            RelSpan::new(off, 0),
            off,
        );
        return None;
    }
    let raw_txt = host.peek_atom(0).unwrap().text.to_owned();
    let sp = host.eat_atom(RoleTag::ARG_0, SemTokClass::MacroDef);
    let after_bs = raw_txt.strip_prefix('\\').unwrap_or(&raw_txt);
    let cs = if after_bs.is_empty() || matches!(after_bs, "\n" | "\r" | "\u{2028}" | "\u{2029}") {
        " ".to_owned()
    } else {
        after_bs.to_owned()
    };
    if !check_protected_macro(host, &cs, sp) {
        return None;
    }
    Some((cs, sp))
}

/// Reads `{ \foo }` or `\foo` control-sequence name argument for `\newcommand`, `\renewcommand`, `\DeclareMathOperator`.
fn read_braced_cs_name_checked(
    host: &mut Host<'_, '_>,
    caller_display: &str,
) -> Option<(String, RelSpan)> {
    let (raw, sp) =
        read_raw_arg_text_no_expand(host, caller_display, RoleTag::ARG_0, SemTokClass::MacroDef)?;
    let trimmed = raw.trim();
    let cs = trimmed.strip_prefix('\\').unwrap_or(trimmed);
    let valid =
        cs.chars().count() == 1 || (!cs.is_empty() && cs.bytes().all(|b| b.is_ascii_alphabetic()));
    if !valid {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::ILLEGAL_CONTROL_SEQ_NAME,
            format!("Illegal control sequence name for {caller_display}"),
            sp,
            off,
        );
        return None;
    }
    if !check_protected_macro(host, cs, sp) {
        return None;
    }
    Some((cs.to_owned(), sp))
}

fn read_opt_param_count_checked(
    host: &mut Host<'_, '_>,
    caller_display: &str,
) -> Result<Option<(u8, RelSpan)>, ()> {
    let Some((raw_n, sp)) = read_raw_opt_bracket_checked(host, caller_display, RoleTag::OPT_0)?
    else {
        return Ok(None);
    };
    let trimmed = raw_n.trim();
    if trimmed.is_empty() {
        return Ok(Some((0, sp)));
    }
    if !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::ILLEGAL_PARAM_NUMBER,
            format!("Illegal number of parameters specified in {caller_display}"),
            sp,
            off,
        );
        return Err(());
    }
    let n = trimmed.parse::<u8>().unwrap_or(9);
    if n > 9 {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::ILLEGAL_PARAM_NUMBER,
            format!("Illegal number of parameters specified in {caller_display}"),
            sp,
            off,
        );
        return Err(());
    }
    Ok(Some((n, sp)))
}

fn is_cs_currently_defined(host: &mut Host<'_, '_>, cs_bare: &str, sp: RelSpan) -> bool {
    let sym = host.intern_symbol(cs_bare);
    if let Some(BindingValue::ControlSeq(user_def)) =
        host.resolve_symbol(NamespaceId::CONTROL_SEQ, sym, sp).value
    {
        return !user_def.is_undefined_tombstone;
    }
    if host.resolve_builtin_control_seq(cs_bare).is_some() {
        return true;
    }
    // Also check Tier-4 `autoload`:
    host.registry()
        .find_autoload_package(
            cs_bare,
            LexMode::Math,
            host.env_ref().autoload_pkgs(),
            host.env_ref().active_pkgs(),
        )
        .is_some()
}

// ============================================================================
// 1. `\global`, `\gdef`, `\def`, `\edef`, `\xdef`
// ============================================================================

async fn eval_global(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_GLOBAL, host);
    let marker = host.open_node(ID_GLOBAL, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    // Expand any user macro immediately following `\global` (unless it's a definition command itself!):
    loop {
        host.skip_trivia();
        let Some(peek) = host.peek_atom(0) else {
            break;
        };
        if !matches!(
            peek.kind,
            LexAtomKind::ControlWord | LexAtomKind::ControlChar
        ) || peek.frozen_elem.is_some()
        {
            break;
        }
        let next_cs = peek.text.strip_prefix('\\').unwrap_or(peek.text).to_owned();
        let next_sp = peek.span;
        let sym = host.intern_symbol(&next_cs);
        if let Some(BindingValue::ControlSeq(user_def)) = host
            .resolve_symbol(NamespaceId::CONTROL_SEQ, sym, next_sp)
            .value
            && !user_def.is_undefined_tombstone
            && user_def.frozen_element.is_none()
        {
            if !expand_user_def_inline(host, &next_cs, &user_def) {
                host.close_node(marker, None);
                return None;
            }
            continue;
        }
        break;
    }

    host.skip_trivia();
    let peek_info = host
        .peek_atom(0)
        .map(|p| (p.kind, p.frozen_elem, p.text.to_owned()));
    let next_cs_opt = peek_info.and_then(|(kind, frozen_elem, text)| {
        if !matches!(kind, LexAtomKind::ControlWord | LexAtomKind::ControlChar) {
            return None;
        }
        if let Some(fid) = frozen_elem
            && let Some(fspec) = host.registry().element_by_id(fid)
        {
            return Some(fspec.debug_name.to_owned());
        }
        Some(text.strip_prefix('\\').unwrap_or(&text).to_owned())
    });

    if next_cs_opt.as_deref() == Some("global") {
        // `\global\global\def` coalesces cleanly:
        host.root_state_mut::<PendingGlobalState>().pending = true;
        host.close_node(marker, None);
        return None;
    }

    let allowed = next_cs_opt
        .as_deref()
        .is_some_and(|cs| is_global_allowed_for_cmd(host, cs));
    if !allowed {
        host.emit_strict_error(
            ErrorId::ILLEGAL_GLOBAL,
            format!("Invalid use of {cs_display}"),
            cmd_sp,
            cmd_sp.end(),
        );
        host.close_node(marker, None);
        return None;
    }

    host.root_state_mut::<PendingGlobalState>().pending = true;
    host.close_node(marker, None);
    None
}

fn eval_gdef(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    // In MathJax `begingroup`, `\gdef` expands directly to `\global\def` so `allowGlobal` governs it!
    let _ = take_pending_global(host);
    let marker = host.open_node(ID_GDEF, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let _ = site;
    let atoms = vec![
        VirtualAtom::plain(LexAtomKind::ControlWord, "\\global", sp),
        VirtualAtom::plain(LexAtomKind::ControlWord, "\\def", sp),
    ];
    host.close_node(marker, None);
    host.push_continuation_splice(HostSpliceFrame {
        atoms: atoms.into(),
        idx: 0,
        call_span: sp,
        def_id: None,
        byte_len: 11,
        isolated_eof: false,
        after_eof_atom: None,
    });
    None
}

fn is_unexpandable_def_command_in_edef(cs: &str) -> bool {
    matches!(
        cs,
        "def"
            | "gdef"
            | "edef"
            | "xdef"
            | "newcommand"
            | "renewcommand"
            | "providecommand"
            | "let"
            | "futurelet"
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

/// Recursively expands expandable user macros inside `\edef` / `\xdef` replacement token lists
/// against definition-time `Host` bindings under `max_macros` & `max_buffer` budgets, while
/// honoring `\noexpand` and leaving `#1`..`#9` and primitives unexpanded (`Codex #4909083616`).
fn expand_edef_raw_atoms(
    host: &mut Host<'_, '_>,
    raw_atoms: Vec<VirtualAtom>,
    call_span: RelSpan,
) -> Option<Vec<VirtualAtom>> {
    if raw_atoms.is_empty() {
        return Some(raw_atoms);
    }
    let cap = raw_atoms.len();
    let fence_depth = host.enter_isolated_splice(raw_atoms.into(), call_span);
    let mut out = Vec::with_capacity(cap);
    let mut out_bytes = 0u32;

    while let Some(p) = host.peek_raw_atom(0) {
        let kind = p.kind;
        let txt = p.text.to_owned();
        let sp = p.span;
        let frozen = p.frozen_elem;
        let alias = p.alias_sym;

        if matches!(kind, LexAtomKind::ControlWord | LexAtomKind::ControlChar) && frozen.is_none() {
            let cs = txt.strip_prefix('\\').unwrap_or(&txt);

            // `\noexpand <tok>`: emit the immediately following token without expanding it.
            if kind == LexAtomKind::ControlWord && cs == "noexpand" {
                let ne_sym = host.intern_symbol("noexpand");
                let shadowed = host
                    .resolve_symbol(NamespaceId::CONTROL_SEQ, ne_sym, sp)
                    .value
                    .is_some_and(
                        |v| matches!(v, BindingValue::ControlSeq(d) if !d.is_undefined_tombstone),
                    );
                if !shadowed {
                    let _ = host.eat_raw_atom(RoleTag::BODY, SemTokClass::BuiltinCommand);
                    while host.peek_raw_atom(0).is_some_and(|np| np.kind.is_trivia()) {
                        let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Plain);
                    }
                    if let Some(np) = host.peek_raw_atom(0) {
                        let n_len = np.text.len() as u32;
                        let next_va = VirtualAtom {
                            kind: np.kind,
                            text: CompactAtomText::from_str_slice(np.text),
                            origin_span: np.span,
                            frozen_elem: np.frozen_elem,
                            alias_sym: np.alias_sym,
                        };
                        out_bytes = out_bytes.saturating_add(n_len);
                        if !host.check_buffer_budget(out_bytes, call_span) {
                            host.unwind_isolated_splice(fence_depth);
                            return None;
                        }
                        let _ = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
                        out.push(next_va);
                    }
                    continue;
                }
            }

            if !cs.is_empty()
                && !(kind == LexAtomKind::ControlWord && is_unexpandable_def_command_in_edef(cs))
            {
                let sym = host.intern_symbol(cs);
                if let Some(BindingValue::ControlSeq(user_def)) =
                    host.resolve_symbol(NamespaceId::CONTROL_SEQ, sym, sp).value
                    && !user_def.is_undefined_tombstone
                    && user_def.frozen_element.is_none()
                {
                    if !expand_user_def_inline(host, cs, &user_def) {
                        host.unwind_isolated_splice(fence_depth);
                        return None;
                    }
                    continue;
                }
            }
        }

        let _ = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
        out_bytes = out_bytes.saturating_add(txt.len() as u32);
        if !host.check_buffer_budget(out_bytes, call_span) {
            host.unwind_isolated_splice(fence_depth);
            return None;
        }
        out.push(VirtualAtom {
            kind,
            text: CompactAtomText::from_str_slice(&txt),
            origin_span: sp,
            frozen_elem: frozen,
            alias_sym: alias,
        });
    }

    host.unwind_isolated_splice(fence_depth);
    Some(out)
}

fn eval_def(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let pending_global = take_pending_global(host);
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_DEF);
    let cs_display = site.display_name(spec, host);
    let is_global = pending_global || site.elem_id == ID_XDEF;
    let is_expanding = matches!(site.elem_id, ID_EDEF | ID_XDEF);

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((cs_name, name_sp)) = read_direct_cs_name_checked(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };

    // Scan parameter template up to `{`!
    // Note: in MathJax (`NewcommandUtil.GetTemplate`), `{` before replacement body is NOT allowed inside
    // the parameter template (hence `1786` `\def\bar[{#1}]#2{#1 + #2}` stops template at `{#1}` and
    // later sees `]#2` with `#` in math mode!).
    host.skip_trivia();
    let mut leading_prefix_buf = String::new();
    let mut param_delims: Vec<String> = Vec::new();
    let mut expected_param = 0u8;
    let mut any_literals = false;
    let mut trailing_ws = false;
    let mut found_open_brace = false;

    while let Some(p) = host.peek_raw_atom(0) {
        let kind = p.kind;
        if kind == LexAtomKind::OpenBrace {
            found_open_brace = true;
            break;
        }
        if kind == LexAtomKind::CloseBrace {
            break;
        }
        if kind == LexAtomKind::Comment {
            let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
            continue;
        }
        if kind == LexAtomKind::Whitespace {
            let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Plain);
            trailing_ws = true;
            continue;
        }
        if kind == LexAtomKind::HashMark {
            let hash_sp = host.eat_raw_atom(RoleTag::OPT_0, SemTokClass::Parameter);
            if trailing_ws {
                any_literals = true;
                if expected_param == 0 {
                    leading_prefix_buf.push(' ');
                } else if let Some(last_d) = param_delims.last_mut() {
                    last_d.push(' ');
                }
                trailing_ws = false;
            }
            // Check `#1`..`#9` or `#{` (TeX brace-delimited macro tail):
            let next_peek = host
                .peek_raw_atom(0)
                .map(|np| (np.kind, np.text.to_owned()));
            if let Some((LexAtomKind::OpenBrace, _)) = next_peek {
                // TeX `\def\foo#{...}`: literal `{` delimiter at end of template!
                any_literals = true;
                if expected_param == 0 {
                    leading_prefix_buf.push('{');
                } else if let Some(last_d) = param_delims.last_mut() {
                    last_d.push('{');
                }
                found_open_brace = true;
                break;
            }
            let digit_opt = match next_peek {
                Some((LexAtomKind::CharTok, ref t)) if t.len() == 1 => t
                    .chars()
                    .next()
                    .and_then(|c| c.to_digit(10))
                    .filter(|&d| (1..=9).contains(&d)),
                _ => None,
            };
            let Some(d) = digit_opt else {
                if host.peek_raw_atom(0).is_some() {
                    let _ = host.eat_raw_atom(RoleTag::OPT_0, SemTokClass::Parameter);
                }
                let off = host.last_rel_end();
                host.emit_strict_error(
                    ErrorId::CANT_USE_HASH2,
                    format!("Illegal use of # in template for \\{cs_name}"),
                    hash_sp,
                    off,
                );
                host.close_node(marker, None);
                return None;
            };
            let d_sp = host.eat_raw_atom(RoleTag::OPT_0, SemTokClass::Parameter);
            expected_param += 1;
            if (d as u8) != expected_param {
                let off = host.last_rel_end();
                host.emit_strict_error(
                    ErrorId::SEQUENTIAL_PARAM,
                    format!("Parameters for \\{cs_name} must be numbered sequentially"),
                    hash_sp.cover(d_sp),
                    off,
                );
                host.close_node(marker, None);
                return None;
            }
            param_delims.push(String::new());
            continue;
        }

        let lit_txt = p.text.to_owned();
        let _ = host.eat_raw_atom(RoleTag::OPT_0, SemTokClass::Parameter);
        if trailing_ws {
            if expected_param == 0 {
                if !leading_prefix_buf.is_empty() {
                    leading_prefix_buf.push(' ');
                }
            } else if let Some(last_d) = param_delims.last_mut() {
                last_d.push(' ');
            }
            trailing_ws = false;
        }
        any_literals = true;
        if expected_param == 0 {
            leading_prefix_buf.push_str(&lit_txt);
        } else if let Some(last_d) = param_delims.last_mut() {
            last_d.push_str(&lit_txt);
        }
    }

    if !found_open_brace {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_REPLACEMENT_STRING,
            format!("Missing replacement string for definition of {cs_display}"),
            cmd_sp.cover(name_sp),
            off,
        );
        host.close_node(marker, None);
        return None;
    }

    if trailing_ws && any_literals {
        if expected_param == 0 {
            leading_prefix_buf.push(' ');
        } else if let Some(last_d) = param_delims.last_mut() {
            last_d.push(' ');
        }
    }

    let Some((mut raw_body_atoms, body_sp)) = read_raw_undelimited_atoms(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };
    if is_expanding {
        let Some(expanded_atoms) =
            expand_edef_raw_atoms(host, raw_body_atoms, cmd_sp.cover(body_sp))
        else {
            host.close_node(marker, None);
            return None;
        };
        raw_body_atoms = expanded_atoms;
    }

    let (pieces, mut shape) = compile_macro_body_pieces(&raw_body_atoms, expected_param);
    let leading_prefix: Option<Arc<str>> =
        (!leading_prefix_buf.is_empty()).then(|| Arc::from(leading_prefix_buf.as_str()));
    let has_param_delims = param_delims.iter().any(|d| !d.is_empty());
    let param_delimiters: Option<Arc<[Arc<str>]>> = if has_param_delims {
        shape.has_delimited_params = true;
        for d in &param_delims {
            for atom in tokenize_virtual_atoms(d, LexMode::Math, RelSpan::new(0, 0)) {
                shape.delimiter_bloom |= MacroShapeSummary::token_bloom_bit(atom.text.as_str());
            }
        }
        Some(
            param_delims
                .into_iter()
                .map(|s| Arc::from(s.as_str()))
                .collect::<Vec<_>>()
                .into(),
        )
    } else {
        None
    };

    let name_sym = host.intern_symbol(&cs_name);
    let witness = UserControlSeqDef::compute_witness_ext(
        &cs_name,
        false,
        None,
        expected_param,
        None,
        leading_prefix.as_deref(),
        param_delimiters.as_deref(),
        &pieces,
    );
    let def = UserControlSeqDef {
        name_sym,
        def_id: None,
        is_undefined_tombstone: false,
        frozen_element: None,
        arity: expected_param,
        opt_default: None,
        leading_prefix,
        param_delimiters,
        body: pieces,
        shape,
        witness_hash128: witness,
    };

    let decl_sp = cmd_sp.cover(body_sp);
    install_user_cs_and_delim(
        host,
        &cs_name,
        def,
        None,
        name_sp,
        decl_sp,
        is_global,
        format!("{cs_display}\\{cs_name}"),
    );
    host.close_node(marker, None);
    None
}

// ============================================================================
// 2. `\let` & `\futurelet`
// ============================================================================

fn is_delim_only_builtin_cs(cs: &str) -> bool {
    matches!(
        cs,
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
    )
}

fn build_delim_alias_cs_def(
    host: &mut Host<'_, '_>,
    lhs_name: &str,
    lhs_sym: crate::parse::symbol::SymbolId,
    dch: char,
    rhs_sp: RelSpan,
) -> UserControlSeqDef {
    let frozen_cs = match dch {
        '{' => Some("{"),
        '}' => Some("}"),
        '\u{2016}' => Some("|"),
        '\\' => Some("backslash"),
        _ => None,
    };
    if let Some(fcs) = frozen_cs
        && let Some(bspec) = host.resolve_builtin_control_seq(fcs)
    {
        let witness =
            UserControlSeqDef::compute_witness(lhs_name, false, Some(bspec.id), 0, None, None, &[]);
        return UserControlSeqDef {
            name_sym: lhs_sym,
            def_id: None,
            is_undefined_tombstone: false,
            frozen_element: Some(bspec.id),
            arity: 0,
            opt_default: None,
            leading_prefix: None,
            param_delimiters: None,
            body: Arc::from([]),
            shape: MacroShapeSummary::default(),
            witness_hash128: witness,
        };
    }
    let atoms: Vec<VirtualAtom> = if dch == '\0' {
        Vec::new()
    } else {
        let mut buf = [0u8; 4];
        vec![VirtualAtom::plain(
            LexAtomKind::CharTok,
            dch.encode_utf8(&mut buf),
            rhs_sp,
        )]
    };
    let (pieces, shape) = compile_macro_body_pieces(&atoms, 0);
    let witness = UserControlSeqDef::compute_witness(lhs_name, false, None, 0, None, None, &pieces);
    UserControlSeqDef {
        name_sym: lhs_sym,
        def_id: None,
        is_undefined_tombstone: false,
        frozen_element: None,
        arity: 0,
        opt_default: None,
        leading_prefix: None,
        param_delimiters: None,
        body: pieces,
        shape,
        witness_hash128: witness,
    }
}

#[allow(clippy::too_many_arguments)]
fn bind_let_target(
    host: &mut Host<'_, '_>,
    cs_display: &str,
    lhs_name: &str,
    name_sp: RelSpan,
    cmd_sp: RelSpan,
    rhs_kind: LexAtomKind,
    rhs_txt: &str,
    rhs_frozen: Option<ElementId>,
    rhs_sp: RelSpan,
    is_global: bool,
) {
    let lhs_sym = host.intern_symbol(lhs_name);
    let decl_sp = cmd_sp.cover(rhs_sp);
    let preview = format!("{cs_display}\\{lhs_name}={rhs_txt}");

    if matches!(
        rhs_kind,
        LexAtomKind::ControlWord | LexAtomKind::ControlChar
    ) {
        let rhs_cs_raw = rhs_txt.strip_prefix('\\').unwrap_or(rhs_txt);
        let rhs_cs = if rhs_cs_raw.is_empty()
            || matches!(rhs_cs_raw, "\n" | "\r" | "\u{2028}" | "\u{2029}")
        {
            " "
        } else {
            rhs_cs_raw
        };
        if lhs_name == rhs_cs && rhs_frozen.is_none() {
            return;
        }

        // Case A: RHS is already a frozen `@builtin@` token:
        if let Some(fid) = rhs_frozen {
            let orig_cs = host.registry().element_by_id(fid).and_then(|s| {
                match s.triggers.first().copied() {
                    Some(TriggerPattern::ControlSeq(orig)) => Some(orig),
                    _ => None,
                }
            });
            if let Some(orig) = orig_cs
                && is_delim_only_builtin_cs(orig)
                && let Some(dch) = lookup_builtin_delimiter_raw(host, &format!("\\{orig}"))
            {
                let def = build_delim_alias_cs_def(host, lhs_name, lhs_sym, dch, rhs_sp);
                install_user_cs_and_delim(
                    host,
                    lhs_name,
                    def,
                    Some(dch),
                    name_sp,
                    decl_sp,
                    is_global,
                    preview,
                );
                return;
            }
            let delim_ch =
                orig_cs.and_then(|orig| lookup_builtin_delimiter_raw(host, &format!("\\{orig}")));
            let witness =
                UserControlSeqDef::compute_witness(lhs_name, false, Some(fid), 0, None, None, &[]);
            let def = UserControlSeqDef {
                name_sym: lhs_sym,
                def_id: None,
                is_undefined_tombstone: false,
                frozen_element: Some(fid),
                arity: 0,
                opt_default: None,
                leading_prefix: None,
                param_delimiters: None,
                body: Arc::from([]),
                shape: MacroShapeSummary::default(),
                witness_hash128: witness,
            };
            install_user_cs_and_delim(
                host, lhs_name, def, delim_ch, name_sp, decl_sp, is_global, preview,
            );
            return;
        }

        // Case B: RHS is bound in `BindingEnv` (`NamespaceId::CONTROL_SEQ`):
        let rhs_sym = host.intern_symbol(rhs_cs);
        if let Some(BindingValue::ControlSeq(existing)) = host
            .resolve_symbol(NamespaceId::CONTROL_SEQ, rhs_sym, rhs_sp)
            .value
        {
            let delim_ch = match host
                .resolve_symbol(NamespaceId::DELIMITER, rhs_sym, rhs_sp)
                .value
            {
                Some(BindingValue::Delimiter(d)) => d,
                _ => None,
            };
            let witness = UserControlSeqDef::compute_witness_ext(
                lhs_name,
                existing.is_undefined_tombstone,
                existing.frozen_element,
                existing.arity,
                existing.opt_default.as_deref(),
                existing.leading_prefix.as_deref(),
                existing.param_delimiters.as_deref(),
                &existing.body,
            );
            let cloned = UserControlSeqDef {
                name_sym: lhs_sym,
                def_id: None,
                is_undefined_tombstone: existing.is_undefined_tombstone,
                frozen_element: existing.frozen_element,
                arity: existing.arity,
                opt_default: existing.opt_default.clone(),
                leading_prefix: existing.leading_prefix.clone(),
                param_delimiters: existing.param_delimiters.clone(),
                body: Arc::clone(&existing.body),
                shape: existing.shape.clone(),
                witness_hash128: witness,
            };
            install_user_cs_and_delim(
                host, lhs_name, cloned, delim_ch, name_sp, decl_sp, is_global, preview,
            );
            return;
        }

        // Case C: RHS is an active (or autoloadable) builtin primitive:
        let mut builtin_spec = host.resolve_builtin_control_seq(rhs_cs);
        if builtin_spec.is_none()
            && let Some(auto_pkg) = host.registry().find_autoload_package(
                rhs_cs,
                LexMode::Math,
                host.env_ref().autoload_pkgs(),
                host.env_ref().active_pkgs(),
            )
        {
            host.activate_package(auto_pkg);
            builtin_spec = host.resolve_builtin_control_seq(rhs_cs);
        }
        if is_delim_only_builtin_cs(rhs_cs)
            && let Some(dch) = lookup_builtin_delimiter_raw(host, &format!("\\{rhs_cs}"))
        {
            let def = build_delim_alias_cs_def(host, lhs_name, lhs_sym, dch, rhs_sp);
            install_user_cs_and_delim(
                host,
                lhs_name,
                def,
                Some(dch),
                name_sp,
                decl_sp,
                is_global,
                preview,
            );
            return;
        }
        if let Some(bspec) = builtin_spec {
            let delim_ch = lookup_builtin_delimiter_raw(host, &format!("\\{rhs_cs}"));
            let witness = UserControlSeqDef::compute_witness(
                lhs_name,
                false,
                Some(bspec.id),
                0,
                None,
                None,
                &[],
            );
            let def = UserControlSeqDef {
                name_sym: lhs_sym,
                def_id: None,
                is_undefined_tombstone: false,
                frozen_element: Some(bspec.id),
                arity: 0,
                opt_default: None,
                leading_prefix: None,
                param_delimiters: None,
                body: Arc::from([]),
                shape: MacroShapeSummary::default(),
                witness_hash128: witness,
            };
            install_user_cs_and_delim(
                host, lhs_name, def, delim_ch, name_sp, decl_sp, is_global, preview,
            );
            return;
        }
        if let Some(dch) = lookup_builtin_delimiter_raw(host, &format!("\\{rhs_cs}")) {
            let def = build_delim_alias_cs_def(host, lhs_name, lhs_sym, dch, rhs_sp);
            install_user_cs_and_delim(
                host,
                lhs_name,
                def,
                Some(dch),
                name_sp,
                decl_sp,
                is_global,
                preview,
            );
            return;
        }

        // Case D: RHS is undefined (`\let\x=\undefined` or `\let\aa\bb`): install tombstone!
        let witness = UserControlSeqDef::compute_witness(lhs_name, true, None, 0, None, None, &[]);
        let tomb = UserControlSeqDef {
            name_sym: lhs_sym,
            def_id: None,
            is_undefined_tombstone: true,
            frozen_element: None,
            arity: 0,
            opt_default: None,
            leading_prefix: None,
            param_delimiters: None,
            body: Arc::from([]),
            shape: MacroShapeSummary::default(),
            witness_hash128: witness,
        };
        install_user_cs_and_delim(
            host, lhs_name, tomb, None, name_sp, decl_sp, is_global, preview,
        );
        return;
    }

    // Case E: RHS is a character token (`\let\x=B`, `\let\x=<`, `\let\x=|`, `\let\x={`, `\let\x=}`):
    if let Some(dch) = lookup_builtin_delimiter_raw(host, rhs_txt) {
        let def = build_delim_alias_cs_def(host, lhs_name, lhs_sym, dch, rhs_sp);
        install_user_cs_and_delim(
            host,
            lhs_name,
            def,
            Some(dch),
            name_sp,
            decl_sp,
            is_global,
            preview,
        );
        return;
    }
    let va = VirtualAtom {
        kind: rhs_kind,
        text: CompactAtomText::from_str_slice(rhs_txt),
        origin_span: rhs_sp,
        frozen_elem: None,
        alias_sym: None,
    };
    let (pieces, shape) = compile_macro_body_pieces(&[va], 0);
    let witness = UserControlSeqDef::compute_witness(lhs_name, false, None, 0, None, None, &pieces);
    let def = UserControlSeqDef {
        name_sym: lhs_sym,
        def_id: None,
        is_undefined_tombstone: false,
        frozen_element: None,
        arity: 0,
        opt_default: None,
        leading_prefix: None,
        param_delimiters: None,
        body: pieces,
        shape,
        witness_hash128: witness,
    };
    install_user_cs_and_delim(
        host, lhs_name, def, None, name_sp, decl_sp, is_global, preview,
    );
}

fn eval_let(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_global = take_pending_global(host);
    let cs_display = site.display_name(&ELEM_LET, host);
    let marker = host.open_node(ID_LET, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((lhs_name, name_sp)) = read_direct_cs_name_checked(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };

    host.skip_trivia();
    if host
        .peek_atom(0)
        .is_some_and(|p| p.kind == LexAtomKind::CharTok && p.text == "=")
    {
        let _ = host.eat_atom(RoleTag::SEP, SemTokClass::Operator);
        // TeX allows one optional space after `=` in `\let\a= b`:
        if host
            .peek_raw_atom(0)
            .is_some_and(|p| p.kind == LexAtomKind::Whitespace)
        {
            let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Plain);
        }
    }
    host.skip_comments();

    let Some(rhs_peek) = host.peek_raw_atom(0) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_ARG_FOR,
            format!("Missing argument for {cs_display}"),
            cmd_sp.cover(name_sp),
            off,
        );
        host.close_node(marker, None);
        return None;
    };
    let rhs_kind = rhs_peek.kind;
    let rhs_txt = rhs_peek.text.to_owned();
    let rhs_frozen = rhs_peek.frozen_elem;
    let rhs_sp = host.eat_raw_atom(RoleTag::ARG_1, SemTokClass::Parameter);

    bind_let_target(
        host,
        &cs_display,
        &lhs_name,
        name_sp,
        cmd_sp,
        rhs_kind,
        &rhs_txt,
        rhs_frozen,
        rhs_sp,
        is_global,
    );
    host.close_node(marker, None);
    None
}

fn eval_futurelet(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_global = take_pending_global(host);
    let cs_display = site.display_name(&ELEM_FUTURELET, host);
    let marker = host.open_node(ID_FUTURELET, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((lhs_name, name_sp)) = read_direct_cs_name_checked(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };

    host.skip_comments();
    let Some(mid_peek) = host.peek_raw_atom(0) else {
        host.close_node(marker, None);
        return None;
    };
    let mid_va = VirtualAtom {
        kind: mid_peek.kind,
        text: CompactAtomText::from_str_slice(mid_peek.text),
        origin_span: mid_peek.span,
        frozen_elem: mid_peek.frozen_elem,
        alias_sym: mid_peek.alias_sym,
    };
    let mid_sp = host.eat_raw_atom(RoleTag::ARG_1, SemTokClass::Parameter);

    host.skip_comments();
    if let Some(peek2) = host.peek_raw_atom(0) {
        let p_kind = peek2.kind;
        let p_txt = peek2.text.to_owned();
        let p_frozen = peek2.frozen_elem;
        let p_sp = peek2.span;
        bind_let_target(
            host,
            &cs_display,
            &lhs_name,
            name_sp,
            cmd_sp,
            p_kind,
            &p_txt,
            p_frozen,
            p_sp,
            is_global,
        );
    }

    let byte_len = mid_va.text.as_str().len() as u32;
    host.close_node(marker, None);
    host.push_continuation_splice(HostSpliceFrame {
        atoms: Arc::from([mid_va]),
        idx: 0,
        call_span: mid_sp,
        def_id: None,
        byte_len,
        isolated_eof: false,
        after_eof_atom: None,
    });
    None
}

// ============================================================================
// 3. `\newcommand[*]`, `\renewcommand[*]`, `\providecommand[*]`, `\DeclareMathOperator[*]`
// ============================================================================

fn eval_newcommand(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_global = take_pending_global(host);
    let spec = host
        .registry()
        .element_by_id(site.elem_id)
        .unwrap_or(&ELEM_NEWCOMMAND);
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let _ = eat_optional_star(host);

    let Some((cs_name, name_sp)) = read_braced_cs_name_checked(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };
    let Ok(n_opt) = read_opt_param_count_checked(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };
    let opt_default: Option<Arc<[VirtualAtom]>> = if n_opt.is_some() {
        let Ok(def_res) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_1) else {
            host.close_node(marker, None);
            return None;
        };
        def_res.map(|(s, sp)| Arc::from(tokenize_virtual_atoms(&s, LexMode::Math, sp)))
    } else {
        None
    };

    let Some((raw_body, body_sp)) = read_raw_undelimited_atoms(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };

    if site.elem_id == ID_PROVIDECOMMAND && is_cs_currently_defined(host, &cs_name, name_sp) {
        host.close_node(marker, None);
        return None;
    }

    let arity = n_opt.map_or(0, |(n, _)| n);
    let (pieces, shape) = compile_macro_body_pieces(&raw_body, arity);
    let name_sym = host.intern_symbol(&cs_name);
    let witness = UserControlSeqDef::compute_witness(
        &cs_name,
        false,
        None,
        arity,
        opt_default.as_deref(),
        None,
        &pieces,
    );
    let def = UserControlSeqDef {
        name_sym,
        def_id: None,
        is_undefined_tombstone: false,
        frozen_element: None,
        arity,
        opt_default,
        leading_prefix: None,
        param_delimiters: None,
        body: pieces,
        shape,
        witness_hash128: witness,
    };
    let decl_sp = cmd_sp.cover(body_sp);
    install_user_cs_and_delim(
        host,
        &cs_name,
        def,
        None,
        name_sp,
        decl_sp,
        is_global,
        format!("{cs_display}{{\\{cs_name}}}"),
    );
    host.close_node(marker, None);
    None
}

fn eval_declare_math_op(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_global = take_pending_global(host);
    let cs_display = site.display_name(&ELEM_DECLARE_MATH_OP, host);
    let marker = host.open_node(ID_DECLARE_MATH_OP, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let starred = eat_optional_star(host).is_some();

    let Some((cs_name, name_sp)) = read_braced_cs_name_checked(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };
    let Some((op_atoms, body_sp)) = read_raw_undelimited_atoms(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };

    let decl_sp = cmd_sp.cover(body_sp);
    let mut wrapped = Vec::with_capacity(op_atoms.len() + 4);
    wrapped.push(VirtualAtom::plain(
        LexAtomKind::ControlWord,
        "\\operatorname",
        decl_sp,
    ));
    if starred {
        wrapped.push(VirtualAtom::plain(LexAtomKind::CharTok, "*", decl_sp));
    }
    wrapped.push(VirtualAtom::plain(LexAtomKind::OpenBrace, "{", decl_sp));
    wrapped.extend(op_atoms);
    wrapped.push(VirtualAtom::plain(LexAtomKind::CloseBrace, "}", decl_sp));

    let (pieces, shape) = compile_macro_body_pieces(&wrapped, 0);
    let name_sym = host.intern_symbol(&cs_name);
    let witness = UserControlSeqDef::compute_witness(&cs_name, false, None, 0, None, None, &pieces);
    let def = UserControlSeqDef {
        name_sym,
        def_id: None,
        is_undefined_tombstone: false,
        frozen_element: None,
        arity: 0,
        opt_default: None,
        leading_prefix: None,
        param_delimiters: None,
        body: pieces,
        shape,
        witness_hash128: witness,
    };
    install_user_cs_and_delim(
        host,
        &cs_name,
        def,
        None,
        name_sp,
        decl_sp,
        is_global,
        format!("{cs_display}{{\\{cs_name}}}"),
    );
    host.close_node(marker, None);
    None
}

// ============================================================================
// 4. `\definecolor`, `\newenvironment`, `\renewenvironment`, `\require`, `\retry`
// ============================================================================

async fn eval_definecolor(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_DEFINECOLOR, host);
    let marker = host.open_node(ID_DEFINECOLOR, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((name_raw, name_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::ColorName).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Some((model_raw, _)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_1, SemTokClass::ColorName).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Some((spec_raw, spec_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_2, SemTokClass::ColorName).await
    else {
        host.close_node(marker, None);
        return None;
    };

    let decl_sp = cmd_sp.cover(spec_sp);
    let Some(paint) = resolve_color_spec_checked(host, Some(&model_raw), &spec_raw, spec_sp) else {
        host.close_node(marker, None);
        return None;
    };

    let cname = name_raw.trim();
    let sym = host.intern_symbol(cname);
    // In LaTeX & MathJax `color`, `\definecolor` persists across groups (`is_global: true`).
    host.define_symbol(BindingDecl {
        namespace: NamespaceId::COLOR,
        symbol: sym,
        value: BindingValue::Color(ColorBinding {
            sym,
            paint,
            def_id: None,
        }),
        name_span: name_sp,
        decl_span: decl_sp,
        is_global: true,
        preview: Arc::from(format!(
            "\\definecolor{{{cname}}}{{{model_raw}}}{{{spec_raw}}}"
        )),
    });

    host.close_node(marker, None);
    None
}

fn eval_newenvironment(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_global = take_pending_global(host);
    let spec = if site.elem_id == ID_RENEWENVIRONMENT {
        &ELEM_RENEWENVIRONMENT
    } else {
        &ELEM_NEWENVIRONMENT
    };
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let _ = eat_optional_star(host);

    let Some((env_raw, name_sp)) =
        read_raw_arg_text_no_expand(host, &cs_display, RoleTag::ARG_0, SemTokClass::Environment)
    else {
        host.close_node(marker, None);
        return None;
    };
    let env_name = env_raw.trim();
    let Ok(n_opt) = read_opt_param_count_checked(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };
    let opt_default: Option<Arc<[VirtualAtom]>> = if n_opt.is_some() {
        let Ok(def_res) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_1) else {
            host.close_node(marker, None);
            return None;
        };
        def_res.map(|(s, sp)| Arc::from(tokenize_virtual_atoms(&s, LexMode::Math, sp)))
    } else {
        None
    };

    let Some((raw_begin, _)) = read_raw_undelimited_atoms(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };
    let Some((raw_end, end_sp)) = read_raw_undelimited_atoms(host, &cs_display) else {
        host.close_node(marker, None);
        return None;
    };

    let arity = n_opt.map_or(0, |(n, _)| n);
    let (begin_body, mut shape) = compile_macro_body_pieces(&raw_begin, arity);
    // Also fold `raw_end` token flags into `shape`:
    let (_, end_shape) = compile_macro_body_pieces(&raw_end, 0);
    shape.crossed_dyck |= end_shape.crossed_dyck;
    shape.barriers = shape.barriers.union(end_shape.barriers);
    shape.mutates_env |= end_shape.mutates_env;
    shape.mutates_container_state |= end_shape.mutates_container_state;
    shape.delimiter_bloom |= end_shape.delimiter_bloom;

    let end_body: Arc<[VirtualAtom]> = raw_end.into();
    let name_sym = host.intern_symbol(env_name);
    let witness = UserEnvDef::compute_witness(
        env_name,
        arity,
        opt_default.as_deref(),
        &begin_body,
        &end_body,
    );
    let env_def = UserEnvDef {
        name_sym,
        def_id: None,
        arity,
        opt_default,
        begin_body,
        end_body,
        shape,
        witness_hash128: witness,
    };

    let decl_sp = cmd_sp.cover(end_sp);
    host.define_symbol(BindingDecl {
        namespace: NamespaceId::ENVIRONMENT,
        symbol: name_sym,
        value: BindingValue::Environment(Arc::new(env_def)),
        name_span: name_sp,
        decl_span: decl_sp,
        is_global,
        preview: Arc::from(format!("{cs_display}{{{env_name}}}")),
    });

    host.close_node(marker, None);
    None
}

async fn eval_require(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_REQUIRE, host);
    let marker = host.open_node(ID_REQUIRE, RoleTag::ROOT, LexMode::Math);
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((pkg_raw, pkg_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let pkg_arg = pkg_raw.trim();
    if pkg_arg.is_empty()
        || !pkg_arg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::BAD_PACKAGE_NAME,
            format!("Argument for {cs_display} is not a valid package name"),
            pkg_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    }

    let opts = Arc::clone(host.config_options());
    if let Err((eid, msg)) = check_require_allowed(&opts, pkg_arg) {
        let off = host.last_rel_end();
        host.emit_strict_error(eid, msg, pkg_sp, off);
        host.close_node(marker, None);
        return None;
    }

    let Some(pspec) = lookup_package_by_name(pkg_arg) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::REQUIRE_FAIL,
            format!("Extension \"{pkg_arg}\" failed to load"),
            pkg_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    };
    if is_text_only_package(pspec.id) {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::REQUIRE_FAIL,
            format!("Package '{pkg_arg}' doesn't target the proper parser"),
            pkg_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    }

    host.activate_package(pspec.id);
    if host.is_pkg_active(PKG_TEXTMACROS) {
        if host.is_pkg_active(PKG_TEXTCOMP) {
            host.activate_package(PKG_TEXT_TEXTCOMP);
        }
        if host.is_pkg_active(PKG_BBOLDX) {
            host.activate_package(PKG_TEXT_BBOLDX);
        }
    }

    host.close_node(marker, None);
    None
}

fn eval_retry(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(ID_RETRY, RoleTag::ROOT, host.lex_mode());
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.close_node(marker, None);
    None
}

// ============================================================================
// 5. Static `ElementSpec` Descriptors
// ============================================================================

const DEF_ALGEBRA: ElementAlgebra = ElementAlgebra {
    mutates_env: true,
    raw_arg_rule: Some(RawArgScanRule::HeadParamsAndBracedBody),
    ..ElementAlgebra::PURE_ATOM
};

pub(crate) static ELEM_DEF: ElementSpec = ElementSpec {
    id: ID_DEF,
    debug_name: "def",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("def")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: DEF_ALGEBRA,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_def),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_GDEF: ElementSpec = ElementSpec {
    id: ID_GDEF,
    debug_name: "gdef",
    package: PKG_BEGINGROUP,
    triggers: &[TriggerPattern::ControlSeq("gdef")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: DEF_ALGEBRA,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_gdef),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_EDEF: ElementSpec = ElementSpec {
    id: ID_EDEF,
    debug_name: "edef",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("edef")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: DEF_ALGEBRA,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_def),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_XDEF: ElementSpec = ElementSpec {
    id: ID_XDEF,
    debug_name: "xdef",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("xdef")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: DEF_ALGEBRA,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_def),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_GLOBAL: ElementSpec = ElementSpec {
    id: ID_GLOBAL,
    debug_name: "global",
    package: PKG_BEGINGROUP,
    triggers: &[TriggerPattern::ControlSeq("global")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        mutates_container_state: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_global),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_LET: ElementSpec = ElementSpec {
    id: ID_LET,
    debug_name: "let",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("let")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        raw_arg_rule: Some(RawArgScanRule::AliasAssignment),
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_let),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_FUTURELET: ElementSpec = ElementSpec {
    id: ID_FUTURELET,
    debug_name: "futurelet",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("futurelet")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_futurelet),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_NEWCOMMAND: ElementSpec = ElementSpec {
    id: ID_NEWCOMMAND,
    debug_name: "newcommand",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("newcommand")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: DEF_ALGEBRA,
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_OPT_1, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_newcommand),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_RENEWCOMMAND: ElementSpec = ElementSpec {
    id: ID_RENEWCOMMAND,
    debug_name: "renewcommand",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("renewcommand")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: DEF_ALGEBRA,
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_OPT_1, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_newcommand),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_PROVIDECOMMAND: ElementSpec = ElementSpec {
    id: ID_PROVIDECOMMAND,
    debug_name: "providecommand",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("providecommand")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: DEF_ALGEBRA,
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_OPT_1, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_newcommand),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_DECLARE_MATH_OP: ElementSpec = ElementSpec {
    id: ID_DECLARE_MATH_OP,
    debug_name: "DeclareMathOperator",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("DeclareMathOperator")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: DEF_ALGEBRA,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_declare_math_op),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_DEFINECOLOR: ElementSpec = ElementSpec {
    id: ID_DEFINECOLOR,
    debug_name: "definecolor",
    package: PKG_COLOR,
    triggers: &[TriggerPattern::ControlSeq("definecolor")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_definecolor),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_NEWENVIRONMENT: ElementSpec = ElementSpec {
    id: ID_NEWENVIRONMENT,
    debug_name: "newenvironment",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("newenvironment")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_OPT_1, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_newenvironment),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_RENEWENVIRONMENT: ElementSpec = ElementSpec {
    id: ID_RENEWENVIRONMENT,
    debug_name: "renewenvironment",
    package: PKG_NEWCOMMAND,
    triggers: &[TriggerPattern::ControlSeq("renewenvironment")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_OPT_1, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_newenvironment),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static NEWCOMMAND_ELEMENTS: &[&ElementSpec] = &[
    &ELEM_DEF,
    &ELEM_EDEF,
    &ELEM_XDEF,
    &ELEM_LET,
    &ELEM_FUTURELET,
    &ELEM_NEWCOMMAND,
    &ELEM_RENEWCOMMAND,
    &ELEM_PROVIDECOMMAND,
    &ELEM_NEWENVIRONMENT,
    &ELEM_RENEWENVIRONMENT,
];

static ELEM_REQUIRE: ElementSpec = ElementSpec {
    id: ID_REQUIRE,
    debug_name: "require",
    package: PKG_REQUIRE,
    triggers: &[TriggerPattern::ControlSeq("require")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_require),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static REQUIRE_ELEMENTS: &[&ElementSpec] = &[&ELEM_REQUIRE];

static ELEM_RETRY: ElementSpec = ElementSpec {
    id: ID_RETRY,
    debug_name: "retry",
    package: PKG_RETRY,
    triggers: &[TriggerPattern::ControlSeq("retry")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_retry),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static RETRY_ELEMENTS: &[&ElementSpec] = &[&ELEM_RETRY];
