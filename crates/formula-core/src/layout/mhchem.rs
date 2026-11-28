//! The characters of MathJax's mhchem font, which MathJax's mhchem
//! package sets its reaction arrows and bonds in (U+E408 to U+E42E, in the
//! Private Use Area). formula-core's math font has none of them: they are
//! drawn here from the font's arrows and harpoons and from rules, as
//! mhchem draws them.

use super::{Ctx, LBox, Ms, rule};

/// What an mhchem character is drawn as.
#[derive(Clone, Copy)]
enum Drawn {
    /// The arrow `ch`, at least as wide as `natural` (a long arrow).
    Arrow { ch: char, natural: char },
    /// Two harpoons over each other, `⇀` over `↽` as in `⇌`, the upper
    /// (`long_upper`) or the lower one the longer, the other half as long
    /// (at least its natural width), centered: an equilibrium lying to one
    /// side. As wide as `⟶` at least.
    Harpoons { long_upper: bool },
    /// A bond: lines at the axis and `.1em` or `.2em` above and below it
    /// (`(dy, dashed)`, dy in em, upwards), each as wide as a `−`. A dashed
    /// line is mhchem's `\tripledash`.
    Bond(&'static [(f32, bool)]),
}

/// The long arrows' natural width (`\longrightarrow`'s).
const LONG: char = '⟶';

/// How the mhchem character `ch` is drawn, if it is one.
fn drawn(ch: char) -> Option<Drawn> {
    use Drawn::*;
    Some(match ch {
        // `\tripledash`, `\mhchemBondTD` (`~-`), `\mhchemBondTDD` (`~=`)
        // and `\mhchemBondDTD` (`-~-`): mhchem's
        // `\rlap{\lower.1em{-}}\raise.1em{\tripledash}` and so on.
        '\u{E410}' => Bond(&[(0.0, true)]),
        '\u{E411}' => Bond(&[(-0.1, false), (0.1, true)]),
        '\u{E412}' => Bond(&[(-0.2, false), (0.2, true), (0.0, false)]),
        '\u{E413}' => Bond(&[(-0.2, false), (0.2, false), (0.0, true)]),
        // The long arrows of `->`, `<-`, `<->`, `<-->`, `<=>`.
        '\u{E428}' => Arrow {
            ch: '←',
            natural: '⟵',
        },
        '\u{E429}' => Arrow {
            ch: '→',
            natural: LONG,
        },
        '\u{E42A}' => Arrow {
            ch: '↔',
            natural: '⟷',
        },
        '\u{E42B}' => Arrow {
            ch: '⇆',
            natural: LONG,
        },
        '\u{E408}' => Arrow {
            ch: '⇌',
            natural: LONG,
        },
        // `<=>>` and `<<=>`.
        '\u{E409}' => Harpoons { long_upper: true },
        '\u{E40A}' => Harpoons { long_upper: false },
        // The short arrows.
        '\u{E42C}' => Arrow {
            ch: '←',
            natural: '←',
        },
        '\u{E42D}' => Arrow {
            ch: '→',
            natural: '→',
        },
        '\u{E42E}' => Arrow {
            ch: '↔',
            natural: '↔',
        },
        _ => return None,
    })
}

/// The character whose width an mhchem arrow `ch` has at least, if `ch` is
/// one.
pub(super) fn natural(ch: char) -> Option<char> {
    match drawn(ch)? {
        Drawn::Arrow { natural, .. } => Some(natural),
        Drawn::Harpoons { .. } => Some(LONG),
        Drawn::Bond(_) => None,
    }
}

impl Ctx<'_> {
    /// The mhchem character `ch` in `style`, if it is one, at its natural
    /// width.
    pub(super) fn mhchem_glyph(&self, ch: char, style: Ms) -> Option<LBox> {
        let s = self.scale(style);
        match drawn(ch)? {
            Drawn::Bond(lines) => Some(self.bond(lines, s)),
            _ => {
                let width = self.ink_width(natural(ch)?, s);
                let mut b = self.mhchem_stretched(ch, width, s)?;
                // As wide as the long arrow, the arrow in its middle.
                let advance = self.font.glyph(natural(ch)?).map_or(0.0, |m| m.advance * s);
                if advance > b.width {
                    let mut out = LBox {
                        width: advance,
                        ascent: b.ascent,
                        descent: b.descent,
                        ..LBox::default()
                    };
                    let dx = (advance - b.width) / 2.0;
                    b.width = 0.0;
                    out.append(b, dx, 0.0);
                    b = out;
                }
                Some(b)
            }
        }
    }

