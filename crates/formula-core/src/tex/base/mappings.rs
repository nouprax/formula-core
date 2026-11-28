//! The token maps of MathJax's `base` package, generated from MathJax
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

/// `special`.
pub(crate) static SPECIAL: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        ("{", crate::tex::base::methods::open as _, &[]),
        ("}", crate::tex::base::methods::close as _, &[]),
        ("~", crate::tex::base::methods::tilde as _, &[]),
        ("^", crate::tex::base::methods::superscript as _, &[]),
        ("_", crate::tex::base::methods::subscript as _, &[]),
        ("|", crate::tex::base::methods::bar as _, &[]),
        (" ", crate::tex::base::methods::space as _, &[]),
        ("\t", crate::tex::base::methods::space as _, &[]),
        ("\r", crate::tex::base::methods::space as _, &[]),
        ("\n", crate::tex::base::methods::space as _, &[]),
        ("'", crate::tex::base::methods::prime as _, &[]),
        ("%", crate::tex::base::methods::comment as _, &[]),
        ("&", crate::tex::base::methods::entry as _, &[]),
        ("#", crate::tex::base::methods::hash as _, &[]),
        ("\u{a0}", crate::tex::base::methods::space as _, &[]),
        ("’", crate::tex::base::methods::prime as _, &[]),
    ])
});

/// `delimiter`.
pub(crate) static DELIMITER: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("(", Some("("), None),
        (")", Some(")"), None),
        ("[", Some("["), None),
        ("]", Some("]"), None),
        ("<", Some("⟨"), None),
        (">", Some("⟩"), None),
        ("\\lt", Some("⟨"), None),
        ("\\gt", Some("⟩"), None),
        ("/", Some("/"), None),
        ("|", Some("|"), Some(&[("texClass", Arg::Num(0.0))])),
        (".", Some(""), None),
        ("\\lmoustache", Some("⎰"), None),
        ("\\rmoustache", Some("⎱"), None),
        ("\\lgroup", Some("⟮"), None),
        ("\\rgroup", Some("⟯"), None),
        ("\\arrowvert", Some("⏐"), None),
        ("\\Arrowvert", Some("‖"), None),
        ("\\bracevert", Some("⎪"), None),
        ("\\Vert", Some("‖"), Some(&[("texClass", Arg::Num(0.0))])),
        ("\\|", Some("‖"), Some(&[("texClass", Arg::Num(0.0))])),
        ("\\vert", Some("|"), Some(&[("texClass", Arg::Num(0.0))])),
        ("\\uparrow", Some("↑"), None),
        ("\\downarrow", Some("↓"), None),
        ("\\updownarrow", Some("↕"), None),
        ("\\Uparrow", Some("⇑"), None),
        ("\\Downarrow", Some("⇓"), None),
        ("\\Updownarrow", Some("⇕"), None),
        ("\\backslash", Some("\\"), None),
        ("\\rangle", Some("⟩"), None),
        ("\\langle", Some("⟨"), None),
        ("\\rbrace", Some("}"), None),
        ("\\lbrace", Some("{"), None),
        ("\\}", Some("}"), None),
        ("\\{", Some("{"), None),
        ("\\rceil", Some("⌉"), None),
        ("\\lceil", Some("⌈"), None),
        ("\\rfloor", Some("⌋"), None),
        ("\\lfloor", Some("⌊"), None),
        ("\\lbrack", Some("["), None),
        ("\\rbrack", Some("]"), None),
    ])
});

