//! MathJax's `textcomp/TextcompConfiguration.ts` and the `Insert` of its
//! mappings.

use crate::ast::Span;
use crate::ast::{Node, Text};
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::parse_options::ParseOptions;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::mappings;

/// `Insert`: the character `c`, in the font given if one is; in text, the
/// text's.
pub(crate) fn insert(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let c = args.first().and_then(Arg::as_str).unwrap_or("").to_string();
    let font = args
        .get(1)
        .and_then(Arg::as_str)
        .filter(|f| !f.is_empty())
        .map(String::from);
    if parser.text.is_some() {
        if font.is_none() {
            return crate::tex::textmacros::methods::insert(parser, name, args);
        }
        parser.save_text();
    }
    // `ParseUtil.internalText`.
    let variant = font.as_deref().and_then(crate::tex::node_factory::variant);
    parser.push_node(Node::Text {
        text: Box::new(Text::plain(&c)),
        variant,
        span: Span::NONE,
    })?;
    DONE
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `config`: the text parser has the commands too.
fn config(options: &ParseOptions) {
    crate::tex::textmacros::configuration::add_text_package(options, "text-textcomp");
}

/// `text-textcomp`: the commands in text.
pub(crate) static TEXT: Configuration = Configuration {
    name: "text-textcomp",
    parser: "text",
    handler: &[(HandlerType::Macro, &["textcomp-macros"])],
    maps,
    ..Configuration::EMPTY
};

/// `TextcompConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "textcomp",
    handler: &[(HandlerType::Macro, &["textcomp-macros"])],
    maps,
    config: Some((config, None)),
    ..Configuration::EMPTY
};
