//! MathJax's `color/ColorConfiguration.ts`.

use crate::tex::options::{Def, Defaults};

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::types::HandlerType;

use super::mappings;

const OPTIONS: Defaults = &[(
    "color",
    Def::Map(&[
        ("padding", Def::Str("5px")),
        ("borderWidth", Def::Str("2px")),
    ]),
)];

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `ColorConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "color",
    handler: &[(HandlerType::Macro, &["color"])],
    options: OPTIONS,
    maps,
    ..Configuration::EMPTY
};
