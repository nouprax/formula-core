//! The token maps of MathJax's `ams` package, generated from MathJax
//! 4.1.3 by `scripts/gen-tex-maps.mjs`; do not edit.

#![allow(clippy::all, unused_imports)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use crate::tex::map_handler::MapHandler;
use crate::tex::token::{Macro, Token};
use crate::tex::token_map::*;
use crate::tex::types::Arg;

/// `AMSsymbols-delimiter`.
pub(crate) static AMSSYMBOLS_DELIMITER: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("\\ulcorner", Some("⌜"), None),
            ("\\urcorner", Some("⌝"), None),
            ("\\llcorner", Some("⌞"), None),
            ("\\lrcorner", Some("⌟"), None),
        ])
    });

/// `AMSmath-delimiter`.
pub(crate) static AMSMATH_DELIMITER: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("\\lvert", Some("|"), Some(&[("texClass", Arg::Num(4.0))])),
        ("\\rvert", Some("|"), Some(&[("texClass", Arg::Num(5.0))])),
        ("\\lVert", Some("‖"), Some(&[("texClass", Arg::Num(4.0))])),
        ("\\rVert", Some("‖"), Some(&[("texClass", Arg::Num(5.0))])),
    ])
});

/// `AMSsymbols-mathchar0mi`.
pub(crate) static AMSSYMBOLS_MATHCHAR0MI: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("digamma", Some("ϝ"), None),
            ("varkappa", Some("ϰ"), None),
            (
                "varGamma",
                Some("Γ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varDelta",
                Some("Δ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varTheta",
                Some("Θ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varLambda",
                Some("Λ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varXi",
                Some("Ξ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varPi",
                Some("Π"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varSigma",
                Some("Σ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varUpsilon",
                Some("Υ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varPhi",
                Some("Φ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varPsi",
                Some("Ψ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            (
                "varOmega",
                Some("Ω"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
            ),
            ("beth", Some("ℶ"), None),
            ("gimel", Some("ℷ"), None),
            ("daleth", Some("ℸ"), None),
            (
                "backprime",
                Some("‵"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("hslash", Some("ℏ"), None),
            (
                "varnothing",
                Some("∅"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("blacktriangle", Some("▴"), None),
            (
                "triangledown",
                Some("▽"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("blacktriangledown", Some("▾"), None),
            ("square", Some("◻"), None),
            ("Box", Some("◻"), None),
            ("blacksquare", Some("◼"), None),
            ("lozenge", Some("◊"), None),
            ("Diamond", Some("◊"), None),
            ("blacklozenge", Some("⧫"), None),
            (
                "circledS",
                Some("Ⓢ"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
            ),
            ("bigstar", Some("★"), None),
            ("sphericalangle", Some("∢"), None),
            ("measuredangle", Some("∡"), None),
            ("nexists", Some("∄"), None),
            ("complement", Some("∁"), None),
            ("mho", Some("℧"), None),
            (
                "eth",
                Some("ð"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
            ),
            ("Finv", Some("Ⅎ"), None),
            ("diagup", Some("╱"), None),
            ("Game", Some("⅁"), None),
            ("diagdown", Some("╲"), None),
            (
                "Bbbk",
                Some("k"),
                Some(&[("mathvariant", Arg::Str(Cow::Borrowed("double-struck")))]),
            ),
            ("yen", Some("¥"), None),
            ("circledR", Some("®"), None),
            ("checkmark", Some("✓"), None),
            ("maltese", Some("✠"), None),
        ])
    });

/// `AMSsymbols-mathchar0mo`.
pub(crate) static AMSSYMBOLS_MATHCHAR0MO: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("dotplus", Some("∔"), None),
            ("ltimes", Some("⋉"), None),
            (
                "smallsetminus",
                Some("∖"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("rtimes", Some("⋊"), None),
            ("Cap", Some("⋒"), None),
            ("doublecap", Some("⋒"), None),
            ("leftthreetimes", Some("⋋"), None),
            ("Cup", Some("⋓"), None),
            ("doublecup", Some("⋓"), None),
            ("rightthreetimes", Some("⋌"), None),
            ("barwedge", Some("⊼"), None),
            ("curlywedge", Some("⋏"), None),
            ("veebar", Some("⊻"), None),
            ("curlyvee", Some("⋎"), None),
            ("doublebarwedge", Some("⩞"), None),
            ("boxminus", Some("⊟"), None),
            ("circleddash", Some("⊝"), None),
            ("boxtimes", Some("⊠"), None),
            ("circledast", Some("⊛"), None),
            ("boxdot", Some("⊡"), None),
            ("circledcirc", Some("⊚"), None),
            ("boxplus", Some("⊞"), None),
            (
                "centerdot",
                Some("⋅"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("divideontimes", Some("⋇"), None),
            ("intercal", Some("⊺"), None),
            ("leqq", Some("≦"), None),
            ("geqq", Some("≧"), None),
            ("leqslant", Some("⩽"), None),
            ("geqslant", Some("⩾"), None),
            ("eqslantless", Some("⪕"), None),
            ("eqslantgtr", Some("⪖"), None),
            ("lesssim", Some("≲"), None),
            ("gtrsim", Some("≳"), None),
            ("lessapprox", Some("⪅"), None),
            ("gtrapprox", Some("⪆"), None),
            ("approxeq", Some("≊"), None),
            ("lessdot", Some("⋖"), None),
            ("gtrdot", Some("⋗"), None),
            ("lll", Some("⋘"), None),
            ("llless", Some("⋘"), None),
            ("ggg", Some("⋙"), None),
            ("gggtr", Some("⋙"), None),
            ("lessgtr", Some("≶"), None),
            ("gtrless", Some("≷"), None),
            ("lesseqgtr", Some("⋚"), None),
            ("gtreqless", Some("⋛"), None),
            ("lesseqqgtr", Some("⪋"), None),
            ("gtreqqless", Some("⪌"), None),
            ("doteqdot", Some("≑"), None),
            ("Doteq", Some("≑"), None),
            ("eqcirc", Some("≖"), None),
            ("risingdotseq", Some("≓"), None),
            ("circeq", Some("≗"), None),
            ("fallingdotseq", Some("≒"), None),
            ("triangleq", Some("≜"), None),
            ("backsim", Some("∽"), None),
            (
                "thicksim",
                Some("∼"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("backsimeq", Some("⋍"), None),
            (
                "thickapprox",
                Some("≈"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("subseteqq", Some("⫅"), None),
            ("supseteqq", Some("⫆"), None),
            ("Subset", Some("⋐"), None),
            ("Supset", Some("⋑"), None),
            ("sqsubset", Some("⊏"), None),
            ("sqsupset", Some("⊐"), None),
            ("preccurlyeq", Some("≼"), None),
            ("succcurlyeq", Some("≽"), None),
            ("curlyeqprec", Some("⋞"), None),
            ("curlyeqsucc", Some("⋟"), None),
            ("precsim", Some("≾"), None),
            ("succsim", Some("≿"), None),
            ("precapprox", Some("⪷"), None),
            ("succapprox", Some("⪸"), None),
            ("vartriangleleft", Some("⊲"), None),
            ("lhd", Some("⊲"), None),
            ("vartriangleright", Some("⊳"), None),
            ("rhd", Some("⊳"), None),
            ("trianglelefteq", Some("⊴"), None),
            ("unlhd", Some("⊴"), None),
            ("trianglerighteq", Some("⊵"), None),
            ("unrhd", Some("⊵"), None),
            ("vDash", Some("⊨"), None),
            ("Vdash", Some("⊩"), None),
            ("Vvdash", Some("⊪"), None),
            (
                "smallsmile",
                Some("⌣"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "shortmid",
                Some("∣"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "smallfrown",
                Some("⌢"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "shortparallel",
                Some("∥"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("bumpeq", Some("≏"), None),
            ("between", Some("≬"), None),
            ("Bumpeq", Some("≎"), None),
            ("pitchfork", Some("⋔"), None),
            (
                "varpropto",
                Some("∝"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("backepsilon", Some("∍"), None),
            ("blacktriangleleft", Some("◂"), None),
            ("blacktriangleright", Some("▸"), None),
            ("therefore", Some("∴"), None),
            ("because", Some("∵"), None),
            ("eqsim", Some("≂"), None),
            (
                "vartriangle",
                Some("△"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("Join", Some("⋈"), None),
            ("nless", Some("≮"), None),
            ("ngtr", Some("≯"), None),
            ("nleq", Some("≰"), None),
            ("ngeq", Some("≱"), None),
            (
                "nleqslant",
                Some("⪇"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "ngeqslant",
                Some("⪈"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "nleqq",
                Some("≰"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "ngeqq",
                Some("≱"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("lneq", Some("⪇"), None),
            ("gneq", Some("⪈"), None),
            ("lneqq", Some("≨"), None),
            ("gneqq", Some("≩"), None),
            (
                "lvertneqq",
                Some("≨"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "gvertneqq",
                Some("≩"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("lnsim", Some("⋦"), None),
            ("gnsim", Some("⋧"), None),
            ("lnapprox", Some("⪉"), None),
            ("gnapprox", Some("⪊"), None),
            ("nprec", Some("⊀"), None),
            ("nsucc", Some("⊁"), None),
            (
                "npreceq",
                Some("⋠"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "nsucceq",
                Some("⋡"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("precneqq", Some("⪵"), None),
            ("succneqq", Some("⪶"), None),
            ("precnsim", Some("⋨"), None),
            ("succnsim", Some("⋩"), None),
            ("precnapprox", Some("⪹"), None),
            ("succnapprox", Some("⪺"), None),
            ("nsim", Some("≁"), None),
            ("ncong", Some("≇"), None),
            (
                "nshortmid",
                Some("∤"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "nshortparallel",
                Some("∦"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("nmid", Some("∤"), None),
            ("nparallel", Some("∦"), None),
            ("nvdash", Some("⊬"), None),
            ("nvDash", Some("⊭"), None),
            ("nVdash", Some("⊮"), None),
            ("nVDash", Some("⊯"), None),
            ("ntriangleleft", Some("⋪"), None),
            ("ntriangleright", Some("⋫"), None),
            ("ntrianglelefteq", Some("⋬"), None),
            ("ntrianglerighteq", Some("⋭"), None),
            ("nsubseteq", Some("⊈"), None),
            ("nsupseteq", Some("⊉"), None),
            (
                "nsubseteqq",
                Some("⊈"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "nsupseteqq",
                Some("⊉"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("subsetneq", Some("⊊"), None),
            ("supsetneq", Some("⊋"), None),
            (
                "varsubsetneq",
                Some("⊊"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "varsupsetneq",
                Some("⊋"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("subsetneqq", Some("⫋"), None),
            ("supsetneqq", Some("⫌"), None),
            (
                "varsubsetneqq",
                Some("⫋"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            (
                "varsupsetneqq",
                Some("⫌"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("leftleftarrows", Some("⇇"), None),
            ("rightrightarrows", Some("⇉"), None),
            ("leftrightarrows", Some("⇆"), None),
            ("rightleftarrows", Some("⇄"), None),
            ("Lleftarrow", Some("⇚"), None),
            ("Rrightarrow", Some("⇛"), None),
            ("twoheadleftarrow", Some("↞"), None),
            ("twoheadrightarrow", Some("↠"), None),
            ("leftarrowtail", Some("↢"), None),
            ("rightarrowtail", Some("↣"), None),
            ("looparrowleft", Some("↫"), None),
            ("looparrowright", Some("↬"), None),
            ("leftrightharpoons", Some("⇋"), None),
            (
                "rightleftharpoons",
                Some("⇌"),
                Some(&[("variantForm", Arg::Bool(true))]),
            ),
            ("curvearrowleft", Some("↶"), None),
            ("curvearrowright", Some("↷"), None),
            ("circlearrowleft", Some("↺"), None),
            ("circlearrowright", Some("↻"), None),
            ("Lsh", Some("↰"), None),
            ("Rsh", Some("↱"), None),
            ("upuparrows", Some("⇈"), None),
            ("downdownarrows", Some("⇊"), None),
            ("upharpoonleft", Some("↿"), None),
            ("upharpoonright", Some("↾"), None),
            ("downharpoonleft", Some("⇃"), None),
            ("restriction", Some("↾"), None),
            ("multimap", Some("⊸"), None),
            ("downharpoonright", Some("⇂"), None),
            ("leftrightsquigarrow", Some("↭"), None),
            ("rightsquigarrow", Some("⇝"), None),
            ("leadsto", Some("⇝"), None),
            ("dashrightarrow", Some("⇢"), None),
            ("dashleftarrow", Some("⇠"), None),
            ("nleftarrow", Some("↚"), None),
            ("nrightarrow", Some("↛"), None),
            ("nLeftarrow", Some("⇍"), None),
            ("nRightarrow", Some("⇏"), None),
            ("nleftrightarrow", Some("↮"), None),
            ("nLeftrightarrow", Some("⇎"), None),
        ])
    });

/// `AMSsymbols-macros`.
pub(crate) static AMSSYMBOLS_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "implies",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\;\\Longrightarrow\\;"))],
        ),
        (
            "impliedby",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\;\\Longleftarrow\\;"))],
        ),
    ])
});

/// `AMSmath-mathchar0mo`.
pub(crate) static AMSMATH_MATHCHAR0MO: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| char_map(&[("iiiint", Some("⨌"), Some(&[("texClass", Arg::Num(1.0))]))]));

/// `AMSmath-macros`.
pub(crate) static AMSMATH_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "mathring",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("02DA"))],
        ),
        ("nobreakspace", crate::tex::base::methods::tilde as _, &[]),
        (
            "negmedspace",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(-0.2222222222222222)],
        ),
        (
            "negthickspace",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(-0.2777777777777778)],
        ),
        (
            "idotsint",
            crate::tex::ams::methods::multi_integral as _,
            &[Arg::Str(Cow::Borrowed("\\int\\cdots\\int"))],
        ),
        (
            "dddot",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("20DB"))],
        ),
        (
            "ddddot",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("20DC"))],
        ),
        ("sideset", crate::tex::ams::methods::side_set as _, &[]),
        (
            "boxed",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\fbox{$\\displaystyle{#1}$}")),
                Arg::Num(1.0),
            ],
        ),
        ("tag", crate::tex::ams::methods::handle_tag as _, &[]),
        ("notag", crate::tex::base::methods::handle_no_tag as _, &[]),
        (
            "eqref",
            crate::tex::base::methods::handle_ref as _,
            &[Arg::Bool(true)],
        ),
        (
            "substack",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\begin{subarray}{c}#1\\end{subarray}")),
                Arg::Num(1.0),
            ],
        ),
        (
            "injlim",
            crate::tex::base::methods::named_op as _,
            &[Arg::Str(Cow::Borrowed("inj&thinsp;lim"))],
        ),
        (
            "projlim",
            crate::tex::base::methods::named_op as _,
            &[Arg::Str(Cow::Borrowed("proj&thinsp;lim"))],
        ),
        (
            "varliminf",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed(
                "\\mathop{\\underline{\\mmlToken{mi}{lim}}}",
            ))],
        ),
        (
            "varlimsup",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed(
                "\\mathop{\\overline{\\mmlToken{mi}{lim}}}",
            ))],
        ),
        (
            "varinjlim",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed(
                "\\mathop{\\underrightarrow{\\mmlToken{mi}{lim}}}",
            ))],
        ),
        (
            "varprojlim",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed(
                "\\mathop{\\underleftarrow{\\mmlToken{mi}{lim}}}",
            ))],
        ),
        (
            "DeclareMathOperator",
            crate::tex::ams::methods::handle_declare_op as _,
            &[],
        ),
        (
            "operatorname",
            crate::tex::ams::methods::handle_operator_name as _,
            &[],
        ),
        ("genfrac", crate::tex::ams::methods::genfrac as _, &[]),
        (
            "frac",
            crate::tex::ams::methods::genfrac as _,
            &[
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("")),
            ],
        ),
        (
            "tfrac",
            crate::tex::ams::methods::genfrac as _,
            &[
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("1")),
            ],
        ),
        (
            "dfrac",
            crate::tex::ams::methods::genfrac as _,
            &[
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("0")),
            ],
        ),
        (
            "binom",
            crate::tex::ams::methods::genfrac as _,
            &[
                Arg::Str(Cow::Borrowed("(")),
                Arg::Str(Cow::Borrowed(")")),
                Arg::Str(Cow::Borrowed("0")),
                Arg::Str(Cow::Borrowed("")),
            ],
        ),
        (
            "tbinom",
            crate::tex::ams::methods::genfrac as _,
            &[
                Arg::Str(Cow::Borrowed("(")),
                Arg::Str(Cow::Borrowed(")")),
                Arg::Str(Cow::Borrowed("0")),
                Arg::Str(Cow::Borrowed("1")),
            ],
        ),
        (
            "dbinom",
            crate::tex::ams::methods::genfrac as _,
            &[
                Arg::Str(Cow::Borrowed("(")),
                Arg::Str(Cow::Borrowed(")")),
                Arg::Str(Cow::Borrowed("0")),
                Arg::Str(Cow::Borrowed("0")),
            ],
        ),
        ("cfrac", crate::tex::ams::methods::c_frac as _, &[]),
        (
            "shoveleft",
            crate::tex::ams::methods::handle_shove as _,
            &[Arg::Str(Cow::Borrowed("left"))],
        ),
        (
            "shoveright",
            crate::tex::ams::methods::handle_shove as _,
            &[Arg::Str(Cow::Borrowed("right"))],
        ),
        (
            "xrightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8594.0), Arg::Num(5.0), Arg::Num(10.0)],
        ),
        (
            "xleftarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8592.0), Arg::Num(10.0), Arg::Num(5.0)],
        ),
    ])
});

/// `AMSmath-environment`.
pub(crate) static AMSMATH_ENVIRONMENT: LazyLock<HashMap<&'static str, EnvMacro>> =
    LazyLock::new(|| {
        macro_map(&[
            (
                "equation*",
                crate::tex::base::methods::equation as _,
                &[Arg::Null, Arg::Bool(false)],
            ),
            (
                "eqnarray*",
                crate::tex::base::methods::eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Bool(false),
                    Arg::Bool(true),
                    Arg::Str(Cow::Borrowed("rcl")),
                    Arg::Str(Cow::Borrowed("bmt")),
                    Arg::Str(Cow::Borrowed("0em 0.278em")),
                    Arg::Str(Cow::Borrowed(".5em")),
                ],
            ),
            (
                "align",
                crate::tex::base::methods::eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Bool(true),
                    Arg::Bool(true),
                    Arg::Str(Cow::Borrowed("rl")),
                    Arg::Str(Cow::Borrowed("bt")),
                    Arg::Str(Cow::Borrowed("0em 2em")),
                ],
            ),
            (
                "align*",
                crate::tex::base::methods::eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Bool(false),
                    Arg::Bool(true),
                    Arg::Str(Cow::Borrowed("rl")),
                    Arg::Str(Cow::Borrowed("bt")),
                    Arg::Str(Cow::Borrowed("0em 2em")),
                ],
            ),
            (
                "multline",
                crate::tex::ams::methods::multline as _,
                &[Arg::Null, Arg::Bool(true)],
            ),
            (
                "multline*",
                crate::tex::ams::methods::multline as _,
                &[Arg::Null, Arg::Bool(false)],
            ),
            (
                "split",
                crate::tex::base::methods::eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Bool(false),
                    Arg::Bool(false),
                    Arg::Str(Cow::Borrowed("rl")),
                    Arg::Str(Cow::Borrowed("bt")),
                    Arg::Str(Cow::Borrowed("0em")),
                ],
            ),
            (
                "gather",
                crate::tex::base::methods::eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Bool(true),
                    Arg::Bool(true),
                    Arg::Str(Cow::Borrowed("c")),
                    Arg::Str(Cow::Borrowed("m")),
                ],
            ),
            (
                "gather*",
                crate::tex::base::methods::eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Bool(false),
                    Arg::Bool(true),
                    Arg::Str(Cow::Borrowed("c")),
                    Arg::Str(Cow::Borrowed("m")),
                ],
            ),
            (
                "alignat",
                crate::tex::ams::methods::align_at as _,
                &[Arg::Null, Arg::Bool(true), Arg::Bool(true)],
            ),
            (
                "alignat*",
                crate::tex::ams::methods::align_at as _,
                &[Arg::Null, Arg::Bool(false), Arg::Bool(true)],
            ),
            (
                "alignedat",
                crate::tex::ams::methods::align_at as _,
                &[Arg::Null, Arg::Bool(false), Arg::Bool(false)],
            ),
            (
                "aligned",
                crate::tex::ams::methods::ams_eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("rl")),
                    Arg::Str(Cow::Borrowed("bt")),
                    Arg::Str(Cow::Borrowed("0em 2em")),
                    Arg::Str(Cow::Borrowed(".5em")),
                    Arg::Str(Cow::Borrowed("D")),
                ],
            ),
            (
                "gathered",
                crate::tex::ams::methods::ams_eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("c")),
                    Arg::Str(Cow::Borrowed("m")),
                    Arg::Null,
                    Arg::Str(Cow::Borrowed(".5em")),
                    Arg::Str(Cow::Borrowed("D")),
                ],
            ),
            (
                "xalignat",
                crate::tex::ams::methods::xalign_at as _,
                &[Arg::Null, Arg::Bool(true), Arg::Bool(true)],
            ),
            (
                "xalignat*",
                crate::tex::ams::methods::xalign_at as _,
                &[Arg::Null, Arg::Bool(false), Arg::Bool(true)],
            ),
            (
                "xxalignat",
                crate::tex::ams::methods::xalign_at as _,
                &[Arg::Null, Arg::Bool(false), Arg::Bool(false)],
            ),
            (
                "flalign",
                crate::tex::ams::methods::flalign_array as _,
                &[
                    Arg::Null,
                    Arg::Bool(true),
                    Arg::Bool(false),
                    Arg::Bool(true),
                    Arg::Str(Cow::Borrowed("rlc")),
                    Arg::Str(Cow::Borrowed("btm")),
                    Arg::Str(Cow::Borrowed("auto auto fit")),
                ],
            ),
            (
                "flalign*",
                crate::tex::ams::methods::flalign_array as _,
                &[
                    Arg::Null,
                    Arg::Bool(false),
                    Arg::Bool(false),
                    Arg::Bool(true),
                    Arg::Str(Cow::Borrowed("rlc")),
                    Arg::Str(Cow::Borrowed("btm")),
                    Arg::Str(Cow::Borrowed("auto auto fit")),
                ],
            ),
            (
                "subarray",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("0em")),
                    Arg::Str(Cow::Borrowed("0.1em")),
                    Arg::Str(Cow::Borrowed("S")),
                    Arg::Bool(true),
                ],
            ),
            (
                "smallmatrix",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("c")),
                    Arg::Str(Cow::Borrowed("0.333em")),
                    Arg::Str(Cow::Borrowed(".2em")),
                    Arg::Str(Cow::Borrowed("S")),
                    Arg::Bool(true),
                ],
            ),
            (
                "matrix",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "pmatrix",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed(")")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "bmatrix",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("[")),
                    Arg::Str(Cow::Borrowed("]")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "Bmatrix",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("\\}")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "vmatrix",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\vert")),
                    Arg::Str(Cow::Borrowed("\\vert")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "Vmatrix",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\Vert")),
                    Arg::Str(Cow::Borrowed("\\Vert")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "cases",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed(".")),
                    Arg::Str(Cow::Borrowed("ll")),
                    Arg::Null,
                    Arg::Str(Cow::Borrowed(".2em")),
                    Arg::Str(Cow::Borrowed("T")),
                ],
            ),
        ])
    });

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(RegExpMap::new(
        "AMSmath-operatorLetter",
        crate::tex::ams::methods::operator_letter,
        |t| t.contains(['-', '*']),
    )));
    r.register(Rc::new(DelimiterMap(CharacterMap::new(
        "AMSsymbols-delimiter",
        Some(crate::tex::parse_methods::delimiter),
        Some(&*AMSSYMBOLS_DELIMITER),
    ))));
    r.register(Rc::new(DelimiterMap(CharacterMap::new(
        "AMSmath-delimiter",
        Some(crate::tex::parse_methods::delimiter),
        Some(&*AMSMATH_DELIMITER),
    ))));
    r.register(Rc::new(CharacterMap::new(
        "AMSsymbols-mathchar0mi",
        Some(crate::tex::parse_methods::mathchar0mi),
        Some(&*AMSSYMBOLS_MATHCHAR0MI),
    )));
    r.register(Rc::new(CharacterMap::new(
        "AMSsymbols-mathchar0mo",
        Some(crate::tex::parse_methods::mathchar0mo),
        Some(&*AMSSYMBOLS_MATHCHAR0MO),
    )));
    r.register(Rc::new(CommandMap::new(
        "AMSsymbols-macros",
        Some(&*AMSSYMBOLS_MACROS),
    )));
    r.register(Rc::new(CharacterMap::new(
        "AMSmath-mathchar0mo",
        Some(crate::tex::parse_methods::mathchar0mo),
        Some(&*AMSMATH_MATHCHAR0MO),
    )));
    r.register(Rc::new(CommandMap::new(
        "AMSmath-macros",
        Some(&*AMSMATH_MACROS),
    )));
    r.register(Rc::new(EnvironmentMap::new(
        "AMSmath-environment",
        crate::tex::parse_methods::environment,
        Some(&*AMSMATH_ENVIRONMENT),
    )));
}
