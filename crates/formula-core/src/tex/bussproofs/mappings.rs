//! The token maps of MathJax's `bussproofs` package, generated from MathJax
//! 4.1.3 by `scripts/gen-tex-maps.mjs`; do not edit.

#![allow(clippy::all, unused_imports)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use crate::tex::map_handler::MapHandler;
use crate::tex::token::{Macro, Token};
use crate::tex::token_map::*;
use crate::tex::types::Arg;

/// `Bussproofs-macros`.
pub(crate) static BUSSPROOFS_MACROS: MacroTable<MacroMethod> = &[
    (
        "AxiomC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::axiom),
        &[],
    ),
    (
        "UnaryInfC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference),
        &[Arg::Num(1.0)],
    ),
    (
        "BinaryInfC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference),
        &[Arg::Num(2.0)],
    ),
    (
        "TrinaryInfC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference),
        &[Arg::Num(3.0)],
    ),
    (
        "QuaternaryInfC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference),
        &[Arg::Num(4.0)],
    ),
    (
        "QuinaryInfC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference),
        &[Arg::Num(5.0)],
    ),
    (
        "RightLabel",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::label),
        &[Arg::Str(Cow::Borrowed("right"))],
    ),
    (
        "LeftLabel",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::label),
        &[Arg::Str(Cow::Borrowed("left"))],
    ),
    (
        "AXC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::axiom),
        &[],
    ),
    (
        "UIC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference),
        &[Arg::Num(1.0)],
    ),
    (
        "BIC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference),
        &[Arg::Num(2.0)],
    ),
    (
        "TIC",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference),
        &[Arg::Num(3.0)],
    ),
    (
        "RL",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::label),
        &[Arg::Str(Cow::Borrowed("right"))],
    ),
    (
        "LL",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::label),
        &[Arg::Str(Cow::Borrowed("left"))],
    ),
    (
        "noLine",
        crate::tex::bussproofs::methods::set_line as _,
        &[Arg::Str(Cow::Borrowed("none")), Arg::Bool(false)],
    ),
    (
        "singleLine",
        crate::tex::bussproofs::methods::set_line as _,
        &[Arg::Str(Cow::Borrowed("solid")), Arg::Bool(false)],
    ),
    (
        "solidLine",
        crate::tex::bussproofs::methods::set_line as _,
        &[Arg::Str(Cow::Borrowed("solid")), Arg::Bool(false)],
    ),
    (
        "dashedLine",
        crate::tex::bussproofs::methods::set_line as _,
        &[Arg::Str(Cow::Borrowed("dashed")), Arg::Bool(false)],
    ),
    (
        "alwaysNoLine",
        crate::tex::bussproofs::methods::set_line as _,
        &[Arg::Str(Cow::Borrowed("none")), Arg::Bool(true)],
    ),
    (
        "alwaysSingleLine",
        crate::tex::bussproofs::methods::set_line as _,
        &[Arg::Str(Cow::Borrowed("solid")), Arg::Bool(true)],
    ),
    (
        "alwaysSolidLine",
        crate::tex::bussproofs::methods::set_line as _,
        &[Arg::Str(Cow::Borrowed("solid")), Arg::Bool(true)],
    ),
    (
        "alwaysDashedLine",
        crate::tex::bussproofs::methods::set_line as _,
        &[Arg::Str(Cow::Borrowed("dashed")), Arg::Bool(true)],
    ),
    (
        "rootAtTop",
        crate::tex::bussproofs::methods::root_at_top as _,
        &[Arg::Bool(true)],
    ),
    (
        "alwaysRootAtTop",
        crate::tex::bussproofs::methods::root_at_top as _,
        &[Arg::Bool(true)],
    ),
    (
        "rootAtBottom",
        crate::tex::bussproofs::methods::root_at_top as _,
        &[Arg::Bool(false)],
    ),
    (
        "alwaysRootAtBottom",
        crate::tex::bussproofs::methods::root_at_top as _,
        &[Arg::Bool(false)],
    ),
    (
        "fCenter",
        crate::tex::bussproofs::methods::f_center as _,
        &[],
    ),
    (
        "Axiom",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::axiom_f),
        &[],
    ),
    (
        "UnaryInf",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference_f),
        &[Arg::Num(1.0)],
    ),
    (
        "BinaryInf",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference_f),
        &[Arg::Num(2.0)],
    ),
    (
        "TrinaryInf",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference_f),
        &[Arg::Num(3.0)],
    ),
    (
        "QuaternaryInf",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference_f),
        &[Arg::Num(4.0)],
    ),
    (
        "QuinaryInf",
        crate::tex::types::deep!(crate::tex::bussproofs::methods::inference_f),
        &[Arg::Num(5.0)],
    ),
];

/// `Bussproofs-environments`.
pub(crate) static BUSSPROOFS_ENVIRONMENTS: MacroTable<EnvMethod> = &[(
    "prooftree",
    crate::tex::bussproofs::methods::prooftree as _,
    &[Arg::Null, Arg::Bool(false)],
)];

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new(
        "Bussproofs-macros",
        Some(&BUSSPROOFS_MACROS),
    )));
    r.register(Rc::new(EnvironmentMap::new(
        "Bussproofs-environments",
        crate::tex::parse_methods::environment,
        Some(&BUSSPROOFS_ENVIRONMENTS),
    )));
}
