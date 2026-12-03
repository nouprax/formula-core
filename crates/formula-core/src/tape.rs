//! Flat `#[repr(C)]` FFI command tape and built-in interactive spatial queries
//! (`hit_test`, `caret_rect`, `selection_rects`) over [`Frame`] snapshots.

use std::ops::Range;
use std::sync::Arc;

use crate::font::{MathFont, PathCmd};
use crate::ir::{
    Bounds, ChildItem, EmUnit, FontSlot, Frame, FrameRole, IR_VERSION, IrElement, ONE_EM,
    PaintToken, PathStep, PathVerb, em_add, em_clamp, em_from_f32, em_mul, em_ratio, em_sub,
};

const TAPE_MAGIC: u32 = u32::from_le_bytes(*b"FCTP");
const OUTLINES_MAGIC: u32 = u32::from_le_bytes(*b"FCGO");

/// Normalizes TeX source into accessibility / copy description (collapsing whitespace).
pub fn alt_text(src: &str) -> String {
    src.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Flat drawing operation discriminant for [`FlatCmd`].
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FlatOp {
    /// Filled axis-aligned rectangle covering `[u, u + width] × [v - descent, v + ascent]`.
    #[default]
    FillRect = 0,
    /// Stroked rectangle border around `[u, u + width] × [v - descent, v + ascent]`.
    StrokeRect = 1,
    /// Positioned character/piece at baseline origin `(u, v)` in `slot` / `shape_id` at `scale`.
    DrawChar = 2,
    /// Diagonal stroke(s) across `[u, u + width] × [v - descent, v + ascent]` per `dir_mask`.
    DrawLine = 3,
    /// Filled vector contour `steps[step_start..step_start + step_count]` (nonzero winding).
    FillContour = 4,
}

impl FlatOp {
    /// Converts a raw `u8` discriminant back to [`FlatOp`].
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::FillRect,
            1 => Self::StrokeRect,
            2 => Self::DrawChar,
            3 => Self::DrawLine,
            4 => Self::FillContour,
            _ => return None,
        })
    }
}

/// Contiguous `#[repr(C)]` pod command in a [`RenderTape`].
///
/// Hosts (Swift, Kotlin, C/C++, C#, WASM) iterate `&[FlatCmd]` linearly in painting
/// order with zero pointer-chasing across FFI.
///
/// Coordinate convention (`u` right, `v` up):
/// - `DrawChar`: baseline origin at `(u, v)`, OpenType glyph `shape_id` (and split-font `slot` + `codepoint`).
/// - `FillRect`: filled box `[u, u + width] × [v - descent, v + ascent]`.
/// - `StrokeRect`: border around `[u, u + width] × [v - descent, v + ascent]` with `thickness`.
/// - `DrawLine`: diagonal(s) across `[u, u + width] × [v - descent, v + ascent]` per `dir_mask`.
/// - `FillContour`: filled contour `steps[step_start..step_start + step_count]` (nonzero winding).
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FlatCmd {
    pub op: FlatOp,
    pub slot: FontSlot,
    pub dir_mask: u8,
    pub dashed: u8,
    pub shape_id: u16,
    pub reserved: u16,
    pub u: EmUnit,
    pub v: EmUnit,
    pub width: EmUnit,
    pub ascent: EmUnit,
    pub descent: EmUnit,
    pub thickness: EmUnit,
    pub scale: EmUnit,
    pub codepoint: u32,
    pub step_start: u32,
    pub step_count: u32,
    pub ink: PaintToken,
    pub src_start: u32,
    pub src_end: u32,
}

/// Contiguous, reusable flat command buffer flattened from a [`Snapshot`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RenderTape {
    pub bounds: Bounds,
    /// Horizontal ink start (`<= 0` when italic shapes overhang left of `(0, 0)`).
    pub ink_start: EmUnit,
    /// Horizontal ink end (`>= bounds.width` when italic shapes overhang right of `bounds.width`).
    pub ink_end: EmUnit,
    cmds: Vec<FlatCmd>,
    steps: Vec<PathStep>,
    marks: Vec<EqMark>,
    links: Vec<LinkArea>,
}

impl RenderTape {
    /// Creates an empty tape with pre-allocated command reserve.
    pub fn reserved(cap: usize) -> Self {
        Self {
            bounds: Bounds::ZERO,
            ink_start: 0,
            ink_end: 0,
            cmds: Vec::with_capacity(cap),
            steps: Vec::new(),
            marks: Vec::new(),
            links: Vec::new(),
        }
    }

    /// Resets the tape without releasing heap allocation for reuse.
    #[inline]
    pub fn clear(&mut self) {
        self.bounds = Bounds::ZERO;
        self.ink_start = 0;
        self.ink_end = 0;
        self.cmds.clear();
        self.steps.clear();
        self.marks.clear();
        self.links.clear();
    }

    /// Contiguous pod slice of commands in painting order.
    #[inline]
    pub fn as_slice(&self) -> &[FlatCmd] {
        &self.cmds
    }

    /// Alias for [`RenderTape::as_slice`].
    #[inline]
    pub fn cmds(&self) -> &[FlatCmd] {
        &self.cmds
    }

    /// Contiguous pod slice of [`PathStep`]s referenced by [`FlatOp::FillContour`] commands.
    #[inline]
    pub fn steps(&self) -> &[PathStep] {
        &self.steps
    }

    /// Equation marks (`\tag` and automatic equation numbers) attached to this tape.
    #[inline]
    pub fn marks(&self) -> &[EqMark] {
        &self.marks
    }

    /// Interactive `\ref` / `\eqref` hit areas attached to this tape.
    #[inline]
    pub fn links(&self) -> &[LinkArea] {
        &self.links
    }

    /// Number of commands in the tape.
    #[inline]
    pub fn count(&self) -> usize {
        self.cmds.len()
    }

    /// Encodes the entire tape (`bounds`, `ink_start`, `ink_end`, `cmds`, `steps`, `marks`, `links`)
    /// into a single 4-byte-aligned little-endian buffer (`FCTP`, [`IR_VERSION`]) for zero-overhead
    /// UniFFI / WASM views.
    pub fn encode_tape(&self) -> Vec<u8> {
        let cmd_n = self.cmds.len();
        let step_n = self.steps.len();
        let mut buf = Vec::with_capacity(
            44 + cmd_n * 60 + step_n * 28 + self.marks.len() * 48 + self.links.len() * 36,
        );
        write_tape_header(
            &mut buf,
            self.bounds,
            self.ink_start,
            self.ink_end,
            cmd_n as u32,
        );
        for cmd in &self.cmds {
            write_flat_cmd_bytes(&mut buf, cmd);
        }
        write_tape_trailer(&mut buf, &self.steps, &self.marks, &self.links);
        buf
    }

    /// Encodes distinct OpenType glyph outlines (`FCGO`, [`IR_VERSION`]) for renderers that draw paths.
    pub fn encode_outlines(&self, font: &dyn MathFont) -> Vec<u8> {
        let distinct = collect_distinct_shape_ids(&self.cmds);
        encode_outlines_for_ids(&distinct, font)
    }
}

fn collect_distinct_shape_ids(cmds: &[FlatCmd]) -> Vec<u16> {
    let mut table = [0u16; 128];
    let mut distinct: Vec<u16> = Vec::with_capacity(32);
    let mut last_id = 0u16;
    for cmd in cmds {
        let id = cmd.shape_id;
        if cmd.op == FlatOp::DrawChar && id != 0 && id != last_id {
            last_id = id;
            if distinct.len() < 64 {
                let mut slot = (usize::from(id).wrapping_mul(0x9E37)) & 127;
                loop {
                    let entry = table[slot];
                    if entry == id {
                        break;
                    }
                    if entry == 0 {
                        table[slot] = id;
                        distinct.push(id);
                        break;
                    }
                    slot = (slot + 1) & 127;
                }
            } else {
                distinct.push(id);
            }
        }
    }
    distinct.sort_unstable();
    distinct.dedup();
    distinct
}

fn encode_outlines_for_ids(distinct: &[u16], font: &dyn MathFont) -> Vec<u8> {
    ShapeOutlines::collect_from_distinct(distinct, font, false).encode()
}

#[inline]
fn write_tape_header(
    buf: &mut Vec<u8>,
    bounds: Bounds,
    ink_start: EmUnit,
    ink_end: EmUnit,
    cmd_n: u32,
) {
    let mut hdr = [0u8; 32];
    hdr[0..4].copy_from_slice(&TAPE_MAGIC.to_le_bytes());
    hdr[4..8].copy_from_slice(&IR_VERSION.to_le_bytes());
    hdr[8..12].copy_from_slice(&bounds.width.to_le_bytes());
    hdr[12..16].copy_from_slice(&bounds.ascent.to_le_bytes());
    hdr[16..20].copy_from_slice(&bounds.descent.to_le_bytes());
    hdr[20..24].copy_from_slice(&ink_start.to_le_bytes());
    hdr[24..28].copy_from_slice(&ink_end.to_le_bytes());
    hdr[28..32].copy_from_slice(&cmd_n.to_le_bytes());
    buf.extend_from_slice(&hdr);
}

#[inline]
fn write_flat_cmd_bytes(buf: &mut Vec<u8>, cmd: &FlatCmd) {
    let (paint_kind, theme_slot, fixed_color) = encode_paint_token(cmd.ink);
    let mut rec = [0u8; 60];
    rec[0] = cmd.op as u8;
    rec[1] = cmd.slot as u8;
    rec[2] = cmd.dir_mask;
    rec[3] = cmd.dashed;
    rec[4] = paint_kind;
    rec[5] = theme_slot;
    rec[6..8].copy_from_slice(&cmd.shape_id.to_le_bytes());
    rec[8..12].copy_from_slice(&fixed_color.to_le_bytes());
    rec[12..16].copy_from_slice(&cmd.u.to_le_bytes());
    rec[16..20].copy_from_slice(&cmd.v.to_le_bytes());
    rec[20..24].copy_from_slice(&cmd.width.to_le_bytes());
    rec[24..28].copy_from_slice(&cmd.ascent.to_le_bytes());
    rec[28..32].copy_from_slice(&cmd.descent.to_le_bytes());
    rec[32..36].copy_from_slice(&cmd.thickness.to_le_bytes());
    rec[36..40].copy_from_slice(&cmd.scale.to_le_bytes());
    rec[40..44].copy_from_slice(&cmd.codepoint.to_le_bytes());
    rec[44..48].copy_from_slice(&cmd.step_start.to_le_bytes());
    rec[48..52].copy_from_slice(&cmd.step_count.to_le_bytes());
    rec[52..56].copy_from_slice(&cmd.src_start.to_le_bytes());
    rec[56..60].copy_from_slice(&cmd.src_end.to_le_bytes());
    buf.extend_from_slice(&rec);
}

