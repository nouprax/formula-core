//! MathJax's `bboldx/BboldxConfiguration.ts`.

use crate::tex::options::{Def, Defaults};

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::parse_options::ParseOptions;
use crate::tex::types::HandlerType;

use super::mappings;

const OPTIONS: Defaults = &[(
    "bboldx",
    Def::Map(&[("bfbb", Def::Bool(false)), ("light", Def::Bool(false))]),
)];

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

fn text_maps(registry: &mut MapHandler) {
    crate::tex::textmacros::text_bboldx::mappings::register(registry);
}

/// `config`: the text parser has the commands too (`text-bboldx`).
fn config(options: &ParseOptions) {
    crate::tex::textmacros::configuration::add_text_package(options, "text-bboldx");
}

/// `text-bboldx`: `\textbb` and the characters in text.
pub(crate) static TEXT: Configuration = Configuration {
    name: "text-bboldx",
    parser: "text",
    handler: &[(
        HandlerType::Macro,
        &[
            "text-bboldx",
            "text-bboldx-mathchar0miNormal",
            "text-bboldx-delimiterNormal",
            "text-bboldx-mathchar0miBold",
            "text-bboldx-delimiterBold",
        ],
    )],
    maps: text_maps,
    ..Configuration::EMPTY
};

/// `BboldxConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "bboldx",
    handler: &[(
        HandlerType::Macro,
        &[
            "bboldx",
            "bboldx-mathchar0miNormal",
            "bboldx-delimiterNormal",
            "bboldx-mathchar0miBold",
            "bboldx-delimiterBold",
        ],
    )],
    options: OPTIONS,
    maps,
    config: Some((config, None)),
    priority: Some(3),
    ..Configuration::EMPTY
};
