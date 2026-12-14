//! Equation labels, references, tagging, `tagformat` / `mathtools` tag forms, and root-level
//! `LoweredProgram` finalization (`\label`, `\ref`, `\eqref`, `\tag[*]`, `\notag`, `\nonumber`,
//! `\raisetag`, `\newtagform`, `\renewtagform`, `\usetagform`) (`ElementId` `800..850`).

use std::sync::Arc;

use crate::cst::{CstToken, TokenKind};
use crate::options::OptValue;
use crate::parse::element::{
    ElementAlgebra, ElementDispatch, ElementDoc, ElementId, ElementLspHooks, ElementRole,
    ElementSpec, LexMode, ModeMask, RoleTag, SemTokClass, TriggerPattern, TriggerSite,
    stacked_element,
};
use crate::parse::host::{BindingDecl, Host};
use crate::parse::notice::{ErrorId, ParseHasher128, RelSpan};
use crate::parse::symbol::{NamespaceId, SymbolId};
use crate::parse::tree::LoweredProgram;
use crate::parse::{
    BindingEnv, BindingValue, LabelBinding, LexAtomKind, MacroBodyPiece, TagFormBinding,
    UserControlSeqDef, VirtualAtom, parse_batch, tokenize_virtual_atoms,
};
use crate::semantic::{
    ColPlacement, DefPatPart, EquationEnvSpec, EquationKindSpec, FontChoice, MacroDef, MacroEnv,
    MathLevel, PairSpacingSpec, RowTagSpec, SemAtomClass, SemDim, SemanticItem, SemanticKind,
    SemanticNode, TagFormSpec, TaggingSpec, UserEnvDef as LegacyUserEnvDef,
};

use super::{
    PKG_AMS, PKG_BASE, PKG_MATHTOOLS, PKG_TAGFORMAT, PKG_TEXT_BASE, PKG_TEXTMACROS, SLOT_ARG_0,
    SLOT_ARG_1, SLOT_ARG_2, SLOT_OPT_0, TEX_ELEMENT_REGISTRY, eat_optional_star,
    read_braced_dimen_checked, read_raw_arg_text_checked, read_raw_opt_bracket_checked,
};

const ID_LABEL: ElementId = ElementId(800);
const ID_REF: ElementId = ElementId(801);
const ID_EQREF: ElementId = ElementId(802);
const ID_TAG: ElementId = ElementId(803);
const ID_NOTAG: ElementId = ElementId(804);
const ID_NONUMBER: ElementId = ElementId(805);
const ID_RAISETAG: ElementId = ElementId(806);
const ID_NEWTAGFORM: ElementId = ElementId(807);
const ID_RENEWTAGFORM: ElementId = ElementId(808);
const ID_USETAGFORM: ElementId = ElementId(809);

// ============================================================================
// 1. Typed Root & Grid-Row Tagging State (`GroupExtState` & `RowExtState`)
// ============================================================================

/// Active tagging scope on the innermost grid row (`RowExtState`), tracking `\tag[*]`,
/// `\notag`/`\nonumber`, `\label`, and `\raisetag` for the current equation row!
#[derive(Clone, Debug, Default)]
pub(crate) struct ActiveRowTagState {
    pub(crate) spec: RowTagSpec,
    pub(crate) label_span: Option<RelSpan>,
}

/// Formula-root equation & tag accumulator (`host.root_state_mut::<RootEquationState>()`).
#[derive(Clone, Debug, Default)]
pub(crate) struct RootEquationState {
    /// Formula-level tag state when outside any `\begin..\end` grid row (`a=b \tag{1} \label{eq1}`).
    pub(crate) root_tag: RowTagSpec,
    pub(crate) root_label_span: Option<RelSpan>,
    /// True once any top-level equation environment (`align`, `equation`, `gather`, `multline`,
    /// `eqnarray`, `eqalignno`, `leqalignno`, `subequations`) has finished at root level.
    pub(crate) top_equation: Option<EquationEnvSpec>,
    pub(crate) produced_equation_node: bool,
    /// True when inside `subequations` (`sub_numbered = true`).
    pub(crate) in_subequations: bool,
    /// Tag forms encountered during the formula (for `EquationEnvSpec::tag_forms`).
    pub(crate) tag_forms: Vec<TagFormSpec>,
}

/// Active container equation-nesting guard attached to `GroupFrame`s (`grids.rs` & `groups.rs`).
#[derive(Clone, Debug, Default)]
pub(crate) struct EquationNestGuard {
    /// True if this group is a `gather[*]` environment (allows nested `align`/`equation`/`multline`, NOT `gather`!).
    pub(crate) allow_nestable_inner_eqn: bool,
    /// True if this group is `subequations` (allows a numbered equation child!).
    pub(crate) is_subequations_body: bool,
    /// True if this group is a grid row that forbids `\tag` / `\notag` / `\nonumber` (`Some("split")`, `Some("aligned")`, etc.).
    pub(crate) forbid_tag_env_name: Option<Arc<str>>,
    /// True if this group is a grid environment that owns per-row `ActiveRowTagState`.
    pub(crate) owns_row_tags: bool,
    /// True if this grid environment numbers rows by default (`align`, `gather`, `multline`, `eqnarray`, `eqalignno`, `leqalignno`).
    pub(crate) env_is_numbered: bool,
}

