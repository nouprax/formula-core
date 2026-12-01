//! The token maps of MathJax's `html` package, generated from MathJax
//! 4.1.3 by `scripts/gen-tex-maps.mjs`; do not edit.

#![allow(clippy::all, unused_imports)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use crate::tex::map_handler::MapHandler;
use crate::tex::token::{Macro, Token};
use crate::tex::token_map::*;
use crate::tex::types::Arg;

/// `html_macros`.
pub(crate) static HTML_MACROS: MacroTable<MacroMethod> = &[
    (
        "data",
        crate::tex::types::deep!(crate::tex::html::methods::data),
        &[],
    ),
    (
        "href",
        crate::tex::types::deep!(crate::tex::html::methods::href),
        &[],
    ),
    (
        "class",
        crate::tex::types::deep!(crate::tex::html::methods::class),
        &[],
    ),
    (
        "style",
        crate::tex::types::deep!(crate::tex::html::methods::style),
        &[],
    ),
    (
        "cssId",
        crate::tex::types::deep!(crate::tex::html::methods::id),
        &[],
    ),
];

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("html_macros", Some(&HTML_MACROS))));
}
