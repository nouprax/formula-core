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

use crate::ast::Span;
use std::collections::{BTreeMap, BTreeSet};

use crate::RenderOptions;
use crate::ast::{
    Array, ColumnAlign, EquationKind, Equations, Node, PairSpacing, Style, TagForm, TagSpec, Text,
};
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
    /// The tag form it is shown in (none for `\tag*`, shown as given).
    form: Option<TagForm>,
    /// The tag: its number, or the text of its `\tag`.
    tag: Text,
    /// What `\ref` shows, e.g. `3`.
    reference: String,
    number: Option<u32>,
    label: Option<String>,
    /// amsmath's `\raisetag`: how far up the tag moves on a line of its
    /// own (em).
    raise: f32,
}

/// How a formula's equations are tagged, as its parse left it: the tag
/// form in effect after it (for a display numbered by `tags: all` without
/// an environment), tagformat's `number` template, and the margin the tags
/// go in (`RenderOptions::tag_side`, or what setoptions'
/// `\setOptions{tagSide=...}` made it).
#[derive(Debug, Clone, Default)]
pub(crate) struct Tagging {
    pub form: TagForm,
    pub number: Option<String>,
    pub side: TagSide,
}

/// Numbers the equations of `eq`, counting on from `counter`, each number
/// in the `number` template (tagformat's `formatNumber`).
fn assign(
    eq: &Equations,
    mode: TagMode,
    counter: &mut u32,
    number: Option<&str>,
) -> Vec<Option<Assigned>> {
    let auto = match mode {
        TagMode::None => false,
        TagMode::Ams => eq.numbered,
        TagMode::All => eq.numbered || eq.kind == EquationKind::Display,
    };
    // `subnumcases`: one number for its rows, taken at the first row
    // numbered automatically, and a letter for each such row.
    let mut letter = 0u8;
    eq.tags
        .iter()
        .enumerate()
        .map(|(i, spec): (usize, &TagSpec)| {
            let form = eq.tag_forms.get(i).cloned().unwrap_or_default();
            if spec.no_tag {
                return None;
            }
            let (text, tag, number) = match &spec.tag {
                Some((tag, true)) => (tag.source.clone(), tag.clone(), None),
                Some((tag, false)) => (form.apply(&tag.source), tag.clone(), None),
                None if auto && eq.sub_numbered => {
                    if letter == 0 {
                        *counter += 1;
                    }
                    letter = letter.saturating_add(1);
                    let n = *counter;
                    // cases.sty's `\theequation`: the parent's number, as
                    // tagformat's `number` writes it, then the letter.
                    let parent = crate::tex::tagformat::configuration::format_number(number, n);
                    let tag = Text::plain(&format!("{parent}{}", sub_letter(letter)));
                    (form.apply(&tag.source), tag, Some(n))
                }
                None if auto => {
                    *counter += 1;
                    let n = *counter;
                    let tag = Text::plain(&crate::tex::tagformat::configuration::format_number(
                        number, n,
                    ));
                    (form.apply(&tag.source), tag, Some(n))
                }
                // As in LaTeX, a label without a tag defines nothing.
                None => return None,
            };
            let form = match &spec.tag {
                Some((_, true)) => None,
                _ => Some(form),
            };
            let reference = tag.source.clone();
            Some(Assigned {
                text,
                form,
                tag,
                reference,
                number,
                label: spec.label.clone(),
                raise: spec.raise.map_or(0.0, |l| l.em),
            })
        })
        .collect()
}

/// LaTeX's `\alph`: the `n`th letter (from 1), as `subequations` letters
/// its equations; past `z`, what MathJax's `String.fromCharCode(0x60 + n)`
/// gives.
fn sub_letter(n: u8) -> char {
    char::from_u32(0x60 + u32::from(n)).unwrap_or('?')
}

