//! The token maps of MathJax's `cases` package, generated from MathJax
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

/// `cases-macros`.
pub(crate) static CASES_MACROS: LazyLock<HashMap<&'static str, Macro>> =
    LazyLock::new(|| macro_map(&[("&", crate::tex::cases::configuration::entry as _, &[])]));

/// `cases-env`.
pub(crate) static CASES_ENV: LazyLock<HashMap<&'static str, EnvMacro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "numcases",
            crate::tex::cases::configuration::num_cases as _,
            &[Arg::Str(Cow::Borrowed("cases"))],
        ),
        (
            "subnumcases",
            crate::tex::cases::configuration::num_cases as _,
            &[Arg::Str(Cow::Borrowed("cases"))],
        ),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(MacroMap::new("cases-macros", Some(&*CASES_MACROS))));
    r.register(Rc::new(EnvironmentMap::new(
        "cases-env",
        crate::tex::cases::configuration::environment,
        Some(&*CASES_ENV),
    )));
}
