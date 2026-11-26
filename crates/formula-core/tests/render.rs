//! End-to-end rendering tests, which double as usage examples.
//!
//! Each case parses a formula, lays it out with the bundled Latin Modern Math
//! font and renders it to SVG through the public API only, exactly as an
//! application would. The output is compared byte for byte with
//! `tests/snapshots/<name>.svg`, so the snapshots also show what each case
//! looks like (GitHub previews them).
//!
//! After an intentional layout change, review the diff and regenerate:
//!
//! ```text
//! FORMULA_CORE_UPDATE_SNAPSHOTS=1 cargo test -p formula-core --test render
//! ```

use std::path::PathBuf;

use formula_core::{
    DisplayList, Item, MathFont, Overflow, RenderOptions, Style, bundled_font, render_latex,
    render_latex_segments, svg,
};

/// Renders `latex` and checks the SVG against `tests/snapshots/<name>.svg`.
fn check(name: &str, latex: &str, style: Style) -> DisplayList {
    check_with(
        name,
        latex,
        &RenderOptions {
            style,
            ..Default::default()
        },
    )
}

/// Like `check`, with all render options.
fn check_with(name: &str, latex: &str, options: &RenderOptions) -> DisplayList {
    // 1. Pick a font. The bundled one is what every platform binding uses.
    let font = bundled_font();
    // 2. Parse and lay out. The result is the platform-independent display list.
    let dl = render_latex(latex, font, options).expect("valid LaTeX");
    // 3. Render it. Platforms draw `dl.items` natively; tests use SVG.
    let actual = svg::to_svg(&dl, font, 48.0);

    let file: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "tests",
        "snapshots",
        &format!("{name}.svg"),
    ]
    .iter()
    .collect();
    if std::env::var_os("FORMULA_CORE_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&file, &actual).unwrap();
    } else {
        let expected = std::fs::read_to_string(&file).unwrap_or_else(|_| {
            panic!(
                "missing snapshot {}; run with FORMULA_CORE_UPDATE_SNAPSHOTS=1",
                file.display()
            )
        });
        assert!(
            actual == expected,
            "{name}: rendering of {latex:?} changed; review it and rerun with \
             FORMULA_CORE_UPDATE_SNAPSHOTS=1 if the change is intended"
        );
    }
    dl
}

#[test]
fn fraction() {
    let dl = check("fraction", r"\frac{a+b}{2}", Style::Display);
    assert!(
        dl.items.iter().any(|i| matches!(i, Item::Rule(_))),
        "fraction bar"
    );
}

#[test]
fn nested_fraction() {
    check(
        "nested_fraction",
        r"\frac{1}{1+\frac{1}{x}}",
        Style::Display,
    );
}

#[test]
fn scripts() {
    check("scripts", "x_1^2 + x_2^2 = r^2", Style::Text);
}

#[test]
fn script_sizes() {
    // Script and scriptscript styles use the font's 7 pt and 5 pt designs
    // (OpenType ssty), as TeX sets them in cmmi7 and cmmi5: each level gets
    // its own glyphs, not the text glyph scaled down.
    let dl = check("script_sizes", r"x^{x^{x}} + 2^{2^{2}}", Style::Text);
    let ids = |ch: char| -> Vec<u16> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) if g.codepoint == ch => Some(g.glyph_id),
                _ => None,
            })
            .collect()
    };
    for ch in ['\u{1D465}', '2'] {
        let ids = ids(ch);
        assert_eq!(ids.len(), 3);
        assert!(ids[0] != ids[1] && ids[1] != ids[2], "{ch}: {ids:?}");
    }
}

#[test]
fn nested_radicals() {
    // Each level picks a larger size variant of the radical sign from the font.
    let dl = check("nested_radicals", r"\sqrt{\sqrt{\sqrt{x}}}", Style::Display);
    let radical_ids: Vec<u16> = dl
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) if g.codepoint == '√' => Some(g.glyph_id),
            _ => None,
        })
        .collect();
    assert_eq!(radical_ids.len(), 3);
    assert!(
        radical_ids[0] != radical_ids[2],
        "outer radical uses a larger variant"
    );
}

#[test]
fn greek_and_operators() {
    check(
        "greek_and_operators",
        r"\alpha \cdot \beta \leq \infty",
        Style::Text,
    );
}

