//! Views of a [`DisplayList`] in the shapes platforms draw with: runs of
//! glyphs, flat arrays, and the outlines of the glyphs used. They are
//! derived from the display list and carry nothing else, so the IR stays
//! version 1 (`docs/ir.md`, "Packed form").
//!
//! * [`PackedList`]: the list as flat arrays. Consecutive glyphs of the
//!   same font, scale and color form a run (one glyph-id array and one
//!   position array, what `CTFontDrawGlyphs`, `DWRITE_GLYPH_RUN` and
//!   `Canvas.drawGlyphs` take); rules and paths keep their place between
//!   runs. [`PackedList::to_bytes`] is the same as one little-endian buffer,
//!   which bindings hand over in a single copy.
//! * [`GlyphOutlines`]: the outline of each distinct glyph of a list, for
//!   renderers that cannot draw a glyph by id (the web, Android before
//!   API 31).

use crate::display::{Color, DisplayList, FontId, Item};
use crate::font::{MathFont, PathCmd};

/// Kinds of [`PackedList::ops`], in painting order.
pub const OP_RUN: u8 = 0;
pub const OP_RULE: u8 = 1;
pub const OP_PATH: u8 = 2;

/// Verbs of [`Paths::verbs`]. Each takes its points from
/// [`Paths::coords`], in order: move and line one `(x, y)`, quad two
/// (control, end), cubic three (two controls, end), close none.
pub const VERB_MOVE: u8 = 0;
pub const VERB_LINE: u8 = 1;
pub const VERB_QUAD: u8 = 2;
pub const VERB_CUBIC: u8 = 3;
pub const VERB_CLOSE: u8 = 4;

/// Magic number at the start of [`PackedList::to_bytes`] ("FCPL").
pub const PACKED_LIST_MAGIC: u32 = u32::from_le_bytes(*b"FCPL");
/// Magic number at the start of [`GlyphOutlines::to_bytes`] ("FCGO").
pub const GLYPH_OUTLINES_MAGIC: u32 = u32::from_le_bytes(*b"FCGO");

/// A list of filled paths as flat arrays: path `i` has the verbs
/// `verbs[verb_start[i]..verb_start[i + 1]]` and the coordinates
/// `coords[coord_start[i]..coord_start[i + 1]]` (x, y pairs), in em, y down.
#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    pub verb_start: Vec<u32>,
    pub coord_start: Vec<u32>,
    pub verbs: Vec<u8>,
    pub coords: Vec<f32>,
}

impl Default for Paths {
    fn default() -> Self {
        Paths {
            verb_start: vec![0],
            coord_start: vec![0],
            verbs: Vec::new(),
            coords: Vec::new(),
        }
    }
}

impl Paths {
    fn with_capacity(path_count: usize) -> Self {
        let mut verb_start = Vec::with_capacity(path_count + 1);
        verb_start.push(0);
        let mut coord_start = Vec::with_capacity(path_count + 1);
        coord_start.push(0);
        Paths {
            verb_start,
            coord_start,
            verbs: Vec::with_capacity(32 * path_count),
            coords: Vec::with_capacity(128 * path_count),
        }
    }

