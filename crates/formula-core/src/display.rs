//! The display-list IR: the platform-independent output of layout.
//!
//! This is the public contract between the core and every platform renderer,
//! so it is deliberately flat and "dumb": positioned glyphs and filled rules.
//!
//! # Coordinate system
//!
//! * Units are **em of the base font size**. A renderer multiplies every
//!   coordinate by its font size in points/pixels.
//! * The origin is the **left end of the baseline** of the formula.
//! * `x` grows to the right, `y` grows **downwards**. Anything above the
//!   baseline therefore has a negative `y`.
//! * The formula advances by `width` (where following text starts); its ink
//!   lies within `x ∈ [ink_left, ink_right]`, `y ∈ [-ascent, descent]`, with
//!   `ink_left <= 0` and `ink_right >= width`. Italic glyphs can overhang their
//!   advance, so size views and images from the ink bounds.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::font::PathCmd;

/// Version of the IR layout. Bump on any breaking change to these types.
pub const IR_VERSION: u32 = 1;

/// Index into the set of fonts known to the renderer. `0` is the bundled math font.
pub type FontId = u16;

/// A fully laid-out formula.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DisplayList {
    pub version: u32,
    /// Advance width of the whole formula.
    pub width: f32,
    /// Distance from the baseline to the top of the ink box (positive).
    pub ascent: f32,
    /// Distance from the baseline to the bottom of the ink box (positive).
    pub descent: f32,
    /// Left edge of everything drawn; `<= 0`.
    pub ink_left: f32,
    /// Right edge of everything drawn; `>= width`.
    pub ink_right: f32,
    /// Drawing commands, in painting order.
    pub items: Vec<Item>,
    /// Equation numbers and tags. Their glyphs are among `items`; this says
    /// what they are, for accessibility, links and numbering across formulas.
    pub tags: Vec<Tag>,
    /// Areas that refer to an equation (`\ref`, `\eqref`), for the host to
    /// make clickable.
    pub links: Vec<Link>,
}

/// An equation number or `\tag`, already drawn by the display list's items.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Tag {
    /// The text shown, e.g. `(3)`.
    pub text: String,
    /// The automatic equation number, or `None` for a `\tag`.
    pub number: Option<u32>,
    /// The tag as `\ref` shows it (`3`, or the text of a `\tag`).
    pub reference: String,
    /// The equation's `\label`, if it has one.
    pub label: Option<String>,
    /// Left end of the tag's baseline.
    pub x: f32,
    pub y: f32,
    pub width: f32,
}

/// A `\ref` or `\eqref`: the area (top-left `(x, y)`) showing the tag of
/// the equation labelled `label`.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Link {
    pub label: String,
    /// Whether the label was known; if not, `???` is shown, as in LaTeX.
    pub defined: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind", rename_all = "lowercase"))]
pub enum Item {
    Glyph(Glyph),
    Rule(Rule),
    Path(Path),
}

/// A filled outline (`\cancel`'s strokes, `\enclose`'s circles and
/// arrowheads): its contours, filled by the nonzero winding rule. Strokes
/// are already outlines, so a renderer only fills.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Path {
    /// The contours, in em, in the display list's coordinates. In JSON,
    /// SVG path data (`"d": "M0 0L1 0L1 1Z"`), as `Path2D` takes it.
    #[cfg_attr(feature = "serde", serde(rename = "d", with = "path_data"))]
    pub commands: Vec<PathCmd>,
    /// `None`: the host's text color.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub color: Option<Color>,
}

