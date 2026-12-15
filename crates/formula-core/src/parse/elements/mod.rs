//! Self-contained, stateless TeX & `amsmath` syntax element modules (`docs/parse-lsp-architecture.md` §2.5, §3.1, §7.2).
//!
//! Architectural boundaries (`§7.1`):
//! - Zero imports from `crate::parse::core::*` (all interaction goes through `crate::parse::{element, host, notice, symbol, tree}`
//!   and crate-level exports in `crate::parse`).
//! - Zero imports from legacy `crate::semantic::{commands, env_grid, extra_pkgs, lower, pkg_catalog}`.
//! - Zero `unsafe`, zero `OnceLock` / `LazyLock` / `thread_local!` / `static mut` (`INV-8`).

pub(crate) mod boxes;
pub(crate) mod defs;
pub(crate) mod fractions;
pub(crate) mod grids;
pub(crate) mod groups;
pub(crate) mod modifiers;
pub(crate) mod radicals_accents;
pub(crate) mod refs_tags;
pub(crate) mod symbols_switches;
#[cfg(test)]
mod tests;
pub(crate) mod text;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::color::Color;
use crate::equations::{TagMode, TagSide};
use crate::error::Error;
use crate::ir::{EmUnit, PaintToken, ThemeSlot};
use crate::options::{
    Def, Defaults, EXPANDABLE, EXPANDABLE_EMPTY, OptValue, OptionList, default_options,
    option_list, user_options,
};
use crate::parse::element::{
    ElementId, ElementRegistry, GrammarHooks, LexMode, PackageSpec, PkgId, PkgMask, RoleTag,
    SemTokClass, SlotKind, SlotSpec,
};
use crate::parse::host::{Host, HostSpliceFrame};
use crate::parse::notice::{ErrorId, RelSpan};
use crate::parse::symbol::{MacroShapeSummary, NamespaceId};
use crate::parse::{
    BindingEnv, BindingValue, CompactAtomText, LexAtomKind, MacroBodyPiece, TagFormBinding,
    UserControlSeqDef, UserEnvDef, VirtualAtom, tokenize_virtual_atoms,
};
use crate::render::RenderOptions;
use crate::semantic::{
    DimUnit, FontChoice, MathLevel, SemAtomClass, SemDim, SemanticItem, SemanticKind, SemanticNode,
};
use crate::symbols::{Kind as SymKind, classify_char, styled as style_math_char};
use crate::unit_util;
use crate::variants::Variant;

// ============================================================================
// 1. Built-in TeX / MathJax Package IDs (`0..=45`, fitting in `PkgMask` `u64`)
// ============================================================================

pub(crate) const PKG_BASE: PkgId = PkgId::BASE; // 0
pub(crate) const PKG_AMS: PkgId = PkgId(1);
pub(crate) const PKG_NEWCOMMAND: PkgId = PkgId(2);
pub(crate) const PKG_CONFIGMACROS: PkgId = PkgId(3);
pub(crate) const PKG_BEGINGROUP: PkgId = PkgId(4);
pub(crate) const PKG_COLOR: PkgId = PkgId(5);
pub(crate) const PKG_COLORV2: PkgId = PkgId(6);
pub(crate) const PKG_VERB: PkgId = PkgId(7);
pub(crate) const PKG_TEXTMACROS: PkgId = PkgId(8);
pub(crate) const PKG_TEXT_BASE: PkgId = PkgId(9);
pub(crate) const PKG_TEXTCOMP: PkgId = PkgId(10);
pub(crate) const PKG_TEXT_TEXTCOMP: PkgId = PkgId(11);
pub(crate) const PKG_UNICODE: PkgId = PkgId(12);
pub(crate) const PKG_TAGFORMAT: PkgId = PkgId(13);
pub(crate) const PKG_BOLDSYMBOL: PkgId = PkgId(14);
pub(crate) const PKG_UPGREEK: PkgId = PkgId(15);
pub(crate) const PKG_GENSYMB: PkgId = PkgId(16);
pub(crate) const PKG_BBM: PkgId = PkgId(17);
pub(crate) const PKG_DSFONT: PkgId = PkgId(18);
pub(crate) const PKG_BBOLDX: PkgId = PkgId(19);
pub(crate) const PKG_TEXT_BBOLDX: PkgId = PkgId(20);
pub(crate) const PKG_FONTSIZEV3: PkgId = PkgId(21);
pub(crate) const PKG_BBOX: PkgId = PkgId(22);
pub(crate) const PKG_CANCEL: PkgId = PkgId(23);
pub(crate) const PKG_ENCLOSE: PkgId = PkgId(24);
pub(crate) const PKG_CENTERNOT: PkgId = PkgId(25);
pub(crate) const PKG_AUTOLOAD: PkgId = PkgId(26);
pub(crate) const PKG_REQUIRE: PkgId = PkgId(27);
pub(crate) const PKG_RETRY: PkgId = PkgId(28);

// Phase-3 package IDs reserved now so option schemas, `\require`, and `autoload` validate uniformly:
pub(crate) const PKG_MATHTOOLS: PkgId = PkgId(29);
pub(crate) const PKG_CASES: PkgId = PkgId(30);
pub(crate) const PKG_EMPHEQ: PkgId = PkgId(31);
pub(crate) const PKG_EXTPFEIL: PkgId = PkgId(32);
pub(crate) const PKG_AMSCD: PkgId = PkgId(33);
pub(crate) const PKG_BRAKET: PkgId = PkgId(34);
pub(crate) const PKG_PHYSICS: PkgId = PkgId(35);
pub(crate) const PKG_MHCHEM: PkgId = PkgId(36);
pub(crate) const PKG_BUSSPROOFS: PkgId = PkgId(37);
pub(crate) const PKG_COLORTBL: PkgId = PkgId(38);
pub(crate) const PKG_UNITS: PkgId = PkgId(39);
pub(crate) const PKG_HTML: PkgId = PkgId(40);
pub(crate) const PKG_ACTION: PkgId = PkgId(41);
pub(crate) const PKG_SETOPTIONS: PkgId = PkgId(42);
pub(crate) const PKG_TEXHTML: PkgId = PkgId(43);
pub(crate) const PKG_NOUNDEFINED: PkgId = PkgId(44);
pub(crate) const PKG_NOERRORS: PkgId = PkgId(45);

/// Custom Dyck tags shared across `groups.rs`, `grids.rs`, and `text.rs`.
pub(crate) const DYCK_BEGINGROUP: u16 = 1;
pub(crate) const DYCK_LEFT_RIGHT: u16 = 2;
pub(crate) const DYCK_TEXT_DOLLAR: u16 = 3;
pub(crate) const DYCK_TEXT_PAREN: u16 = 4;
pub(crate) const DYCK_ENV_NAMED: u16 = 1;

pub(crate) const SLOT_OPT_0: SlotSpec = SlotSpec {
    role: RoleTag::OPT_0,
    name: "options",
    kind: SlotKind::OptBracket,
    optional: true,
};
pub(crate) const SLOT_OPT_1: SlotSpec = SlotSpec {
    role: RoleTag::OPT_1,
    name: "options2",
    kind: SlotKind::OptBracket,
    optional: true,
};
pub(crate) const SLOT_ARG_0: SlotSpec = SlotSpec {
    role: RoleTag::ARG_0,
    name: "arg1",
    kind: SlotKind::MandMath,
    optional: false,
};
pub(crate) const SLOT_ARG_1: SlotSpec = SlotSpec {
    role: RoleTag::ARG_1,
    name: "arg2",
    kind: SlotKind::MandMath,
    optional: false,
};
pub(crate) const SLOT_ARG_2: SlotSpec = SlotSpec {
    role: RoleTag::ARG_2,
    name: "arg3",
    kind: SlotKind::MandMath,
    optional: false,
};

// ============================================================================
// 2. Compile-Time Pre-Indexed `TEX_PACKAGES` & `TEX_ELEMENT_REGISTRY` (`INV-8`)
// ============================================================================

pub(crate) static TEX_PACKAGES: &[PackageSpec] = &[
    PackageSpec {
        id: PKG_BASE,
        name: "base",
        default_priority: 5,
        dependencies: &[],
        elements: symbols_switches::BASE_ELEMENTS,
    },
    PackageSpec {
        id: PKG_AMS,
        name: "ams",
        default_priority: 5,
        dependencies: &[PKG_NEWCOMMAND],
        elements: symbols_switches::AMS_ELEMENTS,
    },
    PackageSpec {
        id: PKG_NEWCOMMAND,
        name: "newcommand",
        default_priority: 5,
        dependencies: &[],
        elements: defs::NEWCOMMAND_ELEMENTS,
    },
    PackageSpec {
        id: PKG_CONFIGMACROS,
        name: "configmacros",
        default_priority: 3,
        dependencies: &[PKG_NEWCOMMAND],
        elements: &[],
    },
    PackageSpec {
        id: PKG_BEGINGROUP,
        name: "begingroup",
        default_priority: 5,
        dependencies: &[PKG_NEWCOMMAND],
        elements: groups::BEGINGROUP_ELEMENTS,
    },
    PackageSpec {
        id: PKG_COLOR,
        name: "color",
        default_priority: 5,
        dependencies: &[],
        elements: boxes::COLOR_ELEMENTS,
    },
    PackageSpec {
        id: PKG_COLORV2,
        name: "colorv2",
        default_priority: 5,
        dependencies: &[],
        elements: symbols_switches::COLORV2_ELEMENTS,
    },
    PackageSpec {
        id: PKG_VERB,
        name: "verb",
        default_priority: 5,
        dependencies: &[],
        elements: text::VERB_ELEMENTS,
    },
    PackageSpec {
        id: PKG_TEXTMACROS,
        name: "textmacros",
        default_priority: 1,
        dependencies: &[PKG_TEXT_BASE],
        elements: &[],
    },
    PackageSpec {
        id: PKG_TEXT_BASE,
        name: "text-base",
        default_priority: 1,
        dependencies: &[PKG_BASE],
        elements: text::TEXT_BASE_ELEMENTS,
    },
    PackageSpec {
        id: PKG_TEXTCOMP,
        name: "textcomp",
        default_priority: 5,
        dependencies: &[PKG_TEXTMACROS, PKG_TEXT_TEXTCOMP],
        elements: text::TEXTCOMP_MATH_ELEMENTS,
    },
    PackageSpec {
        id: PKG_TEXT_TEXTCOMP,
        name: "text-textcomp",
        default_priority: 5,
        dependencies: &[],
        elements: text::TEXTCOMP_TEXT_ELEMENTS,
    },
    PackageSpec {
        id: PKG_UNICODE,
        name: "unicode",
        default_priority: 5,
        dependencies: &[],
        elements: text::UNICODE_ELEMENTS,
    },
    PackageSpec {
        id: PKG_TAGFORMAT,
        name: "tagformat",
        default_priority: 5,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_BOLDSYMBOL,
        name: "boldsymbol",
        default_priority: 5,
        dependencies: &[],
        elements: symbols_switches::BOLDSYMBOL_ELEMENTS,
    },
    PackageSpec {
        id: PKG_UPGREEK,
        name: "upgreek",
        default_priority: 5,
        dependencies: &[],
        elements: symbols_switches::UPGREEK_ELEMENTS,
    },
    PackageSpec {
        id: PKG_GENSYMB,
        name: "gensymb",
        default_priority: 5,
        dependencies: &[],
        elements: symbols_switches::GENSYMB_ELEMENTS,
    },
    PackageSpec {
        id: PKG_BBM,
        name: "bbm",
        default_priority: 5,
        dependencies: &[],
        elements: symbols_switches::BBM_ELEMENTS,
    },
    PackageSpec {
        id: PKG_DSFONT,
        name: "dsfont",
        default_priority: 5,
        dependencies: &[],
        elements: symbols_switches::DSFONT_ELEMENTS,
    },
    PackageSpec {
        id: PKG_BBOLDX,
        name: "bboldx",
        default_priority: 3,
        dependencies: &[PKG_TEXTMACROS, PKG_TEXT_BBOLDX],
        elements: symbols_switches::BBOLDX_ELEMENTS,
    },
    PackageSpec {
        id: PKG_TEXT_BBOLDX,
        name: "text-bboldx",
        default_priority: 5,
        dependencies: &[],
        elements: text::TEXT_BBOLDX_ELEMENTS,
    },
    PackageSpec {
        id: PKG_FONTSIZEV3,
        name: "fontsizev3",
        default_priority: 5,
        dependencies: &[],
        elements: symbols_switches::FONTSIZEV3_ELEMENTS,
    },
    PackageSpec {
        id: PKG_BBOX,
        name: "bbox",
        default_priority: 5,
        dependencies: &[],
        elements: boxes::BBOX_ELEMENTS,
    },
    PackageSpec {
        id: PKG_CANCEL,
        name: "cancel",
        default_priority: 5,
        dependencies: &[PKG_ENCLOSE],
        elements: boxes::CANCEL_ELEMENTS,
    },
    PackageSpec {
        id: PKG_ENCLOSE,
        name: "enclose",
        default_priority: 5,
        dependencies: &[],
        elements: boxes::ENCLOSE_ELEMENTS,
    },
    PackageSpec {
        id: PKG_CENTERNOT,
        name: "centernot",
        default_priority: 5,
        dependencies: &[],
        elements: radicals_accents::CENTERNOT_ELEMENTS,
    },
    PackageSpec {
        id: PKG_AUTOLOAD,
        name: "autoload",
        default_priority: 10,
        dependencies: &[PKG_REQUIRE],
        elements: &[],
    },
    PackageSpec {
        id: PKG_REQUIRE,
        name: "require",
        default_priority: 5,
        dependencies: &[],
        elements: defs::REQUIRE_ELEMENTS,
    },
    PackageSpec {
        id: PKG_RETRY,
        name: "retry",
        default_priority: 5,
        dependencies: &[],
        elements: defs::RETRY_ELEMENTS,
    },
    // Reserved Phase-3 packages (elements populated in Phase 3):
    PackageSpec {
        id: PKG_MATHTOOLS,
        name: "mathtools",
        default_priority: 5,
        dependencies: &[PKG_NEWCOMMAND, PKG_AMS, PKG_BOLDSYMBOL],
        elements: refs_tags::MATHTOOLS_TAG_ELEMENTS,
    },
    PackageSpec {
        id: PKG_CASES,
        name: "cases",
        default_priority: 5,
        dependencies: &[PKG_EMPHEQ],
        elements: &[],
    },
    PackageSpec {
        id: PKG_EMPHEQ,
        name: "empheq",
        default_priority: 5,
        dependencies: &[PKG_AMS],
        elements: &[],
    },
    PackageSpec {
        id: PKG_EXTPFEIL,
        name: "extpfeil",
        default_priority: 5,
        dependencies: &[PKG_NEWCOMMAND, PKG_AMS],
        elements: &[],
    },
    PackageSpec {
        id: PKG_AMSCD,
        name: "amscd",
        default_priority: 5,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_BRAKET,
        name: "braket",
        default_priority: 3,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_PHYSICS,
        name: "physics",
        default_priority: 5,
        dependencies: &[PKG_AMS, PKG_BOLDSYMBOL],
        elements: &[],
    },
    PackageSpec {
        id: PKG_MHCHEM,
        name: "mhchem",
        default_priority: 5,
        dependencies: &[PKG_AMS],
        elements: &[],
    },
    PackageSpec {
        id: PKG_BUSSPROOFS,
        name: "bussproofs",
        default_priority: 5,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_COLORTBL,
        name: "colortbl",
        default_priority: 10,
        dependencies: &[PKG_COLOR],
        elements: &[],
    },
    PackageSpec {
        id: PKG_UNITS,
        name: "units",
        default_priority: 5,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_HTML,
        name: "html",
        default_priority: 5,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_ACTION,
        name: "action",
        default_priority: 5,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_SETOPTIONS,
        name: "setoptions",
        default_priority: 3,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_TEXHTML,
        name: "texhtml",
        default_priority: 5,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_NOUNDEFINED,
        name: "noundefined",
        default_priority: 3,
        dependencies: &[],
        elements: &[],
    },
    PackageSpec {
        id: PKG_NOERRORS,
        name: "noerrors",
        default_priority: 5,
        dependencies: &[],
        elements: &[],
    },
];

