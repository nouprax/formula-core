//! SVG output for a [`Snapshot`], for tests, golden files, and previews.
//!
//! Character shapes are drawn from the font's own outlines (one `<path>` per
//! distinct `shape_id`, reused with `<use>`), so the result does not depend on
//! which fonts the viewer has installed. If the font cannot provide an outline,
//! the command falls back to `<text>` with its informational codepoint.

use std::fmt::Write;

use crate::font::{MathFont, PathCmd};
use crate::ir::{PaintToken, PathStep, PathVerb, em_add, em_to_f32};
use crate::tape::{FlatOp, Snapshot};

#[inline]
fn nz(v: f32) -> f32 {
    if v == 0.0 { 0.0 } else { v }
}

#[derive(Copy, Clone)]
struct FmtEntry {
    key: i32,
    len: u8,
    bytes: [u8; 22],
}

struct FmtCache {
    slots: [FmtEntry; 4],
    count: usize,
    next_evict: usize,
}

impl FmtCache {
    const fn new() -> Self {
        Self {
            slots: [FmtEntry {
                key: 0,
                len: 0,
                bytes: [0; 22],
            }; 4],
            count: 0,
            next_evict: 0,
        }
    }

    #[inline]
    fn get_or_format_2<'a>(&'a mut self, key: i32, val: f32, fallback: &'a mut String) -> &'a str {
        for i in 0..self.count {
            if self.slots[i].key == key {
                let len = self.slots[i].len as usize;
                return std::str::from_utf8(&self.slots[i].bytes[..len]).unwrap_or("");
            }
        }
        fallback.clear();
        let _ = write!(fallback, "{val:.2}");
        if fallback.len() <= 22 {
            let idx = if self.count < 4 {
                let idx = self.count;
                self.count += 1;
                idx
            } else {
                let idx = self.next_evict;
                self.next_evict = (self.next_evict + 1) & 3;
                idx
            };
            let mut bytes = [0u8; 22];
            bytes[..fallback.len()].copy_from_slice(fallback.as_bytes());
            self.slots[idx] = FmtEntry {
                key,
                len: fallback.len() as u8,
                bytes,
            };
            let len = self.slots[idx].len as usize;
            std::str::from_utf8(&self.slots[idx].bytes[..len]).unwrap_or("")
        } else {
            fallback.as_str()
        }
    }

    #[inline]
    fn get_or_format_3<'a>(&'a mut self, key: i32, val: f32, fallback: &'a mut String) -> &'a str {
        for i in 0..self.count {
            if self.slots[i].key == key {
                let len = self.slots[i].len as usize;
                return std::str::from_utf8(&self.slots[i].bytes[..len]).unwrap_or("");
            }
        }
        fallback.clear();
        let _ = write!(fallback, "{val:.3}");
        if fallback.len() <= 22 {
            let idx = if self.count < 4 {
                let idx = self.count;
                self.count += 1;
                idx
            } else {
                let idx = self.next_evict;
                self.next_evict = (self.next_evict + 1) & 3;
                idx
            };
            let mut bytes = [0u8; 22];
            bytes[..fallback.len()].copy_from_slice(fallback.as_bytes());
            self.slots[idx] = FmtEntry {
                key,
                len: fallback.len() as u8,
                bytes,
            };
            let len = self.slots[idx].len as usize;
            std::str::from_utf8(&self.slots[idx].bytes[..len]).unwrap_or("")
        } else {
            fallback.as_str()
        }
    }
}

#[inline]
fn push_u16(out: &mut String, mut n: u16) {
    if n == 0 {
        out.push('0');
        return;
    }
    let mut buf = [0u8; 5];
    let mut i = 5;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    out.push_str(std::str::from_utf8(&buf[i..]).unwrap_or(""));
}

