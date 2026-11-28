//! The token maps of MathJax's `begingroup` package, generated from MathJax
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

/// `begingroup`.
pub(crate) static BEGINGROUP: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "begingroup",
            crate::tex::begingroup::methods::begingroup as _,
            &[],
        ),
        (
            "endgroup",
            crate::tex::begingroup::methods::endgroup as _,
            &[],
        ),
        ("global", crate::tex::begingroup::methods::global as _, &[]),
        (
            "gdef",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\global\\def"))],
        ),
        (
            "begingroupReset",
            crate::tex::begingroup::methods::reset as _,
            &[],
        ),
        (
            "begingroupSandbox",
            crate::tex::begingroup::methods::sandbox as _,
            &[],
        ),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("begingroup", Some(&*BEGINGROUP))));
}
