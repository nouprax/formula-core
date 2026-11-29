//! The TeX input: a translation of MathJax 4's TeX input jax. See
//! `docs/mathjax-architecture.md` for how its parts map to MathJax's.

pub(crate) mod arrays;
pub(crate) mod column_parser;
pub(crate) mod configuration;
pub(crate) mod enclose_util;
pub(crate) mod map_handler;
pub(crate) mod node_factory;
pub(crate) mod options;
pub(crate) mod packages;
pub(crate) mod parse_methods;
pub(crate) mod parse_options;
pub(crate) mod parse_util;
pub(crate) mod prioritized_list;
pub(crate) mod source;
pub(crate) mod stack;
pub(crate) mod stack_item;
pub(crate) mod stack_item_factory;
pub(crate) mod tags;
pub(crate) mod tex_error;
pub(crate) mod tex_parser;
pub(crate) mod token;
pub(crate) mod token_map;
pub(crate) mod types;
pub(crate) mod unit_util;

pub(crate) mod action;
pub(crate) mod ams;
pub(crate) mod amscd;
pub(crate) mod autoload;
pub(crate) mod base;
pub(crate) mod bbm;
pub(crate) mod bboldx;
pub(crate) mod bbox;
pub(crate) mod begingroup;
pub(crate) mod boldsymbol;
pub(crate) mod braket;
pub(crate) mod bussproofs;
pub(crate) mod cancel;
pub(crate) mod cases;
pub(crate) mod centernot;
pub(crate) mod color;
pub(crate) mod colortbl;
pub(crate) mod colorv2;
pub(crate) mod configmacros;
pub(crate) mod dsfont;
pub(crate) mod empheq;
pub(crate) mod enclose;
pub(crate) mod extpfeil;
pub(crate) mod fontsizev3;
pub(crate) mod gensymb;
pub(crate) mod html;
pub(crate) mod mathtools;
pub(crate) mod mhchem;
pub(crate) mod newcommand;
pub(crate) mod noerrors;
pub(crate) mod noundefined;
pub(crate) mod physics;
pub(crate) mod require;
#[cfg(test)]
pub(crate) mod retry;
pub(crate) mod setoptions;
pub(crate) mod tagformat;
pub(crate) mod texhtml;
pub(crate) mod textcomp;
pub(crate) mod textmacros;
pub(crate) mod unicode;
pub(crate) mod units;
pub(crate) mod upgreek;
pub(crate) mod verb;

use crate::ast::Node;
use crate::ast::Span;

use configuration::ParserConfiguration;
use node_factory::Mml;
use options::{OptValue, OptionList, user_options};
use parse_options::ParseOptions;
use source::Source;
use stack_item::{EnvList, EnvProp};
use tex_error::TexError;
use tex_parser::TexParser;

/// `TeX.OPTIONS`: the jax's own options.
pub(crate) fn tex_options() -> OptionList {
    crate::options! {
        "packages" => OptValue::List(vec!["base".into()]),
        "maxBuffer" => 5.0 * 1024.0,
        "maxTemplateSubtitutions" => 10000.0,
        "mathStyle" => "TeX",
    }
}

/// `TeX`: the input jax.
pub(crate) struct TeX {
    parse_options: std::rc::Rc<ParseOptions>,
    /// The parse options as made, which [`TeX::reset`] puts back.
    pristine: parse_options::Pristine,
}

impl TeX {
    /// `new TeX(options)`: loads `options.packages` and sets the options,
    /// which are the jax's, the packages' (each in a block named after the
    /// package), and the tags'.
    pub(crate) fn new(user: &OptionList) -> Result<Self, String> {
        let mut options = tex_options();
        let tags_options = tags::TagsFactory::options();
        // Each a name, or MathJax's `[name, priority]`.
        let packages: Vec<(String, Option<i32>)> = match user.get("packages") {
            Some(OptValue::List(list)) => list
                .iter()
                .filter_map(|p| match p {
                    OptValue::List(pair) => match &pair[..] {
                        [name, priority] => Some((
                            name.as_str()?.to_string(),
                            priority.as_num().map(|n| n as i32),
                        )),
                        _ => None,
                    },
                    other => Some((other.as_str()?.to_string(), None)),
                })
                .collect(),
            _ => vec![("base".to_string(), None)],
        };
        // A package's `requires` before it (not MathJax's: see
        // `Configuration::requires`).
        let mut listed: Vec<(String, Option<i32>)> = Vec::new();
        for (p, priority) in &packages {
            if let Some(conf) = configuration::configuration_handler::get(p) {
                for r in conf.requires {
                    if !packages.iter().chain(&listed).any(|(q, _)| q == r) {
                        listed.push((r.to_string(), None));
                    }
                }
            }
            listed.push((p.clone(), *priority));
        }
        let packages: Vec<(&str, Option<i32>)> = listed
            .iter()
            .map(|(p, priority)| (p.as_str(), *priority))
            .collect();
        let configuration = ParserConfiguration::new(&packages, &["tex"])?;
        let mut configuration = configuration;
        configuration.init();
        let mut own = OptionList::new();
        let mut rest = OptionList::new();
        for (key, value) in user {
            if options.contains_key(key) {
                own.insert(key.clone(), value.clone());
            } else {
                rest.insert(key.clone(), value.clone());
            }
        }
        user_options(&mut options, &[&own])?;
        // Options for a package not loaded (yet: `\require` may load it):
        // its defaults, so that they are kept.
        let extra: Vec<OptionList> = rest
            .keys()
            .filter_map(|k| configuration::configuration_handler::get(k).map(|c| (c.options)()))
            .collect();
        let mut defaults: Vec<&OptionList> = vec![&options, &tags_options];
        defaults.extend(extra.iter());
        let parse_options = ParseOptions::new(configuration, &defaults);
        user_options(&mut parse_options.options_mut(), &[&rest])?;
        texhtml::configuration::check_options(&parse_options.options())?;
        parse_options.config();
        parse_options.set_tags()?;
        Ok(TeX {
            pristine: parse_options.pristine(),
            parse_options: parse_options.share(),
        })
    }

