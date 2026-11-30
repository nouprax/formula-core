//! MathJax's `html/HtmlMethods.ts`.
//!
//! MathJax sets each command's attribute on the MathML node of its body.
//! formula-core makes no HTML: the body is typeset as MathJax builds it,
//! `\style`'s colors and border are drawn, and the other attributes are
//! dropped.

use crate::ast::Node;
use crate::display::Color;
use crate::tex::enclose_util::{self, keyval};
use crate::tex::regexp::re;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, PResult};

/// `isLegalAttributeName`: no control characters, spaces, quotes, `>`,
/// `/`, `=` or noncharacters (`nonCharacterRegexp`).
fn is_legal_attribute_name(name: &str) -> bool {
    !(re!(r#"[\x00-\x1f\x7f-\x9f "'>/=]"#).test(name)
        || re!(
            r"[\u{FDD0}-\u{FDEF}\u{FFFE}\u{FFFF}\u{1FFFE}\u{1FFFF}\u{2FFFE}\u{2FFFF}\u{3FFFE}\u{3FFFF}\u{4FFFE}\u{4FFFF}\u{5FFFE}\u{5FFFF}\u{6FFFE}\u{6FFFF}\u{7FFFE}\u{7FFFF}\u{8FFFE}\u{8FFFF}\u{9FFFE}\u{9FFFF}\u{AFFFE}\u{AFFFF}\u{BFFFE}\u{BFFFF}\u{CFFFE}\u{CFFFF}\u{DFFFE}\u{DFFFF}\u{EFFFE}\u{EFFFF}\u{FFFFE}\u{FFFFF}\u{10FFFE}\u{10FFFF}]",
            "u"
        )
        .test(name))
}

/// `GetArgumentMML`: the argument's node, or an `mrow` of its nodes (a
/// row here, which is an Ord atom where MathJax's `mrow` takes its
/// children's spacing).
async fn get_argument_mml(parser: &mut TexParser<'_>, name: &str) -> Result<Node, TexError> {
    Ok(parser.parse_arg(name).await?.into_node())
}

/// `HtmlMethods.Data`: `\data{dataset}{content}`. The keys are checked as
/// MathJax checks them; the attributes are dropped.
pub(crate) async fn data(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let dataset = parser.get_arg(name)?.to_string();
    let arg = get_argument_mml(parser, name).await?;
    for (key, _) in keyval(&dataset)? {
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
pub(crate) async fn href(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let _url = parser.get_arg(name)?;
    let arg = get_argument_mml(parser, name).await?;
    parser.push_node(arg)?;
    DONE
}

/// `HtmlMethods.Class`: `\class{name}{math}`; the class is dropped.
pub(crate) async fn class(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let _class = parser.get_arg(name)?;
    let arg = get_argument_mml(parser, name).await?;
    parser.push_node(arg)?;
    DONE
}

/// `HtmlMethods.Id`: `\cssId{id}{math}`; the id is dropped.
pub(crate) async fn id(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let _id = parser.get_arg(name)?;
    let arg = get_argument_mml(parser, name).await?;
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

/// `HtmlMethods.Style`: `\style{style}{math}`, a style on the node itself,
/// as MathJax's `style` attribute is ([`Node::Styled`]). Of the style,
/// `color` draws the body in the color, `background` and
/// `background-color` behind it as `\bbox[color]` draws them, and the
/// border as `\bbox`'s style gives it; the rest is dropped. Otherwise the
/// node is the body: its class, its scripts and limits.
pub(crate) async fn style(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let style = parser.get_arg(name)?.to_string();
    let body = get_argument_mml(parser, name).await?;
    let (color, background) = css_colors(&style);
    let border = enclose_util::css_border(&style, 0, false)?;
    parser.push_node(Node::Styled {
        body: Box::new(body),
        color,
        background,
        rule: border.width,
        rule_color: border.color,
        rule_style: border.style,
        span: parser.call_span(),
    })?;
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
