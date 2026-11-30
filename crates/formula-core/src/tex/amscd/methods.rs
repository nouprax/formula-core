//! MathJax's `amscd/AmsCdMethods.ts`, with amscd.sty's arrows.

use crate::tex::regexp::re;
use std::rc::Rc;

use crate::ast::{AtomClass, LapSide, Length, Node, Position, Span, Style};
use crate::tex::base::items::{AmsArray, Layout, as_array_mut, new_array};
use crate::tex::options::OptValue;
use crate::tex::stack_item::{EnvProp, Prop, StackItem, new_env};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, PResult, ParseResult};
use crate::tex::unit_util;

/// amsmath's `\Big`: the height of the vertical arrows (amscd.sty's
/// `\Big\downarrow`).
const BIG: f32 = 1.8;

/// The `amscd` block of the options, as a string, for `key`.
fn option(parser: &TexParser<'_>, key: &str) -> Option<OptValue> {
    parser
        .options()
        .get("amscd")
        .and_then(OptValue::as_map)
        .and_then(|m| m.get(key))
        .cloned()
}

/// A dimension of the options or the environment, as a length.
fn dimen(text: &str) -> Length {
    unit_util::length(text).unwrap_or_default()
}

/// The em a horizontal length of the options stands for (an absolute one
/// at 10pt, as array gaps are given).
fn em(parser: &TexParser<'_>, key: &str) -> f32 {
    option(parser, key)
        .and_then(|v| v.as_str().map(dimen))
        .map_or(0.0, |l| l.em)
}

/// `AmsCdMethods.CD`: `\begin{CD}`, an array whose arrows are at least
/// `\minCDarrowwidth` wide and `\minCDarrowheight` tall (the environment's,
/// else the `harrowsize` and `varrowsize` options).
pub(crate) fn cd(parser: &mut TexParser<'_>, begin: Box<dyn StackItem>, _: &[Arg]) -> PResult {
    parser.push(begin)?;
    let mut item = new_array(parser);
    item.base_mut().env = Some(new_env());
    let size = |key: &str, env: &str, parser: &TexParser<'_>| {
        parser
            .stack
            .env_get(env)
            .and_then(|e| e.as_str().map(String::from))
            .filter(|s| !s.is_empty())
            .or_else(|| option(parser, key).and_then(|v| v.as_str().map(String::from)))
            .unwrap_or_default()
    };
    let minw = size("harrowsize", "CD_minw", parser);
    let minh = size("varrowsize", "CD_minh", parser);
    item.base_mut().set_property("minw", minw);
    item.base_mut().set_property("minh", minh);
    item.layout = Layout::Ams(AmsArray::Cd {
        column_gap: em(parser, "colspace"),
        lineskip: em(parser, "rowspace"),
    });
    Ok(ParseResult::Item(item))
}

