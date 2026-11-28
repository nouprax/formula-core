//! MathJax's `upgreek` package (`upgreek/UpgreekConfiguration.ts`).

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

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// The `upgreek` package's configuration.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "upgreek",
    handler: &[(HandlerType::Macro, &["upgreek"])],
    maps,

    ..Configuration::EMPTY
};

/// `mathchar0miNormal`: an upright Greek letter, as the symbol table gives
/// it.
pub(crate) fn mathchar0mi_normal(
    parser: &mut TexParser<'_>,
    mchar: &crate::tex::token::Token,
) -> PResult {
    crate::tex::parse_methods::mathchar0mi(parser, mchar)
}
