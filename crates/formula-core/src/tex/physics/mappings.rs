//! The token maps of MathJax's `physics` package, generated from MathJax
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

/// `Physics-characters`.
pub(crate) static PHYSICS_CHARACTERS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| {
        macro_map(&[
            (
                "|",
                crate::tex::physics::methods::auto_close as _,
                &[Arg::Num(0.0)],
            ),
            (")", crate::tex::physics::methods::auto_close as _, &[]),
            ("]", crate::tex::physics::methods::auto_close as _, &[]),
        ])
    });

/// `Physics-automatic-bracing-macros`.
pub(crate) static PHYSICS_AUTOMATIC_BRACING_MACROS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| {
        macro_map(&[
            ("quantity", crate::tex::physics::methods::quantity as _, &[]),
            ("qty", crate::tex::physics::methods::quantity as _, &[]),
            (
                "pqty",
                crate::tex::physics::methods::quantity as _,
                &[
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed(")")),
                    Arg::Bool(true),
                ],
            ),
            (
                "bqty",
                crate::tex::physics::methods::quantity as _,
                &[
                    Arg::Str(Cow::Borrowed("[")),
                    Arg::Str(Cow::Borrowed("]")),
                    Arg::Bool(true),
                ],
            ),
            (
                "vqty",
                crate::tex::physics::methods::quantity as _,
                &[
                    Arg::Str(Cow::Borrowed("|")),
                    Arg::Str(Cow::Borrowed("|")),
                    Arg::Bool(true),
                ],
            ),
            (
                "Bqty",
                crate::tex::physics::methods::quantity as _,
                &[
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("\\}")),
                    Arg::Bool(true),
                ],
            ),
            (
                "absolutevalue",
                crate::tex::physics::methods::quantity as _,
                &[
                    Arg::Str(Cow::Borrowed("|")),
                    Arg::Str(Cow::Borrowed("|")),
                    Arg::Bool(true),
                ],
            ),
            (
                "abs",
                crate::tex::physics::methods::quantity as _,
                &[
                    Arg::Str(Cow::Borrowed("|")),
                    Arg::Str(Cow::Borrowed("|")),
                    Arg::Bool(true),
                ],
            ),
            (
                "norm",
                crate::tex::physics::methods::quantity as _,
                &[
                    Arg::Str(Cow::Borrowed("\\|")),
                    Arg::Str(Cow::Borrowed("\\|")),
                    Arg::Bool(true),
                ],
            ),
            ("evaluated", crate::tex::physics::methods::eval as _, &[]),
            ("eval", crate::tex::physics::methods::eval as _, &[]),
            (
                "order",
                crate::tex::physics::methods::quantity as _,
                &[
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed(")")),
                    Arg::Bool(true),
                    Arg::Str(Cow::Borrowed("O")),
                    Arg::Str(Cow::Borrowed("-tex-calligraphic")),
                ],
            ),
            (
                "commutator",
                crate::tex::physics::methods::commutator as _,
                &[],
            ),
            ("comm", crate::tex::physics::methods::commutator as _, &[]),
            (
                "anticommutator",
                crate::tex::physics::methods::commutator as _,
                &[
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("\\}")),
                ],
            ),
            (
                "acomm",
                crate::tex::physics::methods::commutator as _,
                &[
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("\\}")),
                ],
            ),
            (
                "poissonbracket",
                crate::tex::physics::methods::commutator as _,
                &[
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("\\}")),
                ],
            ),
            (
                "pb",
                crate::tex::physics::methods::commutator as _,
                &[
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("\\}")),
                ],
            ),
        ])
    });

