//! Equation numbers, `\tag` / `\tag*`, `\label`, `\ref` / `\eqref`, and display
//! alignment placement (`equation`, `align`, `gather`, `multline`) on Composition IR.
//!
//! Placement follows TeX's `\eqno` / `\leqno` (`tex.web §1199–1205`) and `amsmath`'s
//! `\measure@` / `\calc@shift@align`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::compose::{
    ComposeCache, LabelRefs, TableOverrides, compose_node_snapshot, compose_shove_left_fix,
    compose_table_cells, compose_table_sides_at_extent, compose_table_sides_width,
    compose_table_with_overrides, compose_tag_snapshot, font_axis_em, scale_snapshot,
};
use crate::font::MathFont;
use crate::ir::{
    Bounds, ChildItem, EmUnit, Frame, FrameRole, IrElement, ONE_EM, PaintToken, em_add,
    em_from_f32, em_sub, em_to_f32,
};
use crate::linebreak::{Overflow, baseline_distance, display_lines};
use crate::render::{RenderOptions, Style};
use crate::semantic::packages::format_tag_number;
use crate::semantic::{
    ColPlacement, DimUnit, EquationEnvSpec, EquationKindSpec, LoweredFormula, MathLevel,
    PairSpacingSpec, RowTagSpec, SemanticNode, TableSpec, TagFormSpec,
};
use crate::tape::{EqMark, LinkArea, Snapshot, TapeDiff};

/// Which displays get automatic equation numbers (MathJax's `tags`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TagMode {
    /// Only explicit `\tag`s.
    #[default]
    None,
    /// The unstarred `amsmath` environments (`equation`, `align`, `gather`, `multline`).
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

const QUAD: f32 = 1.0;
const MULTLINE_GAP: f32 = 1.0;
const MIN_TAG_SEP: f32 = 0.5;
const MIN_ALIGN_SEP: f32 = 1.0;
const EPS: f32 = 1e-4;

struct Assigned {
    text: String,
    form: Option<TagFormSpec>,
    plain_tag: String,
    explicit_node: Option<Arc<SemanticNode>>,
    reference: String,
    number: Option<u32>,
    label: Option<String>,
    raise: f32,
}

fn sub_letter(n: u8) -> char {
    char::from_u32(0x60 + u32::from(n)).unwrap_or('?')
}

fn assign(
    eq: &EquationEnvSpec,
    default_form: &TagFormSpec,
    mode: TagMode,
    counter: &mut u32,
    number_template: Option<&str>,
) -> Vec<Option<Assigned>> {
    let auto = match mode {
        TagMode::None => false,
        TagMode::Ams => eq.numbered,
        TagMode::All => eq.numbered || eq.kind == EquationKindSpec::Display,
    };
    let mut letter = 0u8;
    eq.tags
        .iter()
        .enumerate()
        .map(|(i, spec): (usize, &RowTagSpec)| {
            let form = eq
                .tag_forms
                .get(i)
                .cloned()
                .unwrap_or_else(|| default_form.clone());
            if spec.no_tag {
                return None;
            }
            let (text, plain_tag, explicit_node, used_form, number) = match &spec.explicit_tag {
                Some((src, item, true)) => (
                    src.clone(),
                    src.clone(),
                    Some(Arc::clone(&item.node)),
                    None,
                    None,
                ),
                Some((src, item, false)) => (
                    form.apply_plain(src),
                    src.clone(),
                    Some(Arc::clone(&item.node)),
                    Some(form),
                    None,
                ),
                None if auto && eq.sub_numbered => {
                    if letter == 0 {
                        *counter += 1;
                    }
                    letter = letter.saturating_add(1);
                    let n = *counter;
                    let parent = format_tag_number(number_template, n);
                    let plain = format!("{parent}{}", sub_letter(letter));
                    (form.apply_plain(&plain), plain, None, Some(form), Some(n))
                }
                None if auto => {
                    *counter += 1;
                    let n = *counter;
                    let plain = format_tag_number(number_template, n);
                    (form.apply_plain(&plain), plain, None, Some(form), Some(n))
                }
                None => return None,
            };
            let raise = spec.raise.map_or(0.0, |d| match d.unit {
                DimUnit::FixedEm | DimUnit::FontEm | DimUnit::MathMu => em_to_f32(d.value),
            });
            let reference = plain_tag.clone();
            Some(Assigned {
                text,
                form: used_form,
                plain_tag,
                explicit_node,
                reference,
                number,
                label: spec.label.clone(),
                raise,
            })
        })
        .collect()
}

