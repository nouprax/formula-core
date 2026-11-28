//! MathJax's `textmacros/TextParser.ts`: the state a [`TexParser`] has when
//! it parses text (its subclass's fields; see [`TexParser::text`]).
//!
//! MathJax's text parser makes `mtext` nodes, the math in the text as
//! `TeXAtom`s, and the other nodes its macros make, in a row. Here a run of
//! text and math in one font is one [`Node::Text`], its math among its
//! parts, as the AST has text; the runs in other fonts, and what else the
//! text has, are the row's other nodes.

use crate::ast::Span;
use crate::ast::{Node, Text, TextPiece};

use crate::tex::stack_item::Env;

/// A piece of the text parsed so far.
#[derive(Debug, Clone)]
pub(crate) enum Piece {
    /// Text, in a font (`mathvariant`) if one is set.
    Text {
        text: String,
        variant: Option<String>,
    },
    /// Math in the text (`$...$`, `\(...\)`), and its source.
    Math { node: Node, source: String },
    /// A node a macro made.
    Node(Node),
}

/// The text parser's state.
#[derive(Debug, Default)]
pub(crate) struct TextState {
    /// `text`: the characters not yet made a node.
    pub text: String,
    /// The pieces of each open group, the outermost first (MathJax's
    /// `nodes`, and its `envStack` of their environments).
    pub frames: Vec<Frame>,
}

/// An open group's pieces and the environment around it.
#[derive(Debug, Default)]
pub(crate) struct Frame {
    pub pieces: Vec<Piece>,
    /// The environment the group restores when it closes (`envStack`).
    pub env: Option<Env>,
    /// A size or color switch is in it: it is a group of its own.
    pub switched: bool,
}

impl TextState {
    pub(crate) fn new() -> Self {
        TextState {
            text: String::new(),
            frames: vec![Frame::default()],
        }
    }

    /// The innermost group's pieces.
    pub(crate) fn pieces(&mut self) -> &mut Vec<Piece> {
        &mut self.frames.last_mut().expect("the outermost group").pieces
    }

    /// `saveText`: the characters so far as text in `variant`.
    pub(crate) fn save_text(&mut self, variant: Option<String>) {
        if !self.text.is_empty() {
            let text = std::mem::take(&mut self.text);
            self.pieces().push(Piece::Text { text, variant });
        }
    }

    /// Closes the innermost group: its pieces join the group around it, in
    /// a row of their own if it switches size or color.
    pub(crate) fn close_group(&mut self) -> Option<Env> {
        let frame = self.frames.pop().expect("an open group");
        let parent = self.pieces();
        if frame.switched {
            parent.push(Piece::Node(Node::Row(finish(frame.pieces), Span::NONE)));
        } else {
            parent.extend(frame.pieces);
        }
        frame.env
    }

    /// The text parsed, as nodes: a whole text of one run is one text node,
    /// whose source is `source`.
    pub(crate) fn into_nodes(mut self, source: &str) -> Vec<Node> {
        while self.frames.len() > 1 {
            self.close_group();
        }
        let pieces = std::mem::take(self.pieces());
        let mut nodes = finish(pieces);
        if let [Node::Text { text, .. }] = nodes.as_mut_slice() {
            text.source = source.to_string();
        }
        nodes
    }
}

/// The pieces as nodes: each run of text and math whose text is in one font
/// a text node.
pub(crate) fn finish(pieces: Vec<Piece>) -> Vec<Node> {
    let mut nodes = Vec::new();
    let mut run: Vec<TextPiece> = Vec::new();
    let mut source = String::new();
    let mut font: Option<Option<String>> = None;
    let flush = |nodes: &mut Vec<Node>,
                 run: &mut Vec<TextPiece>,
                 source: &mut String,
                 font: &mut Option<Option<String>>| {
        if !run.is_empty() {
            let variant = font
                .take()
                .flatten()
                .and_then(|v| crate::tex::node_factory::variant(&v));
            nodes.push(Node::Text {
                text: Box::new(Text {
                    source: std::mem::take(source),
                    parts: std::mem::take(run),
                }),
                variant,
                span: Span::NONE,
            });
        }
        *font = None;
    };
    for piece in pieces {
        match piece {
            Piece::Text { text, variant } => {
                if font.as_ref().is_some_and(|f| *f != variant) {
                    flush(&mut nodes, &mut run, &mut source, &mut font);
                }
                font = Some(variant);
                source.push_str(&text);
                match run.last_mut() {
                    Some(TextPiece::Plain(last)) => last.push_str(&text),
                    _ => run.push(TextPiece::Plain(text)),
                }
            }
            Piece::Math { node, source: math } => {
                source.push_str(&math);
                run.push(TextPiece::Math(node));
            }
            Piece::Node(node) => {
                flush(&mut nodes, &mut run, &mut source, &mut font);
                nodes.push(node);
            }
        }
    }
    flush(&mut nodes, &mut run, &mut source, &mut font);
    nodes
}
