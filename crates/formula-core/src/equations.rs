//! Equation numbers and tags.
//!
//! The commands and environments are those MathJax 4 offers (`tags` option,
//! `\tag`, `\tag*`, `\notag`, `\nonumber`, `\label`, `\ref`, `\eqref`,
//! `equation`, `align`, `gather`, `multline`). Placement follows TeX's
//! `\eqno` / `\leqno` (tex.web §1199–1205): the tag sits at the margin on
//! the equation's baseline. The equation fits beside it if a \quad is left
//! between them; it is then centered, or, if that leaves less than the tag's
//! width between them, centered in the space the tag leaves (which can bring
//! it as close as half a quad). An equation that does not fit beside its tag
//! gets the tag on a line of its own, below (above for tags on the left).
//! Tags are part of their row's height and depth.

use std::collections::{BTreeMap, BTreeSet};

use crate::RenderOptions;
use crate::ast::{EquationKind, Equations, Node, Style, TagSpec};
use crate::display::{DisplayList, IR_VERSION, Tag};
use crate::font::MathFont;
use crate::layout::{Ctx, Ms, finish};
use crate::linebreak::{Overflow, baseline_distance, display_lines, scale};

/// Which displays get automatic equation numbers (MathJax's `tags`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TagMode {
    /// Only explicit `\tag`s.
    #[default]
    None,
    /// The unstarred amsmath environments (`equation`, `align`, `gather`,
    /// `multline`), as LaTeX numbers them.
    Ams,
    /// Also every display without an environment.
    All,
}

/// Which margin equation tags go in (MathJax's `tagSide`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TagSide {
    /// `\eqno`, LaTeX's default.
    #[default]
    Right,
    /// `\leqno`, LaTeX's `leqno` option.
    Left,
}

/// TeX's space between an equation and its number: a quad of the text font.
const QUAD: f32 = 1.0;
/// The margin of `multline`'s first and last lines (amsmath's
/// \multlinegap, MathJax's `multlineIndent`).
const MULTLINE_GAP: f32 = 1.0;

/// The tag one equation gets.
struct Assigned {
    /// What is shown, e.g. `(3)`.
    text: String,
    /// What `\ref` shows, e.g. `3`.
    reference: String,
    number: Option<u32>,
    label: Option<String>,
}

/// Numbers the equations of `eq`, counting on from `counter`.
fn assign(eq: &Equations, mode: TagMode, counter: &mut u32) -> Vec<Option<Assigned>> {
    let auto = match mode {
        TagMode::None => false,
        TagMode::Ams => eq.numbered,
        TagMode::All => eq.numbered || eq.kind == EquationKind::Display,
    };
    eq.tags
        .iter()
        .map(|spec: &TagSpec| {
            if spec.no_tag {
                return None;
            }
            let (text, reference, number) = match &spec.tag {
                Some((tag, true)) => (tag.clone(), tag.clone(), None),
                Some((tag, false)) => (format!("({tag})"), tag.clone(), None),
                None if auto => {
                    *counter += 1;
                    let n = *counter;
                    (format!("({n})"), n.to_string(), Some(n))
                }
                // As in LaTeX, a label without a tag defines nothing.
                None => return None,
            };
            Some(Assigned {
                text,
                reference,
                number,
                label: spec.label.clone(),
            })
        })
        .collect()
}

/// Lays out a displayed formula with its equation numbers and tags, and
/// returns the labels it refers to that are not known.
pub(crate) fn display(
    node: &Node,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> (DisplayList, BTreeSet<String>) {
    // With `tags: all`, a plain display is numbered as an equation.
    let all;
    let eq = match node {
        Node::Equations(eq) => eq.as_ref(),
        other if options.tags == TagMode::All => {
            all = Equations {
                kind: EquationKind::Display,
                numbered: false,
                body: vec![other.clone()],
                tags: vec![TagSpec::default()],
            };
            &all
        }
        other => {
            let ctx = Ctx::with_labels(font, &options.labels);
            let (list, _) = display_lines(
                &ctx,
                other,
                Style::Display,
                options.max_width,
                options.overflow,
            );
            return (list, ctx.take_missing());
        }
    };

    let mut counter = options.equation_counter;
    let tags = assign(eq, options.tags, &mut counter);
    // `\ref` sees the host's labels and this formula's own.
    let mut labels = options.labels.clone();
    for t in tags.iter().flatten() {
        if let Some(label) = &t.label {
            labels.insert(label.clone(), t.reference.clone());
        }
    }
    let ctx = Ctx::with_labels(font, &labels);
    let tag_lists: Vec<Option<(DisplayList, &Assigned)>> = tags
        .iter()
        .map(|t| {
            t.as_ref()
                .map(|t| (finish(ctx.text(&t.text, None, Ms::new(Style::Text))), t))
        })
        .collect();
    let layout = Placement {
        ctx: &ctx,
        options,
        left: options.tag_side == TagSide::Left,
    };
    let list = match (eq.kind, eq.body.as_slice()) {
        (EquationKind::Align | EquationKind::Gather, [Node::Array(array)]) => {
            layout.rows(array, tag_lists)
        }
        (EquationKind::Multline, [Node::Array(array)]) => {
            layout.multline(array, tag_lists.into_iter().next().flatten())
        }
        (_, body) => {
            let row = match body {
                [one] => one.clone(),
                many => Node::Row(many.to_vec()),
            };
            layout.single(&row, tag_lists.into_iter().next().flatten())
        }
    };
    (list, ctx.take_missing())
}

struct Placement<'a> {
    ctx: &'a Ctx<'a>,
    options: &'a RenderOptions,
    left: bool,
}

