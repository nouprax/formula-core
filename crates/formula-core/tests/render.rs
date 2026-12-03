//! End-to-end rendering tests, which double as usage examples.
//!
//! Each case parses a formula, lays it out with the bundled New Computer
//! Modern Math font and renders it to SVG through the public API only, exactly as an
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
    Color, Error, FlatOp, IR_VERSION, MathFont, Overflow, PaintToken, PathCmd, PathVerb,
    RenderOptions, Snapshot, Style, TagMode, TagSide, bundled_font, em_add, em_to_f32, svg,
};

#[derive(Debug, Clone, PartialEq)]
struct Glyph {
    glyph_id: u16,
    codepoint: char,
    x: f32,
    y: f32,
    scale: f32,
    color: Option<Color>,
}

#[derive(Debug, Clone, PartialEq)]
struct Rule {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    color: Option<Color>,
}

#[derive(Debug, Clone, PartialEq)]
struct Path {
    commands: Vec<PathCmd>,
    color: Option<Color>,
}

impl Path {
    fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let mut out: Option<(f32, f32, f32, f32)> = None;
        let mut add = |x: f32, y: f32| {
            let b = out.get_or_insert((x, y, x, y));
            *b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
        };
        for c in &self.commands {
            match *c {
                PathCmd::MoveTo(x, y) | PathCmd::LineTo(x, y) => add(x, y),
                PathCmd::QuadTo(a, b, x, y) => {
                    add(a, b);
                    add(x, y);
                }
                PathCmd::CubicTo(a, b, c, d, x, y) => {
                    add(a, b);
                    add(c, d);
                    add(x, y);
                }
                PathCmd::Close => {}
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Item {
    Glyph(Glyph),
    Rule(Rule),
    Path(Path),
}

#[derive(Debug, Clone, PartialEq)]
struct Tag {
    text: String,
    number: Option<u32>,
    reference: String,
    label: Option<String>,
    x: f32,
    y: f32,
    width: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct Link {
    label: String,
    defined: bool,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

#[derive(Debug, Clone)]
struct DisplayList {
    snapshot: Snapshot,
    width: f32,
    ascent: f32,
    descent: f32,
    ink_left: f32,
    ink_right: f32,
    items: Vec<Item>,
    tags: Vec<Tag>,
    links: Vec<Link>,
}

impl PartialEq for DisplayList {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.ascent == other.ascent
            && self.descent == other.descent
            && self.ink_left == other.ink_left
            && self.ink_right == other.ink_right
            && self.items == other.items
            && self.tags == other.tags
            && self.links == other.links
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Rendered {
    list: DisplayList,
    error: Option<Error>,
}

#[derive(Debug, Clone, PartialEq)]
struct Segment {
    list: DisplayList,
    penalty: i32,
    glue_after: f32,
    pre_break: Option<DisplayList>,
}

fn paint_to_color(ink: PaintToken) -> Option<Color> {
    match ink {
        PaintToken::Inherit => None,
        PaintToken::Semantic(slot) => {
            let (r, g, b, a) = slot.default_channels();
            Some(Color { r, g, b, a })
        }
        PaintToken::FixedSrgb(r, g, b, a) => Some(Color { r, g, b, a }),
    }
}

fn slot_styled_char(codepoint: u32, slot: formula_core::FontSlot) -> char {
    use formula_core::{
        FontSlot,
        variants::{Variant, styled},
    };
    let raw = char::from_u32(codepoint).unwrap_or('\0');
    match slot {
        FontSlot::MainRegular
        | FontSlot::Size1Regular
        | FontSlot::Size2Regular
        | FontSlot::Size3Regular
        | FontSlot::Size4Regular
        | FontSlot::TextFallback => raw,
        FontSlot::MainBold => styled(raw, Variant::Bold),
        FontSlot::MainItalic | FontSlot::MathItalic => styled(raw, Variant::Italic),
        FontSlot::MainBoldItalic | FontSlot::MathBoldItalic => styled(raw, Variant::BoldItalic),
        FontSlot::AmsRegular => styled(raw, Variant::DoubleStruck),
        FontSlot::CalRegular | FontSlot::ScriptRegular => styled(raw, Variant::Script),
        FontSlot::CalBold => styled(raw, Variant::BoldScript),
        FontSlot::FrakRegular => styled(raw, Variant::Fraktur),
        FontSlot::FrakBold => styled(raw, Variant::BoldFraktur),
        FontSlot::SansRegular => styled(raw, Variant::SansSerif),
        FontSlot::SansBold => styled(raw, Variant::SansSerifBold),
        FontSlot::SansItalic => styled(raw, Variant::SansSerifItalic),
        FontSlot::MonoRegular => styled(raw, Variant::Monospace),
    }
}

fn project_snapshot(snapshot: Snapshot) -> DisplayList {
    let tape = snapshot.emit_tape();
    let steps = tape.steps();
    let mut items = Vec::with_capacity(tape.count());
    for cmd in tape.as_slice() {
        let color = paint_to_color(cmd.ink);
        match cmd.op {
            FlatOp::DrawChar => items.push(Item::Glyph(Glyph {
                glyph_id: cmd.shape_id,
                codepoint: slot_styled_char(cmd.codepoint, cmd.slot),
                x: em_to_f32(cmd.u),
                y: -em_to_f32(cmd.v),
                scale: em_to_f32(cmd.scale),
                color,
            })),
            FlatOp::FillRect => {
                let width = em_to_f32(cmd.width);
                let height = em_to_f32(em_add(cmd.ascent, cmd.descent));
                if width > 0.0 && height > 0.0 {
                    items.push(Item::Rule(Rule {
                        x: em_to_f32(cmd.u),
                        y: -em_to_f32(em_add(cmd.v, cmd.ascent)),
                        width,
                        height,
                        color,
                    }));
                }
            }
            FlatOp::StrokeRect => {
                let x = em_to_f32(cmd.u);
                let y = -em_to_f32(em_add(cmd.v, cmd.ascent));
                let w = em_to_f32(cmd.width);
                let h = em_to_f32(em_add(cmd.ascent, cmd.descent));
                let th = em_to_f32(cmd.thickness);
                let sides = if cmd.dir_mask == 0 {
                    0x0F
                } else {
                    cmd.dir_mask
                };
                if th > 0.0 {
                    if (sides & 0x01) != 0 && w > 0.0 {
                        items.push(Item::Rule(Rule {
                            x,
                            y,
                            width: w,
                            height: th,
                            color,
                        }));
                    }
                    if (sides & 0x04) != 0 && w > 0.0 {
                        items.push(Item::Rule(Rule {
                            x,
                            y: y + h - th,
                            width: w,
                            height: th,
                            color,
                        }));
                    }
                    if (sides & 0x08) != 0 && h > 0.0 {
                        items.push(Item::Rule(Rule {
                            x,
                            y,
                            width: th,
                            height: h,
                            color,
                        }));
                    }
                    if (sides & 0x02) != 0 && h > 0.0 {
                        items.push(Item::Rule(Rule {
                            x: x + w - th,
                            y,
                            width: th,
                            height: h,
                            color,
                        }));
                    }
                }
            }
            FlatOp::FillContour => {
                let start = cmd.step_start as usize;
                let end = start
                    .saturating_add(cmd.step_count as usize)
                    .min(steps.len());
                if start < end {
                    let mut commands = Vec::with_capacity(end - start);
                    for st in &steps[start..end] {
                        let px = |u: i32| em_to_f32(u);
                        let py = |v: i32| -em_to_f32(v);
                        commands.push(match st.verb {
                            PathVerb::MoveTo => PathCmd::MoveTo(px(st.u), py(st.v)),
                            PathVerb::LineTo => PathCmd::LineTo(px(st.u), py(st.v)),
                            PathVerb::QuadTo => {
                                PathCmd::QuadTo(px(st.u1), py(st.v1), px(st.u), py(st.v))
                            }
                            PathVerb::CubicTo => PathCmd::CubicTo(
                                px(st.u1),
                                py(st.v1),
                                px(st.u2),
                                py(st.v2),
                                px(st.u),
                                py(st.v),
                            ),
                            PathVerb::Close => PathCmd::Close,
                        });
                    }
                    items.push(Item::Path(Path { commands, color }));
                }
            }
            _ => {}
        }
    }
    let tags = tape
        .marks()
        .iter()
        .map(|m| Tag {
            text: m.text.clone(),
            number: m.number,
            reference: m.reference.clone(),
            label: m.label.clone(),
            x: em_to_f32(m.u),
            y: -em_to_f32(m.v),
            width: em_to_f32(m.width),
        })
        .collect();
    let links = tape
        .links()
        .iter()
        .map(|l| Link {
            label: l.label.clone(),
            defined: l.defined,
            x: em_to_f32(l.u),
            y: -em_to_f32(em_add(l.v, l.ascent)),
            width: em_to_f32(l.width),
            height: em_to_f32(em_add(l.ascent, l.descent)),
        })
        .collect();
    DisplayList {
        width: em_to_f32(tape.bounds.width),
        ascent: em_to_f32(tape.bounds.ascent),
        descent: em_to_f32(tape.bounds.descent),
        ink_left: em_to_f32(tape.ink_start),
        ink_right: em_to_f32(tape.ink_end),
        snapshot,
        items,
        tags,
        links,
    }
}

fn render_latex(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<DisplayList, Error> {
    formula_core::render_latex(latex, font, options).map(project_snapshot)
}

fn render_latex_recover(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<Rendered, Error> {
    formula_core::render_latex_recover(latex, font, options).map(|r| Rendered {
        list: project_snapshot(r.snapshot),
        error: r.error,
    })
}

fn render_document(
    formulas: &[(&str, Style)],
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Vec<Result<DisplayList, Error>> {
    formula_core::render_document(formulas, font, options)
        .into_iter()
        .map(|r| r.map(project_snapshot))
        .collect()
}

fn render_document_recover(
    formulas: &[(&str, Style)],
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Vec<Result<Rendered, Error>> {
    formula_core::render_document_recover(formulas, font, options)
        .into_iter()
        .map(|r| {
            r.map(|r| Rendered {
                list: project_snapshot(r.snapshot),
                error: r.error,
            })
        })
        .collect()
}

fn render_latex_segments(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<Vec<Segment>, Error> {
    formula_core::render_latex_segments(latex, font, options).map(|segs| {
        segs.into_iter()
            .map(|s| Segment {
                list: project_snapshot(s.snapshot),
                penalty: s.penalty,
                glue_after: s.glue_after,
                pre_break: s.pre_break.map(project_snapshot),
            })
            .collect()
    })
}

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
    let font = &bundled_font();
    // 2. Parse and lay out into a Composition IR snapshot.
    let dl = render_latex(latex, font, options).expect("valid LaTeX");
    // 3. Render it. Platforms draw `dl.snapshot.emit_tape()` natively; tests use SVG.
    let actual = svg::to_svg(&dl.snapshot, font, 48.0);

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
    let paren_parts = dl
        .items
        .iter()
        .filter(|i| matches!(i, Item::Glyph(g) if matches!(g.codepoint, '(' | '⎛' | '⎜' | '⎝')))
        .count();
    assert!(paren_parts > 1, "assembled from several parts");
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
    let render = |src| render_latex(src, &bundled_font(), &RenderOptions::default()).unwrap();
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
    let hat = render_latex(r"\widehat{xyz}", &bundled_font(), &RenderOptions::default()).unwrap();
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
        ..Default::default()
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
        Item::Rule(_) | Item::Path(_) => true,
    }));
}

#[test]
fn inline_segments() {
    // In-line math is cut after top-level relations and binary operators
    // (TeXbook chapter 14) for the host's text engine to wrap.
    let segments = render_latex_segments(
        r"a + b = c \left( d + e \right) \allowbreak f",
        &bundled_font(),
        &RenderOptions::default(),
    )
    .unwrap();
    let penalties: Vec<i32> = segments.iter().map(|s| s.penalty).collect();
    assert_eq!(penalties, [700, 500, 0, 10000]);
}

#[test]
fn modular_break_points() {
    // amsmath's \pmod, \pod and \mod start with \allowbreak, and \bmod
    // has \penalty900 after the operator: in-line break points.
    let penalties = |src: &str| -> Vec<i32> {
        render_latex_segments(src, &bundled_font(), &RenderOptions::default())
            .unwrap()
            .iter()
            .map(|s| s.penalty)
            .collect()
    };
    assert_eq!(penalties(r"a \pmod{n}"), [0, 10000]);
    assert_eq!(penalties(r"a \pod{n}"), [0, 10000]);
    assert_eq!(penalties(r"a \mod{n}"), [0, 10000]);
    assert_eq!(penalties(r"a \bmod b"), [900, 10000]);
    // \bmod is \mathbin, with the binary space taken back by \nonscript:
    // 5mu on each side in every style.
    let width = |src: &str, style: Style| {
        render_latex(
            src,
            &bundled_font(),
            &RenderOptions {
                style,
                ..Default::default()
            },
        )
        .unwrap()
        .width
    };
    for style in [Style::Text, Style::Script] {
        let bmod = width(r"a \bmod b", style);
        let kerned = width(r"a \mkern5mu \mathord{\mathrm{mod}} \mkern5mu b", style);
        assert!(
            (bmod - kerned).abs() < 1e-4,
            "{style:?}: {bmod} vs {kerned}"
        );
    }
}

#[test]
fn mathchoice_takes_part_in_spacing() {
    // TeX splices the chosen list into the surrounding one (tex.web §731),
    // so a relation in it gets relation spaces and a break point.
    let render = |src: &str| render_latex(src, &bundled_font(), &RenderOptions::default()).unwrap();
    let choice = render(r"a\mathchoice{+}{=}{+}{+}b");
    let plain = render(r"a=b");
    assert!((choice.width - plain.width).abs() < 1e-4);
    let segments = render_latex_segments(
        r"a\mathchoice{+}{=}{+}{+}b",
        &bundled_font(),
        &RenderOptions::default(),
    )
    .unwrap();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0].penalty, 500);
}

/// Displays numbered as amsmath numbers them, `width` em wide.
fn numbered(width: f32) -> RenderOptions {
    RenderOptions {
        style: Style::Display,
        max_width: Some(width),
        tags: TagMode::Ams,
        ..Default::default()
    }
}

/// The text, number and position of each tag.
fn tags(dl: &DisplayList) -> Vec<(String, Option<u32>, f32, f32)> {
    dl.tags
        .iter()
        .map(|t| (t.text.clone(), t.number, t.x + t.width, t.y))
        .collect()
}

#[test]
fn equation_numbers() {
    // `equation` is numbered; the number sits at the right margin on the
    // equation's baseline, which is centered in the line (TeX's \eqno).
    let dl = check_with(
        "equation_numbers",
        r"\begin{equation} E = mc^2 \label{einstein} \end{equation}",
        &numbered(16.0),
    );
    assert_eq!(dl.width, 16.0);
    let t = &dl.tags[0];
    assert_eq!((t.text.as_str(), t.number), ("(1)", Some(1)));
    assert_eq!(
        (t.label.as_deref(), t.reference.as_str()),
        (Some("einstein"), "1")
    );
    assert!((t.x + t.width - 16.0).abs() < 1e-4 && t.y == 0.0);
    // Starred, or with tags off, there is no number.
    for (src, tags) in [
        (r"\begin{equation*} E = mc^2 \end{equation*}", TagMode::Ams),
        (r"\begin{equation} E = mc^2 \end{equation}", TagMode::None),
    ] {
        let options = RenderOptions {
            tags,
            ..numbered(16.0)
        };
        let dl = render_latex(src, &bundled_font(), &options).unwrap();
        assert!(dl.tags.is_empty(), "{src}");
    }
}

#[test]
fn align_numbers() {
    // Logistic growth: one number per row, `\notag` skips one, `\tag`
    // replaces one, and numbering continues from `equation_counter`.
    let dl = check_with(
        "align_numbers",
        r"\begin{align}
            \frac{dN}{dt} &= rN\left(1 - \frac{N}{K}\right) \label{logistic} \\
            N(t) &= \frac{K}{1 + Ae^{-rt}} \notag \\
            A &= \frac{K - N_0}{N_0} \tag{$*$}
        \end{align}",
        &RenderOptions {
            equation_counter: 4,
            ..numbered(20.0)
        },
    );
    let t = tags(&dl);
    assert_eq!(t.len(), 2);
    assert_eq!((t[0].0.as_str(), t[0].1), ("(5)", Some(5)));
    assert_eq!((t[1].0.as_str(), t[1].1), ("($*$)", None));
    // Each on its row's baseline, flush right; the rows are far apart.
    assert!(t.iter().all(|t| (t.2 - 20.0).abs() < 1e-4));
    assert!(t[1].3 - t[0].3 > 2.0);
}

#[test]
fn gather_numbers_on_the_left() {
    // Lotka–Volterra, numbered in the left margin (LaTeX's leqno).
    let dl = check_with(
        "gather_numbers_on_the_left",
        r"\begin{gather}
            \frac{dx}{dt} = \alpha x - \beta xy \\
            \frac{dy}{dt} = \delta xy - \gamma y
        \end{gather}",
        &RenderOptions {
            tag_side: TagSide::Left,
            ..numbered(16.0)
        },
    );
    assert_eq!(dl.tags.len(), 2);
    assert!(dl.tags.iter().all(|t| t.x == 0.0));
    assert_eq!(dl.tags[1].text, "(2)");
}

#[test]
fn multline_numbers() {
    // The first line flush left, the last flush right with the number.
    let dl = check_with(
        "multline_numbers",
        r"\begin{multline}
            (a + b)^4 = a^4 + 4a^3b + 6a^2b^2 \\
            + 4ab^3 + b^4
        \end{multline}",
        &numbered(14.0),
    );
    let t = tags(&dl);
    assert_eq!(t.len(), 1);
    // On the last line's baseline, below the formula's (the lines are
    // centered on the axis).
    assert!((t[0].2 - 14.0).abs() < 1e-4 && t[0].3 > 0.5, "{t:?}");
}

#[test]
fn tags_and_their_own_line() {
    // Nernst equation with a named tag. When it does not fit beside the
    // equation, TeX puts the tag on a line of its own, below at the right.
    let src = r"E = E^0 - \frac{RT}{zF} \ln Q \tag{Nernst}";
    let beside = render_latex(src, &bundled_font(), &numbered(20.0)).unwrap();
    assert_eq!(tags(&beside)[0].3, 0.0);
    let dl = check_with(
        "tags_and_their_own_line",
        src,
        &RenderOptions {
            overflow: Overflow::Overflow,
            ..numbered(8.0)
        },
    );
    let t = tags(&dl);
    assert_eq!(t[0].0, "(Nernst)");
    assert!(t[0].3 > 1.0, "below the equation: {t:?}");
    // \tag* shows the tag as it is.
    let dl = render_latex(r"x \tag*{[A]}", &bundled_font(), &numbered(8.0)).unwrap();
    assert_eq!(dl.tags[0].text, "[A]");
}

#[test]
fn tags_all_numbers_every_display() {
    let options = RenderOptions {
        tags: TagMode::All,
        ..numbered(10.0)
    };
    let dl = render_latex(r"p^2 + 2pq + q^2 = 1", &bundled_font(), &options).unwrap();
    assert_eq!(dl.tags[0].number, Some(1));
    // Except starred environments and \notag.
    for src in [r"\begin{gather*} x \end{gather*}", r"x \notag"] {
        let dl = render_latex(src, &bundled_font(), &options).unwrap();
        assert!(dl.tags.is_empty(), "{src}");
    }
    // In-line math never has numbers.
    let inline = RenderOptions {
        style: Style::Text,
        ..options
    };
    assert!(
        render_latex(r"x \tag{1}", &bundled_font(), &inline)
            .unwrap()
            .tags
            .is_empty()
    );
}

#[test]
fn references_across_a_document() {
    // As MathJax typesets a page: numbers continue across formulas, and
    // \eqref works before and after the \label it refers to.
    // Michaelis–Menten and Lineweaver–Burk; references in in-line math.
    let formulas = [
        (r"v = \eqref{mm}", Style::Text),
        (
            r"\begin{equation} v = \frac{V_{\max}[S]}{K_M + [S]} \label{mm} \end{equation}",
            Style::Display,
        ),
        (
            r"\begin{equation} \frac{1}{v} = \frac{K_M}{V_{\max}} \frac{1}{[S]} + \frac{1}{V_{\max}} \label{lb} \end{equation}",
            Style::Display,
        ),
        (r"\ref{lb}, \eqref{nowhere}", Style::Text),
    ];
    let results = render_document(&formulas, &bundled_font(), &numbered(20.0));
    let lists: Vec<DisplayList> = results.into_iter().map(Result::unwrap).collect();
    assert_eq!(lists[1].tags[0].text, "(1)");
    assert_eq!(lists[2].tags[0].text, "(2)");
    let links = |dl: &DisplayList| -> Vec<(String, bool)> {
        dl.links
            .iter()
            .map(|l| (l.label.clone(), l.defined))
            .collect()
    };
    assert_eq!(links(&lists[0]), [("mm".into(), true)]);
    assert_eq!(
        links(&lists[3]),
        [("lb".into(), true), ("nowhere".into(), false)]
    );
    // The forward reference shows the number.
    let digits: String = lists[0]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect();
    assert!(digits.ends_with("(1)"), "{digits}");
    // A label defined twice is an error for the second formula.
    let twice = render_document(
        &[
            (r"x \tag{a} \label{s}", Style::Display),
            (r"y \tag{b} \label{s}", Style::Display),
        ],
        &bundled_font(),
        &numbered(10.0),
    );
    assert!(twice[0].is_ok());
    assert_eq!(twice[1], Err(Error::DuplicateLabel("s".into())));
}

#[test]
fn math_alphabets() {
    // \mathbb, \mathcal, ... map letters to the Mathematical Alphanumeric
    // Symbols; as in TeX, they change letters, digits and capital Greek, and
    // only \boldsymbol makes lowercase Greek bold.
    let dl = check(
        "math_alphabets",
        r"\mathbb{R}^n \mathcal{L} \mathfrak{g} \mathbf{v} \mathsf{T} \mathtt{x} \mathrm{d}x \mathbf{\Gamma\alpha} \boldsymbol{\alpha x 2}",
        Style::Text,
    );
    let chars: String = dl
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect();
    assert_eq!(chars, "ℝ𝑛ℒ𝔤𝐯𝖳𝚡d𝑥𝚪𝛼𝜶𝒙𝟐");
}

#[test]
fn text_in_math() {
    // \text keeps its spaces and takes $...$ math; \textbf and friends.
    check(
        "text_in_math",
        r"f(x) = \begin{cases} 1 & \text{if } x > 0 \text{ and $x$ is odd} \\ 0 & \textit{otherwise} \end{cases}",
        Style::Display,
    );
}

#[test]
fn amssymb_relations_and_negations() {
    // A sample of the AMS symbol set, and \not over relations.
    check(
        "amssymb_relations_and_negations",
        r"a \leqslant b \lesssim c \prec d \sqsubseteq e \vDash f \twoheadrightarrow g \curvearrowright h, \quad x \not= y \not\in A \not\equiv B \nleq C \subsetneq D",
        Style::Text,
    );
}

#[test]
fn operators_and_atoms() {
    // \mathop takes \limits; \mathbin and \mathrel set their class; \dots is
    // centered before a binary operator.
    check(
        "operators_and_atoms",
        r"\mathop{\mathrm{Res}}\limits_{z=0} f \quad a \mathbin{\#} b \mathrel{\#} c \quad x_1 + \dots + x_n, \ x_1, \dots, x_n \quad \injlim_{i} A_i \iff \liminf_{n} a_n",
        Style::Display,
    );
}

#[test]
fn math_kerning() {
    // The font's cut-in kerns (OpenType MathKernInfo): a subscript tucks
    // under the bottom right of an italic capital.
    let dl = check("math_kerning", r"F_n + P_i + V_a + T_x + Y_0", Style::Text);
    // F_n: the subscript starts left of F's advance by the font's 0.11 em
    // kern (the subscript's own corner adds nothing here).
    let glyphs: Vec<(char, f32)> = dl
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some((g.codepoint, g.x)),
            _ => None,
        })
        .collect();
    let f = bundled_font().glyph('\u{1D439}').unwrap();
    let n_x = glyphs[1].1;
    assert!((n_x - (f.advance - 0.11)).abs() < 1e-4, "{glyphs:?}");
}

#[test]
fn symbols_the_previous_font_lacked() {
    // Every MathJax symbol has a glyph in New Computer Modern Math, including
    // those Latin Modern Math lacked.
    check(
        "symbols_the_previous_font_lacked",
        r"\bigstar \digamma \pitchfork \subseteqq \supsetneqq \precapprox \circledS \Finv \Game \blacklozenge \square \blacktriangleright \diagup \dashrightarrow \doublebarwedge \lmoustache",
        Style::Text,
    );
}

#[test]
fn extensible_arrows() {
    // amsmath's \xrightarrow / \xleftarrow: the arrow stretches to its
    // script-style labels, which sit above and below it as limits.
    let dl = check(
        "extensible_arrows",
        r"A \xrightarrow{f} B \xleftarrow[g \circ h]{\text{a long label}} C \xrightarrow[\alpha]{} D",
        Style::Display,
    );
    assert!(dl.width > 6.0);
}

#[test]
fn continued_and_tex_fractions() {
    // \cfrac keeps every level in display style (amsmath), with \cfrac[l]
    // flushing the numerator left; plain TeX's infix \over, \choose, ...
    check(
        "continued_and_tex_fractions",
        r"a_0 + \cfrac{1}{a_1 + \cfrac{1}{a_2 + \cfrac[l]{1}{a_3}}} \quad {a \over b} {n \choose k} {x \atop y} {a \above 1pt b} {n \brack k} {n \brace k}",
        Style::Display,
    );
}

#[test]
fn modular_arithmetic() {
    // amsmath's spacing: \pmod and \pod after 18mu in display style.
    check(
        "modular_arithmetic",
        r"a \equiv b \pmod{n}, \quad a \bmod n, \quad x \equiv y \mod{m}, \quad z \pod{p}",
        Style::Display,
    );
}

#[test]
fn boxes_stacks_and_roots() {
    check(
        "boxes_stacks_and_roots",
        r"\boxed{E = mc^2} \quad \fbox{text} \quad \overunderset{a}{b}{=} \quad \buildrel \rm def \over = \quad \sideset{_1^2}{_3^4}\sum_{n} \quad \sum_{\substack{0<i<m\\0<j<n}} P(i,j) \quad \overparen{abc} \quad \underrightarrow{xy} \quad \varliminf_{n} \quad \idotsint \quad \root 3 \of x \quad \sqrt[\uproot{4}\leftroot{-2} 3]{y} \quad \TeX \quad \LaTeX",
        Style::Display,
    );
}

#[test]
fn parse_error() {
    // Errors carry a byte offset into the source for highlighting.
    let err = render_latex(r"\frac{a}", &bundled_font(), &RenderOptions::default()).unwrap_err();
    assert_eq!(
        err,
        Error::Parse {
            message: "Missing argument for \\frac".into(),
            offset: 8
        }
    );
}

#[test]
fn self_referencing_tags_do_not_recurse() {
    // A tag showing its own label, or two tags showing each other's: the
    // reference inside a reference is not expanded again.
    let options = numbered(20.0);
    for src in [
        r"x \tag{$\ref{a}$} \label{a}",
        r"x \tag{$\ref{a}\ref{a}$} \label{a}",
    ] {
        let dl = render_latex(src, &bundled_font(), &options).unwrap();
        assert_eq!(dl.tags.len(), 1);
    }
    let doc = render_document(
        &[
            (r"x \tag{$\ref{b}$} \label{a}", Style::Display),
            (r"y \tag{$\ref{a}$} \label{b}", Style::Display),
        ],
        &bundled_font(),
        &options,
    );
    assert!(doc.iter().all(Result::is_ok));
}

#[test]
fn tags_wider_than_the_line_with_scaling() {
    // Too narrow for the tag and a quad: the tag goes on its own line and the
    // equation is scaled to the full width, never by a negative factor.
    let options = RenderOptions {
        overflow: Overflow::Scale,
        ..numbered(1.0)
    };
    let dl = render_latex(r"x + y \tag{long}", &bundled_font(), &options).unwrap();
    assert!(dl.items.iter().all(|i| match i {
        Item::Glyph(g) => g.scale > 0.0,
        Item::Rule(r) => r.width >= 0.0,
        Item::Path(_) => true,
    }));
    assert!(dl.tags[0].y > 0.5, "tag on its own line: {:?}", dl.tags);
}

#[test]
fn tall_tags_keep_their_rows_apart() {
    // Rows are spaced for their tags too, not only for their equations.
    let dl = render_latex(
        r"\begin{gather} x \tag{$\dfrac{A}{B}$} \\ y \tag{$\dfrac{A}{B}$} \end{gather}",
        &bundled_font(),
        &numbered(20.0),
    )
    .unwrap();
    // The first tag's denominator B ends above the second tag's numerator A
    // (math italic, both on their baselines, A about 0.7 em tall).
    let font = &bundled_font();
    let ys = |ch: char| -> Vec<f32> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) if g.codepoint == ch => Some(g.y),
                _ => None,
            })
            .collect()
    };
    let (b, a) = (ys('\u{1D435}'), ys('\u{1D434}'));
    let a_height = font.glyph('\u{1D434}').unwrap().ascent;
    let b_depth = font.glyph('\u{1D435}').unwrap().descent;
    assert!(
        b[0] + b_depth < a[1] - a_height,
        "B ends at {}, A starts at {}",
        b[0] + b_depth,
        a[1] - a_height
    );
}

