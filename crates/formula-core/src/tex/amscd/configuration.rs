//! MathJax's `amscd/AmsCdConfiguration.ts`.

use std::sync::LazyLock;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::OptionList;
use crate::tex::types::HandlerType;

use super::mappings;

/// The `amscd` options. `harrowsize` is amscd.sty's `\minCDarrowwidth`,
/// 2.5pc (MathJax's default is 2.75em).
fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "amscd" => crate::options! {
                "colspace" => "5pt",
                "rowspace" => "5pt",
                "harrowsize" => "2.5pc",
                "varrowsize" => "1.75em",
                "hideHorizontalLabels" => false,
            },
        }
    });
    &OPTIONS
}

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
    options,
    maps,
    ..Configuration::EMPTY
};
