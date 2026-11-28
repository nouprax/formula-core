//! The token maps of MathJax's `action` package, generated from MathJax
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

/// `action-macros`.
pub(crate) static ACTION_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "toggle",
            crate::tex::action::configuration::toggle as _,
            &[],
        ),
        (
            "mathtip",
            crate::tex::action::configuration::mathtip as _,
            &[],
        ),
        (
            "texttip",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\mathtip{#1}{\\text{#2}}")),
                Arg::Num(2.0),
            ],
        ),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new(
        "action-macros",
        Some(&*ACTION_MACROS),
    )));
}