fn build_tex_middle_style_transition(
    style: Option<MathLevel>,
    cramped: Option<bool>,
    scale_factor: Option<EmUnit>,
    ink: Option<PaintToken>,
    rel_start: u32,
) -> Option<SemanticItem> {
    if style.is_none() && cramped.is_none() && scale_factor.is_none() && ink.is_none() {
        return None;
    }
    // Map `PaintToken::Inherit` resets across `\middle` to `PaintToken::Semantic(ThemeSlot::InkPrimary)`
    // so `compose_delim_group`'s segment `Frame { ink: init_ctx.ink }` does not leak pre-`\middle`
    // color into post-`\middle` atoms or `\right` (`docs/parse-lsp-architecture.md` §3.4 #3).
    let effective_ink = match ink {
        Some(PaintToken::Inherit) => Some(PaintToken::Semantic(ThemeSlot::InkPrimary)),
        other => other,
    };
    Some(SemanticItem {
        rel_src_start: rel_start,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::StyleChange {
                style,
                cramped,
                scale_factor,
                ink: effective_ink,
                non_script: false,
            },
        )),
    })
}

pub(crate) const TEX_GRAMMAR_HOOKS: GrammarHooks = GrammarHooks {
    build_middle_style_transition: build_tex_middle_style_transition,
    finalize_root_program: refs_tags::finalize_tex_root_program,
    on_named_close: grids::on_tex_named_close,
    ..GrammarHooks::TEX_DEFAULT
};

/// Compile-time pre-indexed TeX & `amsmath` [`ElementRegistry`] (`0` `OnceLock`, `0` `LazyLock`).
pub(crate) static TEX_ELEMENT_REGISTRY: ElementRegistry =
    ElementRegistry::with_hooks(TEX_PACKAGES, TEX_GRAMMAR_HOOKS);

// ============================================================================
// 3. Package Option Schemas & `BindingEnv` Configuration
// ============================================================================

const DEFAULT_RENDER_PACKAGES: [&str; 19] = [
    "base",
    "ams",
    "newcommand",
    "textmacros",
    "require",
    "autoload",
    "configmacros",
    "color",
    "colortbl",
    "cancel",
    "enclose",
    "bbox",
    "boldsymbol",
    "centernot",
    "upgreek",
    "gensymb",
    "extpfeil",
    "mathtools",
    "braket",
];

const DEFAULT_AUTOLOAD_PKGS: [(&str, PkgId); 15] = [
    ("action", PKG_ACTION),
    ("amscd", PKG_AMSCD),
    ("bbox", PKG_BBOX),
    ("boldsymbol", PKG_BOLDSYMBOL),
    ("braket", PKG_BRAKET),
    ("bussproofs", PKG_BUSSPROOFS),
    ("cancel", PKG_CANCEL),
    ("color", PKG_COLOR),
    ("enclose", PKG_ENCLOSE),
    ("extpfeil", PKG_EXTPFEIL),
    ("html", PKG_HTML),
    ("mhchem", PKG_MHCHEM),
    ("newcommand", PKG_NEWCOMMAND),
    ("unicode", PKG_UNICODE),
    ("verb", PKG_VERB),
];

const TEX_OPTIONS: Defaults = &[
    ("packages", Def::List(&[Def::Str("base")])),
    ("maxBuffer", Def::Num(5.0 * 1024.0)),
    ("maxTemplateSubtitutions", Def::Num(10000.0)),
    ("mathStyle", Def::Str("TeX")),
];

const TAGS_OPTIONS: Defaults = &[
    ("tags", Def::Str("none")),
    ("tagSide", Def::Str("right")),
    ("tagIndent", Def::Str("0.8em")),
    ("useLabelIds", Def::Bool(true)),
    ("ignoreDuplicateLabels", Def::Bool(false)),
    ("tagAlign", Def::Str("baseline")),
];

const OPTS_BASE: Defaults = &[
    ("maxMacros", Def::Num(1000.0)),
    ("digits", Def::Str("")),
    ("baseURL", Def::Str("")),
];

const OPTS_AMS: Defaults = &[
    ("multlineWidth", Def::Str("")),
    (
        "ams",
        Def::Map(&[
            ("operatornamePattern", Def::Str("/^[-*a-zA-Z0-9]+/")),
            ("multlineWidth", Def::Str("100%")),
            ("multlineIndent", Def::Str("1em")),
        ]),
    ),
];

const OPTS_AMSCD: Defaults = &[(
    "amscd",
    Def::Map(&[
        ("colspace", Def::Str("5pt")),
        ("rowspace", Def::Str("5pt")),
        ("harrowsize", Def::Str("2.5pc")),
        ("varrowsize", Def::Str("1.75em")),
        ("hideHorizontalLabels", Def::Bool(false)),
    ]),
)];

const OPTS_REQUIRE_ENTRY: (&str, Def) = (
    "require",
    Def::Map(&[
        (
            "allow",
            Def::Map(&[
                (EXPANDABLE, Def::Bool(true)),
                ("base", Def::Bool(false)),
                ("autoload", Def::Bool(false)),
                ("configmacros", Def::Bool(false)),
                ("tagformat", Def::Bool(false)),
                ("setoptions", Def::Bool(false)),
                ("texhtml", Def::Bool(false)),
            ]),
        ),
        ("defaultAllow", Def::Bool(true)),
        ("prefix", Def::Str("tex")),
    ]),
);

const OPTS_REQUIRE: Defaults = &[OPTS_REQUIRE_ENTRY];

const OPTS_AUTOLOAD: Defaults = &[
    (
        "autoload",
        Def::Map(&[
            (EXPANDABLE, Def::Bool(true)),
            (
                "action",
                Def::List(&[Def::Str("toggle"), Def::Str("mathtip"), Def::Str("texttip")]),
            ),
            (
                "amscd",
                Def::List(&[Def::List(&[]), Def::List(&[Def::Str("CD")])]),
            ),
            ("bbox", Def::List(&[Def::Str("bbox")])),
            ("boldsymbol", Def::List(&[Def::Str("boldsymbol")])),
            (
                "braket",
                Def::List(&[
                    Def::Str("bra"),
                    Def::Str("ket"),
                    Def::Str("braket"),
                    Def::Str("set"),
                    Def::Str("Bra"),
                    Def::Str("Ket"),
                    Def::Str("Braket"),
                    Def::Str("Set"),
                    Def::Str("ketbra"),
                    Def::Str("Ketbra"),
                ]),
            ),
            (
                "bussproofs",
                Def::List(&[Def::List(&[]), Def::List(&[Def::Str("prooftree")])]),
            ),
            (
                "cancel",
                Def::List(&[
                    Def::Str("cancel"),
                    Def::Str("bcancel"),
                    Def::Str("xcancel"),
                    Def::Str("cancelto"),
                ]),
            ),
            (
                "color",
                Def::List(&[
                    Def::Str("color"),
                    Def::Str("definecolor"),
                    Def::Str("textcolor"),
                    Def::Str("colorbox"),
                    Def::Str("fcolorbox"),
                ]),
            ),
            ("enclose", Def::List(&[Def::Str("enclose")])),
            (
                "extpfeil",
                Def::List(&[
                    Def::Str("xtwoheadrightarrow"),
                    Def::Str("xtwoheadleftarrow"),
                    Def::Str("xmapsto"),
                    Def::Str("xlongequal"),
                    Def::Str("xtofrom"),
                    Def::Str("Newextarrow"),
                ]),
            ),
            (
                "html",
                Def::List(&[
                    Def::Str("data"),
                    Def::Str("href"),
                    Def::Str("class"),
                    Def::Str("style"),
                    Def::Str("cssId"),
                ]),
            ),
            ("mhchem", Def::List(&[Def::Str("ce"), Def::Str("pu")])),
            (
                "newcommand",
                Def::List(&[
                    Def::Str("newcommand"),
                    Def::Str("renewcommand"),
                    Def::Str("newenvironment"),
                    Def::Str("renewenvironment"),
                    Def::Str("def"),
                    Def::Str("let"),
                ]),
            ),
            (
                "unicode",
                Def::List(&[Def::Str("unicode"), Def::Str("U"), Def::Str("char")]),
            ),
            ("verb", Def::List(&[Def::Str("verb")])),
        ]),
    ),
    OPTS_REQUIRE_ENTRY,
];