    /// Undoes what the formulas parsed so far changed (definitions,
    /// packages `\require` loaded, options), so that the parser parses the
    /// next formula as a new one made with the same options would.
    pub(crate) fn reset(&self) -> Result<(), String> {
        self.parse_options.reset(&self.pristine)
    }

    /// Whether anything but this parser holds its parse options (a `\ref`
    /// laid out later keeps them).
    pub(crate) fn is_shared(&self) -> bool {
        std::rc::Rc::strong_count(&self.parse_options) > 1
    }

    pub(crate) fn parse_options(&self) -> &ParseOptions {
        &self.parse_options
    }

    /// `formatError`: the node a formula `latex` with an error shows, if a
    /// package gives one (noerrors' `error` creator, with the message's
    /// first line). Without one, MathJax shows an `merror` of the message;
    /// formula-core gives the error to the caller.
    pub(crate) fn format_error(&self, message: &str, id: &str, latex: &str) -> Option<Node> {
        let create = *self.parse_options.configuration().nodes.get("error")?;
        let message = message.split('\n').next().unwrap_or("");
        Some(create(message, id, latex))
    }

    /// `compile`: parses a formula, displayed or not.
    pub(crate) fn compile(&self, latex: &str, display: bool) -> Result<Node, TexError> {
        self.parse_options.clear();
        self.parse_options.length.set(latex.len());
        // `preFilters` (begingroup's), on the formula's text.
        let pre: Vec<_> = self
            .parse_options
            .configuration()
            .preprocessors
            .iter()
            .copied()
            .collect();
        let mut text = latex.to_string();
        for filter in pre {
            filter(&mut text, &self.parse_options);
        }
        let latex = text.as_str();
        let mut result = self.parse(latex, display);
        // `postFilters`, after an error too (MathJax runs them on the
        // `merror` it makes).
        let post: Vec<_> = self
            .parse_options
            .configuration()
            .postprocessors
            .iter()
            .copied()
            .collect();
        let mut error = Node::Row(Vec::new(), Span::NONE);
        for filter in post {
            match &mut result {
                Ok(node) => filter(node, &self.parse_options),
                Err(_) => filter(&mut error, &self.parse_options),
            }
        }
        result
    }

    /// Parses a formula (`compile` without its filters).
    fn parse(&self, latex: &str, display: bool) -> Result<Node, TexError> {
        let mut env = EnvList::new();
        env.insert("display".into(), EnvProp::Bool(display));
        env.insert("isInner".into(), EnvProp::Bool(false));
        let parser = TexParser::new(Source::new(latex), &env, &self.parse_options)?;
        let mut nodes = parser.mml().map_or(Vec::new(), Mml::into_nodes);
        // A display environment is the whole formula: the AST has no
        // equations inside a formula (MathJax's input may go on after
        // one).
        if nodes.iter().any(|n| matches!(n, Node::Equations(_, _))) {
            if nodes.len() > 1 {
                return Err(TexError::new(
                    "EquationsNotWhole",
                    "a numbered environment must be the whole formula",
                    &[],
                ));
            }
            let mut node = nodes.pop().expect("one node");
            *node.span_mut() = Span::new(0, latex.len() as u32);
            node.fill_spans();
            return Ok(node);
        }
        // The formula is a list: its nodes, or its one node.
        let mut row = Node::Row(nodes, Span::new(0, latex.len() as u32));
        row.fill_spans();
        Ok(row)
    }
}

#[cfg(test)]
mod tests {
    //! The parser on MathJax's testsuite and on loading packages.

    use super::*;

