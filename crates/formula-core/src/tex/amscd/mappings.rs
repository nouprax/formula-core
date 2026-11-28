//! The token maps of MathJax's `amscd` package, generated from MathJax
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

/// `amscd_special`.
pub(crate) static AMSCD_SPECIAL: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| macro_map(&[("@", crate::tex::amscd::methods::arrow as _, &[])]));

/// `amscd_macros`.
pub(crate) static AMSCD_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "minCDarrowwidth",
            crate::tex::amscd::methods::min_c_darrowwidth as _,
            &[],
        ),
        (
            "minCDarrowheight",
            crate::tex::amscd::methods::min_c_darrowheight as _,
            &[],
        ),
    ])
});

/// `amscd_environment`.
pub(crate) static AMSCD_ENVIRONMENT: LazyLock<HashMap<&'static str, EnvMacro>> =
    LazyLock::new(|| macro_map(&[("CD", crate::tex::amscd::methods::cd as _, &[])]));

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(MacroMap::new(
        "amscd_special",
        Some(&*AMSCD_SPECIAL),
    )));
    r.register(Rc::new(CommandMap::new(
        "amscd_macros",
        Some(&*AMSCD_MACROS),
    )));
    r.register(Rc::new(EnvironmentMap::new(
        "amscd_environment",
        crate::tex::parse_methods::environment,
        Some(&*AMSCD_ENVIRONMENT),
    )));
}
