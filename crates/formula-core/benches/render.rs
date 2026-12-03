//! How much work the public entry points do, counted in instructions by
//! Callgrind (gungraun): common formulas, long ones (and how the count
//! grows with the length), mhchem, a document, line breaking, segments,
//! incremental live editing, the debug SVG, and the binary tape & outlines
//! bindings hand over. An instruction count is the same from run to run,
//! unlike a time, so a small regression shows. CI counts them on a pull
//! request and on its base and fails where one grew by more than 1%.
//!
//! It needs Valgrind and gungraun-runner of the gungraun version in
//! Cargo.toml:
//!
//! ```bash
//! cargo install gungraun-runner --version 0.18.2 --locked
//! cargo bench -p formula-core --bench render
//! ```
//!
//! Each benchmark renders its formula once in its setup, which is not
//! counted: that checks it renders (an error panics) and warms what a
//! host's later formulas find warm (the bundled font). The count is then
//! of the second rendering.

// gungraun's macros write paths that the workspace's lints call needless.
#![allow(unused_qualifications)]

use formula_core::svg::to_svg;
use formula_core::{
    BUNDLED_FONT_DATA, Edit, MathMode, OpenTypeMathFont, Overflow, RenderOptions, RenderTape,
    Segment, Session, SessionOpts, Snapshot, Style, bundled_font, render_document, render_latex,
    render_latex_segments,
};
use gungraun::{library_benchmark, library_benchmark_group, main};
use std::hint::black_box;

/// `options` with `style`.
fn style(style: Style, options: RenderOptions) -> RenderOptions {
    RenderOptions { style, ..options }
}

fn display() -> RenderOptions {
    style(Style::Display, RenderOptions::default())
}

fn text() -> RenderOptions {
    style(Style::Text, RenderOptions::default())
}

fn mhchem() -> RenderOptions {
    RenderOptions {
        packages: vec!["mhchem".into()],
        ..display()
    }
}

/// The formula and its options, rendered once (see the module's docs).
fn rendered(latex: String, options: RenderOptions) -> (String, RenderOptions) {
    if let Err(e) = render_latex(&latex, &bundled_font(), &options) {
        panic!("{latex} does not render: {e}");
    }
    (latex, options)
}

fn render(input: (String, RenderOptions)) -> Snapshot {
    let (latex, options) = input;
    black_box(render_latex(black_box(&latex), &bundled_font(), &options).unwrap())
}

// What every formula pays: parsing the font (`bundled_font`, once per
// call) and setting up the engine and its packages (`empty`).
#[library_benchmark]
fn font() -> OpenTypeMathFont<'static> {
    black_box(OpenTypeMathFont::from_bytes(black_box(BUNDLED_FONT_DATA)).unwrap())
}

#[library_benchmark]
#[bench::empty(args = ("".into(), text()), setup = rendered)]
#[bench::empty_with_packages(
    args = (
        "".into(),
        RenderOptions {
            packages: ["mhchem", "physics", "bussproofs", "cases", "empheq"]
                .map(String::from)
                .to_vec(),
            ..text()
        },
    ),
    setup = rendered
)]
fn setup(input: (String, RenderOptions)) -> Snapshot {
    render(input)
}

// Formulas as people write them, from `testdata/layout/formulas.tsv` and
// beyond.
#[library_benchmark]
#[bench::atom(args = ("x".into(), text()), setup = rendered)]
#[bench::inline_sum(args = ("a+b=c".into(), text()), setup = rendered)]
#[bench::quadratic(args = (r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}".into(), display()), setup = rendered)]
#[bench::gauss(
    args = (r"\int_{-\infty}^{\infty}e^{-x^2}\,dx=\sqrt{\pi}".into(), display()),
    setup = rendered
)]
#[bench::binomial(
    args = (r"(x+y)^n=\sum_{k=0}^n\binom{n}{k}x^ky^{n-k}".into(), display()),
    setup = rendered
)]
#[bench::stirling(
    args = (r"n!\sim\sqrt{2\pi n}\left(\frac{n}{e}\right)^n".into(), display()),
    setup = rendered
)]
#[bench::inline_cauchy_schwarz(
    args = (r"\sum_{i=1}^n x_i^2\le\left(\sum_{i=1}^n|x_i|\right)^2".into(), text()),
    setup = rendered
)]
#[bench::matrix(
    args = (r"\det\begin{pmatrix}a&b\\c&d\end{pmatrix}=ad-bc".into(), display()),
    setup = rendered
)]
#[bench::cases(
    args = (
        r"|x|=\begin{cases}x&\text{if }x\ge0,\\-x&\text{otherwise.}\end{cases}".into(),
        display(),
    ),
    setup = rendered
)]
#[bench::align(
    args = (
        r"\begin{align}\nabla\cdot\mathbf{E}&=\frac{\rho}{\varepsilon_0}\label{gauss}\\\nabla\times\mathbf{B}-\frac{1}{c^2}\frac{\partial\mathbf{E}}{\partial t}&=\mu_0\mathbf{J}\end{align}".into(),
        display(),
    ),
    setup = rendered
)]
#[bench::newcommand(
    args = (
        r"\newcommand{\norm}[1]{\left\lVert#1\right\rVert}\norm{x+y}\le\norm{x}+\norm{y}".into(),
        display(),
    ),
    setup = rendered
)]
#[bench::accents_fonts(
    args = (
        r"\hat{\mathbf{v}}\cdot\vec{w}+\overline{z}\,\mathcal{F}\{\tilde f\}(\xi)\in\mathbb{C}".into(),
        text(),
    ),
    setup = rendered
)]
fn common(input: (String, RenderOptions)) -> Snapshot {
    render(input)
}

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

