//! The token maps of MathJax's `fontsizev3` package, generated from MathJax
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

/// `fontsizev3-macros`.
pub(crate) static FONTSIZEV3_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "tiny",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.5)],
        ),
        (
            "Tiny",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.6)],
        ),
        (
            "scriptsize",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.7)],
        ),
        (
            "small",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(0.85)],
        ),
        (
            "normalsize",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(1.0)],
        ),
        (
            "large",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(1.2)],
        ),
        (
            "Large",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(1.44)],
        ),
        (
            "LARGE",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(1.73)],
        ),
        (
            "huge",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(2.07)],
        ),
        (
            "Huge",
            crate::tex::base::methods::set_size as _,
            &[Arg::Num(2.49)],
        ),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new(
        "fontsizev3-macros",
        Some(&*FONTSIZEV3_MACROS),
    )));
}
