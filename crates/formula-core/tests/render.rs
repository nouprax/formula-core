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

use formula_core::{DisplayList, Item, RenderOptions, Style, bundled_font, render_latex, svg};

/// Renders `latex` and checks the SVG against `tests/snapshots/<name>.svg`.
fn check(name: &str, latex: &str, style: Style) -> DisplayList {
    // 1. Pick a font. The bundled one is what every platform binding uses.
    let font = bundled_font();
    // 2. Parse and lay out. The result is the platform-independent display list.
    let dl = render_latex(latex, font, &RenderOptions { style }).expect("valid LaTeX");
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
    // Italic V draws past its advance width; the ink bounds must cover it.
    let dl = check("italic_overhang", "a + V", Style::Text);
    assert!(dl.ink_right > dl.width);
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