const OPTS_BBM: Defaults = &[("bbm", Def::Map(&[("bold", Def::Bool(false))]))];
const OPTS_BBOLDX: Defaults = &[(
    "bboldx",
    Def::Map(&[("bfbb", Def::Bool(false)), ("light", Def::Bool(false))]),
)];
const OPTS_BEGINGROUP: Defaults = &[(
    "begingroup",
    Def::Map(&[(
        "allowGlobal",
        Def::List(&[
            Def::Str("let"),
            Def::Str("def"),
            Def::Str("edef"),
            Def::Str("newcommand"),
            Def::Str("DeclareMathOperator"),
            Def::Str("Newextarrow"),
        ]),
    )]),
)];
const OPTS_COLOR: Defaults = &[(
    "color",
    Def::Map(&[
        ("padding", Def::Str("5px")),
        ("borderWidth", Def::Str("2px")),
    ]),
)];
const OPTS_CONFIGMACROS: Defaults = &[
    ("active", Def::Map(EXPANDABLE_EMPTY)),
    ("macros", Def::Map(EXPANDABLE_EMPTY)),
    ("environments", Def::Map(EXPANDABLE_EMPTY)),
];
const OPTS_DSFONT: Defaults = &[("dsfont", Def::Map(&[("sans", Def::Bool(false))]))];
const OPTS_MATHTOOLS: Defaults = &[(
    "mathtools",
    Def::Map(&[
        ("multlined-gap", Def::Str("")),
        ("multlined-pos", Def::Str("c")),
        ("multlined-width", Def::Str("")),
        ("firstline-afterskip", Def::Str("")),
        ("lastline-preskip", Def::Str("")),
        ("smallmatrix-align", Def::Str("c")),
        ("shortvdotsadjustabove", Def::Str(".2em")),
        ("shortvdotsadjustbelow", Def::Str(".2em")),
        ("centercolon", Def::Bool(false)),
        ("centercolon-offset", Def::Str(".04em")),
        ("thincolon-dx", Def::Str("-.04em")),
        ("thincolon-dw", Def::Str("-.08em")),
        ("use-unicode", Def::Bool(false)),
        ("legacycolonsymbols", Def::Bool(false)),
        ("prescript-sub-format", Def::Str("")),
        ("prescript-sup-format", Def::Str("")),
        ("prescript-arg-format", Def::Str("")),
        ("allow-mathtoolsset", Def::Bool(true)),
        ("pairedDelimiters", Def::Map(EXPANDABLE_EMPTY)),
        ("tagforms", Def::Map(EXPANDABLE_EMPTY)),
    ]),
)];
const OPTS_NEWCOMMAND: Defaults = &[
    ("maxMacros", Def::Num(1000.0)),
    (
        "protectedMacros",
        Def::List(&[Def::Str("begingroupSandbox")]),
    ),
];
const OPTS_NOUNDEFINED: Defaults = &[(
    "noundefined",
    Def::Map(&[
        ("color", Def::Str("red")),
        ("background", Def::Str("")),
        ("size", Def::Str("")),
    ]),
)];
const OPTS_PHYSICS: Defaults = &[(
    "physics",
    Def::Map(&[
        ("italicdiff", Def::Bool(false)),
        ("arrowdel", Def::Bool(false)),
    ]),
)];
const OPTS_SETOPTIONS: Defaults = &[(
    "setoptions",
    Def::Map(&[
        ("allowPackageDefault", Def::Bool(true)),
        ("allowOptionsDefault", Def::Bool(true)),
        (
            "allowOptions",
            Def::Map(&[
                (EXPANDABLE, Def::Bool(true)),
                (
                    "tex",
                    Def::Map(&[
                        ("FindTeX", Def::Bool(false)),
                        ("formatError", Def::Bool(false)),
                        ("package", Def::Bool(false)),
                        ("baseURL", Def::Bool(false)),
                        ("tags", Def::Bool(false)),
                        ("maxBuffer", Def::Bool(false)),
                        ("maxMaxros", Def::Bool(false)),
                        ("macros", Def::Bool(false)),
                        ("environments", Def::Bool(false)),
                        ("maxMacros", Def::Bool(false)),
                        ("maxTemplateSubtitutions", Def::Bool(false)),
                        ("packages", Def::Bool(false)),
                    ]),
                ),
                ("setoptions", Def::Bool(false)),
                ("autoload", Def::Bool(false)),
                ("require", Def::Bool(false)),
                ("configmacros", Def::Bool(false)),
                ("tagformat", Def::Bool(false)),
            ]),
        ),
    ]),
)];
const OPTS_TAGFORMAT: Defaults = &[(
    "tagformat",
    Def::Map(&[
        ("number", Def::Str("{n}")),
        ("tag", Def::Str("({tag})")),
        ("ref", Def::Str("")),
        ("id", Def::Str("")),
        ("url", Def::Str("")),
    ]),
)];
const OPTS_TEXHTML: Defaults = &[("allowTexHTML", Def::Bool(false))];
const OPTS_TEXTMACROS: Defaults = &[(
    "textmacros",
    Def::Map(&[("packages", Def::List(&[Def::Str("text-base")]))]),
)];
const OPTS_UNITS: Defaults = &[(
    "units",
    Def::Map(&[("loose", Def::Bool(false)), ("ugly", Def::Bool(false))]),
)];

#[inline]
pub(crate) fn is_text_only_package(pkg: PkgId) -> bool {
    matches!(pkg, PKG_TEXT_BASE | PKG_TEXT_TEXTCOMP | PKG_TEXT_BBOLDX)
}

pub(crate) fn pkg_option_defaults(pkg: PkgId) -> Defaults {
    match pkg {
        PKG_BASE => OPTS_BASE,
        PKG_AMS => OPTS_AMS,
        PKG_NEWCOMMAND => OPTS_NEWCOMMAND,
        PKG_CONFIGMACROS => OPTS_CONFIGMACROS,
        PKG_BEGINGROUP => OPTS_BEGINGROUP,
        PKG_COLOR => OPTS_COLOR,
        PKG_TEXTMACROS => OPTS_TEXTMACROS,
        PKG_TAGFORMAT => OPTS_TAGFORMAT,
        PKG_BBM => OPTS_BBM,
        PKG_DSFONT => OPTS_DSFONT,
        PKG_BBOLDX => OPTS_BBOLDX,
        PKG_AUTOLOAD => OPTS_AUTOLOAD,
        PKG_REQUIRE => OPTS_REQUIRE,
        PKG_MATHTOOLS => OPTS_MATHTOOLS,
        PKG_AMSCD => OPTS_AMSCD,
        PKG_PHYSICS => OPTS_PHYSICS,
        PKG_UNITS => OPTS_UNITS,
        PKG_SETOPTIONS => OPTS_SETOPTIONS,
        PKG_TEXHTML => OPTS_TEXHTML,
        PKG_NOUNDEFINED => OPTS_NOUNDEFINED,
        _ => &[],
    }
}

pub(crate) fn lookup_package_by_name(name: &str) -> Option<&'static PackageSpec> {
    TEX_ELEMENT_REGISTRY.package_by_name(name)
}

/// Checks `require.allow` / `require.defaultAllow` / `require.prefix` in `opts`.
pub(crate) fn check_require_allowed(
    opts: &OptionList,
    name: &str,
) -> Result<(), (ErrorId, String)> {
    let (allowed, prefix) = if opts.is_empty() {
        let allowed = !matches!(
            name,
            "base" | "autoload" | "configmacros" | "tagformat" | "setoptions" | "texhtml"
        );
        (allowed, "tex".to_owned())
    } else {
        let req_map = opts.get("require").and_then(OptValue::as_map);
        let prefix = req_map
            .and_then(|r| r.get("prefix"))
            .and_then(OptValue::as_str)
            .unwrap_or("tex")
            .to_owned();
        let ext_key = format!("[{prefix}]/{name}");
        let allow_map = req_map
            .and_then(|r| r.get("allow"))
            .and_then(OptValue::as_map);
        let default_allow = req_map
            .and_then(|r| r.get("defaultAllow"))
            .is_none_or(OptValue::truthy);
        let allowed = allow_map
            .and_then(|a| a.get(ext_key.as_str()).or_else(|| a.get(name)))
            .map_or(default_allow, OptValue::truthy);
        (allowed, prefix)
    };
    if !allowed {
        return Err((
            ErrorId::BAD_REQUIRE,
            format!("Extension \"[{prefix}]/{name}\" is not allowed to be loaded"),
        ));
    }
    Ok(())
}

fn validate_tagformat_options(opts: &OptionList) -> Result<(), String> {
    let Some(tf) = opts.get("tagformat").and_then(OptValue::as_map) else {
        return Ok(());
    };
    for key in ["id", "url"] {
        if tf
            .get(key)
            .and_then(OptValue::as_str)
            .is_some_and(|s| !s.is_empty())
        {
            return Err(format!(
                "tagformat's '{key}' option is not supported (formula-core makes no MathML ids or URLs)"
            ));
        }
    }
    for key in ["tag", "ref"] {
        if let Some(val) = tf.get(key).and_then(OptValue::as_str)
            && !(key == "ref" && val.is_empty())
            && val.matches("{tag}").count() != 1
        {
            return Err(format!(
                "tagformat's '{key}' option must contain {{tag}} once"
            ));
        }
    }
    Ok(())
}

fn validate_texhtml_options(opts: &OptionList) -> Result<(), String> {
    if opts.get("allowTexHTML").is_some_and(OptValue::truthy) {
        return Err(
            "texhtml's allowTexHTML cannot be true: formula-core lays out math, not HTML"
                .to_owned(),
        );
    }
    Ok(())
}

/// MathJax `PrioritizedList`: smaller priority integer wins; later package in input list wins ties!
struct PrioritizedPkgList {
    items: Vec<(PkgId, i16)>,
}

impl PrioritizedPkgList {
    fn new() -> Self {
        Self { items: Vec::new() }
    }

    fn add(&mut self, pkg: PkgId, priority: i16) {
        let at = self
            .items
            .iter()
            .rposition(|(_, p)| priority >= *p)
            .map_or(0, |i| i + 1);
        self.items.insert(at, (pkg, priority));
    }

    fn contains(&self, pkg: PkgId) -> bool {
        self.items.iter().any(|(p, _)| *p == pkg)
    }
}

