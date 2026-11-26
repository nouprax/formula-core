//! Debug SVG output for a [`DisplayList`].
//!
//! This is for tests, golden files and quick visual checks only. Browsers
//! cannot draw by glyph id inside SVG `<text>`, so this falls back to the
//! informational `codepoint`. Production web rendering should draw glyph
//! outlines instead.

use crate::display::{DisplayList, Item};
use std::fmt::Write;

pub fn to_svg(dl: &DisplayList, font_size_px: f32) -> String {
    let fs = font_size_px;
    let pad = 0.1 * fs;
    let w = dl.width * fs + 2.0 * pad;
    let h = (dl.ascent + dl.descent) * fs + 2.0 * pad;
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}" height="{h:.2}" viewBox="0 0 {w:.2} {h:.2}">"#
    );
    let _ = writeln!(
        out,
        r#"<g transform="translate({pad:.2} {:.2})" font-family="Latin Modern Math, STIX Two Math, serif">"#,
        pad + dl.ascent * fs
    );
    for item in &dl.items {
        match item {
            Item::Glyph(g) => {
                let _ = writeln!(
                    out,
                    r#"<text x="{:.2}" y="{:.2}" font-size="{:.2}">{}</text>"#,
                    g.x * fs,
                    g.y * fs,
                    g.scale * fs,
                    escape(g.codepoint)
                );
            }
            Item::Rule(r) => {
                let _ = writeln!(
                    out,
                    r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}"/>"#,
                    r.x * fs,
                    r.y * fs,
                    r.width * fs,
                    r.height * fs
                );
            }
        }
    }
    out.push_str("</g>\n</svg>\n");
    out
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
    use crate::{RenderOptions, StubFont, render_latex, svg::to_svg};

    #[test]
    fn emits_text_and_rect() {
        let dl = render_latex(
            r"\frac{a<b}{2}",
            &StubFont::default(),
            &RenderOptions::default(),
        )
        .unwrap();
        let svg = to_svg(&dl, 20.0);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<rect"));
        assert!(svg.contains("&lt;"));
    }
}