#[test]
fn tags_without_a_width_follow_the_equation_after_a_quad() {
    // With no width to center in, the line is the equation, a quad and the
    // number, the equation at its start.
    let options = RenderOptions {
        max_width: None,
        ..numbered(1.0)
    };
    let dl = render_latex(r"x \tag{1}", &bundled_font(), &options).unwrap();
    let x = dl
        .items
        .iter()
        .find_map(|i| match i {
            Item::Glyph(g) if g.codepoint == '\u{1D465}' => Some(g.x),
            _ => None,
        })
        .unwrap();
    assert_eq!(x, 0.0);
    let tag = &dl.tags[0];
    assert!((tag.x + tag.width - dl.width).abs() < 1e-4);
    // Left: the number, a quad, then the equation.
    let left = RenderOptions {
        tag_side: TagSide::Left,
        ..options
    };
    let dl = render_latex(r"x \tag{1}", &bundled_font(), &left).unwrap();
    assert_eq!(dl.tags[0].x, 0.0);
}

#[test]
fn environments_scale_to_fit() {
    // Overflow::Scale shrinks environments too, leaving room for the tags.
    let scaled = |src: &str, width: f32| {
        let options = RenderOptions {
            overflow: Overflow::Scale,
            ..numbered(width)
        };
        render_latex(src, &bundled_font(), &options).unwrap()
    };
    let dl = scaled(r"\begin{gather*} abcdefghij \end{gather*}", 3.0);
    assert!(dl.width <= 3.0 + 1e-4, "{}", dl.width);
    for src in [
        r"\begin{align} a + b + c + d + e + f &= g \end{align}",
        r"\begin{gather} a + b + c + d + e + f + g \end{gather}",
        r"\begin{multline} a + b + c + d \\ e + f + g + h + i + j \end{multline}",
    ] {
        let dl = scaled(src, 6.0);
        assert!(dl.ink_right <= 6.0 + 1e-3, "{src}: ink to {}", dl.ink_right);
        // The tag keeps its size, beside the equation.
        let tag = &dl.tags[0];
        assert!((tag.x + tag.width - 6.0).abs() < 1e-3, "{src}");
        let glyphs = dl.items.iter().filter_map(|i| match i {
            Item::Glyph(g) => Some(g),
            _ => None,
        });
        assert!(glyphs.clone().any(|g| g.scale < 1.0), "{src}: not scaled");
    }
}

#[test]
fn notag_after_tag_removes_it_as_in_mathjax() {
    // MathJax's getTag gives no tag while noTag is set, and \tag clears it:
    // so the order decides, and a removed tag defines no label.
    let options = numbered(10.0);
    let tags = |src: &str| render_latex(src, &bundled_font(), &options).unwrap().tags;
    assert!(tags(r"x \tag{A} \notag \label{a}").is_empty());
    assert_eq!(
        tags(r"x \notag \tag{A} \label{a}")[0].label.as_deref(),
        Some("a")
    );
}

#[test]
fn multline_scales_into_very_narrow_lines() {
    // The \multlinegap margins shrink with the line, so scaling always has
    // room to work in.
    for width in [1.0, 2.0] {
        let options = RenderOptions {
            overflow: Overflow::Scale,
            ..numbered(width)
        };
        let dl = render_latex(
            r"\begin{multline*} abcdef \\ ghi \end{multline*}",
            &bundled_font(),
            &options,
        )
        .unwrap();
        assert!(
            dl.ink_right <= width + 1e-3,
            "{width}: ink to {}",
            dl.ink_right
        );
        assert!(dl.ink_left >= -1e-3, "{width}: ink from {}", dl.ink_left);
    }
}

#[test]
fn labels_inside_aligned_name_the_equation() {
    // As in MathJax: \label (and a no-op \notag) may sit in a nested
    // environment and apply to the enclosing equation; only \tag may not.
    let dl = render_latex(
        r"\begin{equation}\begin{aligned} x &= y \label{a} \notag \end{aligned}\end{equation}",
        &bundled_font(),
        &numbered(10.0),
    )
    .unwrap();
    assert_eq!(dl.tags[0].label.as_deref(), Some("a"));
    assert_eq!(dl.tags[0].text, "(1)");
}

#[test]
fn forward_references_in_phantoms_are_resolved() {
    // A reference that draws nothing still sizes its formula: it is laid
    // out again once the label is known.
    let options = numbered(10.0);
    let doc = render_document(
        &[
            (r"\hphantom{\ref{a}}x", Style::Text),
            (r"y \tag{1} \label{a}", Style::Display),
        ],
        &bundled_font(),
        &options,
    );
    let resolved = RenderOptions {
        style: Style::Text,
        labels: [("a".to_string(), "1".to_string())].into(),
        ..options
    };
    let expected = render_latex(r"\hphantom{\ref{a}}x", &bundled_font(), &resolved).unwrap();
    assert_eq!(doc[0].as_ref().unwrap().width, expected.width);
}

#[test]
fn small_operators_keep_their_size_and_take_limits() {
    // \smallint is an Op atom that is not large: in display style it keeps
    // the text-size glyph that \int replaces with a display variant, and it
    // takes \limits.
    let display = RenderOptions {
        style: Style::Display,
        ..Default::default()
    };
    let glyph_id = |src: &str| {
        let dl = render_latex(src, &bundled_font(), &display).unwrap();
        dl.items
            .iter()
            .find_map(|i| match i {
                Item::Glyph(g) if g.codepoint == '∫' => Some(g.glyph_id),
                _ => None,
            })
            .unwrap()
    };
    let text_size = bundled_font().glyph('∫').unwrap().glyph_id;
    assert_eq!(glyph_id(r"\smallint"), text_size);
    assert_ne!(glyph_id(r"\int"), text_size);
    let dl = render_latex(r"\smallint\limits_0^1 f", &bundled_font(), &display).unwrap();
    assert!(
        dl.ascent > 0.8 && dl.descent > 0.3,
        "limits above and below"
    );
}

/// The x of each glyph `ch`, left to right.
fn glyph_xs(dl: &DisplayList, ch: char) -> Vec<f32> {
    let mut xs: Vec<f32> = dl
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) if g.codepoint == ch => Some(g.x),
            _ => None,
        })
        .collect();
    xs.sort_by(f32::total_cmp);
    xs
}

/// The rules of a display list.
fn rules(dl: &DisplayList) -> Vec<Rule> {
    dl.items
        .iter()
        .filter_map(|i| match i {
            Item::Rule(r) => Some(r.clone()),
            Item::Glyph(_) | Item::Path(_) => None,
        })
        .collect()
}

#[test]
fn alignment_environments() {
    // amsmath places the column pairs in the display width (\measure@):
    // align shares the room between margins and gaps, flalign pushes the
    // pairs to the margins, alignat keeps them together, centered.
    let z = 24.0;
    let display = RenderOptions {
        style: Style::Display,
        max_width: Some(z),
        ..Default::default()
    };
    let body = r"x &= 1 & y &= 2 \\ x + x &= 3 & y + y &= 4";
    let align = check_with(
        "align_spread",
        &format!(r"\begin{{align*}}{body}\end{{align*}}"),
        &display,
    );
    let flalign = check_with(
        "flalign",
        &format!(r"\begin{{flalign*}}{body}\end{{flalign*}}"),
        &display,
    );
    let alignat = check_with(
        "alignat",
        &format!(r"\begin{{alignat*}}{{2}}{body}\end{{alignat*}}"),
        &display,
    );
    // xalignat is align with a checked number of pairs.
    let xalignat = render_latex(
        &format!(r"\begin{{xalignat*}}{{2}}{body}\end{{xalignat*}}"),
        &bundled_font(),
        &display,
    )
    .unwrap();
    assert_eq!(xalignat.items, align.items);
    // Digits are half an em wide; the last column ends with a digit.
    let right_end = |dl: &DisplayList| ['2', '4'].map(|d| glyph_xs(dl, d)[0] + 0.5);
    // flalign: flush left and right.
    assert!(glyph_xs(&flalign, '𝑥')[0].abs() < 0.1);
    assert!(right_end(&flalign).iter().any(|r| (r - z).abs() < 0.1));
    // align: the same space before, between and after the pairs.
    let left = glyph_xs(&align, '𝑥')[0];
    let right = z - right_end(&align).into_iter().fold(0.0, f32::max);
    assert!((left - right).abs() < 0.1, "{left} {right}");
    // alignat: pairs touch, the whole centered.
    // `y + y` follows `3` directly.
    let gap = glyph_xs(&alignat, '𝑦')[0] - (glyph_xs(&alignat, '3')[0] + 0.5);
    assert!(gap.abs() < 0.05, "{gap}");
    let right = z - right_end(&alignat).into_iter().fold(0.0, f32::max);
    assert!((glyph_xs(&alignat, '𝑥')[0] - right).abs() < 0.2);
    // Too many pairs is an error, as amsmath's "Extra & on this line".
    assert!(
        render_latex(
            r"\begin{alignat*}{1} a & b & c \end{alignat*}",
            &bundled_font(),
            &display
        )
        .is_err()
    );
}

#[test]
fn eqnarray_and_xxalignat() {
    // LaTeX's eqnarray: the middle column in text style, 2\arraycolsep (1em)
    // on each side; numbered per row.
    let dl = check_with(
        "eqnarray",
        r"\begin{eqnarray} y &=& \frac{1}{2} x \\ y &\leq& x \nonumber \end{eqnarray}",
        &numbered(24.0),
    );
    assert_eq!(tags(&dl).len(), 1);
    let eq = glyph_xs(&dl, '=')[0];
    let half = glyph_xs(&dl, '1')[0];
    assert!(half - eq > 1.5, "{eq} {half}");
    // xxalignat takes no \tag.
    assert!(
        render_latex(
            r"\begin{xxalignat}{1} a & b \tag{1} \end{xxalignat}",
            &bundled_font(),
            &numbered(24.0)
        )
        .is_err()
    );
}

#[test]
fn plain_tex_alignments() {
    // The TeXbook's \matrix, \pmatrix, \cases (second column in text
    // mode), \eqalign and \displaylines, rows ended by \cr.
    check(
        "plain_matrix",
        r"\pmatrix{a & b \cr c & d \cr} = \matrix{1 & 0 \cr 0 & 1}",
        Style::Display,
    );
    check(
        "plain_cases",
        r"|x| = \cases{x, & if $x \geq 0$; \cr -x, & otherwise. \cr}",
        Style::Display,
    );
    check(
        "eqalign",
        r"\eqalign{a &= b + c \cr d &= e \cr}",
        Style::Display,
    );
    check(
        "displaylines",
        r"\displaylines{x = y \cr x + y = z}",
        Style::Display,
    );
    // \cr and \\ end rows alike in environments too.
    let font = &bundled_font();
    let options = RenderOptions::default();
    assert_eq!(
        render_latex(r"\begin{matrix} a \cr b \end{matrix}", font, &options).unwrap(),
        render_latex(r"\begin{matrix} a \\ b \end{matrix}", font, &options).unwrap()
    );
    assert!(render_latex(r"a \cr b", font, &options).is_err());
    assert!(render_latex(r"\cases{a & b & c}", font, &options).is_err());
}

#[test]
fn eqalignno_numbers() {
    // \eqalignno's third column is the equation number, in the margin;
    // \leqalignno puts it in the left margin.
    let options = RenderOptions {
        style: Style::Display,
        max_width: Some(20.0),
        ..Default::default()
    };
    let dl = check_with(
        "eqalignno",
        r"\eqalignno{x &= y & (1) \cr y &= z & (2) \cr}",
        &options,
    );
    let t = tags(&dl);
    assert_eq!(t.len(), 2);
    assert!((t[0].2 - 20.0).abs() < 1e-4);
    let dl = render_latex(r"\leqalignno{x &= y & (1) \cr}", &bundled_font(), &options).unwrap();
    assert!(dl.tags[0].x.abs() < 1e-4);
}

#[test]
fn array_rules() {
    // LaTeX's \hline and | (0.4pt rules, double ones 2pt apart) and
    // arydshln's \hdashline and : (4pt dashes).
    let dl = check(
        "array_rules",
        r"\left[\begin{array}{c|c:c}
            a & b & c \\ \hline
            d & e & f \\ \hdashline
            g & h & i \\ \hline \hline
        \end{array}\right]",
        Style::Display,
    );
    let rules = rules(&dl);
    let horizontal: Vec<_> = rules.iter().filter(|r| r.width > r.height).collect();
    let vertical: Vec<_> = rules.iter().filter(|r| r.height > r.width).collect();
    // One solid and one dashed line between columns.
    assert!(vertical.iter().any(|r| r.height > 2.0));
    assert!(
        vertical
            .iter()
            .filter(|r| (r.height - 0.4).abs() < 1e-4)
            .count()
            > 2
    );
    // Three solid lines span the width; the dashed one is in pieces.
    let full = horizontal.iter().map(|r| r.width).fold(0.0, f32::max);
    assert_eq!(horizontal.iter().filter(|r| r.width == full).count(), 3);
    assert!(horizontal.iter().all(|r| (r.height - 0.04).abs() < 1e-5));
    assert!(
        render_latex(
            r"\begin{array}{c} a \hline \end{array}",
            &bundled_font(),
            &RenderOptions::default()
        )
        .is_err()
    );
}

#[test]
fn array_preambles() {
    // array.sty's paragraph columns: p stands on its first line, m is
    // centered, b stands on its last.
    check(
        "array_paragraphs",
        r"\begin{array}{|c|p{5em}|m{5em}|b{5em}|} \hline
            x^2 & a paragraph set as p sets it & centered as m sets it & standing on its last line \\ \hline
        \end{array}",
        Style::Display,
    );
    // @{} and !{} material, >{} and <{} around cells, w boxes, *{n}{...},
    // \newcolumntype and MathJax's M (a paragraph of math).
    check(
        "array_columns",
        r"\newcolumntype{V}{>{\boldsymbol}c}
        \left(\begin{array}{r@{{}={}}l!{\quad}w{r}{3em}|*{2}{V}|M{6em}}
            a & b + c & 1 & x & y & \text{when } x > 0 \\
            xyz & 1 & 22 & u & v & 0
        \end{array}\right)",
        Style::Display,
    );
    let font = &bundled_font();
    let width = |src: &str| {
        render_latex(src, font, &RenderOptions::default())
            .unwrap()
            .width
    };
    let array =
        |spec: &str, row: &str| width(&format!(r"\begin{{array}}{{{spec}}} {row} \end{{array}}"));
    // \arraycolsep (5pt) on each side of a column; @{} takes it away
    // beside it, !{} keeps it.
    let one = width("1");
    assert!((array("c", "1") - one - 1.0).abs() < 1e-4);
    assert!((array("@{}c@{}", "1") - one).abs() < 1e-4);
    assert!((array("cc", "1 & 1") - array("c@{}c", "1 & 1") - 1.0).abs() < 1e-4);
    assert!((array("c!{}c", "1 & 1") - array("cc", "1 & 1")).abs() < 1e-4);
    assert!((array("c@{2}c", "1 & 1") - 3.0 * one - 1.0).abs() < 1e-4);
    // A rule between @{} and a column keeps the column's space.
    assert!((array("c|@{}c", "1 & 1") - array("c@{}c", "1 & 1") - 0.5).abs() < 1e-4);
    // w{a}{width}: a box of that width; p too.
    assert!((array("w{l}{4em}", "1") - 5.0).abs() < 1e-4);
    assert!((array("w{r}{40pt}", "1") - 5.0).abs() < 1e-4);
    assert!((array("p{4em}", "a b") - 5.0).abs() < 1e-4);
    // *{n}{...} repeats; a column type stands for its spec. A group is one
    // preamble token, as LaTeX's \@mkpream takes it: not a column.
    assert_eq!(array("*{3}{c}", "1 & 2 & 3"), array("ccc", "1 & 2 & 3"));
    assert!(
        render_latex(
            r"\begin{array}{{c{c}}c} 1 & 2 & 3 \end{array}",
            font,
            &RenderOptions::default()
        )
        .is_err()
    );
    assert_eq!(
        width(r"\newcolumntype{Q}[2]{#1@{}#2} \begin{array}{Q{c}{r}} 1 & 2 \end{array}"),
        array("c@{}r", "1 & 2")
    );
    // >{} and <{} put source around each cell, a control word kept apart.
    assert_eq!(array(r">{\mathbf}c<{^2}", "x"), array("c", r"\mathbf x^2"));
    // A row that stops early does not get the material of the columns it
    // leaves out.
    let short = render_latex(
        r"\begin{array}{cc@{3}} 1 \\ 1 & 1 \end{array}",
        font,
        &RenderOptions::default(),
    )
    .unwrap();
    assert_eq!(glyph_xs(&short, '3').len(), 1);
    // A column type is defined for the formulas after it.
    let results = render_document(
        &[
            (r"\newcolumntype{Z}{@{}c@{}}", Style::Text),
            (r"\begin{array}{Z} 1 \end{array}", Style::Text),
        ],
        font,
        &RenderOptions::default(),
    );
    assert!((results[1].as_ref().unwrap().width - one).abs() < 1e-4);
    // ... and in math in text, which is parsed again when it is laid out.
    let results = render_document(
        &[
            (r"\newcolumntype{Z}{@{}c@{}}", Style::Text),
            (r"\text{$\begin{array}{Z} 1 \end{array}$}", Style::Text),
        ],
        font,
        &RenderOptions::default(),
    );
    assert!((results[1].as_ref().unwrap().width - one).abs() < 1e-4);
    // \breakAlign is read at the start of a cell, row or alignment.
    assert_eq!(
        array(
            "cc",
            r"\breakAlign{t}{tb} \breakAlign{r}{m} 1 & \breakAlign{c}{b} 2"
        ),
        array("cc", "1 & 2")
    );
}

#[test]
fn split_and_positions() {
    // split inside equation: one number for the whole, centered on it.
    check_with(
        "split",
        r"\begin{equation}\begin{split} a &= b + c \\ &= d \end{split}\end{equation}",
        &numbered(16.0),
    );
    // aligned[t] sits on its first row's baseline, [b] on its last.
    let font = &bundled_font();
    let options = RenderOptions::default();
    let at = |src: &str| render_latex(src, font, &options).unwrap();
    let top = at(r"\begin{aligned}[t] a \\ b \end{aligned}");
    let bottom = at(r"\begin{aligned}[b] a \\ b \end{aligned}");
    assert!(top.descent > bottom.descent);
    assert!(bottom.ascent > top.ascent);
    let a = |dl: &DisplayList| match &dl.items[0] {
        Item::Glyph(g) => g.y,
        Item::Rule(_) | Item::Path(_) => panic!(),
    };
    assert!(a(&top).abs() < 1e-4);
    check(
        "alignedat",
        r"\begin{alignedat}{2} a &= b & c &= d \\ a + a &= b & c &= d + d \end{alignedat}",
        Style::Display,
    );
}

#[test]
fn multline_shoves() {
    // \shoveleft and \shoveright move a middle line to the margins.
    check_with(
        "multline_shoves",
        r"\begin{multline} a + b + c \\ \shoveleft{+ d + e} \\ \shoveright{+ f + g} \\ + h + i \end{multline}",
        &numbered(16.0),
    );
    assert!(
        render_latex(
            r"\begin{gather} \shoveleft{a} \end{gather}",
            &bundled_font(),
            &numbered(16.0)
        )
        .is_err()
    );
    assert!(
        render_latex(
            r"\begin{multline} a \\ b \shoveleft{c} \end{multline}",
            &bundled_font(),
            &numbered(16.0)
        )
        .is_err()
    );
}

#[test]
fn latex_math_environments() {
    let font = &bundled_font();
    let display = RenderOptions {
        style: Style::Display,
        ..Default::default()
    };
    // displaymath is equation*; math sets its body in text style.
    assert_eq!(
        render_latex(
            r"\begin{displaymath} \sum_i x_i \end{displaymath}",
            font,
            &display
        )
        .unwrap(),
        render_latex(
            r"\begin{equation*} \sum_i x_i \end{equation*}",
            font,
            &display
        )
        .unwrap()
    );
    assert_eq!(
        render_latex(r"\begin{math} \sum_i x_i \end{math}", font, &display).unwrap(),
        render_latex(r"\textstyle \sum_i x_i", font, &display).unwrap()
    );
    // darray is array in display style.
    check(
        "darray",
        r"\begin{darray}{cc} \frac{1}{2} & \sum_i x_i \end{darray}",
        Style::Text,
    );
}

#[test]
fn shoved_lines_fit_beside_tags() {
    // A shoved line keeps the room amsmath reserves for the number
    // (\hskip\tagwidth@ \hskip\multlinetaggap), and scaling makes it fit.
    for (side, shove) in [(TagSide::Left, "shoveleft"), (TagSide::Right, "shoveright")] {
        let options = RenderOptions {
            style: Style::Display,
            max_width: Some(12.0),
            overflow: Overflow::Scale,
            tags: TagMode::Ams,
            tag_side: side,
            ..Default::default()
        };
        let src = format!(
            r"\begin{{multline}} a \\ \{shove}{{{}}} \\ c \end{{multline}}",
            "b".repeat(30)
        );
        let dl = render_latex(&src, &bundled_font(), &options).unwrap();
        assert!(
            dl.ink_right <= 12.0 + 1e-3 && dl.ink_left >= -1e-3,
            "{shove}: {} {}",
            dl.ink_left,
            dl.ink_right
        );
        // And it does not overlap the number.
        let tag = &dl.tags[0];
        let bs = glyph_xs(&dl, '𝑏');
        if side == TagSide::Left {
            assert!(
                bs[0] >= tag.x + tag.width,
                "{shove}: {} {}",
                bs[0],
                tag.x + tag.width
            );
        } else {
            assert!(*bs.last().unwrap() <= tag.x, "{shove}");
        }
    }
}

/// The scale of each glyph `ch`, left to right.
fn glyph_scales(dl: &DisplayList, ch: char) -> Vec<f32> {
    let mut gs: Vec<(f32, f32)> = dl
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) if g.codepoint == ch => Some((g.x, g.scale)),
            _ => None,
        })
        .collect();
    gs.sort_by(|a, b| a.0.total_cmp(&b.0));
    gs.into_iter().map(|(_, s)| s).collect()
}

#[test]
fn font_sizes() {
    // MathJax's size commands, with LaTeX's sizes at 10pt (size10.clo):
    // the rest of the group at that size, scripts scaled from it.
    let dl = check(
        "font_sizes",
        r"\tiny a \scriptsize a \footnotesize a \small a \normalsize a \large a \Large a \LARGE a \huge a \Huge a",
        Style::Text,
    );
    let scales = glyph_scales(&dl, '𝑎');
    let want = [0.5, 0.7, 0.8, 0.9, 1.0, 1.2, 1.44, 1.728, 2.074, 2.488];
    for (s, w) in scales.iter().zip(want) {
        assert!((s - w).abs() < 1e-4, "{scales:?}");
    }
    let font = &bundled_font();
    let options = RenderOptions::default();
    let at = |src: &str| render_latex(src, font, &options).unwrap();
    // A group ends it; scripts and grids inside are scaled too.
    assert_eq!(glyph_scales(&at(r"{\large a} b"), '𝑏'), [1.0]);
    let script = font.constants().script_percent_scale_down;
    let x = glyph_scales(&at(r"\large x^a"), '𝑎')[0];
    assert!((x - 1.2 * script).abs() < 1e-4, "{x}");
    let mat_scales = glyph_scales(&at(r"\large\begin{matrix} a \end{matrix}"), '𝑎');
    assert_eq!(mat_scales.len(), 1);
    assert!((mat_scales[0] - 1.2).abs() < 1e-4, "{mat_scales:?}");
}

#[test]
fn boxes_and_moves() {
    let font = &bundled_font();
    let options = RenderOptions::default();
    let at = |src: &str| render_latex(src, font, &options).unwrap();
    // \vbox and \vtop of one line are the line; \vcenter centers it on the
    // math axis.
    assert_eq!(at(r"a \vbox{x+y} b").items, at(r"a {x+y} b").items);
    assert_eq!(at(r"a \vtop{x+y} b").items, at(r"a {x+y} b").items);
    let c = at(r"\vcenter{y}");
    let axis = font.constants().axis_height;
    assert!(((c.ascent - c.descent) / 2.0 - axis).abs() < 1e-4);
    // \moveright and \moveleft move the next atom, keeping its width.
    let plain = at(r"a b c");
    let moved = at(r"a \moveright 1em b c");
    assert!((moved.width - plain.width).abs() < 1e-4);
    let b = |dl: &DisplayList| glyph_xs(dl, '𝑏')[0];
    assert!((b(&moved) - b(&plain) - 1.0).abs() < 1e-4);
    assert!((b(&at(r"a \moveleft 1em b c")) - b(&plain) + 1.0).abs() < 1e-4);
    // \nonscript drops the space after it in script styles only.
    assert_eq!(
        at(r"x^{a\nonscript\mskip 9mu b}").width,
        at(r"x^{ab}").width
    );
    assert_eq!(
        at(r"a\nonscript\mskip 9mu b").width,
        at(r"a\mskip 9mu b").width
    );
    // MathJax's \array{...} is plain TeX's \matrix.
    assert_eq!(
        at(r"\array{a & b \cr c & d}").items,
        at(r"\matrix{a & b \cr c & d}").items
    );
    check(
        "boxes_and_moves",
        r"x = \vcenter{\frac{a}{b}} + \vtop{y} + \moveright 0.5em z",
        Style::Display,
    );
}

#[test]
fn declared_operators() {
    // \DeclareMathOperator defines \operatorname{...}; the starred form
    // takes limits.
    let font = &bundled_font();
    let display = RenderOptions {
        style: Style::Display,
        ..Default::default()
    };
    let at = |src: &str| render_latex(src, font, &display).unwrap();
    assert_eq!(
        at(r"\DeclareMathOperator{\Tr}{Tr} \Tr A").items,
        at(r"\operatorname{Tr} A").items
    );
    assert_eq!(
        at(r"\DeclareMathOperator*{\argmax}{argmax} \argmax_x f").items,
        at(r"\operatorname*{argmax}_x f").items
    );
    assert_eq!(
        at(r"\DeclareMathOperator\sgn{sgn} \sgn x").items,
        at(r"\operatorname{sgn} x").items
    );
    let spaced = at(r"\operatorname{arg max} x");
    let unspaced = at(r"\operatorname{argmax} x");
    assert!(
        spaced.width > unspaced.width + 0.15,
        "plain multiword operatorname must preserve space: {} vs {}",
        spaced.width,
        unspaced.width
    );
    assert_eq!(
        at(r"\DeclareMathOperator*{\argmaxw}{arg max} \argmaxw_x f").items,
        at(r"\operatorname*{arg max}_x f").items
    );
    assert!(render_latex(r"\DeclareMathOperator{\a1}{x}", font, &display).is_err());
    // In a document, a definition holds for the formulas after it.
    let results = render_document(
        &[
            (r"\Tr A", Style::Display),
            (r"\DeclareMathOperator{\Tr}{Tr}", Style::Display),
            (r"\Tr B", Style::Text),
        ],
        font,
        &RenderOptions::default(),
    );
    assert!(results[0].is_err());
    assert_eq!(
        results[2].as_ref().unwrap().items,
        render_latex(r"\operatorname{Tr} B", font, &RenderOptions::default())
            .unwrap()
            .items
    );
}

#[test]
fn discretionary_times() {
    // Plain TeX's \*: \discretionary{\thinspace×}{}{}. Unbroken it shows
    // nothing; a line broken there ends with a thin space and ×.
    let font = &bundled_font();
    let options = RenderOptions::default();
    let at = |src: &str, options: &RenderOptions| render_latex(src, font, options).unwrap();
    assert_eq!(
        at(r"(a+b)\*(c+d)", &options).items,
        at(r"(a+b)(c+d)", &options).items
    );
    let src = r"(a+b+c+d)\*(e+f+g+h)\*(i+j+k+l)";
    let one_line = at(src, &options).width;
    let display = RenderOptions {
        style: Style::Display,
        max_width: Some(one_line * 0.75),
        ..Default::default()
    };
    let dl = check_with("discretionary_times", src, &display);
    // It breaks at a \* (penalty 50) rather than at a + (700), and shows
    // the × there only.
    assert_eq!(count(&dl, '×'), 1);
    // In-line segments carry it as the material for the end of the line.
    let segments = render_latex_segments(src, font, &options).unwrap();
    let starred: Vec<_> = segments.iter().filter(|s| s.pre_break.is_some()).collect();
    assert_eq!(starred.len(), 2);
    assert!(starred.iter().all(|s| s.penalty == 50));
    assert_eq!(count(starred[0].pre_break.as_ref().unwrap(), '×'), 1);
}

#[test]
fn boxes_with_hsize() {
    // MathJax's \hsize makes \vbox and friends that wide, the content
    // broken as a paragraph of in-line math: after relations and binary
    // operators, lines flush left, \normalbaselines apart.
    let font = &bundled_font();
    let options = RenderOptions::default();
    let at = |src: &str| render_latex(src, font, &options).unwrap();
    let body = r"a + b + c + d + e + f = g + h + i + j + k + l";
    let top = at(&format!(r"\vtop{{\hsize=5em {body}}}"));
    let bottom = at(&format!(r"\vbox{{\hsize 5em {body}}}"));
    // Set outside, it applies too.
    let outer = at(&format!(r"\hsize=5em \vtop{{{body}}}"));
    assert_eq!(outer.items, top.items);
    assert!((top.width - 5.0).abs() < 1e-4, "{}", top.width);
    assert!(top.ink_right <= 5.0 + 1e-3);
    // Several lines: \vtop hangs from its first, \vbox stands on its last.
    assert!(
        top.descent > 2.0 && top.ascent < 1.0,
        "{} {}",
        top.ascent,
        top.descent
    );
    assert!(bottom.ascent > 2.0 && bottom.descent < 1.0);
    // Lines end after an operator.
    let ys: std::collections::BTreeSet<i32> = top
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some((g.y * 100.0).round() as i32),
            Item::Rule(_) | Item::Path(_) => None,
        })
        .collect();
    assert!(ys.len() >= 3, "{ys:?}");
    // A group ends it.
    assert_eq!(
        at(&format!(r"{{\hsize=5em}} \vtop{{{body}}}")).items,
        at(&format!(r"{{{body}}}")).items
    );
    // Its em is the one at the font size where it is set, inside the box
    // or around it.
    let inside = at(r"\vtop{\large\hsize=2em a+b+c+d}");
    let around = at(r"\large\vtop{\hsize=2em a+b+c+d}");
    assert!((inside.width - 2.4).abs() < 1e-3, "{}", inside.width);
    assert_eq!(inside.items, around.items);
    // \vcenter centers on the surrounding axis, whatever size is set in it.
    let y = |src: &str| match &at(src).items[0] {
        Item::Glyph(g) => g.y,
        Item::Rule(_) | Item::Path(_) => panic!(),
    };
    assert!((y(r"\vcenter{\tiny\hsize=1em a}") - y(r"\vcenter{\tiny a}")).abs() < 1e-4);
    // An absolute unit stays absolute: 20pt is 2 em of the base size at
    // any font size.
    let points = at(r"\large\vtop{\hsize=20pt a+b+c+d}");
    assert!((points.width - 2.0).abs() < 1e-3, "{}", points.width);
    // In math inside text, the size around the text holds too.
    let in_text = at(r"\large\text{$\vtop{\hsize=2.4em a+b}$}");
    let direct = at(r"\large\vtop{\hsize=2.4em a+b}");
    assert!(
        (in_text.width - direct.width).abs() < 1e-3,
        "{} {}",
        in_text.width,
        direct.width
    );
    check(
        "boxes_with_hsize",
        &format!(
            r"x = \vcenter{{\hsize=6em {body}}} \quad \vtop{{\hsize=5em a(b+c)\*(d+e)\*(f+g)}}"
        ),
        Style::Display,
    );
}

