//! MathJax's `enclose` package (`enclose/EncloseConfiguration.ts`).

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

/// `EncloseMethods.Enclose`: `\enclose{notations}[attributes]{math}`.
/// Unknown notations are dropped, as MathJax drops them.
pub(crate) async fn enclose(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let notation = parser.get_arg(name)?;
    let attr = parser.get_brackets_or(name, "")?;
    let body = math_field(parser, name).await?;
    let options = EncloseOptions::read(&attr)?;
    let node = options.enclose(crate::tex::enclose_util::notations(&notation), body);
    parser.push_node(node)?;
    DONE
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// The `enclose` package's configuration.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "enclose",
    handler: &[(HandlerType::Macro, &["enclose"])],
    maps,

    ..Configuration::EMPTY
};
