//! MathJax's `colorv2/ColorV2Configuration.ts`.

use crate::ast::Node;
use crate::ast::Span;
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::stack_item::EnvProp;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

/// `Color`: `\color{color}{math}`, the math in the color (a CSS color, as
/// MathJax takes it).
fn color(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let spec = parser.get_arg(name)?.to_string();
    let color = crate::color::color("", &spec, &Default::default())
        .map_err(|e| TexError::new("BadColor", &e, &[]))?;
    let old = parser.stack.env_get("color");
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("color".into(), EnvProp::Str(spec));
    let math = parser.parse_arg(name);
    match old {
        Some(old) => parser.stack.env().borrow_mut().insert("color".into(), old),
        None => parser.stack.env().borrow_mut().remove("color"),
    };
    parser.push_node(Node::Colored {
        on_node: false,
        color,
        body: Box::new(math?.into_node()),
        span: Span::NONE,
    })?;
    DONE
}

static COLORV2: std::sync::LazyLock<
    std::collections::HashMap<&'static str, crate::tex::token::Macro>,
> = std::sync::LazyLock::new(|| crate::tex::token_map::macro_map(&[("color", color as _, &[])]));

fn maps(registry: &mut MapHandler) {
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "colorv2",
        Some(&*COLORV2),
    )));
}

/// `ColorConfiguration` (colorv2's).
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "colorv2",
    handler: &[(HandlerType::Macro, &["colorv2"])],
    maps,
    ..Configuration::EMPTY
};
