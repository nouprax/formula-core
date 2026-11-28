//! The TeX input: a translation of MathJax 4's TeX input jax. See
//! `docs/mathjax-architecture.md` for how its parts map to MathJax's.

pub mod arrays;
pub mod column_parser;
pub mod enclose_util;
pub mod configuration;
pub mod map_handler;
pub mod node_factory;
pub mod options;
pub mod packages;
pub mod parse_methods;
pub mod parse_options;
pub mod parse_util;
pub mod prioritized_list;
pub mod source;
pub mod stack;
pub mod stack_item;
pub mod stack_item_factory;
pub mod tags;
pub mod tex_error;
pub mod tex_parser;
pub mod token;
pub mod token_map;
pub mod types;
pub mod unit_util;

pub mod ams;
pub mod base;
pub mod braket;
pub mod mathtools;
pub mod color;
pub mod colortbl;
pub mod require;
pub mod physics;
pub mod textmacros;
pub mod textcomp;
pub mod noundefined;
pub mod configmacros;
pub mod autoload;
pub mod verb;
pub mod colorv2;
pub mod unicode;
pub mod extpfeil;
pub mod boldsymbol;
pub mod bbox;
pub mod enclose;
pub mod cancel;
pub mod centernot;
pub mod gensymb;
pub mod upgreek;
pub mod newcommand;

use crate::ast::Node;

use configuration::ParserConfiguration;
use node_factory::Mml;
use options::{OptValue, OptionList, user_options};
use parse_options::ParseOptions;
use source::Source;
use stack_item::{EnvList, EnvProp};
use tex_error::TexError;
use tex_parser::TexParser;

/// `TeX.OPTIONS`: the jax's own options.
pub fn tex_options() -> OptionList {
    crate::options! {
        "packages" => OptValue::List(vec!["base".into()]),
        "maxBuffer" => 5.0 * 1024.0,
        "maxTemplateSubtitutions" => 10000.0,
        "mathStyle" => "TeX",
    }
}

/// `TeX`: the input jax.
pub struct TeX {
    parse_options: std::rc::Rc<ParseOptions>,
}

impl TeX {
    /// `new TeX(options)`: loads `options.packages` and sets the options,
    /// which are the jax's, the packages' (each in a block named after the
    /// package), and the tags'.
    pub fn new(user: &OptionList) -> Result<Self, String> {
        let mut options = tex_options();
        let tags_options = tags::TagsFactory::options();
        let packages: Vec<String> = match user.get("packages") {
            Some(OptValue::List(list)) => list.iter().filter_map(|p| p.as_str().map(String::from)).collect(),
            _ => vec!["base".to_string()],
        };
        let packages: Vec<(&str, Option<i32>)> = packages.iter().map(|p| (p.as_str(), None)).collect();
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
        Ok(TeX { parse_options: parse_options.share() })
    }

    pub fn parse_options(&self) -> &ParseOptions {
        &self.parse_options
    }

    /// `compile`: parses a formula, displayed or not.
    pub fn compile(&self, latex: &str, display: bool) -> Result<Node, TexError> {
        self.parse_options.clear();
        let mut env = EnvList::new();
        env.insert("display".into(), EnvProp::Bool(display));
        env.insert("isInner".into(), EnvProp::Bool(false));
        let parser = TexParser::new(Source::new(latex), &env, &self.parse_options)?;
        let mut nodes = parser.mml().map_or(Vec::new(), Mml::into_nodes);
        // A display environment is the whole formula: the AST has no
        // equations inside a formula (MathJax's input may go on after
        // one).
        if nodes.iter().any(|n| matches!(n, Node::Equations(_))) {
            if nodes.len() > 1 {
                return Err(TexError::new(
                    "EquationsNotWhole",
                    "a numbered environment must be the whole formula",
                    &[],
                ));
            }
            return Ok(nodes.pop().expect("one node"));
        }
        // The formula is a list: its nodes, or its one node.
        Ok(Node::Row(nodes))
    }
}

#[cfg(test)]
mod oracle {
    //! Compares the new parser's AST with the old parser's, on the inputs
    //! of a file (one JSON string per line) named by `ORACLE_INPUTS`.

    use super::*;

    fn new_parse(src: &str) -> Result<Node, TexError> {
        let packages = crate::options! { "packages" => OptValue::List(
            ["base", "ams", "newcommand", "require", "textmacros", "color", "colortbl", "cancel", "enclose", "bbox", "boldsymbol", "centernot", "upgreek", "gensymb", "extpfeil", "mathtools", "braket"]
                .into_iter()
                .map(OptValue::from)
                .collect(),
        ) };
        let tex = TeX::new(&packages).expect("base loads");
        tex.compile(src, true)
    }