/// `Physics-vector-macros`.
pub(crate) static PHYSICS_VECTOR_MACROS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| {
        macro_map(&[
            ("vnabla", crate::tex::physics::methods::vnabla as _, &[]),
            (
                "vectorbold",
                crate::tex::physics::methods::vector_bold as _,
                &[],
            ),
            ("vb", crate::tex::physics::methods::vector_bold as _, &[]),
            (
                "vectorarrow",
                crate::tex::physics::methods::star_macro as _,
                &[
                    Arg::Num(1.0),
                    Arg::Str(Cow::Borrowed("\\vec{\\vb")),
                    Arg::Str(Cow::Borrowed("{#1}}")),
                ],
            ),
            (
                "va",
                crate::tex::physics::methods::star_macro as _,
                &[
                    Arg::Num(1.0),
                    Arg::Str(Cow::Borrowed("\\vec{\\vb")),
                    Arg::Str(Cow::Borrowed("{#1}}")),
                ],
            ),
            (
                "vectorunit",
                crate::tex::physics::methods::star_macro as _,
                &[
                    Arg::Num(1.0),
                    Arg::Str(Cow::Borrowed("\\hat{\\vb")),
                    Arg::Str(Cow::Borrowed("{#1}}")),
                ],
            ),
            (
                "vu",
                crate::tex::physics::methods::star_macro as _,
                &[
                    Arg::Num(1.0),
                    Arg::Str(Cow::Borrowed("\\hat{\\vb")),
                    Arg::Str(Cow::Borrowed("{#1}}")),
                ],
            ),
            (
                "gradient",
                crate::tex::physics::methods::operator_application as _,
                &[
                    Arg::Str(Cow::Borrowed("\\vnabla")),
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed("[")),
                ],
            ),
            (
                "grad",
                crate::tex::physics::methods::operator_application as _,
                &[
                    Arg::Str(Cow::Borrowed("\\vnabla")),
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed("[")),
                ],
            ),
            (
                "divergence",
                crate::tex::physics::methods::vector_operator as _,
                &[
                    Arg::Str(Cow::Borrowed("\\vnabla\\vdot")),
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed("[")),
                ],
            ),
            (
                "div",
                crate::tex::physics::methods::vector_operator as _,
                &[
                    Arg::Str(Cow::Borrowed("\\vnabla\\vdot")),
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed("[")),
                ],
            ),
            (
                "curl",
                crate::tex::physics::methods::vector_operator as _,
                &[
                    Arg::Str(Cow::Borrowed("\\vnabla\\crossproduct")),
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed("[")),
                ],
            ),
            (
                "laplacian",
                crate::tex::physics::methods::operator_application as _,
                &[
                    Arg::Str(Cow::Borrowed("\\nabla^2")),
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed("[")),
                ],
            ),
        ])
    });

/// `Physics-vector-mo`.
pub(crate) static PHYSICS_VECTOR_MO: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        (
            "dotproduct",
            Some("⋅"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("bold")))]),
        ),
        (
            "vdot",
            Some("⋅"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("bold")))]),
        ),
        ("crossproduct", Some("×"), None),
        ("cross", Some("×"), None),
        ("cp", Some("×"), None),
        (
            "gradientnabla",
            Some("∇"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("bold")))]),
        ),
        ("divsymbol", Some("÷"), None),
        ("divisionsymbol", Some("÷"), None),
    ])
});

/// `Physics-vector-mi`.
pub(crate) static PHYSICS_VECTOR_MI: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        (
            "real",
            Some("ℜ"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "imaginary",
            Some("ℑ"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
    ])
});