    /// The ink width of `ch` at scale `s`.
    fn ink_width(&self, ch: char, s: f32) -> f32 {
        self.font
            .glyph(ch)
            .map_or(0.0, |m| (m.ink_right - m.ink_left) * s)
    }

    /// The mhchem arrow `ch` at least `width` wide (its ink), at scale `s`,
    /// if `ch` is one.
    pub(super) fn mhchem_stretched(&self, ch: char, width: f32, s: f32) -> Option<LBox> {
        match drawn(ch)? {
            Drawn::Arrow { ch, .. } => Some(self.stretch_horizontal(ch, width, s).b),
            Drawn::Harpoons { long_upper } => Some(self.harpoons(long_upper, width, s)),
            Drawn::Bond(lines) => Some(self.bond(lines, s)),
        }
    }

    /// `⇀` over `↽`, placed as the font's `⇌` places them, the longer
    /// `width` wide.
    fn harpoons(&self, long_upper: bool, width: f32, s: f32) -> LBox {
        let (upper, lower, pair) = ('⇀', '↽', '⇌');
        let metrics = |c: char| self.font.glyph(c);
        // How far the pair moves each harpoon up (the upper) and down.
        let up = match (metrics(pair), metrics(upper)) {
            (Some(p), Some(u)) => (p.ink_top - u.ink_top) * s,
            _ => 0.1 * s,
        };
        let down = match (metrics(pair), metrics(lower)) {
            (Some(p), Some(l)) => (p.ink_bottom - l.ink_bottom) * s,
            _ => -0.1 * s,
        };
        let short = |c: char| (width / 2.0).max(self.ink_width(c, s));
        let (wu, wl) = if long_upper {
            (width, short(lower))
        } else {
            (short(upper), width)
        };
        let u = self.stretch_horizontal(upper, wu, s).b;
        let l = self.stretch_horizontal(lower, wl, s).b;
        let full = u.width.max(l.width);
        let mut out = LBox {
            width: full,
            ascent: (u.ascent + up).max(l.ascent + down).max(0.0),
            descent: (u.descent - up).max(l.descent - down).max(0.0),
            ..LBox::default()
        };
        let (xu, xl) = ((full - u.width) / 2.0, (full - l.width) / 2.0);
        out.append(u, xu, -up);
        out.append(l, xl, -down);
        out
    }

    /// A bond of `lines`: each as wide as a `−` and as thick as its bar,
    /// at the axis moved up by its `dy`; a dashed one three dashes (mhchem's
    /// `\tripledash`), each one and a half times as long as the gaps.
    fn bond(&self, lines: &[(f32, bool)], s: f32) -> LBox {
        let minus = self.font.glyph('−');
        let (advance, left, right, thickness) = match minus {
            Some(m) => (
                m.advance * s,
                m.ink_left * s,
                m.ink_right * s,
                (m.ink_top - m.ink_bottom).abs() * s,
            ),
            None => (0.778 * s, 0.056 * s, 0.722 * s, 0.04 * s),
        };
        let axis = self.c.axis_height * s;
        let mut out = LBox {
            width: advance,
            ..LBox::default()
        };
        for &(dy, dashed) in lines {
            let y = -(axis + dy * s) - thickness / 2.0;
            out.ascent = out.ascent.max(-y);
            out.descent = out.descent.max(y + thickness);
            if dashed {
                let gap = (right - left) / 6.5;
                let dash = 1.5 * gap;
                for k in 0..3 {
                    let x = left + k as f32 * (dash + gap);
                    out.append(rule(x, y, dash, thickness), 0.0, 0.0);
                }
            } else {
                out.append(rule(left, y, right - left, thickness), 0.0, 0.0);
            }
        }
        out
    }
}