    /// The number of paths.
    pub fn len(&self) -> usize {
        self.verb_start.len() - 1
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    fn push(&mut self, commands: &[PathCmd]) {
        self.verbs.reserve(commands.len());
        self.coords.reserve(2 * commands.len());
        for c in commands {
            let (verb, points): (u8, &[f32]) = match c {
                PathCmd::MoveTo(x, y) => (VERB_MOVE, &[*x, *y]),
                PathCmd::LineTo(x, y) => (VERB_LINE, &[*x, *y]),
                PathCmd::QuadTo(a, b, x, y) => (VERB_QUAD, &[*a, *b, *x, *y]),
                PathCmd::CubicTo(a, b, c, d, x, y) => (VERB_CUBIC, &[*a, *b, *c, *d, *x, *y]),
                PathCmd::Close => (VERB_CLOSE, &[]),
            };
            self.verbs.push(verb);
            self.coords.extend_from_slice(points);
        }
        self.verb_start.push(len_u32(self.verbs.len()));
        self.coord_start.push(len_u32(self.coords.len()));
    }

    /// The commands of path `index`.
    pub fn commands(&self, index: usize) -> Vec<PathCmd> {
        let verbs =
            &self.verbs[self.verb_start[index] as usize..self.verb_start[index + 1] as usize];
        let mut p = self.coords
            [self.coord_start[index] as usize..self.coord_start[index + 1] as usize]
            .iter()
            .copied();
        let mut next = || p.next().unwrap_or(0.0);
        verbs
            .iter()
            .map(|&v| match v {
                VERB_MOVE => PathCmd::MoveTo(next(), next()),
                VERB_LINE => PathCmd::LineTo(next(), next()),
                VERB_QUAD => PathCmd::QuadTo(next(), next(), next(), next()),
                VERB_CUBIC => PathCmd::CubicTo(next(), next(), next(), next(), next(), next()),
                _ => PathCmd::Close,
            })
            .collect()
    }

    fn write(&self, out: &mut Writer) {
        out.u32s(&self.verb_start);
        out.u32s(&self.coord_start);
        out.u8s(&self.verbs);
        out.f32s(&self.coords);
    }
}

/// A [`DisplayList`] as flat arrays. Colors are indices: `0` is the host's
/// text color, `n` is `palette[n - 1]`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PackedList {
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub ink_left: f32,
    pub ink_right: f32,
    /// What to paint, in order: [`OP_RUN`], [`OP_RULE`] or [`OP_PATH`]. The
    /// k-th op of a kind is the k-th run, rule or path.
    pub ops: Vec<u8>,
    /// The colors items use.
    pub palette: Vec<Color>,
    /// Run `i` has the glyphs `run_start[i]..run_start[i + 1]`.
    pub run_start: Vec<u32>,
    pub run_font: Vec<FontId>,
    /// Size relative to the base font size.
    pub run_scale: Vec<f32>,
    pub run_color: Vec<u32>,
    pub glyph_ids: Vec<u16>,
    /// Informational, as [`Glyph::codepoint`](crate::Glyph::codepoint).
    pub codepoints: Vec<u32>,
    /// Baseline origins, x and y per glyph.
    pub glyph_positions: Vec<f32>,
    /// `x, y, width, height` per rule, `(x, y)` its top-left corner.
    pub rules: Vec<f32>,
    pub rule_color: Vec<u32>,
    pub paths: Paths,
    pub path_color: Vec<u32>,
}

fn len_u32(n: usize) -> u32 {
    u32::try_from(n).expect("a display list has fewer than 2^32 entries")
}

impl PackedList {
    pub fn new(list: &DisplayList) -> PackedList {
        let n = list.items.len();
        let mut run_start = Vec::with_capacity(n / 2 + 2);
        run_start.push(0);
        let mut p = PackedList {
            width: list.width,
            ascent: list.ascent,
            descent: list.descent,
            ink_left: list.ink_left,
            ink_right: list.ink_right,
            ops: Vec::with_capacity(n / 2 + 2),
            run_start,
            run_font: Vec::with_capacity(n / 2 + 2),
            run_scale: Vec::with_capacity(n / 2 + 2),
            run_color: Vec::with_capacity(n / 2 + 2),
            glyph_ids: Vec::with_capacity(n),
            codepoints: Vec::with_capacity(n),
            glyph_positions: Vec::with_capacity(2 * n),
            ..Default::default()
        };
        let mut run_open = false;
        for item in &list.items {
            match item {
                Item::Glyph(g) => {
                    let c = color(g.color, &mut p.palette);
                    let same = run_open
                        && p.run_font.last() == Some(&g.font)
                        && p.run_scale.last() == Some(&g.scale)
                        && p.run_color.last() == Some(&c);
                    if !same {
                        if run_open {
                            p.run_start.push(len_u32(p.glyph_ids.len()));
                        }
                        p.ops.push(OP_RUN);
                        p.run_font.push(g.font);
                        p.run_scale.push(g.scale);
                        p.run_color.push(c);
                        run_open = true;
                    }
                    p.glyph_ids.push(g.glyph_id);
                    p.codepoints.push(g.codepoint.into());
                    p.glyph_positions.extend_from_slice(&[g.x, g.y]);
                }
                Item::Rule(r) => {
                    let c = color(r.color, &mut p.palette);
                    p.ops.push(OP_RULE);
                    p.rules.extend_from_slice(&[r.x, r.y, r.width, r.height]);
                    p.rule_color.push(c);
                    run_open = close(run_open, &mut p);
                }
                Item::Path(path) => {
                    let c = color(path.color, &mut p.palette);
                    p.ops.push(OP_PATH);
                    p.paths.push(&path.commands);
                    p.path_color.push(c);
                    run_open = close(run_open, &mut p);
                }
            }
        }
        close(run_open, &mut p);
        p
    }

