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
}

impl Item {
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