/// `AmsCdMethods.arrow`: `@` and what follows it (`@>a>b>`, `@<<<`,
/// `@VaVbV`, `@AAA`, `@=`, `@|`, `@.`), in its cell of the diagram: a
/// horizontal arrow in an odd column of an object row, the others in an
/// even column of an arrow row, empty cells put before it as needed. The
/// arrows are amscd.sty's: `\mathop{\hbox to w{\rightarrowfill@}}
/// \limits^{a}_{b}` at least `\minCDarrowwidth` wide and as wide as the
/// labels in `\scriptstyle\;{a}\;\;` (amsmath's `\ext@arrow`'s measure);
/// `\llap{$\vcenter{\hbox{$\scriptstyle a$}}$}\Big\downarrow\rlap{...}`;
/// two rules `\minCDarrowwidth` wide `2\ex@` apart for `@=`, and
/// `\Big\Vert` for `@|`. A `@` before anything else is the character.
pub(crate) async fn arrow(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let i = parser.i;
    let c = parser.get_next();
    let Some(c) = c.filter(|&c| re!("[><VA.|=]").test_char(c)) else {
        parser.i = i;
        return crate::tex::base::configuration::other(parser, name);
    };
    parser.i += 1;
    let open_cell = parser
        .stack
        .top(1)
        .is_none_or(|top| !top.is_kind("array") || top.size() > 0);
    if open_cell {
        cell(parser, name)?;
    }
    let (rows, row, minw, minh) = {
        let top = parser.stack.top_mut(1).expect("the diagram");
        let prop = |top: &dyn StackItem, key: &str| {
            top.get_property(key)
                .and_then(Prop::as_str)
                .map(dimen)
                .unwrap_or_default()
        };
        let (minw, minh) = (prop(top.as_ref(), "minw"), prop(top.as_ref(), "minh"));
        let array = as_array_mut(top.as_mut());
        let (rows, row) = array.map_or((0, 0), |a| (a.table.cells.len(), a.row.len()));
        (rows, row, minw, minh)
    };
    let arrow_row = rows % 2 == 1;
    for _ in 0..(row + usize::from(!arrow_row)) % 2 {
        cell(parser, name)?;
    }
    // The vertical arrows: `\Big`, or taller (MathJax's minimum height).
    let tall = |ch: char| Node::SizedDelimiter {
        delim: Some(ch),
        height: BIG.max(minh.em),
        class: AtomClass::Ord,
        span: Span::NONE,
    };
    let node = match c {
        '|' => Some(tall('\u{2016}')),
        '=' => Some(double_rule(minw)),
        '.' => None,
        _ => {
            let token = format!("{name}{c}");
            let a = parser.get_up_to(&token, &c.to_string())?;
            let b = parser.get_up_to(&token, &c.to_string())?;
            let label = async |parser: &TexParser<'_>, text: crate::tex::source::Source| {
                Ok::<_, TexError>(
                    parser
                        .sub_parse(text)
                        .await?
                        .map_or(Node::Row(Vec::new(), Span::NONE), |m| m.into_node()),
                )
            };
            let a = label(parser, a).await?;
            let b = if b.trim().is_empty() {
                None
            } else {
                Some(label(parser, b).await?)
            };
            Some(if c == '>' || c == '<' {
                let kerns = if c == '>' {
                    [0, 0, 5, 10]
                } else {
                    [0, 0, 10, 5]
                };
                let arrow = Node::XArrow {
                    ch: if c == '>' { '\u{2192}' } else { '\u{2190}' },
                    over: Some(Rc::new(a)),
                    under: b.map(Rc::new),
                    kerns,
                    under_kerns: kerns,
                    natural: Some(crate::ast::ArrowWidth::Length(minw)),
                    span: Span::NONE,
                };
                if option(parser, "hideHorizontalLabels").is_some_and(|v| v.truthy()) {
                    // MathJax's `<mpadded height=".67em" depth="0">`.
                    Node::Row(
                        vec![
                            Node::Smash {
                                body: Box::new(arrow),
                                top: true,
                                bottom: true,
                                span: Span::NONE,
                            },
                            Node::Strut {
                                height: 0.67,
                                depth: 0.0,
                                span: Span::NONE,
                            },
                        ],
                        Span::NONE,
                    )
                } else {
                    arrow
                }
            } else {
                let side = |side: LapSide, label: Node| Node::Lap {
                    side,
                    body: Box::new(Node::VBox {
                        body: Box::new(Node::Row(
                            vec![Node::StyleSwitch(Style::Script, Span::NONE), label],
                            Span::NONE,
                        )),
                        position: Position::Center,
                        width: None,
                        span: Span::NONE,
                    }),
                    span: Span::NONE,
                };
                let empty = |n: &Node| matches!(n, Node::Row(items, _) if items.is_empty());
                let mut items = Vec::new();
                if !empty(&a) {
                    items.push(side(LapSide::Left, a));
                }
                items.push(tall(if c == 'V' { '\u{2193}' } else { '\u{2191}' }));
                if let Some(b) = b {
                    items.push(side(LapSide::Right, b));
                }
                Node::Row(items, Span::NONE)
            })
        }
    };
    if let Some(node) = node {
        parser.push_node(node)?;
    }
    cell(parser, name)?;
    DONE
}

/// amscd.sty's `@=`: `\mathrel{\vbox{\hrule\@width\minCDarrowwidth
/// \vskip2\ex@\hrule\@width\minCDarrowwidth}}`, two rules on the baseline,
/// the lower one ending it.
fn double_rule(width: Length) -> Node {
    let rule = |raise: f32| Node::Rule {
        width,
        height: Length::absolute(0.04),
        depth: Length::default(),
        raise: Length::font(raise),
        visible: true,
        span: Span::NONE,
    };
    let back = Length {
        em: -width.em,
        unit: width.unit,
    };
    Node::Atom {
        class: AtomClass::Rel,
        body: Box::new(Node::Row(
            vec![rule(0.24), Node::Kern(back, Span::NONE), rule(0.0)],
            Span::NONE,
        )),
        span: Span::NONE,
    }
}

/// `AmsCdMethods.cell`: ends the diagram's cell. (MathJax also puts a
/// strut, 8.5pt high and 2pt deep, in the first cell of an object row;
/// the diagram's `\baselineskip` spaces its rows here, as in amscd.sty.)
fn cell(parser: &mut TexParser<'_>, name: &str) -> Result<(), TexError> {
    let mut item = parser.item_factory_create("cell");
    item.base_mut().set_property("isEntry", true);
    item.base_mut().set_property("name", name.to_string());
    parser.push(item)
}

/// `AmsCdMethods.minCDarrowwidth`: `\minCDarrowwidth{dimen}`, for the
/// diagrams after it in its group.
pub(crate) fn min_c_darrowwidth(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let dimen = parser.get_dimen(name)?;
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("CD_minw".into(), EnvProp::Str(dimen));
    DONE
}

/// `AmsCdMethods.minCDarrowheight`: `\minCDarrowheight{dimen}` (MathJax's;
/// amscd.sty's vertical arrows are `\Big`).
pub(crate) fn min_c_darrowheight(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let dimen = parser.get_dimen(name)?;
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("CD_minh".into(), EnvProp::Str(dimen));
    DONE
}
