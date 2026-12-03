//! Stage 3: Memoized fixed-point [`Frame`] composer, TeX Appendix G layout,
//! seam-only horizontal sequence assembler, and two-tier `amsmath` grid decoupler
//! (**INV-4**, **INV-5**, **INV-6**).

mod metrics;
mod rules;

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

use crate::font::{GlyphMetrics, MathFont};
use crate::ir::{EmUnit, Frame, PaintToken};
use crate::semantic::{MathLevel, SemAtomClass, SemanticNode};

pub use rules::compose_root;
pub(crate) use rules::{
    LabelRefs, LineElem, LinePiece, TableOverrides, compose_line_elems, compose_node_snapshot,
    compose_shove_left_fix, compose_table_cells, compose_table_sides_at_extent,
    compose_table_sides_width, compose_table_with_overrides, compose_tag_snapshot, font_axis_em,
    scale_snapshot,
};

/// Fast deterministic multiplicative hasher avoiding OS `RandomState` entropy and SipHash overhead.
#[derive(Default)]
pub(crate) struct FxHasher(u64);

impl FxHasher {
    const K: u64 = 0x517c_c1b7_2722_0a95;

    #[inline]
    fn mix(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(Self::K);
    }
}

impl Hasher for FxHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
    #[inline]
    fn write(&mut self, mut bytes: &[u8]) {
        while bytes.len() >= 8 {
            let w = u64::from_ne_bytes(bytes[..8].try_into().unwrap());
            self.mix(w);
            bytes = &bytes[8..];
        }
        if bytes.len() >= 4 {
            let w = u64::from(u32::from_ne_bytes(bytes[..4].try_into().unwrap()));
            self.mix(w);
            bytes = &bytes[4..];
        }
        for &b in bytes {
            self.mix(u64::from(b));
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.mix(u64::from(i));
    }
    #[inline]
    fn write_u16(&mut self, i: u16) {
        self.mix(u64::from(i));
    }
    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.mix(u64::from(i));
    }
    #[inline]
    fn write_i32(&mut self, i: i32) {
        self.mix(i as u32 as u64);
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.mix(i);
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.mix(i as u64);
    }
    #[inline]
    fn write_u128(&mut self, i: u128) {
        self.mix(i as u64);
        self.mix((i >> 64) as u64);
    }
}

pub(crate) type FxHashMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>;

/// Stage-3 instrumentation counters (**INV-5** & **INV-6**).
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ComposeStepCounts {
    pub frame_hits: u32,
    pub frame_misses: u32,
    pub cells_computed: u32,
    pub cells_reused: u32,
}

/// Orthogonal Stage-3 memoization slot (**INV-5**):
/// `(IrHash128, MathLevel, CrampedBit, ScaleFactor, PaintToken)`.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MemoSlot {
    pub ir_hash128: u128,
    pub level: MathLevel,
    pub cramped: bool,
    pub scale: EmUnit,
    pub ink: PaintToken,
}

/// Laid-out [`Frame`] paired with TeX Appendix G boundary metadata (**INV-4** & **INV-6**).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposedBox {
    pub frame: Arc<Frame>,
    pub first_class: SemAtomClass,
    pub last_class: SemAtomClass,
    pub italic_corr: EmUnit,
    pub accent_attach: EmUnit,
    pub is_one_char: bool,
    pub slant_in_advance: bool,
}

/// Persistent Stage-3 `Frame` and Tier-1 `TableCell` memoization tables.
type TableCellBucket = Vec<(Arc<SemanticNode>, Arc<Frame>)>;

#[derive(Clone, Debug, Default)]
pub struct ComposeCache {
    pub(crate) trusted_font: bool,
    pub(crate) oneshot: bool,
    pub(crate) font_hash128: Option<u128>,
    pub(crate) char_probes: FxHashMap<char, u128>,
    pub(crate) glyph_by_char: FxHashMap<(char, u8), Option<GlyphMetrics>>,
    pub(crate) glyph_by_id: FxHashMap<u16, (f32, f32)>,
    pub(crate) frames: FxHashMap<MemoSlot, Vec<(Arc<SemanticNode>, ComposedBox)>>,
    pub(crate) table_cells: FxHashMap<(MemoSlot, bool), TableCellBucket>,
}

