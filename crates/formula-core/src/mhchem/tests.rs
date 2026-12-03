//! The translation of mhchemParser checked against mhchemParser itself:
//! its tables (`testdata/mhchem/tables.tsv`, `scripts/mhchem/tables.mjs`)
//! and the TeX it writes for the inputs of `testdata/mhchem/cases.tsv`
//! (`scripts/mhchem/cases.mjs`). `FORMULA_CORE_MHCHEM_CASES` names more
//! files of cases to check, `:`-separated.

use std::collections::BTreeMap;

use super::parser::{self, Opt};
use super::texify;

fn testdata(name: &str) -> String {
    let path = format!("{}/testdata/mhchem/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// `\\`, `\t`, `\n` unescaped.
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some(c) => out.push(c),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[test]
fn patterns_are_mhchemparsers() {
    let tables = testdata("tables.tsv");
    let mut regexps = 0;
    for line in tables.lines().filter(|l| l.starts_with("pattern\t")) {
        let f: Vec<&str> = line.split('\t').collect();
        let (name, kind, source) = (f[1], f[2], f[3]);
        let ours = parser::REGEXP_PATTERNS.iter().find(|(n, _)| *n == name);
        if kind == "re" {
            regexps += 1;
            assert_eq!(ours.map(|p| p.1), Some(source), "pattern {name:?}");
            assert!(!parser::is_fn_pattern(name), "pattern {name:?} is a regexp");
        } else {
            assert!(ours.is_none(), "pattern {name:?} is a function");
            assert!(parser::is_fn_pattern(name), "pattern {name:?}");
        }
    }
    assert_eq!(regexps, parser::REGEXP_PATTERNS.len());
}

#[test]
fn transitions_are_mhchemparsers() {
    let tables = testdata("tables.tsv");
    let mut theirs: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for line in tables.lines().filter(|l| l.starts_with("transition\t")) {
        let f: Vec<&str> = line.splitn(3, '\t').collect();
        let rest: Vec<&str> = f[2].split('\t').collect();
        theirs
            .entry((f[1].to_string(), rest[0].to_string()))
            .or_default()
            .push(rest[1..].join("\t"));
    }
    let mut ours: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for machine in super::machines::machines() {
        let name = machine.name;
        for (n, state) in machine.state_names[..machine.own_states].iter().enumerate() {
            let list = machine.states[n];
            let rows = list
                .iter()
                .map(|t| {
                    let (pattern, task) = (t.name, t.task);
                    assert_eq!(
                        t.next.map(|n| machine.state_names[usize::from(n)]),
                        task.next_state,
                        "the next state of {name:?} {state:?} {pattern:?}"
                    );
                    let actions: Vec<String> = task
                        .action
                        .iter()
                        .map(|a| match a.option {
                            Opt::None => a.type_.to_string(),
                            Opt::Str(s) => format!("{}={}", a.type_, json(s)),
                            Opt::Num(n) => format!("{}={n}", a.type_),
                            Opt::Bool(b) => format!("{}={b}", a.type_),
                        })
                        .collect();
                    [
                        pattern.to_string(),
                        actions.join(";"),
                        task.next_state.unwrap_or("").to_string(),
                        u8::from(task.revisit).to_string(),
                        u8::from(task.to_continue).to_string(),
                    ]
                    .join("\t")
                })
                .collect();
            ours.insert((name.to_string(), state.to_string()), rows);
        }
    }
    assert_eq!(
        ours.keys().collect::<Vec<_>>(),
        theirs.keys().collect::<Vec<_>>()
    );
    for (key, rows) in &theirs {
        assert_eq!(&ours[key], rows, "transitions of {key:?}");
    }
}

/// `JSON.stringify` of a string.
fn json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Checks the cases of `text`: the number of them and those that differ.
fn check_cases(text: &str) -> (usize, Vec<String>) {
    let mut differ = Vec::new();
    let mut n = 0;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        let type_ = match f[0] {
            "ce" => "ce",
            "pu" => "pu",
            _ => "tex",
        };
        let input = unescape(f[1]);
        let expected = f.get(2).map_or(String::new(), |s| {
            if s.starts_with('!') {
                s.to_string()
            } else {
                unescape(s)
            }
        });
        let got = match texify::to_tex(&input, type_, usize::MAX, usize::MAX) {
            Ok(tex) => tex,
            Err((id, _)) => format!("!{id}"),
        };
        n += 1;
        if got != expected {
            differ.push(format!(
                "{type_} {input:?}\n  mhchemParser: {expected}\n  ours:         {got}"
            ));
        }
    }
    (n, differ)
}

#[test]
fn tex_is_mhchemparsers() {
    let (n, differ) = check_cases(&testdata("cases.tsv"));
    assert!(n > 2000, "{n} cases");
    assert!(
        differ.is_empty(),
        "{} of {n} differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
    if let Ok(files) = std::env::var("FORMULA_CORE_MHCHEM_CASES") {
        for file in files.split(':').filter(|f| !f.is_empty()) {
            let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
            let (n, differ) = check_cases(&text);
            assert!(
                differ.is_empty(),
                "{file}: {} of {n} differ:\n{}",
                differ.len(),
                differ[..differ.len().min(30)].join("\n")
            );
        }
    }
}

#[test]
fn compact_tex_sets_as_mhchemparsers() {
    // `\mhchemtextchoice{X}` (texify::to_tex_compact) for mhchemParser's
    // `\mathchoice{\textstyle X}{X}{X}{X}`: the same composition layout, in
    // each style, for every case (with MathJax's replacements made, as `\ce`
    // and `\pu` make them).
    use crate::tape::FlatCmd;
    use crate::{RenderOptions, Style, bundled_font, render_latex};
    let options = |style| RenderOptions {
        style,
        packages: vec!["mhchem".into()],
        ..RenderOptions::default()
    };
    let normalize = |tex: &str, style: Style| {
        let snap = render_latex(tex, &bundled_font(), &options(style)).ok()?;
        let cmds: Vec<FlatCmd> = snap
            .emit_tape()
            .as_slice()
            .iter()
            .map(|&c| FlatCmd {
                src_start: 0,
                src_end: 0,
                ..c
            })
            .collect();
        Some((snap.bounds(), snap.ink_start(), snap.ink_end(), cmds))
    };
    let (mut n, mut choices) = (0, 0);
    let mut differ = Vec::new();
    for line in testdata("cases.tsv").lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        let type_ = match f[0] {
            "ce" => "ce",
            "pu" => "pu",
            _ => "tex",
        };
        let input = unescape(f[1]);
        let (Ok(full), Ok(compact)) = (
            texify::to_tex(&input, type_, 1 << 20, usize::MAX),
            texify::to_tex_compact(&input, super::machines::named(type_), 1 << 20, usize::MAX),
        ) else {
            continue;
        };
        n += 1;
        if full == compact {
            continue;
        }
        choices += 1;
        let (full, compact) = (super::replace(&full), super::replace(&compact));
        for style in [
            Style::Display,
            Style::Text,
            Style::Script,
            Style::ScriptScript,
        ] {
            let a = normalize(&full, style);
            let b = normalize(&compact, style);
            if a != b {
                differ.push(format!("{type_} {input:?} {style:?}"));
            }
        }
    }
    assert!(
        n > 2000 && choices > 50,
        "{n} cases, {choices} with fractions"
    );
    assert!(
        differ.is_empty(),
        "{} differ:\n{}",
        differ.len(),
        differ[..differ.len().min(30)].join("\n")
    );
}