fn write_tape_trailer(buf: &mut Vec<u8>, steps: &[PathStep], marks: &[EqMark], links: &[LinkArea]) {
    write_u32(buf, steps.len() as u32);
    for st in steps {
        let mut srec = [0u8; 28];
        srec[0] = st.verb as u8;
        srec[4..8].copy_from_slice(&st.u1.to_le_bytes());
        srec[8..12].copy_from_slice(&st.v1.to_le_bytes());
        srec[12..16].copy_from_slice(&st.u2.to_le_bytes());
        srec[16..20].copy_from_slice(&st.v2.to_le_bytes());
        srec[20..24].copy_from_slice(&st.u.to_le_bytes());
        srec[24..28].copy_from_slice(&st.v.to_le_bytes());
        buf.extend_from_slice(&srec);
    }

    write_u32(buf, marks.len() as u32);
    for m in marks {
        write_u8_slice(buf, m.text.as_bytes());
        write_u8_slice(buf, m.reference.as_bytes());
        write_u8_slice(buf, m.label.as_deref().unwrap_or("").as_bytes());
        write_u32(buf, u32::from(m.label.is_some()));
        write_u32(buf, u32::from(m.number.is_some()));
        write_u32(buf, m.number.unwrap_or(0));
        write_i32(buf, m.u);
        write_i32(buf, m.v);
        write_i32(buf, m.width);
    }

    write_u32(buf, links.len() as u32);
    for l in links {
        write_u8_slice(buf, l.label.as_bytes());
        write_u32(buf, u32::from(l.defined));
        write_i32(buf, l.u);
        write_i32(buf, l.v);
        write_i32(buf, l.width);
        write_i32(buf, l.ascent);
        write_i32(buf, l.descent);
    }
}

/// Deduplicated vector outlines for the distinct `shape_id`s in a [`RenderTape`],
/// sorted by `shape_id`, for hosts that draw paths rather than font glyph indices.
#[derive(Clone, Debug, Default)]
pub struct ShapeOutlines {
    ids: Vec<u16>,
    verb_start: Vec<u32>,
    coord_start: Vec<u32>,
    verbs: Vec<u8>,
    coords: Vec<f32>,
    em_steps: Vec<Vec<PathStep>>,
}

impl ShapeOutlines {
    /// Collects the outlines of all distinct non-zero `shape_id`s in `tape`.
    pub fn from_tape(tape: &RenderTape, font: &dyn MathFont) -> Self {
        let distinct = collect_distinct_shape_ids(&tape.cmds);
        Self::collect_from_distinct(&distinct, font, true)
    }

    fn collect_from_distinct(distinct: &[u16], font: &dyn MathFont, keep_em_steps: bool) -> Self {
        let mut ids = Vec::with_capacity(distinct.len());
        let mut verb_start = Vec::with_capacity(distinct.len() + 1);
        let mut coord_start = Vec::with_capacity(distinct.len() + 1);
        let mut verbs = Vec::with_capacity(distinct.len().saturating_mul(28));
        let mut coords = Vec::with_capacity(distinct.len().saturating_mul(96));
        let mut em_steps = Vec::with_capacity(if keep_em_steps { distinct.len() } else { 0 });

        for &id in distinct {
            let Some(outline) = font.glyph_outline(id) else {
                continue;
            };
            ids.push(id);
            verb_start.push(verbs.len() as u32);
            coord_start.push(coords.len() as u32);
            let mut steps = Vec::with_capacity(if keep_em_steps { outline.len() } else { 0 });
            for c in outline {
                match c {
                    PathCmd::MoveTo(x, y) => {
                        verbs.push(PathVerb::MoveTo as u8);
                        coords.extend_from_slice(&[x, y]);
                        if keep_em_steps {
                            steps.push(PathStep {
                                verb: PathVerb::MoveTo,
                                reserved: [0; 3],
                                u1: 0,
                                v1: 0,
                                u2: 0,
                                v2: 0,
                                u: em_from_f32(x),
                                v: em_from_f32(-y),
                            });
                        }
                    }
                    PathCmd::LineTo(x, y) => {
                        verbs.push(PathVerb::LineTo as u8);
                        coords.extend_from_slice(&[x, y]);
                        if keep_em_steps {
                            steps.push(PathStep {
                                verb: PathVerb::LineTo,
                                reserved: [0; 3],
                                u1: 0,
                                v1: 0,
                                u2: 0,
                                v2: 0,
                                u: em_from_f32(x),
                                v: em_from_f32(-y),
                            });
                        }
                    }
                    PathCmd::QuadTo(x1, y1, x, y) => {
                        verbs.push(PathVerb::QuadTo as u8);
                        coords.extend_from_slice(&[x1, y1, x, y]);
                        if keep_em_steps {
                            steps.push(PathStep {
                                verb: PathVerb::QuadTo,
                                reserved: [0; 3],
                                u1: em_from_f32(x1),
                                v1: em_from_f32(-y1),
                                u2: 0,
                                v2: 0,
                                u: em_from_f32(x),
                                v: em_from_f32(-y),
                            });
                        }
                    }
                    PathCmd::CubicTo(x1, y1, x2, y2, x, y) => {
                        verbs.push(PathVerb::CubicTo as u8);
                        coords.extend_from_slice(&[x1, y1, x2, y2, x, y]);
                        if keep_em_steps {
                            steps.push(PathStep {
                                verb: PathVerb::CubicTo,
                                reserved: [0; 3],
                                u1: em_from_f32(x1),
                                v1: em_from_f32(-y1),
                                u2: em_from_f32(x2),
                                v2: em_from_f32(-y2),
                                u: em_from_f32(x),
                                v: em_from_f32(-y),
                            });
                        }
                    }
                    PathCmd::Close => {
                        verbs.push(PathVerb::Close as u8);
                        if keep_em_steps {
                            steps.push(PathStep {
                                verb: PathVerb::Close,
                                reserved: [0; 3],
                                u1: 0,
                                v1: 0,
                                u2: 0,
                                v2: 0,
                                u: 0,
                                v: 0,
                            });
                        }
                    }
                }
            }
            if keep_em_steps {
                em_steps.push(steps);
            }
        }
        verb_start.push(verbs.len() as u32);
        coord_start.push(coords.len() as u32);

        Self {
            ids,
            verb_start,
            coord_start,
            verbs,
            coords,
            em_steps,
        }
    }

    #[inline]
    pub fn count(&self) -> usize {
        self.ids.len()
    }

    #[inline]
    pub fn find(&self, shape_id: u16) -> Option<usize> {
        self.ids.binary_search(&shape_id).ok()
    }

    #[inline]
    pub fn item(&self, index: usize) -> Option<(u16, &[PathStep])> {
        let id = *self.ids.get(index)?;
        Some((id, self.em_steps.get(index)?.as_slice()))
    }

    /// Encodes outlines into a 4-byte-aligned little-endian `FCGO` buffer.
    pub fn encode(&self) -> Vec<u8> {
        let mut buf =
            Vec::with_capacity(32 + self.ids.len() * 10 + self.verbs.len() + self.coords.len() * 4);
        write_u32(&mut buf, OUTLINES_MAGIC);
        write_u32(&mut buf, IR_VERSION);
        write_u16_slice(&mut buf, &self.ids);
        write_u32_slice(&mut buf, &self.verb_start);
        write_u32_slice(&mut buf, &self.coord_start);
        write_u8_slice(&mut buf, &self.verbs);
        write_f32_slice(&mut buf, &self.coords);
        buf
    }
}

#[inline]
fn encode_paint_token(ink: PaintToken) -> (u8, u8, u32) {
    match ink {
        PaintToken::Inherit => (0, 0, 0),
        PaintToken::Semantic(slot) => {
            let (r, ch2, b, a) = slot.default_channels();
            (1, slot as u8, u32::from_be_bytes([r, ch2, b, a]))
        }
        PaintToken::FixedSrgb(r, ch2, b, a) => (2, 0, u32::from_be_bytes([r, ch2, b, a])),
    }
}

#[inline]
fn write_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

#[inline]
fn write_i32(buf: &mut Vec<u8>, v: i32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn pad4(buf: &mut Vec<u8>) {
    while (buf.len() & 3) != 0 {
        buf.push(0);
    }
}

fn write_u8_slice(buf: &mut Vec<u8>, slice: &[u8]) {
    write_u32(buf, slice.len() as u32);
    buf.extend_from_slice(slice);
    pad4(buf);
}

fn write_u16_slice(buf: &mut Vec<u8>, slice: &[u16]) {
    write_u32(buf, slice.len() as u32);
    #[cfg(target_endian = "little")]
    if !slice.is_empty() {
        // SAFETY: `u16` has no padding and is in native little-endian byte order.
        let bytes =
            unsafe { std::slice::from_raw_parts(slice.as_ptr().cast::<u8>(), slice.len() * 2) };
        buf.extend_from_slice(bytes);
    }
    #[cfg(not(target_endian = "little"))]
    for &v in slice {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    pad4(buf);
}

fn write_u32_slice(buf: &mut Vec<u8>, slice: &[u32]) {
    write_u32(buf, slice.len() as u32);
    #[cfg(target_endian = "little")]
    if !slice.is_empty() {
        // SAFETY: `u32` has no padding and is in native little-endian byte order.
        let bytes =
            unsafe { std::slice::from_raw_parts(slice.as_ptr().cast::<u8>(), slice.len() * 4) };
        buf.extend_from_slice(bytes);
    }
    #[cfg(not(target_endian = "little"))]
    for &v in slice {
        write_u32(buf, v);
    }
}

fn write_f32_slice(buf: &mut Vec<u8>, slice: &[f32]) {
    write_u32(buf, slice.len() as u32);
    #[cfg(target_endian = "little")]
    if !slice.is_empty() {
        // SAFETY: `f32` is 4-byte IEEE-754 in native little-endian byte order.
        let bytes =
            unsafe { std::slice::from_raw_parts(slice.as_ptr().cast::<u8>(), slice.len() * 4) };
        buf.extend_from_slice(bytes);
    }
    #[cfg(not(target_endian = "little"))]
    for &v in slice {
        buf.extend_from_slice(&v.to_le_bytes());
    }
}

/// Equation number or `\tag` metadata attached to a displayed [`Snapshot`]
/// (`(u, v)` is the left end of the tag's baseline in [`EmUnit`], `u` right, `v` up).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EqMark {
    pub text: String,
    pub number: Option<u32>,
    pub reference: String,
    pub label: Option<String>,
    pub u: EmUnit,
    pub v: EmUnit,
    pub width: EmUnit,
}

/// Interactive `\ref` / `\eqref` hit area attached to a [`Snapshot`]
/// (`[u, u + width] × [v - descent, v + ascent]` in [`EmUnit`], `u` right, `v` up).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LinkArea {
    pub label: String,
    pub defined: bool,
    pub u: EmUnit,
    pub v: EmUnit,
    pub width: EmUnit,
    pub ascent: EmUnit,
    pub descent: EmUnit,
}