impl ComposeCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn with_trusted_font() -> Self {
        Self {
            trusted_font: true,
            ..Self::default()
        }
    }

    pub(crate) fn oneshot() -> Self {
        Self {
            trusted_font: true,
            oneshot: true,
            ..Self::default()
        }
    }

    #[inline]
    pub(crate) fn lookup_glyph(
        &mut self,
        font: &dyn MathFont,
        ch: char,
        script_level: u8,
    ) -> Option<GlyphMetrics> {
        if let Some(&cached) = self.glyph_by_char.get(&(ch, script_level)) {
            return cached;
        }
        let res = match script_level {
            0 => font.glyph(ch),
            1 => font.script_glyph(ch, 1),
            _ => font.script_glyph(ch, 2),
        };
        if let Some(m) = res {
            self.glyph_by_id
                .insert(m.glyph_id, (m.ink_bottom, m.ink_top));
        }
        self.glyph_by_char.insert((ch, script_level), res);
        res
    }

    #[inline]
    pub(crate) fn record_glyph_ink(&mut self, m: GlyphMetrics) {
        self.glyph_by_id
            .insert(m.glyph_id, (m.ink_bottom, m.ink_top));
    }

    pub fn trim_to(&mut self, limit: usize) {
        if self.frames.len() > limit {
            self.frames.clear();
            self.char_probes.clear();
        }
        if self.table_cells.len() > limit {
            self.table_cells.clear();
        }
    }

    pub(crate) fn clear_all(&mut self) {
        self.frames.clear();
        self.table_cells.clear();
        self.char_probes.clear();
        self.glyph_by_char.clear();
        self.glyph_by_id.clear();
    }

    pub(crate) fn probe_frame(
        &self,
        key: &MemoSlot,
        node: &Arc<SemanticNode>,
    ) -> Option<ComposedBox> {
        let bucket = self.frames.get(key)?;
        bucket
            .iter()
            .find(|(cached, _)| Arc::ptr_eq(cached, node) || cached.as_ref() == node.as_ref())
            .map(|(_, val)| val.clone())
    }

    pub(crate) fn insert_frame(
        &mut self,
        key: MemoSlot,
        node: Arc<SemanticNode>,
        val: ComposedBox,
    ) {
        let bucket = self.frames.entry(key).or_default();
        if let Some(existing) = bucket
            .iter_mut()
            .find(|(cached, _)| Arc::ptr_eq(cached, &node) || cached.as_ref() == node.as_ref())
        {
            existing.0 = node;
            existing.1 = val;
        } else {
            if bucket.len() >= 4 {
                bucket.remove(0);
            }
            bucket.push((node, val));
        }
    }

    pub(crate) fn probe_cell(
        &self,
        key: &(MemoSlot, bool),
        node: &Arc<SemanticNode>,
    ) -> Option<Arc<Frame>> {
        let bucket = self.table_cells.get(key)?;
        bucket
            .iter()
            .find(|(cached, _)| Arc::ptr_eq(cached, node) || cached.as_ref() == node.as_ref())
            .map(|(_, frame)| Arc::clone(frame))
    }

    pub(crate) fn insert_cell(
        &mut self,
        key: (MemoSlot, bool),
        node: Arc<SemanticNode>,
        frame: Arc<Frame>,
    ) {
        let bucket = self.table_cells.entry(key).or_default();
        if let Some(existing) = bucket
            .iter_mut()
            .find(|(cached, _)| Arc::ptr_eq(cached, &node) || cached.as_ref() == node.as_ref())
        {
            existing.0 = node;
            existing.1 = frame;
        } else {
            if bucket.len() >= 4 {
                bucket.remove(0);
            }
            bucket.push((node, frame));
        }
    }
}

// Keep MathFont & SemanticNode referenced for module doc links.
const _: Option<(&dyn MathFont, &SemanticNode)> = None;
