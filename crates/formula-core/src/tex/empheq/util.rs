//! MathJax's `empheq/EmpheqUtil.ts`.
//!
//! MathJax puts the material beside a display in a column of its table,
//! in a cell that spans its rows (`rowspanCell`, made of `mpadded` and
//! `mphantom` copies of the table). Here it goes in the display's array
//! as its `sides` ([`Array::sides`]), set beside the rows as empheq.sty
//! sets it beside its display box.

use crate::ast::{Array, ColumnAlign, Equations, Node, Span, Style};
use crate::tex::regexp::re;
use crate::tex::source::Source;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;

/// `splitOptions(text, allowed)`: `key=value` pairs (MathJax's
/// `keyvalOptions`, `readKeyval`), the values with where they were typed;
/// a key not in `allowed` is an error.
pub(crate) fn split_options(
    text: &Source,
    allowed: &[&str],
) -> Result<Vec<(String, Source)>, TexError> {
    let options = crate::tex::parse_util::read_keyval(text, false)?;
    if let Some((key, _)) = options.iter().find(|(k, _)| !allowed.contains(&k.as_str())) {
        return Err(TexError::new("InvalidOption", "Invalid option: %1", &[key]));
    }
    Ok(options)
}

/// `cellBlock(tex, ...)`: the material `tex`, parsed where the display
/// ends.
pub(crate) async fn cell_block(
    parser: &TexParser<'_>,
    tex: &Source,
) -> Result<Vec<Node>, TexError> {
    Ok(parser
        .sub_parse(tex.clone())
        .await?
        .map_or(Vec::new(), |m| m.into_nodes()))
}

/// The display's array, made one (a one-cell array in display style)
/// for `equation`'s formula, whose sides go beside it.
fn display_array(eq: &mut Equations) -> &mut Array {
    if !matches!(eq.body.as_slice(), [Node::Array(..)]) {
        let body = std::mem::take(&mut eq.body);
        let cell = match <[Node; 1]>::try_from(body) {
            Ok([row @ Node::Row(..)]) => row,
            Ok([other]) => Node::Row(vec![other], Span::NONE),
            Err(many) => Node::Row(many, Span::NONE),
        };
        let mut rows = crate::tex::arrays::Rows {
            cells: vec![vec![cell]],
            ..Default::default()
        };
        let array = Array {
            columns: vec![ColumnAlign::Center],
            style: Style::Display,
            strut: (0.0, 0.0),
            ..crate::tex::arrays::grid(&mut rows)
        };
        eq.body = vec![Node::Array(Box::new(array), Span::NONE)];
    }
    match eq.body.as_mut_slice() {
        [Node::Array(array, _)] => array,
        _ => unreachable!("an array"),
    }
}

/// `left(table, original, left, parser)` and `right(...)`: `left` and
/// `right` (math lists, either empty) beside the display `node`, which
/// takes part in their spacing as the Ord its box is in empheq.sty
/// (`$left\EQ_innerbox:{display}right$`).
pub(crate) fn sides(node: &mut Node, left: Vec<Node>, right: Vec<Node>) {
    let Node::Equations(eq, _) = node else {
        return;
    };
    let display = || Node::Row(Vec::new(), Span::NONE);
    let mut left = left;
    if !left.is_empty() {
        left.push(display());
    }
    let mut right = right;
    if !right.is_empty() {
        right.insert(0, display());
    }
    set_sides(
        eq,
        Node::Row(left, Span::NONE),
        Node::Row(right, Span::NONE),
    );
}

/// Sets the sides of `eq`'s display.
pub(crate) fn set_sides(eq: &mut Equations, left: Node, right: Node) {
    display_array(eq).sides = Some(Box::new([left, right]));
}

/// `allowEnv`: the environments empheq takes.
const ALLOW_ENV: [&str; 6] = [
    "equation", "align", "gather", "flalign", "alignat", "multline",
];

/// `checkEnv(env)`.
pub(crate) fn check_env(env: &str) -> bool {
    ALLOW_ENV.contains(&re!(r"\*$").replace(env, "").as_str())
}
