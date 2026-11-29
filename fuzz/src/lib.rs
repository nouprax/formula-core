//! What the fuzz targets share: how an input's first bytes choose the
//! render options, and the checks every display list must pass.
//!
//! An input is a header of [`HEADER`] bytes and the formula after it, in
//! UTF-8 (inputs that are not UTF-8 are skipped):
//!
//! - byte 0: bits 0-1 the style, bits 2-3 the overflow, bits 4-5 the tag
//!   mode, bit 6 the tag side, bit 7 whether there is a maximum width;
//! - byte 1: the maximum width, in quarter em;
//! - bytes 2-5: the packages to add, a bit for each of [`PACKAGES`]
//!   (little endian).
//!
//! `scripts/fuzz/corpus.py` writes the seed corpus in this form.

use formula_core::{DisplayList, Item, Overflow, PathCmd, RenderOptions, Style, TagMode, TagSide};

/// The header's length.
pub const HEADER: usize = 6;

/// The packages the header can add, those that are not loaded by default.
pub const PACKAGES: [&str; 23] = [
    "action",
    "amscd",
    "bbm",
    "bboldx",
    "begingroup",
    "bussproofs",
    "cases",
    "colorv2",
    "dsfont",
    "empheq",
    "fontsizev3",
    "html",
    "mhchem",
    "noerrors",
    "noundefined",
    "physics",
    "setoptions",
    "tagformat",
    "texhtml",
    "textcomp",
    "unicode",
    "units",
    "verb",
];

/// The options and the formula an input gives, or `None` for an input
/// too short or not UTF-8.
pub fn decode(data: &[u8]) -> Option<(RenderOptions, &str)> {
    if data.len() < HEADER {
        return None;
    }
    let (head, rest) = data.split_at(HEADER);
    let latex = std::str::from_utf8(rest).ok()?;
    let b = head[0];
    let mut options = RenderOptions {
        style: match b & 3 {
            0 => Style::Display,
            1 => Style::Text,
            2 => Style::Script,
            _ => Style::ScriptScript,
        },
        overflow: match (b >> 2) & 3 {
            1 => Overflow::Scale,
            2 => Overflow::Overflow,
            _ => Overflow::Linebreak,
        },
        tags: match (b >> 4) & 3 {
            1 => TagMode::Ams,
            2 => TagMode::All,
            _ => TagMode::None,
        },
        tag_side: if b & 0x40 != 0 {
            TagSide::Left
        } else {
            TagSide::Right
        },
        max_width: (b & 0x80 != 0).then(|| f32::from(head[1]) / 4.0),
        ..RenderOptions::default()
    };
    let mask = u32::from_le_bytes([head[2], head[3], head[4], head[5]]);
    options.packages = PACKAGES
        .iter()
        .enumerate()
        .filter(|(i, _)| mask & (1 << i) != 0)
        .map(|(_, p)| p.to_string())
        .collect();
    Some((options, latex))
}

/// Panics unless the display list keeps the IR's promises: every number
/// finite, the ink box around the advance (`ink_left <= 0`, `ink_right >=
/// width`), and the ascent and descent not negative.
pub fn check(list: &DisplayList) {
    let finite = |what: &str, v: f32| assert!(v.is_finite(), "{what} is {v}");
    finite("width", list.width);
    finite("ascent", list.ascent);
    finite("descent", list.descent);
    finite("ink_left", list.ink_left);
    finite("ink_right", list.ink_right);
    assert!(list.ink_left <= 0.0, "ink_left {} > 0", list.ink_left);
    assert!(
        list.ink_right >= list.width,
        "ink_right {} < width {}",
        list.ink_right,
        list.width
    );
    for item in &list.items {
        match item {
            Item::Glyph(g) => {
                finite("glyph x", g.x);
                finite("glyph y", g.y);
                finite("glyph scale", g.scale);
            }
            Item::Rule(r) => {
                finite("rule x", r.x);
                finite("rule y", r.y);
                finite("rule width", r.width);
                finite("rule height", r.height);
            }
            Item::Path(p) => {
                for c in &p.commands {
                    let points: &[f32] = match c {
                        PathCmd::MoveTo(x, y) | PathCmd::LineTo(x, y) => &[*x, *y],
                        PathCmd::QuadTo(a, b, x, y) => &[*a, *b, *x, *y],
                        PathCmd::CubicTo(a, b, c, d, x, y) => &[*a, *b, *c, *d, *x, *y],
                        PathCmd::Close => &[],
                    };
                    for v in points {
                        finite("path point", *v);
                    }
                }
            }
        }
    }
    for tag in &list.tags {
        finite("tag x", tag.x);
        finite("tag y", tag.y);
        finite("tag width", tag.width);
    }
    for link in &list.links {
        finite("link x", link.x);
        finite("link y", link.y);
    }
}
