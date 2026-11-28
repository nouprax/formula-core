//! The token maps of MathJax's `centernot` package, generated from MathJax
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

/// `centernot`.
pub(crate) static CENTERNOT: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "centerOver",
            crate::tex::centernot::configuration::center_over as _,
            &[],
        ),
        (
            "centernot",
            crate::tex::base::methods::r#macro as _,
            &[
                Arg::Str(Cow::Borrowed("\\centerOver{#1}{{⧸}}")),
                Arg::Num(1.0),
            ],
        ),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("centernot", Some(&*CENTERNOT))));
}
