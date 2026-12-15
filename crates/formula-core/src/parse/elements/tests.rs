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
use crate::parse::{LoweredProgram, ParseCache, edit_parsed_formula, parse_full};
use crate::render::{RenderOptions, Style, render_latex};
use crate::semantic::packages::RenderEngine;
use crate::semantic::{
    LoweredFormula, MacroEnv, MathLevel, SemanticItem, SemanticKind, SemanticNode,
};
use crate::tape::Snapshot;

fn parse_strict_via_full(
    latex: &str,
    registry: &crate::parse::element::ElementRegistry,
    env: &mut crate::parse::BindingEnv,
    math_level: MathLevel,
) -> Result<LoweredProgram, (crate::parse::notice::ErrorId, String, u32)> {
    let mut cache = ParseCache::new(1);
    let full = parse_full(latex, registry, env, &mut cache, math_level);
    assert_eq!(full.rope.byte_len(), full.syntax_root.byte_len);
    let first_err = full.first_strict_error().map(|(notice, strict_off)| {
        (
            crate::parse::notice::ErrorId(notice.code),
            notice.reason.to_string(),
            strict_off,
        )
    });
    if let Some(err) = first_err {
        let mut strict_env = full.env_at_first_error.unwrap_or(full.env_after_recovered);
        strict_env.unwind_formula_groups();
        *env = strict_env;
        Err(err)
    } else {
        *env = full.env_after_recovered;
        Ok(full.program)
    }
}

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

fn normalize_sem_item_spans(
    item: &SemanticItem,
    memo: &mut std::collections::HashMap<usize, Arc<SemanticNode>>,
) -> SemanticItem {
    SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: normalize_sem_node_spans_memo(&item.node, memo),
    }
}

fn normalize_sem_node_spans(node: &Arc<SemanticNode>) -> Arc<SemanticNode> {
    let mut memo = std::collections::HashMap::new();
    normalize_sem_node_spans_memo(node, &mut memo)
}

fn normalize_sem_node_spans_memo(
    node: &Arc<SemanticNode>,
    memo: &mut std::collections::HashMap<usize, Arc<SemanticNode>>,
) -> Arc<SemanticNode> {
    let ptr_key = Arc::as_ptr(node) as usize;
    if let Some(hit) = memo.get(&ptr_key) {
        return Arc::clone(hit);
    }
    let norm_it = |it: &SemanticItem,
                   m: &mut std::collections::HashMap<usize, Arc<SemanticNode>>| {
        normalize_sem_item_spans(it, m)
    };
    let kind = match &node.kind {
        SemanticKind::Row {
            items,
            is_brace_scope,
            ..
        } => SemanticKind::Row {
            items: items.iter().map(|i| norm_it(i, memo)).collect(),
            is_brace_scope: *is_brace_scope,
            edit_zone: false,
        },
        SemanticKind::OpAtom {
            large_ch,
            small_ch,
            label,
            body,
            limits,
        } => SemanticKind::OpAtom {
            large_ch: *large_ch,
            small_ch: *small_ch,
            label: label.clone(),
            body: body.as_ref().map(|i| norm_it(i, memo)),
            limits: *limits,
        },
        SemanticKind::Scripts {
            base,
            sup,
            sub,
            is_prescript,
        } => SemanticKind::Scripts {
            base: norm_it(base, memo),
            sup: sup.as_ref().map(|i| norm_it(i, memo)),
            sub: sub.as_ref().map(|i| norm_it(i, memo)),
            is_prescript: *is_prescript,
        },
        SemanticKind::SideSet {
            left_sup,
            left_sub,
            right_sup,
            right_sub,
            op,
        } => SemanticKind::SideSet {
            left_sup: left_sup.as_ref().map(|i| norm_it(i, memo)),
            left_sub: left_sub.as_ref().map(|i| norm_it(i, memo)),
            right_sup: right_sup.as_ref().map(|i| norm_it(i, memo)),
            right_sub: right_sub.as_ref().map(|i| norm_it(i, memo)),
            op: norm_it(op, memo),
        },
        SemanticKind::Frac {
            num,
            den,
            rule_thickness,
            forced_style,
            size_factor,
            frac_ink,
            open_delim,
            close_delim,
            num_align,
            den_align,
            nice,
        } => SemanticKind::Frac {
            num: norm_it(num, memo),
            den: norm_it(den, memo),
            rule_thickness: *rule_thickness,
            forced_style: *forced_style,
            size_factor: *size_factor,
            frac_ink: *frac_ink,
            open_delim: *open_delim,
            close_delim: *close_delim,
            num_align: *num_align,
            den_align: *den_align,
            nice: *nice,
        },
        SemanticKind::Radical { deg, body } => SemanticKind::Radical {
            deg: deg.as_ref().map(|i| norm_it(i, memo)),
            body: norm_it(body, memo),
        },
        SemanticKind::DelimGroup {
            open_delim,
            segments,
            middles,
            close_delim,
            ..
        } => SemanticKind::DelimGroup {
            open_delim: *open_delim,
            open_span: (0, 0),
            segments: segments.iter().map(|i| norm_it(i, memo)).collect(),
            middles: middles.iter().map(|&(d, _, _)| (d, 0, 0)).collect(),
            close_delim: *close_delim,
            close_span: (0, 0),
        },
        SemanticKind::Accent {
            accent_ch,
            wide,
            body,
        } => SemanticKind::Accent {
            accent_ch: *accent_ch,
            wide: *wide,
            body: norm_it(body, memo),
        },
        SemanticKind::BarLine { over, body } => SemanticKind::BarLine {
            over: *over,
            body: norm_it(body, memo),
        },
        SemanticKind::HorizBrace {
            ch,
            over,
            is_square_bracket,
            limits,
            rule_thickness,
            arm_len,
            body,
        } => SemanticKind::HorizBrace {
            ch: *ch,
            over: *over,
            is_square_bracket: *is_square_bracket,
            limits: *limits,
            rule_thickness: *rule_thickness,
            arm_len: *arm_len,
            body: norm_it(body, memo),
        },
        SemanticKind::Stack {
            base,
            over,
            under,
            class,
        } => SemanticKind::Stack {
            base: norm_it(base, memo),
            over: over.as_ref().map(|i| norm_it(i, memo)),
            under: under.as_ref().map(|i| norm_it(i, memo)),
            class: *class,
        },
        SemanticKind::ExtArrow {
            arrow_ch,
            over,
            under,
            min_width_em,
            custom_kerns_mu,
        } => SemanticKind::ExtArrow {
            arrow_ch: *arrow_ch,
            over: over.as_ref().map(|i| norm_it(i, memo)),
            under: under.as_ref().map(|i| norm_it(i, memo)),
            min_width_em: *min_width_em,
            custom_kerns_mu: *custom_kerns_mu,
        },
        SemanticKind::Boxed {
            body,
            ink,
            surface,
            border_ink,
            border_thickness,
            border_dashed,
            border_sides,
            padding,
            width_override,
            placement,
            class,
        } => SemanticKind::Boxed {
            body: norm_it(body, memo),
            ink: *ink,
            surface: *surface,
            border_ink: *border_ink,
            border_thickness: *border_thickness,
            border_dashed: *border_dashed,
            border_sides: *border_sides,
            padding: *padding,
            width_override: *width_override,
            placement: *placement,
            class: *class,
        },
        SemanticKind::Phantom {
            body,
            keep_w,
            keep_v,
        } => SemanticKind::Phantom {
            body: norm_it(body, memo),
            keep_w: *keep_w,
            keep_v: *keep_v,
        },
        SemanticKind::Smash {
            body,
            zero_ascent,
            zero_descent,
        } => SemanticKind::Smash {
            body: norm_it(body, memo),
            zero_ascent: *zero_ascent,
            zero_descent: *zero_descent,
        },
        SemanticKind::Lap { align, body } => SemanticKind::Lap {
            align: *align,
            body: norm_it(body, memo),
        },
        SemanticKind::Shift { du, dv, body } => SemanticKind::Shift {
            du: *du,
            dv: *dv,
            body: norm_it(body, memo),
        },
        SemanticKind::VBox {
            body,
            anchor,
            width,
            is_text_par,
        } => SemanticKind::VBox {
            body: norm_it(body, memo),
            anchor: *anchor,
            width: *width,
            is_text_par: *is_text_par,
        },
        SemanticKind::Strike {
            dir_mask,
            body,
            tip,
            stroke_thickness,
            stroke_ink,
            surface,
            padding,
            class,
        } => SemanticKind::Strike {
            dir_mask: *dir_mask,
            body: norm_it(body, memo),
            tip: tip.as_ref().map(|i| norm_it(i, memo)),
            stroke_thickness: *stroke_thickness,
            stroke_ink: *stroke_ink,
            surface: *surface,
            padding: *padding,
            class: *class,
        },
        SemanticKind::ClassOverride { class, body } => SemanticKind::ClassOverride {
            class: *class,
            body: norm_it(body, memo),
        },
        SemanticKind::MathChoice { choices } => SemanticKind::MathChoice {
            choices: Box::new([
                norm_it(&choices[0], memo),
                norm_it(&choices[1], memo),
                norm_it(&choices[2], memo),
                norm_it(&choices[3], memo),
            ]),
        },
        SemanticKind::CenterOver { base, over, class } => SemanticKind::CenterOver {
            base: norm_it(base, memo),
            over: norm_it(over, memo),
            class: *class,
        },
        SemanticKind::Table(ts) => {
            let rows = ts
                .rows
                .iter()
                .map(|r| crate::semantic::TableRow {
                    cells: r.cells.iter().map(|i| norm_it(i, memo)).collect(),
                    extra_space: r.extra_space,
                    row_surface: r.row_surface,
                    cell_surfaces: r.cell_surfaces.clone(),
                    col0_placement: r.col0_placement,
                })
                .collect();
            let array_slots = ts.array_slots.as_ref().map(|slots| {
                slots
                    .iter()
                    .map(|sl| match sl {
                        crate::semantic::TableSlot::UserCol { .. } => sl.clone(),
                        crate::semantic::TableSlot::ExtraCol {
                            min_user_cols,
                            item,
                            left_pad_em,
                            right_pad_em,
                        } => crate::semantic::TableSlot::ExtraCol {
                            min_user_cols: *min_user_cols,
                            item: item.as_ref().map(|i| norm_it(i, memo)),
                            left_pad_em: *left_pad_em,
                            right_pad_em: *right_pad_em,
                        },
                    })
                    .collect()
            });
            let sides = ts
                .sides
                .as_ref()
                .map(|sd| Box::new([norm_it(&sd[0], memo), norm_it(&sd[1], memo)]));
            SemanticKind::Table(Box::new(crate::semantic::TableSpec {
                rows,
                array_slots,
                sides,
                ..(**ts).clone()
            }))
        }
        SemanticKind::Discretionary(b) => SemanticKind::Discretionary(norm_it(b, memo)),
        SemanticKind::IndentAlign {
            body,
            aligns,
            shifts,
        } => SemanticKind::IndentAlign {
            body: norm_it(body, memo),
            aligns: *aligns,
            shifts: *shifts,
        },
        SemanticKind::Ref { label, eq_form, .. } => SemanticKind::Ref {
            label: label.clone(),
            eq_form: eq_form
                .as_ref()
                .map(|tf| Box::new(normalize_tag_form_spans(tf))),
            env_snapshot: MacroEnv::default(),
        },
        SemanticKind::ProofTree { proofs } => SemanticKind::ProofTree {
            proofs: proofs.iter().map(|i| norm_it(i, memo)).collect(),
        },
        SemanticKind::Inference(inf) => {
            SemanticKind::Inference(Box::new(crate::semantic::InferenceSpec {
                premises: inf.premises.iter().map(|i| norm_it(i, memo)).collect(),
                conclusion: norm_it(&inf.conclusion, memo),
                left: inf.left.as_ref().map(|i| norm_it(i, memo)),
                right: inf.right.as_ref().map(|i| norm_it(i, memo)),
                line: inf.line,
                root_at_top: inf.root_at_top,
            }))
        }
        SemanticKind::Sequent { parts } => SemanticKind::Sequent {
            parts: Box::new([
                norm_it(&parts[0], memo),
                norm_it(&parts[1], memo),
                norm_it(&parts[2], memo),
            ]),
        },
        SemanticKind::HalfPhantom(b) => SemanticKind::HalfPhantom(norm_it(b, memo)),
        SemanticKind::Enclose(enc) => {
            SemanticKind::Enclose(Box::new(crate::semantic::EncloseSpec {
                body: norm_it(&enc.body, memo),
                ..(**enc).clone()
            }))
        }
        other => other.clone(),
    };
    let built = Arc::new(SemanticNode::new(0, kind));
    memo.insert(ptr_key, Arc::clone(&built));
    built
}

fn strip_all_tape_spans(mut tape: Vec<u8>) -> Vec<u8> {
    if tape.len() >= 32 {
        let cmd_n = u32::from_le_bytes(tape[28..32].try_into().unwrap()) as usize;
        for i in 0..cmd_n {
            let base = 32 + i * 60;
            if base + 60 <= tape.len() {
                tape[base + 52..base + 60].fill(0);
            }
        }
    }
    tape
}

fn render_options_from_suite_option_list(options: &OptionList, display: bool) -> RenderOptions {
    let tags = match options.get("tags").and_then(OptValue::as_str) {
        Some("ams") => equations::TagMode::Ams,
        Some("all") => equations::TagMode::All,
        _ => equations::TagMode::None,
    };
    let tag_side = match options.get("tagSide").and_then(OptValue::as_str) {
        Some("left") => equations::TagSide::Left,
        _ => equations::TagSide::Right,
    };
    let mut labels = BTreeMap::new();
    if let Some(lbl_map) = options.get("hostLabels").and_then(OptValue::as_map) {
        for (k, v) in lbl_map.iter() {
            if let Some(vs) = v.as_str() {
                labels.insert(k.to_string(), vs.to_owned());
            }
        }
    }
    RenderOptions {
        style: if display { Style::Display } else { Style::Text },
        tags,
        tag_side,
        labels,
        ..RenderOptions::default()
    }
}

fn normalize_tag_form_spans(tf: &crate::semantic::TagFormSpec) -> crate::semantic::TagFormSpec {
    let mut memo = std::collections::HashMap::new();
    crate::semantic::TagFormSpec {
        left_source: tf.left_source.clone(),
        left: normalize_sem_item_spans(&tf.left, &mut memo),
        right_source: tf.right_source.clone(),
        right: normalize_sem_item_spans(&tf.right, &mut memo),
        format: tf.format.clone(),
    }
}

fn normalize_tagging_spans(ts: &crate::semantic::TaggingSpec) -> crate::semantic::TaggingSpec {
    crate::semantic::TaggingSpec {
        form: normalize_tag_form_spans(&ts.form),
        number_template: ts.number_template.clone(),
        side_left: ts.side_left,
    }
}

fn normalize_equation_spans(
    eq: &crate::semantic::EquationEnvSpec,
) -> crate::semantic::EquationEnvSpec {
    let mut memo = std::collections::HashMap::new();
    let table = eq.table.as_ref().map(|tbl| {
        let tmp = Arc::new(SemanticNode::new(0, SemanticKind::Table(tbl.clone())));
        let norm_tmp = normalize_sem_node_spans_memo(&tmp, &mut memo);
        match &norm_tmp.kind {
            SemanticKind::Table(norm_tbl) => norm_tbl.clone(),
            _ => unreachable!(),
        }
    });
    let tags = eq
        .tags
        .iter()
        .map(|rt| crate::semantic::RowTagSpec {
            explicit_tag: rt.explicit_tag.as_ref().map(|(src, it, starred)| {
                (
                    src.clone(),
                    normalize_sem_item_spans(it, &mut memo),
                    *starred,
                )
            }),
            no_tag: rt.no_tag,
            label: rt.label.clone(),
            raise: rt.raise,
        })
        .collect();
    let tag_forms = eq.tag_forms.iter().map(normalize_tag_form_spans).collect();
    crate::semantic::EquationEnvSpec {
        kind: eq.kind,
        numbered: eq.numbered,
        sub_numbered: eq.sub_numbered,
        tags_left: eq.tags_left,
        spacing: eq.spacing,
        table,
        tags,
        tag_forms,
        shoves: eq.shoves.clone(),
    }
}

/// Compares a single `TagFormSpec` delimiter (`left` or `right`) between `main` and Phase 2.
///
/// On `main`, `pkg_catalog::build_tag_form_spec` (`pkg_catalog.rs:3747`) lowered custom
/// `tagformat` / `mathtools` delimiters via `lower_text_fragment` -> `lower_cst_with_env`
/// (legacy non-strict editor-recovery lowering, `commands.rs:9036-9060`), whose 3rd-level `\text`
/// `Row` set `is_brace_scope: true` and emitted `[Placeholder]` when `source == ""`. Phase 2
/// lowers delimiters via strict `parse_batch(r"\text{...}")` (`is_brace_scope: false`, `[]` when empty).
fn tag_form_delim_nodes_eq_modulo_legacy_nonstrict(
    source: &str,
    main_node: &Arc<SemanticNode>,
    batch_node: &Arc<SemanticNode>,
) -> bool {
    let nm = normalize_sem_node_spans(main_node);
    let nb = normalize_sem_node_spans(batch_node);
    if nm == nb {
        return true;
    }
    if let (
        SemanticKind::Row {
            items: m1,
            is_brace_scope: false,
            ..
        },
        SemanticKind::Row {
            items: b1,
            is_brace_scope: false,
            ..
        },
    ) = (&nm.kind, &nb.kind)
        && m1.len() == 1
        && b1.len() == 1
        && let (
            SemanticKind::Row {
                items: m2,
                is_brace_scope: true,
                ..
            },
            SemanticKind::Row {
                items: b2,
                is_brace_scope: true,
                ..
            },
        ) = (&m1[0].node.kind, &b1[0].node.kind)
        && m2.len() == 1
        && b2.len() == 1
        && let (
            SemanticKind::Row {
                items: m3,
                is_brace_scope: true,
                ..
            },
            SemanticKind::Row {
                items: b3,
                is_brace_scope: false,
                ..
            },
        ) = (&m2[0].node.kind, &b2[0].node.kind)
    {
        if source.is_empty() {
            return m3.len() == 1
                && matches!(m3[0].node.kind, SemanticKind::Placeholder)
                && b3.is_empty();
        }
        return m3 == b3;
    }
    false
}

