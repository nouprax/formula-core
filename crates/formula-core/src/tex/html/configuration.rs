//! MathJax's `html/HtmlConfiguration.ts`.

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::types::HandlerType;

use super::mappings;

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `HtmlConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "html",
    handler: &[(HandlerType::Macro, &["html_macros"])],
    maps,
    ..Configuration::EMPTY
};
