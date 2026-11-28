//! MathJax's `fontsizev3/FontSizeV3Configuration.ts`.

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::types::HandlerType;

use super::mappings;

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `FontSizeV3Configuration`. Its sizes go to base's `SetSize`, which
/// gives LaTeX's commands LaTeX's sizes, so of MathJax 3's sizes only
/// `\Tiny`'s (0.6), which LaTeX does not have, takes effect.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "fontsizev3",
    handler: &[(HandlerType::Macro, &["fontsizev3-macros"])],
    maps,
    ..Configuration::EMPTY
};