    /// A JSON value as an option value (the suite's options).
    fn json(text: &str) -> OptValue {
        fn value(c: &[char], i: &mut usize) -> OptValue {
            let ws = |i: &mut usize| {
                while *i < c.len() && c[*i].is_whitespace() {
                    *i += 1;
                }
            };
            ws(i);
            match c.get(*i) {
                Some('{') => {
                    *i += 1;
                    let mut map = OptionList::new();
                    loop {
                        ws(i);
                        if c.get(*i) == Some(&'}') {
                            *i += 1;
                            break;
                        }
                        let OptValue::Str(key) = value(c, i) else {
                            break;
                        };
                        ws(i);
                        *i += 1; // :
                        let v = value(c, i);
                        map.insert(key, v);
                        ws(i);
                        if c.get(*i) == Some(&',') {
                            *i += 1;
                        }
                    }
                    OptValue::Map(map)
                }
                Some('[') => {
                    *i += 1;
                    let mut list = Vec::new();
                    loop {
                        ws(i);
                        if c.get(*i) == Some(&']') {
                            *i += 1;
                            break;
                        }
                        list.push(value(c, i));
                        ws(i);
                        if c.get(*i) == Some(&',') {
                            *i += 1;
                        }
                    }
                    OptValue::List(list)
                }
                Some('"') => {
                    *i += 1;
                    let mut out = String::new();
                    while *i < c.len() && c[*i] != '"' {
                        if c[*i] == '\\' {
                            *i += 1;
                            match c[*i] {
                                'n' => out.push('\n'),
                                't' => out.push('\t'),
                                'u' => {
                                    let hex: String = c[*i + 1..*i + 5].iter().collect();
                                    out.push(
                                        char::from_u32(u32::from_str_radix(&hex, 16).unwrap_or(63))
                                            .unwrap_or('?'),
                                    );
                                    *i += 4;
                                }
                                other => out.push(other),
                            }
                        } else {
                            out.push(c[*i]);
                        }
                        *i += 1;
                    }
                    *i += 1;
                    OptValue::Str(out)
                }
                _ => {
                    let start = *i;
                    while *i < c.len()
                        && !matches!(c[*i], ',' | '}' | ']')
                        && !c[*i].is_whitespace()
                    {
                        *i += 1;
                    }
                    let word: String = c[start..*i].iter().collect();
                    match word.as_str() {
                        "true" => OptValue::Bool(true),
                        "false" => OptValue::Bool(false),
                        "null" => OptValue::Null,
                        n => n.parse().map(OptValue::Num).unwrap_or(OptValue::Null),
                    }
                }
            }
        }
        let chars: Vec<char> = text.chars().collect();
        value(&chars, &mut 0)
    }

    /// A record of MathJax's testsuite (`testdata/mathjax-suite`, made by
    /// `scripts/mathjax-suite/update.sh`).
    pub(super) struct Record {
        pub options: OptionList,
        pub display: bool,
        pub tex: String,
        /// The TeX as the file has it (escaped).
        pub escaped: String,
        /// MathJax's result: `OK`, or `ERR:` and its message.
        pub mathjax: String,
        pub name: String,
    }

    /// The testsuite's records.
    pub(super) fn records() -> Vec<Record> {
        include_str!("../../testdata/mathjax-suite/suite.tsv")
            .lines()
            .map(|line| {
                let f: Vec<&str> = line.split('\t').collect();
                let mut options = crate::options! { "packages" => OptValue::List(f[0].split(',').map(OptValue::from).collect()) };
                if let OptValue::Map(more) = json(f[5]) {
                    options.extend(more);
                }
                Record {
                    options,
                    display: f[1] == "1",
                    tex: unescape(f[2]),
                    escaped: f[2].to_string(),
                    mathjax: unescape(f[3]),
                    name: f[4].to_string(),
                }
            })
            .collect()
    }

