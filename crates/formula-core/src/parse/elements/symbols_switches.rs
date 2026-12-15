//! Stateless TeX / `amsmath` / font-package symbol, operator, style/size/font switch,
//! math-alphabet, spacing, box-shift, rule, `\mmlToken`, `\not`, `\dots`, `\operatorname`,
//! `\bmod`/`\pmod`/`\mod`/`\pod`, `\mathchoice`, `\pmb`, and `color`/`colorv2` syntax elements
//! (`docs/parse-lsp-architecture.md` §2.5, §3.1, §7.2).

use std::sync::Arc;

use crate::ir::{EmUnit, ONE_EM, PaintToken, em_from_f32, em_mul, em_ratio};
use crate::options::OptValue;
use crate::parse::element::{
    BarrierMask, ElementAlgebra, ElementDispatch, ElementDoc, ElementId, ElementLspHooks,
    ElementRole, ElementSpec, LexMode, ModeMask, PkgId, RoleTag, SemTokClass, SlotKind, SlotSpec,
    StyleMutation, TriggerPattern, TriggerSite, stacked_element,
};
use crate::parse::host::{Host, HostSpliceFrame, StopCond};
use crate::parse::notice::{ErrorId, RelSpan};
use crate::parse::symbol::NamespaceId;
use crate::parse::{BindingValue, LexAtomKind, VirtualAtom, tokenize_virtual_atoms};
use crate::semantic::font_pkgs;
use crate::semantic::{
    ColPlacement, DimUnit, FontChoice, MathLevel, SemAtomClass, SemDim, SemLimits, SemanticItem,
    SemanticKind, SemanticNode, VertAnchor,
};
use crate::symbol_table::{LARGE_OPERATORS, OPERATOR_NAMES, SYMBOLS};
use crate::symbols::{
    AtomClass, Kind as SymKind, Limits, classify_char, large_operator, negated, styled,
    symbol_command,
};
use crate::variants::Variant;

use super::{
    PKG_AMS, PKG_BASE, PKG_BBM, PKG_BBOLDX, PKG_BOLDSYMBOL, PKG_COLOR, PKG_COLORV2, PKG_DSFONT,
    PKG_FONTSIZEV3, PKG_GENSYMB, PKG_UPGREEK, SLOT_ARG_0, SLOT_ARG_1, SLOT_ARG_2, SLOT_OPT_0,
    boxes, color_to_paint_token, defs, eat_optional_star, expand_leading_macros_for_arg, fractions,
    grids, groups, modifiers, parse_tex_dimen_str, radicals_accents, read_braced_dimen_checked,
    read_dimen_checked, read_raw_arg_text_checked, read_raw_opt_bracket_checked, refs_tags,
    resolve_color_spec_checked, skip_optional_glue_spec, text,
};

// ============================================================================
// 1. Helpers & Common AST Builders
// ============================================================================

#[inline]
const fn conv_atom_class(ac: AtomClass) -> SemAtomClass {
    match ac {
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

#[inline]
const fn conv_limits(lims: Limits) -> SemLimits {
    match lims {
        Limits::Display => SemLimits::AutoDisp,
        Limits::Always => SemLimits::AboveBelow,
        Limits::Never => SemLimits::Side,
    }
}

#[inline]
const fn const_str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut i = 0usize;
    while i < ab.len() {
        if ab[i] != bb[i] {
            return false;
        }
        i += 1;
    }
    true
}

#[inline]
const fn const_str_cmp(a: &str, b: &str) -> i8 {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let min_len = if ab.len() < bb.len() {
        ab.len()
    } else {
        bb.len()
    };
    let mut i = 0usize;
    while i < min_len {
        if ab[i] < bb[i] {
            return -1;
        }
        if ab[i] > bb[i] {
            return 1;
        }
        i += 1;
    }
    if ab.len() < bb.len() {
        -1
    } else if ab.len() > bb.len() {
        1
    } else {
        0
    }
}

#[inline]
const fn const_in_sorted_list(list: &[&str], target: &str) -> bool {
    let mut lo = 0usize;
    let mut hi = list.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        match const_str_cmp(list[mid], target) {
            0 => return true,
            -1 => lo = mid + 1,
            _ => hi = mid,
        }
    }
    false
}

#[inline]
fn rebind_child(mut item: SemanticItem, parent_start: u32) -> SemanticItem {
    item.rel_src_start = item.rel_src_start.saturating_sub(parent_start);
    item
}

fn make_sym_item(
    host: &Host<'_, '_>,
    ch: char,
    class: SemAtomClass,
    sym_kind: SymKind,
    span: RelSpan,
) -> SemanticItem {
    (host.registry().hooks.build_styled_symbol)(ch, class, sym_kind, host.active_style(), span)
}

fn infer_semantic_class(node: &SemanticNode) -> SemAtomClass {
    match &node.kind {
        SemanticKind::Sym { class, .. }
        | SemanticKind::ClassOverride { class, .. }
        | SemanticKind::Stack { class, .. }
        | SemanticKind::CenterOver { class, .. }
        | SemanticKind::Boxed { class, .. } => *class,
        SemanticKind::OpAtom { .. } | SemanticKind::SideSet { .. } => SemAtomClass::Op,
        SemanticKind::Frac { .. } | SemanticKind::DelimGroup { .. } => SemAtomClass::Inner,
        SemanticKind::Row { items, .. } if items.len() == 1 => infer_semantic_class(&items[0].node),
        _ => SemAtomClass::Ord,
    }
}

/// Evaluates an inline fixed TeX macro string under the caller's active `Host` style,
/// rebasing its span onto `span`.
async fn eval_inline_tex_item(
    host: &mut Host<'_, '_>,
    tex_src: &str,
    span: RelSpan,
) -> SemanticItem {
    let atoms = tokenize_virtual_atoms(tex_src, LexMode::Math, RelSpan::new(0, span.len));
    let frame = HostSpliceFrame::from_isolated_virtual_atoms(atoms.into(), span, None, None);
    host.push_continuation_splice(frame);
    let (mut items, _) = host
        .parse_group_until(StopCond::Eof, LexMode::Math, false)
        .await;
    if items.len() == 1 {
        let mut single = items.pop().unwrap();
        single.rel_src_start = span.rel_start;
        single.src_len = span.len;
        return single;
    }
    for it in &mut items {
        it.rel_src_start = 0;
        it.src_len = span.len;
    }
    SemanticItem {
        rel_src_start: span.rel_start,
        src_len: span.len,
        node: Arc::new(SemanticNode::new(
            span.len,
            SemanticKind::Row {
                items: items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    }
}

// ============================================================================
// 2. Math-Mode Active Characters (`~`, `#`, `$`) & Switches
// ============================================================================

const ID_MATH_TILDE: ElementId = ElementId(1000);
const ID_MATH_HASH_ERR: ElementId = ElementId(1001);
const ID_MATH_DOLLAR_ERR: ElementId = ElementId(1002);
const ID_MATH_NBSP: ElementId = ElementId(347);
const ID_DISPLAYSTYLE: ElementId = ElementId(1003);
const ID_TEXTSTYLE: ElementId = ElementId(1004);
const ID_SCRIPTSTYLE: ElementId = ElementId(1005);
const ID_SCRIPTSCRIPTSTYLE: ElementId = ElementId(1006);
const ID_NONSCRIPT: ElementId = ElementId(1007);

fn eval_math_hash_err(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_MATH_HASH_ERR, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::Parameter);
    host.emit_strict_error(
        ErrorId::CANT_USE_HASH_1,
        "You can't use 'macro parameter character #' in math mode",
        sp,
        sp.end(),
    );
    let rec = (host.registry().hooks.malformed_recovery)("#", sp);
    host.close_node(m, Some(&rec.node));
    Some(rec)
}

fn eval_math_dollar_err(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_MATH_DOLLAR_ERR, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_single_char_atom_with_dyck(
        RoleTag::CMD,
        SemTokClass::Plain,
        crate::parse::host::DyckSummary::neutral(),
    );
    let item = make_sym_item(host, '$', SemAtomClass::Ord, SymKind::Fixed, sp);
    host.close_node(m, Some(&item.node));
    Some(item)
}

fn eval_math_tilde(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_MATH_TILDE, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let pen_node = Arc::new(SemanticNode::new(0, SemanticKind::Penalty(10_000)));
    host.push_item(SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: 0,
        node: pen_node,
    });
    let item = (host.registry().hooks.build_space)(SemDim::font_em(ONE_EM / 4), sp);
    host.close_node(m, Some(&item.node));
    Some(item)
}

fn eval_math_nbsp(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_MATH_NBSP, RoleTag::ROOT, LexMode::Math);
    let _ = host.eat_atom(RoleTag::TRIVIA, SemTokClass::Plain);
    host.close_node(m, None);
    None
}

static ELEM_MATH_TILDE: ElementSpec = ElementSpec {
    id: ID_MATH_TILDE,
    debug_name: "~",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('~')],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_math_tilde),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_MATH_NBSP: ElementSpec = ElementSpec {
    id: ID_MATH_NBSP,
    debug_name: "\u{00a0}",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('\u{00A0}')],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_math_nbsp),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_MATH_HASH_ERR: ElementSpec = ElementSpec {
    id: ID_MATH_HASH_ERR,
    debug_name: "#",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('#')],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_math_hash_err),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_MATH_DOLLAR_ERR: ElementSpec = ElementSpec {
    id: ID_MATH_DOLLAR_ERR,
    debug_name: "$",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('$')],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: crate::parse::element::DyckContribution::CloseCustom(super::DYCK_TEXT_DOLLAR),
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_math_dollar_err),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

macro_rules! def_style_switch {
    ($static_ident:ident, $id:expr, $pkg:expr, $cs:literal, $modes:expr, $mutation:expr) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: $id,
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: $modes,
            role: ElementRole::ScopeSwitch,
            algebra: ElementAlgebra {
                mutates_container_state: true,
                ..ElementAlgebra::PURE_ATOM
            },
            slots: &[],
            doc: ElementDoc::EMPTY,
            dispatch: ElementDispatch::FastStyleSwitch($mutation),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_style_switch!(
    ELEM_DISPLAYSTYLE,
    ID_DISPLAYSTYLE,
    PKG_BASE,
    "displaystyle",
    ModeMask::MATH,
    StyleMutation::MathStyle {
        level: MathLevel::Disp,
        cramped: Some(false),
    }
);
def_style_switch!(
    ELEM_TEXTSTYLE,
    ID_TEXTSTYLE,
    PKG_BASE,
    "textstyle",
    ModeMask::MATH,
    StyleMutation::MathStyle {
        level: MathLevel::Inline,
        cramped: Some(false),
    }
);
def_style_switch!(
    ELEM_SCRIPTSTYLE,
    ID_SCRIPTSTYLE,
    PKG_BASE,
    "scriptstyle",
    ModeMask::MATH,
    StyleMutation::MathStyle {
        level: MathLevel::Script,
        cramped: Some(false),
    }
);
def_style_switch!(
    ELEM_SCRIPTSCRIPTSTYLE,
    ID_SCRIPTSCRIPTSTYLE,
    PKG_BASE,
    "scriptscriptstyle",
    ModeMask::MATH,
    StyleMutation::MathStyle {
        level: MathLevel::SubScript,
        cramped: Some(false),
    }
);
def_style_switch!(
    ELEM_NONSCRIPT,
    ID_NONSCRIPT,
    PKG_BASE,
    "nonscript",
    ModeMask::MATH,
    StyleMutation::NonScript
);

const fn scale_em(factor: f32) -> EmUnit {
    (factor * (ONE_EM as f32) + 0.5) as EmUnit
}

// `PKG_BASE` size switches (`1010..1024`):
def_style_switch!(
    ELEM_SIZE_CAP_TINY_BASE,
    ElementId(1010),
    PKG_BASE,
    "Tiny",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.5))
);
def_style_switch!(
    ELEM_SIZE_TINY_BASE,
    ElementId(1011),
    PKG_BASE,
    "tiny",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.5))
);
def_style_switch!(
    ELEM_SIZE_SCRIPTSIZE_BASE,
    ElementId(1012),
    PKG_BASE,
    "scriptsize",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.7))
);
def_style_switch!(
    ELEM_SIZE_ALLCAPS_SMALL,
    ElementId(1013),
    PKG_BASE,
    "SMALL",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.7))
);
def_style_switch!(
    ELEM_SIZE_CAP_SMALL,
    ElementId(1014),
    PKG_BASE,
    "Small",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.8))
);
def_style_switch!(
    ELEM_SIZE_FOOTNOTESIZE,
    ElementId(1015),
    PKG_BASE,
    "footnotesize",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.8))
);
def_style_switch!(
    ELEM_SIZE_SMALL_BASE,
    ElementId(1016),
    PKG_BASE,
    "small",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.9))
);
def_style_switch!(
    ELEM_SIZE_NORMALSIZE_BASE,
    ElementId(1017),
    PKG_BASE,
    "normalsize",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(1.0))
);
def_style_switch!(
    ELEM_SIZE_LARGE_BASE,
    ElementId(1018),
    PKG_BASE,
    "large",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(1.2))
);
def_style_switch!(
    ELEM_SIZE_CAP_LARGE_BASE,
    ElementId(1019),
    PKG_BASE,
    "Large",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(1.44))
);
def_style_switch!(
    ELEM_SIZE_ALLCAPS_LARGE_BASE,
    ElementId(1020),
    PKG_BASE,
    "LARGE",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(1.728))
);
def_style_switch!(
    ELEM_SIZE_HUGE_BASE,
    ElementId(1021),
    PKG_BASE,
    "huge",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(2.074))
);
def_style_switch!(
    ELEM_SIZE_CAP_HUGE_BASE,
    ElementId(1022),
    PKG_BASE,
    "Huge",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(2.488))
);
def_style_switch!(
    ELEM_SIZE_ALLCAPS_HUGE_BASE,
    ElementId(1023),
    PKG_BASE,
    "HUGE",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(2.49))
);

// `PKG_FONTSIZEV3` size switches (`1030..1040`, `\Tiny` = `0.6`!):
def_style_switch!(
    ELEM_SIZE_CAP_TINY_FSV3,
    ElementId(1030),
    PKG_FONTSIZEV3,
    "Tiny",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.6))
);
def_style_switch!(
    ELEM_SIZE_TINY_FSV3,
    ElementId(1031),
    PKG_FONTSIZEV3,
    "tiny",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.5))
);
def_style_switch!(
    ELEM_SIZE_SCRIPTSIZE_FSV3,
    ElementId(1032),
    PKG_FONTSIZEV3,
    "scriptsize",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.7))
);
def_style_switch!(
    ELEM_SIZE_SMALL_FSV3,
    ElementId(1033),
    PKG_FONTSIZEV3,
    "small",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(0.9))
);
def_style_switch!(
    ELEM_SIZE_NORMALSIZE_FSV3,
    ElementId(1034),
    PKG_FONTSIZEV3,
    "normalsize",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(1.0))
);
def_style_switch!(
    ELEM_SIZE_LARGE_FSV3,
    ElementId(1035),
    PKG_FONTSIZEV3,
    "large",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(1.2))
);
def_style_switch!(
    ELEM_SIZE_CAP_LARGE_FSV3,
    ElementId(1036),
    PKG_FONTSIZEV3,
    "Large",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(1.44))
);
def_style_switch!(
    ELEM_SIZE_ALLCAPS_LARGE_FSV3,
    ElementId(1037),
    PKG_FONTSIZEV3,
    "LARGE",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(1.728))
);
def_style_switch!(
    ELEM_SIZE_HUGE_FSV3,
    ElementId(1038),
    PKG_FONTSIZEV3,
    "huge",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(2.074))
);
def_style_switch!(
    ELEM_SIZE_CAP_HUGE_FSV3,
    ElementId(1039),
    PKG_FONTSIZEV3,
    "Huge",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::SizeScale(scale_em(2.488))
);

pub(crate) static FONTSIZEV3_ELEMENTS: &[&ElementSpec] = &[
    &ELEM_SIZE_CAP_TINY_FSV3,
    &ELEM_SIZE_TINY_FSV3,
    &ELEM_SIZE_SCRIPTSIZE_FSV3,
    &ELEM_SIZE_SMALL_FSV3,
    &ELEM_SIZE_NORMALSIZE_FSV3,
    &ELEM_SIZE_LARGE_FSV3,
    &ELEM_SIZE_CAP_LARGE_FSV3,
    &ELEM_SIZE_ALLCAPS_LARGE_FSV3,
    &ELEM_SIZE_HUGE_FSV3,
    &ELEM_SIZE_CAP_HUGE_FSV3,
];