// ============================================================================
// 2. Tag-Form Construction, `MacroEnv` Snapshot & Lookup Helpers
// ============================================================================

pub(crate) fn make_plain_text_item(text: &str) -> SemanticItem {
    let items: Vec<SemanticItem> = text
        .chars()
        .map(|ch| {
            let node = if ch == ' ' {
                Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::WordSpace { breakable: true },
                ))
            } else if ch == '\u{00A0}' || ch == '~' {
                Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::WordSpace { breakable: false },
                ))
            } else {
                Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Sym {
                        raw_ch: ch,
                        styled_ch: ch,
                        font: FontChoice::Roman,
                        bold_mode: false,
                        in_text: true,
                        class: SemAtomClass::Ord,
                    },
                ))
            };
            SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node,
            }
        })
        .collect();
    SemanticItem {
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
    }
}

/// Lowers a tag-form delimiter fragment (`left` / `right` in `mathtools.tagforms`, `tagformat.tag`,
/// or `tagformat.ref`) as a TeX text fragment supporting `$...$` / `\(...\)` inline math,
/// text formatting commands, ligatures, and user macros (`Codex #4909274541`).
pub(crate) fn parse_tag_delimiter_item(fragment: &str, env: &BindingEnv) -> SemanticItem {
    if fragment.is_empty()
        || (!env.has_any_bindings_in(NamespaceId::ACTIVE_CHAR)
            && !fragment.bytes().any(|b| {
                matches!(
                    b,
                    b'\\'
                        | b'$'
                        | b'{'
                        | b'}'
                        | b'~'
                        | b'%'
                        | b'^'
                        | b'_'
                        | b'&'
                        | b'#'
                        | b'`'
                        | b'\''
                        | b'-'
                )
            }))
    {
        return make_plain_text_item(fragment);
    }
    let src = format!(r"\text{{{fragment}}}");
    let mut sub_env = env.clone();
    sub_env.set_active_tag_form(None);
    sub_env.set_config_options(Arc::new(crate::options::OptionList::new()));
    sub_env.enable_package_unrecorded(PKG_TEXTMACROS);
    sub_env.enable_package_unrecorded(PKG_TEXT_BASE);
    match parse_batch(&src, &TEX_ELEMENT_REGISTRY, &mut sub_env, MathLevel::Inline) {
        Ok(prog) => SemanticItem {
            rel_src_start: 0,
            src_len: prog.root.src_len,
            node: prog.root,
        },
        Err(_) => make_plain_text_item(fragment),
    }
}

fn lex_kind_to_cst_token_kind(k: LexAtomKind) -> TokenKind {
    match k {
        LexAtomKind::ControlWord => TokenKind::ControlWord,
        LexAtomKind::ControlChar => TokenKind::ControlChar,
        LexAtomKind::OpenBrace => TokenKind::OpenBrace,
        LexAtomKind::CloseBrace => TokenKind::CloseBrace,
        LexAtomKind::OpenBracket => TokenKind::OpenBracket,
        LexAtomKind::CloseBracket => TokenKind::CloseBracket,
        LexAtomKind::SuperMark => TokenKind::SuperMark,
        LexAtomKind::SubMark => TokenKind::SubMark,
        LexAtomKind::CellSep => TokenKind::CellSep,
        LexAtomKind::HashMark => TokenKind::HashMark,
        LexAtomKind::TildeSpace => TokenKind::TildeSpace,
        LexAtomKind::DollarMark | LexAtomKind::DoubleDollar => TokenKind::DollarMark,
        LexAtomKind::PrimeMark => TokenKind::PrimeMark,
        LexAtomKind::Whitespace => TokenKind::Whitespace,
        LexAtomKind::Comment => TokenKind::Comment,
        LexAtomKind::OpaqueRaw => TokenKind::VerbSpan,
        LexAtomKind::CharTok => TokenKind::CharTok,
    }
}

fn virtual_atoms_to_cst_tokens(atoms: &[VirtualAtom]) -> Arc<[CstToken]> {
    atoms
        .iter()
        .map(|va| CstToken::new(lex_kind_to_cst_token_kind(va.kind), va.text.as_str()))
        .collect::<Vec<_>>()
        .into()
}

fn macro_body_pieces_to_cst_tokens(pieces: &[MacroBodyPiece]) -> Arc<[CstToken]> {
    let mut out = Vec::with_capacity(pieces.len() + 2);
    for piece in pieces {
        match piece {
            MacroBodyPiece::Atom(va) => {
                out.push(CstToken::new(
                    lex_kind_to_cst_token_kind(va.kind),
                    va.text.as_str(),
                ));
            }
            MacroBodyPiece::Param(idx) => {
                out.push(CstToken::new(TokenKind::HashMark, "#"));
                let digit = char::from(b'1' + (*idx).min(8));
                let mut buf = [0u8; 4];
                out.push(CstToken::new(
                    TokenKind::CharTok,
                    digit.encode_utf8(&mut buf),
                ));
            }
            MacroBodyPiece::IllegalParam => {
                out.push(CstToken::new(TokenKind::HashMark, "#"));
            }
        }
    }
    out.into()
}