#[test]
fn euler_identity() {
    check("euler_identity", r"e^{i\pi} + 1 = 0", Style::Text);
}

#[test]
fn italic_overhang() {
    // Italic V draws past its advance width. Rule 17 adds its italic
    // correction, and the ink bounds cover whatever still sticks out.
    let dl = check("italic_overhang", "a + V", Style::Text);
    assert!(dl.ink_right >= dl.width);
}

fn count(dl: &DisplayList, ch: char) -> usize {
    dl.items
        .iter()
        .filter(|i| matches!(i, Item::Glyph(g) if g.codepoint == ch))
        .count()
}

#[test]
fn delimiters() {
    // \left and \right grow with their content and are centered on the math axis.
    check(
        "delimiters",
        r"\left( \frac{a}{b} \right) + \left[ \frac{1}{1+\frac{1}{x}} \right] + \left\langle a, b \right\rangle",
        Style::Display,
    );
}

#[test]
fn tall_delimiters() {
    // Taller than the font's largest parenthesis: built from a glyph assembly.
    let dl = check(
        "tall_delimiters",
        r"\left( \frac{\frac{\frac{\frac{a}{b}}{c}}{d}}{e} \right.",
        Style::Display,
    );
    assert!(count(&dl, '(') > 1, "assembled from several parts");
}

#[test]
fn big_delimiters() {
    check(
        "big_delimiters",
        r"\Bigg( \bigg[ \Big\{ \big( x \big) \Big\} \bigg] \Bigg)",
        Style::Text,
    );
}

#[test]
fn sum_with_limits() {
    // In display style the limits go above and below a larger operator.
    let dl = check(
        "sum_with_limits",
        r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}",
        Style::Display,
    );
    let sum = dl.items.iter().find_map(|i| match i {
        Item::Glyph(g) if g.codepoint == '∑' => Some(g),
        _ => None,
    });
    assert!(sum.is_some_and(|g| g.glyph_id != bundled_font().glyph('∑').unwrap().glyph_id));
}

#[test]
fn sum_inline() {
    // In text style the same scripts sit beside a normal-size operator.
    check(
        "sum_inline",
        r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}",
        Style::Text,
    );
}

#[test]
fn integral() {
    // Integrals keep their scripts at the side, even in display style.
    let dl = check(
        "integral",
        r"\int_0^\infty e^{-x^2} \, dx = \frac{\sqrt{\pi}}{2}",
        Style::Display,
    );
    // The slanted integral sign puts its subscript further left than its
    // superscript (OpenType italic correction on large operators).
    let x_of = |ch| {
        dl.items.iter().find_map(|i| match i {
            Item::Glyph(g) if g.codepoint == ch => Some(g.x),
            _ => None,
        })
    };
    assert!(x_of('0').unwrap() < x_of('∞').unwrap() - 0.3);
}

#[test]
fn limit() {
    check(
        "limit",
        r"\lim_{x \to 0} \frac{\sin x}{x} = 1",
        Style::Display,
    );
}

#[test]
fn operator_names() {
    check(
        "operator_names",
        r"\log_2 x + \operatorname{tr} A \leq \max_{i} a_i",
        Style::Text,
    );
}

#[test]
fn matrices() {
    check(
        "matrices",
        r"\begin{pmatrix} a & b \\ c & d \end{pmatrix} \begin{bmatrix} 1 & 0 & 0 \\ 0 & 1 & 0 \\ 0 & 0 & 1 \end{bmatrix} = \begin{vmatrix} a & b \\ c & d \end{vmatrix}",
        Style::Display,
    );
}

#[test]
fn small_matrix() {
    check(
        "small_matrix",
        r"A = \left( \begin{smallmatrix} a & b \\ c & d \end{smallmatrix} \right)",
        Style::Text,
    );
}

#[test]
fn cases() {
    check(
        "cases",
        r"|x| = \begin{cases} x & x \geq 0 \\ -x & x < 0 \end{cases}",
        Style::Display,
    );
}

#[test]
fn aligned() {
    // Relations line up across rows; `&=` keeps the space before `=`.
    check(
        "aligned",
        r"\begin{aligned} (a+b)^2 &= a^2 + 2ab + b^2 \\ &\leq 2(a^2 + b^2) \end{aligned}",
        Style::Display,
    );
}

