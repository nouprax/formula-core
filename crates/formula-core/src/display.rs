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
        }
    }
}