/// `macros`.
pub(crate) static MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "displaystyle",
            crate::tex::base::methods::set_style as _,
            &[Arg::Str(Cow::Borrowed("D")), Arg::Bool(true), Arg::Num(0.0)],
        ),
        (
            "textstyle",
            crate::tex::base::methods::set_style as _,
            &[
                Arg::Str(Cow::Borrowed("T")),
                Arg::Bool(false),
                Arg::Num(0.0),
            ],
        ),
        (
            "scriptstyle",
            crate::tex::base::methods::set_style as _,
            &[
                Arg::Str(Cow::Borrowed("S")),
                Arg::Bool(false),
                Arg::Num(1.0),
            ],
        ),
        (
            "scriptscriptstyle",
            crate::tex::base::methods::set_style as _,
            &[
                Arg::Str(Cow::Borrowed("SS")),
                Arg::Bool(false),
                Arg::Num(2.0),
            ],
        ),
        (
            "rm",
            crate::tex::base::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("normal"))],
        ),
        (
            "mit",
            crate::tex::base::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("italic"))],
        ),
        (
            "oldstyle",
            crate::tex::base::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-oldstyle"))],
        ),
        (
            "cal",
            crate::tex::base::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-calligraphic"))],
        ),
        (
            "it",
            crate::tex::base::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-mathit"))],
        ),
        (
            "bf",
            crate::tex::base::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("bold"))],
        ),
        (
            "sf",
            crate::tex::base::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("sans-serif"))],
        ),
        (
            "tt",
            crate::tex::base::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("monospace"))],
        ),
        (
            "frak",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("fraktur"))],
        ),
        (
            "Bbb",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("double-struck"))],
        ),
        (
            "mathrm",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("normal"))],
        ),
        (
            "mathup",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("normal"))],
        ),
        (
            "mathnormal",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed(""))],
        ),
        (
            "mathbf",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold"))],
        ),
        (
            "mathbfup",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold"))],
        ),
        (
            "mathit",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-mathit"))],
        ),
        (
            "mathbfit",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-italic"))],
        ),
        (
            "mathbb",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("double-struck"))],
        ),
        (
            "mathfrak",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("fraktur"))],
        ),
        (
            "mathbffrak",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-fraktur"))],
        ),
        (
            "mathscr",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("script"))],
        ),
        (
            "mathbfscr",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-script"))],
        ),
        (
            "mathsf",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("sans-serif"))],
        ),
        (
            "mathsfup",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("sans-serif"))],
        ),
        (
            "mathbfsf",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-sans-serif"))],
        ),
        (
            "mathbfsfup",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-sans-serif"))],
        ),
        (
            "mathsfit",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("sans-serif-italic"))],
        ),
        (
            "mathbfsfit",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("sans-serif-bold-italic"))],
        ),
        (
            "mathtt",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("monospace"))],
        ),
        (
            "mathcal",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-calligraphic"))],
        ),
        (
            "mathbfcal",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-bold-calligraphic"))],
        ),
        (
            "symrm",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("normal"))],
        ),
        (
            "symup",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("normal"))],
        ),
        (
            "symnormal",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed(""))],
        ),
        (
            "symbf",
            crate::tex::base::methods::math_font as _,
            &[
                Arg::Str(Cow::Borrowed("bold")),
                Arg::Str(Cow::Borrowed("bold-italic")),
            ],
        ),
        (
            "symbfup",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold"))],
        ),
        (
            "symit",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("italic"))],
        ),
        (
            "symbfit",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-italic"))],
        ),
        (
            "symbb",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("double-struck"))],
        ),
        (
            "symfrak",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("fraktur"))],
        ),
        (
            "symbffrak",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-fraktur"))],
        ),
        (
            "symscr",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("script"))],
        ),
        (
            "symbfscr",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-script"))],
        ),
        (
            "symsf",
            crate::tex::base::methods::math_font as _,
            &[
                Arg::Str(Cow::Borrowed("sans-serif")),
                Arg::Str(Cow::Borrowed("sans-serif-italic")),
            ],
        ),
        (
            "symsfup",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("sans-serif"))],
        ),
        (
            "symbfsf",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-sans-serif"))],
        ),
        (
            "symbfsfup",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("bold-sans-serif"))],
        ),
        (
            "symsfit",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("sans-serif-italic"))],
        ),
        (
            "symbfsfit",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("sans-serif-bold-italic"))],
        ),
        (
            "symtt",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("monospace"))],
        ),
        (
            "symcal",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-calligraphic"))],
        ),
        (
            "symbfcal",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-bold-calligraphic"))],
        ),
        (
            "textrm",
            crate::tex::base::methods::h_box as _,
            &[Arg::Null, Arg::Str(Cow::Borrowed("normal"))],
        ),
        (
            "textup",
            crate::tex::base::methods::h_box as _,
            &[Arg::Null, Arg::Str(Cow::Borrowed("normal"))],
        ),
        ("textnormal", crate::tex::base::methods::h_box as _, &[]),
        (
            "textit",
            crate::tex::base::methods::h_box as _,
            &[Arg::Null, Arg::Str(Cow::Borrowed("italic"))],
        ),
        (
            "textbf",
            crate::tex::base::methods::h_box as _,
            &[Arg::Null, Arg::Str(Cow::Borrowed("bold"))],
        ),
        (
            "textsf",
            crate::tex::base::methods::h_box as _,
            &[Arg::Null, Arg::Str(Cow::Borrowed("sans-serif"))],
        ),
        (
            "texttt",
            crate::tex::base::methods::h_box as _,
            &[Arg::Null, Arg::Str(Cow::Borrowed("monospace"))],
        ),
        (
            "Tiny",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.5)],
        ),
        (
            "tiny",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.6)],
        ),
        (
            "scriptsize",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.7)],
        ),
        (
            "SMALL",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.7)],
        ),
        (
            "Small",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.8)],
        ),
        (
            "footnotesize",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.8)],
        ),
        (
            "small",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.9)],
        ),
        (
            "normalsize",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(1.0)],
        ),
        (
            "large",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(1.095)],
        ),
        (
            "Large",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(1.2)],
        ),
        (
            "LARGE",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(1.44)],
        ),
        (
            "huge",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(1.728)],
        ),
        (
            "Huge",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(2.074)],
        ),
        (
            "HUGE",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(2.49)],
        ),
        ("arcsin", crate::tex::base::methods::named_fn as _, &[]),
        ("arccos", crate::tex::base::methods::named_fn as _, &[]),
        ("arctan", crate::tex::base::methods::named_fn as _, &[]),
        ("arg", crate::tex::base::methods::named_fn as _, &[]),
        ("cos", crate::tex::base::methods::named_fn as _, &[]),
        ("cosh", crate::tex::base::methods::named_fn as _, &[]),
        ("cot", crate::tex::base::methods::named_fn as _, &[]),
        ("coth", crate::tex::base::methods::named_fn as _, &[]),
        ("csc", crate::tex::base::methods::named_fn as _, &[]),
        ("deg", crate::tex::base::methods::named_fn as _, &[]),
        ("det", crate::tex::base::methods::named_op as _, &[]),
        ("dim", crate::tex::base::methods::named_fn as _, &[]),
        ("exp", crate::tex::base::methods::named_fn as _, &[]),
        ("gcd", crate::tex::base::methods::named_op as _, &[]),
        ("hom", crate::tex::base::methods::named_fn as _, &[]),
        ("inf", crate::tex::base::methods::named_op as _, &[]),
        ("ker", crate::tex::base::methods::named_fn as _, &[]),
        ("lg", crate::tex::base::methods::named_fn as _, &[]),
        ("lim", crate::tex::base::methods::named_op as _, &[]),
        (
            "liminf",
            crate::tex::base::methods::named_op as _,
            &[Arg::Str(Cow::Borrowed("lim&thinsp;inf"))],
        ),
        (
            "limsup",
            crate::tex::base::methods::named_op as _,
            &[Arg::Str(Cow::Borrowed("lim&thinsp;sup"))],
        ),
        ("ln", crate::tex::base::methods::named_fn as _, &[]),
        ("log", crate::tex::base::methods::named_fn as _, &[]),
        ("max", crate::tex::base::methods::named_op as _, &[]),
        ("min", crate::tex::base::methods::named_op as _, &[]),
        ("Pr", crate::tex::base::methods::named_op as _, &[]),
        ("sec", crate::tex::base::methods::named_fn as _, &[]),
        ("sin", crate::tex::base::methods::named_fn as _, &[]),
        ("sinh", crate::tex::base::methods::named_fn as _, &[]),
        ("sup", crate::tex::base::methods::named_op as _, &[]),
        ("tan", crate::tex::base::methods::named_fn as _, &[]),
        ("tanh", crate::tex::base::methods::named_fn as _, &[]),
        (
            "limits",
            crate::tex::base::methods::limits as _,
            &[Arg::Bool(true)],
        ),
        (
            "nolimits",
            crate::tex::base::methods::limits as _,
            &[Arg::Bool(false)],
        ),
        (
            "overline",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("2015"))],
        ),
        (
            "underline",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("2015"))],
        ),
        (
            "overbrace",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("23DE")), Arg::Bool(true)],
        ),
        (
            "underbrace",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("23DF")), Arg::Bool(true)],
        ),
        (
            "overparen",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("23DC"))],
        ),
        (
            "underparen",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("23DD"))],
        ),
        (
            "overrightarrow",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("2192"))],
        ),
        (
            "underrightarrow",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("2192"))],
        ),
        (
            "overleftarrow",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("2190"))],
        ),
        (
            "underleftarrow",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("2190"))],
        ),
        (
            "overleftrightarrow",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("2194"))],
        ),
        (
            "underleftrightarrow",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("2194"))],
        ),
        ("overset", crate::tex::base::methods::overset as _, &[]),
        ("underset", crate::tex::base::methods::underset as _, &[]),
        (
            "overunderset",
            crate::tex::base::methods::overunderset as _,
            &[],
        ),
        (
            "stackrel",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\mathrel{\\mathop{#2}\\limits^{#1}}")),
                Arg::Num(2.0),
            ],
        ),
        (
            "stackbin",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\mathbin{\\mathop{#2}\\limits^{#1}}")),
                Arg::Num(2.0),
            ],
        ),
        ("over", crate::tex::base::methods::over as _, &[]),
        ("overwithdelims", crate::tex::base::methods::over as _, &[]),
        ("atop", crate::tex::base::methods::over as _, &[]),
        ("atopwithdelims", crate::tex::base::methods::over as _, &[]),
        ("above", crate::tex::base::methods::over as _, &[]),
        ("abovewithdelims", crate::tex::base::methods::over as _, &[]),
        (
            "brace",
            crate::tex::base::methods::over as _,
            &[Arg::Str(Cow::Borrowed("{")), Arg::Str(Cow::Borrowed("}"))],
        ),
        (
            "brack",
            crate::tex::base::methods::over as _,
            &[Arg::Str(Cow::Borrowed("[")), Arg::Str(Cow::Borrowed("]"))],
        ),
        (
            "choose",
            crate::tex::base::methods::over as _,
            &[Arg::Str(Cow::Borrowed("(")), Arg::Str(Cow::Borrowed(")"))],
        ),
        ("frac", crate::tex::base::methods::frac as _, &[]),
        ("sqrt", crate::tex::base::methods::sqrt as _, &[]),
        ("root", crate::tex::base::methods::root as _, &[]),
        (
            "uproot",
            crate::tex::base::methods::move_root as _,
            &[Arg::Str(Cow::Borrowed("upRoot"))],
        ),
        (
            "leftroot",
            crate::tex::base::methods::move_root as _,
            &[Arg::Str(Cow::Borrowed("leftRoot"))],
        ),
        ("left", crate::tex::base::methods::left_right as _, &[]),
        ("right", crate::tex::base::methods::left_right as _, &[]),
        ("middle", crate::tex::base::methods::left_right as _, &[]),
        ("llap", crate::tex::base::methods::lap as _, &[]),
        ("rlap", crate::tex::base::methods::lap as _, &[]),
        ("raise", crate::tex::base::methods::raise_lower as _, &[]),
        ("lower", crate::tex::base::methods::raise_lower as _, &[]),
        (
            "moveleft",
            crate::tex::base::methods::move_left_right as _,
            &[],
        ),
        (
            "moveright",
            crate::tex::base::methods::move_left_right as _,
            &[],
        ),
        (
            ",",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(0.16666666666666666)],
        ),
        (
            ":",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(0.2222222222222222)],
        ),
        (
            ">",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(0.2222222222222222)],
        ),
        (
            ";",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(0.2777777777777778)],
        ),
        (
            "!",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(-0.16666666666666666)],
        ),
        (
            "enspace",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(0.5)],
        ),
        (
            "quad",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(1.0)],
        ),
        (
            "qquad",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(2.0)],
        ),
        (
            "thinspace",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(0.16666666666666666)],
        ),
        (
            "negthinspace",
            crate::tex::base::methods::spacer as _,
            &[Arg::Num(-0.16666666666666666)],
        ),
        (
            "*",
            crate::tex::base::methods::discretionary_times as _,
            &[],
        ),
        (
            "allowbreak",
            crate::tex::base::methods::allow_break as _,
            &[],
        ),
        (
            "goodbreak",
            crate::tex::base::methods::linebreak as _,
            &[Arg::Str(Cow::Borrowed("goodbreak"))],
        ),
        (
            "badbreak",
            crate::tex::base::methods::linebreak as _,
            &[Arg::Str(Cow::Borrowed("badbreak"))],
        ),
        (
            "nobreak",
            crate::tex::base::methods::linebreak as _,
            &[Arg::Str(Cow::Borrowed("nobreak"))],
        ),
        ("break", crate::tex::base::methods::r#break as _, &[]),
        ("hskip", crate::tex::base::methods::hskip as _, &[]),
        ("hspace", crate::tex::base::methods::hskip as _, &[]),
        (
            "kern",
            crate::tex::base::methods::hskip as _,
            &[Arg::Bool(true)],
        ),
        ("mskip", crate::tex::base::methods::hskip as _, &[]),
        ("mspace", crate::tex::base::methods::hskip as _, &[]),
        (
            "mkern",
            crate::tex::base::methods::hskip as _,
            &[Arg::Bool(true)],
        ),
        ("rule", crate::tex::base::methods::rule as _, &[]),
        ("Rule", crate::tex::base::methods::rule_box as _, &[]),
        (
            "Space",
            crate::tex::base::methods::rule_box as _,
            &[Arg::Str(Cow::Borrowed("blank"))],
        ),
        ("nonscript", crate::tex::base::methods::nonscript as _, &[]),
        (
            "big",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(0.0), Arg::Num(0.85)],
        ),
        (
            "Big",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(0.0), Arg::Num(1.15)],
        ),
        (
            "bigg",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(0.0), Arg::Num(1.45)],
        ),
        (
            "Bigg",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(0.0), Arg::Num(1.75)],
        ),
        (
            "bigl",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(4.0), Arg::Num(0.85)],
        ),
        (
            "Bigl",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(4.0), Arg::Num(1.15)],
        ),
        (
            "biggl",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(4.0), Arg::Num(1.45)],
        ),
        (
            "Biggl",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(4.0), Arg::Num(1.75)],
        ),
        (
            "bigr",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(5.0), Arg::Num(0.85)],
        ),
        (
            "Bigr",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(5.0), Arg::Num(1.15)],
        ),
        (
            "biggr",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(5.0), Arg::Num(1.45)],
        ),
        (
            "Biggr",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(5.0), Arg::Num(1.75)],
        ),
        (
            "bigm",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(3.0), Arg::Num(0.85)],
        ),
        (
            "Bigm",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(3.0), Arg::Num(1.15)],
        ),
        (
            "biggm",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(3.0), Arg::Num(1.45)],
        ),
        (
            "Biggm",
            crate::tex::base::methods::make_big as _,
            &[Arg::Num(3.0), Arg::Num(1.75)],
        ),
        (
            "mathord",
            crate::tex::base::methods::tex_atom as _,
            &[Arg::Num(0.0)],
        ),
        (
            "mathop",
            crate::tex::base::methods::tex_atom as _,
            &[Arg::Num(1.0)],
        ),
        (
            "mathopen",
            crate::tex::base::methods::tex_atom as _,
            &[Arg::Num(4.0)],
        ),
        (
            "mathclose",
            crate::tex::base::methods::tex_atom as _,
            &[Arg::Num(5.0)],
        ),
        (
            "mathbin",
            crate::tex::base::methods::tex_atom as _,
            &[Arg::Num(2.0)],
        ),
        (
            "mathrel",
            crate::tex::base::methods::tex_atom as _,
            &[Arg::Num(3.0)],
        ),
        (
            "mathpunct",
            crate::tex::base::methods::tex_atom as _,
            &[Arg::Num(6.0)],
        ),
        (
            "mathinner",
            crate::tex::base::methods::tex_atom as _,
            &[Arg::Num(7.0)],
        ),
        (
            "vtop",
            crate::tex::base::methods::v_box as _,
            &[Arg::Str(Cow::Borrowed("top"))],
        ),
        (
            "vcenter",
            crate::tex::base::methods::v_box as _,
            &[Arg::Str(Cow::Borrowed("center"))],
        ),
        (
            "vbox",
            crate::tex::base::methods::v_box as _,
            &[Arg::Str(Cow::Borrowed("bottom"))],
        ),
        ("hsize", crate::tex::base::methods::hsize as _, &[]),
        ("parbox", crate::tex::base::methods::par_box as _, &[]),
        (
            "breakAlign",
            crate::tex::base::methods::break_align as _,
            &[],
        ),
        ("buildrel", crate::tex::base::methods::build_rel as _, &[]),
        (
            "hbox",
            crate::tex::base::methods::h_box as _,
            &[Arg::Num(0.0)],
        ),
        ("text", crate::tex::base::methods::h_box as _, &[]),
        (
            "mbox",
            crate::tex::base::methods::h_box as _,
            &[Arg::Num(0.0)],
        ),
        ("fbox", crate::tex::base::methods::f_box as _, &[]),
        (
            "boxed",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\fbox{$\\displaystyle{#1}$}")),
                Arg::Num(1.0),
            ],
        ),
        ("framebox", crate::tex::base::methods::frame_box as _, &[]),
        ("makebox", crate::tex::base::methods::make_box as _, &[]),
        ("strut", crate::tex::base::methods::strut as _, &[]),
        (
            "mathstrut",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\vphantom{(}"))],
        ),
        ("phantom", crate::tex::base::methods::phantom as _, &[]),
        (
            "vphantom",
            crate::tex::base::methods::phantom as _,
            &[Arg::Num(1.0), Arg::Num(0.0)],
        ),
        (
            "hphantom",
            crate::tex::base::methods::phantom as _,
            &[Arg::Num(0.0), Arg::Num(1.0)],
        ),
        ("smash", crate::tex::base::methods::smash as _, &[]),
        (
            "acute",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("00B4"))],
        ),
        (
            "grave",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("0060"))],
        ),
        (
            "ddot",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("00A8"))],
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
        (
            "tilde",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("007E"))],
        ),
        (
            "bar",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("00AF"))],
        ),
        (
            "breve",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("02D8"))],
        ),
        (
            "check",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("02C7"))],
        ),
        (
            "hat",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("005E"))],
        ),
        (
            "vec",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("2192")), Arg::Bool(false)],
        ),
        (
            "dot",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("02D9"))],
        ),
        (
            "widetilde",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("007E")), Arg::Bool(true)],
        ),
        (
            "widehat",
            crate::tex::base::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("005E")), Arg::Bool(true)],
        ),
        ("matrix", crate::tex::base::methods::matrix as _, &[]),
        ("array", crate::tex::base::methods::matrix as _, &[]),
        (
            "pmatrix",
            crate::tex::base::methods::matrix as _,
            &[Arg::Str(Cow::Borrowed("(")), Arg::Str(Cow::Borrowed(")"))],
        ),
        (
            "cases",
            crate::tex::base::methods::matrix as _,
            &[
                Arg::Str(Cow::Borrowed("{")),
                Arg::Str(Cow::Borrowed("")),
                Arg::Str(Cow::Borrowed("left left")),
                Arg::Null,
                Arg::Str(Cow::Borrowed(".2em")),
                Arg::Null,
                Arg::Bool(true),
            ],
        ),
        (
            "eqalign",
            crate::tex::base::methods::matrix as _,
            &[
                Arg::Null,
                Arg::Null,
                Arg::Str(Cow::Borrowed("right left")),
                Arg::Str(Cow::Borrowed("0.278em")),
                Arg::Str(Cow::Borrowed(".5em")),
                Arg::Str(Cow::Borrowed("D")),
            ],
        ),
        (
            "displaylines",
            crate::tex::base::methods::matrix as _,
            &[
                Arg::Null,
                Arg::Null,
                Arg::Str(Cow::Borrowed("center")),
                Arg::Null,
                Arg::Str(Cow::Borrowed(".5em")),
                Arg::Str(Cow::Borrowed("D")),
            ],
        ),
        ("cr", crate::tex::base::methods::cr as _, &[]),
        ("\\", crate::tex::base::methods::cr_latex as _, &[]),
        (
            "newline",
            crate::tex::base::methods::cr_latex as _,
            &[Arg::Bool(true)],
        ),
        ("hline", crate::tex::base::methods::h_line as _, &[]),
        (
            "hdashline",
            crate::tex::base::methods::h_line as _,
            &[Arg::Str(Cow::Borrowed("dashed"))],
        ),
        (
            "eqalignno",
            crate::tex::base::methods::matrix as _,
            &[
                Arg::Null,
                Arg::Null,
                Arg::Str(Cow::Borrowed("right left")),
                Arg::Str(Cow::Borrowed("0.278em")),
                Arg::Str(Cow::Borrowed(".5em")),
                Arg::Str(Cow::Borrowed("D")),
                Arg::Null,
                Arg::Str(Cow::Borrowed("right")),
            ],
        ),
        (
            "leqalignno",
            crate::tex::base::methods::matrix as _,
            &[
                Arg::Null,
                Arg::Null,
                Arg::Str(Cow::Borrowed("right left")),
                Arg::Str(Cow::Borrowed("0.278em")),
                Arg::Str(Cow::Borrowed(".5em")),
                Arg::Str(Cow::Borrowed("D")),
                Arg::Null,
                Arg::Str(Cow::Borrowed("left")),
            ],
        ),
        ("hfill", crate::tex::base::methods::h_fill as _, &[]),
        ("hfil", crate::tex::base::methods::h_fill as _, &[]),
        ("hfilll", crate::tex::base::methods::h_fill as _, &[]),
        (
            "bmod",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed(
                "\\mmlToken{mo}[lspace=\"0.278em\" rspace=\"0.278em\"]{mod}",
            ))],
        ),
        (
            "pmod",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\pod{\\mmlToken{mi}{mod}\\kern 6mu #1}")),
                Arg::Num(1.0),
            ],
        ),
        (
            "mod",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed(
                    "\\mathchoice{\\kern18mu}{\\kern12mu}{\\kern12mu}{\\kern12mu}\\mmlToken{mi}{mod}\\,\\,#1",
                )),
                Arg::Num(1.0),
            ],
        ),
        (
            "pod",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed(
                    "\\mathchoice{\\kern18mu}{\\kern8mu}{\\kern8mu}{\\kern8mu}(#1)",
                )),
                Arg::Num(1.0),
            ],
        ),
        (
            "iff",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\;\\Longleftrightarrow\\;"))],
        ),
        (
            "skew",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("{{#2{#3\\mkern#1mu}\\mkern-#1mu}{}}")),
                Arg::Num(3.0),
            ],
        ),
        (
            "pmb",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\rlap{#1}\\kern1px{#1}")),
                Arg::Num(1.0),
            ],
        ),
        (
            "TeX",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed(
                "T\\kern-.14em\\lower.5ex{E}\\kern-.115em X",
            ))],
        ),
        (
            "LaTeX",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed(
                "L\\kern-.325em\\raise.21em{\\scriptstyle{A}}\\kern-.17em\\TeX",
            ))],
        ),
        ("not", crate::tex::base::methods::not as _, &[]),
        ("dots", crate::tex::base::methods::dots as _, &[]),
        ("space", crate::tex::base::methods::tilde as _, &[]),
        ("\u{a0}", crate::tex::base::methods::tilde as _, &[]),
        (" ", crate::tex::base::methods::tilde as _, &[]),
        ("begin", crate::tex::base::methods::begin_end as _, &[]),
        ("end", crate::tex::base::methods::begin_end as _, &[]),
        ("label", crate::tex::base::methods::handle_label as _, &[]),
        ("ref", crate::tex::base::methods::handle_ref as _, &[]),
        (
            "nonumber",
            crate::tex::base::methods::handle_no_tag as _,
            &[],
        ),
        (
            "newcolumntype",
            crate::tex::base::methods::new_column_type as _,
            &[],
        ),
        (
            "mathchoice",
            crate::tex::base::methods::math_choice as _,
            &[],
        ),
        ("mmlToken", crate::tex::base::methods::mml_token as _, &[]),
    ])
});