fn tag_form_specs_eq_modulo_legacy_nonstrict_text_fragment(
    main_tf: &crate::semantic::TagFormSpec,
    batch_tf: &crate::semantic::TagFormSpec,
) -> bool {
    main_tf.left_source == batch_tf.left_source
        && main_tf.right_source == batch_tf.right_source
        && main_tf.format == batch_tf.format
        && tag_form_delim_nodes_eq_modulo_legacy_nonstrict(
            &main_tf.left_source,
            &main_tf.left.node,
            &batch_tf.left.node,
        )
        && tag_form_delim_nodes_eq_modulo_legacy_nonstrict(
            &main_tf.right_source,
            &main_tf.right.node,
            &batch_tf.right.node,
        )
}

/// Checks exact `SemanticNode` structural parity against `main` without generic `Row` collapsing,
/// allowing ONLY the two documented legacy `main` artifacts:
/// 1. `Claude #4915252082` / `Claude #4921446855`: on `main`, a text box nested inside base-`\mbox`
///    `$...$` inline math had `main_raw.src_len == 0`, causing `commands.rs:10649` `src_len != total_len`
///    to skip its outer span-rebinding `Row` wrapper, whereas Phase 2 preserves real non-zero spans.
/// 2. `pkg_catalog.rs:3747`: `main`'s custom `TagFormSpec` inside `SemanticKind::Ref::eq_form` lowered
///    via legacy non-strict `lower_cst_with_env`.
fn sem_nodes_eq_modulo_legacy_zero_span_textbox(
    main_raw: &Arc<SemanticNode>,
    batch_raw: &Arc<SemanticNode>,
) -> bool {
    if normalize_sem_node_spans(main_raw) == normalize_sem_node_spans(batch_raw) {
        return true;
    }
    match (&main_raw.kind, &batch_raw.kind) {
        (
            SemanticKind::Row {
                items: m_items,
                is_brace_scope: m_brace,
                ..
            },
            SemanticKind::Row {
                items: b_items,
                is_brace_scope: b_brace,
                ..
            },
        ) if m_brace == b_brace => {
            if *m_brace
                && main_raw.src_len == 0
                && batch_raw.src_len > 0
                && m_items.len() == 1
                && b_items.len() == 1
                && let SemanticKind::Row {
                    items: b_outer_kids,
                    is_brace_scope: false,
                    ..
                } = &b_items[0].node.kind
                && b_outer_kids.len() == 1
                && matches!(
                    b_outer_kids[0].node.kind,
                    SemanticKind::Row {
                        is_brace_scope: false,
                        ..
                    }
                )
            {
                return sem_nodes_eq_modulo_legacy_zero_span_textbox(
                    &m_items[0].node,
                    &b_outer_kids[0].node,
                );
            }
            m_items.len() == b_items.len()
                && m_items.iter().zip(b_items.iter()).all(|(mi, bi)| {
                    sem_nodes_eq_modulo_legacy_zero_span_textbox(&mi.node, &bi.node)
                })
        }
        (
            SemanticKind::Ref {
                label: ml,
                eq_form: mf,
                ..
            },
            SemanticKind::Ref {
                label: bl,
                eq_form: bf,
                ..
            },
        ) => {
            ml == bl
                && match (mf.as_deref(), bf.as_deref()) {
                    (None, None) => true,
                    (Some(a), Some(b)) => {
                        tag_form_specs_eq_modulo_legacy_nonstrict_text_fragment(a, b)
                    }
                    _ => false,
                }
        }
        (SemanticKind::Table(mt), SemanticKind::Table(bt)) => table_specs_eq_modulo_legacy(mt, bt),
        _ => false,
    }
}

fn table_specs_eq_modulo_legacy(
    mt: &crate::semantic::TableSpec,
    bt: &crate::semantic::TableSpec,
) -> bool {
    if mt.rows.len() != bt.rows.len() {
        return false;
    }
    let rows_ok =
        mt.rows.iter().zip(bt.rows.iter()).all(|(mr, br)| {
            mr.extra_space == br.extra_space
                && mr.row_surface == br.row_surface
                && mr.cell_surfaces == br.cell_surfaces
                && mr.col0_placement == br.col0_placement
                && mr.cells.len() == br.cells.len()
                && mr.cells.iter().zip(br.cells.iter()).all(|(mc, bc)| {
                    sem_nodes_eq_modulo_legacy_zero_span_textbox(&mc.node, &bc.node)
                })
        });
    if !rows_ok {
        return false;
    }
    let mut mt_shell = mt.clone();
    mt_shell.rows = Arc::from([]);
    let mut bt_shell = bt.clone();
    bt_shell.rows = Arc::from([]);
    let norm_ms = normalize_sem_node_spans(&Arc::new(SemanticNode::new(
        0,
        SemanticKind::Table(Box::new(mt_shell)),
    )));
    let norm_bs = normalize_sem_node_spans(&Arc::new(SemanticNode::new(
        0,
        SemanticKind::Table(Box::new(bt_shell)),
    )));
    norm_ms == norm_bs
}

fn equation_specs_eq_modulo_legacy(
    me: Option<&crate::semantic::EquationEnvSpec>,
    be: Option<&crate::semantic::EquationEnvSpec>,
) -> bool {
    match (me, be) {
        (None, None) => true,
        (Some(m), Some(b)) => {
            let table_ok = match (m.table.as_deref(), b.table.as_deref()) {
                (None, None) => true,
                (Some(mt), Some(bt)) => table_specs_eq_modulo_legacy(mt, bt),
                _ => false,
            };
            let forms_ok = m.tag_forms.len() == b.tag_forms.len()
                && m.tag_forms.iter().zip(b.tag_forms.iter()).all(|(mf, bf)| {
                    tag_form_specs_eq_modulo_legacy_nonstrict_text_fragment(mf, bf)
                });
            let mut m_norm = normalize_equation_spans(m);
            m_norm.table = None;
            m_norm.tag_forms.clear();
            let mut b_norm = normalize_equation_spans(b);
            b_norm.table = None;
            b_norm.tag_forms.clear();
            table_ok && forms_ok && format!("{m_norm:?}") == format!("{b_norm:?}")
        }
        _ => false,
    }
}

struct NormalizedProgramForParity {
    root: Arc<SemanticNode>,
    equation: Option<crate::semantic::EquationEnvSpec>,
    tagging: crate::semantic::TaggingSpec,
}