fn convert_user_cs_to_macro_def(def: &UserControlSeqDef) -> Option<MacroDef> {
    if def.is_undefined_tombstone {
        return Some(MacroDef::undefined_tombstone());
    }
    if let Some(fid) = def.frozen_element {
        let spec = TEX_ELEMENT_REGISTRY.element_by_id(fid)?;
        let tok = match spec.triggers.first().copied()? {
            TriggerPattern::ControlSeq(cs) => {
                let kind = if cs.bytes().all(|b| b.is_ascii_alphabetic()) {
                    TokenKind::ControlWord
                } else {
                    TokenKind::ControlChar
                };
                CstToken::new(kind, &format!("\\{cs}"))
            }
            TriggerPattern::Char(ch) => {
                let mut buf = [0u8; 4];
                CstToken::new(TokenKind::CharTok, ch.encode_utf8(&mut buf))
            }
            TriggerPattern::Environment(_) => return None,
        };
        return Some(MacroDef::simple(0, None, Arc::from([tok])));
    }

    let opt_default = def.opt_default.as_deref().map(virtual_atoms_to_cst_tokens);
    let body = macro_body_pieces_to_cst_tokens(&def.body);
    let has_pfx = def.leading_prefix.as_ref().is_some_and(|s| !s.is_empty());
    let has_delims = def
        .param_delimiters
        .as_ref()
        .is_some_and(|ds| ds.iter().any(|d| !d.is_empty()));
    let pattern: Option<Arc<[DefPatPart]>> = if has_pfx || has_delims {
        let mut parts = Vec::new();
        let push_lits = |parts: &mut Vec<DefPatPart>, s: &str| {
            for va in tokenize_virtual_atoms(s, LexMode::Math, RelSpan::new(0, 0)) {
                if !va.kind.is_trivia() {
                    parts.push(DefPatPart::Literal(va.text.as_str().to_owned()));
                }
            }
        };
        if let Some(pfx) = def.leading_prefix.as_deref()
            && !pfx.is_empty()
        {
            push_lits(&mut parts, pfx);
        }
        for i in 0..def.arity {
            parts.push(DefPatPart::Param(i + 1));
            if let Some(delims) = def.param_delimiters.as_deref()
                && let Some(d) = delims.get(usize::from(i))
                && !d.is_empty()
            {
                push_lits(&mut parts, d);
            }
        }
        Some(parts.into())
    } else {
        None
    };

    let def_hash128 = MacroDef::compute_hash(def.arity, &opt_default, &pattern, &body);
    Some(MacroDef {
        num_params: def.arity,
        opt_default,
        pattern,
        body,
        def_hash128,
    })
}

/// Converts active macro, environment, and color bindings in `BindingEnv` into a [`MacroEnv`]
/// snapshot for Stage-3 `compose_ref` & `equations::display` (`Codex #4909274533`).
pub(crate) fn snapshot_binding_env_to_macro_env(env: &BindingEnv) -> MacroEnv {
    let mut out = MacroEnv::new();
    for (_, name, val) in env.iter_namespace_unrecorded(NamespaceId::CONTROL_SEQ) {
        if let BindingValue::ControlSeq(cs_def) = val
            && let Some(mdef) = convert_user_cs_to_macro_def(cs_def)
        {
            out.define_macro(name.to_string(), mdef);
        }
    }
    for (_, name, val) in env.iter_namespace_unrecorded(NamespaceId::ENVIRONMENT) {
        if let BindingValue::Environment(edef) = val {
            let opt_default = edef.opt_default.as_deref().map(virtual_atoms_to_cst_tokens);
            let open_toks = macro_body_pieces_to_cst_tokens(&edef.begin_body);
            let close_toks = virtual_atoms_to_cst_tokens(&edef.end_body);
            out.define_env(
                name.to_string(),
                LegacyUserEnvDef {
                    num_params: edef.arity,
                    opt_default,
                    open_toks,
                    close_toks,
                    def_hash128: edef.witness_hash128,
                },
            );
        }
    }
    for (_, name, val) in env.iter_namespace_unrecorded(NamespaceId::COLOR) {
        if let BindingValue::Color(cb) = val {
            out.define_color(name.to_string(), cb.paint);
        }
    }
    out
}

fn capture_ref_macro_env(host: &mut Host<'_, '_>) -> MacroEnv {
    // Record a dependency on the full `BindingEnv` namespace digest (`ns_hash128`) so `ParseCache`
    // invalidates chunks containing `\ref`/`\eqref` whenever any macro, environment, or color
    // is added, modified, or removed in an earlier chunk (`Codex #4909274533`).
    host.record_full_env_read();
    snapshot_binding_env_to_macro_env(host.env_ref())
}

