//! The token maps of MathJax's `html` package, generated from MathJax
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

/// `html_macros`.
pub(crate) static HTML_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        ("data", crate::tex::html::methods::data as _, &[]),
        ("href", crate::tex::html::methods::href as _, &[]),
        ("class", crate::tex::html::methods::class as _, &[]),
        ("style", crate::tex::html::methods::style as _, &[]),
        ("cssId", crate::tex::html::methods::id as _, &[]),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("html_macros", Some(&*HTML_MACROS))));
}