/// An empty list `width` wide.
fn empty(width: f32) -> DisplayList {
    DisplayList {
        version: IR_VERSION,
        width,
        ascent: 0.0,
        descent: 0.0,
        ink_left: 0.0,
        ink_right: width,
        items: Vec::new(),
        tags: Vec::new(),
        links: Vec::new(),
    }
}

/// Draws `part` into `out` with its origin at `(dx, dy)`.
fn put(out: &mut DisplayList, mut part: DisplayList, dx: f32, dy: f32) {
    for item in &mut part.items {
        item.translate(dx, dy);
    }
    for link in &mut part.links {
        link.x += dx;
        link.y += dy;
    }
    out.ascent = out.ascent.max(part.ascent - dy);
    out.descent = out.descent.max(part.descent + dy);
    out.ink_left = out.ink_left.min(part.ink_left + dx);
    out.ink_right = out.ink_right.max(part.ink_right + dx);
    out.items.append(&mut part.items);
    out.links.append(&mut part.links);
}

/// Draws a tag at `(x, y)` and records it.
fn put_tag(out: &mut DisplayList, (list, t): (DisplayList, &Assigned), x: f32, y: f32) {
    out.tags.push(Tag {
        text: t.text.clone(),
        number: t.number,
        reference: t.reference.clone(),
        label: t.label.clone(),
        x,
        y,
        width: list.width,
    });
    put(out, list, x, y);
}

/// TeX's displacement of an equation `w` wide in a line `z` wide next to a
/// tag `e` wide (tex.web §1202): centered, unless that leaves less than `e`
/// between them; then centered in the space the tag leaves.
fn displacement(z: f32, w: f32, e: f32) -> f32 {
    let d = (z - w) / 2.0;
    let d = if e > 0.0 && d < 2.0 * e {
        (z - w - e) / 2.0
    } else {
        d
    };
    d.max(0.0)
}

/// Rounding slack when comparing widths.
const EPS: f32 = 1e-4;

