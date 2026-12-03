//! Line breaking on Composition IR (`Frame` / `Snapshot`), following The TeXbook.
//!
//! * In-line formulas (chapter 14, `tex.web §761`) break at the top level *after*
//!   a relation (`\relpenalty` = 500) or a binary operator (`\binoppenalty` = 700),
//!   unless followed by another relation or an explicit penalty. [`segments_for`]
//!   cuts a formula at those points so a host text engine can wrap inline math.
//! * Displayed formulas (chapter 19) break *before* a relation or binary operator,
//!   aligning continued relations under the first relation and indenting binary
//!   operators a `\qquad` further, using TeX's ragged-right paragraph DP.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::compose::{
    ComposeCache, LabelRefs, LineElem, LinePiece, compose_line_elems, compose_node_snapshot,
    scale_snapshot,
};
use crate::font::MathFont;
use crate::ir::{
    Bounds, ChildItem, EmUnit, Frame, FrameRole, IrElement, PaintToken, em_add, em_from_f32,
    em_sub, em_to_f32,
};
use crate::render::Style;
use crate::semantic::{
    ColPlacement, DimUnit, MathLevel, SemAtomClass, SemanticItem, SemanticKind, SemanticNode,
};
use crate::tape::{Snapshot, TapeDiff};

/// TeX's infinite penalty: never break here.
pub const NO_BREAK: i32 = 10000;
/// TeX's minus-infinite penalty: always break here.
pub const FORCE_BREAK: i32 = -10000;

/// TeX's `\relpenalty` and `\binoppenalty` (plain TeX values).
pub const REL_PENALTY: i32 = 500;
pub const BINOP_PENALTY: i32 = 700;
/// Plain TeX's `\hyphenpenalty`: breaking at a discretionary such as `\*`.
pub const HYPHEN_PENALTY: i32 = 50;

const DOUBLE_HYPHEN_DEMERITS: f64 = 10000.0;
const FINAL_HYPHEN_DEMERITS: f64 = 5000.0;
const LINE_PENALTY: f32 = 10.0;
const RAGGED_STRETCH: f32 = 2.0;
const QQUAD: f32 = 2.0;
const NEST_PENALTY: i32 = 500;
const BASELINE_SKIP: f32 = 1.2;
const LINE_SKIP: f32 = 0.1;
const JOT: f32 = 0.3;

/// What to do with a displayed formula wider than the available width
/// (MathJax 4's `displayOverflow`; scrolling is the host's [`Overflow::Overflow`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Overflow {
    /// Break it into lines (TeXbook chapter 19).
    #[default]
    Linebreak,
    /// Scale it down to fit.
    Scale,
    /// Leave it as it is.
    Overflow,
}

/// A piece of an in-line formula between two allowed breaks.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub snapshot: Snapshot,
    /// The penalty for breaking the line after this segment (`-10000` for a forced break,
    /// `10000` when no break is allowed).
    pub penalty: i32,
    /// Discardable inter-segment glue in `em`: kept on the same line, dropped at a break.
    pub glue_after: f32,
    /// Discretionary pre-break snapshot drawn at the end of a broken line (`\*` -> `\times`).
    pub pre_break: Option<Snapshot>,
}

#[inline]
pub(crate) fn style_to_level(style: Style) -> MathLevel {
    match style {
        Style::Display => MathLevel::Disp,
        Style::Text => MathLevel::Inline,
        Style::Script => MathLevel::Script,
        Style::ScriptScript => MathLevel::SubScript,
    }
}

fn top_level_items(node: &Arc<SemanticNode>) -> Cow<'_, [SemanticItem]> {
    match &node.kind {
        SemanticKind::Row { items, .. } => Cow::Borrowed(items),
        _ => Cow::Owned(vec![SemanticItem {
            rel_src_start: 0,
            src_len: node.src_len,
            node: Arc::clone(node),
        }]),
    }
}

