//! MathJax's `color/ColorMethods.ts`.

use crate::ast::Span;
use crate::tex::source::Source;
use std::collections::BTreeMap;

use crate::ast::{ColumnAlign, Length, LineStyle, Node};
use crate::display::Color;
use crate::tex::base::methods::math_field;
use crate::tex::parse_util;
use crate::tex::stack_item::EnvProp;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, PResult};

/// The colors `\definecolor` defined (the color package's data, its
/// `ColorModel`): they last from formula to formula.
pub(crate) type Defined = BTreeMap<String, Color>;

/// `ColorModel.getColor(model, def)`.
pub(crate) fn get_color(parser: &TexParser<'_>, model: &str, def: &str) -> Result<Color, TexError> {
    parser
        .configuration
        .package_data("color", Defined::new, |defined| {
            crate::color::color(model, def, defined)
        })
        // MathJax's messages start with a capital.
        .map_err(|e| {
            let mut chars = e.chars();
            let message: String = chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect())
                .unwrap_or_default();
            TexError::new("BadColor", &message, &[])
        })
}

/// `Color`: `\color[model]{spec}`, for the rest of the group.
pub(crate) fn color(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let model = parser.get_brackets_or(name, "")?.to_string();
    let def = parser.get_arg(name)?.to_string();
    let color = get_color(parser, &model, &def)?;
    let mut item = parser.item_factory_create("style");
    item.base_mut()
        .set_property("switch", Node::ColorSwitch(Some(color), Span::NONE));
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("color".into(), EnvProp::Str(format!("{color:?}")));
    parser.push(item)?;
    DONE
}

/// `TextColor`: `\textcolor[model]{spec}{math}`.
pub(crate) async fn text_color(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let model = parser.get_brackets_or(name, "")?.to_string();
    let def = parser.get_arg(name)?.to_string();
    let color = get_color(parser, &model, &def)?;
    let old = parser.stack.env_get("color");
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("color".into(), EnvProp::Str(format!("{color:?}")));
    let body = math_field(parser, name).await;
    {
        let env = parser.stack.env();
        let mut env = env.borrow_mut();
        match old {
            Some(old) => env.insert("color".into(), old),
            None => env.remove("color"),
        };
    }
    parser.push_node(Node::Colored {
        color,
        body: Box::new(body?),
        span: Span::NONE,
    })?;
    DONE
}

/// `DefineColor`: `\definecolor{name}{model}{spec}`.
pub(crate) fn define_color(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cname = parser.get_arg(name)?.to_string();
    let model = parser.get_arg(name)?.to_string();
    let def = parser.get_arg(name)?.to_string();
    let color = get_color(parser, &model, &def)?;
    parser
        .configuration
        .package_data("color", Defined::new, |defined| {
            defined.insert(cname, color)
        });
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

/// A box of color around text, `\fboxsep` (3pt) around it as LaTeX's
/// color package sets it (MathJax pads by its `padding` option, 5px), and
/// a `\fboxrule` (.4pt) frame if it has a frame color.
async fn color_box_node(
    parser: &TexParser<'_>,
    text: &Source,
    background: Color,
    frame: Option<Color>,
) -> Result<Node, TexError> {
    let body = parse_util::internal_math(parser, text, None)
        .await?
        .unwrap_or(Node::Row(Vec::new(), Span::NONE));
    Ok(Node::Frame {
        body: Box::new(body),
        padding: Length::absolute(0.3),
        rule: Length::absolute(if frame.is_some() { 0.04 } else { 0.0 }),
        width: None,
        align: ColumnAlign::Center,
        background: Some(background),
        rule_color: frame,
        rule_style: LineStyle::Solid,
        span: Span::NONE,
    })
}

/// `ColorBox`: `\colorbox[model]{spec}{text}`.
pub(crate) async fn color_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let model = parser.get_brackets_or(name, "")?.to_string();
    let def = parser.get_arg(name)?.to_string();
    let text = parser.get_arg(name)?;
    let background = get_color(parser, &model, &def)?;
    let node = color_box_node(parser, &text, background, None).await?;
    parser.push_node(node)?;
    DONE
}

/// `FColorBox`: `\fcolorbox[model]{frame}[model]{background}{text}`.
pub(crate) async fn f_color_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let fmodel = parser.get_brackets_or(name, "")?.to_string();
    let fname = parser.get_arg(name)?.to_string();
    let cmodel = parser.get_brackets_or(name, &fmodel)?.to_string();
    let cname = parser.get_arg(name)?.to_string();
    let text = parser.get_arg(name)?;
    let frame = get_color(parser, &fmodel, &fname)?;
    let background = get_color(parser, &cmodel, &cname)?;
    let node = color_box_node(parser, &text, background, Some(frame)).await?;
    parser.push_node(node)?;
    DONE
}
