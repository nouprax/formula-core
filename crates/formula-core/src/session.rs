//! Incremental editing [`Session`], [`StepStats`] instrumentation, and one-shot
//! Composition IR compilation entry points.

use std::sync::Arc;

use crate::compose::{ComposeCache, compose_root};
use crate::cst::{CstNode, Edit, parse_cst, reparse_cst};
use crate::font::MathFont;
use crate::ir::Frame;
use crate::semantic::{MathLevel, SemanticCache, SemanticNode, lower_cst};
use crate::tape::{FlatCmd, Snapshot, TapeDiff};

#[cfg(feature = "bundled-font")]
type OwnedDefaultFont = crate::opentype::OpenTypeMathFont<'static>;
#[cfg(not(feature = "bundled-font"))]
type OwnedDefaultFont = crate::font::StubFont;

#[inline]
fn make_default_font() -> OwnedDefaultFont {
    #[cfg(feature = "bundled-font")]
    {
        crate::bundled_font()
    }
    #[cfg(not(feature = "bundled-font"))]
    {
        crate::font::StubFont::default()
    }
}

/// Root formula math style mode (`Disp` for block `$$...$$`, `Inline` for `$...$`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MathMode {
    #[default]
    Disp = 0,
    Inline = 1,
}

impl MathMode {
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::Disp,
            1 => Self::Inline,
            _ => return None,
        })
    }

    #[inline]
    pub const fn to_level(self) -> MathLevel {
        match self {
            Self::Disp => MathLevel::Disp,
            Self::Inline => MathLevel::Inline,
        }
    }
}

/// Configuration options for an incremental [`Session`].
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SessionOpts {
    pub mode: MathMode,
    pub cache_limit: usize,
}

impl Default for SessionOpts {
    fn default() -> Self {
        Self {
            mode: MathMode::Disp,
            cache_limit: 16_384,
        }
    }
}

/// Mandatory per-step incremental instrumentation counters.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StepStats {
    pub cst_rebuilt: u32,
    pub cst_reused: u32,
    pub ir_rebuilt: u32,
    pub ir_reused: u32,
    pub frame_hits: u32,
    pub frame_misses: u32,
    pub cells_computed: u32,
    pub cells_reused: u32,
}

/// Stateful incremental TeX composition session preserving CST, Semantic IR,
/// `Frame`, and Tier-1 `TableCell` caches across keystrokes.
#[derive(Debug)]
pub struct Session {
    opts: SessionOpts,
    font: OwnedDefaultFont,
    src: String,
    cst_root: Arc<CstNode>,
    sem_root: Arc<SemanticNode>,
    snap: Snapshot,
    prev_cmds: Vec<FlatCmd>,
    stats: StepStats,
    sem_cache: SemanticCache,
    comp_cache: ComposeCache,
}

impl Default for Session {
    fn default() -> Self {
        Self::new(SessionOpts::default())
    }
}

impl Session {
    /// Creates an empty incremental session with bundled `NewCMMath` metrics.
    pub fn new(opts: SessionOpts) -> Self {
        Self::with_text("", opts)
    }

    /// Creates an incremental session initialized with `initial_src`.
    pub fn with_text(initial_src: &str, opts: SessionOpts) -> Self {
        let mut sem_cache = SemanticCache::new();
        let mut comp_cache = ComposeCache::with_trusted_font();
        let font = make_default_font();
        let (cst_root, cst_counts) = parse_cst(initial_src);
        let (sem_root, issues, sem_counts) = lower_cst(&cst_root, &mut sem_cache);
        let (root_frame, root_scale, comp_counts) =
            compose_root(&sem_root, &font, opts.mode.to_level(), &mut comp_cache);

        let initial_snap = Snapshot::new(
            root_frame,
            initial_src.len() as u32,
            root_scale,
            issues.into(),
            TapeDiff::default(),
        );
        let prev_cmds = initial_snap.emit_tape().as_slice().to_vec();
        let diff = TapeDiff::between(&[], &prev_cmds);
        let snap = Snapshot::new(
            Arc::clone(initial_snap.root_frame()),
            initial_src.len() as u32,
            root_scale,
            initial_snap.issues().into(),
            diff,
        );

        let stats = StepStats {
            cst_rebuilt: cst_counts.cst_rebuilt,
            cst_reused: cst_counts.cst_reused,
            ir_rebuilt: sem_counts.ir_rebuilt,
            ir_reused: sem_counts.ir_reused,
            frame_hits: comp_counts.frame_hits,
            frame_misses: comp_counts.frame_misses,
            cells_computed: comp_counts.cells_computed,
            cells_reused: comp_counts.cells_reused,
        };

        Self {
            opts,
            font,
            src: initial_src.to_owned(),
            cst_root,
            sem_root,
            snap,
            prev_cmds,
            stats,
            sem_cache,
            comp_cache,
        }
    }

    /// Reference to the [`MathFont`] owned by this session.
    #[inline]
    pub fn font(&self) -> &dyn MathFont {
        &self.font
    }

    /// Current UTF-8 TeX source buffer.
    #[inline]
    pub fn source(&self) -> &str {
        &self.src
    }

    /// Current position-independent [`CstNode`] root.
    #[inline]
    pub fn cst_root(&self) -> &Arc<CstNode> {
        &self.cst_root
    }

    /// Current Stage-2 [`SemanticNode`] root.
    #[inline]
    pub fn semantic_root(&self) -> &Arc<SemanticNode> {
        &self.sem_root
    }

    /// Current laid-out [`Snapshot`] (`emit_tape`, `hit_test`, `caret_rect`, `selection_rects`).
    #[inline]
    pub fn snapshot(&self) -> &Snapshot {
        &self.snap
    }

