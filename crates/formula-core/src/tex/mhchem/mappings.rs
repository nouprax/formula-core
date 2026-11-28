//! The token maps of MathJax's `mhchem` package, generated from MathJax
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

/// `mhchem`.
pub(crate) static MHCHEM: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "ce",
            crate::tex::mhchem::configuration::machine as _,
            &[Arg::Str(Cow::Borrowed("ce"))],
        ),
        (
            "pu",
            crate::tex::mhchem::configuration::machine as _,
            &[Arg::Str(Cow::Borrowed("pu"))],
        ),
        (
            "mhchemxrightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(58409.0), Arg::Num(5.0), Arg::Num(9.0)],
        ),
        (
            "mhchemxleftarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(58408.0), Arg::Num(9.0), Arg::Num(5.0)],
        ),
        (
            "mhchemxleftrightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(58410.0), Arg::Num(9.0), Arg::Num(9.0)],
        ),
        (
            "mhchemxleftrightarrows",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(58411.0), Arg::Num(9.0), Arg::Num(9.0)],
        ),
        (
            "mhchemxrightleftharpoons",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(58376.0), Arg::Num(5.0), Arg::Num(9.0)],
        ),
        (
            "mhchemxRightleftharpoons",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(58377.0), Arg::Num(5.0), Arg::Num(9.0)],
        ),
        (
            "mhchemxLeftrightharpoons",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(58378.0), Arg::Num(9.0), Arg::Num(11.0)],
        ),
    ])
});

/// `mhchem-chars`.
pub(crate) static MHCHEM_CHARS: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        (
            "tripledash",
            Some("\u{e410}"),
            Some(&[("stretchy", Arg::Bool(false))]),
        ),
        (
            "mhchemBondTD",
            Some("\u{e411}"),
            Some(&[("stretchy", Arg::Bool(false))]),
        ),
        (
            "mhchemBondTDD",
            Some("\u{e412}"),
            Some(&[("stretchy", Arg::Bool(false))]),
        ),
        (
            "mhchemBondDTD",
            Some("\u{e413}"),
            Some(&[("stretchy", Arg::Bool(false))]),
        ),
        ("mhchemlongleftarrow", Some("\u{e428}"), None),
        ("mhchemlongrightarrow", Some("\u{e429}"), None),
        ("mhchemlongleftrightarrow", Some("\u{e42a}"), None),
        ("mhchemlongrightleftharpoons", Some("\u{e408}"), None),
        ("mhchemlongRightleftharpoons", Some("\u{e409}"), None),
        ("mhchemlongLeftrightharpoons", Some("\u{e40a}"), None),
        ("mhchemlongleftrightarrows", Some("\u{e42b}"), None),
        ("mhchemrightarrow", Some("\u{e42d}"), None),
        ("mhchemleftarrow", Some("\u{e42c}"), None),
        ("mhchemleftrightarrow", Some("\u{e42e}"), None),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("mhchem", Some(&*MHCHEM))));
    r.register(Rc::new(CharacterMap::new(
        "mhchem-chars",
        Some(crate::tex::mhchem::configuration::relmo),
        Some(&*MHCHEM_CHARS),
    )));
}