/// Non-fatal or recoverable TeX diagnostic recorded during parsing/lowering.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ParseIssue {
    pub code: &'static str,
    pub reason: String,
    pub utf8_offset: u32,
    pub src_len: u32,
}

/// Summary of changed command slice between consecutive snapshots.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TapeDiff {
    pub shared_prefix: usize,
    pub shared_suffix: usize,
    pub prev_len: usize,
    pub next_len: usize,
}

impl TapeDiff {
    /// Computes exact prefix/suffix command reuse between `prev` and `next`.
    pub fn between(prev: &[FlatCmd], next: &[FlatCmd]) -> Self {
        let prefix = prev
            .iter()
            .zip(next.iter())
            .take_while(|(a, b)| a == b)
            .count();
        let rem_prev = &prev[prefix..];
        let rem_next = &next[prefix..];
        let suffix = rem_prev
            .iter()
            .rev()
            .zip(rem_next.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        Self {
            shared_prefix: prefix,
            shared_suffix: suffix,
            prev_len: prev.len(),
            next_len: next.len(),
        }
    }
}

/// Caret side / attachment direction at a UTF-8 byte boundary.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CaretSide {
    /// Attached to the preceding item (`left` / upstream of boundary).
    Upstream = 0,
    /// Attached to the following item (`right` / downstream of boundary).
    #[default]
    Downstream = 1,
}

impl CaretSide {
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::Upstream,
            1 => Self::Downstream,
            _ => return None,
        })
    }
}

/// Result of [`Snapshot::hit_test`].
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HitOutcome {
    pub utf8_offset: usize,
    pub side: CaretSide,
    pub role: FrameRole,
    pub src_start: u32,
    pub src_len: u32,
    pub distance: EmUnit,
}

/// Visual caret geometry returned by [`Snapshot::caret_rect`].
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CaretBox {
    pub u: EmUnit,
    pub v_base: EmUnit,
    pub ascent: EmUnit,
    pub descent: EmUnit,
    pub scale: EmUnit,
    pub role: FrameRole,
}

/// Axis-aligned highlight rectangle in `(u, v)` coordinates (`u` right, `v` up).
///
/// Covers `[u, u + width] × [v, v + extent_v]`.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RectBox {
    pub u: EmUnit,
    pub v: EmUnit,
    pub width: EmUnit,
    pub extent_v: EmUnit,
}

/// Immutable laid-out formula snapshot supporting zero-allocation tape emission
/// and interactive spatial/source queries.
#[derive(Clone, Debug, Eq)]
pub struct Snapshot {
    root_frame: Arc<Frame>,
    bounds: Bounds,
    source_len: u32,
    root_scale: EmUnit,
    ink_start: EmUnit,
    ink_end: EmUnit,
    issues: Arc<[ParseIssue]>,
    marks: Arc<[EqMark]>,
    links: Arc<[LinkArea]>,
    diff: TapeDiff,
}

impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        self.bounds == other.bounds
            && self.source_len == other.source_len
            && self.root_scale == other.root_scale
            && self.ink_start == other.ink_start
            && self.ink_end == other.ink_end
            && self.issues == other.issues
            && self.marks == other.marks
            && self.links == other.links
            && self.root_frame == other.root_frame
    }
}

/// Default caret ascent at `1.0 em` (`0.75 em`).
const NOMINAL_CARET_ASCENT: EmUnit = 49_152;
/// Default caret descent at `1.0 em` (`0.25 em`).
const NOMINAL_CARET_DESCENT: EmUnit = 16_384;

impl Snapshot {
    /// Creates a new [`Snapshot`] from a laid-out root [`Frame`].
    pub fn new(
        root_frame: Arc<Frame>,
        source_len: u32,
        root_scale: EmUnit,
        issues: Arc<[ParseIssue]>,
        diff: TapeDiff,
    ) -> Self {
        let (ink_start, ink_end, ink_ascent, ink_descent) = compute_frame_ink_extent(&root_frame);
        let bounds = Bounds::new(
            root_frame.bounds.width,
            root_frame.bounds.ascent.max(ink_ascent),
            root_frame.bounds.descent.max(ink_descent),
        );
        Self {
            root_frame,
            bounds,
            source_len,
            root_scale: if root_scale > 0 { root_scale } else { ONE_EM },
            ink_start,
            ink_end,
            issues,
            marks: Arc::from(&[][..]),
            links: Arc::from(&[][..]),
            diff,
        }
    }

    /// Attaches equation marks (`\tag` / automatic numbers) and `\ref`/`\eqref` link hit areas.
    pub fn with_annotations(mut self, marks: Arc<[EqMark]>, links: Arc<[LinkArea]>) -> Self {
        self.marks = marks;
        self.links = links;
        self
    }

    #[inline]
    pub fn root_frame(&self) -> &Arc<Frame> {
        &self.root_frame
    }

    #[inline]
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    #[inline]
    pub fn ink_start(&self) -> EmUnit {
        self.ink_start
    }

    #[inline]
    pub fn ink_end(&self) -> EmUnit {
        self.ink_end
    }

    #[inline]
    pub fn source_len(&self) -> usize {
        self.source_len as usize
    }

    #[inline]
    pub fn issues(&self) -> &[ParseIssue] {
        &self.issues
    }

    #[inline]
    pub fn marks(&self) -> &[EqMark] {
        &self.marks
    }

    #[inline]
    pub fn links(&self) -> &[LinkArea] {
        &self.links
    }

    #[inline]
    pub fn diff(&self) -> TapeDiff {
        self.diff
    }

    /// Encodes the snapshot's tape (`FCTP`) directly into a little-endian byte buffer
    /// in a single forward pass without allocating an intermediate `Vec<FlatCmd>`.
    pub fn encode_tape(&self) -> Vec<u8> {
        let est_cmds = self.root_frame.items.len().saturating_mul(2).max(8);
        let mut buf =
            Vec::with_capacity(44 + est_cmds * 60 + self.marks.len() * 48 + self.links.len() * 36);
        write_tape_header(&mut buf, self.bounds, self.ink_start, self.ink_end, 0);
        if let Some(cmd_n) = try_encode_shallow_frame(&self.root_frame, &mut buf) {
            buf[28..32].copy_from_slice(&cmd_n.to_le_bytes());
            write_tape_trailer(&mut buf, &[], &self.marks, &self.links);
            return buf;
        }
        let mut steps: Vec<PathStep> = Vec::new();
        let cmd_n = encode_frame_commands(&self.root_frame, self.source_len, &mut buf, &mut steps);
        buf[28..32].copy_from_slice(&cmd_n.to_le_bytes());
        write_tape_trailer(&mut buf, &steps, &self.marks, &self.links);
        buf
    }

    /// Encodes distinct OpenType glyph outlines (`FCGO`) used by this snapshot.
    pub fn encode_outlines(&self, font: &dyn MathFont) -> Vec<u8> {
        let mut table = [0u16; 128];
        let mut distinct: Vec<u16> = Vec::with_capacity(32);
        let mut last_id = 0u16;
        let mut stack: Vec<(&[ChildItem], usize)> = vec![(&self.root_frame.items, 0)];
        while let Some((items, idx)) = stack.last_mut() {
            if *idx >= items.len() {
                stack.pop();
                continue;
            }
            let item = &items[*idx];
            *idx += 1;
            match &item.content {
                IrElement::CharAtom { shape_id, .. } => {
                    let id = *shape_id;
                    if id != 0 && id != last_id {
                        last_id = id;
                        if distinct.len() < 64 {
                            let mut slot = (usize::from(id).wrapping_mul(0x9E37)) & 127;
                            loop {
                                let entry = table[slot];
                                if entry == id {
                                    break;
                                }
                                if entry == 0 {
                                    table[slot] = id;
                                    distinct.push(id);
                                    break;
                                }
                                slot = (slot + 1) & 127;
                            }
                        } else {
                            distinct.push(id);
                        }
                    }
                }
                IrElement::SubFrame(sub) if !sub.items.is_empty() => {
                    stack.push((&sub.items, 0));
                }
                _ => {}
            }
        }
        distinct.sort_unstable();
        distinct.dedup();
        encode_outlines_for_ids(&distinct, font)
    }

    /// Emits a fresh [`RenderTape`] in painting order.
    pub fn emit_tape(&self) -> RenderTape {
        let mut tape = RenderTape::reserved(self.root_frame.items.len().saturating_mul(2).max(8));
        self.emit_tape_into(&mut tape);
        tape
    }

    /// Flattens `root_frame` into `out`, reusing `out`'s existing buffer capacity.
    pub fn emit_tape_into(&self, out: &mut RenderTape) {
        out.clear();
        out.bounds = self.bounds;
        out.ink_start = self.ink_start;
        out.ink_end = self.ink_end;
        out.marks.extend_from_slice(&self.marks);
        out.links.extend_from_slice(&self.links);

        walk_frame_commands(&self.root_frame, self.source_len, &mut out.steps, |cmd| {
            out.cmds.push(cmd);
        });
    }

    /// Spatial hit-test at `(u, v)` (`u` rightward from left edge, `v` upward from root baseline).
    ///
    /// Resolves numerator vs. denominator, base vs. superscript/subscript, empty `{}`
    /// placeholders (`CaretStop`), and matrix `TableCell`s, and guarantees that feeding
    /// the center of any `CharAtom` or `CaretStop` round-trips back to its exact UTF-8 span.
    pub fn hit_test(&self, u: EmUnit, v: EmUnit) -> HitOutcome {
        struct Walk<'a> {
            frame: &'a Frame,
            u: EmUnit,
            v: EmUnit,
            src_start: u32,
            role: FrameRole,
            in_edit: bool,
        }

        type HitRank = (i64, i64, i64, u8, i64, i64);
        let mut best: Option<(HitRank, HitOutcome)> = None;
        let mut stack = Vec::with_capacity(32);
        stack.push(Walk {
            frame: &self.root_frame,
            u: 0,
            v: 0,
            src_start: 0,
            role: self.root_frame.role,
            in_edit: self.root_frame.edit_zone,
        });