/// `lcGreek`.
pub(crate) static LC_GREEK: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("alpha", Some("α"), None),
        ("beta", Some("β"), None),
        ("gamma", Some("γ"), None),
        ("delta", Some("δ"), None),
        ("epsilon", Some("ϵ"), None),
        ("zeta", Some("ζ"), None),
        ("eta", Some("η"), None),
        ("theta", Some("θ"), None),
        ("iota", Some("ι"), None),
        ("kappa", Some("κ"), None),
        ("lambda", Some("λ"), None),
        ("mu", Some("μ"), None),
        ("nu", Some("ν"), None),
        ("xi", Some("ξ"), None),
        ("omicron", Some("ο"), None),
        ("pi", Some("π"), None),
        ("rho", Some("ρ"), None),
        ("sigma", Some("σ"), None),
        ("tau", Some("τ"), None),
        ("upsilon", Some("υ"), None),
        ("phi", Some("ϕ"), None),
        ("chi", Some("χ"), None),
        ("psi", Some("ψ"), None),
        ("omega", Some("ω"), None),
        ("varepsilon", Some("ε"), None),
        ("vartheta", Some("ϑ"), None),
        ("varpi", Some("ϖ"), None),
        ("varrho", Some("ϱ"), None),
        ("varsigma", Some("ς"), None),
        ("varphi", Some("φ"), None),
    ])
});