    /// Where formula-core's result differs from MathJax's on the
    /// testsuite's records: exactly the records listed in
    /// `testdata/mathjax-suite/differences.tsv` (each a departure recorded in
    /// `docs/mathjax-architecture.md`).
    /// `FORMULA_CORE_UPDATE_SUITE=1` writes the list anew.
    #[test]
    fn mathjax_testsuite_differs_only_where_recorded() {
        let mut differences = String::new();
        for r in records() {
            let got = std::panic::catch_unwind(|| {
                // Options formula-core refuses (texhtml's `allowTexHTML`).
                let tex = match TeX::new(&r.options) {
                    Ok(tex) => tex,
                    Err(e) => return format!("OPTIONS:{e}"),
                };
                match tex.compile(&r.tex, r.display) {
                    Ok(_) => "OK".to_string(),
                    Err(e) => format!("ERR:{}", e.message),
                }
            })
            .unwrap_or_else(|_| "PANIC".to_string());
            if got != r.mathjax {
                let esc = |s: &str| s.replace('\\', "\\\\").replace('\n', "\\n");
                differences.push_str(&format!(
                    "{}\t{}\t{}\t{}\n",
                    r.name,
                    r.escaped,
                    esc(&r.mathjax),
                    esc(&got)
                ));
            }
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/testdata/mathjax-suite/differences.tsv"
        );
        if std::env::var_os("FORMULA_CORE_UPDATE_SUITE").is_some() {
            std::fs::write(path, &differences).unwrap();
            return;
        }
        let recorded = std::fs::read_to_string(path).unwrap_or_default();
        let set = |t: &str| {
            t.lines()
                .map(String::from)
                .collect::<std::collections::BTreeSet<_>>()
        };
        let (now, before) = (set(&differences), set(&recorded));
        let new: Vec<_> = now.difference(&before).take(20).collect();
        let gone: Vec<_> = before.difference(&now).take(20).collect();
        assert!(
            new.is_empty() && gone.is_empty(),
            "the testsuite's differences changed ({} now, {} recorded)\nnew:\n{}\ngone:\n{}",
            now.len(),
            before.len(),
            new.iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            gone.iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }

    /// What parsing a formula gives: its node or error, and the state it
    /// leaves (the tags, the options).
    fn outcome(tex: &TeX, latex: &str, display: bool) -> String {
        let result = match tex.compile(latex, display) {
            Ok(node) => format!("{node:?}"),
            Err(e) => format!("ERR:{}", e.message),
        };
        // The labels sorted (a hash map's order is its own).
        let tags = {
            let mut tags = tex.parse_options.tags();
            let state = tags.state();
            let mut labels: Vec<_> = state.labels.keys().collect();
            labels.sort();
            format!("{:?} {:?} {labels:?}", state.current, state.history)
        };
        let options = format!("{:?}", tex.parse_options.options());
        format!("{result}\n{tags}\n{options}")
    }

    #[test]
    fn a_reset_parser_parses_as_a_new_one() {
        // Each record by a new parser, and by one parser per set of options
        // that has parsed every record before it (their definitions,
        // `\require`s, `\setOptions`, groups and errors) and is reset: the
        // same, in the testsuite's order and backwards.
        let records = records();
        let fresh: Vec<Option<String>> = records
            .iter()
            .map(|r| {
                std::panic::catch_unwind(|| {
                    TeX::new(&r.options)
                        .ok()
                        .map(|tex| outcome(&tex, &r.tex, r.display))
                })
                .unwrap_or(None)
            })
            .collect();
        let mut wrong = Vec::new();
        for backwards in [false, true] {
            let mut parsers: Vec<(String, TeX)> = Vec::new();
            let mut order: Vec<usize> = (0..records.len()).collect();
            if backwards {
                order.reverse();
            }
            for i in order {
                let (r, Some(expected)) = (&records[i], &fresh[i]) else {
                    continue;
                };
                let key = format!("{:?}", r.options);
                let at = match parsers.iter().position(|(k, _)| *k == key) {
                    Some(at) => at,
                    None => {
                        parsers.push((key, TeX::new(&r.options).unwrap()));
                        parsers.len() - 1
                    }
                };
                let tex = &parsers[at].1;
                let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    tex.reset().unwrap();
                    outcome(tex, &r.tex, r.display)
                }));
                match got {
                    Ok(got) if got == *expected => {}
                    // A panic leaves the parser as it was: a new one.
                    Err(_) => {
                        wrong.push(format!("{}: panics", r.name));
                        parsers.remove(at);
                    }
                    Ok(_) => wrong.push(format!(
                        "{} ({}): {}",
                        r.name,
                        if backwards { "backwards" } else { "in order" },
                        r.escaped
                    )),
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} records parse otherwise:\n{}",
            wrong.len(),
            wrong[..wrong.len().min(30)].join("\n")
        );
    }

    #[test]
    fn a_reset_parser_forgets_what_a_formula_changed() {
        // A formula that changes the parser, and one that sees the change
        // unless the parser is reset; with the default packages (which
        // have `\require`, autoload, textmacros and newcommand).
        let pairs = [
            // textcomp's text commands, in textmacros' text parser.
            (
                r"\require{textcomp}\text{\textdegree}",
                r"\text{\textdegree}",
            ),
            (r"\require{physics}", r"\abs{x}\dv{f}{x}"),
            (r"\newcommand{\x}{y}", r"\x"),
            (r"\def\x{y}", r"\x"),
            (r"\let\frac\sqrt", r"\frac{a}{b}"),
            (r"\newenvironment{e}{(}{)}", r"\begin{e}x\end{e}"),
            (r"\require{begingroup}\begingroup\gdef\x{y}", r"\x"),
            (
                r"\require{mathtools}\newcolumntype{Y}{c}",
                r"\begin{array}{Y}x\end{array}",
            ),
            (r"\require{mathtools}\mathtoolsset{centercolon}", r"a:=b"),
        ];
        let options = crate::parse::engine_options(&crate::RenderOptions::default()).unwrap();
        for (change, see) in pairs {
            let fresh = TeX::new(&options).unwrap();
            let expected = outcome(&fresh, see, true);
            let tex = TeX::new(&options).unwrap();
            let _ = tex.compile(change, true);
            let changed = outcome(&tex, see, true);
            assert!(
                changed != expected,
                "{change} does not change how {see} parses"
            );
            let _ = tex.compile(change, true);
            tex.reset().unwrap();
            assert!(
                outcome(&tex, see, true) == expected,
                "after {change}, {see} parses otherwise"
            );
        }
    }

    #[test]
    fn a_reference_kept_in_a_tag_form_does_not_keep_the_parser_alive() {
        // `\newtagform` keeps its text, a `\ref` in it with the context it
        // is parsed in: the context must not own the parse options.
        let packages = crate::options! { "packages" => OptValue::List(
            ["base", "ams", "mathtools"].into_iter().map(OptValue::from).collect(),
        ) };
        let tex = TeX::new(&packages).expect("packages load");
        let ast = tex.compile(r"\newtagform{r}{$\ref{a}$}{}\usetagform{r}x", true);
        assert!(ast.is_ok(), "{ast:?}");
        let options = std::rc::Rc::downgrade(&tex.parse_options);
        drop((ast, tex));
        assert!(options.upgrade().is_none());
    }

    #[test]
    fn autoload_loads_a_package_when_its_command_is_used() {
        let packages = crate::options! { "packages" => OptValue::List(
            ["base", "autoload", "require"].into_iter().map(OptValue::from).collect(),
        ) };
        let tex = TeX::new(&packages).expect("base loads");
        let first = tex.compile(r"\cancel{x}", true).map_err(|e| e.message);
        assert!(
            matches!(first, Ok(Node::Row(ref r, _)) if matches!(r[..], [Node::Cancel { .. }])),
            "{first:?}"
        );
        assert!(tex.compile(r"\bcancel{y}", true).is_ok());
        assert!(tex.compile(r"\begin{CD}a @>>> b\end{CD}", true).is_ok());
        assert!(
            tex.compile(r"\begin{prooftree}\AxiomC{a}\end{prooftree}", true)
                .is_ok()
        );
        assert!(tex.compile(r"\href{a}{b}", true).is_ok());
    }

    #[test]
    fn require_loads_a_package_for_the_formulas_after() {
        let packages = crate::options! { "packages" => OptValue::List(
            ["base", "require"].into_iter().map(OptValue::from).collect(),
        ) };
        let tex = TeX::new(&packages).expect("base loads");
        assert!(tex.compile(r"\cancel{x}", true).is_err());
        assert!(tex.compile(r"\require{cancel}\cancel{x}", true).is_ok());
        assert!(tex.compile(r"\cancel{y}", true).is_ok());
        assert_eq!(
            tex.compile(r"\require{base}", true).map_err(|e| e.message),
            Err(r#"Extension "[tex]/base" is not allowed to be loaded"#.to_string())
        );
    }

    /// A line of the inputs file: `\\` is a backslash, `\n` a line break.
    pub(super) fn unescape(line: &str) -> String {
        let mut out = String::new();
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match (c, c == '\\') {
                (_, true) => match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(d) => out.push(d),
                    None => out.push('\\'),
                },
                _ => out.push(c),
            }
        }
        out
    }
}

