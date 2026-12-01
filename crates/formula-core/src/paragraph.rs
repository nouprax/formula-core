//! Paragraphs of text, as in `\parbox` and `p{...}` columns: words broken
//! into justified lines with TeX's paragraph algorithm (TeXbook chapter 14,
//! tex.web §813–890), without hyphenation.
//!
//! The interword glue is the font's space with TeX's proportions for cmr10
//! (stretch 1/2, shrink 1/3 of the space). Lines are justified except the
//! last of the paragraph and the one before a `\\`, which end with
//! `\parfillskip`-like fill. Math in `$...$` breaks where in-line math
//! breaks. LaTeX's \tolerance (200) bounds the first pass; if no set of
//! lines meets it, any badness is allowed, and overfull lines come last.

use crate::ast::{Node, Text, TextPiece};
use crate::layout::{Ctx, LBox, Ms};
use crate::linebreak::{FORCE_BREAK, NO_BREAK};
use crate::linebreak::{SegmentBox, segment_boxes_with};

/// The character `~` becomes in text: a space no line breaks at.
pub(crate) const NO_BREAK_SPACE: char = '\u{a0}';
use crate::variants::Variant;

/// LaTeX's \tolerance.
const TOLERANCE: f32 = 200.0;
/// TeX's \linepenalty.
const LINE_PENALTY: f32 = 10.0;
/// TeX's inf_bad: the badness of a line that cannot stretch enough.
const INF_BAD: f32 = 10000.0;
/// Plain TeX's \doublehyphendemerits and \finalhyphendemerits.
const DOUBLE_HYPHEN_DEMERITS: f64 = 10000.0;
const FINAL_HYPHEN_DEMERITS: f64 = 5000.0;

/// An item of a paragraph's horizontal list.
enum Item {
    Box(LBox),
    /// Glue: natural width, stretch and shrink, and whether a line may
    /// break at it (not at `~`, nor inside math, which breaks at its
    /// penalties).
    Glue {
        width: f32,
        stretch: f32,
        shrink: f32,
        breakable: bool,
    },
    /// A place to break, with its penalty (inside math), and what ends the
    /// line if it breaks there (the × of `\*`).
    Penalty(i32, Option<LBox>),
}

/// Breaks `text` (text mode, with `$...$` math) into lines `width` wide.
pub(crate) async fn text_lines(
    ctx: &Ctx<'_>,
    text: &[Text],
    variant: Option<Variant>,
    style: Ms,
    width: f32,
) -> Vec<LBox> {
    let mut lines = Vec::new();
    for group in text {
        // A forced break in math (`\break`) ends a justified line; a `\\`
        // ends one filled with \parfillskip, like the end of the paragraph.
        let items = items(ctx, group, variant, style).await;
        set_lines(items, width, &mut lines);
    }
    lines
}

/// Adds the lines of a paragraph's `items`, broken `width` wide, to
/// `lines` (kept out of [`text_lines`], whose frame is on the stack while
/// the items are laid out).
fn set_lines(mut items: Vec<Item>, width: f32, lines: &mut Vec<LBox>) {
    let mut pieces = Vec::new();
    while let Some(k) = items
        .iter()
        .position(|i| matches!(i, Item::Penalty(p, _) if *p <= FORCE_BREAK))
    {
        let rest = items.split_off(k + 1);
        items.pop();
        pieces.push(std::mem::replace(&mut items, rest));
    }
    pieces.push(items);
    let n = pieces.len();
    for (k, mut piece) in pieces.into_iter().enumerate() {
        // What follows a break is discarded up to the next box (tex.web
        // §879).
        let start = line_start(&piece, 0);
        piece.drain(..start);
        // Nothing between two breaks is still a line, an empty one, as
        // TeX sets it.
        let set = justify(piece, width, k + 1 == n);
        if set.is_empty() {
            lines.push(LBox::default());
        }
        lines.extend(set);
    }
}

/// `text` split at `\\` and `\newline` outside math (in text groups too):
/// lines that end where the author ended them.
pub(crate) fn forced_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0, 0);
    // The brace depth math began at: a `$` in braces within it does not
    // end it (MathJax's internalMath).
    let mut math: Option<i32> = None;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                let rest = &text[i + 1..];
                let newline = rest.starts_with("newline")
                    && !rest[7..].starts_with(|c: char| c.is_ascii_alphabetic());
                // A group in text does not keep a line from ending; math
                // does.
                if math.is_none() && (rest.starts_with('\\') || newline) {
                    out.push(&text[start..i]);
                    i += if newline { 8 } else { 2 };
                    start = i;
                    continue;
                }
                // An escaped character or a command name.
                i += 1 + rest.chars().next().map_or(0, char::len_utf8);
                continue;
            }
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'$' if math.is_none() => math = Some(depth),
            b'$' if math == Some(depth) => math = None,
            _ => {}
        }
        i += 1;
    }
    out.push(&text[start..]);
    out
}

