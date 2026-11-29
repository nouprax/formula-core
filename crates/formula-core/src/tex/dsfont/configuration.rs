//! MathJax's `dsfont/DsfontConfiguration.ts`.

use std::sync::LazyLock;

use std::borrow::Cow;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, HandlerType, PResult};

use super::mappings;

/// `ChooseFont`: `\mathds`: the argument in the roman font, or the
/// sans-serif one with the `dsfont.sans` option.
pub(crate) fn choose_font(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let sans = parser
        .options()
        .get("dsfont")
        .and_then(|d| d.as_map().and_then(|m| m.get("sans")).map(OptValue::truthy))
        .unwrap_or(false);
    let font = if sans { "-ds-ss" } else { "-ds-rm" };
    crate::tex::base::methods::math_font(parser, name, &[Arg::Str(Cow::Borrowed(font))])
}

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "dsfont" => crate::options! { "sans" => false },
        }
    });
    &OPTIONS
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `DsfontConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "dsfont",
    handler: &[(HandlerType::Macro, &["dsfont"])],
    options,
    maps,
    ..Configuration::EMPTY
};