fn sum_input(n: usize) -> (String, RenderOptions) {
    rendered(sum(n), display())
}

fn matrix_input(n: usize) -> (String, RenderOptions) {
    rendered(matrix(n), display())
}

fn align_input(n: usize) -> (String, RenderOptions) {
    rendered(align(n), display())
}

fn continued_fraction_input(n: usize) -> (String, RenderOptions) {
    rendered(continued_fraction(n), display())
}

// Long formulas at three lengths each: the count should grow in
// proportion to the length.
#[library_benchmark]
#[benches::sum(args = [10, 100, 1000], setup = sum_input)]
// n² cells.
#[benches::matrix(args = [3, 10, 30], setup = matrix_input)]
#[benches::align(args = [10, 100, 300], setup = align_input)]
// Bounded by the nesting limit.
#[benches::continued_fraction(args = [10, 50, 200], setup = continued_fraction_input)]
fn long(input: (String, RenderOptions)) -> Snapshot {
    render(input)
}

// mhchem's `\ce` and `\pu`, from the manual's examples.
#[library_benchmark]
#[bench::water(args = (r"\ce{H2O}".into(), mhchem()), setup = rendered)]
#[bench::reaction(args = (r"\ce{CO2 + C -> 2 CO}".into(), mhchem()), setup = rendered)]
#[bench::arrows_charges(
    args = (r"\ce{Hg^2+ ->[I-] HgI2 ->[I-] [Hg^{II}I4]^2-}".into(), mhchem()),
    setup = rendered
)]
#[bench::equilibrium(
    args = (r"\ce{CH3COOH + H2O <=>> CH3COO- + H3O+}".into(), mhchem()),
    setup = rendered
)]
#[bench::states(args = (r"\ce{Zn^2+ + 2OH- -> Zn(OH)2 v}".into(), mhchem()), setup = rendered)]
#[bench::isotope(args = (r"\ce{^{227}_{90}Th+}".into(), mhchem()), setup = rendered)]
#[bench::units(args = (r"\pu{75.3 J // mol K}".into(), mhchem()), setup = rendered)]
#[bench::mixed(
    args = (r"C_p[\ce{H2O(l)}] = \pu{75.3 J // mol K}".into(), mhchem()),
    setup = rendered
)]
fn chemistry(input: (String, RenderOptions)) -> Snapshot {
    render(input)
}

fn reaction_input(n: usize) -> (String, RenderOptions) {
    rendered(reaction(n), mhchem())
}

// A reaction of 10, 30 and 100 steps.
#[library_benchmark]
#[benches::steps(args = [10, 30, 100], setup = reaction_input)]
fn reaction_steps(input: (String, RenderOptions)) -> Snapshot {
    render(input)
}

