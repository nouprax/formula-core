//! The token maps of MathJax's `gensymb` package, generated from MathJax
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

/// `gensymb-symbols`.
pub(crate) static GENSYMB_SYMBOLS: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("ohm", Some("Ω"), None),
        ("degree", Some("°"), None),
        ("celsius", Some("℃"), None),
        ("perthousand", Some("‰"), None),
        ("micro", Some("µ"), None),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CharacterMap::new(
        "gensymb-symbols",
        Some(crate::tex::gensymb::configuration::mathchar_unit),
        Some(&*GENSYMB_SYMBOLS),
    )));
}