#[test]
fn indentalign() {
    // MathJax's indentalign: a broken display's first, middle and last
    // lines aligned left, center or right in the width, and shifted.
    let z = 12.0;
    let options = RenderOptions {
        style: Style::Display,
        max_width: Some(z),
        ..Default::default()
    };
    let body = r"a + b + c + d + e + f + g + h + i + j + k + l + m + n + o + p + q + r + s + t";
    let dl = check_with(
        "indentalign",
        &format!(r"\begin{{indentalign}}[0em][2em][-1em]{{lcr}} {body} \end{{indentalign}}"),
        &options,
    );
    // Glyphs by line.
    let mut lines: std::collections::BTreeMap<i32, Vec<(f32, char)>> = Default::default();
    for item in &dl.items {
        if let Item::Glyph(g) = item {
            lines
                .entry((g.y * 100.0).round() as i32)
                .or_default()
                .push((g.x, g.codepoint));
        }
    }
    let lines: Vec<Vec<(f32, char)>> = lines.into_values().collect();
    assert!(lines.len() >= 3, "{lines:?}");
    let first_x = lines[0].iter().map(|g| g.0).fold(f32::INFINITY, f32::min);
    assert!(first_x.abs() < 0.05, "{first_x}");
    // As in MathJax, a shift moves a line right whatever its alignment: the
    // last line, right-aligned and shifted -1em, ends 1em from the margin.
    let last = lines.last().unwrap();
    let (x, ch) = last
        .iter()
        .fold((0.0f32, ' '), |m, g| if g.0 > m.0 { *g } else { m });
    assert_eq!(ch, '𝑡');
    assert!(x < z - 1.0 && x > z - 2.0, "{x}");
    // Middle lines are centered, then shifted 2em right.
    let (lo, hi) = lines[1]
        .iter()
        .fold((f32::INFINITY, 0.0f32), |(lo, hi), g| {
            (lo.min(g.0), hi.max(g.0))
        });
    let middle = (lo + hi + 0.5) / 2.0;
    assert!((middle - (z / 2.0 + 2.0)).abs() < 0.4, "{middle}");
    // Bad arguments are errors, as in MathJax.
    let font = &bundled_font();
    assert!(
        render_latex(
            r"\begin{indentalign}[x]{l} a \end{indentalign}",
            font,
            &options
        )
        .is_err()
    );
    assert!(
        render_latex(
            r"\begin{indentalign}{lcrl} a \end{indentalign}",
            font,
            &options
        )
        .is_err()
    );
}

#[test]
fn sizes_reach_styled_fractions_grids_and_text() {
    let font = &bundled_font();
    let options = RenderOptions::default();
    let at = |src: &str| render_latex(src, font, &options).unwrap();
    // \dfrac and friends keep the size around them; the
    // \nulldelimiterspace on either side of a fraction without delimiters
    // is TeX's 1.2pt at any size.
    for (frac, pad) in [
        (r"\dfrac", 0.24),
        (r"\tfrac", 0.24),
        (r"\dbinom", 0.0),
        (r"\cfrac", 0.24),
    ] {
        let plain = at(&format!(r"{frac}{{a}}{{b}}"));
        let large = at(&format!(r"\large{frac}{{a}}{{b}}"));
        assert!(
            ((large.width - pad) / (plain.width - pad) - 1.2).abs() < 0.01,
            "{frac}: {} {}",
            plain.width,
            large.width
        );
    }
    // A grid's struts and row spacing follow the size of its cells.
    let normal = at(r"\begin{matrix} a \\ a \end{matrix}");
    let tiny = at(r"\tiny\begin{matrix} a \\ a \end{matrix}");
    let total = |dl: &DisplayList| dl.ascent + dl.descent;
    assert!(
        (total(&tiny) / total(&normal) - 0.5).abs() < 0.01,
        "{} {}",
        total(&tiny),
        total(&normal)
    );
    // A size before \over covers the whole fraction, as a font change does
    // in TeX; a style switch there stays in the numerator, as TeX's style
    // items do.
    let frac = at(r"\large a\over b");
    let (sa, sb) = (glyph_scales(&frac, '𝑎')[0], glyph_scales(&frac, '𝑏')[0]);
    assert!((sa - sb).abs() < 1e-4, "{sa} {sb}");
    assert_eq!(
        at(r"{\large a\over b}").items,
        at(r"{\large{a\over b}}").items
    );
    // What came before the size in the numerator keeps its size.
    let mixed = at(r"a\large b\over c");
    let (sa, sb, sc) = (
        glyph_scales(&mixed, '𝑎')[0],
        glyph_scales(&mixed, '𝑏')[0],
        glyph_scales(&mixed, '𝑐')[0],
    );
    assert!(
        (sb / sa - 1.2).abs() < 1e-3 && (sc - sb).abs() < 1e-4,
        "{sa} {sb} {sc}"
    );
    let styled = at(r"\displaystyle a\over b");
    assert!(glyph_scales(&styled, '𝑎')[0] > glyph_scales(&styled, '𝑏')[0]);
    // `\\[<dimen>]` in an absolute unit is that long at any size; in em,
    // it follows the size.
    let gap = |src: &str| {
        let with = at(&src.replace("GAP", r"\\[10pt]"));
        let without = at(&src.replace("GAP", r"\\"));
        (with.ascent + with.descent) - (without.ascent + without.descent)
    };
    assert!((gap(r"\large\begin{matrix} a GAP b \end{matrix}") - 1.0).abs() < 1e-3);
    assert!((gap(r"\begin{matrix} a GAP b \end{matrix}") - 1.0).abs() < 1e-3);
    let em_gap = |src: &str| {
        let with = at(&src.replace("GAP", r"\\[1em]"));
        let without = at(&src.replace("GAP", r"\\"));
        (with.ascent + with.descent) - (without.ascent + without.descent)
    };
    assert!((em_gap(r"\large\begin{matrix} a GAP b \end{matrix}") - 1.2).abs() < 1e-3);
    // Absolute kerns, rules and shifts keep their length; relative ones
    // follow the size.
    let width = |src: &str| at(src).width;
    assert!((width(r"\large\kern10pt") - 1.0).abs() < 1e-4);
    assert!((width(r"\large\kern1em") - 1.2).abs() < 1e-4);
    let rule = at(r"\large\rule{10pt}{1pt}");
    match &rule.items[0] {
        Item::Rule(r) => assert!((r.width - 1.0).abs() < 1e-4 && (r.height - 0.1).abs() < 1e-4),
        Item::Glyph(_) | Item::Path(_) => panic!(),
    }
    let raised = at(r"\large\raise10pt{a}");
    let plain = at(r"\large{a}");
    let dy = |dl: &DisplayList| match &dl.items[0] {
        Item::Glyph(g) => g.y,
        Item::Rule(_) | Item::Path(_) => panic!(),
    };
    assert!((dy(&plain) - dy(&raised) - 1.0).abs() < 1e-4);
    // So are \makebox and \framebox widths, and \fbox's padding and rule
    // (LaTeX's \fboxsep and \fboxrule) are fixed.
    assert!((width(r"\large\makebox[10pt]{a}") - 1.0).abs() < 1e-4);
    assert!((width(r"\large\makebox[1em]{a}") - 1.2).abs() < 1e-4);
    let boxed = |src: &str| glyph_xs(&at(src), '𝑎')[0];
    assert!((boxed(r"\large\fbox{$a$}") - boxed(r"\fbox{$a$}")).abs() < 1e-4);
    // A size set in the chosen branch of \mathchoice ends with it.
    let choice = at(r"\mathchoice{\large a}{\large a}{a}{a}e");
    assert_eq!(glyph_scales(&choice, '𝑒'), [1.0]);
    let a_scales = glyph_scales(&choice, '𝑎');
    assert_eq!(a_scales.len(), 1);
    assert!((a_scales[0] - 1.2).abs() < 1e-4, "{a_scales:?}");
    // Declared operators work in math inside text.
    assert_eq!(
        at(r"\DeclareMathOperator{\Tr}{Tr}\text{trace $\Tr A$}").items,
        at(r"\text{trace $\operatorname{Tr} A$}").items
    );
}

#[test]
fn parbox() {
    // \parbox[pos]{width}{text}: a justified paragraph, the last line
    // ragged, math breaking at its relations.
    let dl = check(
        "parbox",
        r"x = \parbox[c]{12em}{The quick brown fox jumps over the lazy dog while $a + b = c$ holds, and the paragraph keeps going until it wraps several times.}",
        Style::Display,
    );
    assert!(dl.tags.is_empty());
    // The box is as wide as asked, at the size around it.
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    let text = "The quick brown fox jumps over the lazy dog, several times over.";
    let b = at(&format!(r"\parbox{{12em}}{{{text}}}"));
    assert!((b.width - 12.0).abs() < 1e-3, "{}", b.width);
    assert!(b.ink_right <= 12.0 + 1e-3);
    // [t] stands on the first line, [b] on the last; \\ ends a line.
    let top = at(&format!(r"\parbox[t]{{12em}}{{{text}}}"));
    let bottom = at(&format!(r"\parbox[b]{{12em}}{{{text}}}"));
    assert!(top.descent > top.ascent && bottom.ascent > bottom.descent);
    let lines = |dl: &DisplayList| {
        let mut ys: Vec<i32> = dl
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some((g.y * 100.0).round() as i32),
                Item::Rule(_) | Item::Path(_) => None,
            })
            .collect();
        ys.sort();
        ys.dedup();
        ys.len()
    };
    assert_eq!(lines(&at(r"\parbox{12em}{one\\two}")), 2);
    assert_eq!(lines(&at(r"\parbox{12em}{one two}")), 1);
    // A forced break in math ends a line however wide the box; `~` ties
    // words however narrow it is.
    assert_eq!(lines(&at(r"\parbox{100em}{$a\break b$}")), 2);
    assert_eq!(lines(&at(r"\parbox{100em}{x $a\break b$ y z}")), 2);
    assert_eq!(lines(&at(r"\parbox{1em}{a~b}")), 1);
    assert_eq!(lines(&at(r"\parbox{1em}{a b}")), 2);
    // A break that ends math still breaks the paragraph after it.
    assert_eq!(lines(&at(r"\parbox[t]{100em}{$a\break$ b}")), 2);
    assert_eq!(lines(&at(r"\parbox[t]{100em}{$a\allowbreak$ b}")), 1);
    // ... and so does one that starts it, after text.
    assert_eq!(lines(&at(r"\parbox[t]{100em}{x $\break a$}")), 2);
    assert_eq!(lines(&at(r"\parbox[t]{100em}{x $\allowbreak a$}")), 1);
    assert_eq!(lines(&at(r"\parbox[t]{100em}{$\break a$}")), 1);
    // Spaces after that break go with it; without the break they stay.
    let a_x = |src: &str| {
        at(src)
            .items
            .iter()
            .find_map(|i| match i {
                Item::Glyph(g) if g.codepoint == '𝑎' => Some(g.x),
                _ => None,
            })
            .unwrap()
    };
    let flush = a_x(r"\parbox[t]{100em}{x $\break a$}");
    assert!((a_x(r"\parbox[t]{100em}{x $\break\quad a$}") - flush).abs() < 1e-4);
    assert!((a_x(r"\parbox[t]{100em}{x $\break\,\quad a$}") - flush).abs() < 1e-4);
    let kept = a_x(r"\parbox[t]{100em}{x $\allowbreak\quad a$}")
        - a_x(r"\parbox[t]{100em}{x $\allowbreak a$}");
    assert!((kept - 1.0).abs() < 1e-4, "{kept}");
    // Spaces after a break that ends math: kept if it is not taken, gone
    // if it is.
    let b_x = |src: &str| {
        at(src)
            .items
            .iter()
            .find_map(|i| match i {
                Item::Glyph(g) if g.codepoint == 'b' => Some(g.x),
                _ => None,
            })
            .unwrap()
    };
    let in_text = b_x(r"\text{$a\allowbreak\quad$b}");
    let in_par = b_x(r"\parbox[t]{100em}{$a\allowbreak\quad$b}");
    assert!((in_par - in_text).abs() < 1e-4, "{in_par} {in_text}");
    assert!(b_x(r"\parbox[t]{100em}{$a\break\quad$b}").abs() < 1e-4);
    // Breaks in a row: the later ones go with the first (no empty line, no
    // panic).
    assert_eq!(
        lines(&at(r"\parbox[t]{1em}{x $\goodbreak\goodbreak a$}")),
        2
    );
    // (Optional ones: an almost empty first line costs more than they save.)
    assert_eq!(
        lines(&at(
            r"\parbox[t]{100em}{x $\goodbreak\goodbreak\goodbreak a$}"
        )),
        1
    );
    assert_eq!(
        lines(&at(r"\parbox[t]{100em}{x $\goodbreak\break\goodbreak a$}")),
        2
    );
    // Penalties and spaces at the start of math, in any order.
    assert_eq!(
        lines(&at(r"\parbox[t]{100em}{x $\allowbreak\quad\break a$}")),
        2
    );
    assert_eq!(lines(&at(r"\parbox[t]{100em}{x $\quad\break a$}")), 2);
    assert!((a_x(r"\parbox[t]{100em}{x $\allowbreak\quad\break\quad a$}") - flush).abs() < 1e-4);
    // `\\\\` leaves an empty line, as in TeX.
    let height = |src: &str| {
        let b = at(src);
        b.ascent + b.descent
    };
    let one_gap = height(r"\parbox[t]{100em}{a\\b}");
    let two_gaps = height(r"\parbox[t]{100em}{a\\\\b}");
    let three = height(r"\parbox[t]{100em}{a\\c\\b}");
    assert!(two_gaps > one_gap + 0.5, "{two_gaps} {one_gap}");
    assert!((two_gaps - three).abs() < 1e-4, "{two_gaps} {three}");
    // Forced breaks in a row are all taken, with an empty line between, as
    // TeX does (tex.web §879 prunes only up to the next chosen break) and as
    // LaTeX's `\\\\` does.
    // A formula of only a break and spaces leaves nothing behind it: the
    // text after the break starts flush.
    assert!(b_x(r"\parbox[t]{100em}{x $\break\quad$ b}").abs() < 1e-4);
    assert!(b_x(r"\parbox[t]{100em}{x $\break$ b}").abs() < 1e-4);
    let empty_between = height(r"\parbox[t]{100em}{x $\break\quad\break a$}");
    assert!((empty_between - height(r"\parbox[t]{100em}{x\\\\a}")).abs() < 1e-4);
    // \\ in a text group still ends a line; in math it does not.
    assert_eq!(lines(&at(r"\parbox{4em}{{a\\b}}")), 2);
    assert_eq!(lines(&at(r"\parbox{4em}{\textbf{a\\b}}")), 2);
    // A column type with `$` in it leaves math in text alone.
    let plain = at(r"\parbox{4em}{$x$}");
    let defined = at(r"\newcolumntype{Z}{>{$}p{2em}<{$}}\parbox{4em}{$x$}");
    assert_eq!(plain.items.len(), defined.items.len());
    assert_eq!(
        at(r"\text{$x$}").width,
        at(r"\newcolumntype{Z}{>{$}p{2em}<{$}}\text{$x$}").width
    );
    // A break at \* in math ends the line with its ×.
    let broken = at(r"\parbox{3.5em}{$aaaa\*bbbb$}");
    assert_eq!(lines(&broken), 2);
    assert!(
        broken
            .items
            .iter()
            .any(|i| matches!(i, Item::Glyph(g) if g.codepoint == '×'))
    );
    assert!(
        !at(r"\parbox{30em}{$aaaa\*bbbb$}")
            .items
            .iter()
            .any(|i| matches!(i, Item::Glyph(g) if g.codepoint == '×'))
    );
    // A break at \* whose × would stick out does not stop the search: the
    // formula unbroken fits.
    let natural = at(r"\text{$aaaa\*i$}").width;
    let snug = at(&format!(r"\parbox{{{}em}}{{$aaaa\*i$}}", natural + 0.01));
    assert_eq!(lines(&snug), 1);
}

#[test]
fn spaces_in_scripts() {
    // TeX takes em and ex from the text font, which the math style does not
    // change: \quad, \hspace{1em}, \kern1em are as wide in a subscript as
    // outside it. Math units (mu: \,, \mkern) follow the style; absolute
    // units (pt) follow nothing.
    check(
        "spaces_in_scripts",
        r"x_{a\quad b} \ne x_{a\,b} \ne x_{a\mkern18mu b}",
        Style::Display,
    );
    let font = &bundled_font();
    let width = |src: &str| {
        render_latex(src, font, &RenderOptions::default())
            .unwrap()
            .width
    };
    let extra = |space: &str| width(&format!("x_{{1{space}2}}")) - width("x_{12}");
    for space in [
        r"\quad",
        r"\hspace{1em}",
        r"\kern1em",
        r"\hskip 1em",
        r"\kern10pt",
    ] {
        assert!(
            (extra(space) - 1.0).abs() < 1e-4,
            "{space}: {}",
            extra(space)
        );
    }
    assert!((extra(r"\qquad") - 2.0).abs() < 1e-4);
    assert!((extra(r"\enspace") - 0.5).abs() < 1e-4);
    assert!((extra(r"\ ") - 0.25).abs() < 1e-4);
    assert!((extra("~") - 0.25).abs() < 1e-4);
    // Math units are smaller there, by the script scale.
    let script = extra(r"\mkern18mu");
    assert!(script < 0.9 && script > 0.5, "{script}");
    assert!((extra(r"\,") - script * 3.0 / 18.0).abs() < 1e-4);
    assert!((extra(r"\thinspace") - script * 3.0 / 18.0).abs() < 1e-4);
    assert!((extra(r"\mskip18mu") - script).abs() < 1e-4);
    // The font size does change em, not pt.
    assert!((width(r"\large x_{1\quad2}") - width(r"\large x_{12}") - 1.2).abs() < 1e-4);
    assert!((width(r"\large x_{1\kern10pt2}") - width(r"\large x_{12}") - 1.0).abs() < 1e-4);
    // ~ is a space in math, not a tilde.
    let tie = render_latex("a~b", font, &RenderOptions::default()).unwrap();
    assert!(
        !tie.items
            .iter()
            .any(|i| matches!(i, Item::Glyph(g) if g.codepoint == '~'))
    );
    assert!((width("a~b") - width("ab") - 0.25).abs() < 1e-4);
    // ... and a tie: no break at it, even after a relation.
    let penalties = |src: &str| {
        render_latex_segments(src, font, &RenderOptions::default())
            .unwrap()
            .iter()
            .map(|s| s.penalty)
            .collect::<Vec<_>>()
    };
    assert_eq!(penalties("a=~b"), penalties(r"a=\nobreak\ b"));
    assert_eq!(penalties("a=~b").len(), 1);
    // \fbox's \fboxsep and \fboxrule are dimensions: as large in a script.
    let framed = |src: &str| width(src) - width(&src.replace(r"\fbox", r"\mbox"));
    assert!((framed(r"x_{\fbox{1}}") - framed(r"\fbox{1}")).abs() < 1e-4);
}

/// The colors of the items drawn, in painting order.
fn colors(dl: &DisplayList) -> Vec<Option<Color>> {
    dl.items
        .iter()
        .map(|i| match i {
            Item::Glyph(g) => g.color,
            Item::Rule(r) => r.color,
            Item::Path(p) => p.color,
        })
        .collect()
}

#[test]
fn colors_and_color_boxes() {
    // MathJax's color package: \color to the end of its group (the fraction
    // bar too), \textcolor, \definecolor, \colorbox and \fcolorbox; a
    // \color inside \left...\right colors the \right delimiter, as in TeX.
    check(
        "colors",
        r"\definecolor{sky}{RGB}{0,128,200}
        a + {\color{red} b + \frac{c}{d}} + \textcolor{sky}{e^2}
        + \colorbox{yellow}{box $x$} + \fcolorbox{blue}{pink}{f}
        + \left( \color{Green} x \right)",
        Style::Display,
    );
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    let red = Some(Color::rgb(255, 0, 0));
    // Scoped to the group; the rest keeps the host's color.
    assert_eq!(colors(&at(r"{\color{red} a} b")), [red, None]);
    assert_eq!(
        colors(&at(r"a \color{red} b \frac{c}{d}")),
        [None, red, red, red, red]
    );
    // An inner color wins.
    assert_eq!(
        colors(&at(r"\color{red} a \textcolor{blue}{b} c")),
        [red, Some(Color::rgb(0, 0, 255)), red]
    );
    // dvips names (MathJax's), CSS names, models, \definecolor.
    assert_eq!(
        colors(&at(r"\color{Red} a"))[0],
        Some(Color::rgb(0xed, 0x1b, 0x23))
    );
    assert_eq!(
        colors(&at(r"\color[rgb]{0,0.5,1} a"))[0],
        Some(Color::rgb(0, 127, 255))
    );
    assert_eq!(
        colors(&at(r"\definecolor{x}{gray}{0.5} \color{x} a"))[0],
        Some(Color::rgb(127, 127, 127))
    );
    // \color takes no part in spacing; \textcolor is an Ord atom, as
    // LaTeX's {\color{..}..} group is.
    assert_eq!(at(r"a \color{red} + b").width, at("a + b").width);
    assert_eq!(at(r"a \textcolor{red}{+} b").width, at("a {+} b").width);
    // \colorbox: \fboxsep (3pt) around the text, the color behind it;
    // \fcolorbox: and a \fboxrule (0.4pt) frame in its color.
    let text = at(r"\text{box}").width;
    let boxed = at(r"\colorbox{yellow}{box}");
    assert!((boxed.width - text - 0.6).abs() < 1e-4);
    assert!(matches!(&boxed.items[0], Item::Rule(r) if r.color == Some(Color::rgb(255, 255, 0))));
    let framed = at(r"\fcolorbox{blue}{pink}{box}");
    assert!((framed.width - text - 0.68).abs() < 1e-4);
    let blue = Some(Color::rgb(0, 0, 255));
    assert_eq!(colors(&framed).iter().filter(|c| **c == blue).count(), 4);
    // \fcolorbox[model]{frame}[model]{background}: the second model
    // defaults to the first.
    let models = at(r"\fcolorbox[rgb]{0,0,1}{1,1,0}{box}");
    assert_eq!(colors(&models)[0], Some(Color::rgb(255, 255, 0)));
    // A color is defined for the formulas after it, and in their text.
    let results = render_document(
        &[
            (r"\definecolor{mine}{RGB}{1,2,3}", Style::Text),
            (r"\color{mine} a \text{ and $b$}", Style::Text),
        ],
        font,
        &RenderOptions::default(),
    );
    let mine = Some(Color::rgb(1, 2, 3));
    let second = results[1].as_ref().unwrap();
    assert!(colors(second).first() == Some(&mine));
    assert!(render_latex(r"\color{nope} a", font, &RenderOptions::default()).is_err());
    // A \color before indentalign keeps it a broken display, in color.
    let narrow = RenderOptions {
        style: Style::Display,
        max_width: Some(6.0),
        ..Default::default()
    };
    let body = r"\begin{indentalign}{lcr} a + b + c + d + e + f + g + h \end{indentalign}";
    let plain = render_latex(body, font, &narrow).unwrap();
    let colored = render_latex(&format!(r"\color{{red}}{body}"), font, &narrow).unwrap();
    assert!(plain.width <= 6.0 + 1e-4 && plain.descent > 1.0);
    assert_eq!(colored.width, plain.width);
    assert_eq!(colored.descent, plain.descent);
    assert!(colors(&colored).iter().all(|c| *c == red));
    // A color set in a \mathchoice branch ends with it, as with its group.
    let choice = r"\mathchoice{\color{red}a}{\color{red}a}{\color{red}a}{\color{red}a}";
    assert_eq!(colors(&at(&format!("{choice} b"))), [red, None]);
    assert_eq!(
        colors(&at(&format!(r"\color{{blue}} {choice} b")))[1],
        Some(Color::rgb(0, 0, 255))
    );
    // `\over` splits the group, but the color goes on: the bar and the
    // denominator after a \color in the numerator are in it; what came
    // before it is not.
    assert_eq!(colors(&at(r"{\color{red}x\over y}")), [red, red, red]);
    assert_eq!(
        colors(&at(r"{a \color{red}x\over y}")),
        [red, None, red, red]
    );
    let delims = colors(&at(r"{\color{red}x\atopwithdelims() y}"));
    assert_eq!((delims[0], *delims.last().unwrap()), (None, red));
    // A break after a \color at the start of math in a paragraph stays.
    let lines = |dl: &DisplayList| {
        let mut ys: Vec<i32> = dl
            .items
            .iter()
            .map(|i| match i {
                Item::Glyph(g) => (g.y * 100.0).round() as i32,
                Item::Rule(r) => (r.y * 100.0).round() as i32,
                Item::Path(_) => 0,
            })
            .collect();
        ys.sort();
        ys.dedup();
        ys.len()
    };
    let broken = at(r"\parbox[t]{8em}{before $\color{red}\break x$ after}");
    assert_eq!(
        lines(&broken),
        lines(&at(r"\parbox[t]{8em}{before $\break x$ after}"))
    );
    assert!(lines(&broken) > 1);
    assert_eq!(
        colors(&broken).iter().filter(|c| **c == red).count(),
        1,
        "x is red"
    );
    // A \middle's scripts take the color in effect, as the bar does.
    assert!(
        colors(&at(r"\left(\color{red}x\middle|_a y\right)"))
            .iter()
            .skip(1)
            .all(|c| *c == red)
    );
}

#[test]
fn table_colors_and_bbox() {
    // colortbl, as MathJax has it: \rowcolor before \columncolor (in the
    // preamble or the top row), \cellcolor before both; each fills its cell
    // between the column boundaries and over the row, under the rules.
    check(
        "table_colors",
        r"\begin{array}{|>{\columncolor{lightgray}}c|c|p{4em}|} \hline
            \rowcolor{yellow} a & b & text \\ \hline
            c & \cellcolor{pink} d & \cellcolor{cyan} more text here \\[4pt] \hline
            e & f & g \\ \hline
        \end{array}",
        Style::Display,
    );
    // MathJax's \bbox: padding, background, CSS border.
    check(
        "bbox",
        r"\bbox[yellow,5pt,border: 2px dashed blue]{x+y} \quad \bbox[#f88]{\frac12}
        \quad \bbox[border:1px solid red]{a}",
        Style::Display,
    );
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    let grey = Some(Color::rgb(211, 211, 211));
    // The background comes first and spans the cell with its colsep.
    let one = at(r"\begin{array}{c} \cellcolor{lightgray} x \end{array}");
    match &one.items[0] {
        Item::Rule(r) => {
            assert_eq!(r.color, grey);
            assert!(r.x.abs() < 1e-4 && (r.width - one.width).abs() < 1e-4);
        }
        other => panic!("{other:?}"),
    }
    // Backgrounds count in the ink bounds, even of a smashed array.
    let smashed = at(r"\smash{\begin{array}{c} \cellcolor{red} x \end{array}}");
    for item in &smashed.items {
        if let Item::Rule(r) = item {
            assert!(-r.y <= smashed.ascent + 1e-4 && r.y + r.height <= smashed.descent + 1e-4);
        }
    }
    // A column color in the top row colors the whole column.
    let column = at(r"\begin{array}{cc} \columncolor{lightgray} a & b \\ c & d \end{array}");
    assert_eq!(colors(&column).iter().filter(|c| **c == grey).count(), 2);
    // \bbox's padding on every side; its background is a CSS color.
    let x = at("x").width;
    let padded = at(r"\bbox[2pt]{x}");
    assert!((padded.width - x - 0.4).abs() < 1e-4);
    let named = at(r"\bbox[Red]{x}");
    assert_eq!(colors(&named)[0], Some(Color::rgb(255, 0, 0)));
    // A \cellcolor in math in a text cell is the inner array's.
    let nested =
        at(r"\begin{array}{p{8em}} $\begin{array}{c}\cellcolor{red}x\end{array}$ \end{array}");
    let red_rules: Vec<f32> = nested
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Rule(r) if r.color == Some(Color::rgb(255, 0, 0)) => Some(r.width),
            _ => None,
        })
        .collect();
    assert_eq!(red_rules.len(), 1);
    assert!(red_rules[0] < 3.0, "{red_rules:?}");
    // Brackets after \cellcolor in a text cell are the cell's text.
    let noted = at(r"\begin{array}{p{8em}} \cellcolor{red}[note] text \end{array}");
    let plain = at(r"\begin{array}{p{8em}} [note] text \end{array}");
    let glyphs = |dl: &DisplayList| {
        dl.items
            .iter()
            .filter(|i| matches!(i, Item::Glyph(_)))
            .count()
    };
    assert_eq!(glyphs(&noted), glyphs(&plain));
    // A border with no style is none, as in CSS.
    assert_eq!(at(r"\bbox[border:2px red]{x}").width, x);
}

