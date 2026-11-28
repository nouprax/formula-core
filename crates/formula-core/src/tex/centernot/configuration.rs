//! MathJax's `centernot` package (`centernot/CenternotConfiguration.ts`).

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

/// `CenterOver`: MathJax's `\centerOver{base}{over}`: `over` centered on
/// `base`, of `base`'s class.
pub(crate) fn center_over(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let base = math_field(parser, name)?;
    let over = math_field(parser, name)?;
    let class = crate::tex::enclose_util::centered_class(&base);
    parser.push_node(Node::CenterOver {
        base: Box::new(base),
        over: Box::new(over),
        class,
        span: Span::NONE,
    })?;
    DONE
}

/// centernot.sty's `\centernot{rel}`: `\not` (MathJax's slash, U+29F8)
/// centered on the argument, a relation (`\mathrel`). (MathJax's is
/// `\centerOver{#1}{⧸}`, of the class of the argument's first atom: an
/// Ord for `\implies`, whose first atom is a space.)
pub(crate) fn centernot(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let base = math_field(parser, name)?;
    parser.push_node(Node::CenterOver {
        base: Box::new(base),
        over: Box::new(Node::Symbol {
            ch: '\u{29F8}',
            class: crate::ast::AtomClass::Ord,
            span: Span::NONE,
        }),
        class: crate::ast::AtomClass::Rel,
        span: Span::NONE,
    })?;
    DONE
}

static CENTERNOT_TEX: std::sync::LazyLock<
    std::collections::HashMap<&'static str, crate::tex::token::Macro>,
> = std::sync::LazyLock::new(|| {
    crate::tex::token_map::macro_map(&[("centernot", centernot as _, &[])])
});

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "centernot-tex",
        Some(&*CENTERNOT_TEX),
    )));
}

/// The `centernot` package's configuration.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "centernot",
    handler: &[(HandlerType::Macro, &["centernot", "centernot-tex"])],
    maps,

    ..Configuration::EMPTY
};
