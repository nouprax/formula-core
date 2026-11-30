//! MathJax's `bussproofs/BussproofsMethods.ts`.
//!
//! MathJax builds MathML tables (`createRule`), which its post-filters
//! move into place once measured; here the proof commands build
//! [`Node::Inference`]s and [`Node::Sequent`]s, which layout sets as
//! bussproofs.sty does.

use crate::ast::{Inference, Node, ProofLine, Span};
use crate::tex::parse_options::MAX_DEPTH;
use crate::tex::parse_util;
use crate::tex::source::Source;
use crate::tex::stack::too_deep;
use crate::tex::stack_item::{Prop, StackItem};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, PResult, ParseResult};

use super::items::ProofTreeItem;

/// The proof tree on top of the stack: the error MathJax's proof commands
/// give if it is not there.
fn proof_tree<'p>(parser: &'p mut TexParser<'_>) -> Result<&'p mut ProofTreeItem, TexError> {
    parser
        .stack
        .top_mut(1)
        .and_then(|top| top.downcast_mut::<ProofTreeItem>())
        .ok_or_else(|| {
            TexError::new(
                "IllegalProofCommand",
                "Proof commands only allowed in prooftree environment.",
                &[],
            )
        })
}

/// `paddedContent`: the text `content` (spaces trimmed), with its `$...$`
/// math (MathJax pads it by `.5ex` on each side; bussproofs.sty's
/// `\ScoreOverhang` is layout's). Empty text is an empty row.
async fn padded_content(parser: &TexParser<'_>, content: &Source) -> Result<Node, TexError> {
    let text = content.trim_spaces();
    let node = parse_util::internal_math(parser, &text, None).await?;
    let mut node = node.unwrap_or(Node::Row(Vec::new(), Span::NONE));
    if node.span().is_none() {
        *node.span_mut() = parser.call_span();
    }
    Ok(node)
}

/// How deep `node` nests: what it adds to the depth of a proof it is put
/// in. A proof in an axiom, a conclusion or a label (`$...$`) nests its
/// own inferences, which its parse does not count once it is done.
fn ast_depth(node: &mut Node) -> usize {
    // The deepest node's level, walking the tree with a stack of its own.
    let mut deepest = 0;
    let mut pending = vec![(node, 1)];
    while let Some((node, level)) = pending.pop() {
        deepest = deepest.max(level);
        node.for_each_child_mut(&mut |child| pending.push((child, level + 1)));
    }
    deepest
}

/// A line style of MathJax's (`none`, `solid`, `dashed`) and of
/// bussproofs.sty's (`dotted`, `double`).
fn line_style(name: &str) -> ProofLine {
    match name {
        "none" => ProofLine::None,
        "dashed" => ProofLine::Dashed,
        "dotted" => ProofLine::Dotted,
        "double" => ProofLine::Double,
        _ => ProofLine::Solid,
    }
}

/// `parseFCenterLine`: `$premise \fCenter conclusion$` after `name`, each
/// part (and `\fCenter`) parsed as math, as a [`Node::Sequent`].
async fn parse_fcenter_line(parser: &mut TexParser<'_>, name: &str) -> Result<Node, TexError> {
    if parser.get_next() != Some('$') {
        return Err(TexError::new(
            "IllegalUseOfCommand",
            "Use of %1 does not match its definition.",
            &[name],
        ));
    }
    parser.i += 1;
    let axiom = parser.get_up_to(name, "$")?;
    const FCENTER: &str = "\\fCenter";
    let Some(at) = axiom.find(FCENTER) else {
        return Err(TexError::new(
            "MissingProofCommand",
            "Missing %1 in %2.",
            &[FCENTER, name],
        ));
    };
    // `axiom.split('\\fCenter')`'s first two parts.
    let prem = axiom.slice(0..at);
    let after = at + FCENTER.len();
    let conc_end = axiom[after..]
        .find(FCENTER)
        .map_or(axiom.len(), |k| after + k);
    let conc = axiom.slice(after..conc_end);
    let fcenter = axiom.slice(at..after);
    let parse = async |text: Source| -> Result<Node, TexError> {
        Ok(match parser.sub_parse(text).await? {
            Some(mml) => mml.into_node(),
            None => Node::Row(Vec::new(), Span::NONE),
        })
    };
    let premise = parse(prem).await?;
    let conclusion = parse(conc).await?;
    let center = parse(fcenter).await?;
    // The sequent spans what is between the dollar signs.
    let span = match axiom.len() {
        0 => Span::NONE,
        n => axiom.byte_span(0).union(axiom.byte_span(n - 1)),
    };
    Ok(Node::Sequent(Box::new([premise, center, conclusion]), span))
}

/// `Prooftree`: `\begin{prooftree}`: the begin item, then the proof
/// tree's, with a solid line and the root at the bottom.
pub(crate) fn prooftree(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    _: &[Arg],
) -> PResult {
    let name = begin.get_name();
    parser.push(begin)?;
    let mut item = parser.item_factory_create("proofTree");
    item.base_mut()
        .set_property("name", name)
        .set_property("line", "solid")
        .set_property("currentLine", "solid")
        .set_property("rootAtTop", false);
    Ok(ParseResult::Item(item))
}

/// `Axiom`: `\AxiomC{text}`.
pub(crate) async fn axiom(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    proof_tree(parser)?;
    let arg = parser.get_arg(name)?;
    let mut content = padded_content(parser, &arg).await?;
    let depth = ast_depth(&mut content);
    let top = proof_tree(parser)?;
    top.base_mut().push(content);
    top.depths.push(depth);
    DONE
}

