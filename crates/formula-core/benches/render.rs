//! How long the public entry points take, with criterion: common formulas,
//! long ones (and how the time grows with the length), mhchem, documents,
//! line breaking, segments and the debug SVG. CI runs these on a pull
//! request and on its base, on the same machine, and fails where a
//! benchmark got slower beyond the threshold (`scripts/bench/compare.py`).
//!
//! ```bash
//! cargo bench -p formula-core --bench render
//! cargo bench -p formula-core --bench render -- mhchem   # one group
//! ```
//!
//! Every formula is checked to render before it is timed, so that a
//! benchmark never times an error.

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use formula_core::svg::to_svg;
use formula_core::{
    BUNDLED_FONT_DATA, OpenTypeMathFont, Overflow, RenderOptions, Style, bundled_font,
    render_document, render_latex, render_latex_segments,
};
use std::hint::black_box;
use std::time::Duration;

/// Formulas as people write them, from `testdata/layout/formulas.tsv` and
/// beyond: an id, the style, and the formula.
const COMMON: &[(&str, Style, &str)] = &[
    ("atom", Style::Text, "x"),
    ("inline-sum", Style::Text, r"a+b=c"),
    (
        "quadratic",
        Style::Display,
        r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}",
    ),
    (
        "gauss",
        Style::Display,
        r"\int_{-\infty}^{\infty}e^{-x^2}\,dx=\sqrt{\pi}",
    ),
    (
        "binomial",
        Style::Display,
        r"(x+y)^n=\sum_{k=0}^n\binom{n}{k}x^ky^{n-k}",
    ),
    (
        "stirling",
        Style::Display,
        r"n!\sim\sqrt{2\pi n}\left(\frac{n}{e}\right)^n",
    ),
    (
        "inline-cauchy-schwarz",
        Style::Text,
        r"\sum_{i=1}^n x_i^2\le\left(\sum_{i=1}^n|x_i|\right)^2",
    ),
    (
        "matrix",
        Style::Display,
        r"\det\begin{pmatrix}a&b\\c&d\end{pmatrix}=ad-bc",
    ),
    (
        "cases",
        Style::Display,
        r"|x|=\begin{cases}x&\text{if }x\ge0,\\-x&\text{otherwise.}\end{cases}",
    ),
    (
        "align",
        Style::Display,
        r"\begin{align}\nabla\cdot\mathbf{E}&=\frac{\rho}{\varepsilon_0}\label{gauss}\\\nabla\times\mathbf{B}-\frac{1}{c^2}\frac{\partial\mathbf{E}}{\partial t}&=\mu_0\mathbf{J}\end{align}",
    ),
    (
        "newcommand",
        Style::Display,
        r"\newcommand{\norm}[1]{\left\lVert#1\right\rVert}\norm{x+y}\le\norm{x}+\norm{y}",
    ),
    (
        "accents-fonts",
        Style::Text,
        r"\hat{\mathbf{v}}\cdot\vec{w}+\overline{z}\,\mathcal{F}\{\tilde f\}(\xi)\in\mathbb{C}",
    ),
];

/// mhchem's `\ce` and `\pu`, from the manual's examples: an id and the
/// formula.
const MHCHEM: &[(&str, &str)] = &[
    ("water", r"\ce{H2O}"),
    ("reaction", r"\ce{CO2 + C -> 2 CO}"),
    (
        "arrows-charges",
        r"\ce{Hg^2+ ->[I-] HgI2 ->[I-] [Hg^{II}I4]^2-}",
    ),
    ("equilibrium", r"\ce{CH3COOH + H2O <=>> CH3COO- + H3O+}"),
    ("states", r"\ce{Zn^2+ + 2OH- -> Zn(OH)2 v}"),
    ("isotope", r"\ce{^{227}_{90}Th+}"),
    ("units", r"\pu{75.3 J // mol K}"),
    ("mixed", r"C_p[\ce{H2O(l)}] = \pu{75.3 J // mol K}"),
];

/// The lengths at which a long formula is timed: the time should grow in
/// proportion to them.
const LENGTHS: [usize; 3] = [10, 100, 1000];