fn opt_val_as_string(v: &OptValue) -> Option<String> {
    match v {
        OptValue::Str(s) => Some(s.to_string()),
        OptValue::Num(n) => Some(n.to_string()),
        OptValue::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn opt_val_as_u8(v: &OptValue) -> u8 {
    match v {
        OptValue::Num(n) => (*n as i32).clamp(0, 9) as u8,
        OptValue::Str(s) => s.trim().parse::<u8>().unwrap_or(0).min(9),
        _ => 0,
    }
}

/// Compiles raw virtual atoms into `MacroBodyPiece`s + `MacroShapeSummary` (`#1..#9`, `##` -> `#`).
pub(crate) fn compile_macro_body_pieces(
    raw_atoms: &[VirtualAtom],
    arity: u8,
) -> (Arc<[MacroBodyPiece]>, MacroShapeSummary) {
    let mut pieces = Vec::with_capacity(raw_atoms.len());
    let mut shape = MacroShapeSummary {
        arity,
        ..MacroShapeSummary::default()
    };
    let mut open_braces = 0i32;
    let mut i = 0usize;
    while i < raw_atoms.len() {
        let va = &raw_atoms[i];
        let txt = va.text.as_str();
        match va.kind {
            LexAtomKind::OpenBrace => open_braces += 1,
            LexAtomKind::CloseBrace => {
                if open_braces == 0 {
                    shape.crossed_dyck = true;
                } else {
                    open_braces -= 1;
                }
            }
            LexAtomKind::CellSep => {
                shape.barriers = shape
                    .barriers
                    .union(crate::parse::element::BarrierMask::CELL_AMP)
            }
            LexAtomKind::ControlWord | LexAtomKind::ControlChar => {
                if let Some(fid) = va.frozen_elem
                    && let Some(spec) = TEX_ELEMENT_REGISTRY.element_by_id(fid)
                {
                    shape.barriers = shape.barriers.union(spec.algebra.barrier);
                    if spec.algebra.mutates_env {
                        shape.mutates_env = true;
                    }
                    if spec.algebra.mutates_container_state {
                        shape.mutates_container_state = true;
                    }
                    if spec.algebra.dyck != crate::parse::element::DyckContribution::Neutral {
                        shape.crossed_dyck = true;
                    }
                } else {
                    if matches!(txt, r"\\" | r"\cr" | r"\newline") {
                        shape.barriers = shape
                            .barriers
                            .union(crate::parse::element::BarrierMask::ROW_BRK);
                    }
                    if matches!(
                        txt,
                        r"\over"
                            | r"\atop"
                            | r"\choose"
                            | r"\above"
                            | r"\brace"
                            | r"\brack"
                            | r"\overwithdelims"
                            | r"\atopwithdelims"
                            | r"\abovewithdelims"
                    ) {
                        shape.barriers = shape
                            .barriers
                            .union(crate::parse::element::BarrierMask::OVER_SPLIT);
                    }
                    if matches!(
                        txt,
                        r"\def"
                            | r"\gdef"
                            | r"\edef"
                            | r"\xdef"
                            | r"\newcommand"
                            | r"\renewcommand"
                            | r"\providecommand"
                            | r"\let"
                            | r"\begingroup"
                            | r"\endgroup"
                    ) {
                        shape.mutates_env = true;
                    }
                }
            }
            LexAtomKind::HashMark => {
                if let Some(next) = raw_atoms.get(i + 1) {
                    if next.kind == LexAtomKind::HashMark {
                        pieces.push(MacroBodyPiece::Atom(next.clone()));
                        i += 2;
                        continue;
                    }
                    if next.kind == LexAtomKind::CharTok
                        && next.text.as_str().len() == 1
                        && let Some(d) = next
                            .text
                            .as_str()
                            .chars()
                            .next()
                            .and_then(|c| c.to_digit(10))
                        && (1..=9).contains(&d)
                    {
                        if (d as u8) <= arity {
                            pieces.push(MacroBodyPiece::Param((d - 1) as u8));
                        } else if arity > 0 {
                            pieces.push(MacroBodyPiece::IllegalParam);
                        } else {
                            pieces.push(MacroBodyPiece::Atom(va.clone()));
                            pieces.push(MacroBodyPiece::Atom(next.clone()));
                        }
                        i += 2;
                        continue;
                    }
                }
                if arity > 0 {
                    pieces.push(MacroBodyPiece::IllegalParam);
                    i += 1;
                    continue;
                }
            }
            _ => {}
        }
        pieces.push(MacroBodyPiece::Atom(va.clone()));
        i += 1;
    }
    if open_braces != 0 {
        shape.crossed_dyck = true;
    }
    (pieces.into(), shape)
}

fn build_config_user_cs_def(env: &mut BindingEnv, name: &str, def: &OptValue) -> UserControlSeqDef {
    let name_sym = env.intern_symbol(name);
    let zero_sp = RelSpan::new(0, 0);
    match def {
        OptValue::List(list) => {
            let body_str = list.first().and_then(opt_val_as_string).unwrap_or_default();
            let raw_body = tokenize_virtual_atoms(&body_str, LexMode::Math, zero_sp);
            let n = list.get(1).map_or(0, opt_val_as_u8);
            let (mut pieces, mut shape) = compile_macro_body_pieces(&raw_body, n);
            let _ = &mut pieces;
            if let Some(OptValue::List(tmpl_list)) = list.get(2) {
                let norm_pat = |s: &str| -> String {
                    let mut out = String::new();
                    let mut saw_ws = false;
                    for a in tokenize_virtual_atoms(s, LexMode::Math, zero_sp) {
                        match a.kind {
                            LexAtomKind::Comment => {}
                            LexAtomKind::Whitespace => saw_ws = true,
                            _ => {
                                if saw_ws && !out.is_empty() {
                                    out.push(' ');
                                }
                                saw_ws = false;
                                out.push_str(a.text.as_str());
                            }
                        }
                    }
                    if saw_ws && !out.is_empty() {
                        out.push(' ');
                    }
                    out
                };
                let leading_raw = tmpl_list
                    .first()
                    .and_then(opt_val_as_string)
                    .map(|s| norm_pat(&s))
                    .filter(|s| !s.is_empty());
                let leading_prefix: Option<Arc<str>> = leading_raw.map(Arc::from);
                let mut delims: Vec<Arc<str>> = Vec::with_capacity(usize::from(n));
                let mut any_delim = false;
                for idx in 1..=usize::from(n) {
                    let d = tmpl_list
                        .get(idx)
                        .and_then(opt_val_as_string)
                        .map(|s| norm_pat(&s))
                        .unwrap_or_default();
                    if !d.is_empty() {
                        any_delim = true;
                        for da in tokenize_virtual_atoms(&d, LexMode::Math, zero_sp) {
                            if !da.kind.is_trivia() {
                                shape.delimiter_bloom |=
                                    MacroShapeSummary::token_bloom_bit(da.text.as_str());
                            }
                        }
                    }
                    delims.push(Arc::from(d));
                }
                let param_delimiters = if any_delim {
                    shape.has_delimited_params = true;
                    Some(Arc::from(delims))
                } else {
                    None
                };
                let witness = UserControlSeqDef::compute_witness_ext(
                    name,
                    false,
                    None,
                    n,
                    None,
                    leading_prefix.as_deref(),
                    param_delimiters.as_deref(),
                    &pieces,
                );
                UserControlSeqDef {
                    name_sym,
                    def_id: None,
                    is_undefined_tombstone: false,
                    is_unexpandable_token: false,
                    frozen_element: None,
                    arity: n,
                    opt_default: None,
                    leading_prefix,
                    param_delimiters,
                    body: pieces,
                    shape,
                    witness_hash128: witness,
                }
            } else {
                let opt_default: Option<Arc<[VirtualAtom]>> = list
                    .get(2)
                    .and_then(opt_val_as_string)
                    .map(|s| Arc::from(tokenize_virtual_atoms(&s, LexMode::Math, zero_sp)));
                let witness = UserControlSeqDef::compute_witness(
                    name,
                    false,
                    None,
                    n,
                    opt_default.as_deref(),
                    None,
                    &pieces,
                );
                UserControlSeqDef {
                    name_sym,
                    def_id: None,
                    is_undefined_tombstone: false,
                    is_unexpandable_token: false,
                    frozen_element: None,
                    arity: n,
                    opt_default,
                    leading_prefix: None,
                    param_delimiters: None,
                    body: pieces,
                    shape,
                    witness_hash128: witness,
                }
            }
        }
        other => {
            let body_str = opt_val_as_string(other).unwrap_or_default();
            let raw_body = tokenize_virtual_atoms(&body_str, LexMode::Math, zero_sp);
            let (pieces, shape) = compile_macro_body_pieces(&raw_body, 0);
            let witness =
                UserControlSeqDef::compute_witness(name, false, None, 0, None, None, &pieces);
            UserControlSeqDef {
                name_sym,
                def_id: None,
                is_undefined_tombstone: false,
                is_unexpandable_token: false,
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
    }
}

fn build_config_user_env_def(env: &mut BindingEnv, name: &str, def: &OptValue) -> UserEnvDef {
    let zero_sp = RelSpan::new(0, 0);
    let (bdef, edef, n, opt_default) = match def {
        OptValue::List(list) => {
            let b = list.first().and_then(opt_val_as_string).unwrap_or_default();
            let e = list.get(1).and_then(opt_val_as_string).unwrap_or_default();
            let n = list.get(2).map_or(0, opt_val_as_u8);
            let opt: Option<Arc<[VirtualAtom]>> = list
                .get(3)
                .and_then(opt_val_as_string)
                .map(|s| Arc::from(tokenize_virtual_atoms(&s, LexMode::Math, zero_sp)));
            (b, e, n, opt)
        }
        other => (
            opt_val_as_string(other).unwrap_or_default(),
            String::new(),
            0,
            None,
        ),
    };
    let name_sym = env.intern_symbol(name);
    let raw_begin = tokenize_virtual_atoms(&bdef, LexMode::Math, zero_sp);
    let (begin_body, shape) = compile_macro_body_pieces(&raw_begin, n);
    let end_body: Arc<[VirtualAtom]> =
        Arc::from(tokenize_virtual_atoms(&edef, LexMode::Math, zero_sp));
    let witness =
        UserEnvDef::compute_witness(name, n, opt_default.as_deref(), &begin_body, &end_body);
    UserEnvDef {
        name_sym,
        def_id: None,
        arity: n,
        opt_default,
        begin_body,
        end_body,
        shape,
        witness_hash128: witness,
    }
}

fn apply_configmacros_to_env(env: &mut BindingEnv, opts: &OptionList, active_pkgs: PkgMask) {
    if let Some(OptValue::Map(active_map)) = opts.get("active") {
        for (k, def) in active_map.iter() {
            if k == EXPANDABLE {
                continue;
            }
            let mut chars = k.chars();
            if let Some(ch) = chars.next()
                && chars.next().is_none()
            {
                let mut buf = [0u8; 4];
                let ch_str = ch.encode_utf8(&mut buf);
                let cs_def = build_config_user_cs_def(env, ch_str, def);
                let sym = cs_def.name_sym;
                env.set_initial_binding(
                    NamespaceId::ACTIVE_CHAR,
                    sym,
                    BindingValue::ActiveChar(Arc::new(cs_def)),
                );
            }
        }
    }
    if let Some(OptValue::Map(macros_map)) = opts.get("macros") {
        // Respect package priority: if a higher-priority package (`prio < configmacros.prio == 3`)
        // already defines `k` in math mode, do not shadow it unless `configmacros` wins priority!
        let cfg_rank = env.pkg_ranks()[PKG_CONFIGMACROS.0 as usize];
        for (k, def) in macros_map.iter() {
            if k == EXPANDABLE {
                continue;
            }
            if let Some((existing_spec, _)) = TEX_ELEMENT_REGISTRY.resolve_control_seq(
                k,
                LexMode::Math,
                env.pkg_ranks(),
                active_pkgs,
            ) {
                let existing_rank = env.pkg_ranks()[existing_spec.package.0 as usize];
                if existing_rank < cfg_rank {
                    continue;
                }
            }
            let cs_def = build_config_user_cs_def(env, k, def);
            let sym = cs_def.name_sym;
            env.set_initial_binding(
                NamespaceId::CONTROL_SEQ,
                sym,
                BindingValue::ControlSeq(Arc::new(cs_def)),
            );
        }
    }
    if let Some(OptValue::Map(envs_map)) = opts.get("environments") {
        let cfg_rank = env.pkg_ranks()[PKG_CONFIGMACROS.0 as usize];
        for (k, def) in envs_map.iter() {
            if k == EXPANDABLE {
                continue;
            }
            if let Some((existing_spec, _)) =
                TEX_ELEMENT_REGISTRY.resolve_environment(k, env.pkg_ranks(), active_pkgs)
            {
                let existing_rank = env.pkg_ranks()[existing_spec.package.0 as usize];
                if existing_rank < cfg_rank {
                    continue;
                }
            }
            let env_def = build_config_user_env_def(env, k, def);
            let sym = env_def.name_sym;
            env.set_initial_binding(
                NamespaceId::ENVIRONMENT,
                sym,
                BindingValue::Environment(Arc::new(env_def)),
            );
        }
    }
}

fn apply_tagformat_and_mathtools_tagforms(
    env: &mut BindingEnv,
    opts: &OptionList,
    active_pkgs: PkgMask,
) {
    if active_pkgs.contains(PKG_MATHTOOLS)
        && let Some(forms) = opts
            .get("mathtools")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get("tagforms"))
            .and_then(OptValue::as_map)
    {
        for (id, val) in forms.iter() {
            if id == EXPANDABLE {
                continue;
            }
            if let OptValue::List(list) = val {
                let text = |idx: usize| -> String {
                    list.get(idx)
                        .and_then(OptValue::as_str)
                        .unwrap_or("")
                        .to_owned()
                };
                let left_src = text(0);
                let right_src = text(1);
                let fmt = text(2).trim().to_owned();
                let sym = env.intern_symbol(id);
                let tf = refs_tags::make_tag_form_binding_from_env(
                    sym,
                    &left_src,
                    &right_src,
                    (!fmt.is_empty()).then_some(fmt.as_str()),
                    env,
                );
                env.set_initial_binding(
                    NamespaceId::TAG_FORM,
                    sym,
                    BindingValue::TagForm(Arc::new(tf)),
                );
            }
        }
    }
    if active_pkgs.contains(PKG_TAGFORMAT)
        && let Some(tf_map) = opts.get("tagformat").and_then(OptValue::as_map)
        && let Some(tag_tmpl) = tf_map.get("tag").and_then(OptValue::as_str)
        && tag_tmpl != "({tag})"
    {
        let (left, right) = tag_tmpl.split_once("{tag}").unwrap_or((tag_tmpl, ""));
        let def_sym = env.intern_symbol("default");
        let tf = refs_tags::make_tag_form_binding_from_env(def_sym, left, right, None, env);
        env.set_initial_binding(
            NamespaceId::TAG_FORM,
            def_sym,
            BindingValue::TagForm(Arc::new(tf)),
        );
        env.set_active_tag_form(Some(def_sym));
    }
}

fn compute_autoload_mask(opts: &OptionList, active_pkgs: PkgMask) -> PkgMask {
    if !active_pkgs.contains(PKG_AUTOLOAD) {
        return PkgMask::EMPTY;
    }
    let custom_map = opts.get("autoload").and_then(OptValue::as_map);
    let mut mask = PkgMask::EMPTY;
    for &(ext_name, pkg_id) in &DEFAULT_AUTOLOAD_PKGS {
        if active_pkgs.contains(pkg_id) {
            continue;
        }
        let enabled = match custom_map.and_then(|m| m.get(ext_name)) {
            Some(OptValue::List(l)) => {
                if l.len() == 2 && matches!(l[0], OptValue::List(_)) {
                    l.iter()
                        .any(|sub| sub.as_list().is_some_and(|sl| !sl.is_empty()))
                } else {
                    !l.is_empty()
                }
            }
            Some(_) => false,
            None => true,
        };
        if enabled && check_require_allowed(opts, ext_name).is_ok() {
            mask.insert(pkg_id);
        }
    }
    mask
}

/// Validates MathJax `OptionList` (`suite.tsv`) and produces a pure CoW [`BindingEnv`].
pub(crate) fn configure_binding_env_from_options(user: &OptionList) -> Result<BindingEnv, String> {
    let mut tex_opts = option_list(TEX_OPTIONS);
    let tags_opts = option_list(TAGS_OPTIONS);

    let raw_packages: Vec<(String, Option<i16>)> = match user.get("packages") {
        Some(OptValue::List(list)) => list
            .iter()
            .filter_map(|p| match p {
                OptValue::List(pair) => match &pair[..] {
                    [name, priority] => Some((
                        name.as_str()?.to_owned(),
                        priority
                            .as_num()
                            .map(|n| (n as i32).clamp(-30_000, 30_000) as i16),
                    )),
                    _ => None,
                },
                other => Some((other.as_str()?.to_owned(), None)),
            })
            .collect(),
        _ => vec![("base".to_owned(), None)],
    };

    // Inject `physics` implicit `requires` (`["ams", "boldsymbol"]`) before it, matching `pkg_catalog.rs`.
    let mut listed: Vec<(String, Option<i16>)> = Vec::with_capacity(raw_packages.len() + 4);
    for (p, prio) in &raw_packages {
        if p == "physics" {
            for req in ["ams", "boldsymbol"] {
                if !raw_packages.iter().chain(&listed).any(|(q, _)| q == req) {
                    listed.push((req.to_owned(), None));
                }
            }
        }
        listed.push((p.clone(), *prio));
    }

    let mut prio_list = PrioritizedPkgList::new();
    for (name, prio_opt) in listed.iter().rev() {
        if let Some(spec) = lookup_package_by_name(name) {
            if is_text_only_package(spec.id) {
                return Err(format!("Package '{name}' doesn't target the proper parser"));
            }
            let prio = prio_opt
                .filter(|&p| p != 0)
                .unwrap_or(spec.default_priority);
            if !prio_list.contains(spec.id) {
                prio_list.add(spec.id, prio);
            }
        }
    }

    // Build `configuration.options` from loaded packages in priority order:
    let mut config_opts = OptionList::new();
    for &(pkg_id, _) in &prio_list.items {
        crate::options::insert_defaults(&mut config_opts, pkg_option_defaults(pkg_id));
    }

    let mut own = OptionList::new();
    let mut rest = OptionList::new();
    for (key, value) in user {
        if tex_opts.contains_key(key) {
            own.insert(key.clone(), value.clone());
        } else {
            rest.insert(key.clone(), value.clone());
        }
    }
    user_options(&mut tex_opts, &[&own])?;

    let extra: Vec<OptionList> = rest
        .keys()
        .filter_map(|k| lookup_package_by_name(k).map(|s| option_list(pkg_option_defaults(s.id))))
        .collect();
    let mut defaults_refs: Vec<&OptionList> = vec![&tex_opts, &tags_opts];
    defaults_refs.extend(extra.iter());

    let mut merged_opts = OptionList::new();
    default_options(&mut merged_opts, &defaults_refs);
    default_options(&mut merged_opts, &[&config_opts]);
    user_options(&mut merged_opts, &[&rest])?;
    validate_texhtml_options(&merged_opts)?;
    validate_tagformat_options(&merged_opts)?;

    // Determine active text packages when `textmacros` is active:
    let mut active_mask = PkgMask::EMPTY;
    for &(pkg_id, _) in &prio_list.items {
        active_mask.insert(pkg_id);
    }

    let mut text_prio_list = PrioritizedPkgList::new();
    if active_mask.contains(PKG_TEXTMACROS) {
        let mut text_names: Vec<String> = merged_opts
            .get("textmacros")
            .and_then(OptValue::as_map)
            .and_then(|t| t.get("packages"))
            .and_then(OptValue::as_list)
            .map(|list| {
                list.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_else(|| vec!["text-base".to_owned()]);
        if active_mask.contains(PKG_BBOLDX) && !text_names.iter().any(|n| n == "text-bboldx") {
            text_names.push("text-bboldx".to_owned());
        }
        if active_mask.contains(PKG_TEXTCOMP) && !text_names.iter().any(|n| n == "text-textcomp") {
            text_names.push("text-textcomp".to_owned());
        }
        for name in text_names.iter().rev() {
            if let Some(tspec) = lookup_package_by_name(name)
                && !text_prio_list.contains(tspec.id)
            {
                text_prio_list.add(tspec.id, tspec.default_priority);
                active_mask.insert(tspec.id);
            }
        }
    }

    let mut pkg_ranks = [u16::MAX; 64];
    for (rank, &(pkg_id, _)) in prio_list.items.iter().enumerate() {
        pkg_ranks[pkg_id.0 as usize] = rank as u16;
    }
    let base_text_rank = prio_list.items.len() as u16;
    for (idx, &(tpkg_id, _)) in text_prio_list.items.iter().enumerate() {
        pkg_ranks[tpkg_id.0 as usize] = base_text_rank + (idx as u16);
    }

    let autoload_mask = compute_autoload_mask(&merged_opts, active_mask);

    let max_macros = merged_opts
        .get("maxMacros")
        .and_then(OptValue::as_num)
        .map(|n| n.max(0.0) as u32)
        .unwrap_or(1000);
    let max_buffer = merged_opts
        .get("maxBuffer")
        .and_then(OptValue::as_num)
        .map(|n| n.max(0.0) as u32)
        .unwrap_or(5 * 1024);

    let mut env = BindingEnv::with_packages_and_ranks(active_mask, autoload_mask, pkg_ranks);
    env.set_budget_limits(max_macros, max_buffer);
    env.set_config_options(Arc::new(merged_opts.clone()));

    if active_mask.contains(PKG_CONFIGMACROS) {
        apply_configmacros_to_env(&mut env, &merged_opts, active_mask);
    }
    apply_tagformat_and_mathtools_tagforms(&mut env, &merged_opts, active_mask);

    Ok(env)
}

/// Builds a [`BindingEnv`] from public [`RenderOptions`] (`formulas.tsv` & Stage-3 rendering).
pub(crate) fn configure_binding_env_from_render_options(
    options: &RenderOptions,
) -> Result<BindingEnv, Error> {
    let mut packages: Vec<String> = DEFAULT_RENDER_PACKAGES
        .iter()
        .map(|p| (*p).to_owned())
        .collect();
    for package in &options.packages {
        if lookup_package_by_name(package).is_none() {
            return Err(Error::Options(format!("unknown package '{package}'")));
        }
        if !packages.contains(package) {
            packages.push(package.clone());
        }
    }

    let mut user = OptionList::new();
    let entry = |p: &String| {
        if DEFAULT_RENDER_PACKAGES.contains(&p.as_str()) {
            OptValue::from(p.clone())
        } else {
            OptValue::from(vec![OptValue::from(p.clone()), OptValue::Num(-1.0)])
        }
    };
    user.insert(
        "packages".into(),
        OptValue::from(packages.iter().map(entry).collect::<Vec<_>>()),
    );
    user.insert(
        "tags".into(),
        OptValue::from(match options.tags {
            TagMode::None => "none",
            TagMode::Ams => "ams",
            TagMode::All => "all",
        }),
    );
    user.insert(
        "tagSide".into(),
        OptValue::from(match options.tag_side {
            TagSide::Right => "right",
            TagSide::Left => "left",
        }),
    );

    for (package, values) in &options.package_options {
        let Some(spec) = lookup_package_by_name(package) else {
            return Err(Error::Options(format!("unknown package '{package}'")));
        };
        let defaults = option_list(pkg_option_defaults(spec.id));
        let top_level = package == "texhtml";
        let own = if top_level {
            defaults
        } else {
            defaults
                .get(package.as_str())
                .and_then(OptValue::as_map)
                .cloned()
                .unwrap_or_default()
        };
        let mut block = OptionList::new();
        for (key, val) in values {
            match own.get(key.as_str()) {
                None => return Err(Error::Options(format!("Invalid option: {key}"))),
                Some(OptValue::Bool(_)) if !matches!(val.trim(), "true" | "false") => {
                    return Err(Error::Options(format!(
                        "Value for key '{key}' is not of the expected type"
                    )));
                }
                _ => {}
            }
            let opt_v = match (own.get(key.as_str()), val.trim()) {
                (Some(OptValue::Bool(_)), v) => OptValue::Bool(v == "true"),
                _ if package == "tagformat" => OptValue::from(val.clone()),
                (_, v) => OptValue::from(v.to_owned()),
            };
            block.insert(key.clone().into(), opt_v);
        }
        if top_level {
            validate_texhtml_options(&block).map_err(Error::Options)?;
        } else {
            user.insert(package.clone().into(), OptValue::from(block));
        }
    }

    let mut env = configure_binding_env_from_options(&user).map_err(Error::Options)?;
    if !options.labels.is_empty() {
        let mut opts = Arc::clone(env.config_options());
        let mut lbl_map = OptionList::new();
        for (k, v) in &options.labels {
            lbl_map.insert(k.clone().into(), OptValue::from(v.clone()));
        }
        Arc::make_mut(&mut opts).insert("hostLabels".into(), OptValue::from(lbl_map));
        env.set_config_options(opts);
    }
    Ok(env)
}

// ============================================================================
// 4. Shared Raw-Text, Delimiter, Dimension & Color Helpers for Element Modules
// ============================================================================

/// Builds a `SemanticItem` for a styled math or text symbol under `host.active_style()`.
pub(crate) fn make_sym_item(
    host: &Host<'_, '_>,
    ch: char,
    class: SemAtomClass,
    sym_kind: SymKind,
    span: RelSpan,
) -> SemanticItem {
    let st = host.active_style();
    if st.in_text || host.lex_mode() == LexMode::Text {
        let font = if st.font == FontChoice::DefaultMath {
            FontChoice::Roman
        } else {
            st.font
        };
        return SemanticItem {
            rel_src_start: span.rel_start,
            src_len: span.len,
            node: Arc::new(SemanticNode::new(
                span.len,
                SemanticKind::Sym {
                    raw_ch: ch,
                    styled_ch: ch,
                    font,
                    bold_mode: st.bold_mode,
                    in_text: true,
                    class: SemAtomClass::Ord,
                },
            )),
        };
    }
    (host.registry().hooks.build_styled_symbol)(ch, class, sym_kind, st, span)
}

/// Builds a `SemanticItem` classifying `ch` with `classify_char` under `host.active_style()`.
pub(crate) fn make_classified_math_char(
    host: &Host<'_, '_>,
    ch: char,
    span: RelSpan,
) -> SemanticItem {
    let mut st = host.active_style();
    st.in_text = false;
    (host.registry().hooks.build_default_char)(ch, LexMode::Math, st, span)
}

#[inline]
pub(crate) fn font_choice_to_variant(fc: FontChoice) -> Option<Variant> {
    Some(match fc {
        FontChoice::DefaultMath => return None,
        FontChoice::Roman => Variant::Normal,
        FontChoice::Bold => Variant::Bold,
        FontChoice::Italic => Variant::Italic,
        FontChoice::BoldItalic => Variant::BoldItalic,
        FontChoice::Cal | FontChoice::ScriptFont => Variant::Script,
        FontChoice::BoldCal => Variant::BoldScript,
        FontChoice::Frak => Variant::Fraktur,
        FontChoice::BoldFrak => Variant::BoldFraktur,
        FontChoice::DoubleStruck => Variant::DoubleStruck,
        FontChoice::Sans => Variant::SansSerif,
        FontChoice::SansBold => Variant::SansSerifBold,
        FontChoice::SansItalic => Variant::SansSerifItalic,
        FontChoice::Mono => Variant::Monospace,
    })
}

#[inline]
pub(crate) fn rebind_child(mut item: SemanticItem, parent_start: u32) -> SemanticItem {
    item.rel_src_start = item.rel_src_start.saturating_sub(parent_start);
    item
}

#[inline]
pub(crate) fn eat_optional_star(host: &mut Host<'_, '_>) -> Option<RelSpan> {
    host.skip_trivia();
    let is_star = host
        .peek_atom(0)
        .is_some_and(|p| p.kind == LexAtomKind::CharTok && p.text == "*");
    if is_star {
        Some(host.eat_atom(RoleTag::OPT_0, SemTokClass::Operator))
    } else {
        None
    }
}

/// Expands any leading user macro (0-arg or parameterized if non-delimited 0-arg? Wait: full user
/// macro expansion via `step` is async; for raw argument readers like `GetArgument`, MathJax expands
/// 0-arg macros AND parameterized macros at the start of `GetArgument` / `GetDelimiter`).
/// Here we provide an `async` helper that expands leading user macros cleanly on `Host`!
pub(crate) async fn expand_leading_macros_for_arg(host: &mut Host<'_, '_>) -> bool {
    loop {
        host.skip_trivia();
        let Some(peek) = host.peek_atom(0) else {
            return true;
        };
        if !matches!(
            peek.kind,
            LexAtomKind::ControlWord | LexAtomKind::ControlChar
        ) || peek.frozen_elem.is_some()
        {
            return true;
        }
        let cs_name = peek.text.strip_prefix('\\').unwrap_or(peek.text).to_owned();
        let cs_span = peek.span;
        let sym = host.intern_symbol(&cs_name);
        let Some(BindingValue::ControlSeq(user_def)) = host
            .resolve_symbol(NamespaceId::CONTROL_SEQ, sym, cs_span)
            .value
        else {
            return true;
        };
        if user_def.is_undefined_tombstone || user_def.frozen_element.is_some() {
            return true;
        }
        if !expand_user_def_inline(host, &cs_name, &user_def) {
            return false;
        }
    }
}

/// Expands a single `UserControlSeqDef` invocation at the front of `host` onto a `SpliceFrame`.
pub(crate) fn expand_user_def_inline(
    host: &mut Host<'_, '_>,
    cs_name: &str,
    user_def: &UserControlSeqDef,
) -> bool {
    let call_sp = host.eat_atom(RoleTag::CMD, SemTokClass::MacroCall);
    let mut total_sp = call_sp;

    if let Some(prefix) = user_def.leading_prefix.as_deref() {
        let mut matched = String::new();
        for target_ch in prefix.chars() {
            if target_ch == ' ' {
                host.skip_trivia();
                matched.push(' ');
                continue;
            }
            let Some(p) = host.peek_raw_atom(0) else {
                let off = host.last_rel_end();
                (host.registry().hooks.on_macro_prefix_mismatch)(host, cs_name, total_sp, off);
                return false;
            };
            let txt = p.text;
            if !prefix[matched.len()..].starts_with(txt) {
                let off = p.span.end();
                (host.registry().hooks.on_macro_prefix_mismatch)(host, cs_name, total_sp, off);
                return false;
            }
            matched.push_str(txt);
            let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Parameter);
            total_sp = total_sp.cover(sp);
            if matched.len() >= prefix.len() {
                break;
            }
        }
    }

    let mut args: Vec<Vec<VirtualAtom>> = Vec::with_capacity(usize::from(user_def.arity));
    let mut arg_idx = 0u8;
    if user_def.arity > 0
        && let Some(default_toks) = &user_def.opt_default
    {
        host.skip_trivia();
        if host
            .peek_atom(0)
            .is_some_and(|p| p.kind == LexAtomKind::OpenBracket)
        {
            let Some((opt_toks, opt_sp)) = read_raw_bracket_atoms(host, cs_name, call_sp) else {
                return false;
            };
            total_sp = total_sp.cover(opt_sp);
            args.push(opt_toks);
        } else {
            args.push(default_toks.to_vec());
        }
        arg_idx = 1;
    }

    while arg_idx < user_def.arity {
        if let Some(delims) = &user_def.param_delimiters
            && let Some(d_str) = delims.get(usize::from(arg_idx))
            && !d_str.is_empty()
        {
            let Some((arg_toks, arg_sp)) = read_raw_delimited_atoms(host, cs_name, d_str, total_sp)
            else {
                return false;
            };
            total_sp = total_sp.cover(arg_sp);
            args.push(arg_toks);
        } else {
            let Some((arg_toks, arg_sp)) = read_raw_undelimited_atoms(host, cs_name) else {
                return false;
            };
            total_sp = total_sp.cover(arg_sp);
            args.push(arg_toks);
        }
        arg_idx += 1;
    }

    let mut expanded = Vec::with_capacity(user_def.body.len() + 4);
    let mut byte_len = 0u32;
    for piece in user_def.body.iter() {
        match piece {
            MacroBodyPiece::Atom(va) => {
                let mut cloned = va.clone();
                cloned.origin_span = total_sp;
                byte_len = byte_len.saturating_add(cloned.text.as_str().len() as u32);
                expanded.push(cloned);
            }
            MacroBodyPiece::Param(p) => {
                if let Some(rep) = args.get(usize::from(*p)) {
                    for rt in rep {
                        byte_len = byte_len.saturating_add(rt.text.as_str().len() as u32);
                        expanded.push(rt.clone());
                    }
                }
            }
            MacroBodyPiece::IllegalParam => {
                let off = host.last_rel_end();
                (host.registry().hooks.on_illegal_macro_param)(host, total_sp, off);
                return false;
            }
        }
    }

    let frame = HostSpliceFrame {
        atoms: expanded.into(),
        idx: 0,
        call_span: total_sp,
        def_id: user_def.def_id,
        byte_len,
        isolated_eof: false,
        after_eof_atom: None,
    };
    host.push_splice(frame, None)
}

fn read_raw_bracket_atoms(
    host: &mut Host<'_, '_>,
    cs_name: &str,
    call_sp: RelSpan,
) -> Option<(Vec<VirtualAtom>, RelSpan)> {
    let open_sp = host.eat_atom(RoleTag::OPT_0, SemTokClass::Delimiter);
    let mut total_sp = call_sp.cover(open_sp);
    let mut out = Vec::new();
    let mut depth = 0u32;
    while let Some(p) = host.peek_raw_atom(0) {
        let kind = p.kind;
        let text = p.text.to_owned();
        let frozen = p.frozen_elem;
        let alias = p.alias_sym;
        if depth == 0 && kind == LexAtomKind::CloseBracket {
            let close_sp = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
            total_sp = total_sp.cover(close_sp);
            return Some((out, total_sp));
        }
        if kind == LexAtomKind::OpenBrace {
            depth += 1;
        } else if kind == LexAtomKind::CloseBrace {
            if depth == 0 {
                let close_sp = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                (host.registry().hooks.on_extra_close_in_opt_arg)(host, close_sp);
                return None;
            }
            depth -= 1;
        }
        let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Parameter);
        total_sp = total_sp.cover(sp);
        out.push(VirtualAtom {
            kind,
            text: CompactAtomText::from_str_slice(&text),
            origin_span: sp,
            frozen_elem: frozen,
            alias_sym: alias,
        });
    }
    let off = host.last_rel_end();
    (host.registry().hooks.on_unclosed_opt_macro_arg)(host, cs_name, total_sp, off);
    None
}

pub(crate) fn read_raw_undelimited_atoms(
    host: &mut Host<'_, '_>,
    cs_name: &str,
) -> Option<(Vec<VirtualAtom>, RelSpan)> {
    host.skip_trivia();
    let Some(peek) = host.peek_atom(0) else {
        let off = host.last_rel_end();
        (host.registry().hooks.on_missing_macro_arg)(
            host,
            cs_name.strip_prefix('\\').unwrap_or(cs_name),
            RelSpan::new(off, 0),
            off,
        );
        return None;
    };
    if peek.kind == LexAtomKind::CloseBrace {
        let sp = peek.span;
        let _ = host.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
        (host.registry().hooks.on_extra_close_for_arg)(host, cs_name, sp);
        return None;
    }
    if peek.kind != LexAtomKind::OpenBrace {
        let kind = peek.kind;
        let txt = peek.text.to_owned();
        let frozen = peek.frozen_elem;
        let alias = peek.alias_sym;
        let sp = host.eat_atom(RoleTag::ARG_0, SemTokClass::Parameter);
        return Some((
            vec![VirtualAtom {
                kind,
                text: CompactAtomText::from_str_slice(&txt),
                origin_span: sp,
                frozen_elem: frozen,
                alias_sym: alias,
            }],
            sp,
        ));
    }

    let open_sp = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
    let mut total_sp = open_sp;
    let mut out = Vec::new();
    let mut depth = 1u32;
    while let Some(p) = host.peek_raw_atom(0) {
        let kind = p.kind;
        let txt = p.text.to_owned();
        let frozen = p.frozen_elem;
        let alias = p.alias_sym;
        if kind == LexAtomKind::OpenBrace {
            depth += 1;
        } else if kind == LexAtomKind::CloseBrace {
            depth -= 1;
            if depth == 0 {
                let close_sp = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                total_sp = total_sp.cover(close_sp);
                return Some((out, total_sp));
            }
        }
        let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Parameter);
        total_sp = total_sp.cover(sp);
        out.push(VirtualAtom {
            kind,
            text: CompactAtomText::from_str_slice(&txt),
            origin_span: sp,
            frozen_elem: frozen,
            alias_sym: alias,
        });
    }
    let off = host.last_rel_end();
    (host.registry().hooks.on_runaway_macro_arg)(host, total_sp, off);
    None
}

fn read_raw_delimited_atoms(
    host: &mut Host<'_, '_>,
    cs_name: &str,
    delim: &str,
    call_sp: RelSpan,
) -> Option<(Vec<VirtualAtom>, RelSpan)> {
    let mut total_sp = call_sp;
    let mut out: Vec<VirtualAtom> = Vec::new();
    let mut brace_depth = 0u32;
    loop {
        if brace_depth == 0 {
            let mut matched = 0usize;
            let mut k = 0usize;
            while matched < delim.len() {
                let Some(p) = host.peek_raw_atom(k) else {
                    break;
                };
                if p.kind == LexAtomKind::Comment {
                    k += 1;
                    continue;
                }
                if p.kind == LexAtomKind::Whitespace {
                    if delim.as_bytes()[matched] == b' ' {
                        matched += 1;
                        k += 1;
                        continue;
                    }
                    break;
                }
                if delim[matched..].starts_with(p.text) {
                    matched += p.text.len();
                    k += 1;
                } else {
                    break;
                }
            }
            if matched == delim.len() {
                for _ in 0..k {
                    let sp = host.eat_raw_atom(RoleTag::SEP, SemTokClass::Parameter);
                    total_sp = total_sp.cover(sp);
                }
                if out.len() >= 2
                    && out
                        .first()
                        .is_some_and(|f| f.kind == LexAtomKind::OpenBrace)
                    && out
                        .last()
                        .is_some_and(|l| l.kind == LexAtomKind::CloseBrace)
                {
                    let mut d = 0i32;
                    let mut wraps_whole = true;
                    for (idx, tok) in out.iter().enumerate() {
                        if tok.kind == LexAtomKind::OpenBrace {
                            d += 1;
                        } else if tok.kind == LexAtomKind::CloseBrace {
                            d -= 1;
                            if d == 0 && idx + 1 < out.len() {
                                wraps_whole = false;
                                break;
                            }
                        }
                    }
                    if wraps_whole && d == 0 {
                        out.remove(0);
                        out.pop();
                    }
                }
                return Some((out, total_sp));
            }
        }
        let Some(p) = host.peek_raw_atom(0) else {
            break;
        };
        let kind = p.kind;
        let txt = p.text.to_owned();
        let frozen = p.frozen_elem;
        let alias = p.alias_sym;
        if kind == LexAtomKind::OpenBrace {
            brace_depth += 1;
        } else if kind == LexAtomKind::CloseBrace {
            if brace_depth == 0 {
                break;
            }
            brace_depth -= 1;
        }
        let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Parameter);
        total_sp = total_sp.cover(sp);
        out.push(VirtualAtom {
            kind,
            text: CompactAtomText::from_str_slice(&txt),
            origin_span: sp,
            frozen_elem: frozen,
            alias_sym: alias,
        });
    }
    let off = host.last_rel_end();
    if brace_depth > 0 {
        (host.registry().hooks.on_runaway_macro_arg)(host, total_sp, off);
    } else {
        (host.registry().hooks.on_delimited_arg_mismatch)(
            host,
            cs_name.strip_prefix('\\').unwrap_or(cs_name),
            delim,
            total_sp,
            off,
        );
    }
    None
}

/// Reads a raw braced `{...}` or single-token string argument (MathJax `GetArgument`),
/// expanding leading user macros first.
pub(crate) async fn read_raw_arg_text_checked(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    role: RoleTag,
    sem_class: SemTokClass,
) -> Option<(String, RelSpan)> {
    if !expand_leading_macros_for_arg(host).await {
        return None;
    }
    read_raw_arg_text_no_expand(host, caller_display, role, sem_class)
}

/// Reads a raw braced `{...}` or single-token string argument WITHOUT expanding leading macros
/// (used for `\newcommand{\foo}`, `\begin{env}`, `\end{env}`, `\newenvironment{env}`, etc.).
pub(crate) fn read_raw_arg_text_no_expand(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    role: RoleTag,
    sem_class: SemTokClass,
) -> Option<(String, RelSpan)> {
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
    let peek_span = peek.span;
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
    if peek_kind != LexAtomKind::OpenBrace {
        let txt = peek.text.to_owned();
        let sp = host.eat_atom(role, sem_class);
        let _ = peek_span;
        return Some((txt, sp));
    }

    let open_sp = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
    let mut total_sp = open_sp;
    let mut out = String::new();
    let mut depth = 1u32;
    let mut prev_was_control_word = false;
    while let Some(p) = host.peek_raw_atom(0) {
        let kind = p.kind;
        let txt = p.text.to_owned();
        if kind == LexAtomKind::Comment {
            let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
            continue;
        }
        if kind == LexAtomKind::OpenBrace {
            depth += 1;
        } else if kind == LexAtomKind::CloseBrace {
            depth -= 1;
            if depth == 0 {
                let close_sp = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                total_sp = total_sp.cover(close_sp);
                return Some((out, total_sp));
            }
        }
        let sp = host.eat_raw_atom(role, sem_class);
        total_sp = total_sp.cover(sp);
        if prev_was_control_word && txt.bytes().next().is_some_and(|b| b.is_ascii_alphabetic()) {
            out.push(' ');
        }
        out.push_str(&txt);
        prev_was_control_word = kind == LexAtomKind::ControlWord;
    }
    let off = host.last_rel_end();
    host.emit_strict_error(
        ErrorId::MISSING_CLOSE_BRACE,
        "Missing close brace",
        total_sp,
        off,
    );
    None
}

/// Reads an optional raw `[...]` string argument (without lowering bracket contents as math!).
/// Used by `\cfrac[l]`, `\smash[t]`, `\makebox[w][s]`, `\framebox[w][s]`, `\parbox[p]{w}`,
/// `\bbox[...]`, `\enclose{...}[...]`, `\cancel[...]`, `\newcommand{\x}[n][def]`, `\xmathstrut[...]`, etc.
pub(crate) fn read_raw_opt_bracket_checked(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    role: RoleTag,
) -> Result<Option<(String, RelSpan)>, ()> {
    host.skip_trivia();
    let Some(peek) = host.peek_atom(0) else {
        return Ok(None);
    };
    if peek.kind != LexAtomKind::OpenBracket {
        return Ok(None);
    }
    let open_sp = host.eat_atom(role, SemTokClass::Delimiter);
    let mut total_sp = open_sp;
    let mut out = String::new();
    let mut brace_depth = 0u32;
    let mut prev_was_control_word = false;
    while let Some(p) = host.peek_raw_atom(0) {
        let kind = p.kind;
        let txt = p.text.to_owned();
        if kind == LexAtomKind::Comment {
            let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
            continue;
        }
        if brace_depth == 0 && kind == LexAtomKind::CloseBracket {
            let close_sp = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
            total_sp = total_sp.cover(close_sp);
            return Ok(Some((out, total_sp)));
        }
        if kind == LexAtomKind::OpenBrace {
            brace_depth += 1;
        } else if kind == LexAtomKind::CloseBrace {
            if brace_depth == 0 {
                let close_sp = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                host.emit_strict_error(
                    ErrorId::EXTRA_CLOSE_MISSING_OPEN,
                    "Extra close brace or missing open brace",
                    close_sp,
                    close_sp.end(),
                );
                return Err(());
            }
            brace_depth -= 1;
        }
        let sp = host.eat_raw_atom(role, SemTokClass::Plain);
        total_sp = total_sp.cover(sp);
        if prev_was_control_word && txt.bytes().next().is_some_and(|b| b.is_ascii_alphabetic()) {
            out.push(' ');
        }
        out.push_str(&txt);
        prev_was_control_word = kind == LexAtomKind::ControlWord;
    }
    let off = host.last_rel_end();
    if brace_depth > 0 {
        host.emit_strict_error(
            ErrorId::EXTRA_OPEN_MISSING_CLOSE,
            "Extra open brace or missing close brace",
            total_sp,
            off,
        );
    } else {
        let bare = caller_display.strip_prefix('\\').unwrap_or(caller_display);
        (host.registry().hooks.on_unclosed_opt_macro_arg)(host, bare, total_sp, off);
    }
    Err(())
}

// ── Delimiter Lookup & Readers ──────────────────────────────────────────────

const DELIMS_BASE: &[(&str, char)] = &[
    ("(", '('),
    (")", ')'),
    ("[", '['),
    ("]", ']'),
    ("<", '⟨'),
    (">", '⟩'),
    ("\\lt", '⟨'),
    ("\\gt", '⟩'),
    ("/", '/'),
    ("|", '|'),
    (".", '\0'),
    ("\\lmoustache", '⎰'),
    ("\\rmoustache", '⎱'),
    ("\\lgroup", '⟮'),
    ("\\rgroup", '⟯'),
    ("\\arrowvert", '⏐'),
    ("\\Arrowvert", '‖'),
    ("\\bracevert", '⎪'),
    ("\\Vert", '‖'),
    ("\\|", '‖'),
    ("\\vert", '|'),
    ("\\uparrow", '↑'),
    ("\\downarrow", '↓'),
    ("\\updownarrow", '↕'),
    ("\\Uparrow", '⇑'),
    ("\\Downarrow", '⇓'),
    ("\\Updownarrow", '⇕'),
    ("\\backslash", '\\'),
    ("\\rangle", '⟩'),
    ("\\langle", '⟨'),
    ("\\rbrace", '}'),
    ("\\lbrace", '{'),
    ("\\}", '}'),
    ("\\{", '{'),
    ("\\rceil", '⌉'),
    ("\\lceil", '⌈'),
    ("\\rfloor", '⌋'),
    ("\\lfloor", '⌊'),
    ("\\lbrack", '['),
    ("\\rbrack", ']'),
];

const DELIMS_AMS: &[(&str, char)] = &[
    ("\\ulcorner", '⌜'),
    ("\\urcorner", '⌝'),
    ("\\llcorner", '⌞'),
    ("\\lrcorner", '⌟'),
    ("\\lvert", '|'),
    ("\\rvert", '|'),
    ("\\lVert", '‖'),
    ("\\rVert", '‖'),
];

const DELIMS_MATHTOOLS: &[(&str, char)] = &[("\\lparen", '('), ("\\rparen", ')')];

const DELIMS_BBOLDX: &[(&str, char)] = &[
    ("\\bbLparen", '\u{2985}'),
    ("\\bbRparen", '\u{2986}'),
    ("\\bbLbrack", '\u{27E6}'),
    ("\\bbRbrack", '\u{27E7}'),
    ("\\bbLangle", '\u{27EA}'),
    ("\\bbRangle", '\u{27EB}'),
    ("\\bfbbLparen", '\u{2985}'),
    ("\\bfbbRparen", '\u{2986}'),
    ("\\bfbbLbrack", '\u{27E6}'),
    ("\\bfbbRbrack", '\u{27E7}'),
    ("\\bfbbLangle", '\u{27EA}'),
    ("\\bfbbRangle", '\u{27EB}'),
];

/// Resolves a delimiter token (`"("`, `"."`, `"\\|"`, `"\\lvert"`, or `\let\x=\|` user delimiter)
/// into `Some(None)` for invisible `.` (`'\0'`) or `Some(Some(ch))` for a visible delimiter,
/// or `None` if unrecognized in the active packages / `BindingEnv`.
pub(crate) fn lookup_delimiter_str(
    host: &mut Host<'_, '_>,
    token_str: &str,
    ref_span: RelSpan,
) -> Option<Option<char>> {
    let trimmed = token_str.trim();
    if trimmed.is_empty() {
        return None;
    }
    let map_ch = |c: char| if c == '\0' { None } else { Some(c) };

    if trimmed.starts_with('\\') || trimmed.chars().count() > 1 {
        let cs = trimmed.strip_prefix('\\').unwrap_or(trimmed);
        let sym = host.intern_symbol(cs);
        if let Some(BindingValue::Delimiter(user_delim)) = host
            .resolve_symbol(NamespaceId::DELIMITER, sym, ref_span)
            .value
        {
            return user_delim.map(map_ch);
        }
        // Check if `cs` is shadowed by a non-delimiter user macro or `\undefined`:
        if let Some(BindingValue::ControlSeq(user_cs)) = host
            .resolve_symbol(NamespaceId::CONTROL_SEQ, sym, ref_span)
            .value
            && user_cs.frozen_element.is_none()
        {
            return None;
        }
        let with_slash = format!("\\{cs}");
        return lookup_builtin_delimiter_raw(host, &with_slash).map(map_ch);
    }

    lookup_builtin_delimiter_raw(host, trimmed).map(map_ch)
}

pub(crate) fn lookup_builtin_delimiter_raw(host: &mut Host<'_, '_>, key: &str) -> Option<char> {
    if host.is_pkg_active(PKG_BBOLDX)
        && let Some(&(_, ch)) = DELIMS_BBOLDX.iter().find(|&&(k, _)| k == key)
    {
        return Some(ch);
    }
    if host.is_pkg_active(PKG_MATHTOOLS)
        && let Some(&(_, ch)) = DELIMS_MATHTOOLS.iter().find(|&&(k, _)| k == key)
    {
        return Some(ch);
    }
    if host.is_pkg_active(PKG_AMS)
        && let Some(&(_, ch)) = DELIMS_AMS.iter().find(|&&(k, _)| k == key)
    {
        return Some(ch);
    }
    if host.is_pkg_active(PKG_BASE)
        && let Some(&(_, ch)) = DELIMS_BASE.iter().find(|&&(k, _)| k == key)
    {
        return Some(ch);
    }
    None
}

/// Reads a single delimiter token after `\left`, `\middle`, `\right`, `\big`..`\Bigg`, `\*withdelims`.
/// Note: in MathJax (`GetDelimiter`), user macros defined with `\def\d{(}` expand before delimiter lookup,
/// whereas `\let\x=\|` resolves via `NamespaceId::DELIMITER`!
fn read_braced_delimiter_atoms_checked(
    host: &mut Host<'_, '_>,
) -> Option<(Vec<VirtualAtom>, RelSpan)> {
    let open_sp = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
    let mut total_sp = open_sp;
    let mut out = Vec::new();
    let mut depth = 1u32;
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
            depth += 1;
        } else if kind == LexAtomKind::CloseBrace {
            depth -= 1;
            if depth == 0 {
                let close_sp = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                total_sp = total_sp.cover(close_sp);
                return Some((out, total_sp));
            }
        }
        let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Delimiter);
        total_sp = total_sp.cover(sp);
        out.push(VirtualAtom {
            kind,
            text: CompactAtomText::from_str_slice(&txt),
            origin_span: sp,
            frozen_elem: frozen,
            alias_sym: alias,
        });
    }
    let off = host.last_rel_end();
    host.emit_strict_error(
        ErrorId::MISSING_CLOSE_BRACE,
        "Missing close brace",
        total_sp,
        off,
    );
    None
}