// `PKG_BASE` 0-arg font declarations (`1040..1048`):
def_style_switch!(
    ELEM_FONT_RM,
    ElementId(1040),
    PKG_BASE,
    "rm",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::Font(FontChoice::Roman)
);
def_style_switch!(
    ELEM_FONT_OLDSTYLE,
    ElementId(1041),
    PKG_BASE,
    "oldstyle",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::Font(FontChoice::Roman)
);
def_style_switch!(
    ELEM_FONT_BF,
    ElementId(1042),
    PKG_BASE,
    "bf",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::Font(FontChoice::Bold)
);
def_style_switch!(
    ELEM_FONT_IT,
    ElementId(1043),
    PKG_BASE,
    "it",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::Font(FontChoice::Italic)
);
def_style_switch!(
    ELEM_FONT_MIT,
    ElementId(1044),
    PKG_BASE,
    "mit",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::Font(FontChoice::Italic)
);
def_style_switch!(
    ELEM_FONT_CAL,
    ElementId(1045),
    PKG_BASE,
    "cal",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::Font(FontChoice::Cal)
);
def_style_switch!(
    ELEM_FONT_SF,
    ElementId(1046),
    PKG_BASE,
    "sf",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::Font(FontChoice::Sans)
);
def_style_switch!(
    ELEM_FONT_TT,
    ElementId(1047),
    PKG_BASE,
    "tt",
    ModeMask::MATH_AND_TEXT,
    StyleMutation::Font(FontChoice::Mono)
);

// ============================================================================
// 3. 1-Argument Math Alphabets (`\mathrm`, `\mathbf`, ..., `\frak`, `\Bbb`, `\boldsymbol`)
// ============================================================================

fn lookup_alphabet_target(
    elem_id: ElementId,
    cur_font: FontChoice,
    cur_bold: bool,
) -> (FontChoice, bool) {
    match elem_id.0 {
        // Roman
        1055..=1059 => (FontChoice::Roman, cur_bold),
        // Bold
        1060..=1063 => (FontChoice::Bold, cur_bold),
        // Italic
        1064..=1065 => (FontChoice::Italic, cur_bold),
        // BoldItalic
        1066..=1067 => (FontChoice::BoldItalic, cur_bold),
        // Cal
        1068..=1069 => (FontChoice::Cal, cur_bold),
        // BoldCal
        1070..=1073 => (FontChoice::BoldCal, cur_bold),
        // ScriptFont
        1074..=1075 => (FontChoice::ScriptFont, cur_bold),
        // Frak (`\mathfrak`, `\symfrak`, `\frak`)
        1076..=1078 => (FontChoice::Frak, cur_bold),
        // BoldFrak
        1079..=1080 => (FontChoice::BoldFrak, cur_bold),
        // DoubleStruck (`\mathbb`, `\symbb`, `\Bbb`)
        1081..=1083 => (FontChoice::DoubleStruck, cur_bold),
        // Sans
        1084..=1087 => (FontChoice::Sans, cur_bold),
        // SansBold
        1088..=1093 => (FontChoice::SansBold, cur_bold),
        // SansItalic
        1094..=1095 => (FontChoice::SansItalic, cur_bold),
        // Mono
        1096..=1097 => (FontChoice::Mono, cur_bold),
        // DefaultMath (`\mathnormal`)
        1098 => (FontChoice::DefaultMath, cur_bold),
        // `\boldsymbol`
        1099 => (
            if cur_font == FontChoice::DefaultMath {
                FontChoice::DefaultMath
            } else {
                cur_font.to_bold()
            },
            true,
        ),
        _ => (cur_font, cur_bold),
    }
}