#[allow(clippy::too_many_arguments)]
fn record_suite_tree_and_tape_diff(
    line_no: usize,
    name: &str,
    pkgs_csv: &str,
    display: bool,
    tex: &str,
    options: &OptionList,
    font_opt: Option<&dyn MathFont>,
    main_lf: &LoweredFormula,
    batch_prog: LoweredProgram,
    batch_env: &crate::parse::BindingEnv,
    mismatches: &mut Vec<String>,
) -> NormalizedProgramForParity {
    let norm_main = normalize_sem_node_spans(&main_lf.root);
    let norm_batch = normalize_sem_node_spans(&batch_prog.root);
    let sem_differ = !sem_nodes_eq_modulo_legacy_zero_span_textbox(&main_lf.root, &batch_prog.root);

    let norm_main_eq = main_lf.equation.as_ref().map(normalize_equation_spans);
    let norm_batch_eq = batch_prog.equation.as_ref().map(normalize_equation_spans);
    let eq_differ =
        !equation_specs_eq_modulo_legacy(main_lf.equation.as_ref(), batch_prog.equation.as_ref());

    let norm_main_tagging = normalize_tagging_spans(&main_lf.tagging);
    let norm_batch_tagging = normalize_tagging_spans(&batch_prog.tagging);
    let default_tag_span_differ = (main_lf.tagging.form.left_source == "("
        && batch_prog.tagging.form.left.src_len != main_lf.tagging.form.left.src_len)
        || (main_lf.tagging.form.right_source == ")"
            && batch_prog.tagging.form.right.src_len != main_lf.tagging.form.right.src_len);
    let tagging_differ = default_tag_span_differ
        || main_lf.tagging.number_template != batch_prog.tagging.number_template
        || main_lf.tagging.side_left != batch_prog.tagging.side_left
        || !tag_form_specs_eq_modulo_legacy_nonstrict_text_fragment(
            &main_lf.tagging.form,
            &batch_prog.tagging.form,
        );

    let tape_diff_opt = if let Some(font) = font_opt {
        let ropts = render_options_from_suite_option_list(options, display);
        let main_snap = if display {
            equations::display(main_lf, font, &ropts, &ropts.labels).0
        } else {
            linebreak::display_lines(
                &main_lf.root,
                font,
                ropts.style,
                ropts.max_width,
                ropts.overflow,
                LabelRefs {
                    own: None,
                    host: Some(&ropts.labels),
                },
            )
            .0
        };
        let batch_snap = lay_out_program_with_env(batch_prog, batch_env, font, &ropts);
        let mt = strip_all_tape_spans(main_snap.encode_tape());
        let bt = strip_all_tape_spans(batch_snap.encode_tape());
        if main_snap.bounds() != batch_snap.bounds() || mt != bt {
            Some((main_snap.bounds(), batch_snap.bounds()))
        } else {
            None
        }
    } else {
        None
    };

    if sem_differ || eq_differ || tagging_differ || tape_diff_opt.is_some() {
        struct CapBuf(String);
        impl std::fmt::Write for CapBuf {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                if self.0.len() >= 900 {
                    return Err(std::fmt::Error);
                }
                self.0.push_str(s);
                Ok(())
            }
        }
        let fmt_bounded = |s: &dyn std::fmt::Debug| -> String {
            use std::fmt::Write as _;
            let mut cb = CapBuf(String::with_capacity(940));
            if write!(&mut cb, "{s:?}").is_err() {
                cb.0.push_str("...");
            }
            cb.0
        };
        mismatches.push(format!(
            "L{line_no} [{pkgs_csv} d={display}] {name} | {tex:?}\n  sem_diff={sem_differ} eq_diff={eq_differ} tagging_diff={tagging_differ} tape_diff={tape_diff_opt:?}\n  MAIN_SEM : {}\n  BATCH_SEM: {}\n  MAIN_EQ  : {}\n  BATCH_EQ : {}\n  MAIN_TAG : {}\n  BATCH_TAG: {}",
            fmt_bounded(&norm_main),
            fmt_bounded(&norm_batch),
            fmt_bounded(&norm_main_eq),
            fmt_bounded(&norm_batch_eq),
            fmt_bounded(&norm_main_tagging),
            fmt_bounded(&norm_batch_tagging),
        ));
    }
    NormalizedProgramForParity {
        root: norm_batch,
        equation: norm_batch_eq,
        tagging: norm_batch_tagging,
    }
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
    #[cfg(feature = "bundled-font")]
    let suite_font = crate::bundled_font();
    #[cfg(feature = "bundled-font")]
    let suite_font_ref: Option<&dyn MathFont> = Some(&suite_font);
    #[cfg(not(feature = "bundled-font"))]
    let suite_font_ref: Option<&dyn MathFont> = None;

    let mut tested_rows = 0usize;
    let mut mismatches = Vec::new();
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
        let (expected_main, main_lowered_opt) = match RenderEngine::from_option_list(&options) {
            Err(e) => (format!("OPTIONS:{e}"), None),
            Ok(mut eng) => match eng.compile_strict(&tex, display) {
                Ok(lf) => ("OK".to_owned(), Some(lf)),
                Err(e) => (format!("ERR:{}", e.message), None),
            },
        };

        // 2. Phase-2 unified `parse_full` outcome + lossless CST (`INV-5`) + `check_node_spans`:
        let (full_outcome, full_prog_opt) = match configure_binding_env_from_options(&options) {
            Err(e) => (format!("OPTIONS:{e}"), None),
            Ok(env_full) => {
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
                match parsed.first_strict_error() {
                    None => {
                        if let Err(sp_err) =
                            check_node_spans(&parsed.program.root, tex.len() as u32)
                        {
                            span_errors.push(format!(
                                "line {} ({name}): {sp_err} on {:?}",
                                line_idx + 1,
                                tex
                            ));
                        }
                        (
                            "OK".to_owned(),
                            Some((parsed.program, parsed.env_after_recovered)),
                        )
                    }
                    Some((n, _)) => (format!("ERR:{}", n.reason), None),
                }
            }
        };

        if full_outcome != expected_main {
            mismatches.push(format!(
                "line {} [{}] ({:?}):\n  main: {}\n  full: {}",
                line_idx + 1,
                name,
                tex,
                expected_main,
                full_outcome
            ));
        } else if let (Some(main_lf), Some((full_prog, full_env))) =
            (main_lowered_opt, full_prog_opt)
        {
            let _ = record_suite_tree_and_tape_diff(
                line_idx + 1,
                name,
                f[0],
                display,
                &tex,
                &options,
                suite_font_ref,
                &main_lf,
                full_prog,
                &full_env,
                &mut mismatches,
            );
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

        let batch_prog =
            match parse_strict_via_full(&formula, &TEX_ELEMENT_REGISTRY, &mut env, math_level) {
                Ok(p) => p,
                Err((eid, msg, off)) => {
                    tape_diffs.push(format!(
                        "{id}: parse_strict_via_full failed ({eid:?} @ {off}): {msg}"
                    ));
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
        // `FlatCmd` after the 32-byte `FCTP` header, `Claude #4915252127`) when comparing against
        // `main` `compile_strict`, while comparing every visual header field, every 52-byte visual
        // draw command (`op`, `slot`, `dir_mask`, `dashed`, `ink`, `shape_id`, `u`, `v`, `width`,
        // `ascent`, `descent`, `thickness`, `scale`, `codepoint`, `step_start`, `step_count`), the
        // entire `PathStep`/`EqMark`/`LinkArea` trailer, `bounds()`, `ink_start()`, `ink_end()`,
        // and `FCGO` glyph outlines bit-for-bit, AND asserting exact `Snapshot` equality (including
        // `edit_zone` and UTF-8 spans) between `Sink::Batch` and `Sink::Full`!
        let main_visual_tape = strip_all_tape_spans(main_snap.encode_tape());
        let batch_visual_tape = strip_all_tape_spans(batch_snap.encode_tape());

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
    let prog1 = parse_strict_via_full(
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
    let prog2 = parse_strict_via_full(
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
    let prog3 = parse_strict_via_full(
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
        initial.program.equation.is_none(),
        "render-option-independent LoweredProgram leaves bare display `tags=\"all\"` wrapping to `equations::display` at layout time"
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

    let options_bg = RenderOptions {
        style: Style::Display,
        packages: vec!["begingroup".into()],
        ..RenderOptions::default()
    };
    let env_bg = configure_binding_env_from_render_options(&options_bg).unwrap();

    // 1. Exact Codex #4909083616 reproducer: `\baz -> \foo -> x` frozen at `\edef` time!
    for (formula, expected_equiv, use_bg) in [
        (
            r"\def\foo{x}\def\baz{\foo}\edef\quux{\baz}\def\foo{y}\quux",
            "x",
            false,
        ),
        // Parametrized macro inside `\edef`: `\wrap{\baz} -> [\baz] -> [\foo] -> [x]`
        (
            r"\def\foo{x}\def\baz{\foo}\def\wrap#1{[#1]}\edef\quux{\wrap{\baz}}\def\foo{y}\quux",
            "[x]",
            false,
        ),
        // `\noexpand\baz` defers expansion of `\baz` until `\quux` call time (`y`)!
        (
            r"\def\foo{x}\def\baz{\foo}\edef\quux{\noexpand\baz}\def\foo{y}\quux",
            "y",
            false,
        ),
        // `\xdef` (in `begingroup`) inside brace group freezes multi-level expansion globally:
        (
            r"\def\foo{x}\def\baz{\foo}{\def\foo{z}\xdef\quux{\baz}}\def\foo{y}\quux",
            "z",
            true,
        ),
    ] {
        let active_env = if use_bg { &env_bg } else { &env_base };
        let mut env1 = active_env.clone();
        let prog =
            parse_strict_via_full(formula, &TEX_ELEMENT_REGISTRY, &mut env1, MathLevel::Disp)
                .unwrap_or_else(|e| panic!("{formula} failed: {e:?}"));
        let snap = lay_out_program(prog, font, &options);

        let mut cache = ParseCache::new(20);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            active_env,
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
    let err = parse_strict_via_full(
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
    let bomb_err = parse_strict_via_full(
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
    ] {
        let main_snap = render_latex(formula, font, &options)
            .unwrap_or_else(|e| panic!("main failed on {formula}: {e:?}"));

        let mut env_batch = configure_binding_env_from_render_options(&options).unwrap();
        let env_for_full = env_batch.clone();
        let batch_prog = parse_strict_via_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &mut env_batch,
            MathLevel::Disp,
        )
        .unwrap_or_else(|e| panic!("parse_strict_via_full failed on {formula}: {e:?}"));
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

    // Verify LaTeX2e label-time tag binding capture (`docs/mathjax-architecture.md` `Departures from MathJax`,
    // `Claude #4922388710`): redefining `\foo` later inside `\begingroup...\endgroup` or `{...}` does NOT
    // retroactively mutate an earlier `\tag{$\foo$}\label{eq}` — both `\ref{eq}` sites render `'x'`.
    for scoped_formula in [
        r"\def\foo{x} a = b \tag{$\foo$}\label{eq} + \begingroup\def\foo{y}\ref{eq}\endgroup + \ref{eq}",
        r"\def\foo{x} a = b \tag{$\foo$}\label{eq} + {\def\foo{y}\ref{eq}} + \ref{eq}",
    ] {
        let mut env_brace = configure_binding_env_from_render_options(&options).unwrap();
        let env_brace_full = env_brace.clone();
        let brace_batch = parse_strict_via_full(
            scoped_formula,
            &TEX_ELEMENT_REGISTRY,
            &mut env_brace,
            MathLevel::Disp,
        )
        .unwrap();
        let brace_batch_snap = lay_out_program_with_env(brace_batch, &env_brace, font, &options);
        let mut brace_cache = ParseCache::new(30);
        let brace_full = parse_full(
            scoped_formula,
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
            vec!['a', '=', 'b', '+', 'x', '+', 'x', '(', 'x', ')'],
            "formula={scoped_formula}"
        );
    }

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
        let batch_prog = parse_strict_via_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &mut env_batch,
            MathLevel::Disp,
        )
        .unwrap_or_else(|e| panic!("parse_strict_via_full failed on {formula}: {e:?}"));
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
        parse_strict_via_full(bad_tf, &TEX_ELEMENT_REGISTRY, &mut env_bad, MathLevel::Disp)
            .is_err(),
        "malformed \\newtagform delimiter must report strict error"
    );

    // Ensure `\ref` inside `\newtagform` creates zero `Arc` reference cycles (`suite_tests.rs:218`):
    let mut env_cycle = configure_binding_env_from_render_options(&options).unwrap();
    let prog_cycle = parse_strict_via_full(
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

// ============================================================================
// 7. Claude Code Review Regressions (`#4912511878` .. `#4912511934`)
// ============================================================================

#[cfg(feature = "bundled-font")]
#[test]
fn claude_4912511888_gather_multi_row_tags_and_labels_do_not_collide() {
    use crate::parse::notice::ErrorId;

    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        tags: equations::TagMode::Ams,
        ..RenderOptions::default()
    };

    for formula in [
        r"\begin{gather} a \tag{1} \\ b \tag{2} \end{gather}",
        r"\begin{gather*} a \tag{I} \\ b \tag{II} \end{gather*}",
        r"\begin{gather} a \label{eq1} \\ b \label{eq2} \end{gather} + \ref{eq1} + \ref{eq2}",
        r"\begin{gather} \begin{aligned} x &= 1 \\ y &= 2 \end{aligned} \tag{A} \\ z = 3 \tag{B} \end{gather}",
    ] {
        // Note: the 3rd formula intentionally tests `\begin{gather}...\end{gather} + ...` error
        // parity; test valid whole-display formulas separately against `render_latex`:
        if !formula.contains("+ \\ref") {
            let main_snap = render_latex(formula, font, &options)
                .unwrap_or_else(|e| panic!("main failed on {formula}: {e:?}"));

            let mut env_batch = configure_binding_env_from_render_options(&options).unwrap();
            let env_for_full = env_batch.clone();
            let batch_prog = parse_strict_via_full(
                formula,
                &TEX_ELEMENT_REGISTRY,
                &mut env_batch,
                MathLevel::Disp,
            )
            .unwrap_or_else(|e| panic!("parse_strict_via_full failed on {formula}: {e:?}"));
            assert_eq!(batch_prog.equation.as_ref().map(|e| e.tags.len()), Some(2));
            let batch_snap = lay_out_program_with_env(batch_prog, &env_batch, font, &options);

            let mut cache = ParseCache::new(41);
            let full = parse_full(
                formula,
                &TEX_ELEMENT_REGISTRY,
                &env_for_full,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(
                full.first_strict_error().is_none(),
                "unexpected strict error on {formula}: {:?}",
                full.notices
            );
            let full_snap =
                lay_out_program_with_env(full.program, &full.env_after_recovered, font, &options);

            assert_eq!(batch_snap.bounds(), main_snap.bounds());
            assert_eq!(
                strip_all_tape_spans(batch_snap.encode_tape()),
                strip_all_tape_spans(main_snap.encode_tape())
            );
            assert_eq!(batch_snap, full_snap);
        }
    }

    // Multi-row `\label` inside `gather` followed by cross-formula `\ref` in the same session:
    let mut session_env = configure_binding_env_from_render_options(&options).unwrap();
    let gather_lbls = r"\begin{gather} a \tag{10}\label{g1} \\ b \tag{20}\label{g2} \end{gather}";
    let prog_defs = parse_strict_via_full(
        gather_lbls,
        &TEX_ELEMENT_REGISTRY,
        &mut session_env,
        MathLevel::Disp,
    )
    .expect("gather multi-row labels succeed");
    let eq_tags = &prog_defs.equation.as_ref().expect("gather equation").tags;
    assert_eq!(eq_tags.len(), 2);
    assert_eq!(eq_tags[0].label.as_deref(), Some("g1"));
    assert_eq!(eq_tags[1].label.as_deref(), Some("g2"));
    let snap_defs = lay_out_program_with_env(prog_defs, &session_env, font, &options);
    let defined = equations::defined_labels(&snap_defs);
    assert_eq!(defined.get("g1").map(String::as_str), Some("10"));
    assert_eq!(defined.get("g2").map(String::as_str), Some("20"));

    let options_refs = RenderOptions {
        labels: defined,
        ..options.clone()
    };
    let prog_refs = parse_strict_via_full(
        r"\ref{g1}, \ref{g2}",
        &TEX_ELEMENT_REGISTRY,
        &mut session_env,
        MathLevel::Disp,
    )
    .expect("refs to gather labels succeed");
    let snap_refs = lay_out_program_with_env(prog_refs, &session_env, font, &options_refs);
    let (chars, _) = collect_chars_and_rules(&snap_refs);
    let rendered_ascii: String = chars
        .iter()
        .filter_map(|&(cp, _, _)| char::from_u32(cp))
        .collect();
    assert!(
        rendered_ascii.contains("10") && rendered_ascii.contains("20"),
        "expected both gather row tags 10 and 20 in {rendered_ascii:?}"
    );

    // Duplicate `\tag` or `\label` on the SAME `gather` row must still report `MULTIPLE_COMMAND`:
    for bad in [
        r"\begin{gather} a \tag{1}\tag{2} \\ b \end{gather}",
        r"\begin{gather} a \label{x}\label{y} \\ b \end{gather}",
    ] {
        let mut env_b = configure_binding_env_from_render_options(&options).unwrap();
        let err = parse_strict_via_full(bad, &TEX_ELEMENT_REGISTRY, &mut env_b, MathLevel::Disp)
            .expect_err("same-row duplicate tag/label must fail");
        assert_eq!(err.0, ErrorId::MULTIPLE_COMMAND);
    }
}

#[test]
fn claude_4912511893_incremental_edits_preserve_equations_not_whole_and_root_tags() {
    use crate::parse::notice::ErrorId;

    let options = RenderOptions {
        style: Style::Display,
        tags: equations::TagMode::All,
        ..RenderOptions::default()
    };
    let env = configure_binding_env_from_render_options(&options).unwrap();

    // 1. Multi-step incremental edits on `\begin{align}a\end{align} + a_0 + ... + a_69`
    //    must preserve `ErrorId::EQUATIONS_NOT_WHOLE` across Edit 1, Edit 2, and Edit 3:
    let mut tail = String::new();
    for i in 0..70 {
        tail.push_str(&format!(" + a_{{{i}}}"));
    }
    let mut text = format!(r"\begin{{align}}a\end{{align}}{tail}");
    let mut cache = ParseCache::new(1);
    let mut current = parse_full(
        &text,
        &TEX_ELEMENT_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert_eq!(
        current.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::EQUATIONS_NOT_WHOLE.0)
    );

    for &(needle, replacement) in &[
        ("a_{35}", "b_{35}"),
        ("a_{60}", "c_{60}"),
        ("b_{35}", "d_{35}"),
        ("a_{2}", "e_{2}"),
    ] {
        let pos = text.find(needle).expect("needle exists");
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
        assert_eq!(
            current.first_strict_error().map(|(n, _)| n.code),
            Some(ErrorId::EQUATIONS_NOT_WHOLE.0),
            "lost EQUATIONS_NOT_WHOLE after replacing {needle:?}"
        );
        assert_eq!(current.notices, cold.notices);
        assert_eq!(
            format!("{:?}", current.program),
            format!("{:?}", cold.program)
        );
    }

    // 2. Root-level `\tag{R}\label{rl}` (`HAS_ROOT_STATE`) across suffix edit, deletion, and re-insertion:
    let mut text2 = format!(r"x_0 \tag{{R}}\label{{rl}}{tail}");
    let mut cache2 = ParseCache::new(3);
    let mut cur2 = parse_full(
        &text2,
        &TEX_ELEMENT_REGISTRY,
        &env,
        &mut cache2,
        MathLevel::Disp,
    );
    assert!(cur2.first_strict_error().is_none());

    for &(needle, replacement) in &[
        ("a_{65}", "z_{65}"),
        (r"\tag{R}", ""),
        (r"\label{rl}", r"\tag{R2}\label{rl2}"),
        ("a_{68}", "w_{68}"),
    ] {
        let pos = text2.find(needle).expect("needle exists");
        let end = pos + needle.len();
        cur2 = edit_parsed_formula(
            &cur2,
            (pos as u32)..(end as u32),
            replacement,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cache2,
            MathLevel::Disp,
        );
        text2.replace_range(pos..end, replacement);

        let mut cold_cache = ParseCache::new(4);
        let cold = parse_full(
            &text2,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cold_cache,
            MathLevel::Disp,
        );
        assert_eq!(cur2.notices, cold.notices);
        assert_eq!(format!("{:?}", cur2.program), format!("{:?}", cold.program));
    }
}

#[test]
fn claude_4912511901_unclosed_construct_scanning_to_eof_revalidates_and_fuzz_parity() {
    let options = RenderOptions {
        style: Style::Display,
        packages: vec![
            "newcommand".to_owned(),
            "verb".to_owned(),
            "textmacros".to_owned(),
        ],
        ..RenderOptions::default()
    };
    let env = configure_binding_env_from_render_options(&options).unwrap();

    let mut tail = String::new();
    for i in 0..70 {
        tail.push_str(&format!(" + a_{{{i}}}"));
    }

    let assert_matches_cold = |cur: &crate::parse::ParsedFormula, txt: &str, step_desc: &str| {
        let mut cold_cache = ParseCache::new(99);
        let cold = parse_full(
            txt,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cold_cache,
            MathLevel::Disp,
        );
        assert_eq!(cur.rope.to_string(), txt, "{step_desc}");
        assert_eq!(cur.syntax_root.byte_len, txt.len() as u32, "{step_desc}");
        assert_eq!(cur.notices, cold.notices, "notices mismatch on {step_desc}");
        assert_eq!(
            cur.syntax_root.hash128, cold.syntax_root.hash128,
            "syntax_root hash128 mismatch on {step_desc}"
        );
        assert_eq!(
            format!("{:?}", cur.program),
            format!("{:?}", cold.program),
            "program mismatch on {step_desc}"
        );
    };

    // 1. `\root 4 \of x + a_0 + ... + a_69`: delete `\of`, edit suffix, then append ` \of y`:
    {
        let mut text = format!(r"\root 4 \of x{tail}");
        let mut cache = ParseCache::new(10);
        let mut cur = parse_full(
            &text,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(cur.first_strict_error().is_none());

        for &(step, needle_opt, replacement) in &[
            ("delete \\of", Some(r"\of "), ""),
            ("edit middle while unclosed", Some("a_{40}"), "b_{40}"),
            ("append closing \\of y at EOF", None, r" \of y"),
            ("edit prefix degree", Some("4"), "5"),
        ] {
            let (start, end) = match needle_opt {
                Some(n) => {
                    let p = text.find(n).unwrap();
                    (p, p + n.len())
                }
                None => (text.len(), text.len()),
            };
            cur = edit_parsed_formula(
                &cur,
                (start as u32)..(end as u32),
                replacement,
                &TEX_ELEMENT_REGISTRY,
                &env,
                &mut cache,
                MathLevel::Disp,
            );
            text.replace_range(start..end, replacement);
            assert_matches_cold(&cur, &text, step);
        }
        assert!(cur.first_strict_error().is_none());
    }

    // 2. Unclosed `[` & `\verb` at EOF followed by suffix completion (`\sqrt[`, `\mmlToken`, `\newenvironment`, `\verb`):
    for (init_prefix, suffix_close) in [
        (r"\sqrt[3", r"]{x}"),
        (r"\mmlToken{mi}[mathvariant=bold", r"]{x}"),
        (r"\newenvironment{mye}[1", r"]{(#1)}{}"),
        (r"\verb|abc", r"|"),
    ] {
        let mut text = format!("{tail} + {init_prefix}");
        let mut cache = ParseCache::new(11);
        let mut cur = parse_full(
            &text,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(
            cur.first_strict_error().is_some(),
            "expected unclosed error on {init_prefix}"
        );
        assert_matches_cold(&cur, &text, init_prefix);

        // Edit far-left prefix while suffix construct is unclosed at EOF:
        let p0 = text.find("a_{2}").unwrap();
        cur = edit_parsed_formula(
            &cur,
            (p0 as u32)..((p0 + 5) as u32),
            "z_{2}",
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cache,
            MathLevel::Disp,
        );
        text.replace_range(p0..p0 + 5, "z_{2}");
        assert_matches_cold(&cur, &text, "prefix edit while suffix unclosed");

        // Now close the construct at EOF:
        let eof = text.len() as u32;
        cur = edit_parsed_formula(
            &cur,
            eof..eof,
            suffix_close,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cache,
            MathLevel::Disp,
        );
        text.push_str(suffix_close);
        assert_matches_cold(&cur, &text, "close construct at EOF");
        assert!(
            cur.first_strict_error().is_none(),
            "expected clean recovery after closing {init_prefix} with {suffix_close}: {:?}",
            cur.notices
        );
    }

    // 3. Deterministic 50-step differential incremental fuzzing across barriers, braces, brackets, and inline math:
    let snippets: &[&str] = &[
        "x",
        "+ y_1",
        r"\frac{1}{2}",
        r"\sqrt[3]{z}",
        r"\sqrt[3",
        "]",
        "{w}",
        r"\root 3 ",
        r"\of u",
        r"\left( a + ",
        r"\right)",
        r"\text{hi $m+1$}",
        r"\text{unclosed $m}",
        "{",
        "}",
    ];
    let mut fuzz_text = format!("a_0{tail}");
    let mut fuzz_cache = ParseCache::new(12);
    let mut fuzz_cur = parse_full(
        &fuzz_text,
        &TEX_ELEMENT_REGISTRY,
        &env,
        &mut fuzz_cache,
        MathLevel::Disp,
    );
    let mut state: u64 = 0xC1A0_DE5E_ED49_1251;
    let mut next_u64 = || -> u64 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for step in 0..50 {
        // Pick valid UTF-8 char boundaries in `fuzz_text` (all snippets are pure ASCII):
        let len = fuzz_text.len();
        let a = (next_u64() as usize) % (len + 1);
        let span_max = 16.min(len.saturating_sub(a));
        let b = a + if span_max == 0 {
            0
        } else {
            (next_u64() as usize) % (span_max + 1)
        };
        let repl = snippets[(next_u64() as usize) % snippets.len()];
        fuzz_cur = edit_parsed_formula(
            &fuzz_cur,
            (a as u32)..(b as u32),
            repl,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut fuzz_cache,
            MathLevel::Disp,
        );
        fuzz_text.replace_range(a..b, repl);
        assert_matches_cold(&fuzz_cur, &fuzz_text, &format!("fuzz step {step}"));
    }
}

#[cfg(feature = "bundled-font")]
#[test]
fn claude_4912511911_ref_linear_scaling_fine_grained_cache_and_forward_label_macros() {
    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        packages: vec!["newcommand".to_owned()],
        ..RenderOptions::default()
    };

    // 1. Intra-formula forward `\ref{later}` to a later row whose `\tag` uses a user macro `\foo`:
    let fwd_formula =
        r"\def\foo{\alpha}\begin{align} \ref{later} \\ x \tag{$\foo$}\label{later} \end{align}";
    let main_snap = render_latex(fwd_formula, font, &options).expect("main forward ref");

    let mut env_batch = configure_binding_env_from_render_options(&options).unwrap();
    let env_for_full = env_batch.clone();
    let batch_prog = parse_strict_via_full(
        fwd_formula,
        &TEX_ELEMENT_REGISTRY,
        &mut env_batch,
        MathLevel::Disp,
    )
    .expect("batch forward ref");
    let batch_snap = lay_out_program_with_env(batch_prog, &env_batch, font, &options);

    let mut cache_fwd = ParseCache::new(50);
    let full_fwd = parse_full(
        fwd_formula,
        &TEX_ELEMENT_REGISTRY,
        &env_for_full,
        &mut cache_fwd,
        MathLevel::Disp,
    );
    assert!(full_fwd.first_strict_error().is_none());
    let full_snap = lay_out_program_with_env(
        full_fwd.program,
        &full_fwd.env_after_recovered,
        font,
        &options,
    );
    assert_eq!(batch_snap.bounds(), main_snap.bounds());
    assert_eq!(
        strip_all_tape_spans(batch_snap.encode_tape()),
        strip_all_tape_spans(main_snap.encode_tape())
    );
    assert_eq!(batch_snap, full_snap);

    // 2. Fine-grained `ParseCache` non-invalidation when an UNRELATED `\def\unused` changes,
    //    and proper invalidation when a REFERENCED `\def\used` changes:
    let mut base_env = configure_binding_env_from_render_options(&options).unwrap();
    let _ = parse_strict_via_full(
        r"\def\used{\beta}\def\unused{A} x \tag{$\used$}\label{target}",
        &TEX_ELEMENT_REGISTRY,
        &mut base_env,
        MathLevel::Disp,
    )
    .unwrap();

    let mut ref_doc = String::new();
    for i in 0..35 {
        ref_doc.push_str(&format!("a_{{{i}}} + "));
    }
    ref_doc.push_str(r"\ref{target}");
    for i in 35..70 {
        ref_doc.push_str(&format!(" + a_{{{i}}}"));
    }

    let find_ref_arc = |root: &Arc<SemanticNode>| -> Arc<SemanticNode> {
        if let SemanticKind::Row { items, .. } = &root.kind {
            for it in items.iter() {
                if matches!(it.node.kind, SemanticKind::Ref { .. }) {
                    return Arc::clone(&it.node);
                }
            }
        }
        panic!("missing SemanticKind::Ref in root Row");
    };

    let mut cache = ParseCache::new(51);
    let p1 = parse_full(
        &ref_doc,
        &TEX_ELEMENT_REGISTRY,
        &base_env,
        &mut cache,
        MathLevel::Disp,
    );
    let ref_node_1 = find_ref_arc(&p1.program.root);

    // First incremental rewalk (`p1 -> p2`) memoizes the `\ref{target}` leaf chunk with its
    // fine-grained `CompactReadSet` (`LABEL:target` + `CONTROL_SEQ:used`, excluding `unused`):
    let mut env_unused_1 = base_env.clone();
    let _ = parse_strict_via_full(
        r"\def\unused{BBB}",
        &TEX_ELEMENT_REGISTRY,
        &mut env_unused_1,
        MathLevel::Disp,
    )
    .unwrap();
    let mut ref_doc_2 = ref_doc.clone();
    let pos0 = ref_doc_2.find("a_{0}").unwrap();
    let p2 = edit_parsed_formula(
        &p1,
        (pos0 as u32)..((pos0 + 5) as u32),
        "b_{0}",
        &TEX_ELEMENT_REGISTRY,
        &env_unused_1,
        &mut cache,
        MathLevel::Disp,
    );
    ref_doc_2.replace_range(pos0..pos0 + 5, "b_{0}");
    let ref_node_2 = find_ref_arc(&p2.program.root);
    assert_eq!(ref_node_1, ref_node_2);

    // Mutate `\unused` AGAIN (`BBB -> CCC`) and edit far-left `a_{1} -> b_{1}`:
    // `\ref{target}` MUST hit `ParseCache` (`Arc::ptr_eq`) because `unused` is not in its `CompactReadSet`!
    let mut env_unused_2 = env_unused_1.clone();
    let _ = parse_strict_via_full(
        r"\def\unused{CCC}",
        &TEX_ELEMENT_REGISTRY,
        &mut env_unused_2,
        MathLevel::Disp,
    )
    .unwrap();
    let pos1 = ref_doc_2.find("a_{1}").unwrap();
    let p2b = edit_parsed_formula(
        &p2,
        (pos1 as u32)..((pos1 + 5) as u32),
        "b_{1}",
        &TEX_ELEMENT_REGISTRY,
        &env_unused_2,
        &mut cache,
        MathLevel::Disp,
    );
    ref_doc_2.replace_range(pos1..pos1 + 5, "b_{1}");
    let ref_node_2b = find_ref_arc(&p2b.program.root);
    assert!(
        Arc::ptr_eq(&ref_node_2, &ref_node_2b),
        "changing unrelated \\unused macro must NOT invalidate cached \\ref{{target}} node"
    );

    // Now mutate `\used` upstream where `target` is labeled (`$\used$`): `LabelBinding`'s
    // `witness_hash128` incorporates `captured_bindings`, so `\ref{target}` MUST rebuild!
    let mut env_used_changed = configure_binding_env_from_render_options(&options).unwrap();
    let _ = parse_strict_via_full(
        r"\def\used{\gamma}\def\unused{CCC} x \tag{$\used$}\label{target}",
        &TEX_ELEMENT_REGISTRY,
        &mut env_used_changed,
        MathLevel::Disp,
    )
    .unwrap();
    let pos2 = ref_doc_2.find("a_{2}").unwrap();
    let p3 = edit_parsed_formula(
        &p2b,
        (pos2 as u32)..((pos2 + 5) as u32),
        "c_{2}",
        &TEX_ELEMENT_REGISTRY,
        &env_used_changed,
        &mut cache,
        MathLevel::Disp,
    );
    let ref_node_3 = find_ref_arc(&p3.program.root);
    assert!(
        !Arc::ptr_eq(&ref_node_2b, &ref_node_3),
        "changing referenced \\used macro at target's label site MUST invalidate and rebuild \\ref{{target}}"
    );

    // 3. Linear scaling check: `N = 1,500` `\def`s + `1,500` `\ref{plain}`s completes cleanly in `O(N)`:
    let mut scale_env = configure_binding_env_from_render_options(&options).unwrap();
    let _ = parse_strict_via_full(
        r"x \tag{42}\label{plain}",
        &TEX_ELEMENT_REGISTRY,
        &mut scale_env,
        MathLevel::Disp,
    )
    .unwrap();
    let mut large_src = String::with_capacity(64 * 1024);
    for i in 0..1_500 {
        large_src.push_str(&format!(r"\def\m{i}{{x}}\ref{{plain}}+"));
    }
    large_src.push('0');

    let mut env_b = scale_env.clone();
    assert!(
        parse_strict_via_full(
            &large_src,
            &TEX_ELEMENT_REGISTRY,
            &mut env_b,
            MathLevel::Disp
        )
        .is_ok(),
        "1,500 defs + 1,500 refs must parse in linear time in Sink::Batch"
    );
    let mut scale_cache = ParseCache::new(52);
    let large_full = parse_full(
        &large_src,
        &TEX_ELEMENT_REGISTRY,
        &scale_env,
        &mut scale_cache,
        MathLevel::Disp,
    );
    assert!(large_full.first_strict_error().is_none());
}

#[cfg(feature = "bundled-font")]
#[test]
fn claude_4912511921_streaming_text_inline_math_and_array_templates_zero_macro_charge() {
    let font = &crate::bundled_font();

    // 1. `400 × \mbox{a $b$ c}` BOTH without `textmacros` (`base` only) and with `textmacros`:
    let mut four_hundred_mboxes = String::with_capacity(10_000);
    for i in 0..400 {
        if i > 0 {
            four_hundred_mboxes.push('+');
        }
        four_hundred_mboxes.push_str(r"\mbox{a $b$ c}");
    }
    for pkgs in [Vec::<String>::new(), vec!["textmacros".to_owned()]] {
        let opts = RenderOptions {
            style: Style::Display,
            packages: pkgs.clone(),
            ..RenderOptions::default()
        };
        let mut env_b = configure_binding_env_from_render_options(&opts).unwrap();
        let env_f = env_b.clone();
        assert!(
            parse_strict_via_full(
                &four_hundred_mboxes,
                &TEX_ELEMENT_REGISTRY,
                &mut env_b,
                MathLevel::Disp,
            )
            .is_ok(),
            "400 mboxes with inline math must not trip maxMacros (pkgs={pkgs:?})"
        );
        let mut cache = ParseCache::new(60);
        let full = parse_full(
            &four_hundred_mboxes,
            &TEX_ELEMENT_REGISTRY,
            &env_f,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(
            full.first_strict_error().is_none(),
            "Sink::Full failed on 400 mboxes (pkgs={pkgs:?}): {:?}",
            full.notices
        );
    }

    // 2. `1,200` `$a$` segments inside `\text{...}` + `\text{$x$$y$}` adjacent inline math:
    let opts_tm = RenderOptions {
        style: Style::Display,
        packages: vec!["textmacros".to_owned()],
        ..RenderOptions::default()
    };
    let mut many_dollars = String::from(r"\text{");
    for _ in 0..1_200 {
        many_dollars.push_str("$a$ ");
    }
    many_dollars.push('}');
    let mut env_tm = configure_binding_env_from_render_options(&opts_tm).unwrap();
    assert!(
        parse_strict_via_full(
            &many_dollars,
            &TEX_ELEMENT_REGISTRY,
            &mut env_tm,
            MathLevel::Disp
        )
        .is_ok(),
        "1,200 inline $a$ segments in \\text must stream without charging maxMacros"
    );

    let adj_formula = r"\text{$x$$y$ and \(u\)\(v\)}";
    let main_adj = render_latex(adj_formula, font, &opts_tm).expect("main adjacent $x$$y$");
    let mut env_adj = configure_binding_env_from_render_options(&opts_tm).unwrap();
    let prog_adj = parse_strict_via_full(
        adj_formula,
        &TEX_ELEMENT_REGISTRY,
        &mut env_adj,
        MathLevel::Disp,
    )
    .expect("batch adjacent $x$$y$");
    let snap_adj = lay_out_program_with_env(prog_adj, &env_adj, font, &opts_tm);
    assert_eq!(snap_adj.bounds(), main_adj.bounds());
    assert_eq!(
        strip_all_tape_spans(snap_adj.encode_tape()),
        strip_all_tape_spans(main_adj.encode_tape())
    );

    // 3. `1,200`-row `\begin{array}{>{x}c<{y}}` does NOT consume `maxMacros = 1000`:
    let mut big_array = String::from(r"\begin{array}{>{x}c<{y}}");
    for i in 0..1_200 {
        if i > 0 {
            big_array.push_str(r"\\");
        }
        big_array.push('a');
    }
    big_array.push_str(r"\end{array}");
    let mut env_arr = configure_binding_env_from_render_options(&opts_tm).unwrap();
    assert!(
        parse_strict_via_full(
            &big_array,
            &TEX_ELEMENT_REGISTRY,
            &mut env_arr,
            MathLevel::Disp
        )
        .is_ok(),
        "1,200-row array template must use continuation/isolated splices without hitting maxMacros"
    );
}

#[test]
fn claude_4912511934_optional_bracket_delimited_before_interior_evaluation() {
    use crate::parse::notice::ErrorId;

    let opts = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    let env_base = configure_binding_env_from_render_options(&opts).unwrap();

    for (formula, expected_id, expected_substr) in [
        (
            r"\sqrt[\undefined",
            ErrorId::MISSING_CLOSE_BRACKET,
            "Could not find closing ']' for argument to \\sqrt",
        ),
        (
            r"\sqrt[a{x} + \undefined",
            ErrorId::MISSING_CLOSE_BRACKET,
            "Could not find closing ']' for argument to \\sqrt",
        ),
        (
            r"\xrightarrow[a{x} \undefined",
            ErrorId::MISSING_CLOSE_BRACKET,
            "Could not find closing ']' for argument to \\xrightarrow",
        ),
        (
            r"\sqrt[\undefined}",
            ErrorId::EXTRA_CLOSE_LOOKING,
            "Extra close brace while looking for ']'",
        ),
        (
            r"\sqrt[\undefined]{x}",
            ErrorId::UNDEFINED_CONTROL_SEQ,
            "Undefined control sequence \\undefined",
        ),
    ] {
        // Verify parity against `main` (`RenderEngine`):
        let mut eng = RenderEngine::from_render_options(&opts).unwrap();
        let main_err = eng
            .compile_strict(formula, true)
            .expect_err("main must reject malformed bracket/undefined cs");
        assert!(
            main_err.message.contains(expected_substr),
            "unexpected main error on {formula}: {:?}",
            main_err.message
        );

        let mut env_b = env_base.clone();
        let (batch_id, batch_msg, _) =
            parse_strict_via_full(formula, &TEX_ELEMENT_REGISTRY, &mut env_b, MathLevel::Disp)
                .expect_err("Sink::Batch must reject");
        assert_eq!(batch_id, expected_id, "wrong ErrorId on {formula}");
        assert_eq!(batch_msg, main_err.message, "message mismatch on {formula}");

        let mut cache = ParseCache::new(70);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env_base,
            &mut cache,
            MathLevel::Disp,
        );
        let (first_notice, _) = full
            .first_strict_error()
            .expect("Sink::Full must record strict error");
        assert_eq!(
            first_notice.code, expected_id.0,
            "Sink::Full ErrorId mismatch on {formula}"
        );
        assert_eq!(
            first_notice.reason, main_err.message,
            "Sink::Full message mismatch on {formula}"
        );
    }
}

#[test]
fn codex_4915096246_claude_4915280880_utf8_dimension_boundaries_and_multibyte_fuzz() {
    use crate::parse::notice::ErrorId;

    let opts = RenderOptions::default();
    let env_base = configure_binding_env_from_render_options(&opts).unwrap();

    // 1. Exact reproducers from Codex `#4915096246` and Claude `#4915280880`:
    for bad in [
        r"\hspace{12€}",
        r"\hspace{123€}",
        r"\hspace{1234€}",
        r"\hspace{2 true €}",
        r"\kern{123€}",
        r"\kern 123€",
        r"\Rule{123€}{1pt}{1pt}",
        r"\Rule{1pt}{123€}{1pt}",
        r"\Rule{1pt}{1pt}{123€}",
        r"\rule[123€]{1pt}{1pt}",
        r"\parbox{123中}{abc}",
        r"\raise 123𝛼{x}",
    ] {
        let mut eng = RenderEngine::from_render_options(&opts).unwrap();
        let main_err = eng
            .compile_strict(bad, true)
            .expect_err("main must reject malformed UTF-8 dimension");

        let mut env_b = env_base.clone();
        let (batch_id, batch_msg, _) =
            parse_strict_via_full(bad, &TEX_ELEMENT_REGISTRY, &mut env_b, MathLevel::Disp)
                .expect_err("Sink::Batch must report diagnostic without panicking");
        assert_eq!(batch_id, ErrorId::MISSING_DIM_OR_UNITS, "formula={bad}");
        assert_eq!(batch_msg, main_err.message, "formula={bad}");

        let mut cache = ParseCache::new(81);
        let full = parse_full(
            bad,
            &TEX_ELEMENT_REGISTRY,
            &env_base,
            &mut cache,
            MathLevel::Disp,
        );
        let (notice, _) = full
            .first_strict_error()
            .expect("Sink::Full must record dimension notice");
        assert_eq!(notice.code, ErrorId::MISSING_DIM_OR_UNITS.0);
    }

    // Valid `true` dimension units continue to parse identically:
    for ok_dim in [r"\hspace{2 true pt}", r"\kern 1.5true em"] {
        let mut env_b = env_base.clone();
        assert!(
            parse_strict_via_full(ok_dim, &TEX_ELEMENT_REGISTRY, &mut env_b, MathLevel::Disp)
                .is_ok()
        );
    }

    // 2. Randomized multi-byte UTF-8 fuzzing (`€`, `中`, `𝛼`, `é`, combining accents) across
    //    `parse_strict_via_full`, `parse_full`, and `edit_parsed_formula` (`0` panics, `0` span violations):
    const FRAGS: &[&str] = &[
        "€",
        "中",
        "𝛼",
        "é",
        "\u{0301}",
        "123€",
        "1234中",
        r"\hspace{",
        r"\kern{",
        r"\Rule{",
        r"\text{",
        r"\mbox{",
        r"\mmlToken{mo}[lspace=123€]{",
        r"\unicode{",
        r"\U{",
        r"\char`",
        r"\verb|€中|",
        r"\color{123€}",
        r"\begin{array}{c€}",
        r"\end{array}",
        "$",
        r"\(",
        r"\)",
        "{",
        "}",
        "[",
        "]",
        " ",
    ];
    let mut state = 0xD1CE_BEEF_CAFE_4915u64;
    let mut next_u64 = || -> u64 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };

    let mut cache = ParseCache::new(82);
    for _ in 0..2_000 {
        let n_parts = (next_u64() as usize % 10) + 1;
        let mut s = String::new();
        for _ in 0..n_parts {
            s.push_str(FRAGS[next_u64() as usize % FRAGS.len()]);
        }
        let mut env_b = env_base.clone();
        let batch_res =
            parse_strict_via_full(&s, &TEX_ELEMENT_REGISTRY, &mut env_b, MathLevel::Disp);
        let full = parse_full(
            &s,
            &TEX_ELEMENT_REGISTRY,
            &env_base,
            &mut cache,
            MathLevel::Disp,
        );
        check_node_spans(&full.program.root, s.len() as u32)
            .unwrap_or_else(|e| panic!("span violation on {s:?}: {e}"));
        assert_eq!(
            batch_res.is_ok(),
            full.first_strict_error().is_none(),
            "s={s:?}"
        );

        // Exercise a UTF-8 boundary-respecting incremental edit on `full`:
        let char_boundaries: Vec<usize> = s
            .char_indices()
            .map(|(idx, _)| idx)
            .chain(std::iter::once(s.len()))
            .collect();
        let a = char_boundaries[next_u64() as usize % char_boundaries.len()];
        let b = char_boundaries[next_u64() as usize % char_boundaries.len()];
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let ins = FRAGS[next_u64() as usize % FRAGS.len()];
        let edited = edit_parsed_formula(
            &full,
            (lo as u32)..(hi as u32),
            ins,
            &TEX_ELEMENT_REGISTRY,
            &env_base,
            &mut cache,
            MathLevel::Disp,
        );
        let mut s2 = s.clone();
        s2.replace_range(lo..hi, ins);
        check_node_spans(&edited.program.root, s2.len() as u32)
            .unwrap_or_else(|e| panic!("edited span violation on {s2:?}: {e}"));
    }
}

#[cfg(feature = "bundled-font")]
#[test]
fn codex_4915096262_claude_4915281240_forward_ref_patching_traverses_all_semantic_containers() {
    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        packages: vec![
            "base".into(),
            "ams".into(),
            "newcommand".into(),
            "color".into(),
            "cancel".into(),
            "enclose".into(),
            "centernot".into(),
        ],
        ..RenderOptions::default()
    };

    for container in [
        r"\def\foo{\alpha}\hat{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\overline{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\overbrace{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\overset{\ref{eq}}{x}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\xrightarrow[\ref{eq}]{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\hphantom{\ref{eq}} + \smash{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\rlap{\ref{eq}} + \raise 1pt{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\vbox{\hbox{$\ref{eq}$}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\mathbin{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\cancel{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\enclose{box}{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\mathchoice{\ref{eq}}{\ref{eq}}{\ref{eq}}{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\centernot{\ref{eq}}\tag{$\foo$}\label{eq}",
        r"\def\foo{\alpha}\begin{array}{@{\ref{eq}}c} x \end{array}\tag{$\foo$}\label{eq}",
    ] {
        let mut eng = RenderEngine::from_render_options(&options).unwrap();
        let main_lowered = eng.compile_strict(container, true).expect(container);
        let main_snap = equations::display(&main_lowered, font, &options, &options.labels).0;

        let env_in = configure_binding_env_from_render_options(&options).unwrap();
        let mut batch_env = env_in.clone();
        let batch_prog = parse_strict_via_full(
            container,
            &TEX_ELEMENT_REGISTRY,
            &mut batch_env,
            MathLevel::Disp,
        )
        .expect(container);
        let batch_snap = lay_out_program_with_env(batch_prog, &batch_env, font, &options);

        let mut cache = ParseCache::new(83);
        let full = parse_full(
            container,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(full.first_strict_error().is_none(), "container={container}");
        let full_snap =
            lay_out_program_with_env(full.program, &full.env_after_recovered, font, &options);

        assert_eq!(
            batch_snap.bounds(),
            main_snap.bounds(),
            "container={container}"
        );
        assert_eq!(
            strip_all_tape_spans(batch_snap.encode_tape()),
            strip_all_tape_spans(main_snap.encode_tape()),
            "container={container}"
        );
        assert_eq!(batch_snap, full_snap, "container={container}");
    }
}

#[cfg(feature = "bundled-font")]
#[test]
fn claude_4915252082_base_text_without_textmacros_linear_streaming_and_real_inline_math_spans() {
    let font = &crate::bundled_font();
    // Explicitly omit `textmacros` via `OptionList` (`RenderOptions.packages` appends onto defaults)
    // so `PKG_TEXTMACROS` / `PKG_TEXT_BASE` are genuinely inactive!
    let base_only_opt_list = crate::options::options! {
        "packages" => OptValue::from(vec![
            OptValue::from("base"),
            OptValue::from("ams"),
            OptValue::from("newcommand"),
            OptValue::from("verb"),
        ])
    };
    let base_only_opts = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    let env_base = configure_binding_env_from_options(&base_only_opt_list).unwrap();
    assert!(!env_base.active_pkgs().contains(PKG_TEXTMACROS));
    assert!(!env_base.active_pkgs().contains(PKG_TEXT_BASE));

    // 1. Real non-zero source spans & symbol table entries for `$...$`, `\(...\)`, and `\ref{...}`
    //    inside base `\text{...}` without `textmacros`:
    let src = r"\text{a $x^2$ and \(z_1\) see \ref{eq}}\tag{7}\label{eq}";
    let mut cache = ParseCache::new(84);
    let full = parse_full(
        src,
        &TEX_ELEMENT_REGISTRY,
        &env_base,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(full.first_strict_error().is_none(), "{:?}", full.notices);
    check_node_spans(&full.program.root, src.len() as u32).unwrap();

    // `\ref{eq}` inside base `\text{...}` must record a real `SymbolTable` reference with non-zero span:
    assert!(
        full.symbols
            .refs
            .iter()
            .any(|r| r.span.start > 0 && r.span.len > 0),
        "expected non-zero SymbolTable ref span inside base \\text, got {:?}",
        full.symbols.refs
    );

    // Every `Scripts` node (`x^2` and `z_1`) inside base `\text{...}` must have real non-zero `src_len`:
    fn count_nonzero_script_spans(node: &SemanticNode) -> usize {
        match &node.kind {
            SemanticKind::Scripts { .. } => usize::from(node.src_len > 0),
            SemanticKind::Row { items, .. } => items
                .iter()
                .map(|it| {
                    usize::from(
                        matches!(it.node.kind, SemanticKind::Scripts { .. })
                            && it.rel_src_start > 0
                            && it.src_len > 0,
                    )
                    .max(count_nonzero_script_spans(&it.node))
                })
                .sum(),
            _ => 0,
        }
    }
    assert_eq!(
        count_nonzero_script_spans(&full.program.root),
        2,
        "both $x^2$ and \\(z_1\\) inside base \\text must carry real non-zero spans"
    );

    // Layout parity against `main` (`RenderEngine`):
    let mut eng = RenderEngine::from_option_list(&base_only_opt_list).unwrap();
    let main_lowered = eng.compile_strict(src, true).unwrap();
    let main_snap =
        equations::display(&main_lowered, font, &base_only_opts, &base_only_opts.labels).0;
    let mut env_b = env_base.clone();
    let batch_prog =
        parse_strict_via_full(src, &TEX_ELEMENT_REGISTRY, &mut env_b, MathLevel::Disp).unwrap();
    let batch_snap = lay_out_program_with_env(batch_prog, &env_b, font, &base_only_opts);
    let full_snap = lay_out_program_with_env(
        full.program,
        &full.env_after_recovered,
        font,
        &base_only_opts,
    );
    assert_eq!(
        strip_all_tape_spans(batch_snap.encode_tape()),
        strip_all_tape_spans(main_snap.encode_tape())
    );
    assert_eq!(batch_snap, full_snap);

    // 2. Linear `O(N)` scaling on Claude `#4915252082`'s 3 backslash-heavy base-text benchmarks
    //    (`N = 2,000` and `N = 8,000` complete cleanly with `0` quadratic blowup):
    for make_case in [
        |n: usize| format!(r"\text{{{}}}", r"\a ".repeat(n)),
        |n: usize| format!(r"\text{{{}}}", r"\$".repeat(n)),
        |n: usize| format!(r"\mbox{{{}}}", r"x\, ".repeat(n)),
    ] {
        let s_2k = make_case(2_000);
        let s_8k = make_case(8_000);
        let mut e1 = env_base.clone();
        assert!(
            parse_strict_via_full(&s_2k, &TEX_ELEMENT_REGISTRY, &mut e1, MathLevel::Disp).is_ok()
        );
        let mut e2 = env_base.clone();
        assert!(
            parse_strict_via_full(&s_8k, &TEX_ELEMENT_REGISTRY, &mut e2, MathLevel::Disp).is_ok()
        );
    }
}

#[cfg(feature = "bundled-font")]
#[test]
fn claude_4915252103_inline_math_and_isolated_splice_buffer_budget_matches_mathjax() {
    use crate::parse::notice::ErrorId;

    let font = &crate::bundled_font();
    let tail_6k = "a".repeat(6_000);
    let refs_2k = r"\ref{e}".repeat(2_000);

    for with_textmacros in [true, false] {
        let mut pkg_vals = vec![
            OptValue::from("base"),
            OptValue::from("ams"),
            OptValue::from("newcommand"),
        ];
        if with_textmacros {
            pkg_vals.push(OptValue::from("textmacros"));
        }
        let opt_list = crate::options::options! {
            "packages" => OptValue::from(pkg_vals)
        };
        let opts = RenderOptions {
            style: Style::Display,
            ..RenderOptions::default()
        };
        let env_in = configure_binding_env_from_options(&opt_list).unwrap();
        assert_eq!(
            env_in.active_pkgs().contains(PKG_TEXTMACROS),
            with_textmacros
        );

        // 1. Sub-parser constructs (`\text{$\f$}`, `\text{\(\f\)}`, `\tag{$\f$}`) followed by
        //    6,000 outer bytes MUST succeed, matching MathJax 4.1.3 & `main`:
        for ok_src in [
            format!(r"\def\f{{z}}\text{{$\f$}}{tail_6k}"),
            format!(r"\def\f{{z}}\text{{\(\f\)}}{tail_6k}"),
            format!(r"\def\f{{z}}a\tag{{$\f$}}{tail_6k}"),
            format!(r"\def\f{{z}}\begin{{align}}a\tag{{$\f$}}\label{{e}}\\ {refs_2k}\end{{align}}"),
        ] {
            let mut eng = RenderEngine::from_option_list(&opt_list).unwrap();
            let main_lowered = eng
                .compile_strict(&ok_src, true)
                .expect("main accepts bounded sub-parser macro expansion");
            let main_snap = equations::display(&main_lowered, font, &opts, &opts.labels).0;

            let mut env_b = env_in.clone();
            let batch_prog =
                parse_strict_via_full(&ok_src, &TEX_ELEMENT_REGISTRY, &mut env_b, MathLevel::Disp)
                    .expect("Sink::Batch must accept bounded sub-parser macro expansion");
            let batch_snap = lay_out_program_with_env(batch_prog, &env_b, font, &opts);
            assert_eq!(batch_snap.bounds(), main_snap.bounds());

            let mut cache = ParseCache::new(85);
            let full = parse_full(
                &ok_src,
                &TEX_ELEMENT_REGISTRY,
                &env_in,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(
                full.first_strict_error().is_none(),
                "Sink::Full unexpected error (textmacros={with_textmacros}): {:?}",
                full.notices
            );

            // Incremental edit at the 6,000-byte tail must ALSO succeed and reuse left chunks!
            let edit_range = if let Some(idx) = ok_src.rfind(r"\end{align}") {
                (idx as u32)..(idx as u32)
            } else {
                let p = (ok_src.len() - 1) as u32;
                p..(p + 1)
            };
            let edited = edit_parsed_formula(
                &full,
                edit_range,
                "b",
                &TEX_ELEMENT_REGISTRY,
                &env_in,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(
                edited.first_strict_error().is_none(),
                "incremental edit unexpected buffer error: {:?}",
                edited.notices
            );
        }

        // 2. Outer math-mode macro expansions followed by 6,000 bytes, OR genuine >5,120-byte
        //    expansions INSIDE `\text{$\big$}` / `\tag{$\big$}`, MUST still reject with `BUFFER_EXCEEDED`!
        let big_5200 = "z".repeat(5_200);
        for bad_src in [
            format!(r"\def\f{{z}}\f {tail_6k}"),
            format!(r"\def\f{{z}}{{\f}}{tail_6k}"),
            format!(r"\def\big{{{big_5200}}}\text{{$\big$}}"),
            format!(r"\def\big{{{big_5200}}}a\tag{{$\big$}}"),
        ] {
            let mut env_b = env_in.clone();
            let (err_id, _, _) =
                parse_strict_via_full(&bad_src, &TEX_ELEMENT_REGISTRY, &mut env_b, MathLevel::Disp)
                    .expect_err("must reject genuine buffer overflow");
            assert_eq!(err_id, ErrorId::BUFFER_EXCEEDED);

            let mut cache = ParseCache::new(86);
            let full = parse_full(
                &bad_src,
                &TEX_ELEMENT_REGISTRY,
                &env_in,
                &mut cache,
                MathLevel::Disp,
            );
            assert_eq!(
                full.first_strict_error().map(|(n, _)| n.code),
                Some(ErrorId::BUFFER_EXCEEDED.0)
            );
        }
    }
}

#[cfg(feature = "bundled-font")]
#[test]
fn codex_4921313414_parameterized_macro_color_and_env_dependencies_in_ref_snapshots() {
    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        packages: vec![
            "base".into(),
            "ams".into(),
            "newcommand".into(),
            "begingroup".into(),
            "color".into(),
            "tagformat".into(),
            "mathtools".into(),
        ],
        ..RenderOptions::default()
    };
    let env_in = configure_binding_env_from_render_options(&options).unwrap();

    for formula in [
        // 1. Codex #4921313414 exact backward `\ref`:
        r"\definecolor{mine}{rgb}{1,0,0}\def\paint#1{\color{#1}x}\tag{$\paint{mine}$}\label{eq}\ref{eq}",
        // 2. Forward `\ref` where color & macro are in scope at both `\ref` and `\label`:
        r"\definecolor{mine}{rgb}{1,0,0}\def\paint#1{\color{#1}x}\ref{eq}\tag{$\paint{mine}$}\label{eq}",
        // 3. Optional parameter default & explicit override:
        r"\definecolor{mine}{rgb}{0.8,0.1,0.2}\newcommand{\paint}[2][mine]{\textcolor{#1}{#2}}\tag{$\paint{x}$}\label{eq}\ref{eq}",
        r"\definecolor{mine}{rgb}{0.8,0.1,0.2}\newcommand{\paint}[2][red]{\textcolor{#1}{#2}}\tag{$\paint[mine]{x}$}\label{eq}\ref{eq}",
        // 4. Delimited `\def` passing two custom colors to `\fcolorbox`:
        r"\definecolor{c1}{rgb}{1,0,0}\definecolor{c2}{rgb}{0,1,0}\def\paint[#1->#2]{\fcolorbox{#1}{#2}{x}}\tag{$\paint[c1->c2]$}\label{eq}\ref{eq}",
        // 5. Parameterized user environment name + transitive custom color:
        r"\definecolor{mine}{rgb}{0,0.4,0.9}\newenvironment{colored}{\color{mine}[}{]}\def\wrap#1{\begin{#1}x\end{#1}}\tag{$\wrap{colored}$}\label{eq}\ref{eq}",
        // 6. Two-level nested `#1 -> #1` forwarding:
        r"\definecolor{mine}{rgb}{0.7,0,0.7}\def\applycol#1{\color{#1}}\def\paint#1{\applycol{#1}x}\tag{$\paint{mine}$}\label{eq}\ref{eq}",
        // 7. Custom `\newtagform` format macro with custom color on backward & forward `\eqref`:
        r"\definecolor{mine}{rgb}{0.9,0.3,0}\def\fmt#1{\textcolor{mine}{#1}}\newtagform{c}[\fmt]{(}{)}\usetagform{c}a\tag{7}\label{eq}\eqref{eq}",
        r"\definecolor{mine}{rgb}{0.9,0.3,0}\def\fmt#1{\textcolor{mine}{#1}}\newtagform{c}[\fmt]{(}{)}\usetagform{c}\eqref{eq}\tag{7}\label{eq}",
        // 8. Claude #4921447940 `\let\c=\color` frozen primitive alias + parameterized `\begin{#1}` + self-referential tag recursion guard:
        r"\definecolor{mine}{rgb}{1,0,0}\let\c=\color\def\paint{\c{mine}x}\tag{$\paint$}\label{eq}\ref{eq}",
        r"\newenvironment{E}{[}{]}\def\w#1{\begin{#1}x\end{#1}}\tag{$\w{E}$}\label{eq}\ref{eq}",
        r"a\tag{\ref{self}}\label{self} + \ref{self}",
    ] {
        let mut eng = RenderEngine::from_render_options(&options).unwrap();
        let main_lowered = eng.compile_strict(formula, true).expect(formula);
        let main_snap = equations::display(&main_lowered, font, &options, &options.labels).0;

        let mut batch_env = env_in.clone();
        let batch_prog = parse_strict_via_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &mut batch_env,
            MathLevel::Disp,
        )
        .expect(formula);
        let batch_snap = lay_out_program_with_env(batch_prog, &batch_env, font, &options);

        let mut cache = ParseCache::new(87);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(full.first_strict_error().is_none(), "formula={formula}");
        let full_snap =
            lay_out_program_with_env(full.program, &full.env_after_recovered, font, &options);

        assert_eq!(
            strip_all_tape_spans(batch_snap.encode_tape()),
            strip_all_tape_spans(main_snap.encode_tape()),
            "tape mismatch (including RGBA paint) on formula={formula}"
        );
        assert_eq!(batch_snap, full_snap, "formula={formula}");
    }

    // Also verify Phase-2 `\edef` + `\noexpand` color-name synthesis inside `\tag` -> `\ref`:
    {
        let edef_src = r"\definecolor{mine}{rgb}{0.7,0,0.7}\def\mycol{mine}\edef\usecol{\noexpand\color{\mycol}}\tag{$\usecol x$}\label{eq}\ref{eq}";
        let equiv_src =
            r"\definecolor{mine}{rgb}{0.7,0,0.7}\tag{$\color{mine}x$}\label{eq}\ref{eq}";
        let mut e1 = env_in.clone();
        let p1 = parse_strict_via_full(edef_src, &TEX_ELEMENT_REGISTRY, &mut e1, MathLevel::Disp)
            .unwrap();
        let s1 = lay_out_program_with_env(p1, &e1, font, &options);
        let mut c1 = ParseCache::new(90);
        let f1 = parse_full(
            edef_src,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut c1,
            MathLevel::Disp,
        );
        assert!(f1.first_strict_error().is_none());
        let s1_full = lay_out_program_with_env(f1.program, &f1.env_after_recovered, font, &options);
        assert_eq!(s1, s1_full);

        let mut e2 = env_in.clone();
        let p2 = parse_strict_via_full(equiv_src, &TEX_ELEMENT_REGISTRY, &mut e2, MathLevel::Disp)
            .unwrap();
        let s2 = lay_out_program_with_env(p2, &e2, font, &options);
        assert_eq!(s1.bounds(), s2.bounds());
        let t1 = strip_all_tape_spans(s1.encode_tape());
        let t2 = strip_all_tape_spans(s2.encode_tape());
        // Compare the entire 4-item rendered glyph + RGBA paint command stream (bytes 0..276,
        // before the raw tag-source annotation trailer `($\usecol x$)` vs `($\color{mine}x$)`):
        assert_eq!(&t1[..276], &t2[..276]);
    }

    // 9. Claude #4921447940 `Sink::Full` fallback diagnostic: when an external `hostLabels` tag or
    //    a custom `\newtagform` format macro fails lowering at `\ref`/`\eqref` time and falls back
    //    to literal tag text, `Sink::Full` remains strict-error-free AND surfaces a `Warn` notice!
    {
        let mut host_opts = options.clone();
        host_opts
            .labels
            .insert("ext".to_owned(), r"$\foo$".to_owned());
        let host_env = configure_binding_env_from_render_options(&host_opts).unwrap();
        for (src, env_for_case) in [
            (r"\def\foo{x}\let\foo=\undefined\ref{ext}", &host_env),
            (
                r"\def\badfmt#1{$\undefined$#1}\newtagform{f}[\badfmt]{(}{)}\usetagform{f}a\tag{1}\label{eq}\eqref{eq}",
                &env_in,
            ),
        ] {
            let mut cache = ParseCache::new(89);
            let full = parse_full(
                src,
                &TEX_ELEMENT_REGISTRY,
                env_for_case,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(
                full.first_strict_error().is_none(),
                "literal tag fallback must remain non-fatal in strict parity on {src}"
            );
            assert!(
                full.notices
                    .iter()
                    .any(|n| n.level == crate::parse::notice::NoticeLevel::Warn),
                "expected Sink::Full Warn diagnostic on {src}, got {:?}",
                full.notices
            );
        }
    }

    // 10. Incremental `ParseCache` precision across multi-leaf `TextRope` chunks:
    //     - First incremental rewalk (`f0 -> f1`) populates `ParseCache` for the `{\ref{eq}}` leaf;
    //     - Editing an UNUSED color (`f1 -> f2`) keeps `{\ref{eq}}` cached (`Arc::ptr_eq`);
    //     - Editing the USED color `mine` (`f2 -> f3`) invalidates `{\ref{eq}}` and updates rendered ink!
    let padding: String = (0..35).map(|i| format!(" + a_{{{i}}}")).collect();
    let base_src = format!(
        r"\definecolor{{unused}}{{rgb}}{{0,1,0}}\definecolor{{mine}}{{rgb}}{{1,0,0}}\def\paint#1{{\color{{#1}}x}}a\tag{{$\paint{{mine}}$}}\label{{eq}}{padding} + {{\ref{{eq}}}}"
    );
    let mut cache = ParseCache::new(88);
    let f0 = parse_full(
        &base_src,
        &TEX_ELEMENT_REGISTRY,
        &env_in,
        &mut cache,
        MathLevel::Disp,
    );

    // Warmup edit (`0,1,0` -> `0,0,1`) populates `ParseCache` with `{\ref{eq}}`'s `CompactReadSet`:
    let unused_off_0 = base_src.find("0,1,0").unwrap() as u32;
    let f1 = edit_parsed_formula(
        &f0,
        unused_off_0..(unused_off_0 + 5),
        "0,0,1",
        &TEX_ELEMENT_REGISTRY,
        &env_in,
        &mut cache,
        MathLevel::Disp,
    );
    let ref_node_1 = match &f1.program.root.kind {
        SemanticKind::Row { items, .. } => Arc::clone(&items.last().unwrap().node),
        _ => panic!("expected root Row"),
    };

    // Second edit on `\definecolor{unused}` (`0,0,1` -> `0,1,1`) MUST hit `ParseCache` (`Arc::ptr_eq`)!
    let s1 = f1.rope.to_string();
    let unused_off_1 = s1.find("0,0,1").unwrap() as u32;
    let f2 = edit_parsed_formula(
        &f1,
        unused_off_1..(unused_off_1 + 5),
        "0,1,1",
        &TEX_ELEMENT_REGISTRY,
        &env_in,
        &mut cache,
        MathLevel::Disp,
    );
    let ref_node_2 = match &f2.program.root.kind {
        SemanticKind::Row { items, .. } => Arc::clone(&items.last().unwrap().node),
        _ => panic!("expected root Row"),
    };
    assert!(
        Arc::ptr_eq(&ref_node_1, &ref_node_2),
        "editing unused color must hit ParseCache for concrete parameterized \\ref"
    );

    // Edit `\definecolor{mine}{rgb}{1,0,0}` -> `{0,0,1}`: MUST invalidate `{\ref{eq}}` and update ink!
    let s2 = f2.rope.to_string();
    let mine_off = s2.find("1,0,0").unwrap() as u32;
    let f3 = edit_parsed_formula(
        &f2,
        mine_off..(mine_off + 5),
        "0,0,1",
        &TEX_ELEMENT_REGISTRY,
        &env_in,
        &mut cache,
        MathLevel::Disp,
    );
    let ref_node_3 = match &f3.program.root.kind {
        SemanticKind::Row { items, .. } => Arc::clone(&items.last().unwrap().node),
        _ => panic!("expected root Row"),
    };
    assert!(
        !Arc::ptr_eq(&ref_node_2, &ref_node_3),
        "editing used color `mine` must invalidate cached \\ref node"
    );
    let snap_before = lay_out_program_with_env(f2.program, &f2.env_after_recovered, font, &options);
    let snap_after = lay_out_program_with_env(f3.program, &f3.env_after_recovered, font, &options);
    assert_ne!(
        strip_all_tape_spans(snap_before.encode_tape()),
        strip_all_tape_spans(snap_after.encode_tape()),
        "editing used color `mine` must update rendered \\ref ink"
    );
}

#[test]
fn claude_4921446839_linear_on_demand_lex_mode_switching_scaling() {
    for packages in [
        vec!["base".into(), "ams".into()],
        vec!["base".into(), "ams".into(), "textmacros".into()],
    ] {
        let options = RenderOptions {
            style: Style::Display,
            packages,
            ..RenderOptions::default()
        };
        let env_in = configure_binding_env_from_render_options(&options).unwrap();

        let mbox_math_src: String = (0..4_000)
            .map(|_| r"\mbox{a $b$ c}")
            .collect::<Vec<_>>()
            .join("+");
        let single_text_segments: String = {
            let mut s = String::from(r"\text{");
            for _ in 0..4_000 {
                s.push_str("ab $x$ ");
            }
            s.push('}');
            s
        };
        let gather_tags_src: String = {
            let rows = (0..3_000)
                .map(|i| format!(r"a_{{{i}}}\tag{{{i}}}"))
                .collect::<Vec<_>>()
                .join(r"\\");
            format!(r"\begin{{gather}}{rows}\end{{gather}}")
        };
        let plain_mbox_src: String = (0..4_000)
            .map(|_| r"\mbox{a}")
            .collect::<Vec<_>>()
            .join("+");

        let t0 = std::time::Instant::now();
        for src in [
            &mbox_math_src,
            &single_text_segments,
            &gather_tags_src,
            &plain_mbox_src,
        ] {
            let mut batch_env = env_in.clone();
            let batch_prog =
                parse_strict_via_full(src, &TEX_ELEMENT_REGISTRY, &mut batch_env, MathLevel::Disp)
                    .expect("linear LexMode-switching batch parse must succeed");
            assert!(!matches!(
                &batch_prog.root.kind,
                SemanticKind::Row { items, .. } if items.is_empty()
            ));

            let mut cache = ParseCache::new(91);
            let full = parse_full(
                src,
                &TEX_ELEMENT_REGISTRY,
                &env_in,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(full.first_strict_error().is_none());
        }
        let elapsed = t0.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(5),
            "on-demand LexMode switching regressed to super-linear runtime: {elapsed:?}"
        );
    }
}

#[cfg(feature = "bundled-font")]
#[test]
fn codex_4922338104_frozen_builtin_identity_preserved_in_ref_snapshots() {
    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        packages: vec![
            "base".into(),
            "ams".into(),
            "newcommand".into(),
            "begingroup".into(),
            "color".into(),
            "textmacros".into(),
            "mathtools".into(),
        ],
        ..RenderOptions::default()
    };
    let env_in = configure_binding_env_from_render_options(&options).unwrap();

    for formula in [
        // 1. Exact Codex #4922338104 reproducer (`\saved` -> `α`, `\alpha` -> `y`):
        r"\let\saved\alpha\def\alpha{y}\tag{$\saved+\alpha$}\label{eq}\ref{eq}",
        // 2. Forward `\ref` & `\eqref` with both frozen builtin alias and redefined builtin in scope:
        r"\let\saved\alpha\def\alpha{y}\ref{eq}\tag{$\saved+\alpha$}\label{eq}",
        r"\let\saved\alpha\def\alpha{y}\eqref{eq}\tag{$\saved+\alpha$}\label{eq}",
        // 3. Frozen control-character builtin (`\{`) alongside redefined `\{`:
        r"\let\saved\{\def\{{y}\tag{$\saved+\{$}\label{eq}\ref{eq}",
        // 4. Frozen parameterized builtin (`\frac`, braced & unbraced digits per Claude #4922394193):
        r"\let\savedfrac\frac\def\frac#1#2{#1:#2}\tag{$\savedfrac{1}{2}+\frac{1}{2}$}\label{eq}\ref{eq}",
        r"\let\saved=\frac\def\frac{y}\tag{$\saved12+\frac$}\label{eq}\ref{eq}",
        // 5. Frozen text-box builtin (`\textbf`) alongside redefined `\textbf` inside inline math:
        r"\let\savedbf\textbf\def\textbf#1{[#1]}\tag{$\savedbf{a}+\textbf{b}$}\label{eq}\ref{eq}",
        // 6. Chained `\let\s2\saved` when original builtin is later redefined:
        r"\let\sone\alpha\let\stwo\sone\def\alpha{y}\tag{$\stwo+\alpha$}\label{eq}\ref{eq}",
    ] {
        let mut eng = RenderEngine::from_render_options(&options).unwrap();
        let main_lowered = eng.compile_strict(formula, true).expect(formula);
        let main_snap = equations::display(&main_lowered, font, &options, &options.labels).0;

        let mut batch_env = env_in.clone();
        let batch_prog = parse_strict_via_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &mut batch_env,
            MathLevel::Disp,
        )
        .expect(formula);
        let batch_snap = lay_out_program_with_env(batch_prog, &batch_env, font, &options);

        let mut cache = ParseCache::new(92);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(full.first_strict_error().is_none(), "formula={formula}");
        let full_snap =
            lay_out_program_with_env(full.program, &full.env_after_recovered, font, &options);

        assert_eq!(
            strip_all_tape_spans(batch_snap.encode_tape()),
            strip_all_tape_spans(main_snap.encode_tape()),
            "frozen builtin tape mismatch on formula={formula}"
        );
        assert_eq!(batch_snap, full_snap, "formula={formula}");
    }

    // 7. Also verify `\edef` wrapping a frozen builtin alias alongside redefined `\alpha`:
    {
        let edef_src =
            r"\let\saved\alpha\edef\foo{\saved}\def\alpha{y}\tag{$\foo+\alpha$}\label{eq}\ref{eq}";
        let equiv_src = r"\tag{$\alpha+y$}\label{eq}\ref{eq}";
        let mut e1 = env_in.clone();
        let p1 = parse_strict_via_full(edef_src, &TEX_ELEMENT_REGISTRY, &mut e1, MathLevel::Disp)
            .unwrap();
        let s1 = lay_out_program_with_env(p1, &e1, font, &options);
        let mut e2 = env_in.clone();
        let p2 = parse_strict_via_full(equiv_src, &TEX_ELEMENT_REGISTRY, &mut e2, MathLevel::Disp)
            .unwrap();
        let s2 = lay_out_program_with_env(p2, &e2, font, &options);
        assert_eq!(s1.bounds(), s2.bounds());
    }
}

#[test]
fn claude_4922388701_linear_peek_nth_scaling_across_raw_and_nontrivia_lookahead() {
    let options = RenderOptions {
        style: Style::Display,
        packages: vec![
            "base".into(),
            "ams".into(),
            "newcommand".into(),
            "textmacros".into(),
        ],
        ..RenderOptions::default()
    };
    let mut env_in = configure_binding_env_from_render_options(&options).unwrap();
    env_in.set_budget_limits(10_000, 256 * 1024);

    // 1. `\operatorname{aaaa...a}` (`include_trivia = true` lookahead over base rope, N = 8,000):
    let opname_src = format!("\\operatorname{{{}}}", "a".repeat(8_000));
    // 2. `\dots` followed by 6,000 whitespace tokens + `+ x` (`include_trivia = false` non-trivia index):
    let dots_src = format!("a \\dots{}+ x", " ".repeat(6_000));
    // 3. Delimited TeX `\def\f#1->#2{(#1,#2)}` scanning 6,000 tokens for `->`:
    let delim_src = format!("\\def\\f#1->#2{{(#1,#2)}}\\f {}->b", "a".repeat(6_000));
    // 4. Macro-spliced `\operatorname{\big}` (`SpliceFrame` `peek_nth` index, N = 4,000):
    let splice_src = format!(
        "\\def\\big{{{}}}\\operatorname{{\\big}}",
        "a ".repeat(4_000)
    );

    let t0 = std::time::Instant::now();
    for src in [&opname_src, &dots_src, &delim_src, &splice_src] {
        let mut eb = env_in.clone();
        let bp = parse_strict_via_full(src, &TEX_ELEMENT_REGISTRY, &mut eb, MathLevel::Disp)
            .expect("parse_strict_via_full must succeed in O(N)");
        let mut cache = ParseCache::new(93);
        let fp = parse_full(
            src,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(fp.first_strict_error().is_none());
        assert_eq!(bp.root.ir_hash128, fp.program.root.ir_hash128);
    }
    let elapsed = t0.elapsed();
    assert!(
        elapsed.as_secs_f64() < 3.0,
        "CoreCursor::peek_nth lookahead scaling regression: took {elapsed:?}"
    );
}

#[cfg(feature = "bundled-font")]
#[test]
fn claude_4922388710_label_time_scoped_tag_bindings_and_linear_forward_ref_scaling() {
    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        packages: vec![
            "base".into(),
            "ams".into(),
            "newcommand".into(),
            "begingroup".into(),
            "color".into(),
            "textmacros".into(),
            "mathtools".into(),
        ],
        ..RenderOptions::default()
    };
    let env_in = configure_binding_env_from_render_options(&options).unwrap();

    // 1. Group-scoped `\def` / `\color` at `\tag` / `\label` time + post-label redefinition / undefinition:
    for (formula, equiv_expected) in [
        (
            r"{\def\a{x}\tag{$\a$}\label{eq}}\ref{eq}+\eqref{eq}",
            r"{\tag{$x$}\label{eq}}\ref{eq}+\eqref{eq}",
        ),
        (
            r"\begin{align}{\def\a{x}a\tag{$\a$}\label{e}}\\b+\ref{e}+\eqref{e}\end{align}",
            r"\begin{align}{a\tag{$x$}\label{e}}\\b+\ref{e}+\eqref{e}\end{align}",
        ),
        (
            r"{\def\a{x}\tag{$\a$}}\label{eq}\ref{eq}",
            r"\tag{$x$}\label{eq}\ref{eq}",
        ),
        (
            r"\label{eq}{\def\a{x}\tag{$\a$}}\ref{eq}",
            r"\label{eq}\tag{$x$}\ref{eq}",
        ),
        (
            r"\ref{eq}+\eqref{eq}+{\def\a{x}\tag{$\a$}\label{eq}}",
            r"\ref{eq}+\eqref{eq}+{\tag{$x$}\label{eq}}",
        ),
        (
            r"\def\a{x}\tag{$\a$}\label{eq}\def\a{y}\ref{eq}+\eqref{eq}",
            r"\tag{$x$}\label{eq}\ref{eq}+\eqref{eq}",
        ),
        (
            r"\def\a{x}a\tag{$\a$}\label{eq}\let\a=\undefined\ref{eq}",
            r"a\tag{$x$}\label{eq}\ref{eq}",
        ),
        (
            r"\ref{eq}\definecolor{mine}{rgb}{1,0,0}\def\paint#1{\color{#1}x}\tag{$\paint{mine}$}\label{eq}",
            r"\definecolor{mine}{rgb}{1,0,0}\ref{eq}\tag{$\color{mine}x$}\label{eq}",
        ),
        (
            r"\def\paint{A}\ref{eq}\def\paint{B}\tag{$\paint$}\label{eq}",
            r"\ref{eq}\tag{$B$}\label{eq}",
        ),
    ] {
        let mut eb = env_in.clone();
        let bp = parse_strict_via_full(formula, &TEX_ELEMENT_REGISTRY, &mut eb, MathLevel::Disp)
            .expect(formula);
        let bs = lay_out_program_with_env(bp, &eb, font, &options);

        let mut cache = ParseCache::new(94);
        let fp = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(fp.first_strict_error().is_none(), "formula={formula}");
        assert!(
            fp.notices.is_empty(),
            "unexpected notices on {formula}: {:?}",
            fp.notices
        );
        let fs = lay_out_program_with_env(fp.program, &fp.env_after_recovered, font, &options);
        assert_eq!(bs, fs, "Batch != Full on {formula}");

        let mut ee = env_in.clone();
        let ep = parse_strict_via_full(
            equiv_expected,
            &TEX_ELEMENT_REGISTRY,
            &mut ee,
            MathLevel::Disp,
        )
        .expect(equiv_expected);
        let es = lay_out_program_with_env(ep, &ee, font, &options);

        assert_eq!(bs.bounds(), es.bounds(), "bounds mismatch on {formula}");
        assert_eq!(
            collect_chars_and_rules(&bs).0,
            collect_chars_and_rules(&es).0,
            "glyph mismatch on {formula}"
        );
    }

    // 2. Incremental equivalence when appending & editing a group-scoped label after a cached forward `\ref{eq}`:
    {
        let mut cache = ParseCache::new(95);
        let s0 = r"\ref{eq}";
        let p0 = parse_full(
            s0,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let suffix_x = r" + {\def\a{x}\tag{$\a$}\label{eq}}";
        let p1 = edit_parsed_formula(
            &p0,
            (s0.len() as u32)..(s0.len() as u32),
            suffix_x,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let s1 = p1.rope.to_string();
        let mut cold_c1 = ParseCache::new(96);
        let cold1 = parse_full(
            &s1,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cold_c1,
            MathLevel::Disp,
        );
        let snap1 =
            lay_out_program_with_env(p1.program.clone(), &p1.env_after_recovered, font, &options);
        let snap1_cold =
            lay_out_program_with_env(cold1.program, &cold1.env_after_recovered, font, &options);
        assert_eq!(snap1, snap1_cold);

        let x_pos = s1.find("{x}").unwrap() as u32;
        let p2 = edit_parsed_formula(
            &p1,
            x_pos..(x_pos + 3),
            "{y}",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let s2 = p2.rope.to_string();
        let mut cold_c2 = ParseCache::new(97);
        let cold2 = parse_full(
            &s2,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cold_c2,
            MathLevel::Disp,
        );
        let snap2 = lay_out_program_with_env(p2.program, &p2.env_after_recovered, font, &options);
        let snap2_cold =
            lay_out_program_with_env(cold2.program, &cold2.env_after_recovered, font, &options);
        assert_eq!(snap2, snap2_cold);
    }

    // 3. Linear scaling check: N = 4,000 forward `\ref{l_i}`s + 4,000 `\label{l_i}`s in `align`:
    let n = 4_000usize;
    let mut big_align = String::with_capacity(n * 32);
    big_align.push_str(r"\begin{align}");
    for i in 0..n {
        if i > 0 {
            big_align.push_str(r"\\");
        }
        big_align.push_str(&format!(r"\ref{{l{i}}}"));
    }
    for i in 0..n {
        big_align.push_str(&format!(r"\\a\label{{l{i}}}"));
    }
    big_align.push_str(r"\end{align}");

    let t0 = std::time::Instant::now();
    let mut eb = env_in.clone();
    let bp =
        parse_strict_via_full(&big_align, &TEX_ELEMENT_REGISTRY, &mut eb, MathLevel::Disp).unwrap();
    let mut cache = ParseCache::new(98);
    let fp = parse_full(
        &big_align,
        &TEX_ELEMENT_REGISTRY,
        &env_in,
        &mut cache,
        MathLevel::Disp,
    );
    let elapsed = t0.elapsed();
    assert!(fp.first_strict_error().is_none());
    assert_eq!(bp.root.ir_hash128, fp.program.root.ir_hash128);
    assert!(
        elapsed.as_secs_f64() < 3.0,
        "forward \\ref scaling regression across N={n} labels: took {elapsed:?}"
    );
}

#[cfg(feature = "bundled-font")]
#[test]
fn codex_4922694313_custom_column_types_and_delim_aliases_in_ref_snapshots() {
    let font = &crate::bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        packages: vec![
            "base".into(),
            "ams".into(),
            "newcommand".into(),
            "begingroup".into(),
            "color".into(),
            "textmacros".into(),
            "mathtools".into(),
        ],
        ..RenderOptions::default()
    };
    let env_in = configure_binding_env_from_render_options(&options).unwrap();

    // 1. Delimiter aliases (`NamespaceId::DELIMITER`) inside `\left...\right` in `\tag` vs `main` tape:
    for formula in [
        r"\let\lp=(\let\rp=)\tag{$\left\lp\frac{1}{2}\right\rp$}\label{eq}\ref{eq}",
        r"\let\myv=\|\tag{$\left\myv\frac{1}{2}\right\myv$}\label{eq}\ref{eq}",
    ] {
        let mut eng = RenderEngine::from_render_options(&options).unwrap();
        let main_lowered = eng.compile_strict(formula, true).expect(formula);
        let main_snap = equations::display(&main_lowered, font, &options, &options.labels).0;

        let mut batch_env = env_in.clone();
        let batch_prog = parse_strict_via_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &mut batch_env,
            MathLevel::Disp,
        )
        .expect(formula);
        let batch_snap = lay_out_program_with_env(batch_prog, &batch_env, font, &options);

        let mut cache = ParseCache::new(99);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(full.first_strict_error().is_none(), "formula={formula}");
        let full_snap =
            lay_out_program_with_env(full.program, &full.env_after_recovered, font, &options);

        assert_eq!(
            strip_all_tape_spans(batch_snap.encode_tape()),
            strip_all_tape_spans(main_snap.encode_tape()),
            "delimiter alias tape mismatch on formula={formula}"
        );
        assert_eq!(batch_snap, full_snap, "formula={formula}");
    }

    // 2. Custom column types (`NamespaceId::COLUMN_SPEC`, `Codex #4922694313`, `Claude #4922737657`)
    //    across backward `\ref`, forward `\ref`/`\eqref`, parameterized `>{...}` with custom color,
    //    chained column types, and group-scoped `\newcolumntype`:
    for (formula, equiv_inline_preamble, expected_min_rules) in [
        (
            r"\newcolumntype{C}{|c|}\tag{$\begin{array}{C}x\end{array}$}\label{eq}\ref{eq}",
            r"\tag{$\begin{array}{|c|}x\end{array}$}\label{eq}\ref{eq}",
            4usize,
        ),
        (
            r"\newcolumntype{C}{|c|}\ref{eq}+\eqref{eq}\tag{$\begin{array}{C}x\end{array}$}\label{eq}",
            r"\ref{eq}+\eqref{eq}\tag{$\begin{array}{|c|}x\end{array}$}\label{eq}",
            6usize,
        ),
        (
            r"\definecolor{mine}{rgb}{1,0,0}\newcolumntype{C}[1]{>{\color{#1}}|c|}\tag{$\begin{array}{C{mine}}x\end{array}$}\label{eq}\ref{eq}",
            r"\definecolor{mine}{rgb}{1,0,0}\tag{$\begin{array}{>{\color{mine}}|c|}x\end{array}$}\label{eq}\ref{eq}",
            4usize,
        ),
        (
            r"\newcolumntype{D}{|c|}\newcolumntype{E}{DD}\tag{$\begin{array}{E}x&y\end{array}$}\label{eq}\ref{eq}",
            r"\tag{$\begin{array}{|c||c|}x&y\end{array}$}\label{eq}\ref{eq}",
            8usize,
        ),
        (
            r"{\newcolumntype{C}{|c|}\tag{$\begin{array}{C}x\end{array}$}\label{eq}}\ref{eq}",
            r"{\tag{$\begin{array}{|c|}x\end{array}$}\label{eq}}\ref{eq}",
            4usize,
        ),
        (
            r"{\let\lp=(\let\rp=)\tag{$\left\lp x\right\rp$}\label{eq}}\ref{eq}",
            r"{\tag{$\left(x\right)$}\label{eq}}\ref{eq}",
            0usize,
        ),
    ] {
        let mut eb = env_in.clone();
        let bp = parse_strict_via_full(formula, &TEX_ELEMENT_REGISTRY, &mut eb, MathLevel::Disp)
            .expect(formula);
        let bs = lay_out_program_with_env(bp, &eb, font, &options);

        let mut cache = ParseCache::new(99);
        let fp = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(fp.first_strict_error().is_none(), "formula={formula}");
        let fs = lay_out_program_with_env(fp.program, &fp.env_after_recovered, font, &options);
        assert_eq!(bs, fs, "Batch != Full on {formula}");

        let mut ee = env_in.clone();
        let ep = parse_strict_via_full(
            equiv_inline_preamble,
            &TEX_ELEMENT_REGISTRY,
            &mut ee,
            MathLevel::Disp,
        )
        .expect(equiv_inline_preamble);
        let es = lay_out_program_with_env(ep, &ee, font, &options);
        assert_eq!(bs.bounds(), es.bounds(), "bounds mismatch on {formula}");
        let (b_chars, b_rules) = collect_chars_and_rules(&bs);
        let (e_chars, e_rules) = collect_chars_and_rules(&es);
        assert_eq!(b_chars, e_chars, "glyphs mismatch on {formula}");
        assert_eq!(b_rules, e_rules, "rules mismatch on {formula}");
        assert!(
            b_rules.len() >= expected_min_rules,
            "expected at least {expected_min_rules} vertical rules on {formula}, got {}",
            b_rules.len()
        );
    }
}

#[test]
fn claude_4922732138_linear_opaque_verb_scaling_across_rope_leaves_and_incremental_edits() {
    let options = RenderOptions {
        style: Style::Display,
        packages: vec![
            "base".into(),
            "ams".into(),
            "newcommand".into(),
            "verb".into(),
            "color".into(),
        ],
        ..RenderOptions::default()
    };
    let mut env_in = configure_binding_env_from_render_options(&options).unwrap();
    env_in.set_budget_limits(20_000, 256 * 1024);

    // 1. `\verb|ab|` x 16,000 (~144 KiB across ~150 TextRope leaves):
    let verb_16k = r"\verb|ab|".repeat(16_000);
    // 2. `\verb*+a b+` + multi-byte UTF-8 delimiter `\verb★αβ★` crossing 1024-byte leaf boundaries:
    let verb_utf8_8k = r"\verb*+a b+\verb★αβ★".repeat(4_000);
    // 3. `\verb|%ab|` x 8,000 on a single line (raw `%` inside `\verb` splitting comment lexing!):
    let verb_pct_8k = r"\verb|%ab|".repeat(8_000);
    // 4. Macro-spliced `\def\v{\verb|}\v ab|` x 4,000 (`scan_verb_from_splice` zero-copy tail scan!):
    let verb_splice_4k = format!(r"\def\v{{\verb|}}{}", r"\v ab|".repeat(4_000));

    let t0 = std::time::Instant::now();
    for src in [&verb_16k, &verb_utf8_8k, &verb_pct_8k, &verb_splice_4k] {
        let mut eb = env_in.clone();
        let bp = parse_strict_via_full(src, &TEX_ELEMENT_REGISTRY, &mut eb, MathLevel::Disp)
            .expect("parse_strict_via_full must scale linearly on repeated \\verb");
        let mut cache = ParseCache::new(100);
        let fp = parse_full(
            src,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(fp.first_strict_error().is_none());
        assert_eq!(bp.root.ir_hash128, fp.program.root.ir_hash128);
    }

    // Also exercise `DirtyAtomStream` in `dyck.rs` via an incremental edit in the middle of `verb_pct_8k`:
    {
        let mut cache = ParseCache::new(101);
        let p0 = parse_full(
            &verb_pct_8k,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let mid = (4_000 * r"\verb|%ab|".len()) as u32;
        let p1 = edit_parsed_formula(
            &p0,
            mid..mid,
            r"+x+",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let edited_str = p1.rope.to_string();
        let mut cold_cache = ParseCache::new(102);
        let cold = parse_full(
            &edited_str,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cold_cache,
            MathLevel::Disp,
        );
        assert!(p1.first_strict_error().is_none());
        assert_eq!(p1.program.root.ir_hash128, cold.program.root.ir_hash128);
    }

    let elapsed = t0.elapsed();
    assert!(
        elapsed.as_secs_f64() < 4.0,
        "opaque \\verb scaling regression: took {elapsed:?}"
    );
}

#[cfg(feature = "bundled-font")]
#[test]
fn claude_4922973976_and_4922974077_tex_edef_xdef_package_gating_and_unexpandable_let_semantics() {
    let font = &crate::bundled_font();
    let default_opts = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    let env_default = configure_binding_env_from_render_options(&default_opts).unwrap();

    let bg_opts = RenderOptions {
        style: Style::Display,
        packages: vec!["begingroup".into()],
        ..RenderOptions::default()
    };
    let env_bg = configure_binding_env_from_render_options(&bg_opts).unwrap();

    let base_only_env = configure_binding_env_from_options(&crate::options::options! {
        "packages" => OptValue::from(vec![OptValue::from("base")])
    })
    .unwrap();

    // 1. Package gating (`Claude #4922973976`):
    // - Without `newcommand` (and without `autoload`), `\edef` and `\providecommand` are undefined.
    // - Without `begingroup` (even with default packages including `newcommand`), `\xdef` is undefined
    //   just like `\gdef` and `\global`.
    // - Removed `\futurelet` is undefined in all configurations.
    for (formula, env) in [
        (r"\edef\a{x}\a", &base_only_env),
        (r"\providecommand{\a}{x}\a", &base_only_env),
        (r"\xdef\a{x}\a", &env_default),
        (r"\gdef\a{x}\a", &env_default),
        (r"\global\def\a{x}\a", &env_default),
        (r"\futurelet\a\b x", &env_default),
        (r"\futurelet\a\b x", &env_bg),
    ] {
        let mut e = env.clone();
        let err = parse_strict_via_full(formula, &TEX_ELEMENT_REGISTRY, &mut e, MathLevel::Disp)
            .expect_err(&format!("expected UndefinedControlSequence on {formula}"));
        assert_eq!(
            err.0,
            crate::parse::notice::ErrorId::UNDEFINED_CONTROL_SEQ,
            "formula={formula}"
        );
    }

    // `begingroup.allowGlobal` governs both `\global\edef` and `\xdef`:
    {
        let restricted_bg_env = configure_binding_env_from_options(&crate::options::options! {
            "packages" => OptValue::from(vec![
                OptValue::from("base"),
                OptValue::from("newcommand"),
                OptValue::from("begingroup"),
            ]),
            "begingroup" => crate::options::options! {
                "allowGlobal" => OptValue::from(vec![OptValue::from("def")])
            }
        })
        .unwrap();
        for formula in [r"\xdef\a{x}\a", r"\global\edef\a{x}\a"] {
            let mut e = restricted_bg_env.clone();
            let err =
                parse_strict_via_full(formula, &TEX_ELEMENT_REGISTRY, &mut e, MathLevel::Disp)
                    .expect_err(&format!("expected IllegalGlobal on {formula}"));
            assert_eq!(err.0, crate::parse::notice::ErrorId::ILLEGAL_GLOBAL);
        }
    }

    // 2. TeXbook ch. 20 / `tex.web` `[473]`–`[478]` unexpandable vs expandable `\let` inside `\edef` / `\xdef`
    //    (`Claude #4922974077`):
    for (formula, expected_equiv, use_bg) in [
        // `\let\saved\alpha` binds `\saved` to an unexpandable math-symbol token; `\edef\foo{\saved}`
        // retains `\saved` verbatim (`cs_token_flag + cur_cs`), so later `\def\saved{y}` takes effect (`y`):
        (
            r"\let\saved\alpha\edef\foo{\saved}\def\saved{y}\foo",
            "y",
            false,
        ),
        (
            r"{\let\saved\alpha\xdef\foo{\saved}}\def\saved{y}\foo",
            "y",
            true,
        ),
        (
            r"{\let\saved\alpha\global\edef\foo{\saved}}\def\saved{y}\foo",
            "y",
            true,
        ),
        // When `\alpha` (not `\saved`) is redefined, `\foo` expands to `\saved` which remains frozen to `α`:
        (
            r"\let\saved\alpha\edef\foo{\saved}\def\alpha{z}\foo+\alpha",
            r"\alpha+z",
            false,
        ),
        // Implicit character & delimiter tokens via `\let` are likewise unexpandable in TeX:
        (
            r"\let\saved=B\edef\foo{\saved}\def\saved{y}\foo",
            "y",
            false,
        ),
        (
            r"\let\saved=\langle\edef\foo{\saved}\def\saved{y}\foo",
            "y",
            false,
        ),
        (
            r"\let\bgroup={\let\egroup=}\edef\foo{\bgroup x\egroup}\foo",
            "{x}",
            false,
        ),
        // By contrast, `\let\saved\m` where `\m` IS an expandable user macro makes `\saved` expandable,
        // so `\edef\foo{\saved}` expands `\saved` to `x` at definition time!
        (
            r"\def\m{x}\let\saved\m\edef\foo{\saved}\def\m{w}\def\saved{y}\foo",
            "x",
            false,
        ),
        // Documented `\providecommand[*]` (in `newcommand`) and `\displaylimits` (in `base`):
        (
            r"\providecommand{\sin}{x}\providecommand*{\myfb}[1]{(#1)}\sin+\myfb{z}",
            r"\sin+(z)",
            false,
        ),
        (
            r"\sum\nolimits\displaylimits_a^b + \int\displaylimits_a^b + {\textstyle \int\limits\displaylimits_a^b}",
            r"\sum_a^b + \int\limits_a^b + {\textstyle \int_a^b}",
            false,
        ),
    ] {
        let env = if use_bg { &env_bg } else { &env_default };
        let opts = if use_bg { &bg_opts } else { &default_opts };

        let mut e_batch = env.clone();
        let prog = parse_strict_via_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &mut e_batch,
            MathLevel::Disp,
        )
        .unwrap_or_else(|e| panic!("{formula} failed: {e:?}"));
        let batch_snap = lay_out_program_with_env(prog, &e_batch, font, opts);

        let mut cache = ParseCache::new(601);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(
            full.first_strict_error().is_none(),
            "unexpected error on {formula}: {:?}",
            full.notices
        );
        let full_snap =
            lay_out_program_with_env(full.program.clone(), &full.env_after_recovered, font, opts);
        assert_eq!(batch_snap, full_snap, "Batch != Full on {formula}");

        let exp_snap = render_latex(expected_equiv, font, opts).unwrap();
        assert_eq!(
            strip_all_tape_spans(batch_snap.encode_tape()),
            strip_all_tape_spans(exp_snap.encode_tape()),
            "tape mismatch on {formula} vs {expected_equiv}"
        );
    }

    // Also verify incremental editing across `\let\saved\alpha\edef\foo{\saved}\def\saved{y}\foo`:
    {
        let mut cache = ParseCache::new(602);
        let src0 = r"\let\saved\alpha\edef\foo{\saved}\def\saved{y}\foo";
        let p0 = parse_full(
            src0,
            &TEX_ELEMENT_REGISTRY,
            &env_default,
            &mut cache,
            MathLevel::Disp,
        );
        let y_pos = src0.find("{y}").unwrap() as u32 + 1;
        let p1 = edit_parsed_formula(
            &p0,
            y_pos..(y_pos + 1),
            "w",
            &TEX_ELEMENT_REGISTRY,
            &env_default,
            &mut cache,
            MathLevel::Disp,
        );
        let mut cold_cache = ParseCache::new(603);
        let cold = parse_full(
            &p1.rope.to_string(),
            &TEX_ELEMENT_REGISTRY,
            &env_default,
            &mut cold_cache,
            MathLevel::Disp,
        );
        assert_eq!(p1.program.root.ir_hash128, cold.program.root.ir_hash128);
        let s1 = lay_out_program_with_env(p1.program, &p1.env_after_recovered, font, &default_opts);
        let sw = render_latex("w", font, &default_opts).unwrap();
        assert_eq!(
            strip_all_tape_spans(s1.encode_tape()),
            strip_all_tape_spans(sw.encode_tape())
        );
    }
}

#[cfg(feature = "bundled-font")]
#[test]
fn codex_4923195319_delimiter_macros_expand_across_left_middle_right_big_and_withdelims_without_restoring_shadowed_builtins()
 {
    let font = &crate::bundled_font();
    let opts = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    let env = configure_binding_env_from_render_options(&opts).unwrap();

    // 1. Expandable user delimiter macros across `\left`/`\middle`/`\right`, `\big`..`\Bigg`
    //    (both unbraced `\big\d` and braced `\Big{\d}`), `\*withdelims`, and `\genfrac`
    //    (`tex.web` `[1160]` `scan_delimiter` + `amsmath.dtx`, `Codex #4923195319`, `Claude #4923231399`):
    for (formula, expected_equiv) in [
        (r"\def\d{(}\left\d x\right)", r"\left( x\right)"),
        (
            r"\def\dl{\langle}\def\dm{\Vert}\def\dr{\rangle}\left\dl x\middle\dm y\right\dr",
            r"\left\langle x\middle\Vert y\right\rangle",
        ),
        (
            r"\newcommand{\wrapd}[1]{#1}\left\wrapd{[} x \right\wrapd{]}",
            r"\left[ x \right]",
        ),
        (
            r"\def\d{(}\def\r{)}\bigl\d x \bigr\r + \Big{\d} + \Bigg\r",
            r"\bigl( x \bigr) + \Big{(} + \Bigg)",
        ),
        (
            r"\def\d{(}\def\r{)}{a \overwithdelims\d\r b} + {c \atopwithdelims\d . d} + {e \abovewithdelims\d\r 1pt f}",
            r"{a \overwithdelims() b} + {c \atopwithdelims( . d} + {e \abovewithdelims() 1pt f}",
        ),
        (
            r"\def\d{(}\def\r{)}\genfrac\d{\r}{0pt}{}{a}{b} + \genfrac{}{}{0pt}{}{a}{b}",
            r"\genfrac{(}{)}{0pt}{}{a}{b} + \genfrac{}{}{0pt}{}{a}{b}",
        ),
        (r"\def\lbrace{[}\left\lbrace x\right]", r"\left[ x\right]"),
    ] {
        let mut e_batch = env.clone();
        let prog = parse_strict_via_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &mut e_batch,
            MathLevel::Disp,
        )
        .unwrap_or_else(|e| panic!("{formula} failed: {e:?}"));
        let batch_snap = lay_out_program_with_env(prog, &e_batch, font, &opts);

        let mut cache = ParseCache::new(701);
        let full = parse_full(
            formula,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(
            full.first_strict_error().is_none(),
            "unexpected error on {formula}: {:?}",
            full.notices
        );
        let full_snap =
            lay_out_program_with_env(full.program.clone(), &full.env_after_recovered, font, &opts);
        assert_eq!(batch_snap, full_snap, "Batch != Full on {formula}");

        let exp_snap = render_latex(expected_equiv, font, &opts)
            .unwrap_or_else(|e| panic!("expected_equiv failed on {expected_equiv}: {e:?}"));
        assert_eq!(
            strip_all_tape_spans(batch_snap.encode_tape()),
            strip_all_tape_spans(exp_snap.encode_tape()),
            "tape mismatch on {formula} vs {expected_equiv}"
        );
    }

    // 2. Shadowing a builtin delimiter (`\lbrace`) with a non-delimiter binding (macro expanding
    //    to non-delimiter, `\let` to non-delimiter builtin/char, or `\let` to `\undefined`) or
    //    multi-token braced delimiter arguments must report `MissingOrUnrecognizedDelim`:
    for bad in [
        r"\def\lbrace{x}\left\lbrace a\right)",
        r"\let\lbrace=\alpha\left\lbrace a\right)",
        r"\let\lbrace=x\left\lbrace a\right)",
        r"\let\lbrace=\undefined\left\lbrace a\right)",
        r"\def\lbrace{x}\big\lbrace",
        r"\def\lbrace{x}\big{\lbrace}",
        r"\big{(a}",
        r"\genfrac{(b}{)}{0pt}{}{1}{2}",
        r"\let\lbrace=\undefined{a\overwithdelims\lbrace ) b}",
    ] {
        let mut e = env.clone();
        let err = parse_strict_via_full(bad, &TEX_ELEMENT_REGISTRY, &mut e, MathLevel::Disp)
            .expect_err(&format!("expected MissingOrUnrecognizedDelim on {bad}"));
        assert_eq!(
            err.0,
            crate::parse::notice::ErrorId::MISSING_OR_UNRECOGNIZED_DELIM,
            "formula={bad}"
        );
        assert!(
            render_latex(bad, font, &opts).is_err(),
            "expected main render_latex to reject {bad}"
        );
    }

    // 3. Incremental edit on `\def\d{(}\left\d x\right)` changing `(` -> `[` and `)` -> `]`:
    {
        let mut cache = ParseCache::new(702);
        let src0 = r"\def\d{(}\left\d x\right)";
        let p0 = parse_full(
            src0,
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cache,
            MathLevel::Disp,
        );
        let open_pos = src0.find("{(}").unwrap() as u32 + 1;
        let p1 = edit_parsed_formula(
            &p0,
            open_pos..(open_pos + 1),
            "[",
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cache,
            MathLevel::Disp,
        );
        let mut cold_cache = ParseCache::new(703);
        let cold = parse_full(
            &p1.rope.to_string(),
            &TEX_ELEMENT_REGISTRY,
            &env,
            &mut cold_cache,
            MathLevel::Disp,
        );
        assert_eq!(p1.program.root.ir_hash128, cold.program.root.ir_hash128);
    }
}

#[cfg(feature = "bundled-font")]
#[test]
fn codex_4923314360_tagformat_delimiter_macros_record_live_read_set_for_incremental_cache() {
    let font = &crate::bundled_font();
    let filler: String = (0..80).map(|i| format!("x_{{{i}}} + ")).collect();

    let assert_matches_cold = |parsed: &crate::parse::ParsedFormula,
                               env_in: &crate::parse::BindingEnv,
                               render_opts: &RenderOptions,
                               ctx_msg: &str| {
        let src = parsed.rope.to_string();
        let mut cold_cache = ParseCache::new(99_991);
        let cold = parse_full(
            &src,
            &TEX_ELEMENT_REGISTRY,
            env_in,
            &mut cold_cache,
            MathLevel::Disp,
        );
        assert_eq!(
            parsed.program.root.ir_hash128, cold.program.root.ir_hash128,
            "root ir_hash128 mismatch vs cold parse ({ctx_msg}) on `{src}`"
        );
        let inc_snap = lay_out_program_with_env(
            parsed.program.clone(),
            &parsed.env_after_recovered,
            font,
            render_opts,
        );
        let cold_snap =
            lay_out_program_with_env(cold.program, &cold.env_after_recovered, font, render_opts);
        assert_eq!(
            inc_snap, cold_snap,
            "Stage-3 tape mismatch vs cold parse ({ctx_msg}) on `{src}`"
        );
        inc_snap
    };

    // 1. Exact Codex #4923314360 scenario: `tagformat.ref = "$\\foo${tag}"` (left delimiter macro)
    //    and right delimiter macro `"({tag}$\\bar$)"`, with a warmed multi-chunk `ParseCache`
    //    covering Present->Present (`a -> b -> c`), Present->Absent (delete `\def`), and
    //    Absent->Present (re-insert `\def` upgrading fallback plain text to math)!
    for (ref_tmpl, use_bar) in [(r"$\foo${tag}", false), (r"({tag}$\bar$)", true)] {
        let mut pkg_opts = BTreeMap::new();
        let mut tf_map = BTreeMap::new();
        tf_map.insert("ref".to_owned(), ref_tmpl.to_owned());
        pkg_opts.insert("tagformat".to_owned(), tf_map);
        let mut host_labels = BTreeMap::new();
        host_labels.insert("eq".to_owned(), "1".to_owned());

        let render_opts = RenderOptions {
            style: Style::Display,
            packages: vec!["tagformat".to_owned()],
            package_options: pkg_opts,
            labels: host_labels,
            ..RenderOptions::default()
        };
        let env_in =
            configure_binding_env_from_render_options(&render_opts).expect("build_tex_env");
        let mac = if use_bar { r"\bar" } else { r"\foo" };

        let mut cache = ParseCache::new(4923);
        let src0 = format!("y + \\def{mac}{{a}} + {filler}\\eqref{{eq}}");
        let p0 = parse_full(
            &src0,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(
            matches!(
                p0.syntax_root.chunks.payload,
                crate::parse::tree::ChunkPayload::Internal { .. }
            ),
            "formula must span multiple chunks so \\eqref{{eq}} lives in a cached tail chunk"
        );

        // Warm `ParseCache` for the `\eqref{eq}` tail chunk via an unrelated prefix edit `y -> z`:
        let p_warm = edit_parsed_formula(
            &p0,
            0..1,
            "z",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let snap_a = assert_matches_cold(&p_warm, &env_in, &render_opts, "warmed a");

        // Present -> Present (`\def\foo{a}` -> `\def\foo{b}`): cached `\eqref{eq}` chunk MUST invalidate!
        let val_a_off = p_warm.rope.to_string().find("{a}").unwrap() as u32 + 1;
        let p_b = edit_parsed_formula(
            &p_warm,
            val_a_off..(val_a_off + 1),
            "b",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let snap_b = assert_matches_cold(&p_b, &env_in, &render_opts, "edited a -> b");
        assert_ne!(
            snap_a, snap_b,
            "editing {mac} from a to b must change rendered \\eqref{{eq}} output"
        );

        // Second Present -> Present (`b -> c`) against the newly re-cached `\eqref{eq}` chunk:
        let p_c = edit_parsed_formula(
            &p_b,
            val_a_off..(val_a_off + 1),
            "c",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let snap_c = assert_matches_cold(&p_c, &env_in, &render_opts, "edited b -> c");
        assert_ne!(snap_b, snap_c);

        // Present -> Absent: delete `\def\foo{c} + ` so delimiter sub-parse falls back cleanly:
        let cur_s = p_c.rope.to_string();
        let def_start = cur_s.find("\\def").unwrap() as u32;
        let def_end = def_start + format!("\\def{mac}{{c}} + ").len() as u32;
        let p_absent = edit_parsed_formula(
            &p_c,
            def_start..def_end,
            "",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let snap_absent =
            assert_matches_cold(&p_absent, &env_in, &render_opts, "deleted macro def");
        assert_ne!(snap_c, snap_absent);

        // Warm `ParseCache` while macro is Absent (`z -> w`), then Absent -> Present re-insertion!
        let p_absent_warm = edit_parsed_formula(
            &p_absent,
            0..1,
            "w",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let _ = assert_matches_cold(&p_absent_warm, &env_in, &render_opts, "absent warm");
        let p_reinserted = edit_parsed_formula(
            &p_absent_warm,
            def_start..def_start,
            &format!("\\def{mac}{{d}} + "),
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let snap_d = assert_matches_cold(
            &p_reinserted,
            &env_in,
            &render_opts,
            "Absent -> Present re-insertion",
        );
        assert_ne!(snap_absent, snap_d);
    }

    // 2. Inherited `tagformat.tag = "[$\\foo${tag}$\\bar$]"` (no `tagformat.ref`) on `\eqref{eq}`:
    {
        let mut pkg_opts = BTreeMap::new();
        let mut tf_map = BTreeMap::new();
        tf_map.insert("tag".to_owned(), r"[$\foo${tag}$\bar$]".to_owned());
        pkg_opts.insert("tagformat".to_owned(), tf_map);
        let mut host_labels = BTreeMap::new();
        host_labels.insert("eq".to_owned(), "2".to_owned());
        let render_opts = RenderOptions {
            style: Style::Display,
            packages: vec!["tagformat".to_owned()],
            package_options: pkg_opts,
            labels: host_labels,
            ..RenderOptions::default()
        };
        let env_in =
            configure_binding_env_from_render_options(&render_opts).expect("build_tex_env");
        let mut cache = ParseCache::new(4924);
        let src0 = format!(r"y + \def\foo{{a}} + \def\bar{{u}} + {filler}\eqref{{eq}}");
        let p0 = parse_full(
            &src0,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let p_warm = edit_parsed_formula(
            &p0,
            0..1,
            "z",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let snap0 = assert_matches_cold(&p_warm, &env_in, &render_opts, "tagformat.tag warm");
        let bar_off = p_warm.rope.to_string().find("{u}").unwrap() as u32 + 1;
        let p1 = edit_parsed_formula(
            &p_warm,
            bar_off..(bar_off + 1),
            "v",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let snap1 = assert_matches_cold(&p1, &env_in, &render_opts, "tagformat.tag edit bar");
        assert_ne!(snap0, snap1);
    }

    // 3. `\newtagform` + `\usetagform` macro dependency chain (`\def\foo{a}` ->
    //    `\newtagform{myf}{$\foo$[}{]}` -> `\usetagform{myf}` -> 80 intervening atoms -> `\tag{1}`
    //    and `\begin{align}` in `grids.rs`):
    {
        let render_opts = RenderOptions {
            style: Style::Display,
            packages: vec!["mathtools".to_owned()],
            ..RenderOptions::default()
        };
        let env_in =
            configure_binding_env_from_render_options(&render_opts).expect("build_tex_env");
        let mut cache = ParseCache::new(4925);
        let src0 = format!(
            r"y + \def\foo{{a}}\newtagform{{myf}}{{$\foo$[}}{{]}}\usetagform{{myf}} + {filler}u = v \tag{{1}}"
        );
        let p0 = parse_full(
            &src0,
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let p_warm = edit_parsed_formula(
            &p0,
            0..1,
            "z",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let snap0 = assert_matches_cold(&p_warm, &env_in, &render_opts, "newtagform tag warm");
        let foo_off = p_warm.rope.to_string().find("{a}").unwrap() as u32 + 1;
        let p1 = edit_parsed_formula(
            &p_warm,
            foo_off..(foo_off + 1),
            "b",
            &TEX_ELEMENT_REGISTRY,
            &env_in,
            &mut cache,
            MathLevel::Disp,
        );
        let snap1 = assert_matches_cold(&p1, &env_in, &render_opts, "newtagform tag edit foo");
        assert_ne!(snap0, snap1);

        // Also test `grids.rs` `\begin{align}` with `mathtools.tagforms` macro-bearing delimiters:
        let align_opts = crate::options::options! {
            "packages" => OptValue::from(vec![
                OptValue::from("base".to_owned()),
                OptValue::from("ams".to_owned()),
                OptValue::from("newcommand".to_owned()),
                OptValue::from("textmacros".to_owned()),
                OptValue::from("tagformat".to_owned()),
            ]),
            "mathtools" => OptValue::from(crate::options::options! {
                "tagforms" => OptValue::from(crate::options::options! {
                    "default" => OptValue::from(vec![
                        OptValue::from(r"$\foo$(".to_owned()),
                        OptValue::from(")".to_owned()),
                        OptValue::from(String::new()),
                    ])
                })
            })
        };
        let env_align =
            configure_binding_env_from_options(&align_opts).expect("configure_binding_env");
        let mut align_cache = ParseCache::new(4926);
        let align_src0 = format!(
            r"\begin{{align}} \gdef\foo{{a}} u &= v \tag{{1}} \\ {filler} &= t \end{{align}}"
        );
        let a0 = parse_full(
            &align_src0,
            &TEX_ELEMENT_REGISTRY,
            &env_align,
            &mut align_cache,
            MathLevel::Disp,
        );
        let t_off = a0.rope.to_string().rfind("&= t").unwrap() as u32 + 3;
        let a_warm = edit_parsed_formula(
            &a0,
            t_off..(t_off + 1),
            "w",
            &TEX_ELEMENT_REGISTRY,
            &env_align,
            &mut align_cache,
            MathLevel::Disp,
        );
        let snap_a0 = assert_matches_cold(&a_warm, &env_align, &render_opts, "align warm");
        let a_foo_off = a_warm.rope.to_string().find("{a}").unwrap() as u32 + 1;
        let a1 = edit_parsed_formula(
            &a_warm,
            a_foo_off..(a_foo_off + 1),
            "b",
            &TEX_ELEMENT_REGISTRY,
            &env_align,
            &mut align_cache,
            MathLevel::Disp,
        );
        let snap_a1 = assert_matches_cold(&a1, &env_align, &render_opts, "align edit foo");
        assert_ne!(snap_a0, snap_a1);
    }
}
