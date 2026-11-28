//! The token maps of MathJax's `extpfeil` package, generated from MathJax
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

/// `extpfeil`.
pub(crate) static EXTPFEIL: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "xtwoheadrightarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8608.0), Arg::Num(12.0), Arg::Num(16.0)],
        ),
        (
            "xtwoheadleftarrow",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8606.0), Arg::Num(17.0), Arg::Num(13.0)],
        ),
        (
            "xmapsto",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8614.0), Arg::Num(6.0), Arg::Num(7.0)],
        ),
        (
            "xlongequal",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(61.0), Arg::Num(7.0), Arg::Num(7.0)],
        ),
        (
            "xtofrom",
            crate::tex::ams::methods::x_arrow as _,
            &[Arg::Num(8644.0), Arg::Num(12.0), Arg::Num(12.0)],
        ),
        (
            "Newextarrow",
            crate::tex::extpfeil::configuration::new_ext_arrow as _,
            &[],
        ),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("extpfeil", Some(&*EXTPFEIL))));
}