        while let Some(cur) = stack.pop() {
            for child in cur.frame.items.iter().rev() {
                let cu = em_add(cur.u, child.du);
                let cv = em_add(cur.v, child.dv);
                let cs = cur.src_start.saturating_add(child.rel_src_start);
                let len = child.src_len;

                let (bounds, is_target) = match &child.content {
                    IrElement::SubFrame(sub) => {
                        let next_role =
                            if matches!(sub.role, FrameRole::Row | FrameRole::GroupScope)
                                && cur.role != FrameRole::Row
                            {
                                cur.role
                            } else {
                                sub.role
                            };
                        stack.push(Walk {
                            frame: sub,
                            u: cu,
                            v: cv,
                            src_start: cs,
                            role: next_role,
                            in_edit: cur.in_edit || sub.edit_zone,
                        });
                        continue;
                    }
                    IrElement::CharAtom { bounds, .. } => (*bounds, true),
                    IrElement::CaretStop {
                        width,
                        ascent,
                        descent,
                    } => (Bounds::new(*width, *ascent, *descent), true),
                    IrElement::RuleBar { .. }
                    | IrElement::SlantStroke { .. }
                    | IrElement::Contour { .. } => (Bounds::ZERO, false),
                };
                if !is_target {
                    continue;
                }

                let u0 = cu as i64;
                let u1 = (cu as i64) + (bounds.width.max(0) as i64);
                let v0 = (cv as i64) - (bounds.descent as i64);
                let v1 = (cv as i64) + (bounds.ascent as i64);

                let du_box = if (u as i64) < u0 {
                    u0 - (u as i64)
                } else if (u as i64) > u1 {
                    (u as i64) - u1
                } else {
                    0
                };
                let dv_box = if (v as i64) < v0 {
                    v0 - (v as i64)
                } else if (v as i64) > v1 {
                    (v as i64) - v1
                } else {
                    0
                };

                let u_mid = (u0 + u1) / 2;
                let v_mid = (v0 + v1) / 2;
                let center_dist = ((u as i64) - u_mid).abs() + ((v as i64) - v_mid).abs();
                let area = (u1 - u0).max(1) * (v1 - v0).max(1);

                // Inside the box (`du_box == 0 && dv_box == 0`), exact center proximity wins
                // so every CharAtom / CaretStop center uniquely round-trips to itself.
                // Outside boxes, vertical proximity (`4 * dv_box + du_box`) keeps clicks on a
                // numerator/superscript/row band inside that band, preferring edit_zones.
                let edit_rank = u8::from(!((du_box == 0 && dv_box == 0) || cur.in_edit));
                let weighted = 4 * dv_box + du_box;
                let score = (weighted, dv_box, du_box, edit_rank, center_dist, area);

                let (utf8_offset, side) = if len == 0 || (u as i64) <= u_mid {
                    (cs as usize, CaretSide::Downstream)
                } else {
                    (cs.saturating_add(len) as usize, CaretSide::Upstream)
                };

                let outcome = HitOutcome {
                    utf8_offset,
                    side,
                    role: cur.role,
                    src_start: cs,
                    src_len: len,
                    distance: em_clamp(du_box + dv_box),
                };

                if best.as_ref().is_none_or(|(b_score, _)| score < *b_score) {
                    best = Some((score, outcome));
                }
            }
        }

        best.map(|(_, o)| o).unwrap_or(HitOutcome {
            utf8_offset: 0,
            side: CaretSide::Downstream,
            role: self.root_frame.role,
            src_start: 0,
            src_len: 0,
            distance: em_clamp((u as i64).abs() + (v as i64).abs()),
        })
    }

    /// Computes the scaled [`CaretBox`] at `utf8_offset` with `side` preference.
    pub fn caret_rect(&self, utf8_offset: usize, side: CaretSide) -> CaretBox {
        let target = utf8_offset.min(self.source_len as usize) as u32;

        #[derive(Copy, Clone)]
        struct Candidate {
            offset: u32,
            side: CaretSide,
            specificity: u8,
            caret: CaretBox,
        }

        struct Walk<'a> {
            frame: &'a Frame,
            u: EmUnit,
            v: EmUnit,
            src_start: u32,
            src_len: u32,
            role: FrameRole,
            scale: EmUnit,
        }

        let mut candidates: Vec<Candidate> = Vec::with_capacity(32);
        let mut stack: Vec<Walk<'_>> = Vec::with_capacity(32);
        stack.push(Walk {
            frame: &self.root_frame,
            u: 0,
            v: 0,
            src_start: 0,
            src_len: self.source_len,
            role: self.root_frame.role,
            scale: self.root_scale,
        });

        while let Some(cur) = stack.pop() {
            // Determine effective scale of this frame from its first scaled atom if present.
            let frame_scale = infer_frame_scale(cur.frame, cur.scale);
            let nom_asc = em_mul(NOMINAL_CARET_ASCENT, frame_scale);
            let nom_desc = em_mul(NOMINAL_CARET_DESCENT, frame_scale);

            if cur.frame.edit_zone {
                let end_off = cur.src_start.saturating_add(cur.src_len);
                candidates.push(Candidate {
                    offset: cur.src_start,
                    side: CaretSide::Downstream,
                    specificity: 1,
                    caret: CaretBox {
                        u: cur.u,
                        v_base: cur.v,
                        ascent: cur.frame.bounds.ascent.max(nom_asc),
                        descent: cur.frame.bounds.descent.max(nom_desc),
                        scale: frame_scale,
                        role: cur.role,
                    },
                });
                candidates.push(Candidate {
                    offset: end_off,
                    side: CaretSide::Upstream,
                    specificity: 1,
                    caret: CaretBox {
                        u: em_add(cur.u, cur.frame.bounds.width),
                        v_base: cur.v,
                        ascent: cur.frame.bounds.ascent.max(nom_asc),
                        descent: cur.frame.bounds.descent.max(nom_desc),
                        scale: frame_scale,
                        role: cur.role,
                    },
                });
            }

            for child in cur.frame.items.iter().rev() {
                let cu = em_add(cur.u, child.du);
                let cv = em_add(cur.v, child.dv);
                let cs = cur.src_start.saturating_add(child.rel_src_start);
                let ce = cs.saturating_add(child.src_len);

                match &child.content {
                    IrElement::SubFrame(sub) => {
                        if cur.frame.edit_zone && !sub.edit_zone && child.src_len > 0 {
                            // Outer baseline stops before and after composite constructs
                            // (`\frac`, `Scripts`, `\sqrt`, `\left...\right`, `Table`).
                            candidates.push(Candidate {
                                offset: cs,
                                side: CaretSide::Downstream,
                                specificity: 2,
                                caret: CaretBox {
                                    u: cu,
                                    v_base: cur.v,
                                    ascent: nom_asc,
                                    descent: nom_desc,
                                    scale: frame_scale,
                                    role: cur.role,
                                },
                            });
                            candidates.push(Candidate {
                                offset: ce,
                                side: CaretSide::Upstream,
                                specificity: 2,
                                caret: CaretBox {
                                    u: em_add(cu, sub.bounds.width),
                                    v_base: cur.v,
                                    ascent: nom_asc,
                                    descent: nom_desc,
                                    scale: frame_scale,
                                    role: cur.role,
                                },
                            });
                        }
                        let next_role =
                            if matches!(sub.role, FrameRole::Row | FrameRole::GroupScope)
                                && cur.role != FrameRole::Row
                            {
                                cur.role
                            } else {
                                sub.role
                            };
                        stack.push(Walk {
                            frame: sub,
                            u: cu,
                            v: cv,
                            src_start: cs,
                            src_len: child.src_len,
                            role: next_role,
                            scale: frame_scale,
                        });
                    }
                    IrElement::CharAtom { scale, bounds, .. } => {
                        let s_asc = em_mul(NOMINAL_CARET_ASCENT, *scale);
                        let s_desc = em_mul(NOMINAL_CARET_DESCENT, *scale);
                        let asc = bounds.ascent.max(s_asc);
                        let desc = bounds.descent.max(s_desc);
                        // Prefer edit_zone leaf atoms over decorative structural glyphs (surd, parens)
                        // when spans coincide (e.g. `\sqrt{x}` starts at `\sqrt`).
                        let spec = if cur.frame.edit_zone {
                            4
                        } else if matches!(
                            cur.frame.role,
                            FrameRole::Delimited | FrameRole::Radical
                        ) {
                            1
                        } else {
                            3
                        };

                        candidates.push(Candidate {
                            offset: cs,
                            side: CaretSide::Downstream,
                            specificity: spec,
                            caret: CaretBox {
                                u: cu,
                                v_base: cv,
                                ascent: asc,
                                descent: desc,
                                scale: *scale,
                                role: cur.role,
                            },
                        });
                        candidates.push(Candidate {
                            offset: ce,
                            side: CaretSide::Upstream,
                            specificity: spec,
                            caret: CaretBox {
                                u: em_add(cu, bounds.width),
                                v_base: cv,
                                ascent: asc,
                                descent: desc,
                                scale: *scale,
                                role: cur.role,
                            },
                        });
                        if cs < target && target < ce {
                            let frac_u =
                                em_ratio(bounds.width, (target - cs) as i64, (ce - cs) as i64);
                            candidates.push(Candidate {
                                offset: target,
                                side,
                                specificity: spec + 1,
                                caret: CaretBox {
                                    u: em_add(cu, frac_u),
                                    v_base: cv,
                                    ascent: asc,
                                    descent: desc,
                                    scale: *scale,
                                    role: cur.role,
                                },
                            });
                        }
                    }
                    IrElement::CaretStop {
                        ascent, descent, ..
                    } => {
                        let asc = (*ascent).max(nom_asc);
                        let desc = (*descent).max(nom_desc);
                        for s in [CaretSide::Downstream, CaretSide::Upstream] {
                            candidates.push(Candidate {
                                offset: cs,
                                side: s,
                                specificity: 4,
                                caret: CaretBox {
                                    u: cu,
                                    v_base: cv,
                                    ascent: asc,
                                    descent: desc,
                                    scale: frame_scale,
                                    role: cur.role,
                                },
                            });
                        }
                    }
                    IrElement::RuleBar { .. }
                    | IrElement::SlantStroke { .. }
                    | IrElement::Contour { .. } => {}
                }
            }
        }

        // Rank candidates:
        // 1. Smallest byte distance `|c.offset - target|`
        // 2. Direction alignment when snapping across non-atom syntax (`{`, `}`, `^`, `_`)
        // 3. Exact `CaretSide` match when `c.offset == target`
        // 4. Highest specificity (leaf atom / CaretStop > composite boundary > zone fallback)
        candidates
            .into_iter()
            .max_by_key(|c| {
                let dist = c.offset.abs_diff(target);
                let dir_ok = match side {
                    CaretSide::Downstream => c.offset >= target,
                    CaretSide::Upstream => c.offset <= target,
                };
                let side_ok = c.side == side;
                (u32::MAX - dist, dir_ok, side_ok, c.specificity)
            })
            .map(|c| c.caret)
            .unwrap_or(CaretBox {
                u: 0,
                v_base: 0,
                ascent: em_mul(NOMINAL_CARET_ASCENT, self.root_scale),
                descent: em_mul(NOMINAL_CARET_DESCENT, self.root_scale),
                scale: self.root_scale,
                role: self.root_frame.role,
            })
    }

    /// Computes tight visual highlight rectangles for `utf8_span` (`start..end`).
    pub fn selection_rects(&self, utf8_span: Range<usize>) -> Vec<RectBox> {
        if utf8_span.start >= utf8_span.end {
            return Vec::new();
        }
        let sel_start = utf8_span.start as u32;
        let sel_end = (utf8_span.end as u32).min(self.source_len.max(utf8_span.end as u32));

        struct Walk<'a> {
            frame: &'a Frame,
            u: EmUnit,
            v: EmUnit,
            src_start: u32,
        }

        // `(v_base, u0, u1, v0, v1)` so adjacent items on the same baseline band merge cleanly.
        let mut raw: Vec<(EmUnit, EmUnit, EmUnit, EmUnit, EmUnit)> = Vec::new();
        let mut stack: Vec<Walk<'_>> = Vec::with_capacity(32);
        stack.push(Walk {
            frame: &self.root_frame,
            u: 0,
            v: 0,
            src_start: 0,
        });

        while let Some(cur) = stack.pop() {
            for child in cur.frame.items.iter().rev() {
                let cu = em_add(cur.u, child.du);
                let cv = em_add(cur.v, child.dv);
                let cs = cur.src_start.saturating_add(child.rel_src_start);
                let ce = cs.saturating_add(child.src_len);

                match &child.content {
                    IrElement::SubFrame(sub) => {
                        // If the entire non-empty composite SubFrame lies inside `sel_start..sel_end`
                        // and is not a multi-row Table, emit its tight bounding box as one unit
                        // when it has non-zero size; otherwise descend into children.
                        if child.src_len > 0
                            && cs >= sel_start
                            && ce <= sel_end
                            && !matches!(
                                sub.role,
                                FrameRole::Row | FrameRole::GroupScope | FrameRole::Table
                            )
                            && sub.bounds.width > 0
                            && sub.bounds.extent_v() > 0
                        {
                            raw.push((
                                cv,
                                cu,
                                em_add(cu, sub.bounds.width),
                                em_sub(cv, sub.bounds.descent),
                                em_add(cv, sub.bounds.ascent),
                            ));
                        } else {
                            stack.push(Walk {
                                frame: sub,
                                u: cu,
                                v: cv,
                                src_start: cs,
                            });
                        }
                    }
                    IrElement::CharAtom { bounds, .. } => {
                        if spans_overlap(cs, ce, sel_start, sel_end) && bounds.width > 0 {
                            let u0 = if cs < sel_start && ce > cs {
                                em_add(
                                    cu,
                                    em_ratio(
                                        bounds.width,
                                        (sel_start - cs) as i64,
                                        (ce - cs) as i64,
                                    ),
                                )
                            } else {
                                cu
                            };
                            let u1 = if ce > sel_end && ce > cs {
                                em_add(
                                    cu,
                                    em_ratio(bounds.width, (sel_end - cs) as i64, (ce - cs) as i64),
                                )
                            } else {
                                em_add(cu, bounds.width)
                            };
                            if u1 > u0 {
                                raw.push((
                                    cv,
                                    u0,
                                    u1,
                                    em_sub(cv, bounds.descent),
                                    em_add(cv, bounds.ascent),
                                ));
                            }
                        }
                    }
                    IrElement::RuleBar {
                        width, thickness, ..
                    } => {
                        if child.src_len > 0
                            && cs >= sel_start
                            && ce <= sel_end
                            && *width > 0
                            && *thickness > 0
                        {
                            raw.push((cv, cu, em_add(cu, *width), cv, em_add(cv, *thickness)));
                        }
                    }
                    IrElement::SlantStroke {
                        width,
                        ascent,
                        descent,
                        ..
                    } => {
                        if child.src_len > 0 && cs >= sel_start && ce <= sel_end && *width > 0 {
                            raw.push((
                                cv,
                                cu,
                                em_add(cu, *width),
                                em_sub(cv, *descent),
                                em_add(cv, *ascent),
                            ));
                        }
                    }
                    IrElement::Contour { bounds, .. } => {
                        if child.src_len > 0
                            && cs >= sel_start
                            && ce <= sel_end
                            && bounds.width > 0
                            && bounds.extent_v() > 0
                        {
                            raw.push((
                                cv,
                                cu,
                                em_add(cu, bounds.width),
                                em_sub(cv, bounds.descent),
                                em_add(cv, bounds.ascent),
                            ));
                        }
                    }
                    IrElement::CaretStop {
                        width,
                        ascent,
                        descent,
                    } => {
                        if spans_overlap(cs, ce, sel_start, sel_end) && *width > 0 {
                            raw.push((
                                cv,
                                cu,
                                em_add(cu, *width),
                                em_sub(cv, *descent),
                                em_add(cv, *ascent),
                            ));
                        }
                    }
                }
            }
        }

        // Coalesce horizontally adjacent/overlapping boxes on the same baseline `v_base`
        // (within `0.6 em` horizontal gap for inter-atom spacing).
        raw.sort_by_key(|&(vb, u0, _, _, _)| (vb, u0));
        let max_merge_gap: EmUnit = (ONE_EM * 3) / 5;
        let mut merged: Vec<(EmUnit, EmUnit, EmUnit, EmUnit, EmUnit)> =
            Vec::with_capacity(raw.len());
        for (v_base, u0, u1, v0, v1) in raw {
            if let Some(last) = merged.last_mut()
                && last.0 == v_base
                && u0 >= last.1
                && em_sub(u0, last.2) <= max_merge_gap
            {
                last.2 = last.2.max(u1);
                last.3 = last.3.min(v0);
                last.4 = last.4.max(v1);
                continue;
            }
            merged.push((v_base, u0, u1, v0, v1));
        }

        merged
            .into_iter()
            .filter_map(|(_, u0, u1, v0, v1)| {
                let width = em_sub(u1, u0);
                let extent_v = em_sub(v1, v0);
                (width > 0 && extent_v > 0).then_some(RectBox {
                    u: u0,
                    v: v0,
                    width,
                    extent_v,
                })
            })
            .collect()
    }
}

