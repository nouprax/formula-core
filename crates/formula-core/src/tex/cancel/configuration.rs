//! MathJax's `cancel` package (`cancel/CancelConfiguration.ts`).

#![allow(unused_imports)]

use crate::ast::Node;
use crate::ast::Span;
use crate::tex::base::methods::math_field;
use crate::tex::configuration::Configuration;
use crate::tex::enclose_util::EncloseOptions;
use crate::tex::map_handler::MapHandler;
use crate::tex::stack_item::EnvProp;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::mappings;

/// The strike of a `\cancel` command, by MathJax's notation.
fn strike(notation: &str) -> crate::ast::Strike {
    match notation {
        "downdiagonalstrike" => crate::ast::Strike::Down,
        "updiagonalstrike downdiagonalstrike" => crate::ast::Strike::Cross,
        _ => crate::ast::Strike::Up,
    }
}

/// `CancelMethods.Cancel`: `\cancel`, `\bcancel`, `\xcancel`
/// (`[attributes]{math}`, the attributes being `\enclose`'s).
pub(crate) async fn cancel(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let attr = parser.get_brackets_or(name, "")?;
    let options = EncloseOptions::read(&attr)?;
    let body = math_field(parser, name).await?;
    let node = Node::Cancel {
        strike: strike(args.first().and_then(Arg::as_str).unwrap_or("")),
        body: Box::new(body),
        to: None,
        thickness: options.thickness,
        span: Span::NONE,
    };
    parser.push_node(options.wrap(node))?;
    DONE
}

/// `CancelMethods.CancelTo`: `\cancelto[attributes]{value}{math}`.
pub(crate) async fn cancel_to(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let attr = parser.get_brackets_or(name, "")?;
    let options = EncloseOptions::read(&attr)?;
    let to = math_field(parser, name).await?;
    let body = math_field(parser, name).await?;
    let node = Node::Cancel {
        strike: crate::ast::Strike::Up,
        body: Box::new(body),
        to: Some(Box::new(to)),
        thickness: options.thickness,
        span: Span::NONE,
    };
    parser.push_node(options.wrap(node))?;
    DONE
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// The `cancel` package's configuration.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "cancel",
    handler: &[(HandlerType::Macro, &["cancel"])],
    maps,

    ..Configuration::EMPTY
};
