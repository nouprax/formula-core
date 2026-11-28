//! The token maps of MathJax's `units` package, generated from MathJax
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

/// `units`.
pub(crate) static UNITS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        ("units", crate::tex::units::configuration::unit as _, &[]),
        (
            "unitfrac",
            crate::tex::units::configuration::unit_frac as _,
            &[],
        ),
        (
            "nicefrac",
            crate::tex::units::configuration::nice_frac as _,
            &[],
        ),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("units", Some(&*UNITS))));
}