/// `Physics-derivative-macros`.
pub(crate) static PHYSICS_DERIVATIVE_MACROS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| {
        macro_map(&[
            ("diffd", crate::tex::physics::methods::diff_d as _, &[]),
            (
                "flatfrac",
                crate::tex::base::methods::r#macro as _,
                &[
                    Arg::Str(Cow::Borrowed("\\left.#1\\middle/#2\\right.")),
                    Arg::Num(2.0),
                ],
            ),
            (
                "differential",
                crate::tex::physics::methods::differential as _,
                &[Arg::Str(Cow::Borrowed("\\diffd"))],
            ),
            (
                "dd",
                crate::tex::physics::methods::differential as _,
                &[Arg::Str(Cow::Borrowed("\\diffd"))],
            ),
            (
                "variation",
                crate::tex::physics::methods::differential as _,
                &[Arg::Str(Cow::Borrowed("\\delta"))],
            ),
            (
                "var",
                crate::tex::physics::methods::differential as _,
                &[Arg::Str(Cow::Borrowed("\\delta"))],
            ),
            (
                "derivative",
                crate::tex::physics::methods::derivative as _,
                &[Arg::Num(2.0), Arg::Str(Cow::Borrowed("\\diffd"))],
            ),
            (
                "dv",
                crate::tex::physics::methods::derivative as _,
                &[Arg::Num(2.0), Arg::Str(Cow::Borrowed("\\diffd"))],
            ),
            (
                "partialderivative",
                crate::tex::physics::methods::derivative as _,
                &[Arg::Num(3.0), Arg::Str(Cow::Borrowed("\\partial"))],
            ),
            (
                "pderivative",
                crate::tex::physics::methods::derivative as _,
                &[Arg::Num(3.0), Arg::Str(Cow::Borrowed("\\partial"))],
            ),
            (
                "pdv",
                crate::tex::physics::methods::derivative as _,
                &[Arg::Num(3.0), Arg::Str(Cow::Borrowed("\\partial"))],
            ),
            (
                "functionalderivative",
                crate::tex::physics::methods::derivative as _,
                &[Arg::Num(2.0), Arg::Str(Cow::Borrowed("\\delta"))],
            ),
            (
                "fderivative",
                crate::tex::physics::methods::derivative as _,
                &[Arg::Num(2.0), Arg::Str(Cow::Borrowed("\\delta"))],
            ),
            (
                "fdv",
                crate::tex::physics::methods::derivative as _,
                &[Arg::Num(2.0), Arg::Str(Cow::Borrowed("\\delta"))],
            ),
        ])
    });

