//! Flat `#[repr(C)]` FFI command tape and built-in interactive spatial queries
//! (`hit_test`, `caret_rect`, `selection_rects`) over [`Frame`] snapshots.

use std::ops::Range;
use std::sync::Arc;

use crate::ir::{
    Bounds, EmUnit, FontSlot, Frame, FrameRole, IrElement, ONE_EM, PaintToken, em_add, em_clamp,
    em_mul, em_ratio, em_sub,
};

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
    /// Positioned character/piece at baseline origin `(u, v)` in `slot` at `scale`.
    DrawChar = 2,
    /// Diagonal stroke(s) across `[u, u + width] × [v - descent, v + ascent]` per `dir_mask`.
    DrawLine = 3,
}

impl FlatOp {
    /// Converts a raw `u8` discriminant back to [`FlatOp`].
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::FillRect,
            1 => Self::StrokeRect,
            2 => Self::DrawChar,
            3 => Self::DrawLine,
            _ => return None,
        })
    }
}

/// Contiguous `#[repr(C)]` pod command in a [`RenderTape`].
///
/// Hosts (Swift, Kotlin, C/C++, WASM) iterate `&[FlatCmd]` linearly in painting
/// order with zero pointer-chasing across FFI.
///
/// Coordinate convention (`u` right, `v` up):
/// - `DrawChar`: baseline origin at `(u, v)`, box `[u, u + width] × [v - descent, v + ascent]`.
/// - `FillRect`: filled box `[u, u + width] × [v - descent, v + ascent]`.
/// - `StrokeRect`: border around `[u, u + width] × [v - descent, v + ascent]` with `thickness`.
/// - `DrawLine`: diagonal(s) across `[u, u + width] × [v - descent, v + ascent]` per `dir_mask`.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FlatCmd {
    pub op: FlatOp,
    pub slot: FontSlot,
    pub dir_mask: u8,
    pub dashed: u8,
    pub u: EmUnit,
    pub v: EmUnit,
    pub width: EmUnit,
    pub ascent: EmUnit,
    pub descent: EmUnit,
    pub thickness: EmUnit,
    pub scale: EmUnit,
    pub codepoint: u32,
    pub ink: PaintToken,
    pub src_start: u32,
    pub src_end: u32,
}

/// Contiguous, reusable flat command buffer flattened from a [`Snapshot`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RenderTape {
    pub bounds: Bounds,
    cmds: Vec<FlatCmd>,
}

impl RenderTape {
    /// Creates an empty tape with pre-allocated command reserve.
    pub fn reserved(cap: usize) -> Self {
        Self {
            bounds: Bounds::ZERO,
            cmds: Vec::with_capacity(cap),
        }
    }

    /// Resets the tape without releasing heap allocation for reuse.
    #[inline]
    pub fn clear(&mut self) {
        self.bounds = Bounds::ZERO;
        self.cmds.clear();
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

    /// Number of commands in the tape.
    #[inline]
    pub fn count(&self) -> usize {
        self.cmds.len()
    }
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    root_frame: Arc<Frame>,
    source_len: u32,
    root_scale: EmUnit,
    issues: Arc<[ParseIssue]>,
    diff: TapeDiff,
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
        Self {
            root_frame,
            source_len,
            root_scale: if root_scale > 0 { root_scale } else { ONE_EM },
            issues,
            diff,
        }
    }

    #[inline]
    pub fn root_frame(&self) -> &Arc<Frame> {
        &self.root_frame
    }

