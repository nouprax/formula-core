//! The token maps of MathJax's `bbm` package, generated from MathJax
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

/// `bbm`.
pub(crate) static BBM: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "mathversion",
            crate::tex::bbm::configuration::change_bold as _,
            &[],
        ),
        (
            "mathbbm",
            crate::tex::bbm::configuration::choose_font as _,
            &[
                Arg::Str(Cow::Borrowed("-bbm-normal")),
                Arg::Str(Cow::Borrowed("-bbm-bold")),
            ],
        ),
        (
            "mathbbmss",
            crate::tex::bbm::configuration::choose_font as _,
            &[
                Arg::Str(Cow::Borrowed("-bbm-sans-serif")),
                Arg::Str(Cow::Borrowed("-bbm-sans-serif-bold")),
            ],
        ),
        (
            "mathbbmtt",
            crate::tex::base::methods::math_font as _,
            &[Arg::Str(Cow::Borrowed("-bbm-monospace"))],
        ),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("bbm", Some(&*BBM))));
}
