//! MathJax's `html/HtmlMethods.ts`.
//!
//! MathJax sets each command's attribute on the MathML node of its body.
//! formula-core makes no HTML: the body is typeset as MathJax builds it,
//! `\style`'s colors and border are drawn, and the other attributes are
//! dropped.

use crate::ast::{ColumnAlign, Length, Node};
use crate::display::Color;
use crate::tex::enclose_util::{self, keyval};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, PResult};

/// `nonCharacterRegexp`: Unicode's noncharacters.
fn non_character(c: char) -> bool {
    let n = c as u32;
    (0xFDD0..=0xFDEF).contains(&n) || n & 0xFFFE == 0xFFFE
}

/// `isLegalAttributeName`: no control characters, spaces, quotes, `>`,
/// `/`, `=` or noncharacters.
fn is_legal_attribute_name(name: &str) -> bool {
    !name.chars().any(|c| {
        matches!(c as u32, 0x00..=0x1F | 0x7F..=0x9F)
            || matches!(c, ' ' | '"' | '\'' | '>' | '/' | '=')
            || non_character(c)
    })
}

/// `GetArgumentMML`: the argument's node, or an `mrow` of its nodes (a
/// row here, which is an Ord atom where MathJax's `mrow` takes its
/// children's spacing).
fn get_argument_mml(parser: &mut TexParser<'_>, name: &str) -> Result<Node, TexError> {
    Ok(parser.parse_arg(name)?.into_node())
}

/// `HtmlMethods.Data`: `\data{dataset}{content}`. The keys are checked as
/// MathJax checks them; the attributes are dropped.
pub(crate) fn data(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let dataset = parser.get_arg(name)?.to_string();
    let arg = get_argument_mml(parser, name)?;
    for (key, _) in keyval(&dataset) {
        if !is_legal_attribute_name(&key) {
            return Err(TexError::new(
                "InvalidHTMLAttr",
                "Invalid HTML attribute: %1",
                &[&format!("data-{key}")],
            ));
        }
    }
    parser.push_node(arg)?;
    DONE
}

/// `HtmlMethods.Href`: `\href{url}{math}`: the body, as hyperref typesets
/// it; the URL is dropped.
pub(crate) fn href(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let _url = parser.get_arg(name)?;
    let arg = get_argument_mml(parser, name)?;
    parser.push_node(arg)?;
    DONE
}

/// `HtmlMethods.Class`: `\class{name}{math}`; the class is dropped.
pub(crate) fn class(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let _class = parser.get_arg(name)?;
    let arg = get_argument_mml(parser, name)?;
    parser.push_node(arg)?;
    DONE
}

/// `HtmlMethods.Id`: `\cssId{id}{math}`; the id is dropped.
pub(crate) fn id(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let _id = parser.get_arg(name)?;
    let arg = get_argument_mml(parser, name)?;
    parser.push_node(arg)?;
    DONE
}

/// The colors of a CSS style: `color`, and `background-color` or a color
/// in `background`; the last that can be read wins, as in CSS. Colors are
/// CSS's names and hex values (`crate::color::css`).
fn css_colors(style: &str) -> (Option<Color>, Option<Color>) {
    let (mut color, mut background) = (None, None);
    for declaration in style.split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let value = value
            .strip_suffix("!important")
            .map_or(value, str::trim_end);
        match property.trim().to_ascii_lowercase().as_str() {
            "color" => {
                if let Some(c) = crate::color::css(value) {
                    color = Some(c);
                }
            }
            "background-color" => {
                if let Some(c) = crate::color::css(value) {
                    background = Some(c);
                }
            }
            "background" => {
                if let Some(c) = value.split_whitespace().find_map(crate::color::css) {
                    background = Some(c);
                }
            }
            _ => {}
        }
    }
    (color, background)
}

/// `HtmlMethods.Style`: `\style{style}{math}`. Of the style, `color` colors
/// the body as `\textcolor` does, `background` and `background-color` are
/// drawn behind it as `\bbox[color]` draws them, and the border as
/// `\bbox`'s style gives it; the rest is dropped. The body keeps its class,
/// as MathJax's node does, and an operator (or a brace with its labels
/// above or below) stays an operator, with its
/// limits (as `\mathop` of the styled body), so that scripts, `\limits`
/// and `\nolimits` work on it as on the operator.
pub(crate) fn style(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let style = parser.get_arg(name)?.to_string();
    let arg = get_argument_mml(parser, name)?;
    let class = arg.class();
    let limits = match &arg {
        Node::Operator { limits, .. } => Some(*limits),
        // `\overbrace` and friends: `\mathop{...}\limits`.
        Node::Brace { limits: true, .. } => Some(crate::ast::Limits::Always),
        _ => None,
    };
    let (color, background) = css_colors(&style);
    let border = enclose_util::css_border(&style, 0, false)?;
    let span = parser.call_span();
    let mut node = arg;
    if background.is_some() || border.width.em != 0.0 {
        node = Node::Frame {
            body: Box::new(node),
            padding: Length::default(),
            rule: border.width,
            width: None,
            align: ColumnAlign::Center,
            background,
            rule_color: border.color,
            rule_style: border.style,
            span,
        };
    }
    if let Some(color) = color {
        node = Node::Colored {
            on_node: true,
            color,
            body: Box::new(node),
            span,
        };
    }
    if let Some(limits) = limits {
        node = Node::Operator {
            op: crate::ast::Operator::Body(Box::new(node)),
            limits,
            span,
        };
    } else if let Some(class) = class
        && node.class() != Some(class)
    {
        node = Node::Atom {
            class,
            body: Box::new(node),
            span,
        };
    }
    parser.push_node(node)?;
    DONE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribute_names_are_checked_as_mathjax_checks_them() {
        assert!(is_legal_attribute_name("test1"));
        assert!(is_legal_attribute_name("é-x"));
        for bad in [
            "a/b",
            "a b",
            "a=b",
            "a>b",
            "a\"b",
            "a'b",
            "a\u{7}",
            "a\u{85}",
            "\u{FDD0}",
            "\u{1FFFF}",
        ] {
            assert!(!is_legal_attribute_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn style_colors_are_read_as_css_reads_them() {
        let red = crate::color::css("red");
        let blue = crate::color::css("blue");
        assert_eq!(css_colors("color:red"), (red, None));
        assert_eq!(
            css_colors("color: red; background-color: blue"),
            (red, blue)
        );
        assert_eq!(css_colors("background: url(x.png) blue"), (None, blue));
        assert_eq!(
            css_colors("COLOR: red !important; color: nonsense"),
            (red, None)
        );
        assert_eq!(css_colors("padding: 3px"), (None, None));
    }
}