fn scan_unbraced_delimiter_token_sync(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    role: RoleTag,
    err_span_override: Option<RelSpan>,
) -> Option<(Option<char>, RelSpan)> {
    loop {
        host.skip_trivia();
        let Some(peek) = host.peek_atom(0) else {
            let off = host.last_rel_end();
            let sp = err_span_override.unwrap_or_else(|| RelSpan::new(off, 0));
            host.emit_strict_error(
                ErrorId::MISSING_OR_UNRECOGNIZED_DELIM,
                format!("Missing or unrecognized delimiter for {caller_display}"),
                sp,
                off,
            );
            return None;
        };
        let peek_kind = peek.kind;
        let peek_span = peek.span;
        let peek_frozen = peek.frozen_elem;
        let peek_txt = peek.text.to_owned();

        if matches!(
            peek_kind,
            LexAtomKind::ControlWord | LexAtomKind::ControlChar
        ) && peek_frozen.is_none()
        {
            let cs = peek_txt.strip_prefix('\\').unwrap_or(&peek_txt);
            let sym = host.intern_symbol(cs);
            // 1. Check `NamespaceId::DELIMITER` for an active `\let` delimiter alias (`\let\x=\|`, `\let\x=|`, `\let\x=.`):
            let delim_lookup = host
                .resolve_symbol(NamespaceId::DELIMITER, sym, peek_span)
                .value;
            if let Some(BindingValue::Delimiter(Some(raw_c))) = delim_lookup {
                let sp = host.eat_atom(role, SemTokClass::Delimiter);
                return Some((if raw_c == '\0' { None } else { Some(raw_c) }, sp));
            }
            // 2. Otherwise, per `tex.web` `[1160]` (`scan_delimiter` -> `get_x_token`), if `cs` is
            //    an expandable user macro (`\def\d{(}`, `\newcommand{\d}{\langle}`, `\def\lbrace{[}`),
            //    expand it inline before rejecting any `Delimiter(None)` tombstone installed by
            //    `install_user_cs_and_delim` (`Codex #4923195319`, `Claude #4923231399`):
            if let Some(BindingValue::ControlSeq(user_def)) = host
                .resolve_symbol(NamespaceId::CONTROL_SEQ, sym, peek_span)
                .value
                && !user_def.is_undefined_tombstone
                && user_def.frozen_element.is_none()
                && !user_def.is_unexpandable_token
            {
                if !expand_user_def_inline(host, cs, &user_def) {
                    return None;
                }
                continue;
            }
            // 3. If `delim_lookup` was a `Delimiter(None)` tombstone (an unexpandable non-delimiter
            //    binding such as `\let\lbrace=\alpha`, `\let\lbrace=x`, or `\let\lbrace=\undefined`),
            //    reject without restoring any shadowed builtin delimiter:
            if matches!(delim_lookup, Some(BindingValue::Delimiter(None))) {
                let sp = host.eat_atom(role, SemTokClass::Delimiter);
                let off = host.last_rel_end();
                host.emit_strict_error(
                    ErrorId::MISSING_OR_UNRECOGNIZED_DELIM,
                    format!("Missing or unrecognized delimiter for {caller_display}"),
                    err_span_override.unwrap_or(sp),
                    off,
                );
                return None;
            }
        }

        // If `peek_frozen` is present (`\let\x=\lbrace` when frozen), resolve via frozen `ElementSpec`'s primary trigger!
        let lookup_str = if let Some(fid) = peek_frozen
            && let Some(fspec) = host.registry().element_by_id(fid)
            && let Some(crate::parse::element::TriggerPattern::ControlSeq(orig_cs)) =
                fspec.triggers.first().copied()
        {
            format!("\\{orig_cs}")
        } else {
            peek_txt
        };

        let sp = host.eat_atom(role, SemTokClass::Delimiter);
        let Some(d) = lookup_delimiter_str(host, &lookup_str, sp) else {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::MISSING_OR_UNRECOGNIZED_DELIM,
                format!("Missing or unrecognized delimiter for {caller_display}"),
                err_span_override.unwrap_or(sp),
                off,
            );
            return None;
        };
        return Some((d, sp));
    }
}

