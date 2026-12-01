//! MathJax's `bbm/BbmConfiguration.ts`.

use crate::tex::options::{Def, Defaults};

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::OptValue;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::mappings;

/// The `bbm.bold` option.
fn bold(parser: &TexParser<'_>) -> bool {
    parser
        .options()
        .get("bbm")
        .and_then(|b| b.as_map().and_then(|m| m.get("bold")).map(OptValue::truthy))
        .unwrap_or(false)
}

/// `BbmMethods.ChooseFont`: `\mathbbm`, `\mathbbmss`: the argument in the
/// regular font, or the bold one after `\mathversion{bold}`.
pub(crate) async fn choose_font(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let font = args.get(usize::from(bold(parser))).cloned();
    crate::tex::base::methods::math_font(parser, name, font.as_slice()).await
}

/// `BbmMethods.ChangeBold`: `\mathversion{bold}` (any other version is
/// the normal one), for the formulas after too, as MathJax keeps it in
/// the options.
pub(crate) fn change_bold(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let version = parser.get_arg(name)?;
    let is_bold = version.as_str() == "bold";
    let mut options = parser.configuration.options_mut();
    if let Some(OptValue::Map(bbm)) = options.get_mut("bbm") {
        std::sync::Arc::make_mut(bbm).insert("bold".into(), OptValue::Bool(is_bold));
    }
    DONE
}

const OPTIONS: Defaults = &[("bbm", Def::Map(&[("bold", Def::Bool(false))]))];

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `BbmConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "bbm",
    handler: &[(HandlerType::Macro, &["bbm"])],
    options: OPTIONS,
    maps,
    ..Configuration::EMPTY
};