    /// Current root [`Frame`].
    #[inline]
    pub fn root_frame(&self) -> &Arc<Frame> {
        self.snap.root_frame()
    }

    /// Instrumentation counters from the most recent compile or [`Session::edit`] step.
    #[inline]
    pub fn last_stats(&self) -> StepStats {
        self.stats
    }

    /// Replaces the entire source buffer while retaining Stage-2 and Stage-3 caches.
    pub fn set_source(&mut self, next_src: &str) -> &Snapshot {
        let full_del = 0..self.src.len();
        self.edit(Edit {
            delete: full_del,
            insert: next_src,
        })
    }

    /// Strictly validates `edit.delete` bounds and UTF-8 character boundaries before applying [`Session::edit`].
    pub fn checked_edit(&mut self, edit: Edit<'_>) -> Result<&Snapshot, &'static str> {
        if edit.delete.start > edit.delete.end || edit.delete.end > self.src.len() {
            return Err("edit byte span is out of bounds");
        }
        if !self.src.is_char_boundary(edit.delete.start)
            || !self.src.is_char_boundary(edit.delete.end)
        {
            return Err("edit byte span splits a UTF-8 codepoint");
        }
        Ok(self.edit(edit))
    }

    /// Applies a single incremental UTF-8 [`Edit`] (`delete` byte span + `insert` text),
    /// updating CST, Semantic IR, and `Frame` layout in sub-millisecond time.
    pub fn edit(&mut self, edit: Edit<'_>) -> &Snapshot {
        let mut del_start = edit.delete.start.min(self.src.len());
        while del_start > 0 && !self.src.is_char_boundary(del_start) {
            del_start -= 1;
        }
        let mut del_end = edit.delete.end.clamp(del_start, self.src.len());
        while del_end < self.src.len() && !self.src.is_char_boundary(del_end) {
            del_end += 1;
        }
        let clamped_edit = Edit {
            delete: del_start..del_end,
            insert: edit.insert,
        };

        let mut next_src = String::with_capacity(
            self.src.len() - (del_end - del_start) + clamped_edit.insert.len(),
        );
        next_src.push_str(&self.src[..del_start]);
        next_src.push_str(clamped_edit.insert);
        next_src.push_str(&self.src[del_end..]);

        self.sem_cache.trim_to(self.opts.cache_limit);
        self.comp_cache.trim_to(self.opts.cache_limit);

        let (next_cst, cst_counts) =
            reparse_cst(&self.cst_root, &self.src, &next_src, &clamped_edit);
        let (next_sem, issues, sem_counts) = lower_cst(&next_cst, &mut self.sem_cache);
        let (root_frame, root_scale, comp_counts) = compose_root(
            &next_sem,
            &self.font,
            self.opts.mode.to_level(),
            &mut self.comp_cache,
        );

        let temp_snap = Snapshot::new(
            root_frame,
            next_src.len() as u32,
            root_scale,
            issues.into(),
            TapeDiff::default(),
        );
        let next_cmds = temp_snap.emit_tape().as_slice().to_vec();
        let diff = TapeDiff::between(&self.prev_cmds, &next_cmds);

        self.src = next_src;
        self.cst_root = next_cst;
        self.sem_root = next_sem;
        self.prev_cmds = next_cmds;
        self.snap = Snapshot::new(
            Arc::clone(temp_snap.root_frame()),
            self.src.len() as u32,
            root_scale,
            temp_snap.issues().into(),
            diff,
        );
        self.stats = StepStats {
            cst_rebuilt: cst_counts.cst_rebuilt,
            cst_reused: cst_counts.cst_reused,
            ir_rebuilt: sem_counts.ir_rebuilt,
            ir_reused: sem_counts.ir_reused,
            frame_hits: comp_counts.frame_hits,
            frame_misses: comp_counts.frame_misses,
            cells_computed: comp_counts.cells_computed,
            cells_reused: comp_counts.cells_reused,
        };

        &self.snap
    }

    /// Applies a sequence of [`Edit`]s in order, returning the final [`Snapshot`].
    pub fn edit_batch(&mut self, edits: &[Edit<'_>]) -> &Snapshot {
        for e in edits {
            self.edit(e.clone());
        }
        &self.snap
    }
}

/// One-shot cold compilation of `src` into a Composition IR [`Snapshot`]
/// (zero prior session state — serves as the exactness oracle for differential tests).
pub fn compile_math(src: &str, mode: MathMode) -> Snapshot {
    let font = make_default_font();
    compile_with_font_inner(src, mode, &font, true)
}

/// One-shot cold compilation of `src` using a caller-supplied [`MathFont`].
pub fn compile_with_font(src: &str, mode: MathMode, font: &dyn MathFont) -> Snapshot {
    compile_with_font_inner(src, mode, font, false)
}

fn compile_with_font_inner(
    src: &str,
    mode: MathMode,
    font: &dyn MathFont,
    trusted_font: bool,
) -> Snapshot {
    let mut sem_cache = SemanticCache::new();
    let mut comp_cache = if trusted_font {
        ComposeCache::with_trusted_font()
    } else {
        ComposeCache::new()
    };
    let (cst_root, _) = parse_cst(src);
    let (sem_root, issues, _) = lower_cst(&cst_root, &mut sem_cache);
    let (root_frame, root_scale, _) =
        compose_root(&sem_root, font, mode.to_level(), &mut comp_cache);
    let temp = Snapshot::new(
        root_frame,
        src.len() as u32,
        root_scale,
        issues.into(),
        TapeDiff::default(),
    );
    let cmds = temp.emit_tape();
    let diff = TapeDiff::between(&[], cmds.as_slice());
    Snapshot::new(
        Arc::clone(temp.root_frame()),
        src.len() as u32,
        root_scale,
        temp.issues().into(),
        diff,
    )
}
