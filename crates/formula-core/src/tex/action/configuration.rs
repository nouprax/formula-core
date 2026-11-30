//! MathJax's `action/ActionConfiguration.ts`.
//!
//! MathJax makes an `maction`, whose states a browser switches between
//! (`toggle`) or whose tip it shows on hover (`tooltip`). formula-core
//! lays out a static formula: what MathML shows of the `maction` before
//! anything is done with it, its first child (`selection` is 1), is
//! typeset, and the others are parsed and dropped.

use crate::ast::Node;
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::node_factory::Mml;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::mappings;

/// The `maction`'s shown child: its node, or a row of its nodes (MathJax's
/// inferred `mrow`).
fn push_selected(parser: &mut TexParser<'_>, selected: Option<Mml>) -> PResult {
    let node = selected.map_or_else(
        || Node::Row(Vec::new(), crate::ast::Span::NONE),
        Mml::into_node,
    );
    parser.push_node(node)?;
    DONE
}

/// `ActionMethods.Toggle`: `\toggle {math1} {math2} ... \endtoggle` (an
/// `<maction actiontype="toggle">`): the first state.
pub(crate) async fn toggle(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let mut children = Vec::new();
    loop {
        let arg = parser.get_arg(name)?;
        if arg.as_str() == "\\endtoggle" {
            break;
        }
        children.push(parser.sub_parse(arg).await?);
    }
    let first = children.into_iter().next().flatten();
    push_selected(parser, first)
}

/// `ActionMethods.Mathtip`: `\mathtip{math}{tip}` (an
/// `<maction actiontype="tooltip">`): the math; the tip is parsed and
/// dropped.
pub(crate) async fn mathtip(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let arg = parser.parse_arg(name).await?;
    let _tip = parser.parse_arg(name).await?;
    push_selected(parser, Some(arg))
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `ActionConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "action",
    handler: &[(HandlerType::Macro, &["action-macros"])],
    maps,
    ..Configuration::EMPTY
};
