//! MathJax's `color/ColorConfiguration.ts`.

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::OptionList;
use crate::tex::types::HandlerType;

use super::mappings;

fn options() -> OptionList {
    crate::options! {
        "color" => crate::options! { "padding" => "5px", "borderWidth" => "2px" },
    }
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `ColorConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "color",
    handler: &[(HandlerType::Macro, &["color"])],
    options,
    maps,
    ..Configuration::EMPTY
};