    /// The MathJax testsuite's records in `SUITE` (a TSV file: packages,
    /// display, TeX, `OK` or `ERR:message`, test name, `\\` and `\n`
    /// escaped): those whose acceptance or error message differ.
    #[test]
    #[ignore]
    fn suite() {
        std::thread::Builder::new().stack_size(1 << 30).spawn(run_suite).unwrap().join().unwrap();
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
                        let OptValue::Str(key) = value(c, i) else { break };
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
                                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).unwrap_or(63)).unwrap_or('?'));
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
                    while *i < c.len() && !matches!(c[*i], ',' | '}' | ']') && !c[*i].is_whitespace() {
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

    fn run_suite() {
        let Ok(path) = std::env::var("SUITE") else { return };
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
        assert!(matches!(first, Ok(Node::Row(ref r)) if matches!(r[..], [Node::Cancel { .. }])), "{first:?}");
        assert!(tex.compile(r"\bcancel{y}", true).is_ok());
        assert_eq!(
            tex.compile(r"\begin{CD}a\end{CD}", true).map_err(|e| e.message),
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

    #[test]
    fn simple_formulas_match_the_old_parser() {
        for src in [
            "a", "{a}", "{ab}", "ab", "x^2", "x^{2}", "x_1^2", r"\alpha", r"\Gamma", "12.5", "1{,}000",
            r"\frac ab", r"\sqrt[3]{x}", r"{a \over b}", r"\left( a \middle| b \right.", r"\sum_i",
            r"\mathbf{\Gamma a 1}", r"a\displaystyle b{c\scriptstyle d}e", r"\large a", r"\mathrel{x}",
            r"\sin x", r"\lim_x", r"\sum\nolimits_i", r"\hat x", r"\,", r"\quad", "~", "|", r"\|",
        ] {
            let old = crate::parser::parse(src).map_err(|e| e.to_string());
            let new = new_parse(src).map_err(|e| e.message);
            assert_eq!(new, old, "{src}");
        }
    }

    /// A line of the inputs file: `\\` is a backslash, `\n` a line break.
    fn unescape(line: &str) -> String {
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

    #[test]
    #[ignore]
    fn inputs_match_the_old_parser() {
        // Comparing and printing deep trees recurses deeply.
        std::thread::Builder::new()
            .stack_size(1 << 30)
            .spawn(compare_inputs)
            .unwrap()
            .join()
            .unwrap();
    }

    /// The display list of `ast`, displayed, with the default options.
    fn laid_out(ast: &Node) -> Option<crate::display::DisplayList> {
        let font = crate::bundled_font();
        let options = crate::RenderOptions {
            style: crate::Style::Display,
            ..Default::default()
        };
        let tag_form = crate::parser::tag_form_in_effect(&crate::parser::Operators::default());
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::equations::display(ast, font, &options, tag_form).0)).ok()
    }

    /// `text` with its numbers rounded to 1e-4: layouts the same but for
    /// the order of float operations compare equal.
    fn rounded(text: &str) -> String {
        let mut out = String::new();
        let mut num = String::new();
        let flush = |num: &mut String, out: &mut String| {
            if !num.is_empty() {
                match num.parse::<f64>() {
                    Ok(v) if num.contains('.') => out.push_str(&format!("{:.4}", (v * 1e4).round() / 1e4 + 0.0)),
                    _ => out.push_str(num),
                }
                num.clear();
            }
        };
        for c in text.chars() {
            if c.is_ascii_digit() || c == '.' || (c == '-' && num.is_empty()) {
                num.push(c);
            } else {
                flush(&mut num, &mut out);
                out.push(c);
            }
        }
        flush(&mut num, &mut out);
        out
    }

    fn compare_inputs() {
        let Ok(path) = std::env::var("ORACLE_INPUTS") else { return };
        let text = std::fs::read_to_string(path).unwrap();
        let (mut same, mut same_render, mut both_err, mut differ) = (0, 0, 0, 0);
        for line in text.lines() {
            let src = unescape(line);
            let new = std::panic::catch_unwind(|| new_parse(&src));
            if std::env::var("ORACLE_NEW_ONLY").is_ok() {
                println!("{src:?}\t{:?}", new.map(|r| r.map_err(|e| e.message)));
                continue;
            }
            let old = crate::parser::parse(&src);
            match (old, new) {
                (Ok(o), Ok(Ok(n))) if o == n => same += 1,
                (Ok(o), Ok(Ok(n))) if rounded(&format!("{:?}", laid_out(&o))) == rounded(&format!("{:?}", laid_out(&n))) => {
                    same_render += 1;
                }
                (Err(_), Ok(Err(_))) => both_err += 1,
                (o, n) => {
                    differ += 1;
                    let n = match n {
                        Ok(r) => format!("{:?}", r.map_err(|e| e.message)),
                        Err(_) => "PANIC".into(),
                    };
                    let max = std::env::var("ORACLE_CUT").ok().and_then(|c| c.parse().ok()).unwrap_or(200);
                    let cut = |s: String| s.chars().take(max).collect::<String>();
                    let o = format!("{:?}", o.map_err(|e| e.to_string()));
                    println!("DIFF\t{}\t{}\t{}", cut(format!("{src:?}")), cut(o), cut(n));
                    if std::env::var("ORACLE_LAYOUT").is_ok() {
                        if let (Ok(o), Ok(n)) = (crate::parser::parse(&src), new_parse(&src)) {
                            println!("LAYOUT-OLD\t{:?}", laid_out(&o));
                            println!("LAYOUT-NEW\t{:?}", laid_out(&n));
                        }
                    }
                }
            }
        }
        println!("same {same} same-render {same_render} both-err {both_err} differ {differ}");
    }
}
