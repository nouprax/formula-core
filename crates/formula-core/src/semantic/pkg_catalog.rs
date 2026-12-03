//! Pure-Rust TeX / MathJax package catalog, option validation, priority resolution,
//! `autoload`, `\require`, `\setOptions`, `\mathtoolsset`, and `\begingroup` engine.
//!
//! Zero process-global mutable state: all package tables and option defaults are
//! `'static` compile-time constants, and all runtime state lives in [`EngineState`].

#![allow(dead_code)]

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::cst::{CstToken, Hasher128, TokenKind, lex_tokens};
use crate::equations::TagSide;
use crate::error::Error;
use crate::ir::PaintToken;
use crate::options::{
    Def, Defaults, EXPANDABLE, EXPANDABLE_EMPTY, Key, OptValue, OptionList, default_options,
    option_list, user_options,
};
use crate::regexp::re;
use crate::render::RenderOptions;
use crate::unit_util;

use super::packages::{default_tag_form_spec, lower_text_fragment};
use super::{
    DefPatPart, MacroDef, MacroEnv, SemanticItem, StrictParseError, TagFormSpec, UserEnvDef,
};

/// Default priority assigned to packages that do not specify one.
pub(crate) const DEFAULT_PRIORITY: i32 = 5;

/// Default packages loaded for every [`RenderOptions`], matching MathJax + `formula-core` defaults.
pub(crate) const DEFAULT_PACKAGES: [&str; 19] = [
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

/// Priority assigned to extra packages in `RenderOptions::packages` so their
/// commands take precedence over default packages.
const ADDED_PRIORITY: f64 = -1.0;

// ============================================================================
// Public Lookup Result Types
// ============================================================================

#[derive(Clone, Debug)]
pub(crate) enum CmdLookup {
    UserMacro(MacroDef),
    /// Winning active package name by smallest priority integer (later package in list wins ties!).
    Builtin(&'static str),
    Undefined,
}

#[derive(Clone, Debug)]
pub(crate) enum TextCmdLookup {
    UserMacro(MacroDef),
    TextBuiltin(&'static str),
    MathOnlyError,
    Undefined,
}

#[derive(Clone, Debug)]
pub(crate) enum EnvLookup {
    UserEnv(UserEnvDef),
    Builtin(&'static str),
    Unknown,
}

// ============================================================================
// PrioritizedList (100% faithful to MathJax's PrioritizedList.ts)
// ============================================================================

#[derive(Clone, Debug)]
struct PrioritizedList<T> {
    items: Vec<(T, i32)>,
}

impl<T> Default for PrioritizedList<T> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

impl<T> PrioritizedList<T> {
    fn add(&mut self, item: T, priority: i32) {
        let at = self
            .items
            .iter()
            .rposition(|(_, p)| priority >= *p)
            .map_or(0, |i| i + 1);
        self.items.insert(at, (item, priority));
    }

    fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter().map(|(t, _)| t)
    }

    fn iter_with_priority(&self) -> impl Iterator<Item = (&T, i32)> {
        self.items.iter().map(|(t, p)| (t, *p))
    }
}

// ============================================================================
// Static Package Option Defaults
// ============================================================================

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

// ============================================================================
// Static Sorted Command, Delimiter, and Environment Tables
// ============================================================================

const CMDS_ACTION: &[&str] = &["mathtip", "texttip", "toggle"];

const CMDS_AMS: &[&str] = &[
    "Acute",
    "Bar",
    "Bbbk",
    "Box",
    "Breve",
    "Bumpeq",
    "Cap",
    "Check",
    "Cup",
    "DOTSB",
    "DOTSI",
    "DOTSX",
    "Ddot",
    "DeclareMathOperator",
    "Diamond",
    "Dot",
    "Doteq",
    "Finv",
    "Game",
    "Grave",
    "Hat",
    "Join",
    "Lleftarrow",
    "Lsh",
    "Rrightarrow",
    "Rsh",
    "Subset",
    "Supset",
    "Tilde",
    "Vdash",
    "Vec",
    "Vvdash",
    "allowdisplaybreaks",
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
    "binom",
    "blacklozenge",
    "blacksquare",
    "blacktriangle",
    "blacktriangledown",
    "blacktriangleleft",
    "blacktriangleright",
    "bmod",
    "boxdot",
    "boxed",
    "boxminus",
    "boxplus",
    "boxtimes",
    "bumpeq",
    "centerdot",
    "cfrac",
    "checkmark",
    "circeq",
    "circlearrowleft",
    "circlearrowright",
    "circledR",
    "circledS",
    "circledast",
    "circledcirc",
    "circleddash",
    "colon",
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
    "dbinom",
    "ddddot",
    "dddot",
    "dfrac",
    "diagdown",
    "diagup",
    "digamma",
    "displaybreak",
    "divideontimes",
    "doteqdot",
    "dotplus",
    "dots",
    "doublebarwedge",
    "doublecap",
    "doublecup",
    "downdownarrows",
    "downharpoonleft",
    "downharpoonright",
    "eqcirc",
    "eqref",
    "eqsim",
    "eqslantgtr",
    "eqslantless",
    "eth",
    "fallingdotseq",
    "frac",
    "genfrac",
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
    "hdotsfor",
    "hslash",
    "idotsint",
    "iiiint",
    "impliedby",
    "implies",
    "injlim",
    "intercal",
    "intertext",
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
    "mathring",
    "measuredangle",
    "medspace",
    "mho",
    "mod",
    "multimap",
    "nLeftarrow",
    "nLeftrightarrow",
    "nRightarrow",
    "nVDash",
    "nVdash",
    "ncong",
    "negmedspace",
    "negthickspace",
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
    "nobreakspace",
    "notag",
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
    "operatorname",
    "pitchfork",
    "pmb",
    "pmod",
    "pod",
    "precapprox",
    "preccurlyeq",
    "precnapprox",
    "precneqq",
    "precnsim",
    "precsim",
    "projlim",
    "rVert",
    "raisetag",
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
    "shoveleft",
    "shoveright",
    "sideset",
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
    "substack",
    "succapprox",
    "succcurlyeq",
    "succnapprox",
    "succneqq",
    "succnsim",
    "succsim",
    "supseteqq",
    "supsetneq",
    "supsetneqq",
    "tag",
    "tbinom",
    "tfrac",
    "therefore",
    "thickapprox",
    "thicksim",
    "thickspace",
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
    "varinjlim",
    "varkappa",
    "varliminf",
    "varlimsup",
    "varnothing",
    "varprojlim",
    "varpropto",
    "varsubsetneq",
    "varsubsetneqq",
    "varsupsetneq",
    "varsupsetneqq",
    "vartriangle",
    "vartriangleleft",
    "vartriangleright",
    "veebar",
    "xleftarrow",
    "xrightarrow",
    "yen",
];

const ENVS_AMS: &[&str] = &[
    "Bmatrix",
    "Vmatrix",
    "align",
    "align*",
    "alignat",
    "alignat*",
    "aligned",
    "alignedat",
    "bmatrix",
    "cases",
    "eqnarray*",
    "equation*",
    "flalign",
    "flalign*",
    "gather",
    "gather*",
    "gathered",
    "matrix",
    "multline",
    "multline*",
    "pmatrix",
    "smallmatrix",
    "split",
    "subarray",
    "vmatrix",
    "xalignat",
    "xalignat*",
    "xxalignat",
];

const CMDS_AMSCD: &[&str] = &["minCDarrowheight", "minCDarrowwidth"];
const ENVS_AMSCD: &[&str] = &["CD"];

const CMDS_BASE: &[&str] = &[
    " ",
    "!",
    "#",
    "$",
    "%",
    "&",
    "*",
    ",",
    ":",
    ";",
    ">",
    "AA",
    "And",
    "Arrowvert",
    "Bbb",
    "Big",
    "Bigg",
    "Biggl",
    "Biggm",
    "Biggr",
    "Bigl",
    "Bigm",
    "Bigr",
    "Delta",
    "Downarrow",
    "Gamma",
    "HUGE",
    "Huge",
    "Im",
    "LARGE",
    "LaTeX",
    "Lambda",
    "Large",
    "Leftarrow",
    "Leftrightarrow",
    "Longleftarrow",
    "Longleftrightarrow",
    "Longrightarrow",
    "Omega",
    "Phi",
    "Pi",
    "Pr",
    "Psi",
    "Re",
    "Rightarrow",
    "Rule",
    "S",
    "SMALL",
    "Sigma",
    "Small",
    "Space",
    "TeX",
    "Theta",
    "Tiny",
    "Uparrow",
    "Updownarrow",
    "Upsilon",
    "Vert",
    "Xi",
    "\\",
    "_",
    "above",
    "abovewithdelims",
    "acute",
    "aleph",
    "allowbreak",
    "alpha",
    "amalg",
    "angle",
    "approx",
    "arccos",
    "arcsin",
    "arctan",
    "arg",
    "array",
    "arrowvert",
    "ast",
    "asymp",
    "atop",
    "atopwithdelims",
    "backslash",
    "badbreak",
    "bar",
    "begin",
    "beta",
    "bf",
    "big",
    "bigcap",
    "bigcirc",
    "bigcup",
    "bigg",
    "biggl",
    "biggm",
    "biggr",
    "bigl",
    "bigm",
    "bigodot",
    "bigoplus",
    "bigotimes",
    "bigr",
    "bigsqcup",
    "bigtriangledown",
    "bigtriangleup",
    "biguplus",
    "bigvee",
    "bigwedge",
    "bmod",
    "bot",
    "bowtie",
    "boxed",
    "brace",
    "bracevert",
    "brack",
    "break",
    "breakAlign",
    "breve",
    "buildrel",
    "bullet",
    "cal",
    "cap",
    "cases",
    "cdot",
    "cdotp",
    "cdots",
    "check",
    "chi",
    "choose",
    "circ",
    "clubsuit",
    "colon",
    "cong",
    "coprod",
    "cos",
    "cosh",
    "cot",
    "coth",
    "cr",
    "csc",
    "cup",
    "dagger",
    "dashv",
    "ddagger",
    "ddddot",
    "dddot",
    "ddot",
    "ddots",
    "deg",
    "delta",
    "det",
    "diamond",
    "diamondsuit",
    "dim",
    "displaylines",
    "displaystyle",
    "div",
    "dot",
    "doteq",
    "dots",
    "dotsb",
    "dotsc",
    "dotsi",
    "dotsm",
    "dotso",
    "downarrow",
    "ell",
    "emptyset",
    "end",
    "enspace",
    "epsilon",
    "eqalign",
    "eqalignno",
    "equiv",
    "eta",
    "exists",
    "exp",
    "fbox",
    "flat",
    "footnotesize",
    "forall",
    "frac",
    "frak",
    "framebox",
    "frown",
    "gamma",
    "gcd",
    "ge",
    "geq",
    "gets",
    "gg",
    "goodbreak",
    "grave",
    "gt",
    "hat",
    "hbar",
    "hbox",
    "hdashline",
    "heartsuit",
    "hfil",
    "hfill",
    "hfilll",
    "hline",
    "hom",
    "hookleftarrow",
    "hookrightarrow",
    "hphantom",
    "hsize",
    "hskip",
    "hspace",
    "huge",
    "iddots",
    "iff",
    "iiint",
    "iint",
    "imath",
    "in",
    "inf",
    "infty",
    "int",
    "intop",
    "iota",
    "it",
    "jmath",
    "kappa",
    "ker",
    "kern",
    "label",
    "lambda",
    "land",
    "langle",
    "large",
    "lbrace",
    "lbrack",
    "lceil",
    "ldotp",
    "ldots",
    "le",
    "left",
    "leftarrow",
    "leftharpoondown",
    "leftharpoonup",
    "leftrightarrow",
    "leftroot",
    "leq",
    "leqalignno",
    "lfloor",
    "lg",
    "lgroup",
    "lim",
    "liminf",
    "limits",
    "limsup",
    "ll",
    "llap",
    "lmoustache",
    "ln",
    "lnot",
    "log",
    "longleftarrow",
    "longleftrightarrow",
    "longmapsto",
    "longrightarrow",
    "lor",
    "lower",
    "lt",
    "makebox",
    "mapsto",
    "mathbb",
    "mathbf",
    "mathbfcal",
    "mathbffrak",
    "mathbfit",
    "mathbfscr",
    "mathbfsf",
    "mathbfsfit",
    "mathbfsfup",
    "mathbfup",
    "mathbin",
    "mathcal",
    "mathchoice",
    "mathclose",
    "mathfrak",
    "mathinner",
    "mathit",
    "mathnormal",
    "mathop",
    "mathopen",
    "mathord",
    "mathpunct",
    "mathrel",
    "mathrm",
    "mathscr",
    "mathsf",
    "mathsfit",
    "mathsfup",
    "mathstrut",
    "mathtt",
    "mathup",
    "matrix",
    "max",
    "mbox",
    "mid",
    "middle",
    "min",
    "mit",
    "mkern",
    "mmlToken",
    "mod",
    "models",
    "moveleft",
    "moveright",
    "mp",
    "mskip",
    "mspace",
    "mu",
    "nabla",
    "natural",
    "ne",
    "nearrow",
    "neg",
    "negthinspace",
    "neq",
    "newcolumntype",
    "newline",
    "ni",
    "nobreak",
    "nolimits",
    "nonscript",
    "nonumber",
    "normalsize",
    "not",
    "notChar",
    "notin",
    "nu",
    "nwarrow",
    "odot",
    "oiiint",
    "oiint",
    "oint",
    "ointop",
    "oldstyle",
    "omega",
    "omicron",
    "ominus",
    "oplus",
    "oslash",
    "otimes",
    "over",
    "overbrace",
    "overleftarrow",
    "overleftrightarrow",
    "overline",
    "overparen",
    "overrightarrow",
    "overset",
    "overunderset",
    "overwithdelims",
    "owns",
    "parallel",
    "parbox",
    "partial",
    "perp",
    "phantom",
    "phi",
    "pi",
    "pm",
    "pmatrix",
    "pmb",
    "pmod",
    "pod",
    "prec",
    "preceq",
    "prime",
    "prod",
    "propto",
    "psi",
    "qquad",
    "quad",
    "raise",
    "rangle",
    "rbrace",
    "rbrack",
    "rceil",
    "ref",
    "rfloor",
    "rgroup",
    "rho",
    "right",
    "rightarrow",
    "rightharpoondown",
    "rightharpoonup",
    "rightleftharpoons",
    "rlap",
    "rm",
    "rmoustache",
    "root",
    "rule",
    "scriptscriptstyle",
    "scriptsize",
    "scriptstyle",
    "searrow",
    "sec",
    "setminus",
    "sf",
    "sharp",
    "sigma",
    "sim",
    "simeq",
    "sin",
    "sinh",
    "skew",
    "small",
    "smallint",
    "smash",
    "smile",
    "space",
    "spadesuit",
    "sqcap",
    "sqcup",
    "sqrt",
    "sqsubseteq",
    "sqsupseteq",
    "stackbin",
    "stackrel",
    "star",
    "strut",
    "subset",
    "subseteq",
    "succ",
    "succeq",
    "sum",
    "sup",
    "supset",
    "supseteq",
    "surd",
    "swarrow",
    "symbb",
    "symbf",
    "symbfcal",
    "symbffrak",
    "symbfit",
    "symbfscr",
    "symbfsf",
    "symbfsfit",
    "symbfsfup",
    "symbfup",
    "symcal",
    "symfrak",
    "symit",
    "symnormal",
    "symrm",
    "symscr",
    "symsf",
    "symsfit",
    "symsfup",
    "symtt",
    "symup",
    "tan",
    "tanh",
    "tau",
    "text",
    "textbf",
    "textit",
    "textnormal",
    "textrm",
    "textsf",
    "textstyle",
    "texttt",
    "textup",
    "theta",
    "thinspace",
    "tilde",
    "times",
    "tiny",
    "to",
    "top",
    "triangle",
    "triangleleft",
    "triangleright",
    "tt",
    "underbrace",
    "underleftarrow",
    "underleftrightarrow",
    "underline",
    "underparen",
    "underrightarrow",
    "underset",
    "uparrow",
    "updownarrow",
    "uplus",
    "uproot",
    "upsilon",
    "varepsilon",
    "varphi",
    "varpi",
    "varrho",
    "varsigma",
    "vartheta",
    "vbox",
    "vcenter",
    "vdash",
    "vdots",
    "vec",
    "vee",
    "vert",
    "vphantom",
    "vtop",
    "wedge",
    "widehat",
    "widetilde",
    "wp",
    "wr",
    "xi",
    "zeta",
    "{",
    "|",
    "}",
    "\u{00a0}",
];

const ENVS_BASE: &[&str] = &[
    "array",
    "darray",
    "displaymath",
    "eqnarray",
    "equation",
    "indentalign",
    "math",
];

const CMDS_BBM: &[&str] = &["mathbbm", "mathbbmss", "mathbbmtt", "mathversion"];

const CMDS_BBOLDX: &[&str] = &[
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
    "mathbb",
    "mathbfbb",
];

const CMDS_BBOX: &[&str] = &["bbox"];

const CMDS_BEGINGROUP: &[&str] = &[
    "begingroup",
    "begingroupReset",
    "begingroupSandbox",
    "endgroup",
    "gdef",
    "global",
];

const CMDS_BOLDSYMBOL: &[&str] = &["boldsymbol"];

const CMDS_BRAKET: &[&str] = &[
    "Bra", "Braket", "Ket", "Ketbra", "Set", "bra", "braket", "ket", "ketbra", "set",
];

const CMDS_BUSSPROOFS: &[&str] = &[
    "AXC",
    "Axiom",
    "AxiomC",
    "BIC",
    "BinaryInf",
    "BinaryInfC",
    "LL",
    "LeftLabel",
    "QuaternaryInf",
    "QuaternaryInfC",
    "QuinaryInf",
    "QuinaryInfC",
    "RL",
    "RightLabel",
    "TIC",
    "TrinaryInf",
    "TrinaryInfC",
    "UIC",
    "UnaryInf",
    "UnaryInfC",
    "alwaysDashedLine",
    "alwaysDottedLine",
    "alwaysDoubleLine",
    "alwaysNoLine",
    "alwaysRootAtBottom",
    "alwaysRootAtTop",
    "alwaysSingleLine",
    "alwaysSolidLine",
    "dashedLine",
    "dottedLine",
    "doubleLine",
    "fCenter",
    "noLine",
    "rootAtBottom",
    "rootAtTop",
    "singleLine",
    "solidLine",
];
const ENVS_BUSSPROOFS: &[&str] = &["prooftree"];

const CMDS_CANCEL: &[&str] = &["bcancel", "cancel", "cancelto", "xcancel"];

const ENVS_CASES: &[&str] = &["numcases", "subnumcases"];

const CMDS_CENTERNOT: &[&str] = &["centerOver", "centernot"];

const CMDS_COLOR: &[&str] = &["color", "colorbox", "definecolor", "fcolorbox", "textcolor"];

const CMDS_COLORTBL: &[&str] = &["cellcolor", "columncolor", "rowcolor"];

const CMDS_COLORV2: &[&str] = &["color"];

const CMDS_DSFONT: &[&str] = &["mathds"];

const CMDS_EMPHEQ: &[&str] = &[
    "empheqbigl",
    "empheqbiglVert",
    "empheqbiglangle",
    "empheqbiglbrace",
    "empheqbiglbrack",
    "empheqbiglceil",
    "empheqbiglfloor",
    "empheqbiglparen",
    "empheqbiglvert",
    "empheqbigr",
    "empheqbigrVert",
    "empheqbigrangle",
    "empheqbigrbrace",
    "empheqbigrbrack",
    "empheqbigrceil",
    "empheqbigrfloor",
    "empheqbigrparen",
    "empheqbigrvert",
    "empheql",
    "empheqlVert",
    "empheqlangle",
    "empheqlbrace",
    "empheqlbrack",
    "empheqlceil",
    "empheqlfloor",
    "empheqlparen",
    "empheqlvert",
    "empheqr",
    "empheqrVert",
    "empheqrangle",
    "empheqrbrace",
    "empheqrbrack",
    "empheqrceil",
    "empheqrfloor",
    "empheqrparen",
    "empheqrvert",
];
const ENVS_EMPHEQ: &[&str] = &["empheq"];

const CMDS_ENCLOSE: &[&str] = &["enclose"];

const CMDS_EXTPFEIL: &[&str] = &[
    "Newextarrow",
    "xlongequal",
    "xmapsto",
    "xtofrom",
    "xtwoheadleftarrow",
    "xtwoheadrightarrow",
];

const CMDS_FONTSIZEV3: &[&str] = &[
    "Huge",
    "LARGE",
    "Large",
    "Tiny",
    "huge",
    "large",
    "normalsize",
    "scriptsize",
    "small",
    "tiny",
];

const CMDS_GENSYMB: &[&str] = &["celsius", "degree", "micro", "ohm", "perthousand"];

const CMDS_HTML: &[&str] = &["class", "cssId", "data", "href", "style"];

const CMDS_MATHTOOLS: &[&str] = &[
    "Aboxed",
    "Approxcolon",
    "ArrowBetweenLines",
    "Colonapprox",
    "Colondash",
    "Coloneq",
    "Coloneqq",
    "Colonsim",
    "Dashcolon",
    "DeclarePairedDelimiter",
    "DeclarePairedDelimiterX",
    "DeclarePairedDelimiterXPP",
    "DeclarePairedDelimiters",
    "DeclarePairedDelimitersX",
    "DeclarePairedDelimitersXPP",
    "Eqcolon",
    "Eqqcolon",
    "MTAboxedcut",
    "MTAboxedhalf",
    "MTAboxedphantom",
    "MTFlushSpaceAbove",
    "MTFlushSpaceBelow",
    "MTThinColon",
    "MakeAboxedCommand",
    "MoveEqLeft",
    "Simcolon",
    "adjustlimits",
    "approxcolon",
    "bigtimes",
    "clap",
    "colonapprox",
    "colondash",
    "coloneq",
    "coloneqq",
    "colonsim",
    "cramped",
    "crampedclap",
    "crampedllap",
    "crampedrlap",
    "crampedsubstack",
    "dashcolon",
    "dblcolon",
    "eqcolon",
    "eqqcolon",
    "lparen",
    "mathclap",
    "mathllap",
    "mathmakebox",
    "mathmbox",
    "mathrlap",
    "mathtoolsset",
    "ndownarrow",
    "newtagform",
    "nuparrow",
    "ordinarycolon",
    "overbracket",
    "prescript",
    "refeq",
    "renewtagform",
    "rparen",
    "shortvdotswithin",
    "shoveleft",
    "shoveright",
    "simcolon",
    "splitdfrac",
    "splitfrac",
    "textclap",
    "textllap",
    "textrlap",
    "underbracket",
    "usetagform",
    "vcentcolon",
    "vcentercolon",
    "vdotswithin",
    "xLeftarrow",
    "xLeftrightarrow",
    "xLongleftarrow",
    "xLongrightarrow",
    "xRightarrow",
    "xhookleftarrow",
    "xhookrightarrow",
    "xleftharpoondown",
    "xleftharpoonup",
    "xleftrightarrow",
    "xleftrightharpoons",
    "xlongleftarrow",
    "xlongrightarrow",
    "xmapsto",
    "xmathstrut",
    "xrightharpoondown",
    "xrightharpoonup",
    "xrightleftharpoons",
];

const ENVS_MATHTOOLS: &[&str] = &[
    "Bmatrix*",
    "Bsmallmatrix",
    "Bsmallmatrix*",
    "Vmatrix*",
    "Vsmallmatrix",
    "Vsmallmatrix*",
    "bmatrix*",
    "bsmallmatrix",
    "bsmallmatrix*",
    "cases*",
    "crampedsubarray",
    "dcases",
    "dcases*",
    "drcases",
    "drcases*",
    "lgathered",
    "matrix*",
    "multlined",
    "pmatrix*",
    "psmallmatrix",
    "psmallmatrix*",
    "rcases",
    "rcases*",
    "rgathered",
    "smallmatrix*",
    "spreadlines",
    "vmatrix*",
    "vsmallmatrix",
    "vsmallmatrix*",
];

const CMDS_MHCHEM: &[&str] = &[
    "ce",
    "mhchemBondDTD",
    "mhchemBondTD",
    "mhchemBondTDD",
    "mhchemleftarrow",
    "mhchemleftrightarrow",
    "mhchemlongLeftrightharpoons",
    "mhchemlongRightleftharpoons",
    "mhchemlongleftarrow",
    "mhchemlongleftrightarrow",
    "mhchemlongleftrightarrows",
    "mhchemlongrightarrow",
    "mhchemlongrightleftharpoons",
    "mhchemrightarrow",
    "mhchemtextchoice",
    "mhchemxLeftrightharpoons",
    "mhchemxRightleftharpoons",
    "mhchemxleftarrow",
    "mhchemxleftrightarrow",
    "mhchemxleftrightarrows",
    "mhchemxrightarrow",
    "mhchemxrightleftharpoons",
    "pu",
    "tripledash",
];

const CMDS_NEWCOMMAND: &[&str] = &[
    "def",
    "let",
    "newcommand",
    "newenvironment",
    "renewcommand",
    "renewenvironment",
];

const CMDS_PHYSICS: &[&str] = &[
    "Bqty",
    "Im",
    "PV",
    "Pmqty",
    "Pr",
    "Probability",
    "Re",
    "Res",
    "Residue",
    "Tr",
    "Trace",
    "abs",
    "absolutevalue",
    "acomm",
    "acos",
    "acosecant",
    "acosine",
    "acot",
    "acotangent",
    "acsc",
    "admat",
    "anticommutator",
    "antidiagonalmatrix",
    "arccos",
    "arccosecant",
    "arccosine",
    "arccot",
    "arccotangent",
    "arccsc",
    "arcsec",
    "arcsecant",
    "arcsin",
    "arcsine",
    "arctan",
    "arctangent",
    "asec",
    "asecant",
    "asin",
    "asine",
    "atan",
    "atangent",
    "bmqty",
    "bqty",
    "bra",
    "braket",
    "comm",
    "commutator",
    "cos",
    "cosecant",
    "cosh",
    "cosine",
    "cot",
    "cotangent",
    "coth",
    "cp",
    "cross",
    "crossproduct",
    "csc",
    "csch",
    "curl",
    "dd",
    "derivative",
    "det",
    "determinant",
    "diagonalmatrix",
    "diffd",
    "differential",
    "div",
    "divergence",
    "divisionsymbol",
    "divsymbol",
    "dmat",
    "dotproduct",
    "dv",
    "dyad",
    "erf",
    "ev",
    "eval",
    "evaluated",
    "exp",
    "expectationvalue",
    "exponential",
    "expval",
    "fderivative",
    "fdv",
    "flatfrac",
    "functionalderivative",
    "grad",
    "gradient",
    "gradientnabla",
    "hypcosecant",
    "hypcosine",
    "hypcotangent",
    "hypsecant",
    "hypsine",
    "hyptangent",
    "identitymatrix",
    "imaginary",
    "imat",
    "innerproduct",
    "ip",
    "ket",
    "ketbra",
    "laplacian",
    "ln",
    "log",
    "logarithm",
    "matrixdeterminant",
    "matrixel",
    "matrixelement",
    "matrixquantity",
    "mdet",
    "mel",
    "mqty",
    "naturallogarithm",
    "norm",
    "op",
    "order",
    "outerproduct",
    "partialderivative",
    "paulimatrix",
    "pb",
    "pderivative",
    "pdv",
    "pmat",
    "pmqty",
    "poissonbracket",
    "pqty",
    "principalvalue",
    "pv",
    "qall",
    "qand",
    "qas",
    "qassume",
    "qc",
    "qcc",
    "qcomma",
    "qelse",
    "qeven",
    "qfor",
    "qgiven",
    "qif",
    "qin",
    "qinteger",
    "qlet",
    "qodd",
    "qor",
    "qotherwise",
    "qq",
    "qqtext",
    "qsince",
    "qthen",
    "qty",
    "quantity",
    "qunless",
    "qusing",
    "rank",
    "real",
    "sPmqty",
    "sbmqty",
    "sec",
    "secant",
    "sech",
    "sin",
    "sine",
    "sinh",
    "smallmatrixquantity",
    "smdet",
    "smqty",
    "spmqty",
    "svmqty",
    "tan",
    "tangent",
    "tanh",
    "tr",
    "trace",
    "va",
    "var",
    "variation",
    "vb",
    "vdot",
    "vectorarrow",
    "vectorbold",
    "vectorunit",
    "vmqty",
    "vnabla",
    "vqty",
    "vu",
    "xmat",
    "xmatrix",
    "zeromatrix",
    "zmat",
];
const ENVS_PHYSICS: &[&str] = &["smallmatrix"];

const CMDS_REQUIRE: &[&str] = &["require"];

#[cfg(test)]
const CMDS_RETRY: &[&str] = &["retry"];

const CMDS_TEXT_BASE_CHECK_AUTOLOAD: &[&str] = &[
    "U",
    "char",
    "class",
    "color",
    "colorbox",
    "cssId",
    "data",
    "fcolorbox",
    "href",
    "style",
    "textcolor",
    "unicode",
];

const CMDS_TEXT_BASE_DIRECT: &[&str] = &[
    " ",
    "!",
    "\"",
    "#",
    "$",
    "%",
    "&",
    "'",
    "(",
    ",",
    ".",
    ":",
    ";",
    "=",
    ">",
    "AA",
    "Bbb",
    "HUGE",
    "Huge",
    "LARGE",
    "Large",
    "Rule",
    "S",
    "SMALL",
    "Small",
    "Space",
    "Tiny",
    "\\",
    "^",
    "_",
    "`",
    "bf",
    "cal",
    "dagger",
    "ddagger",
    "emph",
    "enspace",
    "eqref",
    "footnotesize",
    "frak",
    "hphantom",
    "hskip",
    "hspace",
    "huge",
    "it",
    "kern",
    "large",
    "ldots",
    "llap",
    "mit",
    "mkern",
    "mmlToken",
    "mskip",
    "mspace",
    "negthinspace",
    "normalsize",
    "oldstyle",
    "phantom",
    "qquad",
    "quad",
    "ref",
    "rlap",
    "rm",
    "rule",
    "scriptsize",
    "sf",
    "small",
    "smash",
    "textbf",
    "textit",
    "textnormal",
    "textrm",
    "textsf",
    "texttt",
    "textup",
    "thinspace",
    "tiny",
    "tt",
    "u",
    "underline",
    "v",
    "vdots",
    "vphantom",
    "{",
    "}",
    "~",
    "‘",
    "’",
];

const CMDS_TEXT_BBOLDX: &[&str] = &[
    "itextbb",
    "itextbfbb",
    "jtextbb",
    "jtextbfbb",
    "textbb",
    "textbfbb",
    "txtbbDelta",
    "txtbbGamma",
    "txtbbLambda",
    "txtbbLangle",
    "txtbbLbrack",
    "txtbbLparen",
    "txtbbOmega",
    "txtbbPhi",
    "txtbbPi",
    "txtbbPsi",
    "txtbbRangle",
    "txtbbRbrack",
    "txtbbRparen",
    "txtbbSigma",
    "txtbbTheta",
    "txtbbUpsilon",
    "txtbbXi",
    "txtbbalpha",
    "txtbbbeta",
    "txtbbchi",
    "txtbbdelta",
    "txtbbdotlessi",
    "txtbbdotlessj",
    "txtbbepsilon",
    "txtbbeta",
    "txtbbgamma",
    "txtbbiota",
    "txtbbkappa",
    "txtbblambda",
    "txtbbmu",
    "txtbbnu",
    "txtbbomega",
    "txtbbphi",
    "txtbbpi",
    "txtbbpsi",
    "txtbbrho",
    "txtbbsigma",
    "txtbbtau",
    "txtbbtheta",
    "txtbbupsilon",
    "txtbbxi",
    "txtbbzeta",
    "txtbfbbDelta",
    "txtbfbbGamma",
    "txtbfbbLambda",
    "txtbfbbLangle",
    "txtbfbbLbrack",
    "txtbfbbLparen",
    "txtbfbbOmega",
    "txtbfbbPhi",
    "txtbfbbPi",
    "txtbfbbPsi",
    "txtbfbbRangle",
    "txtbfbbRbrack",
    "txtbfbbRparen",
    "txtbfbbSigma",
    "txtbfbbTheta",
    "txtbfbbUpsilon",
    "txtbfbbXi",
    "txtbfbbalpha",
    "txtbfbbbeta",
    "txtbfbbchi",
    "txtbfbbdelta",
    "txtbfbbdotlessi",
    "txtbfbbdotlessj",
    "txtbfbbepsilon",
    "txtbfbbeta",
    "txtbfbbgamma",
    "txtbfbbiota",
    "txtbfbbkappa",
    "txtbfbblambda",
    "txtbfbbmu",
    "txtbfbbnu",
    "txtbfbbomega",
    "txtbfbbphi",
    "txtbfbbpi",
    "txtbfbbpsi",
    "txtbfbbrho",
    "txtbfbbsigma",
    "txtbfbbtau",
    "txtbfbbtheta",
    "txtbfbbupsilon",
    "txtbfbbxi",
    "txtbfbbzeta",
];

const CMDS_TEXTCOMP: &[&str] = &[
    "textacutedbl",
    "textasciiacute",
    "textasciibreve",
    "textasciicaron",
    "textasciicircum",
    "textasciidieresis",
    "textasciimacron",
    "textasciitilde",
    "textasteriskcentered",
    "textbackslash",
    "textbaht",
    "textbar",
    "textbardbl",
    "textbigcircle",
    "textblank",
    "textborn",
    "textbraceleft",
    "textbraceright",
    "textbrokenbar",
    "textbullet",
    "textcelsius",
    "textcent",
    "textcentoldstyle",
    "textcircledP",
    "textcolonmonetary",
    "textcompwordmark",
    "textcopyleft",
    "textcopyright",
    "textcurrency",
    "textdagger",
    "textdaggerdbl",
    "textdegree",
    "textdied",
    "textdiscount",
    "textdiv",
    "textdivorced",
    "textdollar",
    "textdollaroldstyle",
    "textdong",
    "textdownarrow",
    "texteightoldstyle",
    "textellipsis",
    "textemdash",
    "textendash",
    "textestimated",
    "texteuro",
    "textexclamdown",
    "textfiveoldstyle",
    "textflorin",
    "textfouroldstyle",
    "textfractionsolidus",
    "textgravedbl",
    "textgreater",
    "textguarani",
    "textinterrobang",
    "textinterrobangdown",
    "textlangle",
    "textlbrackdbl",
    "textleftarrow",
    "textless",
    "textlira",
    "textlnot",
    "textlquill",
    "textmarried",
    "textmho",
    "textminus",
    "textmu",
    "textmusicalnote",
    "textnaira",
    "textnineoldstyle",
    "textnumero",
    "textohm",
    "textonehalf",
    "textoneoldstyle",
    "textonequarter",
    "textonesuperior",
    "textopenbullet",
    "textordfeminine",
    "textordmasculine",
    "textparagraph",
    "textperiodcentered",
    "textpertenthousand",
    "textperthousand",
    "textpeso",
    "textpm",
    "textquestiondown",
    "textquotedblleft",
    "textquotedblright",
    "textquoteleft",
    "textquoteright",
    "textrangle",
    "textrbrackdbl",
    "textrecipe",
    "textreferencemark",
    "textregistered",
    "textrightarrow",
    "textrquill",
    "textsection",
    "textservicemark",
    "textsevenoldstyle",
    "textsixoldstyle",
    "textsterling",
    "textsurd",
    "textthreeoldstyle",
    "textthreequarters",
    "textthreesuperior",
    "texttildelow",
    "texttimes",
    "texttrademark",
    "texttwooldstyle",
    "texttwosuperior",
    "textunderscore",
    "textuparrow",
    "textvisiblespace",
    "textwon",
    "textyen",
    "textzerooldstyle",
];

const CMDS_UNICODE: &[&str] = &["U", "char", "unicode"];

const CMDS_UNITS: &[&str] = &["nicefrac", "unit", "unitfrac", "units"];

const CMDS_UPGREEK: &[&str] = &[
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

const CMDS_VERB: &[&str] = &["verb"];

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

// ============================================================================
// Static Package Descriptor Registry
// ============================================================================

struct PkgSpec {
    name: &'static str,
    default_priority: i32,
    parser: &'static str,
    requires: &'static [&'static str],
    options: Defaults,
    cmds: &'static [&'static str],
    delims: &'static [(&'static str, char)],
    envs: &'static [&'static str],
}