/// The next inference's settings, taken from the proof tree (`left` and
/// `right` reset, `currentLine` back to `line`): its line, its labels,
/// and whether its root is at the top.
fn take_settings(top: &mut ProofTreeItem) -> (ProofLine, Option<Node>, Option<Node>, bool) {
    let base = top.base_mut();
    let prop = |base: &crate::tex::stack_item::BaseItem, key: &str| {
        base.get_property(key)
            .and_then(Prop::as_str)
            .unwrap_or("solid")
            .to_string()
    };
    let style = prop(base, "currentLine");
    let line = prop(base, "line");
    if style != line {
        base.set_property("currentLine", line);
    }
    let label = |p: Option<Prop>| match p {
        Some(Prop::Node(node)) => Some(node),
        _ => None,
    };
    let left = label(base.take_property("left"));
    let right = label(base.take_property("right"));
    let root_at_top = base.get_property("rootAtTop").is_some_and(Prop::truthy);
    (line_style(&style), left, right, root_at_top)
}

/// `Inference` and `InferenceF`: the top `n` proofs as the premises of
/// an inference whose conclusion `conclusion` reads.
async fn infer(
    parser: &mut TexParser<'_>,
    args: &[Arg],
    conclusion: impl AsyncFnOnce(&mut TexParser<'_>) -> Result<Node, TexError>,
) -> PResult {
    let n = args.first().and_then(Arg::as_num).unwrap_or(1.0) as usize;
    let top = proof_tree(parser)?;
    if top.base().size() < n {
        return Err(TexError::new(
            "BadProofTree",
            "Proof tree badly specified.",
            &[],
        ));
    }
    let mut premises: Vec<Node> = (0..n).filter_map(|_| top.base_mut().pop()).collect();
    premises.reverse();
    // The proof nests one inference deeper than its premises: within the
    // parser's bound (not MathJax's), as other nesting is.
    let premises_depth = (0..n).filter_map(|_| top.depths.pop()).max().unwrap_or(0);
    if parser.configuration.levels.get() + premises_depth + 1 > MAX_DEPTH {
        return Err(too_deep());
    }
    let mut conclusion = conclusion(parser).await?;
    let span = parser.call_span();
    let top = proof_tree(parser)?;
    let (line, mut left, mut right, root_at_top) = take_settings(top);
    // As deep as the deepest of its premises, conclusion and labels.
    let depth = [Some(&mut conclusion), left.as_mut(), right.as_mut()]
        .into_iter()
        .flatten()
        .map(ast_depth)
        .fold(premises_depth, usize::max)
        + 1;
    if parser.configuration.levels.get() + depth > MAX_DEPTH {
        return Err(too_deep());
    }
    let top = proof_tree(parser)?;
    top.depths.push(depth);
    top.base_mut().push(Node::Inference(
        Box::new(Inference {
            premises,
            conclusion,
            left,
            right,
            line,
            root_at_top,
        }),
        span,
    ));
    DONE
}

/// `Inference`: `\UnaryInfC{text}` and the others: an inference of the
/// top `args[0]` proofs.
pub(crate) async fn inference(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    infer(parser, args, async |parser| {
        let arg = parser.get_arg(name)?;
        padded_content(parser, &arg).await
    })
    .await
}

/// `Label`: `\LeftLabel{text}` and `\RightLabel{text}` (`args[0]`, the
/// side), for the next inference.
pub(crate) async fn label(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    proof_tree(parser)?;
    let arg = parser.get_arg(name)?;
    let mut content = parse_util::internal_math(parser, &arg, None)
        .await?
        .unwrap_or(Node::Row(Vec::new(), Span::NONE));
    if content.span().is_none() {
        *content.span_mut() = parser.call_span();
    }
    let side = match args.first().and_then(Arg::as_str) {
        Some("left") => "left",
        _ => "right",
    };
    proof_tree(parser)?.base_mut().set_property(side, content);
    DONE
}

/// `SetLine`: `\solidLine`, `\dashedLine`, `\noLine` and the others: the
/// next inference's line (`args[0]`), and every one's after it if
/// `args[1]` (the `\always` forms).
pub(crate) fn set_line(parser: &mut TexParser<'_>, _: &str, args: &[Arg]) -> PResult {
    let style = args
        .first()
        .and_then(Arg::as_str)
        .unwrap_or("solid")
        .to_string();
    let always = args.get(1).is_some_and(Arg::truthy);
    let base = proof_tree(parser)?.base_mut();
    base.set_property("currentLine", style.clone());
    if always {
        base.set_property("line", style);
    }
    DONE
}

/// `RootAtTop`: `\rootAtTop`, `\rootAtBottom` and their `\always` forms:
/// whether the inferences after it have their root at the top.
pub(crate) fn root_at_top(parser: &mut TexParser<'_>, _: &str, args: &[Arg]) -> PResult {
    let top = args.first().is_some_and(Arg::truthy);
    proof_tree(parser)?
        .base_mut()
        .set_property("rootAtTop", top);
    DONE
}

/// `AxiomF`: `\Axiom$premise \fCenter conclusion$`.
pub(crate) async fn axiom_f(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    proof_tree(parser)?;
    let mut line = parse_fcenter_line(parser, name).await?;
    let depth = ast_depth(&mut line);
    let top = proof_tree(parser)?;
    top.base_mut().push(line);
    top.depths.push(depth);
    DONE
}

/// `FCenter`: `\fCenter`, which makes nothing (bussproofs.sty's is
/// `\relax`).
pub(crate) fn f_center(_: &mut TexParser<'_>, _: &str, _: &[Arg]) -> PResult {
    DONE
}

/// `InferenceF`: `\UnaryInf$premise \fCenter conclusion$` and the others.
pub(crate) async fn inference_f(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    infer(parser, args, async |parser| {
        parse_fcenter_line(parser, name).await
    })
    .await
}