fn compute_frame_ink_extent(root: &Frame) -> (EmUnit, EmUnit, EmUnit, EmUnit) {
    let mut min_u: EmUnit = 0;
    let mut max_u: EmUnit = root.bounds.width.max(0);
    let mut max_v: EmUnit = root.bounds.ascent;
    let mut min_v: EmUnit = -root.bounds.descent;
    let mut stack: Vec<(&Frame, EmUnit, EmUnit)> = Vec::with_capacity(32);
    stack.push((root, 0, 0));

    while let Some((frame, u, v)) = stack.pop() {
        let draws_surface =
            frame.surface.is_explicit() && frame.bounds.width > 0 && frame.bounds.extent_v() > 0;
        let draws_border = frame.border.is_some_and(|b| b.thickness > 0)
            && frame.bounds.width >= 0
            && frame.bounds.extent_v() >= 0
            && (frame.bounds.width > 0 || frame.bounds.extent_v() > 0);
        if draws_surface || draws_border {
            min_u = min_u.min(u);
            max_u = max_u.max(em_add(u, frame.bounds.width));
            max_v = max_v.max(em_add(v, frame.bounds.ascent));
            min_v = min_v.min(em_sub(v, frame.bounds.descent));
        }
        for child in frame.items.iter() {
            let cu = em_add(u, child.du);
            let cv = em_add(v, child.dv);
            match &child.content {
                IrElement::SubFrame(sub) => stack.push((sub, cu, cv)),
                IrElement::CharAtom {
                    ink_start,
                    ink_end,
                    bounds,
                    ..
                } => {
                    let s = em_add(cu, *ink_start);
                    let e = em_add(cu, (*ink_end).max(bounds.width));
                    min_u = min_u.min(s);
                    max_u = max_u.max(e);
                    max_v = max_v.max(em_add(cv, bounds.ascent));
                    min_v = min_v.min(em_sub(cv, bounds.descent));
                }
                IrElement::RuleBar {
                    width, thickness, ..
                } => {
                    if *width > 0 && *thickness > 0 {
                        min_u = min_u.min(cu);
                        max_u = max_u.max(em_add(cu, *width));
                        max_v = max_v.max(em_add(cv, *thickness));
                        min_v = min_v.min(cv);
                    }
                }
                IrElement::SlantStroke {
                    width,
                    ascent,
                    descent,
                    thickness,
                    dir_mask,
                    ..
                } => {
                    if *dir_mask != 0 && *thickness > 0 {
                        if *width > 0 {
                            min_u = min_u.min(cu);
                            max_u = max_u.max(em_add(cu, *width));
                        }
                        max_v = max_v.max(em_add(cv, *ascent));
                        min_v = min_v.min(em_sub(cv, *descent));
                    }
                }
                IrElement::Contour { bounds, steps, .. } => {
                    if bounds.width > 0 {
                        min_u = min_u.min(cu);
                        max_u = max_u.max(em_add(cu, bounds.width));
                    }
                    if bounds.extent_v() > 0 {
                        max_v = max_v.max(em_add(cv, bounds.ascent));
                        min_v = min_v.min(em_sub(cv, bounds.descent));
                    }
                    for st in steps.iter() {
                        if st.verb != PathVerb::Close {
                            let su = em_add(cu, st.u);
                            let sv = em_add(cv, st.v);
                            min_u = min_u.min(su);
                            max_u = max_u.max(su);
                            max_v = max_v.max(sv);
                            min_v = min_v.min(sv);
                        }
                    }
                }
                IrElement::CaretStop { .. } => {}
            }
        }
    }
    (
        min_u.min(0),
        max_u.max(root.bounds.width.max(0)),
        max_v,
        em_sub(0, min_v),
    )
}

#[inline]
fn spans_overlap(a_start: u32, a_end: u32, b_start: u32, b_end: u32) -> bool {
    if a_start == a_end {
        a_start >= b_start && a_start < b_end
    } else {
        a_start < b_end && b_start < a_end
    }
}

fn infer_frame_scale(frame: &Frame, fallback: EmUnit) -> EmUnit {
    for child in frame.items.iter() {
        match &child.content {
            IrElement::CharAtom { scale, .. } => return *scale,
            IrElement::SubFrame(sub) if sub.role == FrameRole::Row => {
                let s = infer_frame_scale(sub, 0);
                if s > 0 {
                    return s;
                }
            }
            _ => {}
        }
    }
    fallback
}

#[inline]
fn translate_step(st: PathStep, du: EmUnit, dv: EmUnit) -> PathStep {
    match st.verb {
        PathVerb::MoveTo | PathVerb::LineTo => PathStep {
            verb: st.verb,
            reserved: [0; 3],
            u1: 0,
            v1: 0,
            u2: 0,
            v2: 0,
            u: em_add(du, st.u),
            v: em_add(dv, st.v),
        },
        PathVerb::QuadTo => PathStep {
            verb: PathVerb::QuadTo,
            reserved: [0; 3],
            u1: em_add(du, st.u1),
            v1: em_add(dv, st.v1),
            u2: 0,
            v2: 0,
            u: em_add(du, st.u),
            v: em_add(dv, st.v),
        },
        PathVerb::CubicTo => PathStep {
            verb: PathVerb::CubicTo,
            reserved: [0; 3],
            u1: em_add(du, st.u1),
            v1: em_add(dv, st.v1),
            u2: em_add(du, st.u2),
            v2: em_add(dv, st.v2),
            u: em_add(du, st.u),
            v: em_add(dv, st.v),
        },
        PathVerb::Close => st,
    }
}

