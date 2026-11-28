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

pub(crate) mod ams;
pub(crate) mod autoload;
pub(crate) mod base;
pub(crate) mod bbox;
pub(crate) mod boldsymbol;
pub(crate) mod braket;
pub(crate) mod cancel;
pub(crate) mod centernot;
pub(crate) mod color;
pub(crate) mod colortbl;
pub(crate) mod colorv2;
pub(crate) mod configmacros;
pub(crate) mod enclose;
pub(crate) mod extpfeil;
pub(crate) mod gensymb;
pub(crate) mod mathtools;
pub(crate) mod newcommand;
pub(crate) mod noundefined;
pub(crate) mod physics;
pub(crate) mod require;
pub(crate) mod textcomp;
pub(crate) mod textmacros;
pub(crate) mod unicode;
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
}

impl TeX {
    /// `new TeX(options)`: loads `options.packages` and sets the options,
    /// which are the jax's, the packages' (each in a block named after the
    /// package), and the tags'.
    pub(crate) fn new(user: &OptionList) -> Result<Self, String> {
        let mut options = tex_options();
        let tags_options = tags::TagsFactory::options();
        let packages: Vec<String> = match user.get("packages") {
            Some(OptValue::List(list)) => list
                .iter()
                .filter_map(|p| p.as_str().map(String::from))
                .collect(),
            _ => vec!["base".to_string()],
        };
        // A package's `requires` before it (not MathJax's: see
        // `Configuration::requires`).
        let mut listed: Vec<String> = Vec::new();
        for p in &packages {
            if let Some(conf) = configuration::configuration_handler::get(p) {
                for r in conf.requires {
                    if !packages.iter().chain(&listed).any(|q| q == r) {
                        listed.push(r.to_string());
                    }
                }
            }
            listed.push(p.clone());
        }
        let packages: Vec<(&str, Option<i32>)> =
            listed.iter().map(|p| (p.as_str(), None)).collect();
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
        parse_options.config();
        parse_options.set_tags()?;
        Ok(TeX {
            parse_options: parse_options.share(),
        })
    }

    pub(crate) fn parse_options(&self) -> &ParseOptions {
        &self.parse_options
    }