/// `Physics-expressions-macros`.
pub(crate) static PHYSICS_EXPRESSIONS_MACROS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| {
        macro_map(&[
            ("sin", crate::tex::physics::methods::expression as _, &[]),
            ("sinh", crate::tex::physics::methods::expression as _, &[]),
            ("arcsin", crate::tex::physics::methods::expression as _, &[]),
            ("asin", crate::tex::physics::methods::expression as _, &[]),
            ("cos", crate::tex::physics::methods::expression as _, &[]),
            ("cosh", crate::tex::physics::methods::expression as _, &[]),
            ("arccos", crate::tex::physics::methods::expression as _, &[]),
            ("acos", crate::tex::physics::methods::expression as _, &[]),
            ("tan", crate::tex::physics::methods::expression as _, &[]),
            ("tanh", crate::tex::physics::methods::expression as _, &[]),
            ("arctan", crate::tex::physics::methods::expression as _, &[]),
            ("atan", crate::tex::physics::methods::expression as _, &[]),
            ("csc", crate::tex::physics::methods::expression as _, &[]),
            ("csch", crate::tex::physics::methods::expression as _, &[]),
            ("arccsc", crate::tex::physics::methods::expression as _, &[]),
            ("acsc", crate::tex::physics::methods::expression as _, &[]),
            ("sec", crate::tex::physics::methods::expression as _, &[]),
            ("sech", crate::tex::physics::methods::expression as _, &[]),
            ("arcsec", crate::tex::physics::methods::expression as _, &[]),
            ("asec", crate::tex::physics::methods::expression as _, &[]),
            ("cot", crate::tex::physics::methods::expression as _, &[]),
            ("coth", crate::tex::physics::methods::expression as _, &[]),
            ("arccot", crate::tex::physics::methods::expression as _, &[]),
            ("acot", crate::tex::physics::methods::expression as _, &[]),
            (
                "exp",
                crate::tex::physics::methods::expression as _,
                &[Arg::Bool(false)],
            ),
            ("log", crate::tex::physics::methods::expression as _, &[]),
            ("ln", crate::tex::physics::methods::expression as _, &[]),
            (
                "det",
                crate::tex::physics::methods::expression as _,
                &[Arg::Bool(false)],
            ),
            (
                "Pr",
                crate::tex::physics::methods::expression as _,
                &[Arg::Bool(false)],
            ),
            (
                "tr",
                crate::tex::physics::methods::expression as _,
                &[Arg::Bool(false)],
            ),
            (
                "trace",
                crate::tex::physics::methods::expression as _,
                &[Arg::Bool(false), Arg::Str(Cow::Borrowed("tr"))],
            ),
            (
                "Tr",
                crate::tex::physics::methods::expression as _,
                &[Arg::Bool(false)],
            ),
            (
                "Trace",
                crate::tex::physics::methods::expression as _,
                &[Arg::Bool(false), Arg::Str(Cow::Borrowed("Tr"))],
            ),
            ("rank", crate::tex::base::methods::named_fn as _, &[]),
            (
                "erf",
                crate::tex::physics::methods::expression as _,
                &[Arg::Bool(false)],
            ),
            (
                "Residue",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\mathrm{Res}"))],
            ),
            (
                "Res",
                crate::tex::physics::methods::operator_application as _,
                &[
                    Arg::Str(Cow::Borrowed("\\Residue")),
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed("[")),
                    Arg::Str(Cow::Borrowed("{")),
                ],
            ),
            (
                "principalvalue",
                crate::tex::physics::methods::operator_application as _,
                &[Arg::Str(Cow::Borrowed("{\\cal P}"))],
            ),
            (
                "pv",
                crate::tex::physics::methods::operator_application as _,
                &[Arg::Str(Cow::Borrowed("{\\cal P}"))],
            ),
            (
                "PV",
                crate::tex::physics::methods::operator_application as _,
                &[Arg::Str(Cow::Borrowed("{\\rm P.V.}"))],
            ),
            (
                "Re",
                crate::tex::physics::methods::operator_application as _,
                &[
                    Arg::Str(Cow::Borrowed("\\mathrm{Re}")),
                    Arg::Str(Cow::Borrowed("{")),
                ],
            ),
            (
                "Im",
                crate::tex::physics::methods::operator_application as _,
                &[
                    Arg::Str(Cow::Borrowed("\\mathrm{Im}")),
                    Arg::Str(Cow::Borrowed("{")),
                ],
            ),
            (
                "sine",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("sin"))],
            ),
            (
                "hypsine",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("sinh"))],
            ),
            (
                "arcsine",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("arcsin"))],
            ),
            (
                "asine",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("asin"))],
            ),
            (
                "cosine",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("cos"))],
            ),
            (
                "hypcosine",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("cosh"))],
            ),
            (
                "arccosine",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("arccos"))],
            ),
            (
                "acosine",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("acos"))],
            ),
            (
                "tangent",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("tan"))],
            ),
            (
                "hyptangent",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("tanh"))],
            ),
            (
                "arctangent",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("arctan"))],
            ),
            (
                "atangent",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("atan"))],
            ),
            (
                "cosecant",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("csc"))],
            ),
            (
                "hypcosecant",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("csch"))],
            ),
            (
                "arccosecant",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("arccsc"))],
            ),
            (
                "acosecant",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("acsc"))],
            ),
            (
                "secant",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("sec"))],
            ),
            (
                "hypsecant",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("sech"))],
            ),
            (
                "arcsecant",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("arcsec"))],
            ),
            (
                "asecant",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("asec"))],
            ),
            (
                "cotangent",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("cot"))],
            ),
            (
                "hypcotangent",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("coth"))],
            ),
            (
                "arccotangent",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("arccot"))],
            ),
            (
                "acotangent",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("acot"))],
            ),
            (
                "exponential",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("exp"))],
            ),
            (
                "logarithm",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("log"))],
            ),
            (
                "naturallogarithm",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("ln"))],
            ),
            (
                "determinant",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("det"))],
            ),
            (
                "Probability",
                crate::tex::base::methods::named_fn as _,
                &[Arg::Str(Cow::Borrowed("Pr"))],
            ),
        ])
    });

