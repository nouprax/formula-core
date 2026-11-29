//! MathJax's `color/ColorConfiguration.ts`.

use std::sync::LazyLock;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::OptionList;
use crate::tex::types::HandlerType;

use super::mappings;

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "color" => crate::options! { "padding" => "5px", "borderWidth" => "2px" },
        }
    });
    &OPTIONS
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
