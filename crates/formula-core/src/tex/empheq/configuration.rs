//! MathJax's `empheq/EmpheqConfiguration.ts`: the `empheq` environment
//! and its delimiters (`EmpheqMethods`).

use crate::ast::{Node, Span};
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::regexp::re;
use crate::tex::source::Source;
use crate::tex::stack_item::{EnvProp, StackItem};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::{mappings, util};

/// The `left` and `right` of the `empheq` environments being parsed (the
/// begin item's properties in MathJax, which keeps them as strings; here
/// with where they were typed).
#[derive(Default)]
struct Sides(Vec<[Option<Source>; 2]>);

/// The name of the environment `empheq` wraps (MathJax's
/// `parser.stack.global.empheq`).
fn inner_env(parser: &TexParser<'_>) -> String {
    parser
        .stack
        .global
        .borrow()
        .get("empheq")
        .and_then(|e| e.as_str().map(String::from))
        .unwrap_or_default()
}

/// `EmpheqMethods.Empheq`: `\begin{empheq}[left=...,right=...]{env}`
/// parses `\begin{env}` in its place (with `{n}` for `env=n`); at
/// `\end{empheq}` the environment ends, and `left` and `right` are set
/// beside its display.
pub(crate) fn empheq(
    parser: &mut TexParser<'_>,
    mut begin: Box<dyn StackItem>,
    _: &[Arg],
) -> PResult {
    let name = begin.get_name();
    let closing = parser
        .stack
        .env_get("closing")
        .and_then(|c| c.as_str().map(String::from));
    if closing.as_deref() == Some(name.as_str()) {
        parser.stack.env().borrow_mut().remove("closing");
        let env = inner_env(parser);
        let mut end = parser.item_factory_create("end");
        end.base_mut().set_property("name", env);
        parser.push(end)?;
        parser
            .stack
            .global
            .borrow_mut()
            .insert("empheq".into(), EnvProp::Str(String::new()));
        let [left, right] = parser
            .configuration
            .formula_data("empheq", Sides::default, |s| s.0.pop())
            .unwrap_or_default();
        // `adjustTable`: the sides parsed where the display ends.
        if left.is_some() || right.is_some() {
            let parse = |parser: &TexParser<'_>, tex: Option<Source>| match tex {
                Some(tex) => util::cell_block(parser, &tex),
                None => Ok(Vec::new()),
            };
            let left = parse(parser, left)?;
            let right = parse(parser, right)?;
            if let Some(top) = parser.stack.top_mut(1) {
                if let Some(mut node) = top.base_mut().pop() {
                    util::sides(&mut node, left, right);
                    top.base_mut().push(node);
                }
            }
        }
        let mut end = parser.item_factory_create("end");
        end.base_mut().set_property("name", name);
        parser.push(end)?;
        return DONE;
    }
    crate::tex::base::methods::check_eqn_env(parser, true)?;
    let cmd = format!("\\begin{{{name}}}");
    let opts = parser.get_brackets(&cmd, false)?;
    let arg = parser.get_arg(&cmd)?;
    let parts = re!("=").split(arg.as_str());
    let env = parts.first().copied().unwrap_or("").to_string();
    let n = parts.get(1).map(|n| n.to_string());
    if !util::check_env(&env) {
        return Err(TexError::new(
            "EmpheqInvalidEnv",
            "Invalid environment \"%1\" for %2",
            &[&env, &name],
        ));
    }
    begin.base_mut().set_property("nestStart", true);
    let mut sides: [Option<Source>; 2] = [None, None];
    if let Some(opts) = opts.filter(|o| !o.is_empty()) {
        for (key, value) in util::split_options(&opts, &["left", "right"])? {
            sides[usize::from(key == "right")] = Some(value);
        }
    }
    parser
        .configuration
        .formula_data("empheq", Sides::default, |s| s.0.push(sides));
    parser
        .stack
        .global
        .borrow_mut()
        .insert("empheq".into(), EnvProp::Str(env.clone()));
    let at = parser.call_span();
    let mut text = Source::synthetic(&format!("\\begin{{{env}}}"), at);
    if let Some(n) = n.filter(|n| !n.is_empty()) {
        text.push_str_at(&format!("{{{n}}}"), at);
    }
    text.push(&parser.rest());
    parser.set_string(text);
    parser.i = 0;
    parser.push(begin)?;
    DONE
}

/// Whether an empheq delimiter command is a left one (`\empheql...`,
/// `\empheqbigl...`).
fn is_left(name: &str) -> bool {
    let rest = name.trim_start_matches('\\').trim_start_matches("empheq");
    rest.trim_start_matches("big").starts_with('l')
}

/// `EmpheqMethods.EmpheqMO`: `\empheqlbrace` and friends, `c` as tall as
/// the display beside it (empheq.sty's `\left c\vphantom{display}\right.`;
/// the `big` ones, which also cover empheq.sty's `innerbox`, the same, as
/// MathJax has no `innerbox`).
pub(crate) fn empheq_mo(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let c = args.first().and_then(Arg::as_str).unwrap_or("");
    parser.push_node(Node::DisplayDelimiter {
        delim: c.chars().next(),
        open: is_left(name),
        numcases: false,
        span: Span::NONE,
    })?;
    DONE
}

/// `EmpheqMethods.EmpheqDelim`: `\empheql<delim>`, `\empheqr<delim>` and
/// the `big` ones.
pub(crate) fn empheq_delim(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let c = parser.get_delimiter(name, false)?;
    parser.push_node(Node::DisplayDelimiter {
        delim: crate::tex::node_factory::delimiter_char(Some(&c)),
        open: is_left(name),
        numcases: false,
        span: Span::NONE,
    })?;
    DONE
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `EmpheqConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "empheq",
    handler: &[
        (HandlerType::Macro, &["empheq-macros"]),
        (HandlerType::Environment, &["empheq-env"]),
    ],
    maps,
    ..Configuration::EMPTY
};