fn scan_braced_delimiter_atoms_sync(
    host: &mut Host<'_, '_>,
    inner_atoms: Vec<VirtualAtom>,
    brace_sp: RelSpan,
    caller_display: &str,
    role: RoleTag,
) -> Option<(Option<char>, RelSpan)> {
    let fence = host.enter_isolated_splice(inner_atoms.into(), brace_sp);
    let parsed = scan_unbraced_delimiter_token_sync(host, caller_display, role, Some(brace_sp));
    let Some((d, _)) = parsed else {
        host.unwind_isolated_splice(fence);
        return None;
    };
    host.skip_trivia();
    let has_trailing = host.peek_atom(0).is_some();
    host.unwind_isolated_splice(fence);
    if has_trailing {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_OR_UNRECOGNIZED_DELIM,
            format!("Missing or unrecognized delimiter for {caller_display}"),
            brace_sp,
            off,
        );
        return None;
    }
    Some((d, brace_sp))
}

/// Reads a single delimiter token after `\left`, `\middle`, `\right`, `\big`..`\Bigg`, `\*withdelims`.
/// Per `tex.web` `[1160]` (`scan_delimiter` -> `get_x_token`) and `amsmath.dtx` (`\bBigg@`),
/// expandable user macros (`\def\d{(}`) expand before delimiter lookup, while `\let\x=\|`
/// resolves via `NamespaceId::DELIMITER` and non-delimiter bindings shadow built-in delimiters.
pub(crate) async fn read_delimiter_token_checked(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    trim_braces: bool,
    role: RoleTag,
) -> Option<(Option<char>, RelSpan)> {
    loop {
        host.skip_trivia();
        let Some(peek) = host.peek_atom(0) else {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::MISSING_OR_UNRECOGNIZED_DELIM,
                format!("Missing or unrecognized delimiter for {caller_display}"),
                RelSpan::new(off, 0),
                off,
            );
            return None;
        };
        let peek_kind = peek.kind;
        let peek_span = peek.span;
        let peek_frozen = peek.frozen_elem;
        let peek_txt = peek.text.to_owned();

        // `\big{(}` / `\big{\d}` (`amsmath.dtx` `\bBigg@`) reads a single braced macro argument
        // and expands any user macro inside it (`trim_braces == true`), whereas `\left{` does NOT.
        if trim_braces && peek_kind == LexAtomKind::OpenBrace {
            let (inner_atoms, brace_sp) = read_braced_delimiter_atoms_checked(host)?;
            return scan_braced_delimiter_atoms_sync(
                host,
                inner_atoms,
                brace_sp,
                caller_display,
                role,
            );
        }

        if trim_braces
            && matches!(
                peek_kind,
                LexAtomKind::ControlWord | LexAtomKind::ControlChar
            )
            && peek_frozen.is_none()
        {
            let cs = peek_txt.strip_prefix('\\').unwrap_or(&peek_txt);
            let sym = host.intern_symbol(cs);
            let is_let_delim = matches!(
                host.resolve_symbol(NamespaceId::DELIMITER, sym, peek_span)
                    .value,
                Some(BindingValue::Delimiter(Some(_)))
            );
            if !is_let_delim
                && let Some(BindingValue::ControlSeq(user_def)) = host
                    .resolve_symbol(NamespaceId::CONTROL_SEQ, sym, peek_span)
                    .value
                && !user_def.is_undefined_tombstone
                && user_def.frozen_element.is_none()
                && !user_def.is_unexpandable_token
            {
                if !expand_user_def_inline(host, cs, &user_def) {
                    return None;
                }
                continue;
            }
        }

        return scan_unbraced_delimiter_token_sync(host, caller_display, role, None);
    }
}