/// `ucGreek`.
pub(crate) static UC_GREEK: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("Gamma", Some("Γ"), None),
        ("Delta", Some("Δ"), None),
        ("Theta", Some("Θ"), None),
        ("Lambda", Some("Λ"), None),
        ("Xi", Some("Ξ"), None),
        ("Pi", Some("Π"), None),
        ("Sigma", Some("Σ"), None),
        ("Upsilon", Some("Υ"), None),
        ("Phi", Some("Φ"), None),
        ("Psi", Some("Ψ"), None),
        ("Omega", Some("Ω"), None),
    ])
});

/// `mathchar0mi`.
pub(crate) static MATHCHAR0MI: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("AA", Some("Å"), None),
        (
            "S",
            Some("§"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "aleph",
            Some("ℵ"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        ("hbar", Some("ℏ"), Some(&[("variantForm", Arg::Bool(true))])),
        ("imath", Some("ı"), None),
        ("jmath", Some("ȷ"), None),
        ("ell", Some("ℓ"), None),
        (
            "wp",
            Some("℘"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "Re",
            Some("ℜ"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "Im",
            Some("ℑ"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "partial",
            Some("∂"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("italic")))]),
        ),
        (
            "infty",
            Some("∞"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "prime",
            Some("′"),
            Some(&[("variantForm", Arg::Bool(true))]),
        ),
        (
            "emptyset",
            Some("∅"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "nabla",
            Some("∇"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "top",
            Some("⊤"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "bot",
            Some("⊥"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "angle",
            Some("∠"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "triangle",
            Some("△"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "backslash",
            Some("\\"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "forall",
            Some("∀"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "exists",
            Some("∃"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "neg",
            Some("¬"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "lnot",
            Some("¬"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "flat",
            Some("♭"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "natural",
            Some("♮"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "sharp",
            Some("♯"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "clubsuit",
            Some("♣"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "diamondsuit",
            Some("♢"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "heartsuit",
            Some("♡"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
        (
            "spadesuit",
            Some("♠"),
            Some(&[("mathvariant", Arg::Str(Cow::Borrowed("normal")))]),
        ),
    ])
});

/// `mathchar0mo`.
pub(crate) static MATHCHAR0MO: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("surd", Some("√"), Some(&[("symmetric", Arg::Bool(true))])),
        (
            "coprod",
            Some("∐"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        (
            "bigvee",
            Some("⋁"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        (
            "bigwedge",
            Some("⋀"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        (
            "biguplus",
            Some("⨄"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        (
            "bigcap",
            Some("⋂"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        (
            "bigcup",
            Some("⋃"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        ("int", Some("∫"), None),
        (
            "intop",
            Some("∫"),
            Some(&[
                ("movesupsub", Arg::Bool(true)),
                ("movablelimits", Arg::Bool(true)),
            ]),
        ),
        ("iint", Some("∬"), None),
        ("iiint", Some("∭"), None),
        ("prod", Some("∏"), Some(&[("movesupsub", Arg::Bool(true))])),
        ("sum", Some("∑"), Some(&[("movesupsub", Arg::Bool(true))])),
        (
            "bigotimes",
            Some("⨂"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        (
            "bigoplus",
            Some("⨁"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        (
            "bigodot",
            Some("⨀"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        ("oint", Some("∮"), None),
        (
            "ointop",
            Some("∮"),
            Some(&[
                ("movesupsub", Arg::Bool(true)),
                ("movablelimits", Arg::Bool(true)),
            ]),
        ),
        ("oiint", Some("∯"), None),
        ("oiiint", Some("∰"), None),
        (
            "bigsqcup",
            Some("⨆"),
            Some(&[("movesupsub", Arg::Bool(true))]),
        ),
        (
            "smallint",
            Some("∫"),
            Some(&[("largeop", Arg::Bool(false))]),
        ),
        ("triangleleft", Some("◃"), None),
        ("triangleright", Some("▹"), None),
        ("bigtriangleup", Some("△"), None),
        ("bigtriangledown", Some("▽"), None),
        ("wedge", Some("∧"), None),
        ("land", Some("∧"), None),
        ("vee", Some("∨"), None),
        ("lor", Some("∨"), None),
        ("cap", Some("∩"), None),
        ("cup", Some("∪"), None),
        ("ddagger", Some("‡"), None),
        ("dagger", Some("†"), None),
        ("sqcap", Some("⊓"), None),
        ("sqcup", Some("⊔"), None),
        ("uplus", Some("⊎"), None),
        ("amalg", Some("⨿"), None),
        ("diamond", Some("⋄"), None),
        ("bullet", Some("∙"), None),
        ("wr", Some("≀"), None),
        ("div", Some("÷"), None),
        ("odot", Some("⊙"), Some(&[("largeop", Arg::Bool(false))])),
        ("oslash", Some("⊘"), Some(&[("largeop", Arg::Bool(false))])),
        ("otimes", Some("⊗"), Some(&[("largeop", Arg::Bool(false))])),
        ("ominus", Some("⊖"), Some(&[("largeop", Arg::Bool(false))])),
        ("oplus", Some("⊕"), Some(&[("largeop", Arg::Bool(false))])),
        ("mp", Some("∓"), None),
        ("pm", Some("±"), None),
        ("circ", Some("∘"), None),
        ("bigcirc", Some("◯"), None),
        ("setminus", Some("∖"), None),
        ("cdot", Some("⋅"), None),
        ("ast", Some("∗"), None),
        ("times", Some("×"), None),
        ("star", Some("⋆"), None),
        ("propto", Some("∝"), None),
        ("sqsubseteq", Some("⊑"), None),
        ("sqsupseteq", Some("⊒"), None),
        ("parallel", Some("∥"), None),
        ("mid", Some("∣"), None),
        ("dashv", Some("⊣"), None),
        ("vdash", Some("⊢"), None),
        ("leq", Some("≤"), None),
        ("le", Some("≤"), None),
        ("geq", Some("≥"), None),
        ("ge", Some("≥"), None),
        ("lt", Some("<"), None),
        ("gt", Some(">"), None),
        ("succ", Some("≻"), None),
        ("prec", Some("≺"), None),
        ("approx", Some("≈"), None),
        ("succeq", Some("⪰"), None),
        ("preceq", Some("⪯"), None),
        ("supset", Some("⊃"), None),
        ("subset", Some("⊂"), None),
        ("supseteq", Some("⊇"), None),
        ("subseteq", Some("⊆"), None),
        ("in", Some("∈"), None),
        ("ni", Some("∋"), None),
        ("notin", Some("∉"), None),
        ("owns", Some("∋"), None),
        ("gg", Some("≫"), None),
        ("ll", Some("≪"), None),
        ("sim", Some("∼"), None),
        ("simeq", Some("≃"), None),
        ("perp", Some("⟂"), None),
        ("equiv", Some("≡"), None),
        ("asymp", Some("≍"), None),
        ("smile", Some("⌣"), None),
        ("frown", Some("⌢"), None),
        ("ne", Some("≠"), None),
        ("neq", Some("≠"), None),
        ("cong", Some("≅"), None),
        ("doteq", Some("≐"), None),
        ("bowtie", Some("⋈"), None),
        ("models", Some("⊧"), None),
        ("notChar", Some("⧸"), None),
        ("Leftrightarrow", Some("⇔"), None),
        ("Leftarrow", Some("⇐"), None),
        ("Rightarrow", Some("⇒"), None),
        ("leftrightarrow", Some("↔"), None),
        ("leftarrow", Some("←"), None),
        ("gets", Some("←"), None),
        ("rightarrow", Some("→"), None),
        ("to", Some("→"), Some(&[("accent", Arg::Bool(false))])),
        ("mapsto", Some("↦"), None),
        ("leftharpoonup", Some("↼"), None),
        ("leftharpoondown", Some("↽"), None),
        ("rightharpoonup", Some("⇀"), None),
        ("rightharpoondown", Some("⇁"), None),
        ("nearrow", Some("↗"), None),
        ("searrow", Some("↘"), None),
        ("nwarrow", Some("↖"), None),
        ("swarrow", Some("↙"), None),
        ("rightleftharpoons", Some("⇌"), None),
        ("hookrightarrow", Some("↪"), None),
        ("hookleftarrow", Some("↩"), None),
        ("longleftarrow", Some("⟵"), None),
        ("Longleftarrow", Some("⟸"), None),
        ("longrightarrow", Some("⟶"), None),
        ("Longrightarrow", Some("⟹"), None),
        ("Longleftrightarrow", Some("⟺"), None),
        ("longleftrightarrow", Some("⟷"), None),
        ("longmapsto", Some("⟼"), None),
        ("ldots", Some("…"), None),
        ("cdots", Some("⋯"), None),
        ("vdots", Some("⋮"), None),
        ("ddots", Some("⋱"), None),
        ("iddots", Some("⋰"), None),
        ("dotsc", Some("…"), None),
        ("dotsb", Some("⋯"), None),
        ("dotsm", Some("⋯"), None),
        ("dotsi", Some("⋯"), None),
        ("dotso", Some("…"), None),
        ("ldotp", Some("."), Some(&[("texClass", Arg::Num(6.0))])),
        ("cdotp", Some("⋅"), Some(&[("texClass", Arg::Num(6.0))])),
        ("colon", Some(":"), Some(&[("texClass", Arg::Num(6.0))])),
    ])
});

/// `mathchar7`.
pub(crate) static MATHCHAR7: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("_", Some("_"), None),
        ("#", Some("#"), None),
        ("$", Some("$"), None),
        ("%", Some("%"), None),
        ("&", Some("&"), None),
        ("And", Some("&"), None),
    ])
});

/// `environment`.
pub(crate) static ENVIRONMENT: LazyLock<HashMap<&'static str, EnvMacro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "displaymath",
            crate::tex::base::methods::equation as _,
            &[Arg::Null, Arg::Bool(false)],
        ),
        (
            "math",
            crate::tex::base::methods::equation as _,
            &[Arg::Null, Arg::Bool(false), Arg::Bool(false)],
        ),
        ("array", crate::tex::base::methods::aligned_array as _, &[]),
        (
            "darray",
            crate::tex::base::methods::aligned_array as _,
            &[Arg::Null, Arg::Str(Cow::Borrowed("D"))],
        ),
        (
            "equation",
            crate::tex::base::methods::equation as _,
            &[Arg::Null, Arg::Bool(true)],
        ),
        (
            "eqnarray",
            crate::tex::base::methods::eqn_array as _,
            &[
                Arg::Null,
                Arg::Bool(true),
                Arg::Bool(true),
                Arg::Str(Cow::Borrowed("rcl")),
                Arg::Str(Cow::Borrowed("bmt")),
                Arg::Str(Cow::Borrowed("0em 0.278em")),
                Arg::Str(Cow::Borrowed(".5em")),
            ],
        ),
        (
            "indentalign",
            crate::tex::base::methods::indent_align as _,
            &[],
        ),
    ])
});

/// `remap`.
pub(crate) static REMAP: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("-", Some("−"), None),
        ("*", Some("∗"), None),
        ("`", Some("‘"), None),
    ])
});

/// `not_remap`.
pub(crate) static NOT_REMAP: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("←", Some("↚"), None),
        ("→", Some("↛"), None),
        ("↔", Some("↮"), None),
        ("⇐", Some("⇍"), None),
        ("⇒", Some("⇏"), None),
        ("⇔", Some("⇎"), None),
        ("∈", Some("∉"), None),
        ("∋", Some("∌"), None),
        ("∣", Some("∤"), None),
        ("∥", Some("∦"), None),
        ("∼", Some("≁"), None),
        ("~", Some("≁"), None),
        ("≃", Some("≄"), None),
        ("≅", Some("≇"), None),
        ("≈", Some("≉"), None),
        ("≍", Some("≭"), None),
        ("=", Some("≠"), None),
        ("≡", Some("≢"), None),
        ("<", Some("≮"), None),
        (">", Some("≯"), None),
        ("≤", Some("≰"), None),
        ("≥", Some("≱"), None),
        ("≲", Some("≴"), None),
        ("≳", Some("≵"), None),
        ("≶", Some("≸"), None),
        ("≷", Some("≹"), None),
        ("≺", Some("⊀"), None),
        ("≻", Some("⊁"), None),
        ("⊂", Some("⊄"), None),
        ("⊃", Some("⊅"), None),
        ("⊆", Some("⊈"), None),
        ("⊇", Some("⊉"), None),
        ("⊢", Some("⊬"), None),
        ("⊨", Some("⊭"), None),
        ("⊩", Some("⊮"), None),
        ("⊫", Some("⊯"), None),
        ("≼", Some("⋠"), None),
        ("≽", Some("⋡"), None),
        ("⊑", Some("⋢"), None),
        ("⊒", Some("⋣"), None),
        ("⊲", Some("⋪"), None),
        ("⊳", Some("⋫"), None),
        ("⊴", Some("⋬"), None),
        ("⊵", Some("⋭"), None),
        ("∃", Some("∄"), None),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(RegExpMap::new(
        "command",
        crate::tex::parse_methods::control_sequence,
        |t| t.starts_with('\\'),
    )));
    r.register(Rc::new(MacroMap::new("special", Some(&*SPECIAL))));
    r.register(Rc::new(DelimiterMap(CharacterMap::new(
        "delimiter",
        Some(crate::tex::parse_methods::delimiter),
        Some(&*DELIMITER),
    ))));
    r.register(Rc::new(CommandMap::new("macros", Some(&*MACROS))));
    r.register(Rc::new(CharacterMap::new(
        "lcGreek",
        Some(crate::tex::parse_methods::lc_greek),
        Some(&*LC_GREEK),
    )));
    r.register(Rc::new(CharacterMap::new(
        "ucGreek",
        Some(crate::tex::parse_methods::uc_greek),
        Some(&*UC_GREEK),
    )));
    r.register(Rc::new(CharacterMap::new(
        "mathchar0mi",
        Some(crate::tex::parse_methods::mathchar0mi),
        Some(&*MATHCHAR0MI),
    )));
    r.register(Rc::new(CharacterMap::new(
        "mathchar0mo",
        Some(crate::tex::parse_methods::mathchar0mo),
        Some(&*MATHCHAR0MO),
    )));
    r.register(Rc::new(CharacterMap::new(
        "mathchar7",
        Some(crate::tex::parse_methods::mathchar7),
        Some(&*MATHCHAR7),
    )));
    r.register(Rc::new(EnvironmentMap::new(
        "environment",
        crate::tex::parse_methods::environment,
        Some(&*ENVIRONMENT),
    )));
    r.register(Rc::new(CharacterMap::new("remap", None, Some(&*REMAP))));
    r.register(Rc::new(CharacterMap::new(
        "not_remap",
        None,
        Some(&*NOT_REMAP),
    )));
}
