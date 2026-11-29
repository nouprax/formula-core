//! MathJax's `bboldx/BboldxConfiguration.ts`.

use std::sync::LazyLock;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::OptionList;
use crate::tex::parse_options::ParseOptions;
use crate::tex::types::HandlerType;

use super::mappings;

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "bboldx" => crate::options! { "bfbb" => false, "light" => false },
        }
    });
    &OPTIONS
}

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
    options,
    maps,
    config: Some((config, None)),
    priority: Some(3),
    ..Configuration::EMPTY
};
