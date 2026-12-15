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
use crate::parse::notice::{ErrorId, NoticeLevel, ParseHasher128, RelSpan};
use crate::parse::symbol::{NamespaceId, SymbolId};
use crate::parse::tree::LoweredProgram;
use crate::parse::{
    BindingEnv, BindingValue, CapturedTagBindings, ChunkEnvDelta, CompactReadSet, LabelBinding,
    LexAtomKind, MacroBodyPiece, TagFormBinding, UserControlSeqDef, UserEnvDef, VirtualAtom,
    tokenize_virtual_atoms,
};
use crate::semantic::{
    DefPatPart, EncloseSpec, EquationEnvSpec, EquationKindSpec, FontChoice, InferenceSpec,
    MacroDef, MacroEnv, MathLevel, PairSpacingSpec, RowTagSpec, SemAtomClass, SemDim, SemanticItem,
    SemanticKind, SemanticNode, TableSlot, TableSpec, TagFormSpec, TaggingSpec,
    UserEnvDef as LegacyUserEnvDef,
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
    /// Macro, environment, and color bindings captured at `\tag` evaluation time while any
    /// enclosing local group is still open (`Claude #4922388710`).
    pub(crate) explicit_tag_bindings: CapturedTagBindings,
}

/// Formula-root equation & tag accumulator (`host.root_state_mut::<RootEquationState>()`).
#[derive(Clone, Debug, Default)]
pub(crate) struct RootEquationState {
    /// Formula-level tag state when outside any `\begin..\end` grid row (`a=b \tag{1} \label{eq1}`).
    pub(crate) root_tag: RowTagSpec,
    pub(crate) root_label_span: Option<RelSpan>,
    /// Macro, environment, and color bindings captured at root `\tag` evaluation time while any
    /// enclosing local group is still open (`Claude #4922388710`).
    pub(crate) root_tag_bindings: CapturedTagBindings,
    /// True once any top-level equation environment (`align`, `equation`, `gather`, `multline`,
    /// `eqnarray`, `eqalignno`, `leqalignno`, `subequations`) has finished at root level.
    pub(crate) top_equation: Option<EquationEnvSpec>,
    pub(crate) produced_equation_node: bool,
    /// True when inside `subequations` (`sub_numbered = true`).
    pub(crate) in_subequations: bool,
    /// True when at least one intra-formula `\label` was assigned an explicit tag containing `\`
    /// or captured bindings (enabling $O(1)$ lazy patching of any intra-formula forward
    /// `\ref`/`\eqref` in `finalize_tex_root_program`).
    pub(crate) has_macro_bearing_label: bool,
    /// Tag forms encountered during the formula (for `EquationEnvSpec::tag_forms`).
    pub(crate) tag_forms: Vec<TagFormSpec>,
}

/// Active container equation-nesting guard attached to grid/environment `GroupFrame`s (`grids.rs`).
#[derive(Clone, Debug, Default)]
pub(crate) struct EquationNestGuard {
    /// True if this group is a grid row that forbids `\tag` / `\notag` / `\nonumber` (`Some("split")`, `Some("aligned")`, etc.).
    pub(crate) forbid_tag_env_name: Option<Arc<str>>,
    /// True if this group is a grid environment that owns per-row `ActiveRowTagState`.
    pub(crate) owns_row_tags: bool,
    /// True if this grid environment numbers rows by default (`align`, `gather`, `multline`, `eqnarray`, `eqalignno`, `leqalignno`).
    pub(crate) env_is_numbered: bool,
}

/// Immediate-parent group marker (`host.group_state::<DirectParentNestAllow>()`) indicating
/// whether the active cell or `subequations` body permits an immediately nested equation environment
/// without shadowing enclosing grid `EquationNestGuard` state (`Claude #4912511888`).
#[derive(Clone, Debug, Default)]
pub(crate) struct DirectParentNestAllow {
    /// True if the active cell belongs to `gather[*]` (allows nested `align`/`equation`/`multline`, NOT `gather`!).
    pub(crate) allow_nestable_inner_eqn: bool,
    /// True if the active group is a `subequations` body (allows a numbered equation child!).
    pub(crate) is_subequations_body: bool,
}

// ============================================================================
// 2. Tag-Form Construction, `MacroEnv` Snapshot & Lookup Helpers
// ============================================================================