/// `amsmath.dtx` `\genfrac` delimiter argument reader: reads braced or single-token argument;
/// empty `{}` yields `None`, while non-empty arguments expand delimiter macros per `tex.web` `[1160]`.
pub(crate) async fn read_genfrac_delimiter_arg(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    role: RoleTag,
) -> Option<(Option<char>, RelSpan)> {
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
    if peek.kind == LexAtomKind::CloseBrace {
        let sp = host.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
        host.emit_strict_error(
            ErrorId::EXTRA_CLOSE_MISSING_OPEN,
            "Extra close brace or missing open brace",
            sp,
            sp.end(),
        );
        return None;
    }
    if peek.kind == LexAtomKind::OpenBrace {
        let (inner_atoms, brace_sp) = read_braced_delimiter_atoms_checked(host)?;
        if inner_atoms.iter().all(|a| a.kind.is_trivia()) {
            return Some((None, brace_sp));
        }
        return scan_braced_delimiter_atoms_sync(host, inner_atoms, brace_sp, caller_display, role);
    }
    scan_unbraced_delimiter_token_sync(host, caller_display, role, None)
}

// ── Dimension Parsing & Readers ─────────────────────────────────────────────

pub(crate) fn parse_tex_dimen_str(raw: &str) -> Option<SemDim> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Strip optional TeX `true` keyword before a 2-letter ASCII unit (`2 true pt` -> `2 pt`),
    // guarding `split_at` on ASCII unit bytes so multi-byte UTF-8 input never splits mid-codepoint
    // (`Codex #4915096246`, `Claude #4915280880`):
    let b = trimmed.as_bytes();
    let cleaned;
    let to_parse = if b.len() >= 6
        && b[b.len() - 2].is_ascii_alphabetic()
        && b[b.len() - 1].is_ascii_alphabetic()
    {
        let (head, tail) = trimmed.split_at(b.len() - 2);
        let head_t = head.trim_end();
        if let Some(before_true) = head_t.strip_suffix("true") {
            cleaned = format!("{}{tail}", before_true.trim_end());
            cleaned.as_str()
        } else {
            trimmed
        }
    } else {
        trimmed
    };
    unit_util::parse_sem_dim(to_parse)
}