/// Lays out a displayed formula with its equation numbers and tags, and
/// returns the labels it refers to that are not known.
/// `tagging` is how the parse left the tags (see [`Tagging`]).
pub(crate) fn display(
    node: &Node,
    font: &dyn MathFont,
    options: &RenderOptions,
    labels: &BTreeMap<String, String>,
    tagging: &Tagging,
) -> (DisplayList, BTreeSet<String>) {
    // With `tags: all`, a plain display is numbered as an equation.
    let all;
    let eq = match node {
        Node::Equations(eq, _) => eq.as_ref(),
        other if options.tags == TagMode::All => {
            all = Equations {
                kind: EquationKind::Display,
                numbered: false,
                body: vec![other.clone()],
                tags: vec![TagSpec::default()],
                spacing: PairSpacing::Natural,
                tags_left: false,
                shoves: Vec::new(),
                tag_forms: vec![tagging.form.clone()],
                sub_numbered: false,
            };
            &all
        }
        other => {
            let ctx = Ctx::with_labels(font, labels);
            let (list, _) = ctx.run(display_lines(
                &ctx,
                other,
                Style::Display,
                options.max_width,
                options.overflow,
            ));
            return (list, ctx.take_missing());
        }
    };

    let mut counter = options.equation_counter;
    let tags = assign(eq, options.tags, &mut counter, tagging.number.as_deref());
    // `\ref` sees the host's labels and this formula's own.
    let own: BTreeMap<String, String> = tags
        .iter()
        .flatten()
        .filter_map(|t| Some((t.label.clone()?, t.reference.clone())))
        .collect();
    let ctx = Ctx::with_own_labels(font, labels, &own);
    let list = ctx.run(async {
        let mut tag_lists: Vec<Option<(DisplayList, &Assigned)>> = Vec::with_capacity(tags.len());
        for t in &tags {
            tag_lists.push(match t {
                Some(t) => {
                    let style = Ms::new(Style::Text);
                    let tag = match &t.form {
                        Some(form) => ctx.tag_text(form, &t.tag, style).await,
                        None => ctx.text(&t.tag, None, style).await,
                    };
                    Some((finish(tag), t))
                }
                None => None,
            });
        }
        let layout = Placement {
            ctx: &ctx,
            options,
            left: tagging.side == TagSide::Left || eq.tags_left,
        };
        match (eq.kind, eq.body.as_slice()) {
            (EquationKind::Align, [Node::Array(array, _)])
                if options.max_width.is_some() && eq.spacing != PairSpacing::Natural =>
            {
                layout.align_rows(array, eq.spacing, tag_lists).await
            }
            (EquationKind::Align | EquationKind::Gather, [Node::Array(array, _)]) => {
                layout.rows(array, tag_lists).await
            }
            (EquationKind::Multline, [Node::Array(array, _)]) => {
                layout
                    .multline(array, &eq.shoves, tag_lists.into_iter().next().flatten())
                    .await
            }
            (_, body) => {
                let row = match body {
                    [one] => one.clone(),
                    many => Node::Row(many.to_vec(), Span::NONE),
                };
                layout
                    .single(&row, tag_lists.into_iter().next().flatten())
                    .await
            }
        }
    });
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
    async fn single(&self, body: &Node, tag: Option<(DisplayList, &Assigned)>) -> DisplayList {
        let o = self.options;
        let lines = |width| display_lines(self.ctx, body, Style::Display, width, o.overflow);
        let Some(tag) = tag else {
            return lines(o.max_width).await.0;
        };
        let e = tag.0.width;
        let q = e + QUAD;
        // No room at all beside the tag: it goes on its own line at once,
        // rather than breaking or scaling to a width of zero or less.
        let beside = o.max_width.map(|z| z - q);
        let (mut content, mut baselines, mut own_line) = match beside {
            Some(w) if w <= EPS => (empty(0.0), Vec::new(), true),
            _ => {
                let (c, b) = lines(beside).await;
                let own = o.max_width.is_some_and(|z| c.width + q > z + EPS);
                (c, b, own)
            }
        };
        if own_line {
            (content, baselines) = lines(o.max_width).await;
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
            // above the first, flush left; `\raisetag` moves it up.
            (false, true) => (
                z - e,
                last + baseline_distance(last_depth, tag_ascent) - tag.1.raise,
            ),
            (true, true) => (
                0.0,
                -baseline_distance(tag_descent, first_ascent) - tag.1.raise,
            ),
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

    /// `align` and its relatives with a display width: the column pairs
    /// placed as amsmath places them (see [`align_shift`]), a tag per row
    /// at the margin, or on a line of its own if the row leaves no room.
    async fn align_rows(
        &self,
        array: &Array,
        spacing: PairSpacing,
        tags: Vec<Option<(DisplayList, &Assigned)>>,
    ) -> DisplayList {
        let o = self.options;
        let z = o.max_width.unwrap_or_default();
        let ms = Ms::new(Style::Display);
        let (cells, widths) = self.ctx.array_cells(array, ms).await;
        // empheq sets its tags beside the whole display, sides included
        // (one `\tag*` of its tag box, `\EQ_place_tag:N`, in an `equation*`
        // around `left`, the display and `right`): with sides, every row
        // takes the grid's whole width for its tag's room.
        let fields: Vec<Vec<f32>> = if array.sides.is_some() {
            vec![widths.clone(); cells.len()]
        } else {
            cells
                .iter()
                .map(|row| row.iter().map(|c| c.width).collect())
                .collect()
        };
        let pairs = widths.len().div_ceil(2);
        let total: f32 = widths.iter().sum();
        let min_sep = if matches!(spacing, PairSpacing::Natural | PairSpacing::Fixed) {
            0.0
        } else {
            MIN_ALIGN_SEP
        };
        // With Overflow::Scale, the content shrinks to fit at its tightest
        // beside the widest tag. Tags are not scaled.
        let e = tags
            .iter()
            .flatten()
            .map(|(l, _)| l.width)
            .fold(0.0, f32::max);
        // empheq's sides take their width from the display's (its
        // `\EQ_modify_linewidth`): the alignment is placed in what is left.
        let sides = self.ctx.sides_width(array, ms).await;
        let tightest = total + sides + pairs.saturating_sub(1) as f32 * min_sep;
        let k = if e > 0.0 {
            self.fit(tightest, z - e - 2.0 * MIN_TAG_SEP)
        } else {
            self.fit(tightest, z)
        };
        let tag_widths: Vec<Option<f32>> = tags
            .iter()
            .map(|t| t.as_ref().map(|(l, _)| l.width / k))
            .collect();
        let placed = align_shift(
            spacing,
            z / k - sides,
            &widths,
            &fields,
            &tag_widths,
            self.left,
        );

        let mut spaced = array.clone();
        spaced.column_gaps = (0..widths.len().saturating_sub(1).max(1))
            .map(|j| if j % 2 == 0 { 0.0 } else { placed.sep })
            .collect();
        let (_, rows) = self.ctx.array_rows(&spaced, ms).await;
        // Room between the rows for tags on lines of their own, or taller
        // or deeper than their rows.
        let n = rows.len();
        spaced.extra_gaps.resize(n, 0.0);
        let mut mins = vec![(0.0, 0.0); n];
        let mut offsets = vec![0.0; n];
        for (i, row) in rows.iter().enumerate() {
            let Some((t, assigned)) = &tags[i] else {
                continue;
            };
            let (ta, td) = (t.ascent, t.descent);
            let (ra, rd) = (row.ascent * k, row.descent * k);
            // On a line of its own, `\raisetag` moves it up.
            if placed.own_line[i] && self.left {
                let skip = baseline_distance(td, ra);
                offsets[i] = -skip - assigned.raise;
                if i > 0 {
                    spaced.extra_gaps[i - 1] += (skip - ra + ta) / k;
                }
            } else if placed.own_line[i] {
                let skip = baseline_distance(rd, ta);
                offsets[i] = skip - assigned.raise;
                spaced.extra_gaps[i] += (skip - rd + td) / k;
            } else {
                // Beside its row, the tag is part of it.
                mins[i] = (ta / k, td / k);
            }
        }
        let (b, rows) = self.ctx.array_rows_with(&spaced, ms, &mins).await;
        let content = scale(finish(b), k);
        let mut out = empty(z.max(content.width + placed.shift * k));
        put(&mut out, content, placed.shift * k, 0.0);
        for ((row, offset), tag) in rows.iter().zip(offsets).zip(tags) {
            let Some(tag) = tag else { continue };
            let tag_x = if self.left { 0.0 } else { z - tag.0.width };
            put_tag(&mut out, tag, tag_x, row.baseline * k + offset);
        }
        out
    }

    /// Where amsmath's `\shoveleft` starts a `multline` line, `{}#1`,
    /// relative to the margin: half the space the `{}` adds to the left
    /// (\hskip.5\wd\@ne \hskip-.5\wdz@).
    async fn shove_left_fix(&self, line: &Node) -> f32 {
        let ms = Ms::new(Style::Display);
        let plain = match line {
            Node::Row(items, _) => match items.split_first() {
                Some((Node::Row(empty, _), rest)) if empty.is_empty() => {
                    Node::Row(rest.to_vec(), Span::NONE)
                }
                _ => return 0.0,
            },
            _ => return 0.0,
        };
        (self.ctx.node(&plain, ms).await.width - self.ctx.node(line, ms).await.width) / 2.0
    }

    /// `align` and `gather`: a tag per row, on its baseline.
    async fn rows(
        &self,
        array: &Array,
        tags: Vec<Option<(DisplayList, &Assigned)>>,
    ) -> DisplayList {
        let o = self.options;
        let ms = Ms::new(Style::Display);
        let (b, rows) = self.ctx.array_rows(array, ms).await;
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
        let mut mins = vec![(0.0, 0.0); n];
        let mut offsets = vec![0.0; n];
        for (i, row) in rows.iter().enumerate() {
            let Some((_, assigned)) = &tags[i] else {
                continue;
            };
            let (ta, td) = extent(i);
            let (ra, rd) = (row.ascent * k, row.descent * k);
            // On a line of its own, `\raisetag` moves it up.
            if own_line && self.left {
                let skip = baseline_distance(td, ra);
                offsets[i] = -skip - assigned.raise;
                if i > 0 {
                    spaced.extra_gaps[i - 1] += (skip - ra + ta) / k;
                }
            } else if own_line {
                let skip = baseline_distance(rd, ta);
                offsets[i] = skip - assigned.raise;
                spaced.extra_gaps[i] += (skip - rd + td) / k;
            } else {
                // Beside its row, the tag is part of it.
                mins[i] = (ta / k, td / k);
            }
        }
        let moved = spaced
            .extra_gaps
            .iter()
            .zip(array.extra_gaps.iter().chain(std::iter::repeat(&0.0)))
            .any(|(a, b)| a != b)
            || mins.iter().any(|m| *m != (0.0, 0.0));
        let (b, rows) = if moved {
            self.ctx.array_rows_with(&spaced, ms, &mins).await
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
    async fn multline(
        &self,
        array: &Array,
        shoves: &[Option<ColumnAlign>],
        tag: Option<(DisplayList, &Assigned)>,
    ) -> DisplayList {
        let o = self.options;
        let ms = Ms::new(Style::Display);
        let mut lines: Vec<DisplayList> = Vec::with_capacity(array.rows.len());
        for row in &array.rows {
            lines.push(finish(self.ctx.node(&row[0], ms).await));
        }
        let n = lines.len();
        // empheq's sides: beside the lines, on the baseline of their block
        // centered on the axis (a \parbox[c] of the display), from the
        // lines' margins.
        let sides = match &array.sides {
            Some(sides) => {
                let (_, rows) = self.ctx.array_rows(array, ms).await;
                let top = rows.first().map_or(0.0, |r| r.baseline - r.ascent);
                let bottom = rows.last().map_or(0.0, |r| r.baseline + r.descent);
                let y = (top + bottom) / 2.0 + self.ctx.axis(ms);
                let (left, right) = self.ctx.sides(sides, (y - top, bottom - y), ms).await;
                Some((finish(left), finish(right), y))
            }
            None => None,
        };
        let (lw, rw) = sides
            .as_ref()
            .map_or((0.0, 0.0), |(l, r, _)| (l.width, r.width));
        let e = tag.as_ref().map_or(0.0, |(l, _)| l.width);
        let q = e + QUAD;
        let has_tag = tag.is_some();
        // The \multlinegap, but at most a quarter of a narrow line, so the
        // lines always keep some room.
        let gap = o
            .max_width
            .map_or(MULTLINE_GAP, |z| MULTLINE_GAP.min(z / 4.0));
        // Space before the first line and after the last, empheq's sides
        // aside (they are scaled with the lines).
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
        // A line's fixed margins: the first starts at `lead`, the last ends
        // at `trail`; a shoved line takes theirs on its side, as amsmath's
        // \shoveleft and \shoveright reserve the number's room too. Every
        // line is also set between empheq's sides, `lw + rw` more.
        let margins = |i: usize, lead: f32, trail: f32| {
            let shove = shoves.get(i).copied().flatten();
            let left = if i == 0 || shove == Some(ColumnAlign::Left) {
                lead
            } else {
                gap
            };
            let right = if i + 1 == n || shove == Some(ColumnAlign::Right) {
                trail
            } else {
                gap
            };
            left + right
        };
        // The tagged line, if it does not fit beside the tag (scaling makes
        // it and the sides fit, unless the tag leaves no room at all).
        let tagged = if self.left { 0 } else { n.saturating_sub(1) };
        let own_line = has_tag
            && o.max_width.is_some_and(|z| {
                let room = z - margins(tagged, lead, trail);
                if o.overflow == Overflow::Scale {
                    room <= EPS
                } else {
                    lines
                        .get(tagged)
                        .is_some_and(|l| l.width + lw + rw > room + EPS)
                }
            });
        let (lead, trail) = if own_line { (gap, gap) } else { (lead, trail) };
        // With Overflow::Scale, every line and the sides shrink by the same
        // factor until the widest line fits between its margins and the
        // sides.
        let k = o.max_width.map_or(1.0, |z| {
            (0..n)
                .map(|i| self.fit(lines[i].width + lw + rw, z - margins(i, lead, trail)))
                .fold(1.0, f32::min)
        });
        if k < 1.0 {
            lines = lines.into_iter().map(|l| scale(l, k)).collect();
        }
        let (lw, rw) = (lw * k, rw * k);
        let need = lines
            .iter()
            .enumerate()
            .map(|(i, l)| l.width + margins(i, lead, trail) + lw + rw)
            .fold(0.0, f32::max);
        let (lead, trail) = (lead + lw, trail + rw);
        // A tag beside its line is part of it, as in `align`.
        let mut mins = vec![(0.0, 0.0); n];
        if let (Some((t, _)), false, Some(min)) = (&tag, own_line, mins.get_mut(tagged)) {
            *min = (t.ascent / k, t.descent / k);
        }
        let (_, rows) = self.ctx.array_rows_with(array, ms, &mins).await;
        let z = o.max_width.unwrap_or(need);
        let mut out = empty(z);
        for (i, (line, row)) in lines.into_iter().zip(&rows).enumerate() {
            let w = line.width;
            let x = match (shoves.get(i).copied().flatten(), i) {
                // amsmath's \shoveleft sets the line as `{}#1` would be
                // set, half the difference to the left: \hskip.5\wd\@ne
                // \hskip-.5\wdz@.
                (Some(ColumnAlign::Left), _) => {
                    lead + self.shove_left_fix(&array.rows[i][0]).await * k
                }
                (Some(ColumnAlign::Right), _) => z - trail - w,
                (_, 0) => lead,
                (_, i) if i + 1 == n => z - trail - w,
                _ => lw + (z - lw - rw - w) / 2.0,
            };
            put(&mut out, line, x.max(0.0), row.baseline * k);
        }
        // Scaled with the lines (their delimiters as tall as the scaled
        // lines), next to them.
        if let Some((left, right, y)) = sides {
            let (left, right) = if k < 1.0 {
                (scale(left, k), scale(right, k))
            } else {
                (left, right)
            };
            let x = lead - left.width;
            put(&mut out, left, x, y * k);
            put(&mut out, right, z - trail, y * k);
        }
        if let (Some(tag), Some(&row)) = (tag, rows.get(tagged)) {
            let (baseline, ascent, descent) = (row.baseline * k, row.ascent * k, row.descent * k);
            let (x, y) = match (self.left, own_line) {
                (false, false) => (z - e, baseline),
                (true, false) => (0.0, baseline),
                // On a line of its own, `\raisetag` moves it up.
                (false, true) => (
                    z - e,
                    baseline + baseline_distance(descent, tag.0.ascent) - tag.1.raise,
                ),
                (true, true) => (
                    0.0,
                    baseline - baseline_distance(tag.0.descent, ascent) - tag.1.raise,
                ),
            };
            put_tag(&mut out, tag, x, y);
        }
        out
    }
}

/// amsmath's \mintagsep: the least space between an equation and its tag
/// in an alignment, half a quad.
const MIN_TAG_SEP: f32 = 0.5;
/// amsmath's \minalignsep (10pt).
const MIN_ALIGN_SEP: f32 = 1.0;

/// Where amsmath puts an alignment in a display `z` wide.
struct AlignShift {
    /// Space before the first column (\eqnshift@).
    shift: f32,
    /// Space between column pairs (\alignsep@).
    sep: f32,
    /// For each row, whether its tag goes on a line of its own.
    own_line: Vec<bool>,
}

/// amsmath's \measure@ and \calc@shift@align for a display `z` wide:
/// `widths` are the columns' widths, `fields` the widths of each row's
/// cells, `tags` the width of each row's tag.
fn align_shift(
    spacing: PairSpacing,
    z: f32,
    widths: &[f32],
    fields: &[Vec<f32>],
    tags: &[Option<f32>],
    left: bool,
) -> AlignShift {
    // \maxfields@, rounded up to whole pairs; flalign with one pair is
    // alignat (\xatlevel@ 0).
    let max_fields = widths.len().div_ceil(2) * 2;
    let spacing = match spacing {
        PairSpacing::Flush if max_fields < 3 => PairSpacing::Fixed,
        other => other,
    };
    let flush = spacing == PairSpacing::Flush;
    // At least one pair: an alignment with no cells (`\begin{align}
    // \end{align}`) is placed as one of empty ones.
    let pairs = (max_fields / 2).max(1);
    let total: f32 = widths.iter().sum();
    let room = z - total;
    // \@tempcnta and \@tempcntb: the shares of the spare room, and the
    // gaps between pairs.
    let (min_sep, gaps, shares, mut shift, mut sep) = match spacing {
        PairSpacing::Natural | PairSpacing::Fixed => (0.0, 0, 2, room / 2.0, 0.0),
        PairSpacing::Spread => {
            let shares = pairs + 1;
            let s = room / shares as f32;
            (MIN_ALIGN_SEP, pairs - 1, shares, s, s)
        }
        PairSpacing::Flush => (
            MIN_ALIGN_SEP,
            pairs - 1,
            pairs - 1,
            0.0,
            room / (pairs - 1) as f32,
        ),
    };
    if sep < min_sep {
        sep = min_sep;
        if shift > 0.0 {
            shift = (room - gaps as f32 * sep) / 2.0;
        }
    }
    shift = shift.max(0.0);

    let mut own_line = vec![false; fields.len()];
    for r in (0..fields.len()).rev() {
        let Some(tag) = tags.get(r).copied().flatten() else {
            continue;
        };
        let row = &fields[r];
        let (mut shares, mut gaps) = (shares as i64, gaps as i64);
        let divide = |d: f32, shares: i64| if shares > 0 { d / shares as f32 } else { 0.0 };
        // The least room the tag needs: \mintagsep, twice except for flalign.
        let extra_sep = if flush {
            MIN_TAG_SEP
        } else {
            2.0 * MIN_TAG_SEP
        };
        if left {
            // \x@lcalc@width: the empty space before the first field, and
            // the gaps before it.
            let mut indent = 0.0;
            let mut before = 0;
            for (k, &f) in row.iter().enumerate() {
                if f > 0.0 {
                    if k % 2 == 0 {
                        indent += widths[k] - f;
                    }
                    before = (k as i64) / 2;
                    break;
                }
                indent += widths[k];
            }
            shares -= before;
            gaps -= before;
            let width = total - indent + tag;
            if min_sep * gaps as f32 + extra_sep + width > z {
                own_line[r] = true;
                continue;
            }
            let margin = sep * before as f32 + shift + indent;
            if margin < 2.0 * tag {
                let mut d = z - width - if flush { MIN_TAG_SEP } else { 0.0 };
                d = divide(d, shares);
                if d < min_sep {
                    sep = min_sep;
                    d = (z - width - gaps as f32 * sep) / 2.0;
                } else if d < sep {
                    sep = d;
                }
                if flush {
                    d = MIN_TAG_SEP;
                }
                d += tag - indent - before as f32 * sep;
                if d > shift {
                    shift = d;
                }
            }
        } else {
            // \x@rcalc@width: the width up to the end of the last field.
            let (mut width, mut pending) = (0.0, 0.0);
            for (k, &f) in row.iter().enumerate() {
                if f > 0.0 {
                    width += pending;
                    if k % 2 == 0 {
                        width += widths[k];
                        pending = 0.0;
                    } else {
                        width += f;
                        pending = widths[k] - f;
                    }
                } else {
                    pending += widths[k];
                }
            }
            let used = (row.len().max(1) as i64 - 1) / 2;
            if gaps > used {
                shares -= gaps - used;
                gaps = used;
            }
            let width = width + tag;
            if min_sep * gaps as f32 + extra_sep + width > z {
                own_line[r] = true;
                continue;
            }
            if shift + width + gaps as f32 * sep + tag > z {
                let d = divide(z - width - if flush { MIN_TAG_SEP } else { 0.0 }, shares);
                if d < min_sep {
                    sep = min_sep;
                    shift = (z - width - gaps as f32 * sep) / 2.0;
                } else {
                    if d < shift {
                        shift = d.max(0.0);
                    }
                    if d < sep {
                        sep = d;
                    }
                }
            }
        }
    }
    AlignShift {
        shift,
        sep,
        own_line,
    }
}

/// The labels a laid-out formula defines, and what `\ref` shows for them.
pub(crate) fn defined_labels(list: &DisplayList) -> BTreeMap<String, String> {
    list.tags
        .iter()
        .filter_map(|t| t.label.clone().map(|l| (l, t.reference.clone())))
        .collect()
}