/// Lays out a displayed [`LoweredFormula`] with equation numbers, `\tag`s, and `\ref` links,
/// returning `(snapshot, missing_labels)`.
pub(crate) fn display(
    lowered: &LoweredFormula,
    font: &dyn MathFont,
    options: &RenderOptions,
    host_labels: &BTreeMap<String, String>,
) -> (Snapshot, BTreeSet<String>) {
    let synth_all;
    let eq = match &lowered.equation {
        Some(eq) => eq,
        None if options.tags == TagMode::All => {
            synth_all = EquationEnvSpec {
                kind: EquationKindSpec::Display,
                numbered: false,
                sub_numbered: false,
                tags_left: false,
                spacing: PairSpacingSpec::Natural,
                table: None,
                tags: vec![RowTagSpec::default()],
                tag_forms: vec![lowered.tagging.form.clone()],
                shoves: Vec::new(),
            };
            &synth_all
        }
        None => {
            let (snap, _, missing) = display_lines(
                &lowered.root,
                font,
                Style::Display,
                options.max_width,
                options.overflow,
                LabelRefs {
                    own: None,
                    host: Some(host_labels),
                },
            );
            return (snap, missing);
        }
    };

    let mut counter = options.equation_counter;
    let tags = assign(
        eq,
        &lowered.tagging.form,
        options.tags,
        &mut counter,
        lowered.tagging.number_template.as_deref(),
    );
    let own: BTreeMap<String, String> = tags
        .iter()
        .flatten()
        .filter_map(|t| Some((t.label.clone()?, t.reference.clone())))
        .collect();
    let labels = LabelRefs {
        own: Some(&own),
        host: Some(host_labels),
    };

    let mut missing = BTreeSet::new();
    let mut cache = ComposeCache::oneshot();
    let mut tag_snaps: Vec<Option<(Snapshot, &Assigned)>> = Vec::with_capacity(tags.len());
    for t in &tags {
        tag_snaps.push(match t {
            Some(assigned) => {
                let (snap, miss) = compose_tag_snapshot(
                    assigned.form.as_ref(),
                    &assigned.plain_tag,
                    assigned.explicit_node.as_ref(),
                    &lowered.env_after,
                    font,
                    labels,
                    &mut cache,
                );
                missing.extend(miss);
                Some((snap, assigned))
            }
            None => None,
        });
    }

    let side_left = lowered
        .tagging
        .side_left
        .unwrap_or(options.tag_side == TagSide::Left);
    let mut placement = Placement {
        font,
        options,
        labels,
        left: side_left || eq.tags_left,
        source_len: lowered.root.src_len,
        cache: &mut cache,
        missing: &mut missing,
    };

    let snap = match (eq.kind, eq.table.as_deref()) {
        (EquationKindSpec::Align, Some(table))
            if options.max_width.is_some() && eq.spacing != PairSpacingSpec::Natural =>
        {
            placement.align_rows(table, eq.spacing, tag_snaps)
        }
        (EquationKindSpec::Align | EquationKindSpec::Gather, Some(table)) => {
            placement.rows(table, tag_snaps)
        }
        (EquationKindSpec::Multline, Some(table)) => {
            placement.multline(table, &eq.shoves, tag_snaps.into_iter().next().flatten())
        }
        _ => placement.single(&lowered.root, tag_snaps.into_iter().next().flatten()),
    };

    (snap, missing)
}

struct Canvas {
    width: EmUnit,
    ascent: EmUnit,
    descent: EmUnit,
    source_len: u32,
    children: Vec<ChildItem>,
    marks: Vec<EqMark>,
    links: Vec<LinkArea>,
}

impl Canvas {
    fn new(width_em: f32, source_len: u32) -> Self {
        Self {
            width: em_from_f32(width_em).max(0),
            ascent: 0,
            descent: 0,
            source_len,
            children: Vec::new(),
            marks: Vec::new(),
            links: Vec::new(),
        }
    }

    /// Places `part` at `(dx, dy)` where `dx` is rightward in em and `dy` is downward in em.
    fn put(&mut self, part: Snapshot, dx: f32, dy: f32) {
        let du = em_from_f32(dx);
        let dv = em_from_f32(-dy);
        let pb = part.bounds();
        self.ascent = self.ascent.max(em_add(pb.ascent, dv));
        self.descent = self.descent.max(em_sub(pb.descent, dv));
        for m in part.marks() {
            self.marks.push(EqMark {
                text: m.text.clone(),
                number: m.number,
                reference: m.reference.clone(),
                label: m.label.clone(),
                u: em_add(m.u, du),
                v: em_add(m.v, dv),
                width: m.width,
            });
        }
        for l in part.links() {
            self.links.push(LinkArea {
                label: l.label.clone(),
                defined: l.defined,
                u: em_add(l.u, du),
                v: em_add(l.v, dv),
                width: l.width,
                ascent: l.ascent,
                descent: l.descent,
            });
        }
        let rf = part.root_frame();
        if !rf.items.is_empty() || rf.surface.is_explicit() || rf.border.is_some() {
            self.children.push(ChildItem {
                du,
                dv,
                rel_src_start: 0,
                src_len: part.source_len() as u32,
                content: IrElement::SubFrame(Arc::clone(rf)),
            });
        }
    }

    fn put_tag(&mut self, (tag_snap, assigned): (Snapshot, &Assigned), x: f32, y: f32) {
        self.marks.push(EqMark {
            text: assigned.text.clone(),
            number: assigned.number,
            reference: assigned.reference.clone(),
            label: assigned.label.clone(),
            u: em_from_f32(x),
            v: em_from_f32(-y),
            width: tag_snap.bounds().width,
        });
        self.put(tag_snap, x, y);
    }

