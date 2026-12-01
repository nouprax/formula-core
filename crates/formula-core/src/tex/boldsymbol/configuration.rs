//! MathJax's `boldsymbol` package (`boldsymbol/BoldsymbolConfiguration.ts`).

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

/// `BoldsymbolMethods.Boldsymbol`: `\boldsymbol{math}`: its symbols bold
/// (MathJax marks its tokens and makes them bold in a filter of the MathML
/// tree; the AST's symbols are made bold as they are made).
pub(crate) async fn boldsymbol(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let old = parser.stack.env_get("boldsymbol");
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("boldsymbol".into(), EnvProp::Bool(true));
    let body = math_field(parser, name).await;
    {
        let env = parser.stack.env();
        let mut env = env.borrow_mut();
        match old {
            Some(old) => env.insert("boldsymbol".into(), old),
            None => env.remove("boldsymbol"),
        };
    }
    parser.push_node(body?)?;
    DONE
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// The `boldsymbol` package's configuration.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "boldsymbol",
    handler: &[(HandlerType::Macro, &["boldsymbol"])],
    maps,

    ..Configuration::EMPTY
};