/// The paragraph's items: words, interword glue, and math cut at its
/// in-line break points.
async fn items(ctx: &Ctx<'_>, text: &Text, variant: Option<Variant>, style: Ms) -> Vec<Item> {
    let s = ctx.scale(style);
    let space = ctx.plain_text(" ", None, s).width;
    let mut items = Vec::new();
    // Space before the next box, and whether a line may break there.
    let mut pending_glue: Option<bool> = None;
    for part in &text.parts {
        match part {
            TextPiece::Plain(t) => {
                let mut word = String::new();
                for ch in t.chars() {
                    if ch.is_whitespace() {
                        if !word.is_empty() {
                            let b = ctx.plain_text(&word, variant, s);
                            push_box(&mut items, b, &mut pending_glue, space);
                            word.clear();
                        }
                        // Spaces run together; a `~` among them ties.
                        let tie = ch == NO_BREAK_SPACE;
                        pending_glue = Some(!tie && pending_glue.unwrap_or(true));
                    } else {
                        word.push(ch);
                    }
                }
                if !word.is_empty() {
                    let b = ctx.plain_text(&word, variant, s);
                    push_box(&mut items, b, &mut pending_glue, space);
                }
            }
            TextPiece::Math(node) => {
                math_items(ctx, node, style, space, &mut items, &mut pending_glue).await;
            }
        }
    }
    items
}

/// Interword glue, `space` wide, where a line may break if `breakable`.
fn glue(breakable: bool, space: f32) -> Item {
    Item::Glue {
        width: space,
        stretch: space / 2.0,
        shrink: space / 3.0,
        breakable,
    }
}

/// Adds the box `b` to `items`, after the glue `pending` (of `space`), if
/// any and not at the start.
fn push_box(items: &mut Vec<Item>, b: LBox, pending: &mut Option<bool>, space: f32) {
    if let Some(breakable) = pending.take()
        && !items.is_empty()
    {
        items.push(glue(breakable, space));
    }
    items.push(Item::Box(b));
}

/// Adds the items of the math `node` in a paragraph in `style` (its spaces
/// `space` wide) to `items`, after the glue `pending_glue`: the math cut at
/// its in-line break points.
async fn math_items(
    ctx: &Ctx<'_>,
    node: &Node,
    style: Ms,
    space: f32,
    items: &mut Vec<Item>,
    pending_glue: &mut Option<bool>,
) {
    let math_style = ctx.text_math_style(style);
    let list = match node {
        Node::Row(nodes, _) => nodes.as_slice(),
        other => std::slice::from_ref(other),
    };
    let Some(list) = lead_items(ctx, list, math_style, space, items, pending_glue).await else {
        return;
    };
    // It goes on after the math: a break that ends it stays.
    let (segments, _) = segment_boxes_with(ctx, &list, math_style, true).await;
    push_segments(segments, space, items, pending_glue);
}

/// The math `list` in a paragraph, after `items`: penalties and spaces that
/// start it, in `math_style`, are added to `items` (after `pending_glue`,
/// of `space`) as breaks after the text and glue such a break discards
/// (tex.web §879), in their order, as in TeX's list (at the start of the
/// paragraph they break nothing). The rest of the list, `None` if nothing
/// is left of it.
async fn lead_items<'n>(
    ctx: &Ctx<'_>,
    list: &'n [Node],
    math_style: Ms,
    space: f32,
    items: &mut Vec<Item>,
    pending_glue: &mut Option<bool>,
) -> Option<std::borrow::Cow<'n, [Node]>> {
    if items.is_empty() {
        return Some(list.into());
    }
    // Style, size and color switches among them still apply to the rest
    // of the math, and do not end the run.
    let switch = |n: &Node| {
        matches!(
            n,
            Node::StyleSwitch(_, _) | Node::SizeSwitch(_, _) | Node::ColorSwitch(_, _)
        )
    };
    let lead = list
        .iter()
        .take_while(|n| {
            switch(n)
                || matches!(
                    n,
                    Node::Penalty(_, _) | Node::Space(_, _) | Node::Kern(_, _)
                )
        })
        .count();
    if !list[..lead]
        .iter()
        .any(|n| matches!(n, Node::Penalty(_, _)))
    {
        return Some(list.into());
    }
    if let Some(breakable) = pending_glue.take() {
        items.push(glue(breakable, space));
    }
    for node in &list[..lead] {
        match node {
            Node::Penalty(p, _) if *p < NO_BREAK => {
                items.push(Item::Penalty(*p, None));
            }
            Node::Penalty(_, _) => {}
            n if switch(n) => {}
            space => items.push(Item::Glue {
                width: ctx.node(space, math_style).await.width,
                stretch: 0.0,
                shrink: 0.0,
                breakable: false,
            }),
        }
    }
    let rest: Vec<Node> = list[..lead]
        .iter()
        .filter(|n| switch(n))
        .chain(&list[lead..])
        .cloned()
        .collect();
    // Nothing left of it: no box, which would keep a break from discarding
    // what follows (in TeX the math's own boundary nodes are discarded with
    // it).
    if rest.iter().all(|n| n.class().is_none()) {
        return None;
    }
    Some(rest.into())
}

