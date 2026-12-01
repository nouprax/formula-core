//! MathJax's `bbox` package (`bbox/BboxConfiguration.ts`).

#![allow(unused_imports)]

use crate::ast::Node;
use crate::tex::base::methods::math_field;
use crate::tex::configuration::Configuration;
use crate::tex::enclose_util::EncloseOptions;
use crate::tex::map_handler::MapHandler;
use crate::tex::stack_item::EnvProp;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::mappings;

/// `BboxMethods.BBox`: `\bbox[options]{math}`: a padding, a background
/// color and a CSS style, of which the border is drawn.
pub(crate) async fn b_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let options = parser.get_brackets_or(name, "")?;
    let body = math_field(parser, name).await?;
    let node = crate::tex::enclose_util::bbox(&options, 0, body)?;
    parser.push_node(node)?;
    DONE
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// The `bbox` package's configuration.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "bbox",
    handler: &[(HandlerType::Macro, &["bbox"])],
    maps,

    ..Configuration::EMPTY
};
