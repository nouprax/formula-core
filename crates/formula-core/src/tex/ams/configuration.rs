//! MathJax's `ams/AmsConfiguration.ts`.

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::tags::{NoTags, Tags};
use crate::tex::types::HandlerType;

use super::mappings;

/// `AmsTags`.
fn ams_tags() -> Box<dyn Tags> {
    Box::new(NoTags::default())
}

/// ams's options.
fn options() -> OptionList {
    crate::options! {
        "multlineWidth" => "",
        "ams" => crate::options! {
            "operatornamePattern" => OptValue::Str("/^[-*a-zA-Z0-9]+/".into()),
            "multlineWidth" => "100%",
            "multlineIndent" => "1em",
        },
    }
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `AmsConfiguration`.
pub static AMS: Configuration = Configuration {
    name: "ams",
    handler: &[
        (HandlerType::Character, &["AMSmath-operatorLetter"]),
        (HandlerType::Delimiter, &["AMSsymbols-delimiter", "AMSmath-delimiter"]),
        (
            HandlerType::Macro,
            &[
                "AMSsymbols-mathchar0mi",
                "AMSsymbols-mathchar0mo",
                "AMSsymbols-delimiter",
                "AMSsymbols-macros",
                "AMSmath-mathchar0mo",
                "AMSmath-macros",
                "AMSmath-delimiter",
            ],
        ),
        (HandlerType::Environment, &["AMSmath-environment"]),
    ],
    tags: &[("ams", ams_tags)],
    options,
    maps,
    config: Some((crate::tex::newcommand::configuration::newcommand_config, None)),
    ..Configuration::EMPTY
};