#[test]
fn array() {
    check(
        "array",
        r"\begin{array}{lcr} a & b+c & d \\[4pt] ee & f & g+h \end{array}",
        Style::Display,
    );
}

#[test]
fn middle() {
    // \middle grows with \left and \right.
    let dl = check(
        "middle",
        r"\left\{ \frac{a}{b} \;\middle|\; a, b > 0 \right\}",
        Style::Display,
    );
    assert_eq!(count(&dl, '|'), 1);
}

#[test]
fn accents() {
    // Accents align with each letter's attachment point, so they lean with
    // italic letters, and rise over tall ones (TeX rule 12).
    check(
        "accents",
        r"\hat{x} + \hat{f} + \tilde{A} + \bar{y} + \vec{v} + \dot{x} + \ddot{x} + \check{c} + \breve{u} + \acute{a} + \grave{a} + \mathring{A}",
        Style::Text,
    );
}

#[test]
fn braced_accent_uses_the_glyph_attachment() {
    // `\hat{f}` is `\hat f`: the accent leans with the italic f.
    let render = |src| render_latex(src, bundled_font(), &RenderOptions::default()).unwrap();
    assert_eq!(render(r"\hat{f}"), render(r"\hat f"));
}

#[test]
fn accented_scripts() {
    // Scripts on an accented letter sit where they would without the accent
    // (tex.web §742): the hat does not push the 2 up, the g does not push
    // the i down.
    let dl = check(
        "accented_scripts",
        r"\hat{x}^2 + x^2, \quad \hat{g}_i + g_i, \quad \vec{v}_k^2",
        Style::Text,
    );
    let ys = |ch: char| -> Vec<f32> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) if g.codepoint == ch => Some(g.y),
                _ => None,
            })
            .collect()
    };
    let twos = ys('2');
    assert_eq!(twos[0], twos[1]);
    let is = ys('\u{1D456}');
    assert_eq!(is[0], is[1]);
}

#[test]
fn wide_accents() {
    // Fixed-size wide accents take the widest variant that is not wider than
    // the base (TeX rule 12), so they never overhang it on the left.
    let hat = render_latex(r"\widehat{xyz}", bundled_font(), &RenderOptions::default()).unwrap();
    assert!(hat.ink_left >= 0.0, "{}", hat.ink_left);
    check(
        "wide_accents",
        r"\widehat{xyz} + \widetilde{AB} + \overrightarrow{AB} + \overleftarrow{PQR} + \overleftrightarrow{XY}",
        Style::Text,
    );
}

#[test]
fn over_and_under() {
    check(
        "over_and_under",
        r"\overline{a + b} = \bar a + \bar b, \quad \underline{x_1 + x_2}, \quad \overbrace{a + b + \cdots + z}^{26} \quad \underbrace{1 + 1 + \cdots + 1}_{n}",
        Style::Display,
    );
}

#[test]
fn roots() {
    check(
        "roots",
        r"\sqrt[3]{x} + \sqrt[n]{1 + x^2} + \sqrt[10]{y}",
        Style::Display,
    );
}

#[test]
fn binomials_and_fractions() {
    check(
        "binomials_and_fractions",
        r"\binom{n}{k} = \frac{n!}{k!(n-k)!}, \quad \tbinom{n}{2}, \quad \dfrac{1}{2} \tfrac{1}{2}, \quad \genfrac{[}{]}{0pt}{}{a}{b}",
        Style::Display,
    );
}

#[test]
fn stacks() {
    check(
        "stacks",
        r"X \overset{def}{=} Y \stackrel{?}{=} Z, \quad \underset{x \in S}{\max} f(x)",
        Style::Display,
    );
}

/// The tops of the rules (radical overbars, overlines), in order.
fn rule_tops(dl: &DisplayList) -> Vec<f32> {
    dl.items
        .iter()
        .filter_map(|i| match i {
            Item::Rule(r) => Some(r.y),
            _ => None,
        })
        .collect()
}

#[test]
fn radical_heights_follow_content() {
    // Knuth's example (TeXbook chapter 18): each radical is sized to its own
    // content, so the overbars are at different heights. This is TeX's
    // behavior, not a bug; `radical_heights_with_struts` shows the fix.
    let dl = check(
        "radical_heights",
        r"\sqrt{a} + \sqrt{d} + \sqrt{y}",
        Style::Text,
    );
    let tops = rule_tops(&dl);
    assert_eq!(tops.len(), 3);
    assert!(tops[1] < tops[0], "d is taller than a");
}