pub(crate) fn default_tag_form_spec() -> TagFormSpec {
    TagFormSpec {
        left_source: "(".to_owned(),
        left: make_plain_text_item("("),
        right_source: ")".to_owned(),
        right: make_plain_text_item(")"),
        format: String::new(),
    }
}

pub(crate) fn tag_form_binding_to_spec(tf: &TagFormBinding) -> TagFormSpec {
    TagFormSpec {
        left_source: tf.open.to_string(),
        left: tf.open_item.clone(),
        right_source: tf.close.to_string(),
        right: tf.close_item.clone(),
        format: tf.inner_cmd.as_deref().unwrap_or("").to_owned(),
    }
}

pub(crate) fn make_tag_form_binding_with_items(
    sym: SymbolId,
    open: &str,
    open_item: SemanticItem,
    close: &str,
    close_item: SemanticItem,
    inner_cmd: Option<&str>,
) -> TagFormBinding {
    let mut h = ParseHasher128::new(0x5441_475F_464F_524D);
    h.write_bytes(open.as_bytes());
    h.write_u8(0xFF);
    h.write_u128(open_item.node.ir_hash128);
    h.write_bytes(close.as_bytes());
    h.write_u8(0xFF);
    h.write_u128(close_item.node.ir_hash128);
    if let Some(ic) = inner_cmd {
        h.write_u8(1);
        h.write_bytes(ic.as_bytes());
    } else {
        h.write_u8(0);
    }
    TagFormBinding {
        sym,
        open: Arc::from(open),
        open_item,
        close: Arc::from(close),
        close_item,
        inner_cmd: inner_cmd.map(Arc::from),
        def_id: None,
        witness_hash128: h.finish(),
    }
}

pub(crate) fn make_tag_form_binding_from_env(
    sym: SymbolId,
    open: &str,
    close: &str,
    inner_cmd: Option<&str>,
    env: &BindingEnv,
) -> TagFormBinding {
    let open_item = parse_tag_delimiter_item(open, env);
    let close_item = parse_tag_delimiter_item(close, env);
    make_tag_form_binding_with_items(sym, open, open_item, close, close_item, inner_cmd)
}

pub(crate) fn make_label_binding(sym: SymbolId, tag_text: &str) -> LabelBinding {
    let mut h = ParseHasher128::new(0x4C41_4245_4C5F_4244);
    h.write_bytes(tag_text.as_bytes());
    LabelBinding {
        sym,
        tag_text: Arc::from(tag_text),
        def_id: None,
        witness_hash128: h.finish(),
    }
}

pub(crate) fn resolve_active_tag_form_spec_from_env(env: &BindingEnv) -> TaggingSpec {
    let opts = env.config_options();
    let side_left = opts
        .get("tagSide")
        .and_then(OptValue::as_str)
        .map(|s| s == "left");
    let number_template = if env.active_pkgs().contains(PKG_TAGFORMAT) {
        opts.get("tagformat")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get("number"))
            .and_then(OptValue::as_str)
            .filter(|&s| s != "{n}")
            .map(str::to_owned)
    } else {
        None
    };

    let form = if let Some(active_sym) = env.active_tag_form()
        && let Some(BindingValue::TagForm(tf)) =
            env.peek_unrecorded(NamespaceId::TAG_FORM, active_sym)
    {
        tag_form_binding_to_spec(tf)
    } else if env.active_pkgs().contains(PKG_TAGFORMAT)
        && let Some(tag_tmpl) = opts
            .get("tagformat")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get("tag"))
            .and_then(OptValue::as_str)
        && tag_tmpl != "({tag})"
    {
        let (l, r) = tag_tmpl.split_once("{tag}").unwrap_or((tag_tmpl, ""));
        TagFormSpec {
            left_source: l.to_owned(),
            left: parse_tag_delimiter_item(l, env),
            right_source: r.to_owned(),
            right: parse_tag_delimiter_item(r, env),
            format: String::new(),
        }
    } else {
        default_tag_form_spec()
    };

    TaggingSpec {
        form,
        number_template,
        side_left,
    }
}

fn resolve_active_eqref_form(host: &mut Host<'_, '_>, span: RelSpan) -> TagFormSpec {
    if host.is_pkg_active(PKG_TAGFORMAT)
        && let Some(ref_tmpl) = host
            .config_options()
            .get("tagformat")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get("ref"))
            .and_then(OptValue::as_str)
            .map(str::to_owned)
        && !ref_tmpl.is_empty()
    {
        let (l, r) = ref_tmpl.split_once("{tag}").unwrap_or((&ref_tmpl, ""));
        let env = host.env_ref();
        return TagFormSpec {
            left_source: l.to_owned(),
            left: parse_tag_delimiter_item(l, env),
            right_source: r.to_owned(),
            right: parse_tag_delimiter_item(r, env),
            format: String::new(),
        };
    }
    if let Some(active_sym) = host.active_tag_form()
        && let Some(BindingValue::TagForm(tf)) = host
            .resolve_symbol(NamespaceId::TAG_FORM, active_sym, span)
            .value
    {
        return tag_form_binding_to_spec(&tf);
    }
    default_tag_form_spec()
}

