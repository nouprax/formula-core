//! The token maps of MathJax's `newcommand` package, generated from MathJax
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

/// `Newcommand-macros`.
pub(crate) static NEWCOMMAND_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "newcommand",
            crate::tex::newcommand::methods::new_command as _,
            &[],
        ),
        (
            "renewcommand",
            crate::tex::newcommand::methods::new_command as _,
            &[],
        ),
        (
            "newenvironment",
            crate::tex::newcommand::methods::new_environment as _,
            &[],
        ),
        (
            "renewenvironment",
            crate::tex::newcommand::methods::new_environment as _,
            &[],
        ),
        ("def", crate::tex::newcommand::methods::macro_def as _, &[]),
        ("let", crate::tex::newcommand::methods::r#let as _, &[]),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new(
        "Newcommand-macros",
        Some(&*NEWCOMMAND_MACROS),
    )));
}