impl Path {
    /// The box `(left, top, right, bottom)` around every point the
    /// outline passes through or is pulled toward (end and control points,
    /// which bound it), or `None` for an empty path.
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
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

/// SVG path data for [`Path::commands`].
pub fn path_data(commands: &[PathCmd]) -> String {
    use std::fmt::Write;
    let mut d = String::new();
    let n = |v: f32| {
        let s = format!("{v:.4}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" {
            "0".to_string()
        } else {
            s.to_string()
        }
    };
    for c in commands {
        let _ = match *c {
            PathCmd::MoveTo(x, y) => write!(d, "M{} {}", n(x), n(y)),
            PathCmd::LineTo(x, y) => write!(d, "L{} {}", n(x), n(y)),
            PathCmd::QuadTo(a, b, x, y) => write!(d, "Q{} {} {} {}", n(a), n(b), n(x), n(y)),
            PathCmd::CubicTo(a, b, c, e, x, y) => {
                write!(d, "C{} {} {} {} {} {}", n(a), n(b), n(c), n(e), n(x), n(y))
            }
            PathCmd::Close => write!(d, "Z"),
        };
    }
    d
}

/// Reads SVG path data with absolute `M`, `L`, `Q`, `C` and `Z`, as
/// [`path_data`] writes it.
pub fn parse_path_data(d: &str) -> Option<Vec<PathCmd>> {
    let mut out = Vec::new();
    let mut rest = d.trim();
    while let Some(op) = rest.chars().next() {
        rest = rest[op.len_utf8()..].trim_start();
        let count = match op {
            'M' | 'L' => 2,
            'Q' => 4,
            'C' => 6,
            'Z' => 0,
            _ => return None,
        };
        let mut v = [0.0f32; 6];
        for slot in v.iter_mut().take(count) {
            let end = rest
                .find(|c: char| {
                    c.is_whitespace() || c == ',' || c.is_ascii_alphabetic() && c != 'e'
                })
                .unwrap_or(rest.len());
            *slot = rest[..end].parse().ok()?;
            rest = rest[end..].trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        }
        out.push(match op {
            'M' => PathCmd::MoveTo(v[0], v[1]),
            'L' => PathCmd::LineTo(v[0], v[1]),
            'Q' => PathCmd::QuadTo(v[0], v[1], v[2], v[3]),
            'C' => PathCmd::CubicTo(v[0], v[1], v[2], v[3], v[4], v[5]),
            _ => PathCmd::Close,
        });
    }
    Some(out)
}

#[cfg(feature = "serde")]
mod path_data {
    use super::PathCmd;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(commands: &[PathCmd], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&super::path_data(commands))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<PathCmd>, D::Error> {
        let text = String::deserialize(d)?;
        super::parse_path_data(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid path data '{text}'")))
    }
}

/// A single glyph drawn at its baseline origin `(x, y)`.
///
/// Renderers draw by **glyph id**, not by character, so platform text shaping
/// can never change the result. `codepoint` is informational only (debugging,
/// accessibility, copy/paste).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Glyph {
    pub font: FontId,
    pub glyph_id: u16,
    pub codepoint: char,
    pub x: f32,
    pub y: f32,
    /// Size relative to the base font size (e.g. `0.7` for a superscript).
    pub scale: f32,
    /// `\color` and friends; `None` is the host's text color.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub color: Option<Color>,
}

/// A filled axis-aligned rectangle (fraction bars, radical overbars, ...).
/// `(x, y)` is the **top-left** corner.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Rule {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// `\color`, `\colorbox` and friends; `None` is the host's text color.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub color: Option<Color>,
}

/// A color in sRGB, with alpha (255 is opaque). In JSON, `"#rrggbb"`, or
/// `"#rrggbbaa"` when not opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// An opaque color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    /// `#rrggbb`, or `#rrggbbaa` when not opaque.
    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// Parses `#rgb`, `#rrggbb` or `#rrggbbaa`.
    pub fn from_hex(text: &str) -> Option<Color> {
        let hex = text.strip_prefix('#')?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        match hex.len() {
            3 => {
                let digit = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|d| d * 17);
                Some(Color::rgb(digit(0)?, digit(1)?, digit(2)?))
            }
            6 => Some(Color::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Some(Color {
                r: byte(0)?,
                g: byte(2)?,
                b: byte(4)?,
                a: byte(6)?,
            }),
            _ => None,
        }
    }
}

#[cfg(feature = "serde")]
impl Serialize for Color {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
        let text = String::deserialize(d)?;
        Color::from_hex(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid color '{text}'")))
    }
}

impl Item {
    /// Gives the item `color` unless it has one.
    pub(crate) fn paint(&mut self, color: Color) {
        let slot = match self {
            Item::Glyph(g) => &mut g.color,
            Item::Rule(r) => &mut r.color,
            Item::Path(p) => &mut p.color,
        };
        slot.get_or_insert(color);
    }

    pub(crate) fn translate(&mut self, dx: f32, dy: f32) {
        match self {
            Item::Glyph(g) => {
                g.x += dx;
                g.y += dy;
            }
            Item::Rule(r) => {
                r.x += dx;
                r.y += dy;
            }
            Item::Path(p) => {
                for c in &mut p.commands {
                    *c = match *c {
                        PathCmd::MoveTo(x, y) => PathCmd::MoveTo(x + dx, y + dy),
                        PathCmd::LineTo(x, y) => PathCmd::LineTo(x + dx, y + dy),
                        PathCmd::QuadTo(a, b, x, y) => {
                            PathCmd::QuadTo(a + dx, b + dy, x + dx, y + dy)
                        }
                        PathCmd::CubicTo(a, b, c, d, x, y) => {
                            PathCmd::CubicTo(a + dx, b + dy, c + dx, d + dy, x + dx, y + dy)
                        }
                        PathCmd::Close => PathCmd::Close,
                    };
                }
            }
        }
    }
}