    /// The number of glyph runs.
    pub fn run_count(&self) -> usize {
        self.run_start.len().saturating_sub(1)
    }

    /// The number of rules.
    pub fn rule_count(&self) -> usize {
        self.rule_color.len()
    }

    /// The color index `color` as a color: `None` for the host's text
    /// color.
    pub fn color(&self, color: u32) -> Option<Color> {
        color
            .checked_sub(1)
            .and_then(|i| self.palette.get(i as usize).copied())
    }

    /// The list as one little-endian buffer: the magic number
    /// [`PACKED_LIST_MAGIC`] and [`IR_VERSION`](crate::IR_VERSION) as
    /// `u32`s, the five metrics as `f32`s, then each array in the order of
    /// the fields (`paths` as its four arrays), each as a `u32` count and
    /// its elements, padded with zeros to a multiple of 4 bytes. Colors are
    /// `u32`s, `0xRRGGBBAA`. Every array starts 4-byte aligned, so a reader
    /// can view it in place (`Float32Array`, `ByteBuffer`).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Writer(Vec::with_capacity(
            128 + self.ops.len()
                + 4 * (self.palette.len()
                    + self.run_start.len()
                    + self.run_scale.len()
                    + self.run_color.len()
                    + self.glyph_positions.len()
                    + self.rules.len()
                    + self.rule_color.len()
                    + self.paths.verb_start.len()
                    + self.paths.coord_start.len()
                    + self.paths.coords.len()
                    + self.path_color.len())
                + 2 * self.run_font.len()
                + 6 * self.glyph_ids.len()
                + self.paths.verbs.len(),
        ));
        out.u32(PACKED_LIST_MAGIC);
        out.u32(crate::IR_VERSION);
        for v in [
            self.width,
            self.ascent,
            self.descent,
            self.ink_left,
            self.ink_right,
        ] {
            out.f32(v);
        }
        out.u8s(&self.ops);
        let palette: Vec<u32> = self.palette.iter().map(|c| rgba(*c)).collect();
        out.u32s(&palette);
        out.u32s(&self.run_start);
        out.u16s(&self.run_font);
        out.f32s(&self.run_scale);
        out.u32s(&self.run_color);
        out.u16s(&self.glyph_ids);
        out.u32s(&self.codepoints);
        out.f32s(&self.glyph_positions);
        out.f32s(&self.rules);
        out.u32s(&self.rule_color);
        self.paths.write(&mut out);
        out.u32s(&self.path_color);
        out.0
    }
}

/// The color index of `c`. The palette repeats a color only when another
/// came between, so building it stays linear in the number of items.
fn color(c: Option<Color>, palette: &mut Vec<Color>) -> u32 {
    match c {
        None => 0,
        Some(c) => {
            if palette.last() != Some(&c) {
                palette.push(c);
            }
            len_u32(palette.len())
        }
    }
}

/// Ends an open run where a rule or path interrupts it.
fn close(run_open: bool, p: &mut PackedList) -> bool {
    if run_open {
        p.run_start.push(len_u32(p.glyph_ids.len()));
    }
    false
}

/// `0xRRGGBBAA`.
pub fn rgba(c: Color) -> u32 {
    u32::from_be_bytes([c.r, c.g, c.b, c.a])
}

/// The outlines of the distinct glyphs of a list, sorted by glyph id:
/// glyph `ids[i]` has the path `paths[i]`, in em, y down, with its origin
/// at the glyph's baseline origin; scale it by the run's scale and move it
/// to each position. A glyph the font has no outline for has an empty
/// path. Only font 0, the math font, exists today.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlyphOutlines {
    pub ids: Vec<u16>,
    pub paths: Paths,
}

