//! MathJax compatibility testsuite, package loading (`\require`, `autoload`),
//! memory-leak freedom (`\newtagform` + `\ref`), and span-validity tests
//! running directly against `RenderEngine` (`semantic::packages`).

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::options::{OptValue, OptionList};
use crate::semantic::{SemanticItem, SemanticKind, SemanticNode};

use super::RenderEngine;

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
                    *i += 1;
                    let v = value(c, i);
                    map.insert(key, v);
                    ws(i);
                    if c.get(*i) == Some(&',') {
                        *i += 1;
                    }
                }
                OptValue::from(map)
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
                OptValue::from(list)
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
                OptValue::from(out)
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

fn unescape(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(d) => out.push(d),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

struct Record {
    options: OptionList,
    display: bool,
    tex: String,
    escaped: String,
    mathjax: String,
    name: String,
}

fn records() -> Vec<Record> {
    include_str!("../../testdata/mathjax-suite/suite.tsv")
        .lines()
        .map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            let mut options = crate::options::options! {
                "packages" => OptValue::from(
                    f[0].split(',')
                        .map(|p| OptValue::from(p.to_string()))
                        .collect::<Vec<_>>()
                )
            };
            if let OptValue::Map(more) = json(f[5]) {
                options.extend(Arc::unwrap_or_clone(more));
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

#[test]
fn mathjax_testsuite_differs_only_where_recorded() {
    let mut differences = String::new();
    for r in records() {
        let got = std::panic::catch_unwind(|| {
            let mut engine = match RenderEngine::from_option_list(&r.options) {
                Ok(eng) => eng,
                Err(e) => return format!("OPTIONS:{e}"),
            };
            match engine.compile_strict(&r.tex, r.display) {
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
    let set = |t: &str| t.lines().map(String::from).collect::<BTreeSet<_>>();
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

#[test]
fn a_reference_kept_in_a_tag_form_does_not_keep_the_parser_alive() {
    let packages = crate::options::options! {
        "packages" => OptValue::from(
            ["base", "ams", "mathtools"]
                .into_iter()
                .map(OptValue::from)
                .collect::<Vec<_>>(),
        )
    };
    let mut engine = RenderEngine::from_option_list(&packages).expect("packages load");
    let lowered = engine
        .compile_strict(r"\newtagform{r}{$\ref{a}$}{}\usetagform{r}x", true)
        .expect("compiles");
    let weak = Arc::downgrade(&lowered.root);
    drop((lowered, engine));
    assert!(weak.upgrade().is_none());
}

#[test]
fn autoload_loads_a_package_when_its_command_is_used() {
    let packages = crate::options::options! {
        "packages" => OptValue::from(
            ["base", "autoload", "require"]
                .into_iter()
                .map(OptValue::from)
                .collect::<Vec<_>>(),
        )
    };
    let mut engine = RenderEngine::from_option_list(&packages).expect("base loads");
    let first = engine
        .compile_strict(r"\cancel{x}", true)
        .map_err(|e| e.message);
    assert!(
        matches!(
            &first,
            Ok(lf) if matches!(
                &lf.root.kind,
                SemanticKind::Row { items, .. }
                    if items.len() == 1 && matches!(&items[0].node.kind, SemanticKind::Strike { .. })
            )
        ),
        "{first:?}"
    );
    assert!(engine.compile_strict(r"\bcancel{y}", true).is_ok());
    assert!(
        engine
            .compile_strict(r"\begin{CD}a @>>> b\end{CD}", true)
            .is_ok()
    );
    assert!(
        engine
            .compile_strict(r"\begin{prooftree}\AxiomC{a}\end{prooftree}", true)
            .is_ok()
    );
    assert!(engine.compile_strict(r"\href{a}{b}", true).is_ok());
}

#[test]
fn require_loads_a_package_for_the_formulas_after() {
    let packages = crate::options::options! {
        "packages" => OptValue::from(
            ["base", "require"]
                .into_iter()
                .map(OptValue::from)
                .collect::<Vec<_>>(),
        )
    };
    let mut engine = RenderEngine::from_option_list(&packages).expect("base loads");
    assert!(engine.compile_strict(r"\cancel{x}", true).is_err());
    assert!(
        engine
            .compile_strict(r"\require{cancel}\cancel{x}", true)
            .is_ok()
    );
    assert!(engine.compile_strict(r"\cancel{y}", true).is_ok());
    assert_eq!(
        engine
            .compile_strict(r"\require{base}", true)
            .map_err(|e| e.message)
            .err(),
        Some(r#"Extension "[tex]/base" is not allowed to be loaded"#.to_string())
    );
}

#[test]
fn newenvironment_close_code_error_offset_at_end_of_env() {
    let mut engine =
        RenderEngine::from_render_options(&crate::render::RenderOptions::default()).unwrap();
    let src = r"\newenvironment{foo}{}{\frac}\begin{foo}x\end{foo}+y+z";
    let err = engine.compile_strict(src, true).unwrap_err();
    let expected = r"\newenvironment{foo}{}{\frac}\begin{foo}x\end{foo}".len();
    assert_eq!(err.offset, expected);
}

fn check_item_spans(item: &SemanticItem, parent_len: u32, max_len: u32) -> Result<(), String> {
    if item.rel_src_start.saturating_add(item.src_len) > parent_len {
        return Err(format!(
            "child span ({}, +{}) exceeds parent_len {parent_len}",
            item.rel_src_start, item.src_len
        ));
    }
    if item.node.src_len != item.src_len {
        return Err(format!(
            "node.src_len {} != item.src_len {}",
            item.node.src_len, item.src_len
        ));
    }
    check_node_spans(&item.node, max_len)
}

fn check_node_spans(node: &SemanticNode, max_len: u32) -> Result<(), String> {
    if node.src_len > max_len {
        return Err(format!("node.src_len {} > max_len {max_len}", node.src_len));
    }
    let p = node.src_len;
    match &node.kind {
        SemanticKind::Row { items, .. } | SemanticKind::ProofTree { proofs: items } => {
            for it in items.iter() {
                check_item_spans(it, p, max_len)?;
            }
        }
        SemanticKind::Phantom { body: b, .. } | SemanticKind::HalfPhantom(b) => {
            if p == 0 && b.rel_src_start == 0 && b.src_len == 0 {
                check_node_spans(&b.node, max_len)?;
            } else {
                check_item_spans(b, p, max_len)?;
            }
        }
        SemanticKind::Enclose(enc) => {
            check_item_spans(&enc.body, p, max_len)?;
        }
        SemanticKind::OpAtom { body: Some(b), .. }
        | SemanticKind::Radical { deg: None, body: b }
        | SemanticKind::Accent { body: b, .. }
        | SemanticKind::BarLine { body: b, .. }
        | SemanticKind::HorizBrace { body: b, .. }
        | SemanticKind::Boxed { body: b, .. }
        | SemanticKind::Smash { body: b, .. }
        | SemanticKind::Lap { body: b, .. }
        | SemanticKind::Shift { body: b, .. }
        | SemanticKind::VBox { body: b, .. }
        | SemanticKind::ClassOverride { body: b, .. }
        | SemanticKind::Discretionary(b)
        | SemanticKind::IndentAlign { body: b, .. } => {
            check_item_spans(b, p, max_len)?;
        }
        SemanticKind::Radical {
            deg: Some(d),
            body: b,
        } => {
            check_item_spans(d, p, max_len)?;
            check_item_spans(b, p, max_len)?;
        }
        SemanticKind::Scripts { base, sup, sub, .. } => {
            check_item_spans(base, p, max_len)?;
            if let Some(sp) = sup {
                check_item_spans(sp, p, max_len)?;
            }
            if let Some(sb) = sub {
                check_item_spans(sb, p, max_len)?;
            }
        }
        SemanticKind::Frac { num, den, .. } => {
            check_item_spans(num, p, max_len)?;
            check_item_spans(den, p, max_len)?;
        }
        SemanticKind::DelimGroup { segments, .. } => {
            for seg in segments.iter() {
                check_item_spans(seg, p, max_len)?;
            }
        }
        SemanticKind::Table(spec) => {
            for r in spec.rows.iter() {
                for cell in r.cells.iter() {
                    check_item_spans(cell, p, max_len)?;
                }
            }
            if let Some(sides) = &spec.sides {
                check_item_spans(&sides[0], p, max_len)?;
                check_item_spans(&sides[1], p, max_len)?;
            }
        }
        SemanticKind::Inference(inf) => {
            for pr in inf.premises.iter() {
                check_item_spans(pr, p, max_len)?;
            }
            check_item_spans(&inf.conclusion, p, max_len)?;
            if let Some(l) = &inf.left {
                check_item_spans(l, p, max_len)?;
            }
            if let Some(r) = &inf.right {
                check_item_spans(r, p, max_len)?;
            }
        }
        SemanticKind::Sequent { parts } => {
            for pt in parts.iter() {
                check_item_spans(pt, p, max_len)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[test]
fn testsuite_semantic_nodes_have_valid_spans() {
    for r in records() {
        let Ok(mut engine) = RenderEngine::from_option_list(&r.options) else {
            continue;
        };
        let Ok(lowered) = engine.compile_strict(&r.tex, r.display) else {
            continue;
        };
        let len = r.tex.len() as u32;
        crate::stack::run(|_calls| async move {
            if let Err(e) = check_node_spans(&lowered.root, len) {
                panic!("{}: {e}: {:?}", r.name, r.tex);
            }
        });
    }
}