/// `Physics-quick-quad-macros`.
pub(crate) static PHYSICS_QUICK_QUAD_MACROS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| {
        macro_map(&[
            ("qqtext", crate::tex::physics::methods::qqtext as _, &[]),
            ("qq", crate::tex::physics::methods::qqtext as _, &[]),
            (
                "qcomma",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\qqtext*{,}"))],
            ),
            (
                "qc",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\qqtext*{,}"))],
            ),
            (
                "qcc",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("c.c."))],
            ),
            (
                "qif",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("if"))],
            ),
            (
                "qthen",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("then"))],
            ),
            (
                "qelse",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("else"))],
            ),
            (
                "qotherwise",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("otherwise"))],
            ),
            (
                "qunless",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("unless"))],
            ),
            (
                "qgiven",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("given"))],
            ),
            (
                "qusing",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("using"))],
            ),
            (
                "qassume",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("assume"))],
            ),
            (
                "qsince",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("since"))],
            ),
            (
                "qlet",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("let"))],
            ),
            (
                "qfor",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("for"))],
            ),
            (
                "qall",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("all"))],
            ),
            (
                "qeven",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("even"))],
            ),
            (
                "qodd",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("odd"))],
            ),
            (
                "qinteger",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("integer"))],
            ),
            (
                "qand",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("and"))],
            ),
            (
                "qor",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("or"))],
            ),
            (
                "qas",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("as"))],
            ),
            (
                "qin",
                crate::tex::physics::methods::qqtext as _,
                &[Arg::Str(Cow::Borrowed("in"))],
            ),
        ])
    });

/// `Physics-bra-ket-macros`.
pub(crate) static PHYSICS_BRA_KET_MACROS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| {
        macro_map(&[
            ("bra", crate::tex::physics::methods::bra as _, &[]),
            ("ket", crate::tex::physics::methods::ket as _, &[]),
            (
                "innerproduct",
                crate::tex::physics::methods::bra_ket as _,
                &[],
            ),
            ("ip", crate::tex::physics::methods::bra_ket as _, &[]),
            ("braket", crate::tex::physics::methods::bra_ket as _, &[]),
            (
                "outerproduct",
                crate::tex::physics::methods::ket_bra as _,
                &[],
            ),
            ("dyad", crate::tex::physics::methods::ket_bra as _, &[]),
            ("ketbra", crate::tex::physics::methods::ket_bra as _, &[]),
            ("op", crate::tex::physics::methods::ket_bra as _, &[]),
            (
                "expectationvalue",
                crate::tex::physics::methods::expectation as _,
                &[],
            ),
            (
                "expval",
                crate::tex::physics::methods::expectation as _,
                &[],
            ),
            ("ev", crate::tex::physics::methods::expectation as _, &[]),
            (
                "matrixelement",
                crate::tex::physics::methods::matrix_element as _,
                &[],
            ),
            (
                "matrixel",
                crate::tex::physics::methods::matrix_element as _,
                &[],
            ),
            (
                "mel",
                crate::tex::physics::methods::matrix_element as _,
                &[],
            ),
        ])
    });

