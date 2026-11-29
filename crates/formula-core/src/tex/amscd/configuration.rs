//! MathJax's `amscd/AmsCdConfiguration.ts`.

use crate::tex::options::{Def, Defaults};

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::types::HandlerType;

use super::mappings;

/// The `amscd` options. `harrowsize` is amscd.sty's `\minCDarrowwidth`,
/// 2.5pc (MathJax's default is 2.75em).
const OPTIONS: Defaults = &[(
    "amscd",
    Def::Map(&[
        ("colspace", Def::Str("5pt")),
        ("rowspace", Def::Str("5pt")),
        ("harrowsize", Def::Str("2.5pc")),
        ("varrowsize", Def::Str("1.75em")),
        ("hideHorizontalLabels", Def::Bool(false)),
    ]),
)];

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `AmsCdConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "amscd",
    handler: &[
        (HandlerType::Character, &["amscd_special"]),
        (HandlerType::Macro, &["amscd_macros"]),
        (HandlerType::Environment, &["amscd_environment"]),
    ],
    options: OPTIONS,
    maps,
    ..Configuration::EMPTY
};
