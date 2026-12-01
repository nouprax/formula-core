//! Line breaking, following The TeXbook.
//!
//! * In-line formulas (chapter 14, tex.web §761) may break only at the top
//!   level, *after* a relation (`\relpenalty` = 500) or a binary operator
//!   (`\binoppenalty` = 700), unless the next item is another relation or an
//!   explicit penalty. [`segments`] cuts a formula at those points so the
//!   host's text engine can wrap it with the surrounding text, the way
//!   MathJax 4 lets the browser wrap in-line math.
//! * Displayed formulas (chapter 19) are broken *before* a relation or a
//!   binary operator, so a continued line starts with it. A continued line
//!   starting with a relation is aligned under the first relation; one
//!   starting with a binary operator is indented a `\qquad` further. The
//!   break points are chosen together with TeX's paragraph algorithm
//!   (chapter 14): ragged right as in plain TeX's `\raggedright`, demerits
//!   `(\linepenalty + badness)² ± penalty²`.

use crate::Style;
use crate::ast::{AtomClass, ColumnAlign, EquationKind, LengthUnit, Node};
use crate::display::DisplayList;
use crate::font::MathFont;
use crate::layout::{Ctx, Elem, LBox, Ms, Piece, finish};

/// TeX's infinite penalty: never break here.
pub const NO_BREAK: i32 = 10000;
/// TeX's minus-infinite penalty: always break here.
pub const FORCE_BREAK: i32 = -10000;

/// TeX's `\relpenalty` and `\binoppenalty` (plain TeX values).
pub const REL_PENALTY: i32 = 500;
pub const BINOP_PENALTY: i32 = 700;
/// Plain TeX's \hyphenpenalty: breaking at a discretionary such as `\*`.
pub const HYPHEN_PENALTY: i32 = 50;
/// Plain TeX's \doublehyphendemerits and \finalhyphendemerits.
const DOUBLE_HYPHEN_DEMERITS: f64 = 10000.0;
const FINAL_HYPHEN_DEMERITS: f64 = 5000.0;
/// TeX's `\linepenalty`.
const LINE_PENALTY: f32 = 10.0;
/// The stretch of plain TeX's `\raggedright` (`\rightskip` 0pt plus 2em).
const RAGGED_STRETCH: f32 = 2.0;
/// `\qquad`: the extra indent of a continued line starting with a binary
/// operator (TeXbook chapter 19).
const QQUAD: f32 = 2.0;
/// Extra penalty per level of unclosed parentheses before an automatic
/// break: by typographic convention (and as MathJax does with its nesting
/// penalty) a display is broken at the outer level when possible. TeX's own
/// algorithm treats parentheses as ordinary atoms.
const NEST_PENALTY: i32 = 500;
/// TeX's `\baselineskip` (12pt), `\lineskip` (1pt) and `\jot` (3pt) for a
/// 10pt font, in em.
const BASELINE_SKIP: f32 = 1.2;
const LINE_SKIP: f32 = 0.1;
const JOT: f32 = 0.3;

/// What to do with a displayed formula wider than the available width
/// (MathJax 4's `displayOverflow`; scrolling is the host's
/// [`Overflow::Overflow`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Segment {
    pub list: DisplayList,
    /// The penalty for breaking the line after this segment, -10000
    /// (always) for a forced break. The last one's is 10000 (never) unless
    /// the formula ends with an explicit break (`\\`, `\allowbreak`, `\*`),
    /// which stays for the text after it, as TeX keeps a penalty that ends a
    /// math list.
    pub penalty: i32,
    /// The space (em) between this segment and the next: keep it when the
    /// next segment follows on the same line, drop it when the line breaks
    /// here, as TeX discards glue at a break. For the last segment, the
    /// space after an explicit break that ends the formula, else 0.
    pub glue_after: f32,
    /// What to draw at the end of the line if it breaks after this segment,
    /// on the same baseline (`\*` shows a `×`); nothing if it does not.
    pub pre_break: Option<DisplayList>,
}

/// The top-level items of a formula.
fn top_level(node: &Node) -> &[Node] {
    match node {
        Node::Row(items, _) => items,
        // An in-line formula with `\tag` or `\label` breaks like any other.
        Node::Equations(eq, _)
            if matches!(eq.kind, EquationKind::Display | EquationKind::Equation) =>
        {
            match eq.body.as_slice() {
                [Node::Row(items, _)] => items,
                body => body,
            }
        }
        other => std::slice::from_ref(other),
    }
}

/// Joins pieces into one line, starting at `x`; the space before the first
/// piece is dropped, as TeX discards glue after a break.
fn join(pieces: Vec<Piece>, x: f32) -> LBox {
    let mut out = LBox::default();
    out.width = x;
    for (i, p) in pieces.into_iter().enumerate() {
        if i > 0 {
            out.width += p.space_before;
        }
        out.ascent = out.ascent.max(p.b.ascent);
        out.descent = out.descent.max(p.b.descent);
        let (at, w) = (out.width, p.b.width);
        out.append(p.b, at, 0.0);
        out.width += w;
    }
    out
}

/// Splits an in-line formula at its allowed breaks (tex.web §761).
pub fn segments(node: &Node, font: &dyn MathFont, style: Style) -> Vec<Segment> {
    let ctx = Ctx::new(font);
    ctx.run(segments_with(&ctx, node, style))
}

/// The text goes on after an in-line formula, so a penalty that ends it (a
/// final `\\`) stays on the last segment, as TeX keeps a penalty that ends
/// a math list.
pub(crate) async fn segments_with(ctx: &Ctx<'_>, node: &Node, style: Style) -> Vec<Segment> {
    segment_boxes_with(ctx, top_level(node), Ms::new(style), true)
        .await
        .0
        .into_iter()
        .map(|s| Segment {
            list: finish(s.b),
            penalty: s.penalty,
            glue_after: s.glue_after,
            pre_break: s.pre_break.map(finish),
        })
        .collect()
}

