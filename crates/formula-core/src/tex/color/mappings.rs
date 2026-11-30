//! The token maps of MathJax's `color` package, generated from MathJax
//! 4.1.3 by `scripts/gen-tex-maps.mjs`; do not edit.

#![allow(clippy::all, unused_imports)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use crate::tex::map_handler::MapHandler;
use crate::tex::token::{Macro, Token};
use crate::tex::token_map::*;
use crate::tex::types::Arg;

/// `color`.
pub(crate) static COLOR: MacroTable<MacroMethod> = &[
    ("color", crate::tex::color::methods::color as _, &[]),
    (
        "textcolor",
        crate::tex::types::deep!(crate::tex::color::methods::text_color),
        &[],
    ),
    (
        "definecolor",
        crate::tex::color::methods::define_color as _,
        &[],
    ),
    (
        "colorbox",
        crate::tex::types::deep!(crate::tex::color::methods::color_box),
        &[],
    ),
    (
        "fcolorbox",
        crate::tex::types::deep!(crate::tex::color::methods::f_color_box),
        &[],
    ),
];

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("color", Some(&COLOR))));
}