#[derive(Copy, Clone)]
struct EncodedInk {
    kind: u8,
    slot: u8,
    color_le: [u8; 4],
}

impl EncodedInk {
    const INHERIT: Self = Self {
        kind: 0,
        slot: 0,
        color_le: [0; 4],
    };

    #[inline(always)]
    fn from_token(ink: PaintToken) -> Self {
        let (kind, slot, fixed_color) = encode_paint_token(ink);
        Self {
            kind,
            slot,
            color_le: fixed_color.to_le_bytes(),
        }
    }

    #[inline(always)]
    fn resolve(self, child_ink: PaintToken) -> Self {
        if child_ink == PaintToken::Inherit {
            self
        } else {
            Self::from_token(child_ink)
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
unsafe fn write_record_ptr(
    p: *mut u8,
    op: FlatOp,
    slot: FontSlot,
    dir_mask: u8,
    dashed: u8,
    enc_ink: EncodedInk,
    shape_id: u16,
    u: EmUnit,
    v: EmUnit,
    width: EmUnit,
    ascent: EmUnit,
    descent: EmUnit,
    thickness: EmUnit,
    scale: EmUnit,
    codepoint: u32,
    step_start: u32,
    step_count: u32,
    src_start: u32,
    src_end: u32,
) {
    let sh = shape_id.to_le_bytes();
    let w0 = u64::from_le_bytes([
        op as u8,
        slot as u8,
        dir_mask,
        dashed,
        enc_ink.kind,
        enc_ink.slot,
        sh[0],
        sh[1],
    ]);
    let color_u32 = u32::from_le_bytes(enc_ink.color_le);
    // SAFETY: Caller guarantees `p..p.add(60)` is valid writable memory within the allocation,
    // and every byte in `0..60` (`8 + 13 * 4 == 60`) is written here using `write_unaligned`.
    unsafe {
        p.cast::<u64>().write_unaligned(w0.to_le());
        p.add(8).cast::<u32>().write_unaligned(color_u32.to_le());
        p.add(12).cast::<i32>().write_unaligned(u.to_le());
        p.add(16).cast::<i32>().write_unaligned(v.to_le());
        p.add(20).cast::<i32>().write_unaligned(width.to_le());
        p.add(24).cast::<i32>().write_unaligned(ascent.to_le());
        p.add(28).cast::<i32>().write_unaligned(descent.to_le());
        p.add(32).cast::<i32>().write_unaligned(thickness.to_le());
        p.add(36).cast::<i32>().write_unaligned(scale.to_le());
        p.add(40).cast::<u32>().write_unaligned(codepoint.to_le());
        p.add(44).cast::<u32>().write_unaligned(step_start.to_le());
        p.add(48).cast::<u32>().write_unaligned(step_count.to_le());
        p.add(52).cast::<u32>().write_unaligned(src_start.to_le());
        p.add(56).cast::<u32>().write_unaligned(src_end.to_le());
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn push_encoded_cmd(
    buf: &mut Vec<u8>,
    op: FlatOp,
    slot: FontSlot,
    dir_mask: u8,
    dashed: u8,
    enc_ink: EncodedInk,
    shape_id: u16,
    u: EmUnit,
    v: EmUnit,
    width: EmUnit,
    ascent: EmUnit,
    descent: EmUnit,
    thickness: EmUnit,
    scale: EmUnit,
    codepoint: u32,
    step_start: u32,
    step_count: u32,
    src_start: u32,
    src_end: u32,
) {
    let len = buf.len();
    if buf.capacity() - len < 60 {
        buf.reserve(60 * 64);
    }
    // SAFETY: `buf.capacity() - len >= 60` holds after `reserve`, and `write_record_ptr`
    // initializes all 60 bytes at `buf.as_mut_ptr().add(len)` before `set_len(len + 60)`.
    unsafe {
        write_record_ptr(
            buf.as_mut_ptr().add(len),
            op,
            slot,
            dir_mask,
            dashed,
            enc_ink,
            shape_id,
            u,
            v,
            width,
            ascent,
            descent,
            thickness,
            scale,
            codepoint,
            step_start,
            step_count,
            src_start,
            src_end,
        );
        buf.set_len(len + 60);
    }
}

#[inline(always)]
fn add_coord(base: EmUnit, delta: EmUnit) -> EmUnit {
    const SAFE_HALF: u32 = 0x3fff_0000;
    if base.unsigned_abs() < SAFE_HALF && delta.unsigned_abs() < SAFE_HALF {
        base + delta
    } else {
        em_add(base, delta)
    }
}

/// Fast register-resident encoder for flat/1-level frames (e.g. inline formulas and
/// subscripted sums) containing only `CharAtom`, `CaretStop`, and unpainted 1-level `SubFrame`s.
/// Returns `None` (resetting `buf` to the 32-byte header) if deeper nesting or vector/rule
/// primitives are encountered, allowing `encode_frame_commands` to handle the general case.
fn try_encode_shallow_frame(root: &Frame, buf: &mut Vec<u8>) -> Option<u32> {
    if root.surface.is_explicit() || root.border.is_some() {
        return None;
    }
    let header_len = buf.len();
    let root_ink = EncodedInk::INHERIT.resolve(root.ink);
    // SAFETY: `header_len == buf.len() <= buf.capacity()`, so `p` and `cap_end` lie within
    // `buf`'s allocated block. Whenever `cap_end.offset_from(p) < needed`, `buf.set_len`
    // commits initialized bytes up to `p`, `buf.reserve` grows the allocation, and `p`/`cap_end`
    // are refreshed from the new `buf.as_mut_ptr()`.
    unsafe {
        let mut p = buf.as_mut_ptr().add(header_len);
        let mut cap_end = buf.as_mut_ptr().add(buf.capacity());

        for child in root.items.iter() {
            match &child.content {
                IrElement::CharAtom {
                    slot,
                    shape_id,
                    scale,
                    codepoint,
                    ink,
                    bounds,
                    ..
                } => {
                    if (cap_end.offset_from(p) as usize) < 60 {
                        let cur_len = p.offset_from(buf.as_ptr()) as usize;
                        buf.set_len(cur_len);
                        buf.reserve(60 * 64);
                        p = buf.as_mut_ptr().add(cur_len);
                        cap_end = buf.as_mut_ptr().add(buf.capacity());
                    }
                    let src_start = child.rel_src_start;
                    write_record_ptr(
                        p,
                        FlatOp::DrawChar,
                        *slot,
                        0,
                        0,
                        root_ink.resolve(*ink),
                        *shape_id,
                        child.du,
                        child.dv,
                        bounds.width,
                        bounds.ascent,
                        bounds.descent,
                        0,
                        *scale,
                        *codepoint,
                        0,
                        0,
                        src_start,
                        src_start.wrapping_add(child.src_len),
                    );
                    p = p.add(60);
                }
                IrElement::SubFrame(sub) => {
                    if sub.surface.is_explicit() || sub.border.is_some() {
                        buf.set_len(header_len);
                        return None;
                    }
                    let needed = sub.items.len() * 60;
                    if (cap_end.offset_from(p) as usize) < needed {
                        let cur_len = p.offset_from(buf.as_ptr()) as usize;
                        buf.set_len(cur_len);
                        buf.reserve(needed.max(60 * 64));
                        p = buf.as_mut_ptr().add(cur_len);
                        cap_end = buf.as_mut_ptr().add(buf.capacity());
                    }
                    let sub_ink = root_ink.resolve(sub.ink);
                    let u = child.du;
                    let v = child.dv;
                    let src_start = child.rel_src_start;
                    for leaf in sub.items.iter() {
                        match &leaf.content {
                            IrElement::CharAtom {
                                slot,
                                shape_id,
                                scale,
                                codepoint,
                                ink,
                                bounds,
                                ..
                            } => {
                                let lu = add_coord(u, leaf.du);
                                let lv = add_coord(v, leaf.dv);
                                let ls = src_start.wrapping_add(leaf.rel_src_start);
                                write_record_ptr(
                                    p,
                                    FlatOp::DrawChar,
                                    *slot,
                                    0,
                                    0,
                                    sub_ink.resolve(*ink),
                                    *shape_id,
                                    lu,
                                    lv,
                                    bounds.width,
                                    bounds.ascent,
                                    bounds.descent,
                                    0,
                                    *scale,
                                    *codepoint,
                                    0,
                                    0,
                                    ls,
                                    ls.wrapping_add(leaf.src_len),
                                );
                                p = p.add(60);
                            }
                            IrElement::CaretStop { .. } => {}
                            _ => {
                                buf.set_len(header_len);
                                return None;
                            }
                        }
                    }
                }
                IrElement::CaretStop { .. } => {}
                _ => {
                    buf.set_len(header_len);
                    return None;
                }
            }
        }

        let final_len = p.offset_from(buf.as_ptr()) as usize;
        buf.set_len(final_len);
        Some(((final_len - header_len) / 60) as u32)
    }
}

fn encode_frame_commands(
    root: &Frame,
    source_len: u32,
    buf: &mut Vec<u8>,
    steps_out: &mut Vec<PathStep>,
) -> u32 {
    #[derive(Clone)]
    struct EncCursor<'a> {
        iter: std::slice::Iter<'a, ChildItem>,
        frame: &'a Frame,
        u: EmUnit,
        v: EmUnit,
        src_start: u32,
        src_end: u32,
        enc_ink: EncodedInk,
    }

    let start_bytes = buf.len();
    let root_ink = EncodedInk::INHERIT.resolve(root.ink);
    if root.surface.is_explicit() && root.bounds.width > 0 && root.bounds.extent_v() > 0 {
        push_encoded_cmd(
            buf,
            FlatOp::FillRect,
            FontSlot::MainRegular,
            0,
            0,
            EncodedInk::from_token(root.surface),
            0,
            0,
            0,
            root.bounds.width,
            root.bounds.ascent,
            root.bounds.descent,
            0,
            ONE_EM,
            0,
            0,
            0,
            0,
            source_len,
        );
    }

    let mut cur = EncCursor {
        iter: root.items.iter(),
        frame: root,
        u: 0,
        v: 0,
        src_start: 0,
        src_end: source_len,
        enc_ink: root_ink,
    };
    let mut inline_stack: [Option<EncCursor<'_>>; 16] = [const { None }; 16];
    let mut inline_len: usize = 0;
    let mut overflow: Vec<EncCursor<'_>> = Vec::new();

    loop {
        if let Some(child) = cur.iter.next() {
            let u = add_coord(cur.u, child.du);
            let v = add_coord(cur.v, child.dv);
            let src_start = cur.src_start.wrapping_add(child.rel_src_start);

            match &child.content {
                IrElement::CharAtom {
                    slot,
                    shape_id,
                    scale,
                    codepoint,
                    ink,
                    bounds,
                    ..
                } => {
                    push_encoded_cmd(
                        buf,
                        FlatOp::DrawChar,
                        *slot,
                        0,
                        0,
                        cur.enc_ink.resolve(*ink),
                        *shape_id,
                        u,
                        v,
                        bounds.width,
                        bounds.ascent,
                        bounds.descent,
                        0,
                        *scale,
                        *codepoint,
                        0,
                        0,
                        src_start,
                        src_start.wrapping_add(child.src_len),
                    );
                }
                IrElement::SubFrame(sub) => {
                    let sub_ink = cur.enc_ink.resolve(sub.ink);
                    let sub_end = src_start.saturating_add(child.src_len);
                    if sub.surface.is_explicit()
                        && sub.bounds.width > 0
                        && sub.bounds.extent_v() > 0
                    {
                        push_encoded_cmd(
                            buf,
                            FlatOp::FillRect,
                            FontSlot::MainRegular,
                            0,
                            0,
                            EncodedInk::from_token(sub.surface),
                            0,
                            u,
                            v,
                            sub.bounds.width,
                            sub.bounds.ascent,
                            sub.bounds.descent,
                            0,
                            ONE_EM,
                            0,
                            0,
                            0,
                            src_start,
                            sub_end,
                        );
                    }
                    if sub.items.is_empty() {
                        if let Some(border) = sub.border
                            && border.thickness > 0
                            && sub.bounds.width >= 0
                            && sub.bounds.extent_v() >= 0
                            && (sub.bounds.width > 0 || sub.bounds.extent_v() > 0)
                        {
                            push_encoded_cmd(
                                buf,
                                FlatOp::StrokeRect,
                                FontSlot::MainRegular,
                                0,
                                u8::from(border.dashed),
                                sub_ink.resolve(border.ink),
                                0,
                                u,
                                v,
                                sub.bounds.width,
                                sub.bounds.ascent,
                                sub.bounds.descent,
                                border.thickness,
                                ONE_EM,
                                0,
                                0,
                                0,
                                src_start,
                                sub_end,
                            );
                        }
                    } else if sub.border.is_none()
                        && sub.items.iter().all(|g| {
                            matches!(
                                g.content,
                                IrElement::CharAtom {
                                    ink: PaintToken::Inherit,
                                    ..
                                }
                            )
                        })
                    {
                        let count = sub.items.len();
                        let base_len = buf.len();
                        let needed = count * 60;
                        if buf.capacity() - base_len < needed {
                            buf.reserve(needed.max(60 * 64));
                        }
                        // SAFETY: `buf.capacity() - base_len >= count * 60` holds after `reserve`.
                        // Every `sub.items` element matched `IrElement::CharAtom`, so the loop
                        // initializes `count` contiguous 60-byte records starting at `base_ptr`.
                        unsafe {
                            let mut p = buf.as_mut_ptr().add(base_len);
                            for leaf in sub.items.iter() {
                                if let IrElement::CharAtom {
                                    slot,
                                    shape_id,
                                    scale,
                                    codepoint,
                                    bounds,
                                    ..
                                } = &leaf.content
                                {
                                    let lu = add_coord(u, leaf.du);
                                    let lv = add_coord(v, leaf.dv);
                                    let ls = src_start.wrapping_add(leaf.rel_src_start);
                                    write_record_ptr(
                                        p,
                                        FlatOp::DrawChar,
                                        *slot,
                                        0,
                                        0,
                                        sub_ink,
                                        *shape_id,
                                        lu,
                                        lv,
                                        bounds.width,
                                        bounds.ascent,
                                        bounds.descent,
                                        0,
                                        *scale,
                                        *codepoint,
                                        0,
                                        0,
                                        ls,
                                        ls.wrapping_add(leaf.src_len),
                                    );
                                    p = p.add(60);
                                }
                            }
                            buf.set_len(base_len + needed);
                        }
                    } else {
                        if inline_len < inline_stack.len() {
                            inline_stack[inline_len] = Some(cur);
                            inline_len += 1;
                        } else {
                            overflow.push(cur);
                        }
                        cur = EncCursor {
                            iter: sub.items.iter(),
                            frame: sub,
                            u,
                            v,
                            src_start,
                            src_end: sub_end,
                            enc_ink: sub_ink,
                        };
                    }
                }
                IrElement::CaretStop { .. } => {}
                IrElement::RuleBar {
                    width,
                    thickness,
                    ink,
                } => {
                    if *width > 0 && *thickness > 0 {
                        push_encoded_cmd(
                            buf,
                            FlatOp::FillRect,
                            FontSlot::MainRegular,
                            0,
                            0,
                            cur.enc_ink.resolve(*ink),
                            0,
                            u,
                            v,
                            *width,
                            *thickness,
                            0,
                            *thickness,
                            ONE_EM,
                            0,
                            0,
                            0,
                            src_start,
                            src_start.saturating_add(child.src_len),
                        );
                    }
                }
                IrElement::SlantStroke {
                    width,
                    ascent,
                    descent,
                    thickness,
                    dir_mask,
                    ink,
                } => {
                    if *dir_mask != 0 && *thickness > 0 {
                        push_encoded_cmd(
                            buf,
                            FlatOp::DrawLine,
                            FontSlot::MainRegular,
                            *dir_mask,
                            0,
                            cur.enc_ink.resolve(*ink),
                            0,
                            u,
                            v,
                            *width,
                            *ascent,
                            *descent,
                            *thickness,
                            ONE_EM,
                            0,
                            0,
                            0,
                            src_start,
                            src_start.saturating_add(child.src_len),
                        );
                    }
                }
                IrElement::Contour { bounds, steps, ink } => {
                    if !steps.is_empty() {
                        let step_start = steps_out.len() as u32;
                        let step_count = steps.len() as u32;
                        steps_out.reserve(steps.len());
                        for &st in steps.iter() {
                            steps_out.push(translate_step(st, u, v));
                        }
                        push_encoded_cmd(
                            buf,
                            FlatOp::FillContour,
                            FontSlot::MainRegular,
                            0,
                            0,
                            cur.enc_ink.resolve(*ink),
                            0,
                            u,
                            v,
                            bounds.width,
                            bounds.ascent,
                            bounds.descent,
                            0,
                            ONE_EM,
                            0,
                            step_start,
                            step_count,
                            src_start,
                            src_start.saturating_add(child.src_len),
                        );
                    }
                }
            }
            continue;
        }

        if let Some(border) = cur.frame.border
            && border.thickness > 0
            && cur.frame.bounds.width >= 0
            && cur.frame.bounds.extent_v() >= 0
            && (cur.frame.bounds.width > 0 || cur.frame.bounds.extent_v() > 0)
        {
            push_encoded_cmd(
                buf,
                FlatOp::StrokeRect,
                FontSlot::MainRegular,
                0,
                u8::from(border.dashed),
                cur.enc_ink.resolve(border.ink),
                0,
                cur.u,
                cur.v,
                cur.frame.bounds.width,
                cur.frame.bounds.ascent,
                cur.frame.bounds.descent,
                border.thickness,
                ONE_EM,
                0,
                0,
                0,
                cur.src_start,
                cur.src_end,
            );
        }

        if let Some(prev) = overflow.pop() {
            cur = prev;
        } else if inline_len > 0 {
            inline_len -= 1;
            cur = inline_stack[inline_len].take().unwrap();
        } else {
            break;
        }
    }

    ((buf.len() - start_bytes) / 60) as u32
}

pub(crate) fn walk_frame_commands(
    root: &Frame,
    source_len: u32,
    steps_out: &mut Vec<PathStep>,
    mut emit: impl FnMut(FlatCmd),
) {
    #[derive(Clone)]
    struct Cursor<'a> {
        iter: std::slice::Iter<'a, ChildItem>,
        frame: &'a Frame,
        u: EmUnit,
        v: EmUnit,
        src_start: u32,
        src_end: u32,
        active_ink: PaintToken,
    }

    let root_ink = root.ink.resolve(PaintToken::Inherit);
    if root.surface.is_explicit() && root.bounds.width > 0 && root.bounds.extent_v() > 0 {
        emit(FlatCmd {
            op: FlatOp::FillRect,
            slot: FontSlot::MainRegular,
            dir_mask: 0,
            dashed: 0,
            shape_id: 0,
            reserved: 0,
            u: 0,
            v: 0,
            width: root.bounds.width,
            ascent: root.bounds.ascent,
            descent: root.bounds.descent,
            thickness: 0,
            scale: ONE_EM,
            codepoint: 0,
            step_start: 0,
            step_count: 0,
            ink: root.surface,
            src_start: 0,
            src_end: source_len,
        });
    }

    let mut cur = Cursor {
        iter: root.items.iter(),
        frame: root,
        u: 0,
        v: 0,
        src_start: 0,
        src_end: source_len,
        active_ink: root_ink,
    };
    let mut inline_stack: [Option<Cursor<'_>>; 16] = [const { None }; 16];
    let mut inline_len: usize = 0;
    let mut overflow: Vec<Cursor<'_>> = Vec::new();

    loop {
        if let Some(child) = cur.iter.next() {
            let u = add_coord(cur.u, child.du);
            let v = add_coord(cur.v, child.dv);
            let src_start = cur.src_start.saturating_add(child.rel_src_start);
            let active_ink = cur.active_ink;

            match &child.content {
                IrElement::CaretStop { .. } => {}
                IrElement::SubFrame(sub) => {
                    let sub_ink = sub.ink.resolve(active_ink);
                    let sub_end = src_start.saturating_add(child.src_len);
                    if sub.surface.is_explicit()
                        && sub.bounds.width > 0
                        && sub.bounds.extent_v() > 0
                    {
                        emit(FlatCmd {
                            op: FlatOp::FillRect,
                            slot: FontSlot::MainRegular,
                            dir_mask: 0,
                            dashed: 0,
                            shape_id: 0,
                            reserved: 0,
                            u,
                            v,
                            width: sub.bounds.width,
                            ascent: sub.bounds.ascent,
                            descent: sub.bounds.descent,
                            thickness: 0,
                            scale: ONE_EM,
                            codepoint: 0,
                            step_start: 0,
                            step_count: 0,
                            ink: sub.surface,
                            src_start,
                            src_end: sub_end,
                        });
                    }
                    if sub.items.is_empty() {
                        if let Some(border) = sub.border
                            && border.thickness > 0
                            && sub.bounds.width >= 0
                            && sub.bounds.extent_v() >= 0
                            && (sub.bounds.width > 0 || sub.bounds.extent_v() > 0)
                        {
                            emit(FlatCmd {
                                op: FlatOp::StrokeRect,
                                slot: FontSlot::MainRegular,
                                dir_mask: 0,
                                dashed: u8::from(border.dashed),
                                shape_id: 0,
                                reserved: 0,
                                u,
                                v,
                                width: sub.bounds.width,
                                ascent: sub.bounds.ascent,
                                descent: sub.bounds.descent,
                                thickness: border.thickness,
                                scale: ONE_EM,
                                codepoint: 0,
                                step_start: 0,
                                step_count: 0,
                                ink: border.ink.resolve(sub_ink),
                                src_start,
                                src_end: sub_end,
                            });
                        }
                    } else {
                        if inline_len < inline_stack.len() {
                            inline_stack[inline_len] = Some(cur);
                            inline_len += 1;
                        } else {
                            overflow.push(cur);
                        }
                        cur = Cursor {
                            iter: sub.items.iter(),
                            frame: sub,
                            u,
                            v,
                            src_start,
                            src_end: sub_end,
                            active_ink: sub_ink,
                        };
                    }
                }
                IrElement::CharAtom {
                    slot,
                    shape_id,
                    scale,
                    codepoint,
                    ink,
                    bounds,
                    ..
                } => {
                    emit(FlatCmd {
                        op: FlatOp::DrawChar,
                        slot: *slot,
                        dir_mask: 0,
                        dashed: 0,
                        shape_id: *shape_id,
                        reserved: 0,
                        u,
                        v,
                        width: bounds.width,
                        ascent: bounds.ascent,
                        descent: bounds.descent,
                        thickness: 0,
                        scale: *scale,
                        codepoint: *codepoint,
                        step_start: 0,
                        step_count: 0,
                        ink: ink.resolve(active_ink),
                        src_start,
                        src_end: src_start.saturating_add(child.src_len),
                    });
                }
                IrElement::RuleBar {
                    width,
                    thickness,
                    ink,
                } => {
                    if *width > 0 && *thickness > 0 {
                        emit(FlatCmd {
                            op: FlatOp::FillRect,
                            slot: FontSlot::MainRegular,
                            dir_mask: 0,
                            dashed: 0,
                            shape_id: 0,
                            reserved: 0,
                            u,
                            v,
                            width: *width,
                            ascent: *thickness,
                            descent: 0,
                            thickness: *thickness,
                            scale: ONE_EM,
                            codepoint: 0,
                            step_start: 0,
                            step_count: 0,
                            ink: ink.resolve(active_ink),
                            src_start,
                            src_end: src_start.saturating_add(child.src_len),
                        });
                    }
                }
                IrElement::SlantStroke {
                    width,
                    ascent,
                    descent,
                    thickness,
                    dir_mask,
                    ink,
                } => {
                    if *dir_mask != 0 && *thickness > 0 {
                        emit(FlatCmd {
                            op: FlatOp::DrawLine,
                            slot: FontSlot::MainRegular,
                            dir_mask: *dir_mask,
                            dashed: 0,
                            shape_id: 0,
                            reserved: 0,
                            u,
                            v,
                            width: *width,
                            ascent: *ascent,
                            descent: *descent,
                            thickness: *thickness,
                            scale: ONE_EM,
                            codepoint: 0,
                            step_start: 0,
                            step_count: 0,
                            ink: ink.resolve(active_ink),
                            src_start,
                            src_end: src_start.saturating_add(child.src_len),
                        });
                    }
                }
                IrElement::Contour { bounds, steps, ink } => {
                    if !steps.is_empty() {
                        let step_start = steps_out.len() as u32;
                        let step_count = steps.len() as u32;
                        steps_out.reserve(steps.len());
                        for &st in steps.iter() {
                            steps_out.push(translate_step(st, u, v));
                        }
                        emit(FlatCmd {
                            op: FlatOp::FillContour,
                            slot: FontSlot::MainRegular,
                            dir_mask: 0,
                            dashed: 0,
                            shape_id: 0,
                            reserved: 0,
                            u,
                            v,
                            width: bounds.width,
                            ascent: bounds.ascent,
                            descent: bounds.descent,
                            thickness: 0,
                            scale: ONE_EM,
                            codepoint: 0,
                            step_start,
                            step_count,
                            ink: ink.resolve(active_ink),
                            src_start,
                            src_end: src_start.saturating_add(child.src_len),
                        });
                    }
                }
            }
            continue;
        }

        if let Some(border) = cur.frame.border
            && border.thickness > 0
            && cur.frame.bounds.width >= 0
            && cur.frame.bounds.extent_v() >= 0
            && (cur.frame.bounds.width > 0 || cur.frame.bounds.extent_v() > 0)
        {
            emit(FlatCmd {
                op: FlatOp::StrokeRect,
                slot: FontSlot::MainRegular,
                dir_mask: 0,
                dashed: u8::from(border.dashed),
                shape_id: 0,
                reserved: 0,
                u: cur.u,
                v: cur.v,
                width: cur.frame.bounds.width,
                ascent: cur.frame.bounds.ascent,
                descent: cur.frame.bounds.descent,
                thickness: border.thickness,
                scale: ONE_EM,
                codepoint: 0,
                step_start: 0,
                step_count: 0,
                ink: border.ink.resolve(cur.active_ink),
                src_start: cur.src_start,
                src_end: cur.src_end,
            });
        }

        if let Some(prev) = overflow.pop() {
            cur = prev;
        } else if inline_len > 0 {
            inline_len -= 1;
            cur = inline_stack[inline_len].take().unwrap();
        } else {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{BorderSpec, HALF_EM, ThemeSlot};

    fn sample_fraction_snapshot() -> Snapshot {
        // Simulates `\frac{}{x}` (10 bytes: `\frac` 0..5, `{}` 5..7 interior 6, `{x}` 7..10 `x` at 8..9)
        let script_scale = 45_875; // 0.7 em
        let num_frame = Arc::new(Frame {
            role: FrameRole::Row,
            bounds: Bounds::new(0, 0, 0),
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: true,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::CaretStop {
                    width: 0,
                    ascent: 30_000,
                    descent: 8_000,
                },
            }]),
        });
        let den_frame = Arc::new(Frame {
            role: FrameRole::Row,
            bounds: Bounds::new(HALF_EM, 28_000, 2_000),
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: true,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len: 1,
                content: IrElement::CharAtom {
                    slot: FontSlot::MathItalic,
                    shape_id: 120,
                    scale: script_scale,
                    codepoint: u32::from('x'),
                    ink_start: 0,
                    ink_end: HALF_EM,
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(HALF_EM, 28_000, 2_000),
                },
            }]),
        });
        let frac_frame = Arc::new(Frame {
            role: FrameRole::Fraction,
            bounds: Bounds::new(ONE_EM, 50_000, 45_000),
            ink: PaintToken::Semantic(ThemeSlot::TokenRed),
            surface: PaintToken::Semantic(ThemeSlot::TokenYellow),
            border: Some(BorderSpec {
                thickness: 2_621,
                dashed: false,
                ink: PaintToken::Semantic(ThemeSlot::TokenBlue),
            }),
            edit_zone: false,
            items: Arc::from([
                ChildItem {
                    du: ONE_EM / 4,
                    dv: 16_384,
                    rel_src_start: 0,
                    src_len: 10,
                    content: IrElement::RuleBar {
                        width: HALF_EM,
                        thickness: 2_621,
                        ink: PaintToken::Inherit,
                    },
                },
                ChildItem {
                    du: HALF_EM,
                    dv: 32_000,
                    rel_src_start: 6,
                    src_len: 0,
                    content: IrElement::SubFrame(num_frame),
                },
                ChildItem {
                    du: ONE_EM / 4,
                    dv: -30_000,
                    rel_src_start: 8,
                    src_len: 1,
                    content: IrElement::SubFrame(den_frame),
                },
            ]),
        });
        let root = Arc::new(Frame {
            role: FrameRole::Row,
            bounds: frac_frame.bounds,
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: true,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len: 10,
                content: IrElement::SubFrame(frac_frame),
            }]),
        });
        Snapshot::new(root, 10, ONE_EM, Arc::from(&[][..]), TapeDiff::default())
    }

    #[test]
    fn tape_flattens_surface_children_and_border_in_paint_order() {
        let snap = sample_fraction_snapshot();
        let tape = snap.emit_tape();
        let cmds = tape.as_slice();
        // CaretStop is zero-draw: expects Surface FillRect, RuleBar FillRect, 'x' DrawChar, Border StrokeRect.
        assert_eq!(cmds.len(), 4);
        assert_eq!(cmds[0].op, FlatOp::FillRect);
        assert_eq!(cmds[0].ink, PaintToken::Semantic(ThemeSlot::TokenYellow));
        assert_eq!(cmds[1].op, FlatOp::FillRect);
        assert_eq!(cmds[1].ink, PaintToken::Semantic(ThemeSlot::TokenRed));
        assert_eq!(cmds[2].op, FlatOp::DrawChar);
        assert_eq!(cmds[2].codepoint, u32::from('x'));
        assert_eq!(cmds[2].slot, FontSlot::MathItalic);
        assert_eq!(cmds[2].ink, PaintToken::Semantic(ThemeSlot::TokenRed));
        assert_eq!(cmds[2].src_start, 8);
        assert_eq!(cmds[2].src_end, 9);
        assert_eq!(cmds[3].op, FlatOp::StrokeRect);
        assert_eq!(cmds[3].ink, PaintToken::Semantic(ThemeSlot::TokenBlue));
    }

    #[test]
    fn spatial_queries_resolve_empty_placeholder_and_denominator() {
        let snap = sample_fraction_snapshot();
        // Center of empty numerator CaretStop at `(HALF_EM, 32_000 + (30_000 - 8_000)/2)`
        let hit_num = snap.hit_test(HALF_EM, 43_000);
        assert_eq!(hit_num.utf8_offset, 6);
        assert_eq!(hit_num.role, FrameRole::Fraction);

        // Center of denominator 'x' at `(ONE_EM/4 + HALF_EM/2, -30_000 + (28_000 - 2_000)/2)`
        let hit_den = snap.hit_test(HALF_EM, -17_000);
        assert_eq!(hit_den.src_start, 8);
        assert_eq!(hit_den.src_len, 1);
        assert_eq!(hit_den.role, FrameRole::Fraction);

        let caret_num = snap.caret_rect(6, CaretSide::Downstream);
        assert_eq!(caret_num.u, HALF_EM);
        assert_eq!(caret_num.v_base, 32_000);

        let caret_den = snap.caret_rect(8, CaretSide::Downstream);
        assert_eq!(caret_den.u, ONE_EM / 4);
        assert_eq!(caret_den.v_base, -30_000);
        assert_eq!(caret_den.scale, 45_875);

        let sel = snap.selection_rects(8..9);
        assert_eq!(sel.len(), 1);
        assert_eq!(sel[0].u, ONE_EM / 4);
        assert_eq!(sel[0].width, HALF_EM);
    }
}