/// The paths drawn, in painting order.
fn paths(dl: &DisplayList) -> Vec<&Path> {
    dl.items
        .iter()
        .filter_map(|i| match i {
            Item::Path(p) => Some(p),
            _ => None,
        })
        .collect()
}

#[test]
fn cancel() {
    // MathJax's cancel package, drawn as LaTeX's cancel.sty draws it: a
    // line of a slope chosen from the box's shape, centered on it;
    // \cancelto's arrow with the value at its head, a style smaller.
    check(
        "cancel",
        r"\cancel{x} + \bcancel{5} + \xcancel{ab} + \cancel{x+y+z}
        + \frac{\cancel{a}b}{\cancel{a}c} + \cancelto{0}{x} + \cancelto{\infty}{\frac{1}{x}}
        + \cancel[mathcolor=red]{q}",
        Style::Display,
    );
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    // The width doesn't change.
    for src in [
        r"\cancel{x}",
        r"\bcancel{x}",
        r"\xcancel{x}",
        r"\cancelto{0}{x}",
    ] {
        assert_eq!(at(src).width, at("x").width, "{src}");
    }
    assert_eq!(paths(&at(r"\cancel{x}")).len(), 1);
    assert_eq!(paths(&at(r"\xcancel{x}")).len(), 2);
    // An Ord atom, as \mathpalette's box is.
    assert_eq!(at(r"a\cancel{+}b").width, at("a{+}b").width);
    // x (5.3pt by 4.3pt) is tall to cancel.sty: 8pt + 2pt tall, case 2,
    // a (1,2) line 5pt wide.
    let x = at("x");
    let line = paths(&at(r"\cancel{x}"))[0].bounds().unwrap();
    let thick = 0.04 * 2.0 / 5f32.sqrt();
    assert!((line.2 - line.0 - 0.5 - thick).abs() < 1e-4, "{line:?}");
    let center = (x.ascent - x.descent) / 2.0;
    assert!(((line.1 + line.3) / 2.0 + center).abs() < 1e-4);
    // data-thickness thickens the line; mathcolor colors it all.
    let wide = paths(&at(r"\cancel[data-thickness=.2em]{x}"))[0]
        .bounds()
        .unwrap();
    assert!(wide.2 - wide.0 > line.2 - line.0 + 0.1);
    let red = Some(Color::rgb(255, 0, 0));
    assert!(
        colors(&at(r"\cancel[mathcolor=red]{x}"))
            .iter()
            .all(|c| *c == red)
    );
    // \cancelto: the value a style smaller, beyond the box on the right.
    let to = at(r"\cancelto{0}{x}");
    let zero = to
        .items
        .iter()
        .find_map(|i| match i {
            Item::Glyph(g) if g.codepoint == '0' => Some(g),
            _ => None,
        })
        .unwrap();
    assert!(zero.scale < 1.0 && zero.x > to.width);
}

#[test]
fn enclose() {
    // MathJax's \enclose (MathML's menclose), as its SVG output draws the
    // notations, strokes made outlines.
    check(
        "enclose",
        r"\enclose{circle}{x+y} \quad \enclose{box}{a} \quad \enclose{roundedbox}{\frac{a}{b}}
        \quad \enclose{top,bottom}{c} \quad \enclose{actuarial}{n} \quad \enclose{madruwb}{m}
        \quad \enclose{updiagonalstrike downdiagonalstrike}{xy} \quad
        \enclose{horizontalstrike}{ab} \quad \enclose{verticalstrike}{d} \\
        \enclose{longdiv}{1234} \quad \enclose{phasorangle}{\theta} \quad \enclose{radical}{x+1}
        \quad \enclose{uparrow}{e} \quad \enclose{leftrightarrow}{ff} \quad
        \enclose{northeastarrow}{gh} \quad \enclose{northwestsoutheastarrow}{gh} \quad
        \enclose{circle}[mathcolor=red,mathbackground=#ffe,data-thickness=2pt]{z}",
        Style::Display,
    );
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    let a = at("a");
    // MathJax's defaults: 0.2em padding and 0.067em lines all round.
    let boxed = at(r"\enclose{box}{a}");
    assert!((boxed.width - a.width - 2.0 * 0.267).abs() < 1e-4);
    assert!((boxed.ascent - a.ascent - 0.267).abs() < 1e-4);
    assert!((boxed.descent - a.descent - 0.267).abs() < 1e-4);
    // Sides widen only their side.
    let top = at(r"\enclose{top}{a}");
    assert_eq!((top.width, top.descent), (a.width, a.descent));
    // The data- attributes.
    let padded = at(r"\enclose{box}[data-padding=0, data-thickness=.1em]{a}");
    assert!((padded.width - a.width - 0.2).abs() < 1e-4);
    // Strokes and arrows are filled outlines.
    assert_eq!(paths(&at(r"\enclose{circle}{a}")).len(), 1);
    assert_eq!(paths(&at(r"\enclose{leftrightarrow}{a}")).len(), 1);
    // The radical notation is \sqrt's.
    assert_eq!(at(r"\enclose{radical}{a}").width, at(r"\sqrt{a}").width);
    // The colors don't change the class it takes from its body.
    assert_eq!(
        at(r"a\enclose{box}[mathcolor=red,mathbackground=yellow]{+}b").width,
        at(r"a\enclose{box}{+}b").width
    );
    // Nested radicals lay each body out once, not twice per level.
    let nested = (0..40).fold("x".to_string(), |s, _| {
        format!(r"\enclose{{radical}}{{{s}}}")
    });
    assert!(render_latex(&nested, font, &RenderOptions::default()).is_ok());
    // An arrow's head reaches past the box: its room is added.
    let up = at(r"\enclose{uparrow}{a}");
    assert!(up.ascent > a.ascent + 0.2);
}

#[test]
fn the_deepest_formulas_that_parse_render() {
    // Layout recurses once per level of nesting too, with small frames on
    // the way (see `Ctx::node`): a formula as deep as the parser takes
    // renders on the test thread's 2 MiB stack, in a debug build too.
    let font = &bundled_font();
    let nested =
        |open: &str, close: &str, n: usize| format!("{}x{}", open.repeat(n), close.repeat(n));
    for (open, close) in [
        ("{", "}"),
        ("x^{", "}"),
        (r"\frac{a}{", "}"),
        (r"\dfrac{a}{", "}"),
        (r"\binom{a}{", "}"),
        (r"\sqrt{", "}"),
        (r"\sqrt[3]{", "}"),
        (r"\enclose{radical}{", "}"),
        (r"\enclose{box}{", "}"),
        (r"\boxed{", "}"),
        (r"\bbox[red,2pt]{", "}"),
        (r"\cancelto{0}{", "}"),
        (r"\sideset{_1}{^2}{", "}"),
        (r"\overset{a}{", "}"),
        (r"\underbrace{", "}"),
        (r"\overline{", "}"),
        (r"\hat{", "}"),
        (r"\textcolor{red}{", "}"),
        (r"\left(", r"\right)"),
        (r"\left(a\middle|", r"\right)"),
        (r"\xrightarrow{", "}"),
        // Each label is laid out in two styles here, each once.
        (r"x^{\xrightarrow{", "}}"),
        (r"\mathllap{", "}"),
        (r"\prescript{a}{b}{", "}"),
        (r"\prescript{", "}{b}{c}"),
        (r"\adjustlimits\lim_{n}\sup_{", "}"),
        (r"\phantom{", "}"),
        (r"\raise1pt", ""),
        (r"\text{$", "$}"),
        (r"\fbox{$", "$}"),
        (r"\parbox{1em}{$", "$}"),
        (r"\hsize=3em\vbox{", "}"),
        (r"\begin{matrix}", r"\end{matrix}"),
        (r"\begin{array}{c}", r"\end{array}"),
        (r"\pmatrix{", "}"),
        (r"\substack{", "}"),
    ] {
        // The most levels that parse render (and one more is the parser's
        // error, not a crash).
        let (mut ok, mut too_deep) = (1, 1000);
        while too_deep - ok > 1 {
            let n = (ok + too_deep) / 2;
            match render_latex(&nested(open, close, n), font, &RenderOptions::default()) {
                Ok(_) => ok = n,
                Err(_) => too_deep = n,
            }
        }
        assert!(ok > 100, "{open}: {ok}");
    }
}

#[test]
fn references_to_deeply_nested_text_render() {
    // A reference's text, given in the options, was never parsed as a
    // formula: math nested in text in it is parsed as it is laid out, each
    // level deeper, and too deep it is set as text, not a stack overflow.
    let font = &bundled_font();
    for (open, close) in [(r"\text{$", "$}"), (r"\parbox{1em}{$", "$}")] {
        let text = format!("${}x{}$", open.repeat(2000), close.repeat(2000));
        let options = RenderOptions {
            labels: [("a".to_string(), text)].into(),
            ..RenderOptions::default()
        };
        assert!(render_latex(r"\ref{a}", font, &options).is_ok(), "{open}");
    }
}

#[test]
fn upgreek_gensymb_and_extpfeil() {
    // MathJax's upgreek and gensymb: upright symbols; extpfeil's arrows
    // with extpfeil.sty's spaces, and MathJax's \Newextarrow.
    check(
        "upgreek_gensymb_extpfeil",
        r"\upalpha\upbeta\upgamma \ne \alpha\beta\gamma,\ \Upgamma\Updelta\Upomega,\
        25\degree,\ 30\celsius,\ 5\ohm,\ 3\micro\mathrm{m},\ 4\perthousand \\
        A \xtwoheadrightarrow{f} B \xtwoheadleftarrow[g]{} C \xmapsto{x} D
        \xlongequal{\text{def}} E \xtofrom[b]{a} F
        \Newextarrow{\xrightleftharpoons}{10,15}{0x21CC} \xrightleftharpoons{k} G",
        Style::Display,
    );
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    // Upright Greek is U+03B1, not the italic U+1D6FC.
    let alpha = at(r"\upalpha");
    assert!(matches!(&alpha.items[0], Item::Glyph(g) if g.codepoint == 'α'));
    // A label sets the width with extpfeil's spaces: 40mu + 0mu around
    // it, 26mu (at script size) more than \xrightarrow's 5mu + 9mu.
    let wider = at(r"\xtwoheadrightarrow{a}").width - at(r"\xrightarrow{a}").width;
    assert!(wider > 0.9 && wider < 1.45, "{wider}");
}

#[test]
fn centernot_and_braket() {
    // centernot.sty's \centernot and MathJax's \centerOver; braket.sty's
    // \bra, \ket, \braket, \Bra, \Ket, \Braket, \set, \Set, and MathJax's
    // \ketbra and \Ketbra.
    check(
        "centernot_braket",
        r"a \centernot\implies b,\ a \centernot{\sim} b,\ x \centerOver{\in}{\times} y \\
        \bra{\phi}\ket{\psi},\ \braket{\phi|\psi},\ \Bra{\frac{a}{b}}\Ket{\frac{c}{d}},\
        \Braket{\phi|\frac{\partial^2}{\partial t^2}|\psi},\ \Braket{a||b} \\
        \set{x|x>0},\ \Set{x\in\mathbb{R}|\frac{x}{2}>0},\ \ketbra{a}{b},\ \Ketbra{\frac12}{b}",
        Style::Display,
    );
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    // The slash adds no width; the result is a relation.
    assert_eq!(at(r"a\centernot{=}b").width, at(r"a=b").width);
    // \bra is an Inner atom, as \mathinner makes it.
    assert_eq!(at(r"x\bra{a}").width, at(r"x\mathinner{\langle{a}|}").width);
}

#[test]
fn mathtools_commands() {
    // mathtools' arrows, laps, \cramped, colons, brackets, \splitfrac,
    // \bigtimes and \nuparrow, as mathtools.dtx defines them.
    check(
        "mathtools_commands",
        r"A \xleftrightarrow{f} B \xLeftarrow[u]{o} C \xhookrightarrow{h} D
        \xrightleftharpoons[b]{a} E \xlongrightarrow{} F \xLongleftarrow{a} G \\
        \sum_{\mathclap{1\le i\le j\le n}} X_{ij} \quad x\mathllap{/}
        \quad \cramped{x^2} \ne x^2 \quad a \coloneqq b \Coloneqq c \eqqcolon d
        \dblcolon e \colonapprox f \\
        \overbracket{a+b}^{3} \quad \underbracket[1pt][.5em]{x+y}_{2} \quad
        \splitfrac{a+b+c+d}{+e+f+g} \quad \bigtimes_{i=1}^n A_i \quad
        a \nuparrow b \ndownarrow c \quad \left\lparen \xmathstrut{.5} x \right\rparen",
        Style::Display,
    );
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    // A lap adds no width.
    assert_eq!(at(r"a\mathclap{xyz}b").width, at(r"a{}b").width);
    // \cramped raises a superscript less (TeX's sup3).
    let raise = |src: &str| {
        at(src)
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) if g.codepoint == '2' => Some(g.y),
                _ => None,
            })
            .next()
            .unwrap()
    };
    assert!(raise(r"\cramped{x^2}") > raise(r"x^2"));
    // \mathmakebox[2em][r]{x}: x at the right of 2em.
    assert!((at(r"\mathmakebox[2em]{x}").width - 2.0).abs() < 1e-5);
    // The bracket: a line and two ends, as rules.
    let rules = |src: &str| {
        at(src)
            .items
            .iter()
            .filter(|i| matches!(i, Item::Rule(_)))
            .count()
    };
    assert_eq!(rules(r"\overbracket{ab}"), 3);
    // The ink ends where the rules do: under a bracket 2em high, the
    // descent is its line's bottom, not more.
    let x = at("x");
    let under = at(r"\underbracket[1pt][2em]{x}");
    let deepest = under
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Rule(r) => Some(r.y + r.height),
            _ => None,
        })
        .fold(0.0f32, f32::max);
    assert!(
        (under.descent - deepest).abs() < 1e-4,
        "{} vs {deepest}",
        under.descent
    );
    assert!(under.descent > x.descent + 2.0);
    // Arrow spaces as large as \Newextarrow takes add without overflow.
    assert!(
        render_latex(
            r"\Newextarrow{\foo}{40000,40000}{8594}\foo{x}",
            font,
            &RenderOptions::default()
        )
        .is_ok()
    );
}

#[test]
fn mathtools_environments() {
    // mathtools' environments, as mathtools.dtx defines them.
    check(
        "mathtools_environments",
        r"\begin{pmatrix*}[r] -1 & 3 \\ 2 & -4 \end{pmatrix*}
        \begin{bsmallmatrix*}[l] 10 & 1 \\ 2 & 300 \end{bsmallmatrix*}
        \begin{psmallmatrix} a & b \\ c & d \end{psmallmatrix} \quad
        f(x) = \begin{dcases} \frac{1}{x} & x > 0 \\ 0 & \text{else} \end{dcases} \quad
        \begin{rcases} a & b \\ c & d \end{rcases} \\
        \begin{cases*} 1 & if $x$ is odd \\ 0 & otherwise \end{cases*} \quad
        \begin{lgathered} a = b + c \\ d = e \end{lgathered} \quad
        \begin{rgathered} a = b + c \\ d = e \end{rgathered} \quad
        \sum_{\crampedsubstack{1 \le i \le n \\ j^2 < k}} x_{ij} \\
        \begin{multlined}[b][12em] a + b + c + d \\ + e + f \\
        \shoveleft[1em]{+ g} \\ + h + i + j \end{multlined} \quad
        \begin{aligned} a &= b \\ &\vdotswithin{=} \\ &= c \end{aligned}",
        Style::Display,
    );
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    // multlined is as wide as its width option, or its widest line.
    let wide = at(r"\begin{multlined}[20em] a \\ b \end{multlined}");
    assert!((wide.width - 20.0).abs() < 1e-4, "{}", wide.width);
    // \vdotswithin{=} is as wide as `{}={}`.
    assert_eq!(at(r"\vdotswithin{=}").width, at(r"\hphantom{{}={}}").width);
}

#[test]
fn mathtools_alignment_rows() {
    // mathtools' commands for the rows of alignments: \MoveEqLeft,
    // \Aboxed, \ArrowBetweenLines and \shortvdotswithin; and spreadlines.
    check(
        "mathtools_alignment_rows",
        r"\begin{aligned}
        \MoveEqLeft a + b + c + d \\
        &= e + f \\
        \Aboxed{f(x) &= y^2} \\
        g &= z \\
        \ArrowBetweenLines
        h &= k \\
        &= m \\
        \shortvdotswithin{=}
        &= n
        \end{aligned}
        \qquad
        \begin{spreadlines}{1em}
        \begin{aligned}
        a &= b \\
        c &= d
        \end{aligned}
        \end{spreadlines}",
        Style::Display,
    );
}

#[test]
fn mathtools_options_and_aboxed_commands() {
    // \mathtoolsset sets MathJax's mathtools options, which last beyond the
    // formula; \MakeAboxedCommand makes an \Aboxed with another box.
    check(
        "mathtools_options",
        r"\mathtoolsset{centercolon, use-unicode, prescript-sup-format=\mathbf}
        \MakeAboxedCommand\fboxed\fbox
        \begin{aligned}
        \fboxed{f(x) &= a : b} \\
        g &\coloneqq \prescript{14}{6}{C}
        \end{aligned}",
        Style::Display,
    );
    let font = &bundled_font();
    let display = RenderOptions {
        style: Style::Display,
        ..Default::default()
    };
    let render = |src: &str| render_latex(src, font, &display).unwrap();
    let error = |src: &str| match render_latex(src, font, &display) {
        Err(Error::Parse { message, .. }) => message,
        other => panic!("{src}: {other:?}"),
    };
    // Each option where mathtools (or MathJax) reads it:
    // `centercolon`: `:` is \vcentcolon (\ordinarycolon is still the
    // character's own).
    assert_eq!(
        render(r"\mathtoolsset{centercolon}a:b\ordinarycolon"),
        render(r"a\vcentcolon b\ordinarycolon")
    );
    // `use-unicode` (MathJax's): a colon relation is its character, where
    // there is one.
    let glyphs = |src: &str| -> String {
        render(src)
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g.codepoint),
                _ => None,
            })
            .collect()
    };
    assert_eq!(glyphs(r"\mathtoolsset{use-unicode}\coloneqq"), "\u{2254}");
    assert_eq!(glyphs(r"\coloneqq"), ":=");
    // (\Coloneq is \Coloneqq, `::=`: MathJax's U+2A7A is a greater-than.)
    assert_eq!(
        glyphs(r"\mathtoolsset{use-unicode}\Coloneq\Coloneqq"),
        "\u{2A74}\u{2A74}"
    );
    // `legacycolonsymbols`: \coloneq is the older `:-`.
    assert_eq!(
        render(r"\mathtoolsset{legacycolonsymbols}\coloneq"),
        render(r"\colondash")
    );
    // `prescript-sup-format`, `-sub-` and `-arg-`: the part in the format.
    assert_eq!(
        render(r"\mathtoolsset{prescript-sub-format=\mathbf}\prescript{a}{b}{X}"),
        render(r"\prescript{a}{\mathbf{b}}{X}")
    );
    // The part is read in place, with the formula: a \label in it is the
    // equation's.
    let carbon = render(
        r"\mathtoolsset{prescript-arg-format=\mathbf}\begin{equation}\prescript{14}{6}{C\label{carbon}}\tag{T}\end{equation}",
    );
    assert_eq!(
        (
            carbon.tags[0].text.as_str(),
            carbon.tags[0].label.as_deref()
        ),
        ("(T)", Some("carbon"))
    );
    // A format that declares keeps to its part.
    assert_eq!(
        render(r"\mathtoolsset{prescript-sup-format=\color{red}}\prescript{a}{b}{X}"),
        render(r"\prescript{\color{red}{a}}{b}{X}")
    );
    // A part that is a command alone is formatted whole.
    assert_eq!(
        render(r"\mathtoolsset{prescript-sup-format=\mathbf}\prescript\Omega{b}{X}"),
        render(r"\prescript{\mathbf{\Omega}}{b}{X}")
    );
    // `smallmatrix-align`: the starred small matrices' columns by default.
    assert_eq!(
        render(r"\mathtoolsset{smallmatrix-align=r}\begin{psmallmatrix*}a\\bb\end{psmallmatrix*}"),
        render(r"\begin{psmallmatrix*}[r]a\\bb\end{psmallmatrix*}")
    );
    // `multlined-pos` and `multlined-width`: multlined's by default.
    assert_eq!(
        render(
            r"x\mathtoolsset{multlined-pos=t, multlined-width=8em}\begin{multlined}a\\b\end{multlined}"
        ),
        render(r"x\begin{multlined}[t][8em]a\\b\end{multlined}")
    );
    // `firstline-afterskip` and `lastline-preskip`: the space after the
    // first line and before the last (\multlinegap, 10pt, by default, or
    // MathJax's `multlined-gap`), in the width the lines take.
    let lines = r"\begin{multlined}aaaa\\b\end{multlined}";
    assert_eq!(
        render(&format!(r"\mathtoolsset{{multlined-gap=10pt}}{lines}")),
        render(lines)
    );
    assert_eq!(
        render(&format!(r"\mathtoolsset{{firstline-afterskip=2em}}{lines}")).width,
        render(lines).width + 1.0
    );
    // `shortvdotsadjustabove` and `-below`: what \shortvdotswithin takes
    // off the rows around it.
    let rows = r"\begin{aligned}a&=b\\\shortvdotswithin{=}&=c\end{aligned}";
    let height = |l: &DisplayList| l.ascent + l.descent;
    assert!(
        height(&render(&format!(
            r"\mathtoolsset{{shortvdotsadjustabove=0em}}{rows}"
        ))) > height(&render(rows))
    );
    // An absolute adjustment is the same at any size: under \Huge (2.488
    // times the size), 2pt is 0.2/2.488 of its em.
    let huge = |adjust: &str| {
        height(&render(&format!(
            r"\Huge\mathtoolsset{{shortvdotsadjustabove={adjust}}}{rows}"
        )))
    };
    assert!((huge("2pt") - huge(&format!("{}em", 0.2 / 2.488))).abs() < 1e-3);
    // Options last beyond the formula, as MathJax's do.
    let document = render_document(
        &[
            (r"\mathtoolsset{centercolon}", Style::Text),
            ("a:b", Style::Text),
        ],
        font,
        &RenderOptions::default(),
    );
    assert_eq!(
        document[1].as_ref().unwrap(),
        &render_latex(r"a\vcentcolon b", font, &RenderOptions::default()).unwrap()
    );
    // A key MathJax does not have, or a value of the wrong kind, is an
    // error, as MathJax's keyvalOptions gives.
    assert_eq!(
        error(r"\mathtoolsset{showonlyrefs}"),
        "Invalid option: showonlyrefs"
    );
    assert_eq!(
        error(r"\mathtoolsset{multlined-pos=x}"),
        "Value for key 'multlined-pos' is not of the expected type"
    );
    assert_eq!(
        error(r"\mathtoolsset{shortvdotsadjustabove=wide}"),
        "Value for key 'shortvdotsadjustabove' is not of the expected type"
    );
    // \MakeAboxedCommand\cmd\box: \Aboxed is the same as
    // \MakeAboxedCommand\Aboxed\fbox, as mathtools documents; MathJax's
    // starred form takes a box of math.
    let aboxed = render(r"\begin{aligned}\Aboxed{f(x)&=x^2}\\g&=h\end{aligned}");
    assert_eq!(
        render(r"\MakeAboxedCommand\Ab\fbox\begin{aligned}\Ab{f(x)&=x^2}\\g&=h\end{aligned}"),
        aboxed
    );
    assert_eq!(
        render(r"\MakeAboxedCommand*\Ab\boxed\begin{aligned}\Ab{f(x)&=x^2}\\g&=h\end{aligned}")
            .width,
        aboxed.width
    );
    // A \tag or \label in its box is the row's, as in \Aboxed: amsmath's
    // \tag and \label in a row set it globally, through the box's `$...$`
    // (MathJax's parsers share their tags), and so in any text's math.
    let tags = |src: &str| -> Vec<(String, Option<String>)> {
        render(src)
            .tags
            .iter()
            .map(|t| (t.text.clone(), t.label.clone()))
            .collect()
    };
    let tagged = vec![("(T)".to_string(), Some("foo".to_string()))];
    assert_eq!(
        tags(r"\MakeAboxedCommand\Ab\fbox\begin{align}\Ab{a&=b\tag{T}\label{foo}}\end{align}"),
        tagged
    );
    assert_eq!(
        tags(r"\begin{align}\Aboxed{a&=b\tag{T}\label{foo}}\end{align}"),
        tagged
    );
    assert_eq!(
        tags(r"\begin{align}a&=b\text{ if $\tag{T}\label{foo}$}\end{align}"),
        tagged
    );
    // A \tag in a tag's math is a second one (MathJax's error).
    assert_eq!(error(r"x\tag{$\tag{1}$}"), r"Multiple \tag");
    // Its command may be a control symbol.
    assert_eq!(
        render(r"\MakeAboxedCommand\?\fbox\begin{aligned}\?{f(x)&=x^2}\\g&=h\end{aligned}"),
        aboxed
    );
    // Its command is an error out of an alignment, as \Aboxed is, and it
    // cannot be one already defined.
    assert_eq!(
        error(r"\MakeAboxedCommand\Ab\fbox\Ab{x}"),
        r"\Ab can only be used in aligment environments"
    );
    assert_eq!(
        error(r"\MakeAboxedCommand\frac\fbox"),
        r"\frac is already defined"
    );
}

#[test]
fn physics_package() {
    // physics (physics.sty, MathJax's `physics`) is loaded only when asked
    // for, as MathJax 4 loads it: by the host (`RenderOptions::packages`,
    // MathJax's `packages`) or by the formula (`\require{physics}`).
    let physics = RenderOptions {
        style: Style::Display,
        packages: vec!["physics".to_string()],
        ..Default::default()
    };
    check_with(
        "physics",
        r"\grad\phi = \qty(\frac{\partial\phi}{\partial x}, \frac{\partial\phi}{\partial y})
        \qc \div\vb{E} = \frac{\rho}{\epsilon_0}
        \qc \curl\va{B} \qc \abs{\vu{r}} = 1
        \qc \comm{\hat{x}}{\hat{p}} = i\hbar
        \qc \eval{x^2}_0^1 \qc \sin[2](\theta) \qc \order{h^3}",
        &physics,
    );
    let font = &bundled_font();
    let display = RenderOptions {
        style: Style::Display,
        ..Default::default()
    };
    let render = |src: &str, options: &RenderOptions| render_latex(src, font, options).unwrap();
    let glyphs = |list: &DisplayList| -> String {
        list.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g.codepoint),
                _ => None,
            })
            .collect()
    };
    // Loaded by the host, its commands replace those of the same name, as
    // in MathJax, where it comes after base among the configured packages:
    // \div is the divergence, \Re the operator Re, \sin[2](x) a power.
    assert_eq!(glyphs(&render(r"\div\vb{E}", &physics)), "𝛁⋅𝐄");
    assert_eq!(glyphs(&render(r"\Re z", &physics)), "Re𝑧");
    assert_eq!(glyphs(&render(r"\sin[2](x)", &physics)), "sin2(𝑥)");
    // Required, it comes after the packages loaded so far and keeps what
    // they define: \div is still ÷ and \Re ℜ, as MathJax 4.1 gives them;
    // what only physics defines is there.
    assert_eq!(
        glyphs(&render(r"\require{physics}\div\vb{E}", &display)),
        "÷𝐄"
    );
    assert_eq!(glyphs(&render(r"\require{physics}\Re z", &display)), "ℜ𝑧");
    assert_eq!(
        render(r"\require{physics}\qty(\frac{a}{b})", &display),
        render(r"\qty(\frac{a}{b})", &physics)
    );
    // An argument may be a command alone, as a TeX argument may.
    for (alone, braced) in [
        (r"\vb*\alpha", r"\vb*{\alpha}"),
        (r"\va\theta", r"\va{\theta}"),
        (r"\abs\alpha", r"\abs{\alpha}"),
        (r"\comm\alpha\beta", r"\comm{\alpha}{\beta}"),
        (r"\qq x", r"\qq{x}"),
    ] {
        assert_eq!(render(alone, &physics), render(braced, &physics), "{alone}");
    }
    // The formula's own definitions come first, as in MathJax (checked
    // with 4.1.3), whether physics is configured or required.
    let custom = render(r"\DeclareMathOperator{\Tr}{custom}\Tr A", &display);
    assert_eq!(
        render(
            r"\DeclareMathOperator{\Tr}{custom}\require{physics}\Tr A",
            &display
        ),
        custom
    );
    assert_eq!(
        render(r"\DeclareMathOperator{\Tr}{custom}\Tr A", &physics),
        custom
    );
    // A package required lasts for the formulas after it, as in MathJax.
    let document = render_document(
        &[
            (r"\require{physics}", Style::Display),
            (r"\abs{x}", Style::Display),
        ],
        font,
        &RenderOptions::default(),
    );
    assert_eq!(glyphs(document[1].as_ref().unwrap()), "|𝑥|");
    // Without it, its commands are not there.
    assert!(render_latex(r"\abs{x}", font, &display).is_err());
    // MathJax's errors for a package name, and a package it may not load.
    let error = |src: &str| match render_latex(src, font, &display) {
        Err(Error::Parse { message, .. }) => message,
        other => panic!("{src}: {other:?}"),
    };
    assert_eq!(
        error(r"\require{a-b}"),
        r"Argument for \require is not a valid package name"
    );
    assert_eq!(
        error(r"\require{base}"),
        r#"Extension "[tex]/base" is not allowed to be loaded"#
    );
    // Packages' options, as MathJax's configuration blocks: physics's
    // `arrowdel` makes \vnabla an arrow.
    let arrowdel = RenderOptions {
        package_options: [(
            "physics".to_string(),
            [("arrowdel".to_string(), "true".to_string())].into(),
        )]
        .into(),
        ..physics.clone()
    };
    assert_eq!(
        render(r"\grad\phi", &arrowdel),
        render(r"\vec{\boldsymbol\nabla}\phi", &display)
    );
    // mathtools's are the values \mathtoolsset starts from, once per
    // document: a formula's \mathtoolsset lasts for the formulas after it.
    let centered = RenderOptions {
        package_options: [(
            "mathtools".to_string(),
            [("centercolon".to_string(), "true".to_string())].into(),
        )]
        .into(),
        ..display.clone()
    };
    assert_eq!(
        render("a:b", &centered),
        render(r"a\vcentcolon b", &display)
    );
    let document = render_document(
        &[
            (r"\mathtoolsset{centercolon=false}", Style::Display),
            ("a:b", Style::Display),
        ],
        font,
        &centered,
    );
    assert_eq!(document[1].as_ref().unwrap(), &render("a:b", &display));
    // A package not known, an option it does not have, or a value it may
    // not take, is an error in the options.
    let options_error = |options: &RenderOptions| match render_latex("x", font, options) {
        Err(Error::Options(message)) => message,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        options_error(&RenderOptions {
            packages: vec!["nope".to_string()],
            ..Default::default()
        }),
        "unknown package 'nope'"
    );
    assert_eq!(
        options_error(&RenderOptions {
            package_options: [(
                "physics".to_string(),
                [("arrowdel".to_string(), "yes".to_string())].into(),
            )]
            .into(),
            ..Default::default()
        }),
        "Value for key 'arrowdel' is not of the expected type"
    );
    // A package always loaded here loads again to no effect.
    assert!(render_latex(r"\require{mathtools}\coloneqq", font, &display).is_ok());
}