/// `Physics-matrix-macros`.
pub(crate) static PHYSICS_MATRIX_MACROS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| {
        macro_map(&[
            (
                "matrixquantity",
                crate::tex::physics::methods::matrix_quantity as _,
                &[],
            ),
            (
                "mqty",
                crate::tex::physics::methods::matrix_quantity as _,
                &[],
            ),
            (
                "pmqty",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\mqty(#1)")), Arg::Num(1.0)],
            ),
            (
                "Pmqty",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\mqty*(#1)")), Arg::Num(1.0)],
            ),
            (
                "bmqty",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\mqty[#1]")), Arg::Num(1.0)],
            ),
            (
                "vmqty",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\mqty|#1|")), Arg::Num(1.0)],
            ),
            (
                "smallmatrixquantity",
                crate::tex::physics::methods::matrix_quantity as _,
                &[Arg::Bool(true)],
            ),
            (
                "smqty",
                crate::tex::physics::methods::matrix_quantity as _,
                &[Arg::Bool(true)],
            ),
            (
                "spmqty",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\smqty(#1)")), Arg::Num(1.0)],
            ),
            (
                "sPmqty",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\smqty*(#1)")), Arg::Num(1.0)],
            ),
            (
                "sbmqty",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\smqty[#1]")), Arg::Num(1.0)],
            ),
            (
                "svmqty",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\smqty|#1|")), Arg::Num(1.0)],
            ),
            (
                "matrixdeterminant",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\vmqty{#1}")), Arg::Num(1.0)],
            ),
            (
                "mdet",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\vmqty{#1}")), Arg::Num(1.0)],
            ),
            (
                "smdet",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\svmqty{#1}")), Arg::Num(1.0)],
            ),
            (
                "identitymatrix",
                crate::tex::physics::methods::identity_matrix as _,
                &[],
            ),
            (
                "imat",
                crate::tex::physics::methods::identity_matrix as _,
                &[],
            ),
            ("xmatrix", crate::tex::physics::methods::x_matrix as _, &[]),
            ("xmat", crate::tex::physics::methods::x_matrix as _, &[]),
            (
                "zeromatrix",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\xmat{0}{#1}{#2}")), Arg::Num(2.0)],
            ),
            (
                "zmat",
                crate::tex::base::methods::r#macro as _,
                &[Arg::Str(Cow::Borrowed("\\xmat{0}{#1}{#2}")), Arg::Num(2.0)],
            ),
            (
                "paulimatrix",
                crate::tex::physics::methods::pauli_matrix as _,
                &[],
            ),
            ("pmat", crate::tex::physics::methods::pauli_matrix as _, &[]),
            (
                "diagonalmatrix",
                crate::tex::physics::methods::diagonal_matrix as _,
                &[],
            ),
            (
                "dmat",
                crate::tex::physics::methods::diagonal_matrix as _,
                &[],
            ),
            (
                "antidiagonalmatrix",
                crate::tex::physics::methods::diagonal_matrix as _,
                &[Arg::Bool(true)],
            ),
            (
                "admat",
                crate::tex::physics::methods::diagonal_matrix as _,
                &[Arg::Bool(true)],
            ),
        ])
    });

/// `Physics-aux-envs`.
pub(crate) static PHYSICS_AUX_ENVS: LazyLock<HashMap<&'static str, EnvMacro>> =
    LazyLock::new(|| {
        macro_map(&[(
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
                Arg::Num(1.0),
            ],
        )])
    });

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(MacroMap::new(
        "Physics-characters",
        Some(&*PHYSICS_CHARACTERS),
    )));
    r.register(Rc::new(CommandMap::new(
        "Physics-automatic-bracing-macros",
        Some(&*PHYSICS_AUTOMATIC_BRACING_MACROS),
    )));
    r.register(Rc::new(CommandMap::new(
        "Physics-vector-macros",
        Some(&*PHYSICS_VECTOR_MACROS),
    )));
    r.register(Rc::new(CharacterMap::new(
        "Physics-vector-mo",
        Some(crate::tex::parse_methods::mathchar0mo),
        Some(&*PHYSICS_VECTOR_MO),
    )));
    r.register(Rc::new(CharacterMap::new(
        "Physics-vector-mi",
        Some(crate::tex::parse_methods::mathchar0mi),
        Some(&*PHYSICS_VECTOR_MI),
    )));
    r.register(Rc::new(CommandMap::new(
        "Physics-derivative-macros",
        Some(&*PHYSICS_DERIVATIVE_MACROS),
    )));
    r.register(Rc::new(CommandMap::new(
        "Physics-expressions-macros",
        Some(&*PHYSICS_EXPRESSIONS_MACROS),
    )));
    r.register(Rc::new(CommandMap::new(
        "Physics-quick-quad-macros",
        Some(&*PHYSICS_QUICK_QUAD_MACROS),
    )));
    r.register(Rc::new(CommandMap::new(
        "Physics-bra-ket-macros",
        Some(&*PHYSICS_BRA_KET_MACROS),
    )));
    r.register(Rc::new(CommandMap::new(
        "Physics-matrix-macros",
        Some(&*PHYSICS_MATRIX_MACROS),
    )));
    r.register(Rc::new(EnvironmentMap::new(
        "Physics-aux-envs",
        crate::tex::parse_methods::environment,
        Some(&*PHYSICS_AUX_ENVS),
    )));
}