impl std::fmt::Debug for PkgSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PkgSpec")
            .field("name", &self.name)
            .field("default_priority", &self.default_priority)
            .finish()
    }
}

impl PkgSpec {
    const fn tex(
        name: &'static str,
        default_priority: i32,
        options: Defaults,
        cmds: &'static [&'static str],
        delims: &'static [(&'static str, char)],
        envs: &'static [&'static str],
    ) -> Self {
        Self {
            name,
            default_priority,
            parser: "tex",
            requires: &[],
            options,
            cmds,
            delims,
            envs,
        }
    }

    const fn text(
        name: &'static str,
        default_priority: i32,
        cmds: &'static [&'static str],
    ) -> Self {
        Self {
            name,
            default_priority,
            parser: "text",
            requires: &[],
            options: &[],
            cmds,
            delims: &[],
            envs: &[],
        }
    }
}

static ALL_PACKAGES: &[PkgSpec] = &[
    PkgSpec::tex("base", 5, OPTS_BASE, CMDS_BASE, DELIMS_BASE, ENVS_BASE),
    PkgSpec::tex("ams", 5, OPTS_AMS, CMDS_AMS, DELIMS_AMS, ENVS_AMS),
    PkgSpec::tex("newcommand", 5, OPTS_NEWCOMMAND, CMDS_NEWCOMMAND, &[], &[]),
    PkgSpec::tex("upgreek", 5, &[], CMDS_UPGREEK, &[], &[]),
    PkgSpec::tex("gensymb", 5, &[], CMDS_GENSYMB, &[], &[]),
    PkgSpec::tex("centernot", 5, &[], CMDS_CENTERNOT, &[], &[]),
    PkgSpec::tex("cancel", 5, &[], CMDS_CANCEL, &[], &[]),
    PkgSpec::tex("enclose", 5, &[], CMDS_ENCLOSE, &[], &[]),
    PkgSpec::tex("bbox", 5, &[], CMDS_BBOX, &[], &[]),
    PkgSpec::tex("boldsymbol", 5, &[], CMDS_BOLDSYMBOL, &[], &[]),
    PkgSpec::tex("extpfeil", 5, &[], CMDS_EXTPFEIL, &[], &[]),
    PkgSpec::tex("color", 5, OPTS_COLOR, CMDS_COLOR, &[], &[]),
    PkgSpec::tex("colortbl", 10, &[], CMDS_COLORTBL, &[], &[]),
    PkgSpec::tex("require", 5, OPTS_REQUIRE, CMDS_REQUIRE, &[], &[]),
    PkgSpec {
        name: "physics",
        default_priority: 5,
        parser: "tex",
        requires: &["ams", "boldsymbol"],
        options: OPTS_PHYSICS,
        cmds: CMDS_PHYSICS,
        delims: &[],
        envs: ENVS_PHYSICS,
    },
    PkgSpec::tex("textmacros", 1, OPTS_TEXTMACROS, &[], &[], &[]),
    PkgSpec::text("text-base", 1, CMDS_TEXT_BASE_DIRECT),
    PkgSpec::tex("textcomp", 5, &[], CMDS_TEXTCOMP, &[], &[]),
    PkgSpec::text("text-textcomp", 5, CMDS_TEXTCOMP),
    PkgSpec::tex("noundefined", 3, OPTS_NOUNDEFINED, &[], &[], &[]),
    PkgSpec::tex("configmacros", 3, OPTS_CONFIGMACROS, &[], &[], &[]),
    PkgSpec::tex("autoload", 10, OPTS_AUTOLOAD, &[], &[], &[]),
    PkgSpec::tex("verb", 5, &[], CMDS_VERB, &[], &[]),
    PkgSpec::tex("colorv2", 5, &[], CMDS_COLORV2, &[], &[]),
    PkgSpec::tex("unicode", 5, &[], CMDS_UNICODE, &[], &[]),
    PkgSpec::tex(
        "mathtools",
        5,
        OPTS_MATHTOOLS,
        CMDS_MATHTOOLS,
        DELIMS_MATHTOOLS,
        ENVS_MATHTOOLS,
    ),
    PkgSpec::tex("braket", 3, &[], CMDS_BRAKET, &[], &[]),
    PkgSpec::tex("bbm", 5, OPTS_BBM, CMDS_BBM, &[], &[]),
    PkgSpec::tex("bboldx", 3, OPTS_BBOLDX, CMDS_BBOLDX, &[], &[]),
    PkgSpec::text("text-bboldx", 5, CMDS_TEXT_BBOLDX),
    PkgSpec::tex("dsfont", 5, OPTS_DSFONT, CMDS_DSFONT, &[], &[]),
    PkgSpec::tex("fontsizev3", 5, &[], CMDS_FONTSIZEV3, &[], &[]),
    PkgSpec::tex("units", 5, OPTS_UNITS, CMDS_UNITS, &[], &[]),
    PkgSpec::tex("tagformat", 5, OPTS_TAGFORMAT, &[], &[], &[]),
    PkgSpec::tex("setoptions", 3, OPTS_SETOPTIONS, &[], &[], &[]),
    PkgSpec::tex("noerrors", 5, &[], &[], &[], &[]),
    PkgSpec::tex("html", 5, &[], CMDS_HTML, &[], &[]),
    PkgSpec::tex("action", 5, &[], CMDS_ACTION, &[], &[]),
    PkgSpec::tex("texhtml", 5, OPTS_TEXHTML, &[], &[], &[]),
    PkgSpec::tex("amscd", 5, OPTS_AMSCD, CMDS_AMSCD, &[], ENVS_AMSCD),
    PkgSpec::tex("cases", 5, &[], &[], &[], ENVS_CASES),
    PkgSpec::tex("empheq", 5, &[], CMDS_EMPHEQ, &[], ENVS_EMPHEQ),
    PkgSpec::tex("begingroup", 5, OPTS_BEGINGROUP, CMDS_BEGINGROUP, &[], &[]),
    PkgSpec::tex("mhchem", 5, &[], CMDS_MHCHEM, &[], &[]),
    PkgSpec::tex("bussproofs", 5, &[], CMDS_BUSSPROOFS, &[], ENVS_BUSSPROOFS),
];