impl GlyphOutlines {
    pub fn new(list: &PackedList, font: &dyn MathFont) -> GlyphOutlines {
        let mut ids = list.glyph_ids.clone();
        ids.sort_unstable();
        ids.dedup();
        let mut paths = Paths::with_capacity(ids.len());
        for &id in &ids {
            if let Some(cmds) = font.glyph_outline(id) {
                paths.push(&cmds);
            } else {
                paths.push(&[]);
            }
        }
        GlyphOutlines { ids, paths }
    }

    /// The index of glyph `id`'s outline.
    pub fn find(&self, id: u16) -> Option<usize> {
        self.ids.binary_search(&id).ok()
    }

    /// As [`PackedList::to_bytes`]: [`GLYPH_OUTLINES_MAGIC`],
    /// [`IR_VERSION`](crate::IR_VERSION), then `ids` and the four arrays of
    /// `paths`.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Writer(Vec::with_capacity(
            48 + 2 * self.ids.len()
                + 4 * (self.paths.verb_start.len() + self.paths.coord_start.len())
                + self.paths.verbs.len()
                + 4 * self.paths.coords.len(),
        ));
        out.u32(GLYPH_OUTLINES_MAGIC);
        out.u32(crate::IR_VERSION);
        out.u16s(&self.ids);
        self.paths.write(&mut out);
        out.0
    }
}