/// Reads a braced `{1em}` (or single-token) dimension (`\hspace{1cm}`, `\mspace{1em}`, `\rule{1em}{1pt}`, `\raisetag{2pt}`).
pub(crate) async fn read_braced_dimen_checked(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    role: RoleTag,
) -> Option<(SemDim, RelSpan)> {
    let (raw, sp) =
        read_raw_arg_text_checked(host, caller_display, role, SemTokClass::Number).await?;
    let Some(dim) = parse_tex_dimen_str(&raw) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_DIM_OR_UNITS,
            format!("Missing dimension or its units for {caller_display}"),
            sp,
            off,
        );
        return None;
    };
    Some((dim, sp))
}

/// Reads an inline OR braced TeX dimension (`\kern-2.5pt`, `\kern{.1em}`, `\above 1pt`, `\raise.21em`, `\Rule{w}{h}{d}`).
pub(crate) async fn read_dimen_checked(
    host: &mut Host<'_, '_>,
    caller_display: &str,
    mu_only: bool,
    role: RoleTag,
) -> Option<(SemDim, RelSpan)> {
    if !expand_leading_macros_for_arg(host).await {
        return None;
    }
    host.skip_trivia();
    if host
        .peek_atom(0)
        .is_some_and(|p| p.kind == LexAtomKind::OpenBrace)
    {
        let (dim, sp) = read_braced_dimen_checked(host, caller_display, role).await?;
        if mu_only && dim.unit != DimUnit::MathMu {
            let off = host.last_rel_end();
            host.emit_strict_error(
                ErrorId::MISSING_DIM_OR_UNITS,
                format!("Missing dimension or its units for {caller_display}"),
                sp,
                off,
            );
            return None;
        }
        return Some((dim, sp));
    }

    let mut buf = String::new();
    let mut first_sp: Option<RelSpan> = None;
    let mut last_sp = RelSpan::new(host.last_rel_end(), 0);
    let mut saw_digit = false;

    while let Some(p) = host.peek_raw_atom(0) {
        if p.kind == LexAtomKind::Comment {
            let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Comment);
            continue;
        }
        if p.kind == LexAtomKind::Whitespace {
            if !saw_digit {
                let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Plain);
                continue;
            }
            break;
        }
        if p.kind == LexAtomKind::CharTok && p.text.len() == 1 {
            let b = p.text.as_bytes()[0];
            if b.is_ascii_digit() {
                saw_digit = true;
                buf.push(b as char);
                let sp = host.eat_raw_atom(role, SemTokClass::Number);
                first_sp.get_or_insert(sp);
                last_sp = sp;
                continue;
            }
            if matches!(b, b'.' | b',') || (!saw_digit && matches!(b, b'+' | b'-')) {
                buf.push(b as char);
                let sp = host.eat_raw_atom(role, SemTokClass::Number);
                first_sp.get_or_insert(sp);
                last_sp = sp;
                continue;
            }
        }
        break;
    }

    host.skip_trivia();
    let mut unit_letters = String::new();
    while unit_letters.len() < 6 {
        if unit_letters == "true" {
            host.skip_trivia();
        }
        let is_alpha = host.peek_raw_atom(0).is_some_and(|p| {
            p.kind == LexAtomKind::CharTok
                && p.text.len() == 1
                && p.text.as_bytes()[0].is_ascii_alphabetic()
        });
        if !is_alpha {
            break;
        }
        let ch_txt = host.peek_raw_atom(0).unwrap().text.to_owned();
        let sp = host.eat_raw_atom(role, SemTokClass::Number);
        first_sp.get_or_insert(sp);
        last_sp = sp;
        unit_letters.push_str(&ch_txt);
        let ul = unit_letters.as_str();
        let matched = if let Some(after_true) = ul.strip_prefix("true") {
            after_true.len() == 2
        } else {
            !"true".starts_with(ul) && ul.len() == 2
        };
        if matched {
            break;
        }
    }
    // TeX `<unit of measure>` absorbs one optional trailing space token (critical in `LexMode::Text`,
    // e.g. `\text{a\hskip 1em b}` vs `\text{a\hskip 1emb}`):
    if host.lex_mode() == LexMode::Text
        && host
            .peek_raw_atom(0)
            .is_some_and(|p| p.kind == LexAtomKind::Whitespace)
    {
        let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Plain);
    }

    buf.push_str(&unit_letters);
    let total_sp = first_sp.map_or(last_sp, |f| f.cover(last_sp));
    let Some(dim) = parse_tex_dimen_str(&buf) else {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_DIM_OR_UNITS,
            format!("Missing dimension or its units for {caller_display}"),
            total_sp,
            off,
        );
        return None;
    };
    if mu_only && dim.unit != DimUnit::MathMu {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::MISSING_DIM_OR_UNITS,
            format!("Missing dimension or its units for {caller_display}"),
            total_sp,
            off,
        );
        return None;
    }
    Some((dim, total_sp))
}

/// Consumes optional TeX `plus <dimen|fil>` / `minus <dimen|fil>` glue components after `\hskip` / `\mskip`.
pub(crate) fn skip_optional_glue_spec(host: &mut Host<'_, '_>, mut end_rel: u32) -> u32 {
    for kw in ["plus", "minus"] {
        host.skip_trivia();
        let mut matches_kw = true;
        for (i, kb) in kw.bytes().enumerate() {
            let ok = host.peek_raw_atom(i).is_some_and(|p| {
                p.kind == LexAtomKind::CharTok
                    && p.text.len() == 1
                    && p.text.as_bytes()[0].eq_ignore_ascii_case(&kb)
            });
            if !ok {
                matches_kw = false;
                break;
            }
        }
        if !matches_kw {
            continue;
        }
        for _ in 0..kw.len() {
            let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
            end_rel = end_rel.max(sp.end());
        }
        host.skip_trivia();
        while let Some(p) = host.peek_raw_atom(0) {
            if p.kind == LexAtomKind::CharTok
                && p.text.len() == 1
                && (p.text.as_bytes()[0].is_ascii_digit()
                    || matches!(p.text.as_bytes()[0], b'+' | b'-' | b'.' | b','))
            {
                let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
                end_rel = end_rel.max(sp.end());
            } else {
                break;
            }
        }
        host.skip_trivia();
        let mut letters = String::new();
        while letters.len() < 5 {
            let is_alpha = host.peek_raw_atom(0).is_some_and(|p| {
                p.kind == LexAtomKind::CharTok
                    && p.text.len() == 1
                    && p.text.as_bytes()[0].is_ascii_alphabetic()
            });
            if !is_alpha {
                break;
            }
            let ch = host.peek_raw_atom(0).unwrap().text.to_ascii_lowercase();
            let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Number);
            end_rel = end_rel.max(sp.end());
            letters.push_str(&ch);
            if !letters.starts_with("fi") && letters.len() == 2 {
                break;
            }
            if letters == "fil" || letters == "fill" || letters == "filll" {
                let next_l = host.peek_raw_atom(0).is_some_and(|p| {
                    p.kind == LexAtomKind::CharTok && p.text.eq_ignore_ascii_case("l")
                });
                if !next_l || letters.len() == 5 {
                    break;
                }
            }
        }
    }
    end_rel
}

// ── Color Resolution (`\definecolor`, `color`, `colorv2`) ───────────────────

pub(crate) fn match_theme_slot(name: &str) -> Option<ThemeSlot> {
    Some(match name {
        "red" => ThemeSlot::TokenRed,
        "blue" => ThemeSlot::TokenBlue,
        "green" => ThemeSlot::TokenGreen,
        "orange" => ThemeSlot::TokenOrange,
        "purple" => ThemeSlot::TokenPurple,
        "cyan" => ThemeSlot::TokenCyan,
        "yellow" => ThemeSlot::TokenYellow,
        "black" => ThemeSlot::TokenNeutral,
        _ => return None,
    })
}

pub(crate) fn color_to_paint_token(c: Color) -> PaintToken {
    PaintToken::FixedSrgb(c.r, c.g, c.b, c.a)
}

/// Resolves a MathJax `color` package `[model]{spec}` pair against `\definecolor` bindings in `Host`.
pub(crate) fn resolve_color_spec_checked(
    host: &mut Host<'_, '_>,
    model_opt: Option<&str>,
    spec_str: &str,
    err_span: RelSpan,
) -> Option<PaintToken> {
    let model = model_opt.unwrap_or("").trim();
    let trimmed_spec = spec_str.trim();
    if (model.is_empty() || model == "named") && !trimmed_spec.is_empty() {
        let sym = host.intern_symbol(trimmed_spec);
        if let Some(BindingValue::Color(cb)) =
            host.resolve_symbol(NamespaceId::COLOR, sym, err_span).value
        {
            return Some(cb.paint);
        }
    }

    match crate::color::color(model, spec_str, &BTreeMap::new()) {
        Ok(c) => {
            if (model.is_empty() || model == "named")
                && let Some(slot) = match_theme_slot(trimmed_spec)
            {
                Some(PaintToken::Semantic(slot))
            } else {
                Some(color_to_paint_token(c))
            }
        }
        Err(raw_msg) => {
            // Capitalize leading ASCII letter to match MathJax `ColorUtil` error messages (`suite.tsv:1268`!):
            let mut chars = raw_msg.chars();
            let msg = match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => raw_msg,
            };
            let err_id = if msg.contains("not defined") {
                ErrorId::INVALID_COLOR_MODEL
            } else if msg.starts_with("Undefined color") {
                ErrorId::INVALID_COLOR_VALUE
            } else if msg.contains("require 3 numbers") {
                ErrorId::COLOR_MODEL_COUNT
            } else if msg.contains("must be between") {
                ErrorId::COLOR_MODEL_RANGE
            } else if msg.contains("decimal") {
                ErrorId::INVALID_DECIMAL_NUMBER
            } else {
                ErrorId::INVALID_NUMBER
            };
            let off = host.last_rel_end();
            host.emit_strict_error(err_id, msg, err_span, off);
            None
        }
    }
}

#[allow(dead_code)]
pub(crate) fn check_protected_macro(
    host: &mut Host<'_, '_>,
    cs_bare: &str,
    err_span: RelSpan,
) -> bool {
    let is_protected = host
        .config_options()
        .get("protectedMacros")
        .and_then(OptValue::as_list)
        .is_some_and(|list| list.iter().any(|v| v.as_str() == Some(cs_bare)));
    if is_protected {
        let off = host.last_rel_end();
        host.emit_strict_error(
            ErrorId::PROTECTED_MACRO,
            format!("The control sequence \\{cs_bare} can't be redefined"),
            err_span,
            off,
        );
        return false;
    }
    true
}

#[allow(dead_code)]
pub(crate) fn _keep_imports_used(
    _eid: ElementId,
    _tf: Option<TagFormBinding>,
    _cc: fn(char) -> (char, crate::symbols::AtomClass, SymKind),
    _sc: fn(char, SymKind, Option<Variant>, bool) -> char,
) {
    let _ = (classify_char, style_math_char);
}