#[cfg(test)]
static RETRY_SPEC: PkgSpec = PkgSpec::tex("retry", 5, &[], CMDS_RETRY, &[], &[]);

#[inline]
fn get_pkg_spec(name: &str) -> Option<&'static PkgSpec> {
    let idx = match name {
        "base" => Some(0),
        "ams" => Some(1),
        "newcommand" => Some(2),
        "upgreek" => Some(3),
        "gensymb" => Some(4),
        "centernot" => Some(5),
        "cancel" => Some(6),
        "enclose" => Some(7),
        "bbox" => Some(8),
        "boldsymbol" => Some(9),
        "extpfeil" => Some(10),
        "color" => Some(11),
        "colortbl" => Some(12),
        "require" => Some(13),
        "physics" => Some(14),
        "textmacros" => Some(15),
        "text-base" => Some(16),
        "textcomp" => Some(17),
        "text-textcomp" => Some(18),
        "noundefined" => Some(19),
        "configmacros" => Some(20),
        "autoload" => Some(21),
        "verb" => Some(22),
        "colorv2" => Some(23),
        "unicode" => Some(24),
        "mathtools" => Some(25),
        "braket" => Some(26),
        "bbm" => Some(27),
        "bboldx" => Some(28),
        "text-bboldx" => Some(29),
        "dsfont" => Some(30),
        "fontsizev3" => Some(31),
        "units" => Some(32),
        "tagformat" => Some(33),
        "setoptions" => Some(34),
        "noerrors" => Some(35),
        "html" => Some(36),
        "action" => Some(37),
        "texhtml" => Some(38),
        "amscd" => Some(39),
        "cases" => Some(40),
        "empheq" => Some(41),
        "begingroup" => Some(42),
        "mhchem" => Some(43),
        "bussproofs" => Some(44),
        _ => None,
    };
    let found = idx.map(|i| &ALL_PACKAGES[i]);
    #[cfg(test)]
    let found = found.or_else(|| (name == RETRY_SPEC.name).then_some(&RETRY_SPEC));
    found
}

const DEFAULT_AUTOLOAD_EXTS: [&str; 15] = [
    "action",
    "amscd",
    "bbox",
    "boldsymbol",
    "braket",
    "bussproofs",
    "cancel",
    "color",
    "enclose",
    "extpfeil",
    "html",
    "mhchem",
    "newcommand",
    "unicode",
    "verb",
];

const DEFAULT_AUTOLOAD_MACROS: &[(&str, u8)] = &[
    ("Bra", 4),
    ("Braket", 4),
    ("Ket", 4),
    ("Ketbra", 4),
    ("Newextarrow", 9),
    ("Set", 4),
    ("U", 13),
    ("bbox", 2),
    ("bcancel", 6),
    ("boldsymbol", 3),
    ("bra", 4),
    ("braket", 4),
    ("cancel", 6),
    ("cancelto", 6),
    ("ce", 11),
    ("char", 13),
    ("class", 10),
    ("color", 7),
    ("colorbox", 7),
    ("cssId", 10),
    ("data", 10),
    ("def", 12),
    ("definecolor", 7),
    ("enclose", 8),
    ("fcolorbox", 7),
    ("href", 10),
    ("ket", 4),
    ("ketbra", 4),
    ("let", 12),
    ("mathtip", 0),
    ("newcommand", 12),
    ("newenvironment", 12),
    ("pu", 11),
    ("renewcommand", 12),
    ("renewenvironment", 12),
    ("set", 4),
    ("style", 10),
    ("textcolor", 7),
    ("texttip", 0),
    ("toggle", 0),
    ("unicode", 13),
    ("verb", 14),
    ("xcancel", 6),
    ("xlongequal", 9),
    ("xmapsto", 9),
    ("xtofrom", 9),
    ("xtwoheadleftarrow", 9),
    ("xtwoheadrightarrow", 9),
];

const DEFAULT_AUTOLOAD_ENVS: &[(&str, u8)] = &[("CD", 1), ("prooftree", 5)];

/// `[tex]` loader dependencies (`components/src/dependencies.js`).
const DEPENDENCIES: &[(&str, &[&str])] = &[
    ("ams", &["newcommand"]),
    ("autoload", &["require"]),
    ("bboldx", &["textmacros"]),
    ("begingroup", &["newcommand"]),
    ("cancel", &["enclose"]),
    ("cases", &["empheq"]),
    ("colortbl", &["color"]),
    ("configmacros", &["newcommand"]),
    ("empheq", &["ams"]),
    ("extpfeil", &["newcommand", "ams"]),
    ("mathtools", &["newcommand", "ams", "boldsymbol"]),
    ("mhchem", &["ams"]),
    ("textcomp", &["textmacros"]),
];

fn pkg_dependencies(name: &str) -> Vec<&'static str> {
    let mut deps: Vec<&'static str> = DEPENDENCIES
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(&[][..], |(_, d)| *d)
        .to_vec();
    if let Some(spec) = get_pkg_spec(name) {
        for &r in spec.requires {
            if !deps.contains(&r) {
                deps.push(r);
            }
        }
    }
    deps
}

