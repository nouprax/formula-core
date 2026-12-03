//! What the fuzz targets share: how an input's first bytes choose the
//! render options, and the checks every [`Snapshot`] must pass.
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

use formula_core::{FlatOp, Overflow, RenderOptions, Snapshot, Style, TagMode, TagSide};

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

/// Panics unless the [`Snapshot`] and its [`RenderTape`](formula_core::RenderTape)
/// uphold Composition IR invariants: ink box around the advance
/// (`ink_start <= 0`, `ink_end >= width`), valid contour step slices, and
/// aligned `FCTP` encoding.
pub fn check(snap: &Snapshot) {
    let b = snap.bounds();
    assert!(snap.ink_start() <= 0, "ink_start {} > 0", snap.ink_start());
    assert!(
        snap.ink_end() >= b.width,
        "ink_end {} < width {}",
        snap.ink_end(),
        b.width
    );
    let tape = snap.emit_tape();
    let step_len = tape.steps().len();
    for cmd in tape.as_slice() {
        if cmd.op == FlatOp::FillContour {
            let end = (cmd.step_start as usize).saturating_add(cmd.step_count as usize);
            assert!(end <= step_len, "contour step range out of bounds");
        }
    }
    let encoded = tape.encode_tape();
    assert_eq!(&encoded[..4], b"FCTP");
    assert_eq!(encoded.len() % 4, 0);
}