#[test]
fn radical_heights_with_struts() {
    // \mathstrut gives every radical a parenthesis' height and depth.
    let dl = check(
        "radical_heights_with_struts",
        r"\sqrt{\mathstrut a} + \sqrt{\mathstrut d} + \sqrt{\mathstrut y}",
        Style::Text,
    );
    let tops = rule_tops(&dl);
    assert_eq!(tops.len(), 3);
    assert!(tops.iter().all(|t| *t == tops[0]), "{tops:?}");
}

#[test]
fn phantom_and_smash() {
    // \vphantom raises the overline over `a` to the one over `b`; \smash[b]
    // keeps y's descender from deepening its radical; \hphantom leaves space.
    let dl = check(
        "phantom_and_smash",
        r"\overline{\vphantom{b} a} + \overline{b}, \quad \sqrt{\smash[b]{y}} + \sqrt{a}, \quad a \hphantom{bc} d",
        Style::Text,
    );
    let tops = rule_tops(&dl);
    assert_eq!(tops.len(), 4);
    assert_eq!(tops[0], tops[1], "overlines aligned");
    // y and a are equally tall, but a dips 0.011 em below the baseline
    // (overshoot) while the smashed y has no depth at all, so the radicals
    // agree only up to half of that. (The unit tests check exact alignment
    // with a test font.)
    assert!(
        (tops[2] - tops[3]).abs() < 0.01,
        "radicals aligned: {tops:?}"
    );
}

fn display_width(max_width: f32, overflow: Overflow) -> RenderOptions {
    RenderOptions {
        style: Style::Display,
        max_width: Some(max_width),
        overflow,
    }
}

/// Baselines of the full-size glyphs, top to bottom.
fn baselines(dl: &DisplayList) -> Vec<f32> {
    let mut ys: Vec<f32> = dl
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) if g.scale == 1.0 => Some(g.y),
            _ => None,
        })
        .collect();
    ys.sort_by(f32::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    ys
}

#[test]
fn display_line_breaking() {
    // TeXbook chapter 19: broken before operators, continued lines start
    // with them, `+` lines indented a \qquad past the `=` column.
    let dl = check_with(
        "display_line_breaking",
        r"(a+b)^4 = a^4 + 4a^3 b + 6a^2 b^2 + 4ab^3 + b^4",
        &display_width(11.0, Overflow::Linebreak),
    );
    assert!(baselines(&dl).len() > 1);
    assert!(dl.width <= 11.0);
}

#[test]
fn forced_line_breaks() {
    // A top-level `\\` breaks the display; the relations line up.
    let dl = check(
        "forced_line_breaks",
        r"(a+b)^2 = a^2 + 2ab + b^2 \\ (a-b)^2 = a^2 - 2ab + b^2",
        Style::Display,
    );
    assert_eq!(baselines(&dl).len(), 2);
}

#[test]
fn display_scaled_to_fit() {
    let dl = check_with(
        "display_scaled_to_fit",
        r"(a+b)^4 = a^4 + 4a^3 b + 6a^2 b^2 + 4ab^3 + b^4",
        &display_width(9.0, Overflow::Scale),
    );
    assert!((dl.width - 9.0).abs() < 1e-4);
    // Shrunk as a whole, not broken.
    assert!(dl.items.iter().all(|i| match i {
        Item::Glyph(g) => g.scale < 1.0,
        Item::Rule(_) => true,
    }));
}

#[test]
fn inline_segments() {
    // In-line math is cut after top-level relations and binary operators
    // (TeXbook chapter 14) for the host's text engine to wrap.
    let segments = render_latex_segments(
        r"a + b = c \left( d + e \right) \allowbreak f",
        bundled_font(),
        &RenderOptions::default(),
    )
    .unwrap();
    let penalties: Vec<i32> = segments.iter().map(|s| s.penalty).collect();
    assert_eq!(penalties, [700, 500, 0, 10000]);
}

#[test]
fn parse_error() {
    // Errors carry a byte offset into the source for highlighting.
    let err = render_latex(r"\frac{a}", bundled_font(), &RenderOptions::default()).unwrap_err();
    assert_eq!(
        err,
        formula_core::Error::Parse {
            message: "expected an argument".into(),
            offset: 8
        }
    );
}