pub(crate) fn make_plain_text_item(text: &str) -> SemanticItem {
    let mut items = Vec::with_capacity(text.len());
    let mut offset = 0u32;
    for ch in text.chars() {
        let len = ch.len_utf8() as u32;
        let kind = if ch == ' ' {
            SemanticKind::WordSpace { breakable: true }
        } else if ch == '\u{00A0}' || ch == '~' {
            SemanticKind::WordSpace { breakable: false }
        } else {
            SemanticKind::Sym {
                raw_ch: ch,
                styled_ch: ch,
                font: FontChoice::Roman,
                bold_mode: false,
                in_text: true,
                class: SemAtomClass::Ord,
            }
        };
        items.push(SemanticItem {
            rel_src_start: offset,
            src_len: len,
            node: Arc::new(SemanticNode::new(len, kind)),
        });
        offset += len;
    }
    SemanticItem {
        rel_src_start: 0,
        src_len: offset,
        node: Arc::new(SemanticNode::new(
            offset,
            SemanticKind::Row {
                items: items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    }
}

/// Lowers a tag-form delimiter fragment (`left` / `right` in `mathtools.tagforms`, `tagformat.tag`,
/// or `tagformat.ref`) as a TeX text fragment inside a transactional sandbox on the single live
/// `Host`, supporting `$...$` / `\(...\)` inline math, text formatting commands, ligatures, and
/// user macros while recording all probed dependencies directly in `host`'s `CompactReadSet`
/// (`Codex #4909274541`, `Codex #4923314360`).
pub(crate) async fn parse_tag_delimiter_item_on_host(
    host: &mut Host<'_, '_>,
    fragment: &str,
) -> SemanticItem {
    let src = format!(r"\text{{{fragment}}}");
    let src_len = src.len() as u32;
    let inherited_probe = host.root_state::<InRefDepProbe>().copied();
    let (items, _reads, err) = host
        .eval_sandboxed_fragment(&src, MathLevel::Inline, inherited_probe, |sub_env| {
            sub_env.set_active_tag_form(None);
            sub_env.set_config_options(Arc::new(crate::options::OptionList::new()));
            sub_env.enable_package_unrecorded(PKG_TEXTMACROS);
            sub_env.enable_package_unrecorded(PKG_TEXT_BASE);
        })
        .await;
    if err.is_none() {
        let root = (host.registry().hooks.wrap_root_row)(src_len, items);
        SemanticItem {
            rel_src_start: 0,
            src_len: root.src_len,
            node: root,
        }
    } else {
        make_plain_text_item(fragment)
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

fn frozen_element_to_cst_token(fid: ElementId) -> Option<CstToken> {
    let spec = TEX_ELEMENT_REGISTRY.element_by_id(fid)?;
    match spec.triggers.first().copied()? {
        TriggerPattern::ControlSeq(cs) => {
            let kind = if cs.bytes().all(|b| b.is_ascii_alphabetic()) {
                TokenKind::ControlWord
            } else {
                TokenKind::ControlChar
            };
            Some(CstToken::new(kind, &format!("\\@builtin@{cs}")))
        }
        TriggerPattern::Char(ch) => {
            let mut buf = [0u8; 4];
            Some(CstToken::new(TokenKind::CharTok, ch.encode_utf8(&mut buf)))
        }
        TriggerPattern::Environment(_) => None,
    }
}

fn virtual_atom_to_cst_token(va: &VirtualAtom) -> CstToken {
    if let Some(fid) = va.frozen_elem
        && let Some(tok) = frozen_element_to_cst_token(fid)
    {
        return tok;
    }
    CstToken::new(lex_kind_to_cst_token_kind(va.kind), va.text.as_str())
}

fn virtual_atoms_to_cst_tokens(atoms: &[VirtualAtom]) -> Arc<[CstToken]> {
    atoms
        .iter()
        .map(virtual_atom_to_cst_token)
        .collect::<Vec<_>>()
        .into()
}

fn macro_body_pieces_to_cst_tokens(pieces: &[MacroBodyPiece]) -> Arc<[CstToken]> {
    let mut out = Vec::with_capacity(pieces.len() + 2);
    for piece in pieces {
        match piece {
            MacroBodyPiece::Atom(va) => {
                out.push(virtual_atom_to_cst_token(va));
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
        let tok = frozen_element_to_cst_token(fid)?;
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

fn read_col_spec_arg(src: &str, pos: &mut usize) -> Option<String> {
    while src[*pos..].starts_with(|c: char| c.is_ascii_whitespace()) {
        *pos += 1;
    }
    if *pos >= src.len() {
        return None;
    }
    if !src[*pos..].starts_with('{') {
        let c = src[*pos..].chars().next()?;
        *pos += c.len_utf8();
        return Some(c.to_string());
    }
    *pos += 1;
    let start = *pos;
    let mut braces = 1usize;
    let mut chars = src[start..].char_indices();
    while let Some((k, c)) = chars.next() {
        match c {
            '\\' => {
                let _ = chars.next();
            }
            '{' => braces += 1,
            '}' => {
                braces -= 1;
                if braces == 0 {
                    *pos = start + k + 1;
                    return Some(src[start..start + k].to_owned());
                }
            }
            _ => {}
        }
    }
    *pos = src.len();
    None
}

fn substitute_col_spec_args(body: &str, args: &[String]) -> String {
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

fn flatten_column_spec_template<F>(template: &str, lookup_col: &F) -> String
where
    F: Fn(char) -> Option<(u8, Arc<str>)>,
{
    const MAX_STEPS: usize = 256;
    const MAX_LEN: usize = 4096;

    let mut cur = template.to_owned();
    let mut out = String::with_capacity(cur.len());
    let mut pos = 0usize;
    let mut steps = 0usize;

    while pos < cur.len() {
        let c = cur[pos..].chars().next().expect("pos < len");
        if c == '{' {
            let group_start = pos;
            if read_col_spec_arg(&cur, &mut pos).is_some() {
                out.push_str(&cur[group_start..pos]);
            } else {
                out.push_str(&cur[group_start..]);
                break;
            }
            continue;
        }
        pos += c.len_utf8();
        if c == '\\' {
            out.push('\\');
            if pos < cur.len() {
                let next_c = cur[pos..].chars().next().expect("pos < len");
                pos += next_c.len_utf8();
                out.push(next_c);
            }
            continue;
        }
        if steps < MAX_STEPS
            && let Some((n_args, sub_body)) = lookup_col(c)
        {
            let saved_pos = pos;
            let mut args = Vec::with_capacity(usize::from(n_args));
            let mut ok = true;
            for _ in 0..n_args {
                if let Some(a) = read_col_spec_arg(&cur, &mut pos) {
                    args.push(a);
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                let sub = substitute_col_spec_args(&sub_body, &args);
                let rest = &cur[pos..];
                if out.len() + sub.len() + rest.len() <= MAX_LEN {
                    cur = format!("{sub}{rest}");
                    pos = 0;
                    steps += 1;
                    continue;
                }
            }
            pos = saved_pos;
        }
        out.push(c);
    }
    out
}

fn convert_column_spec_to_macro_def<F>(arity: u8, template: &str, lookup_col: &F) -> MacroDef
where
    F: Fn(char) -> Option<(u8, Arc<str>)>,
{
    let flattened = flatten_column_spec_template(template, lookup_col);
    let atoms = tokenize_virtual_atoms(&flattened, LexMode::Math, RelSpan::new(0, 0));
    let body = virtual_atoms_to_cst_tokens(&atoms);
    MacroDef::simple(arity.min(9), None, body)
}

fn convert_delim_to_macro_def(ch: char) -> MacroDef {
    let body: Vec<CstToken> = match ch {
        '\0' => Vec::new(),
        '{' => vec![CstToken::new(TokenKind::ControlChar, "\\@builtin@{")],
        '}' => vec![CstToken::new(TokenKind::ControlChar, "\\@builtin@}")],
        '\u{2016}' => vec![CstToken::new(TokenKind::ControlChar, "\\@builtin@|")],
        '\\' => vec![CstToken::new(
            TokenKind::ControlWord,
            "\\@builtin@backslash",
        )],
        other => {
            let mut buf = [0u8; 4];
            vec![CstToken::new(
                TokenKind::CharTok,
                other.encode_utf8(&mut buf),
            )]
        }
    };
    MacroDef::simple(0, None, body.into())
}

fn lookup_col_in_binding_env(env: &BindingEnv, c: char) -> Option<(u8, Arc<str>)> {
    let mut buf = [0u8; 4];
    let sym = env.lookup_symbol(c.encode_utf8(&mut buf))?;
    match env.peek_unrecorded(NamespaceId::COLUMN_SPEC, sym)? {
        BindingValue::ColumnSpec { arity, template } => Some((*arity, Arc::clone(template))),
        _ => None,
    }
}

fn lookup_col_in_captured(
    captured: &[(NamespaceId, Arc<str>, BindingValue)],
    c: char,
) -> Option<(u8, Arc<str>)> {
    let mut buf = [0u8; 4];
    let target = c.encode_utf8(&mut buf);
    captured.iter().rev().find_map(|(ns, name, val)| {
        if *ns == NamespaceId::COLUMN_SPEC
            && name.as_ref() == target
            && let BindingValue::ColumnSpec { arity, template } = val
        {
            Some((*arity, Arc::clone(template)))
        } else {
            None
        }
    })
}

/// Converts active macro, environment, color, column-type, and delimiter bindings in `BindingEnv`
/// into a [`MacroEnv`] snapshot for Stage-3 `compose_ref` & `equations::display`
/// (`Codex #4909274533`, `Codex #4922694313`).
pub(crate) fn snapshot_binding_env_to_macro_env(env: &BindingEnv) -> MacroEnv {
    let mut out = MacroEnv::new();
    let col_lookup = |c: char| lookup_col_in_binding_env(env, c);
    for (_, name, val) in env.iter_namespace_unrecorded(NamespaceId::CONTROL_SEQ) {
        insert_binding_into_macro_env(&mut out, NamespaceId::CONTROL_SEQ, &name, val, &col_lookup);
    }
    for (_, name, val) in env.iter_namespace_unrecorded(NamespaceId::DELIMITER) {
        insert_binding_into_macro_env(&mut out, NamespaceId::DELIMITER, &name, val, &col_lookup);
    }
    for (_, name, val) in env.iter_namespace_unrecorded(NamespaceId::COLUMN_SPEC) {
        insert_binding_into_macro_env(&mut out, NamespaceId::COLUMN_SPEC, &name, val, &col_lookup);
    }
    for (_, name, val) in env.iter_namespace_unrecorded(NamespaceId::ENVIRONMENT) {
        insert_binding_into_macro_env(&mut out, NamespaceId::ENVIRONMENT, &name, val, &col_lookup);
    }
    for (_, name, val) in env.iter_namespace_unrecorded(NamespaceId::COLOR) {
        insert_binding_into_macro_env(&mut out, NamespaceId::COLOR, &name, val, &col_lookup);
    }
    out
}

fn convert_user_env_to_legacy(edef: &UserEnvDef) -> LegacyUserEnvDef {
    let opt_default = edef.opt_default.as_deref().map(virtual_atoms_to_cst_tokens);
    let open_toks = macro_body_pieces_to_cst_tokens(&edef.begin_body);
    let close_toks = virtual_atoms_to_cst_tokens(&edef.end_body);
    LegacyUserEnvDef {
        num_params: edef.arity,
        opt_default,
        open_toks,
        close_toks,
        def_hash128: edef.witness_hash128,
    }
}

/// Recursion guard installed on sandboxed `Host` root frames inside [`probe_ref_fragment_reads_on_host`]
/// so self-referential tags (`\tag{\ref{self}}\label{self}\ref{self}`) never recurse infinitely.
#[derive(Clone, Copy, Debug, Default)]
struct InRefDepProbe(bool);

/// Evaluates the exact TeX text fragment that Stage-3 `compose_ref` (`lower_text_fragment`) will
/// compile inside a transactional sandbox on the single live [`Host`], so parameter substitution,
/// `\let` aliases, user environments, custom colors, custom column types, `\csname`, and package
/// autoloads are captured via the kernel's own [`CompactReadSet`] with zero secondary `Host`s
/// (`Claude #4921447940`, `Codex #4922694313`, `Codex #4923314360`).
async fn probe_ref_fragment_reads_on_host(
    host: &mut Host<'_, '_>,
    tag_slice: &str,
    fmt_slice: &str,
) -> (CompactReadSet, Option<(ErrorId, String, u32)>) {
    let trimmed = fmt_slice.trim();
    let primary_src = match trimmed {
        "" => format!(r"\text{{{tag_slice}}}"),
        r"\textbf" | r"\textit" | r"\emph" | r"\textsf" | r"\texttt" | r"\textrm" | r"\textup" => {
            format!(r"{trimmed}{{{tag_slice}}}")
        }
        other => {
            let is_user_macro = if let Some(cs) = other.strip_prefix('\\')
                && !cs.is_empty()
            {
                let sym = host.intern_symbol(cs);
                matches!(
                    host.probe_symbol(NamespaceId::CONTROL_SEQ, sym),
                    Some(BindingValue::ControlSeq(d)) if !d.is_undefined_tombstone
                )
            } else {
                false
            };
            if is_user_macro {
                format!(r"{other}{{\text{{{tag_slice}}}}}")
            } else {
                format!(r"\text{{{tag_slice}}}")
            }
        }
    };

    let setup = |sub_env: &mut BindingEnv| {
        sub_env.set_active_tag_form(None);
        sub_env.enable_package_unrecorded(PKG_TEXTMACROS);
        sub_env.enable_package_unrecorded(PKG_TEXT_BASE);
    };
    let (_items, mut reads, err) = host
        .eval_sandboxed_fragment(
            &primary_src,
            MathLevel::Inline,
            Some(InRefDepProbe(true)),
            setup,
        )
        .await;
    if err.is_some() && !trimmed.is_empty() {
        let fallback_src = format!(r"\text{{{tag_slice}}}");
        if fallback_src != primary_src {
            let (_items2, reads2, _err2) = host
                .eval_sandboxed_fragment(
                    &fallback_src,
                    MathLevel::Inline,
                    Some(InRefDepProbe(true)),
                    setup,
                )
                .await;
            reads.merge_sandbox_reads_from_child(&reads2, &ChunkEnvDelta::default());
        }
    }
    (reads, err)
}

#[inline]
const fn is_ref_snapshot_namespace(ns: NamespaceId) -> bool {
    matches!(
        ns,
        NamespaceId::CONTROL_SEQ
            | NamespaceId::ENVIRONMENT
            | NamespaceId::COLOR
            | NamespaceId::COLUMN_SPEC
            | NamespaceId::DELIMITER
    )
}

fn insert_binding_into_macro_env<F>(
    out: &mut MacroEnv,
    ns: NamespaceId,
    name: &str,
    val: &BindingValue,
    lookup_col: &F,
) where
    F: Fn(char) -> Option<(u8, Arc<str>)>,
{
    match (ns, val) {
        (NamespaceId::CONTROL_SEQ, BindingValue::ControlSeq(cs_def)) => {
            if let Some(mdef) = convert_user_cs_to_macro_def(cs_def) {
                out.define_macro(name.to_owned(), mdef);
            }
        }
        (NamespaceId::ENVIRONMENT, BindingValue::Environment(edef)) => {
            out.define_env(name.to_owned(), convert_user_env_to_legacy(edef));
        }
        (NamespaceId::COLOR, BindingValue::Color(cb)) => {
            out.define_color(name.to_owned(), cb.paint);
        }
        (NamespaceId::COLUMN_SPEC, BindingValue::ColumnSpec { arity, template }) => {
            out.define_macro(
                format!("@coltype@{name}"),
                convert_column_spec_to_macro_def(*arity, template, lookup_col),
            );
        }
        (NamespaceId::DELIMITER, BindingValue::Delimiter(Some(ch)))
            if out.lookup_macro(name).is_none() =>
        {
            out.define_macro(name.to_owned(), convert_delim_to_macro_def(*ch));
        }
        _ => {}
    }
}

fn is_binding_present_in_macro_env(
    base: &MacroEnv,
    ns: NamespaceId,
    name: &str,
    val: &BindingValue,
) -> bool {
    match (ns, val) {
        (NamespaceId::CONTROL_SEQ, BindingValue::ControlSeq(_))
        | (NamespaceId::DELIMITER, BindingValue::Delimiter(Some(_))) => {
            base.lookup_macro(name).is_some()
        }
        (NamespaceId::ENVIRONMENT, BindingValue::Environment(_)) => base.lookup_env(name).is_some(),
        (NamespaceId::COLOR, BindingValue::Color(_)) => base.lookup_color(name).is_some(),
        (NamespaceId::COLUMN_SPEC, BindingValue::ColumnSpec { .. }) => {
            base.lookup_macro(&format!("@coltype@{name}")).is_some()
        }
        _ => true,
    }
}

fn macro_env_from_captured_bindings(
    captured: &[(NamespaceId, Arc<str>, BindingValue)],
) -> MacroEnv {
    let mut out = MacroEnv::new();
    let col_lookup = |c: char| lookup_col_in_captured(captured, c);
    for (ns, name, val) in captured {
        insert_binding_into_macro_env(&mut out, *ns, name, val, &col_lookup);
    }
    out
}

fn fill_missing_from_captured_bindings(
    base: &MacroEnv,
    captured: &[(NamespaceId, Arc<str>, BindingValue)],
) -> Option<MacroEnv> {
    if !captured
        .iter()
        .any(|(ns, name, val)| !is_binding_present_in_macro_env(base, *ns, name, val))
    {
        return None;
    }
    let mut out = base.clone();
    let col_lookup = |c: char| lookup_col_in_captured(captured, c);
    for (ns, name, val) in captured {
        if !is_binding_present_in_macro_env(base, *ns, name, val) {
            insert_binding_into_macro_env(&mut out, *ns, name, val, &col_lookup);
        }
    }
    Some(out)
}

/// Captures the active macro, environment, color, column-type, and delimiter bindings referenced
/// by `tag_slice` at the `\tag` evaluation site (while any enclosing local `{...}` /
/// `\begingroup...\endgroup` / cell group is still open, matching LaTeX2e `ltxref.dtx`
/// `\protected@write` label-time semantics) and records fine-grained probes in `host`'s
/// `CompactReadSet` (`Claude #4922388710`, `Codex #4922694313`).
async fn capture_tag_bindings_recording_reads(
    host: &mut Host<'_, '_>,
    tag_slice: &str,
) -> CapturedTagBindings {
    if !tag_slice.contains('\\') || host.root_state::<InRefDepProbe>().is_some_and(|g| g.0) {
        return Arc::from([]);
    }
    let (reads, _) = probe_ref_fragment_reads_on_host(host, tag_slice, "").await;
    let mut captured = Vec::new();
    for (ns, name) in reads.iter_probes() {
        if !is_ref_snapshot_namespace(ns) {
            continue;
        }
        let sym = host.intern_symbol(name);
        if let Some(val) = host.probe_symbol(ns, sym) {
            captured.push((ns, Arc::from(name), val));
        }
    }
    captured.into()
}

/// Demand-driven $O(1)$ extraction of ONLY the macros, environments, colors, column types, and
/// delimiter aliases actually probed by the kernel when evaluating `(tag_slice, fmt_slice)`,
/// recording fine-grained symbol probes in the live `Host`'s `CompactReadSet`
/// (`Claude #4912511911`, `Codex #4921313414`, `Claude #4921447940`, `Codex #4922694313`).
async fn extract_referenced_macro_env_recording_reads(
    host: &mut Host<'_, '_>,
    tag_slice: &str,
    fmt_slice: &str,
) -> (MacroEnv, Option<(ErrorId, String, u32)>) {
    if (!tag_slice.contains('\\') && !fmt_slice.contains('\\'))
        || host.root_state::<InRefDepProbe>().is_some_and(|g| g.0)
    {
        return (MacroEnv::new(), None);
    }

    let trimmed = fmt_slice.trim();
    if let Some(cs) = trimmed.strip_prefix('\\')
        && !cs.is_empty()
        && !matches!(
            trimmed,
            r"\textbf" | r"\textit" | r"\emph" | r"\textsf" | r"\texttt" | r"\textrm" | r"\textup"
        )
    {
        let sym = host.intern_symbol(cs);
        let _ = host.probe_symbol(NamespaceId::CONTROL_SEQ, sym);
    }

    let (reads, err) = probe_ref_fragment_reads_on_host(host, tag_slice, fmt_slice).await;
    let mut probed = Vec::new();
    for (ns, name) in reads.iter_probes() {
        if !is_ref_snapshot_namespace(ns) {
            continue;
        }
        let sym = host.intern_symbol(name);
        if let Some(val) = host.probe_symbol(ns, sym) {
            probed.push((ns, Arc::from(name), val));
        }
    }
    let out = macro_env_from_captured_bindings(&probed);
    (out, err)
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

async fn tag_form_binding_to_spec_on_host(
    host: &mut Host<'_, '_>,
    tf: &TagFormBinding,
) -> TagFormSpec {
    let left = match &tf.open_item {
        Some(it) => it.clone(),
        None => parse_tag_delimiter_item_on_host(host, &tf.open).await,
    };
    let right = match &tf.close_item {
        Some(it) => it.clone(),
        None => parse_tag_delimiter_item_on_host(host, &tf.close).await,
    };
    TagFormSpec {
        left_source: tf.open.to_string(),
        left,
        right_source: tf.close.to_string(),
        right,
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
    h.write_u8(1);
    h.write_u128(open_item.node.ir_hash128);
    h.write_bytes(close.as_bytes());
    h.write_u8(0xFF);
    h.write_u8(1);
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
        open_item: Some(open_item),
        close: Arc::from(close),
        close_item: Some(close_item),
        inner_cmd: inner_cmd.map(Arc::from),
        def_id: None,
        witness_hash128: h.finish(),
    }
}

pub(crate) fn make_unparsed_tag_form_binding(
    sym: SymbolId,
    open: &str,
    close: &str,
    inner_cmd: Option<&str>,
) -> TagFormBinding {
    let mut h = ParseHasher128::new(0x5441_475F_464F_524D);
    h.write_bytes(open.as_bytes());
    h.write_u8(0xFF);
    h.write_u8(0);
    h.write_bytes(close.as_bytes());
    h.write_u8(0xFF);
    h.write_u8(0);
    if let Some(ic) = inner_cmd {
        h.write_u8(1);
        h.write_bytes(ic.as_bytes());
    } else {
        h.write_u8(0);
    }
    TagFormBinding {
        sym,
        open: Arc::from(open),
        open_item: None,
        close: Arc::from(close),
        close_item: None,
        inner_cmd: inner_cmd.map(Arc::from),
        def_id: None,
        witness_hash128: h.finish(),
    }
}

pub(crate) fn make_label_binding(
    sym: SymbolId,
    tag_text: &str,
    captured_bindings: CapturedTagBindings,
) -> LabelBinding {
    let mut h = ParseHasher128::new(0x4C41_4245_4C5F_4244);
    h.write_bytes(tag_text.as_bytes());
    h.write_u8(0xFF);
    h.write_u32(captured_bindings.len() as u32);
    for (ns, name, val) in captured_bindings.iter() {
        h.write_u8(ns.0);
        h.write_bytes(name.as_bytes());
        h.write_u8(0xFE);
        h.write_u128(val.witness_hash128());
    }
    LabelBinding {
        sym,
        tag_text: Arc::from(tag_text),
        captured_bindings,
        def_id: None,
        witness_hash128: h.finish(),
    }
}

pub(crate) async fn resolve_active_tag_form_spec_recording_reads(
    host: &mut Host<'_, '_>,
) -> TaggingSpec {
    let opts = host.config_options().clone();
    let tagformat_active = host.is_pkg_active(PKG_TAGFORMAT);
    let side_left = match opts.get("tagSide").and_then(OptValue::as_str) {
        Some("left") => Some(true),
        Some("right") => Some(false),
        _ => None,
    };
    let number_template = if tagformat_active {
        opts.get("tagformat")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get("number"))
            .and_then(OptValue::as_str)
            .filter(|&s| s != "{n}")
            .map(str::to_owned)
    } else {
        None
    };

    let form = if let Some(active_sym) = host.active_tag_form()
        && let Some(BindingValue::TagForm(tf)) =
            host.probe_symbol(NamespaceId::TAG_FORM, active_sym)
    {
        tag_form_binding_to_spec_on_host(host, &tf).await
    } else if tagformat_active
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
            left: parse_tag_delimiter_item_on_host(host, l).await,
            right_source: r.to_owned(),
            right: parse_tag_delimiter_item_on_host(host, r).await,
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

async fn resolve_active_eqref_form(host: &mut Host<'_, '_>, span: RelSpan) -> TagFormSpec {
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
        return TagFormSpec {
            left_source: l.to_owned(),
            left: parse_tag_delimiter_item_on_host(host, l).await,
            right_source: r.to_owned(),
            right: parse_tag_delimiter_item_on_host(host, r).await,
            format: String::new(),
        };
    }
    if let Some(active_sym) = host.active_tag_form()
        && let Some(BindingValue::TagForm(tf)) = host
            .resolve_symbol(NamespaceId::TAG_FORM, active_sym, span)
            .value
    {
        return tag_form_binding_to_spec_on_host(host, &tf).await;
    }
    resolve_active_tag_form_spec_recording_reads(host)
        .await
        .form
}

/// Registers a label definition in `BindingEnv` (`NamespaceId::LABEL`), checking `ignoreDuplicateLabels`.
pub(crate) fn register_equation_label(
    host: &mut Host<'_, '_>,
    label_name: &str,
    tag_text: &str,
    captured_bindings: CapturedTagBindings,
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
    if tag_text.contains('\\') || !captured_bindings.is_empty() {
        host.root_state_mut::<RootEquationState>()
            .has_macro_bearing_label = true;
    }
    let lb = make_label_binding(sym, tag_text, captured_bindings);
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

fn update_existing_label_tag_text(
    host: &mut Host<'_, '_>,
    label_name: &str,
    tag_text: &str,
    captured_bindings: CapturedTagBindings,
    span: RelSpan,
) {
    if tag_text.contains('\\') || !captured_bindings.is_empty() {
        host.root_state_mut::<RootEquationState>()
            .has_macro_bearing_label = true;
    }
    let sym = host.intern_symbol(label_name);
    let lb = make_label_binding(sym, tag_text, captured_bindings);
    host.define_symbol(BindingDecl {
        namespace: NamespaceId::LABEL,
        symbol: sym,
        value: BindingValue::Label(Arc::new(lb)),
        name_span: span,
        decl_span: span,
        is_global: true,
        preview: Arc::from(format!("\\label{{{label_name}}}")),
    });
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

    let grid_row_info = if in_grid_row {
        host.row_state_mut::<ActiveRowTagState>().map(|r| {
            let captured = if r.spec.explicit_tag.is_some() {
                Arc::clone(&r.explicit_tag_bindings)
            } else {
                Arc::from([])
            };
            (
                r.spec.label.is_some(),
                r.spec.explicit_tag.as_ref().map(|(t, _, _)| t.clone()),
                captured,
            )
        })
    } else {
        None
    };

    if let Some((already, explicit_txt, captured)) = grid_row_info {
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
            let tag_str = explicit_txt.as_deref().unwrap_or("1");
            if !register_equation_label(host, &lbl_trimmed, tag_str, captured, tot_sp) {
                host.close_node(marker, None);
                return None;
            }
            if let Some(row_st) = host.row_state_mut::<ActiveRowTagState>() {
                row_st.spec.label = Some(lbl_trimmed);
                row_st.label_span = Some(tot_sp);
            }
        }
    } else if !lbl_trimmed.is_empty() {
        let (already, explicit_txt, captured) =
            host.root_state::<RootEquationState>()
                .map_or((false, None, Arc::from([])), |st| {
                    let cap = if st.root_tag.explicit_tag.is_some() {
                        Arc::clone(&st.root_tag_bindings)
                    } else {
                        Arc::from([])
                    };
                    (
                        st.root_tag.label.is_some(),
                        st.root_tag.explicit_tag.as_ref().map(|(t, _, _)| t.clone()),
                        cap,
                    )
                });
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
        let tag_str = explicit_txt.as_deref().unwrap_or("1");
        if !register_equation_label(host, &lbl_trimmed, tag_str, captured, tot_sp) {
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
    let is_eqref = matches!(site.elem_id, ID_EQREF | ElementId(811));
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
    let lbl_lookup = host.resolve_symbol(NamespaceId::LABEL, sym, lbl_sp);
    let eq_form = if is_eqref {
        Some(Box::new(resolve_active_eqref_form(host, tot_sp).await))
    } else {
        None
    };
    let fmt_owned = eq_form
        .as_ref()
        .map_or_else(String::new, |f| f.format.clone());

    let (env_snapshot, fallback_err) = match lbl_lookup.value {
        Some(BindingValue::Label(lb)) => {
            if !fmt_owned.trim().is_empty() {
                let (mut env_out, err) =
                    extract_referenced_macro_env_recording_reads(host, "", &fmt_owned).await;
                let col_lookup = |c: char| lookup_col_in_captured(&lb.captured_bindings, c);
                for (ns, name, val) in lb.captured_bindings.iter() {
                    insert_binding_into_macro_env(&mut env_out, *ns, name, val, &col_lookup);
                }
                (env_out, err)
            } else {
                (
                    macro_env_from_captured_bindings(&lb.captured_bindings),
                    None,
                )
            }
        }
        _ => {
            let host_tag = host
                .config_options()
                .get("hostLabels")
                .and_then(OptValue::as_map)
                .and_then(|m| m.get(lbl_raw.as_str()))
                .and_then(OptValue::as_str)
                .map(str::to_owned);
            if let Some(host_tag_str) = host_tag {
                extract_referenced_macro_env_recording_reads(host, &host_tag_str, &fmt_owned).await
            } else if !fmt_owned.trim().is_empty() {
                extract_referenced_macro_env_recording_reads(host, "", &fmt_owned).await
            } else {
                (MacroEnv::new(), None)
            }
        }
    };

    if let Some((err_id, err_msg, _)) = fallback_err {
        host.emit_recovery_notice(
            err_id,
            NoticeLevel::Warn,
            format!("Referenced tag fallback to literal text: {err_msg}"),
            tot_sp,
            &[],
        );
    }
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
    let captured = capture_tag_bindings_recording_reads(host, &tag_plain).await;

    let in_grid_row = host
        .enclosing_group_state::<EquationNestGuard>()
        .is_some_and(|g| g.owns_row_tags);

    if in_grid_row
        && host
            .row_state::<ActiveRowTagState>()
            .is_some_and(|r| r.spec.explicit_tag.is_some())
    {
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

    if in_grid_row && let Some(row_st) = host.row_state_mut::<ActiveRowTagState>() {
        let existing_lbl = row_st
            .spec
            .label
            .clone()
            .map(|l| (l, row_st.label_span.unwrap_or(tot_sp)));
        row_st.spec.explicit_tag = Some((tag_plain.clone(), tag_item, starred));
        row_st.spec.no_tag = false;
        row_st.explicit_tag_bindings = Arc::clone(&captured);
        if let Some((lbl, lbl_span)) = existing_lbl {
            update_existing_label_tag_text(host, &lbl, &tag_plain, captured, lbl_span);
        }
    } else {
        let (dup, existing_lbl) =
            host.root_state::<RootEquationState>()
                .map_or((false, None), |st| {
                    (
                        st.root_tag.explicit_tag.is_some(),
                        st.root_tag
                            .label
                            .clone()
                            .map(|l| (l, st.root_label_span.unwrap_or(tot_sp))),
                    )
                });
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
        {
            let root_st = host.root_state_mut::<RootEquationState>();
            root_st.root_tag.explicit_tag = Some((tag_plain.clone(), tag_item, starred));
            root_st.root_tag.no_tag = false;
            root_st.root_tag_bindings = Arc::clone(&captured);
        }
        if let Some((lbl, lbl_span)) = existing_lbl {
            update_existing_label_tag_text(host, &lbl, &tag_plain, captured, lbl_span);
        }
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
        row_st.spec.explicit_tag = None;
        row_st.spec.no_tag = true;
        row_st.explicit_tag_bindings = Arc::from([]);
    } else {
        let root_st = host.root_state_mut::<RootEquationState>();
        root_st.root_tag.explicit_tag = None;
        root_st.root_tag.no_tag = true;
        root_st.root_tag_bindings = Arc::from([]);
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
    if form_name == "default" && host.active_tag_form().is_none() {
        host.set_active_tag_form(Some(sym));
    }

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
// 5. Unified Root `LoweredProgram` Finalizer (`GrammarHooks::finalize_root_program`)
// ============================================================================

fn patch_forward_ref_item(env: &BindingEnv, item: &SemanticItem) -> Option<SemanticItem> {
    patch_forward_ref_node(env, &item.node).map(|node| SemanticItem {
        rel_src_start: item.rel_src_start,
        src_len: item.src_len,
        node,
    })
}

fn patch_forward_ref_slice(env: &BindingEnv, items: &[SemanticItem]) -> Option<Vec<SemanticItem>> {
    let mut out: Option<Vec<SemanticItem>> = None;
    for (i, it) in items.iter().enumerate() {
        if let Some(patched) = patch_forward_ref_item(env, it) {
            let buf = out.get_or_insert_with(|| items[..i].to_vec());
            buf.push(patched);
        } else if let Some(buf) = &mut out {
            buf.push(it.clone());
        }
    }
    out
}

fn patch_forward_ref_tag_form(env: &BindingEnv, tf: &TagFormSpec) -> Option<Box<TagFormSpec>> {
    let pl = patch_forward_ref_item(env, &tf.left);
    let pr = patch_forward_ref_item(env, &tf.right);
    if pl.is_none() && pr.is_none() {
        return None;
    }
    Some(Box::new(TagFormSpec {
        left_source: tf.left_source.clone(),
        left: pl.unwrap_or_else(|| tf.left.clone()),
        right_source: tf.right_source.clone(),
        right: pr.unwrap_or_else(|| tf.right.clone()),
        format: tf.format.clone(),
    }))
}

fn patch_forward_ref_row_tags(env: &BindingEnv, tags: &mut [RowTagSpec]) {
    for t in tags.iter_mut() {
        if let Some((_, ref mut tag_it, _)) = t.explicit_tag
            && let Some(patched) = patch_forward_ref_item(env, tag_it)
        {
            *tag_it = patched;
        }
    }
}

fn patch_forward_ref_table(env: &BindingEnv, spec: &TableSpec) -> Option<Box<TableSpec>> {
    let mut changed = false;
    let mut new_rows = Vec::with_capacity(spec.rows.len());
    for row in spec.rows.iter() {
        if let Some(new_cells) = patch_forward_ref_slice(env, &row.cells) {
            changed = true;
            let mut r = row.clone();
            r.cells = new_cells.into();
            new_rows.push(r);
        } else {
            new_rows.push(row.clone());
        }
    }
    let new_sides = if let Some(sides) = &spec.sides {
        let s0 = patch_forward_ref_item(env, &sides[0]);
        let s1 = patch_forward_ref_item(env, &sides[1]);
        if s0.is_some() || s1.is_some() {
            changed = true;
            Some(Box::new([
                s0.unwrap_or_else(|| sides[0].clone()),
                s1.unwrap_or_else(|| sides[1].clone()),
            ]))
        } else {
            None
        }
    } else {
        None
    };
    let new_slots = if let Some(slots) = &spec.array_slots {
        let mut slot_out: Option<Vec<TableSlot>> = None;
        for (i, slot) in slots.iter().enumerate() {
            let patched_slot = match slot {
                TableSlot::ExtraCol {
                    min_user_cols,
                    item: Some(sep_it),
                    left_pad_em,
                    right_pad_em,
                } => patch_forward_ref_item(env, sep_it).map(|it| TableSlot::ExtraCol {
                    min_user_cols: *min_user_cols,
                    item: Some(it),
                    left_pad_em: *left_pad_em,
                    right_pad_em: *right_pad_em,
                }),
                _ => None,
            };
            if let Some(ps) = patched_slot {
                changed = true;
                let buf = slot_out.get_or_insert_with(|| slots[..i].to_vec());
                buf.push(ps);
            } else if let Some(buf) = &mut slot_out {
                buf.push(slot.clone());
            }
        }
        slot_out.map(Arc::<[TableSlot]>::from)
    } else {
        None
    };
    if !changed {
        return None;
    }
    let mut new_spec = spec.clone();
    new_spec.rows = new_rows.into();
    if let Some(sides) = new_sides {
        new_spec.sides = Some(sides);
    }
    if let Some(slots) = new_slots {
        new_spec.array_slots = Some(slots);
    }
    Some(Box::new(new_spec))
}

/// Exhaustive, compiler-enforced (zero `_ =>` wildcard) forward-reference macro patcher across
/// every `SemanticKind` variant (`Codex #4915096262`, `Claude #4915281240`, `Claude #4922388710`).
fn patch_forward_ref_node(env: &BindingEnv, node: &Arc<SemanticNode>) -> Option<Arc<SemanticNode>> {
    match &node.kind {
        SemanticKind::Ref {
            label,
            eq_form,
            env_snapshot,
        } => {
            let patched_form = eq_form
                .as_deref()
                .and_then(|tf| patch_forward_ref_tag_form(env, tf));
            let patched_env = if let Some(sym) = env.lookup_symbol(label)
                && let Some(BindingValue::Label(lb)) = env.peek_unrecorded(NamespaceId::LABEL, sym)
                && !lb.captured_bindings.is_empty()
            {
                fill_missing_from_captured_bindings(env_snapshot, &lb.captured_bindings)
            } else {
                None
            };
            if patched_form.is_none() && patched_env.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Ref {
                    label: label.clone(),
                    eq_form: patched_form.or_else(|| eq_form.clone()),
                    env_snapshot: patched_env.unwrap_or_else(|| env_snapshot.clone()),
                },
            )))
        }
        SemanticKind::Row {
            items,
            is_brace_scope,
            edit_zone,
        } => patch_forward_ref_slice(env, items).map(|new_items| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Row {
                    items: new_items.into(),
                    is_brace_scope: *is_brace_scope,
                    edit_zone: *edit_zone,
                },
            ))
        }),
        SemanticKind::OpAtom {
            large_ch,
            small_ch,
            label,
            body,
            limits,
        } => body
            .as_ref()
            .and_then(|b| patch_forward_ref_item(env, b))
            .map(|b| {
                Arc::new(SemanticNode::new(
                    node.src_len,
                    SemanticKind::OpAtom {
                        large_ch: *large_ch,
                        small_ch: *small_ch,
                        label: label.clone(),
                        body: Some(b),
                        limits: *limits,
                    },
                ))
            }),
        SemanticKind::Scripts {
            base,
            sup,
            sub,
            is_prescript,
        } => {
            let pb = patch_forward_ref_item(env, base);
            let psup = sup.as_ref().and_then(|s| patch_forward_ref_item(env, s));
            let psub = sub.as_ref().and_then(|s| patch_forward_ref_item(env, s));
            if pb.is_none() && psup.is_none() && psub.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Scripts {
                    base: pb.unwrap_or_else(|| base.clone()),
                    sup: psup.or_else(|| sup.clone()),
                    sub: psub.or_else(|| sub.clone()),
                    is_prescript: *is_prescript,
                },
            )))
        }
        SemanticKind::SideSet {
            left_sup,
            left_sub,
            right_sup,
            right_sub,
            op,
        } => {
            let lsp = left_sup
                .as_ref()
                .and_then(|s| patch_forward_ref_item(env, s));
            let lsb = left_sub
                .as_ref()
                .and_then(|s| patch_forward_ref_item(env, s));
            let rsp = right_sup
                .as_ref()
                .and_then(|s| patch_forward_ref_item(env, s));
            let rsb = right_sub
                .as_ref()
                .and_then(|s| patch_forward_ref_item(env, s));
            let pop = patch_forward_ref_item(env, op);
            if lsp.is_none() && lsb.is_none() && rsp.is_none() && rsb.is_none() && pop.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::SideSet {
                    left_sup: lsp.or_else(|| left_sup.clone()),
                    left_sub: lsb.or_else(|| left_sub.clone()),
                    right_sup: rsp.or_else(|| right_sup.clone()),
                    right_sub: rsb.or_else(|| right_sub.clone()),
                    op: pop.unwrap_or_else(|| op.clone()),
                },
            )))
        }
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
        } => {
            let pn = patch_forward_ref_item(env, num);
            let pd = patch_forward_ref_item(env, den);
            if pn.is_none() && pd.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Frac {
                    num: pn.unwrap_or_else(|| num.clone()),
                    den: pd.unwrap_or_else(|| den.clone()),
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
            )))
        }
        SemanticKind::Radical { deg, body } => {
            let pd = deg.as_ref().and_then(|d| patch_forward_ref_item(env, d));
            let pb = patch_forward_ref_item(env, body);
            if pd.is_none() && pb.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Radical {
                    deg: pd.or_else(|| deg.clone()),
                    body: pb.unwrap_or_else(|| body.clone()),
                },
            )))
        }
        SemanticKind::DelimGroup {
            open_delim,
            open_span,
            segments,
            middles,
            close_delim,
            close_span,
        } => patch_forward_ref_slice(env, segments).map(|new_segs| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::DelimGroup {
                    open_delim: *open_delim,
                    open_span: *open_span,
                    segments: new_segs.into(),
                    middles: middles.clone(),
                    close_delim: *close_delim,
                    close_span: *close_span,
                },
            ))
        }),
        SemanticKind::Accent {
            accent_ch,
            wide,
            body,
        } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Accent {
                    accent_ch: *accent_ch,
                    wide: *wide,
                    body: b,
                },
            ))
        }),
        SemanticKind::BarLine { over, body } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::BarLine {
                    over: *over,
                    body: b,
                },
            ))
        }),
        SemanticKind::HorizBrace {
            ch,
            over,
            is_square_bracket,
            limits,
            rule_thickness,
            arm_len,
            body,
        } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::HorizBrace {
                    ch: *ch,
                    over: *over,
                    is_square_bracket: *is_square_bracket,
                    limits: *limits,
                    rule_thickness: *rule_thickness,
                    arm_len: *arm_len,
                    body: b,
                },
            ))
        }),
        SemanticKind::Stack {
            base,
            over,
            under,
            class,
        } => {
            let pb = patch_forward_ref_item(env, base);
            let po = over.as_ref().and_then(|o| patch_forward_ref_item(env, o));
            let pu = under.as_ref().and_then(|u| patch_forward_ref_item(env, u));
            if pb.is_none() && po.is_none() && pu.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Stack {
                    base: pb.unwrap_or_else(|| base.clone()),
                    over: po.or_else(|| over.clone()),
                    under: pu.or_else(|| under.clone()),
                    class: *class,
                },
            )))
        }
        SemanticKind::ExtArrow {
            arrow_ch,
            over,
            under,
            min_width_em,
            custom_kerns_mu,
        } => {
            let po = over.as_ref().and_then(|o| patch_forward_ref_item(env, o));
            let pu = under.as_ref().and_then(|u| patch_forward_ref_item(env, u));
            if po.is_none() && pu.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::ExtArrow {
                    arrow_ch: *arrow_ch,
                    over: po.or_else(|| over.clone()),
                    under: pu.or_else(|| under.clone()),
                    min_width_em: *min_width_em,
                    custom_kerns_mu: *custom_kerns_mu,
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
        } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Boxed {
                    body: b,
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
            ))
        }),
        SemanticKind::Phantom {
            body,
            keep_w,
            keep_v,
        } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Phantom {
                    body: b,
                    keep_w: *keep_w,
                    keep_v: *keep_v,
                },
            ))
        }),
        SemanticKind::Smash {
            body,
            zero_ascent,
            zero_descent,
        } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Smash {
                    body: b,
                    zero_ascent: *zero_ascent,
                    zero_descent: *zero_descent,
                },
            ))
        }),
        SemanticKind::Lap { align, body } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Lap {
                    align: *align,
                    body: b,
                },
            ))
        }),
        SemanticKind::Shift { du, dv, body } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Shift {
                    du: *du,
                    dv: *dv,
                    body: b,
                },
            ))
        }),
        SemanticKind::VBox {
            body,
            anchor,
            width,
            is_text_par,
        } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::VBox {
                    body: b,
                    anchor: *anchor,
                    width: *width,
                    is_text_par: *is_text_par,
                },
            ))
        }),
        SemanticKind::Strike {
            dir_mask,
            body,
            tip,
            stroke_thickness,
            stroke_ink,
            surface,
            padding,
            class,
        } => {
            let pb = patch_forward_ref_item(env, body);
            let pt = tip.as_ref().and_then(|t| patch_forward_ref_item(env, t));
            if pb.is_none() && pt.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Strike {
                    dir_mask: *dir_mask,
                    body: pb.unwrap_or_else(|| body.clone()),
                    tip: pt.or_else(|| tip.clone()),
                    stroke_thickness: *stroke_thickness,
                    stroke_ink: *stroke_ink,
                    surface: *surface,
                    padding: *padding,
                    class: *class,
                },
            )))
        }
        SemanticKind::ClassOverride { class, body } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::ClassOverride {
                    class: *class,
                    body: b,
                },
            ))
        }),
        SemanticKind::MathChoice { choices } => {
            let c0 = patch_forward_ref_item(env, &choices[0]);
            let c1 = patch_forward_ref_item(env, &choices[1]);
            let c2 = patch_forward_ref_item(env, &choices[2]);
            let c3 = patch_forward_ref_item(env, &choices[3]);
            if c0.is_none() && c1.is_none() && c2.is_none() && c3.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::MathChoice {
                    choices: Box::new([
                        c0.unwrap_or_else(|| choices[0].clone()),
                        c1.unwrap_or_else(|| choices[1].clone()),
                        c2.unwrap_or_else(|| choices[2].clone()),
                        c3.unwrap_or_else(|| choices[3].clone()),
                    ]),
                },
            )))
        }
        SemanticKind::CenterOver { base, over, class } => {
            let pb = patch_forward_ref_item(env, base);
            let po = patch_forward_ref_item(env, over);
            if pb.is_none() && po.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::CenterOver {
                    base: pb.unwrap_or_else(|| base.clone()),
                    over: po.unwrap_or_else(|| over.clone()),
                    class: *class,
                },
            )))
        }
        SemanticKind::Table(spec) => patch_forward_ref_table(env, spec).map(|new_spec| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Table(new_spec),
            ))
        }),
        SemanticKind::Discretionary(body) => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Discretionary(b),
            ))
        }),
        SemanticKind::IndentAlign {
            body,
            aligns,
            shifts,
        } => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::IndentAlign {
                    body: b,
                    aligns: *aligns,
                    shifts: *shifts,
                },
            ))
        }),
        SemanticKind::ProofTree { proofs } => patch_forward_ref_slice(env, proofs).map(|ps| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::ProofTree { proofs: ps.into() },
            ))
        }),
        SemanticKind::Inference(inf) => {
            let pp = patch_forward_ref_slice(env, &inf.premises);
            let pc = patch_forward_ref_item(env, &inf.conclusion);
            let pl = inf
                .left
                .as_ref()
                .and_then(|l| patch_forward_ref_item(env, l));
            let pr = inf
                .right
                .as_ref()
                .and_then(|r| patch_forward_ref_item(env, r));
            if pp.is_none() && pc.is_none() && pl.is_none() && pr.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Inference(Box::new(InferenceSpec {
                    premises: pp.map_or_else(|| inf.premises.clone(), Arc::from),
                    conclusion: pc.unwrap_or_else(|| inf.conclusion.clone()),
                    left: pl.or_else(|| inf.left.clone()),
                    right: pr.or_else(|| inf.right.clone()),
                    line: inf.line,
                    root_at_top: inf.root_at_top,
                })),
            )))
        }
        SemanticKind::Sequent { parts } => {
            let p0 = patch_forward_ref_item(env, &parts[0]);
            let p1 = patch_forward_ref_item(env, &parts[1]);
            let p2 = patch_forward_ref_item(env, &parts[2]);
            if p0.is_none() && p1.is_none() && p2.is_none() {
                return None;
            }
            Some(Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Sequent {
                    parts: Box::new([
                        p0.unwrap_or_else(|| parts[0].clone()),
                        p1.unwrap_or_else(|| parts[1].clone()),
                        p2.unwrap_or_else(|| parts[2].clone()),
                    ]),
                },
            )))
        }
        SemanticKind::HalfPhantom(body) => patch_forward_ref_item(env, body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::HalfPhantom(b),
            ))
        }),
        SemanticKind::Enclose(enc) => patch_forward_ref_item(env, &enc.body).map(|b| {
            Arc::new(SemanticNode::new(
                node.src_len,
                SemanticKind::Enclose(Box::new(EncloseSpec {
                    notations: enc.notations.clone(),
                    body: b,
                    padding: enc.padding,
                    thickness: enc.thickness,
                    arrowhead: enc.arrowhead,
                    stroke_ink: enc.stroke_ink,
                    surface: enc.surface,
                    class: enc.class,
                })),
            ))
        }),
        SemanticKind::Sym { .. }
        | SemanticKind::FixedDelim { .. }
        | SemanticKind::StyleChange { .. }
        | SemanticKind::Kern(_)
        | SemanticKind::Rule { .. }
        | SemanticKind::XMathStrut { .. }
        | SemanticKind::LineBreak
        | SemanticKind::WordSpace { .. }
        | SemanticKind::Penalty(_)
        | SemanticKind::DotsFor { .. }
        | SemanticKind::DisplayDelimiter { .. }
        | SemanticKind::Placeholder
        | SemanticKind::Malformed { .. } => None,
    }
}