/// Registers a label definition in `BindingEnv` (`NamespaceId::LABEL`), checking `ignoreDuplicateLabels`.
pub(crate) fn register_equation_label(
    host: &mut Host<'_, '_>,
    label_name: &str,
    tag_text: &str,
    span: RelSpan,
) -> bool {
    let ignore_dup = host
        .config_options()
        .get("ignoreDuplicateLabels")
        .is_some_and(OptValue::truthy);
    let sym = host.intern_symbol(label_name);
    if !ignore_dup
        && host
            .resolve_symbol(NamespaceId::LABEL, sym, span)
            .value
            .is_some()
    {
        host.emit_strict_error(
            ErrorId::LABEL_MULTIPLY_DEFINED,
            format!("Label '{label_name}' multiply defined"),
            span,
            span.end(),
        );
        return false;
    }
    let lb = make_label_binding(sym, tag_text);
    host.define_symbol(BindingDecl {
        namespace: NamespaceId::LABEL,
        symbol: sym,
        value: BindingValue::Label(Arc::new(lb)),
        name_span: span,
        decl_span: span,
        is_global: true,
        preview: Arc::from(format!("\\label{{{label_name}}}")),
    });
    true
}

// ============================================================================
// 3. `\label`, `\ref`, `\eqref`, `\tag[*]`, `\notag`, `\nonumber`, `\raisetag`
// ============================================================================

async fn eval_label(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_LABEL, host);
    let marker = host.open_node(ID_LABEL, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((lbl_raw, lbl_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Label).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let tot_sp = cmd_sp.cover(lbl_sp);

    let lbl_trimmed = lbl_raw.trim().to_owned();

    // Check if inside a grid row that owns row tags, else attach to `RootEquationState`:
    let in_grid_row = host
        .enclosing_group_state::<EquationNestGuard>()
        .is_some_and(|g| g.owns_row_tags);

    let grid_row_has_lbl = if in_grid_row {
        host.row_state_mut::<ActiveRowTagState>()
            .map(|r| r.spec.label.is_some())
    } else {
        None
    };

    if let Some(already) = grid_row_has_lbl {
        if !lbl_trimmed.is_empty() && already {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::MULTIPLE_COMMAND,
                format!("Multiple {cs_display}"),
                tot_sp,
                off,
            );
            host.close_node(marker, None);
            return None;
        }
        if !lbl_trimmed.is_empty() {
            if !register_equation_label(host, &lbl_trimmed, "1", tot_sp) {
                host.close_node(marker, None);
                return None;
            }
            if let Some(row_st) = host.row_state_mut::<ActiveRowTagState>() {
                row_st.spec.label = Some(lbl_trimmed);
                row_st.label_span = Some(tot_sp);
            }
        }
    } else if !lbl_trimmed.is_empty() {
        let already = host
            .root_state::<RootEquationState>()
            .is_some_and(|st| st.root_tag.label.is_some());
        if already {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::MULTIPLE_COMMAND,
                format!("Multiple {cs_display}"),
                tot_sp,
                off,
            );
            host.close_node(marker, None);
            return None;
        }
        if !register_equation_label(host, &lbl_trimmed, "1", tot_sp) {
            host.close_node(marker, None);
            return None;
        }
        let st = host.root_state_mut::<RootEquationState>();
        st.root_tag.label = Some(lbl_trimmed);
        st.root_label_span = Some(tot_sp);
    }

    host.close_node(marker, None);
    None
}