/// A sum of `n` subscripted terms.
fn sum(n: usize) -> String {
    (1..=n)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join("+")
}

/// An `n` by `n` matrix.
fn matrix(n: usize) -> String {
    let rows: Vec<String> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| format!("x_{{{i}{j}}}"))
                .collect::<Vec<_>>()
                .join("&")
        })
        .collect();
    format!(r"\begin{{pmatrix}}{}\end{{pmatrix}}", rows.join(r"\\"))
}

/// An `align` of `n` numbered rows.
fn align(n: usize) -> String {
    let rows: Vec<String> = (0..n)
        .map(|i| format!(r"f_{{{i}}}(x)&=\frac{{x^{{{i}}}}}{{{i}!}}+\sqrt{{x+{i}}}"))
        .collect();
    format!(r"\begin{{align}}{}\end{{align}}", rows.join(r"\\"))
}

/// A continued fraction `n` deep (nesting, not length).
fn continued_fraction(n: usize) -> String {
    format!("{}x{}", r"1+\cfrac{1}{".repeat(n), "}".repeat(n))
}

/// A reaction of `n` steps.
fn reaction(n: usize) -> String {
    format!(
        r"\ce{{{}H2CO3}}",
        "2 H2O + CO2 <=>[cat.] H2CO3 -> ".repeat(n)
    )
}

fn options(style: Style) -> RenderOptions {
    RenderOptions {
        style,
        ..RenderOptions::default()
    }
}

fn mhchem_options() -> RenderOptions {
    RenderOptions {
        style: Style::Display,
        packages: vec!["mhchem".into()],
        ..RenderOptions::default()
    }
}

/// `latex` rendered once, to fail before timing an error.
fn check(name: &str, latex: &str, options: &RenderOptions) {
    if let Err(e) = render_latex(latex, bundled_font(), options) {
        panic!("benchmark {name} does not render: {e}");
    }
}

/// What every formula pays: parsing the font (once per host) and setting
/// up the TeX parser and its packages (once per call).
fn setup(c: &mut Criterion) {
    let mut group = c.benchmark_group("setup");
    group.bench_function("font", |b| {
        b.iter(|| OpenTypeMathFont::from_bytes(black_box(BUNDLED_FONT_DATA)).unwrap())
    });
    let font = bundled_font();
    let text = options(Style::Text);
    group.bench_function("empty", |b| {
        b.iter(|| render_latex(black_box(""), font, &text).unwrap())
    });
    let all = RenderOptions {
        packages: ["mhchem", "physics", "bussproofs", "cases", "empheq"]
            .map(String::from)
            .to_vec(),
        ..options(Style::Text)
    };
    group.bench_function("empty-with-packages", |b| {
        b.iter(|| render_latex(black_box(""), font, &all).unwrap())
    });
    group.finish();
}

fn common(c: &mut Criterion) {
    let mut group = c.benchmark_group("common");
    let font = bundled_font();
    for &(id, style, latex) in COMMON {
        let options = options(style);
        check(id, latex, &options);
        group.bench_function(id, |b| {
            b.iter(|| render_latex(black_box(latex), font, &options).unwrap())
        });
    }
    group.finish();
}

/// A long formula: its name, what writes it at a length, and the lengths.
type Shape = (&'static str, fn(usize) -> String, &'static [usize]);

fn long(c: &mut Criterion) {
    let font = bundled_font();
    let shapes: [Shape; 4] = [
        ("sum", sum, &LENGTHS),
        // n² cells.
        ("matrix", matrix, &[3, 10, 30]),
        ("align", align, &[10, 100, 300]),
        // Bounded by the nesting limit.
        ("continued-fraction", continued_fraction, &[10, 50, 200]),
    ];
    for (name, make, lengths) in shapes {
        let mut group = c.benchmark_group(format!("long/{name}"));
        let options = options(Style::Display);
        for &n in lengths {
            let latex = make(n);
            check(&format!("long/{name}/{n}"), &latex, &options);
            group.throughput(Throughput::Bytes(latex.len() as u64));
            group.bench_with_input(BenchmarkId::from_parameter(n), &latex, |b, latex| {
                b.iter(|| render_latex(black_box(latex), font, &options).unwrap())
            });
        }
        group.finish();
    }
}