fn has_forced_break(items: &[SemanticItem], init_level: MathLevel) -> bool {
    let mut level = init_level;
    for item in items {
        match &item.node.kind {
            SemanticKind::StyleChange { style: Some(s), .. } => level = *s,
            SemanticKind::LineBreak => return true,
            SemanticKind::Penalty(p) if *p <= FORCE_BREAK => return true,
            SemanticKind::MathChoice { choices } => {
                let idx = match level {
                    MathLevel::Disp => 0,
                    MathLevel::Inline => 1,
                    MathLevel::Script => 2,
                    MathLevel::SubScript => 3,
                };
                let branch = top_level_items(&choices[idx].node);
                if has_forced_break(&branch, level) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn join_pieces_frame(pieces: &[LinePiece], start_u: EmUnit) -> (Arc<Frame>, u32) {
    let mut cur_u = start_u;
    let mut max_asc: EmUnit = 0;
    let mut max_desc: EmUnit = 0;
    let mut max_src_end: u32 = 0;
    let mut children = Vec::with_capacity(pieces.len());

    for (i, p) in pieces.iter().enumerate() {
        if i > 0 {
            cur_u = em_add(cur_u, p.space_before);
        }
        let fb = p.frame.bounds;
        max_asc = max_asc.max(fb.ascent);
        max_desc = max_desc.max(fb.descent);
        max_src_end = max_src_end.max(p.rel_src_start.saturating_add(p.src_len));
        if !p.discardable {
            children.push(ChildItem {
                du: cur_u,
                dv: 0,
                rel_src_start: p.rel_src_start,
                src_len: p.src_len,
                content: IrElement::SubFrame(Arc::clone(&p.frame)),
            });
        }
        cur_u = em_add(cur_u, fb.width);
    }

    let bounds = Bounds::new(cur_u.max(0), max_asc, max_desc);
    (
        Arc::new(Frame {
            role: FrameRole::Row,
            bounds,
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: true,
            items: children.into(),
        }),
        max_src_end,
    )
}

struct RawSegment {
    frame: Arc<Frame>,
    src_len: u32,
    penalty: i32,
    glue_after: f32,
    pre_break: Option<Arc<Frame>>,
}

fn segments_of(elems: Vec<LineElem>, open: bool) -> Vec<RawSegment> {
    let mut pieces: Vec<(LinePiece, Option<i32>, Option<Arc<Frame>>)> = Vec::new();
    let mut iter = elems.into_iter().peekable();
    while let Some(elem) = iter.next() {
        match elem {
            LineElem::Penalty(p) => {
                if let Some(last) = pieces.last_mut() {
                    last.1 = Some(last.1.map_or(p, |q| q.min(p)));
                }
            }
            LineElem::Discretionary(pre) => {
                if let Some(last) = pieces.last_mut() {
                    last.1 = Some(last.1.map_or(HYPHEN_PENALTY, |q| q.min(HYPHEN_PENALTY)));
                    last.2 = Some(pre);
                }
            }
            LineElem::Piece(piece) => {
                let auto = match (piece.last_class, iter.peek()) {
                    (Some(SemAtomClass::Rel), Some(LineElem::Piece(next)))
                        if next.first_class != Some(SemAtomClass::Rel) =>
                    {
                        Some(REL_PENALTY)
                    }
                    (Some(SemAtomClass::Bin), Some(LineElem::Piece(_))) => Some(BINOP_PENALTY),
                    _ => None,
                };
                pieces.push((piece, auto, None));
            }
        }
    }

    let mut out = Vec::new();
    let mut current: Vec<LinePiece> = Vec::new();
    for (piece, penalty, pre) in pieces {
        current.push(piece);
        if let Some(p) = penalty.filter(|p| *p < NO_BREAK) {
            out.push((std::mem::take(&mut current), p, pre));
        }
    }
    if !current.is_empty() || out.is_empty() {
        out.push((current, NO_BREAK, None));
    }

    let end = out.last_mut().map(|(_, p, pre)| (*p, pre.take()));
    let mut kept: Vec<(Vec<LinePiece>, i32, Option<Arc<Frame>>)> = Vec::with_capacity(out.len());
    let mut dropped = Vec::with_capacity(out.len());
    let mut carry = 0.0f32;

    for (k, (mut seg_pieces, penalty, pre)) in out.into_iter().enumerate() {
        if k > 0 {
            let spaces = seg_pieces.iter().take_while(|p| p.discardable).count();
            for sp in seg_pieces.drain(..spaces) {
                carry += em_to_f32(sp.space_before) + em_to_f32(sp.frame.bounds.width);
            }
            if seg_pieces.is_empty() {
                if let Some(last) = kept.last_mut() {
                    last.1 = last.1.min(penalty);
                }
                continue;
            }
        }
        dropped.push(std::mem::take(&mut carry));
        kept.push((seg_pieces, penalty, pre));
    }

    if let Some(last) = kept.last_mut() {
        match end.filter(|_| open) {
            Some((p, pre)) => {
                last.1 = last.1.min(p);
                if pre.is_some() {
                    last.2 = pre;
                }
            }
            None => {
                last.1 = NO_BREAK;
                last.2 = None;
            }
        }
    }

    let mut lists = Vec::with_capacity(kept.len());
    let mut iter = kept.into_iter().peekable();
    let mut k = 0;
    while let Some((seg_pieces, penalty, pre)) = iter.next() {
        k += 1;
        let glue_after = iter
            .peek()
            .and_then(|(next, _, _)| next.first())
            .map_or(0.0, |p| em_to_f32(p.space_before) + dropped[k]);
        let (frame, src_len) = join_pieces_frame(&seg_pieces, 0);
        lists.push(RawSegment {
            frame,
            src_len,
            penalty,
            glue_after,
            pre_break: pre,
        });
    }
    if open && let Some(last) = lists.last_mut() {
        last.glue_after += carry;
    }
    lists
}

/// Splits an in-line formula at its allowed TeX break points (`tex.web §761`).
pub(crate) fn segments_for(
    root: &Arc<SemanticNode>,
    font: &dyn MathFont,
    style: Style,
    labels: LabelRefs<'_>,
) -> (Vec<Segment>, BTreeSet<String>) {
    let items = top_level_items(root);
    let mut cache = ComposeCache::oneshot();
    let (elems, root_scale, frame_links, missing) =
        compose_line_elems(&items, font, style_to_level(style), labels, &mut cache);
    let raw = segments_of(elems, true);
    let segments = raw
        .into_iter()
        .map(|s| {
            let links = frame_links.collect_links(&s.frame);
            let snapshot = Snapshot::new(
                s.frame,
                s.src_len,
                root_scale,
                Arc::from(&[][..]),
                TapeDiff::default(),
            )
            .with_annotations(Arc::from(&[][..]), links.into());
            let pre_break = s.pre_break.map(|pf| {
                let plinks = frame_links.collect_links(&pf);
                Snapshot::new(pf, 0, root_scale, Arc::from(&[][..]), TapeDiff::default())
                    .with_annotations(Arc::from(&[][..]), plinks.into())
            });
            Segment {
                snapshot,
                penalty: s.penalty,
                glue_after: s.glue_after,
                pre_break,
            }
        })
        .collect();
    (segments, missing)
}

/// Baseline distance between an upper line of `prev_depth` and a lower line of `height`
/// (TeXbook ch. 12: `\baselineskip`, or `prev_depth + height + \lineskip` when closer than `0`).
pub(crate) fn baseline_distance(prev_depth: f32, height: f32) -> f32 {
    if BASELINE_SKIP - prev_depth - height >= 0.0 {
        BASELINE_SKIP
    } else {
        prev_depth + height + LINE_SKIP
    }
}

struct Indent {
    aligns: [ColPlacement; 3],
    shifts: [f32; 3],
}

impl Indent {
    fn which(s: usize, e: usize, n: usize) -> usize {
        if s == 0 {
            0
        } else if e == n {
            2
        } else {
            1
        }
    }
}

/// Lays out a formula (displayed or inline with `max_width` / `overflow`), returning
/// `(snapshot, row_baselines_down_em, missing_labels)`.
pub(crate) fn display_lines(
    root: &Arc<SemanticNode>,
    font: &dyn MathFont,
    style: Style,
    max_width: Option<f32>,
    overflow: Overflow,
    labels: LabelRefs<'_>,
) -> (Snapshot, Vec<f32>, BTreeSet<String>) {
    let init_level = style_to_level(style);
    let raw_items = top_level_items(root);
    let mut items: &[SemanticItem] = &raw_items;
    let mut indent: Option<Indent> = None;
    let spliced: Vec<SemanticItem>;

    let switches = items
        .iter()
        .take_while(|it| {
            matches!(
                it.node.kind,
                SemanticKind::StyleChange {
                    non_script: false,
                    ..
                }
            )
        })
        .count();

    if let [only] = &items[switches..]
        && let SemanticKind::IndentAlign {
            body,
            aligns,
            shifts,
        } = &only.node.kind
    {
        let body_items = top_level_items(&body.node);
        spliced = items[..switches]
            .iter()
            .cloned()
            .chain(body_items.iter().cloned())
            .collect();
        items = &spliced;

        let size = items[..switches]
            .iter()
            .rev()
            .find_map(|it| match &it.node.kind {
                SemanticKind::StyleChange {
                    scale_factor: Some(sc),
                    ..
                } => Some(em_to_f32(*sc)),
                _ => None,
            })
            .unwrap_or(1.0);

        indent = Some(Indent {
            aligns: *aligns,
            shifts: shifts.map(|l| match l.unit {
                DimUnit::FixedEm => em_to_f32(l.value),
                DimUnit::FontEm | DimUnit::MathMu => em_to_f32(l.value) * size,
            }),
        });
    }

    let forced = has_forced_break(items, init_level);
    let mut cache = if overflow == Overflow::Linebreak && max_width.is_some() && !forced {
        ComposeCache::with_trusted_font()
    } else {
        ComposeCache::oneshot()
    };

    if overflow == Overflow::Linebreak && (indent.is_some() || forced) {
        return break_display(
            items,
            root.src_len,
            font,
            init_level,
            max_width,
            indent.as_ref(),
            labels,
            &mut cache,
        );
    }
    if forced {
        let (snap, baselines, missing) = break_display(
            items,
            root.src_len,
            font,
            init_level,
            None,
            indent.as_ref(),
            labels,
            &mut cache,
        );
        let lw = em_to_f32(snap.bounds().width);
        return match (overflow, max_width) {
            (Overflow::Scale, Some(w)) if lw > w && w > 0.0 => {
                let k = w / lw;
                (
                    scale_snapshot(snap, k),
                    baselines.into_iter().map(|b| b * k).collect(),
                    missing,
                )
            }
            _ => (snap, baselines, missing),
        };
    }

    let (natural, nat_missing) = compose_node_snapshot(root, font, init_level, labels, &mut cache);
    let nat_w = em_to_f32(natural.bounds().width);
    let too_wide = max_width.is_some_and(|w| nat_w > w);

    match overflow {
        _ if !too_wide => (natural, vec![0.0], nat_missing),
        Overflow::Overflow => (natural, vec![0.0], nat_missing),
        Overflow::Scale if max_width.is_some_and(|w| w <= 0.0) => (natural, vec![0.0], nat_missing),
        Overflow::Scale => {
            let w = max_width.unwrap_or(nat_w);
            let k = w / nat_w;
            (scale_snapshot(natural, k), vec![0.0], nat_missing)
        }
        Overflow::Linebreak => break_display(
            items,
            root.src_len,
            font,
            init_level,
            max_width,
            indent.as_ref(),
            labels,
            &mut cache,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn break_display(
    items: &[SemanticItem],
    source_len: u32,
    font: &dyn MathFont,
    init_level: MathLevel,
    max_width: Option<f32>,
    indent_rules: Option<&Indent>,
    labels: LabelRefs<'_>,
    cache: &mut ComposeCache,
) -> (Snapshot, Vec<f32>, BTreeSet<String>) {
    let (elems, root_scale, frame_links, missing) =
        compose_line_elems(items, font, init_level, labels, cache);

    let mut pieces: Vec<LinePiece> = Vec::new();
    let mut before: Vec<Option<i32>> = Vec::new();
    let mut pre_breaks: Vec<Option<Arc<Frame>>> = Vec::new();
    let mut explicit: Option<i32> = None;
    let mut pending_pre: Option<Arc<Frame>> = None;
    let mut depth = 0i32;

    for elem in elems {
        match elem {
            LineElem::Penalty(p) => explicit = Some(explicit.map_or(p, |q| q.min(p))),
            LineElem::Discretionary(pre) => {
                explicit = Some(explicit.map_or(HYPHEN_PENALTY, |q| q.min(HYPHEN_PENALTY)));
                pending_pre = Some(pre);
            }
            LineElem::Piece(piece) => {
                let prev = pieces.last().and_then(|p| p.last_class);
                let nest = NEST_PENALTY * depth;
                let auto = match piece.first_class {
                    Some(SemAtomClass::Rel) if prev != Some(SemAtomClass::Rel) => {
                        Some(REL_PENALTY + nest)
                    }
                    Some(SemAtomClass::Bin) => Some(BINOP_PENALTY + nest),
                    _ => None,
                };
                match piece.first_class {
                    Some(SemAtomClass::Open) => depth += 1,
                    Some(SemAtomClass::Close) => depth = (depth - 1).max(0),
                    _ => {}
                }
                let penalty = if pieces.is_empty() {
                    None
                } else {
                    explicit.or(auto)
                };
                explicit = None;
                let pre = pending_pre.take().filter(|_| !pieces.is_empty());
                before.push(penalty.filter(|p| *p < NO_BREAK));
                pre_breaks.push(pre);
                pieces.push(piece);
            }
        }
    }

    let n = pieces.len();
    if n == 0 {
        let blank = Snapshot::new(
            Arc::new(Frame::blank(FrameRole::Row, true)),
            source_len,
            root_scale,
            Arc::from(&[][..]),
            TapeDiff::default(),
        );
        return (blank, vec![0.0], missing);
    }

    for i in (0..n).rev() {
        if !pieces[i].discardable {
            break;
        }
        before[i] = None;
    }

    if max_width.is_none() {
        for b in &mut before {
            *b = b.filter(|p| *p <= FORCE_BREAK);
        }
    }

    let mut x = Vec::with_capacity(n);
    let mut at = 0.0f32;
    for (i, p) in pieces.iter().enumerate() {
        if i > 0 {
            at += em_to_f32(p.space_before);
        }
        x.push(at);
        at += em_to_f32(p.frame.bounds.width);
    }
    let end_x = |e: usize| x[e - 1] + em_to_f32(pieces[e - 1].frame.bounds.width);

    let mut kept = vec![n; n + 1];
    for i in (0..n).rev() {
        kept[i] = if pieces[i].discardable {
            kept[i + 1]
        } else {
            i
        };
    }
    let line_start = |s: usize| if s == 0 { 0 } else { kept[s] };
    let limit = max_width.unwrap_or(f32::INFINITY);

    let own_relation = |s: usize| -> Option<f32> {
        (s..n)
            .take_while(|&i| i == s || !before[i].is_some_and(|p| p <= FORCE_BREAK))
            .find(|&i| pieces[i].first_class == Some(SemAtomClass::Rel))
            .map(|i| x[i] - x[line_start(s).min(i)])
    };

    let first_rel = own_relation(0);
    let rel_x = first_rel.map(|first| {
        (1..n)
            .filter(|&i| before[i].is_some_and(|p| p <= FORCE_BREAK))
            .filter(|&i| {
                !matches!(
                    pieces[i].first_class,
                    Some(SemAtomClass::Rel | SemAtomClass::Bin)
                )
            })
            .filter_map(own_relation)
            .fold(first, f32::max)
    });

    let indent = |s: usize| -> f32 {
        if s == 0 {
            return match (rel_x, first_rel) {
                (Some(col), Some(first)) => col - first,
                _ => 0.0,
            };
        }
        let wanted = match (rel_x, pieces[s].first_class) {
            (Some(r), Some(SemAtomClass::Rel)) => r,
            (Some(r), Some(SemAtomClass::Bin)) => r + QQUAD,
            (None, Some(SemAtomClass::Rel | SemAtomClass::Bin)) => QQUAD,
            (Some(r), _) => return own_relation(s).map_or(0.0, |own| (r - own).max(0.0)),
            (None, _) => return 0.0,
        };
        if wanted > limit / 2.0 { QQUAD } else { wanted }
    };

    let indents: Vec<f32> = (0..n)
        .map(|s| {
            if s == 0 || before[s].is_some() {
                indent(s)
            } else {
                0.0
            }
        })
        .collect();

    let mut next_forced = vec![n; n + 1];
    for i in (1..n).rev() {
        next_forced[i] = if before[i].is_some_and(|p| p <= FORCE_BREAK) {
            i
        } else {
            next_forced[i + 1]
        };
    }

    let pre_width = |e: usize| {
        pre_breaks
            .get(e)
            .and_then(Option::as_ref)
            .filter(|_| e < n)
            .map_or(0.0, |f| em_to_f32(f.bounds.width))
    };
    let hyphenated = |e: usize| e > 0 && e < n && pre_breaks[e].is_some();

    let line_indent = |s: usize, e: usize| match indent_rules {
        Some(rules) => rules.shifts[Indent::which(s, e, n)].max(0.0),
        None => indents[s],
    };
    let start_x = |s: usize, e: usize| x[line_start(s).min(e - 1)];
    let line_width =
        |s: usize, e: usize| line_indent(s, e) + end_x(e) - start_x(s, e) + pre_width(e);
    let least_indent = |s: usize| match indent_rules {
        Some(rules) if s > 0 => rules.shifts[1].min(rules.shifts[2]).max(0.0),
        Some(rules) => rules.shifts[0].max(0.0),
        None => indents[s],
    };

    let starts: Vec<usize> = std::iter::once(0)
        .chain((1..n).filter(|&i| before[i].is_some()))
        .collect();
    let mut best: Vec<(f64, usize)> = vec![(f64::INFINITY, 0); n + 1];
    best[0] = (0.0, 0);
    let mut ends: Vec<usize> = starts.iter().skip(1).copied().collect();
    ends.push(n);

    for (k, &s) in starts.iter().enumerate() {
        let (base, _) = best[s];
        if !base.is_finite() {
            continue;
        }
        for &e in &ends[k..] {
            if next_forced[s + 1] < e {
                break;
            }
            let w = line_width(s, e);
            let last = e == n;
            let penalty = if last { 0 } else { before[e].unwrap_or(0) };
            let slack = limit - w;
            let badness = if last || !slack.is_finite() || slack < 0.0 {
                0.0
            } else {
                (100.0 * (slack / RAGGED_STRETCH).powi(3)).min(10000.0)
            };
            let mut demerits = f64::from((LINE_PENALTY + badness).powi(2));
            let p = f64::from(penalty);
            if penalty > FORCE_BREAK {
                demerits += if penalty >= 0 { p * p } else { -p * p };
            }
            if hyphenated(s) && hyphenated(e) {
                demerits += DOUBLE_HYPHEN_DEMERITS;
            }
            if hyphenated(s) && last {
                demerits += FINAL_HYPHEN_DEMERITS;
            }
            if slack < 0.0 {
                demerits += 1e9 * f64::from(-slack);
            }
            let total = base + demerits;
            if total < best[e].0 {
                best[e] = (total, s);
            }
            if end_x(e) - start_x(s, e) + least_indent(s) > limit {
                break;
            }
        }
    }

    let mut cuts = vec![n];
    let mut e = n;
    while e > 0 {
        e = best[e].1;
        cuts.push(e);
    }
    cuts.reverse();

    let line_indents: Vec<f32> = cuts
        .windows(2)
        .map(|w| {
            if indent_rules.is_some() {
                0.0
            } else {
                indents[w[0]]
            }
        })
        .collect();

    let mut groups: Vec<Vec<LinePiece>> = Vec::new();
    let mut rest = pieces.into_iter();
    for w in cuts.windows(2) {
        groups.push(rest.by_ref().take(w[1] - w[0]).collect());
    }
    let cut_ends: Vec<usize> = cuts[1..].to_vec();

    let lines: Vec<Arc<Frame>> = groups
        .into_iter()
        .zip(line_indents)
        .zip(cut_ends)
        .enumerate()
        .map(|(k, ((g, ind), end_idx))| {
            let kept_pieces: Vec<LinePiece> = if k == 0 {
                g
            } else {
                g.into_iter().skip_while(|p| p.discardable).collect()
            };
            let (mut line_frame, _) = join_pieces_frame(&kept_pieces, em_from_f32(ind));
            if let Some(pre) = pre_breaks
                .get_mut(end_idx)
                .and_then(Option::take)
                .filter(|_| end_idx < n)
            {
                let lb = line_frame.bounds;
                let pb = pre.bounds;
                let tot_w = em_add(lb.width, pb.width);
                let asc = lb.ascent.max(pb.ascent);
                let desc = lb.descent.max(pb.descent);
                line_frame = Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::new(tot_w, asc, desc),
                    ink: PaintToken::Inherit,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: true,
                    items: Arc::from([
                        ChildItem {
                            du: 0,
                            dv: 0,
                            rel_src_start: 0,
                            src_len: source_len,
                            content: IrElement::SubFrame(line_frame),
                        },
                        ChildItem {
                            du: lb.width,
                            dv: 0,
                            rel_src_start: 0,
                            src_len: 0,
                            content: IrElement::SubFrame(pre),
                        },
                    ]),
                });
            }
            line_frame
        })
        .collect();

    let line_x: Vec<f32> = match indent_rules {
        None => vec![0.0; lines.len()],
        Some(rules) => {
            let count = lines.len();
            let which = |i: usize| match i {
                0 => 0,
                i if i + 1 == count => 2,
                _ => 1,
            };
            let width = max_width.unwrap_or_else(|| {
                lines
                    .iter()
                    .enumerate()
                    .map(|(i, l)| em_to_f32(l.bounds.width) + rules.shifts[which(i)].max(0.0))
                    .fold(0.0, f32::max)
            });
            lines
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let k = which(i);
                    let room = width - em_to_f32(l.bounds.width);
                    let at = match rules.aligns[k] {
                        ColPlacement::Start => 0.0,
                        ColPlacement::Mid => room / 2.0,
                        ColPlacement::End => room,
                    };
                    at + rules.shifts[k]
                })
                .collect()
        }
    };

    let full = match (indent_rules, max_width) {
        (Some(_), Some(w)) => em_from_f32(w).max(0),
        _ => 0,
    };

    let mut out_w: EmUnit = full;
    let mut out_asc: EmUnit = 0;
    let mut out_desc: EmUnit = 0;
    let mut baseline = 0.0f32;
    let mut baselines = Vec::with_capacity(lines.len());
    let mut prev_descent: Option<f32> = None;
    let mut children = Vec::with_capacity(lines.len());

    for (line, start) in lines.into_iter().zip(line_x) {
        let lb = line.bounds;
        if let Some(d) = prev_descent {
            baseline += baseline_distance(d, em_to_f32(lb.ascent)) + JOT;
        } else {
            out_asc = lb.ascent;
        }
        prev_descent = Some(em_to_f32(lb.descent));
        let du = em_from_f32(start);
        let dv = em_from_f32(-baseline);
        out_w = out_w.max(em_add(du, lb.width));
        out_asc = out_asc.max(em_add(dv, lb.ascent));
        out_desc = out_desc.max(em_sub(lb.descent, dv));
        baselines.push(baseline);
        children.push(ChildItem {
            du,
            dv,
            rel_src_start: 0,
            src_len: source_len,
            content: IrElement::SubFrame(line),
        });
    }

    let out_frame = Arc::new(Frame {
        role: FrameRole::Row,
        bounds: Bounds::new(out_w.max(0), out_asc.max(0), out_desc.max(0)),
        ink: PaintToken::Inherit,
        surface: PaintToken::Inherit,
        border: None,
        edit_zone: true,
        items: children.into(),
    });
    let links = frame_links.collect_links(&out_frame);
    let snap = Snapshot::new(
        out_frame,
        source_len,
        root_scale,
        Arc::from(&[][..]),
        TapeDiff::default(),
    )
    .with_annotations(Arc::from(&[][..]), links.into());

    (snap, baselines, missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::StubFont;
    use crate::{RenderOptions, render_latex, render_latex_segments};

    #[test]
    fn inline_segments_break_after_rel_and_bin() {
        let font = StubFont::default();
        let segs = render_latex_segments("a = b + c", &font, &RenderOptions::default()).unwrap();
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].penalty, REL_PENALTY);
        assert_eq!(segs[1].penalty, BINOP_PENALTY);
        assert_eq!(segs[2].penalty, NO_BREAK);
        assert!(segs[0].glue_after > 0.0);
        assert!(segs[1].glue_after > 0.0);
        assert_eq!(segs[2].glue_after, 0.0);
    }

    #[test]
    fn inline_discretionary_populates_pre_break() {
        let font = StubFont::default();
        let segs = render_latex_segments(r"a\*b", &font, &RenderOptions::default()).unwrap();
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].penalty, HYPHEN_PENALTY);
        assert!(segs[0].pre_break.is_some());
    }

    #[test]
    fn display_linebreak_and_scale_modes() {
        let font = StubFont::default();
        let formula = "a + b + c + d = e + f + g + h";
        let unbroken = render_latex(
            formula,
            &font,
            &RenderOptions {
                style: Style::Display,
                ..RenderOptions::default()
            },
        )
        .unwrap();
        let broken = render_latex(
            formula,
            &font,
            &RenderOptions {
                style: Style::Display,
                max_width: Some(6.0),
                overflow: Overflow::Linebreak,
                ..RenderOptions::default()
            },
        )
        .unwrap();
        assert!(broken.bounds().width < unbroken.bounds().width);
        assert!(broken.bounds().extent_v() > unbroken.bounds().extent_v());

        let scaled = render_latex(
            formula,
            &font,
            &RenderOptions {
                style: Style::Display,
                max_width: Some(6.0),
                overflow: Overflow::Scale,
                ..RenderOptions::default()
            },
        )
        .unwrap();
        assert!((em_to_f32(scaled.bounds().width) - 6.0).abs() < 1e-3);
    }
}
