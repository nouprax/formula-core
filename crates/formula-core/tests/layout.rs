//! The layout compared with TeX's.
//!
//! `testdata/layout/formulas.tsv` lists formulas; `scripts/layout/tex.py`
//! lays each out with LuaLaTeX, in the same font file, and records the box
//! and every glyph and rule TeX made (`tex.tsv`). This test lays them out
//! here and compares: the box (advance width, height, depth), each glyph
//! (same glyph id, same size, its baseline origin) and each rule. A formula
//! whose layout is off by more than [`TOLERANCE`] somewhere must be listed,
//! with how far off it is, in `differences.tsv`; any other formula must
//! match. After a change to the layout, regenerate that list and review it:
//!
//! ```text
//! FORMULA_CORE_UPDATE_LAYOUT=1 cargo test -p formula-core --test layout
//! ```

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use formula_core::{
    FlatOp, RenderOptions, Snapshot, Style, bundled_font, em_add, em_to_f32, render_latex,
};

/// How far (in em) a position or size may be from TeX's and still match:
/// TeX computes in scaled points (2^-16 pt, about 5e-7 em at 10pt), the
/// display list in `f32`, and both round the font's units differently.
const TOLERANCE: f32 = 0.002;

fn data(name: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "testdata", "layout", name]
        .iter()
        .collect()
}

fn records(name: &str) -> Vec<Vec<String>> {
    std::fs::read_to_string(data(name))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split('\t').map(str::to_owned).collect())
        .collect()
}

#[derive(Debug, Default, Clone)]
struct Layout {
    /// Width, height, depth.
    bbox: [f32; 3],
    /// Glyph id (`None` for TeX's text font, whose glyphs are compared by
    /// character), character, size, x, y.
    glyphs: Vec<(Option<u16>, char, f32, f32, f32)>,
    /// x, y, width, height.
    rules: Vec<[f32; 4]>,
}

fn num(s: &str) -> f32 {
    s.parse().unwrap_or_else(|_| panic!("not a number: {s:?}"))
}

fn tex_layouts() -> BTreeMap<String, Layout> {
    let mut out: BTreeMap<String, Layout> = BTreeMap::new();
    for r in records("tex.tsv") {
        let l = out.entry(r[0].clone()).or_default();
        match r[1].as_str() {
            "B" => l.bbox = [num(&r[2]), num(&r[3]), num(&r[4])],
            "G" => l.glyphs.push((
                r[2].parse().ok(),
                u32::from_str_radix(&r[3], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .unwrap_or_else(|| panic!("tex.tsv: not a character: {}", r[3])),
                num(&r[6]),
                num(&r[4]),
                num(&r[5]),
            )),
            // A rule of no width or height (a strut) draws nothing.
            "R" if num(&r[4]) > 0.0 && num(&r[5]) > 0.0 => {
                l.rules
                    .push([num(&r[2]), num(&r[3]), num(&r[4]), num(&r[5])])
            }
            "R" => {}
            k => panic!("tex.tsv: unknown kind {k}"),
        }
    }
    out
}

fn our_layout(snap: &Snapshot) -> Layout {
    let tape = snap.emit_tape();
    let mut l = Layout {
        bbox: [
            em_to_f32(tape.bounds.width),
            em_to_f32(tape.bounds.ascent),
            em_to_f32(tape.bounds.descent),
        ],
        ..Default::default()
    };
    for cmd in tape.as_slice() {
        match cmd.op {
            FlatOp::DrawChar => {
                let raw_c = char::from_u32(cmd.codepoint).unwrap_or('?');
                let c = if cmd.slot == formula_core::FontSlot::MathItalic {
                    formula_core::variants::styled(raw_c, formula_core::variants::Variant::Italic)
                } else {
                    raw_c
                };
                l.glyphs.push((
                    (cmd.shape_id != 0).then_some(cmd.shape_id),
                    c,
                    em_to_f32(cmd.scale),
                    em_to_f32(cmd.u),
                    -em_to_f32(cmd.v),
                ));
            }
            FlatOp::FillRect => {
                let w = em_to_f32(cmd.width);
                let h = em_to_f32(em_add(cmd.ascent, cmd.descent));
                if w > 0.0 && h > 0.0 {
                    l.rules.push([
                        em_to_f32(cmd.u),
                        -em_to_f32(em_add(cmd.v, cmd.ascent)),
                        w,
                        h,
                    ]);
                }
            }
            FlatOp::StrokeRect => {
                let x = em_to_f32(cmd.u);
                let y = -em_to_f32(em_add(cmd.v, cmd.ascent));
                let w = em_to_f32(cmd.width);
                let h = em_to_f32(em_add(cmd.ascent, cmd.descent));
                let th = em_to_f32(cmd.thickness);
                if w > 0.0 && th > 0.0 {
                    l.rules.push([x, y, w, th]);
                    l.rules.push([x, y + h - th, w, th]);
                }
                if h > 0.0 && th > 0.0 {
                    l.rules.push([x, y, th, h]);
                    l.rules.push([x + w - th, y, th, h]);
                }
            }
            _ => {}
        }
    }
    l
}

/// Pairs `a`'s items with `b`'s, nearest first, among those `same` allows
/// to pair; gives the largest distance of a pair and how many of each are
/// left unpaired.
fn pair<T>(
    a: &[T],
    b: &[T],
    same: impl Fn(&T, &T) -> bool,
    dist: impl Fn(&T, &T) -> f32,
) -> (f32, usize, usize) {
    let mut pairs = Vec::new();
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            if same(x, y) {
                pairs.push((dist(x, y), i, j));
            }
        }
    }
    pairs.sort_by(|p, q| p.0.total_cmp(&q.0));
    let (mut used_a, mut used_b) = (vec![false; a.len()], vec![false; b.len()]);
    let mut worst = 0f32;
    for (d, i, j) in pairs {
        if !used_a[i] && !used_b[j] {
            used_a[i] = true;
            used_b[j] = true;
            worst = worst.max(d);
        }
    }
    let left = |u: &[bool]| u.iter().filter(|u| !**u).count();
    (worst, left(&used_a), left(&used_b))
}