/// Renders a laid-out [`Snapshot`] to a standalone SVG string at `font_size_px` pixels per em.
pub fn to_svg(snap: &Snapshot, font: &dyn MathFont, font_size_px: f32) -> String {
    let tape = snap.emit_tape();
    let cmds = tape.as_slice();
    let fs = font_size_px;
    let pad = 0.1 * fs;
    let ink_left = em_to_f32(tape.ink_start);
    let ink_right = em_to_f32(tape.ink_end);
    let ascent = em_to_f32(tape.bounds.ascent);
    let descent = em_to_f32(tape.bounds.descent);

    // Size from the ink bounds: italic glyphs can overhang the advance width.
    let w = nz((ink_right - ink_left) * fs + 2.0 * pad);
    let h = nz((ascent + descent) * fs + 2.0 * pad);

    let mut defs: Vec<(u16, Option<String>)> = Vec::with_capacity(32);
    let mut def_bytes = 0usize;
    for cmd in cmds {
        if cmd.op == FlatOp::DrawChar && cmd.shape_id != 0 {
            let id = cmd.shape_id;
            if let Err(pos) = defs.binary_search_by_key(&id, |&(k, _)| k) {
                let d = font.glyph_outline(id).map(|p| path_data(&p));
                if let Some(ref s) = d {
                    def_bytes = def_bytes.max(s.len());
                }
                defs.insert(pos, (id, d));
            }
        }
    }

    let mut out = String::with_capacity(256 + defs.len() * (def_bytes + 24) + cmds.len() * 80);
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}" height="{h:.2}" viewBox="0 0 {w:.2} {h:.2}">"#
    );
    out.push_str("<defs>\n");
    for &(id, ref d) in &defs {
        if let Some(d) = d {
            out.push_str(r#"<path id="g"#);
            push_u16(&mut out, id);
            out.push_str(r#"" d=""#);
            out.push_str(d);
            out.push_str("\"/>\n");
        }
    }
    out.push_str("</defs>\n");
    let _ = writeln!(
        out,
        r#"<g transform="translate({:.2} {:.2})">"#,
        nz(pad - ink_left * fs),
        nz(pad + ascent * fs)
    );

    let mut y_cache = FmtCache::new();
    let mut k_cache = FmtCache::new();
    let mut scratch_y = String::new();
    let mut scratch_k = String::new();

    let all_steps = tape.steps();
    for cmd in cmds {
        match cmd.op {
            FlatOp::DrawChar => {
                let x = nz(em_to_f32(cmd.u) * fs);
                let has_def = cmd.shape_id != 0
                    && defs
                        .binary_search_by_key(&cmd.shape_id, |&(k, _)| k)
                        .is_ok_and(|idx| defs[idx].1.is_some());
                if has_def {
                    let y_str =
                        y_cache.get_or_format_2(cmd.v, nz(-em_to_f32(cmd.v) * fs), &mut scratch_y);
                    let k_str = k_cache.get_or_format_3(
                        cmd.scale,
                        nz(em_to_f32(cmd.scale) * fs),
                        &mut scratch_k,
                    );
                    out.push_str(r##"<use href="#g"##);
                    push_u16(&mut out, cmd.shape_id);
                    out.push_str(r#"" transform="translate("#);
                    let _ = write!(out, "{x:.2}");
                    out.push(' ');
                    out.push_str(y_str);
                    out.push_str(") scale(");
                    out.push_str(k_str);
                    out.push_str(")\"");
                    write_fill_paint(&mut out, cmd.ink);
                    out.push_str("/>\n");
                } else if let Some(ch) = char::from_u32(cmd.codepoint) {
                    let y = nz(-em_to_f32(cmd.v) * fs);
                    let k = nz(em_to_f32(cmd.scale) * fs);
                    let _ = write!(out, r#"<text x="{x:.2}" y="{y:.2}" font-size="{k:.2}""#);
                    write_fill_paint(&mut out, cmd.ink);
                    out.push('>');
                    write_escaped(&mut out, ch);
                    out.push_str("</text>\n");
                }
            }
            FlatOp::FillRect => {
                let x = nz(em_to_f32(cmd.u) * fs);
                let y = nz(-em_to_f32(em_add(cmd.v, cmd.ascent)) * fs);
                let rw = nz(em_to_f32(cmd.width) * fs);
                let rh = nz(em_to_f32(em_add(cmd.ascent, cmd.descent)) * fs);
                let _ = write!(
                    out,
                    r#"<rect x="{x:.2}" y="{y:.2}" width="{rw:.2}" height="{rh:.2}""#
                );
                write_fill_paint(&mut out, cmd.ink);
                out.push_str("/>\n");
            }
            FlatOp::StrokeRect => {
                let x = nz(em_to_f32(cmd.u) * fs);
                let y = nz(-em_to_f32(em_add(cmd.v, cmd.ascent)) * fs);
                let rw = nz(em_to_f32(cmd.width) * fs);
                let rh = nz(em_to_f32(em_add(cmd.ascent, cmd.descent)) * fs);
                let th = nz(em_to_f32(cmd.thickness).max(0.04) * fs);
                let _ = write!(
                    out,
                    r#"<rect x="{x:.2}" y="{y:.2}" width="{rw:.2}" height="{rh:.2}" fill="none""#
                );
                write_stroke_paint(&mut out, cmd.ink);
                let _ = write!(out, r#" stroke-width="{th:.2}""#);
                if cmd.dashed != 0 {
                    let _ = write!(
                        out,
                        r#" stroke-dasharray="{:.2} {:.2}""#,
                        th * 3.0,
                        th * 2.0
                    );
                }
                out.push_str("/>\n");
            }
            FlatOp::DrawLine => {
                let x0 = nz(em_to_f32(cmd.u) * fs);
                let x1 = nz(em_to_f32(em_add(cmd.u, cmd.width)) * fs);
                let y_top = nz(-em_to_f32(em_add(cmd.v, cmd.ascent)) * fs);
                let y_bot = nz(-em_to_f32(cmd.v - cmd.descent) * fs);
                let th = nz(em_to_f32(cmd.thickness).max(0.04) * fs);
                if (cmd.dir_mask & 1) != 0 {
                    let _ = write!(
                        out,
                        r#"<line x1="{x0:.2}" y1="{y_bot:.2}" x2="{x1:.2}" y2="{y_top:.2}""#
                    );
                    write_stroke_paint(&mut out, cmd.ink);
                    let _ = writeln!(out, r#" stroke-width="{th:.2}"/>"#);
                }
                if (cmd.dir_mask & 2) != 0 {
                    let _ = write!(
                        out,
                        r#"<line x1="{x0:.2}" y1="{y_top:.2}" x2="{x1:.2}" y2="{y_bot:.2}""#
                    );
                    write_stroke_paint(&mut out, cmd.ink);
                    let _ = writeln!(out, r#" stroke-width="{th:.2}"/>"#);
                }
            }
            FlatOp::FillContour => {
                let start = cmd.step_start as usize;
                let end = start
                    .saturating_add(cmd.step_count as usize)
                    .min(all_steps.len());
                if start < end {
                    let d = contour_path_data(&all_steps[start..end], fs);
                    out.push_str(r#"<path d=""#);
                    out.push_str(&d);
                    out.push('"');
                    write_fill_paint(&mut out, cmd.ink);
                    out.push_str("/>\n");
                }
            }
        }
    }
    out.push_str("</g>\n</svg>\n");
    out
}

#[inline]
fn resolve_channels(ink: PaintToken) -> Option<(u8, u8, u8, u8)> {
    match ink {
        PaintToken::Inherit => None,
        PaintToken::Semantic(slot) => Some(slot.default_channels()),
        PaintToken::FixedSrgb(r, c2, b, a) => Some((r, c2, b, a)),
    }
}

#[inline]
fn write_fill_paint(out: &mut String, ink: PaintToken) {
    match resolve_channels(ink) {
        None => {}
        Some((r, c2, b, 255)) => {
            let _ = write!(out, r##" fill="#{r:02x}{c2:02x}{b:02x}""##);
        }
        Some((r, c2, b, a)) => {
            let _ = write!(
                out,
                r##" fill="#{r:02x}{c2:02x}{b:02x}" fill-opacity="{:.3}""##,
                f32::from(a) / 255.0
            );
        }
    }
}

#[inline]
fn write_stroke_paint(out: &mut String, ink: PaintToken) {
    match resolve_channels(ink) {
        None => out.push_str(r#" stroke="currentColor""#),
        Some((r, c2, b, 255)) => {
            let _ = write!(out, r##" stroke="#{r:02x}{c2:02x}{b:02x}""##);
        }
        Some((r, c2, b, a)) => {
            let _ = write!(
                out,
                r##" stroke="#{r:02x}{c2:02x}{b:02x}" stroke-opacity="{:.3}""##,
                f32::from(a) / 255.0
            );
        }
    }
}

fn contour_path_data(steps: &[PathStep], fs: f32) -> String {
    let mut d = String::new();
    let px = |u: i32| nz(em_to_f32(u) * fs);
    let py = |v: i32| nz(-em_to_f32(v) * fs);
    for st in steps {
        let _ = match st.verb {
            PathVerb::MoveTo => write!(d, "M{:.4} {:.4}", px(st.u), py(st.v)),
            PathVerb::LineTo => write!(d, "L{:.4} {:.4}", px(st.u), py(st.v)),
            PathVerb::QuadTo => write!(
                d,
                "Q{:.4} {:.4} {:.4} {:.4}",
                px(st.u1),
                py(st.v1),
                px(st.u),
                py(st.v)
            ),
            PathVerb::CubicTo => write!(
                d,
                "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
                px(st.u1),
                py(st.v1),
                px(st.u2),
                py(st.v2),
                px(st.u),
                py(st.v)
            ),
            PathVerb::Close => write!(d, "Z"),
        };
    }
    d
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

#[inline]
fn write_escaped(out: &mut String, c: char) {
    match c {
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '&' => out.push_str("&amp;"),
        c => out.push(c),
    }
}

#[cfg(test)]
mod tests {
    use super::to_svg;
    use crate::{RenderOptions, StubFont, render_latex};

    #[test]
    fn falls_back_to_text_without_outlines() {
        let font = StubFont::default();
        let snap = render_latex(r"\frac{a<b}{2}", &font, &RenderOptions::default()).unwrap();
        let svg = to_svg(&snap, &font, 20.0);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<rect"));
        assert!(svg.contains("&lt;"));
    }

    #[cfg(feature = "bundled-font")]
    #[test]
    fn draws_outlines_with_the_bundled_font() {
        let font = &crate::bundled_font();
        let snap = render_latex(r"x^2 + x", font, &RenderOptions::default()).unwrap();
        let svg = to_svg(&snap, font, 20.0);
        assert!(!svg.contains("<text"));
        // `x` is used twice but defined once.
        assert_eq!(svg.matches("<path").count(), 3);
        assert_eq!(svg.matches("<use").count(), 4);
    }

    #[cfg(feature = "bundled-font")]
    #[test]
    fn viewport_includes_ink_beyond_the_advance() {
        use crate::font::MathFont as _;
        use crate::ir::{
            Bounds, ChildItem, FontSlot, Frame, FrameRole, IrElement, ONE_EM, PaintToken,
            em_from_f32, em_to_f32,
        };
        use crate::tape::{Snapshot, TapeDiff};
        use std::sync::Arc;

        // Italic V's ink (0.769 em) extends past its advance (0.583 em).
        let font = &crate::bundled_font();
        let v = font.glyph('\u{1D449}').unwrap();
        let bounds = Bounds::new(
            em_from_f32(v.advance),
            em_from_f32(v.ascent),
            em_from_f32(v.descent),
        );
        let frame = Arc::new(Frame {
            role: FrameRole::Row,
            bounds,
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len: 1,
                content: IrElement::CharAtom {
                    slot: FontSlot::MathItalic,
                    shape_id: v.glyph_id,
                    scale: ONE_EM,
                    codepoint: u32::from('\u{1D449}'),
                    ink_start: 0,
                    ink_end: em_from_f32(v.ink_right),
                    ink: PaintToken::Inherit,
                    bounds,
                },
            }]),
        });
        let snap = Snapshot::new(frame, 1, ONE_EM, Arc::from(&[][..]), TapeDiff::default());
        let ink_left = em_to_f32(snap.ink_start());
        let ink_right = em_to_f32(snap.ink_end());
        let advance = em_to_f32(snap.bounds().width);
        assert!(ink_right > advance + 0.1, "{ink_right} vs {advance}");
        let svg = to_svg(&snap, font, 100.0);
        let width: f32 = svg
            .split("width=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .and_then(|s| s.parse().ok())
            .unwrap();
        let expected = (ink_right - ink_left + 0.2) * 100.0;
        assert!((width - expected).abs() < 0.02, "{width} vs {expected}");
    }
}