#[test]
fn mathtools_delimiters_and_tags() {
    // \DeclarePairedDelimiter and its X form, \prescript, \adjustlimits.
    check(
        "mathtools_delimiters",
        r"\DeclarePairedDelimiter{\abs}{\lvert}{\rvert}
        \DeclarePairedDelimiterX{\Setof}[2]{\{}{\}}{#1 \,\delimsize\vert\, #2}
        \abs{x} + \abs[\Big]{y}^2 + \abs*{\frac{a}{b}} \quad
        \Setof*{x \in X}{\frac{x}{2} > 0} \quad \sin\abs{x} \\
        \prescript{14}{2}{\mathrm{C}} \quad \prescript{4}{12}{X} \quad
        \adjustlimits\sup_{x} \lim_{y \to 0} g(x, y) \quad
        \sup_{x} \lim_{y \to 0} g(x, y)",
        Style::Display,
    );
    let font = &bundled_font();
    let at = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    // What follows \adjustlimits is its second operator's, as after
    // mathtools' \mathop{#4...}\limits_{#6}: a superscript goes above it
    // (adding no width beside it), \nolimits sets its limit beside it.
    let pair = at(r"\adjustlimits\lim_{x}\sup_{y}");
    let with_sup = at(r"\adjustlimits\lim_{x}\sup_{y}^{z}");
    assert_eq!(with_sup.width, pair.width);
    assert!(with_sup.ascent > pair.ascent);
    assert_eq!(
        at(r"\adjustlimits\lim_{x}\sup_{y}\limits").width,
        pair.width
    );
    assert!(
        at(r"\adjustlimits\lim_{x}\sup_{yyyy}\nolimits").width
            > at(r"\adjustlimits\lim_{x}\sup_{yyyy}").width
    );
    assert!(
        render_latex(
            r"\adjustlimits\lim_{x}\sup_{y}_{z}",
            font,
            &RenderOptions::default()
        )
        .is_err()
    );
    // A tag form's text math has the document's definitions, as a tag's
    // text has.
    let tagged = render_document(
        &[
            (
                r"\DeclarePairedDelimiter{\pfoo}{(}{)}\newtagform{f}{$\pfoo{x}$}{]}\usetagform{f}",
                Style::Text,
            ),
            (r"\begin{equation}y\end{equation}", Style::Display),
        ],
        font,
        &RenderOptions {
            tags: TagMode::Ams,
            ..Default::default()
        },
    );
    let glyphs: String = tagged[1]
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect();
    assert_eq!(glyphs, "\u{1D466}(\u{1D465})1]");
    // Operators declared in the document, used in a form or a paired
    // delimiter, are known in text math, which declares those again.
    let text_glyphs = |src: &str| -> String {
        render_latex(src, font, &RenderOptions::default())
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g.codepoint),
                _ => None,
            })
            .collect()
    };
    assert_eq!(
        text_glyphs(r"\DeclareMathOperator{\foo}{foo}\newtagform{fo}{$\foo$}{]}\text{$x$}"),
        "\u{1D465}"
    );
    assert_eq!(
        text_glyphs(
            r"\DeclareMathOperator{\op}{op}\DeclarePairedDelimiterX{\pop}[1]{(}{)}{\op #1}\text{$\pop{x}$}"
        ),
        "(op\u{1D465})"
    );
    // A reference shows its label's tag, the math in it parsed with the
    // definitions where the reference is (as MathJax parses it).
    let referred = render_document(
        &[
            (
                r"\DeclarePairedDelimiter{\pq}{(}{)} x \tag{$\pq{a}$} \label{pq}",
                Style::Display,
            ),
            (r"\ref{pq}", Style::Text),
        ],
        font,
        &RenderOptions::default(),
    );
    let ref_glyphs: String = referred[1]
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect();
    assert_eq!(ref_glyphs, "(\u{1D44E})");
    // Each use sets it in a group, as TeX sets a tag in a box: what its
    // math defines is defined again at each.
    let rows = render_document(
        &[
            (
                r"\newtagform{decl}{$\DeclarePairedDelimiter{\pr}{(}{)}x$}{}\usetagform{decl}",
                Style::Text,
            ),
            (r"\begin{align}x&=x\\y&=y\end{align}", Style::Display),
        ],
        font,
        &RenderOptions {
            tags: TagMode::Ams,
            ..Default::default()
        },
    );
    let row_glyphs: String = rows[1]
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect();
    assert_eq!(row_glyphs.matches('\\').count(), 0, "{row_glyphs}");
    // A tag is set in a group: what its math defines is its own, and a
    // reference showing it defines it again.
    let tag_ref = render_document(
        &[(
            r"x\tag{$\DeclarePairedDelimiter{\pt}{(}{)}a$}\label{te}\ref{te}",
            Style::Display,
        )],
        font,
        &RenderOptions::default(),
    );
    let tag_ref_glyphs: String = tag_ref[0]
        .as_ref()
        .unwrap()
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect();
    assert!(!tag_ref_glyphs.contains('\\'), "{tag_ref_glyphs}");
    // A number column of \eqalignno is parsed once, as math.
    assert!(
        render_latex(
            r"\eqalignno{a&b&\text{$\DeclarePairedDelimiter{\pe}{(}{)}x$}\cr}",
            font,
            &RenderOptions::default()
        )
        .is_ok()
    );
    // So does a reference cut into segments, with the formula's
    // definitions.
    let mut labels = std::collections::BTreeMap::new();
    labels.insert("e".to_string(), r"$\pq{a}$".to_string());
    let segments = render_latex_segments(
        r"\DeclarePairedDelimiter{\pq}{(}{)}\ref{e}",
        font,
        &RenderOptions {
            labels,
            ..Default::default()
        },
    )
    .unwrap();
    let segment_glyphs: String = segments
        .iter()
        .flat_map(|s| s.list.items.iter())
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect();
    assert_eq!(segment_glyphs, "(\u{1D44E})");
    // A reference's tag math is parsed with the definitions in effect where
    // the reference is, not with those made after it (MathJax parses it
    // there, by internalMath).
    let display = |latex: &str| {
        render_latex(
            latex,
            font,
            &RenderOptions {
                style: Style::Display,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let recolored = display(
        r"\definecolor{c}{named}{red}x\tag{$\textcolor{c}{a}$}\label{e}\ref{e}\definecolor{c}{named}{blue}",
    );
    let a_colors: Vec<_> = recolored
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) if g.codepoint == '\u{1D44E}' => Some(g.color),
            _ => None,
        })
        .collect();
    assert_eq!(a_colors.len(), 2);
    assert_eq!(a_colors[0], a_colors[1], "{a_colors:?}");
    // So is an \eqalignno number, where its row is: not with what a later
    // row defines.
    let numbered = display(
        r"\definecolor{c}{named}{red}\eqalignno{a&b&\text{$\textcolor{c}{x}$}\cr \definecolor{c}{named}{blue}c&d&\textcolor{c}{x}\cr}",
    );
    let x_colors: Vec<_> = numbered
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) if g.codepoint == '\u{1D465}' => Some(g.color),
            _ => None,
        })
        .collect();
    assert_eq!(x_colors.len(), 2);
    assert_ne!(x_colors[0], x_colors[1], "{x_colors:?}");
    // A tag is set at normal size, whatever size the formula switches to:
    // its dimensions too.
    let tag_width = |latex: &str| {
        let list = display(latex);
        glyph_xs(&list, ')')[0] - glyph_xs(&list, '(')[0]
    };
    assert_eq!(
        tag_width(r"\large x\tag{$\vtop{\hsize=2em a+b}$}"),
        tag_width(r"x\tag{$\vtop{\hsize=2em a+b}$}")
    );
    // Its math is checked where it is made.
    assert!(
        render_latex(
            r"\newtagform{g}{$\undefined$}{]}",
            font,
            &RenderOptions::default()
        )
        .is_err()
    );
    // \prescript's \vphantom is of its argument alone, not of scripts
    // attached to it after.
    let (scripted, expanded) = (
        at(r"\prescript{a}{b}{X}^{\frac{1}{2}}"),
        at(r"\mathop{}\mathopen{\vphantom{X}}^{a}_{b}X^{\frac{1}{2}}"),
    );
    assert_eq!(
        (scripted.ascent, scripted.descent),
        (expanded.ascent, expanded.descent)
    );
    // Each part laid out once: nested \prescript and \adjustlimits (which
    // measures its operators in display style) take time in step with
    // the input, not doubling with each level.
    let nested = (0..40).fold("x".to_string(), |s, i| match i % 3 {
        0 => format!(r"\prescript{{}}{{}}{{{s}}}"),
        1 => format!(r"\prescript{{{s}}}{{a}}{{y}}"),
        _ => format!(r"\adjustlimits{{{s}}}_a\sup_b"),
    });
    let started = std::time::Instant::now();
    at(&nested);
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    // In place: no space between \sin and the opening bar (Op, Open).
    assert_eq!(
        at(r"\DeclarePairedDelimiter{\abs}{|}{|}\sin\abs{x}").width,
        at(r"\sin\mathopen|x\mathclose|").width
    );
    // A tag form numbers the equations after \usetagform, and \eqref.
    let results = render_document(
        &[
            (
                r"\newtagform{brackets}{[}{]}\usetagform{brackets}",
                Style::Text,
            ),
            (r"\begin{equation}\label{e}x\end{equation}", Style::Display),
            (r"\eqref{e}", Style::Text),
            (
                r"\usetagform{default}\begin{equation}y\end{equation}",
                Style::Display,
            ),
        ],
        font,
        &RenderOptions {
            tags: TagMode::Ams,
            ..Default::default()
        },
    );
    let tag = |i: usize| results[i].as_ref().unwrap().tags[0].text.clone();
    assert_eq!(tag(1), "[1]");
    assert_eq!(tag(3), "(2)");
    let reference = results[2].as_ref().unwrap();
    let shown: String = reference
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect();
    assert_eq!(shown, "[1]");
    // A plain display numbered by `tags: all` takes the form too.
    let all = render_document(
        &[(
            r"\newtagform{brackets}{[}{]}\usetagform{brackets} x",
            Style::Display,
        )],
        font,
        &RenderOptions {
            tags: TagMode::All,
            ..Default::default()
        },
    );
    assert_eq!(all[0].as_ref().unwrap().tags[0].text, "[1]");
    // The form's format sets the number: \textbf, bold.
    let bold = render_document(
        &[(
            r"\newtagform{bold}[\textbf]{(}{)}\usetagform{bold}\begin{equation}x\end{equation}",
            Style::Display,
        )],
        font,
        &RenderOptions {
            tags: TagMode::Ams,
            ..Default::default()
        },
    );
    let plain = render_document(
        &[(r"\begin{equation}x\end{equation}", Style::Display)],
        font,
        &RenderOptions {
            tags: TagMode::Ams,
            ..Default::default()
        },
    );
    let glyph_of = |dl: &DisplayList, ch: char| {
        dl.items.iter().find_map(|i| match i {
            Item::Glyph(g) if g.codepoint == ch => Some(g.glyph_id),
            _ => None,
        })
    };
    let (bold, plain) = (bold[0].as_ref().unwrap(), plain[0].as_ref().unwrap());
    assert_eq!(bold.tags[0].text, "(1)");
    assert_ne!(glyph_of(bold, '1'), glyph_of(plain, '1'));
    assert_eq!(glyph_of(bold, '('), glyph_of(plain, '('));
}

#[test]
fn curly_apostrophes_are_primes() {
    // `’` (three bytes in UTF-8) is a prime as `'` is, alone or after one.
    let font = &bundled_font();
    let render = |latex: &str| render_latex(latex, font, &RenderOptions::default()).unwrap();
    let primes = render("x''");
    for latex in ["x\u{2019}\u{2019}", "x'\u{2019}", "x\u{2019}'"] {
        assert_eq!(render(latex), primes, "{latex}");
    }
}

#[test]
fn a_column_type_can_be_redefined() {
    // `\newcolumntype` replaces a built-in type, as MathJax's handler does;
    // one defined by itself stops at the bound on substitutions.
    let font = &bundled_font();
    let render = |latex: &str| render_latex(latex, font, &RenderOptions::default());
    assert_eq!(
        render(r"\newcolumntype{c}{r}\begin{array}{c}a\\bbb\end{array}").unwrap(),
        render(r"\begin{array}{r}a\\bbb\end{array}").unwrap()
    );
    assert!(matches!(
        render(r"\newcolumntype{c}{>{x}c}\begin{array}{c}a\end{array}"),
        Err(Error::Parse { message, .. })
            if message == "Too many column specifiers (perhaps looping column definitions?)"
    ));
}

#[test]
fn many_references_to_a_tag_with_math_all_show_the_math() {
    // Each reference's tag is parsed at layout, in a parser of its own that
    // leaves when it is done: the hundredth shows the math as the first.
    let font = &bundled_font();
    let options = RenderOptions {
        labels: [("a".to_string(), "$x^2$".to_string())].into(),
        ..RenderOptions::default()
    };
    let one = render_latex(r"\ref{a}", font, &options).unwrap();
    let many = render_latex(&r"\ref{a}".repeat(450), font, &options).unwrap();
    let glyphs = |dl: &DisplayList| -> Vec<char> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g.codepoint),
                _ => None,
            })
            .collect()
    };
    assert_eq!(glyphs(&many), glyphs(&one).repeat(450));
}

#[test]
fn a_control_word_beginning_with_cr_does_not_end_a_cell() {
    // `\cramped` is one control word, not `\cr` and `amped`: the column's
    // `<{+1}` comes after the cell's content.
    let font = &bundled_font();
    let render = |latex: &str| render_latex(latex, font, &RenderOptions::default()).unwrap();
    assert_eq!(
        render(r"\begin{array}{c<{+1}}\cramped{x}\end{array}"),
        render(r"\begin{array}{c}\cramped{x}+1\end{array}")
    );
}

#[test]
fn styled_text_in_a_paragraph_column_is_kept() {
    // A `p` cell's text with a styled part is all there.
    let font = &bundled_font();
    let glyphs = |latex: &str| -> String {
        render_latex(latex, font, &RenderOptions::default())
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g.codepoint),
                _ => None,
            })
            .collect()
    };
    let styled = glyphs(r"\begin{array}{p{3cm}}Hello \textbf{world}\end{array}");
    assert_eq!(styled.chars().count(), "Helloworld".len(), "{styled:?}");
    assert!(styled.starts_with("Hello"), "{styled:?}");
}

#[test]
fn a_reference_uses_the_column_types_defined_where_it_is() {
    // The tag's array is parsed with the column types of the `\ref`'s
    // place, not with those defined after it.
    let font = &bundled_font();
    let options = RenderOptions {
        labels: [(
            "a".to_string(),
            r"$\begin{array}{C}a\\bbb\end{array}$".to_string(),
        )]
        .into(),
        ..RenderOptions::default()
    };
    let render = |latex: &str| render_latex(latex, font, &options).unwrap();
    assert_eq!(
        render(r"\newcolumntype{C}{l}\ref{a}\newcolumntype{C}{r}"),
        render(r"\newcolumntype{C}{l}\ref{a}")
    );
}

#[test]
fn newextarrow_checks_a_name_beginning_with_any_character() {
    // A first argument that is not `\` and a name is MathJax's error, a
    // character of several bytes too; `\é` (one character) is a name.
    let font = &bundled_font();
    let render = |latex: &str| render_latex(latex, font, &RenderOptions::default());
    assert!(matches!(
        render(r"\Newextarrow{é}{5,5}{8594}"),
        Err(Error::Parse { message, .. })
            if message == r"First argument to \Newextarrow must be a control sequence name"
    ));
    assert!(render(r"\Newextarrow{\é}{5,5}{8594}\é{a}").is_ok());
}

#[test]
fn a_forward_reference_has_its_own_bound_on_expansions() {
    // A reference laid out again after the formula defining its label
    // parses the tag with a budget of its own, not what that formula left.
    let font = &bundled_font();
    // 998 expansions and the tag's: that formula's budget all but used.
    let later = format!(
        r"\begin{{equation}}{}\tag{{$\a$}}\label{{t}}\end{{equation}}",
        r"\a".repeat(998)
    );
    let results = render_document(
        &[(r"\def\a{x}\ref{t}", Style::Text), (&later, Style::Display)],
        font,
        &RenderOptions::default(),
    );
    let glyphs = |dl: &DisplayList| -> String {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g.codepoint),
                _ => None,
            })
            .collect()
    };
    let first = glyphs(results[0].as_ref().unwrap());
    assert!(!first.contains('$'), "{first:?}");
}

#[test]
fn a_line_separator_after_a_backslash_is_a_control_symbol() {
    // `\` and U+2028 (which TeX reads as a space): an argument, not a panic.
    let font = &bundled_font();
    for latex in ["\\frac\\\u{2028}x", "\\frac\\\u{2029}x", "\\sqrt\\\u{2028}"] {
        let r = std::panic::catch_unwind(|| {
            render_latex(latex, font, &RenderOptions::default()).map(|_| ())
        });
        assert!(r.is_ok(), "{latex:?}");
    }
}

#[test]
fn physics_derivatives_dirac_notation_and_matrices() {
    // physics.sty's sections 2.5 to 2.7, as physics.sty expands them.
    let physics = RenderOptions {
        style: Style::Display,
        packages: vec!["physics".to_string()],
        ..Default::default()
    };
    check_with(
        "physics_derivatives_dirac_matrices",
        r"\dv{f}{x} \qc \pdv[2]{f}{x} \qc \pdv{f}{x}{y} \qc \dv*{f}{x} \qc \dd(\cos x)
        \qc \bra{\phi}\ket{\psi} \qc \ev{A}{\psi} \qc \mel{n}{H}{m} \qc \dyad{a}{b}
        \qc \mqty(\imat{2}) \qc \mqty[\xmat*{a}{2}{2}] \qc \mqty(\dmat[0]{a,b}) \qc \smqty|\pmat{y}|",
        &physics,
    );
    let font = &bundled_font();
    let glyphs = |src: &str| -> String {
        render_latex(src, font, &physics)
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g.codepoint),
                Item::Rule(_) => Some('—'),
                _ => None,
            })
            .collect()
    };
    for (src, expected) in [
        (r"\dd x", "d𝑥"),
        (r"\dd[3]{x}", "d3𝑥"),
        (r"\dv{x}", "—dd𝑥"),
        (r"\dv[2]{f}{x}", "—d2𝑓d𝑥2"),
        (r"\dv*{f}{x}", "d𝑓/d𝑥"),
        (r"\pdv{f}{x}{y}", "—𝜕2𝑓𝜕𝑥𝜕𝑦"),
        (r"\fdv{F}{g}", "—𝛿𝐹𝛿𝑔"),
        (r"\var{F}", "𝛿𝐹"),
        // A bra before a ket is their inner product, physics's \braket
        // (not braket's, a default package).
        (r"\bra{\phi}\ket{\psi}", "⟨𝜙|𝜓⟩"),
        (r"\braket{a}", "⟨𝑎|𝑎⟩"),
        (r"\op{a}", "|𝑎⟩⟨𝑎|"),
        (r"\ev{A}{\psi}", "⟨𝜓|𝐴|𝜓⟩"),
        (r"\mel{n}{H}{m}", "⟨𝑛|𝐻|𝑚⟩"),
        (r"\mqty{a&b\\c&d}", "𝑎𝑏𝑐𝑑"),
        (r"\mqty*(a&b\\c&d)", "⟮𝑎𝑏𝑐𝑑⟯"),
        (r"\mqty(\xmat*{a}{2}{3})", "(𝑎11𝑎12𝑎13𝑎21𝑎22𝑎23)"),
        (r"\mqty(\zmat{2})", "(0000)"),
        (r"\mqty(\pmat{x})", "(0110)"),
        (r"\mqty(\dmat[0]{a,b})", "(𝑎00𝑏)"),
    ] {
        assert_eq!(glyphs(src), expected, "{src}");
    }
    // Entries past eight follow the matrix, however many there are.
    assert_eq!(
        glyphs(r"\mqty(\dmat{1,2,3,4,5,6,7,8,9})")
            .chars()
            .filter(|c| *c == '9')
            .count(),
        1
    );
    let many = format!(r"\dmat{{{}}}", ",".repeat(140_000));
    assert!(std::panic::catch_unwind(|| render_latex(&many, font, &physics).map(|_| ())).is_ok());
    // A matrix's size is checked as MathJax checks it.
    for src in [r"\imat{a}", r"\xmat{a}{2.0}{2}", r"\xmat{a}{2}{+2}"] {
        assert!(
            matches!(render_latex(src, font, &physics), Err(Error::Parse { message, .. }) if message == "Invalid number"),
            "{src}"
        );
    }
    // One too large to set is the bound on expansions, before it is made:
    // the matrix's own length (50 by 50 is 5048 bytes, 51 by 51 is 5251, and
    // maxBuffer is 5120).
    assert!(render_latex(r"\imat{100000}", font, &physics).is_err());
    assert!(render_latex(r"\mqty(\xmat{a}{24}{24})", font, &physics).is_ok());
    assert!(render_latex(r"\mqty(\xmat{a}{50}{50})", font, &physics).is_ok());
    assert!(render_latex(r"\mqty(\xmat{a}{51}{51})", font, &physics).is_err());
}

#[test]
fn a_column_type_defined_in_a_tag_stays_in_it() {
    // A tag is set in a group, as TeX sets it in a box: what it defines,
    // column types too, is its own.
    let font = &bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    // The array's glyphs (the tags' texts differ).
    let render = |latex: &str| render_latex(latex, font, &options).unwrap().items;
    let array = r"\begin{array}{C}a\\bbb\end{array}";
    assert_eq!(
        render(&format!(
            r"\newcolumntype{{C}}{{l}}\tag{{$\newcolumntype{{C}}{{r}}$}}{array}"
        )),
        render(&format!(r"\newcolumntype{{C}}{{l}}\tag{{$$}}{array}"))
    );
}

#[test]
fn a_comment_in_a_decorated_cell_is_skipped() {
    // An `&` in a comment does not end the cell: the column's `<{+1}` comes
    // after the whole cell.
    let font = &bundled_font();
    let render = |latex: &str| render_latex(latex, font, &RenderOptions::default()).unwrap();
    assert_eq!(
        render("\\begin{array}{c<{+1}}a% &\nb\\end{array}"),
        render(r"\begin{array}{c}ab+1\end{array}")
    );
}

#[test]
fn a_tag_ending_in_a_control_space_of_any_white_character() {
    // `\` then U+2003 then a space: a control space, not a panic.
    let font = &bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    let r = std::panic::catch_unwind(|| {
        render_latex("x\\tag{\\\u{2003} }", font, &options).map(|_| ())
    });
    assert!(r.is_ok());
}

#[test]
fn a_decorated_cell_may_end_in_a_comment() {
    // The comment ends at its line break, before what the column adds.
    let font = &bundled_font();
    let render = |latex: &str| render_latex(latex, font, &RenderOptions::default()).unwrap();
    assert_eq!(
        render("\\begin{array}{c<{+1}}a% comment\n\\end{array}"),
        render(r"\begin{array}{c}a+1\end{array}")
    );
    assert_eq!(
        render("\\begin{array}{>{1+}c}a% comment\n\\end{array}"),
        render(r"\begin{array}{c}1+a\end{array}")
    );
    assert!(
        render_latex(
            "\\begin{array}{p{2em}}a% comment\n\\end{array}",
            font,
            &RenderOptions::default()
        )
        .is_ok()
    );
}

#[test]
fn a_decorated_cell_reads_control_words_and_verbatim_text_whole() {
    // `\hlinefoo` is one control word, not `\hline` then `foo`; the `&` in
    // `\verb|&|` is text, not the cell's end.
    let font = &bundled_font();
    let verb = RenderOptions {
        packages: vec!["verb".to_string()],
        ..RenderOptions::default()
    };
    let render = |latex: &str, options: &RenderOptions| render_latex(latex, font, options).unwrap();
    let plain = RenderOptions::default();
    assert_eq!(
        render(
            r"\newcommand{\hlinefoo}{x}\begin{array}{c<{+1}}\hlinefoo\end{array}",
            &plain
        ),
        render(r"\begin{array}{c}x+1\end{array}", &plain)
    );
    assert_eq!(
        render(r"\begin{array}{c<{+1}}\verb|&|\end{array}", &verb),
        render(r"\begin{array}{c}\verb|&|+1\end{array}", &verb)
    );
}

#[test]
fn amsmath_spaces_accents_dots_and_breaks() {
    // amsmath's commands MathJax lacks, as amsmath.dtx defines them.
    let font = &bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        ..RenderOptions::default()
    };
    let render = |latex: &str| render_latex(latex, font, &options).unwrap();
    for (src, same) in [
        // `\let\medspace\:`, `\let\thickspace\;`.
        (r"a\medspace b\thickspace c", r"a\:b\;c"),
        // `\def\Hat{\hat}` and the others.
        (
            r"\Hat a\Check b\Tilde c\Acute d\Grave e\Dot f\Ddot g\Breve h\Bar i\Vec j",
            r"\hat a\check b\tilde c\acute d\grave e\dot f\ddot g\breve h\bar i\vec j",
        ),
        // The marks are `\relax`.
        (r"a\DOTSB b\DOTSI c\DOTSX d", "abcd"),
        // `\dots` before a command whose definition starts with a mark.
        (r"a_1+\dots+a_n", r"a_1+\dotsb+a_n"),
        (r"x\dots\sum_i y", r"x\dotsb\sum_i y"),
        (r"\int\dots\int", r"\int\dotsi\int"),
        (r"A\dots\implies B", r"A\dotsb\implies B"),
        (
            r"\newcommand{\myop}{\DOTSB\mathop{\star}}x\dots\myop",
            r"x\dotsb\mathop{\star}",
        ),
        (r"\def\myint{\DOTSI\int}\dots\myint", r"\dotsi\int"),
        (
            r"\newcommand{\myx}{\DOTSX\mathbin{\#}}a\dots\myx b",
            r"a\dotso\,\mathbin{\#}b",
        ),
        // Without a mark, as MathJax's `\dots`.
        (
            r"\newcommand{\myy}{\mathop{y}}a,\dots\myy",
            r"a,\ldots\mathop{y}",
        ),
        // A formula has no pages to break.
        (r"a\displaybreak b\displaybreak[0]c", "abc"),
        (r"\allowdisplaybreaks a\allowdisplaybreaks[4]", "a"),
        (
            r"\begin{align}a&=b\displaybreak[3]\\c&=d\end{align}",
            r"\begin{align}a&=b\\c&=d\end{align}",
        ),
    ] {
        assert_eq!(render(src), render(same), "{src}");
    }
    for (src, message) in [
        (r"\allowdisplaybreaks[5]", "Invalid number"),
        (r"\displaybreak[x]", "Invalid number"),
        (
            r"\raisetag{x}",
            r"Missing dimension or its units for \raisetag",
        ),
    ] {
        assert!(
            matches!(render_latex(src, font, &options), Err(Error::Parse { message: m, .. }) if m == message),
            "{src}"
        );
    }
}