// Compile-time check that every binary-searched slice is strictly sorted.
const fn is_strictly_sorted(slice: &[&str]) -> bool {
    let mut i = 1;
    while i < slice.len() {
        let a = slice[i - 1].as_bytes();
        let b = slice[i].as_bytes();
        let min_len = if a.len() < b.len() { a.len() } else { b.len() };
        let mut j = 0;
        let mut decided = false;
        while j < min_len {
            if a[j] < b[j] {
                decided = true;
                break;
            }
            if a[j] > b[j] {
                return false;
            }
            j += 1;
        }
        if !decided && a.len() >= b.len() {
            return false;
        }
        i += 1;
    }
    true
}

const _: () = {
    let mut i = 0;
    while i < ALL_PACKAGES.len() {
        assert!(is_strictly_sorted(ALL_PACKAGES[i].cmds));
        assert!(is_strictly_sorted(ALL_PACKAGES[i].envs));
        i += 1;
    }
    assert!(is_strictly_sorted(CMDS_TEXT_BASE_CHECK_AUTOLOAD));
    assert!(is_strictly_sorted(CMDS_TEXT_BASE_DIRECT));
};

// ============================================================================
// Validation Helpers (`setoptions`, `mathtools`, `tagformat`, `texhtml`)
// ============================================================================

