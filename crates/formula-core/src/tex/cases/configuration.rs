//! MathJax's `cases/CasesConfiguration.ts`: `numcases` and `subnumcases`
//! (`CasesMethods`), their begin item and their tags.

use crate::ast::{Node, Span, Style};
use crate::tex::base::items::{EqnLayout, Layout, begin_check_item};
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::parse_options::ParseOptions;
use crate::tex::source::Source;
use crate::tex::stack_item::{BaseItem, Check, Prop, StackItem};
use crate::tex::tags::{AbstractTags, Tags};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::token_map::EnvMethod;
use crate::tex::types::{Arg, DONE, HandlerType, PResult, ParseResult};

use super::mappings;

/// `CasesBeginItem`: the `begin` item of `numcases` and `subnumcases`,
/// which lets the first `\end` of its environment through (it ends the
/// alignment) and ends with the second.
#[derive(Default)]
pub(crate) struct CasesBeginItem {
    base: BaseItem,
}

impl StackItem for CasesBeginItem {
    crate::stack_item_basics!("cases-begin");

    fn is_open(&self) -> bool {
        true
    }

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_kind("end")
            && item.get_name() == self.get_name()
            && self.base.get_property("end").is_some_and(Prop::truthy)
        {
            // MathJax pushes this item twice and pops one copy here.
            self.base.set_property("end", false);
            return Ok(Check::FAIL);
        }
        begin_check_item(self, item, options)
    }
}

/// `CasesTags`: MathJax's tags for `subnumcases` (`tags: 'cases'`),
/// numbering its rows `1a`, `1b`, ... Equations are numbered at layout
/// here (see [`crate::tex::tags`]), where `subnumcases` rows are lettered
/// whatever the `tags` option, as cases.sty letters them.
#[derive(Default)]
pub(crate) struct CasesTags(AbstractTags);

impl Tags for CasesTags {
    fn state(&mut self) -> &mut AbstractTags {
        &mut self.0
    }
}

/// The left-hand sides of the `numcases` environments being parsed (the
/// begin item's `left` property in MathJax).
#[derive(Default)]
struct LeftSides(Vec<Source>);

/// `CasesMethods.NumCases`: `\begin{numcases}{left}`: an alignment of
/// numbered rows, two left-aligned columns (cases.sty's: the first in
/// display style, the second text, a `\quad` after the first, at
/// `\normalbaselines` with `\jot` after each `\\`), with `left` and a
/// brace as tall as the rows before them. At `\end{numcases}` the
/// alignment ends, and the left-hand side is set beside it; a `\label` in
/// it labels the first row (cases.sty's `\refstepcounter{equation}` before
/// it).
pub(crate) fn num_cases(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    _: &[Arg],
) -> PResult {
    let name = begin.get_name();
    let closing = parser
        .stack
        .env_get("closing")
        .and_then(|c| c.as_str().map(String::from));
    if closing.as_deref() == Some(name.as_str()) {
        parser.stack.env().borrow_mut().remove("closing");
        let end = |parser: &TexParser<'_>| {
            let mut end = parser.item_factory_create("end");
            end.base_mut().set_property("name", name.clone());
            end
        };
        let item = end(parser);
        parser.push(item)?;
        let left = parser
            .configuration
            .formula_data("cases", LeftSides::default, |l| l.0.pop())
            .unwrap_or_default();
        let lhs = crate::tex::empheq::util::cell_block(parser, &left)?;
        let label = {
            let mut tags = parser.configuration.tags();
            let label = tags.label();
            tags.set_label("");
            label
        };
        if let Some(top) = parser.stack.top_mut(1) {
            if let Some(mut node) = top.base_mut().pop() {
                if let Node::Equations(eq, _) = &mut node {
                    if !label.is_empty() {
                        if let Some(spec) =
                            eq.tags.iter_mut().find(|t| !t.no_tag && t.label.is_none())
                        {
                            spec.label = Some(label);
                        }
                    }
                    // `\setbox\z@\hbox{$\displaystyle{#1{}}$}` and the brace
                    // box.
                    let mut group = vec![Node::StyleSwitch(Style::Display, Span::NONE)];
                    group.extend(lhs);
                    group.push(Node::Row(Vec::new(), Span::NONE));
                    let left = Node::Row(
                        vec![
                            Node::Row(group, Span::NONE),
                            Node::DisplayDelimiter {
                                delim: Some('{'),
                                open: true,
                                numcases: true,
                                span: Span::NONE,
                            },
                        ],
                        Span::NONE,
                    );
                    crate::tex::empheq::util::set_sides(
                        eq,
                        left,
                        Node::Row(Vec::new(), Span::NONE),
                    );
                }
                top.base_mut().push(node);
            }
        }
        let item = end(parser);
        parser.push(item)?;
        return DONE;
    }
    let left = parser.get_arg(&format!("\\begin{{{name}}}"))?;
    parser
        .configuration
        .formula_data("cases", LeftSides::default, |l| l.0.push(left));
    let mut array = crate::tex::ams::methods::eqn_array(parser, begin, true, true)?;
    array.0.layout = Layout::Equations {
        kind: crate::ast::EquationKind::Align,
        numbered: true,
        array: EqnLayout::NumCases {
            sub: name == "subnumcases",
        },
    };
    array.0.base_mut().set_property("numCases", true);
    Ok(ParseResult::Item(array))
}

