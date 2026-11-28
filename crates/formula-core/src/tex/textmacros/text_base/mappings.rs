//! The token maps of MathJax's `text-base` package, generated from MathJax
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

/// `text-special`.
pub(crate) static TEXT_SPECIAL: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        ("$", crate::tex::textmacros::methods::math as _, &[]),
        ("%", crate::tex::textmacros::methods::comment as _, &[]),
        (
            "^",
            crate::tex::textmacros::methods::math_mode_only as _,
            &[],
        ),
        (
            "_",
            crate::tex::textmacros::methods::math_mode_only as _,
            &[],
        ),
        ("&", crate::tex::textmacros::methods::misplaced as _, &[]),
        ("#", crate::tex::textmacros::methods::misplaced as _, &[]),
        ("~", crate::tex::textmacros::methods::tilde as _, &[]),
        (" ", crate::tex::textmacros::methods::space as _, &[]),
        ("\t", crate::tex::textmacros::methods::space as _, &[]),
        ("\r", crate::tex::textmacros::methods::space as _, &[]),
        ("\n", crate::tex::textmacros::methods::space as _, &[]),
        ("\u{a0}", crate::tex::textmacros::methods::tilde as _, &[]),
        ("{", crate::tex::textmacros::methods::open_brace as _, &[]),
        ("}", crate::tex::textmacros::methods::close_brace as _, &[]),
        ("`", crate::tex::textmacros::methods::open_quote as _, &[]),
        ("'", crate::tex::textmacros::methods::close_quote as _, &[]),
    ])
});

