//! MathJax's `NodeFactory.ts`, building formula-core's AST.
//!
//! MathJax's methods make MathML nodes through the node factory
//! (`parser.create('token', 'mi', def, c)`); here they make AST nodes,
//! through the functions of this module, which keep the AST's conventions
//! in one place.

use crate::ast::Node;
use crate::ast::Span;

/// What a parser gives back (`TexParser.mml()`, `ParseArg`): a node, or
/// MathJax's inferred row, the nodes of a list that has no node of its own
/// (several, or none). Pushed, an inferred row's nodes are pushed one by
/// one, as `TexParser.Push` pushes an inferred `mrow`'s children.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mml {
    Node(Node),
    Inferred(Vec<Node>),
}

impl Mml {
    /// The node: an inferred row is a row.
    pub(crate) fn into_node(self) -> Node {
        match self {
            Mml::Node(node) => node,
            Mml::Inferred(nodes) => Node::Row(nodes, Span::NONE),
        }
    }

    /// The nodes: an inferred row's, or the one node.
    pub(crate) fn into_nodes(self) -> Vec<Node> {
        match self {
            Mml::Node(node) => vec![node],
            Mml::Inferred(nodes) => nodes,
        }
    }
}

/// [`to_mml`] keeping whether the row is inferred.
pub(crate) fn to_mml_inferred(mut nodes: Vec<Node>, force_row: bool) -> Mml {
    if nodes.len() == 1 && !force_row {
        return Mml::Node(nodes.pop().expect("one node"));
    }
    Mml::Inferred(nodes)
}

use crate::ast::AtomClass;
use crate::symbols::{self, Kind};
use crate::variants::Variant;

use super::stack_item::{EnvList, EnvProp};

/// A MathML `mathvariant` (MathJax's fonts, `-tex-` ones included) as a
/// math alphabet. `None` for the default (`""`) and for a variant formula-
/// core has no alphabet for.
pub(crate) fn variant(name: &str) -> Option<Variant> {
    Some(match name {
        "normal" => Variant::Normal,
        "italic" | "-tex-mathit" => Variant::Italic,
        "bold" => Variant::Bold,
        "bold-italic" => Variant::BoldItalic,
        // The bbm, dsfont and bboldx fonts: Unicode has one double-struck
        // alphabet, upright and of normal weight, so their bold, light,
        // sans-serif and typewriter ones are it too.
        "double-struck"
        | "-bbm-normal"
        | "-bbm-bold"
        | "-bbm-sans-serif"
        | "-bbm-sans-serif-bold"
        | "-bbm-monospace"
        | "-ds-rm"
        | "-ds-ss"
        | "-bboldx"
        | "-bboldx-light"
        | "-bboldx-bold" => Variant::DoubleStruck,
        "fraktur" => Variant::Fraktur,
        "bold-fraktur" => Variant::BoldFraktur,
        "script" | "-tex-calligraphic" => Variant::Script,
        "bold-script" | "-tex-bold-calligraphic" => Variant::BoldScript,
        "sans-serif" => Variant::SansSerif,
        "bold-sans-serif" => Variant::SansSerifBold,
        "sans-serif-italic" => Variant::SansSerifItalic,
        "sans-serif-bold-italic" => Variant::SansSerifBoldItalic,
        "monospace" => Variant::Monospace,
        _ => return None,
    })
}

/// The font settings of an environment: the math alphabet (`font`) and
/// whether `\boldsymbol` is in effect.
pub(crate) fn font_of(env: &EnvList) -> (Option<Variant>, bool) {
    let font = env.get("font").and_then(EnvProp::as_str).and_then(variant);
    let bold = env.get("boldsymbol").is_some_and(EnvProp::truthy);
    (font, bold)
}

/// A character typed in math, or a symbol's character, set as TeX sets
/// one of its kind in the font in effect.
pub(crate) fn symbol(c: char, class: AtomClass, kind: Kind, env: &EnvList) -> Node {
    let (font, bold) = font_of(env);
    Node::Symbol {
        ch: symbols::styled(c, kind, font, bold),
        class,
        span: Span::NONE,
    }
}

/// A typed character (`ParseMethods.variable`, `digit`, base's `Other`):
/// its class and kind as TeX's math codes give them.
pub(crate) fn typed_char(c: char, env: &EnvList) -> Node {
    let (ch, class, kind) = symbols::classify_char(c);
    symbol(ch, class, kind, env)
}

/// MathJax's `TeXAtom` of class ORD around `items` (a `{...}` group): as
/// in TeX (tex.web §1186), a group holding a single Ord character is that
/// character, so `\hat{f}` and `{x}^2` behave like `\hat f` and `x^2`.
/// Other single atoms stay grouped, which is how `{=}` acts as an Ord.
pub(crate) fn ord_atom(mut items: Vec<Node>) -> Node {
    // (A character html's `\style` is on is that character.)
    if let [node] = items.as_slice()
        && let Node::Symbol {
            class: AtomClass::Ord,
            ..
        } = node.unstyled()
    {
        return items.remove(0);
    }
    Node::Row(items, Span::NONE)
}

use crate::ast::{ColumnAlign, GenFrac};

/// A delimiter's character, as `GetDelimiter` gives it: `None` for the
/// null delimiter (`.`, MathJax's empty string).
pub(crate) fn delimiter_char(delim: Option<&str>) -> Option<char> {
    delim.and_then(|d| d.chars().next())
}

/// `OverItem`'s fraction (`mfrac`, with `ParseUtil.fixedFence` for
/// delimiters): plain TeX's generalized fraction of the numerator's and
/// denominator's lists. A size or a color set in the numerator before
/// `\over` is a font change in TeX, which covers the denominator and the
/// fraction too, while what came before it in the numerator keeps its
/// own. (A style switch, a list item, stays in the numerator.)
pub(crate) fn over(
    num: Vec<Node>,
    den: Vec<Node>,
    thickness: Option<f32>,
    open: Option<&str>,
    close: Option<&str>,
) -> Node {
    let size = num.iter().rev().find_map(|n| match n {
        Node::SizeSwitch(size, _) => Some(*size),
        _ => None,
    });
    let color = num.iter().rev().find_map(|n| match n {
        Node::ColorSwitch(color, _) => Some(*color),
        _ => None,
    });
    Node::GenFrac(
        Box::new(GenFrac {
            num: Node::Row(num, Span::NONE),
            den: Node::Row(den, Span::NONE),
            thickness,
            style: None,
            open: delimiter_char(open),
            close: delimiter_char(close),
            num_align: ColumnAlign::Center,
            den_align: ColumnAlign::Center,
            size,
            color: color.flatten(),
        }),
        Span::NONE,
    )
}

/// `ParseUtil.fenced`: `\left open body \right close`.
pub(crate) fn fenced(open: Option<&str>, body: Vec<Node>, close: Option<&str>) -> Node {
    Node::Delimited {
        open: delimiter_char(open),
        body,
        close: delimiter_char(close),
        span: Span::NONE,
    }
}
