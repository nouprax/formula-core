//! The token maps of MathJax's `mathtools` package, generated from MathJax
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

/// `mathtools-characters`.
pub(crate) static MATHTOOLS_CHARACTERS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| {
        macro_map(&[(
            ":",
            crate::tex::mathtools::methods::center_colon as _,
            &[Arg::Bool(true)],
        )])
    });

/// `mathtools-delimiters`.
pub(crate) static MATHTOOLS_DELIMITERS: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| char_map(&[("\\lparen", Some("("), None), ("\\rparen", Some(")"), None)]));

/// `mathtools-macros`.
pub(crate) static MATHTOOLS_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "shoveleft",
            crate::tex::mathtools::methods::handle_shove as _,
            &[Arg::Str(Cow::Borrowed("left"))],
        ),
        (
            "shoveright",
            crate::tex::mathtools::methods::handle_shove as _,
            &[Arg::Str(Cow::Borrowed("right"))],
        ),
        (
            "xleftrightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8596.0), Arg::Num(10.0), Arg::Num(10.0)],
        ),
        (
            "xLeftarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8656.0), Arg::Num(12.0), Arg::Num(7.0)],
        ),
        (
            "xRightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8658.0), Arg::Num(7.0), Arg::Num(12.0)],
        ),
        (
            "xLeftrightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8660.0), Arg::Num(12.0), Arg::Num(12.0)],
        ),
        (
            "xhookleftarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8617.0), Arg::Num(10.0), Arg::Num(5.0)],
        ),
        (
            "xhookrightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8618.0), Arg::Num(5.0), Arg::Num(10.0)],
        ),
        (
            "xmapsto",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8614.0), Arg::Num(10.0), Arg::Num(10.0)],
        ),
        (
            "xrightharpoondown",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8641.0), Arg::Num(5.0), Arg::Num(10.0)],
        ),
        (
            "xleftharpoondown",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8637.0), Arg::Num(10.0), Arg::Num(5.0)],
        ),
        (
            "xrightleftharpoons",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8652.0), Arg::Num(10.0), Arg::Num(10.0)],
        ),
        (
            "xrightharpoonup",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8640.0), Arg::Num(5.0), Arg::Num(10.0)],
        ),
        (
            "xleftharpoonup",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8636.0), Arg::Num(10.0), Arg::Num(5.0)],
        ),
        (
            "xleftrightharpoons",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8651.0), Arg::Num(10.0), Arg::Num(10.0)],
        ),
        (
            "xlongrightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[
                Arg::Num(10230.0),
                Arg::Num(7.0),
                Arg::Num(12.0),
                Arg::Num(1.45),
            ],
        ),
        (
            "xlongleftarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[
                Arg::Num(10229.0),
                Arg::Num(12.0),
                Arg::Num(7.0),
                Arg::Num(1.45),
            ],
        ),
        (
            "xLongrightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[
                Arg::Num(10233.0),
                Arg::Num(7.0),
                Arg::Num(12.0),
                Arg::Num(1.45),
            ],
        ),
        (
            "xLongleftarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[
                Arg::Num(10232.0),
                Arg::Num(12.0),
                Arg::Num(7.0),
                Arg::Num(1.45),
            ],
        ),
        (
            "mathllap",
            crate::tex::mathtools::methods::math_lap as _,
            &[Arg::Str(Cow::Borrowed("l")), Arg::Bool(false)],
        ),
        (
            "mathrlap",
            crate::tex::mathtools::methods::math_lap as _,
            &[Arg::Str(Cow::Borrowed("r")), Arg::Bool(false)],
        ),
        (
            "mathclap",
            crate::tex::mathtools::methods::math_lap as _,
            &[Arg::Str(Cow::Borrowed("c")), Arg::Bool(false)],
        ),
        (
            "clap",
            crate::tex::mathtools::methods::mt_lap as _,
            &[Arg::Str(Cow::Borrowed("c"))],
        ),
        (
            "textllap",
            crate::tex::mathtools::methods::mt_lap as _,
            &[Arg::Str(Cow::Borrowed("l"))],
        ),
        (
            "textrlap",
            crate::tex::mathtools::methods::mt_lap as _,
            &[Arg::Str(Cow::Borrowed("r"))],
        ),
        (
            "textclap",
            crate::tex::mathtools::methods::mt_lap as _,
            &[Arg::Str(Cow::Borrowed("c"))],
        ),
        ("cramped", crate::tex::mathtools::methods::cramped as _, &[]),
        (
            "crampedllap",
            crate::tex::mathtools::methods::math_lap as _,
            &[Arg::Str(Cow::Borrowed("l")), Arg::Bool(true)],
        ),
        (
            "crampedrlap",
            crate::tex::mathtools::methods::math_lap as _,
            &[Arg::Str(Cow::Borrowed("r")), Arg::Bool(true)],
        ),
        (
            "crampedclap",
            crate::tex::mathtools::methods::math_lap as _,
            &[Arg::Str(Cow::Borrowed("c")), Arg::Bool(true)],
        ),
        (
            "crampedsubstack",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed(
                    "\\begin{crampedsubarray}{c}#1\\end{crampedsubarray}",
                )),
                Arg::Num(1.0),
            ],
        ),
        (
            "mathmbox",
            crate::tex::mathtools::methods::math_m_box as _,
            &[],
        ),
        (
            "mathmakebox",
            crate::tex::mathtools::methods::math_make_box as _,
            &[],
        ),
        (
            "overbracket",
            crate::tex::mathtools::methods::under_over_bracket as _,
            &[],
        ),
        (
            "underbracket",
            crate::tex::mathtools::methods::under_over_bracket as _,
            &[],
        ),
        ("refeq", crate::tex::base::methods::handle_ref as _, &[]),
        (
            "MoveEqLeft",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\hspace{#1em}&\\hspace{-#1em}")),
                Arg::Num(1.0),
                Arg::Str(Cow::Borrowed("2")),
            ],
        ),
        ("Aboxed", crate::tex::mathtools::methods::aboxed as _, &[]),
        (
            "MakeAboxedCommand",
            crate::tex::mathtools::methods::make_aboxed_command as _,
            &[],
        ),
        (
            "ArrowBetweenLines",
            crate::tex::mathtools::methods::arrow_between_lines as _,
            &[],
        ),
        (
            "vdotswithin",
            crate::tex::mathtools::methods::v_dots_within as _,
            &[],
        ),
        (
            "shortvdotswithin",
            crate::tex::mathtools::methods::short_v_dots_within as _,
            &[],
        ),
        (
            "MTFlushSpaceAbove",
            crate::tex::mathtools::methods::flush_space_above as _,
            &[],
        ),
        (
            "MTFlushSpaceBelow",
            crate::tex::mathtools::methods::flush_space_below as _,
            &[],
        ),
        (
            "DeclarePairedDelimiter",
            crate::tex::mathtools::methods::declare_paired_delimiter as _,
            &[],
        ),
        (
            "DeclarePairedDelimiterX",
            crate::tex::mathtools::methods::declare_paired_delimiter_x as _,
            &[],
        ),
        (
            "DeclarePairedDelimiterXPP",
            crate::tex::mathtools::methods::declare_paired_delimiter_xpp as _,
            &[],
        ),
        (
            "DeclarePairedDelimiters",
            crate::tex::mathtools::methods::declare_paired_delimiter as _,
            &[],
        ),
        (
            "DeclarePairedDelimitersX",
            crate::tex::mathtools::methods::declare_paired_delimiter_x as _,
            &[],
        ),
        (
            "DeclarePairedDelimitersXPP",
            crate::tex::mathtools::methods::declare_paired_delimiter_xpp as _,
            &[],
        ),
        (
            "vcentercolon",
            crate::tex::mathtools::methods::center_colon as _,
            &[Arg::Bool(true), Arg::Bool(true)],
        ),
        (
            "ordinarycolon",
            crate::tex::mathtools::methods::center_colon as _,
            &[Arg::Bool(false)],
        ),
        (
            "MTThinColon",
            crate::tex::mathtools::methods::center_colon as _,
            &[Arg::Bool(true), Arg::Bool(true), Arg::Bool(true)],
        ),
        (
            "coloneqq",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed(":=")), Arg::Str(Cow::Borrowed("≔"))],
        ),
        (
            "Coloneqq",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("::=")), Arg::Str(Cow::Borrowed("⩴"))],
        ),
        (
            "coloneq",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed(":=")), Arg::Str(Cow::Borrowed("≔"))],
        ),
        (
            "Coloneq",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("::=")), Arg::Str(Cow::Borrowed("⩺"))],
        ),
        (
            "eqqcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("=:")), Arg::Str(Cow::Borrowed("≕"))],
        ),
        (
            "Eqqcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("=::"))],
        ),
        (
            "eqcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("=:")), Arg::Str(Cow::Borrowed("≕"))],
        ),
        (
            "Eqcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("=::"))],
        ),
        (
            "colonapprox",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed(":\\approx"))],
        ),
        (
            "Colonapprox",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("::\\approx"))],
        ),
        (
            "colonsim",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed(":\\sim"))],
        ),
        (
            "Colonsim",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("::\\sim"))],
        ),
        (
            "dblcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("::")), Arg::Str(Cow::Borrowed("∷"))],
        ),
        (
            "approxcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("\\approx:"))],
        ),
        (
            "Approxcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("\\approx::"))],
        ),
        (
            "simcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("\\sim:"))],
        ),
        (
            "Simcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("\\sim::"))],
        ),
        (
            "colondash",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed(":-"))],
        ),
        (
            "Colondash",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("::-"))],
        ),
        (
            "dashcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("-:")), Arg::Str(Cow::Borrowed("∹"))],
        ),
        (
            "Dashcolon",
            crate::tex::mathtools::methods::relation as _,
            &[Arg::Str(Cow::Borrowed("-::"))],
        ),
        (
            "nuparrow",
            crate::tex::mathtools::methods::n_arrow as _,
            &[
                Arg::Str(Cow::Borrowed("↑")),
                Arg::Str(Cow::Borrowed(".06em")),
            ],
        ),
        (
            "ndownarrow",
            crate::tex::mathtools::methods::n_arrow as _,
            &[
                Arg::Str(Cow::Borrowed("↓")),
                Arg::Str(Cow::Borrowed(".25em")),
            ],
        ),
        (
            "bigtimes",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed(
                "\\mathop{\\Large\\kern-.1em\\boldsymbol{\\times}\\kern-.1em}",
            ))],
        ),
        (
            "splitfrac",
            crate::tex::mathtools::methods::split_frac as _,
            &[Arg::Bool(false)],
        ),
        (
            "splitdfrac",
            crate::tex::mathtools::methods::split_frac as _,
            &[Arg::Bool(true)],
        ),
        (
            "xmathstrut",
            crate::tex::mathtools::methods::x_math_strut as _,
            &[],
        ),
        (
            "prescript",
            crate::tex::mathtools::methods::prescript as _,
            &[],
        ),
        (
            "newtagform",
            crate::tex::mathtools::methods::new_tag_form as _,
            &[Arg::Bool(false)],
        ),
        (
            "renewtagform",
            crate::tex::mathtools::methods::new_tag_form as _,
            &[Arg::Bool(true)],
        ),
        (
            "usetagform",
            crate::tex::mathtools::methods::use_tag_form as _,
            &[],
        ),
        (
            "adjustlimits",
            crate::tex::mathtools::methods::macro_with_template as _,
            &[
                Arg::Str(Cow::Borrowed(
                    "\\mathop{{#1}\\vphantom{{#3}}}_{{#2}\\vphantom{{#4}}}\\mathop{{#3}\\vphantom{{#1}}}_{{#4}\\vphantom{{#2}}}",
                )),
                Arg::Num(4.0),
                Arg::Null,
                Arg::Str(Cow::Borrowed("_")),
                Arg::Null,
                Arg::Str(Cow::Borrowed("_")),
            ],
        ),
        (
            "mathtoolsset",
            crate::tex::mathtools::methods::set_options as _,
            &[],
        ),
    ])
});

