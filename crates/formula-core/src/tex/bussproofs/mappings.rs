//! The token maps of MathJax's `bussproofs` package, generated from MathJax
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

/// `Bussproofs-macros`.
pub(crate) static BUSSPROOFS_MACROS: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        ("AxiomC", crate::tex::bussproofs::methods::axiom as _, &[]),
        (
            "UnaryInfC",
            crate::tex::bussproofs::methods::inference as _,
            &[Arg::Num(1.0)],
        ),
        (
            "BinaryInfC",
            crate::tex::bussproofs::methods::inference as _,
            &[Arg::Num(2.0)],
        ),
        (
            "TrinaryInfC",
            crate::tex::bussproofs::methods::inference as _,
            &[Arg::Num(3.0)],
        ),
        (
            "QuaternaryInfC",
            crate::tex::bussproofs::methods::inference as _,
            &[Arg::Num(4.0)],
        ),
        (
            "QuinaryInfC",
            crate::tex::bussproofs::methods::inference as _,
            &[Arg::Num(5.0)],
        ),
        (
            "RightLabel",
            crate::tex::bussproofs::methods::label as _,
            &[Arg::Str(Cow::Borrowed("right"))],
        ),
        (
            "LeftLabel",
            crate::tex::bussproofs::methods::label as _,
            &[Arg::Str(Cow::Borrowed("left"))],
        ),
        ("AXC", crate::tex::bussproofs::methods::axiom as _, &[]),
        (
            "UIC",
            crate::tex::bussproofs::methods::inference as _,
            &[Arg::Num(1.0)],
        ),
        (
            "BIC",
            crate::tex::bussproofs::methods::inference as _,
            &[Arg::Num(2.0)],
        ),
        (
            "TIC",
            crate::tex::bussproofs::methods::inference as _,
            &[Arg::Num(3.0)],
        ),
        (
            "RL",
            crate::tex::bussproofs::methods::label as _,
            &[Arg::Str(Cow::Borrowed("right"))],
        ),
        (
            "LL",
            crate::tex::bussproofs::methods::label as _,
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
        ("Axiom", crate::tex::bussproofs::methods::axiom_f as _, &[]),
        (
            "UnaryInf",
            crate::tex::bussproofs::methods::inference_f as _,
            &[Arg::Num(1.0)],
        ),
        (
            "BinaryInf",
            crate::tex::bussproofs::methods::inference_f as _,
            &[Arg::Num(2.0)],
        ),
        (
            "TrinaryInf",
            crate::tex::bussproofs::methods::inference_f as _,
            &[Arg::Num(3.0)],
        ),
        (
            "QuaternaryInf",
            crate::tex::bussproofs::methods::inference_f as _,
            &[Arg::Num(4.0)],
        ),
        (
            "QuinaryInf",
            crate::tex::bussproofs::methods::inference_f as _,
            &[Arg::Num(5.0)],
        ),
    ])
});

/// `Bussproofs-environments`.
pub(crate) static BUSSPROOFS_ENVIRONMENTS: LazyLock<HashMap<&'static str, EnvMacro>> =
    LazyLock::new(|| {
        macro_map(&[(
            "prooftree",
            crate::tex::bussproofs::methods::prooftree as _,
            &[Arg::Null, Arg::Bool(false)],
        )])
    });

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new(
        "Bussproofs-macros",
        Some(&*BUSSPROOFS_MACROS),
    )));
    r.register(Rc::new(EnvironmentMap::new(
        "Bussproofs-environments",
        crate::tex::parse_methods::environment,
        Some(&*BUSSPROOFS_ENVIRONMENTS),
    )));
}
