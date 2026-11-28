//! MathJax's `bussproofs/BussproofsConfiguration.ts`.
//!
//! MathJax's pre- and post-processors (`saveDocument`, `clearDocument`,
//! `makeBsprAttributes`, `balanceRules`) measure the MathML tables it
//! makes with its output jax and move them into place; here layout builds
//! the trees as bussproofs.sty does (`layout::bussproofs`).

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::token::Macro;
use crate::tex::token_map::{CommandMap, macro_map};
use crate::tex::types::{Arg, HandlerType};

use super::{items, mappings, methods};

/// `Bussproofs-bussproofs`: bussproofs.sty's line styles MathJax lacks,
/// `\doubleLine` and `\dottedLine` and their `\always` forms.
static BUSSPROOFS_STY: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "doubleLine",
            methods::set_line as _,
            &[Arg::Str(Cow::Borrowed("double")), Arg::Bool(false)],
        ),
        (
            "alwaysDoubleLine",
            methods::set_line as _,
            &[Arg::Str(Cow::Borrowed("double")), Arg::Bool(true)],
        ),
        (
            "dottedLine",
            methods::set_line as _,
            &[Arg::Str(Cow::Borrowed("dotted")), Arg::Bool(false)],
        ),
        (
            "alwaysDottedLine",
            methods::set_line as _,
            &[Arg::Str(Cow::Borrowed("dotted")), Arg::Bool(true)],
        ),
    ])
});

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
    registry.register(Rc::new(CommandMap::new(
        "Bussproofs-bussproofs",
        Some(&*BUSSPROOFS_STY),
    )));
}

/// `BussproofsConfiguration`, with `Bussproofs-bussproofs`, bussproofs.sty's
/// commands MathJax lacks.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "bussproofs",
    handler: &[
        (
            HandlerType::Macro,
            &["Bussproofs-macros", "Bussproofs-bussproofs"],
        ),
        (HandlerType::Environment, &["Bussproofs-environments"]),
    ],
    items: &[("proofTree", || Box::new(items::ProofTreeItem::default()))],
    maps,
    ..Configuration::EMPTY
};
