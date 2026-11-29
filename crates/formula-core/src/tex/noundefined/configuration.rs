//! MathJax's `noundefined/NoUndefinedConfiguration.ts`.

use std::sync::LazyLock;

use crate::ast::Span;
use crate::ast::{Node, Text};
use crate::tex::configuration::Configuration;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{DONE, HandlerType, PResult};

/// `noUndefined`: `\name` as text, in the `noundefined` options' color,
/// background and size.
fn no_undefined(parser: &mut TexParser<'_>, name: &str) -> PResult {
    let option = |key: &str| {
        parser
            .options()
            .get("noundefined")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get(key))
            .and_then(OptValue::as_str)
            .filter(|v| !v.is_empty())
            .map(String::from)
    };
    let (color, background, size) = (option("color"), option("background"), option("size"));
    let color_of = |c: &str| crate::tex::color::methods::get_color(parser, "", c).ok();
    let mut node = Node::Text {
        text: Box::new(Text::plain(&format!("\\{name}"))),
        variant: None,
        span: Span::NONE,
    };
    if let Some(color) = color.as_deref().and_then(color_of) {
        node = Node::Colored {
            color,
            body: Box::new(node),
            span: Span::NONE,
        };
    }
    if let Some(background) = background.as_deref().and_then(color_of) {
        node = Node::Frame {
            body: Box::new(node),
            padding: crate::ast::Length::default(),
            rule: crate::ast::Length::default(),
            width: None,
            align: crate::ast::ColumnAlign::Center,
            background: Some(background),
            rule_color: None,
            rule_style: crate::ast::LineStyle::Solid,
            span: Span::NONE,
        };
    }
    if let Some(size) = size.as_deref().and_then(|s| {
        crate::tex::unit_util::length(s).or_else(|| {
            s.parse()
                .ok()
                .filter(|f: &f32| f.is_finite())
                .map(|f| crate::ast::Length {
                    em: crate::tex::unit_util::bounded(f),
                    unit: crate::ast::LengthUnit::Font,
                })
        })
    }) {
        node = Node::Row(
            vec![Node::SizeSwitch(size.em, Span::NONE), node],
            Span::NONE,
        );
    }
    parser.push_node(node)?;
    DONE
}

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "noundefined" => crate::options! { "color" => "red", "background" => "", "size" => "" },
        }
    });
    &OPTIONS
}

/// `NoUndefinedConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "noundefined",
    fallback: &[(HandlerType::Macro, no_undefined)],
    options,
    priority: Some(3),
    ..Configuration::EMPTY
};