/// A document's 102 formulas, sharing definitions, labels and the
/// equation counter, with references back and forward, rendered once.
fn document_input() -> Vec<(String, Style)> {
    let mut formulas: Vec<(String, Style)> = vec![(
        r"\newcommand{\R}{\mathbb{R}}\def\abs#1{\left|#1\right|}".into(),
        Style::Text,
    )];
    for i in 0..50 {
        let next = i + 1;
        formulas.push((
            format!(
                r"\begin{{equation}}\abs{{x_{{{i}}}}}\le\sum_{{k\in\R}}\frac{{1}}{{k^{{{i}}}}}\label{{e{i}}}\end{{equation}}"
            ),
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
    let borrowed: Vec<(&str, Style)> = formulas.iter().map(|(l, s)| (l.as_str(), *s)).collect();
    let results = render_document(&borrowed, &bundled_font(), &RenderOptions::default());
    for (i, result) in results.iter().enumerate() {
        if let Err(e) = result {
            panic!("formula {i} of the document does not render: {e}");
        }
    }
    formulas
}

#[library_benchmark]
#[bench::references(setup = document_input)]
fn document(formulas: Vec<(String, Style)>) -> usize {
    let borrowed: Vec<(&str, Style)> = formulas.iter().map(|(l, s)| (l.as_str(), *s)).collect();
    let results = render_document(
        black_box(&borrowed),
        &bundled_font(),
        &RenderOptions::default(),
    );
    black_box(results.len())
}

/// A sum of 200 terms, broken at 30 em or scaled to it.
fn output_input(overflow: Overflow) -> (String, RenderOptions) {
    let options = RenderOptions {
        max_width: Some(30.0),
        overflow,
        ..display()
    };
    rendered(sum(200), options)
}

// What a host does with a formula besides rendering it: breaking it into
// lines or scaling it, cutting it into segments, and the debug SVG.
#[library_benchmark]
#[bench::linebreak(args = (Overflow::Linebreak), setup = output_input)]
#[bench::scale(args = (Overflow::Scale), setup = output_input)]
fn output(input: (String, RenderOptions)) -> Snapshot {
    render(input)
}

fn segments_input() -> String {
    let latex = sum(200);
    render_latex_segments(&latex, &bundled_font(), &text()).unwrap();
    latex
}

#[library_benchmark]
#[bench::sum(setup = segments_input)]
fn segments(latex: String) -> Vec<Segment> {
    black_box(render_latex_segments(black_box(&latex), &bundled_font(), &text()).unwrap())
}

fn svg_input() -> Snapshot {
    let snap = render_latex(&sum(200), &bundled_font(), &text()).unwrap();
    to_svg(&snap, &bundled_font(), 16.0);
    snap
}

#[library_benchmark]
#[bench::sum(setup = svg_input)]
fn svg(snap: Snapshot) -> String {
    black_box(to_svg(black_box(&snap), &bundled_font(), 16.0))
}

// The binary render tape (`FCTP`) a binding hands over.
#[library_benchmark]
#[bench::sum(setup = svg_input)]
fn packed(snap: Snapshot) -> Vec<u8> {
    black_box(black_box(&snap).encode_tape())
}

fn outlines_input() -> RenderTape {
    let tape = svg_input().emit_tape();
    let _ = tape.encode_outlines(&bundled_font());
    tape
}

// The outlines (`FCGO`) of a tape's distinct shapes, packed.
#[library_benchmark]
#[bench::sum(setup = outlines_input)]
fn outlines(tape: RenderTape) -> Vec<u8> {
    black_box(black_box(&tape).encode_outlines(&bundled_font()))
}

fn incremental_input() -> (Session, usize) {
    let expr = (0..100)
        .map(|i| format!(r"\frac{{x_{{{i}}} + 1}}{{2 + {i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let mid = expr.len() / 2;
    let pos = mid + expr[mid..].find("+ 1}").expect("numerator brace") + 3;
    let session = Session::with_text(
        &expr,
        SessionOpts {
            mode: MathMode::Disp,
            cache_limit: 4096,
        },
    );
    (session, pos)
}

fn cold_compile_input() -> String {
    let expr = (0..100)
        .map(|i| format!(r"\frac{{x_{{{i}}} + 1}}{{2 + {i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let _ = formula_core::compile_math(&expr, MathMode::Disp);
    expr
}

#[library_benchmark]
#[bench::edit_100_fractions(setup = incremental_input)]
fn incremental((mut session, pos): (Session, usize)) -> usize {
    let _ = session.edit(black_box(Edit {
        delete: pos..pos,
        insert: " + 1",
    }));
    black_box(session.snapshot().emit_tape().count())
}

#[library_benchmark]
#[bench::compile_100_fractions(setup = cold_compile_input)]
fn session_cold(expr: String) -> usize {
    black_box(
        formula_core::compile_math(black_box(&expr), MathMode::Disp)
            .emit_tape()
            .count(),
    )
}

library_benchmark_group!(
    name = benches,
    benchmarks = [
        font,
        setup,
        common,
        long,
        chemistry,
        reaction_steps,
        document,
        output,
        segments,
        svg,
        packed,
        outlines,
        incremental,
        session_cold
    ]
);

main!(library_benchmark_groups = benches);
