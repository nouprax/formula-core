//! MathJax's `centernot` package (`centernot/CenternotConfiguration.ts`).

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

/// `CenterOver`: MathJax's `\centerOver{base}{over}`: `over` centered on
/// `base`, of `base`'s class.
pub fn center_over(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let base = math_field(parser, name)?;
    let over = math_field(parser, name)?;
    let class = crate::tex::enclose_util::centered_class(&base);
    parser.push_node(Node::CenterOver {
        base: Box::new(base),
        over: Box::new(over),
        class,
    })?;
    DONE
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// The `centernot` package's configuration.
pub static CONFIGURATION: Configuration = Configuration {
    name: "centernot",
    handler: &[(HandlerType::Macro, &["centernot"])],
    maps,

    ..Configuration::EMPTY
};