impl Placement<'_> {
    /// Where an equation `w` wide starts in a line `z` wide next to a tag
    /// `e` wide (0 when the tag has its own line). TeX's displacement, which
    /// `\leqno` mirrors. Without a width there is nothing to center in: the
    /// line is the equation, a quad and the tag.
    fn start(&self, z: f32, w: f32, e: f32) -> f32 {
        if self.options.max_width.is_none() {
            return if self.left && e > 0.0 { e + QUAD } else { 0.0 };
        }
        let d = displacement(z, w, e);
        if self.left && e > 0.0 {
            (z - w - d).max(0.0)
        } else {
            d
        }
    }

    /// `equation`, or a display with `\tag`: one tag on the first line's
    /// baseline. Line breaking leaves room for the tag; if the equation
    /// still does not fit beside it, the tag gets a line of its own.
    fn single(&self, body: &Node, tag: Option<(DisplayList, &Assigned)>) -> DisplayList {
        let o = self.options;
        let lines = |width| display_lines(self.ctx, body, Style::Display, width, o.overflow);
        let Some(tag) = tag else {
            return lines(o.max_width).0;
        };
        let e = tag.0.width;
        let q = e + QUAD;
        // No room at all beside the tag: it goes on its own line at once,
        // rather than breaking or scaling to a width of zero or less.
        let beside = o.max_width.map(|z| z - q);
        let (mut content, mut baselines, mut own_line) = match beside {
            Some(w) if w <= EPS => (empty(0.0), Vec::new(), true),
            _ => {
                let (c, b) = lines(beside);
                let own = o.max_width.is_some_and(|z| c.width + q > z + EPS);
                (c, b, own)
            }
        };
        if own_line {
            (content, baselines) = lines(o.max_width);
        }
        own_line = own_line && o.max_width.is_some();
        let w = content.width;
        let z = o.max_width.unwrap_or(w + q);
        let (tag_ascent, tag_descent) = (tag.0.ascent, tag.0.descent);
        let mut out = empty(z);
        let x = self.start(z, w, if own_line { 0.0 } else { e });
        let (first_ascent, last, last_depth) = {
            let last = baselines.last().copied().unwrap_or(0.0);
            (content.ascent, last, content.descent - last)
        };
        put(&mut out, content, x, 0.0);
        let (tag_x, tag_y) = match (self.left, own_line) {
            (false, false) => (z - e, 0.0),
            (true, false) => (0.0, 0.0),
            // On a line of its own: below the last line, flush right, or
            // above the first, flush left.
            (false, true) => (z - e, last + baseline_distance(last_depth, tag_ascent)),
            (true, true) => (0.0, -baseline_distance(tag_descent, first_ascent)),
        };
        put_tag(&mut out, tag, tag_x, tag_y);
        out
    }

    /// The factor to scale content `natural` wide by to fit `avail`, with
    /// `Overflow::Scale` and a width; 1 otherwise.
    fn fit(&self, natural: f32, avail: f32) -> f32 {
        let scaling = self.options.overflow == Overflow::Scale && self.options.max_width.is_some();
        if scaling && natural > avail && avail > EPS {
            avail / natural
        } else {
            1.0
        }
    }

    /// `align` and `gather`: a tag per row, on its baseline.
    fn rows(
        &self,
        array: &crate::ast::Array,
        tags: Vec<Option<(DisplayList, &Assigned)>>,
    ) -> DisplayList {
        let o = self.options;
        let ms = Ms::new(Style::Display);
        let (b, rows) = self.ctx.array_rows(array, ms);
        let natural = b.width;
        if tags.iter().all(Option::is_none) {
            let k = o.max_width.map_or(1.0, |z| self.fit(natural, z));
            return scale(finish(b), k);
        }
        let e = tags
            .iter()
            .flatten()
            .map(|(l, _)| l.width)
            .fold(0.0, f32::max);
        let q = e + QUAD;
        // Scaling makes the equation fit beside its tags, unless they leave
        // no room at all.
        let own_line = o.max_width.is_some_and(|z| {
            if o.overflow == Overflow::Scale {
                z - q <= EPS
            } else {
                natural + q > z + EPS
            }
        });
        let k = o
            .max_width
            .map_or(1.0, |z| self.fit(natural, if own_line { z } else { z - q }));
        let extent = |i: usize| {
            tags[i]
                .as_ref()
                .map_or((0.0, 0.0), |(t, _)| (t.ascent, t.descent))
        };
        // Room between the rows for the tags, which are not scaled: on lines
        // of their own, or beside rows they are taller or deeper than.
        let n = rows.len();
        let mut spaced = array.clone();
        spaced.extra_gaps.resize(n, 0.0);
        let mut offsets = vec![0.0; n];
        for (i, row) in rows.iter().enumerate() {
            if tags[i].is_none() {
                continue;
            }
            let (ta, td) = extent(i);
            let (ra, rd) = (row.ascent * k, row.descent * k);
            if own_line && self.left {
                let skip = baseline_distance(td, ra);
                offsets[i] = -skip;
                if i > 0 {
                    spaced.extra_gaps[i - 1] += (skip - ra + ta) / k;
                }
            } else if own_line {
                let skip = baseline_distance(rd, ta);
                offsets[i] = skip;
                spaced.extra_gaps[i] += (skip - rd + td) / k;
            } else {
                if i > 0 {
                    spaced.extra_gaps[i - 1] += (ta - ra).max(0.0) / k;
                }
                if i + 1 < n {
                    spaced.extra_gaps[i] += (td - rd).max(0.0) / k;
                }
            }
        }
        let moved = spaced
            .extra_gaps
            .iter()
            .zip(array.extra_gaps.iter().chain(std::iter::repeat(&0.0)))
            .any(|(a, b)| a != b);
        let (b, rows) = if moved {
            self.ctx.array_rows(&spaced, ms)
        } else {
            (b, rows)
        };
        let content = scale(finish(b), k);
        let w = content.width;
        let z = o.max_width.unwrap_or(w + q);
        let x = self.start(z, w, if own_line { 0.0 } else { e });
        let mut out = empty(z);
        put(&mut out, content, x, 0.0);
        for ((row, offset), tag) in rows.iter().zip(offsets).zip(tags) {
            let Some(tag) = tag else { continue };
            let tag_x = if self.left { 0.0 } else { z - tag.0.width };
            put_tag(&mut out, tag, tag_x, row.baseline * k + offset);
        }
        out
    }

    /// `multline`: the first line flush left, the last flush right (a
    /// \multlinegap from the margins), the others centered; the tag on the
    /// last line (the first for tags on the left).
    fn multline(
        &self,
        array: &crate::ast::Array,
        tag: Option<(DisplayList, &Assigned)>,
    ) -> DisplayList {
        let o = self.options;
        let ms = Ms::new(Style::Display);
        let mut lines: Vec<DisplayList> = array
            .rows
            .iter()
            .map(|row| finish(self.ctx.node(&row[0], ms)))
            .collect();
        let n = lines.len();
        let e = tag.as_ref().map_or(0.0, |(l, _)| l.width);
        let q = e + QUAD;
        let has_tag = tag.is_some();
        // The \multlinegap, but at most a quarter of a narrow line, so the
        // lines always keep some room.
        let gap = o
            .max_width
            .map_or(MULTLINE_GAP, |z| MULTLINE_GAP.min(z / 4.0));
        // Space before the first line and after the last.
        let lead = if has_tag && self.left {
            q.max(gap)
        } else {
            gap
        };
        let trail = if has_tag && !self.left {
            q.max(gap)
        } else {
            gap
        };
        let margins = |i: usize, lead: f32, trail: f32| match i {
            0 if n == 1 => lead + trail,
            0 => lead + gap,
            i if i == n - 1 => gap + trail,
            _ => 2.0 * gap,
        };
        // The tagged line, if it does not fit beside the tag (scaling makes
        // it fit, unless the tag leaves no room at all).
        let tagged = if self.left { 0 } else { n - 1 };
        let own_line = has_tag
            && o.max_width.is_some_and(|z| {
                let room = z - margins(tagged, lead, trail);
                if o.overflow == Overflow::Scale {
                    room <= EPS
                } else {
                    lines[tagged].width > room + EPS
                }
            });
        let (lead, trail) = if own_line { (gap, gap) } else { (lead, trail) };
        // With Overflow::Scale, every line shrinks by the same factor until
        // the widest fits between its margins.
        let k = o.max_width.map_or(1.0, |z| {
            (0..n)
                .map(|i| self.fit(lines[i].width, z - margins(i, lead, trail)))
                .fold(1.0, f32::min)
        });
        if k < 1.0 {
            lines = lines.into_iter().map(|l| scale(l, k)).collect();
        }
        // A tag taller (deeper) than its line pushes the line before (after)
        // it away, as in `align`.
        let (_, mut rows) = self.ctx.array_rows(array, ms);
        if let (Some((t, _)), false) = (&tag, own_line) {
            let mut spaced = array.clone();
            spaced.extra_gaps.resize(n, 0.0);
            let push = if self.left {
                (n > 1).then(|| (0, t.descent - rows[0].descent * k))
            } else {
                (n > 1).then(|| (n - 2, t.ascent - rows[n - 1].ascent * k))
            };
            if let Some((index, by)) = push.filter(|(_, by)| *by > 0.0) {
                spaced.extra_gaps[index] += by / k;
                rows = self.ctx.array_rows(&spaced, ms).1;
            }
        }
        let need = lines
            .iter()
            .enumerate()
            .map(|(i, l)| l.width + margins(i, lead, trail))
            .fold(0.0, f32::max);
        let z = o.max_width.unwrap_or(need);
        let mut out = empty(z);
        for (i, (line, row)) in lines.into_iter().zip(&rows).enumerate() {
            let w = line.width;
            let x = match i {
                0 => lead,
                i if i == n - 1 => z - trail - w,
                _ => (z - w) / 2.0,
            };
            put(&mut out, line, x.max(0.0), row.baseline * k);
        }
        if let Some(tag) = tag {
            let row = rows[tagged];
            let (baseline, ascent, descent) = (row.baseline * k, row.ascent * k, row.descent * k);
            let (x, y) = match (self.left, own_line) {
                (false, false) => (z - e, baseline),
                (true, false) => (0.0, baseline),
                (false, true) => (z - e, baseline + baseline_distance(descent, tag.0.ascent)),
                (true, true) => (0.0, baseline - baseline_distance(tag.0.descent, ascent)),
            };
            put_tag(&mut out, tag, x, y);
        }
        out
    }
}

/// The labels a laid-out formula defines, and what `\ref` shows for them.
pub(crate) fn defined_labels(list: &DisplayList) -> BTreeMap<String, String> {
    list.tags
        .iter()
        .filter_map(|t| t.label.clone().map(|l| (l, t.reference.clone())))
        .collect()
}
