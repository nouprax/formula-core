//! The token maps of MathJax's `empheq` package, generated from MathJax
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

/// `empheq-macros`.
pub(crate) static EMPHEQ_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "empheqlbrace",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("{"))],
        ),
        (
            "empheqrbrace",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("}"))],
        ),
        (
            "empheqlbrack",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("["))],
        ),
        (
            "empheqrbrack",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("]"))],
        ),
        (
            "empheqlangle",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⟨"))],
        ),
        (
            "empheqrangle",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⟩"))],
        ),
        (
            "empheqlparen",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("("))],
        ),
        (
            "empheqrparen",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed(")"))],
        ),
        (
            "empheqlvert",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("|"))],
        ),
        (
            "empheqrvert",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("|"))],
        ),
        (
            "empheqlVert",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("‖"))],
        ),
        (
            "empheqrVert",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("‖"))],
        ),
        (
            "empheqlfloor",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⌊"))],
        ),
        (
            "empheqrfloor",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⌋"))],
        ),
        (
            "empheqlceil",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⌈"))],
        ),
        (
            "empheqrceil",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⌉"))],
        ),
        (
            "empheqbiglbrace",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("{"))],
        ),
        (
            "empheqbigrbrace",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("}"))],
        ),
        (
            "empheqbiglbrack",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("["))],
        ),
        (
            "empheqbigrbrack",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("]"))],
        ),
        (
            "empheqbiglangle",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⟨"))],
        ),
        (
            "empheqbigrangle",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⟩"))],
        ),
        (
            "empheqbiglparen",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("("))],
        ),
        (
            "empheqbigrparen",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed(")"))],
        ),
        (
            "empheqbiglvert",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("|"))],
        ),
        (
            "empheqbigrvert",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("|"))],
        ),
        (
            "empheqbiglVert",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("‖"))],
        ),
        (
            "empheqbigrVert",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("‖"))],
        ),
        (
            "empheqbiglfloor",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⌊"))],
        ),
        (
            "empheqbigrfloor",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⌋"))],
        ),
        (
            "empheqbiglceil",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⌈"))],
        ),
        (
            "empheqbigrceil",
            crate::tex::empheq::configuration::empheq_mo as _,
            &[Arg::Str(Cow::Borrowed("⌉"))],
        ),
        (
            "empheql",
            crate::tex::empheq::configuration::empheq_delim as _,
            &[],
        ),
        (
            "empheqr",
            crate::tex::empheq::configuration::empheq_delim as _,
            &[],
        ),
        (
            "empheqbigl",
            crate::tex::empheq::configuration::empheq_delim as _,
            &[],
        ),
        (
            "empheqbigr",
            crate::tex::empheq::configuration::empheq_delim as _,
            &[],
        ),
    ])
});

/// `empheq-env`.
pub(crate) static EMPHEQ_ENV: LazyLock<HashMap<&'static str, EnvMacro>> = LazyLock::new(|| {
    macro_map(&[(
        "empheq",
        crate::tex::empheq::configuration::empheq as _,
        &[Arg::Str(Cow::Borrowed("empheq"))],
    )])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new(
        "empheq-macros",
        Some(&*EMPHEQ_MACROS),
    )));
    r.register(Rc::new(EnvironmentMap::new(
        "empheq-env",
        crate::tex::parse_methods::environment,
        Some(&*EMPHEQ_ENV),
    )));
}
