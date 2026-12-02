//! Stage 3: Memoized fixed-point [`Frame`] composer, TeX Appendix G layout,
//! seam-only horizontal sequence assembler, and two-tier `amsmath` grid decoupler
//! (**INV-4**, **INV-5**, **INV-6**).

mod metrics;
mod rules;

use std::collections::HashMap;
use std::sync::Arc;

use crate::font::MathFont;
use crate::ir::{EmUnit, Frame, PaintToken};
use crate::semantic::{MathLevel, SemAtomClass, SemanticNode};

pub use rules::compose_root;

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
#[derive(Clone, Debug, Default)]
pub struct ComposeCache {
    pub(crate) font_hash128: Option<u128>,
    pub(crate) char_probes: HashMap<char, u128>,
    pub(crate) frames: HashMap<MemoSlot, ComposedBox>,
    pub(crate) table_cells: HashMap<(MemoSlot, bool), Arc<Frame>>,
}

impl ComposeCache {
    pub fn new() -> Self {
        Self::default()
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
    }
}

// Keep MathFont & SemanticNode referenced for module doc links.
const _: Option<(&dyn MathFont, &SemanticNode)> = None;