/// `text-macros`.
pub(crate) static TEXT_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        ("(", crate::tex::textmacros::methods::math as _, &[]),
        ("$", crate::tex::textmacros::methods::self_quote as _, &[]),
        ("_", crate::tex::textmacros::methods::self_quote as _, &[]),
        ("%", crate::tex::textmacros::methods::self_quote as _, &[]),
        ("{", crate::tex::textmacros::methods::self_quote as _, &[]),
        ("}", crate::tex::textmacros::methods::self_quote as _, &[]),
        (" ", crate::tex::textmacros::methods::self_quote as _, &[]),
        ("&", crate::tex::textmacros::methods::self_quote as _, &[]),
        ("#", crate::tex::textmacros::methods::self_quote as _, &[]),
        (
            "\\",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("$\\\\$"))],
        ),
        (
            "'",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("´"))],
        ),
        (
            "’",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("´"))],
        ),
        (
            "`",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("`"))],
        ),
        (
            "‘",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("`"))],
        ),
        (
            "^",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("^"))],
        ),
        (
            "\"",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("¨"))],
        ),
        (
            "~",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("~"))],
        ),
        (
            "=",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("¯"))],
        ),
        (
            ".",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("˙"))],
        ),
        (
            "u",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("˘"))],
        ),
        (
            "v",
            crate::tex::textmacros::methods::accent as _,
            &[Arg::Str(Cow::Borrowed("ˇ"))],
        ),
        ("emph", crate::tex::textmacros::methods::emph as _, &[]),
        (
            "rm",
            crate::tex::textmacros::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("normal"))],
        ),
        (
            "mit",
            crate::tex::textmacros::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("italic"))],
        ),
        (
            "oldstyle",
            crate::tex::textmacros::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-oldstyle"))],
        ),
        (
            "cal",
            crate::tex::textmacros::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-calligraphic"))],
        ),
        (
            "it",
            crate::tex::textmacros::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("-tex-mathit"))],
        ),
        (
            "bf",
            crate::tex::textmacros::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("bold"))],
        ),
        (
            "sf",
            crate::tex::textmacros::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("sans-serif"))],
        ),
        (
            "tt",
            crate::tex::textmacros::methods::set_font as _,
            &[Arg::Str(Cow::Borrowed("monospace"))],
        ),
        (
            "frak",
            crate::tex::textmacros::methods::text_font as _,
            &[Arg::Str(Cow::Borrowed("fraktur"))],
        ),
        (
            "Bbb",
            crate::tex::textmacros::methods::text_font as _,
            &[Arg::Str(Cow::Borrowed("double-struck"))],
        ),
        (
            "Tiny",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(0.5)],
        ),
        (
            "tiny",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(0.6)],
        ),
        (
            "scriptsize",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(0.7)],
        ),
        (
            "SMALL",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(0.7)],
        ),
        (
            "Small",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(0.8)],
        ),
        (
            "footnotesize",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(0.8)],
        ),
        (
            "small",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(0.9)],
        ),
        (
            "normalsize",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(1.0)],
        ),
        (
            "large",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(1.095)],
        ),
        (
            "Large",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(1.2)],
        ),
        (
            "LARGE",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(1.44)],
        ),
        (
            "huge",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(1.73)],
        ),
        (
            "Huge",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(2.07)],
        ),
        (
            "HUGE",
            crate::tex::textmacros::methods::set_size as _,
            &[Arg::Num(2.49)],
        ),
        (
            "textnormal",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("{\\rm #1}")), Arg::Num(1.0)],
        ),
        (
            "textup",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("{\\rm #1}")), Arg::Num(1.0)],
        ),
        (
            "textrm",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("{\\rm #1}")), Arg::Num(1.0)],
        ),
        (
            "textit",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("{\\it #1}")), Arg::Num(1.0)],
        ),
        (
            "textbf",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("{\\bf #1}")), Arg::Num(1.0)],
        ),
        (
            "textsf",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("{\\sf #1}")), Arg::Num(1.0)],
        ),
        (
            "texttt",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("{\\tt #1}")), Arg::Num(1.0)],
        ),
        (
            "dagger",
            crate::tex::textmacros::methods::insert as _,
            &[Arg::Str(Cow::Borrowed("†"))],
        ),
        (
            "ddagger",
            crate::tex::textmacros::methods::insert as _,
            &[Arg::Str(Cow::Borrowed("‡"))],
        ),
        (
            "S",
            crate::tex::textmacros::methods::insert as _,
            &[Arg::Str(Cow::Borrowed("§"))],
        ),
        (
            "AA",
            crate::tex::textmacros::methods::insert as _,
            &[Arg::Str(Cow::Borrowed("Å"))],
        ),
        (
            "ldots",
            crate::tex::textmacros::methods::insert as _,
            &[Arg::Str(Cow::Borrowed("…"))],
        ),
        (
            "vdots",
            crate::tex::textmacros::methods::insert as _,
            &[Arg::Str(Cow::Borrowed("⋮"))],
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
        ("hskip", crate::tex::base::methods::hskip as _, &[]),
        ("hspace", crate::tex::base::methods::hskip as _, &[]),
        ("kern", crate::tex::base::methods::hskip as _, &[]),
        ("mskip", crate::tex::base::methods::hskip as _, &[]),
        ("mspace", crate::tex::base::methods::hskip as _, &[]),
        ("mkern", crate::tex::base::methods::hskip as _, &[]),
        ("rule", crate::tex::base::methods::rule as _, &[]),
        ("Rule", crate::tex::base::methods::rule_box as _, &[]),
        (
            "Space",
            crate::tex::base::methods::rule_box as _,
            &[Arg::Str(Cow::Borrowed("blank"))],
        ),
        (
            "color",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "textcolor",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "colorbox",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "fcolorbox",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "href",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "style",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "class",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "data",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "cssId",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "unicode",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "U",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "char",
            crate::tex::textmacros::methods::check_autoload as _,
            &[],
        ),
        (
            "ref",
            crate::tex::base::methods::handle_ref as _,
            &[Arg::Bool(false)],
        ),
        (
            "eqref",
            crate::tex::base::methods::handle_ref as _,
            &[Arg::Bool(true)],
        ),
        (
            "underline",
            crate::tex::base::methods::under_over as _,
            &[Arg::Str(Cow::Borrowed("2015"))],
        ),
        ("llap", crate::tex::base::methods::lap as _, &[]),
        ("rlap", crate::tex::base::methods::lap as _, &[]),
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
        ("mmlToken", crate::tex::base::methods::mml_token as _, &[]),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(RegExpMap::new(
        "command",
        crate::tex::parse_methods::control_sequence,
        |t| t.starts_with('\\'),
    )));
    r.register(Rc::new(MacroMap::new("text-special", Some(&*TEXT_SPECIAL))));
    r.register(Rc::new(CommandMap::new("text-macros", Some(&*TEXT_MACROS))));
}