#[cfg(test)]
mod span_checks {
    use super::*;

    /// Every node has a span inside the formula, inside its parent's.
    pub(crate) fn check(node: &mut Node, outer: Span, len: u32) -> Result<(), String> {
        let s = node.span();
        if s.is_none() || s.start > s.end || s.end > len {
            return Err(format!("bad span {s:?}"));
        }
        if s.start < outer.start || s.end > outer.end {
            return Err(format!("{s:?} outside {outer:?}"));
        }
        let mut result = Ok(());
        node.for_each_child_mut(&mut |c| {
            if result.is_ok() {
                result = check(c, s, len);
            }
        });
        result
    }

    /// Every node of every testsuite record that parses has a span.
    #[test]
    fn testsuite_nodes_have_spans() {
        for r in tests::records() {
            let Ok(tex) = TeX::new(&r.options) else {
                continue;
            };
            let Ok(mut node) = tex.compile(&r.tex, r.display) else {
                continue;
            };
            let len = r.tex.len() as u32;
            if let Err(e) = check(&mut node, Span::new(0, len), len) {
                panic!("{}: {e}: {:?}", r.name, r.tex);
            }
        }
    }

    /// The spans of the nodes in `node` (itself included) that `pick` picks.
    fn spans(node: &mut Node, pick: &dyn Fn(&Node) -> bool) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        if pick(node) {
            out.push((node.span().start, node.span().end));
        }
        node.for_each_child_mut(&mut |c| out.extend(spans(c, pick)));
        out
    }

    /// amsmath's commands that MathJax lacks give nodes with the spans of
    /// what was typed.
    #[test]
    fn amsmath_commands_have_spans() {
        let parse = |src: &str| {
            let mut node = crate::parse(src).unwrap_or_else(|e| panic!("{src}: {e:?}"));
            let len = src.len() as u32;
            check(&mut node, Span::new(0, len), len).unwrap_or_else(|e| panic!("{src}: {e}"));
            node
        };
        // `\medspace` and `\thickspace`: spaces, with the space after them.
        let mut node = parse(r"a\medspace b\thickspace c");
        let space = |n: &Node| matches!(n, Node::Space(..));
        assert_eq!(spans(&mut node, &space), [(1, 11), (12, 24)]);
        // `\Hat x`: the accent `\hat` makes, over the call and its argument.
        let mut node = parse(r"\Hat x+\Vec{y}");
        let accent = |n: &Node| matches!(n, Node::Accent { .. });
        assert_eq!(spans(&mut node, &accent), [(0, 6), (7, 14)]);
        // `\dots` before a mark: the dots `\dotsb` makes, at `\dots`; the
        // marks themselves make nothing.
        let mut node = parse(r"\newcommand{\op}{\DOTSB\mathop{x}}a\dots\op");
        let symbol = |n: &Node| matches!(n, Node::Symbol { ch: '⋯', .. });
        assert_eq!(spans(&mut node, &symbol), [(35, 40)]);
        let mut node = parse(r"a\DOTSB b\DOTSX\DOTSI");
        let any = |n: &Node| !matches!(n, Node::Row(..));
        assert_eq!(spans(&mut node, &any), [(0, 1), (8, 9)]);
        // `\hdotsfor`: its dots and the columns it spans after the first.
        let src = r"\begin{matrix}a&b&c\\\hdotsfor[2]{2}&d\end{matrix}";
        let mut node = parse(src);
        let dots = |n: &Node| matches!(n, Node::DotsFor { .. });
        assert_eq!(spans(&mut node, &dots), [(21, 36)]);
        let Node::Row(items, _) = &mut node else {
            panic!("{node:?}")
        };
        let Node::Array(array, _) = &mut items[0] else {
            panic!("{items:?}")
        };
        assert_eq!(array.rows[1][1].span(), Span::new(21, 36));
        assert!(
            matches!(&array.rows[1][0], Node::Row(r, _) if matches!(r[..], [Node::DotsFor { columns: 2, spread: 2.0, .. }]))
        );
        // `\intertext`: its row, its text, and the math in it.
        let src = r"\begin{align}a&=b\intertext{so $x$}c&=d\end{align}";
        let mut node = parse(src);
        let Node::Equations(eq, _) = &mut node else {
            panic!("{node:?}")
        };
        let Node::Array(array, _) = &mut eq.body[0] else {
            panic!("{eq:?}")
        };
        assert_eq!(array.intertexts, [1]);
        assert_eq!(array.rows[1][0].span(), Span::new(17, 35));
        let text = |n: &Node| matches!(n, Node::Text { .. });
        assert_eq!(spans(&mut array.rows[1][0], &text), [(17, 35)]);
        let x = |n: &Node| matches!(n, Node::Symbol { ch: '𝑥', .. });
        assert_eq!(spans(&mut array.rows[1][0], &x), [(32, 33)]);
        assert!(eq.tags[1].no_tag && !eq.tags[0].no_tag && !eq.tags[2].no_tag);
        // `\raisetag`: on its equation's tag.
        let mut node = parse(r"\begin{gather}a\raisetag{6pt}\\b\end{gather}");
        let Node::Equations(eq, _) = &mut node else {
            panic!("{node:?}")
        };
        let raise = eq.tags[0].raise.expect("raised");
        assert!((raise.em - 0.6).abs() < 1e-2, "{raise:?}");
        assert_eq!(eq.tags[1].raise, None);
        // `\displaybreak` and `\allowdisplaybreaks` make nothing.
        let mut node = parse(r"a\displaybreak[1]\allowdisplaybreaks b");
        assert_eq!(spans(&mut node, &any), [(0, 1), (37, 38)]);
    }

    /// The nodes html's commands make have the commands' spans; a body
    /// of one node is that node, with its own.
    #[test]
    fn html_commands_have_spans() {
        let parse = |src: &str| {
            let mut node = crate::parse(src).unwrap_or_else(|e| panic!("{src}: {e:?}"));
            let len = src.len() as u32;
            check(&mut node, Span::new(0, len), len).unwrap_or_else(|e| panic!("{src}: {e}"));
            node
        };
        let row = |n: &Node| matches!(n, Node::Row(..));
        let mut node = parse(r"x\class{c}{a+b}\href{u}{y}");
        assert_eq!(spans(&mut node, &row), [(0, 26), (1, 15)]);
        let y = |n: &Node| matches!(n, Node::Symbol { ch: '𝑦', .. });
        assert_eq!(spans(&mut node, &y), [(24, 25)]);
        let src = r"a\style{color:red;background:blue;border:1px solid}{+}";
        let mut node = parse(src);
        let made = |n: &Node| matches!(n, Node::Styled { .. });
        assert_eq!(spans(&mut node, &made), [(1, 54)]);
        assert!(
            matches!(&node, Node::Row(r, _) if r[1].class() == Some(crate::ast::AtomClass::Bin))
        );
    }

    /// action's commands: the row of a state of more than one atom has
    /// the command's span; a state of one node is that node.
    #[test]
    fn action_commands_have_spans() {
        let parse = |src: &str| {
            let mut node = crate::parse(src).unwrap_or_else(|e| panic!("{src}: {e:?}"));
            let len = src.len() as u32;
            check(&mut node, Span::new(0, len), len).unwrap_or_else(|e| panic!("{src}: {e}"));
            node
        };
        let row = |n: &Node| matches!(n, Node::Row(..));
        let src = r"x\toggle{a+b}c\endtoggle\mathtip{a+b}{c}\texttip{y}{z}";
        let mut node = parse(src);
        assert_eq!(spans(&mut node, &row), [(0, 54), (1, 24), (24, 40)]);
        let y = |n: &Node| matches!(n, Node::Symbol { ch: '𝑦', .. });
        assert_eq!(spans(&mut node, &y), [(49, 50)]);
    }

    /// noerrors' node for a formula with an error spans the formula, and
    /// so does each node in it; without noerrors there is none.
    #[test]
    fn noerrors_node_spans_the_formula() {
        let packages = |names: &[&str]| {
            crate::options! { "packages" => OptValue::List(names.iter().map(|&n| OptValue::from(n)).collect()) }
        };
        let src = "x^\n\\frac{a}";
        let tex = TeX::new(&packages(&["base", "noerrors"])).expect("packages load");
        let error = tex.compile(src, true).expect_err("an error");
        let mut node = tex
            .format_error(&error.message, error.id, src)
            .expect("noerrors' node");
        let len = src.len() as u32;
        check(&mut node, Span::new(0, len), len).unwrap();
        let all = |_: &Node| true;
        assert!(spans(&mut node, &all).iter().all(|&s| s == (0, len)));
        let text = |n: &Node| matches!(n, Node::Text { text, .. } if text.source == "x^ \\frac{a}");
        assert_eq!(spans(&mut node, &text).len(), 1);
        let tex = TeX::new(&packages(&["base"])).expect("base loads");
        assert!(tex.format_error("m", "id", src).is_none());
    }

    /// Parses `src` with `packages` (and base) and checks its spans.
    fn parse_with(src: &str, packages: &[&str]) -> Node {
        let mut list = vec![OptValue::from("base")];
        list.extend(packages.iter().map(|p| OptValue::from(*p)));
        let options = crate::options! { "packages" => OptValue::List(list) };
        let tex = TeX::new(&options).expect("packages load");
        let mut node = tex
            .compile(src, true)
            .unwrap_or_else(|e| panic!("{src}: {e:?}"));
        let len = src.len() as u32;
        check(&mut node, Span::new(0, len), len).unwrap_or_else(|e| panic!("{src}: {e}"));
        node
    }

    /// amscd's arrows, empheq's sides and delimiters and numcases' left-hand
    /// side have the spans of what was typed.
    #[test]
    fn amscd_empheq_and_cases_nodes_have_spans() {
        // A horizontal arrow: from its `@` to its last `>`; its label, its
        // own.
        let src = r"\begin{CD}A @>a>> B\end{CD}";
        let mut node = parse_with(src, &["ams", "newcommand", "amscd"]);
        let arrow = |n: &Node| matches!(n, Node::XArrow { .. });
        assert_eq!(spans(&mut node, &arrow), [(12, 17)]);
        let a = |n: &Node| matches!(n, Node::Symbol { ch: '𝑎', .. });
        assert_eq!(spans(&mut node, &a), [(14, 15)]);
        // A vertical arrow and its labels; `@=` and `@|`.
        let src = r"\begin{CD}A @= B\\@VlVrV @|\end{CD}";
        let mut node = parse_with(src, &["ams", "newcommand", "amscd"]);
        let tall = |n: &Node| matches!(n, Node::SizedDelimiter { .. });
        assert_eq!(spans(&mut node, &tall), [(18, 24), (25, 27)]);
        let rule = |n: &Node| matches!(n, Node::Rule { .. });
        assert_eq!(spans(&mut node, &rule), [(12, 14), (12, 14)]);
        let label = |n: &Node| {
            matches!(
                n,
                Node::Symbol {
                    ch: '𝑙' | '𝑟', ..
                }
            )
        };
        assert_eq!(spans(&mut node, &label), [(20, 21), (22, 23)]);
        // empheq's sides and their delimiters.
        let src = r"\begin{empheq}[left=L\empheqlbrace]{align}a\end{empheq}";
        let mut node = parse_with(src, &["ams", "newcommand", "empheq"]);
        let delim = |n: &Node| matches!(n, Node::DisplayDelimiter { .. });
        assert_eq!(spans(&mut node, &delim), [(21, 34)]);
        let l = |n: &Node| matches!(n, Node::Symbol { ch: '𝐿', .. });
        assert_eq!(spans(&mut node, &l), [(20, 21)]);
        let Node::Equations(eq, _) = &mut node else {
            panic!("{node:?}")
        };
        let Node::Array(array, _) = &mut eq.body[0] else {
            panic!("{eq:?}")
        };
        let sides = array.sides.as_mut().expect("sides");
        assert_eq!(sides[0].span(), Span::new(20, 34));
        // numcases: its left-hand side, the brace with it.
        let src = r"\begin{numcases}{f=} 1 & a \end{numcases}";
        let mut node = parse_with(src, &["ams", "newcommand", "cases"]);
        assert_eq!(spans(&mut node, &delim), [(17, 19)]);
        let text = |n: &Node| matches!(n, Node::Text { .. });
        assert_eq!(spans(&mut node, &text), [(23, 27)]);
    }

    /// The TeX `\ce` and `\pu` make has the span of the call: so does
    /// every node made from it.
    #[test]
    fn mhchem_nodes_have_the_calls_spans() {
        let src = r"x+\ce{H2O ->[aq] H+}=\pu{1 kJ}";
        let mut node = parse_with(src, &["ams", "mhchem"]);
        let symbol = |n: &Node| matches!(n, Node::Symbol { .. } | Node::XArrow { .. });
        let all = spans(&mut node, &symbol);
        let ce = (2, 20);
        let pu = (21, 30);
        assert_eq!(all[..2], [(0, 1), (1, 2)]);
        assert!(
            all[2..]
                .iter()
                .all(|s| *s == ce || *s == pu || *s == (20, 21)),
            "{all:?}"
        );
        assert!(all.contains(&(20, 21)));
        let arrow = |n: &Node| matches!(n, Node::XArrow { .. });
        assert_eq!(spans(&mut node, &arrow), [ce]);
        let mhchem_char = |n: &Node| {
            matches!(
                n,
                Node::Symbol {
                    ch: '\u{E408}'..='\u{E42E}',
                    ..
                }
            )
        };
        let mut node = parse_with(r"\ce{A <=> B}", &["mhchem"]);
        assert_eq!(spans(&mut node, &mhchem_char), [(0, 12)]);
    }

    /// A proof tree spans its environment; an inference its premises, its
    /// labels and its call; an axiom and a label their calls; a sequent's
    /// parts what they are typed as.
    #[test]
    fn bussproofs_nodes_have_spans() {
        let src = r"\begin{prooftree}\AxiomC{A}\RightLabel{R}\UnaryInfC{B}\end{prooftree}";
        let mut node = parse_with(src, &["bussproofs"]);
        let tree = |n: &Node| matches!(n, Node::ProofTree(..));
        assert_eq!(spans(&mut node, &tree), [(0, 69)]);
        let inference = |n: &Node| matches!(n, Node::Inference(..));
        assert_eq!(spans(&mut node, &inference), [(17, 54)]);
        let text = |n: &Node| matches!(n, Node::Text { .. });
        assert_eq!(spans(&mut node, &text), [(17, 27), (41, 54), (27, 41)]);
        let src = r"\begin{prooftree}\Axiom$\Gamma\fCenter A$\UnaryInf$\fCenter B$\end{prooftree}";
        let mut node = parse_with(src, &["bussproofs"]);
        let sequent = |n: &Node| matches!(n, Node::Sequent(..));
        assert_eq!(spans(&mut node, &sequent), [(24, 40), (51, 61)]);
        let symbol = |n: &Node| matches!(n, Node::Symbol { .. });
        assert_eq!(spans(&mut node, &symbol), [(24, 30), (39, 40), (60, 61)]);
        // What is not the proof's goes before it.
        let src = r"\begin{prooftree}\AxiomC{A}x\end{prooftree}";
        let mut node = parse_with(src, &["bussproofs"]);
        let Node::Row(items, span) = &mut node else {
            panic!("{node:?}")
        };
        assert_eq!(*span, Span::new(0, 43));
        assert!(
            matches!(&items[..], [Node::Row(row, _)] if matches!(&row[..], [Node::Symbol { .. }, Node::ProofTree(..)])),
            "{items:?}"
        );
    }
}