/// `mathtools-environments`.
pub(crate) static MATHTOOLS_ENVIRONMENTS: LazyLock<HashMap<&'static str, EnvMacro>> =
    LazyLock::new(|| {
        macro_map(&[
            (
                "dcases",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("")),
                    Arg::Str(Cow::Borrowed("ll")),
                    Arg::Null,
                    Arg::Str(Cow::Borrowed(".2em")),
                    Arg::Str(Cow::Borrowed("D")),
                ],
            ),
            (
                "rcases",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("")),
                    Arg::Str(Cow::Borrowed("\\}")),
                    Arg::Str(Cow::Borrowed("ll")),
                    Arg::Null,
                    Arg::Str(Cow::Borrowed(".2em")),
                ],
            ),
            (
                "drcases",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("")),
                    Arg::Str(Cow::Borrowed("\\}")),
                    Arg::Str(Cow::Borrowed("ll")),
                    Arg::Null,
                    Arg::Str(Cow::Borrowed(".2em")),
                    Arg::Str(Cow::Borrowed("D")),
                ],
            ),
            (
                "dcases*",
                crate::tex::mathtools::methods::cases as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("{")),
                    Arg::Str(Cow::Borrowed("")),
                    Arg::Str(Cow::Borrowed("D")),
                ],
            ),
            (
                "rcases*",
                crate::tex::mathtools::methods::cases as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("")),
                    Arg::Str(Cow::Borrowed("}")),
                ],
            ),
            (
                "drcases*",
                crate::tex::mathtools::methods::cases as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("")),
                    Arg::Str(Cow::Borrowed("}")),
                    Arg::Str(Cow::Borrowed("D")),
                ],
            ),
            (
                "cases*",
                crate::tex::mathtools::methods::cases as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("{")),
                    Arg::Str(Cow::Borrowed("")),
                ],
            ),
            (
                "matrix*",
                crate::tex::mathtools::methods::mt_matrix as _,
                &[Arg::Null, Arg::Null, Arg::Null],
            ),
            (
                "pmatrix*",
                crate::tex::mathtools::methods::mt_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed(")")),
                ],
            ),
            (
                "bmatrix*",
                crate::tex::mathtools::methods::mt_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("[")),
                    Arg::Str(Cow::Borrowed("]")),
                ],
            ),
            (
                "Bmatrix*",
                crate::tex::mathtools::methods::mt_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("\\}")),
                ],
            ),
            (
                "vmatrix*",
                crate::tex::mathtools::methods::mt_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\vert")),
                    Arg::Str(Cow::Borrowed("\\vert")),
                ],
            ),
            (
                "Vmatrix*",
                crate::tex::mathtools::methods::mt_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\Vert")),
                    Arg::Str(Cow::Borrowed("\\Vert")),
                ],
            ),
            (
                "smallmatrix*",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[Arg::Null, Arg::Null, Arg::Null],
            ),
            (
                "psmallmatrix",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed(")")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "psmallmatrix*",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("(")),
                    Arg::Str(Cow::Borrowed(")")),
                ],
            ),
            (
                "bsmallmatrix",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("[")),
                    Arg::Str(Cow::Borrowed("]")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "bsmallmatrix*",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("[")),
                    Arg::Str(Cow::Borrowed("]")),
                ],
            ),
            (
                "Bsmallmatrix",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("\\}")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "Bsmallmatrix*",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\{")),
                    Arg::Str(Cow::Borrowed("\\}")),
                ],
            ),
            (
                "vsmallmatrix",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\vert")),
                    Arg::Str(Cow::Borrowed("\\vert")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "vsmallmatrix*",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\vert")),
                    Arg::Str(Cow::Borrowed("\\vert")),
                ],
            ),
            (
                "Vsmallmatrix",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\Vert")),
                    Arg::Str(Cow::Borrowed("\\Vert")),
                    Arg::Str(Cow::Borrowed("c")),
                ],
            ),
            (
                "Vsmallmatrix*",
                crate::tex::mathtools::methods::mt_small_matrix as _,
                &[
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("\\Vert")),
                    Arg::Str(Cow::Borrowed("\\Vert")),
                ],
            ),
            (
                "crampedsubarray",
                crate::tex::base::methods::array as _,
                &[
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("0em")),
                    Arg::Str(Cow::Borrowed("0.1em")),
                    Arg::Str(Cow::Borrowed("S'")),
                    Arg::Num(1.0),
                ],
            ),
            (
                "multlined",
                crate::tex::mathtools::methods::mt_multlined as _,
                &[],
            ),
            (
                "spreadlines",
                crate::tex::mathtools::methods::spread_lines as _,
                &[Arg::Bool(true)],
            ),
            (
                "lgathered",
                crate::tex::ams::methods::ams_eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("l")),
                    Arg::Str(Cow::Borrowed("t")),
                    Arg::Null,
                    Arg::Str(Cow::Borrowed(".5em")),
                    Arg::Str(Cow::Borrowed("D")),
                ],
            ),
            (
                "rgathered",
                crate::tex::ams::methods::ams_eqn_array as _,
                &[
                    Arg::Null,
                    Arg::Null,
                    Arg::Null,
                    Arg::Str(Cow::Borrowed("r")),
                    Arg::Str(Cow::Borrowed("t")),
                    Arg::Null,
                    Arg::Str(Cow::Borrowed(".5em")),
                    Arg::Str(Cow::Borrowed("D")),
                ],
            ),
        ])
    });

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new(
        "mathtools-characters",
        Some(&*MATHTOOLS_CHARACTERS),
    )));
    r.register(Rc::new(DelimiterMap(CharacterMap::new(
        "mathtools-delimiters",
        Some(crate::tex::parse_methods::delimiter),
        Some(&*MATHTOOLS_DELIMITERS),
    ))));
    r.register(Rc::new(CommandMap::new(
        "mathtools-macros",
        Some(&*MATHTOOLS_MACROS),
    )));
    r.register(Rc::new(EnvironmentMap::new(
        "mathtools-environments",
        crate::tex::parse_methods::environment,
        Some(&*MATHTOOLS_ENVIRONMENTS),
    )));
}