/// A [`Segment`] before it is finished into a draw list.
pub(crate) struct SegmentBox {
    pub(crate) b: LBox,
    pub(crate) penalty: i32,
    pub(crate) glue_after: f32,
    pub(crate) pre_break: Option<LBox>,
}

/// Cuts a list at the places TeX allows an in-line formula to break.
/// Also returns the style at the end of the list.
pub(crate) async fn segment_boxes(
    ctx: &Ctx<'_>,
    items: &[Node],
    style: Ms,
) -> (Vec<SegmentBox>, Ms) {
    segment_boxes_with(ctx, items, style, false).await
}

/// [`segment_boxes`], the last segment keeping an explicit penalty (or
/// discretionary) at its end if `open`: math in a paragraph of text, which
/// goes on after it, as TeX keeps a penalty that ends a math list.
pub(crate) async fn segment_boxes_with(
    ctx: &Ctx<'_>,
    items: &[Node],
    style: Ms,
    open: bool,
) -> (Vec<SegmentBox>, Ms) {
    let (elems, end_style) = ctx.elems(items, style).await;
    segments_of(elems, end_style, open)
}

/// [`segment_boxes_with`] of the laid out `elems` of a list ending in
/// `end_style` (kept apart from it, whose frame is on the stack while they
/// are laid out).
fn segments_of(elems: Vec<Elem>, end_style: Ms, open: bool) -> (Vec<SegmentBox>, Ms) {
    // For each piece, the penalty for breaking right after it (if allowed),
    // and what a discretionary break there shows.
    let mut pieces: Vec<(Piece, Option<i32>, Option<LBox>)> = Vec::new();
    let mut iter = elems.into_iter().peekable();
    while let Some(elem) = iter.next() {
        match elem {
            // An explicit penalty after a piece is a break point; TeX adds no
            // automatic penalty before it. Several in a row: the lowest wins.
            // One before the first piece has nothing to break.
            Elem::Penalty(p) => {
                if let Some(last) = pieces.last_mut() {
                    last.1 = Some(last.1.map_or(p, |q| q.min(p)));
                }
            }
            // TeX breaks at a discretionary with \hyphenpenalty.
            Elem::Discretionary(pre) => {
                if let Some(last) = pieces.last_mut() {
                    last.1 = Some(last.1.map_or(HYPHEN_PENALTY, |q| q.min(HYPHEN_PENALTY)));
                    last.2 = Some(pre);
                }
            }
            Elem::Piece(piece) => {
                let auto = match (piece.class, iter.peek()) {
                    // Not at the end, not before an explicit penalty, and
                    // not between two relations.
                    (Some(AtomClass::Rel), Some(Elem::Piece(next)))
                        if next.class != Some(AtomClass::Rel) =>
                    {
                        Some(REL_PENALTY)
                    }
                    (Some(AtomClass::Bin), Some(Elem::Piece(_))) => Some(BINOP_PENALTY),
                    _ => None,
                };
                pieces.push((piece, auto, None));
            }
        }
    }

    let mut out = Vec::new();
    let mut current: Vec<Piece> = Vec::new();
    for (piece, penalty, pre) in pieces {
        current.push(piece);
        if let Some(p) = penalty.filter(|p| *p < NO_BREAK) {
            out.push((std::mem::take(&mut current), p, pre));
        }
    }
    if !current.is_empty() || out.is_empty() {
        out.push((current, NO_BREAK, None));
    }
    // Pieces with nothing after them: a break at the end of the list.
    // (Its material goes back to whichever segment ends the list.)
    let end = out.last_mut().map(|(_, p, pre)| (*p, pre.take()));
    // Spaces after a break are discarded with it (tex.web §879): they go
    // into the earlier segment's glue rather than start the next one.
    // A segment of spaces only disappears: its break merges into the one
    // before it, and after the last break there is nothing (TeX removes a
    // paragraph's final glue).
    let mut kept: Vec<(Vec<Piece>, i32, Option<LBox>)> = Vec::with_capacity(out.len());
    let mut dropped = Vec::with_capacity(out.len());
    let mut carry = 0.0;
    for (k, (mut pieces, penalty, pre)) in out.into_iter().enumerate() {
        if k > 0 {
            let spaces = pieces.iter().take_while(|p| p.discardable).count();
            for space in pieces.drain(..spaces) {
                carry += space.space_before + space.b.width;
            }
            if pieces.is_empty() {
                if let Some(last) = kept.last_mut() {
                    last.1 = last.1.min(penalty);
                }
                continue;
            }
        }
        dropped.push(std::mem::take(&mut carry));
        kept.push((pieces, penalty, pre));
    }
    if let Some(last) = kept.last_mut() {
        match end.filter(|_| open) {
            // The break that ended the list stays (or the lowest of those
            // it merged with).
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
    let out = kept;

    // The space at a break is not part of either segment: it is reported as
    // the earlier segment's discardable glue.
    let mut lists = Vec::with_capacity(out.len());
    let mut iter = out.into_iter().peekable();
    let mut k = 0;
    while let Some((pieces, penalty, pre)) = iter.next() {
        k += 1;
        let glue_after = iter
            .peek()
            .and_then(|(next, _, _)| next.first())
            .map_or(0.0, |p| p.space_before + dropped[k]);
        lists.push(SegmentBox {
            b: join(pieces, 0.0),
            penalty,
            glue_after,
            pre_break: pre,
        });
    }
    // Spaces after the last break: dropped from a formula on its own, as
    // TeX drops a paragraph's final glue; in a paragraph that goes on, glue
    // after the last segment, which a break there discards.
    if open && let Some(last) = lists.last_mut() {
        last.glue_after += carry;
    }
    (lists, end_style)
}

/// Breaks a list into lines at most `width` wide, as a paragraph of
/// in-line math (MathJax's `\vbox` with `\hsize`): at the in-line break
/// points, chosen with TeX's paragraph algorithm, lines flush left and
/// ragged right. A line ends with the pre-break material of a
/// discretionary it breaks at. Also returns the style at the end, whose
/// size sets the lines' \baselineskip, as TeX uses the one in effect at
/// the end of a paragraph.
pub(crate) async fn paragraph(
    ctx: &Ctx<'_>,
    items: &[Node],
    style: Ms,
    width: f32,
) -> (Vec<LBox>, Ms) {
    let (segments, end_style) = segment_boxes(ctx, items, style).await;
    let m = segments.len();
    if m == 0 {
        return (vec![LBox::default()], end_style);
    }
    // Lines are segments s..e (e exclusive); a break after segment e - 1.
    let hyphenated = |e: usize| e > 0 && e < m && segments[e - 1].pre_break.is_some();
    // Where each segment starts on one line, so a line's width takes
    // constant time.
    let mut xs = Vec::with_capacity(m);
    let mut at = 0.0;
    for seg in &segments {
        xs.push(at);
        at += seg.b.width + seg.glue_after;
    }
    let natural = |s: usize, e: usize| xs[e - 1] + segments[e - 1].b.width - xs[s];
    let pre_width = |e: usize| {
        if e < m {
            segments[e - 1].pre_break.as_ref().map_or(0.0, |b| b.width)
        } else {
            0.0
        }
    };
    let mut best: Vec<(f64, usize)> = vec![(f64::INFINITY, 0); m + 1];
    best[0] = (0.0, 0);
    for s in 0..m {
        let (base, _) = best[s];
        if !base.is_finite() {
            continue;
        }
        for e in s + 1..=m {
            let last = e == m;
            let penalty = if last { 0 } else { segments[e - 1].penalty };
            let w = natural(s, e) + pre_width(e);
            let slack = width - w;
            let badness = if last || slack < 0.0 {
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
            if best[s].0 + demerits < best[e].0 {
                best[e] = (best[s].0 + demerits, s);
            }
            // A line cannot run past a forced break, and longer lines are
            // only more overfull: unless this one is overfull only for the
            // material of the discretionary it breaks at.
            if natural(s, e) > width || (!last && penalty <= FORCE_BREAK) {
                break;
            }
        }
    }
    let mut cuts = vec![m];
    let mut e = m;
    while e > 0 {
        e = best[e].1;
        cuts.push(e);
    }
    cuts.reverse();
    let glues: Vec<f32> = segments.iter().map(|seg| seg.glue_after).collect();
    let mut segments: Vec<Option<SegmentBox>> = segments.into_iter().map(Some).collect();
    let lines = cuts
        .windows(2)
        .map(|w| {
            let mut line = LBox::default();
            for k in w[0]..w[1] {
                let seg = segments[k].take().expect("each segment once");
                if k > w[0] {
                    line.width += glues[k - 1];
                }
                let mut put = |b: LBox| {
                    let at = line.width;
                    line.ascent = line.ascent.max(b.ascent);
                    line.descent = line.descent.max(b.descent);
                    line.width += b.width;
                    line.append(b, at, 0.0);
                };
                put(seg.b);
                if k + 1 == w[1] && w[1] < m {
                    if let Some(pre) = seg.pre_break {
                        put(pre);
                    }
                }
            }
            line
        })
        .collect();
    (lines, end_style)
}

/// Lays out a displayed formula, breaking it to `max_width` (em) if needed.
/// Without a width, only forced breaks (`\\`, `\break`) apply.
pub fn layout_display(
    node: &Node,
    font: &dyn MathFont,
    style: Style,
    max_width: Option<f32>,
    overflow: Overflow,
) -> DisplayList {
    let ctx = Ctx::new(font);
    ctx.run(display_lines(&ctx, node, style, max_width, overflow))
        .0
}

/// [`layout_display`], also returning the baseline of each line (down from
/// the first's).
pub(crate) async fn display_lines(
    ctx: &Ctx<'_>,
    node: &Node,
    style: Style,
    max_width: Option<f32>,
    overflow: Overflow,
) -> (DisplayList, Vec<f32>) {
    let mut items = top_level(node);
    // MathJax's indentalign: its lines are placed by its rules. Style,
    // size and color switches before it still apply to its content.
    let mut indent = None;
    let spliced: Vec<Node>;
    let switches = items
        .iter()
        .take_while(|n| {
            matches!(
                n,
                Node::StyleSwitch(_, _) | Node::SizeSwitch(_, _) | Node::ColorSwitch(_, _)
            )
        })
        .count();
    if let [
        Node::IndentAlign {
            body,
            aligns,
            shifts,
            ..
        },
    ] = &items[switches..]
    {
        spliced = items[..switches]
            .iter()
            .chain(top_level(body))
            .cloned()
            .collect();
        items = &spliced;
        // A relative shift follows a size set before the environment.
        let size = items[..switches]
            .iter()
            .rev()
            .find_map(|n| match n {
                Node::SizeSwitch(size, _) => Some(*size),
                _ => None,
            })
            .unwrap_or(1.0);
        indent = Some(Indent {
            aligns: *aligns,
            shifts: shifts.map(|l| match l.unit {
                LengthUnit::Absolute => l.em,
                // At display level, where math units are em.
                LengthUnit::Font | LengthUnit::Math => l.em * size,
            }),
        });
    }
    let forced = items
        .iter()
        .any(|n| matches!(n, Node::Penalty(p, _) if *p <= FORCE_BREAK));
    let natural = finish(ctx.node(node, Ms::new(style)).await);
    let too_wide = max_width.is_some_and(|w| natural.width > w);
    let broken = async |max_width| {
        let (b, baselines) = break_display(ctx, items, style, max_width, indent.as_ref()).await;
        (finish(b), baselines)
    };
    match overflow {
        // Lines placed by indentalign, even a single one.
        Overflow::Linebreak if indent.is_some() => broken(max_width).await,
        _ if !too_wide && !forced => (natural, vec![0.0]),
        Overflow::Overflow if !forced => (natural, vec![0.0]),
        // Nothing can be scaled to a width of zero or less.
        Overflow::Scale if max_width.is_some_and(|w| w <= 0.0) && !forced => (natural, vec![0.0]),
        Overflow::Scale if !forced => {
            let w = max_width.unwrap_or(natural.width);
            let k = w / natural.width;
            (scale(natural, k), vec![0.0])
        }
        // Forced breaks always apply; with Scale or Overflow the lines are
        // otherwise kept whole.
        Overflow::Scale | Overflow::Overflow => {
            let (list, baselines) = broken(None).await;
            match (overflow, max_width) {
                (Overflow::Scale, Some(w)) if list.width > w && w > 0.0 => {
                    let k = w / list.width;
                    (scale(list, k), baselines.iter().map(|b| b * k).collect())
                }
                _ => (list, baselines),
            }
        }
        Overflow::Linebreak => broken(max_width).await,
    }
}

/// The distance between two baselines, the upper line `prev_depth` deep and
/// the lower `height` high: \baselineskip, unless they would come closer
/// than \lineskiplimit (0), then \lineskip between them (TeXbook ch. 12).
pub(crate) fn baseline_distance(prev_depth: f32, height: f32) -> f32 {
    if BASELINE_SKIP - prev_depth - height >= 0.0 {
        BASELINE_SKIP
    } else {
        prev_depth + height + LINE_SKIP
    }
}

/// Scales a draw list by `k` (for [`Overflow::Scale`]).
pub(crate) fn scale(mut list: DisplayList, k: f32) -> DisplayList {
    for link in &mut list.links {
        link.x *= k;
        link.y *= k;
        link.width *= k;
        link.height *= k;
    }
    use crate::display::Item;
    for item in &mut list.items {
        match item {
            Item::Glyph(g) => {
                g.x *= k;
                g.y *= k;
                g.scale *= k;
            }
            Item::Rule(r) => {
                r.x *= k;
                r.y *= k;
                r.width *= k;
                r.height *= k;
            }
            Item::Path(p) => {
                use crate::font::PathCmd;
                for c in &mut p.commands {
                    *c = match *c {
                        PathCmd::MoveTo(x, y) => PathCmd::MoveTo(x * k, y * k),
                        PathCmd::LineTo(x, y) => PathCmd::LineTo(x * k, y * k),
                        PathCmd::QuadTo(a, b, x, y) => PathCmd::QuadTo(a * k, b * k, x * k, y * k),
                        PathCmd::CubicTo(a, b, c, d, x, y) => {
                            PathCmd::CubicTo(a * k, b * k, c * k, d * k, x * k, y * k)
                        }
                        PathCmd::Close => PathCmd::Close,
                    };
                }
            }
        }
    }
    list.width *= k;
    list.ascent *= k;
    list.descent *= k;
    list.ink_left *= k;
    list.ink_right *= k;
    list
}

/// Chooses breaks before top-level relations and binary operators and stacks
/// the lines (TeXbook chapters 14 and 19).
/// MathJax's indentalign: the alignment and shift of a broken display's
/// first, middle and last lines.
struct Indent {
    aligns: [ColumnAlign; 3],
    shifts: [f32; 3],
}

impl Indent {
    /// Which of first, middle and last line `s..e` of `n` pieces is.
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

async fn break_display(
    ctx: &Ctx<'_>,
    items: &[Node],
    style: Style,
    max_width: Option<f32>,
    indent_rules: Option<&Indent>,
) -> (LBox, Vec<f32>) {
    let (elems, _) = ctx.elems(items, Ms::new(style)).await;

    // Pieces, and for each the penalty for breaking before it (if allowed)
    // and what a discretionary break there shows at the end of the line.
    let mut pieces: Vec<Piece> = Vec::new();
    let mut before: Vec<Option<i32>> = Vec::new();
    let mut pre_breaks: Vec<Option<LBox>> = Vec::new();
    let mut explicit: Option<i32> = None;
    let mut pending_pre: Option<LBox> = None;
    let mut depth = 0;
    for elem in elems {
        match elem {
            Elem::Penalty(p) => explicit = Some(explicit.map_or(p, |q| q.min(p))),
            Elem::Discretionary(pre) => {
                explicit = Some(explicit.map_or(HYPHEN_PENALTY, |q| q.min(HYPHEN_PENALTY)));
                pending_pre = Some(pre);
            }
            Elem::Piece(piece) => {
                let prev = pieces.last().and_then(|p| p.class);
                let nest = NEST_PENALTY * depth;
                let auto = match piece.class {
                    Some(AtomClass::Rel) if prev != Some(AtomClass::Rel) => {
                        Some(REL_PENALTY + nest)
                    }
                    Some(AtomClass::Bin) => Some(BINOP_PENALTY + nest),
                    _ => None,
                };
                match piece.class {
                    Some(AtomClass::Open) => depth += 1,
                    Some(AtomClass::Close) => depth = (depth - 1).max(0),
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
        return (LBox::default(), vec![0.0]);
    }
    // No break before spaces that end the list: discarded after the break,
    // they would leave an empty line.
    for i in (0..n).rev() {
        if !pieces[i].discardable {
            break;
        }
        before[i] = None;
    }

    // Without a width only forced breaks apply.
    if max_width.is_none() {
        for b in &mut before {
            *b = b.filter(|p| *p <= FORCE_BREAK);
        }
    }

    // Natural x of each piece on one line, and the first relation's.
    let mut x = Vec::with_capacity(n);
    let mut at = 0.0;
    for (i, p) in pieces.iter().enumerate() {
        if i > 0 {
            at += p.space_before;
        }
        x.push(at);
        at += p.b.width;
    }
    let end_x = |e: usize| x[e - 1] + pieces[e - 1].b.width;
    // Where a line starting at piece `s` really starts: spaces after a
    // break are discarded (tex.web §879).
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
    // Offset of the first relation from the start of the line beginning at
    // piece `s`, if that line has one before the next forced break.
    let own_relation = |s: usize| -> Option<f32> {
        (s..n)
            .take_while(|&i| i == s || !before[i].is_some_and(|p| p <= FORCE_BREAK))
            .find(|&i| pieces[i].class == Some(AtomClass::Rel))
            .map(|i| x[i] - x[line_start(s).min(i)])
    };
    // The alignment column: the first relation's position, moved right if a
    // line after a forced break has more before its own relation, as
    // `aligned` would (the first line is then indented to match).
    let first_rel = own_relation(0);
    let rel_x = first_rel.map(|first| {
        (1..n)
            .filter(|&i| before[i].is_some_and(|p| p <= FORCE_BREAK))
            .filter(|&i| !matches!(pieces[i].class, Some(AtomClass::Rel | AtomClass::Bin)))
            .filter_map(own_relation)
            .fold(first, f32::max)
    });
    // Indent of a continued line starting with piece `s` (chapter 19): a
    // relation aligns under the first relation, a binary operator goes a
    // \qquad further. A line after a forced break that starts with anything
    // else aligns its own first relation, as in `aligned`, or starts flush.
    let indent = |s: usize| -> f32 {
        if s == 0 {
            return match (rel_x, first_rel) {
                (Some(col), Some(first)) => col - first,
                _ => 0.0,
            };
        }
        let wanted = match (rel_x, pieces[s].class) {
            (Some(r), Some(AtomClass::Rel)) => r,
            (Some(r), Some(AtomClass::Bin)) => r + QQUAD,
            (None, Some(AtomClass::Rel | AtomClass::Bin)) => QQUAD,
            (Some(r), _) => return own_relation(s).map_or(0.0, |own| (r - own).max(0.0)),
            (None, _) => return 0.0,
        };
        // A relation far to the right would leave no room: fall back to a
        // plain \qquad.
        if wanted > limit / 2.0 { QQUAD } else { wanted }
    };
    // Each candidate start's indent, and the first forced break after each
    // piece, computed once so the search below does constant work per line.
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
    // A line broken at a discretionary ends with its pre-break material.
    let pre_width = |e: usize| {
        pre_breaks
            .get(e)
            .and_then(Option::as_ref)
            .filter(|_| e < n)
            .map_or(0.0, |b| b.width)
    };
    let hyphenated = |e: usize| e > 0 && e < n && pre_breaks[e].is_some();
    // With indentalign, a line's shift replaces TeX's indent.
    let line_indent = |s: usize, e: usize| match indent_rules {
        Some(rules) => rules.shifts[Indent::which(s, e, n)].max(0.0),
        None => indents[s],
    };
    let start_x = |s: usize, e: usize| x[line_start(s).min(e - 1)];
    let line_width =
        |s: usize, e: usize| line_indent(s, e) + end_x(e) - start_x(s, e) + pre_width(e);
    // The least indent of any line starting at `s`: with indentalign, the
    // last line's shift can be smaller than the middle lines'.
    let least_indent = |s: usize| match indent_rules {
        Some(rules) if s > 0 => rules.shifts[1].min(rules.shifts[2]).max(0.0),
        Some(rules) => rules.shifts[0].max(0.0),
        None => indents[s],
    };

    // TeX's paragraph algorithm over the break candidates.
    let starts: Vec<usize> = std::iter::once(0)
        .chain((1..n).filter(|&i| before[i].is_some()))
        .collect();
    let mut best: Vec<(f64, usize)> = vec![(f64::INFINITY, 0); n + 1];
    best[0] = (0.0, 0);
    let mut ends: Vec<usize> = starts.iter().skip(1).copied().collect();
    ends.push(n);
    // `ends[k..]` are the candidates after `starts[k]`.
    for (k, &s) in starts.iter().enumerate() {
        let (base, _) = best[s];
        if !base.is_finite() {
            continue;
        }
        for &e in &ends[k..] {
            // A line cannot run past a forced break.
            if next_forced[s + 1] < e {
                break;
            }
            let w = line_width(s, e);
            let last = e == n;
            let penalty = if last { 0 } else { before[e].unwrap_or(0) };
            let slack = limit - w;
            // The last line is set loose (\parfillskip); an overfull line has
            // no badness, only the overfull cost below.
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
            // \doublehyphendemerits for two broken discretionaries in a row,
            // \finalhyphendemerits for one before the last line.
            if hyphenated(s) && hyphenated(e) {
                demerits += DOUBLE_HYPHEN_DEMERITS;
            }
            if hyphenated(s) && last {
                demerits += FINAL_HYPHEN_DEMERITS;
            }
            // Overfull lines are a last resort.
            if slack < 0.0 {
                demerits += 1e9 * f64::from(-slack);
            }
            let total = base + demerits;
            if total < best[e].0 {
                best[e] = (total, s);
            }
            // Longer lines from here are only more overfull: like TeX, keep
            // the first overfull line as a last resort and stop. Not when it
            // is overfull only for its discretionary's material, which a
            // longer line does not have, or for an indent the last line
            // does not have.
            if end_x(e) - start_x(s, e) + least_indent(s) > limit {
                break;
            }
        }
    }

    // Recover the lines.
    let mut cuts = vec![n];
    let mut e = n;
    while e > 0 {
        e = best[e].1;
        cuts.push(e);
    }
    cuts.reverse();

    let indents: Vec<f32> = cuts
        .windows(2)
        .map(|w| {
            if indent_rules.is_some() {
                0.0
            } else {
                indents[w[0]]
            }
        })
        .collect();
    let mut groups: Vec<Vec<Piece>> = Vec::new();
    let mut rest = pieces.into_iter();
    for w in cuts.windows(2) {
        groups.push(rest.by_ref().take(w[1] - w[0]).collect());
    }
    let ends: Vec<usize> = cuts[1..].to_vec();
    let lines: Vec<LBox> = groups
        .into_iter()
        .zip(indents)
        .zip(ends)
        .enumerate()
        .map(|(k, ((g, i), e))| {
            // Spaces after a break are discarded (tex.web §879).
            let g: Vec<Piece> = if k == 0 {
                g
            } else {
                g.into_iter().skip_while(|p| p.discardable).collect()
            };
            let mut line = join(g, i);
            if let Some(pre) = pre_breaks
                .get_mut(e)
                .and_then(Option::take)
                .filter(|_| e < n)
            {
                line.ascent = line.ascent.max(pre.ascent);
                line.descent = line.descent.max(pre.descent);
                let at = line.width;
                line.width += pre.width;
                line.append(pre, at, 0.0);
            }
            line
        })
        .collect();

    // indentalign: each line aligned in the display width (or the widest
    // line's) and shifted.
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
                    .map(|(i, l)| l.width + rules.shifts[which(i)].max(0.0))
                    .fold(0.0, f32::max)
            });
            lines
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let k = which(i);
                    let room = width - l.width;
                    let at = match rules.aligns[k] {
                        ColumnAlign::Left => 0.0,
                        ColumnAlign::Center => room / 2.0,
                        ColumnAlign::Right => room,
                    };
                    at + rules.shifts[k]
                })
                .collect()
        }
    };
    let full = match (indent_rules, max_width) {
        (Some(_), Some(w)) => w,
        _ => 0.0,
    };

    // Stack the lines: \baselineskip apart unless they would come closer
    // than \lineskiplimit (0), then \lineskip; plus \jot, as in `align`.
    let mut out = LBox::default();
    let mut baseline = 0.0;
    let mut baselines = Vec::new();
    let mut prev_descent: Option<f32> = None;
    for (line, start) in lines.into_iter().zip(line_x) {
        if let Some(d) = prev_descent {
            baseline += baseline_distance(d, line.ascent) + JOT;
        } else {
            out.ascent = line.ascent;
        }
        prev_descent = Some(line.descent);
        out.width = out.width.max(start + line.width).max(full);
        out.descent = baseline + line.descent;
        baselines.push(baseline);
        out.append(line, start, baseline);
    }
    (out, baselines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::Item;
    use crate::font::StubFont;
    use crate::parse;

    fn segs(src: &str) -> Vec<Segment> {
        segments(&parse(src).unwrap(), &StubFont::default(), Style::Text)
    }

    fn penalties(src: &str) -> Vec<i32> {
        segs(src).iter().map(|s| s.penalty).collect()
    }

    fn display(src: &str, width: Option<f32>, overflow: Overflow) -> DisplayList {
        layout_display(
            &parse(src).unwrap(),
            &StubFont::default(),
            Style::Display,
            width,
            overflow,
        )
    }

    /// The glyphs of each line, grouped by baseline (scale-1 glyphs only).
    fn lines(dl: &DisplayList) -> Vec<Vec<(char, f32)>> {
        let mut out: Vec<(f32, Vec<(char, f32)>)> = Vec::new();
        for item in &dl.items {
            if let Item::Glyph(g) = item {
                if g.scale != 1.0 {
                    continue;
                }
                match out.iter_mut().find(|(y, _)| (*y - g.y).abs() < 1e-4) {
                    Some((_, line)) => line.push((g.codepoint, g.x)),
                    None => out.push((g.y, vec![(g.codepoint, g.x)])),
                }
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter()
            .map(|(_, mut l)| {
                l.sort_by(|a, b| a.1.total_cmp(&b.1));
                l
            })
            .collect()
    }

    #[test]
    fn inline_breaks_after_top_level_relations_and_operators() {
        // tex.web §761: after Rel (500) and Bin (700); the last can't break.
        assert_eq!(penalties("a+b=c"), [700, 500, 10000]);
        // Not between two relations, not inside a group.
        assert_eq!(penalties(r"a = \leq b"), [500, 10000]);
        assert_eq!(penalties("{a+b}=c"), [500, 10000]);
        // A unary minus is not a binary operator.
        assert_eq!(penalties("-a"), [10000]);
    }

    #[test]
    fn tags_do_not_stop_inline_breaks() {
        // In-line math has no equation numbers; the formula still breaks.
        assert_eq!(penalties(r"a+b \tag{1}"), [700, 10000]);
    }

    #[test]
    fn explicit_penalties_control_inline_breaks() {
        assert_eq!(penalties(r"a \allowbreak b"), [0, 10000]);
        // \nobreak right after an operator removes its break.
        assert_eq!(penalties(r"a + \nobreak b"), [10000]);
        assert_eq!(penalties(r"a \\ b"), [-10000, 10000]);
        assert_eq!(penalties(r"a \goodbreak b \badbreak c"), [-500, 500, 10000]);
        // A penalty before anything has nothing to break.
        assert_eq!(penalties(r"\allowbreak a"), [10000]);
    }

    #[test]
    fn inline_segments_add_up_to_the_unbroken_formula() {
        let whole =
            crate::layout::layout(&parse("a+b=c").unwrap(), &StubFont::default(), Style::Text);
        let parts = segs("a+b=c");
        let total: f32 = parts.iter().map(|s| s.list.width + s.glue_after).sum();
        assert!(
            (total - whole.width).abs() < 1e-5,
            "{total} vs {}",
            whole.width
        );
        // The space after `+` and `=` is glue, not part of the segments.
        let glue: Vec<f32> = parts.iter().map(|s| s.glue_after).collect();
        assert!(glue[0] > 0.0 && glue[1] > 0.0 && glue[2] == 0.0, "{glue:?}");
        // After `+` it is \medmuskip (4/18 em), after `=` \thickmuskip (5/18).
        assert!((glue[0] - 4.0 / 18.0).abs() < 1e-5, "{glue:?}");
        assert!((glue[1] - 5.0 / 18.0).abs() < 1e-5, "{glue:?}");
    }

    #[test]
    fn displays_that_fit_are_not_broken() {
        let src = "a + b = c";
        let natural =
            crate::layout::layout(&parse(src).unwrap(), &StubFont::default(), Style::Display);
        assert_eq!(display(src, Some(100.0), Overflow::Linebreak), natural);
        assert_eq!(display(src, None, Overflow::Linebreak), natural);
    }

    #[test]
    fn displays_break_before_operators_and_align_continuations() {
        // TeXbook chapter 19: continued lines start with the operator; a
        // relation aligns under the first relation, a binary operator goes
        // a \qquad further.
        // Wide enough that the first relation plus a \qquad is under half the
        // width (beyond that the indent falls back to a plain \qquad).
        let dl = display("a = b + c + d + e = f", Some(6.0), Overflow::Linebreak);
        let lines = lines(&dl);
        assert!(lines.len() > 1, "{lines:?}");
        let first_eq = lines[0].iter().find(|(c, _)| *c == '=').unwrap().1;
        for line in &lines[1..] {
            let (op, x) = line[0];
            assert!(op == '=' || op == '+', "line starts with {op}");
            let want = if op == '=' {
                first_eq
            } else {
                first_eq + QQUAD
            };
            assert!((x - want).abs() < 1e-4, "{op} at {x}, want {want}");
        }
        assert!(dl.width <= 6.0 + 1e-4);
    }

    #[test]
    fn displays_prefer_breaking_outside_parentheses() {
        // `x = (a + b)` (4.95 em) fits; breaking inside the parentheses would
        // cost a nesting penalty on top of \binoppenalty and a third line.
        let dl = display("x = (a + b) + c", Some(5.2), Overflow::Linebreak);
        let lines = lines(&dl);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[1][0].0, '+');
        assert!(lines[0].iter().any(|(c, _)| *c == ')'), "{lines:?}");
    }

    #[test]
    fn forced_breaks_apply_without_a_width_and_align_relations() {
        let eq = |l: &Vec<(char, f32)>| l.iter().find(|(c, _)| *c == '=').unwrap().1;
        // Whichever side is wider, the relations line up.
        for src in [r"aa = b \\ c = d", r"a = b \\ cc = d"] {
            let dl = display(src, None, Overflow::Linebreak);
            let rows = lines(&dl);
            assert_eq!(rows.len(), 2, "{src}");
            assert!(
                (eq(&rows[0]) - eq(&rows[1])).abs() < 1e-4,
                "{src}: {rows:?}"
            );
        }
        let dl = display(r"a = b \\ cc = d", None, Overflow::Linebreak);
        // Lines are at least \baselineskip + \jot apart.
        assert!(dl.ascent + dl.descent >= BASELINE_SKIP + JOT);
        // \goodbreak alone does not break when there is no width limit.
        assert_eq!(
            lines(&display(r"a \goodbreak + b", None, Overflow::Linebreak)).len(),
            1
        );
    }

    #[test]
    fn long_displays_break_in_near_linear_time() {
        // A 2000-term sum: every line fits, and the search does constant work
        // per candidate line (it took seconds when each line rescanned for
        // forced breaks).
        let terms: Vec<String> = (0..2000).map(|i| format!("a_{{{i}}}")).collect();
        let src = format!("x = {}", terms.join(" + "));
        let start = std::time::Instant::now();
        let dl = display(&src, Some(6.0), Overflow::Linebreak);
        let elapsed = start.elapsed();
        assert!(dl.width <= 6.0 + 1e-4);
        assert!(lines(&dl).len() > 100);
        assert!(elapsed.as_secs_f32() < 2.0, "{elapsed:?}");
    }

    #[test]
    fn wide_paragraphs_break_in_quadratic_time() {
        // A \vtop as wide as everything: each candidate line's width is
        // found in constant time (it was cubic when each was re-summed).
        let src = format!(r"\vtop{{\hsize=100000em {}a}}", "a+".repeat(2000));
        let start = std::time::Instant::now();
        let dl = display(&src, None, Overflow::Linebreak);
        let elapsed = start.elapsed();
        assert!(dl.width > 0.0);
        assert!(elapsed.as_secs_f32() < 5.0, "{elapsed:?}");
    }

    #[test]
    fn a_wider_discretionary_line_does_not_stop_the_search() {
        // Breaking at `\*` adds a ×, so that line can be too wide where the
        // longer, unbroken one fits.
        let dl = display(r"\vtop{\hsize=1.2em a\*b}", None, Overflow::Linebreak);
        assert_eq!(lines(&dl).len(), 1);
        assert!(!lines(&dl)[0].iter().any(|(c, _)| *c == '×'));
        let dl = display(r"a\*b", Some(1.2), Overflow::Linebreak);
        assert_eq!(lines(&dl).len(), 1, "{:?}", lines(&dl));
    }

    #[test]
    fn a_smaller_last_line_shift_does_not_stop_the_search() {
        // The middle-line shift does not apply to the last line, which can
        // fit where a middle line would not.
        let dl = display(
            r"\begin{indentalign}[0em][10em][0em]{l}a\\b+c\end{indentalign}",
            Some(5.0),
            Overflow::Linebreak,
        );
        assert_eq!(lines(&dl).len(), 2, "{:?}", lines(&dl));
        assert!(dl.ink_right <= 5.0 + 1e-3, "{}", dl.ink_right);
    }

    #[test]
    fn indentalign_after_a_style_or_size_switch() {
        // Switches before the environment still apply to it, and its
        // rules still hold.
        for src in [
            r"\displaystyle\begin{indentalign}{l}a\\b\end{indentalign}",
            r"\large\begin{indentalign}{l}a\\b\end{indentalign}",
        ] {
            let dl = display(src, Some(5.0), Overflow::Linebreak);
            let mut ys: Vec<i32> = dl
                .items
                .iter()
                .filter_map(|i| match i {
                    Item::Glyph(g) => Some((g.y * 1000.0).round() as i32),
                    Item::Rule(_) | Item::Path(_) => None,
                })
                .collect();
            ys.dedup();
            assert_eq!(ys.len(), 2, "{src}: {ys:?}");
        }
        let large = display(
            r"\large\begin{indentalign}{l}a\\b\end{indentalign}",
            Some(5.0),
            Overflow::Linebreak,
        );
        assert!(large.items.iter().all(|i| match i {
            Item::Glyph(g) => (g.scale - 1.2).abs() < 1e-4,
            Item::Rule(_) | Item::Path(_) => true,
        }));
    }

    #[test]
    fn spaces_after_a_break_are_discarded() {
        // TeX discards glue and kerns at the start of a line (tex.web §879),
        // and, like TeX (§851), does not come back to a line once it is
        // overfull.
        let first_x = |dl: &DisplayList| {
            dl.items
                .iter()
                .filter_map(|i| match i {
                    Item::Glyph(g) if g.codepoint == '𝑐' => Some(g.x),
                    _ => None,
                })
                .next()
                .unwrap()
        };
        let dl = display(
            r"\vtop{\hsize=1.2em a\kern1em\allowbreak\kern-1em c}",
            None,
            Overflow::Linebreak,
        );
        assert!(first_x(&dl).abs() < 1e-4, "{}", first_x(&dl));
        // A display line after a break starts without the space either.
        let dl = display(r"a\\\kern1em c", Some(10.0), Overflow::Linebreak);
        assert_eq!(lines(&dl).len(), 2);
        assert!(first_x(&dl).abs() < 1e-4, "{}", first_x(&dl));
        // In-line segments: the space goes with the break, as glue_after.
        let s = segs(r"a\allowbreak\quad b");
        assert_eq!(s.len(), 2);
        assert!((s[0].glue_after - 1.0).abs() < 1e-4, "{}", s[0].glue_after);
        assert!(s[1].list.items.iter().all(|i| match i {
            Item::Glyph(g) => g.x.abs() < 1e-4,
            Item::Rule(_) | Item::Path(_) => true,
        }));
    }

    #[test]
    fn a_break_that_ends_an_inline_formula_stays() {
        // TeX keeps a penalty that ends a math list, so the text after the
        // formula starts a new line after a final \\.
        let ends = |src: &str| {
            let s = segs(src);
            let last = s.last().unwrap();
            (s.len(), last.penalty, last.pre_break.is_some())
        };
        assert_eq!(ends(r"a\\"), (1, -10000, false));
        assert_eq!(ends(r"a+b\\"), (2, -10000, false));
        assert_eq!(ends(r"a\*"), (1, 50, true));
        // Nothing explicit at the end: no break, no space.
        assert_eq!(ends(r"a+"), (1, NO_BREAK, false));
        assert_eq!(segs(r"a\quad")[0].glue_after, 0.0);
    }

    #[test]
    fn trailing_spaces_make_no_line() {
        // Spaces alone after the last break would make an empty line; like
        // TeX, which removes a paragraph's final glue, they make none.
        let height = |src: &str| {
            let dl = display(src, None, Overflow::Linebreak);
            dl.ascent + dl.descent
        };
        let plain = height(r"\vtop{\hsize=1em a}");
        assert!((height(r"\vtop{\hsize=1em a\allowbreak\quad}") - plain).abs() < 1e-4);
        assert!(
            (height(r"\vtop{\hsize=1em a\allowbreak\quad\allowbreak b}") - 2.0 * plain).abs() < 1.0
        );
        let s = segs(r"a\allowbreak\quad");
        // One segment: the text goes on after the formula, so the break
        // and the space before it stay on it.
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].penalty, s[0].glue_after), (0, 1.0));
        let dl = display(r"a + b\allowbreak\quad", Some(1.0), Overflow::Linebreak);
        assert!(lines(&dl).iter().all(|l| !l.is_empty()));
    }

    #[test]
    fn indentalign_shifts_keep_their_unit() {
        // Under \large a 2em shift is 2.4 base em; 20pt stays 2.
        let first_x = |src: &str| {
            let dl = display(src, Some(20.0), Overflow::Linebreak);
            dl.items
                .iter()
                .filter_map(|i| match i {
                    Item::Glyph(g) => Some(g.x),
                    Item::Rule(_) | Item::Path(_) => None,
                })
                .fold(f32::INFINITY, f32::min)
        };
        let em = first_x(r"\large\begin{indentalign}[2em]{l}a\end{indentalign}");
        let pt = first_x(r"\large\begin{indentalign}[20pt]{l}a\end{indentalign}");
        assert!((em - 2.4).abs() < 1e-4, "{em}");
        assert!((pt - 2.0).abs() < 1e-4, "{pt}");
    }

    #[test]
    fn overflow_modes() {
        let src = "a + b + c + d";
        let natural = display(src, None, Overflow::Linebreak);
        let scaled = display(src, Some(natural.width / 2.0), Overflow::Scale);
        assert!((scaled.width - natural.width / 2.0).abs() < 1e-4);
        let kept = display(src, Some(1.0), Overflow::Overflow);
        assert_eq!(kept, natural);
    }
}