/// Single unified root `LoweredProgram` finalizer invoked across cold parses,
/// incremental root-window splices, and full root re-walks (`Claude #4912511893`).
pub(crate) async fn finalize_tex_root_program(
    host: &mut Host<'_, '_>,
    root_byte_len: u32,
    root_items: &[SemanticItem],
) -> LoweredProgram {
    let mut tagging = resolve_active_tag_form_spec_recording_reads(host).await;
    let is_disp = host.entry_math_level() == MathLevel::Disp;
    let auto_all =
        is_disp && host.config_options().get("tags").and_then(OptValue::as_str) == Some("all");

    let Some(mut root_eq_st) = host.root_state::<RootEquationState>().cloned() else {
        let root = (host.registry().hooks.wrap_root_row)(root_byte_len, root_items.to_vec());
        return LoweredProgram {
            root,
            equation: None,
            tagging,
            consumes_eq_counter: auto_all,
        };
    };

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

    let build_root_node = |host_ref: &Host<'_, '_>,
                           items: &[SemanticItem],
                           has_macro_lbl: bool|
     -> Arc<SemanticNode> {
        let final_vec = if has_macro_lbl {
            patch_forward_ref_slice(host_ref.env_ref(), items).unwrap_or_else(|| items.to_vec())
        } else {
            items.to_vec()
        };
        (host_ref.registry().hooks.wrap_root_row)(root_byte_len, final_vec)
    };

    // 2. If a top-level equation environment (`align`, `equation`, `gather`, `multline`, `eqnarray`, ...) ran:
    if let Some(mut eq_spec) = root_eq_st.top_equation.take() {
        let need_fwd_patch = root_eq_st.has_macro_bearing_label;
        if need_fwd_patch {
            let env_ref = host.env_ref();
            if let Some(ref tbl) = eq_spec.table
                && let Some(patched_tbl) = patch_forward_ref_table(env_ref, tbl)
            {
                eq_spec.table = Some(patched_tbl);
            }
            patch_forward_ref_row_tags(env_ref, &mut eq_spec.tags);
            for tf in eq_spec.tag_forms.iter_mut() {
                if let Some(patched_tf) = patch_forward_ref_tag_form(env_ref, tf) {
                    *tf = *patched_tf;
                }
            }
            if let Some(patched_tf) = patch_forward_ref_tag_form(env_ref, &tagging.form) {
                tagging.form = *patched_tf;
            }
        }
        let consumes_eq_counter =
            eq_spec.numbered || (auto_all && eq_spec.kind == EquationKindSpec::Display);
        let root = build_root_node(host, root_items, need_fwd_patch);
        return LoweredProgram {
            root,
            equation: Some(eq_spec),
            tagging,
            consumes_eq_counter,
        };
    }

    // 3. Bare display formula with `\tag`, `\notag`, `\label`, or `\raisetag` (`semantic/lower.rs:356-374`):
    let mut rt = root_eq_st.root_tag;

    if let Some(ref lbl) = rt.label
        && let Some((ref explicit_txt, _, _)) = rt.explicit_tag
    {
        if explicit_txt.contains('\\') || !root_eq_st.root_tag_bindings.is_empty() {
            root_eq_st.has_macro_bearing_label = true;
        }
        let sp = root_eq_st
            .root_label_span
            .unwrap_or(RelSpan::new(0, root_byte_len));
        update_existing_label_tag_text(
            host,
            lbl,
            explicit_txt,
            Arc::clone(&root_eq_st.root_tag_bindings),
            sp,
        );
    }
    let need_fwd_patch = root_eq_st.has_macro_bearing_label;
    if need_fwd_patch {
        let env_ref = host.env_ref();
        patch_forward_ref_row_tags(env_ref, std::slice::from_mut(&mut rt));
        if let Some(patched_tf) = patch_forward_ref_tag_form(env_ref, &tagging.form) {
            tagging.form = *patched_tf;
        }
    }

    let consumes_eq_counter = auto_all && !rt.no_tag && rt.explicit_tag.is_none();
    let equation = if is_disp
        && (rt.explicit_tag.is_some() || rt.no_tag || rt.raise.is_some() || rt.label.is_some())
    {
        Some(EquationEnvSpec {
            kind: EquationKindSpec::Display,
            numbered: false,
            sub_numbered: root_eq_st.in_subequations,
            tags_left: false,
            spacing: PairSpacingSpec::Natural,
            table: None,
            tags: vec![rt],
            tag_forms: vec![tagging.form.clone()],
            shoves: Vec::new(),
        })
    } else {
        None
    };

    let root = build_root_node(host, root_items, need_fwd_patch);
    LoweredProgram {
        root,
        equation,
        tagging,
        consumes_eq_counter,
    }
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
