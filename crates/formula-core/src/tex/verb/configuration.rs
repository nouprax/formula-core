//! MathJax's `verb/VerbConfiguration.ts`.

use crate::ast::Span;
use crate::ast::{Node, Text};
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

/// `Verb`: `\verb` and a character, the text up to that character again,
/// in a monospace font, its spaces no-break spaces.
fn verb(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let Some(c) = parser.get_next() else {
        return Err(TexError::new(
            "MissingArgFor",
            "Missing argument for %1",
            &[name],
        ));
    };
    let start = parser.i + c.len_utf8();
    let s = parser.string().as_str();
    let Some(len) = s[start..].find(c) else {
        let cs = parser.current_cs.clone();
        return Err(TexError::new(
            "NoClosingDelim",
            "Can't find closing delimiter for %1",
            &[&cs],
        ));
    };
    let text = s[start..start + len].replace(' ', "\u{a0}");
    parser.i = start + len + c.len_utf8();
    parser.push_node(Node::Text {
        text: Box::new(Text::plain(&text)),
        variant: Some(crate::variants::Variant::Monospace),
        span: Span::NONE,
    })?;
    DONE
}

static VERB: std::sync::LazyLock<
    std::collections::HashMap<&'static str, crate::tex::token::Macro>,
> = std::sync::LazyLock::new(|| crate::tex::token_map::macro_map(&[("verb", verb as _, &[])]));

fn maps(registry: &mut MapHandler) {
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "verb",
        Some(&*VERB),
    )));
}

/// `VerbConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "verb",
    handler: &[(HandlerType::Macro, &["verb"])],
    maps,
    ..Configuration::EMPTY
};