async fn eval_ref(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_eqref = site.elem_id == ID_EQREF;
    let spec = if is_eqref { &ELEM_EQREF } else { &ELEM_REF };
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, host.lex_mode());
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((lbl_raw, lbl_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Label).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let tot_sp = cmd_sp.cover(lbl_sp);

    // Record symbol reference in `NamespaceId::LABEL` for LSP go-to-def / find-references & cache `CompactReadSet`:
    let sym = host.intern_symbol(&lbl_raw);
    let _ = host.resolve_symbol(NamespaceId::LABEL, sym, lbl_sp);

    let eq_form = if is_eqref {
        Some(Box::new(resolve_active_eqref_form(host, tot_sp)))
    } else {
        None
    };

    let env_snapshot = capture_ref_macro_env(host);
    let node = Arc::new(SemanticNode::new(
        tot_sp.len,
        SemanticKind::Ref {
            label: lbl_raw,
            eq_form,
            env_snapshot,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: tot_sp.rel_start,
        src_len: tot_sp.len,
        node,
    })
}

async fn eval_tag(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_TAG, host);
    let marker = host.open_node(ID_TAG, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    if let Some(disallowed_env) = host
        .enclosing_group_state::<EquationNestGuard>()
        .and_then(|g| g.forbid_tag_env_name.clone())
    {
        host.emit_strict_error(
            ErrorId::TAG_NOT_ALLOWED,
            format!("{cs_display} not allowed in {disallowed_env} environment"),
            cmd_sp,
            cmd_sp.end(),
        );
        host.close_node(marker, None);
        return None;
    }

    let starred = eat_optional_star(host).is_some();
    let Some((tag_plain, tag_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let tot_sp = cmd_sp.cover(tag_sp);
    let Some(mut tag_item) = super::text::parse_raw_str_in_text_mode(
        host,
        &tag_plain,
        FontChoice::Roman,
        RelSpan::new(0, 0),
    )
    .await
    else {
        host.close_node(marker, None);
        return None;
    };
    tag_item.rel_src_start = 0;
    tag_item.src_len = 0;

    let in_grid_row = host
        .enclosing_group_state::<EquationNestGuard>()
        .is_some_and(|g| g.owns_row_tags);

    if in_grid_row && let Some(row_st) = host.row_state_mut::<ActiveRowTagState>() {
        if row_st.spec.explicit_tag.is_some() {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::MULTIPLE_COMMAND,
                format!("Multiple {cs_display}"),
                tot_sp,
                off,
            );
            host.close_node(marker, None);
            return None;
        }
        row_st.spec.explicit_tag = Some((tag_plain, tag_item, starred));
    } else {
        let dup = host
            .root_state::<RootEquationState>()
            .is_some_and(|st| st.root_tag.explicit_tag.is_some());
        if dup {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::MULTIPLE_COMMAND,
                format!("Multiple {cs_display}"),
                tot_sp,
                off,
            );
            host.close_node(marker, None);
            return None;
        }
        host.root_state_mut::<RootEquationState>()
            .root_tag
            .explicit_tag = Some((tag_plain, tag_item, starred));
    }

    host.close_node(marker, None);
    None
}

fn eval_notag(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = if site.elem_id == ID_NOTAG {
        &ELEM_NOTAG
    } else {
        &ELEM_NONUMBER
    };
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    if let Some(disallowed_env) = host
        .enclosing_group_state::<EquationNestGuard>()
        .and_then(|g| g.forbid_tag_env_name.clone())
    {
        host.emit_strict_error(
            ErrorId::TAG_NOT_ALLOWED,
            format!("{cs_display} not allowed in {disallowed_env} environment"),
            cmd_sp,
            cmd_sp.end(),
        );
        host.close_node(marker, None);
        return None;
    }

    let in_grid_row = host
        .enclosing_group_state::<EquationNestGuard>()
        .is_some_and(|g| g.owns_row_tags);
    if in_grid_row && let Some(row_st) = host.row_state_mut::<ActiveRowTagState>() {
        row_st.spec.no_tag = true;
    } else {
        host.root_state_mut::<RootEquationState>().root_tag.no_tag = true;
    }

    host.close_node(marker, None);
    None
}

async fn eval_raisetag(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_RAISETAG, host);
    let marker = host.open_node(ID_RAISETAG, RoleTag::ROOT, LexMode::Math);
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((dim, _)) = read_braced_dimen_checked(host, &cs_display, RoleTag::ARG_0).await else {
        host.close_node(marker, None);
        return None;
    };
    let fixed_dim = SemDim::fixed_em(dim.value);

    let in_grid_row = host
        .enclosing_group_state::<EquationNestGuard>()
        .is_some_and(|g| g.owns_row_tags);
    if in_grid_row && let Some(row_st) = host.row_state_mut::<ActiveRowTagState>() {
        row_st.spec.raise = Some(fixed_dim);
    } else {
        host.root_state_mut::<RootEquationState>().root_tag.raise = Some(fixed_dim);
    }

    host.close_node(marker, None);
    None
}

// ============================================================================
// 4. `\newtagform`, `\renewtagform`, `\usetagform` (`PKG_MATHTOOLS`)
// ============================================================================