/// How a layout differs from TeX's, rounded to the tolerance's precision so
/// the list does not change with noise: the box's width, height and depth
/// (ours minus TeX's), the farthest a glyph and a rule are from TeX's, and
/// the glyphs and rules only one of the two has (TeX's, ours).
fn compare(tex: &Layout, ours: &Layout) -> Option<String> {
    let d: Vec<f32> = (0..3).map(|i| ours.bbox[i] - tex.bbox[i]).collect();
    let (g, g_tex, g_ours) = pair(
        &tex.glyphs,
        &ours.glyphs,
        |x, y| x.0.map_or(x.1 == y.1, |id| y.0 == Some(id)) && (x.2 - y.2).abs() < 0.01,
        |x, y| (x.3 - y.3).abs().max((x.4 - y.4).abs()),
    );
    let (r, r_tex, r_ours) = pair(
        &tex.rules,
        &ours.rules,
        |_, _| true,
        |x, y| (0..4).map(|i| (x[i] - y[i]).abs()).fold(0f32, f32::max),
    );
    let off = d.iter().any(|d| d.abs() > TOLERANCE)
        || g > TOLERANCE
        || r > TOLERANCE
        || g_tex + g_ours + r_tex + r_ours > 0;
    off.then(|| {
        let round = |v: f32| {
            let v = (v * 1000.0).round() / 1000.0;
            if v == 0.0 { "0".into() } else { format!("{v}") }
        };
        format!(
            "{}\t{}\t{}\t{}\t{}\t{g_tex}/{g_ours}\t{r_tex}/{r_ours}",
            round(d[0]),
            round(d[1]),
            round(d[2]),
            round(g),
            round(r),
        )
    })
}

#[test]
fn layout_matches_tex_except_where_recorded() {
    let tex = tex_layouts();
    let font = &bundled_font();
    let mut found = String::new();
    for r in records("formulas.tsv") {
        let (id, style, formula) = (&r[0], &r[1], &r[2]);
        let style = match style.as_str() {
            "display" => Style::Display,
            "text" => Style::Text,
            s => panic!("{id}: unknown style {s}"),
        };
        let options = RenderOptions {
            style,
            ..Default::default()
        };
        let dl = render_latex(formula, font, &options)
            .unwrap_or_else(|e| panic!("{id}: {formula:?}: {e:?}"));
        let t = tex
            .get(id)
            .unwrap_or_else(|| panic!("{id} is not in tex.tsv; run scripts/layout/tex.py"));
        let ours = our_layout(&dl);
        if std::env::var("FORMULA_CORE_LAYOUT_SHOW").is_ok_and(|v| v.split(',').any(|v| v == id)) {
            eprintln!("{id}: {formula}\n  TeX:  {t:?}\n  ours: {ours:?}");
        }
        if let Some(diff) = compare(t, &ours) {
            writeln!(found, "{id}\t{diff}").unwrap();
        }
    }
    // The recorded differences, each with why (the last column), which an
    // update keeps.
    let file = data("differences.tsv");
    let mut why = BTreeMap::new();
    let mut recorded = String::new();
    for line in std::fs::read_to_string(&file).unwrap_or_default().lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let (diff, reason) = line.rsplit_once('\t').expect("differences.tsv: no reason");
        why.insert(
            diff.split('\t').next().unwrap().to_owned(),
            reason.to_owned(),
        );
        writeln!(recorded, "{diff}").unwrap();
    }
    if std::env::var_os("FORMULA_CORE_UPDATE_LAYOUT").is_some() {
        let mut out = String::from(
            "# Written by FORMULA_CORE_UPDATE_LAYOUT=1 cargo test -p formula-core --test layout:\n\
             # the formulas whose layout differs from TeX's (tex.tsv) by more than the\n\
             # tolerance. id; ours minus TeX's for the width, height and depth; the\n\
             # farthest a glyph and a rule are from TeX's; the glyphs and the rules only\n\
             # TeX's layout / only ours has (in em); and why, by hand (the reasons are\n\
             # in docs/mathjax-architecture.md, \"Checking the layout\").\n",
        );
        for line in found.lines() {
            let id = line.split('\t').next().unwrap();
            let reason = why.get(id).map_or("TODO", String::as_str);
            writeln!(out, "{line}\t{reason}").unwrap();
        }
        std::fs::write(&file, out).unwrap();
        return;
    }
    assert!(
        recorded == found,
        "the layout's differences from TeX changed; review them and rerun with \
         FORMULA_CORE_UPDATE_LAYOUT=1:\n{found}"
    );
    let todo: Vec<_> = why
        .iter()
        .filter(|(_, r)| !REASONS.contains(&r.as_str()))
        .collect();
    assert!(
        todo.is_empty(),
        "differences.tsv: say why with one of {REASONS:?}: {todo:?}"
    );
}

/// Why a layout differs from TeX's (see docs/mathjax-architecture.md,
/// "Checking the layout").
const REASONS: &[&str] = &[
    "operator-font",
    "bold-font",
    "xetex-gap-font",
    "rule-gap",
    "fraction-delimiters",
    "assembly",
    "brace",
    "xarrow",
    "rules",
    "rlap",
    "bigcirc",
    "sideset",
    "smallmatrix",
    "substack",
    "open",
];