async fn eval_math_alphabet(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let cs_display = site.display_name(spec, host);
    let mode = host.lex_mode();
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let st = host.active_style();
    let (next_font, next_bold) = lookup_alphabet_target(site.elem_id, st.font, st.bold_mode);

    // In `LexMode::Text`, `\frak{b}` and `\Bbb{b}` (`1078`, `1083`) parse their argument in text mode!
    if mode == LexMode::Text {
        let Some(arg_item) =
            text::parse_text_argument(host, &cs_display, next_font, RoleTag::ARG_0).await
        else {
            host.close_node(marker, None);
            return None;
        };
        let arg_sp = RelSpan::new(arg_item.rel_src_start, arg_item.src_len);
        let tot_sp = cmd_sp.cover(arg_sp);
        let node = Arc::new(SemanticNode::new(
            tot_sp.len,
            SemanticKind::Row {
                items: Arc::from([rebind_child(arg_item, tot_sp.rel_start)]),
                is_brace_scope: true,
                edit_zone: true,
            },
        ));
        host.close_node(marker, Some(&node));
        return Some(SemanticItem {
            rel_src_start: tot_sp.rel_start,
            src_len: tot_sp.len,
            node,
        });
    }

    let mut sub_style = st;
    sub_style.in_text = false;
    sub_style.font = next_font;
    sub_style.bold_mode = next_bold;

    let arg = host
        .parse_math_field(&SLOT_ARG_0, &cs_display, Some(sub_style))
        .await;
    let end_rel = (arg.rel_src_start + arg.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let arg_is_braced = matches!(
        arg.node.kind,
        SemanticKind::Row {
            is_brace_scope: true,
            ..
        }
    );
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: Arc::from([rebind_child(arg, cmd_sp.rel_start)]),
            is_brace_scope: false,
            edit_zone: arg_is_braced,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

macro_rules! def_alphabet_spec {
    ($static_ident:ident, $id:literal, $pkg:expr, $cs:literal, $modes:expr) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: $modes,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_math_alphabet),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_alphabet_spec!(ELEM_MATHRM, 1055, PKG_BASE, "mathrm", ModeMask::MATH);
def_alphabet_spec!(ELEM_MATHUP, 1056, PKG_BASE, "mathup", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMRM, 1057, PKG_BASE, "symrm", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMUP, 1058, PKG_BASE, "symup", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMNORMAL, 1059, PKG_BASE, "symnormal", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHBF, 1060, PKG_BASE, "mathbf", ModeMask::MATH);
def_alphabet_spec!(ELEM_MATHBFUP, 1061, PKG_BASE, "mathbfup", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMBF, 1062, PKG_BASE, "symbf", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMBFUP, 1063, PKG_BASE, "symbfup", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHIT, 1064, PKG_BASE, "mathit", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMIT, 1065, PKG_BASE, "symit", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHBFIT, 1066, PKG_BASE, "mathbfit", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMBFIT, 1067, PKG_BASE, "symbfit", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHCAL, 1068, PKG_BASE, "mathcal", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMCAL, 1069, PKG_BASE, "symcal", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHBFCAL, 1070, PKG_BASE, "mathbfcal", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMBFCAL, 1071, PKG_BASE, "symbfcal", ModeMask::MATH);
def_alphabet_spec!(ELEM_MATHBFSCR, 1072, PKG_BASE, "mathbfscr", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMBFSCR, 1073, PKG_BASE, "symbfscr", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHSCR, 1074, PKG_BASE, "mathscr", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMSCR, 1075, PKG_BASE, "symscr", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHFRAK, 1076, PKG_BASE, "mathfrak", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMFRAK, 1077, PKG_BASE, "symfrak", ModeMask::MATH);
def_alphabet_spec!(ELEM_FRAK, 1078, PKG_BASE, "frak", ModeMask::MATH_AND_TEXT);

def_alphabet_spec!(
    ELEM_MATHBFFRAK,
    1079,
    PKG_BASE,
    "mathbffrak",
    ModeMask::MATH
);
def_alphabet_spec!(ELEM_SYMBFFRAK, 1080, PKG_BASE, "symbffrak", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHBB, 1081, PKG_BASE, "mathbb", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMBB, 1082, PKG_BASE, "symbb", ModeMask::MATH);
def_alphabet_spec!(ELEM_BBB, 1083, PKG_BASE, "Bbb", ModeMask::MATH_AND_TEXT);

def_alphabet_spec!(ELEM_MATHSF, 1084, PKG_BASE, "mathsf", ModeMask::MATH);
def_alphabet_spec!(ELEM_MATHSFUP, 1085, PKG_BASE, "mathsfup", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMSF, 1086, PKG_BASE, "symsf", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMSFUP, 1087, PKG_BASE, "symsfup", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHBFSF, 1088, PKG_BASE, "mathbfsf", ModeMask::MATH);
def_alphabet_spec!(
    ELEM_MATHBFSFUP,
    1089,
    PKG_BASE,
    "mathbfsfup",
    ModeMask::MATH
);
def_alphabet_spec!(ELEM_SYMBFSF, 1090, PKG_BASE, "symbfsf", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMBFSFUP, 1091, PKG_BASE, "symbfsfup", ModeMask::MATH);
def_alphabet_spec!(
    ELEM_MATHBFSFIT,
    1092,
    PKG_BASE,
    "mathbfsfit",
    ModeMask::MATH
);
def_alphabet_spec!(ELEM_SYMBFSFIT, 1093, PKG_BASE, "symbfsfit", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHSFIT, 1094, PKG_BASE, "mathsfit", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMSFIT, 1095, PKG_BASE, "symsfit", ModeMask::MATH);

def_alphabet_spec!(ELEM_MATHTT, 1096, PKG_BASE, "mathtt", ModeMask::MATH);
def_alphabet_spec!(ELEM_SYMTT, 1097, PKG_BASE, "symtt", ModeMask::MATH);

def_alphabet_spec!(
    ELEM_MATHNORMAL,
    1098,
    PKG_BASE,
    "mathnormal",
    ModeMask::MATH
);
def_alphabet_spec!(
    ELEM_BOLDSYMBOL,
    1099,
    PKG_BOLDSYMBOL,
    "boldsymbol",
    ModeMask::MATH
);

pub(crate) static BOLDSYMBOL_ELEMENTS: &[&ElementSpec] = &[&ELEM_BOLDSYMBOL];

// ============================================================================
// 4. Atom Class Wrappers (`\mathord` .. `\mathinner`, `1100..1108`)
// ============================================================================

async fn eval_class_wrapper(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let body = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let cls = match site.elem_id.0 {
        1100 => SemAtomClass::Ord,
        1101 => SemAtomClass::Op,
        1102 => SemAtomClass::Bin,
        1103 => SemAtomClass::Rel,
        1104 => SemAtomClass::Open,
        1105 => SemAtomClass::Close,
        1106 => SemAtomClass::Punct,
        _ => SemAtomClass::Inner,
    };

    let kind = if cls == SemAtomClass::Op {
        SemanticKind::OpAtom {
            large_ch: None,
            small_ch: None,
            label: None,
            body: Some(rebind_child(body, cmd_sp.rel_start)),
            limits: SemLimits::AutoDisp,
        }
    } else {
        SemanticKind::ClassOverride {
            class: cls,
            body: rebind_child(body, cmd_sp.rel_start),
        }
    };

    let node = Arc::new(SemanticNode::new(total_len, kind));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

macro_rules! def_class_wrapper {
    ($static_ident:ident, $id:literal, $cs:literal) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: PKG_BASE,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_class_wrapper),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_class_wrapper!(ELEM_MATHORD, 1100, "mathord");
def_class_wrapper!(ELEM_MATHOP, 1101, "mathop");
def_class_wrapper!(ELEM_MATHBIN, 1102, "mathbin");
def_class_wrapper!(ELEM_MATHREL, 1103, "mathrel");
def_class_wrapper!(ELEM_MATHOPEN, 1104, "mathopen");
def_class_wrapper!(ELEM_MATHCLOSE, 1105, "mathclose");
def_class_wrapper!(ELEM_MATHPUNCT, 1106, "mathpunct");
def_class_wrapper!(ELEM_MATHINNER, 1107, "mathinner");

// ============================================================================
// 5. Spaces, Kerns, Penalties, Struts, Shifts, VBoxes, Rules, Laps, `\mmlToken`
// ============================================================================

const fn mu_dim(num: i64) -> SemDim {
    SemDim::math_mu(em_ratio(ONE_EM, num, 18))
}

macro_rules! def_fast_space {
    ($static_ident:ident, $id:literal, $pkg:expr, $cs:literal, $modes:expr, $dim:expr) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: $modes,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[],
            doc: ElementDoc::EMPTY,
            dispatch: ElementDispatch::FastSpace { dim: $dim },
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_fast_space!(
    ELEM_SP_COMMA,
    1110,
    PKG_BASE,
    ",",
    ModeMask::MATH_AND_TEXT,
    mu_dim(3)
);
def_fast_space!(
    ELEM_SP_THINSPACE,
    1111,
    PKG_BASE,
    "thinspace",
    ModeMask::MATH_AND_TEXT,
    mu_dim(3)
);
def_fast_space!(
    ELEM_SP_COLON,
    1112,
    PKG_BASE,
    ":",
    ModeMask::MATH_AND_TEXT,
    mu_dim(4)
);
def_fast_space!(
    ELEM_SP_GT,
    1113,
    PKG_BASE,
    ">",
    ModeMask::MATH_AND_TEXT,
    mu_dim(4)
);
def_fast_space!(
    ELEM_SP_MEDSPACE,
    1114,
    PKG_AMS,
    "medspace",
    ModeMask::MATH,
    mu_dim(4)
);
def_fast_space!(
    ELEM_SP_SEMI,
    1115,
    PKG_BASE,
    ";",
    ModeMask::MATH_AND_TEXT,
    mu_dim(5)
);
def_fast_space!(
    ELEM_SP_THICKSPACE,
    1116,
    PKG_AMS,
    "thickspace",
    ModeMask::MATH,
    mu_dim(5)
);
def_fast_space!(
    ELEM_SP_BANG,
    1117,
    PKG_BASE,
    "!",
    ModeMask::MATH_AND_TEXT,
    mu_dim(-3)
);
def_fast_space!(
    ELEM_SP_NEGTHINSPACE,
    1118,
    PKG_BASE,
    "negthinspace",
    ModeMask::MATH_AND_TEXT,
    mu_dim(-3)
);
def_fast_space!(
    ELEM_SP_NEGMEDSPACE,
    1119,
    PKG_AMS,
    "negmedspace",
    ModeMask::MATH,
    mu_dim(-4)
);
def_fast_space!(
    ELEM_SP_NEGTHICKSPACE,
    1120,
    PKG_AMS,
    "negthickspace",
    ModeMask::MATH,
    mu_dim(-5)
);
def_fast_space!(
    ELEM_SP_ENSPACE,
    1121,
    PKG_BASE,
    "enspace",
    ModeMask::MATH_AND_TEXT,
    SemDim::font_em(ONE_EM / 2)
);
def_fast_space!(
    ELEM_SP_QUAD,
    1122,
    PKG_BASE,
    "quad",
    ModeMask::MATH_AND_TEXT,
    SemDim::font_em(ONE_EM)
);
def_fast_space!(
    ELEM_SP_QQUAD,
    1123,
    PKG_BASE,
    "qquad",
    ModeMask::MATH_AND_TEXT,
    SemDim::font_em(ONE_EM * 2)
);
def_fast_space!(
    ELEM_SP_SPACE_WORD,
    1124,
    PKG_BASE,
    "space",
    ModeMask::MATH,
    SemDim::font_em(ONE_EM / 4)
);
def_fast_space!(
    ELEM_SP_NBSP_CHAR,
    1125,
    PKG_BASE,
    "\u{00a0}",
    ModeMask::MATH,
    SemDim::font_em(ONE_EM / 4)
);
def_fast_space!(
    ELEM_SP_NOBREAKSPACE,
    1126,
    PKG_AMS,
    "nobreakspace",
    ModeMask::MATH,
    SemDim::font_em(ONE_EM / 4)
);
def_fast_space!(
    ELEM_SP_HFIL,
    1127,
    PKG_BASE,
    "hfil",
    ModeMask::MATH,
    SemDim::math_mu(0)
);
def_fast_space!(
    ELEM_SP_HFILL,
    1128,
    PKG_BASE,
    "hfill",
    ModeMask::MATH,
    SemDim::math_mu(0)
);
def_fast_space!(
    ELEM_SP_HFILLL,
    1129,
    PKG_BASE,
    "hfilll",
    ModeMask::MATH,
    SemDim::math_mu(0)
);

fn eval_backslash_space(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let mode = host.lex_mode();
    let m = host.open_node(ElementId(1130), RoleTag::ROOT, mode);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let item = if mode == LexMode::Text {
        (host.registry().hooks.build_word_space)(true, sp)
    } else {
        (host.registry().hooks.build_space)(SemDim::font_em(ONE_EM / 4), sp)
    };
    host.close_node(m, Some(&item.node));
    Some(item)
}

static ELEM_SP_CONTROL_SPACE: ElementSpec = ElementSpec {
    id: ElementId(1130),
    debug_name: " ",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq(" ")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_backslash_space),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

async fn eval_dimen_space(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let cs_display = site.display_name(spec, host);
    let mode = host.lex_mode();
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let (dim, mut end_rel) = match site.elem_id.0 {
        // `\hspace[*]`, `\mspace`
        1135 | 1136 => {
            if site.elem_id.0 == 1135 {
                let _ = eat_optional_star(host);
            }
            let Some((d, sp)) = read_braced_dimen_checked(host, &cs_display, RoleTag::ARG_0).await
            else {
                host.close_node(marker, None);
                return None;
            };
            (d, sp.end())
        }
        // `\kern`, `\mkern`, `\mskip`, `\hskip`
        _ => {
            let Some((d, sp)) = read_dimen_checked(host, &cs_display, false, RoleTag::ARG_0).await
            else {
                host.close_node(marker, None);
                return None;
            };
            let mut e = sp.end();
            if matches!(site.elem_id.0, 1133 | 1134) {
                e = skip_optional_glue_spec(host, e);
            }
            (d, e)
        }
    };
    end_rel = end_rel.max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(total_len, SemanticKind::Kern(dim)));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

const SLOT_DIMEN_0: SlotSpec = SlotSpec {
    role: RoleTag::ARG_0,
    name: "dimen",
    kind: SlotKind::Dimen,
    optional: false,
};

macro_rules! def_dimen_space {
    ($static_ident:ident, $id:literal, $cs:literal, $peek:expr) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: PKG_BASE,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH_AND_TEXT,
            role: ElementRole::Atom,
            algebra: ElementAlgebra {
                peek_lookahead: $peek,
                ..ElementAlgebra::PURE_ATOM
            },
            slots: &[SLOT_DIMEN_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_dimen_space),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_dimen_space!(ELEM_KERN, 1131, "kern", false);
def_dimen_space!(ELEM_MKERN, 1132, "mkern", false);
def_dimen_space!(ELEM_MSKIP, 1133, "mskip", true);
def_dimen_space!(ELEM_HSKIP, 1134, "hskip", true);
def_dimen_space!(ELEM_HSPACE, 1135, "hspace", true);
def_dimen_space!(ELEM_MSPACE, 1136, "mspace", false);

fn eval_penalty_or_noop(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let pen = match site.elem_id.0 {
        1137 => Some(0),
        1138 => Some(10_000),
        1139 => Some(-500),
        1140 => Some(500),
        1141 => Some(-10_000),
        // `\*` elided times (`Discretionary`)
        1142 => {
            let times_item = make_sym_item(
                host,
                '\u{00D7}',
                SemAtomClass::Bin,
                SymKind::Fixed,
                RelSpan::new(0, sp.len),
            );
            let node = Arc::new(SemanticNode::new(
                sp.len,
                SemanticKind::Discretionary(times_item),
            ));
            host.close_node(m, Some(&node));
            return Some(SemanticItem {
                rel_src_start: sp.rel_start,
                src_len: sp.len,
                node,
            });
        }
        // `\DOTSB`, `\DOTSI`, `\DOTSX`
        _ => None,
    };
    if let Some(p) = pen {
        let node = Arc::new(SemanticNode::new(sp.len, SemanticKind::Penalty(p)));
        host.close_node(m, Some(&node));
        Some(SemanticItem {
            rel_src_start: sp.rel_start,
            src_len: sp.len,
            node,
        })
    } else {
        host.close_node(m, None);
        None
    }
}

macro_rules! def_simple_pen_or_noop {
    ($static_ident:ident, $id:literal, $pkg:expr, $cs:literal) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[],
            doc: ElementDoc::EMPTY,
            dispatch: ElementDispatch::Sync(eval_penalty_or_noop),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_simple_pen_or_noop!(ELEM_ALLOWBREAK, 1137, PKG_BASE, "allowbreak");
def_simple_pen_or_noop!(ELEM_NOBREAK, 1138, PKG_BASE, "nobreak");
def_simple_pen_or_noop!(ELEM_GOODBREAK, 1139, PKG_BASE, "goodbreak");
def_simple_pen_or_noop!(ELEM_BADBREAK, 1140, PKG_BASE, "badbreak");
def_simple_pen_or_noop!(ELEM_BREAK, 1141, PKG_BASE, "break");
def_simple_pen_or_noop!(ELEM_ELIDED_TIMES, 1142, PKG_BASE, "*");
def_simple_pen_or_noop!(ELEM_DOTSB, 1143, PKG_AMS, "DOTSB");
def_simple_pen_or_noop!(ELEM_DOTSI, 1144, PKG_AMS, "DOTSI");
def_simple_pen_or_noop!(ELEM_DOTSX, 1145, PKG_AMS, "DOTSX");

fn parse_ams_int(s: &str) -> Option<i64> {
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
}

fn eval_display_break(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_allow = site.elem_id.0 == 1147;
    let spec = if is_allow {
        &ELEM_ALLOWDISPLAYBREAKS
    } else {
        &ELEM_DISPLAYBREAK
    };
    let cs_display = site.display_name(spec, host);
    let m = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    if let Ok(Some((opt_s, opt_sp))) =
        read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0)
    {
        match parse_ams_int(&opt_s) {
            Some(n) if !is_allow || (0..=4).contains(&n) => {}
            _ => {
                let off = host.last_rel_end();
                host.emit_strict_error(ErrorId::INVALID_NUMBER, "Invalid number", opt_sp, off);
            }
        }
    }
    host.close_node(m, None);
    None
}

static ELEM_DISPLAYBREAK: ElementSpec = ElementSpec {
    id: ElementId(1146),
    debug_name: "displaybreak",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("displaybreak")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_display_break),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_ALLOWDISPLAYBREAKS: ElementSpec = ElementSpec {
    id: ElementId(1147),
    debug_name: "allowdisplaybreaks",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("allowdisplaybreaks")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_display_break),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

async fn eval_lap(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_llap = site.elem_id.0 == 1148;
    let spec = if is_llap { &ELEM_LLAP } else { &ELEM_RLAP };
    let cs_display = site.display_name(spec, host);
    let mode = host.lex_mode();
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let align = if is_llap {
        ColPlacement::End
    } else {
        ColPlacement::Start
    };
    let mut sub_style = host.active_style();
    if sub_style.in_text {
        sub_style.in_text = false;
        sub_style.font = FontChoice::DefaultMath;
    }
    host.set_lex_mode(LexMode::Math);
    let body = host
        .parse_math_field(&SLOT_ARG_0, &cs_display, Some(sub_style))
        .await;
    host.set_lex_mode(mode);

    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Lap {
            align,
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

pub(crate) static ELEM_LLAP: ElementSpec = ElementSpec {
    id: ElementId(1148),
    debug_name: "llap",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("llap")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_lap),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_RLAP: ElementSpec = ElementSpec {
    id: ElementId(1149),
    debug_name: "rlap",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("rlap")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_lap),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

async fn eval_rule_or_space(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let cs_display = site.display_name(spec, host);
    let is_lower_rule = site.elem_id.0 == 1150;
    let is_space = site.elem_id.0 == 1152;
    let mode = host.lex_mode();
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let raise = if is_lower_rule {
        let Ok(opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
            host.close_node(marker, None);
            return None;
        };
        if let Some((raw_r, r_sp)) = opt {
            let Some(d) = parse_tex_dimen_str(&raw_r) else {
                let off = host.last_rel_end();
                host.emit_strict_error(
                    ErrorId::MISSING_DIM_OR_UNITS,
                    format!("Missing dimension or its units for {cs_display}"),
                    r_sp,
                    off,
                );
                host.close_node(marker, None);
                return None;
            };
            d
        } else {
            SemDim::ZERO
        }
    } else {
        SemDim::ZERO
    };

    let (width, sp1) = if is_lower_rule {
        let Some(p) = read_braced_dimen_checked(host, &cs_display, RoleTag::ARG_0).await else {
            host.close_node(marker, None);
            return None;
        };
        p
    } else {
        let Some(p) = read_dimen_checked(host, &cs_display, false, RoleTag::ARG_0).await else {
            host.close_node(marker, None);
            return None;
        };
        p
    };

    let (ascent, sp2) = if is_lower_rule {
        let Some(p) = read_braced_dimen_checked(host, &cs_display, RoleTag::ARG_1).await else {
            host.close_node(marker, None);
            return None;
        };
        p
    } else {
        let Some(p) = read_dimen_checked(host, &cs_display, false, RoleTag::ARG_1).await else {
            host.close_node(marker, None);
            return None;
        };
        p
    };

    let (descent, end_rel) = if !is_lower_rule {
        let Some((d, sp3)) = read_dimen_checked(host, &cs_display, false, RoleTag::ARG_2).await
        else {
            host.close_node(marker, None);
            return None;
        };
        (d, sp3.end().max(sp2.end()).max(sp1.end()))
    } else {
        (SemDim::ZERO, sp2.end().max(sp1.end()))
    };

    let total_len = end_rel.max(cmd_sp.end()).saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Rule {
            width,
            ascent,
            descent,
            raise,
            visible: !is_space,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

pub(crate) static ELEM_RULE: ElementSpec = ElementSpec {
    id: ElementId(1150),
    debug_name: "rule",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("rule")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_rule_or_space),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_CAP_RULE: ElementSpec = ElementSpec {
    id: ElementId(1151),
    debug_name: "Rule",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("Rule")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_rule_or_space),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_SPACE_BOX: ElementSpec = ElementSpec {
    id: ElementId(1152),
    debug_name: "Space",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("Space")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1, SLOT_ARG_2],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_rule_or_space),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

fn eval_strut(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_mathstrut = site.elem_id.0 == 1154;
    let m = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let node = if is_mathstrut {
        let paren = make_sym_item(
            host,
            '(',
            SemAtomClass::Open,
            SymKind::Fixed,
            RelSpan::new(0, 0),
        );
        Arc::new(SemanticNode::new(
            sp.len,
            SemanticKind::Phantom {
                body: paren,
                keep_w: false,
                keep_v: true,
            },
        ))
    } else {
        Arc::new(SemanticNode::new(
            sp.len,
            SemanticKind::Rule {
                width: SemDim::ZERO,
                ascent: SemDim::math_mu(em_from_f32(0.84)),
                descent: SemDim::math_mu(em_from_f32(0.36)),
                raise: SemDim::ZERO,
                visible: false,
            },
        ))
    };
    host.close_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node,
    })
}

static ELEM_STRUT: ElementSpec = ElementSpec {
    id: ElementId(1153),
    debug_name: "strut",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("strut")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_strut),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_MATHSTRUT: ElementSpec = ElementSpec {
    id: ElementId(1154),
    debug_name: "mathstrut",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("mathstrut")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_strut),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

fn is_at_closing_or_barrier_boundary(host: &mut Host<'_, '_>) -> bool {
    host.skip_trivia();
    let Some(p) = host.peek_atom(0) else {
        return true;
    };
    match p.kind {
        LexAtomKind::CloseBrace | LexAtomKind::CellSep => true,
        LexAtomKind::ControlChar => p.text == "\\\\",
        LexAtomKind::ControlWord => matches!(
            p.text.strip_prefix('\\').unwrap_or(p.text),
            "right"
                | "middle"
                | "end"
                | "endgroup"
                | "cr"
                | "over"
                | "atop"
                | "choose"
                | "brack"
                | "brace"
                | "above"
                | "overwithdelims"
                | "atopwithdelims"
                | "abovewithdelims"
        ),
        _ => false,
    }
}

async fn eval_shift_box(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((dim, dim_sp)) = read_dimen_checked(host, &cs_display, false, RoleTag::ARG_0).await
    else {
        host.close_node(marker, None);
        return None;
    };

    if !expand_leading_macros_for_arg(host).await {
        host.close_node(marker, None);
        return None;
    }

    if is_at_closing_or_barrier_boundary(host) {
        let peek_end = host.peek_atom(0).map(|p| p.span.end());
        let off = peek_end.unwrap_or_else(|| host.source_byte_len());
        host.emit_strict_error(
            ErrorId::MISSING_BOX,
            format!("Missing box for {cs_display}"),
            cmd_sp.cover(dim_sp),
            off,
        );
        host.close_node(marker, None);
        return None;
    }

    let body = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;
    let end_rel = (body.rel_src_start + body.src_len)
        .max(dim_sp.end())
        .max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let neg_dim = SemDim {
        value: -dim.value,
        unit: dim.unit,
    };
    let (du, dv) = match site.elem_id.0 {
        1155 => (SemDim::ZERO, dim),     // \raise
        1156 => (SemDim::ZERO, neg_dim), // \lower
        1157 => (neg_dim, SemDim::ZERO), // \moveleft
        _ => (dim, SemDim::ZERO),        // \moveright
    };

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Shift {
            du,
            dv,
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

macro_rules! def_shift_spec {
    ($static_ident:ident, $id:literal, $cs:literal) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: PKG_BASE,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_DIMEN_0, SLOT_ARG_1],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_shift_box),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_shift_spec!(ELEM_RAISE, 1155, "raise");
def_shift_spec!(ELEM_LOWER, 1156, "lower");
def_shift_spec!(ELEM_MOVELEFT, 1157, "moveleft");
def_shift_spec!(ELEM_MOVERIGHT, 1158, "moveright");

#[derive(Clone, Debug, Default)]
struct VBoxHsizeCapture {
    active: bool,
    width: Option<SemDim>,
}

async fn eval_hsize(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_HSIZE, host);
    let marker = host.open_node(ElementId(1162), RoleTag::ROOT, LexMode::Math);
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.skip_trivia();
    if host
        .peek_atom(0)
        .is_some_and(|p| p.kind == LexAtomKind::CharTok && p.text == "=")
    {
        let _ = host.eat_atom(RoleTag::SEP, SemTokClass::Operator);
    }
    let Some((mut dim, _)) = read_dimen_checked(host, &cs_display, false, RoleTag::ARG_0).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let sc = host.active_style().size_scale;
    if dim.unit == DimUnit::FontEm && sc != ONE_EM {
        dim = SemDim {
            value: em_mul(dim.value, sc),
            unit: DimUnit::FixedEm,
        };
    }
    let mut updated = false;
    if let Some(st) = host.enclosing_group_state_mut::<VBoxHsizeCapture>()
        && st.active
    {
        st.width = Some(dim);
        updated = true;
    }
    if !updated {
        host.group_state_mut::<VBoxHsizeCapture>().width = Some(dim);
    }
    host.close_node(marker, None);
    None
}

async fn eval_vbox(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let cs_display = site.display_name(spec, host);
    let anchor = match site.elem_id.0 {
        1160 => VertAnchor::Top,
        1161 => VertAnchor::Axis,
        _ => VertAnchor::Bot,
    };
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let outer_w = host
        .group_state::<VBoxHsizeCapture>()
        .and_then(|st| st.width);
    let entry_st = host.active_style();
    let prev_mode = host.enter_scoped_group(entry_st, LexMode::Math, false, false);
    {
        let st = host.group_state_mut::<VBoxHsizeCapture>();
        st.active = true;
        st.width = outer_w;
    }
    let body = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let captured_w = host
        .group_state::<VBoxHsizeCapture>()
        .and_then(|st| st.width);
    let _ = host.exit_scoped_group(prev_mode, false);

    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let is_text_par = host.active_style().in_text;

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::VBox {
            body: rebind_child(body, cmd_sp.rel_start),
            anchor,
            width: captured_w,
            is_text_par,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

macro_rules! def_vbox_spec {
    ($static_ident:ident, $id:literal, $cs:literal) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: PKG_BASE,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_vbox),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_vbox_spec!(ELEM_VBOX, 1159, "vbox");
def_vbox_spec!(ELEM_VTOP, 1160, "vtop");
def_vbox_spec!(ELEM_VCENTER, 1161, "vcenter");

static ELEM_HSIZE: ElementSpec = ElementSpec {
    id: ElementId(1162),
    debug_name: "hsize",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("hsize")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_DIMEN_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_hsize),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ── `\mmlToken{kind}[attrs]{text}` (`1163`) ─────────────────────────────────

const MML_TOKENS: &[(&str, &str)] = &[
    ("mi", ""),
    ("mn", ""),
    (
        "mo",
        "accent fence form largeop linebreak linebreakstyle lspace maxsize minsize movablelimits rspace separator stretchy symmetric",
    ),
    ("mtext", ""),
    ("mspace", "depth height linebreak width"),
    ("ms", "lquote rquote"),
    ("mglyph", "alt height index src valign width"),
];

const MML_TOKEN_DEFAULTS: &str = "altimg alttext cdgroup dir display displaystyle indentalign indentalignfirst indentalignlast indentshift indentshiftfirst indentshiftlast indenttarget infixlinebreakstyle linebreakmultchar lineleading mathbackground mathcolor mathsize mathvariant maxwidth overflow scriptlevel scriptminsize scriptsizemultiplier";

const MML_TOKEN_ALLOW: &str =
    "fontfamily fontsize fontweight fontstyle color background id class href style";

fn parse_mml_attrs<'a>(
    kind: &str,
    own_allowed: &str,
    raw_attr: &'a str,
) -> Result<Vec<(&'a str, &'a str)>, (ErrorId, String)> {
    let mut rest = raw_attr.trim_start();
    let mut out = Vec::new();
    while !rest.is_empty() {
        let key_len = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        if key_len == 0 {
            let bad = rest
                .split(|c: char| c.is_ascii_whitespace() || c == '=')
                .next()
                .unwrap_or(rest);
            return Err((
                ErrorId::INVALID_MML_ATTR,
                format!("Invalid MathML attribute: {bad}"),
            ));
        }
        let key = &rest[..key_len];
        let after_key = rest[key_len..].trim_start();
        let Some(after_eq) = after_key.strip_prefix('=') else {
            let bad = rest
                .split(|c: char| c.is_ascii_whitespace() || c == '=')
                .next()
                .unwrap_or(rest);
            return Err((
                ErrorId::INVALID_MML_ATTR,
                format!("Invalid MathML attribute: {bad}"),
            ));
        };
        let val_start = after_eq.trim_start();
        let (val, tail) = if let Some(q_rest) = val_start.strip_prefix('\'') {
            let Some(end_q) = q_rest.find('\'') else {
                return Err((
                    ErrorId::INVALID_MML_ATTR,
                    format!("Invalid MathML attribute: {key}"),
                ));
            };
            if q_rest[..end_q].contains('\n') {
                return Err((
                    ErrorId::INVALID_MML_ATTR,
                    format!("Invalid MathML attribute: {key}"),
                ));
            }
            (&q_rest[..end_q], &q_rest[end_q + 1..])
        } else if let Some(q_rest) = val_start.strip_prefix('"') {
            let Some(end_q) = q_rest.find('"') else {
                return Err((
                    ErrorId::INVALID_MML_ATTR,
                    format!("Invalid MathML attribute: {key}"),
                ));
            };
            if q_rest[..end_q].contains('\n') {
                return Err((
                    ErrorId::INVALID_MML_ATTR,
                    format!("Invalid MathML attribute: {key}"),
                ));
            }
            (&q_rest[..end_q], &q_rest[end_q + 1..])
        } else {
            let vlen = val_start.find([' ', ',', '\n']).unwrap_or(val_start.len());
            (&val_start[..vlen], &val_start[vlen..])
        };

        let known = |list: &str| list.split(' ').any(|k| k == key);
        if !known(own_allowed) && !known(MML_TOKEN_DEFAULTS) && !known(MML_TOKEN_ALLOW) {
            return Err((
                ErrorId::UNKNOWN_MML_ATTR,
                format!("{key} is not a recognized attribute for {kind}"),
            ));
        }
        if !val.is_empty() {
            out.push((key, val));
        }
        let tail = tail.trim_start();
        rest = tail.strip_prefix(',').unwrap_or(tail).trim_start();
    }
    Ok(out)
}

fn replace_mml_unicode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let hex = |s: &str| u32::from_str_radix(s, 16).ok().and_then(char::from_u32);
        if let Some(u) = after.strip_prefix('U') {
            if let Some(inner) = u.strip_prefix('{') {
                let t = inner.trim_start();
                let n = t.bytes().take_while(u8::is_ascii_hexdigit).count();
                let tail = t[n..].trim_start();
                if (1..=6).contains(&n)
                    && tail.starts_with('}')
                    && let Some(c) = hex(&t[..n])
                {
                    out.push(c);
                    rest = &tail[1..];
                    continue;
                }
            } else if u.len() >= 4
                && u.as_bytes()[..4].iter().all(u8::is_ascii_hexdigit)
                && let Some(c) = hex(&u[..4])
            {
                out.push(c);
                rest = &u[4..];
                continue;
            }
        }
        if let Some(r) = after.strip_prefix('\\') {
            out.push('\\');
            rest = r;
            continue;
        }
        out.push('\\');
        rest = after;
    }
    out.push_str(rest);
    out
}

async fn eval_mml_token(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_MML_TOKEN, host);
    let mode = host.lex_mode();
    let marker = host.open_node(ElementId(1163), RoleTag::ROOT, mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((kind_raw, sp1)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let Ok(attrs_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let Some((raw_txt, sp2)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_1, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };

    let tot_sp = cmd_sp.cover(sp1).cover(sp2);
    let kind = kind_raw.trim();
    let Some((_, own_allowed)) = MML_TOKENS.iter().find(|&&(k, _)| k == kind) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::INVALID_MML_TOKEN,
            format!("{kind} is not a token element"),
            tot_sp,
            off,
        );
        host.close_node(marker, None);
        return None;
    };

    let attrs_str = attrs_opt.as_ref().map_or("", |(s, _)| s.as_str());
    let parsed_attrs = match parse_mml_attrs(kind, own_allowed, attrs_str) {
        Ok(v) => v,
        Err((err_id, err_msg)) => {
            let off = host.last_rel_end();
            host.emit_strict_error(err_id, err_msg, tot_sp, off);
            host.close_node(marker, None);
            return None;
        }
    };
    let get_attr = |k: &str| {
        parsed_attrs
            .iter()
            .find(|&&(ak, _)| ak == k)
            .map(|&(_, av)| av)
    };
    let decoded_txt = replace_mml_unicode(&raw_txt);

    if kind == "mspace" {
        let node = if let Some(w_str) = get_attr("width")
            && let Some(dim) = parse_tex_dimen_str(w_str)
        {
            Arc::new(SemanticNode::new(tot_sp.len, SemanticKind::Kern(dim)))
        } else {
            Arc::new(SemanticNode::new(
                tot_sp.len,
                SemanticKind::Row {
                    items: Arc::from([]),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            ))
        };
        host.close_node(marker, Some(&node));
        return Some(SemanticItem {
            rel_src_start: tot_sp.rel_start,
            src_len: tot_sp.len,
            node,
        });
    }
    if kind == "mglyph" {
        let node = Arc::new(SemanticNode::new(
            tot_sp.len,
            SemanticKind::Row {
                items: Arc::from([]),
                is_brace_scope: false,
                edit_zone: false,
            },
        ));
        host.close_node(marker, Some(&node));
        return Some(SemanticItem {
            rel_src_start: tot_sp.rel_start,
            src_len: tot_sp.len,
            node,
        });
    }

    let mut fc = FontChoice::Roman;
    let mut bold = false;
    if let Some(v) = get_attr("mathvariant") {
        match v {
            "italic" | "-tex-mathit" => fc = FontChoice::Italic,
            "bold" => {
                fc = FontChoice::Bold;
                bold = true;
            }
            "bold-italic" => {
                fc = FontChoice::BoldItalic;
                bold = true;
            }
            "double-struck" => fc = FontChoice::DoubleStruck,
            "fraktur" => fc = FontChoice::Frak,
            "bold-fraktur" => {
                fc = FontChoice::BoldFrak;
                bold = true;
            }
            "script" | "-tex-calligraphic" => fc = FontChoice::ScriptFont,
            "bold-script" | "-tex-bold-calligraphic" => {
                fc = FontChoice::BoldCal;
                bold = true;
            }
            "sans-serif" => fc = FontChoice::Sans,
            "bold-sans-serif" => {
                fc = FontChoice::SansBold;
                bold = true;
            }
            "sans-serif-italic" => fc = FontChoice::SansItalic,
            "monospace" => fc = FontChoice::Mono,
            _ => fc = FontChoice::Roman,
        }
    }
    let in_text = kind == "mtext" || kind == "ms";
    let final_txt = if kind == "ms" {
        format!(
            "{}{decoded_txt}{}",
            get_attr("lquote").unwrap_or("\""),
            get_attr("rquote").unwrap_or("\"")
        )
    } else {
        decoded_txt
    };
    let cls = if kind == "mo" {
        let mut ch_it = final_txt.chars();
        if let (Some(c), None) = (ch_it.next(), ch_it.next()) {
            let (_, ac, _) = classify_char(c);
            if ac != AtomClass::Ord {
                conv_atom_class(ac)
            } else {
                SemAtomClass::Rel
            }
        } else {
            SemAtomClass::Rel
        }
    } else {
        SemAtomClass::Ord
    };
    if kind == "mi" && final_txt.chars().count() == 1 && get_attr("mathvariant").is_none() {
        fc = FontChoice::DefaultMath;
    }

    let mut st = host.active_style();
    st.in_text = in_text;
    st.font = fc;
    st.bold_mode = bold;

    let items: Vec<SemanticItem> = final_txt
        .chars()
        .map(|c| {
            let sym_kind = if fc == FontChoice::DefaultMath {
                SymKind::Letter
            } else {
                SymKind::Fixed
            };
            (host.registry().hooks.build_styled_symbol)(
                c,
                SemAtomClass::Ord,
                sym_kind,
                st,
                RelSpan::new(0, tot_sp.len),
            )
        })
        .collect();
    let row = Arc::new(SemanticNode::new(
        tot_sp.len,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: true,
            edit_zone: false,
        },
    ));
    let node = if cls != SemAtomClass::Ord {
        Arc::new(SemanticNode::new(
            tot_sp.len,
            SemanticKind::ClassOverride {
                class: cls,
                body: SemanticItem {
                    rel_src_start: 0,
                    src_len: tot_sp.len,
                    node: row,
                },
            },
        ))
    } else {
        row
    };
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: tot_sp.rel_start,
        src_len: tot_sp.len,
        node,
    })
}

pub(crate) static ELEM_MML_TOKEN: ElementSpec = ElementSpec {
    id: ElementId(1163),
    debug_name: "mmlToken",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("mmlToken")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0, SLOT_OPT_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_mml_token),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ============================================================================
// 6. Color Commands (`PKG_COLOR` `\color`, `\textcolor`; `PKG_COLORV2` `\color`)
// ============================================================================

async fn eval_color_v1(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_COLOR_V1, host);
    let mode = host.lex_mode();
    let marker = host.open_node(ElementId(1164), RoleTag::ROOT, mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Ok(model_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let Some((spec_str, spec_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::ColorName).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let tot_sp = cmd_sp.cover(spec_sp);
    let model_str = model_opt.as_ref().map(|(m, _)| m.as_str());
    let Some(paint) = resolve_color_spec_checked(host, model_str, &spec_str, tot_sp) else {
        host.close_node(marker, None);
        return None;
    };
    host.push_style_switch(StyleMutation::Ink(paint), tot_sp);
    host.close_node(marker, None);
    None
}

async fn eval_textcolor(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_TEXTCOLOR, host);
    let mode = host.lex_mode();
    let marker = host.open_node(ElementId(1165), RoleTag::ROOT, mode);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Ok(model_opt) = read_raw_opt_bracket_checked(host, &cs_display, RoleTag::OPT_0) else {
        host.close_node(marker, None);
        return None;
    };
    let Some((spec_str, spec_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::ColorName).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let model_str = model_opt.as_ref().map(|(m, _)| m.as_str());
    let Some(paint) = resolve_color_spec_checked(host, model_str, &spec_str, cmd_sp.cover(spec_sp))
    else {
        host.close_node(marker, None);
        return None;
    };

    let (body, end_rel) = if mode == LexMode::Text {
        let cur_font = host.active_style().font;
        let tf = if cur_font == FontChoice::DefaultMath {
            FontChoice::Roman
        } else {
            cur_font
        };
        let Some(it) = text::parse_text_argument(host, &cs_display, tf, RoleTag::ARG_1).await
        else {
            host.close_node(marker, None);
            return None;
        };
        let e = it.rel_src_start + it.src_len;
        (it, e)
    } else {
        let it = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;
        let e = it.rel_src_start + it.src_len;
        (it, e)
    };

    let total_len = end_rel
        .max(spec_sp.end())
        .max(cmd_sp.end())
        .saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Boxed {
            body: rebind_child(body, cmd_sp.rel_start),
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
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

async fn eval_color_v2(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_COLOR_V2, host);
    let marker = host.open_node(ElementId(1166), RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let Some((spec_str, spec_sp)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::ColorName).await
    else {
        host.close_node(marker, None);
        return None;
    };
    let trimmed_spec = spec_str.trim();
    let paint = if !trimmed_spec.is_empty()
        && let sym = host.intern_symbol(trimmed_spec)
        && let Some(BindingValue::Color(cb)) = host
            .resolve_symbol(NamespaceId::COLOR, sym, cmd_sp.cover(spec_sp))
            .value
    {
        cb.paint
    } else if let Some(slot) = super::match_theme_slot(trimmed_spec) {
        PaintToken::Semantic(slot)
    } else if let Some(c) = crate::color::css(trimmed_spec) {
        color_to_paint_token(c)
    } else {
        let Some(p) = resolve_color_spec_checked(host, None, &spec_str, cmd_sp.cover(spec_sp))
        else {
            host.close_node(marker, None);
            return None;
        };
        p
    };

    let body = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;
    let end_rel = (body.rel_src_start + body.src_len)
        .max(spec_sp.end())
        .max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let cls = infer_semantic_class(&body.node);

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Boxed {
            body: rebind_child(body, cmd_sp.rel_start),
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
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

pub(crate) static ELEM_COLOR_V1: ElementSpec = ElementSpec {
    id: ElementId(1164),
    debug_name: "color",
    package: PKG_COLOR,
    triggers: &[TriggerPattern::ControlSeq("color")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::ScopeSwitch,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_color_v1),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static ELEM_TEXTCOLOR: ElementSpec = ElementSpec {
    id: ElementId(1165),
    debug_name: "textcolor",
    package: PKG_COLOR,
    triggers: &[TriggerPattern::ControlSeq("textcolor")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_OPT_0, SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_textcolor),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_COLOR_V2: ElementSpec = ElementSpec {
    id: ElementId(1166),
    debug_name: "color",
    package: PKG_COLORV2,
    triggers: &[TriggerPattern::ControlSeq("color")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_color_v2),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static COLORV2_ELEMENTS: &[&ElementSpec] = &[&ELEM_COLOR_V2];

// ============================================================================
// 7. Special Math Constructs (`\dots`, `\not`, `\operatorname`, `\bmod`/`\pmod`, `\mathchoice`, `\pmb`, compounds)
// ============================================================================

#[derive(Copy, Clone, PartialEq, Eq)]
enum DotsKind {
    Centered,
    Low,
    LowThinSpace,
}

fn classify_dots_lookahead(host: &mut Host<'_, '_>) -> DotsKind {
    let mut i = 0usize;
    while let Some(p) = host.peek_raw_atom(i) {
        if matches!(
            p.kind,
            LexAtomKind::Whitespace | LexAtomKind::Comment | LexAtomKind::OpenBrace
        ) {
            i += 1;
            continue;
        }
        let kind = p.kind;
        let txt = p.text.to_owned();
        let sp = p.span;
        let frozen = p.frozen_elem;

        if matches!(kind, LexAtomKind::ControlWord | LexAtomKind::ControlChar) {
            let mut cs_owned = txt.strip_prefix('\\').unwrap_or(&txt).to_owned();
            if let Some(fid) = frozen {
                if let Some(fspec) = host.registry().element_by_id(fid)
                    && let Some(TriggerPattern::ControlSeq(orig)) = fspec.triggers.first().copied()
                {
                    cs_owned = orig.to_owned();
                }
            } else {
                let sym = host.intern_symbol(&cs_owned);
                if let Some(BindingValue::ControlSeq(user_def)) =
                    host.resolve_symbol(NamespaceId::CONTROL_SEQ, sym, sp).value
                    && !user_def.is_undefined_tombstone
                {
                    if let Some(fid) = user_def.frozen_element
                        && let Some(fspec) = host.registry().element_by_id(fid)
                        && let Some(TriggerPattern::ControlSeq(orig)) =
                            fspec.triggers.first().copied()
                    {
                        cs_owned = orig.to_owned();
                    } else if user_def.arity == 0
                        && user_def.leading_prefix.is_none()
                        && user_def.param_delimiters.is_none()
                    {
                        for piece in user_def.body.iter() {
                            if let crate::parse::MacroBodyPiece::Atom(va) = piece {
                                if matches!(
                                    va.kind,
                                    LexAtomKind::Whitespace
                                        | LexAtomKind::Comment
                                        | LexAtomKind::OpenBrace
                                ) {
                                    continue;
                                }
                                if let Some(fid) = va.frozen_elem
                                    && let Some(fspec) = host.registry().element_by_id(fid)
                                    && let Some(TriggerPattern::ControlSeq(orig)) =
                                        fspec.triggers.first().copied()
                                {
                                    cs_owned = orig.to_owned();
                                    break;
                                }
                                let sub_s = va.text.as_str();
                                if matches!(
                                    va.kind,
                                    LexAtomKind::ControlWord | LexAtomKind::ControlChar
                                ) {
                                    cs_owned = sub_s.strip_prefix('\\').unwrap_or(sub_s).to_owned();
                                    break;
                                }
                                if matches!(sub_s, "," | ";" | "." | ":") {
                                    return DotsKind::Low;
                                }
                                if let Some(ch) = sub_s.chars().next() {
                                    let (_, ac, _) = classify_char(ch);
                                    return if matches!(ac, AtomClass::Bin | AtomClass::Rel) {
                                        DotsKind::Centered
                                    } else {
                                        DotsKind::Low
                                    };
                                }
                            }
                        }
                    }
                }
            }
            let cs = cs_owned.as_str();
            if matches!(cs, "DOTSB" | "DOTSI" | "implies" | "impliedby" | "iff") {
                return DotsKind::Centered;
            }
            if cs == "DOTSX" {
                return DotsKind::LowThinSpace;
            }
            if matches!(cs, "left" | "relax") {
                i += 1;
                continue;
            }
            if large_operator(cs).is_some() || matches!(cs, "xrightarrow" | "xleftarrow") {
                return DotsKind::Centered;
            }
            if let Some((_, ac, _)) = symbol_command(cs) {
                return if matches!(ac, AtomClass::Bin | AtomClass::Rel | AtomClass::Op) {
                    DotsKind::Centered
                } else {
                    DotsKind::Low
                };
            }
            return DotsKind::Low;
        }

        if matches!(txt.as_str(), "," | ";" | "." | ":") {
            return DotsKind::Low;
        }
        if let Some(ch) = txt.chars().next() {
            let (_, ac, _) = classify_char(ch);
            return if matches!(ac, AtomClass::Bin | AtomClass::Rel) {
                DotsKind::Centered
            } else {
                DotsKind::Low
            };
        }
        return DotsKind::Low;
    }
    DotsKind::Low
}

fn eval_dots(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let dk = classify_dots_lookahead(host);
    let ch = match dk {
        DotsKind::Centered => '\u{22EF}',
        DotsKind::Low | DotsKind::LowThinSpace => '\u{2026}',
    };
    if dk == DotsKind::LowThinSpace {
        let zero_sp = RelSpan::new(sp.end(), 0);
        host.push_continuation_splice(HostSpliceFrame::from_virtual_atoms(
            Arc::from([VirtualAtom::plain(LexAtomKind::ControlChar, "\\,", zero_sp)]),
            zero_sp,
            None,
        ));
    }
    let item = make_sym_item(host, ch, SemAtomClass::Inner, SymKind::Fixed, sp);
    host.close_node(marker, Some(&item.node));
    Some(item)
}

static ELEM_DOTS_BASE: ElementSpec = ElementSpec {
    id: ElementId(1170),
    debug_name: "dots",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("dots")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_dots),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_DOTS_AMS: ElementSpec = ElementSpec {
    id: ElementId(1171),
    debug_name: "dots",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("dots")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_dots),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

fn try_negate_node_in_place(
    host: &Host<'_, '_>,
    node: &Arc<SemanticNode>,
    new_len: u32,
) -> Option<Arc<SemanticNode>> {
    match &node.kind {
        SemanticKind::Sym {
            raw_ch,
            class,
            in_text: false,
            ..
        } => {
            let neg_ch = negated(*raw_ch)?;
            let item = make_sym_item(
                host,
                neg_ch,
                *class,
                SymKind::Fixed,
                RelSpan::new(0, new_len),
            );
            Some(item.node)
        }
        SemanticKind::Row {
            items,
            is_brace_scope,
            edit_zone,
        } if items.len() == 1 => {
            let inner = try_negate_node_in_place(host, &items[0].node, new_len)?;
            Some(Arc::new(SemanticNode::new(
                new_len,
                SemanticKind::Row {
                    items: Arc::from([SemanticItem {
                        rel_src_start: 0,
                        src_len: new_len,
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
            let inner = try_negate_node_in_place(host, &body.node, new_len)?;
            Some(Arc::new(SemanticNode::new(
                new_len,
                SemanticKind::Boxed {
                    body: SemanticItem {
                        rel_src_start: 0,
                        src_len: new_len,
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

async fn eval_not(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_NOT, host);
    let marker = host.open_node(ElementId(1172), RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    if !expand_leading_macros_for_arg(host).await {
        host.close_node(marker, None);
        return None;
    }

    if is_at_closing_or_barrier_boundary(host) {
        let item = make_sym_item(host, '\u{29F8}', SemAtomClass::Rel, SymKind::Fixed, cmd_sp);
        host.close_node(marker, Some(&item.node));
        return Some(item);
    }

    let target = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let end_rel = (target.rel_src_start + target.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    if let Some(neg_node) = try_negate_node_in_place(host, &target.node, total_len) {
        host.close_node(marker, Some(&neg_node));
        return Some(SemanticItem {
            rel_src_start: cmd_sp.rel_start,
            src_len: total_len,
            node: neg_node,
        });
    }

    let slash = make_sym_item(
        host,
        '\u{0338}',
        SemAtomClass::Rel,
        SymKind::Fixed,
        RelSpan::new(0, 0),
    );
    let cls = infer_semantic_class(&target.node);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::CenterOver {
            base: rebind_child(target, cmd_sp.rel_start),
            over: slash,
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

static ELEM_NOT: ElementSpec = ElementSpec {
    id: ElementId(1172),
    debug_name: "not",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("not")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_not),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_NOT_CHAR: ElementSpec = ElementSpec {
    id: ElementId(1173),
    debug_name: "notChar",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("notChar")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::FastSymbol {
        ch: '\u{29F8}',
        class: SemAtomClass::Rel,
        sym_kind: SymKind::Fixed,
    },
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ── `\operatorname[*]{name}` (`1174`) ───────────────────────────────────────

fn try_eat_plain_opname(host: &mut Host<'_, '_>) -> Option<(String, RelSpan)> {
    if host.has_any_bindings_in_recording_reads(NamespaceId::ACTIVE_CHAR) {
        return None;
    }
    host.skip_trivia();
    let first = host.peek_raw_atom(0)?;
    if first.kind == LexAtomKind::CharTok {
        let txt = first.text.to_owned();
        if txt.len() == 1
            && (txt.as_bytes()[0].is_ascii_alphanumeric()
                || matches!(txt.as_bytes()[0], b'-' | b'*'))
        {
            let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Operator);
            let mapped = txt.replace('-', "\u{2212}").replace('*', "\u{2217}");
            return Some((mapped, sp));
        }
        return None;
    }
    if first.kind != LexAtomKind::OpenBrace {
        return None;
    }
    let mut idx = 1usize;
    let mut depth = 1u32;
    let mut raw = String::new();
    while depth > 0 {
        let p = host.peek_raw_atom(idx)?;
        idx += 1;
        match p.kind {
            LexAtomKind::OpenBrace => depth += 1,
            LexAtomKind::CloseBrace => depth -= 1,
            LexAtomKind::Comment => {}
            LexAtomKind::Whitespace => raw.push(' '),
            LexAtomKind::CharTok => raw.push_str(p.text),
            _ => return None,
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
    let open_sp = host.eat_raw_atom(RoleTag::OPEN, SemTokClass::Delimiter);
    let mut tot_sp = open_sp;
    for k in 1..idx {
        let is_last = k + 1 == idx;
        let sp = if is_last {
            host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter)
        } else {
            host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Operator)
        };
        tot_sp = tot_sp.cover(sp);
    }
    let mapped: String = trimmed
        .chars()
        .map(|c| match c {
            '-' => '\u{2212}',
            '*' => '\u{2217}',
            other => other,
        })
        .collect();
    Some((mapped, tot_sp))
}

fn map_opname_node(node: &Arc<SemanticNode>) -> Arc<SemanticNode> {
    match &node.kind {
        SemanticKind::Sym {
            raw_ch: c @ ('*' | '-'),
            font,
            bold_mode,
            in_text: false,
            ..
        } => {
            let mapped = if *c == '*' { '\u{2217}' } else { '\u{2212}' };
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
        } if *class != SemAtomClass::Ord => Arc::new(SemanticNode::new(
            node.src_len,
            SemanticKind::Sym {
                raw_ch: *c,
                styled_ch: *styled_ch,
                font: *font,
                bold_mode: *bold_mode,
                in_text: false,
                class: SemAtomClass::Ord,
            },
        )),
        SemanticKind::Row {
            items,
            is_brace_scope,
            edit_zone,
        } => {
            let mut changed = false;
            let mut next_items = Vec::with_capacity(items.len());
            for it in items.iter() {
                let mapped_n = map_opname_node(&it.node);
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

async fn eval_operatorname(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_OPERATORNAME, host);
    let marker = host.open_node(ElementId(1174), RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let starred = eat_optional_star(host).is_some();
    let lims = if starred {
        SemLimits::AutoDisp
    } else {
        SemLimits::Side
    };

    let st = host.active_style();
    if !st.bold_mode
        && let Some((word_label, arg_sp)) = try_eat_plain_opname(host)
    {
        let tot_sp = cmd_sp.cover(arg_sp);
        let node = Arc::new(SemanticNode::new(
            tot_sp.len,
            SemanticKind::OpAtom {
                large_ch: None,
                small_ch: None,
                label: Some(word_label),
                body: None,
                limits: lims,
            },
        ));
        host.close_node(marker, Some(&node));
        return Some(SemanticItem {
            rel_src_start: tot_sp.rel_start,
            src_len: tot_sp.len,
            node,
        });
    }

    let mut op_style = st;
    op_style.in_text = false;
    op_style.font = FontChoice::Roman;
    let mut body = host
        .parse_math_field(&SLOT_ARG_0, &cs_display, Some(op_style))
        .await;
    body.node = map_opname_node(&body.node);
    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::OpAtom {
            large_ch: None,
            small_ch: None,
            label: None,
            body: Some(rebind_child(body, cmd_sp.rel_start)),
            limits: lims,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

static ELEM_OPERATORNAME: ElementSpec = ElementSpec {
    id: ElementId(1174),
    debug_name: "operatorname",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("operatorname")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_operatorname),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ── `\bmod`, `\pmod`, `\mod`, `\pod` (`1175..1182`) ─────────────────────────

fn make_mod_letters(host: &Host<'_, '_>, span_len: u32) -> Vec<SemanticItem> {
    let mut rm_st = host.active_style();
    rm_st.in_text = false;
    rm_st.font = FontChoice::Roman;
    "mod"
        .chars()
        .map(|ch| {
            (host.registry().hooks.build_styled_symbol)(
                ch,
                SemAtomClass::Ord,
                SymKind::Letter,
                rm_st,
                RelSpan::new(0, 0),
            )
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|mut it| {
            it.src_len = span_len;
            it
        })
        .collect()
}

fn eval_bmod(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let mod_letters = make_mod_letters(host, 0);

    let k1 = SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(mu_dim(1)))),
    };
    let k5 = SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(mu_dim(5)))),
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
        src_len: sp.len,
        node: Arc::new(SemanticNode::new(
            sp.len,
            SemanticKind::Row {
                items: mod_letters.into(),
                is_brace_scope: true,
                edit_zone: false,
            },
        )),
    };
    let bin_mod = SemanticItem {
        rel_src_start: 0,
        src_len: sp.len,
        node: Arc::new(SemanticNode::new(
            sp.len,
            SemanticKind::ClassOverride {
                class: SemAtomClass::Bin,
                body: mod_word,
            },
        )),
    };
    let pen900 = SemanticItem {
        rel_src_start: sp.len,
        src_len: 0,
        node: Arc::new(SemanticNode::new(0, SemanticKind::Penalty(900))),
    };
    let mc_end = SemanticItem {
        rel_src_start: sp.len,
        src_len: 0,
        node: Arc::clone(&mc.node),
    };
    let node = Arc::new(SemanticNode::new(
        sp.len,
        SemanticKind::Row {
            items: Arc::from([mc, bin_mod, pen900, mc_end]),
            is_brace_scope: false,
            edit_zone: false,
        },
    ));
    host.close_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node,
    })
}

async fn eval_pmod_family(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let cs_display = site.display_name(spec, host);
    let is_mod = matches!(site.elem_id.0, 1179 | 1180);
    let is_pod = matches!(site.elem_id.0, 1181 | 1182);
    let has_parens = !is_mod;
    let has_mod_word = !is_pod;

    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let arg = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let end_rel = (arg.rel_src_start + arg.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let (disp_mu, non_disp_mu) = if is_mod { (18, 12) } else { (18, 8) };
    let mut seq = Vec::with_capacity(7);
    seq.push(SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(0, SemanticKind::Penalty(0))),
    });
    let d_kern = SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(mu_dim(disp_mu)))),
    };
    let t_kern = SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::Kern(mu_dim(non_disp_mu)),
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
    if has_parens {
        seq.push(make_sym_item(
            host,
            '(',
            SemAtomClass::Open,
            SymKind::Fixed,
            RelSpan::new(0, 0),
        ));
    }
    if has_mod_word {
        let mod_letters = make_mod_letters(host, 0);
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
            node: Arc::new(SemanticNode::new(0, SemanticKind::Kern(mu_dim(6)))),
        });
    }
    seq.push(rebind_child(arg, cmd_sp.rel_start));
    if has_parens {
        seq.push(make_sym_item(
            host,
            ')',
            SemAtomClass::Close,
            SymKind::Fixed,
            RelSpan::new(0, 0),
        ));
    }

    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: seq.into(),
            is_brace_scope: false,
            edit_zone: true,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

static ELEM_BMOD_BASE: ElementSpec = ElementSpec {
    id: ElementId(1175),
    debug_name: "bmod",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("bmod")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_bmod),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_BMOD_AMS: ElementSpec = ElementSpec {
    id: ElementId(1176),
    debug_name: "bmod",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("bmod")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_bmod),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

macro_rules! def_pmod_spec {
    ($static_ident:ident, $id:literal, $pkg:expr, $cs:literal) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_pmod_family),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_pmod_spec!(ELEM_PMOD_BASE, 1177, PKG_BASE, "pmod");
def_pmod_spec!(ELEM_PMOD_AMS, 1178, PKG_AMS, "pmod");
def_pmod_spec!(ELEM_MOD_BASE, 1179, PKG_BASE, "mod");
def_pmod_spec!(ELEM_MOD_AMS, 1180, PKG_AMS, "mod");
def_pmod_spec!(ELEM_POD_BASE, 1181, PKG_BASE, "pod");
def_pmod_spec!(ELEM_POD_AMS, 1182, PKG_AMS, "pod");

// ── `\mathchoice{D}{T}{S}{SS}` (`1183`) & `\pmb{math}` (`1184..1185`) ───────

const SLOT_ARG_3: SlotSpec = SlotSpec {
    role: RoleTag(12),
    name: "arg4",
    kind: SlotKind::MandMath,
    optional: false,
};

async fn eval_mathchoice(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_MATHCHOICE, host);
    let marker = host.open_node(ElementId(1183), RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let d = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let t = host.parse_math_field(&SLOT_ARG_1, &cs_display, None).await;
    let s = host.parse_math_field(&SLOT_ARG_2, &cs_display, None).await;
    let ss = host.parse_math_field(&SLOT_ARG_3, &cs_display, None).await;

    let end_rel = (ss.rel_src_start + ss.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::MathChoice {
            choices: Box::new([
                rebind_child(d, cmd_sp.rel_start),
                rebind_child(t, cmd_sp.rel_start),
                rebind_child(s, cmd_sp.rel_start),
                rebind_child(ss, cmd_sp.rel_start),
            ]),
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

static ELEM_MATHCHOICE: ElementSpec = ElementSpec {
    id: ElementId(1183),
    debug_name: "mathchoice",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("mathchoice")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0, SLOT_ARG_1, SLOT_ARG_2, SLOT_ARG_3],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_mathchoice),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

fn zero_span_clone(node: &Arc<SemanticNode>) -> Arc<SemanticNode> {
    match &node.kind {
        SemanticKind::Row {
            items,
            is_brace_scope,
            edit_zone,
        } => {
            let next: Vec<SemanticItem> = items
                .iter()
                .map(|it| SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: zero_span_clone(&it.node),
                })
                .collect();
            Arc::new(SemanticNode::new(
                0,
                SemanticKind::Row {
                    items: next.into(),
                    is_brace_scope: *is_brace_scope,
                    edit_zone: *edit_zone,
                },
            ))
        }
        other => Arc::new(SemanticNode::new(0, other.clone())),
    }
}

async fn eval_pmb(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let body = host.parse_math_field(&SLOT_ARG_0, &cs_display, None).await;
    let end_rel = (body.rel_src_start + body.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);

    let class = match crate::enclose_util::centered_class(&body.node) {
        c @ (SemAtomClass::Rel | SemAtomClass::Bin) => c,
        _ => SemAtomClass::Ord,
    };
    let shadow_node = zero_span_clone(&body.node);
    let make_lap = |n: Arc<SemanticNode>| SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::Lap {
                align: ColPlacement::Start,
                body: SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: n,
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
    let rebased_body = rebind_child(body, cmd_sp.rel_start);
    let row_node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: Arc::from([copy1, copy2, rebased_body]),
            is_brace_scope: true,
            edit_zone: true,
        },
    ));
    let node = if class != SemAtomClass::Ord {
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
    } else {
        row_node
    };
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

static ELEM_PMB_BASE: ElementSpec = ElementSpec {
    id: ElementId(1184),
    debug_name: "pmb",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("pmb")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_pmb),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_PMB_AMS: ElementSpec = ElementSpec {
    id: ElementId(1185),
    debug_name: "pmb",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("pmb")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_pmb),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ── Compound Fixed Macros (`\TeX`, `\LaTeX`, `\And`, `\colon`, `\iff`, `\implies`, `\impliedby`, `\idotsint`, `\varlim*`, `\smallint`, `\$`, `\_`) ──

async fn eval_compound_symbol(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    if site.elem_id.0 == 1193 {
        // `\idotsint` -> `OpAtom { body: \int\cdots\int, limits: Side }`
        let mut inner = eval_inline_tex_item(host, r"\int\cdots\int", sp).await;
        inner.rel_src_start = 0;
        let node = Arc::new(SemanticNode::new(
            sp.len,
            SemanticKind::OpAtom {
                large_ch: None,
                small_ch: None,
                label: None,
                body: Some(inner),
                limits: SemLimits::Side,
            },
        ));
        host.close_node(marker, Some(&node));
        return Some(SemanticItem {
            rel_src_start: sp.rel_start,
            src_len: sp.len,
            node,
        });
    }
    let tex = match site.elem_id.0 {
        1186 => r"\mathrm{T\kern-.14em\lower.5ex{E}\kern-.115em X}",
        1187 => r"\mathrm{L\kern-.325em\raise.21em{\scriptstyle{A}}\kern-.17em\TeX}",
        1188 => r"\;\text{\&}\;",
        1189 | 1198 => r"\mskip2mu\mathpunct{}\nonscript\mkern-3mu{:}\mskip6mu",
        1190 => r"\;\Longleftrightarrow\;",
        1191 => r"\;\Longrightarrow\;",
        1192 => r"\;\Longleftarrow\;",
        1194 => r"\mathop{\underline{\mathrm{lim}}}",
        1195 => r"\mathop{\overline{\mathrm{lim}}}",
        1196 => r"\mathop{\underrightarrow{\mathrm{lim}}}",
        _ => r"\mathop{\underleftarrow{\mathrm{lim}}}",
    };
    let item = eval_inline_tex_item(host, tex, sp).await;
    host.close_node(marker, Some(&item.node));
    Some(item)
}

macro_rules! def_compound_spec {
    ($static_ident:ident, $id:literal, $pkg:expr, $cs:literal) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_compound_symbol),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_compound_spec!(ELEM_TEX, 1186, PKG_BASE, "TeX");
def_compound_spec!(ELEM_LATEX, 1187, PKG_BASE, "LaTeX");
def_compound_spec!(ELEM_AND, 1188, PKG_BASE, "And");
def_compound_spec!(ELEM_COLON_AMS, 1189, PKG_AMS, "colon");
def_compound_spec!(ELEM_IFF, 1190, PKG_BASE, "iff");
def_compound_spec!(ELEM_IMPLIES, 1191, PKG_AMS, "implies");
def_compound_spec!(ELEM_IMPLIEDBY, 1192, PKG_AMS, "impliedby");
def_compound_spec!(ELEM_IDOTSINT, 1193, PKG_AMS, "idotsint");
def_compound_spec!(ELEM_VARLIMINF, 1194, PKG_AMS, "varliminf");
def_compound_spec!(ELEM_VARLIMSUP, 1195, PKG_AMS, "varlimsup");
def_compound_spec!(ELEM_VARINJLIM, 1196, PKG_AMS, "varinjlim");
def_compound_spec!(ELEM_VARPROJLIM, 1197, PKG_AMS, "varprojlim");
def_compound_spec!(ELEM_COLON_BASE, 1198, PKG_BASE, "colon");

static ELEM_SMALLINT: ElementSpec = ElementSpec {
    id: ElementId(1199),
    debug_name: "smallint",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("smallint")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::FastLargeOp {
        large: None,
        small: Some('\u{222B}'),
        limits: SemLimits::Side,
    },
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_ESC_DOLLAR: ElementSpec = ElementSpec {
    id: ElementId(1200),
    debug_name: "$",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("$")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::FastSymbol {
        ch: '$',
        class: SemAtomClass::Ord,
        sym_kind: SymKind::Fixed,
    },
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_ESC_UNDERSCORE: ElementSpec = ElementSpec {
    id: ElementId(1201),
    debug_name: "_",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("_")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::FastSymbol {
        ch: '_',
        class: SemAtomClass::Ord,
        sym_kind: SymKind::Fixed,
    },
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ============================================================================
// 8. Font & Symbol Extension Packages (`bbm`, `dsfont`, `gensymb`, `bboldx`)
// ============================================================================

#[derive(Clone, Debug, Default)]
struct RootBbmVersionState {
    bold: bool,
}

async fn eval_mathversion(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let cs_display = site.display_name(&ELEM_MATHVERSION, host);
    let marker = host.open_node(ElementId(1233), RoleTag::ROOT, LexMode::Math);
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let Some((ver, _)) =
        read_raw_arg_text_checked(host, &cs_display, RoleTag::ARG_0, SemTokClass::Plain).await
    else {
        host.close_node(marker, None);
        return None;
    };
    host.root_state_mut::<RootBbmVersionState>().bold = ver.trim() == "bold";
    host.close_node(marker, None);
    None
}

fn remap_double_struck_node(
    node: &Arc<SemanticNode>,
    cmd_name: &str,
    bbm_bold: bool,
    ds_sans: bool,
    bfbb: bool,
    light: bool,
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
                    font_pkgs::map_bbm_char(cmd_name, *raw_ch, bbm_bold)
                }
                "mathds" => font_pkgs::map_dsfont_char(*raw_ch, ds_sans),
                _ => {
                    font_pkgs::map_bboldx_mathbb_char(*raw_ch, cmd_name == "mathbfbb", bfbb, light)
                }
            };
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
                    node: remap_double_struck_node(
                        &it.node, cmd_name, bbm_bold, ds_sans, bfbb, light,
                    ),
                })
                .collect();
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

async fn eval_font_pkg_ds_wrapper(
    host: &mut Host<'_, '_>,
    site: TriggerSite,
) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let cs_display = site.display_name(spec, host);
    let marker = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    let mut sub_st = host.active_style();
    sub_st.in_text = false;
    sub_st.font = FontChoice::DoubleStruck;
    let mut arg = host
        .parse_math_field(&SLOT_ARG_0, &cs_display, Some(sub_st))
        .await;

    let bbm_bold = host
        .root_state::<RootBbmVersionState>()
        .is_some_and(|s| s.bold);
    let ds_sans = host
        .config_options()
        .get("dsfont")
        .and_then(OptValue::as_map)
        .and_then(|o| o.get("sans"))
        .is_some_and(OptValue::truthy);
    let (bfbb, light) = {
        let sub = host
            .config_options()
            .get("bboldx")
            .and_then(OptValue::as_map);
        let b = sub
            .and_then(|o| o.get("bfbb"))
            .is_some_and(OptValue::truthy);
        let l = sub
            .and_then(|o| o.get("light"))
            .is_some_and(OptValue::truthy);
        (b, l)
    };

    arg.node = remap_double_struck_node(&arg.node, spec.debug_name, bbm_bold, ds_sans, bfbb, light);
    let end_rel = (arg.rel_src_start + arg.src_len).max(cmd_sp.end());
    let total_len = end_rel.saturating_sub(cmd_sp.rel_start);
    let arg_is_braced = matches!(
        arg.node.kind,
        SemanticKind::Row {
            is_brace_scope: true,
            ..
        }
    );
    let node = Arc::new(SemanticNode::new(
        total_len,
        SemanticKind::Row {
            items: Arc::from([rebind_child(arg, cmd_sp.rel_start)]),
            is_brace_scope: false,
            edit_zone: arg_is_braced,
        },
    ));
    host.close_node(marker, Some(&node));
    Some(SemanticItem {
        rel_src_start: cmd_sp.rel_start,
        src_len: total_len,
        node,
    })
}

macro_rules! def_ds_pkg_wrapper {
    ($static_ident:ident, $id:literal, $pkg:expr, $cs:literal) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: $pkg,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[SLOT_ARG_0],
            doc: ElementDoc::EMPTY,
            dispatch: stacked_element!(eval_font_pkg_ds_wrapper),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_ds_pkg_wrapper!(ELEM_MATHBBM, 1230, PKG_BBM, "mathbbm");
def_ds_pkg_wrapper!(ELEM_MATHBBMSS, 1231, PKG_BBM, "mathbbmss");
def_ds_pkg_wrapper!(ELEM_MATHBBMTT, 1232, PKG_BBM, "mathbbmtt");

static ELEM_MATHVERSION: ElementSpec = ElementSpec {
    id: ElementId(1233),
    debug_name: "mathversion",
    package: PKG_BBM,
    triggers: &[TriggerPattern::ControlSeq("mathversion")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..ElementAlgebra::PURE_ATOM
    },
    slots: &[SLOT_ARG_0],
    doc: ElementDoc::EMPTY,
    dispatch: stacked_element!(eval_mathversion),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

pub(crate) static BBM_ELEMENTS: &[&ElementSpec] = &[
    &ELEM_MATHBBM,
    &ELEM_MATHBBMSS,
    &ELEM_MATHBBMTT,
    &ELEM_MATHVERSION,
];

def_ds_pkg_wrapper!(ELEM_MATHDS, 1235, PKG_DSFONT, "mathds");
pub(crate) static DSFONT_ELEMENTS: &[&ElementSpec] = &[&ELEM_MATHDS];

// ── `PKG_GENSYMB` (`1240..1245`) ────────────────────────────────────────────

macro_rules! def_gensymb_spec {
    ($static_ident:ident, $id:literal, $cs:literal, $ch:literal) => {
        static $static_ident: ElementSpec = ElementSpec {
            id: ElementId($id),
            debug_name: $cs,
            package: PKG_GENSYMB,
            triggers: &[TriggerPattern::ControlSeq($cs)],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[],
            doc: ElementDoc::EMPTY,
            dispatch: ElementDispatch::FastSymbol {
                ch: $ch,
                class: SemAtomClass::Ord,
                sym_kind: SymKind::Fixed,
            },
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
    };
}

def_gensymb_spec!(ELEM_GENSYMB_CELSIUS, 1240, "celsius", '\u{2103}');
def_gensymb_spec!(ELEM_GENSYMB_DEGREE, 1241, "degree", '\u{00B0}');
def_gensymb_spec!(ELEM_GENSYMB_MICRO, 1242, "micro", '\u{00B5}');
def_gensymb_spec!(ELEM_GENSYMB_OHM, 1243, "ohm", '\u{2126}');
def_gensymb_spec!(ELEM_GENSYMB_PERTHOUSAND, 1244, "perthousand", '\u{2030}');

pub(crate) static GENSYMB_ELEMENTS: &[&ElementSpec] = &[
    &ELEM_GENSYMB_CELSIUS,
    &ELEM_GENSYMB_DEGREE,
    &ELEM_GENSYMB_MICRO,
    &ELEM_GENSYMB_OHM,
    &ELEM_GENSYMB_PERTHOUSAND,
];

// ── `PKG_BBOLDX` (`1300..1390`, 90 elements) ────────────────────────────────

def_ds_pkg_wrapper!(ELEM_BBOLDX_MATHBB, 1300, PKG_BBOLDX, "mathbb");
def_ds_pkg_wrapper!(ELEM_BBOLDX_MATHBFBB, 1301, PKG_BBOLDX, "mathbfbb");

const BBOLDX_SYM_NAMES: [&str; 88] = [
    "bbDelta",
    "bbGamma",
    "bbLambda",
    "bbLangle",
    "bbLbrack",
    "bbLparen",
    "bbOmega",
    "bbPhi",
    "bbPi",
    "bbPsi",
    "bbRangle",
    "bbRbrack",
    "bbRparen",
    "bbSigma",
    "bbTheta",
    "bbUpsilon",
    "bbXi",
    "bbalpha",
    "bbbeta",
    "bbchi",
    "bbdelta",
    "bbdotlessi",
    "bbdotlessj",
    "bbepsilon",
    "bbeta",
    "bbgamma",
    "bbiota",
    "bbkappa",
    "bblambda",
    "bbmu",
    "bbnu",
    "bbomega",
    "bbphi",
    "bbpi",
    "bbpsi",
    "bbrho",
    "bbsigma",
    "bbtau",
    "bbtheta",
    "bbupsilon",
    "bbxi",
    "bbzeta",
    "bfbbDelta",
    "bfbbGamma",
    "bfbbLambda",
    "bfbbLangle",
    "bfbbLbrack",
    "bfbbLparen",
    "bfbbOmega",
    "bfbbPhi",
    "bfbbPi",
    "bfbbPsi",
    "bfbbRangle",
    "bfbbRbrack",
    "bfbbRparen",
    "bfbbSigma",
    "bfbbTheta",
    "bfbbUpsilon",
    "bfbbXi",
    "bfbbalpha",
    "bfbbbeta",
    "bfbbchi",
    "bfbbdelta",
    "bfbbdotlessi",
    "bfbbdotlessj",
    "bfbbepsilon",
    "bfbbeta",
    "bfbbgamma",
    "bfbbiota",
    "bfbbkappa",
    "bfbblambda",
    "bfbbmu",
    "bfbbnu",
    "bfbbomega",
    "bfbbphi",
    "bfbbpi",
    "bfbbpsi",
    "bfbbrho",
    "bfbbsigma",
    "bfbbtau",
    "bfbbtheta",
    "bfbbupsilon",
    "bfbbxi",
    "bfbbzeta",
    "imathbb",
    "imathbfbb",
    "jmathbb",
    "jmathbfbb",
];

fn eval_bboldx_math_sym(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let m = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let (bfbb, light) = {
        let sub = host
            .config_options()
            .get("bboldx")
            .and_then(OptValue::as_map);
        let b = sub
            .and_then(|o| o.get("bfbb"))
            .is_some_and(OptValue::truthy);
        let l = sub
            .and_then(|o| o.get("light"))
            .is_some_and(OptValue::truthy);
        (b, l)
    };
    let (s, cls, _) = font_pkgs::lookup_bboldx_math_symbol(spec.debug_name, bfbb, light)?;
    let ch = s.chars().next().unwrap_or('\u{FFFD}');
    let node = Arc::new(SemanticNode::new(
        sp.len,
        SemanticKind::Sym {
            raw_ch: ch,
            styled_ch: ch,
            font: FontChoice::DoubleStruck,
            bold_mode: false,
            in_text: false,
            class: cls,
        },
    ));
    host.close_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node,
    })
}

const fn build_bboldx_triggers() -> [[TriggerPattern; 1]; 88] {
    let mut out = [[TriggerPattern::ControlSeq(""); 1]; 88];
    let mut i = 0usize;
    while i < 88 {
        out[i] = [TriggerPattern::ControlSeq(BBOLDX_SYM_NAMES[i])];
        i += 1;
    }
    out
}

static BBOLDX_SYM_TRIGGERS: [[TriggerPattern; 1]; 88] = build_bboldx_triggers();

const fn dummy_spec() -> ElementSpec {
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
        dispatch: ElementDispatch::Sync(eval_bboldx_math_sym),
        finalize_split: None,
        lsp: ElementLspHooks::NONE,
    }
}

const fn build_bboldx_specs() -> [ElementSpec; 88] {
    let mut out = [const { dummy_spec() }; 88];
    let mut i = 0usize;
    while i < 88 {
        out[i] = ElementSpec {
            id: ElementId(1302 + i as u16),
            debug_name: BBOLDX_SYM_NAMES[i],
            package: PKG_BBOLDX,
            triggers: &BBOLDX_SYM_TRIGGERS[i],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: ElementAlgebra::PURE_ATOM,
            slots: &[],
            doc: ElementDoc::EMPTY,
            dispatch: ElementDispatch::Sync(eval_bboldx_math_sym),
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
        i += 1;
    }
    out
}

static BBOLDX_SYM_SPECS: [ElementSpec; 88] = build_bboldx_specs();

const fn build_bboldx_refs() -> [&'static ElementSpec; 90] {
    let mut out = [&ELEM_BBOLDX_MATHBB; 90];
    out[0] = &ELEM_BBOLDX_MATHBB;
    out[1] = &ELEM_BBOLDX_MATHBFBB;
    let mut i = 0usize;
    while i < 88 {
        out[2 + i] = &BBOLDX_SYM_SPECS[i];
        i += 1;
    }
    out
}

static BBOLDX_REFS: [&ElementSpec; 90] = build_bboldx_refs();
pub(crate) static BBOLDX_ELEMENTS: &[&ElementSpec] = &BBOLDX_REFS;

// ============================================================================
// 9. Compile-Time Pre-Indexed Symbol & Operator Arrays (`INV-8`, Zero Globals)
// ============================================================================

const UPGREEK_SYM_NAMES: &[&str] = &[
    "Updelta",
    "Upgamma",
    "Uplambda",
    "Upomega",
    "Upphi",
    "Uppi",
    "Uppsi",
    "Upsigma",
    "Uptheta",
    "Upupsilon",
    "Upxi",
    "upalpha",
    "upbeta",
    "upchi",
    "updelta",
    "upepsilon",
    "upeta",
    "upgamma",
    "upiota",
    "upkappa",
    "uplambda",
    "upmu",
    "upnu",
    "upomega",
    "upomicron",
    "upphi",
    "uppi",
    "uppsi",
    "uprho",
    "upsigma",
    "uptau",
    "uptheta",
    "upupsilon",
    "upvarepsilon",
    "upvarphi",
    "upvarpi",
    "upvarrho",
    "upvarsigma",
    "upvartheta",
    "upxi",
    "upzeta",
];

const GENSYMB_SYM_NAMES: &[&str] = &["celsius", "degree", "micro", "ohm", "perthousand"];

const AMS_SYM_NAMES: &[&str] = &[
    "Bbbk",
    "Box",
    "Bumpeq",
    "Cap",
    "Cup",
    "Diamond",
    "Doteq",
    "Finv",
    "Game",
    "Join",
    "Lleftarrow",
    "Lsh",
    "Rrightarrow",
    "Rsh",
    "Subset",
    "Supset",
    "Vdash",
    "Vvdash",
    "approxeq",
    "backepsilon",
    "backprime",
    "backsim",
    "backsimeq",
    "barwedge",
    "because",
    "beth",
    "between",
    "bigstar",
    "blacklozenge",
    "blacksquare",
    "blacktriangle",
    "blacktriangledown",
    "blacktriangleleft",
    "blacktriangleright",
    "boxdot",
    "boxminus",
    "boxplus",
    "boxtimes",
    "bumpeq",
    "centerdot",
    "checkmark",
    "circeq",
    "circlearrowleft",
    "circlearrowright",
    "circledR",
    "circledS",
    "circledast",
    "circledcirc",
    "circleddash",
    "complement",
    "curlyeqprec",
    "curlyeqsucc",
    "curlyvee",
    "curlywedge",
    "curvearrowleft",
    "curvearrowright",
    "daleth",
    "dashleftarrow",
    "dashrightarrow",
    "diagdown",
    "diagup",
    "digamma",
    "divideontimes",
    "doteqdot",
    "dotplus",
    "doublebarwedge",
    "doublecap",
    "doublecup",
    "downdownarrows",
    "downharpoonleft",
    "downharpoonright",
    "eqcirc",
    "eqsim",
    "eqslantgtr",
    "eqslantless",
    "eth",
    "fallingdotseq",
    "geqq",
    "geqslant",
    "ggg",
    "gggtr",
    "gimel",
    "gnapprox",
    "gneq",
    "gneqq",
    "gnsim",
    "gtrapprox",
    "gtrdot",
    "gtreqless",
    "gtreqqless",
    "gtrless",
    "gtrsim",
    "gvertneqq",
    "hslash",
    "intercal",
    "lVert",
    "leadsto",
    "leftarrowtail",
    "leftleftarrows",
    "leftrightarrows",
    "leftrightharpoons",
    "leftrightsquigarrow",
    "leftthreetimes",
    "leqq",
    "leqslant",
    "lessapprox",
    "lessdot",
    "lesseqgtr",
    "lesseqqgtr",
    "lessgtr",
    "lesssim",
    "lhd",
    "llcorner",
    "lll",
    "llless",
    "lnapprox",
    "lneq",
    "lneqq",
    "lnsim",
    "looparrowleft",
    "looparrowright",
    "lozenge",
    "lrcorner",
    "ltimes",
    "lvert",
    "lvertneqq",
    "maltese",
    "measuredangle",
    "mho",
    "multimap",
    "nLeftarrow",
    "nLeftrightarrow",
    "nRightarrow",
    "nVDash",
    "nVdash",
    "ncong",
    "nexists",
    "ngeq",
    "ngeqq",
    "ngeqslant",
    "ngtr",
    "nleftarrow",
    "nleftrightarrow",
    "nleq",
    "nleqq",
    "nleqslant",
    "nless",
    "nmid",
    "nparallel",
    "nprec",
    "npreceq",
    "nrightarrow",
    "nshortmid",
    "nshortparallel",
    "nsim",
    "nsubseteq",
    "nsubseteqq",
    "nsucc",
    "nsucceq",
    "nsupseteq",
    "nsupseteqq",
    "ntriangleleft",
    "ntrianglelefteq",
    "ntriangleright",
    "ntrianglerighteq",
    "nvDash",
    "nvdash",
    "pitchfork",
    "precapprox",
    "preccurlyeq",
    "precnapprox",
    "precneqq",
    "precnsim",
    "precsim",
    "rVert",
    "restriction",
    "rhd",
    "rightarrowtail",
    "rightleftarrows",
    "rightleftharpoons",
    "rightrightarrows",
    "rightsquigarrow",
    "rightthreetimes",
    "risingdotseq",
    "rtimes",
    "rvert",
    "shortmid",
    "shortparallel",
    "smallfrown",
    "smallsetminus",
    "smallsmile",
    "sphericalangle",
    "sqsubset",
    "sqsupset",
    "square",
    "subseteqq",
    "subsetneq",
    "subsetneqq",
    "succapprox",
    "succcurlyeq",
    "succnapprox",
    "succneqq",
    "succnsim",
    "succsim",
    "supseteqq",
    "supsetneq",
    "supsetneqq",
    "therefore",
    "thickapprox",
    "thicksim",
    "triangledown",
    "trianglelefteq",
    "triangleq",
    "trianglerighteq",
    "twoheadleftarrow",
    "twoheadrightarrow",
    "ulcorner",
    "unlhd",
    "unrhd",
    "upharpoonleft",
    "upharpoonright",
    "upuparrows",
    "urcorner",
    "vDash",
    "varDelta",
    "varGamma",
    "varLambda",
    "varOmega",
    "varPhi",
    "varPi",
    "varPsi",
    "varSigma",
    "varTheta",
    "varUpsilon",
    "varXi",
    "varkappa",
    "varnothing",
    "varpropto",
    "varsubsetneq",
    "varsubsetneqq",
    "varsupsetneq",
    "varsupsetneqq",
    "vartriangle",
    "vartriangleleft",
    "vartriangleright",
    "veebar",
    "yen",
];

const BASE_DUAL_MODE_SYM_NAMES: &[&str] = &[
    "#", "%", "&", "AA", "S", "dagger", "ddagger", "ldots", "vdots", "{", "}",
];

#[inline]
const fn is_base_table_symbol(name: &str) -> bool {
    if const_str_eq(name, "lparen")
        || const_str_eq(name, "rparen")
        || const_str_eq(name, "And")
        || const_str_eq(name, "colon")
        || const_str_eq(name, "smallint")
    {
        return false;
    }
    if const_in_sorted_list(UPGREEK_SYM_NAMES, name)
        || const_in_sorted_list(GENSYMB_SYM_NAMES, name)
    {
        return false;
    }
    if const_str_eq(name, "rightleftharpoons") {
        return true;
    }
    !const_in_sorted_list(AMS_SYM_NAMES, name)
}

const fn count_base_table_symbols() -> usize {
    let mut n = 0usize;
    let mut i = 0usize;
    while i < SYMBOLS.len() {
        if is_base_table_symbol(SYMBOLS[i].0) {
            n += 1;
        }
        i += 1;
    }
    n
}

const BASE_SYM_COUNT: usize = count_base_table_symbols();
const AMS_SYM_COUNT: usize = AMS_SYM_NAMES.len();
const UPGREEK_SYM_COUNT: usize = UPGREEK_SYM_NAMES.len();

const fn build_base_sym_triggers() -> [[TriggerPattern; 1]; BASE_SYM_COUNT] {
    let mut out = [[TriggerPattern::ControlSeq(""); 1]; BASE_SYM_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < SYMBOLS.len() {
        if is_base_table_symbol(SYMBOLS[i].0) {
            out[w] = [TriggerPattern::ControlSeq(SYMBOLS[i].0)];
            w += 1;
        }
        i += 1;
    }
    out
}

static BASE_SYM_TRIGGERS: [[TriggerPattern; 1]; BASE_SYM_COUNT] = build_base_sym_triggers();

const fn build_base_sym_specs() -> [ElementSpec; BASE_SYM_COUNT] {
    let mut out = [const { dummy_spec() }; BASE_SYM_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < SYMBOLS.len() {
        let (name, ch, ac, kind) = SYMBOLS[i];
        if is_base_table_symbol(name) {
            let modes = if const_in_sorted_list(BASE_DUAL_MODE_SYM_NAMES, name) {
                ModeMask::MATH_AND_TEXT
            } else {
                ModeMask::MATH
            };
            out[w] = ElementSpec {
                id: ElementId(1500 + w as u16),
                debug_name: name,
                package: PKG_BASE,
                triggers: &BASE_SYM_TRIGGERS[w],
                active_modes: modes,
                role: ElementRole::Atom,
                algebra: ElementAlgebra::PURE_ATOM,
                slots: &[],
                doc: ElementDoc::EMPTY,
                dispatch: ElementDispatch::FastSymbol {
                    ch,
                    class: conv_atom_class(ac),
                    sym_kind: kind,
                },
                finalize_split: None,
                lsp: ElementLspHooks::NONE,
            };
            w += 1;
        }
        i += 1;
    }
    out
}

static BASE_SYM_SPECS: [ElementSpec; BASE_SYM_COUNT] = build_base_sym_specs();

const fn build_ams_sym_triggers() -> [[TriggerPattern; 1]; AMS_SYM_COUNT] {
    let mut out = [[TriggerPattern::ControlSeq(""); 1]; AMS_SYM_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < SYMBOLS.len() {
        if const_in_sorted_list(AMS_SYM_NAMES, SYMBOLS[i].0) {
            out[w] = [TriggerPattern::ControlSeq(SYMBOLS[i].0)];
            w += 1;
        }
        i += 1;
    }
    assert!(w == AMS_SYM_COUNT);
    out
}

static AMS_SYM_TRIGGERS: [[TriggerPattern; 1]; AMS_SYM_COUNT] = build_ams_sym_triggers();

const fn build_ams_sym_specs() -> [ElementSpec; AMS_SYM_COUNT] {
    let mut out = [const { dummy_spec() }; AMS_SYM_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < SYMBOLS.len() {
        let (name, ch, ac, kind) = SYMBOLS[i];
        if const_in_sorted_list(AMS_SYM_NAMES, name) {
            out[w] = ElementSpec {
                id: ElementId(2100 + w as u16),
                debug_name: name,
                package: PKG_AMS,
                triggers: &AMS_SYM_TRIGGERS[w],
                active_modes: ModeMask::MATH,
                role: ElementRole::Atom,
                algebra: ElementAlgebra::PURE_ATOM,
                slots: &[],
                doc: ElementDoc::EMPTY,
                dispatch: ElementDispatch::FastSymbol {
                    ch,
                    class: conv_atom_class(ac),
                    sym_kind: kind,
                },
                finalize_split: None,
                lsp: ElementLspHooks::NONE,
            };
            w += 1;
        }
        i += 1;
    }
    out
}

static AMS_SYM_SPECS: [ElementSpec; AMS_SYM_COUNT] = build_ams_sym_specs();

const fn build_upgreek_triggers() -> [[TriggerPattern; 1]; UPGREEK_SYM_COUNT] {
    let mut out = [[TriggerPattern::ControlSeq(""); 1]; UPGREEK_SYM_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < SYMBOLS.len() {
        if const_in_sorted_list(UPGREEK_SYM_NAMES, SYMBOLS[i].0) {
            out[w] = [TriggerPattern::ControlSeq(SYMBOLS[i].0)];
            w += 1;
        }
        i += 1;
    }
    assert!(w == UPGREEK_SYM_COUNT);
    out
}

static UPGREEK_TRIGGERS: [[TriggerPattern; 1]; UPGREEK_SYM_COUNT] = build_upgreek_triggers();

const fn build_upgreek_specs() -> [ElementSpec; UPGREEK_SYM_COUNT] {
    let mut out = [const { dummy_spec() }; UPGREEK_SYM_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < SYMBOLS.len() {
        let (name, ch, ac, kind) = SYMBOLS[i];
        if const_in_sorted_list(UPGREEK_SYM_NAMES, name) {
            out[w] = ElementSpec {
                id: ElementId(2600 + w as u16),
                debug_name: name,
                package: PKG_UPGREEK,
                triggers: &UPGREEK_TRIGGERS[w],
                active_modes: ModeMask::MATH,
                role: ElementRole::Atom,
                algebra: ElementAlgebra::PURE_ATOM,
                slots: &[],
                doc: ElementDoc::EMPTY,
                dispatch: ElementDispatch::FastSymbol {
                    ch,
                    class: conv_atom_class(ac),
                    sym_kind: kind,
                },
                finalize_split: None,
                lsp: ElementLspHooks::NONE,
            };
            w += 1;
        }
        i += 1;
    }
    out
}

static UPGREEK_SPECS: [ElementSpec; UPGREEK_SYM_COUNT] = build_upgreek_specs();

const fn build_upgreek_refs() -> [&'static ElementSpec; UPGREEK_SYM_COUNT] {
    let mut out = [&UPGREEK_SPECS[0]; UPGREEK_SYM_COUNT];
    let mut i = 0usize;
    while i < UPGREEK_SYM_COUNT {
        out[i] = &UPGREEK_SPECS[i];
        i += 1;
    }
    out
}

static UPGREEK_REFS: [&ElementSpec; UPGREEK_SYM_COUNT] = build_upgreek_refs();
pub(crate) static UPGREEK_ELEMENTS: &[&ElementSpec] = &UPGREEK_REFS;

// ── Large Operators (`LARGE_OPERATORS`: 20 in `PKG_BASE`, 1 `"iiiint"` in `PKG_AMS`) ──

const BASE_LARGE_OP_COUNT: usize = LARGE_OPERATORS.len() - 1;

const fn build_base_large_op_triggers() -> [[TriggerPattern; 1]; BASE_LARGE_OP_COUNT] {
    let mut out = [[TriggerPattern::ControlSeq(""); 1]; BASE_LARGE_OP_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < LARGE_OPERATORS.len() {
        if !const_str_eq(LARGE_OPERATORS[i].0, "iiiint") {
            out[w] = [TriggerPattern::ControlSeq(LARGE_OPERATORS[i].0)];
            w += 1;
        }
        i += 1;
    }
    out
}

static BASE_LARGE_OP_TRIGGERS: [[TriggerPattern; 1]; BASE_LARGE_OP_COUNT] =
    build_base_large_op_triggers();

const fn build_base_large_op_specs() -> [ElementSpec; BASE_LARGE_OP_COUNT] {
    let mut out = [const { dummy_spec() }; BASE_LARGE_OP_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < LARGE_OPERATORS.len() {
        let (name, ch, lims) = LARGE_OPERATORS[i];
        if !const_str_eq(name, "iiiint") {
            out[w] = ElementSpec {
                id: ElementId(1900 + w as u16),
                debug_name: name,
                package: PKG_BASE,
                triggers: &BASE_LARGE_OP_TRIGGERS[w],
                active_modes: ModeMask::MATH,
                role: ElementRole::Atom,
                algebra: ElementAlgebra::PURE_ATOM,
                slots: &[],
                doc: ElementDoc::EMPTY,
                dispatch: ElementDispatch::FastLargeOp {
                    large: Some(ch),
                    small: None,
                    limits: conv_limits(lims),
                },
                finalize_split: None,
                lsp: ElementLspHooks::NONE,
            };
            w += 1;
        }
        i += 1;
    }
    out
}

static BASE_LARGE_OP_SPECS: [ElementSpec; BASE_LARGE_OP_COUNT] = build_base_large_op_specs();

static ELEM_AMS_IIIINT: ElementSpec = ElementSpec {
    id: ElementId(2500),
    debug_name: "iiiint",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("iiiint")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::FastLargeOp {
        large: Some('\u{2A0C}'),
        small: None,
        limits: SemLimits::Side,
    },
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ── Named Operators (`OPERATOR_NAMES`: 33 in `PKG_BASE`, 2 `"injlim"`/`"projlim"` in `PKG_AMS`) ──

fn eval_named_operator(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let spec = host.registry().element_by_id(site.elem_id)?;
    let m = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::Operator);
    let idx = OPERATOR_NAMES
        .binary_search_by(|(n, ..)| (*n).cmp(spec.debug_name))
        .ok()?;
    let (_, op_text, lims) = OPERATOR_NAMES[idx];
    let node = Arc::new(SemanticNode::new(
        sp.len,
        SemanticKind::OpAtom {
            large_ch: None,
            small_ch: None,
            label: Some(op_text.to_owned()),
            body: None,
            limits: conv_limits(lims),
        },
    ));
    host.close_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: sp.rel_start,
        src_len: sp.len,
        node,
    })
}

const BASE_OPNAME_COUNT: usize = OPERATOR_NAMES.len() - 2;

const fn build_base_opname_triggers() -> [[TriggerPattern; 1]; BASE_OPNAME_COUNT] {
    let mut out = [[TriggerPattern::ControlSeq(""); 1]; BASE_OPNAME_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < OPERATOR_NAMES.len() {
        let name = OPERATOR_NAMES[i].0;
        if !const_str_eq(name, "injlim") && !const_str_eq(name, "projlim") {
            out[w] = [TriggerPattern::ControlSeq(name)];
            w += 1;
        }
        i += 1;
    }
    out
}

static BASE_OPNAME_TRIGGERS: [[TriggerPattern; 1]; BASE_OPNAME_COUNT] =
    build_base_opname_triggers();

const fn build_base_opname_specs() -> [ElementSpec; BASE_OPNAME_COUNT] {
    let mut out = [const { dummy_spec() }; BASE_OPNAME_COUNT];
    let mut w = 0usize;
    let mut i = 0usize;
    while i < OPERATOR_NAMES.len() {
        let name = OPERATOR_NAMES[i].0;
        if !const_str_eq(name, "injlim") && !const_str_eq(name, "projlim") {
            out[w] = ElementSpec {
                id: ElementId(1950 + w as u16),
                debug_name: name,
                package: PKG_BASE,
                triggers: &BASE_OPNAME_TRIGGERS[w],
                active_modes: ModeMask::MATH,
                role: ElementRole::Atom,
                algebra: ElementAlgebra::PURE_ATOM,
                slots: &[],
                doc: ElementDoc::EMPTY,
                dispatch: ElementDispatch::Sync(eval_named_operator),
                finalize_split: None,
                lsp: ElementLspHooks::NONE,
            };
            w += 1;
        }
        i += 1;
    }
    out
}

static BASE_OPNAME_SPECS: [ElementSpec; BASE_OPNAME_COUNT] = build_base_opname_specs();

static ELEM_AMS_INJLIM: ElementSpec = ElementSpec {
    id: ElementId(2510),
    debug_name: "injlim",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("injlim")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_named_operator),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_AMS_PROJLIM: ElementSpec = ElementSpec {
    id: ElementId(2511),
    debug_name: "projlim",
    package: PKG_AMS,
    triggers: &[TriggerPattern::ControlSeq("projlim")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra::PURE_ATOM,
    slots: &[],
    doc: ElementDoc::EMPTY,
    dispatch: ElementDispatch::Sync(eval_named_operator),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

// ============================================================================
// 10. Complete `BASE_ELEMENTS` & `AMS_ELEMENTS` Package Slices
// ============================================================================

static BASE_EXPLICIT_ELEMENTS: &[&ElementSpec] = &[
    // `groups.rs`
    &groups::ELEM_OPEN_BRACE,
    &groups::ELEM_CLOSE_BRACE,
    &groups::ELEM_LEFT,
    &groups::ELEM_MIDDLE,
    &groups::ELEM_RIGHT,
    &groups::ELEM_BIG,
    &groups::ELEM_BIGL,
    &groups::ELEM_BIGR,
    &groups::ELEM_BIGM,
    &groups::ELEM_CAP_BIG,
    &groups::ELEM_CAP_BIGL,
    &groups::ELEM_CAP_BIGR,
    &groups::ELEM_CAP_BIGM,
    &groups::ELEM_BIGG,
    &groups::ELEM_BIGGL,
    &groups::ELEM_BIGGR,
    &groups::ELEM_BIGGM,
    &groups::ELEM_CAP_BIGG,
    &groups::ELEM_CAP_BIGGL,
    &groups::ELEM_CAP_BIGGR,
    &groups::ELEM_CAP_BIGGM,
    // `modifiers.rs`
    &modifiers::ELEM_SUPERSCRIPT,
    &modifiers::ELEM_SUBSCRIPT,
    &modifiers::ELEM_PRIME,
    &modifiers::ELEM_LIMITS,
    &modifiers::ELEM_NOLIMITS,
    &modifiers::ELEM_DISPLAYLIMITS,
    // `fractions.rs`
    &fractions::ELEM_FRAC_BASE,
    &fractions::ELEM_OVER,
    &fractions::ELEM_ATOP,
    &fractions::ELEM_CHOOSE,
    &fractions::ELEM_BRACK,
    &fractions::ELEM_BRACE,
    &fractions::ELEM_ABOVE,
    &fractions::ELEM_OVER_WITH_DELIMS,
    &fractions::ELEM_ATOP_WITH_DELIMS,
    &fractions::ELEM_ABOVE_WITH_DELIMS,
    // `radicals_accents.rs`
    &radicals_accents::ELEM_SQRT,
    &radicals_accents::ELEM_UPROOT,
    &radicals_accents::ELEM_LEFTROOT,
    &radicals_accents::ELEM_ROOT,
    &radicals_accents::ELEM_OF,
    &radicals_accents::ELEM_SKEW,
    &radicals_accents::ELEM_OVERLINE,
    &radicals_accents::ELEM_UNDERLINE,
    &radicals_accents::ELEM_OVERBRACE,
    &radicals_accents::ELEM_UNDERBRACE,
    &radicals_accents::ELEM_OVERPAREN,
    &radicals_accents::ELEM_UNDERPAREN,
    &radicals_accents::ELEM_UNDERLEFTARROW,
    &radicals_accents::ELEM_UNDERRIGHTARROW,
    &radicals_accents::ELEM_UNDERLEFTRIGHTARROW,
    &radicals_accents::ELEM_OVERSET,
    &radicals_accents::ELEM_UNDERSET,
    &radicals_accents::ELEM_OVERUNDERSET,
    &radicals_accents::ELEM_STACKREL,
    &radicals_accents::ELEM_STACKBIN,
    &radicals_accents::ELEM_BUILDREL,
    &radicals_accents::ELEM_HAT,
    &radicals_accents::ELEM_CHECK,
    &radicals_accents::ELEM_TILDE,
    &radicals_accents::ELEM_ACUTE,
    &radicals_accents::ELEM_GRAVE,
    &radicals_accents::ELEM_DOT,
    &radicals_accents::ELEM_DDOT,
    &radicals_accents::ELEM_BREVE,
    &radicals_accents::ELEM_BAR,
    &radicals_accents::ELEM_VEC,
    &radicals_accents::ELEM_DDDOT_BASE,
    &radicals_accents::ELEM_DDDDOT_BASE,
    &radicals_accents::ELEM_WIDEHAT,
    &radicals_accents::ELEM_WIDETILDE,
    &radicals_accents::ELEM_OVERRIGHTARROW,
    &radicals_accents::ELEM_OVERLEFTARROW,
    &radicals_accents::ELEM_OVERLEFTRIGHTARROW,
    // `boxes.rs`
    &boxes::ELEM_BOXED_BASE,
    &boxes::ELEM_FBOX,
    &boxes::ELEM_FRAMEBOX,
    &boxes::ELEM_MAKEBOX,
    &boxes::ELEM_SMASH,
    &boxes::ELEM_PHANTOM,
    &boxes::ELEM_HPHANTOM,
    &boxes::ELEM_VPHANTOM,
    // `text.rs`
    &text::ELEM_TEXT,
    &text::ELEM_MBOX,
    &text::ELEM_HBOX,
    &text::ELEM_TEXTRM,
    &text::ELEM_TEXTNORMAL,
    &text::ELEM_TEXTUP,
    &text::ELEM_TEXTIT,
    &text::ELEM_TEXTBF,
    &text::ELEM_TEXTSF,
    &text::ELEM_TEXTTT,
    &text::ELEM_PARBOX,
    &text::ELEM_MATH_RPAREN_CLOSER,
    // `refs_tags.rs`
    &refs_tags::ELEM_LABEL,
    &refs_tags::ELEM_REF,
    &refs_tags::ELEM_NONUMBER,
    // `symbols_switches.rs` explicit `PKG_BASE` specs
    &ELEM_MATH_TILDE,
    &ELEM_MATH_HASH_ERR,
    &ELEM_MATH_DOLLAR_ERR,
    &ELEM_DISPLAYSTYLE,
    &ELEM_TEXTSTYLE,
    &ELEM_SCRIPTSTYLE,
    &ELEM_SCRIPTSCRIPTSTYLE,
    &ELEM_NONSCRIPT,
    &ELEM_SIZE_CAP_TINY_BASE,
    &ELEM_SIZE_TINY_BASE,
    &ELEM_SIZE_SCRIPTSIZE_BASE,
    &ELEM_SIZE_ALLCAPS_SMALL,
    &ELEM_SIZE_CAP_SMALL,
    &ELEM_SIZE_FOOTNOTESIZE,
    &ELEM_SIZE_SMALL_BASE,
    &ELEM_SIZE_NORMALSIZE_BASE,
    &ELEM_SIZE_LARGE_BASE,
    &ELEM_SIZE_CAP_LARGE_BASE,
    &ELEM_SIZE_ALLCAPS_LARGE_BASE,
    &ELEM_SIZE_HUGE_BASE,
    &ELEM_SIZE_CAP_HUGE_BASE,
    &ELEM_SIZE_ALLCAPS_HUGE_BASE,
    &ELEM_FONT_RM,
    &ELEM_FONT_OLDSTYLE,
    &ELEM_FONT_BF,
    &ELEM_FONT_IT,
    &ELEM_FONT_MIT,
    &ELEM_FONT_CAL,
    &ELEM_FONT_SF,
    &ELEM_FONT_TT,
    &ELEM_MATHRM,
    &ELEM_MATHUP,
    &ELEM_SYMRM,
    &ELEM_SYMUP,
    &ELEM_SYMNORMAL,
    &ELEM_MATHBF,
    &ELEM_MATHBFUP,
    &ELEM_SYMBF,
    &ELEM_SYMBFUP,
    &ELEM_MATHIT,
    &ELEM_SYMIT,
    &ELEM_MATHBFIT,
    &ELEM_SYMBFIT,
    &ELEM_MATHCAL,
    &ELEM_SYMCAL,
    &ELEM_MATHBFCAL,
    &ELEM_SYMBFCAL,
    &ELEM_MATHBFSCR,
    &ELEM_SYMBFSCR,
    &ELEM_MATHSCR,
    &ELEM_SYMSCR,
    &ELEM_MATHFRAK,
    &ELEM_SYMFRAK,
    &ELEM_FRAK,
    &ELEM_MATHBFFRAK,
    &ELEM_SYMBFFRAK,
    &ELEM_MATHBB,
    &ELEM_SYMBB,
    &ELEM_BBB,
    &ELEM_MATHSF,
    &ELEM_MATHSFUP,
    &ELEM_SYMSF,
    &ELEM_SYMSFUP,
    &ELEM_MATHBFSF,
    &ELEM_MATHBFSFUP,
    &ELEM_SYMBFSF,
    &ELEM_SYMBFSFUP,
    &ELEM_MATHBFSFIT,
    &ELEM_SYMBFSFIT,
    &ELEM_MATHSFIT,
    &ELEM_SYMSFIT,
    &ELEM_MATHTT,
    &ELEM_SYMTT,
    &ELEM_MATHNORMAL,
    &ELEM_MATHORD,
    &ELEM_MATHOP,
    &ELEM_MATHBIN,
    &ELEM_MATHREL,
    &ELEM_MATHOPEN,
    &ELEM_MATHCLOSE,
    &ELEM_MATHPUNCT,
    &ELEM_MATHINNER,
    &ELEM_SP_COMMA,
    &ELEM_SP_THINSPACE,
    &ELEM_SP_COLON,
    &ELEM_SP_GT,
    &ELEM_SP_SEMI,
    &ELEM_SP_BANG,
    &ELEM_SP_NEGTHINSPACE,
    &ELEM_SP_ENSPACE,
    &ELEM_SP_QUAD,
    &ELEM_SP_QQUAD,
    &ELEM_SP_SPACE_WORD,
    &ELEM_SP_NBSP_CHAR,
    &ELEM_SP_HFIL,
    &ELEM_SP_HFILL,
    &ELEM_SP_HFILLL,
    &ELEM_SP_CONTROL_SPACE,
    &ELEM_KERN,
    &ELEM_MKERN,
    &ELEM_MSKIP,
    &ELEM_HSKIP,
    &ELEM_HSPACE,
    &ELEM_MSPACE,
    &ELEM_ALLOWBREAK,
    &ELEM_NOBREAK,
    &ELEM_GOODBREAK,
    &ELEM_BADBREAK,
    &ELEM_BREAK,
    &ELEM_ELIDED_TIMES,
    &ELEM_LLAP,
    &ELEM_RLAP,
    &ELEM_RULE,
    &ELEM_CAP_RULE,
    &ELEM_SPACE_BOX,
    &ELEM_STRUT,
    &ELEM_MATHSTRUT,
    &ELEM_RAISE,
    &ELEM_LOWER,
    &ELEM_MOVELEFT,
    &ELEM_MOVERIGHT,
    &ELEM_VBOX,
    &ELEM_VTOP,
    &ELEM_VCENTER,
    &ELEM_HSIZE,
    &ELEM_MML_TOKEN,
    &ELEM_DOTS_BASE,
    &ELEM_NOT,
    &ELEM_NOT_CHAR,
    &ELEM_BMOD_BASE,
    &ELEM_PMOD_BASE,
    &ELEM_MOD_BASE,
    &ELEM_POD_BASE,
    &ELEM_MATHCHOICE,
    &ELEM_PMB_BASE,
    &ELEM_TEX,
    &ELEM_LATEX,
    &ELEM_AND,
    &ELEM_IFF,
    &ELEM_COLON_BASE,
    &ELEM_SMALLINT,
    &ELEM_ESC_DOLLAR,
    &ELEM_ESC_UNDERSCORE,
    &ELEM_MATH_NBSP,
];

const BASE_TOTAL_COUNT: usize = BASE_EXPLICIT_ELEMENTS.len()
    + grids::BASE_GRID_ELEMENTS.len()
    + BASE_SYM_COUNT
    + BASE_LARGE_OP_COUNT
    + BASE_OPNAME_COUNT;

const fn build_base_elements() -> [&'static ElementSpec; BASE_TOTAL_COUNT] {
    let mut out = [&ELEM_MATH_TILDE; BASE_TOTAL_COUNT];
    let mut w = 0usize;

    let mut i = 0usize;
    while i < BASE_EXPLICIT_ELEMENTS.len() {
        out[w] = BASE_EXPLICIT_ELEMENTS[i];
        w += 1;
        i += 1;
    }
    i = 0;
    while i < grids::BASE_GRID_ELEMENTS.len() {
        out[w] = grids::BASE_GRID_ELEMENTS[i];
        w += 1;
        i += 1;
    }
    i = 0;
    while i < BASE_SYM_COUNT {
        out[w] = &BASE_SYM_SPECS[i];
        w += 1;
        i += 1;
    }
    i = 0;
    while i < BASE_LARGE_OP_COUNT {
        out[w] = &BASE_LARGE_OP_SPECS[i];
        w += 1;
        i += 1;
    }
    i = 0;
    while i < BASE_OPNAME_COUNT {
        out[w] = &BASE_OPNAME_SPECS[i];
        w += 1;
        i += 1;
    }
    out
}

static BASE_ALL_REFS: [&ElementSpec; BASE_TOTAL_COUNT] = build_base_elements();
pub(crate) static BASE_ELEMENTS: &[&ElementSpec] = &BASE_ALL_REFS;

static AMS_EXPLICIT_ELEMENTS: &[&ElementSpec] = &[
    // `fractions.rs`
    &fractions::ELEM_FRAC_AMS,
    &fractions::ELEM_DFRAC,
    &fractions::ELEM_TFRAC,
    &fractions::ELEM_CFRAC,
    &fractions::ELEM_BINOM,
    &fractions::ELEM_DBINOM,
    &fractions::ELEM_TBINOM,
    &fractions::ELEM_GENFRAC,
    // `radicals_accents.rs`
    &radicals_accents::ELEM_XRIGHTARROW,
    &radicals_accents::ELEM_XLEFTARROW,
    &radicals_accents::ELEM_SIDESET,
    &radicals_accents::ELEM_MATHRING,
    &radicals_accents::ELEM_DDDOT_AMS,
    &radicals_accents::ELEM_DDDDOT_AMS,
    &radicals_accents::ELEM_CAP_HAT,
    &radicals_accents::ELEM_CAP_CHECK,
    &radicals_accents::ELEM_CAP_TILDE,
    &radicals_accents::ELEM_CAP_ACUTE,
    &radicals_accents::ELEM_CAP_GRAVE,
    &radicals_accents::ELEM_CAP_DOT,
    &radicals_accents::ELEM_CAP_DDOT,
    &radicals_accents::ELEM_CAP_BREVE,
    &radicals_accents::ELEM_CAP_BAR,
    &radicals_accents::ELEM_CAP_VEC,
    // `boxes.rs`
    &boxes::ELEM_BOXED_AMS,
    // `refs_tags.rs`
    &refs_tags::ELEM_EQREF,
    &refs_tags::ELEM_TAG,
    &refs_tags::ELEM_NOTAG,
    &refs_tags::ELEM_RAISETAG,
    // `defs.rs`
    &defs::ELEM_DECLARE_MATH_OP,
    // `symbols_switches.rs` explicit `PKG_AMS` specs
    &ELEM_SP_MEDSPACE,
    &ELEM_SP_THICKSPACE,
    &ELEM_SP_NEGMEDSPACE,
    &ELEM_SP_NEGTHICKSPACE,
    &ELEM_SP_NOBREAKSPACE,
    &ELEM_DOTSB,
    &ELEM_DOTSI,
    &ELEM_DOTSX,
    &ELEM_DISPLAYBREAK,
    &ELEM_ALLOWDISPLAYBREAKS,
    &ELEM_DOTS_AMS,
    &ELEM_OPERATORNAME,
    &ELEM_BMOD_AMS,
    &ELEM_PMOD_AMS,
    &ELEM_MOD_AMS,
    &ELEM_POD_AMS,
    &ELEM_PMB_AMS,
    &ELEM_COLON_AMS,
    &ELEM_IMPLIES,
    &ELEM_IMPLIEDBY,
    &ELEM_IDOTSINT,
    &ELEM_VARLIMINF,
    &ELEM_VARLIMSUP,
    &ELEM_VARINJLIM,
    &ELEM_VARPROJLIM,
    &ELEM_AMS_IIIINT,
    &ELEM_AMS_INJLIM,
    &ELEM_AMS_PROJLIM,
];

const AMS_TOTAL_COUNT: usize =
    AMS_EXPLICIT_ELEMENTS.len() + grids::AMS_GRID_ELEMENTS.len() + AMS_SYM_COUNT;

const fn build_ams_elements() -> [&'static ElementSpec; AMS_TOTAL_COUNT] {
    let mut out = [&ELEM_DOTS_AMS; AMS_TOTAL_COUNT];
    let mut w = 0usize;

    let mut i = 0usize;
    while i < AMS_EXPLICIT_ELEMENTS.len() {
        out[w] = AMS_EXPLICIT_ELEMENTS[i];
        w += 1;
        i += 1;
    }
    i = 0;
    while i < grids::AMS_GRID_ELEMENTS.len() {
        out[w] = grids::AMS_GRID_ELEMENTS[i];
        w += 1;
        i += 1;
    }
    i = 0;
    while i < AMS_SYM_COUNT {
        out[w] = &AMS_SYM_SPECS[i];
        w += 1;
        i += 1;
    }
    out
}

static AMS_ALL_REFS: [&ElementSpec; AMS_TOTAL_COUNT] = build_ams_elements();
pub(crate) static AMS_ELEMENTS: &[&ElementSpec] = &AMS_ALL_REFS;

#[allow(dead_code)]
fn _keep_types_used(
    _b: BarrierMask,
    _p: PkgId,
    _v: Option<Variant>,
    _st: fn(char, SymKind, Option<Variant>, bool) -> char,
) {
    let _ = styled;
}