fn mhchem(c: &mut Criterion) {
    let font = bundled_font();
    let options = mhchem_options();
    let mut group = c.benchmark_group("mhchem");
    for &(id, latex) in MHCHEM {
        check(id, latex, &options);
        group.bench_function(id, |b| {
            b.iter(|| render_latex(black_box(latex), font, &options).unwrap())
        });
    }
    group.finish();
    let mut group = c.benchmark_group("mhchem/reaction-steps");
    for n in [10, 30, 100] {
        let latex = reaction(n);
        check(&format!("mhchem/reaction-steps/{n}"), &latex, &options);
        group.throughput(Throughput::Bytes(latex.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(n), &latex, |b, latex| {
            b.iter(|| render_latex(black_box(latex), font, &options).unwrap())
        });
    }
    group.finish();
}

/// A document's formulas, sharing definitions, labels and the equation
/// counter, with references back and forward.
fn document(c: &mut Criterion) {
    let font = bundled_font();
    let mut formulas: Vec<(String, Style)> = vec![(
        r"\newcommand{\R}{\mathbb{R}}\def\abs#1{\left|#1\right|}".into(),
        Style::Text,
    )];
    for i in 0..50 {
        let next = i + 1;
        formulas.push((
            format!(r"\begin{{equation}}\abs{{x_{{{i}}}}}\le\sum_{{k\in\R}}\frac{{1}}{{k^{{{i}}}}}\label{{e{i}}}\end{{equation}}"),
            Style::Display,
        ));
        formulas.push((
            format!(r"\text{{by }}\eqref{{e{i}}}\text{{ and }}\eqref{{e{next}}}"),
            Style::Text,
        ));
    }
    formulas.push((
        r"\begin{equation}0\label{e50}\end{equation}".into(),
        Style::Display,
    ));
    let formulas: Vec<(&str, Style)> = formulas.iter().map(|(l, s)| (l.as_str(), *s)).collect();
    let options = RenderOptions::default();
    for (i, result) in render_document(&formulas, font, &options)
        .iter()
        .enumerate()
    {
        if let Err(e) = result {
            panic!("formula {i} of the document does not render: {e}");
        }
    }
    let mut group = c.benchmark_group("document");
    group.throughput(Throughput::Elements(formulas.len() as u64));
    group.bench_function("references", |b| {
        b.iter(|| render_document(black_box(&formulas), font, &options))
    });
    group.finish();
}

/// What a host does with a formula besides rendering it: breaking it into
/// lines, cutting it into segments, and the debug SVG.
fn output(c: &mut Criterion) {
    let font = bundled_font();
    let latex = sum(200);
    let mut group = c.benchmark_group("output");
    let broken = RenderOptions {
        style: Style::Display,
        max_width: Some(30.0),
        overflow: Overflow::Linebreak,
        ..RenderOptions::default()
    };
    check("output/linebreak", &latex, &broken);
    group.bench_function("linebreak", |b| {
        b.iter(|| render_latex(black_box(&latex), font, &broken).unwrap())
    });
    let scaled = RenderOptions {
        overflow: Overflow::Scale,
        ..broken.clone()
    };
    group.bench_function("scale", |b| {
        b.iter(|| render_latex(black_box(&latex), font, &scaled).unwrap())
    });
    let text = options(Style::Text);
    group.bench_function("segments", |b| {
        b.iter(|| render_latex_segments(black_box(&latex), font, &text).unwrap())
    });
    let list = render_latex(&latex, font, &text).unwrap();
    group.bench_function("svg", |b| b.iter(|| to_svg(black_box(&list), font, 16.0)));
    group.finish();
}

/// Short enough to run in CI twice (the pull request and its base) in a
/// few minutes; the command line's `--warm-up-time` and
/// `--measurement-time` override them.
fn config() -> Criterion {
    Criterion::default()
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(3))
}

criterion_group! {
    name = benches;
    config = config();
    targets = setup, common, long, mhchem, document, output
}
criterion_main!(benches);