#[test]
fn hdotsfor_fills_columns_with_dots() {
    // amsmath's `\hdotsfor`: `\multicolumn{n}c` with leaders of dots
    // `\dotsspace@` (1.5mu) apart on each side, times the spread.
    let dl = check(
        "hdotsfor",
        r"\begin{pmatrix}
            a_{11} & a_{12} & a_{13} & a_{14} \\
            \hdotsfor{4} \\
            a_{41} & \hdotsfor[3]{2} & a_{44}
        \end{pmatrix}",
        Style::Display,
    );
    let font = &bundled_font();
    let dots = |dl: &DisplayList| -> Vec<f32> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) if g.codepoint == '.' => Some(g.x),
                _ => None,
            })
            .collect()
    };
    let x = |dl: &DisplayList, c: char| -> Vec<f32> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) if g.codepoint == c => Some(g.x),
                _ => None,
            })
            .collect()
    };
    let all = dots(&dl);
    // Across the four columns, from the first one's start to the last
    // one's end, and fewer, further apart, across two.
    let a = x(&dl, '𝑎');
    let (first, last) = (a[0], a[3]);
    // The rows' dots, in order: where x goes back is the next row's.
    let split = (1..all.len()).find(|&i| all[i] < all[i - 1]).unwrap();
    let wide = &all[..split];
    assert!(wide.len() > 10, "{all:?}");
    assert!(wide[0] >= first - 0.2 && wide[0] < first + 0.3, "{wide:?}");
    assert!(*wide.last().unwrap() > last, "{wide:?}");
    let narrow = &all[split..];
    assert!(
        narrow.len() >= 2 && narrow.len() < wide.len() / 2,
        "{narrow:?}"
    );
    let step = |d: &[f32]| d[1] - d[0];
    assert!(step(narrow) > 1.5 * step(wide));
    // Between the cells beside it.
    assert!(
        narrow[0] > a[4] && *narrow.last().unwrap() < a[5],
        "{narrow:?}"
    );
    // The cells after it come after the columns it spans.
    let sub = render_latex(
        r"\begin{matrix}a&b&c\\\hdotsfor{2}&x\end{matrix}",
        font,
        &RenderOptions::default(),
    )
    .unwrap();
    let plain = render_latex(
        r"\begin{matrix}a&b&c\\&&x\end{matrix}",
        font,
        &RenderOptions::default(),
    )
    .unwrap();
    assert_eq!(x(&sub, '𝑥'), x(&plain, '𝑥'));
    // As `\multicolumn`, it starts a cell of an array, and is a number of
    // columns.
    for (src, message) in [
        (r"\hdotsfor{2}", r"Misplaced \hdotsfor"),
        (
            r"\begin{matrix}a\hdotsfor{2}\end{matrix}",
            r"Misplaced \hdotsfor",
        ),
        (
            r"\begin{matrix}{\hdotsfor{2}}\end{matrix}",
            r"Misplaced \hdotsfor",
        ),
        (r"\begin{matrix}\hdotsfor{0}\end{matrix}", "Invalid number"),
        (
            r"\begin{matrix}\hdotsfor{1.5}\end{matrix}",
            "Invalid number",
        ),
        (r"\begin{matrix}\hdotsfor{n}\end{matrix}", "Invalid number"),
        (
            r"\begin{matrix}\hdotsfor[x]{2}\end{matrix}",
            "Invalid number",
        ),
        (
            r"\begin{eqnarray}a&\hdotsfor{3}\end{eqnarray}",
            r"Extra alignment tab has been changed to \cr",
        ),
        (
            r"\begin{alignat}{1}a&\hdotsfor{2}\end{alignat}",
            "Extra & on this line",
        ),
        (
            r"\begin{matrix}\hdotsfor{100000}\end{matrix}",
            "MathJax internal buffer size exceeded; is there a recursive macro call?",
        ),
    ] {
        assert!(
            matches!(render_latex(src, font, &RenderOptions::default()), Err(Error::Parse { message: m, .. }) if m == message),
            "{src}"
        );
    }
}

#[test]
fn intertext_keeps_the_alignment() {
    // amsmath's `\intertext`: a line of text between the rows, not
    // numbered, the rows on either side aligned as one alignment.
    let dl = check_with(
        "intertext",
        r"\begin{align}
            f(x) &= (x+1)^2 \\
            \intertext{and, expanding the square, $f$ is}
            f(x) &= x^2 + 2x + 1
        \end{align}",
        &numbered(24.0),
    );
    let x = |c: char| -> Vec<f32> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) if g.codepoint == c => Some(g.x),
                _ => None,
            })
            .collect()
    };
    let eq = x('=');
    assert_eq!(eq.len(), 2);
    assert!((eq[0] - eq[1]).abs() < 1e-4, "{eq:?}");
    // The text starts at the alignment's left edge.
    let f = x('𝑓');
    assert!((x('a')[0] - f[0]).abs() < 1e-4, "{:?} {f:?}", x('a'));
    let t = tags(&dl);
    assert_eq!(t.len(), 2);
    assert_eq!((t[0].1, t[1].1), (Some(1), Some(2)));
    // \belowdisplayskip and \abovedisplayskip around the text.
    assert!(t[1].3 - t[0].3 > 4.0, "{t:?}");
    // A row not ended before it is ended (`\\` is added).
    let font = &bundled_font();
    let render = |latex: &str| render_latex(latex, font, &numbered(24.0)).unwrap();
    assert_eq!(
        render(r"\begin{align}a&=b\intertext{so}c&=d\end{align}"),
        render(r"\begin{align}a&=b\\\intertext{so}c&=d\end{align}"),
    );
    assert_eq!(
        render(r"\begin{gather}\intertext{first}a\end{gather}")
            .tags
            .len(),
        1
    );
    // Only in `align` and `gather` and their relatives.
    for src in [
        r"\intertext{x}",
        r"\begin{aligned}a\\\intertext{x}b\end{aligned}",
        r"\begin{multline}a\\\intertext{x}b\end{multline}",
        r"\begin{align}a&={\intertext{x}}\end{align}",
    ] {
        assert!(
            matches!(render_latex(src, font, &numbered(24.0)), Err(Error::Parse { message, .. }) if message == r"Invalid use of \intertext"),
            "{src}"
        );
    }
}

#[test]
fn raisetag_moves_a_tag_on_its_own_line() {
    // amsmath's `\raisetag`: only a tag shifted to a line of its own moves.
    let font = &bundled_font();
    let narrow = RenderOptions {
        overflow: Overflow::Overflow,
        ..numbered(8.0)
    };
    let tag_y = |src: &str, options: &RenderOptions| -> f32 {
        tags(&render_latex(src, font, options).unwrap())[0].3
    };
    let src = r"E = E^0 - \frac{RT}{zF} \ln Q \tag{Nernst}";
    let raised = r"E = E^0 - \frac{RT}{zF} \ln Q \tag{Nernst}\raisetag{6pt}";
    assert!((tag_y(src, &narrow) - tag_y(raised, &narrow) - 0.6).abs() < 1e-4);
    assert_eq!(tag_y(src, &numbered(20.0)), tag_y(raised, &numbered(20.0)));
    // In an alignment, the row's tag; the left tags move up too.
    let rows = |raise: &str| {
        format!(r"\begin{{align}}a&=b\\ x+y+z+w+v+u+t+s &= rrrrrrrrrrrrr {raise}\end{{align}}")
    };
    let left = RenderOptions {
        tag_side: TagSide::Left,
        ..narrow.clone()
    };
    for options in [&narrow, &left] {
        let (before, after) = (
            tag_y(&rows(""), options),
            tag_y(&rows(r"\raisetag{-1em}"), options),
        );
        let t = |s: &str| tags(&render_latex(s, font, options).unwrap());
        assert_eq!(t(&rows("")).len(), 2);
        assert_eq!(before, after, "the first row's tag stays");
        let (b, a) = (t(&rows(""))[1].3, t(&rows(r"\raisetag{-1em}"))[1].3);
        assert!((a - b - 1.0).abs() < 1e-4, "{b} {a}");
    }
}

#[test]
fn hdotsfor_skips_the_column_template() {
    // \hdotsfor is \multispan: its cell is not wrapped in the column's
    // template, so a fixed-width, paragraph, `>{...}` or cramped column
    // still draws its dots.
    let font = &bundled_font();
    let dots = |src: &str| -> usize {
        render_latex(src, font, &RenderOptions::default())
            .unwrap()
            .items
            .iter()
            .filter(|i| matches!(i, Item::Glyph(g) if g.codepoint == '.'))
            .count()
    };
    for src in [
        r"\begin{array}{w{c}{3em}}a\\\hdotsfor{1}\end{array}",
        r"\begin{array}{p{3em}}a\\\hdotsfor{1}\end{array}",
        r"\begin{array}{m{3em}}a\\ \hdotsfor{1}\end{array}",
        r"\begin{array}{>{x}c<{y}}a\\\hdotsfor{1}\end{array}",
        r"\begin{crampedsubarray}{c}a\\\hdotsfor{1}\end{crampedsubarray}",
    ] {
        assert!(dots(src) > 0, "{src}");
    }
    // The `>{x}` and `<{y}` around the column's cells are left out of it.
    let glyphs: String = render_latex(
        r"\begin{array}{>{x}c<{y}}a\\\hdotsfor{1}\end{array}",
        font,
        &RenderOptions::default(),
    )
    .unwrap()
    .items
    .iter()
    .filter_map(|i| match i {
        Item::Glyph(g) if g.codepoint != '.' => Some(g.codepoint),
        _ => None,
    })
    .collect();
    assert_eq!(glyphs, "𝑥𝑎𝑦");
}

#[test]
fn hdotsfor_leaves_out_the_rules_it_spans() {
    // `\multispan` leaves out the templates of the columns it spans, and
    // their rules with them: a rule between them, and the first column's
    // leading one, stop at the dots' row; a rule before the span stays.
    let font = &bundled_font();
    let vertical = |src: &str| -> Vec<(f32, f32, f32)> {
        render_latex(src, font, &RenderOptions::default())
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Rule(r) if r.height > r.width => Some((r.x, r.y, r.height)),
                _ => None,
            })
            .collect()
    };
    let dots_y = |src: &str| -> f32 {
        render_latex(src, font, &RenderOptions::default())
            .unwrap()
            .items
            .iter()
            .find_map(|i| match i {
                Item::Glyph(g) if g.codepoint == '.' => Some(g.y),
                _ => None,
            })
            .unwrap()
    };
    let crosses = |rule: &(f32, f32, f32), y: f32| rule.1 <= y && y <= rule.1 + rule.2;
    // No rule through the dots, but the rule between a and b is there.
    let src = r"\begin{array}{|c|c|}a&b\\\hdotsfor{2}\end{array}";
    let (rules, y) = (vertical(src), dots_y(src));
    assert!(rules.len() >= 3, "{rules:?}");
    assert!(!rules.iter().any(|r| crosses(r, y)), "{rules:?} {y}");
    // A span of the last two columns: the rule before it goes through.
    let src = r"\begin{array}{c|c|c}a&b&c\\x&\hdotsfor{2}\end{array}";
    let (rules, y) = (vertical(src), dots_y(src));
    let first = rules.iter().map(|r| r.0).fold(f32::MAX, f32::min);
    assert!(
        rules.iter().any(|r| r.0 == first && crosses(r, y)),
        "{rules:?}"
    );
    assert!(
        !rules.iter().any(|r| r.0 != first && crosses(r, y)),
        "{rules:?}"
    );
}

#[test]
fn font_and_unit_packages() {
    // bbm, dsfont, bboldx, units and fontsizev3, loaded on request as
    // MathJax loads them.
    let font = &bundled_font();
    let with = |packages: &[&str]| RenderOptions {
        packages: packages.iter().map(|p| p.to_string()).collect(),
        ..Default::default()
    };
    let render = |src: &str, options: &RenderOptions| render_latex(src, font, options).unwrap();
    let glyphs = |list: &DisplayList| -> String {
        list.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g.codepoint),
                _ => None,
            })
            .collect()
    };
    let positions = |list: &DisplayList| -> Vec<(char, f32, f32)> {
        list.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some((g.codepoint, g.y, g.scale)),
                _ => None,
            })
            .collect()
    };
    // Their fonts are Unicode's double-struck alphabet, whatever the
    // version: bold, sans-serif, typewriter.
    let bbm = with(&["bbm"]);
    assert_eq!(
        glyphs(&render(r"\mathbbm{R1}\mathbbmss{A}\mathbbmtt{k}", &bbm)),
        "ℝ𝟙𝔸𝕜"
    );
    assert_eq!(glyphs(&render(r"\mathversion{bold}\mathbbm{N}", &bbm)), "ℕ");
    assert_eq!(glyphs(&render(r"\mathds{1N}", &with(&["dsfont"]))), "𝟙ℕ");
    // Without the package, the commands are undefined.
    assert!(render_latex(r"\mathds{1}", font, &Default::default()).is_err());
    // bboldx: Unicode's double-struck Greek letters and brackets where it
    // has them, the letter as it is where not; MathJax's \bfbblambda is
    // "οBB", a typo for λ.
    let bboldx = with(&["bboldx", "textmacros"]);
    assert_eq!(
        glyphs(&render(
            r"\mathbb{R}\bbGamma\bbPi\bbSigma\bbgamma\bbpi\bbalpha\bfbblambda\imathbb",
            &bboldx
        )),
        "ℝℾℿ⅀ℽℼαλı"
    );
    assert_eq!(
        glyphs(&render(
            r"\bbLparen\bbLbrack x\bbRbrack\bbRparen\bbLangle\bbRangle",
            &bboldx
        )),
        "⦅⟦𝑥⟧⦆⟪⟫"
    );
    assert_eq!(
        glyphs(&render(r"\text{\textbb{A}\txtbbGamma}", &bboldx)),
        "𝔸ℾ"
    );
    // units: the unit upright after the value and a thin space (`~` with
    // `loose`); \unitfrac a nice fraction of upright units.
    let units = with(&["units"]);
    assert_eq!(
        render(r"\units[5]{kg}", &units),
        render(r"5\,\mathrm{kg}", &Default::default())
    );
    // units.sty's name for it, \unit, too.
    assert_eq!(
        render(r"\unit[5]{kg}", &units),
        render(r"\units[5]{kg}", &units)
    );
    assert_eq!(
        render(r"\unitfrac[3]{m}{s}", &units),
        render(r"3\,\nicefrac[\mathrm]{m}{s}", &units)
    );
    let loose_ugly = RenderOptions {
        package_options: [(
            "units".to_string(),
            [
                ("loose".to_string(), "true".to_string()),
                ("ugly".to_string(), "true".to_string()),
            ]
            .into(),
        )]
        .into(),
        ..units.clone()
    };
    assert_eq!(
        render(r"\units[5]{kg}", &loose_ugly),
        render(r"5~\mathrm{kg}", &Default::default())
    );
    assert_eq!(
        render(r"\nicefrac[\mathsf]{1}{2}", &loose_ugly),
        render(r"\frac{\mathsf{1}}{\mathsf{2}}", &Default::default())
    );
    // \nicefrac as nicefrac.sty sets it: the parts a style smaller, the
    // numerator raised to an M's top (2.05pt in text style, 1.37pt in
    // script), the slash at the style's size; no font by default.
    let frac = positions(&render(r"M\nicefrac{1}{2}", &units));
    assert_eq!(frac[1].0, '1');
    assert!((frac[1].1 + 0.205).abs() < 1e-3 && (frac[1].2 - 0.7).abs() < 1e-4);
    assert_eq!((frac[2].0, frac[2].1, frac[2].2), ('/', 0.0, 1.0));
    assert_eq!((frac[3].0, frac[3].1), ('2', 0.0));
    assert!((frac[3].2 - 0.7).abs() < 1e-4);
    let script = positions(&render(r"x^{\nicefrac12}", &units));
    assert!((script[1].1 - script[2].1 + 0.137).abs() < 1e-3 && script[1].2 == 0.5);
    assert_eq!(glyphs(&render(r"\nicefrac{a}{b}", &units)), "𝑎/𝑏");
    // Each part is parsed once, whatever the style it is set in: nested
    // fractions are not parsed four times per level (which 6 levels would
    // take past the macro limit).
    let mut nested = "1".to_string();
    for _ in 0..40 {
        nested = format!(r"\nicefrac{{{nested}}}{{2}}");
    }
    assert_eq!(glyphs(&render(&nested, &units)).matches('/').count(), 40);
    // fontsizev3: LaTeX's commands keep LaTeX's sizes; its \Tiny is 0.6.
    let v3 = with(&["fontsizev3"]);
    assert_eq!(
        render(r"\small x \LARGE y", &v3),
        render(r"\small x \LARGE y", &Default::default())
    );
    assert!((positions(&render(r"\Tiny x", &v3))[0].2 - 0.6).abs() < 1e-4);
}

#[test]
fn intertext_leaves_the_rows_where_they_are() {
    // The text of `\intertext` takes no part in where the rows go: a long
    // one neither moves `gather`'s centered rows nor shrinks them or puts
    // their tags on lines of their own.
    let font = &bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        max_width: Some(30.0),
        tags: TagMode::All,
        ..Default::default()
    };
    let at = |src: &str, c: char| -> (f32, f32) {
        render_latex(src, font, &options)
            .unwrap()
            .items
            .iter()
            .find_map(|i| match i {
                Item::Glyph(g) if g.codepoint == c => Some((g.x, g.scale)),
                _ => None,
            })
            .unwrap()
    };
    let short = r"\begin{gather} a = b \\ \intertext{so} c = d \end{gather}";
    let long = r"\begin{gather} a = b \\ \intertext{so, by the lemma above and a long argument, we have} c = d \end{gather}";
    assert_eq!(at(short, '𝑎'), at(long, '𝑎'));
    assert_eq!(at(short, '𝑐'), at(long, '𝑐'));
}

#[test]
fn hdotsfor_counts_the_columns_of_the_preamble() {
    // `@{...}` and `!{...}` material is part of the template of the column
    // before it (array.sty): `\hdotsfor{n}` spans `n` of the preamble's
    // columns and the material after each, which `\multispan` leaves out.
    let font = &bundled_font();
    let glyphs = |src: &str| -> Vec<(char, f32)> {
        render_latex(src, font, &RenderOptions::default())
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some((g.codepoint, g.x)),
                _ => None,
            })
            .collect()
    };
    let x_of = |gs: &[(char, f32)], c: char| gs.iter().find(|g| g.0 == c).unwrap().1;
    let gs = glyphs(r"\begin{array}{c@{+}cc}a&b&c\\\hdotsfor{2}&x\end{array}");
    // x under c, the dots before it, and no `+` in the dots' row.
    assert!((x_of(&gs, '𝑥') - x_of(&gs, '𝑐')).abs() < 0.2, "{gs:?}");
    assert_eq!(gs.iter().filter(|g| g.0 == '+').count(), 1, "{gs:?}");
    // At the end of a row, the material after the last column too.
    let gs = glyphs(r"\begin{array}{cc!{+}}a&b\\x&\hdotsfor{1}\end{array}");
    assert_eq!(gs.iter().filter(|g| g.0 == '+').count(), 1, "{gs:?}");
    assert!(gs.iter().any(|g| g.0 == '.'), "{gs:?}");
}

#[test]
fn dots_looks_past_comments() {
    // TeX drops a comment when it reads the line, so `\dots`'s lookahead
    // sees the command after it.
    let font = &bundled_font();
    let render = |src: &str| render_latex(src, font, &RenderOptions::default()).unwrap();
    assert_eq!(
        render("x\\dots% comment\n\\sum_i y"),
        render(r"x\dots\sum_i y")
    );
    assert_eq!(
        render("x\\dots % one\n  % two\n \\int y"),
        render(r"x\dots\int y")
    );
}

/// The options of a package, as `RenderOptions::package_options` takes
/// them.
fn package_options(
    package: &str,
    values: &[(&str, &str)],
) -> std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> {
    [(
        package.to_string(),
        values
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    )]
    .into()
}

/// The characters a display list draws, in order.
fn drawn(dl: &DisplayList) -> String {
    dl.items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect()
}

#[test]
fn tagformat_formats_numbers_tags_and_references() {
    // MathJax's TagFormat tests, with their functions as templates:
    // `number: n => "A"+n`, `tag: t => "["+t+"]"`.
    let font = &bundled_font();
    let options = RenderOptions {
        tags: TagMode::Ams,
        packages: vec!["tagformat".into()],
        package_options: package_options("tagformat", &[("number", "A{n}"), ("tag", "[{tag}]")]),
        ..Default::default()
    };
    let results = render_document(
        &[
            (r"\begin{equation}x\label{a}\end{equation}", Style::Display),
            (r"x \tag{x}", Style::Display),
            (r"\ref{a}, \eqref{a}", Style::Text),
        ],
        font,
        &options,
    );
    let first = results[0].as_ref().unwrap();
    // The number in `number`'s template, the tag in `tag`'s; `\ref` shows
    // the number unformatted, `\eqref` in the tag's form.
    assert_eq!(first.tags[0].text, "[A1]");
    assert_eq!(first.tags[0].reference, "A1");
    assert_eq!(first.tags[0].number, Some(1));
    assert_eq!(results[1].as_ref().unwrap().tags[0].text, "[x]");
    assert_eq!(drawn(results[2].as_ref().unwrap()), "A1,[A1]");
    // `ref` formats `\eqref` alone.
    let custom = RenderOptions {
        package_options: package_options("tagformat", &[("ref", "**{tag}**")]),
        ..options.clone()
    };
    let results = render_document(
        &[(
            r"\begin{align}x \label{test}\tag{x}\\ \eqref{test} \end{align}",
            Style::Display,
        )],
        font,
        &custom,
    );
    let list = results[0].as_ref().unwrap();
    assert_eq!(list.tags[0].text, "(x)");
    assert!(drawn(list).contains("**x**"), "{}", drawn(list));
    // `tag` is mathtools' default tag form: \usetagform{default} goes back
    // to it, another form replaces it.
    let mathtools = RenderOptions {
        package_options: package_options("tagformat", &[("tag", "|{tag}|")]),
        ..options.clone()
    };
    let results = render_document(
        &[
            (
                r"\newtagform{b}{<}{>}\usetagform{b}\begin{equation}x\end{equation}",
                Style::Display,
            ),
            (
                r"\usetagform{default}\begin{equation}y\end{equation}",
                Style::Display,
            ),
        ],
        font,
        &mathtools,
    );
    assert_eq!(results[0].as_ref().unwrap().tags[0].text, "<1>");
    assert_eq!(results[1].as_ref().unwrap().tags[0].text, "|2|");
    // MathJax's `id` and `url` make MathML ids and URLs: not supported; a
    // template without `{tag}` has nowhere to put the tag.
    for bad in [("id", "x"), ("url", "y"), ("tag", "[]"), ("ref", "**")] {
        let options = RenderOptions {
            package_options: package_options("tagformat", &[bad]),
            ..options.clone()
        };
        assert!(
            matches!(render_latex("x", font, &options), Err(Error::Options(_))),
            "{bad:?}"
        );
    }
    // Not loaded, its options change nothing.
    let unloaded = RenderOptions {
        style: Style::Display,
        packages: Vec::new(),
        ..options.clone()
    };
    let dl = render_latex(r"x\tag{1}", font, &unloaded).unwrap();
    assert_eq!(dl.tags[0].text, "(1)");
}

/// The message of the parse error `latex` gives.
fn parse_error_of(latex: &str, options: &RenderOptions) -> String {
    match render_latex(latex, &bundled_font(), options) {
        Err(Error::Parse { message, .. }) => message,
        other => panic!("{latex}: {other:?}"),
    }
}

#[test]
fn setoptions_sets_options_from_the_formula() {
    let font = &bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        packages: vec!["setoptions".into(), "units".into()],
        ..Default::default()
    };
    let render = |src: &str, options: &RenderOptions| render_latex(src, font, options).unwrap();
    // `tagSide` moves the tag, as the host's `tag_side` does.
    let left = RenderOptions {
        tag_side: TagSide::Left,
        ..options.clone()
    };
    let set = render(r"\setOptions{tagSide=left} a=b\tag{1}", &options);
    let host = render(r"a=b\tag{1}", &left);
    assert_eq!(set.tags[0].x, host.tags[0].x);
    assert!(set.tags[0].x < render(r"a=b\tag{1}", &options).tags[0].x);
    assert_eq!(
        render(
            r"\setOptions[tex]{tagSide=left}\setOptions{tagSide=right} a\tag{1}",
            &left
        )
        .tags[0]
            .x,
        render(r"a\tag{1}", &options).tags[0].x
    );
    // A package's option, as its configuration sets it.
    assert_eq!(
        render(r"\setOptions[units]{loose=true} \units[1]{kg}", &options),
        render(r"1~\mathrm{kg}", &options)
    );
    assert_eq!(
        render(r"\setOptions[units]{loose} \units[1]{kg}", &options),
        render(r"1~\mathrm{kg}", &options)
    );
    // `\require[options]{package}` loads it and sets them.
    let require = RenderOptions {
        packages: vec!["setoptions".into()],
        ..options.clone()
    };
    assert_eq!(
        render(r"\require[ugly=true]{units} \nicefrac{a}{b}", &require),
        render(r"\frac{a}{b}", &options)
    );
    assert!(render_latex(r"\Require{cancel}\cancel{x}", font, &require).is_ok());
    // In a document they last for the formulas after; in `render_latex`,
    // for the one formula.
    let results = render_document(
        &[
            (
                r"\setOptions{tagSide=left}\setOptions[units]{loose}",
                Style::Text,
            ),
            (r"a=b\tag{1}", Style::Display),
            (r"\units[1]{kg}", Style::Text),
        ],
        font,
        &options,
    );
    assert_eq!(results[1].as_ref().unwrap().tags[0].x, host.tags[0].x);
    assert_eq!(
        results[2].as_ref().unwrap(),
        &render(
            r"1~\mathrm{kg}",
            &RenderOptions {
                style: Style::Text,
                ..options.clone()
            }
        )
    );
    assert_eq!(
        render(r"\units[1]{kg}", &options),
        render(r"1\,\mathrm{kg}", &options)
    );
    // MathJax's errors.
    for (src, message) in [
        (r"\setOptions{x=y}", r#"Invalid TeX option "x""#),
        (
            r"\setOptions{tags=all}",
            r#"Option "tags" is not allowed to be set"#,
        ),
        (r"\setOptions[abc]{x=y}", "Not a defined package: abc"),
        (
            r"\setOptions[setoptions]{setoptions=true}",
            r#"Options can't be set for package "setoptions""#,
        ),
        (
            r"\setOptions[ams]{x=y}",
            r#"Invalid option "x" for package "ams""#,
        ),
        (
            r"\require[x=1]{units}",
            r#"Invalid option "x" for package "units""#,
        ),
        // Not MathJax's: the jax's bounds may not be raised (MathJax's
        // list has `maxMaxros`), ...
        (
            r"\setOptions{maxMacros=100000}",
            r#"Option "maxMacros" is not allowed to be set"#,
        ),
        (
            r"\setOptions{maxTemplateSubtitutions=1}",
            r#"Option "maxTemplateSubtitutions" is not allowed to be set"#,
        ),
        (
            r"\setOptions{maxBuffer=1}",
            r#"Option "maxBuffer" is not allowed to be set"#,
        ),
        (
            r"\setOptions{packages=x}",
            r#"Option "packages" is not allowed to be set"#,
        ),
        // ... an option formula-core does not read is an error, ...
        (
            r"\setOptions[ams]{multlineWidth=50%}",
            r#"Option "multlineWidth" of package "ams" has no effect when set in a formula"#,
        ),
        (
            r"\setOptions{tagIndent=1em}",
            r#"Option "tagIndent" has no effect when set in a formula"#,
        ),
        (
            r"\setOptions{tagSide=top}",
            "Value for key 'tagSide' is not of the expected type",
        ),
        // ... and so is a regular expression.
        (
            r"\setOptions[ams]{operatornamePattern=/^[a-z0-9]+/i}",
            r#"Option "operatornamePattern" can't be set to a regular expression"#,
        ),
    ] {
        assert_eq!(parse_error_of(src, &options), message, "{src}");
    }
    // The host's policy, `allowOptions` with dotted keys.
    let policy = |values: &[(&str, &str)]| RenderOptions {
        package_options: package_options("setoptions", values),
        ..options.clone()
    };
    let closed = policy(&[
        ("allowPackageDefault", "false"),
        ("allowOptions.units", "true"),
    ]);
    assert_eq!(
        parse_error_of(r"\setOptions[physics]{arrowdel=true}", &closed),
        r#"Options can't be set for package "physics""#
    );
    assert!(render_latex(r"\setOptions[units]{loose=true}", font, &closed).is_ok());
    let one = policy(&[
        ("allowOptionsDefault", "false"),
        ("allowOptions.units.ugly", "true"),
    ]);
    assert!(render_latex(r"\setOptions[units]{ugly=true}", font, &one).is_ok());
    assert_eq!(
        parse_error_of(r"\setOptions[units]{loose=true}", &one),
        r#"Option "loose" is not allowed to be set for package units"#
    );
    for bad in [
        policy(&[("allowOptions", "true")]),
        policy(&[("allowOptions.nope", "true")]),
        policy(&[("allowOptions.units", "yes")]),
        policy(&[
            ("allowOptions.units", "true"),
            ("allowOptions.units.ugly", "true"),
        ]),
    ] {
        assert!(matches!(
            render_latex("x", font, &bad),
            Err(Error::Options(_))
        ));
    }
}

#[test]
fn noerrors_shows_the_source_of_a_formula_with_an_error() {
    let font = &bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        tags: TagMode::All,
        packages: vec!["noerrors".into()],
        ..Default::default()
    };
    let src = "x^\n\\frac{a}";
    let Rendered { list, error } = render_latex_recover(src, font, &options).unwrap();
    // The error, as render_latex gives it.
    assert_eq!(Some(render_latex(src, font, &options).unwrap_err()), error);
    assert!(matches!(error, Some(Error::Parse { .. })));
    // The source as text (its line break a space), red on a yellow rule
    // as wide and tall as it, not numbered (a space draws no glyph).
    assert_eq!(drawn(&list), "x^\\frac{a}");
    let red = Some(Color::rgb(255, 0, 0));
    assert!(list.items.iter().all(|i| match i {
        Item::Glyph(g) => g.color == red,
        Item::Rule(r) => r.color == Some(Color::rgb(255, 255, 0)),
        Item::Path(_) => false,
    }));
    let Item::Rule(background) = &list.items[0] else {
        panic!("{:?}", list.items[0])
    };
    assert_eq!(
        (background.x, background.width, background.height),
        (0.0, list.width, list.ascent + list.descent)
    );
    assert!(list.tags.is_empty());
    check_snapshot("noerrors", &list);
    // A formula without an error, as render_latex gives it.
    let ok = render_latex_recover(r"\frac{a}{b}", font, &options).unwrap();
    assert_eq!(ok.error, None);
    assert_eq!(
        ok.list,
        render_latex(r"\frac{a}{b}", font, &options).unwrap()
    );
    // Without noerrors, the error alone; an error in the options too.
    let plain = RenderOptions {
        packages: Vec::new(),
        ..options.clone()
    };
    assert!(matches!(
        render_latex_recover(src, font, &plain),
        Err(Error::Parse { .. })
    ));
    let bad = RenderOptions {
        packages: vec!["noerrors".into(), "nope".into()],
        ..options.clone()
    };
    assert!(matches!(
        render_latex_recover(src, font, &bad),
        Err(Error::Options(_))
    ));
    // In a document: each formula with an error is its source, a label
    // defined twice too (MathJax's "Label 'a' multiply defined"), and the
    // numbering goes on.
    let formulas = [
        (r"\begin{equation}a\label{a}\end{equation}", Style::Display),
        (r"\frac{", Style::Text),
        (r"\begin{equation}b\label{a}\end{equation}", Style::Display),
        (r"\begin{equation}c\end{equation}", Style::Display),
    ];
    let results = render_document_recover(&formulas, font, &options);
    let rendered = |i: usize| results[i].as_ref().unwrap();
    assert_eq!(rendered(0).error, None);
    assert!(matches!(rendered(1).error, Some(Error::Parse { .. })));
    assert_eq!(drawn(&rendered(1).list), r"\frac{");
    assert_eq!(rendered(2).error, Some(Error::DuplicateLabel("a".into())));
    assert_eq!(drawn(&rendered(2).list), formulas[2].0);
    assert_eq!(rendered(3).list.tags[0].text, "(2)");
    // render_document gives the lists.
    let lists = render_document(&formulas, font, &options);
    assert_eq!(lists[1].as_ref().unwrap(), &rendered(1).list);
    let without = render_document(&formulas, font, &plain);
    assert!(without[1].is_err() && without[2].is_err());
}

