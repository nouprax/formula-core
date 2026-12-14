//! Phase-2 Differential & Architectural Parity Suite for `parse::elements`
//! (`docs/parse-lsp-architecture.md` §2.5, §7.2).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::compose::LabelRefs;
use crate::equations;
use crate::font::MathFont;
use crate::ir::{EmUnit, Frame, IrElement, PaintToken};
use crate::linebreak;
use crate::options::{OptValue, OptionList};
use crate::parse::element::ElementId;
use crate::parse::{LoweredProgram, ParseCache, edit_parsed_formula, parse_batch, parse_full};
use crate::render::{RenderOptions, Style, render_latex};
use crate::semantic::packages::RenderEngine;
use crate::semantic::{
    LoweredFormula, MacroEnv, MathLevel, SemanticItem, SemanticKind, SemanticNode,
};
use crate::tape::Snapshot;

use super::{
    PKG_AMS, PKG_AUTOLOAD, PKG_BASE, PKG_BBM, PKG_BBOLDX, PKG_BBOX, PKG_BEGINGROUP, PKG_BOLDSYMBOL,
    PKG_CANCEL, PKG_CENTERNOT, PKG_COLOR, PKG_COLORV2, PKG_CONFIGMACROS, PKG_DSFONT, PKG_ENCLOSE,
    PKG_FONTSIZEV3, PKG_GENSYMB, PKG_NEWCOMMAND, PKG_REQUIRE, PKG_RETRY, PKG_TAGFORMAT,
    PKG_TEXT_BASE, PKG_TEXT_BBOLDX, PKG_TEXT_TEXTCOMP, PKG_TEXTCOMP, PKG_TEXTMACROS, PKG_UNICODE,
    PKG_UPGREEK, PKG_VERB, TEX_ELEMENT_REGISTRY, TEX_PACKAGES, configure_binding_env_from_options,
    configure_binding_env_from_render_options,
};

fn is_phase2_pkg_name(name: &str) -> bool {
    matches!(
        name,
        "base"
            | "ams"
            | "newcommand"
            | "configmacros"
            | "begingroup"
            | "color"
            | "colorv2"
            | "verb"
            | "textmacros"
            | "text-base"
            | "textcomp"
            | "text-textcomp"
            | "unicode"
            | "tagformat"
            | "boldsymbol"
            | "upgreek"
            | "gensymb"
            | "bbm"
            | "dsfont"
            | "bboldx"
            | "text-bboldx"
            | "fontsizev3"
            | "bbox"
            | "cancel"
            | "enclose"
            | "centernot"
            | "autoload"
            | "require"
            | "retry"
    )
}

fn formula_requires_phase3_pkg(tex: &str) -> bool {
    // Phase-3 extension packages not yet populated in Phase 2 (`§7.2` vs `§7.3`):
    const PHASE3_MARKERS: &[&str] = &[
        "\\require{mathtools}",
        "\\require{cases}",
        "\\require{empheq}",
        "\\require{extpfeil}",
        "\\require{amscd}",
        "\\require{braket}",
        "\\require{physics}",
        "\\require{mhchem}",
        "\\require{bussproofs}",
        "\\require{colortbl}",
        "\\require{units}",
        "\\require{html}",
        "\\require{action}",
        "\\require{setoptions}",
        "\\require{texhtml}",
        "\\require{noundefined}",
        "\\require{noerrors}",
        // `autoload` tests triggering Phase-3 commands/environments:
        "\\ce{",
        "\\pu{",
        "\\begin{CD}",
        "\\begin{prooftree}",
        "\\AxiomC",
        "\\href{",
        "\\class{",
        "\\cssId{",
        "\\style{",
        "\\data{",
        "\\mathtip",
        "\\texttip",
        "\\toggle",
        "\\Newextarrow",
        "\\xlongequal",
        "\\xmapsto",
        "\\xtofrom",
        "\\xtwoheadleftarrow",
        "\\xtwoheadrightarrow",
        "\\cellcolor",
        "\\rowcolor",
        "\\columncolor",
        "\\nicefrac",
        "\\unitfrac",
        "\\unit",
        "\\bra{",
        "\\ket{",
        "\\braket{",
        "\\Bra{",
        "\\Ket{",
        "\\Braket{",
        "\\Set{",
        "\\set{",
        "\\qty",
        "\\dv",
        "\\pdv",
        "\\coloneqq",
        "\\mathclap",
        "\\mathllap",
        "\\mathrlap",
        "\\prescript",
        "\\begin{dcases}",
        "\\begin{empheq}",
        "\\begin{numcases}",
        "\\begin{subnumcases}",
    ];
    PHASE3_MARKERS.iter().any(|m| tex.contains(m))
}

fn parse_json_opt(text: &str) -> OptValue {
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

fn unescape_tsv(field: &str) -> String {
    let mut out = String::new();
    let mut chars = field.chars();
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
        _ => {}
    }
    Ok(())
}

fn lay_out_program(prog: LoweredProgram, font: &dyn MathFont, options: &RenderOptions) -> Snapshot {
    lay_out_program_with_macro_env(prog, MacroEnv::default(), font, options)
}