/// Adds the `segments` of math in a paragraph to `items`, after the glue
/// `pending_glue` (of `space`).
fn push_segments(
    segments: Vec<SegmentBox>,
    space: f32,
    items: &mut Vec<Item>,
    pending_glue: &mut Option<bool>,
) {
    let n = segments.len();
    for (k, seg) in segments.into_iter().enumerate() {
        push_box(items, seg.b, pending_glue, space);
        if seg.penalty < NO_BREAK {
            items.push(Item::Penalty(seg.penalty, seg.pre_break));
        }
        if k + 1 < n || seg.glue_after != 0.0 {
            items.push(Item::Glue {
                width: seg.glue_after,
                stretch: 0.0,
                shrink: 0.0,
                breakable: false,
            });
        }
    }
}

/// Where a line from break `a` starts: after the glue and penalties that
/// follow a break (tex.web §879).
fn line_start(items: &[Item], a: usize) -> usize {
    let mut i = a;
    while i < items.len() && !matches!(items[i], Item::Box(_)) {
        i += 1;
    }
    i
}

/// TeX's paragraph algorithm: the lines of `items`, `width` wide, the last
/// at its natural width if `fill_last` (\parfillskip), else justified.
fn justify(items: Vec<Item>, width: f32, fill_last: bool) -> Vec<LBox> {
    let n = items.len();
    if n == 0 {
        return Vec::new();
    }
    // Prefix sums of width, stretch and shrink.
    let (mut w, mut y, mut z) = (
        vec![0.0f32; n + 1],
        vec![0.0f32; n + 1],
        vec![0.0f32; n + 1],
    );
    for (i, item) in items.iter().enumerate() {
        let (iw, iy, iz) = match item {
            Item::Box(b) => (b.width, 0.0, 0.0),
            Item::Glue {
                width,
                stretch,
                shrink,
                ..
            } => (*width, *stretch, *shrink),
            Item::Penalty(..) => (0.0, 0.0, 0.0),
        };
        w[i + 1] = w[i] + iw;
        y[i + 1] = y[i] + iy;
        z[i + 1] = z[i] + iz;
    }
    // Break candidates: glue after a box, penalties; and the end.
    let mut breaks: Vec<(usize, i32)> = vec![(0, 0)];
    for (i, item) in items.iter().enumerate() {
        match item {
            Item::Glue {
                breakable: true, ..
            } if i > 0 && matches!(items[i - 1], Item::Box(_)) => {
                breaks.push((i, 0));
            }
            Item::Penalty(p, _) if *p < NO_BREAK => breaks.push((i, *p)),
            _ => {}
        }
    }
    breaks.push((n, 0));
    let m = breaks.len();
    // The width of what a break at each place adds to the end of its line
    // (a discretionary's pre-break material), if any: such a break is
    // "flagged" (TeX's hyphenated lines).
    let pre: Vec<Option<f32>> = breaks
        .iter()
        .map(|&(i, _)| match items.get(i) {
            Some(Item::Penalty(_, Some(b))) => Some(b.width),
            _ => None,
        })
        .collect();
    // Where the line after each break starts.
    let starts: Vec<usize> = breaks
        .iter()
        .enumerate()
        .map(|(k, &(i, _))| if k == 0 { 0 } else { line_start(&items, i) })
        .collect();

    // Where the line from break `a` to break `b` starts. The penalties and
    // glue after a break are discarded up to the next box, but not past a
    // break that is chosen too (tex.web §879, "the anomalous case"): the
    // line between two such breaks is empty.
    let line_from = |a: usize, b: usize| starts[a].min(breaks[b].0);

    // The adjustment ratio and badness of a line from break `a` to `b`.
    let fit = |a: usize, b: usize| -> (f32, f32) {
        let start = line_from(a, b);
        let end = breaks[b].0;
        if start >= end {
            // An empty line: underfull, as TeX finds it, unless it ends the
            // paragraph (\parfillskip).
            return if b == m - 1 && fill_last {
                (0.0, 0.0)
            } else {
                (f32::INFINITY, INF_BAD)
            };
        }
        let nat = w[end] - w[start] + pre[b].unwrap_or(0.0);
        let (st, sh) = (y[end] - y[start], z[end] - z[start]);
        let last = b == m - 1 && fill_last;
        if nat <= width {
            if last {
                // \parfillskip: the last line is set at its natural width.
                return (0.0, 0.0);
            }
            if st <= 0.0 {
                return (f32::INFINITY, INF_BAD);
            }
            let r = (width - nat) / st;
            (r, (100.0 * r.powi(3)).min(INF_BAD))
        } else {
            if sh <= 0.0 {
                return (f32::NEG_INFINITY, f32::INFINITY);
            }
            let r = (width - nat) / sh;
            if r < -1.0 {
                return (r, f32::INFINITY);
            }
            (r, (100.0 * (-r).powi(3)).min(INF_BAD))
        }
    };

    let search = |tolerance: f32, allow_overfull: bool| -> Option<Vec<usize>> {
        let mut best: Vec<(f64, usize)> = vec![(f64::INFINITY, 0); m];
        best[0] = (0.0, 0);
        for a in 0..m - 1 {
            if !best[a].0.is_finite() {
                continue;
            }
            for b in a + 1..m {
                let (_, badness) = fit(a, b);
                let overfull = badness.is_infinite();
                // Later lines are only wider, unless what overflows is a
                // discretionary's material, which they leave out.
                let stop = overfull && pre[b].is_none();
                if overfull && !allow_overfull {
                    if stop {
                        break;
                    }
                    continue;
                }
                if !overfull && badness > tolerance {
                    continue;
                }
                let p = breaks[b].1 as f32;
                let mut d = f64::from((LINE_PENALTY + badness.min(INF_BAD)).powi(2));
                if b < m - 1 && p > 0.0 {
                    d += f64::from(p * p);
                } else if b < m - 1 && p < 0.0 {
                    d -= f64::from(p * p);
                }
                // Plain TeX's \doublehyphendemerits and \finalhyphendemerits
                // (tex.web §859).
                if pre[a].is_some() && pre[b].is_some() {
                    d += DOUBLE_HYPHEN_DEMERITS;
                }
                if b == m - 1 && pre[a].is_some() {
                    d += FINAL_HYPHEN_DEMERITS;
                }
                if overfull {
                    // A last resort: by how much it sticks out.
                    let start = line_from(a, b);
                    let excess = w[breaks[b].0] - w[start] + pre[b].unwrap_or(0.0) - z[breaks[b].0]
                        + z[start]
                        - width;
                    d += 1e9 * f64::from(excess.max(0.0));
                }
                if best[a].0 + d < best[b].0 {
                    best[b] = (best[a].0 + d, a);
                }
                if stop {
                    break;
                }
            }
        }
        if !best[m - 1].0.is_finite() {
            return None;
        }
        let mut cuts = vec![m - 1];
        let mut b = m - 1;
        while b > 0 {
            b = best[b].1;
            cuts.push(b);
        }
        cuts.reverse();
        Some(cuts)
    };
    let cuts = search(TOLERANCE, false)
        .or_else(|| search(INF_BAD, false))
        .or_else(|| search(INF_BAD, true))
        .unwrap_or_else(|| (0..m).collect());

    // Set each line, justified with its adjustment ratio.
    let mut items: Vec<Option<Item>> = items.into_iter().map(Some).collect();
    cuts.windows(2)
        .map(|c| {
            let (a, b) = (c[0], c[1]);
            let (r, _) = fit(a, b);
            let r = if r.is_finite() { r.max(-1.0) } else { 0.0 };
            let start = line_from(a, b);
            let end = breaks[b].0;
            let mut line = LBox::default();
            for item in items[start..end].iter_mut() {
                match item.take() {
                    Some(Item::Box(bx)) => {
                        let at = line.width;
                        line.ascent = line.ascent.max(bx.ascent);
                        line.descent = line.descent.max(bx.descent);
                        line.width += bx.width;
                        line.append(bx, at, 0.0);
                    }
                    Some(Item::Glue {
                        width,
                        stretch,
                        shrink,
                        ..
                    }) => {
                        line.width += width + if r >= 0.0 { r * stretch } else { r * shrink };
                    }
                    Some(Item::Penalty(..)) | None => {}
                }
            }
            // The discretionary's material at the end of a line broken there.
            if let Some(Some(Item::Penalty(_, Some(bx)))) = items.get_mut(end).map(Option::take) {
                let at = line.width;
                line.ascent = line.ascent.max(bx.ascent);
                line.descent = line.descent.max(bx.descent);
                line.width += bx.width;
                line.append(bx, at, 0.0);
            }
            line
        })
        .collect()
}