/// Checks `dl`'s SVG against `tests/snapshots/<name>.svg`.
fn check_snapshot(name: &str, dl: &DisplayList) {
    let font = &bundled_font();
    let actual = svg::to_svg(&dl.snapshot, font, 48.0);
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
        let expected = std::fs::read_to_string(&file)
            .unwrap_or_else(|_| panic!("missing snapshot {}", file.display()));
        assert!(expected == actual, "{name}: snapshot differs");
    }
}

#[test]
fn tagformat_templates_are_kept_as_given() {
    // A template is text: "true" is a number like any other, and spaces
    // around a template are kept.
    let font = &bundled_font();
    let with = |number: &str| RenderOptions {
        style: Style::Display,
        tags: TagMode::Ams,
        packages: vec!["tagformat".into()],
        package_options: package_options("tagformat", &[("number", number)]),
        ..Default::default()
    };
    let tag = |number: &str| {
        render_latex(r"\begin{equation}x\end{equation}", font, &with(number))
            .unwrap()
            .tags[0]
            .clone()
    };
    assert_eq!(tag("true").text, "(true)");
    assert_eq!(tag("false").reference, "false");
    assert_eq!(tag(" {n} ").reference, " 1 ");
}

#[test]
fn mhchem() {
    // mhchem, loaded on request (or by autoload, at its first \ce or \pu):
    // \ce and \pu as mhchemParser writes them in TeX, MathJax's mhchem
    // arrows and bonds drawn from the font's arrows and rules.
    let font = &bundled_font();
    let with = RenderOptions {
        packages: vec!["mhchem".to_string()],
        ..Default::default()
    };
    check_with("mhchem_equation", r"\ce{CO2 + C -> 2 CO}", &with);
    check_with(
        "mhchem_formulas",
        r"\ce{^{227}_{90}Th+}\quad\ce{[AgCl2]-}\quad\ce{CrO4^2-}\quad\ce{H2O(l)}\quad\ce{2H2 + O2 ->[\Delta] 2H2O v}",
        &with,
    );
    let arrows = check_with(
        "mhchem_arrows",
        r"\ce{A <=> B <=>>[x][y] C <<=> D <--> E <-> F}",
        &with,
    );
    check_with(
        "mhchem_bonds",
        r"\ce{A-B=C#D}\quad\ce{A\bond{~}B\bond{~-}C\bond{~=}D\bond{-~-}E\bond{...}F}",
        &with,
    );
    check_with(
        "mhchem_units",
        r"\pu{1.2e3 kJ//mol} = \pu{123 J*s} = \pu{1234567 m}",
        &with,
    );
    // The characters of MathJax's mhchem font (its Private Use Area) are
    // not drawn as glyphs: the font has none of them.
    let pua = |dl: &DisplayList| {
        dl.items.iter().any(
            |i| matches!(i, Item::Glyph(g) if ('\u{E000}'..='\u{F8FF}').contains(&g.codepoint)),
        )
    };
    assert!(!pua(&arrows));
    let render = |src: &str, options: &RenderOptions| render_latex(src, font, options).unwrap();
    // Autoloaded by \ce, and \require{mhchem}: the same as loaded by the
    // host.
    assert_eq!(
        render(r"\ce{H2O}", &Default::default()).items,
        render(r"\ce{H2O}", &with).items
    );
    assert_eq!(
        render(r"\require{mhchem}\ce{H2O}", &Default::default()).items,
        render(r"\ce{H2O}", &with).items
    );
    // \ce{H2O} is mhchemParser's TeX.
    assert_eq!(
        render(r"\ce{H2O}", &with).items,
        render(
            r"{\mathrm{H}{\vphantom{A}}_{\smash[t]{2}}\mathrm{O}}",
            &with
        )
        .items
    );
    // A reaction arrow is at least as long as \longrightarrow, and grows
    // with its label.
    let width = |src: &str| render(src, &with).width;
    let plain = width(r"\ce{A -> B}");
    assert!(
        (plain - width(r"\mathrm{A} {}\mathrel{\longrightarrow}{} \mathrm{B}")).abs() < 1e-3,
        "{plain}"
    );
    assert!(width(r"\ce{A ->[long label] B}") > plain + 1.0);
    // mhchemParser's errors are TeX errors.
    let err = render_latex(r"\ce{\bond{foo}}", font, &with).unwrap_err();
    assert!(err.to_string().contains("mhchem bug T"), "{err}");
}

#[test]
fn bussproofs() {
    // bussproofs' proof trees, as bussproofs.sty lays them out: each line
    // spans its premises' conclusions with 4pt beyond them, the conclusion
    // centered under it, the labels beside it, 3pt from it and centered on
    // it.
    let font = &bundled_font();
    let with = RenderOptions {
        packages: vec!["bussproofs".to_string()],
        ..Default::default()
    };
    check_with(
        "proof_tree",
        r"\begin{prooftree}\AXC{$P$}\AXC{$P\to Q$}\RL{$\to_E$}\BIC{$Q$}\AXC{$Q\to R$}\LL{$\ast$}\BIC{$R$}\RL{$\to_I$}\UIC{$P\to R$}\end{prooftree}",
        &with,
    );
    check_with(
        "proof_tree_lines",
        r"\begin{prooftree}\AXC{A}\doubleLine\UIC{B}\dottedLine\UIC{C}\dashedLine\UIC{D}\noLine\UIC{E}\end{prooftree}\qquad\begin{prooftree}\rootAtTop\AXC{A}\AXC{B}\BIC{C}\UIC{D}\end{prooftree}\qquad\begin{prooftree}\Axiom$\Gamma\fCenter\vdash A$\UnaryInf$\Gamma, B\fCenter\vdash A\land B$\end{prooftree}",
        &with,
    );
    let render = |src: &str| render_latex(src, font, &with).unwrap();
    let glyph = |dl: &DisplayList, c: char| -> (f32, f32, f32) {
        dl.items
            .iter()
            .find_map(|i| match i {
                Item::Glyph(g) if g.codepoint == c => {
                    Some((g.x, g.y, font.glyph(c).map_or(0.0, |m| m.advance) * g.scale))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {c}"))
    };
    let rules = |dl: &DisplayList| -> Vec<(f32, f32, f32, f32)> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Rule(r) => Some((r.x, r.y, r.width, r.height)),
                _ => None,
            })
            .collect()
    };
    let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
    let dl = render(
        r"\begin{prooftree}\AxiomC{A}\AxiomC{B}\LeftLabel{L}\RightLabel{R}\BinaryInfC{C}\end{prooftree}",
    );
    let [(x, y, width, height)] = rules(&dl)[..] else {
        panic!("{:?}", rules(&dl))
    };
    let (a, b, c) = (glyph(&dl, 'A'), glyph(&dl, 'B'), glyph(&dl, 'C'));
    // The line: from 4pt before A to 4pt after B, 0.4pt thick; A and B
    // \defaultHypSeparation (.2in) apart, beside their overhangs.
    assert!(
        close(x, a.0 - 0.4) && close(x + width, b.0 + b.2 + 0.4),
        "{x} {width}"
    );
    assert!(close(b.0 - (a.0 + a.2), 0.8 + 1.4454) && close(height, 0.04));
    // C centered under it, `\extraVskip` below.
    assert!(close(c.0 + c.2 / 2.0, x + width / 2.0));
    assert!(c.1 > y + height && a.1 < y);
    // The labels beside the line, 3pt from it, centered on it.
    let (l, r) = (glyph(&dl, 'L'), glyph(&dl, 'R'));
    assert!(close(l.0 + l.2, x - 0.3) && close(r.0, x + width + 0.3));
    let middle = |c: char, at: (f32, f32, f32)| {
        let m = font.glyph(c).unwrap();
        at.1 - (m.ascent - m.descent) / 2.0
    };
    assert!(close(middle('L', l), y + height / 2.0), "{l:?} {y}");
    assert!(close(middle('R', r), y + height / 2.0));
    // A unary inference: the conclusion centered under the premise; a
    // sequent's centered at their \fCenter.
    let dl = render(r"\begin{prooftree}\AxiomC{Wide}\UnaryInfC{B}\end{prooftree}");
    let (w, b) = (glyph(&dl, 'W'), glyph(&dl, 'B'));
    let e = glyph(&dl, 'e');
    assert!(close(b.0 + b.2 / 2.0, (w.0 + e.0 + e.2) / 2.0));
    let dl =
        render(r"\begin{prooftree}\Axiom$A\fCenter BBB$\UnaryInf$AAA\fCenter B$\end{prooftree}");
    let as_: Vec<(f32, f32)> = dl
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) if g.codepoint == '𝐴' => Some((g.x, g.y)),
            _ => None,
        })
        .collect();
    let top = as_.iter().map(|a| a.1).fold(f32::INFINITY, f32::min);
    let premise = as_.iter().find(|a| a.1 == top).unwrap().0;
    let last = as_
        .iter()
        .filter(|a| a.1 > top)
        .map(|a| a.0)
        .fold(f32::NEG_INFINITY, f32::max);
    assert_eq!(as_.len(), 4);
    assert!(close(premise, last), "{as_:?}");
    // Proof commands outside a tree, and a tree badly specified, are
    // MathJax's errors.
    let err = render_latex(r"\AxiomC{A}", font, &with).unwrap_err();
    assert!(
        err.to_string().contains("Proof commands only allowed"),
        "{err}"
    );
    let err = render_latex(
        r"\begin{prooftree}\AxiomC{A}\BinaryInfC{B}\end{prooftree}",
        font,
        &with,
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("Proof tree badly specified"),
        "{err}"
    );
    // Autoloaded by `prooftree`.
    let src = r"\begin{prooftree}\AxiomC{A}\UnaryInfC{B}\end{prooftree}";
    assert_eq!(
        render_latex(src, font, &Default::default()).unwrap().items,
        render(src).items
    );
}
/// The glyphs of a display list, in order.
fn glyph_text(list: &DisplayList) -> String {
    list.items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g.codepoint),
            _ => None,
        })
        .collect()
}

#[test]
fn amscd_commutative_diagram() {
    // amscd (amscd.sty, MathJax's `amscd`), loaded when asked for: `CD`'s
    // arrows as amscd.sty draws them.
    let amscd = RenderOptions {
        style: Style::Display,
        packages: vec!["amscd".to_string()],
        ..Default::default()
    };
    let dl = check_with(
        "amscd",
        r"\begin{CD}A @>a>b> B @<<< C\\@VlVrV @| @AAA\\D @= E @>\text{long label}>> F\end{CD}",
        &amscd,
    );
    // `@VlVrV` and `@AAA`, `\Big` arrows (assembled from pieces).
    let text = glyph_text(&dl);
    assert!(text.contains('↓') && text.contains('↑'), "{text}");
    // `@=`: two rules \minCDarrowwidth (2.5pc) long.
    let rules = dl
        .items
        .iter()
        .filter(|i| matches!(i, Item::Rule(r) if (r.width - 3.0).abs() < 1e-3))
        .count();
    assert_eq!(rules, 2);
    let font = &bundled_font();
    let width = |src: &str| render_latex(src, font, &amscd).unwrap().width;
    // An arrow is at least \minCDarrowwidth long, and as long as its
    // labels need.
    let plain = width(r"\begin{CD}A @>>> B\end{CD}");
    assert!(plain > 3.0, "{plain}");
    let wide = width(r"\minCDarrowwidth{5em}\begin{CD}A @>>> B\end{CD}");
    assert!((wide - plain - 2.0).abs() < 0.05, "{plain} {wide}");
    let label = width(r"\begin{CD}A @>\text{a much longer label}>> B\end{CD}");
    assert!(label > plain + 1.0, "{plain} {label}");
    // Not loaded by default, but `CD` loads it (MathJax's autoload), as
    // `\require{amscd}` does; `@` outside a diagram is misplaced.
    let plain_options = RenderOptions::default();
    assert!(render_latex(r"A @>>> B", font, &plain_options).is_ok());
    assert!(render_latex(r"\begin{CD}A @>>> B\end{CD}", font, &plain_options).is_ok());
    assert!(render_latex(r"\require{amscd}A @>>> B", font, &plain_options).is_err());
    assert!(render_latex(r"A @>>> B", font, &amscd).is_err());
}

#[test]
fn cases_numcases() {
    // cases.sty's `numcases` and `subnumcases`: each row numbered, after
    // a left-hand side and a brace as tall as the rows.
    let cases = RenderOptions {
        style: Style::Display,
        tags: TagMode::Ams,
        max_width: Some(30.0),
        packages: vec!["cases".to_string()],
        ..Default::default()
    };
    let dl = check_with(
        "numcases",
        r"\begin{numcases}{|x| =} x & for $x \geq 0$ \\ -x & for $x < 0$ \end{numcases}",
        &cases,
    );
    let tags: Vec<_> = dl.tags.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(tags, ["(1)", "(2)"]);
    let font = &bundled_font();
    let sub = render_latex(
        r"\begin{subnumcases}{f(x)=} 1 & if $x > 0$ \\ 0 \tag{Z} & else \\ 2 & otherwise \end{subnumcases}",
        font,
        &RenderOptions {
            equation_counter: 4,
            ..cases.clone()
        },
    )
    .unwrap();
    let tags: Vec<_> = sub.tags.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(tags, ["(5a)", "(Z)", "(5b)"]);
    // The second column is text, with no `&` in it.
    let err = render_latex(r"\begin{numcases}{A} x & y & z\end{numcases}", font, &cases);
    assert!(err.is_err());
}

#[test]
fn empheq_material_beside_a_display() {
    // empheq.sty's `empheq`: material on either side of a display, its
    // delimiters as tall as the display; the equation numbers stay at the
    // margin.
    let empheq = RenderOptions {
        style: Style::Display,
        tags: TagMode::Ams,
        max_width: Some(30.0),
        packages: vec!["empheq".to_string()],
        ..Default::default()
    };
    let dl = check_with(
        "empheq",
        r"\begin{empheq}[left={L \Rightarrow \empheqlbrace}, right=\empheqrbrace]{align}
        E &= mc^2 \\ Y &= \sum_{n=1}^\infty \frac{1}{n^2}
        \end{empheq}",
        &empheq,
    );
    let tags: Vec<_> = dl.tags.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(tags, ["(1)", "(2)"]);
    // The braces are as tall as the display: taller than one alone.
    let font = &bundled_font();
    let alone = render_latex(r"\empheqlbrace", font, &empheq).unwrap();
    assert!(dl.ascent + dl.descent > 2.0 * (alone.ascent + alone.descent));
    // Each environment empheq takes, with its sides.
    for src in [
        r"\begin{empheq}[left=x\empheql(,right=\empheqr)y]{equation} a=b \end{empheq}",
        r"\begin{empheq}[left=x\empheql(,right=\empheqr)y]{align*} a&=b\\c&=d \end{empheq}",
        r"\begin{empheq}[left=x\empheql(,right=\empheqr)y]{gather} a=b\\c=d \end{empheq}",
        r"\begin{empheq}[left=x\empheql(,right=\empheqr)y]{flalign} a&=b\\c&=d \end{empheq}",
        r"\begin{empheq}[left=x\empheql(,right=\empheqr)y]{alignat=2} a&=b&c&=d \end{empheq}",
        r"\begin{empheq}[left=x\empheql(,right=\empheqr)y]{multline} a+b\\c+d \end{empheq}",
    ] {
        render_latex(src, font, &empheq).unwrap_or_else(|e| panic!("{src}: {e:?}"));
    }
    assert!(
        render_latex(r"\begin{empheq}{split} a \end{empheq}", font, &empheq).is_err(),
        "split is not one of empheq's environments"
    );
}

#[test]
fn begingroup_groups_definitions() {
    // MathJax's begingroup: definitions in `\begingroup ... \endgroup` last
    // to its end, from formula to formula, unless `\global`.
    let options = RenderOptions {
        style: Style::Display,
        packages: vec!["begingroup".to_string()],
        ..Default::default()
    };
    let formulas = [
        (r"\def\x{A}\x\begingroup\def\x{B}\x", Style::Display),
        (r"\x\global\def\y{C}\endgroup\x\y", Style::Display),
        (r"\endgroup", Style::Display),
    ];
    let results = render_document(&formulas, &bundled_font(), &options);
    let text = |i: usize| glyph_text(results[i].as_ref().unwrap());
    assert_eq!(text(0), "𝐴𝐵");
    assert_eq!(text(1), "𝐵𝐴𝐶");
    assert!(results[2].is_err());
}

#[test]
fn begingroup_definitions_hold_for_references_in_the_group() {
    // A reference's text is parsed with the definitions in force where the
    // `\ref` is, a group's included (MathJax: `B` then `A`).
    let options = RenderOptions {
        style: Style::Display,
        packages: vec!["begingroup".to_string()],
        labels: [("e".to_string(), r"$\x$".to_string())].into(),
        ..Default::default()
    };
    let list = render_latex(
        r"\def\x{A}\begingroup\def\x{B}\ref{e}\endgroup\ref{e}",
        &bundled_font(),
        &options,
    )
    .unwrap();
    assert_eq!(glyph_text(&list), "𝐵𝐴");
}

#[test]
fn subnumcases_take_one_number_in_a_document() {
    // A subnumcases block is one equation, its rows lettered: the next
    // equation of the document takes the next number.
    let options = RenderOptions {
        packages: vec!["cases".to_string()],
        ..numbered(30.0)
    };
    let formulas = [
        (
            r"\begin{subnumcases}{f(x)=} 1 & if $x>0$ \\ 0 & otherwise \end{subnumcases}",
            Style::Display,
        ),
        (
            r"\begin{equation} y \label{y} \end{equation}",
            Style::Display,
        ),
        (r"\ref{y}", Style::Text),
    ];
    let lists: Vec<DisplayList> = render_document(&formulas, &bundled_font(), &options)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let texts = |dl: &DisplayList| dl.tags.iter().map(|t| t.text.clone()).collect::<Vec<_>>();
    assert_eq!(texts(&lists[0]), ["(1a)", "(1b)"]);
    assert_eq!(texts(&lists[1]), ["(2)"]);
    assert_eq!(lists[1].tags[0].reference, "2");
}

#[test]
fn empheq_sides_keep_clear_of_multline_rows() {
    // Every line of an empheq multline is set between its sides: a wide
    // middle line is scaled to fit between them, not over them.
    let options = RenderOptions {
        style: Style::Display,
        max_width: Some(12.0),
        overflow: Overflow::Scale,
        packages: vec!["empheq".to_string()],
        ..Default::default()
    };
    let dl = render_latex(
        r"\begin{empheq}[left=L\Rightarrow,right=\Leftarrow R]{multline*} a \\ b+b+b+b+b+b+b+b+b+b+b+b+b+b \\ c \end{empheq}",
        &bundled_font(),
        &options,
    )
    .unwrap();
    let x = |c: char| -> Vec<f32> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) if g.codepoint == c => Some(g.x),
                _ => None,
            })
            .collect()
    };
    let left_side = x('⇒')[0];
    let right_side = x('⇐')[0];
    let b = x('𝑏');
    let (first, last) = (b[0], *b.last().unwrap());
    assert!(first > left_side, "{first} {left_side}");
    assert!(last < right_side, "{last} {right_side}");
}

#[test]
fn empheq_align_tags_clear_the_sides() {
    // empheq sets the tags beside the whole display, its sides included
    // (`\EQ_place_tag:N` in an `equation*` around the box): a short row's
    // tag does not go over the right side, but on a line of its own when
    // the display and the tag do not fit side by side.
    let z = 10.0;
    let options = RenderOptions {
        style: Style::Display,
        max_width: Some(z),
        packages: vec!["empheq".to_string()],
        ..numbered(z)
    };
    let dl = render_latex(
        r"\begin{empheq}[right={\rule[-2em]{2em}{4em}}]{align}&\rule{8em}{1em}\notag\\&x\tag{A}\end{empheq}",
        &bundled_font(),
        &options,
    )
    .unwrap();
    let side = dl
        .items
        .iter()
        .find_map(|i| match i {
            Item::Rule(r) if (r.width - 2.0).abs() < 1e-3 => Some(r.clone()),
            _ => None,
        })
        .unwrap();
    let a = dl
        .items
        .iter()
        .find_map(|i| match i {
            Item::Glyph(g) if g.codepoint == 'A' => Some(g.clone()),
            _ => None,
        })
        .unwrap();
    let (top, bottom) = (
        side.y.min(side.y + side.height),
        side.y.max(side.y + side.height),
    );
    let beside = a.x + 0.5 > side.x && a.x < side.x + side.width;
    assert!(
        !(beside && a.y > top && a.y < bottom),
        "tag at ({}, {}), side {side:?}",
        a.x,
        a.y
    );
    // With room, the tag stays on its row, after the side.
    let dl = render_latex(
        r"\begin{empheq}[right={\rule[-2em]{2em}{4em}}]{align}&\rule{8em}{1em}\notag\\&x\tag{A}\end{empheq}",
        &bundled_font(),
        &RenderOptions {
            max_width: Some(16.0),
            ..options.clone()
        },
    )
    .unwrap();
    let find = |c: char| {
        dl.items
            .iter()
            .find_map(|i| match i {
                Item::Glyph(g) if g.codepoint == c => Some(g.clone()),
                _ => None,
            })
            .unwrap()
    };
    let side_end = dl
        .items
        .iter()
        .find_map(|i| match i {
            Item::Rule(r) if (r.width - 2.0).abs() < 1e-3 => Some(r.x + r.width),
            _ => None,
        })
        .unwrap();
    let (a, x) = (find('A'), find('𝑥'));
    assert!(a.x > side_end, "{} {side_end}", a.x);
    assert!((a.y - x.y).abs() < 1e-3, "{} {}", a.y, x.y);
}

#[test]
fn empheq_multline_sides_wider_than_the_width_are_scaled() {
    // Sides wider than the display width shrink with the lines, by one
    // factor: only the gaps stay as they are.
    let z = 8.0;
    let options = RenderOptions {
        style: Style::Display,
        max_width: Some(z),
        overflow: Overflow::Scale,
        packages: vec!["empheq".to_string()],
        ..Default::default()
    };
    let dl = render_latex(
        r"\begin{empheq}[left=LLLLLLLLLLLLLLLLLLLL]{multline*} a \\ b \end{empheq}",
        &bundled_font(),
        &options,
    )
    .unwrap();
    let glyphs: Vec<_> = dl
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Glyph(g) => Some(g),
            _ => None,
        })
        .collect();
    assert!(glyphs.iter().all(|g| g.scale < 1.0), "{glyphs:?}");
    let ls: Vec<f32> = glyphs
        .iter()
        .filter(|g| g.codepoint == '𝐿')
        .map(|g| g.x)
        .collect();
    let a = glyphs.iter().find(|g| g.codepoint == '𝑎').unwrap();
    let b = glyphs.iter().find(|g| g.codepoint == '𝑏').unwrap();
    assert!(ls[0] >= 0.0, "{ls:?}");
    assert!(a.x > *ls.last().unwrap(), "{} {ls:?}", a.x);
    assert!(b.x > a.x && b.x < z, "{} {}", a.x, b.x);
    assert!(dl.width <= z + 1e-3, "{}", dl.width);
}

#[test]
fn numcases_text_keeps_escaped_characters() {
    // `\&` and `\}` in numcases' text column are characters, as in
    // cases.sty (MathJax stops on the escaped character: an extra tab or
    // an extra brace).
    let options = RenderOptions {
        style: Style::Display,
        packages: vec!["cases".to_string()],
        ..Default::default()
    };
    let glyphs = |src: &str| -> String {
        render_latex(src, &bundled_font(), &options)
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g.codepoint),
                _ => None,
            })
            .collect()
    };
    assert!(glyphs(r"\begin{numcases}{f=} 1 & A \& B \end{numcases}").contains('&'));
    assert!(glyphs(r"\begin{numcases}{f=} 1 & A \} B \end{numcases}").contains('}'));
    // In a group too: the escaped brace does not close the group, and the
    // text ends at the row's end, not inside the group.
    assert!(glyphs(r"\begin{numcases}{f=} 1 & {A \} B} \end{numcases}").contains('}'));
    assert!(glyphs(r"\begin{numcases}{f=} 1 & {A \{ B} \end{numcases}").contains('{'));
    let both = glyphs(r"\begin{numcases}{f=} 1 & {A \{ B} \\ 2 & {C \} D} \end{numcases}");
    assert!(both.contains('{') && both.contains('}') && both.contains('D'));
}

#[test]
fn empheq_sides_shrink_with_a_scaled_multline() {
    // Scaled to fit, an empheq multline's sides shrink with its lines:
    // a brace beside them is as tall as the scaled lines, not as the
    // lines were before.
    let options = |packages: &[&str]| RenderOptions {
        style: Style::Display,
        max_width: Some(12.0),
        overflow: Overflow::Scale,
        packages: packages.iter().map(|p| p.to_string()).collect(),
        ..Default::default()
    };
    let lines = r"a \\ b+b+b+b+b+b+b+b+b+b+b+b+b+b+b+b+b+b+b+b \\ c";
    let plain = render_latex(
        &format!(r"\begin{{multline*}} {lines} \end{{multline*}}"),
        &bundled_font(),
        &options(&[]),
    )
    .unwrap();
    let braced = render_latex(
        &format!(r"\begin{{empheq}}[left=\empheqlbrace]{{multline*}} {lines} \end{{empheq}}"),
        &bundled_font(),
        &options(&["empheq"]),
    )
    .unwrap();
    let height = |dl: &DisplayList| dl.ascent + dl.descent;
    assert!(
        height(&braced) < height(&plain) * 1.2,
        "{} {}",
        height(&braced),
        height(&plain)
    );
}

#[test]
fn html_package_typesets_the_body() {
    // MathJax's html package, which autoload loads: formula-core makes no
    // HTML, so \href, \class, \cssId and \data typeset their body and drop
    // the attribute; \style draws its colors and border.
    let font = &bundled_font();
    let render = |src: &str| render_latex(src, font, &RenderOptions::default());
    let at = |src: &str| render(src).unwrap();
    for (with, without) in [
        (r"\href{https://mathjax.org}{\frac{a}{b}}", r"\frac{a}{b}"),
        (r"\class{myclass}{a} + b", r"a + b"),
        (r"\cssId{myid}{x} = \data{test1=fu, test2=bar}{y}", r"x = y"),
        (r"x\class{c}{=}y", r"x=y"),
        (r"\class{c}{a+b}", r"{a+b}"),
        (
            r"\text{\href{tmp.html}{x}\class{test}{x}\data{test=1}{x}}",
            r"\text{xxx}",
        ),
    ] {
        assert_eq!(at(with), at(without), "{with}");
    }
    // \data's keys are checked as MathJax checks them.
    let err = render(r"\data{a/b=bar}{x}").unwrap_err().to_string();
    assert!(err.contains("Invalid HTML attribute: data-a/b"), "{err}");
    // \style: `color` as \textcolor, the background as \bbox's, the
    // border as \bbox's style; the rest is dropped.
    for (with, without) in [
        (r"\style{color:red}{x}", r"\textcolor{red}{x}"),
        (r"\style{color: red}{x+y}", r"{\color{red}x+y}"),
        (r"\style{background-color:yellow}{x}", r"\bbox[yellow]{x}"),
        (r"\style{background: #ff0}{x}", r"\bbox[yellow]{x}"),
        (
            r"\style{border: 1px solid red; padding: 3px}{x}",
            r"\bbox[border:1px solid red]{x}",
        ),
        (
            r"\style{color:green;background-color:blue}{a}",
            r"\textcolor{green}{\bbox[blue]{a}}",
        ),
        (r"\style{padding:3px; font-weight: bold}{x}", r"x"),
        (r"\style{color: nonsense}{x}", r"x"),
        // The body keeps its class, as MathJax's node does.
        (r"a\style{color:red}{+}b", r"a\mathbin{\textcolor{red}{+}}b"),
        (
            r"\text{\style{color:red}{ab}}",
            r"\text{\textcolor{red}{ab}}",
        ),
    ] {
        assert_eq!(at(with), at(without), "{with}");
    }
    assert_ne!(at(r"\style{color:red}{x}"), at("x"));
    assert_ne!(at(r"\style{background:red}{x}"), at("x"));
}