    fn finish(self) -> Snapshot {
        let root_frame = Arc::new(Frame {
            role: FrameRole::Row,
            bounds: Bounds::new(self.width.max(0), self.ascent.max(0), self.descent.max(0)),
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: true,
            items: self.children.into(),
        });
        Snapshot::new(
            root_frame,
            self.source_len,
            ONE_EM,
            Arc::from(&[][..]),
            TapeDiff::default(),
        )
        .with_annotations(self.marks.into(), self.links.into())
    }
}

fn displacement(z: f32, w: f32, e: f32) -> f32 {
    let d = (z - w) / 2.0;
    let d = if e > 0.0 && d < 2.0 * e {
        (z - w - e) / 2.0
    } else {
        d
    };
    d.max(0.0)
}

struct Placement<'a> {
    font: &'a dyn MathFont,
    options: &'a RenderOptions,
    labels: LabelRefs<'a>,
    left: bool,
    source_len: u32,
    cache: &'a mut ComposeCache,
    missing: &'a mut BTreeSet<String>,
}

impl Placement<'_> {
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

    fn fit(&self, natural: f32, avail: f32) -> f32 {
        let scaling = self.options.overflow == Overflow::Scale && self.options.max_width.is_some();
        if scaling && natural > avail && avail > EPS {
            avail / natural
        } else {
            1.0
        }
    }

    fn single(&mut self, body: &Arc<SemanticNode>, tag: Option<(Snapshot, &Assigned)>) -> Snapshot {
        let o = self.options;
        let Some(tag) = tag else {
            let (snap, _, miss) = display_lines(
                body,
                self.font,
                Style::Display,
                o.max_width,
                o.overflow,
                self.labels,
            );
            self.missing.extend(miss);
            return snap;
        };

        let e = em_to_f32(tag.0.bounds().width);
        let q = e + QUAD;
        let beside = o.max_width.map(|z| z - q);
        let (mut content, mut baselines, mut own_line) = match beside {
            Some(w) if w <= EPS => (Canvas::new(0.0, self.source_len).finish(), Vec::new(), true),
            _ => {
                let (c, b, miss) = display_lines(
                    body,
                    self.font,
                    Style::Display,
                    beside,
                    o.overflow,
                    self.labels,
                );
                self.missing.extend(miss);
                let cw = em_to_f32(c.bounds().width);
                let own = o.max_width.is_some_and(|z| cw + q > z + EPS);
                (c, b, own)
            }
        };
        if own_line {
            let (c, b, miss) = display_lines(
                body,
                self.font,
                Style::Display,
                o.max_width,
                o.overflow,
                self.labels,
            );
            self.missing.extend(miss);
            content = c;
            baselines = b;
        }
        own_line = own_line && o.max_width.is_some();

        let cb = content.bounds();
        let w = em_to_f32(cb.width);
        let z = o.max_width.unwrap_or(w + q);
        let tb = tag.0.bounds();
        let (tag_ascent, tag_descent) = (em_to_f32(tb.ascent), em_to_f32(tb.descent));

        let mut out = Canvas::new(z, self.source_len);
        let x = self.start(z, w, if own_line { 0.0 } else { e });
        let last = baselines.last().copied().unwrap_or(0.0);
        let first_ascent = em_to_f32(cb.ascent);
        let last_depth = em_to_f32(cb.descent) - last;

        out.put(content, x, 0.0);
        let (tag_x, tag_y) = match (self.left, own_line) {
            (false, false) => (z - e, 0.0),
            (true, false) => (0.0, 0.0),
            (false, true) => (
                z - e,
                last + baseline_distance(last_depth, tag_ascent) - tag.1.raise,
            ),
            (true, true) => (
                0.0,
                -baseline_distance(tag_descent, first_ascent) - tag.1.raise,
            ),
        };
        out.put_tag(tag, tag_x, tag_y);
        out.finish()
    }

    fn align_rows(
        &mut self,
        table: &TableSpec,
        spacing: PairSpacingSpec,
        tags: Vec<Option<(Snapshot, &Assigned)>>,
    ) -> Snapshot {
        let o = self.options;
        let z = o.max_width.unwrap_or_default();
        let (cells, widths, miss_cells) =
            compose_table_cells(table, self.font, MathLevel::Disp, self.labels, self.cache);
        self.missing.extend(miss_cells);

        let fields: Vec<Vec<f32>> = if table.sides.is_some() {
            vec![widths.clone(); cells.len()]
        } else {
            cells
        };
        let pairs = widths.len().div_ceil(2);
        let total: f32 = widths.iter().sum();
        let min_sep = if matches!(spacing, PairSpacingSpec::Natural | PairSpacingSpec::Fixed) {
            0.0
        } else {
            MIN_ALIGN_SEP
        };
        let e = tags
            .iter()
            .flatten()
            .map(|(s, _)| em_to_f32(s.bounds().width))
            .fold(0.0, f32::max);
        let (sides, miss_sides) =
            compose_table_sides_width(table, self.font, MathLevel::Disp, self.labels, self.cache);
        self.missing.extend(miss_sides);

        let tightest = total + sides + pairs.saturating_sub(1) as f32 * min_sep;
        let k = if e > 0.0 {
            self.fit(tightest, z - e - 2.0 * MIN_TAG_SEP)
        } else {
            self.fit(tightest, z)
        };
        let tag_widths: Vec<Option<f32>> = tags
            .iter()
            .map(|t| t.as_ref().map(|(s, _)| em_to_f32(s.bounds().width) / k))
            .collect();
        let placed = align_shift(
            spacing,
            z / k - sides,
            &widths,
            &fields,
            &tag_widths,
            self.left,
        );

        let col_gaps: Vec<f32> = (0..widths.len().saturating_sub(1).max(1))
            .map(|j| if j % 2 == 0 { 0.0 } else { placed.sep })
            .collect();
        let mut overrides = TableOverrides {
            column_gaps_em: Some(col_gaps),
            add_extra_gaps_em: Vec::new(),
            row_mins_em: Vec::new(),
        };
        let (_, rows, miss_first) = compose_table_with_overrides(
            self.source_len,
            table,
            &overrides,
            self.font,
            MathLevel::Disp,
            self.labels,
            self.cache,
        );
        self.missing.extend(miss_first);

        let n = rows.len();
        overrides.add_extra_gaps_em = vec![0.0; n];
        overrides.row_mins_em = vec![(0.0, 0.0); n];
        let mut offsets = vec![0.0; n];

        for (i, row) in rows.iter().enumerate() {
            let Some((t_snap, assigned)) = tags.get(i).and_then(Option::as_ref) else {
                continue;
            };
            let tb = t_snap.bounds();
            let (ta, td) = (em_to_f32(tb.ascent), em_to_f32(tb.descent));
            let (ra, rd) = (row.ascent * k, row.descent * k);
            if placed.own_line[i] && self.left {
                let skip = baseline_distance(td, ra);
                offsets[i] = -skip - assigned.raise;
                if i > 0 {
                    overrides.add_extra_gaps_em[i - 1] += (skip - ra + ta) / k;
                }
            } else if placed.own_line[i] {
                let skip = baseline_distance(rd, ta);
                offsets[i] = skip - assigned.raise;
                overrides.add_extra_gaps_em[i] += (skip - rd + td) / k;
            } else {
                overrides.row_mins_em[i] = (ta / k, td / k);
            }
        }

        let (raw_snap, rows, miss_second) = compose_table_with_overrides(
            self.source_len,
            table,
            &overrides,
            self.font,
            MathLevel::Disp,
            self.labels,
            self.cache,
        );
        self.missing.extend(miss_second);

        let content = scale_snapshot(raw_snap, k);
        let cw = em_to_f32(content.bounds().width);
        let mut out = Canvas::new(z.max(cw + placed.shift * k), self.source_len);
        out.put(content, placed.shift * k, 0.0);
        for ((row, offset), tag) in rows.iter().zip(offsets).zip(tags) {
            let Some(tag) = tag else { continue };
            let tw = em_to_f32(tag.0.bounds().width);
            let tag_x = if self.left { 0.0 } else { z - tw };
            out.put_tag(tag, tag_x, row.baseline_down * k + offset);
        }
        out.finish()
    }

    fn rows(&mut self, table: &TableSpec, tags: Vec<Option<(Snapshot, &Assigned)>>) -> Snapshot {
        let o = self.options;
        let (raw_snap, rows, miss_first) = compose_table_with_overrides(
            self.source_len,
            table,
            &TableOverrides::default(),
            self.font,
            MathLevel::Disp,
            self.labels,
            self.cache,
        );
        self.missing.extend(miss_first);

        let natural = em_to_f32(raw_snap.bounds().width);
        if tags.iter().all(Option::is_none) {
            let k = o.max_width.map_or(1.0, |z| self.fit(natural, z));
            return scale_snapshot(raw_snap, k);
        }

        let e = tags
            .iter()
            .flatten()
            .map(|(s, _)| em_to_f32(s.bounds().width))
            .fold(0.0, f32::max);
        let q = e + QUAD;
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

        let n = rows.len();
        let mut add_extra_gaps = vec![0.0; n];
        let mut mins = vec![(0.0, 0.0); n];
        let mut offsets = vec![0.0; n];

        for (i, row) in rows.iter().enumerate() {
            let Some((t_snap, assigned)) = tags.get(i).and_then(Option::as_ref) else {
                continue;
            };
            let tb = t_snap.bounds();
            let (ta, td) = (em_to_f32(tb.ascent), em_to_f32(tb.descent));
            let (ra, rd) = (row.ascent * k, row.descent * k);
            if own_line && self.left {
                let skip = baseline_distance(td, ra);
                offsets[i] = -skip - assigned.raise;
                if i > 0 {
                    add_extra_gaps[i - 1] += (skip - ra + ta) / k;
                }
            } else if own_line {
                let skip = baseline_distance(rd, ta);
                offsets[i] = skip - assigned.raise;
                add_extra_gaps[i] += (skip - rd + td) / k;
            } else {
                mins[i] = (ta / k, td / k);
            }
        }

        let moved =
            add_extra_gaps.iter().any(|&g| g != 0.0) || mins.iter().any(|&m| m != (0.0, 0.0));
        let (raw_snap, rows) = if moved {
            let overrides = TableOverrides {
                column_gaps_em: None,
                add_extra_gaps_em: add_extra_gaps,
                row_mins_em: mins,
            };
            let (s2, r2, miss2) = compose_table_with_overrides(
                self.source_len,
                table,
                &overrides,
                self.font,
                MathLevel::Disp,
                self.labels,
                self.cache,
            );
            self.missing.extend(miss2);
            (s2, r2)
        } else {
            (raw_snap, rows)
        };

        let content = scale_snapshot(raw_snap, k);
        let w = em_to_f32(content.bounds().width);
        let z = o.max_width.unwrap_or(w + q);
        let x = self.start(z, w, if own_line { 0.0 } else { e });
        let mut out = Canvas::new(z, self.source_len);
        out.put(content, x, 0.0);
        for ((row, offset), tag) in rows.iter().zip(offsets).zip(tags) {
            let Some(tag) = tag else { continue };
            let tw = em_to_f32(tag.0.bounds().width);
            let tag_x = if self.left { 0.0 } else { z - tw };
            out.put_tag(tag, tag_x, row.baseline_down * k + offset);
        }
        out.finish()
    }

    fn multline(
        &mut self,
        table: &TableSpec,
        shoves: &[Option<ColPlacement>],
        tag: Option<(Snapshot, &Assigned)>,
    ) -> Snapshot {
        let o = self.options;
        let mut lines: Vec<Snapshot> = Vec::with_capacity(table.rows.len());
        for row in table.rows.iter() {
            if let Some(cell) = row.cells.first() {
                let (snap, miss) = compose_node_snapshot(
                    &cell.node,
                    self.font,
                    MathLevel::Disp,
                    self.labels,
                    self.cache,
                );
                self.missing.extend(miss);
                lines.push(snap);
            } else {
                lines.push(Canvas::new(0.0, 0).finish());
            }
        }
        let n = lines.len();

        let sides = match &table.sides {
            Some(sides_pair) => {
                let (_, rows, miss_r) = compose_table_with_overrides(
                    self.source_len,
                    table,
                    &TableOverrides::default(),
                    self.font,
                    MathLevel::Disp,
                    self.labels,
                    self.cache,
                );
                self.missing.extend(miss_r);
                let top = rows.first().map_or(0.0, |r| r.baseline_down - r.ascent);
                let bottom = rows.last().map_or(0.0, |r| r.baseline_down + r.descent);
                let y = (top + bottom) / 2.0 + font_axis_em(self.font, MathLevel::Disp);
                let (left_s, right_s, miss_s) = compose_table_sides_at_extent(
                    sides_pair,
                    (y - top, bottom - y),
                    self.font,
                    MathLevel::Disp,
                    self.labels,
                    self.cache,
                );
                self.missing.extend(miss_s);
                Some((left_s, right_s, y))
            }
            None => None,
        };

        let (lw, rw) = sides.as_ref().map_or((0.0, 0.0), |(l, r, _)| {
            (em_to_f32(l.bounds().width), em_to_f32(r.bounds().width))
        });
        let e = tag
            .as_ref()
            .map_or(0.0, |(s, _)| em_to_f32(s.bounds().width));
        let q = e + QUAD;
        let has_tag = tag.is_some();
        let gap = o
            .max_width
            .map_or(MULTLINE_GAP, |z| MULTLINE_GAP.min(z / 4.0));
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

        let margins = |i: usize, lead: f32, trail: f32| {
            let shove = shoves.get(i).copied().flatten();
            let left_m = if i == 0 || shove == Some(ColPlacement::Start) {
                lead
            } else {
                gap
            };
            let right_m = if i + 1 == n || shove == Some(ColPlacement::End) {
                trail
            } else {
                gap
            };
            left_m + right_m
        };

        let tagged = if self.left { 0 } else { n.saturating_sub(1) };
        let own_line = has_tag
            && o.max_width.is_some_and(|z| {
                let room = z - margins(tagged, lead, trail);
                if o.overflow == Overflow::Scale {
                    room <= EPS
                } else {
                    lines
                        .get(tagged)
                        .is_some_and(|l| em_to_f32(l.bounds().width) + lw + rw > room + EPS)
                }
            });
        let (lead, trail) = if own_line { (gap, gap) } else { (lead, trail) };

        let k = o.max_width.map_or(1.0, |z| {
            (0..n)
                .map(|i| {
                    self.fit(
                        em_to_f32(lines[i].bounds().width) + lw + rw,
                        z - margins(i, lead, trail),
                    )
                })
                .fold(1.0, f32::min)
        });
        if k < 1.0 {
            lines = lines.into_iter().map(|l| scale_snapshot(l, k)).collect();
        }
        let (lw, rw) = (lw * k, rw * k);
        let need = lines
            .iter()
            .enumerate()
            .map(|(i, l)| em_to_f32(l.bounds().width) + margins(i, lead, trail) + lw + rw)
            .fold(0.0, f32::max);
        let (lead, trail) = (lead + lw, trail + rw);

        let mut mins = vec![(0.0, 0.0); n];
        if let (Some((t_snap, _)), false, Some(min)) = (&tag, own_line, mins.get_mut(tagged)) {
            let tb = t_snap.bounds();
            *min = (em_to_f32(tb.ascent) / k, em_to_f32(tb.descent) / k);
        }
        let (_, rows, miss_rows) = compose_table_with_overrides(
            self.source_len,
            table,
            &TableOverrides {
                column_gaps_em: None,
                add_extra_gaps_em: Vec::new(),
                row_mins_em: mins,
            },
            self.font,
            MathLevel::Disp,
            self.labels,
            self.cache,
        );
        self.missing.extend(miss_rows);

        let z = o.max_width.unwrap_or(need);
        let mut out = Canvas::new(z, self.source_len);
        for (i, (line, row)) in lines.into_iter().zip(&rows).enumerate() {
            let w = em_to_f32(line.bounds().width);
            let x = match (shoves.get(i).copied().flatten(), i) {
                (Some(ColPlacement::Start), _) => {
                    let fix = table
                        .rows
                        .get(i)
                        .and_then(|r| r.cells.first())
                        .map_or(0.0, |c| {
                            let (f, miss) =
                                compose_shove_left_fix(&c.node, self.font, self.labels, self.cache);
                            self.missing.extend(miss);
                            f
                        });
                    lead + fix * k
                }
                (Some(ColPlacement::End), _) => z - trail - w,
                (_, 0) => lead,
                (_, idx) if idx + 1 == n => z - trail - w,
                _ => lw + (z - lw - rw - w) / 2.0,
            };
            out.put(line, x.max(0.0), row.baseline_down * k);
        }

        if let Some((left_s, right_s, y)) = sides {
            let (left_s, right_s) = if k < 1.0 {
                (scale_snapshot(left_s, k), scale_snapshot(right_s, k))
            } else {
                (left_s, right_s)
            };
            let x = lead - em_to_f32(left_s.bounds().width);
            out.put(left_s, x, y * k);
            out.put(right_s, z - trail, y * k);
        }

        if let (Some(tag), Some(&row)) = (tag, rows.get(tagged)) {
            let (baseline, ascent, descent) =
                (row.baseline_down * k, row.ascent * k, row.descent * k);
            let tb = tag.0.bounds();
            let (ta, td) = (em_to_f32(tb.ascent), em_to_f32(tb.descent));
            let (x, y) = match (self.left, own_line) {
                (false, false) => (z - e, baseline),
                (true, false) => (0.0, baseline),
                (false, true) => (
                    z - e,
                    baseline + baseline_distance(descent, ta) - tag.1.raise,
                ),
                (true, true) => (0.0, baseline - baseline_distance(td, ascent) - tag.1.raise),
            };
            out.put_tag(tag, x, y);
        }

        out.finish()
    }
}