#[derive(Clone, Copy)]
enum MtValue {
    Dimen,
    OneOf(&'static str),
    Boolean,
    Text,
}

const MT_OPTIONS: [(&str, MtValue); 17] = [
    ("multlined-gap", MtValue::Dimen),
    ("multlined-pos", MtValue::OneOf("tcb")),
    ("multlined-width", MtValue::Dimen),
    ("firstline-afterskip", MtValue::Dimen),
    ("lastline-preskip", MtValue::Dimen),
    ("smallmatrix-align", MtValue::OneOf("lcr")),
    ("shortvdotsadjustabove", MtValue::Dimen),
    ("shortvdotsadjustbelow", MtValue::Dimen),
    ("centercolon", MtValue::Boolean),
    ("centercolon-offset", MtValue::Dimen),
    ("thincolon-dx", MtValue::Dimen),
    ("thincolon-dw", MtValue::Dimen),
    ("use-unicode", MtValue::Boolean),
    ("legacycolonsymbols", MtValue::Boolean),
    ("prescript-sub-format", MtValue::Text),
    ("prescript-sup-format", MtValue::Text),
    ("prescript-arg-format", MtValue::Text),
];

fn is_mt_option(key: &str) -> bool {
    MT_OPTIONS.iter().any(|(k, _)| *k == key)
}

pub(crate) fn mt_option_check(key: &str, value: &str) -> Result<(), String> {
    let Some(&(_, kind)) = MT_OPTIONS.iter().find(|(k, _)| *k == key) else {
        return Err(format!("Invalid option: {key}"));
    };
    let valid = match kind {
        MtValue::Dimen => value.trim().is_empty() || unit_util::length(value.trim()).is_some(),
        MtValue::OneOf(letters) => {
            value.trim().is_empty() || (value.trim().len() == 1 && letters.contains(value.trim()))
        }
        MtValue::Boolean => value == "true" || value == "false",
        MtValue::Text => true,
    };
    if valid {
        Ok(())
    } else {
        Err(format!("Value for key '{key}' is not of the expected type"))
    }
}

pub(crate) fn setoptions_host_options(
    values: &BTreeMap<String, String>,
) -> Result<OptionList, String> {
    let flag = |key: &str, value: &str| match value.trim() {
        "true" => Ok(OptValue::Bool(true)),
        "false" => Ok(OptValue::Bool(false)),
        _ => Err(format!("Value for key '{key}' is not of the expected type")),
    };
    let mut block = OptionList::new();
    let mut allow = OptionList::new();
    for (key, value) in values {
        let path: Vec<&str> = key.split('.').collect();
        match path[..] {
            ["allowPackageDefault" | "allowOptionsDefault"] => {
                block.insert(key.clone().into(), flag(key, value)?);
            }
            ["allowOptions", package] | ["allowOptions", package, _] => {
                if package != "tex" && get_pkg_spec(package).is_none() {
                    return Err(format!("unknown package '{package}' in {key}"));
                }
                let value = flag(key, value)?;
                match (path.get(2), allow.get_mut(package)) {
                    (None, None) => {
                        allow.insert(package.to_string().into(), value);
                    }
                    (Some(option), None) => {
                        allow.insert(
                            package.to_string().into(),
                            OptValue::from(
                                crate::options::options! { option.to_string() => value },
                            ),
                        );
                    }
                    (Some(option), Some(OptValue::Map(options))) => {
                        Arc::make_mut(options).insert(option.to_string().into(), value);
                    }
                    _ => {
                        return Err(format!(
                            "allowOptions.{package} is given both for the package and for its options"
                        ));
                    }
                }
            }
            _ => return Err(format!("Invalid option: {key}")),
        }
    }
    if !allow.is_empty() {
        block.insert("allowOptions".into(), OptValue::from(allow));
    }
    Ok(block)
}

pub(crate) fn tagformat_check_option(key: &str, value: &str) -> Result<(), String> {
    match key {
        "id" | "url" => Err(format!(
            "tagformat's '{key}' option is not supported (formula-core makes no MathML ids or URLs)"
        )),
        "tag" | "ref"
            if !(key == "ref" && value.is_empty()) && value.matches("{tag}").count() != 1 =>
        {
            Err(format!(
                "tagformat's '{key}' option must contain {{tag}} once"
            ))
        }
        _ => Ok(()),
    }
}

pub(crate) fn texhtml_check_options(options: &OptionList) -> Result<(), String> {
    if options.get("allowTexHTML").is_some_and(OptValue::truthy) {
        return Err(
            "texhtml's allowTexHTML cannot be true: formula-core lays out math, not HTML"
                .to_string(),
        );
    }
    Ok(())
}

const TAKE_EFFECT: &[(&str, &[&str])] = &[
    ("tex", &["tagSide"]),
    ("bbm", &["bold"]),
    ("bboldx", &["bfbb", "light"]),
    ("dsfont", &["sans"]),
    ("noundefined", &["color", "background", "size"]),
    ("physics", &["italicdiff", "arrowdel"]),
    ("units", &["loose", "ugly"]),
];

// ============================================================================
// Scoped Group Frames (`begingroup` / `newcommand`)
// ============================================================================

#[derive(Clone, Debug)]
enum ScopedCsBinding {
    Macro(MacroDef),
    Delim(char),
    Undefined,
}

#[derive(Clone, Debug, Default)]
struct GroupFrame {
    cs_bindings: BTreeMap<String, ScopedCsBinding>,
    envs: BTreeMap<String, UserEnvDef>,
    defined_cols: BTreeMap<char, (usize, String)>,
}

fn delim_to_macro_def(ch: char) -> MacroDef {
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

fn compute_user_env_hash(
    num_params: u8,
    opt_default: &Option<Arc<[CstToken]>>,
    open_toks: &[CstToken],
    close_toks: &[CstToken],
) -> u128 {
    let mut h = Hasher128::new(0x5553_4552_454E_5632);
    h.write_u8(num_params);
    if let Some(def_toks) = opt_default {
        h.write_u8(1);
        h.write_u64(def_toks.len() as u64);
        for t in def_toks.iter() {
            h.write_u128(t.hash128());
        }
    } else {
        h.write_u8(0);
    }
    h.write_u64(open_toks.len() as u64);
    for t in open_toks {
        h.write_u128(t.hash128());
    }
    h.write_u64(close_toks.len() as u64);
    for t in close_toks {
        h.write_u128(t.hash128());
    }
    h.finish()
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

fn build_config_macro_def(def: &OptValue) -> MacroDef {
    match def {
        OptValue::List(list) => {
            let body_str = list.first().and_then(opt_val_as_string).unwrap_or_default();
            let body: Arc<[CstToken]> = lex_tokens(&body_str).into();
            let n = list.get(1).map_or(0, opt_val_as_u8);
            if let Some(OptValue::List(tmpl_list)) = list.get(2) {
                let mut parts: Vec<DefPatPart> = Vec::new();
                let push_lits = |parts: &mut Vec<DefPatPart>, s: &str| {
                    for tok in lex_tokens(s) {
                        if !matches!(tok.kind(), TokenKind::Whitespace | TokenKind::Comment) {
                            parts.push(DefPatPart::Literal(tok.as_str().to_owned()));
                        }
                    }
                };
                if let Some(first) = tmpl_list.first().and_then(opt_val_as_string)
                    && !first.is_empty()
                {
                    push_lits(&mut parts, &first);
                }
                for i in 1..=n {
                    parts.push(DefPatPart::Param(i));
                    if let Some(after) = tmpl_list.get(usize::from(i)).and_then(opt_val_as_string)
                        && !after.is_empty()
                    {
                        push_lits(&mut parts, &after);
                    }
                }
                let pattern = Some(Arc::from(parts));
                let def_hash128 = MacroDef::compute_hash(n, &None, &pattern, &body);
                MacroDef {
                    num_params: n,
                    opt_default: None,
                    pattern,
                    body,
                    def_hash128,
                }
            } else {
                let opt_default = list
                    .get(2)
                    .and_then(opt_val_as_string)
                    .map(|s| Arc::from(lex_tokens(&s)));
                MacroDef::simple(n, opt_default, body)
            }
        }
        other => {
            let body_str = opt_val_as_string(other).unwrap_or_default();
            MacroDef::simple(0, None, lex_tokens(&body_str).into())
        }
    }
}

fn build_config_env_def(def: &OptValue) -> UserEnvDef {
    let (bdef, edef, n, opt_default) = match def {
        OptValue::List(list) => {
            let b = list.first().and_then(opt_val_as_string).unwrap_or_default();
            let e = list.get(1).and_then(opt_val_as_string).unwrap_or_default();
            let n = list.get(2).map_or(0, opt_val_as_u8);
            let opt = list
                .get(3)
                .and_then(opt_val_as_string)
                .map(|s| Arc::from(lex_tokens(&s)));
            (b, e, n, opt)
        }
        other => (
            opt_val_as_string(other).unwrap_or_default(),
            String::new(),
            0,
            None,
        ),
    };
    let open_toks = lex_tokens(&bdef);
    let close_toks = lex_tokens(&edef);
    let def_hash128 = compute_user_env_hash(n, &opt_default, &open_toks, &close_toks);
    UserEnvDef {
        num_params: n,
        opt_default,
        open_toks: open_toks.into(),
        close_toks: close_toks.into(),
        def_hash128,
    }
}

fn build_paired_delim_macro_def(list: &[OptValue]) -> MacroDef {
    let str_at = |idx: usize, fallback: &str| -> String {
        list.get(idx)
            .and_then(OptValue::as_str)
            .unwrap_or(fallback)
            .to_string()
    };
    if list.len() <= 2 {
        let open = str_at(0, "");
        let close = str_at(1, "");
        let mut body = Vec::new();
        body.push(CstToken::new(TokenKind::ControlWord, "\\__paired"));
        body.push(CstToken::new(TokenKind::OpenBrace, "{"));
        body.extend(lex_tokens(&open));
        body.push(CstToken::new(TokenKind::CloseBrace, "}"));
        body.push(CstToken::new(TokenKind::OpenBrace, "{"));
        body.extend(lex_tokens(&close));
        body.push(CstToken::new(TokenKind::CloseBrace, "}"));
        MacroDef::simple(0, None, body.into())
    } else {
        let open = str_at(0, "");
        let close = str_at(1, "");
        let tmpl = str_at(2, "#1");
        let n = list
            .get(3)
            .map_or(Some(1.0), OptValue::as_num)
            .unwrap_or(0.0)
            .clamp(0.0, 9.0) as u8;
        let pre = str_at(4, "");
        let post = str_at(5, "");
        let escape_hashes = |toks: Vec<CstToken>| -> Vec<CstToken> {
            let mut out = Vec::with_capacity(toks.len() + 2);
            for t in toks {
                if t.kind() == TokenKind::HashMark {
                    out.push(t.clone());
                }
                out.push(t);
            }
            out
        };
        let mut body = Vec::new();
        body.push(CstToken::new(TokenKind::ControlWord, "\\__pairedx"));
        for grp in [
            vec![CstToken::new(TokenKind::CharTok, &n.to_string())],
            escape_hashes(lex_tokens(&pre)),
            lex_tokens(&open),
            lex_tokens(&close),
            escape_hashes(lex_tokens(&post)),
            escape_hashes(lex_tokens(&tmpl)),
        ] {
            body.push(CstToken::new(TokenKind::OpenBrace, "{"));
            body.extend(grp);
            body.push(CstToken::new(TokenKind::CloseBrace, "}"));
        }
        MacroDef::simple(0, None, body.into())
    }
}

fn split_autoload_entry(def: &OptValue) -> (Vec<String>, Vec<String>) {
    let names = |v: &OptValue| -> Vec<String> {
        match v {
            OptValue::List(l) => l
                .iter()
                .filter_map(|n| n.as_str().map(String::from))
                .collect(),
            _ => Vec::new(),
        }
    };
    match def {
        OptValue::List(l) if l.len() == 2 && matches!(l[0], OptValue::List(_)) => {
            (names(&l[0]), names(&l[1]))
        }
        other => (names(other), Vec::new()),
    }
}

fn insert_missing_defaults(dst: &mut OptionList, defaults: Defaults) {
    for &(key, def) in defaults {
        match (def, dst.get_mut(key)) {
            (Def::Map(s), Some(OptValue::Map(d))) => insert_missing_defaults(Arc::make_mut(d), s),
            (_, Some(_)) => {}
            (_, None) => {
                dst.insert(Cow::Borrowed(key), def.value());
            }
        }
    }
}

// ============================================================================
// EngineState
// ============================================================================

#[derive(Clone, Debug)]
pub(crate) struct EngineState {
    /// Effective current [`MacroEnv`] (always kept synced with top of `begingroup` stack!).
    pub(crate) env: MacroEnv,
    pub(crate) active_chars: BTreeMap<char, MacroDef>,
    pub(crate) tag_forms: BTreeMap<String, TagFormSpec>,
    pub(crate) active_tag_form: String,

    /// Active `tex` packages in MathJax priority order.
    active_pkgs: PrioritizedList<&'static str>,
    /// Pre-resolved `(spec, priority)` slice matching `active_pkgs` for zero-alloc command lookup.
    active_specs: Vec<(&'static PkgSpec, i32)>,
    /// Active `text` packages (`textmacros.packages`) in MathJax priority order.
    text_pkgs: PrioritizedList<&'static str>,
    text_specs: Vec<&'static PkgSpec>,
    /// Merged TeX, tag, and package options (lazily materialized on fast default `RenderOptions` path).
    options: Option<OptionList>,
    default_side_left: bool,
    default_bbm_bold: bool,
    /// `configmacros` macros & environments (resolved at `configmacros`'s package priority).
    config_macros: BTreeMap<String, MacroDef>,
    config_envs: BTreeMap<String, UserEnvDef>,
    /// Scoped definition frames (`frames[0]` = outermost, `frames[sandbox_base]` = `\global` target).
    frames: Vec<GroupFrame>,
    sandbox_base: usize,
    /// Persistent `\definecolor` colors across groups and formulas.
    colors: BTreeMap<String, PaintToken>,
    /// Whether `setoptions` configured `\Require` and `\require[opts]{pkg}` (priority 4).
    setoptions_has_require: bool,
    /// Priority of `setoptions`'s command map (`DEFAULT_PRIORITY - 1 == 4`).
    setoptions_cmd_prio: Option<i32>,
    /// Packages already loaded (for `\require` / `autoload` idempotency).
    required: Vec<String>,
    /// Bitmask of enabled `DEFAULT_AUTOLOAD_EXTS` when `!custom_autoload`.
    autoload_mask: u32,
    custom_autoload: bool,
    /// Active `autoload` triggers when `custom_autoload == true`.
    autoload_macros: BTreeMap<String, String>,
    autoload_envs: BTreeMap<String, String>,
    /// `tagformat` templates (`number`, `ref`) when `tagformat` is active.
    tagformat_number: Option<String>,
    tagformat_ref: Option<TagFormSpec>,
}

impl EngineState {
    // ========================================================================
    // 1. Constructors & Option Validation
    // ========================================================================

    pub(crate) fn from_render_options(options: &RenderOptions) -> Result<Self, Error> {
        if options.package_options.is_empty() {
            return Self::from_fast_render_options(options);
        }
        let mut packages: Vec<String> = DEFAULT_PACKAGES.iter().map(|p| (*p).to_string()).collect();
        for package in &options.packages {
            if !Self::is_known_package(package) {
                return Err(Error::Options(format!("unknown package '{package}'")));
            }
            if !packages.contains(package) {
                packages.push(package.clone());
            }
        }

        let mut user = OptionList::new();
        let entry = |p: &String| {
            if DEFAULT_PACKAGES.contains(&p.as_str()) {
                OptValue::from(p.clone())
            } else {
                OptValue::from(vec![
                    OptValue::from(p.clone()),
                    OptValue::Num(ADDED_PRIORITY),
                ])
            }
        };
        user.insert(
            "packages".into(),
            OptValue::from(packages.iter().map(entry).collect::<Vec<_>>()),
        );

        let side = match options.tag_side {
            TagSide::Right => "right",
            TagSide::Left => "left",
        };
        user.insert("tagSide".into(), OptValue::from(side));

        for (package, values) in &options.package_options {
            let Some(spec) = get_pkg_spec(package) else {
                return Err(Error::Options(format!("unknown package '{package}'")));
            };
            if package == "setoptions" {
                let block = setoptions_host_options(values).map_err(Error::Options)?;
                user.insert(package.clone().into(), OptValue::from(block));
                continue;
            }
            let defaults = option_list(spec.options);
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
            for (key, value) in values {
                match own.get(key.as_str()) {
                    None => return Err(Error::Options(format!("Invalid option: {key}"))),
                    Some(OptValue::Bool(_)) if !matches!(value.trim(), "true" | "false") => {
                        return Err(Error::Options(format!(
                            "Value for key '{key}' is not of the expected type"
                        )));
                    }
                    _ => {}
                }
                if package == "mathtools" {
                    mt_option_check(key, value).map_err(Error::Options)?;
                }
                if package == "tagformat" {
                    tagformat_check_option(key, value).map_err(Error::Options)?;
                }
            }
            let mut block = OptionList::new();
            for (key, value) in values {
                let value = match (own.get(key.as_str()), value.trim()) {
                    (Some(OptValue::Bool(_)), v) => OptValue::Bool(v == "true"),
                    _ if package == "tagformat" => OptValue::from(value.clone()),
                    (_, v) => OptValue::from(v.to_string()),
                };
                block.insert(key.clone().into(), value);
            }
            if top_level {
                texhtml_check_options(&block).map_err(Error::Options)?;
            } else {
                user.insert(package.clone().into(), OptValue::from(block));
            }
        }

        Self::from_option_list(&user).map_err(Error::Options)
    }

    fn from_fast_render_options(options: &RenderOptions) -> Result<Self, Error> {
        let mut raw_specs: Vec<(&'static PkgSpec, Option<i32>)> =
            Vec::with_capacity(DEFAULT_PACKAGES.len() + options.packages.len() + 4);
        for &p in &DEFAULT_PACKAGES {
            if let Some(spec) = get_pkg_spec(p) {
                raw_specs.push((spec, None));
            }
        }
        for package in &options.packages {
            let Some(spec) = get_pkg_spec(package) else {
                return Err(Error::Options(format!("unknown package '{package}'")));
            };
            if !raw_specs.iter().any(|(s, _)| s.name == spec.name) {
                raw_specs.push((spec, Some(ADDED_PRIORITY as i32)));
            }
        }

        let mut listed: Vec<(&'static PkgSpec, Option<i32>)> =
            Vec::with_capacity(raw_specs.len() + 4);
        for &(spec, prio) in &raw_specs {
            for &req in spec.requires {
                if let Some(req_spec) = get_pkg_spec(req)
                    && !raw_specs
                        .iter()
                        .chain(&listed)
                        .any(|(q, _)| q.name == req_spec.name)
                {
                    listed.push((req_spec, None));
                }
            }
            listed.push((spec, prio));
        }

        let mut active_pkgs = PrioritizedList::default();
        for &(spec, priority) in listed.iter().rev() {
            if spec.parser != "tex" {
                return Err(Error::Options(format!(
                    "Package '{}' doesn't target the proper parser",
                    spec.name
                )));
            }
            let prio = priority
                .filter(|p| *p != 0)
                .unwrap_or(spec.default_priority);
            if !active_pkgs.iter().any(|&existing| existing == spec.name) {
                active_pkgs.add(spec.name, prio);
            }
        }

        let active_specs: Vec<(&'static PkgSpec, i32)> = active_pkgs
            .iter_with_priority()
            .filter_map(|(&p, prio)| get_pkg_spec(p).map(|s| (s, prio)))
            .collect();

        let mut text_pkgs = PrioritizedList::default();
        let has_active = |name: &str| active_specs.iter().any(|(s, _)| s.name == name);
        if has_active("textmacros") {
            let mut tnames: Vec<&'static str> = vec!["text-base"];
            for &(spec, _) in &active_specs {
                if spec.name == "bboldx" && !tnames.contains(&"text-bboldx") {
                    tnames.push("text-bboldx");
                } else if spec.name == "textcomp" && !tnames.contains(&"text-textcomp") {
                    tnames.push("text-textcomp");
                }
            }
            for &tn in tnames.iter().rev() {
                if let Some(tspec) = get_pkg_spec(tn) {
                    text_pkgs.add(tspec.name, tspec.default_priority);
                }
            }
        }
        let text_specs: Vec<&'static PkgSpec> =
            text_pkgs.iter().filter_map(|&p| get_pkg_spec(p)).collect();

        let setoptions_active = has_active("setoptions");
        let require_active = has_active("require");
        let mut required = Vec::with_capacity(active_specs.len());
        for &(spec, _) in &listed {
            if !required.iter().any(|r| r == spec.name) {
                required.push(spec.name.to_string());
            }
        }

        let mut autoload_mask = 0u32;
        if has_active("autoload") {
            for (idx, &ext) in DEFAULT_AUTOLOAD_EXTS.iter().enumerate() {
                if ext == "color" || !has_active(ext) {
                    // For `"color"`, enable only if `"color"` itself isn't already active
                    // (e.g., when `colorv2` was loaded instead of `color`).
                    if !has_active(ext) {
                        autoload_mask |= 1u32 << idx;
                    }
                }
            }
        }

        Ok(Self {
            env: MacroEnv::new(),
            active_chars: BTreeMap::new(),
            tag_forms: BTreeMap::new(),
            active_tag_form: String::new(),
            active_pkgs,
            active_specs,
            text_pkgs,
            text_specs,
            options: None,
            default_side_left: options.tag_side == TagSide::Left,
            default_bbm_bold: false,
            config_macros: BTreeMap::new(),
            config_envs: BTreeMap::new(),
            frames: vec![GroupFrame::default()],
            sandbox_base: 0,
            colors: BTreeMap::new(),
            setoptions_has_require: setoptions_active && require_active,
            setoptions_cmd_prio: setoptions_active.then_some(DEFAULT_PRIORITY - 1),
            required,
            autoload_mask,
            custom_autoload: false,
            autoload_macros: BTreeMap::new(),
            autoload_envs: BTreeMap::new(),
            tagformat_number: None,
            tagformat_ref: None,
        })
    }

    pub(crate) fn from_option_list(user: &OptionList) -> Result<Self, String> {
        let mut tex_opts = option_list(TEX_OPTIONS);
        let tags_opts = option_list(TAGS_OPTIONS);

        let raw_packages: Vec<(String, Option<i32>)> = match user.get("packages") {
            Some(OptValue::List(list)) => list
                .iter()
                .filter_map(|p| match p {
                    OptValue::List(pair) => match &pair[..] {
                        [name, priority] => Some((
                            name.as_str()?.to_string(),
                            priority.as_num().map(|n| n as i32),
                        )),
                        _ => None,
                    },
                    other => Some((other.as_str()?.to_string(), None)),
                })
                .collect(),
            _ => vec![("base".to_string(), None)],
        };

        // Inject each package's `requires` before it (`physics` -> `["ams", "boldsymbol"]`).
        let mut listed: Vec<(String, Option<i32>)> = Vec::new();
        for (p, priority) in &raw_packages {
            if let Some(spec) = get_pkg_spec(p) {
                for &req in spec.requires {
                    if !raw_packages.iter().chain(&listed).any(|(q, _)| q == req) {
                        listed.push((req.to_string(), None));
                    }
                }
            }
            listed.push((p.clone(), *priority));
        }

        // Build active `PrioritizedList` in reverse order (later package in `listed` wins ties!).
        let mut active_pkgs = PrioritizedList::default();
        for (name, priority) in listed.iter().rev() {
            if let Some(spec) = get_pkg_spec(name) {
                if spec.parser != "tex" {
                    return Err(format!("Package '{name}' doesn't target the proper parser"));
                }
                let prio = priority
                    .filter(|p| *p != 0)
                    .unwrap_or(spec.default_priority);
                if !active_pkgs.iter().any(|&existing| existing == spec.name) {
                    active_pkgs.add(spec.name, prio);
                }
            }
        }

        // Build `configuration.options` from loaded packages in priority order.
        let mut config_opts = OptionList::new();
        for &pkg_name in active_pkgs.iter() {
            if let Some(spec) = get_pkg_spec(pkg_name) {
                crate::options::insert_defaults(&mut config_opts, spec.options);
            }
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

        // Pre-populate defaults for any valid package key present in `rest` (even if unloaded!).
        let extra: Vec<OptionList> = rest
            .keys()
            .filter_map(|k| get_pkg_spec(k).map(|s| option_list(s.options)))
            .collect();
        let mut defaults_refs: Vec<&OptionList> = vec![&tex_opts, &tags_opts];
        defaults_refs.extend(extra.iter());

        let mut merged_opts = OptionList::new();
        default_options(&mut merged_opts, &defaults_refs);
        default_options(&mut merged_opts, &[&config_opts]);
        user_options(&mut merged_opts, &[&rest])?;
        texhtml_check_options(&merged_opts)?;

        let active_specs: Vec<(&'static PkgSpec, i32)> = active_pkgs
            .iter_with_priority()
            .filter_map(|(&p, prio)| get_pkg_spec(p).map(|s| (s, prio)))
            .collect();

        let mut state = Self {
            env: MacroEnv::new(),
            active_chars: BTreeMap::new(),
            tag_forms: BTreeMap::new(),
            active_tag_form: "default".to_string(),
            active_pkgs,
            active_specs,
            text_pkgs: PrioritizedList::default(),
            text_specs: Vec::new(),
            options: Some(merged_opts),
            default_side_left: false,
            default_bbm_bold: false,
            config_macros: BTreeMap::new(),
            config_envs: BTreeMap::new(),
            frames: vec![GroupFrame::default()],
            sandbox_base: 0,
            colors: BTreeMap::new(),
            setoptions_has_require: false,
            setoptions_cmd_prio: None,
            required: Vec::new(),
            autoload_mask: 0,
            custom_autoload: true,
            autoload_macros: BTreeMap::new(),
            autoload_envs: BTreeMap::new(),
            tagformat_number: None,
            tagformat_ref: None,
        };

        // Run package `config` hooks in priority order (`tagformat` runs at priority 10 after `mathtools`).
        let mut config_order: PrioritizedList<&'static str> = PrioritizedList::default();
        for &(spec, prio) in &state.active_specs {
            let cfg_prio = if spec.name == "tagformat" { 10 } else { prio };
            config_order.add(spec.name, cfg_prio);
        }
        let ordered_names: Vec<&'static str> = config_order.iter().copied().collect();
        for pkg_name in ordered_names {
            state.run_pkg_config(pkg_name);
        }
        state.recompute_env();
        Ok(state)
    }

    fn refresh_active_specs(&mut self) {
        self.active_specs = self
            .active_pkgs
            .iter_with_priority()
            .filter_map(|(&p, prio)| get_pkg_spec(p).map(|s| (s, prio)))
            .collect();
    }

    fn refresh_text_specs(&mut self) {
        self.text_specs = self
            .text_pkgs
            .iter()
            .filter_map(|&p| get_pkg_spec(p))
            .collect();
    }

    fn ensure_options(&mut self) -> &mut OptionList {
        if self.options.is_none() {
            let mut merged = OptionList::new();
            let tex_opts = option_list(TEX_OPTIONS);
            let tags_opts = option_list(TAGS_OPTIONS);
            default_options(&mut merged, &[&tex_opts, &tags_opts]);
            let mut config_opts = OptionList::new();
            for &(spec, _) in &self.active_specs {
                crate::options::insert_defaults(&mut config_opts, spec.options);
            }
            default_options(&mut merged, &[&config_opts]);
            merged.insert(
                "tagSide".into(),
                OptValue::from(if self.default_side_left {
                    "left"
                } else {
                    "right"
                }),
            );
            if self.default_bbm_bold
                && let Some(OptValue::Map(bbm)) = merged.get_mut("bbm")
            {
                Arc::make_mut(bbm).insert("bold".into(), OptValue::Bool(true));
            }
            self.options = Some(merged);
        }
        self.options.as_mut().unwrap()
    }

    fn run_pkg_config(&mut self, pkg_name: &'static str) {
        match pkg_name {
            "textmacros" => {
                self.rebuild_text_pkgs();
            }
            "bboldx" => {
                self.add_text_package("text-bboldx");
            }
            "textcomp" => {
                self.add_text_package("text-textcomp");
            }
            "configmacros" => {
                self.apply_configmacros();
            }
            "setoptions" => {
                self.setoptions_cmd_prio = Some(DEFAULT_PRIORITY - 1);
                if self.is_pkg_active("require") {
                    self.setoptions_has_require = true;
                }
            }
            "mathtools" => {
                self.apply_mathtools_config();
            }
            "require" => {
                self.init_required_from_options();
            }
            "autoload" => {
                self.apply_autoload_config();
                if self.required.is_empty() {
                    self.init_required_from_options();
                }
            }
            "tagformat" => {
                self.apply_tagformat_config();
            }
            _ => {}
        }
    }

    fn init_required_from_options(&mut self) {
        let mut names: Vec<String> = match self.options.as_ref().and_then(|o| o.get("packages")) {
            Some(OptValue::List(list)) => list
                .iter()
                .filter_map(|v| match v {
                    OptValue::Str(s) => Some(s.to_string()),
                    OptValue::List(pair) => {
                        pair.first().and_then(OptValue::as_str).map(String::from)
                    }
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        for &(spec, _) in &self.active_specs {
            if !names.iter().any(|n| n == spec.name) {
                names.push(spec.name.to_string());
            }
        }
        self.required = names;
    }

    fn rebuild_text_pkgs(&mut self) {
        if !self.is_pkg_active("textmacros") {
            self.text_pkgs = PrioritizedList::default();
            self.text_specs.clear();
            return;
        }
        let names: Vec<String> = self
            .options
            .as_ref()
            .and_then(|o| o.get("textmacros"))
            .and_then(OptValue::as_map)
            .and_then(|t| t.get("packages"))
            .and_then(OptValue::as_list)
            .map(|list| {
                list.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_else(|| vec!["text-base".to_string()]);
        let mut text_pkgs = PrioritizedList::default();
        for name in names.iter().rev() {
            if let Some(spec) = get_pkg_spec(name)
                && !text_pkgs.iter().any(|&p| p == spec.name)
            {
                text_pkgs.add(spec.name, spec.default_priority);
            }
        }
        self.text_pkgs = text_pkgs;
        self.refresh_text_specs();
    }

    fn add_text_package(&mut self, name: &'static str) {
        if let Some(opts) = self.options.as_mut() {
            if let Some(OptValue::Map(t)) = opts.get_mut("textmacros")
                && let Some(OptValue::List(list)) = Arc::make_mut(t).get_mut("packages")
                && !list.iter().any(|p| p.as_str() == Some(name))
            {
                Arc::make_mut(list).push(OptValue::from(name.to_string()));
            }
            if self.is_pkg_active("textmacros") {
                self.rebuild_text_pkgs();
            }
        } else if self.is_pkg_active("textmacros")
            && let Some(spec) = get_pkg_spec(name)
            && !self.text_pkgs.iter().any(|&p| p == spec.name)
        {
            self.text_pkgs.add(spec.name, spec.default_priority);
            self.refresh_text_specs();
        }
    }

    fn apply_configmacros(&mut self) {
        let Some(opts) = self.options.as_ref() else {
            return;
        };
        if let Some(OptValue::Map(active_map)) = opts.get("active").cloned() {
            for (k, def) in active_map.iter() {
                if k == EXPANDABLE {
                    continue;
                }
                let mut chars = k.chars();
                if let Some(ch) = chars.next()
                    && chars.next().is_none()
                {
                    self.active_chars.insert(ch, build_config_macro_def(def));
                }
            }
        }
        if let Some(OptValue::Map(macros_map)) =
            self.options.as_ref().and_then(|o| o.get("macros")).cloned()
        {
            for (k, def) in macros_map.iter() {
                if k == EXPANDABLE {
                    continue;
                }
                self.config_macros
                    .insert(k.to_string(), build_config_macro_def(def));
            }
        }
        if let Some(OptValue::Map(envs_map)) = self
            .options
            .as_ref()
            .and_then(|o| o.get("environments"))
            .cloned()
        {
            for (k, def) in envs_map.iter() {
                if k == EXPANDABLE {
                    continue;
                }
                self.config_envs
                    .insert(k.to_string(), build_config_env_def(def));
            }
        }
        self.recompute_env();
    }

    fn apply_mathtools_config(&mut self) {
        let Some(mt_map) = self
            .options
            .as_ref()
            .and_then(|o| o.get("mathtools"))
            .and_then(OptValue::as_map)
            .cloned()
        else {
            return;
        };
        if let Some(OptValue::Map(paired)) = mt_map.get("pairedDelimiters") {
            for (cs, val) in paired.iter() {
                if cs == EXPANDABLE {
                    continue;
                }
                if let OptValue::List(list) = val {
                    let def = build_paired_delim_macro_def(list);
                    self.frames[0]
                        .cs_bindings
                        .insert(cs.to_string(), ScopedCsBinding::Macro(def));
                }
            }
        }
        self.recompute_env();
        if let Some(OptValue::Map(forms)) = mt_map.get("tagforms") {
            for (id, val) in forms.iter() {
                if id == EXPANDABLE {
                    continue;
                }
                if let OptValue::List(list) = val {
                    let text = |idx: usize| -> String {
                        list.get(idx)
                            .and_then(OptValue::as_str)
                            .unwrap_or("")
                            .to_string()
                    };
                    let left_src = text(0);
                    let right_src = text(1);
                    let fmt = text(2).trim().to_string();
                    let spec = self.build_tag_form_spec(&left_src, &right_src, &fmt);
                    self.tag_forms.insert(id.to_string(), spec);
                }
            }
        }
    }

    fn apply_tagformat_config(&mut self) {
        let get_str = |key: &str| -> String {
            self.options
                .as_ref()
                .and_then(|o| o.get("tagformat"))
                .and_then(OptValue::as_map)
                .and_then(|m| m.get(key))
                .and_then(OptValue::as_str)
                .unwrap_or("")
                .to_string()
        };
        let number = get_str("number");
        let tag = get_str("tag");
        let reference = get_str("ref");

        self.tagformat_number = (number != "{n}").then_some(number);
        if tag != "({tag})" {
            let (left, right) = tag.split_once("{tag}").unwrap_or((&tag, ""));
            let spec = self.build_tag_form_spec(left, right, "");
            self.tag_forms.insert("default".to_string(), spec);
        }
        self.tagformat_ref = if reference.is_empty() {
            None
        } else {
            let (left, right) = reference.split_once("{tag}").unwrap_or((&reference, ""));
            Some(self.build_tag_form_spec(left, right, ""))
        };
    }

    fn build_tag_form_spec(&self, left_src: &str, right_src: &str, format: &str) -> TagFormSpec {
        let left_node = lower_text_fragment(left_src, "", &self.env);
        let right_node = lower_text_fragment(right_src, "", &self.env);
        TagFormSpec {
            left_source: left_src.to_string(),
            left: SemanticItem {
                rel_src_start: 0,
                src_len: left_node.src_len,
                node: left_node,
            },
            right_source: right_src.to_string(),
            right: SemanticItem {
                rel_src_start: 0,
                src_len: right_node.src_len,
                node: right_node,
            },
            format: format.to_string(),
        }
    }

    fn apply_autoload_config(&mut self) {
        if !self.custom_autoload {
            return;
        }
        let defs: Vec<(Key, OptValue)> = match self.options.as_ref().and_then(|o| o.get("autoload"))
        {
            Some(OptValue::Map(m)) => m
                .iter()
                .filter(|(k, _)| *k != EXPANDABLE)
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            _ => Vec::new(),
        };
        for (extension, def) in defs {
            let (macros, envs) = split_autoload_entry(&def);
            for name in macros {
                if !self.has_non_autoload_cmd(&name) || name == "color" {
                    self.autoload_macros.insert(name, extension.to_string());
                }
            }
            for name in envs {
                if !self.has_non_autoload_env(&name) {
                    self.autoload_envs.insert(name, extension.to_string());
                }
            }
        }
    }

    #[inline]
    fn lookup_autoload_macro(&self, cs: &str) -> Option<Cow<'static, str>> {
        if !self.custom_autoload {
            let idx = DEFAULT_AUTOLOAD_MACROS
                .binary_search_by_key(&cs, |&(k, _)| k)
                .ok()?;
            let ext_idx = DEFAULT_AUTOLOAD_MACROS[idx].1;
            if (self.autoload_mask & (1u32 << ext_idx)) != 0 {
                Some(Cow::Borrowed(DEFAULT_AUTOLOAD_EXTS[ext_idx as usize]))
            } else {
                None
            }
        } else {
            self.autoload_macros.get(cs).map(|s| Cow::Owned(s.clone()))
        }
    }

    #[inline]
    fn has_autoload_macro(&self, cs: &str) -> bool {
        if !self.custom_autoload {
            DEFAULT_AUTOLOAD_MACROS
                .binary_search_by_key(&cs, |&(k, _)| k)
                .ok()
                .is_some_and(|idx| {
                    (self.autoload_mask & (1u32 << DEFAULT_AUTOLOAD_MACROS[idx].1)) != 0
                })
        } else {
            self.autoload_macros.contains_key(cs)
        }
    }

    #[inline]
    fn lookup_autoload_env(&self, env_name: &str) -> Option<Cow<'static, str>> {
        if !self.custom_autoload {
            let idx = DEFAULT_AUTOLOAD_ENVS
                .binary_search_by_key(&env_name, |&(k, _)| k)
                .ok()?;
            let ext_idx = DEFAULT_AUTOLOAD_ENVS[idx].1;
            if (self.autoload_mask & (1u32 << ext_idx)) != 0 {
                Some(Cow::Borrowed(DEFAULT_AUTOLOAD_EXTS[ext_idx as usize]))
            } else {
                None
            }
        } else {
            self.autoload_envs
                .get(env_name)
                .map(|s| Cow::Owned(s.clone()))
        }
    }

    fn has_non_autoload_cmd(&self, cs: &str) -> bool {
        if self.frames.iter().rev().any(|f| {
            matches!(
                f.cs_bindings.get(cs),
                Some(ScopedCsBinding::Macro(_) | ScopedCsBinding::Delim(_))
            )
        }) {
            return true;
        }
        for &(spec, _) in &self.active_specs {
            let pkg = spec.name;
            if pkg == "autoload" {
                continue;
            }
            if pkg == "configmacros" && self.config_macros.contains_key(cs) {
                return true;
            }
            if pkg == "setoptions" && self.setoptions_owns_cmd(cs) {
                return true;
            }
            if spec.cmds.binary_search(&cs).is_ok() {
                return true;
            }
        }
        false
    }

    fn has_non_autoload_env(&self, env_name: &str) -> bool {
        if self
            .frames
            .iter()
            .rev()
            .any(|f| f.envs.contains_key(env_name))
        {
            return true;
        }
        for &(spec, _) in &self.active_specs {
            let pkg = spec.name;
            if pkg == "autoload" {
                continue;
            }
            if pkg == "configmacros" && self.config_envs.contains_key(env_name) {
                return true;
            }
            if spec.envs.binary_search(&env_name).is_ok() {
                return true;
            }
        }
        false
    }

    #[inline]
    fn setoptions_owns_cmd(&self, cs: &str) -> bool {
        cs == "setOptions" || (self.setoptions_has_require && matches!(cs, "Require" | "require"))
    }

    fn recompute_env(&mut self) {
        let mut env = MacroEnv::new();
        for (name, paint) in &self.colors {
            env.define_color(name.clone(), *paint);
        }
        for (k, def) in &self.config_macros {
            env.define_macro(k.clone(), def.clone());
        }
        for (k, def) in &self.config_envs {
            env.define_env(k.clone(), def.clone());
        }
        for frame in &self.frames {
            for (k, binding) in &frame.cs_bindings {
                match binding {
                    ScopedCsBinding::Macro(def) => env.define_macro(k.clone(), def.clone()),
                    ScopedCsBinding::Delim(ch) => {
                        env.define_macro(k.clone(), delim_to_macro_def(*ch));
                    }
                    ScopedCsBinding::Undefined => {
                        env.define_macro(k.clone(), MacroDef::undefined_tombstone());
                    }
                }
            }
            for (k, def) in &frame.envs {
                env.define_env(k.clone(), def.clone());
            }
        }
        self.env = env;
    }

    // ========================================================================
    // 2. Command, Text-Command, Delimiter, & Environment Resolution
    // ========================================================================

    pub(crate) fn is_known_package(name: &str) -> bool {
        get_pkg_spec(name).is_some()
    }

    pub(crate) fn is_pkg_active(&self, name: &str) -> bool {
        self.active_pkgs.iter().any(|&p| p == name) || self.text_pkgs.iter().any(|&p| p == name)
    }

    pub(crate) fn pkg_priority(&self, name: &str) -> Option<i32> {
        self.active_pkgs
            .iter_with_priority()
            .find_map(|(&p, prio)| (p == name).then_some(prio))
            .or_else(|| {
                self.text_pkgs
                    .iter_with_priority()
                    .find_map(|(&p, prio)| (p == name).then_some(prio))
            })
    }

    pub(crate) fn resolve_math_cmd(
        &mut self,
        cs: &str,
        err_offset: usize,
    ) -> Result<CmdLookup, StrictParseError> {
        let cs = if cs.len() > 1 {
            cs.strip_prefix('\\').unwrap_or(cs)
        } else {
            cs
        };
        for frame in self.frames.iter().rev() {
            if let Some(binding) = frame.cs_bindings.get(cs) {
                return Ok(match binding {
                    ScopedCsBinding::Macro(def) => CmdLookup::UserMacro(def.clone()),
                    ScopedCsBinding::Delim(ch) => CmdLookup::UserMacro(delim_to_macro_def(*ch)),
                    ScopedCsBinding::Undefined => CmdLookup::Undefined,
                });
            }
        }
        if let Some(res) = self.lookup_pkg_math_cmd_once(cs, err_offset)? {
            return Ok(res);
        }
        Ok(CmdLookup::Undefined)
    }

    fn lookup_pkg_math_cmd_once(
        &mut self,
        cs: &str,
        err_offset: usize,
    ) -> Result<Option<CmdLookup>, StrictParseError> {
        // Note: `setoptions`'s command map sits at priority 4 (`DEFAULT_PRIORITY - 1`),
        // even though the `setoptions` package itself has priority 3.
        let setopt_cmd_prio = self.setoptions_cmd_prio;
        let mut setopt_checked = false;

        let len = self.active_specs.len();
        for i in 0..len {
            let (spec, prio) = self.active_specs[i];
            let pkg = spec.name;
            if !setopt_checked
                && let Some(sp) = setopt_cmd_prio
                && prio > sp
            {
                setopt_checked = true;
                if self.setoptions_owns_cmd(cs) {
                    return Ok(Some(CmdLookup::Builtin("setoptions")));
                }
            }
            if pkg == "configmacros" {
                if let Some(def) = self.config_macros.get(cs) {
                    return Ok(Some(CmdLookup::UserMacro(def.clone())));
                }
                continue;
            }
            if pkg == "autoload" {
                if let Some(ext) = self.lookup_autoload_macro(cs) {
                    self.trigger_autoload(&ext, err_offset)?;
                    return self.resolve_math_cmd_without_retrigger(cs);
                }
                continue;
            }
            if spec.cmds.binary_search(&cs).is_ok() {
                return Ok(Some(CmdLookup::Builtin(spec.name)));
            }
        }

        if !setopt_checked && setopt_cmd_prio.is_some() && self.setoptions_owns_cmd(cs) {
            return Ok(Some(CmdLookup::Builtin("setoptions")));
        }
        Ok(None)
    }

    fn resolve_math_cmd_without_retrigger(
        &self,
        cs: &str,
    ) -> Result<Option<CmdLookup>, StrictParseError> {
        for frame in self.frames.iter().rev() {
            if let Some(binding) = frame.cs_bindings.get(cs) {
                return Ok(Some(match binding {
                    ScopedCsBinding::Macro(def) => CmdLookup::UserMacro(def.clone()),
                    ScopedCsBinding::Delim(ch) => CmdLookup::UserMacro(delim_to_macro_def(*ch)),
                    ScopedCsBinding::Undefined => CmdLookup::Undefined,
                }));
            }
        }
        let setopt_cmd_prio = self.setoptions_cmd_prio;
        let mut setopt_checked = false;
        for &(spec, prio) in &self.active_specs {
            let pkg = spec.name;
            if !setopt_checked
                && let Some(sp) = setopt_cmd_prio
                && prio > sp
            {
                setopt_checked = true;
                if self.setoptions_owns_cmd(cs) {
                    return Ok(Some(CmdLookup::Builtin("setoptions")));
                }
            }
            if pkg == "configmacros" {
                if let Some(def) = self.config_macros.get(cs) {
                    return Ok(Some(CmdLookup::UserMacro(def.clone())));
                }
                continue;
            }
            if pkg == "autoload" {
                continue;
            }
            if spec.cmds.binary_search(&cs).is_ok() {
                return Ok(Some(CmdLookup::Builtin(spec.name)));
            }
        }
        if !setopt_checked && setopt_cmd_prio.is_some() && self.setoptions_owns_cmd(cs) {
            return Ok(Some(CmdLookup::Builtin("setoptions")));
        }
        Ok(None)
    }

    fn trigger_autoload(
        &mut self,
        extension: &str,
        err_offset: usize,
    ) -> Result<(), StrictParseError> {
        if !self.custom_autoload {
            if let Some(idx) = DEFAULT_AUTOLOAD_EXTS.iter().position(|&e| e == extension) {
                self.autoload_mask &= !(1u32 << idx);
            }
        } else if Self::is_known_package(extension) {
            let def = self
                .options
                .as_ref()
                .and_then(|o| o.get("autoload"))
                .and_then(OptValue::as_map)
                .and_then(|a| a.get(extension))
                .cloned();
            if let Some(def) = def {
                let (macros, envs) = split_autoload_entry(&def);
                for m in macros {
                    self.autoload_macros.remove(&m);
                }
                for e in envs {
                    self.autoload_envs.remove(&e);
                }
            }
        }
        self.require_load(extension, err_offset)
    }

    pub(crate) fn resolve_text_cmd(
        &mut self,
        cs: &str,
        err_offset: usize,
    ) -> Result<TextCmdLookup, StrictParseError> {
        let cs = if cs.len() > 1 {
            cs.strip_prefix('\\').unwrap_or(cs)
        } else {
            cs
        };
        let tlen = self.text_specs.len();
        for i in 0..tlen {
            let spec = self.text_specs[i];
            if spec.name == "text-base" {
                if CMDS_TEXT_BASE_CHECK_AUTOLOAD.binary_search(&cs).is_ok() {
                    return Ok(match self.resolve_math_cmd(cs, err_offset)? {
                        CmdLookup::UserMacro(def) => TextCmdLookup::UserMacro(def),
                        CmdLookup::Builtin(b) => TextCmdLookup::TextBuiltin(b),
                        CmdLookup::Undefined => TextCmdLookup::Undefined,
                    });
                }
                if CMDS_TEXT_BASE_DIRECT.binary_search(&cs).is_ok() {
                    return Ok(TextCmdLookup::TextBuiltin("text-base"));
                }
                continue;
            }
            if spec.cmds.binary_search(&cs).is_ok() {
                return Ok(TextCmdLookup::TextBuiltin(spec.name));
            }
        }

        // `text-base`'s `macro_fallback`: replacement macros (`\newcommand`, `\def`, `configmacros`)
        // expand in text mode; math-only commands raise `MathOnlyError`; unknown ones `Undefined`.
        for frame in self.frames.iter().rev() {
            if let Some(binding) = frame.cs_bindings.get(cs) {
                return Ok(match binding {
                    ScopedCsBinding::Macro(def) => {
                        if def.num_params == 0
                            && def.opt_default.is_none()
                            && def.pattern.is_none()
                            && def.body.len() == 1
                            && let Some(target) = def.body[0].as_str().strip_prefix("\\@builtin@")
                            && self.has_math_builtin_or_autoload(target)
                        {
                            TextCmdLookup::MathOnlyError
                        } else {
                            TextCmdLookup::UserMacro(def.clone())
                        }
                    }
                    ScopedCsBinding::Delim(_) => TextCmdLookup::MathOnlyError,
                    ScopedCsBinding::Undefined => TextCmdLookup::Undefined,
                });
            }
        }

        let setopt_cmd_prio = self.setoptions_cmd_prio;
        let mut setopt_checked = false;
        for &(spec, prio) in &self.active_specs {
            let pkg = spec.name;
            if !setopt_checked
                && let Some(sp) = setopt_cmd_prio
                && prio > sp
            {
                setopt_checked = true;
                if self.setoptions_owns_cmd(cs) {
                    return Ok(TextCmdLookup::MathOnlyError);
                }
            }
            if pkg == "configmacros" {
                if let Some(def) = self.config_macros.get(cs) {
                    return Ok(TextCmdLookup::UserMacro(def.clone()));
                }
                continue;
            }
            if pkg == "autoload" {
                if self.has_autoload_macro(cs) {
                    return Ok(TextCmdLookup::MathOnlyError);
                }
                continue;
            }
            if spec.cmds.binary_search(&cs).is_ok() {
                return Ok(TextCmdLookup::MathOnlyError);
            }
        }
        if !setopt_checked && setopt_cmd_prio.is_some() && self.setoptions_owns_cmd(cs) {
            return Ok(TextCmdLookup::MathOnlyError);
        }
        Ok(TextCmdLookup::Undefined)
    }

    fn has_math_builtin_or_autoload(&self, cs: &str) -> bool {
        if self.setoptions_cmd_prio.is_some() && self.setoptions_owns_cmd(cs) {
            return true;
        }
        for &(spec, _) in &self.active_specs {
            if spec.name == "autoload" && self.has_autoload_macro(cs) {
                return true;
            }
            if spec.cmds.binary_search(&cs).is_ok() {
                return true;
            }
        }
        false
    }

    pub(crate) fn is_known_math_only_cmd(&self, cs: &str) -> bool {
        let cs = if cs.len() > 1 {
            cs.strip_prefix('\\').unwrap_or(cs)
        } else {
            cs
        };
        for &spec in &self.text_specs {
            if spec.name == "text-base" {
                if CMDS_TEXT_BASE_CHECK_AUTOLOAD.binary_search(&cs).is_ok()
                    || CMDS_TEXT_BASE_DIRECT.binary_search(&cs).is_ok()
                {
                    return false;
                }
                continue;
            }
            if spec.cmds.binary_search(&cs).is_ok() {
                return false;
            }
        }
        for frame in self.frames.iter().rev() {
            if let Some(binding) = frame.cs_bindings.get(cs) {
                return matches!(binding, ScopedCsBinding::Delim(_));
            }
        }
        if self.is_pkg_active("configmacros") && self.config_macros.contains_key(cs) {
            return false;
        }
        self.has_math_builtin_or_autoload(cs)
    }

    pub(crate) fn resolve_delim(&self, token_or_cs: &str) -> Option<char> {
        let is_cs = token_or_cs.starts_with('\\') || token_or_cs.chars().count() > 1;
        if is_cs {
            let cs = token_or_cs.strip_prefix('\\').unwrap_or(token_or_cs);
            for frame in self.frames.iter().rev() {
                if let Some(binding) = frame.cs_bindings.get(cs) {
                    return match binding {
                        ScopedCsBinding::Delim(ch) => Some(*ch),
                        ScopedCsBinding::Macro(_) | ScopedCsBinding::Undefined => None,
                    };
                }
            }
            let with_slash: Cow<'_, str> = if token_or_cs.starts_with('\\') {
                Cow::Borrowed(token_or_cs)
            } else {
                Cow::Owned(format!("\\{cs}"))
            };
            for &(spec, _) in &self.active_specs {
                if let Some(&(_, ch)) = spec.delims.iter().find(|&&(k, _)| k == with_slash) {
                    return Some(ch);
                }
            }
            None
        } else {
            for &(spec, _) in &self.active_specs {
                if let Some(&(_, ch)) = spec.delims.iter().find(|&&(k, _)| k == token_or_cs) {
                    return Some(ch);
                }
            }
            None
        }
    }

    pub(crate) fn resolve_env(
        &mut self,
        env_name: &str,
        err_offset: usize,
    ) -> Result<EnvLookup, StrictParseError> {
        for frame in self.frames.iter().rev() {
            if let Some(def) = frame.envs.get(env_name) {
                return Ok(EnvLookup::UserEnv(def.clone()));
            }
        }
        let len = self.active_specs.len();
        for i in 0..len {
            let spec = self.active_specs[i].0;
            let pkg = spec.name;
            if pkg == "configmacros" {
                if let Some(def) = self.config_envs.get(env_name) {
                    return Ok(EnvLookup::UserEnv(def.clone()));
                }
                continue;
            }
            if pkg == "autoload" {
                if let Some(ext) = self.lookup_autoload_env(env_name) {
                    self.trigger_autoload(&ext, err_offset)?;
                    return Ok(self.resolve_env_without_retrigger(env_name));
                }
                continue;
            }
            if spec.envs.binary_search(&env_name).is_ok() {
                return Ok(EnvLookup::Builtin(spec.name));
            }
        }
        Ok(EnvLookup::Unknown)
    }

    fn resolve_env_without_retrigger(&self, env_name: &str) -> EnvLookup {
        for frame in self.frames.iter().rev() {
            if let Some(def) = frame.envs.get(env_name) {
                return EnvLookup::UserEnv(def.clone());
            }
        }
        for &(spec, _) in &self.active_specs {
            let pkg = spec.name;
            if pkg == "configmacros" {
                if let Some(def) = self.config_envs.get(env_name) {
                    return EnvLookup::UserEnv(def.clone());
                }
                continue;
            }
            if pkg == "autoload" {
                continue;
            }
            if spec.envs.binary_search(&env_name).is_ok() {
                return EnvLookup::Builtin(spec.name);
            }
        }
        EnvLookup::Unknown
    }

    pub(crate) fn lookup_active_char(&self, ch: char) -> Option<&MacroDef> {
        self.active_chars.get(&ch)
    }

    pub(crate) fn define_user_delim(&mut self, cs: String, ch: Option<char>, is_global: bool) {
        let key = cs.strip_prefix('\\').unwrap_or(&cs).to_string();
        let binding = match ch {
            Some(c) => ScopedCsBinding::Delim(c),
            None => ScopedCsBinding::Undefined,
        };
        if is_global {
            for frame in &mut self.frames[self.sandbox_base + 1..] {
                frame.cs_bindings.remove(&key);
            }
            self.frames[self.sandbox_base]
                .cs_bindings
                .insert(key, binding);
        } else if let Some(top) = self.frames.last_mut() {
            top.cs_bindings.insert(key, binding);
        }
        self.recompute_env();
    }

    // ========================================================================
    // 3. `begingroup`, `\require`, `\setOptions`, `\mathtoolsset` Runtime Semantics
    // ========================================================================

    pub(crate) fn is_protected_macro(&self, cs: &str) -> bool {
        let Some(opts) = self.options.as_ref() else {
            return false;
        };
        let cs = cs.strip_prefix('\\').unwrap_or(cs);
        opts.get("protectedMacros")
            .and_then(OptValue::as_list)
            .is_some_and(|list| list.iter().any(|m| m.as_str() == Some(cs)))
    }

    pub(crate) fn is_global_allowed(&self, cs: &str) -> bool {
        let cs = cs.strip_prefix('\\').unwrap_or(cs);
        let Some(opts) = self.options.as_ref() else {
            return matches!(
                cs,
                "let" | "def" | "newcommand" | "DeclareMathOperator" | "Newextarrow"
            );
        };
        opts.get("begingroup")
            .and_then(OptValue::as_map)
            .and_then(|b| b.get("allowGlobal"))
            .and_then(OptValue::as_list)
            .is_some_and(|list| list.iter().any(|v| v.as_str() == Some(cs)))
    }

    pub(crate) fn push_begingroup(&mut self) {
        self.frames.push(GroupFrame::default());
    }

    pub(crate) fn pop_endgroup(&mut self, offset: usize) -> Result<(), StrictParseError> {
        if self.frames.len().saturating_sub(1) <= self.sandbox_base {
            return Err(StrictParseError {
                id: "MissingBegingroup",
                message: "Missing \\begingroup or extra \\endgroup".to_string(),
                offset,
            });
        }
        self.frames.pop();
        self.recompute_env();
        Ok(())
    }

    pub(crate) fn begingroup_reset(&mut self) {
        self.frames.truncate(self.sandbox_base + 1);
        self.recompute_env();
    }

    pub(crate) fn begingroup_sandbox(&mut self) {
        self.sandbox_base = 0;
        self.frames.truncate(1);
        self.frames.push(GroupFrame::default());
        self.sandbox_base = 1;
        self.recompute_env();
    }

    pub(crate) fn define_col(&mut self, ch: char, n_args: usize, spec: String, is_global: bool) {
        if is_global {
            for frame in &mut self.frames[self.sandbox_base + 1..] {
                frame.defined_cols.remove(&ch);
            }
            self.frames[self.sandbox_base]
                .defined_cols
                .insert(ch, (n_args, spec));
        } else if let Some(top) = self.frames.last_mut() {
            top.defined_cols.insert(ch, (n_args, spec));
        }
    }

    pub(crate) fn collect_defined_cols(&self) -> BTreeMap<char, (usize, String)> {
        let mut out = BTreeMap::new();
        for frame in &self.frames {
            for (&ch, val) in &frame.defined_cols {
                out.insert(ch, val.clone());
            }
        }
        out
    }

    pub(crate) fn define_macro_scoped(&mut self, name: String, def: MacroDef, is_global: bool) {
        let key = name.strip_prefix('\\').unwrap_or(&name).to_string();
        let binding = if def.is_undefined_tombstone() {
            ScopedCsBinding::Undefined
        } else {
            ScopedCsBinding::Macro(def)
        };
        if is_global {
            for frame in &mut self.frames[self.sandbox_base + 1..] {
                frame.cs_bindings.remove(&key);
            }
            self.frames[self.sandbox_base]
                .cs_bindings
                .insert(key, binding);
        } else if let Some(top) = self.frames.last_mut() {
            top.cs_bindings.insert(key, binding);
        }
        self.recompute_env();
    }

    pub(crate) fn define_env_scoped(&mut self, name: String, def: UserEnvDef, is_global: bool) {
        if is_global {
            for frame in &mut self.frames[self.sandbox_base + 1..] {
                frame.envs.remove(&name);
            }
            self.frames[self.sandbox_base].envs.insert(name, def);
        } else if let Some(top) = self.frames.last_mut() {
            top.envs.insert(name, def);
        }
        self.recompute_env();
    }

    pub(crate) fn define_color_scoped(&mut self, name: String, paint: PaintToken) {
        self.colors.insert(name.clone(), paint);
        self.env.define_color(name, paint);
    }

    pub(crate) fn exec_require(
        &mut self,
        caller_cs: &str,
        opt_kv: Option<&str>,
        pkg_arg: &str,
        offset: usize,
    ) -> Result<(), StrictParseError> {
        let display_cs: Cow<'_, str> = if caller_cs.starts_with('\\') {
            Cow::Borrowed(caller_cs)
        } else {
            Cow::Owned(format!("\\{caller_cs}"))
        };
        if pkg_arg.is_empty() || re!("[^_a-zA-Z0-9]").test(pkg_arg) {
            return Err(StrictParseError {
                id: "BadPackageName",
                message: format!("Argument for {display_cs} is not a valid package name"),
                offset,
            });
        }
        self.require_load(pkg_arg, offset)?;
        if let Some(kv) = opt_kv {
            self.exec_set_options(Some(pkg_arg), kv, offset)?;
        }
        Ok(())
    }

    fn require_load(&mut self, name: &str, offset: usize) -> Result<(), StrictParseError> {
        let (allowed, prefix) = if let Some(opts) = self.options.as_ref() {
            let require = opts.get("require").and_then(OptValue::as_map);
            let prefix = require
                .and_then(|r| r.get("prefix"))
                .and_then(OptValue::as_str)
                .unwrap_or("tex")
                .to_string();
            let extension = format!("[{prefix}]/{name}");
            let allow = require
                .and_then(|r| r.get("allow"))
                .and_then(OptValue::as_map);
            let default_allow = require
                .and_then(|r| r.get("defaultAllow"))
                .is_none_or(OptValue::truthy);
            let allowed = allow
                .and_then(|a| a.get(extension.as_str()).or_else(|| a.get(name)))
                .map_or(default_allow, OptValue::truthy);
            (allowed, Cow::Owned(prefix))
        } else {
            let allowed = !matches!(
                name,
                "base" | "autoload" | "configmacros" | "tagformat" | "setoptions" | "texhtml"
            );
            (allowed, Cow::Borrowed("tex"))
        };
        if !allowed {
            return Err(StrictParseError {
                id: "BadRequire",
                message: format!("Extension \"[{prefix}]/{name}\" is not allowed to be loaded"),
                offset,
            });
        }
        if !Self::is_known_package(name) {
            return Err(StrictParseError {
                id: "RequireFail",
                message: format!("Extension \"{name}\" failed to load"),
                offset,
            });
        }
        self.register_extension(name, offset)
    }

    fn register_extension(&mut self, name: &str, offset: usize) -> Result<(), StrictParseError> {
        if self.required.iter().any(|p| p == name) {
            return Ok(());
        }
        self.required.push(name.to_string());
        for dep in pkg_dependencies(name) {
            self.register_extension(dep, offset)?;
        }
        self.add_package_runtime(name, offset)
    }

    fn add_package_runtime(&mut self, name: &str, offset: usize) -> Result<(), StrictParseError> {
        let Some(spec) = get_pkg_spec(name) else {
            return Ok(());
        };
        if spec.parser != "tex" {
            return Err(StrictParseError {
                id: "RequireFail",
                message: format!("Package '{name}' doesn't target the proper parser"),
                offset,
            });
        }
        if !self.active_pkgs.iter().any(|&p| p == spec.name) {
            self.active_pkgs.add(spec.name, spec.default_priority);
            self.refresh_active_specs();
        }
        if let Some(opts) = self.options.as_mut() {
            insert_missing_defaults(opts, spec.options);
        }
        self.run_pkg_config(spec.name);
        self.recompute_env();
        Ok(())
    }

    pub(crate) fn exec_set_options(
        &mut self,
        ext_opt: Option<&str>,
        kv_raw: &str,
        offset: usize,
    ) -> Result<(), StrictParseError> {
        let _ = self.ensure_options();
        let extension = ext_opt.filter(|s| !s.is_empty()).unwrap_or("tex");
        let parsed: Vec<(String, OptValue)> = crate::enclose_util::keyval(kv_raw)
            .map_err(|e| StrictParseError {
                id: e.id,
                message: e.message,
                offset,
            })?
            .into_iter()
            .map(|(key, value)| {
                let val = match value.as_str() {
                    "true" => OptValue::Bool(true),
                    "false" => OptValue::Bool(false),
                    _ => OptValue::from(value),
                };
                (key, val)
            })
            .collect();

        self.setoptions_filter_package(extension, offset)?;
        for (key, value) in parsed {
            self.setoptions_filter_option(extension, &key, offset)?;
            let value = Self::setoptions_filter_value(&key, value, offset)?;
            Self::setoptions_filter_effect(extension, &key, &value, offset)?;
            let opts = self.ensure_options();
            if extension == "tex" {
                opts.insert(key.into(), value);
            } else if let Some(OptValue::Map(block)) = opts.get_mut(extension) {
                Arc::make_mut(block).insert(key.into(), value);
            }
        }
        Ok(())
    }

    fn setoptions_setting(&self, key: &str) -> Option<OptValue> {
        self.options
            .as_ref()?
            .get("setoptions")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get(key))
            .cloned()
    }

    fn setoptions_allowed(&self, extension: &str) -> Option<OptValue> {
        self.setoptions_setting("allowOptions")
            .as_ref()
            .and_then(OptValue::as_map)
            .and_then(|m| m.get(extension))
            .cloned()
    }

    fn setoptions_default_allows(&self, key: &str) -> bool {
        self.setoptions_setting(key).is_none_or(|v| v.truthy())
    }

    fn setoptions_filter_package(
        &self,
        extension: &str,
        offset: usize,
    ) -> Result<(), StrictParseError> {
        if extension != "tex" && !Self::is_known_package(extension) {
            return Err(StrictParseError {
                id: "NotAPackage",
                message: format!("Not a defined package: {extension}"),
                offset,
            });
        }
        let allowed = self.setoptions_allowed(extension);
        if (allowed.is_none() && !self.setoptions_default_allows("allowPackageDefault"))
            || allowed == Some(OptValue::Bool(false))
        {
            return Err(StrictParseError {
                id: "PackageNotSettable",
                message: format!("Options can't be set for package \"{extension}\""),
                offset,
            });
        }
        Ok(())
    }

    fn setoptions_filter_option(
        &self,
        extension: &str,
        option: &str,
        offset: usize,
    ) -> Result<(), StrictParseError> {
        let is_tex = extension == "tex";
        let allow = self
            .setoptions_allowed(extension)
            .as_ref()
            .and_then(OptValue::as_map)
            .and_then(|m| m.get(option))
            .filter(|v| !matches!(v, OptValue::Map(_)))
            .cloned();
        if allow == Some(OptValue::Bool(false))
            || (allow.is_none() && !self.setoptions_default_allows("allowOptionsDefault"))
        {
            return Err(if is_tex {
                StrictParseError {
                    id: "TeXOptionNotSettable",
                    message: format!("Option \"{option}\" is not allowed to be set"),
                    offset,
                }
            } else {
                StrictParseError {
                    id: "OptionNotSettable",
                    message: format!(
                        "Option \"{option}\" is not allowed to be set for package {extension}"
                    ),
                    offset,
                }
            });
        }
        let exists = if let Some(opts) = self.options.as_ref() {
            if is_tex {
                opts.contains_key(option)
            } else {
                opts.get(extension)
                    .and_then(OptValue::as_map)
                    .is_some_and(|m| m.contains_key(option))
            }
        } else {
            false
        };
        if !exists {
            return Err(if is_tex {
                StrictParseError {
                    id: "InvalidTexOption",
                    message: format!("Invalid TeX option \"{option}\""),
                    offset,
                }
            } else {
                StrictParseError {
                    id: "InvalidOptionKey",
                    message: format!("Invalid option \"{option}\" for package \"{extension}\""),
                    offset,
                }
            });
        }
        Ok(())
    }

    fn setoptions_filter_value(
        option: &str,
        value: OptValue,
        offset: usize,
    ) -> Result<OptValue, StrictParseError> {
        let OptValue::Str(text) = &value else {
            return Ok(value);
        };
        if re!(r"^\/(.*)\/([dgimsuvy]*)$").test(text) {
            return Err(StrictParseError {
                id: "RegExpNotSupported",
                message: format!("Option \"{option}\" can't be set to a regular expression"),
                offset,
            });
        }
        Ok(value)
    }

    fn setoptions_filter_effect(
        extension: &str,
        option: &str,
        value: &OptValue,
        offset: usize,
    ) -> Result<(), StrictParseError> {
        let text = match value {
            OptValue::Str(s) => s.to_string(),
            OptValue::Bool(b) => b.to_string(),
            _ => String::new(),
        };
        let invalid = || StrictParseError {
            id: "InvalidValue",
            message: format!("Value for key '{option}' is not of the expected type"),
            offset,
        };
        if extension == "mathtools" && (is_mt_option(option) || option == "allow-mathtoolsset") {
            if option == "allow-mathtoolsset" {
                if !matches!(value, OptValue::Bool(_)) {
                    return Err(invalid());
                }
                return Ok(());
            }
            return mt_option_check(option, &text).map_err(|_| invalid());
        }
        let takes_effect = TAKE_EFFECT
            .iter()
            .any(|(p, keys)| *p == extension && keys.contains(&option));
        if !takes_effect {
            return Err(if extension == "tex" {
                StrictParseError {
                    id: "OptionNoEffect",
                    message: format!("Option \"{option}\" has no effect when set in a formula"),
                    offset,
                }
            } else {
                StrictParseError {
                    id: "OptionNoEffect",
                    message: format!(
                        "Option \"{option}\" of package \"{extension}\" has no effect when set in a formula"
                    ),
                    offset,
                }
            });
        }
        if matches!(
            (extension, option),
            ("bbm", "bold")
                | ("bboldx", "bfbb" | "light")
                | ("dsfont", "sans")
                | ("physics", "italicdiff" | "arrowdel")
                | ("units", "loose" | "ugly")
        ) && !matches!(value, OptValue::Bool(_))
        {
            return Err(invalid());
        }
        if (extension, option) == ("tex", "tagSide") && !matches!(text.as_str(), "left" | "right") {
            return Err(invalid());
        }
        Ok(())
    }

    pub(crate) fn exec_mathtoolsset(
        &mut self,
        kv_raw: &str,
        offset: usize,
    ) -> Result<(), StrictParseError> {
        if !self.mathtools_bool("allow-mathtoolsset") {
            return Err(StrictParseError {
                id: "ForbiddenMathtoolsSet",
                message: "\\mathtoolsset is disabled".to_string(),
                offset,
            });
        }
        let pairs = crate::enclose_util::keyval(kv_raw).map_err(|e| StrictParseError {
            id: e.id,
            message: e.message,
            offset,
        })?;
        let mut set = Vec::with_capacity(pairs.len());
        for (key, value) in pairs {
            if matches!(
                key.as_str(),
                "pairedDelimiters" | "tagforms" | "allow-mathtoolsset"
            ) {
                return Err(StrictParseError {
                    id: "InvalidOption",
                    message: format!("Invalid option: {key}"),
                    offset,
                });
            }
            mt_option_check(&key, &value).map_err(|e| StrictParseError {
                id: "InvalidOption",
                message: e,
                offset,
            })?;
            let trimmed = value.trim().to_string();
            let opt_val = match trimmed.as_str() {
                "true" => OptValue::Bool(true),
                "false" => OptValue::Bool(false),
                _ => OptValue::from(trimmed),
            };
            set.push((key, opt_val));
        }
        let opts = self.ensure_options();
        if let Some(OptValue::Map(mt)) = opts.get_mut("mathtools") {
            let mt = Arc::make_mut(mt);
            for (key, val) in set {
                mt.insert(key.into(), val);
            }
        }
        Ok(())
    }

    // ========================================================================
    // 4. Typed Option & TagForm Accessors
    // ========================================================================

    pub(crate) fn current_tag_form(&self) -> TagFormSpec {
        let key = if self.active_tag_form.is_empty() {
            "default"
        } else {
            self.active_tag_form.as_str()
        };
        self.tag_forms
            .get(key)
            .or_else(|| self.tag_forms.get("default"))
            .cloned()
            .unwrap_or_else(default_tag_form_spec)
    }

    pub(crate) fn current_eqref_form(&self) -> TagFormSpec {
        self.tagformat_ref
            .clone()
            .unwrap_or_else(|| self.current_tag_form())
    }

    pub(crate) fn number_template(&self) -> Option<String> {
        self.tagformat_number.clone()
    }

    pub(crate) fn side_left(&self) -> Option<bool> {
        let Some(opts) = self.options.as_ref() else {
            return Some(self.default_side_left);
        };
        match opts.get("tagSide").and_then(OptValue::as_str) {
            Some("left") => Some(true),
            Some("right") => Some(false),
            _ => None,
        }
    }

    pub(crate) fn noerrors_enabled(&self) -> bool {
        self.is_pkg_active("noerrors")
    }

    pub(crate) fn noundefined_opts(&self) -> Option<(String, String, String)> {
        let nu_pos = self
            .active_specs
            .iter()
            .position(|(s, _)| s.name == "noundefined")?;
        if let Some(base_pos) = self.active_specs.iter().position(|(s, _)| s.name == "base")
            && nu_pos > base_pos
        {
            return None;
        }
        let Some(opts) = self.options.as_ref() else {
            return Some(("red".to_string(), String::new(), String::new()));
        };
        let get = |key: &str, fallback: &str| -> String {
            opts.get("noundefined")
                .and_then(OptValue::as_map)
                .and_then(|m| m.get(key))
                .and_then(OptValue::as_str)
                .unwrap_or(fallback)
                .to_string()
        };
        Some((get("color", "red"), get("background", ""), get("size", "")))
    }

    pub(crate) fn textmacros_active(&self) -> bool {
        !self.text_specs.is_empty() || self.is_pkg_active("textmacros")
    }

    pub(crate) fn centercolon(&self) -> bool {
        self.is_pkg_active("mathtools") && self.mathtools_bool("centercolon")
    }

    pub(crate) fn max_macros(&self) -> usize {
        let Some(opts) = self.options.as_ref() else {
            return 1000;
        };
        opts.get("maxMacros")
            .and_then(OptValue::as_num)
            .unwrap_or(1000.0)
            .max(0.0) as usize
    }

    pub(crate) fn max_buffer(&self) -> usize {
        let Some(opts) = self.options.as_ref() else {
            return 5 * 1024;
        };
        opts.get("maxBuffer")
            .and_then(OptValue::as_num)
            .unwrap_or(5.0 * 1024.0)
            .max(0.0) as usize
    }

    pub(crate) fn max_template_subs(&self) -> usize {
        let Some(opts) = self.options.as_ref() else {
            return 10000;
        };
        opts.get("maxTemplateSubtitutions")
            .and_then(OptValue::as_num)
            .unwrap_or(10000.0)
            .max(0.0) as usize
    }

    pub(crate) fn physics_opts(&self) -> (bool, bool) {
        let Some(opts) = self.options.as_ref() else {
            return (false, false);
        };
        let map = opts.get("physics").and_then(OptValue::as_map);
        let italicdiff = map
            .and_then(|m| m.get("italicdiff"))
            .is_some_and(OptValue::truthy);
        let arrowdel = map
            .and_then(|m| m.get("arrowdel"))
            .is_some_and(OptValue::truthy);
        (italicdiff, arrowdel)
    }

    pub(crate) fn units_opts(&self) -> (bool, bool) {
        let Some(opts) = self.options.as_ref() else {
            return (false, false);
        };
        let map = opts.get("units").and_then(OptValue::as_map);
        let loose = map
            .and_then(|m| m.get("loose"))
            .is_some_and(OptValue::truthy);
        let ugly = map
            .and_then(|m| m.get("ugly"))
            .is_some_and(OptValue::truthy);
        (loose, ugly)
    }

    pub(crate) fn bbm_bold(&self) -> bool {
        let Some(opts) = self.options.as_ref() else {
            return self.default_bbm_bold;
        };
        opts.get("bbm")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get("bold"))
            .is_some_and(OptValue::truthy)
    }

    pub(crate) fn set_bbm_bold(&mut self, bold: bool) {
        if let Some(opts) = self.options.as_mut() {
            if let Some(OptValue::Map(bbm)) = opts.get_mut("bbm") {
                Arc::make_mut(bbm).insert("bold".into(), OptValue::Bool(bold));
            } else {
                opts.insert(
                    "bbm".into(),
                    OptValue::from(crate::options::options! { "bold" => OptValue::Bool(bold) }),
                );
            }
        } else {
            self.default_bbm_bold = bold;
        }
    }

    pub(crate) fn bboldx_opts(&self) -> (bool, bool) {
        let Some(opts) = self.options.as_ref() else {
            return (false, false);
        };
        let map = opts.get("bboldx").and_then(OptValue::as_map);
        let bfbb = map
            .and_then(|m| m.get("bfbb"))
            .is_some_and(OptValue::truthy);
        let light = map
            .and_then(|m| m.get("light"))
            .is_some_and(OptValue::truthy);
        (bfbb, light)
    }

    pub(crate) fn dsfont_sans(&self) -> bool {
        let Some(opts) = self.options.as_ref() else {
            return false;
        };
        opts.get("dsfont")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get("sans"))
            .is_some_and(OptValue::truthy)
    }

    pub(crate) fn mathtools_str(&self, key: &str) -> &str {
        if let Some(s) = self
            .options
            .as_ref()
            .and_then(|o| o.get("mathtools"))
            .and_then(OptValue::as_map)
            .and_then(|m| m.get(key))
            .and_then(OptValue::as_str)
        {
            return s;
        }
        match key {
            "multlined-pos" | "smallmatrix-align" => "c",
            "shortvdotsadjustabove" | "shortvdotsadjustbelow" => ".2em",
            "centercolon-offset" => ".04em",
            "thincolon-dx" => "-.04em",
            "thincolon-dw" => "-.08em",
            _ => "",
        }
    }

    pub(crate) fn mathtools_bool(&self, key: &str) -> bool {
        if let Some(v) = self
            .options
            .as_ref()
            .and_then(|o| o.get("mathtools"))
            .and_then(OptValue::as_map)
            .and_then(|m| m.get(key))
        {
            return v.truthy();
        }
        key == "allow-mathtoolsset"
    }

    pub(crate) fn amscd_opts(&self) -> (String, String, String, String, bool) {
        let Some(opts) = self.options.as_ref() else {
            return (
                "5pt".to_string(),
                "5pt".to_string(),
                "2.5pc".to_string(),
                "1.75em".to_string(),
                false,
            );
        };
        let map = opts.get("amscd").and_then(OptValue::as_map);
        let get_str = |key: &str, fallback: &str| -> String {
            map.and_then(|m| m.get(key))
                .and_then(OptValue::as_str)
                .unwrap_or(fallback)
                .to_string()
        };
        let hide = map
            .and_then(|m| m.get("hideHorizontalLabels"))
            .is_some_and(OptValue::truthy);
        (
            get_str("colspace", "5pt"),
            get_str("rowspace", "5pt"),
            get_str("harrowsize", "2.5pc"),
            get_str("varrowsize", "1.75em"),
            hide,
        )
    }
}