async fn eval_new_or_renew_tagform(
    host: &mut Host<'_, '_>,
    site: TriggerSite,
) -> Option<SemanticItem> {
    let is_renew = site.elem_id == ID_RENEWTAGFORM;
    let spec = if is_renew {
        &ELEM_RENEWTAGFORM
    } else {
        &ELEM_NEWTAGFORM
    };
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((name_raw, name_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::MacroDef).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Ok(fmt_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let Some((left_raw, _)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_1, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Some((right_raw, right_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_2, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };

    let form_name = name_raw.trim();
    if form_name.is_empty() {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::EMPTY_TAG_FORM,
            "Tag form name can't be empty",
            name_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    }

    let sym = host.intern_symbol(form_name);
    let exists = host
        .resolve_symbol(NamespaceId::TAG_FORM, sym, name_sp)
        .value
        .is_some()
        || form_name == "default";
    if is_renew && !exists {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::UNDEFINED_TAG_FORM,
            format!("Undefined tag form: {form_name}"),
            name_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    }
    if !is_renew && exists {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::DUPLICATE_TAG_FORM,
            format!("Duplicate tag form: {form_name}"),
            name_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    }

    let errs_before = host.strict_error_count();
    let Some(mut open_item) = super::text::parse_raw_str_in_text_mode(
        host,
        &left_raw,
        FontChoice::Roman,
        RelSpan::new(0, 0),
    )
    .await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Some(mut close_item) = super::text::parse_raw_str_in_text_mode(
        host,
        &right_raw,
        FontChoice::Roman,
        RelSpan::new(0, 0),
    )
    .await
    else {
        host.close_node(marker, None);
        return None;
    };
    if host.strict_error_count() > errs_before {
        host.close_node(marker, None);
        return None;
    }
    open_item.rel_src_start = 0;
    open_item.src_len = 0;
    close_item.rel_src_start = 0;
    close_item.src_len = 0;

    let inner_fmt = fmt_opt
        .as_ref()
        .map(|(s, _)| s.trim())
        .filter(|s| !s.is_empty());
    let tf = make_tag_form_binding_with_items(
        sym, &left_raw, open_item, &right_raw, close_item, inner_fmt,
    );
    let decl_sp = cmd_sp.cover(right_sp);
    host.define_symbol(BindingDecl {
        namespace: NamespaceId::TAG_FORM,
        symbol: sym,
        value: BindingValue::TagForm(Arc::new(tf)),
        name_span: name_sp,
        decl_span: decl_sp,
        is_global: false,
        preview: Arc::from(format!("{cs_display}{{{form_name}}}")),
    });

    host.close_node(marker, None);
    None
}

async fn eval_usetagform(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_USETAGFORM, host);
    let marker = host.open_node(ID_USETAGFORM, RoleTag::ROOT, LexMode::Math);
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((name_raw, name_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::MacroCall).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let trimmed = name_raw.trim();
    if trimmed.is_empty() || trimmed == "default" {
        let def_sym = host.intern_symbol("default");
        if host
            .resolve_symbol(NamespaceId::TAG_FORM, def_sym, name_sp)
            .value
            .is_some()
        {
            host.set_active_tag_form(Some(def_sym));
        } else {
            host.set_active_tag_form(None);
        }
        host.close_node(marker, None);
        return None;
    }

    let sym = host.intern_symbol(trimmed);
    if host
        .resolve_symbol(NamespaceId::TAG_FORM, sym, name_sp)
        .value
        .is_none()
    {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::UNDEFINED_TAG_FORM,
            format!("Undefined tag form: {trimmed}"),
            name_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    }
    host.set_active_tag_form(Some(sym));
    host.close_node(marker, None);
    None
}

// ============================================================================
// 5. Root `LoweredProgram` Finalizer & Builder (`GrammarHooks`)
// ============================================================================

/// Builds `LoweredProgram` on zero-state formulas and incremental root-splice recombination,
/// preserving `tags == "all"` display equation numbering (`Codex #4909083611`).
pub(crate) fn build_tex_root_program(
    root: Arc<SemanticNode>,
    env: &BindingEnv,
    math_level: MathLevel,
) -> LoweredProgram {
    let tagging = resolve_active_tag_form_spec_from_env(env);
    let tags_mode = env
        .config_options()
        .get("tags")
        .and_then(OptValue::as_str)
        .unwrap_or("none");
    if tags_mode == "all" && math_level == MathLevel::Disp {
        let tags_left = tagging.side_left.unwrap_or(false);
        return LoweredProgram {
            root,
            equation: Some(EquationEnvSpec {
                kind: EquationKindSpec::Display,
                numbered: true,
                sub_numbered: false,
                tags_left,
                spacing: PairSpacingSpec::Natural,
                table: None,
                tags: vec![RowTagSpec::default()],
                tag_forms: vec![tagging.form.clone()],
                shoves: vec![None],
            }),
            tagging,
            consumes_eq_counter: true,
        };
    }
    LoweredProgram {
        root,
        equation: None,
        tagging,
        consumes_eq_counter: false,
    }
}

/// Runs right after root items are collected on live `Host`, validating top-level equation
/// whole-formula rules (`EquationsNotWhole`), top-level `\label` tag-text binding,
/// and assembling `LoweredProgram` (`equation` + `tagging`).
pub(crate) fn finalize_tex_root_program(
    host: &mut Host<'_, '_>,
    root_byte_len: u32,
    root_items: &mut Vec<SemanticItem>,
) -> Option<LoweredProgram> {
    let Some(mut root_eq_st) = host.root_state::<RootEquationState>().cloned() else {
        // Zero root container state: fall through to `build_tex_root_program` (which also handles
        // `tags == "all"` in display mode identically across cold and incremental parses!).
        return None;
    };
    let tagging = resolve_active_tag_form_spec_from_env(host.env_ref());

    // 1. `differences.tsv` row 17..39: `a numbered environment must be the whole formula`!
    if root_eq_st.top_equation.is_some()
        && root_eq_st.produced_equation_node
        && root_items.len() > 1
    {
        let off = host.source_byte_len();
        host.emit_strict_error(
            ErrorId::EQUATIONS_NOT_WHOLE,
            "a numbered environment must be the whole formula",
            RelSpan::new(0, root_byte_len),
            off,
        );
    }

    // 2. If a top-level equation environment (`align`, `equation`, `gather`, `multline`, `eqnarray`, ...) ran:
    if let Some(mut eq_spec) = root_eq_st.top_equation.take() {
        if eq_spec.tag_forms.is_empty() {
            eq_spec.tag_forms.push(tagging.form.clone());
        }
        let consumes_eq_counter = eq_spec.numbered;
        let root = (host.registry().hooks.wrap_root_row)(root_byte_len, std::mem::take(root_items));
        return Some(LoweredProgram {
            root,
            equation: Some(eq_spec),
            tagging,
            consumes_eq_counter,
        });
    }

    // 3. Top-level display formula with `\tag`, `\notag`, `\label`, `\raisetag`, or `tags == "all"`:
    let tags_mode = host
        .config_options()
        .get("tags")
        .and_then(OptValue::as_str)
        .unwrap_or("none")
        .to_owned();
    let auto_all = tags_mode == "all" && host.entry_math_level() == MathLevel::Disp;
    let rt = root_eq_st.root_tag;

    if let Some(ref lbl) = rt.label
        && let Some((ref explicit_txt, _, _)) = rt.explicit_tag
    {
        let sym = host.intern_symbol(lbl);
        let sp = root_eq_st
            .root_label_span
            .unwrap_or(RelSpan::new(0, root_byte_len));
        let lb = make_label_binding(sym, explicit_txt);
        host.define_symbol(BindingDecl {
            namespace: NamespaceId::LABEL,
            symbol: sym,
            value: BindingValue::Label(Arc::new(lb)),
            name_span: sp,
            decl_span: sp,
            is_global: true,
            preview: Arc::from(format!("\\label{{{lbl}}}")),
        });
    }

    let equation = if rt.explicit_tag.is_some()
        || rt.no_tag
        || rt.raise.is_some()
        || rt.label.is_some()
        || auto_all
    {
        let tags_left = tagging.side_left.unwrap_or(false);
        let shoves: Vec<Option<ColPlacement>> = vec![None];
        Some(EquationEnvSpec {
            kind: EquationKindSpec::Display,
            numbered: auto_all && !rt.no_tag,
            sub_numbered: false,
            tags_left,
            spacing: PairSpacingSpec::Natural,
            table: None,
            tags: vec![rt],
            tag_forms: vec![tagging.form.clone()],
            shoves,
        })
    } else {
        None
    };

    let consumes_eq_counter = equation.as_ref().is_some_and(|e| e.numbered);
    let root = (host.registry().hooks.wrap_root_row)(root_byte_len, std::mem::take(root_items));
    Some(LoweredProgram {
        root,
        equation,
        tagging,
        consumes_eq_counter,
    })
}

// ============================================================================
// 6. Static `ElementSpec` Descriptors
// ============================================================================

pub(crate) static ELEM_LABEL: ElementSpec = ElementSpec {
    id: ID_LABEL,
    debug_name: "label",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("label")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_label),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_REF: ElementSpec = ElementSpec {
    id: ID_REF,
    debug_name: "ref",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("ref")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_ref),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_EQREF: ElementSpec = ElementSpec {
    id: ID_EQREF,
    debug_name: "eqref",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("eqref")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_ref),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_TEXT_EQREF: ElementSpec = ElementSpec {
    id: ElementId(811),
    debug_name: "eqref",
    package: PKG_TEXT_BASE,
    triggers: &[TriggerPattern::ControlSeq("eqref")],
    active_modes: ModeMask::TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_ref),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_TAG: ElementSpec = ElementSpec {
    id: ID_TAG,
    debug_name: "tag",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("tag")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_tag),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_NOTAG: ElementSpec = ElementSpec {
    id: ID_NOTAG,
    debug_name: "notag",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("notag")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_notag),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_NONUMBER: ElementSpec = ElementSpec {
    id: ID_NONUMBER,
    debug_name: "nonumber",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("nonumber")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_notag),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_RAISETAG: ElementSpec = ElementSpec {
    id: ID_RAISETAG,
    debug_name: "raisetag",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("raisetag")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_raisetag),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_NEWTAGFORM: ElementSpec = ElementSpec {
    id: ID_NEWTAGFORM,
    debug_name: "newtagform",
    package: PKG_MATHTOOLS,
    triggers: &[TriggerPattern::ControlSeq("newtagform")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_new_or_renew_tagform),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_RENEWTAGFORM: ElementSpec = ElementSpec {
    id: ID_RENEWTAGFORM,
    debug_name: "renewtagform",
    package: PKG_MATHTOOLS,
    triggers: &[TriggerPattern::ControlSeq("renewtagform")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_new_or_renew_tagform),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_USETAGFORM: ElementSpec = ElementSpec {
    id: ID_USETAGFORM,
    debug_name: "usetagform",
    package: PKG_MATHTOOLS,
    triggers: &[TriggerPattern::ControlSeq("usetagform")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_usetagform),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static MATHTOOLS_TAG_ELEMENTS: &[&ElementSpec] =
    &[&ELEM_NEWTAGFORM, &ELEM_RENEWTAGFORM, &ELEM_USETAGFORM];