fn lay_out_program_with_env(
    prog: LoweredProgram,
    env: &crate::parse::BindingEnv,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Snapshot {
    let env_after = super::refs_tags::snapshot_binding_env_to_macro_env(env);
    lay_out_program_with_macro_env(prog, env_after, font, options)
}

fn lay_out_program_with_macro_env(
    prog: LoweredProgram,
    env_after: MacroEnv,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Snapshot {
    let lowered = LoweredFormula {
        root: prog.root,
        equation: prog.equation,
        tagging: prog.tagging,
        env_after,
    };
    if options.style == Style::Display {
        equations::display(&lowered, font, options, &options.labels).0
    } else {
        linebreak::display_lines(
            &lowered.root,
            font,
            options.style,
            options.max_width,
            options.overflow,
            LabelRefs {
                own: None,
                host: Some(&options.labels),
            },
        )
        .0
    }
}

#[cfg(feature = "bundled-font")]
fn collect_chars_and_rules(snap: &Snapshot) -> (Vec<(u32, EmUnit, PaintToken)>, Vec<PaintToken>) {
    let mut chars = Vec::new();
    let mut rules = Vec::new();
    let mut stack: Vec<(&Frame, PaintToken, usize)> =
        vec![(snap.root_frame().as_ref(), PaintToken::Inherit, 0)];
    while let Some((frame, inherited_ink, idx)) = stack.last_mut() {
        let cur_ink = if frame.ink != PaintToken::Inherit {
            frame.ink
        } else {
            *inherited_ink
        };
        if *idx >= frame.items.len() {
            stack.pop();
            continue;
        }
        let item = &frame.items[*idx];
        *idx += 1;
        match &item.content {
            IrElement::SubFrame(sub) => stack.push((sub.as_ref(), cur_ink, 0)),
            IrElement::CharAtom {
                codepoint,
                scale,
                ink,
                ..
            } => {
                let eff = if *ink != PaintToken::Inherit {
                    *ink
                } else {
                    cur_ink
                };
                chars.push((*codepoint, *scale, eff));
            }
            IrElement::RuleBar { ink, .. } => {
                let eff = if *ink != PaintToken::Inherit {
                    *ink
                } else {
                    cur_ink
                };
                rules.push(eff);
            }
            _ => {}
        }
    }
    (chars, rules)
}

// ============================================================================
// 1. Registry Integrity & `ElementId` Global Uniqueness
// ============================================================================

#[test]
fn tex_element_registry_has_globally_unique_element_ids() {
    // Ensure all Phase-2 package IDs are registered in `TEX_PACKAGES`:
    for pid in [
        PKG_BASE,
        PKG_AMS,
        PKG_NEWCOMMAND,
        PKG_CONFIGMACROS,
        PKG_BEGINGROUP,
        PKG_COLOR,
        PKG_COLORV2,
        PKG_VERB,
        PKG_TEXTMACROS,
        PKG_TEXT_BASE,
        PKG_TEXTCOMP,
        PKG_TEXT_TEXTCOMP,
        PKG_UNICODE,
        PKG_TAGFORMAT,
        PKG_BOLDSYMBOL,
        PKG_UPGREEK,
        PKG_GENSYMB,
        PKG_BBM,
        PKG_DSFONT,
        PKG_BBOLDX,
        PKG_TEXT_BBOLDX,
        PKG_FONTSIZEV3,
        PKG_BBOX,
        PKG_CANCEL,
        PKG_ENCLOSE,
        PKG_CENTERNOT,
        PKG_AUTOLOAD,
        PKG_REQUIRE,
        PKG_RETRY,
    ] {
        assert!(
            TEX_ELEMENT_REGISTRY.package_by_id(pid).is_some(),
            "missing Phase-2 package {pid:?} in TEX_ELEMENT_REGISTRY"
        );
    }

    let mut seen_ids = BTreeMap::<u16, (&'static str, &'static str)>::new();
    let mut total_specs = 0usize;

    for pkg in TEX_PACKAGES {
        for &elem in pkg.elements {
            total_specs += 1;
            assert!(
                elem.id.0 >= ElementId::FIRST_REGISTERED,
                "element `{}` in package `{}` uses reserved ElementId({})",
                elem.debug_name,
                pkg.name,
                elem.id.0
            );
            assert_eq!(
                elem.package, pkg.id,
                "element `{}` has package {:?} but is listed under `{}` ({:?})",
                elem.debug_name, elem.package, pkg.name, pkg.id
            );
            if let Some((prev_pkg, prev_name)) =
                seen_ids.insert(elem.id.0, (pkg.name, elem.debug_name))
            {
                panic!(
                    "duplicate ElementId({}) shared between `{prev_pkg}::{prev_name}` and `{}::{}`",
                    elem.id.0, pkg.name, elem.debug_name
                );
            }
            let looked_up = TEX_ELEMENT_REGISTRY
                .element_by_id(elem.id)
                .expect("element_by_id lookup must succeed");
            assert_eq!(looked_up.id, elem.id);
        }
    }

    assert!(
        total_specs >= 900,
        "expected >= 900 compile-time registered TeX/AMS/font ElementSpecs, got {total_specs}"
    );
}

// ============================================================================
// 2. Differential MathJax `suite.tsv` + `differences.tsv` + Dual-Sink Parity
// ============================================================================

#[test]
fn phase2_mathjax_suite_parity_and_dual_sink_equivalence() {
    let suite_tsv = include_str!("../../../testdata/mathjax-suite/suite.tsv");
    let mut tested_rows = 0usize;
    let mut mismatches = Vec::new();
    let mut dual_sink_mismatches = Vec::new();
    let mut span_errors = Vec::new();

    for (line_idx, line) in suite_tsv.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        assert_eq!(f.len(), 6, "malformed suite.tsv row {}", line_idx + 1);
        let pkg_names: Vec<&str> = f[0].split(',').collect();
        if !pkg_names.iter().all(|p| is_phase2_pkg_name(p)) {
            continue;
        }
        let tex = unescape_tsv(f[2]);
        if formula_requires_phase3_pkg(&tex) {
            continue;
        }

        let mut options = crate::options::options! {
            "packages" => OptValue::from(
                pkg_names
                    .iter()
                    .map(|p| OptValue::from((*p).to_owned()))
                    .collect::<Vec<_>>()
            )
        };
        if let OptValue::Map(more) = parse_json_opt(f[5]) {
            options.extend(Arc::unwrap_or_clone(more));
        }
        let display = f[1] == "1";
        let name = f[4];
        let math_level = if display {
            MathLevel::Disp
        } else {
            MathLevel::Inline
        };

        tested_rows += 1;

        // 1. Reference outcome on `main` (`RenderEngine`):
        let expected_main = match RenderEngine::from_option_list(&options) {
            Err(e) => format!("OPTIONS:{e}"),
            Ok(mut eng) => match eng.compile_strict(&tex, display) {
                Ok(_) => "OK".to_owned(),
                Err(e) => format!("ERR:{}", e.message),
            },
        };

        // 2. Phase-2 `Sink::Batch` outcome + `check_node_spans`:
        let batch_outcome = match configure_binding_env_from_options(&options) {
            Err(e) => format!("OPTIONS:{e}"),
            Ok(mut env) => match parse_batch(&tex, &TEX_ELEMENT_REGISTRY, &mut env, math_level) {
                Ok(prog) => {
                    if let Err(sp_err) = check_node_spans(&prog.root, tex.len() as u32) {
                        span_errors.push(format!(
                            "line {} ({name}): {sp_err} on {:?}",
                            line_idx + 1,
                            tex
                        ));
                    }
                    "OK".to_owned()
                }
                Err((_, msg, _)) => format!("ERR:{msg}"),
            },
        };

        if batch_outcome != expected_main {
            mismatches.push(format!(
                "line {} [{}] ({:?}):\n  main : {}\n  batch: {}",
                line_idx + 1,
                name,
                tex,
                expected_main,
                batch_outcome
            ));
        }

        // 3. Phase-2 `Sink::Full` dual-sink equivalence (`INV-2`) + lossless CST (`INV-5`):
        if let Ok(env_full) = configure_binding_env_from_options(&options) {
            let mut cache = ParseCache::new(1);
            let parsed = parse_full(
                &tex,
                &TEX_ELEMENT_REGISTRY,
                &env_full,
                &mut cache,
                math_level,
            );
            assert_eq!(
                parsed.rope.byte_len(),
                parsed.syntax_root.byte_len,
                "lossless green tree byte_len mismatch at line {} ({name}): {:?}",
                line_idx + 1,
                tex
            );
            let full_outcome = match parsed.first_strict_error() {
                None => "OK".to_owned(),
                Some((n, _)) => format!("ERR:{}", n.reason),
            };
            if full_outcome != batch_outcome {
                dual_sink_mismatches.push(format!(
                    "line {} [{}] ({:?}):\n  batch: {}\n  full : {}",
                    line_idx + 1,
                    name,
                    tex,
                    batch_outcome,
                    full_outcome
                ));
            }
        }
    }

    assert!(
        tested_rows >= 1400,
        "expected >= 1400 Phase-2 suite.tsv rows, got {tested_rows}"
    );
    assert!(
        mismatches.is_empty(),
        "{} Phase-2 suite.tsv parity mismatches (out of {tested_rows} rows):\n{}",
        mismatches.len(),
        mismatches
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        dual_sink_mismatches.is_empty(),
        "{} Batch vs Full dual-sink mismatches:\n{}",
        dual_sink_mismatches.len(),
        dual_sink_mismatches
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        span_errors.is_empty(),
        "{} SemanticNode span errors:\n{}",
        span_errors.len(),
        span_errors
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

// ============================================================================
// 3. Stage-3 `RenderTape` (`Snapshot`) Parity Across 185 `formulas.tsv` Formulas
// ============================================================================

#[cfg(feature = "bundled-font")]
#[test]
fn phase2_layout_formulas_stage3_render_tape_parity() {
    let font = &crate::bundled_font();
    let formulas_tsv = include_str!("../../../testdata/layout/formulas.tsv");

    let mut checked = 0usize;
    let mut skipped = Vec::new();
    let mut tape_diffs = Vec::new();

    for (line_no, raw_line) in formulas_tsv.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = raw_line.split('\t').collect();
        assert_eq!(cols.len(), 3, "malformed formulas.tsv line {}", line_no + 1);
        let id = cols[0];
        let style_str = cols[1];
        let formula = cols[2].to_owned();

        // `misc-mathclap` is the sole formula in `formulas.tsv` using Phase-3 `mathtools` (`\mathclap`).
        if id == "misc-mathclap" {
            skipped.push(id.to_owned());
            continue;
        }

        let style = match style_str {
            "display" => Style::Display,
            "text" => Style::Text,
            other => panic!("{id}: unknown style {other}"),
        };
        let math_level = if style == Style::Display {
            MathLevel::Disp
        } else {
            MathLevel::Inline
        };
        let options = RenderOptions {
            style,
            ..RenderOptions::default()
        };

        let main_snap = render_latex(&formula, font, &options)
            .unwrap_or_else(|e| panic!("{id}: main render_latex failed: {e:?}"));

        let mut env = configure_binding_env_from_render_options(&options)
            .unwrap_or_else(|e| panic!("{id}: configure_binding_env failed: {e:?}"));
        let env_for_full = env.clone();

        let batch_prog = match parse_batch(&formula, &TEX_ELEMENT_REGISTRY, &mut env, math_level) {
            Ok(p) => p,
            Err((eid, msg, off)) => {
                tape_diffs.push(format!("{id}: parse_batch failed ({eid:?} @ {off}): {msg}"));
                continue;
            }
        };
        let batch_snap = lay_out_program(batch_prog, font, &options);

        let mut cache = ParseCache::new(1);
        let full_parsed = parse_full(
            &formula,
            &TEX_ELEMENT_REGISTRY,
            &env_for_full,
            &mut cache,
            math_level,
        );
        if let Some((err_notice, _)) = full_parsed.first_strict_error() {
            tape_diffs.push(format!(
                "{id}: parse_full reported strict error: {}",
                err_notice.reason
            ));
            continue;
        }
        let full_snap = lay_out_program(full_parsed.program, font, &options);

        checked += 1;
        // Zero out only the per-command UTF-8 source-span provenance (`[52..60]` of each 60-byte
        // `FlatCmd` after the 44-byte `FCTP` header) when comparing against `main` `compile_strict`,
        // while comparing every visual header field, every 52-byte visual draw command (`op`, `slot`,
        // `dir_mask`, `dashed`, `ink`, `shape_id`, `u`, `v`, `width`, `ascent`, `descent`, `thickness`,
        // `scale`, `codepoint`, `step_start`, `step_count`), the entire `PathStep`/`EqMark`/`LinkArea`
        // trailer, `bounds()`, `ink_start()`, `ink_end()`, and `FCGO` glyph outlines bit-for-bit,
        // AND asserting exact `Snapshot` equality (including `edit_zone` and UTF-8 spans) between
        // `Sink::Batch` and `Sink::Full`!
        let strip_cmd_spans = |mut tape: Vec<u8>| -> Vec<u8> {
            if tape.len() >= 44 {
                let cmd_n = u32::from_le_bytes(tape[28..32].try_into().unwrap()) as usize;
                for i in 0..cmd_n {
                    let base = 44 + i * 60;
                    if base + 60 <= tape.len() {
                        tape[base + 52..base + 60].fill(0);
                    }
                }
            }
            tape
        };
        let main_visual_tape = strip_cmd_spans(main_snap.encode_tape());
        let batch_visual_tape = strip_cmd_spans(batch_snap.encode_tape());

        if batch_snap.bounds() != main_snap.bounds()
            || batch_snap.ink_start() != main_snap.ink_start()
            || batch_snap.ink_end() != main_snap.ink_end()
            || batch_visual_tape != main_visual_tape
            || batch_snap.encode_outlines(font) != main_snap.encode_outlines(font)
        {
            let mb = main_snap.bounds();
            let bb = batch_snap.bounds();
            tape_diffs.push(format!(
                "{id} ({formula:?}):\n  main  bbox=({}, {}, {}) ink=({}, {}) tape_bytes={}\n  batch bbox=({}, {}, {}) ink=({}, {}) tape_bytes={}",
                mb.width,
                mb.ascent,
                mb.descent,
                main_snap.ink_start(),
                main_snap.ink_end(),
                main_visual_tape.len(),
                bb.width,
                bb.ascent,
                bb.descent,
                batch_snap.ink_start(),
                batch_snap.ink_end(),
                batch_visual_tape.len(),
            ));
        } else if full_snap != batch_snap {
            tape_diffs.push(format!("{id}: Sink::Full Snapshot != Sink::Batch Snapshot"));
        }
    }

    assert_eq!(skipped, vec!["misc-mathclap".to_owned()]);
    assert_eq!(
        checked, 185,
        "expected all 185 Phase-2 formulas in formulas.tsv"
    );
    assert!(
        tape_diffs.is_empty(),
        "{} Stage-3 RenderTape differences across 185 formulas:\n{}",
        tape_diffs.len(),
        tape_diffs.join("\n")
    );
}

// ============================================================================
// 4. Two-Tier Scoping Departures: `etex.ch` `[48.1191]` `\middle` & `\over`
// ============================================================================

#[cfg(feature = "bundled-font")]
#[test]
fn etex_middle_and_over_two_tier_scoping_departures() {
    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    let env_base = configure_binding_env_from_render_options(&options).unwrap();

    // 1. `\left(\scriptstyle a\middle|b\right) c`:
    //    `mlist` `style_node` (`\scriptstyle`) persists across `\middle|` (`etex.ch` `[48.1191]`)
    //    so `b` has the same script glyph scale as `a`, while `c` outside `\right)` returns to `1.0em`.
    let mut env1 = env_base.clone();
    let prog1 = parse_batch(
        r"\left(\scriptstyle a\middle|b\right) c",
        &TEX_ELEMENT_REGISTRY,
        &mut env1,
        MathLevel::Disp,
    )
    .expect("parses");
    let snap1 = lay_out_program(prog1, font, &options);
    let (chars1, _) = collect_chars_and_rules(&snap1);
    let scale_of = |ch: char| -> EmUnit {
        chars1
            .iter()
            .find(|&&(cp, _, _)| cp == ch as u32)
            .unwrap_or_else(|| panic!("missing glyph {ch:?} in {chars1:?}"))
            .1
    };
    let a_scale = scale_of('a');
    let b_scale = scale_of('b');
    let c_scale = scale_of('c');
    assert_eq!(
        a_scale, b_scale,
        "`a` and `b` across \\middle| must share \\scriptstyle scale"
    );
    assert!(
        a_scale < c_scale,
        "`a` and `b` ({a_scale}) must be smaller than outer `c` ({c_scale})"
    );

    // 2. `\left(\color{red}\large a\middle|b\right) c`:
    //    Under `etex.ch` `[48.1191]` (`docs/parse-lsp-architecture.md` §3.4 #3), `\middle` links
    //    its fence noad before `unsave` and then opens a fresh `math_left_group`, so group-scoped
    //    declarations (`\color{red}`, `\large`) apply to `a` and `\middle|`, while `b` and `\right)`
    //    reset back to `\left`'s entry color and scale!
    let mut env2 = env_base.clone();
    let prog2 = parse_batch(
        r"\left(\color{red}\large a\middle|b\right) c",
        &TEX_ELEMENT_REGISTRY,
        &mut env2,
        MathLevel::Disp,
    )
    .expect("parses");
    let snap2 = lay_out_program(prog2, font, &options);
    let red = PaintToken::Semantic(crate::ir::ThemeSlot::TokenRed);
    let (colored_glyphs, _) = collect_chars_and_rules(&snap2);
    assert_eq!(
        colored_glyphs.len(),
        6,
        "expected 6 glyphs `(`, `a`, `|`, `b`, `)`, `c`, got {colored_glyphs:?}"
    );
    // `(`: normal scale, uncolored
    assert_eq!(colored_glyphs[0].0, '(' as u32);
    assert_eq!(colored_glyphs[0].1, crate::ir::ONE_EM);
    assert_eq!(colored_glyphs[0].2.default_channels(), None);
    // `a` and `\middle|`: red + `\large` (`> ONE_EM`)
    assert_eq!(colored_glyphs[1].0, 'a' as u32);
    assert!(colored_glyphs[1].1 > crate::ir::ONE_EM);
    assert_eq!(colored_glyphs[1].2, red);
    assert_eq!(colored_glyphs[2].0, '|' as u32);
    assert_eq!(colored_glyphs[2].1, colored_glyphs[1].1);
    assert_eq!(colored_glyphs[2].2, red);
    // `b`, `\right)`, and outer `c`: reset to `ONE_EM` and uncolored (`default_channels() == None`)!
    for &(expected_ch, idx) in &[('b', 3usize), (')', 4), ('c', 5)] {
        assert_eq!(colored_glyphs[idx].0, expected_ch as u32);
        assert_eq!(colored_glyphs[idx].1, crate::ir::ONE_EM);
        assert_eq!(
            colored_glyphs[idx].2.default_channels(),
            None,
            "glyph {expected_ch:?} must reset to uncolored primary ink, got {:?}",
            colored_glyphs[idx]
        );
    }

    // 3. `{\color{red} x \over y} z`:
    //    Group-scoped `\color{red}` covers `x`, the fraction rule, and `y`, restoring before `z`.
    let mut env3 = env_base;
    let prog3 = parse_batch(
        r"{\color{red} x \over y} z",
        &TEX_ELEMENT_REGISTRY,
        &mut env3,
        MathLevel::Disp,
    )
    .expect("parses");
    let snap3 = lay_out_program(prog3, font, &options);
    let (chars3, rules3) = collect_chars_and_rules(&snap3);
    let red_glyphs = chars3.iter().filter(|&&(_, _, col)| col == red).count();
    let red_rules = rules3.iter().filter(|&&col| col == red).count();
    assert_eq!(
        red_glyphs, 2,
        "both numerator `x` and denominator `y` must be red"
    );
    assert_eq!(red_rules, 1, "fraction rule must be red");
}

// ============================================================================
// 5. Incremental Edit Equivalence Across Phase-2 Syntax Elements
// ============================================================================

#[test]
fn phase2_incremental_edit_equivalence_across_elements() {
    let options = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    let env = configure_binding_env_from_render_options(&options).unwrap();

    // Build a realistic multi-chunk (> 64 top-level atoms) formula combining macros, fractions,
    // radicals, accents, `\left..\middle..\right`, and an `align*` grid:
    let mut terms = Vec::new();
    terms.push(r"\newcommand{\ pair}[2]{\left(#1 \middle| #2\right)}".replace(" ", ""));
    for k in 0..40 {
        terms.push(format!(
            r"\frac{{\sqrt[{r}]{{\hat{{x}}_{{{k}}}^2 + \alpha}}}}{{\operatorname{{sin}}(y_{{{k}}})}}",
            r = (k % 3) + 2
        ));
    }
    terms.push(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}".to_owned());
    let base_src = terms.join(" + ");

    let mut cache = ParseCache::new(1);
    let mut current = parse_full(
        &base_src,
        &TEX_ELEMENT_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(
        current.first_strict_error().is_none(),
        "unexpected error: {:?}",
        current.notices
    );
    assert_eq!(current.rope.byte_len(), current.syntax_root.byte_len);

    // Sequence of prefix, middle, grid-interior, and suffix edits:
    let edits: &[(&str, &str)] = &[
        (r"\hat{x}_{20}^2", r"\widetilde{z}_{20}^3"),
        ("a & b", r"\color{blue}{u} & v"),
        (r"\begin{pmatrix}", r"\pair{p}{q} + \begin{pmatrix}"),
    ];

    let mut text = base_src;
    for &(needle, replacement) in edits {
        let pos = text.find(needle).expect("needle exists in formula");
        let end = pos + needle.len();
        current = edit_parsed_formula(
            &current,
            (pos as u32)..(end as u32),
            replacement,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cache,
            MathLevel::Disp,
        );
        text.replace_range(pos..end, replacement);

        let mut cold_cache = ParseCache::new(2);
        let cold = parse_full(
            &text,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cold_cache,
            MathLevel::Disp,
        );

        assert_eq!(current.rope.to_string(), text);
        assert_eq!(current.syntax_root.byte_len, text.len() as u32);
        assert_eq!(current.notices, cold.notices);
        assert_eq!(
            current.syntax_root.hash128, cold.syntax_root.hash128,
            "incremental green tree hash128 diverged from cold parse after replacing {needle:?}"
        );
        assert_eq!(
            format!("{:?}", current.program),
            format!("{:?}", cold.program),
            "incremental LoweredProgram diverged from cold parse after replacing {needle:?}"
        );
    }

    // Verify BTreeSet import used cleanly in multi-package sanity check:
    let pkg_set: BTreeSet<&str> = TEX_PACKAGES.iter().map(|p| p.name).collect();
    assert!(pkg_set.contains("base") && pkg_set.contains("ams"));
}

// ============================================================================
// 6. Codex Review Regressions (`#4909083611` & `#4909083616`)
// ============================================================================

#[cfg(feature = "bundled-font")]
#[test]
fn incremental_root_splice_preserves_tags_all_display_equation_metadata() {
    let font = &crate::bundled_font();
    let render_options = RenderOptions {
        style: Style::Display,
        tags: equations::TagMode::All,
        ..RenderOptions::default()
    };
    let env = configure_binding_env_from_render_options(&render_options).expect("valid options");

    // Multi-chunk balanced display formula with no explicit `\tag`/`\label` so incremental edit
    // takes the fast `splice_root_window` path (`Codex #4909083611`):
    let mut terms: Vec<String> = (0..40).map(|i| format!("a_{{{i}}}")).collect();
    terms[20] = "x".to_owned();
    let base_src = terms.join(" + ");

    let mut cache = ParseCache::new(10);
    let initial = parse_full(
        &base_src,
        &TEX_ELEMENT_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(initial.program.consumes_eq_counter);
    assert!(
        initial
            .program
            .equation
            .as_ref()
            .is_some_and(|eq| eq.numbered),
        "cold display formula with tags=\"all\" must produce a numbered equation"
    );

    let x_pos = base_src.find(" + x + ").expect("middle `x` term") + 3;
    let edited = edit_parsed_formula(
        &initial,
        (x_pos as u32)..((x_pos + 1) as u32),
        "y",
        &TEX_ELEMENT_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(
        edited.stats.cst_reused > 0,
        "balanced middle edit should exercise incremental root splicing"
    );

    let mut next_src = base_src;
    next_src.replace_range(x_pos..(x_pos + 1), "y");
    let mut cold_cache = ParseCache::new(11);
    let cold = parse_full(
        &next_src,
        &TEX_ELEMENT_REGISTRY,
        &env,
        &mut cold_cache,
        MathLevel::Disp,
    );

    assert_eq!(
        edited.program.consumes_eq_counter,
        cold.program.consumes_eq_counter
    );
    assert!(edited.program.consumes_eq_counter);
    assert_eq!(
        format!("{:?}", edited.program),
        format!("{:?}", cold.program),
        "incremental LoweredProgram with tags=\"all\" must match cold parse"
    );
    let inc_snap = lay_out_program(edited.program, font, &render_options);
    let cold_snap = lay_out_program(cold.program, font, &render_options);
    assert_eq!(inc_snap, cold_snap);
}

#[cfg(feature = "bundled-font")]
#[test]
fn edef_and_xdef_recursively_expand_replacement_tokens_with_budget_and_noexpand() {
    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    let env_base = configure_binding_env_from_render_options(&options).unwrap();

    // 1. Exact Codex #4909083616 reproducer: `\baz -> \foo -> x` frozen at `\edef` time!
    for (formula, expected_equiv) in [
        (
            r"\def\foo{x}\def\baz{\foo}\edef\quux{\baz}\def\foo{y}\quux",
            "x",
        ),
        // Parametrized macro inside `\edef`: `\wrap{\baz} -> [\baz] -> [\foo] -> [x]`
        (
            r"\def\foo{x}\def\baz{\foo}\def\wrap#1{[#1]}\edef\quux{\wrap{\baz}}\def\foo{y}\quux",
            "[x]",
        ),
        // `\noexpand\baz` defers expansion of `\baz` until `\quux` call time (`y`)!
        (
            r"\def\foo{x}\def\baz{\foo}\edef\quux{\noexpand\baz}\def\foo{y}\quux",
            "y",
        ),
        // `\xdef` inside brace group freezes multi-level expansion globally:
        (
            r"\def\foo{x}\def\baz{\foo}{\def\foo{z}\xdef\quux{\baz}}\def\foo{y}\quux",
            "z",
        ),
    ] {
        let mut env1 = env_base.clone();
        let prog = parse_batch(formula, &TEX_ELEMENT_REGISTRY, &mut env1, MathLevel::Disp)
            .unwrap_or_else(|e| panic!("{formula} failed: {e:?}"));
        let snap = lay_out_program(prog, font, &options);

        let mut cache = ParseCache::new(20);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env_base,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(
            full.first_strict_error().is_none(),
            "unexpected error on {formula}: {:?}",
            full.notices
        );
        assert_eq!(full.rope.byte_len(), full.syntax_root.byte_len);
        let full_snap = lay_out_program(full.program, font, &options);
        assert_eq!(snap, full_snap, "Sink::Batch != Sink::Full on {formula}");

        let expected_snap = render_latex(expected_equiv, font, &options).unwrap();
        let (got_chars, _) = collect_chars_and_rules(&snap);
        let (exp_chars, _) = collect_chars_and_rules(&expected_snap);
        assert_eq!(got_chars, exp_chars, "mismatch on {formula}");
    }

    // 2. Recursive loop inside `\edef` hits `max_macros` budget cleanly instead of hanging:
    let mut env_loop = env_base.clone();
    let err = parse_batch(
        r"\def\loop{\loop}\edef\bad{\loop}",
        &TEX_ELEMENT_REGISTRY,
        &mut env_loop,
        MathLevel::Disp,
    )
    .expect_err("recursive \\edef must hit macro substitution limit");
    assert_eq!(err.0, crate::parse::notice::ErrorId::MAX_MACRO_SUB_1);

    // 3. Exponential `\edef\a{\a\a}` doubling hits `max_buffer` cleanly (`tests/incremental.rs` #39):
    let mut edef_bomb = String::from(r"\def\a{xx}");
    for _ in 0..20 {
        edef_bomb.push_str(r"\edef\a{\a\a}");
    }
    edef_bomb.push_str(r"\a");
    let mut env_bomb = env_base;
    let bomb_err = parse_batch(
        &edef_bomb,
        &TEX_ELEMENT_REGISTRY,
        &mut env_bomb,
        MathLevel::Disp,
    )
    .expect_err("exponential \\edef doubling must hit buffer limit");
    assert_eq!(bomb_err.0, crate::parse::notice::ErrorId::BUFFER_EXCEEDED);
}

#[cfg(feature = "bundled-font")]
#[test]
fn ref_and_eqref_capture_definition_time_macro_env_snapshot() {
    // Codex #4909274533: `\def\foo{x}\tag{$\foo$}\label{eq}\ref{eq}` (and parametrized / scoped macros)
    // must capture `env_snapshot` at `\ref`/`\eqref` evaluation time so `compose_ref` expands `\foo`!
    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        packages: vec!["begingroup".to_owned()],
        ..RenderOptions::default()
    };

    for formula in [
        r"\def\foo{x} a = b \tag{$\foo$}\label{eq} + \ref{eq} + \eqref{eq}",
        r"\def\wrap#1{[#1]} a = b \tag{$\wrap{\alpha}$}\label{eq} + \ref{eq}",
        r"\def\foo{x} a = b \tag{$\foo$}\label{eq} + \begingroup\def\foo{y}\ref{eq}\endgroup + \ref{eq}",
    ] {
        let main_snap = render_latex(formula, font, &options)
            .unwrap_or_else(|e| panic!("main failed on {formula}: {e:?}"));

        let mut env_batch = configure_binding_env_from_render_options(&options).unwrap();
        let env_for_full = env_batch.clone();
        let batch_prog = parse_batch(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &mut env_batch,
            MathLevel::Disp,
        )
        .unwrap_or_else(|e| panic!("parse_batch failed on {formula}: {e:?}"));
        let batch_snap = lay_out_program_with_env(batch_prog, &env_batch, font, &options);

        let mut cache = ParseCache::new(30);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env_for_full,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(full.first_strict_error().is_none());
        let full_snap =
            lay_out_program_with_env(full.program, &full.env_after_recovered, font, &options);

        let (main_chars, _) = collect_chars_and_rules(&main_snap);
        let (batch_chars, _) = collect_chars_and_rules(&batch_snap);
        let (full_chars, _) = collect_chars_and_rules(&full_snap);
        assert_eq!(
            batch_chars, main_chars,
            "glyph mismatch vs main on {formula}"
        );
        assert_eq!(
            full_chars, main_chars,
            "Sink::Full glyph mismatch vs main on {formula}"
        );
        assert_eq!(
            batch_snap.bounds(),
            main_snap.bounds(),
            "bounds mismatch on {formula}"
        );
        assert_eq!(
            batch_snap, full_snap,
            "Sink::Batch != Sink::Full on {formula}"
        );
    }

    // Also verify unified TeX `{...}` brace-group scoping (`docs/parse-lsp-architecture.md` §3.3 #2):
    // `{\def\foo{y}\ref{eq}}` snapshots `\foo -> y` inside the group while restoring `\foo -> x` after `}`.
    let brace_scoped =
        r"\def\foo{x} a = b \tag{$\foo$}\label{eq} + {\def\foo{y}\ref{eq}} + \ref{eq}";
    let mut env_brace = configure_binding_env_from_render_options(&options).unwrap();
    let env_brace_full = env_brace.clone();
    let brace_batch = parse_batch(
        brace_scoped,
        &TEX_ELEMENT_REGISTRY,
        &mut env_brace,
        MathLevel::Disp,
    )
    .unwrap();
    let brace_batch_snap = lay_out_program_with_env(brace_batch, &env_brace, font, &options);
    let mut brace_cache = ParseCache::new(30);
    let brace_full = parse_full(
        brace_scoped,
        &TEX_ELEMENT_REGISTRY,
        &env_brace_full,
        &mut brace_cache,
        MathLevel::Disp,
    );
    assert!(brace_full.first_strict_error().is_none());
    let brace_full_snap = lay_out_program_with_env(
        brace_full.program,
        &brace_full.env_after_recovered,
        font,
        &options,
    );
    assert_eq!(brace_batch_snap, brace_full_snap);
    let (brace_chars, _) = collect_chars_and_rules(&brace_batch_snap);
    let codepoints: Vec<char> = brace_chars
        .iter()
        .map(|&(cp, _, _)| char::from_u32(cp).unwrap())
        .collect();
    assert_eq!(
        codepoints,
        vec!['a', '=', 'b', '+', 'y', '+', 'x', '(', 'x', ')']
    );

    // Verify incremental `ParseCache` invalidates a cached `{\ref{eq}}` chunk when a brand-new
    // `\def\foo{x}` is inserted in an earlier chunk (`CompactReadSet::expected_ns_hash128`).
    let init_inc_src = r"a = b \tag{$\foo$}\label{eq} + {\ref{eq}}";
    let env_inc = configure_binding_env_from_render_options(&options).unwrap();
    let mut inc_cache = ParseCache::new(301);
    let init_parsed = parse_full(
        init_inc_src,
        &TEX_ELEMENT_REGISTRY,
        &env_inc,
        &mut inc_cache,
        MathLevel::Disp,
    );
    let edited_inc = edit_parsed_formula(
        &init_parsed,
        0..0,
        r"\def\foo{x} ",
        &TEX_ELEMENT_REGISTRY,
        &env_inc,
        &mut inc_cache,
        MathLevel::Disp,
    );
    let mut cold_inc_cache = ParseCache::new(302);
    let cold_inc = parse_full(
        r"\def\foo{x} a = b \tag{$\foo$}\label{eq} + {\ref{eq}}",
        &TEX_ELEMENT_REGISTRY,
        &env_inc,
        &mut cold_inc_cache,
        MathLevel::Disp,
    );
    let edited_inc_snap = lay_out_program_with_env(
        edited_inc.program,
        &edited_inc.env_after_recovered,
        font,
        &options,
    );
    let cold_inc_snap = lay_out_program_with_env(
        cold_inc.program,
        &cold_inc.env_after_recovered,
        font,
        &options,
    );
    assert_eq!(edited_inc_snap, cold_inc_snap);
}

#[cfg(feature = "bundled-font")]
#[test]
fn tag_form_delimiters_parse_tex_text_fragments_in_tagformat_and_newtagform() {
    // Codex #4909274541: `tagformat.tag = "\(L\){tag}\(R\)"`, `tagformat.ref`, and `\newtagform`
    // delimiters must parse TeX inline-math/text fragments rather than emitting literal backslashes!
    let font = &crate::bundled_font();
    let mut pkg_opts = BTreeMap::new();
    let mut tf_map = BTreeMap::new();
    tf_map.insert("tag".to_owned(), r"\(L\){tag}\(R\)".to_owned());
    tf_map.insert("ref".to_owned(), r"\(\langle\){tag}\(\rangle\)".to_owned());
    pkg_opts.insert("tagformat".to_owned(), tf_map);

    let options = RenderOptions {
        style: Style::Display,
        packages: vec!["tagformat".to_owned(), "mathtools".to_owned()],
        package_options: pkg_opts,
        ..RenderOptions::default()
    };

    for formula in [
        r"x = 1 \tag{2}\label{eq} + \eqref{eq}",
        r"\newtagform{fancy}{\(A\)}{\(B\)}\usetagform{fancy} x = 1 \tag{3}",
        r"\def\L{\langle}\newtagform{ang}{$\L$}{$\rangle$}\def\L{X}\usetagform{ang} x = 1 \tag{4}",
    ] {
        let main_snap = render_latex(formula, font, &options)
            .unwrap_or_else(|e| panic!("main failed on {formula}: {e:?}"));

        let mut env_batch = configure_binding_env_from_render_options(&options).unwrap();
        let env_for_full = env_batch.clone();
        let batch_prog = parse_batch(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &mut env_batch,
            MathLevel::Disp,
        )
        .unwrap_or_else(|e| panic!("parse_batch failed on {formula}: {e:?}"));
        let batch_snap = lay_out_program_with_env(batch_prog, &env_batch, font, &options);

        let mut cache = ParseCache::new(31);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env_for_full,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(full.first_strict_error().is_none());
        let full_snap =
            lay_out_program_with_env(full.program, &full.env_after_recovered, font, &options);

        let (main_chars, _) = collect_chars_and_rules(&main_snap);
        let (batch_chars, _) = collect_chars_and_rules(&batch_snap);
        assert!(
            !batch_chars.iter().any(|&(cp, _, _)| cp == '\\' as u32),
            "tag-form delimiters must not emit literal backslashes: {batch_chars:?}"
        );
        assert_eq!(
            batch_chars, main_chars,
            "glyph mismatch vs main on {formula}"
        );
        assert_eq!(
            batch_snap.bounds(),
            main_snap.bounds(),
            "bounds mismatch on {formula}"
        );
        assert_eq!(
            batch_snap, full_snap,
            "Sink::Batch != Sink::Full on {formula}"
        );
    }

    // Malformed TeX inside `\newtagform` delimiters must report a strict error at definition time:
    let bad_tf = r"\newtagform{bad}{$\undefined$}{)} x";
    assert!(render_latex(bad_tf, font, &options).is_err());
    let mut env_bad = configure_binding_env_from_render_options(&options).unwrap();
    assert!(
        parse_batch(bad_tf, &TEX_ELEMENT_REGISTRY, &mut env_bad, MathLevel::Disp).is_err(),
        "malformed \\newtagform delimiter must report strict error"
    );

    // Ensure `\ref` inside `\newtagform` creates zero `Arc` reference cycles (`suite_tests.rs:218`):
    let mut env_cycle = configure_binding_env_from_render_options(&options).unwrap();
    let prog_cycle = parse_batch(
        r"\newtagform{r}{$\ref{a}$}{}\usetagform{r}x",
        &TEX_ELEMENT_REGISTRY,
        &mut env_cycle,
        MathLevel::Disp,
    )
    .expect("newtagform with ref compiles");
    let weak = Arc::downgrade(&prog_cycle.root);
    drop((prog_cycle, env_cycle));
    assert!(weak.upgrade().is_none());
}
