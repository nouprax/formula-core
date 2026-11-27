//! SVG output for a [`DisplayList`], for tests, golden files and previews.
//!
//! Glyphs are drawn from the font's own outlines (one `<path>` per distinct
//! glyph, reused with `<use>`), so the result does not depend on which fonts
//! the viewer has installed. If the font cannot provide an outline, the glyph
//! falls back to `<text>` with its informational codepoint.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::display::{Color, DisplayList, Item};
use crate::font::{MathFont, PathCmd};

pub fn to_svg(dl: &DisplayList, font: &dyn MathFont, font_size_px: f32) -> String {
    let fs = font_size_px;
    let pad = 0.1 * fs;
    // Size from the ink bounds: italic glyphs can overhang the advance width.
    let w = (dl.ink_right - dl.ink_left) * fs + 2.0 * pad;
    let h = (dl.ascent + dl.descent) * fs + 2.0 * pad;

    let mut defs: BTreeMap<u16, Option<String>> = BTreeMap::new();
    for item in &dl.items {
        if let Item::Glyph(g) = item {
            defs.entry(g.glyph_id)
                .or_insert_with(|| font.glyph_outline(g.glyph_id).map(|p| path_data(&p)));
        }
    }

    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}" height="{h:.2}" viewBox="0 0 {w:.2} {h:.2}">"#
    );
    out.push_str("<defs>\n");
    for (id, d) in &defs {
        if let Some(d) = d {
            let _ = writeln!(out, r#"<path id="g{id}" d="{d}"/>"#);
        }
    }
    out.push_str("</defs>\n");
    let _ = writeln!(
        out,
        r#"<g transform="translate({:.2} {:.2})">"#,
        pad - dl.ink_left * fs,
        pad + dl.ascent * fs
    );
    for item in &dl.items {
        match item {
            Item::Glyph(g) => {
                let (x, y, k) = (g.x * fs, g.y * fs, g.scale * fs);
                let fill = fill(g.color);
                if matches!(defs.get(&g.glyph_id), Some(Some(_))) {
                    let _ = writeln!(
                        out,
                        r##"<use href="#g{}" transform="translate({x:.2} {y:.2}) scale({k:.3})"{fill}/>"##,
                        g.glyph_id
                    );
                } else {
                    let _ = writeln!(
                        out,
                        r#"<text x="{x:.2}" y="{y:.2}" font-size="{k:.2}"{fill}>{}</text>"#,
                        escape(g.codepoint)
                    );
                }
            }
            Item::Path(p) => {
                // The IR's em, scaled to the SVG's pixels.
                let scaled: Vec<crate::font::PathCmd> =
                    p.commands.iter().map(|c| scale_cmd(*c, fs)).collect();
                let _ = writeln!(
                    out,
                    r#"<path d="{}"{}/>"#,
                    crate::display::path_data(&scaled),
                    fill(p.color)
                );
            }
            Item::Rule(r) => {
                let _ = writeln!(
                    out,
                    r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}"{}/>"#,
                    r.x * fs,
                    r.y * fs,
                    r.width * fs,
                    r.height * fs,
                    fill(r.color)
                );
            }
        }
    }
    out.push_str("</g>\n</svg>\n");
    out
}

/// SVG path data in em units.
/// `c` scaled by `k`.
fn scale_cmd(c: crate::font::PathCmd, k: f32) -> crate::font::PathCmd {
    use crate::font::PathCmd::*;
    match c {
        MoveTo(x, y) => MoveTo(x * k, y * k),
        LineTo(x, y) => LineTo(x * k, y * k),
        QuadTo(a, b, x, y) => QuadTo(a * k, b * k, x * k, y * k),
        CubicTo(a, b, c, d, x, y) => CubicTo(a * k, b * k, c * k, d * k, x * k, y * k),
        Close => Close,
    }
}

/// The `fill` attribute of an item with a color of its own.
fn fill(color: Option<Color>) -> String {
    match color {
        None => String::new(),
        Some(c) if c.a == 255 => format!(r#" fill="{}""#, c.to_hex()),
        Some(c) => format!(
            r##" fill="#{:02x}{:02x}{:02x}" fill-opacity="{:.3}""##,
            c.r,
            c.g,
            c.b,
            f32::from(c.a) / 255.0
        ),
    }
}

fn path_data(cmds: &[PathCmd]) -> String {
    let mut d = String::new();
    for c in cmds {
        let _ = match *c {
            PathCmd::MoveTo(x, y) => write!(d, "M{x:.4} {y:.4}"),
            PathCmd::LineTo(x, y) => write!(d, "L{x:.4} {y:.4}"),
            PathCmd::QuadTo(x1, y1, x, y) => write!(d, "Q{x1:.4} {y1:.4} {x:.4} {y:.4}"),
            PathCmd::CubicTo(x1, y1, x2, y2, x, y) => {
                write!(d, "C{x1:.4} {y1:.4} {x2:.4} {y2:.4} {x:.4} {y:.4}")
            }
            PathCmd::Close => write!(d, "Z"),
        };
    }
    d
}

fn escape(c: char) -> String {
    match c {
        '<' => "&lt;".into(),
        '>' => "&gt;".into(),
        '&' => "&amp;".into(),
        c => c.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::to_svg;
    use crate::{RenderOptions, StubFont, render_latex};

    #[test]
    fn falls_back_to_text_without_outlines() {
        let font = StubFont::default();
        let dl = render_latex(r"\frac{a<b}{2}", &font, &RenderOptions::default()).unwrap();
        let svg = to_svg(&dl, &font, 20.0);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<rect"));
        assert!(svg.contains("&lt;"));
    }

    #[cfg(feature = "bundled-font")]
    #[test]
    fn draws_outlines_with_the_bundled_font() {
        let font = crate::bundled_font();
        let dl = render_latex(r"x^2 + x", font, &RenderOptions::default()).unwrap();
        let svg = to_svg(&dl, font, 20.0);
        assert!(!svg.contains("<text"));
        // `x` is used twice but defined once.
        assert_eq!(svg.matches("<path").count(), 3);
        assert_eq!(svg.matches("<use").count(), 4);
    }

    #[cfg(feature = "bundled-font")]
    #[test]
    fn viewport_includes_ink_beyond_the_advance() {
        use crate::{DisplayList, Glyph, IR_VERSION, Item, MathFont};
        // Italic V's ink (0.769 em) extends past its advance (0.583 em).
        let font = crate::bundled_font();
        let v = font.glyph('\u{1D449}').unwrap();
        let dl = DisplayList {
            version: IR_VERSION,
            width: v.advance,
            ascent: v.ascent,
            descent: v.descent,
            ink_left: 0.0,
            ink_right: v.ink_right,
            items: vec![Item::Glyph(Glyph {
                font: 0,
                glyph_id: v.glyph_id,
                codepoint: '\u{1D449}',
                x: 0.0,
                y: 0.0,
                scale: 1.0,
                color: None,
            })],
            tags: Vec::new(),
            links: Vec::new(),
        };
        assert!(dl.ink_right > dl.width + 0.1);
        let svg = to_svg(&dl, font, 100.0);
        let width: f32 = svg
            .split("width=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .and_then(|s| s.parse().ok())
            .unwrap();
        // 0.1 em of padding on each side of the ink.
        let expected = (dl.ink_right - dl.ink_left + 0.2) * 100.0;
        assert!((width - expected).abs() < 0.01, "{width} vs {expected}");
    }
}