/// `CasesMethods.Entry`: `&` in `numcases`: the rest of the row, up to
/// `\\`, `\cr`, `\end`, `\label` or a close brace, is text (an `&` in it
/// is an error); elsewhere base's `Entry`.
pub(crate) fn entry(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let numcases = parser
        .stack
        .top(1)
        .is_some_and(|t| t.get_property("numCases").is_some_and(Prop::truthy));
    if !numcases {
        return crate::tex::base::methods::entry(parser, name, args);
    }
    let mut item = parser.item_factory_create("cell");
    item.base_mut().set_property("isEntry", true);
    item.base_mut().set_property("name", name.to_string());
    parser.push(item)?;
    let tex = parser.string().clone();
    let b = tex.as_bytes();
    let mut braces = 0usize;
    let mut i = parser.i;
    while i < b.len() {
        match b[i] {
            b'{' => {
                braces += 1;
                i += 1;
            }
            b'}' if braces == 0 => break,
            b'}' => {
                braces -= 1;
                i += 1;
            }
            b'&' if braces == 0 => {
                return Err(TexError::new(
                    "ExtraCasesAlignTab",
                    "Extra alignment tab in text for numcase environment",
                    &[],
                ));
            }
            b'\\' => {
                // MathJax's `/^[a-z]+|./i` after the backslash. MathJax looks
                // at commands only outside groups, and moves on by the name's
                // length from the backslash, onto the command's last
                // character, so `\&` and `\}` are read again as a tab and a
                // brace (and in a group `\{` and `\}` count as braces). Here
                // every command is skipped whole, in a group too, so they are
                // characters, as in cases.sty; the commands that end the row
                // do so only outside groups.
                let rest = &tex[i + 1..];
                let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
                let cs = if letters > 0 {
                    Some(&rest[..letters])
                } else {
                    rest.chars().next().map(|c| &rest[..c.len_utf8()])
                };
                match cs {
                    None => break,
                    Some("\\" | "cr" | "end" | "label") if braces == 0 => break,
                    Some(cs) => i += 1 + cs.len(),
                }
            }
            _ => i += 1,
        }
    }
    let text = tex.slice(parser.i..i);
    let start = text.len() - text.trim_start().len();
    let text = text.slice_from(start);
    let node = crate::tex::parse_util::internal_math(parser, &text, None)?;
    // Read: the text is the call's (`&` and what follows it).
    parser.i = i;
    if let Some(node) = node {
        parser.push_node(node)?;
    }
    DONE
}

/// `CasesMethods.environment`: the environment's method, with a
/// `cases-begin` item.
pub(crate) fn environment(
    parser: &mut TexParser<'_>,
    env: &str,
    func: EnvMethod,
    args: &[Arg],
) -> PResult {
    let mut item = parser.item_factory_create("cases-begin");
    item.base_mut().set_property("name", env.to_string());
    item.base_mut().set_property("end", true);
    match func(parser, item, args)? {
        ParseResult::Item(item) => parser.push(item)?,
        other => return Ok(other),
    }
    DONE
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `CasesConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "cases",
    handler: &[
        (HandlerType::Environment, &["cases-env"]),
        (HandlerType::Character, &["cases-macros"]),
    ],
    items: &[("cases-begin", || Box::new(CasesBeginItem::default()))],
    tags: &[("cases", || Box::new(CasesTags::default()))],
    maps,
    ..Configuration::EMPTY
};
