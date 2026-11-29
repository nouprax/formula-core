//! MathJax's `noerrors/NoErrorsConfiguration.ts`.

use crate::ast::{ColumnAlign, Length, LineStyle, Node, Span, Text};
use crate::display::Color;
use crate::tex::configuration::Configuration;
use crate::tex::regexp::re;

/// The color of the source, MathJax's for `merror` (red).
const TEXT: Color = Color::rgb(255, 0, 0);
/// The color behind it, MathJax's for `merror` (yellow).
const BACKGROUND: Color = Color::rgb(255, 255, 0);

/// `noErrors`: the node a formula with an error shows: its source as text
/// (line breaks as spaces), as MathJax's `merror` around an `mtext`, which
/// its output shows red on yellow, with no padding or border. The message
/// and the error's id are not shown (MathJax puts the message in the
/// `merror`'s `title`; the caller has the error). Every node spans the
/// whole formula.
fn no_errors(_message: &str, _id: &str, expr: &str) -> Node {
    let span = Span::new(0, expr.len() as u32);
    let text = Node::Text {
        text: Box::new(Text::plain(&re!(r"\n", "g").replace(expr, " "))),
        variant: None,
        span,
    };
    let error = Node::Frame {
        body: Box::new(Node::Colored {
            color: TEXT,
            body: Box::new(text),
            span,
        }),
        padding: Length::default(),
        rule: Length::default(),
        width: None,
        align: ColumnAlign::Center,
        background: Some(BACKGROUND),
        rule_color: None,
        rule_style: LineStyle::Solid,
        span,
    };
    Node::Row(vec![error], span)
}

/// `NoErrorsConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "noerrors",
    nodes: &[("error", no_errors)],
    ..Configuration::EMPTY
};