/// A description of a formula for accessibility and copying: its LaTeX
/// source with runs of white space made single spaces, trimmed. (A spoken
/// form needs MathJax's semantic enrichment, which is out of scope.)
pub fn alt_text(latex: &str) -> String {
    latex.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Writer(Vec<u8>);

impl Writer {
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn pad(&mut self) {
        while self.0.len() % 4 != 0 {
            self.0.push(0);
        }
    }
    fn u8s(&mut self, v: &[u8]) {
        self.u32(len_u32(v.len()));
        self.0.extend_from_slice(v);
        self.pad();
    }
    fn u16s(&mut self, v: &[u16]) {
        self.u32(len_u32(v.len()));
        for x in v {
            self.0.extend_from_slice(&x.to_le_bytes());
        }
        self.pad();
    }
    fn u32s(&mut self, v: &[u32]) {
        self.u32(len_u32(v.len()));
        for x in v {
            self.u32(*x);
        }
    }
    fn f32s(&mut self, v: &[f32]) {
        self.u32(len_u32(v.len()));
        for x in v {
            self.f32(*x);
        }
    }
}

#[cfg(all(test, feature = "bundled-font"))]
mod tests {
    use super::*;
    use crate::{RenderOptions, bundled_font, render_latex};

    fn packed(latex: &str) -> (DisplayList, PackedList) {
        let list = render_latex(latex, &bundled_font(), &RenderOptions::default()).unwrap();
        let p = PackedList::new(&list);
        (list, p)
    }

    #[test]
    fn glyphs_of_one_font_scale_and_color_form_one_run() {
        let (list, p) = packed("abc");
        assert_eq!(p.ops, [OP_RUN]);
        assert_eq!(p.run_start, [0, 3]);
        assert_eq!(p.glyph_ids.len(), 3);
        assert_eq!(p.glyph_positions.len(), 6);
        assert_eq!(p.width, list.width);
        assert_eq!(p.run_color, [0]);
    }

    #[test]
    fn scale_color_and_rules_split_runs_in_painting_order() {
        // x, then a superscript (another scale), then a rule between two
        // runs, then a color.
        let (list, p) = packed(r"x^2 \frac{a}{b} \color{red}{c}");
        let kinds: Vec<u8> = list
            .items
            .iter()
            .map(|i| match i {
                Item::Glyph(_) => OP_RUN,
                Item::Rule(_) => OP_RULE,
                Item::Path(_) => OP_PATH,
            })
            .collect();
        // The ops are the items' kinds with consecutive glyphs merged.
        let mut merged = kinds.clone();
        merged.dedup_by(|a, b| *a == OP_RUN && *b == OP_RUN);
        assert!(p.ops.len() <= merged.len() + p.run_count());
        assert_eq!(
            p.rule_count(),
            kinds.iter().filter(|&&k| k == OP_RULE).count()
        );
        assert_eq!(
            p.glyph_ids.len(),
            kinds.iter().filter(|&&k| k == OP_RUN).count()
        );
        // Every run has one font, scale and color.
        let glyphs: Vec<_> = list
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g),
                _ => None,
            })
            .collect();
        for r in 0..p.run_count() {
            for g in &glyphs[p.run_start[r] as usize..p.run_start[r + 1] as usize] {
                assert_eq!(g.scale, p.run_scale[r]);
                assert_eq!(g.color, p.color(p.run_color[r]));
            }
        }
        let red = p.color(*p.run_color.last().unwrap()).unwrap();
        assert_eq!((red.r, red.g, red.b), (255, 0, 0));
        // Painting order: replaying the ops gives the items in order.
        let (mut run, mut rule, mut glyph) = (0, 0, 0);
        let mut replay = Vec::new();
        for &op in &p.ops {
            match op {
                OP_RUN => {
                    let n = (p.run_start[run + 1] - p.run_start[run]) as usize;
                    replay.extend(std::iter::repeat_n(OP_RUN, n));
                    glyph += n;
                    run += 1;
                }
                OP_RULE => {
                    replay.push(OP_RULE);
                    rule += 1;
                }
                _ => replay.push(OP_PATH),
            }
        }
        assert_eq!(replay, kinds);
        assert_eq!(
            (run, rule, glyph),
            (p.run_count(), p.rule_count(), glyphs.len())
        );
    }

    #[test]
    fn paths_round_trip() {
        let (list, p) = packed(r"\cancel{x}");
        let original: Vec<_> = list
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Path(path) => Some(path.commands.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(p.paths.len(), original.len());
        assert!(!original.is_empty());
        for (i, commands) in original.iter().enumerate() {
            assert_eq!(&p.paths.commands(i), commands);
        }
    }

    #[test]
    fn a_new_color_after_another_adds_to_the_palette() {
        let (_, p) = packed(r"\color{red}{a}\color{blue}{b}\color{red}{c}");
        assert_eq!(p.palette.len(), 3);
        assert_eq!(p.run_color, [1, 2, 3]);
    }

    #[test]
    fn bytes_hold_every_array_aligned() {
        let (_, p) = packed(r"\frac{x^2}{\cancel{y}} \color{red}{z}");
        let b = p.to_bytes();
        assert_eq!(b.len() % 4, 0);
        let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        assert_eq!(u32_at(0), PACKED_LIST_MAGIC);
        assert_eq!(u32_at(4), crate::IR_VERSION);
        assert_eq!(f32::from_le_bytes(b[8..12].try_into().unwrap()), p.width);
        // Walk the arrays: (count, element size) in order.
        let sizes = [1, 4, 4, 2, 4, 4, 2, 4, 4, 4, 4, 4, 4, 1, 4, 4];
        let counts = [
            p.ops.len(),
            p.palette.len(),
            p.run_start.len(),
            p.run_font.len(),
            p.run_scale.len(),
            p.run_color.len(),
            p.glyph_ids.len(),
            p.codepoints.len(),
            p.glyph_positions.len(),
            p.rules.len(),
            p.rule_color.len(),
            p.paths.verb_start.len(),
            p.paths.coord_start.len(),
            p.paths.verbs.len(),
            p.paths.coords.len(),
            p.path_color.len(),
        ];
        let mut o = 28;
        for (size, count) in sizes.iter().zip(counts) {
            assert_eq!(u32_at(o) as usize, count);
            o += 4 + (size * count).div_ceil(4) * 4;
        }
        assert_eq!(o, b.len());
    }

    #[test]
    fn outlines_cover_each_distinct_glyph_once() {
        let (_, p) = packed("xyx");
        let o = GlyphOutlines::new(&p, &bundled_font());
        assert_eq!(o.ids.len(), 2);
        assert_eq!(o.paths.len(), 2);
        for &id in &p.glyph_ids {
            let i = o.find(id).unwrap();
            assert_eq!(
                o.paths.commands(i),
                bundled_font().glyph_outline(id).unwrap()
            );
        }
        assert_eq!(o.to_bytes().len() % 4, 0);
    }

    #[test]
    fn alt_text_is_the_source_with_single_spaces() {
        assert_eq!(alt_text("  \\frac{a}\n\t{b}  "), "\\frac{a} {b}");
    }
}