    #[inline]
    pub fn bounds(&self) -> Bounds {
        self.root_frame.bounds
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
    pub fn diff(&self) -> TapeDiff {
        self.diff
    }

    /// Emits a fresh [`RenderTape`] in painting order.
    pub fn emit_tape(&self) -> RenderTape {
        let mut tape = RenderTape::reserved(self.root_frame.items.len().max(8));
        self.emit_tape_into(&mut tape);
        tape
    }

    /// Flattens `root_frame` into `out`, reusing `out`'s existing buffer capacity.
    pub fn emit_tape_into(&self, out: &mut RenderTape) {
        out.clear();
        out.bounds = self.root_frame.bounds;

        enum Task<'a> {
            Enter {
                frame: &'a Frame,
                u: EmUnit,
                v: EmUnit,
                src_start: u32,
                src_len: u32,
                inherited_ink: PaintToken,
            },
            EmitBorder(FlatCmd),
        }

        let mut stack: Vec<Task<'_>> = Vec::with_capacity(32);
        stack.push(Task::Enter {
            frame: &self.root_frame,
            u: 0,
            v: 0,
            src_start: 0,
            src_len: self.source_len,
            inherited_ink: PaintToken::Inherit,
        });

        while let Some(task) = stack.pop() {
            match task {
                Task::EmitBorder(cmd) => out.cmds.push(cmd),
                Task::Enter {
                    frame,
                    u,
                    v,
                    src_start,
                    src_len,
                    inherited_ink,
                } => {
                    let active_ink = frame.ink.resolve(inherited_ink);
                    let src_end = src_start.saturating_add(src_len);

                    // 1. Background surface behind child items.
                    if frame.surface.is_explicit()
                        && (frame.bounds.width > 0 || frame.bounds.extent_v() > 0)
                    {
                        out.cmds.push(FlatCmd {
                            op: FlatOp::FillRect,
                            slot: FontSlot::MainRegular,
                            dir_mask: 0,
                            dashed: 0,
                            u,
                            v,
                            width: frame.bounds.width,
                            ascent: frame.bounds.ascent,
                            descent: frame.bounds.descent,
                            thickness: 0,
                            scale: ONE_EM,
                            codepoint: 0,
                            ink: frame.surface,
                            src_start,
                            src_end,
                        });
                    }

                    // 2. Border stroke painted after child items (pushed first onto LIFO stack).
                    if let Some(border) = frame.border
                        && border.thickness > 0
                    {
                        stack.push(Task::EmitBorder(FlatCmd {
                            op: FlatOp::StrokeRect,
                            slot: FontSlot::MainRegular,
                            dir_mask: 0,
                            dashed: u8::from(border.dashed),
                            u,
                            v,
                            width: frame.bounds.width,
                            ascent: frame.bounds.ascent,
                            descent: frame.bounds.descent,
                            thickness: border.thickness,
                            scale: ONE_EM,
                            codepoint: 0,
                            ink: border.ink.resolve(active_ink),
                            src_start,
                            src_end,
                        }));
                    }

                    // 3. Children in painting order: push onto LIFO stack in reverse,
                    //    or emit leaf items inline when there are no pending subframes ahead.
                    //    Using an explicit index cursor on the stack preserves exact order
                    //    for arbitrary mixes of leaves and subframes.
                    let items = &frame.items;
                    if items.is_empty() {
                        continue;
                    }
                    // Fast path when frame has no SubFrames at all.
                    if !items
                        .iter()
                        .any(|c| matches!(c.content, IrElement::SubFrame(_)))
                    {
                        for child in items.iter() {
                            emit_leaf_item(&mut out.cmds, child, u, v, src_start, active_ink);
                        }
                        continue;
                    }
                    // General path: split into runs/tasks pushed in reverse so painting order is exact.
                    for child in items.iter().rev() {
                        let cu = em_add(u, child.du);
                        let cv = em_add(v, child.dv);
                        let cs = src_start.saturating_add(child.rel_src_start);
                        match &child.content {
                            IrElement::SubFrame(sub) => {
                                stack.push(Task::Enter {
                                    frame: sub,
                                    u: cu,
                                    v: cv,
                                    src_start: cs,
                                    src_len: child.src_len,
                                    inherited_ink: active_ink,
                                });
                            }
                            _ => {
                                if let Some(cmd) =
                                    leaf_to_cmd(child, cu, cv, cs, child.src_len, active_ink)
                                {
                                    stack.push(Task::EmitBorder(cmd));
                                }
                            }
                        }
                    }
                }
            }
        }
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
                    IrElement::RuleBar { .. } | IrElement::SlantStroke { .. } => {
                        (Bounds::ZERO, false)
                    }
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
                    IrElement::RuleBar { .. } | IrElement::SlantStroke { .. } => {}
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
fn emit_leaf_item(
    out: &mut Vec<FlatCmd>,
    child: &crate::ir::ChildItem,
    parent_u: EmUnit,
    parent_v: EmUnit,
    parent_src_start: u32,
    active_ink: PaintToken,
) {
    let cu = em_add(parent_u, child.du);
    let cv = em_add(parent_v, child.dv);
    let cs = parent_src_start.saturating_add(child.rel_src_start);
    if let Some(cmd) = leaf_to_cmd(child, cu, cv, cs, child.src_len, active_ink) {
        out.push(cmd);
    }
}

#[inline]
fn leaf_to_cmd(
    child: &crate::ir::ChildItem,
    u: EmUnit,
    v: EmUnit,
    src_start: u32,
    src_len: u32,
    active_ink: PaintToken,
) -> Option<FlatCmd> {
    let src_end = src_start.saturating_add(src_len);
    match &child.content {
        IrElement::SubFrame(_) | IrElement::CaretStop { .. } => None,
        IrElement::CharAtom {
            slot,
            scale,
            codepoint,
            ink,
            bounds,
        } => Some(FlatCmd {
            op: FlatOp::DrawChar,
            slot: *slot,
            dir_mask: 0,
            dashed: 0,
            u,
            v,
            width: bounds.width,
            ascent: bounds.ascent,
            descent: bounds.descent,
            thickness: 0,
            scale: *scale,
            codepoint: *codepoint,
            ink: ink.resolve(active_ink),
            src_start,
            src_end,
        }),
        IrElement::RuleBar {
            width,
            thickness,
            ink,
        } => (*width > 0 && *thickness > 0).then_some(FlatCmd {
            op: FlatOp::FillRect,
            slot: FontSlot::MainRegular,
            dir_mask: 0,
            dashed: 0,
            u,
            v,
            width: *width,
            ascent: *thickness,
            descent: 0,
            thickness: *thickness,
            scale: ONE_EM,
            codepoint: 0,
            ink: ink.resolve(active_ink),
            src_start,
            src_end,
        }),
        IrElement::SlantStroke {
            width,
            ascent,
            descent,
            thickness,
            dir_mask,
            ink,
        } => (*dir_mask != 0 && *thickness > 0).then_some(FlatCmd {
            op: FlatOp::DrawLine,
            slot: FontSlot::MainRegular,
            dir_mask: *dir_mask,
            dashed: 0,
            u,
            v,
            width: *width,
            ascent: *ascent,
            descent: *descent,
            thickness: *thickness,
            scale: ONE_EM,
            codepoint: 0,
            ink: ink.resolve(active_ink),
            src_start,
            src_end,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{BorderSpec, ChildItem, HALF_EM, ThemeSlot};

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
                    scale: script_scale,
                    codepoint: u32::from('x'),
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