struct AlignShift {
    shift: f32,
    sep: f32,
    own_line: Vec<bool>,
}

fn align_shift(
    spacing: PairSpacingSpec,
    z: f32,
    widths: &[f32],
    fields: &[Vec<f32>],
    tags: &[Option<f32>],
    left: bool,
) -> AlignShift {
    let max_fields = widths.len().div_ceil(2) * 2;
    let spacing = match spacing {
        PairSpacingSpec::Flush if max_fields < 3 => PairSpacingSpec::Fixed,
        other => other,
    };
    let flush = spacing == PairSpacingSpec::Flush;
    let pairs = (max_fields / 2).max(1);
    let total: f32 = widths.iter().sum();
    let room = z - total;

    let (min_sep, gaps, shares, mut shift, mut sep) = match spacing {
        PairSpacingSpec::Natural | PairSpacingSpec::Fixed => (0.0, 0, 2, room / 2.0, 0.0),
        PairSpacingSpec::Spread => {
            let shares = pairs + 1;
            let s = room / shares as f32;
            (MIN_ALIGN_SEP, pairs - 1, shares, s, s)
        }
        PairSpacingSpec::Flush => (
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
        let divide = |d: f32, sh: i64| if sh > 0 { d / sh as f32 } else { 0.0 };
        let extra_sep = if flush {
            MIN_TAG_SEP
        } else {
            2.0 * MIN_TAG_SEP
        };
        if left {
            let mut indent = 0.0;
            let mut before = 0;
            for (k, &f) in row.iter().enumerate() {
                if f > 0.0 {
                    if k % 2 == 0 {
                        indent += widths.get(k).copied().unwrap_or(0.0) - f;
                    }
                    before = (k as i64) / 2;
                    break;
                }
                indent += widths.get(k).copied().unwrap_or(0.0);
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
            let (mut width, mut pending) = (0.0, 0.0);
            for (k, &f) in row.iter().enumerate() {
                let wk = widths.get(k).copied().unwrap_or(0.0);
                if f > 0.0 {
                    width += pending;
                    if k % 2 == 0 {
                        width += wk;
                        pending = 0.0;
                    } else {
                        width += f;
                        pending = wk - f;
                    }
                } else {
                    pending += wk;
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

/// Returns the `\label -> reference` map defined by `snap`'s [`EqMark`]s.
pub(crate) fn defined_labels(snap: &Snapshot) -> BTreeMap<String, String> {
    snap.marks()
        .iter()
        .filter_map(|m| m.label.clone().map(|l| (l, m.reference.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::StubFont;
    use crate::semantic::packages::default_tag_form_spec;
    use crate::semantic::{
        ColSpec, FontChoice, InferenceSpec, MacroEnv, ProofLineSpec, SemAtomClass, SemDim,
        SemanticItem, SemanticKind, StrokeKind, TableRow, TaggingSpec, VertAnchor,
    };

    fn sym_item(ch: char) -> SemanticItem {
        SemanticItem {
            rel_src_start: 0,
            src_len: 1,
            node: Arc::new(SemanticNode::new(
                1,
                SemanticKind::Sym {
                    raw_ch: ch,
                    styled_ch: ch,
                    font: FontChoice::Italic,
                    bold_mode: false,
                    in_text: false,
                    class: SemAtomClass::Ord,
                },
            )),
        }
    }

    #[test]
    fn display_all_tags_and_own_line_placement() {
        let font = StubFont::default();
        let lowered = LoweredFormula {
            root: sym_item('x').node,
            equation: None,
            tagging: TaggingSpec {
                form: default_tag_form_spec(),
                number_template: None,
                side_left: None,
            },
            env_after: MacroEnv::new(),
        };
        let opts = RenderOptions {
            style: Style::Display,
            tags: TagMode::All,
            max_width: Some(12.0),
            equation_counter: 4,
            ..RenderOptions::default()
        };
        let (snap, missing) = display(&lowered, &font, &opts, &BTreeMap::new());
        assert!(missing.is_empty());
        assert_eq!(snap.marks().len(), 1);
        assert_eq!(snap.marks()[0].text, "(5)");
        assert_eq!(snap.marks()[0].number, Some(5));
        assert_eq!(snap.marks()[0].v, 0);

        // Narrow `max_width` pushes tag onto its own line below (`v < 0`).
        let narrow_opts = RenderOptions {
            max_width: Some(1.2),
            ..opts
        };
        let (narrow_snap, _) = display(&lowered, &font, &narrow_opts, &BTreeMap::new());
        assert_eq!(narrow_snap.marks().len(), 1);
        assert!(narrow_snap.marks()[0].v < 0);
    }

    #[test]
    fn ref_links_bussproofs_display_delim_and_dotsfor_compose_cleanly() {
        let font = StubFont::default();
        let env = MacroEnv::new();

        // `\eqref{eq:one}` + `\ref{missing}` inside a row.
        let ref_known = SemanticItem {
            rel_src_start: 0,
            src_len: 14,
            node: Arc::new(SemanticNode::new(
                14,
                SemanticKind::Ref {
                    label: "eq:one".to_string(),
                    eq_form: Some(Box::new(default_tag_form_spec())),
                    env_snapshot: env.clone(),
                },
            )),
        };
        let ref_unknown = SemanticItem {
            rel_src_start: 14,
            src_len: 13,
            node: Arc::new(SemanticNode::new(
                13,
                SemanticKind::Ref {
                    label: "missing".to_string(),
                    eq_form: None,
                    env_snapshot: env.clone(),
                },
            )),
        };
        let row = Arc::new(SemanticNode::new(
            27,
            SemanticKind::Row {
                items: Arc::from([ref_known, ref_unknown]),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        let mut host = BTreeMap::new();
        host.insert("eq:one".to_string(), "1".to_string());
        let mut cache = ComposeCache::new();
        let (snap, missing) = compose_node_snapshot(
            &row,
            &font,
            MathLevel::Disp,
            LabelRefs {
                own: None,
                host: Some(&host),
            },
            &mut cache,
        );
        assert!(missing.contains("missing"));
        assert!(!missing.contains("eq:one"));
        assert_eq!(snap.links().len(), 2);
        assert!(snap.links()[0].defined);
        assert!(!snap.links()[1].defined);
        assert!(snap.links()[1].u > snap.links()[0].u);

        // `bussproofs` (`ProofTree`, `Inference` across all `ProofLineSpec`s, `Sequent`).
        let seq = SemanticItem {
            rel_src_start: 0,
            src_len: 3,
            node: Arc::new(SemanticNode::new(
                3,
                SemanticKind::Sequent {
                    parts: Box::new([sym_item('A'), sym_item('='), sym_item('B')]),
                },
            )),
        };
        for line_style in [
            ProofLineSpec::None,
            ProofLineSpec::Solid,
            ProofLineSpec::Dashed,
            ProofLineSpec::Dotted,
            ProofLineSpec::Double,
        ] {
            let inf = SemanticItem {
                rel_src_start: 0,
                src_len: 5,
                node: Arc::new(SemanticNode::new(
                    5,
                    SemanticKind::Inference(Box::new(InferenceSpec {
                        premises: Arc::from([seq.clone(), sym_item('C')]),
                        conclusion: sym_item('D'),
                        left: Some(sym_item('L')),
                        right: Some(sym_item('R')),
                        line: line_style,
                        root_at_top: false,
                    })),
                )),
            };
            let tree = Arc::new(SemanticNode::new(
                5,
                SemanticKind::ProofTree {
                    proofs: Arc::from([inf]),
                },
            ));
            let (pt_snap, _) = compose_node_snapshot(
                &tree,
                &font,
                MathLevel::Disp,
                LabelRefs::default(),
                &mut cache,
            );
            assert!(pt_snap.bounds().width > 0);
        }

        // `TableSpec` with `sides` (`DisplayDelimiter`), `DotsFor`, `mathstrut`, and `Align` equation.
        let dots_cell = SemanticItem {
            rel_src_start: 0,
            src_len: 12,
            node: Arc::new(SemanticNode::new(
                12,
                SemanticKind::DotsFor {
                    columns: 2,
                    spread_em: ONE_EM,
                },
            )),
        };
        let left_delim = SemanticItem {
            rel_src_start: 0,
            src_len: 1,
            node: Arc::new(SemanticNode::new(
                1,
                SemanticKind::DisplayDelimiter {
                    delim: Some('{'),
                    open: true,
                    numcases: false,
                },
            )),
        };
        let right_delim = SemanticItem {
            rel_src_start: 0,
            src_len: 1,
            node: Arc::new(SemanticNode::new(
                1,
                SemanticKind::DisplayDelimiter {
                    delim: Some('}'),
                    open: false,
                    numcases: false,
                },
            )),
        };
        let table = TableSpec {
            env_name: "align".to_string(),
            rows: Arc::from([
                TableRow {
                    cells: Arc::from([sym_item('a'), sym_item('b')]),
                    extra_space: SemDim::fixed_em(0),
                    col0_placement: None,
                    row_surface: PaintToken::Inherit,
                    cell_surfaces: Arc::from(&[][..]),
                },
                TableRow {
                    cells: Arc::from([dots_cell]),
                    extra_space: SemDim::fixed_em(0),
                    col0_placement: None,
                    row_surface: PaintToken::Inherit,
                    cell_surfaces: Arc::from(&[][..]),
                },
            ]),
            cols: Arc::from([
                ColSpec {
                    align: ColPlacement::End,
                    gap_after: SemDim::fixed_em(0),
                },
                ColSpec {
                    align: ColPlacement::Start,
                    gap_after: SemDim::fixed_em(ONE_EM),
                },
            ]),
            array_slots: None,
            cell_style: Some(MathLevel::Disp),
            cell_cramped: false,
            anchor: VertAnchor::Axis,
            open_delim: None,
            close_delim: None,
            row_baseline_em: em_from_f32(1.2),
            row_line_gap_em: em_from_f32(0.1),
            strut_ascent_em: em_from_f32(0.84),
            strut_descent_em: em_from_f32(0.36),
            edge_pad_em: 0,
            min_width: None,
            col_surfaces: Arc::from(&[][..]),
            h_rules: Arc::from([StrokeKind::None, StrokeKind::None, StrokeKind::None]),
            h_rule_runs: None,
            v_rules: Arc::from([StrokeKind::Solid, StrokeKind::Solid, StrokeKind::Solid]),
            is_pair_alignment: true,
            mathstrut: true,
            intertexts: Arc::from([false, false]),
            sides: Some(Box::new([left_delim, right_delim])),
        };
        let align_lowered = LoweredFormula {
            root: Arc::new(SemanticNode::new(
                10,
                SemanticKind::Table(Box::new(table.clone())),
            )),
            equation: Some(EquationEnvSpec {
                kind: EquationKindSpec::Align,
                numbered: true,
                sub_numbered: false,
                tags_left: false,
                spacing: PairSpacingSpec::Spread,
                table: Some(Box::new(table)),
                tags: vec![
                    RowTagSpec {
                        explicit_tag: None,
                        no_tag: false,
                        label: Some("row1".to_string()),
                        raise: None,
                    },
                    RowTagSpec {
                        explicit_tag: None,
                        no_tag: true,
                        label: None,
                        raise: None,
                    },
                ],
                tag_forms: Vec::new(),
                shoves: Vec::new(),
            }),
            tagging: TaggingSpec {
                form: default_tag_form_spec(),
                number_template: None,
                side_left: None,
            },
            env_after: env,
        };
        let align_opts = RenderOptions {
            style: Style::Display,
            tags: TagMode::Ams,
            max_width: Some(20.0),
            ..RenderOptions::default()
        };
        let (align_snap, _) = display(&align_lowered, &font, &align_opts, &BTreeMap::new());
        assert_eq!(
            defined_labels(&align_snap).get("row1").map(String::as_str),
            Some("1")
        );
    }
}