    /// `compile`: parses a formula, displayed or not.
    pub(crate) fn compile(&self, latex: &str, display: bool) -> Result<Node, TexError> {
        self.parse_options.clear();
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

    /// The MathJax testsuite's records in `SUITE` (a TSV file: packages,
    /// display, TeX, `OK` or `ERR:message`, test name, `\\` and `\n`
    /// escaped): those whose acceptance or error message differ.
    #[test]
    #[ignore]
    fn suite() {
        std::thread::Builder::new()
            .stack_size(1 << 30)
            .spawn(run_suite)
            .unwrap()
            .join()
            .unwrap();
    }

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

    #[expect(clippy::print_stdout, reason = "the report is the output")]
    fn run_suite() {
        let Ok(path) = std::env::var("SUITE") else {
            return;
        };
        let text = std::fs::read_to_string(path).unwrap();
        let (mut same, mut differ) = (0, 0);
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let mut packages = crate::options! { "packages" => OptValue::List(f[0].split(',').map(OptValue::from).collect()) };
            if let Some(OptValue::Map(options)) = f.get(5).map(|o| json(o)) {
                packages.extend(options);
            }
            let (src, expected) = (unescape(f[2]), unescape(f[3]));
            let got = std::panic::catch_unwind(|| {
                let tex = TeX::new(&packages).expect("packages load");
                match tex.compile(&src, f[1] == "1") {
                    Ok(_) => "OK".to_string(),
                    Err(e) => format!("ERR:{}", e.message),
                }
            })
            .unwrap_or_else(|_| "PANIC".to_string());
            if got == expected {
                same += 1;
            } else {
                differ += 1;
                println!("SUITE\t{}\t{src:?}\t{expected}\t{got}", f[4]);
            }
        }
        println!("suite same {same} differ {differ}");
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
        assert_eq!(
            tex.compile(r"\begin{CD}a\end{CD}", true)
                .map_err(|e| e.message),
            Err(r#"Extension "amscd" failed to load"#.to_string())
        );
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

    /// Letters and digits whose span is a whole call they are typed in.
    fn imprecise(node: &mut Node, src: &str, out: &mut Vec<String>) {
        if let Node::Symbol { ch, span, .. } = node
            && ch.is_ascii_alphanumeric()
            && span.end - span.start > 1
        {
            let text = &src[span.start as usize..span.end as usize];
            if text[1..].contains(*ch) {
                let cs: String = text
                    .chars()
                    .take_while(|c| *c != '{' && *c != '[')
                    .take(20)
                    .collect();
                out.push(cs);
            }
        }
        node.for_each_child_mut(&mut |c| imprecise(c, src, out));
    }

    /// The text of the spans of the nodes `matches` finds, in order.
    fn spans(src: &str, matches: &dyn Fn(&Node) -> bool) -> Vec<String> {
        fn walk(
            node: &mut Node,
            src: &str,
            matches: &dyn Fn(&Node) -> bool,
            out: &mut Vec<String>,
        ) {
            if matches(node) {
                let s = node.span();
                out.push(src[s.start as usize..s.end as usize].to_string());
            }
            node.for_each_child_mut(&mut |c| walk(c, src, matches, out));
        }
        let packages = crate::options! { "packages" => OptValue::List(
            ["base", "ams", "newcommand", "mathtools", "textmacros", "braket", "physics"]
                .into_iter()
                .map(OptValue::from)
                .collect(),
        ) };
        let mut node = TeX::new(&packages).unwrap().compile(src, true).unwrap();
        let len = src.len() as u32;
        check(&mut node, Span::new(0, len), len).unwrap();
        let mut out = Vec::new();
        walk(&mut node, src, matches, &mut out);
        out
    }

    fn symbols(src: &str) -> Vec<String> {
        spans(src, &|n| matches!(n, Node::Symbol { .. }))
    }

    #[test]
    fn nodes_have_the_span_they_were_typed_at() {
        assert_eq!(
            spans(r"\frac{a}{b}", &|n| matches!(n, Node::Frac { .. })),
            [r"\frac{a}{b}"]
        );
        assert_eq!(symbols(r"\frac{a}{b}"), ["a", "b"]);
        // Scripts are made at the `^`, and span their base.
        assert_eq!(
            spans("x^2", &|n| matches!(n, Node::Scripts { .. })),
            ["x^2"]
        );
        // A group and `\left`...`\right` span their delimiters.
        assert_eq!(
            spans("{a b}_i", &|n| matches!(n, Node::Row(..))),
            ["{a b}_i", "{a b}"]
        );
        assert_eq!(
            spans(r"\left(a\right)", &|n| matches!(n, Node::Delimited { .. })),
            [r"\left(a\right)"]
        );
        // An operator does not span what follows it.
        assert_eq!(
            spans(r"\operatorname{sin} x", &|n| matches!(
                n,
                Node::Operator { .. }
            )),
            [r"\operatorname{sin}"]
        );
        // Math in text.
        assert_eq!(symbols(r"\text{ab $c$}"), ["c"]);
    }

    #[test]
    fn what_a_macro_makes_spans_its_call() {
        // The macro's own text has the call's span; its arguments, theirs.
        assert_eq!(
            symbols(r"\newcommand{\pq}[1]{(#1)}\pq{xy}"),
            [r"\pq{xy}", "x", "y", r"\pq{xy}"]
        );
        assert_eq!(
            symbols(r"\DeclarePairedDelimiter{\pabs}{\lvert}{\rvert}\pabs{x}")[1],
            "x"
        );
        assert_eq!(
            symbols(r"\braket{a|b}"),
            [r"\braket{a|b}", "a", "|", "b", r"\braket{a|b}"]
        );
        assert_eq!(symbols(r"\qty(z)").iter().filter(|s| *s == "z").count(), 1);
    }

    #[test]
    #[ignore]
    fn suite_spans() {
        std::thread::Builder::new()
            .stack_size(1 << 30)
            .spawn(|| {
                let Ok(path) = std::env::var("SUITE") else { return };
                let text = std::fs::read_to_string(path).unwrap();
                let (mut ok, mut bad) = (0, 0);
                for line in text.lines() {
                    let f: Vec<&str> = line.split('\t').collect();
                    let packages = crate::options! { "packages" => OptValue::List(f[0].split(',').map(OptValue::from).collect()) };
                    let src = tests::unescape(f[2]);
                    let Ok(tex) = TeX::new(&packages) else { continue };
                    let Ok(mut node) = tex.compile(&src, f[1] == "1") else { continue };
                    let len = src.len() as u32;
                    let mut loose = Vec::new();
                    imprecise(&mut node, &src, &mut loose);
                    for cs in loose {
                        eprintln!("LOOSE {cs}");
                    }
                    match check(&mut node, Span::new(0, len), len) {
                        Ok(()) => ok += 1,
                        Err(e) => {
                            bad += 1;
                            eprintln!("SPAN {e}\t{src:?}");
                        }
                    }
                }
                eprintln!("spans ok {ok} bad {bad}");
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