#[test]
fn action_package_shows_the_first_state() {
    // MathJax's action package, which autoload loads, rendered statically:
    // what MathML shows of an maction before anything is done with it.
    let font = &bundled_font();
    let render = |src: &str| render_latex(src, font, &RenderOptions::default());
    let at = |src: &str| render(src).unwrap();
    for (with, without) in [
        (r"\toggle A B C \endtoggle", "A"),
        (r"x+\toggle{a+b}{c}\endtoggle^2", r"x+{a+b}^2"),
        (r"x\toggle{=}{<}\endtoggle y", r"x=y"),
        (r"\toggle\endtoggle x", r"{}x"),
        (r"\mathtip{A}{B}", "A"),
        (r"\texttip{A}{a tip}", "A"),
        (r"x\mathtip{+}{\text{plus}}y", r"x+y"),
    ] {
        assert_eq!(at(with), at(without), "{with}");
    }
    // The states and tips that are not shown are parsed all the same.
    for (src, error) in [
        (
            r"\toggle a \frac{b}\endtoggle",
            "Missing argument for \\frac",
        ),
        (r"\toggle a b", "Missing argument for \\toggle"),
        (
            r"\mathtip{a}{\undefinedtip}",
            "Undefined control sequence \\undefinedtip",
        ),
    ] {
        let err = render(src).unwrap_err().to_string();
        assert!(err.contains(error), "{src}: {err}");
    }
}

#[test]
fn texhtml_keeps_allow_tex_html_off() {
    // texhtml loads, with allowTexHTML false as MathJax ships it: `<` is
    // `<`, and a <tex-html> tag is the characters typed.
    let font = &bundled_font();
    let texhtml = RenderOptions {
        packages: vec!["texhtml".to_string()],
        ..Default::default()
    };
    let with_option = |value: &str| RenderOptions {
        package_options: [(
            "texhtml".to_string(),
            [("allowTexHTML".to_string(), value.to_string())].into(),
        )]
        .into(),
        ..texhtml.clone()
    };
    for src in [r"x < y", r"x + <tex-html><b>a</b></tex-html> + y"] {
        let plain = render_latex(src, font, &RenderOptions::default()).unwrap();
        assert_eq!(render_latex(src, font, &texhtml).unwrap(), plain, "{src}");
        assert_eq!(
            render_latex(src, font, &with_option("false")).unwrap(),
            plain,
            "{src}"
        );
    }
    // allowTexHTML would put the HTML in the formula for a browser to lay
    // out: it cannot be set.
    match render_latex("x", font, &with_option("true")) {
        Err(Error::Options(message)) => {
            assert!(message.contains("allowTexHTML"), "{message}")
        }
        other => panic!("{other:?}"),
    }
    // Its options are taken whether it is loaded or not, as other
    // packages' are: false is its default, true an error.
    let unloaded = |value: &str| RenderOptions {
        packages: Vec::new(),
        ..with_option(value)
    };
    assert_eq!(
        render_latex("x", font, &unloaded("false")).unwrap(),
        render_latex("x", font, &RenderOptions::default()).unwrap()
    );
    assert!(matches!(
        render_latex("x", font, &unloaded("true")),
        Err(Error::Options(m)) if m.contains("allowTexHTML")
    ));
    // \require does not load it, as MathJax's require does not.
    let err = render_latex(r"\require{texhtml}", font, &RenderOptions::default())
        .unwrap_err()
        .to_string();
    assert!(err.contains("not allowed to be loaded"), "{err}");
}

#[test]
fn style_keeps_an_operator_an_operator() {
    // `\style` puts its style on the node, as MathJax does: a styled
    // operator still takes limits in display style, and `\limits` and
    // `\nolimits`.
    let font = &bundled_font();
    let display = RenderOptions {
        style: Style::Display,
        packages: vec!["html".to_string()],
        ..Default::default()
    };
    let at = |src: &str| -> Vec<(char, f32, f32)> {
        render_latex(src, font, &display)
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some((g.codepoint, g.x, g.y)),
                _ => None,
            })
            .collect()
    };
    for (styled, plain) in [
        (r"\style{color:red}{\sum}_{i=1}^n", r"\sum_{i=1}^n"),
        (
            r"\style{color:red}{\sum}\nolimits_{i=1}^n",
            r"\sum\nolimits_{i=1}^n",
        ),
        (
            r"\style{background:yellow}{\int}\limits_a^b",
            r"\int\limits_a^b",
        ),
        (r"\style{color:red}{\lim}_{x\to0}", r"\lim_{x\to0}"),
    ] {
        let (s, p) = (at(styled), at(plain));
        let ys = |v: &[(char, f32, f32)]| v.iter().map(|g| (g.0, g.2)).collect::<Vec<_>>();
        assert_eq!(ys(&s), ys(&p), "{styled}");
    }
    // Scripts beside a styled operator go where they go beside the
    // operator: an integral's subscript moved left by its italic
    // correction, an operator name's scripts as a character's.
    let text = RenderOptions {
        style: Style::Text,
        ..display.clone()
    };
    let glyphs = |src: &str| -> Vec<(char, f32, f32)> {
        render_latex(src, font, &text)
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some((g.codepoint, g.x, g.y)),
                _ => None,
            })
            .collect()
    };
    for (styled, plain) in [
        (r"\style{}{\int}_0^1", r"\int_0^1"),
        (r"\style{color:red}{\int}_0^1", r"\int_0^1"),
        (r"\style{color:red}{\log}_2 x", r"\log_2 x"),
        (r"\style{background:yellow}{\sum}_i^n", r"\sum_i^n"),
        (
            r"\style{color:red}{\overbrace{x+y}}^n",
            r"\overbrace{x+y}^n",
        ),
        (
            r"\style{color:red}{\underbrace{x+y}}_n",
            r"\underbrace{x+y}_n",
        ),
        (r"\style{color:red}{f}_2", r"f_2"),
        (r"\style{color:red}{f}^2_i", r"f^2_i"),
        (r"\style{color:red}{\hat{f}}_2", r"\hat{f}_2"),
        (r"\style{color:red}{\hat{f}}^2", r"\hat{f}^2"),
        (r"\hat{\style{color:red}{f}}_2", r"\hat{f}_2"),
        (r"\hat{\style{color:red}{f}}", r"\hat{f}"),
        (r"\style{}{x^2}_i", r"x^2_i"),
        (r"\style{color:red}{x_i}^2", r"x_i^2"),
        (r"\style{}{x_i}'", r"x_i'"),
        (r"\style{}{x_i}''", r"x_i''"),
        (
            r"\sideset{\style{}{_a^b}}{}{\sum}",
            r"\sideset{_a^b}{}{\sum}",
        ),
        (
            r"\sideset{}{\style{color:red}{'}}{\sum}",
            r"\sideset{}{'}{\sum}",
        ),
        (r"\not\style{color:red}{=}", r"\not="),
    ] {
        assert_eq!(glyphs(styled), glyphs(plain), "{styled}");
    }
    // Only the styled node is in the color, not its scripts.
    for src in [r"\style{color:red}{\hat{f}}_2", r"\style{color:red}{f}_2"] {
        let colored: Vec<(char, bool)> = render_latex(src, font, &text)
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some((g.codepoint, g.color.is_some())),
                _ => None,
            })
            .collect();
        assert!(
            colored.iter().all(|&(c, red)| red == (c != '2')),
            "{src}: {colored:?}"
        );
    }
}

#[test]
fn style_colors_its_node_inside_another_color() {
    // `\style`'s color is on the node itself: inside `\textcolor` it is
    // the node's, and what the node holds keeps its own colors.
    let font = &bundled_font();
    let options = RenderOptions {
        packages: vec!["html".into()],
        ..Default::default()
    };
    let colors = |src: &str| -> Vec<(char, Option<String>)> {
        render_latex(src, font, &options)
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some((g.codepoint, g.color.map(|c| format!("{c:?}")))),
                _ => None,
            })
            .collect()
    };
    let red = colors(r"\style{color:red}{x}")[0].1.clone();
    let blue = colors(r"\textcolor{blue}{x}")[0].1.clone();
    for (c, color) in colors(r"\textcolor{blue}{\style{color:red}{x+y}}") {
        assert_eq!(color, red, "{c}");
    }
    let inner = colors(r"\style{color:red}{x\textcolor{blue}{y}}");
    assert_eq!(
        (inner[0].1.clone(), inner[1].1.clone()),
        (red.clone(), blue)
    );
    // `\sideset`'s styled scripts and a negated styled relation keep the
    // style's color.
    for src in [
        r"\sideset{\style{color:red}{_a^b}}{}{\sum}",
        r"\not\style{color:red}{=}",
    ] {
        let colored = colors(src);
        assert!(colored.iter().any(|(_, c)| *c == red), "{src}: {colored:?}");
    }
    // In an accent: the character in its color, the accent in the text's.
    let accented = colors(r"\hat{\style{color:red}{f}}_2");
    assert!(
        accented
            .iter()
            .all(|(c, color)| (*c == '𝑓') == (*color == red)),
        "{accented:?}"
    );
}

#[test]
fn style_keeps_its_nodes_scripts_one() {
    // A script after a styled node with scripts goes in the same scripts,
    // so a second one of a kind is TeX's error as without the style.
    let options = RenderOptions {
        packages: vec!["html".into()],
        ..Default::default()
    };
    let err = |src: &str| {
        render_latex(src, &bundled_font(), &options)
            .unwrap_err()
            .to_string()
    };
    assert!(err(r"\style{color:red}{x^2}^3").contains("Double exponent"));
    assert!(err(r"\style{color:red}{x_2}_3").contains("Double subscripts"));
}

#[test]
fn style_keeps_a_one_character_operator() {
    // `\mathop` of one character is that character as a large operator,
    // on the axis: styled too.
    let font = &bundled_font();
    let options = RenderOptions {
        style: Style::Display,
        packages: vec!["html".into()],
        ..Default::default()
    };
    let at = |src: &str| -> Vec<(char, f32, f32)> {
        render_latex(src, font, &options)
            .unwrap()
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some((g.codepoint, g.x, g.y)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(at(r"\mathop{\style{}{g}}_i^n"), at(r"\mathop{g}_i^n"));
    assert_eq!(
        at(r"\mathop{\style{color:red}{\sum}}_i"),
        at(r"\mathop{\sum}_i")
    );
}

/// A control symbol of a line terminator in a delimited argument: `\def`'s
/// scan goes past it whole (MathJax's `.` does not match it, and moves on
/// by the length of the match after it).
#[test]
fn delimited_arguments_go_past_line_terminators_whole() {
    for sep in ['\u{2028}', '\u{2029}', '\n'] {
        let latex = format!("\\def\\a#1z{{#1}}\\a\\{sep}z");
        let _ = render_latex(&latex, &bundled_font(), &RenderOptions::default());
    }
}

#[test]
fn a_control_sequence_at_the_end_reads_nothing_past_it() {
    // `\` at the end is the control space, and the parser is then past
    // the end (MathJax's `i += 1`): what reads on from there reads nothing.
    assert_eq!(
        parse_error_of(r"\def\ \x{a}\", &RenderOptions::default()),
        r"Use of \  doesn't match its definition"
    );
}

#[test]
fn composition_ir_tape_and_outlines_encoding() {
    assert_eq!(IR_VERSION, 1);
    let font = &bundled_font();
    let snap = formula_core::render_latex(
        r"\frac{x^2 + 1}{\cancel{2}}\tag{1}\label{eq1}",
        font,
        &RenderOptions {
            style: Style::Display,
            ..Default::default()
        },
    )
    .unwrap();
    let tape = snap.emit_tape();
    let encoded_tape = tape.encode_tape();
    assert_eq!(&encoded_tape[0..4], b"FCTP");
    assert_eq!(
        u32::from_le_bytes(encoded_tape[4..8].try_into().unwrap()),
        1
    );

    let encoded_outlines = tape.encode_outlines(font);
    assert_eq!(&encoded_outlines[0..4], b"FCGO");
    assert_eq!(
        u32::from_le_bytes(encoded_outlines[4..8].try_into().unwrap()),
        1
    );
}

#[test]
fn strict_matrix_uses_text_style_and_physics_generators_expand_into_grid() {
    let stub = formula_core::font::StubFont::default();
    let disp_opts = RenderOptions {
        style: Style::Display,
        ..Default::default()
    };

    // 1. Ordinary and starred matrices force text style even in display mode.
    let mat_frac = render_latex(r"\begin{matrix}\frac{a}{b}\end{matrix}", &stub, &disp_opts)
        .expect("matrix frac");
    let mat_text_frac = render_latex(
        r"\begin{matrix}\textstyle\frac{a}{b}\end{matrix}",
        &stub,
        &disp_opts,
    )
    .expect("matrix textstyle frac");
    let mat_star_frac = render_latex(
        r"\begin{matrix*}[c]\frac{a}{b}\end{matrix*}",
        &stub,
        &disp_opts,
    )
    .expect("matrix* frac");
    assert_eq!(mat_frac, mat_text_frac);
    assert_eq!(mat_star_frac, mat_text_frac);

    // 2. `physics` matrix generators (`\imat`, `\xmat`, `\zmat`, `\pmat`, `\dmat`) expand into the enclosing grid.
    let mut physics = disp_opts.clone();
    physics.packages.push("physics".into());

    for (generated, explicit) in [
        (r"\mqty{\imat{2}\\x&y}", r"\mqty{1&0\\0&1\\x&y}"),
        (r"\smqty{\imat{3}}", r"\smqty{1&0&0\\0&1&0\\0&0&1}"),
        (r"\mqty{\xmat{a}{2}{2}\\b&c}", r"\mqty{a&a\\a&a\\b&c}"),
        (r"\mqty{\zmat{2}{2}\\b&c}", r"\mqty{0&0\\0&0\\b&c}"),
        (r"\mqty{\pmat{1}\\b&c}", r"\mqty{0&1\\1&0\\b&c}"),
        (r"\smqty{\zmat{2}{3}}", r"\smqty{0&0&0\\0&0&0}"),
    ] {
        let g = render_latex(generated, &stub, &physics).expect(generated);
        let e = render_latex(explicit, &stub, &physics).expect(explicit);
        assert_eq!(g, e, "display list mismatch for {generated} vs {explicit}");
        let g_tape = g.snapshot.emit_tape();
        let e_tape = e.snapshot.emit_tape();
        assert_eq!(g_tape.count(), e_tape.count(), "{generated}");
        for (gc, ec) in g_tape.as_slice().iter().zip(e_tape.as_slice().iter()) {
            assert_eq!(
                (gc.op, gc.shape_id, gc.u, gc.v, gc.scale),
                (ec.op, ec.shape_id, ec.u, ec.v, ec.scale),
                "command geometry mismatch for {generated}"
            );
        }
    }
}

#[test]
fn deep_unclosed_braces_in_strict_render_are_stack_safe() {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let stub = formula_core::font::StubFont::default();
            let opts = RenderOptions::default();

            let unclosed = "{".repeat(30_000);
            assert!(formula_core::render_latex(&unclosed, &stub, &opts).is_err());
            let _ = formula_core::render_latex_recover(&unclosed, &stub, &opts);

            let env_unclosed = format!(r"\begin{{matrix}}{}\end{{matrix}}", "{".repeat(30_000));
            assert!(formula_core::render_latex(&env_unclosed, &stub, &opts).is_err());
            let _ = formula_core::render_latex_recover(&env_unclosed, &stub, &opts);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn sized_group_script_drop_and_single_word_operatorname_parity() {
    let stub = formula_core::font::StubFont::default();
    let opts = RenderOptions::default();

    // 1. `{\Huge T}^2` retains box script-placement semantics so the exponent sits above enlarged `T`.
    let huge_sup = render_latex(r"{\Huge T}^2", &stub, &opts).expect("Huge T^2");
    let sup_glyph = huge_sup
        .items
        .iter()
        .find_map(|it| match it {
            Item::Glyph(g) if g.codepoint == '2' => Some(g),
            _ => None,
        })
        .expect("superscript 2 glyph");
    // In y-down `DisplayList`, `y` is negative above baseline (`-1.517` em vs `-0.363` em).
    assert!(
        -sup_glyph.y > 1.4,
        "expected superscript above enlarged T, got y={}",
        sup_glyph.y
    );

    // 2. Single-word `\operatorname{log}_2` matches `\log_2` in advance and subscript baseline.
    let op_log = render_latex(r"\operatorname{log}_2", &stub, &opts).expect("operatorname log_2");
    let builtin_log = render_latex(r"\log_2", &stub, &opts).expect("log_2");
    assert_eq!(op_log, builtin_log);
}

#[test]
fn html_wrappers_preserve_operator_and_script_semantics() {
    let stub = formula_core::font::StubFont::default();
    let disp = RenderOptions {
        style: Style::Display,
        ..Default::default()
    };
    let text = RenderOptions {
        style: Style::Text,
        ..Default::default()
    };

    for (wrapped, plain, opts) in [
        (r"\class{foo}{\sum}_{i=1}^n", r"\sum_{i=1}^n", &disp),
        (
            r"\href{https://example.com}{\sum}\nolimits_{i=1}^n",
            r"\sum\nolimits_{i=1}^n",
            &disp,
        ),
        (r"\cssId{id}{\int}\limits_a^b", r"\int\limits_a^b", &disp),
        (r"\data{k=v}{x_i}^2", r"x_i^2", &text),
        (r"\mathop{\class{foo}{g}}_i^n", r"\mathop{g}_i^n", &disp),
        (r"\not\class{foo}{=}", r"\not=", &text),
    ] {
        assert_eq!(
            render_latex(wrapped, &stub, opts).unwrap(),
            render_latex(plain, &stub, opts).unwrap(),
            "layout mismatch for {wrapped}"
        );
    }

    let err_sup = render_latex(r"\class{foo}{x^2}^3", &stub, &text)
        .unwrap_err()
        .to_string();
    assert!(err_sup.contains("Double exponent"), "{err_sup}");
    let err_sub = render_latex(r"\href{https://example.com}{x_2}_3", &stub, &text)
        .unwrap_err()
        .to_string();
    assert!(err_sub.contains("Double subscripts"), "{err_sub}");
}

#[test]
fn newextarrow_spacing_and_ams_pmb_geometry_parity() {
    let stub = formula_core::font::StubFont::default();
    let opts = RenderOptions::default();

    // 1. `\Newextarrow` preserves requested left/right mu spacing and asymmetry.
    let wide = render_latex(r"\Newextarrow{\xa}{30,30}{8594}\xa{abcdefgh}", &stub, &opts).unwrap();
    let tight = render_latex(r"\Newextarrow{\xa}{0,0}{8594}\xa{abcdefgh}", &stub, &opts).unwrap();
    assert!(
        (wide.width - 5.357).abs() < 0.05,
        "expected ~5.357 em width for {{30,30}}, got {}",
        wide.width
    );
    assert!(
        wide.width - tight.width > 2.2,
        "expected >2.2 em width difference between {{30,30}} and {{0,0}}, got {} vs {}",
        wide.width,
        tight.width
    );

    let asym_l = render_latex(r"\Newextarrow{\xa}{40,0}{8594}\xa{abcdefgh}", &stub, &opts).unwrap();
    let asym_r = render_latex(r"\Newextarrow{\xa}{0,40}{8594}\xa{abcdefgh}", &stub, &opts).unwrap();
    let first_a_x = |dl: &DisplayList| {
        dl.items
            .iter()
            .find_map(|it| match it {
                Item::Glyph(g) if g.codepoint == '𝑎' || g.codepoint == 'a' => Some(g.x),
                _ => None,
            })
            .expect("label glyph a")
    };
    assert!(
        first_a_x(&asym_l) > first_a_x(&asym_r) + 1.4,
        "asymmetric left vs right padding must shift label x: {} vs {}",
        first_a_x(&asym_l),
        first_a_x(&asym_r)
    );

    // 2. AMS `\pmb` retains 3-copy overlapping offsets, unchanged advance, raised ascent, and Rel/Bin class.
    let plain_x = render_latex("x", &stub, &opts).unwrap();
    let pmb_x = render_latex(r"\pmb{x}", &stub, &opts).unwrap();
    assert!(
        (pmb_x.width - plain_x.width).abs() < 1e-4,
        "\\pmb{{x}} must not widen advance: {} vs {}",
        pmb_x.width,
        plain_x.width
    );
    assert!(
        pmb_x.ascent > plain_x.ascent,
        "\\pmb{{x}} must raise ascent by 0.5mu: {} vs {}",
        pmb_x.ascent,
        plain_x.ascent
    );
    assert_eq!(
        pmb_x
            .items
            .iter()
            .filter(|it| matches!(it, Item::Glyph(_)))
            .count(),
        3
    );

    let rel_plain = render_latex("a=b", &stub, &opts).unwrap();
    let rel_pmb = render_latex(r"a\pmb{=}b", &stub, &opts).unwrap();
    assert!(
        (rel_pmb.width - rel_plain.width).abs() < 1e-4,
        "a\\pmb{{=}}b must retain relation spacing: {} vs {}",
        rel_pmb.width,
        rel_plain.width
    );
    let bin_plain = render_latex("a+b", &stub, &opts).unwrap();
    let bin_pmb = render_latex(r"a\pmb{+}b", &stub, &opts).unwrap();
    assert!(
        (bin_pmb.width - bin_plain.width).abs() < 1e-4,
        "a\\pmb{{+}}b must retain binary spacing: {} vs {}",
        bin_pmb.width,
        bin_plain.width
    );
}

#[test]
fn strict_text_size_declarations_match_latex_and_session_factors() {
    let stub = formula_core::font::StubFont::default();
    let opts = RenderOptions::default();

    let scale_of = |src: &str| {
        let dl = render_latex(src, &stub, &opts).unwrap();
        dl.items
            .iter()
            .find_map(|it| match it {
                Item::Glyph(g) => Some(g.scale),
                _ => None,
            })
            .expect("glyph")
    };

    for (cmd, expected) in [
        (r"\tiny", 0.5f32),
        (r"\scriptsize", 0.7),
        (r"\footnotesize", 0.8),
        (r"\small", 0.9),
        (r"\normalsize", 1.0),
        (r"\large", 1.2),
        (r"\Large", 1.44),
        (r"\LARGE", 1.728),
        (r"\huge", 2.074),
        (r"\Huge", 2.488),
        (r"\HUGE", 2.49),
    ] {
        let in_text = format!(r"\text{{{cmd} x}}");
        let got = scale_of(&in_text);
        assert!(
            (got - expected).abs() < 1e-3,
            "expected scale {expected} for {in_text}, got {got}"
        );
        let snap = formula_core::compile_with_font(&in_text, formula_core::MathMode::Disp, &stub);
        let inc_w = (snap.bounds().width as f32) / (formula_core::ONE_EM as f32);
        let batch_w = render_latex(&in_text, &stub, &opts).unwrap().width;
        assert!(
            (inc_w - batch_w).abs() < 1e-4,
            "batch vs session width mismatch for {in_text}: {batch_w} vs {inc_w}"
        );
    }
}

#[test]
fn scoped_rows_preserve_negative_advances_and_valid_svg() {
    let stub = formula_core::font::StubFont::default();
    let opts = RenderOptions::default();

    let baseline = render_latex(r"a\kern-0.2em b", &stub, &opts).unwrap();
    assert!(
        (baseline.width - 0.88).abs() < 1e-3,
        "expected ~0.88em for a\\kern-0.2em b with StubFont, got {}",
        baseline.width
    );
    let b_x_of = |dl: &DisplayList| {
        dl.items
            .iter()
            .filter_map(|it| match it {
                Item::Glyph(g) => Some(g.x),
                _ => None,
            })
            .nth(1)
            .expect("second glyph")
    };
    let expected_b_x = b_x_of(&baseline);

    for src in [
        r"a{\kern-0.2em}b",
        r"a\hbox{\kern-0.2em}b",
        r"a\mbox{\kern-0.2em}b",
        r"a\text{\kern-0.2em}b",
        r"a\mathord{\kern-0.2em}b",
        r"a\hphantom{\kern-0.2em}b",
        r"a\smash{\kern-0.2em}b",
        r"a\makebox[-0.2em]{}b",
        r"a\rule{-0.2em}{0pt}b",
        r"a\Rule{-0.2em}{0pt}{0pt}b",
        r"a\Space{-0.2em}{0pt}{0pt}b",
    ] {
        let dl = render_latex(src, &stub, &opts).unwrap();
        assert!(
            (dl.width - baseline.width).abs() < 1e-4,
            "width mismatch for {src}: got {}, expected {}",
            dl.width,
            baseline.width
        );
        let bx = b_x_of(&dl);
        assert!(
            (bx - expected_b_x).abs() < 1e-4,
            "glyph b position mismatch for {src}: got {bx}, expected {expected_b_x}"
        );
        assert!(
            !dl.items.iter().any(|it| matches!(it, Item::Rule(_))),
            "nonpositive-width rule must not emit painted Rule items in {src}"
        );
    }

    for neg_only in [r"\kern-0.2em", r"{\kern-0.2em}", r"\rule{-0.2em}{1em}"] {
        let dl = render_latex(neg_only, &stub, &opts).unwrap();
        assert!(
            (dl.width - (-0.2)).abs() < 1e-4,
            "expected -0.2em signed advance for {neg_only}, got {}",
            dl.width
        );
        assert!(dl.ink_right >= dl.ink_left);
    }

    for boxed_neg in [r"\colorbox{red}{\kern-1em}", r"\fbox{\kern-1em}"] {
        let dl = render_latex(boxed_neg, &stub, &opts).unwrap();
        let svg_out = svg::to_svg(&dl.snapshot, &stub, 48.0);
        assert!(
            !svg_out.contains(r#"width="-"#),
            "SVG must never contain negative rect/svg width for {boxed_neg}: {svg_out}"
        );
    }
}

#[test]
fn macro_expanded_vboxes_and_groups_scope_local_settings() {
    let stub = formula_core::font::StubFont::default();
    let opts = RenderOptions::default();

    // 1. Macro-expanded `\vtop`, `\vbox`, `\vcenter` capture inner `\hsize` without leaking it.
    let direct = render_latex(r"\vtop{\hsize=2em a+b}", &stub, &opts).unwrap();
    let expanded = render_latex(r"\def\A{\vtop{\hsize=2em a+b}}\A", &stub, &opts).unwrap();
    assert!(
        (expanded.width - 2.0).abs() < 1e-4 && (expanded.width - direct.width).abs() < 1e-4,
        "macro-expanded \\vtop{{\\hsize=2em a+b}} width mismatch: got {}, direct {}",
        expanded.width,
        direct.width
    );
    assert!(
        (expanded.descent - direct.descent).abs() < 1e-4,
        "macro-expanded \\vtop{{\\hsize=2em a+b}} must wrap onto second line: {} vs {}",
        expanded.descent,
        direct.descent
    );

    let unbraced_arg = render_latex(r"\def\B{\hsize=2em a+b}\vtop\B", &stub, &opts).unwrap();
    assert!(
        (unbraced_arg.width - direct.width).abs() < 1e-4
            && (unbraced_arg.descent - direct.descent).abs() < 1e-4,
        "unbraced macro arg \\vtop\\B mismatch: {} vs {}",
        unbraced_arg.width,
        direct.width
    );

    // 2. Expanded brace groups restore `\hsize` and `local_size_scale` (`\Huge`) while preserving `\def` in strict mode.
    let nat_vtop = render_latex(r"\vtop{a+b}", &stub, &opts).unwrap();
    let no_leak_hsize = render_latex(r"\def\A{{\hsize=5em}}\A\vtop{a+b}", &stub, &opts).unwrap();
    assert!(
        (no_leak_hsize.width - nat_vtop.width).abs() < 1e-4,
        "expanded group \\hsize must not leak: got {}, expected {}",
        no_leak_hsize.width,
        nat_vtop.width
    );

    let no_leak_size =
        render_latex(r"\def\A{{\Huge x}}\A\hsize=1em\vtop{a}", &stub, &opts).unwrap();
    let direct_size = render_latex(r"{\Huge x}\hsize=1em\vtop{a}", &stub, &opts).unwrap();
    assert!(
        (no_leak_size.width - direct_size.width).abs() < 1e-4,
        "expanded group \\Huge must not scale subsequent \\hsize=1em: got {}, expected {}",
        no_leak_size.width,
        direct_size.width
    );

    let text_grp = render_latex(r"\def\A{{\Huge x}}\text{\A y}", &stub, &opts).unwrap();
    let text_direct = render_latex(r"\text{{\Huge x} y}", &stub, &opts).unwrap();
    assert!(
        (text_grp.width - text_direct.width).abs() < 1e-4,
        "expanded text brace group must restore size: {} vs {}",
        text_grp.width,
        text_direct.width
    );

    // User macro definitions inside `{...}` intentionally persist in strict MathJax mode.
    let persist_def = render_latex(r"\def\A{{\def\K{z}}}\A\K", &stub, &opts).unwrap();
    let z_only = render_latex("z", &stub, &opts).unwrap();
    assert!((persist_def.width - z_only.width).abs() < 1e-4);
}

#[test]
fn splitfrac_and_splitdfrac_preserve_continuation_binary_spacing() {
    let stub = formula_core::font::StubFont::default();
    let opts = RenderOptions::default();

    let sf = render_latex(r"\splitfrac{a}{+b}", &stub, &opts).unwrap();
    let sf_explicit = render_latex(r"\splitfrac{a}{{}+b}", &stub, &opts).unwrap();
    let sf_braced = render_latex(r"\splitfrac{a}{{+b}}", &stub, &opts).unwrap();
    assert!(
        (sf.width - 3.014).abs() < 5e-3 && (sf.width - sf_explicit.width).abs() < 1e-4,
        "expected ~3.014em binary continuation spacing for \\splitfrac{{a}}{{+b}}, got {} (explicit {})",
        sf.width,
        sf_explicit.width
    );
    assert!(
        sf.width > sf_braced.width + 0.4,
        "double-braced \\splitfrac{{a}}{{{{+b}}}} must remain unary ({}) vs continuation ({})",
        sf_braced.width,
        sf.width
    );

    let sdf = render_latex(r"\splitdfrac{a}{+b}", &stub, &opts).unwrap();
    let sdf_explicit = render_latex(r"\splitdfrac{a}{{}+b}", &stub, &opts).unwrap();
    assert!(
        (sdf.width - sdf_explicit.width).abs() < 1e-4,
        "\\splitdfrac{{a}}{{+b}} width {} vs explicit {}",
        sdf.width,
        sdf_explicit.width
    );
}
