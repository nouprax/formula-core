//! TeX Appendix G fixed-point layout rules, `MemoSlot` memoization (**INV-5**),
//! seam-only horizontal sequence assembly (`Bin <-> Ord` & Rule 20), and two-tier
//! `amsmath` grid layout (**INV-6**).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::font::{Corner, GlyphMetrics, MathFont, PathCmd};
use crate::ir::{
    BorderSpec, Bounds, ChildItem, EmUnit, FontSlot, Frame, FrameRole, IrElement, ONE_EM, ONE_PT,
    PaintToken, PathStep, PathVerb, ThemeSlot, em_add, em_clamp, em_from_f32, em_mul, em_ratio,
    em_sub, em_to_f32,
};
use crate::semantic::{
    ColPlacement, DimUnit, FontChoice, InferenceSpec, MacroEnv, MathLevel, ProofLineSpec,
    SemAtomClass, SemDim, SemLimits, SemanticItem, SemanticKind, SemanticNode, StrokeKind,
    TableSlot, TableSpec, TagFormSpec, VertAnchor,
};
use crate::tape::{LinkArea, Snapshot, TapeDiff};

use super::metrics::{
    DEFAULT_FONT_HASH128, FixedMathConsts, ResolvedChar, SingleGlyphAtOrigin,
    build_accent_stretched, build_horizontal_stretchy, build_vertical_delimiter,
    build_vertical_stretch, compute_font_hash128, encode_char_probe,
    extract_single_glyph_at_origin, pick_vertical_variant, resolve_char_metrics,
    script_cut_in_kern, select_font_slot, stretch_horizontal_metrics,
};
use super::{ComposeCache, ComposeStepCounts, ComposedBox, FxHashMap, MemoSlot};

/// Optional formula-local (`own`) and host-supplied (`host`) `\label -> reference` maps for `\ref`/`\eqref`.
#[derive(Copy, Clone, Default)]
pub(crate) struct LabelRefs<'a> {
    pub(crate) own: Option<&'a BTreeMap<String, String>>,
    pub(crate) host: Option<&'a BTreeMap<String, String>>,
}

/// Side-table associating outermost `\ref`/`\eqref` [`Frame`] allocations with their local [`LinkArea`].
#[derive(Clone, Default)]
pub(crate) struct FrameLinkMap {
    entries: FxHashMap<usize, (Arc<Frame>, LinkArea)>,
}

impl FrameLinkMap {
    fn record(&mut self, frame: Arc<Frame>, area: LinkArea) {
        let ptr = Arc::as_ptr(&frame) as usize;
        self.entries.insert(ptr, (frame, area));
    }

    pub(crate) fn collect_links(&self, root: &Frame) -> Vec<LinkArea> {
        if self.entries.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut stack: Vec<(&Frame, EmUnit, EmUnit)> = Vec::with_capacity(16);
        stack.push((root, 0, 0));
        while let Some((cur, u, v)) = stack.pop() {
            if let Some((_, area)) = self.entries.get(&(std::ptr::from_ref(cur) as usize)) {
                out.push(LinkArea {
                    label: area.label.clone(),
                    defined: area.defined,
                    u: em_add(u, area.u),
                    v: em_add(v, area.v),
                    width: area.width,
                    ascent: area.ascent,
                    descent: area.descent,
                });
            }
            for child in cur.items.iter().rev() {
                if let IrElement::SubFrame(sub) = &child.content {
                    stack.push((sub, em_add(u, child.du), em_add(v, child.dv)));
                }
            }
        }
        out
    }
}

/// Top-level piece laid out for `linebreak.rs` (`segments_for` and `display_lines`).
#[derive(Clone, Debug)]
pub(crate) struct LinePiece {
    pub(crate) frame: Arc<Frame>,
    pub(crate) rel_src_start: u32,
    pub(crate) src_len: u32,
    pub(crate) space_before: EmUnit,
    pub(crate) first_class: Option<SemAtomClass>,
    pub(crate) last_class: Option<SemAtomClass>,
    pub(crate) discardable: bool,
}

/// Top-level element stream for `linebreak.rs`.
#[derive(Clone, Debug)]
pub(crate) enum LineElem {
    Piece(LinePiece),
    Penalty(i32),
    Discretionary(Arc<Frame>),
}

/// Optional spacing and row-extent overrides for `equations.rs` table layout.
#[derive(Clone, Debug, Default)]
pub(crate) struct TableOverrides {
    pub(crate) column_gaps_em: Option<Vec<f32>>,
    pub(crate) add_extra_gaps_em: Vec<f32>,
    pub(crate) row_mins_em: Vec<(f32, f32)>,
}

/// Row baseline (downward from table baseline in `f32` em) and vertical extent for `equations.rs`.
#[derive(Copy, Clone, Debug)]
pub(crate) struct TableRowExtent {
    pub(crate) baseline_down: f32,
    pub(crate) ascent: f32,
    pub(crate) descent: f32,
}

struct ProofBox {
    frame: Arc<Frame>,
    start: EmUnit,
    end: EmUnit,
    center: EmUnit,
}

impl ProofBox {
    fn kern(&mut self, d: EmUnit) {
        let new_w = em_add(self.frame.bounds.width, d);
        let bounds = Bounds::new(new_w, self.frame.bounds.ascent, self.frame.bounds.descent);
        let inner = Arc::clone(&self.frame);
        self.frame = Arc::new(Frame {
            role: FrameRole::GroupScope,
            bounds,
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: d,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::SubFrame(inner),
            }]),
        });
        self.start = em_add(self.start, d);
        self.end = em_add(self.end, d);
        self.center = em_add(self.center, d);
    }
}

/// Active local math typesetting state passed top-down (**INV-5**).
#[derive(Copy, Clone, Debug)]
struct TypesetCtx {
    style: MathLevel,
    cramped: bool,
    /// User size multiplier (`ONE_EM` = `\normalsize`, `1.2 * ONE_EM` = `\large`, etc.).
    user_scale: EmUnit,
    ink: PaintToken,
}

impl TypesetCtx {
    fn new(style: MathLevel) -> Self {
        Self {
            style,
            cramped: false,
            user_scale: ONE_EM,
            ink: PaintToken::Inherit,
        }
    }

    #[inline]
    fn total_scale(self, consts: &FixedMathConsts) -> EmUnit {
        em_mul(self.user_scale, consts.style_scale(self.style))
    }

    fn script_style(self) -> MathLevel {
        match self.style {
            MathLevel::Disp | MathLevel::Inline => MathLevel::Script,
            MathLevel::Script | MathLevel::SubScript => MathLevel::SubScript,
        }
    }

    fn sup_ctx(self) -> Self {
        Self {
            style: self.script_style(),
            cramped: self.cramped,
            ..self
        }
    }

    fn sub_ctx(self) -> Self {
        Self {
            style: self.script_style(),
            cramped: true,
            ..self
        }
    }

    fn frac_style(self) -> MathLevel {
        match self.style {
            MathLevel::Disp => MathLevel::Inline,
            _ => self.script_style(),
        }
    }

    fn num_ctx(self) -> Self {
        Self {
            style: self.frac_style(),
            cramped: self.cramped,
            ..self
        }
    }

    fn den_ctx(self) -> Self {
        Self {
            style: self.frac_style(),
            cramped: true,
            ..self
        }
    }

    fn cramped_ctx(self) -> Self {
        Self {
            cramped: true,
            ..self
        }
    }

    #[inline]
    fn cache_key(self, ir_hash128: u128, consts: &FixedMathConsts) -> MemoSlot {
        MemoSlot {
            ir_hash128,
            level: self.style,
            cramped: self.cramped,
            scale: self.total_scale(consts),
            ink: self.ink,
        }
    }
}

const MAX_COMPOSE_DEPTH: usize = 2048;

type ArrowLabelKey = (usize, MathLevel, bool, EmUnit, PaintToken, bool);

type InkExtentMap = FxHashMap<usize, (Arc<Frame>, EmUnit, EmUnit)>;

struct Composer<'a, 'b> {
    font: &'a dyn MathFont,
    is_default_font: bool,
    oneshot: bool,
    consts: FixedMathConsts,
    cache: RefCell<&'b mut ComposeCache>,
    arrow_labels: RefCell<FxHashMap<ArrowLabelKey, (Arc<SemanticNode>, ComposedBox)>>,
    ink_extents: RefCell<InkExtentMap>,
    in_arrow_label: Cell<u32>,
    counts: Cell<ComposeStepCounts>,
    depth: Cell<usize>,
    labels: LabelRefs<'a>,
    in_reference: Cell<bool>,
    missing_labels: RefCell<BTreeSet<String>>,
    frame_links: RefCell<FrameLinkMap>,
    display_extent: Cell<Option<(EmUnit, EmUnit)>>,
    calls: crate::stack::Calls,
}

fn compose_uncached_frame<'f>(
    comp: &'f Composer<'_, '_>,
    node: &'f Arc<SemanticNode>,
    ctx: TypesetCtx,
    out: crate::stack::Out<ComposedBox>,
) -> crate::stack::Frame<'f> {
    comp.calls.frame(move || async move {
        out.set(comp.compose_uncached(node, ctx).await);
    })
}

fn compose_proof_frame<'f>(
    comp: &'f Composer<'_, '_>,
    node: &'f Arc<SemanticNode>,
    ctx: TypesetCtx,
    out: crate::stack::Out<ProofBox>,
) -> crate::stack::Frame<'f> {
    comp.calls.frame(move || async move {
        out.set(match &node.kind {
            SemanticKind::Inference(inf) => {
                comp.compose_inference_proof(node.src_len, inf, ctx).await
            }
            _ => comp.compose_proof_formula(node, ctx).await,
        });
    })
}

fn prepare_compose_cache(font: &dyn MathFont, cache: &mut ComposeCache) -> bool {
    if cache.oneshot {
        return true;
    }
    let is_default_font = cache.trusted_font;
    let fh = if is_default_font {
        DEFAULT_FONT_HASH128
    } else {
        compute_font_hash128(font)
    };
    let probes_mismatch = !is_default_font
        && cache.font_hash128 == Some(fh)
        && cache
            .char_probes
            .iter()
            .any(|(&ch, &expected)| encode_char_probe(font, ch) != expected);
    if cache.font_hash128 != Some(fh) || probes_mismatch {
        cache.clear_all();
        cache.font_hash128 = Some(fh);
    }
    is_default_font
}

/// Composes a Stage-2 [`SemanticNode`] root into a root [`Frame`] (`(0, 0)` local baseline).
pub fn compose_root(
    sem_root: &Arc<SemanticNode>,
    font: &dyn MathFont,
    init_style: MathLevel,
    cache: &mut ComposeCache,
) -> (Arc<Frame>, EmUnit, ComposeStepCounts) {
    let oneshot = cache.oneshot;
    let is_default_font = prepare_compose_cache(font, cache);
    let consts = FixedMathConsts::from_math_constants(font.constants());
    let ctx = TypesetCtx::new(init_style);
    let root_scale = ctx.total_scale(&consts);

    crate::stack::run(|calls| async move {
        let comp = Composer {
            font,
            is_default_font,
            oneshot,
            consts,
            cache: RefCell::new(cache),
            arrow_labels: RefCell::new(FxHashMap::default()),
            ink_extents: RefCell::new(FxHashMap::default()),
            in_arrow_label: Cell::new(0),
            counts: Cell::new(ComposeStepCounts::default()),
            depth: Cell::new(0),
            labels: LabelRefs::default(),
            in_reference: Cell::new(false),
            missing_labels: RefCell::new(BTreeSet::new()),
            frame_links: RefCell::new(FrameLinkMap::default()),
            display_extent: Cell::new(None),
            calls,
        };

        // Assemble the top-level `Root` row directly without caching the whole-document root,
        // so prepending `a + ` at byte 0 has `frame_misses <= 2` and reuses 100% of shifted terms!
        let root_frame = match &sem_root.kind {
            SemanticKind::Row {
                items, edit_zone, ..
            } => {
                comp.compose_row_sequence(items, FrameRole::Row, *edit_zone, false, ctx, false)
                    .await
                    .frame
            }
            _ => comp.compose_cached(sem_root, ctx).await.frame,
        };

        (root_frame, root_scale, comp.counts.get())
    })
}

impl Composer<'_, '_> {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn resolve_char(
        &self,
        raw_ch: char,
        styled_ch: char,
        fc: FontChoice,
        bold_sym: bool,
        in_text: bool,
        style: MathLevel,
        scale: EmUnit,
    ) -> ResolvedChar {
        let mut cache = self.cache.borrow_mut();
        resolve_char_metrics(
            self.font, &mut cache, raw_ch, styled_ch, fc, bold_sym, in_text, style, scale,
        )
    }

    #[inline]
    fn cached_glyph(&self, ch: char, script_level: u8) -> Option<GlyphMetrics> {
        self.cache
            .borrow_mut()
            .lookup_glyph(self.font, ch, script_level)
    }

    #[inline]
    fn extract_single_glyph(&self, frame: &Frame) -> Option<SingleGlyphAtOrigin> {
        let mut cache = self.cache.borrow_mut();
        extract_single_glyph_at_origin(self.font, &mut cache, frame)
    }

    #[inline]
    fn record_char(&self, ch: char) {
        if !self.is_default_font {
            let f = self.font;
            let mut cache = self.cache.borrow_mut();
            cache
                .char_probes
                .entry(ch)
                .or_insert_with(|| encode_char_probe(f, ch));
        }
    }

    #[inline]
    fn inc_frame_hits(&self) {
        let mut c = self.counts.get();
        c.frame_hits = c.frame_hits.saturating_add(1);
        self.counts.set(c);
    }

    #[inline]
    fn inc_frame_misses(&self) {
        let mut c = self.counts.get();
        c.frame_misses = c.frame_misses.saturating_add(1);
        self.counts.set(c);
    }

    #[inline]
    fn inc_cells_reused(&self) {
        let mut c = self.counts.get();
        c.cells_reused = c.cells_reused.saturating_add(1);
        self.counts.set(c);
    }

    #[inline]
    fn inc_cells_computed(&self) {
        let mut c = self.counts.get();
        c.cells_computed = c.cells_computed.saturating_add(1);
        self.counts.set(c);
    }

    async fn compose_cached(&self, node: &Arc<SemanticNode>, ctx: TypesetCtx) -> ComposedBox {
        let d = self.depth.get();
        if d > MAX_COMPOSE_DEPTH {
            return ComposedBox {
                frame: Arc::new(Frame::blank(FrameRole::ErrorBox, false)),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: 0,
                is_one_char: false,
                slant_in_advance: false,
            };
        }
        if self.oneshot {
            let shared_dag = (Arc::strong_count(node) > 1 || self.in_arrow_label.get() > 0)
                && self.display_extent.get().is_none()
                && !matches!(
                    node.kind,
                    SemanticKind::Ref { .. } | SemanticKind::DisplayDelimiter { .. }
                );
            if shared_dag {
                let pkey: ArrowLabelKey = (
                    Arc::as_ptr(node) as usize,
                    ctx.style,
                    ctx.cramped,
                    ctx.user_scale,
                    ctx.ink,
                    self.in_reference.get(),
                );
                if let Some((_, cached)) = self.arrow_labels.borrow().get(&pkey) {
                    return cached.clone();
                }
                self.depth.set(d + 1);
                let built = if let Some(leaf) = self.try_compose_leaf(node, ctx) {
                    leaf
                } else {
                    self.calls
                        .call_with(|out| compose_uncached_frame(self, node, ctx, out))
                        .await
                };
                self.depth.set(d);
                self.arrow_labels
                    .borrow_mut()
                    .insert(pkey, (Arc::clone(node), built.clone()));
                return built;
            }
            self.depth.set(d + 1);
            let built = if let Some(leaf) = self.try_compose_leaf(node, ctx) {
                leaf
            } else {
                self.calls
                    .call_with(|out| compose_uncached_frame(self, node, ctx, out))
                    .await
            };
            self.depth.set(d);
            return built;
        }
        let bypass_cache = self.in_reference.get()
            || self.display_extent.get().is_some()
            || matches!(
                node.kind,
                SemanticKind::Ref { .. } | SemanticKind::DisplayDelimiter { .. }
            );
        let key = ctx.cache_key(node.ir_hash128, &self.consts);
        if !bypass_cache {
            let cached = self.cache.borrow().probe_frame(&key, node);
            if let Some(hit) = cached {
                self.inc_frame_hits();
                return hit;
            }
        }
        self.inc_frame_misses();
        self.depth.set(d + 1);
        let built = if let Some(leaf) = self.try_compose_leaf(node, ctx) {
            leaf
        } else {
            self.calls
                .call_with(|out| compose_uncached_frame(self, node, ctx, out))
                .await
        };
        self.depth.set(d);
        if !bypass_cache {
            self.cache
                .borrow_mut()
                .insert_frame(key, Arc::clone(node), built.clone());
        }
        built
    }

    fn resolve_dim(&self, dim: SemDim, ctx: TypesetCtx) -> EmUnit {
        match dim.unit {
            DimUnit::FixedEm => dim.value,
            DimUnit::FontEm => em_mul(dim.value, ctx.user_scale),
            DimUnit::MathMu => em_mul(dim.value, ctx.total_scale(&self.consts)),
        }
    }

    /// Computes `(ink_bottom_v, ink_top_v)` (`v` upward from baseline) of `root` in `O(1)`
    /// amortized work per `Arc<Frame>` across nested script chains (`layout.rs:1698-1705`).
    fn frame_ink_v_extent(&self, root: &Arc<Frame>) -> (EmUnit, EmUnit) {
        let root_key = Arc::as_ptr(root) as usize;
        if let Some(&(_, b, t)) = self.ink_extents.borrow().get(&root_key) {
            return if b <= t { (b, t) } else { (0, 0) };
        }
        let mut stack: Vec<(Arc<Frame>, usize)> = vec![(Arc::clone(root), 0)];
        while let Some((cur, idx)) = stack.last_mut() {
            let cur_key = Arc::as_ptr(cur) as usize;
            if self.ink_extents.borrow().contains_key(&cur_key) {
                stack.pop();
                continue;
            }
            if *idx < cur.items.len() {
                let child = &cur.items[*idx];
                *idx += 1;
                if let IrElement::SubFrame(sub) = &child.content {
                    let sub_key = Arc::as_ptr(sub) as usize;
                    if !self.ink_extents.borrow().contains_key(&sub_key) {
                        let sub_arc = Arc::clone(sub);
                        stack.push((sub_arc, 0));
                    }
                }
                continue;
            }
            let finished = stack.pop().unwrap().0;
            let mut min_v = EmUnit::MAX;
            let mut max_v = EmUnit::MIN;
            if (finished.surface.is_explicit() || finished.border.is_some())
                && (finished.bounds.ascent > 0 || finished.bounds.descent > 0)
            {
                min_v = min_v.min(-finished.bounds.descent);
                max_v = max_v.max(finished.bounds.ascent);
            }
            for child in finished.items.iter() {
                let cv = child.dv;
                match &child.content {
                    IrElement::SubFrame(sub) => {
                        let sub_key = Arc::as_ptr(sub) as usize;
                        if let Some(&(_, sb, st)) = self.ink_extents.borrow().get(&sub_key)
                            && sb <= st
                        {
                            min_v = min_v.min(em_add(cv, sb));
                            max_v = max_v.max(em_add(cv, st));
                        }
                    }
                    IrElement::CharAtom {
                        slot,
                        shape_id,
                        scale,
                        codepoint,
                        bounds,
                        ..
                    } => {
                        let mut bot = em_sub(cv, bounds.descent);
                        let mut top = em_add(cv, bounds.ascent);
                        if (bounds.ascent == 0 || bounds.descent == 0)
                            && *shape_id != 0
                            && !matches!(
                                slot,
                                FontSlot::Size1Regular
                                    | FontSlot::Size2Regular
                                    | FontSlot::Size3Regular
                                    | FontSlot::Size4Regular
                            )
                        {
                            let cached_ink = {
                                let mut cache = self.cache.borrow_mut();
                                cache.glyph_by_id.get(shape_id).copied().or_else(|| {
                                    let ch = char::from_u32(*codepoint)?;
                                    let m = cache
                                        .lookup_glyph(self.font, ch, 0)
                                        .filter(|m| m.glyph_id == *shape_id)
                                        .or_else(|| {
                                            cache
                                                .lookup_glyph(self.font, ch, 1)
                                                .filter(|m| m.glyph_id == *shape_id)
                                        })
                                        .or_else(|| {
                                            cache
                                                .lookup_glyph(self.font, ch, 2)
                                                .filter(|m| m.glyph_id == *shape_id)
                                        })?;
                                    Some((m.ink_bottom, m.ink_top))
                                })
                            };
                            if let Some((ink_bot, ink_top)) = cached_ink {
                                bot = em_add(cv, em_mul(em_from_f32(ink_bot), *scale));
                                top = em_add(cv, em_mul(em_from_f32(ink_top), *scale));
                            }
                        }
                        min_v = min_v.min(bot.min(top));
                        max_v = max_v.max(top.max(bot));
                    }
                    IrElement::RuleBar {
                        width, thickness, ..
                    } => {
                        if *width > 0 && *thickness > 0 {
                            min_v = min_v.min(cv);
                            max_v = max_v.max(em_add(cv, *thickness));
                        }
                    }
                    IrElement::SlantStroke {
                        width,
                        ascent,
                        descent,
                        ..
                    } => {
                        if *width > 0 {
                            min_v = min_v.min(em_sub(cv, *descent));
                            max_v = max_v.max(em_add(cv, *ascent));
                        }
                    }
                    IrElement::Contour { bounds, .. } => {
                        if bounds.width > 0 || bounds.ascent > 0 || bounds.descent > 0 {
                            min_v = min_v.min(em_sub(cv, bounds.descent));
                            max_v = max_v.max(em_add(cv, bounds.ascent));
                        }
                    }
                    IrElement::CaretStop { .. } => {}
                }
            }
            let fin_key = Arc::as_ptr(&finished) as usize;
            self.ink_extents
                .borrow_mut()
                .insert(fin_key, (finished, min_v, max_v));
        }
        match self
            .ink_extents
            .borrow()
            .get(&root_key)
            .map(|&(_, b, t)| (b, t))
        {
            Some((b, t)) if b <= t => (b, t),
            _ => (0, 0),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn compose_sym(
        &self,
        src_len: u32,
        raw_ch: char,
        styled_ch: char,
        fc: FontChoice,
        bold_mode: bool,
        in_text: bool,
        class: SemAtomClass,
        ctx: TypesetCtx,
        fold_italic: bool,
    ) -> ComposedBox {
        self.record_char(raw_ch);
        self.record_char(styled_ch);
        let scale = ctx.total_scale(&self.consts);
        if matches!(raw_ch, '\u{E408}'..='\u{E42E}') {
            for mc in [
                '\u{2212}', '\u{2190}', '\u{2192}', '\u{2194}', '\u{21C0}', '\u{21BD}', '\u{21CC}',
                '\u{21C6}', '\u{27F5}', '\u{27F6}', '\u{27F7}',
            ] {
                self.record_char(mc);
            }
            let mh_frame =
                compose_mhchem_glyph(self.font, &self.consts, raw_ch, scale, src_len, ctx.ink);
            return ComposedBox {
                accent_attach: mh_frame.bounds.width / 2,
                frame: Arc::new(mh_frame),
                first_class: class,
                last_class: class,
                italic_corr: 0,
                is_one_char: false,
                slant_in_advance: false,
            };
        }
        let rc = self.resolve_char(raw_ch, styled_ch, fc, bold_mode, in_text, ctx.style, scale);
        let role = if in_text {
            FrameRole::TextRun
        } else {
            FrameRole::Row
        };
        // TeX Rule 17: an unscripted math character includes its italic correction in its width;
        // scripts on a character use `italic_corr` separately instead (Rule 18).
        let (frame_w, out_ic) = if fold_italic && !in_text {
            (em_add(rc.bounds.width, rc.italic_corr), 0)
        } else {
            (rc.bounds.width, if in_text { 0 } else { rc.italic_corr })
        };
        let frame_bounds = Bounds::new(frame_w, rc.bounds.ascent, rc.bounds.descent);
        let frame = Arc::new(Frame {
            role,
            bounds: frame_bounds,
            ink: ctx.ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len,
                content: IrElement::CharAtom {
                    slot: rc.slot,
                    shape_id: rc.shape_id,
                    scale,
                    codepoint: rc.codepoint,
                    ink_start: rc.ink_start,
                    ink_end: rc.ink_end,
                    ink: PaintToken::Inherit,
                    bounds: frame_bounds,
                },
            }]),
        });
        ComposedBox {
            frame,
            first_class: class,
            last_class: class,
            italic_corr: out_ic,
            accent_attach: rc.accent_attach,
            is_one_char: !in_text,
            slant_in_advance: false,
        }
    }

    /// Composes leaf [`SemanticKind`]s synchronously without allocating an arena frame.
    fn try_compose_leaf(&self, node: &Arc<SemanticNode>, ctx: TypesetCtx) -> Option<ComposedBox> {
        Some(match &node.kind {
            SemanticKind::Sym {
                raw_ch,
                styled_ch,
                font: fc,
                bold_mode,
                in_text,
                class,
            } => self.compose_sym(
                node.src_len,
                *raw_ch,
                *styled_ch,
                *fc,
                *bold_mode,
                *in_text,
                *class,
                ctx,
                true,
            ),
            SemanticKind::FixedDelim {
                delim,
                target_total_em,
                class,
            } => {
                self.record_char('(');
                if let Some(ch) = *delim {
                    self.record_char(ch);
                }
                // `amsmath` `\bBigg@`: `n * 1.2 * (ht+dp of '(')` at `ctx.user_scale`, with
                // `\delimiterfactor = 901` and `\delimitershortfall = 5pt` (`0.5em`), centered
                // on `axis_height` at the active math style's scale (`layout.rs:1196-1206`)!
                let paren_tot = self
                    .font
                    .glyph('(')
                    .map_or(ONE_EM, |m| em_from_f32(m.ascent + m.descent));
                let target_raw = em_mul(em_mul(*target_total_em, paren_tot), ctx.user_scale);
                let target_h =
                    em_ratio(target_raw, 901, 1000).max(em_sub(target_raw, em_from_f32(0.5)));
                let scale = ctx.total_scale(&self.consts);
                let mut d_frame = build_vertical_delimiter(
                    self.font,
                    &self.consts,
                    *delim,
                    target_h,
                    scale,
                    ctx.ink,
                );
                let axis = em_mul(self.consts.axis_height, scale);
                let strut_asc = em_add(axis, target_raw / 2);
                let strut_desc = em_sub(target_raw / 2, axis);
                d_frame.bounds.ascent = d_frame.bounds.ascent.max(strut_asc);
                d_frame.bounds.descent = d_frame.bounds.descent.max(strut_desc);
                let rebound = rebind_frame_span(d_frame, node.src_len);
                ComposedBox {
                    frame: Arc::new(rebound),
                    first_class: *class,
                    last_class: *class,
                    italic_corr: 0,
                    accent_attach: 0,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::StyleChange { .. } => ComposedBox {
                frame: Arc::new(Frame::blank(FrameRole::Row, false)),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: 0,
                is_one_char: false,
                slant_in_advance: false,
            },
            SemanticKind::Kern(dim) => {
                let w = self.resolve_dim(*dim, ctx);
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::Row,
                        bounds: Bounds::new(w, 0, 0),
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from(&[][..]),
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: 0,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::Rule {
                width,
                ascent,
                descent,
                raise,
                visible,
            } => {
                let w = self.resolve_dim(*width, ctx);
                let asc = self.resolve_dim(*ascent, ctx);
                let desc = self.resolve_dim(*descent, ctx);
                let r = self.resolve_dim(*raise, ctx);
                let h = em_add(asc, r);
                let d = em_sub(desc, r);
                let th = em_add(h, d);
                let final_asc = h.max(0);
                let final_desc = d.max(0);
                let items: Arc<[ChildItem]> = if *visible && w > 0 && th > 0 {
                    Arc::from([ChildItem {
                        du: 0,
                        dv: -d,
                        rel_src_start: 0,
                        src_len: node.src_len,
                        content: IrElement::RuleBar {
                            width: w,
                            thickness: th,
                            ink: PaintToken::Inherit,
                        },
                    }])
                } else {
                    Arc::from(&[][..])
                };
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::Row,
                        bounds: Bounds::new(w, final_asc, final_desc),
                        ink: ctx.ink,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items,
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: w / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::XMathStrut {
                up_scale,
                down_scale,
            } => {
                self.record_char('(');
                let scale = ctx.total_scale(&self.consts);
                let paren =
                    self.resolve_char('(', '(', FontChoice::Roman, false, false, ctx.style, scale);
                let tot = em_add(paren.bounds.ascent, paren.bounds.descent);
                let asc = em_add(paren.bounds.ascent, em_mul(*up_scale, tot)).max(0);
                let desc = em_add(paren.bounds.descent, em_mul(*down_scale, tot)).max(0);
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::Row,
                        bounds: Bounds::new(0, asc, desc),
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from(&[][..]),
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: 0,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::LineBreak => ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::ZERO,
                    ink: PaintToken::Inherit,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from(&[][..]),
                }),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: 0,
                is_one_char: false,
                slant_in_advance: false,
            },
            SemanticKind::WordSpace { .. } => {
                self.record_char(' ');
                let scale = ctx.total_scale(&self.consts);
                let sp = self
                    .font
                    .glyph(' ')
                    .map_or(ONE_EM / 4, |m| em_from_f32(m.advance));
                let w = em_mul(sp, scale);
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::Row,
                        bounds: Bounds::new(w, 0, 0),
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from(&[][..]),
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: 0,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::Placeholder => {
                let scale = ctx.total_scale(&self.consts);
                let asc = em_mul(em_from_f32(0.70), scale);
                let desc = em_mul(em_from_f32(0.20), scale);
                // Zero-width `CaretStop` so TeX layout metrics stay untouched while empty `{}` is clickable!
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::Row,
                        bounds: Bounds::ZERO,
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
                                ascent: asc,
                                descent: desc,
                            },
                        }]),
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: 0,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::Malformed { label } => self.compose_error_box(node.src_len, label, ctx),
            SemanticKind::Penalty(_) | SemanticKind::DotsFor { .. } => ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::ZERO,
                    ink: PaintToken::Inherit,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from(&[][..]),
                }),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: 0,
                is_one_char: false,
                slant_in_advance: false,
            },
            _ => return None,
        })
    }

    async fn compose_uncached(&self, node: &Arc<SemanticNode>, ctx: TypesetCtx) -> ComposedBox {
        if let Some(leaf) = self.try_compose_leaf(node, ctx) {
            return leaf;
        }
        match &node.kind {
            SemanticKind::Sym { .. }
            | SemanticKind::FixedDelim { .. }
            | SemanticKind::StyleChange { .. }
            | SemanticKind::Kern(_)
            | SemanticKind::Rule { .. }
            | SemanticKind::XMathStrut { .. }
            | SemanticKind::LineBreak
            | SemanticKind::WordSpace { .. }
            | SemanticKind::Penalty(_)
            | SemanticKind::DotsFor { .. }
            | SemanticKind::Placeholder
            | SemanticKind::Malformed { .. } => unreachable!("handled by try_compose_leaf"),
            SemanticKind::IndentAlign { body, .. } => self.compose_cached(&body.node, ctx).await,
            SemanticKind::Discretionary(_) => ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::ZERO,
                    ink: PaintToken::Inherit,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from(&[][..]),
                }),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: 0,
                is_one_char: false,
                slant_in_advance: false,
            },
            SemanticKind::Ref {
                label,
                eq_form,
                env_snapshot,
            } => {
                self.compose_ref(node.src_len, label, eq_form.as_deref(), env_snapshot, ctx)
                    .await
            }
            SemanticKind::DisplayDelimiter {
                delim,
                open,
                numcases,
            } => self.compose_display_delimiter(node.src_len, *delim, *open, *numcases, ctx),
            SemanticKind::ProofTree { proofs } => self.compose_proof_tree(proofs, ctx).await,
            SemanticKind::Inference(_) => {
                let pb = self.compose_proof(node, ctx).await;
                let w = pb.frame.bounds.width;
                ComposedBox {
                    frame: pb.frame,
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: w / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::Sequent { parts } => {
                let (frame, _) = self.compose_sequent_parts(parts, ctx).await;
                let w = frame.bounds.width;
                ComposedBox {
                    frame,
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: w / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }

            SemanticKind::Row {
                items,
                is_brace_scope,
                edit_zone,
            } => {
                let role = if *is_brace_scope {
                    FrameRole::GroupScope
                } else {
                    FrameRole::Row
                };
                self.compose_row_sequence(items, role, *edit_zone, *is_brace_scope, ctx, false)
                    .await
            }
            SemanticKind::OpAtom {
                large_ch,
                small_ch,
                label,
                body,
                ..
            } => {
                if let Some(ch) = *large_ch {
                    self.record_char(ch);
                }
                if let Some(ch) = *small_ch {
                    self.record_char(ch);
                }
                if let Some(s) = label {
                    for ch in s.chars() {
                        self.record_char(ch);
                    }
                }
                self.compose_op_atom(
                    node.src_len,
                    *large_ch,
                    *small_ch,
                    label.as_deref(),
                    body.as_ref(),
                    ctx,
                )
                .await
            }
            SemanticKind::Scripts {
                base,
                sup,
                sub,
                is_prescript,
            } => {
                self.compose_scripts(
                    node.src_len,
                    base,
                    sup.as_ref(),
                    sub.as_ref(),
                    *is_prescript,
                    ctx,
                )
                .await
            }
            SemanticKind::SideSet {
                left_sup,
                left_sub,
                right_sup,
                right_sub,
                op,
            } => {
                self.compose_sideset(
                    node.src_len,
                    left_sup.as_ref(),
                    left_sub.as_ref(),
                    right_sup.as_ref(),
                    right_sub.as_ref(),
                    op,
                    ctx,
                )
                .await
            }
            SemanticKind::Frac {
                num,
                den,
                rule_thickness,
                forced_style,
                size_factor,
                frac_ink,
                open_delim,
                close_delim,
                num_align,
                den_align,
                nice,
            } => {
                if let Some(ch) = *open_delim {
                    self.record_char(ch);
                }
                if let Some(ch) = *close_delim {
                    self.record_char(ch);
                }
                self.compose_fraction(
                    node.src_len,
                    num,
                    den,
                    *rule_thickness,
                    (*forced_style, *size_factor, *frac_ink),
                    *open_delim,
                    *close_delim,
                    *num_align,
                    *den_align,
                    *nice,
                    ctx,
                )
                .await
            }
            SemanticKind::Radical { deg, body } => {
                self.record_char('\u{221A}');
                self.compose_radical(node.src_len, deg.as_ref(), body, ctx)
                    .await
            }
            SemanticKind::DelimGroup {
                open_delim,
                open_span,
                segments,
                middles,
                close_delim,
                close_span,
            } => {
                if let Some(ch) = *open_delim {
                    self.record_char(ch);
                }
                for (mc, _, _) in middles.iter() {
                    if let Some(ch) = *mc {
                        self.record_char(ch);
                    }
                }
                if let Some(ch) = *close_delim {
                    self.record_char(ch);
                }
                self.compose_delim_group(
                    (*open_delim, *open_span),
                    segments,
                    middles,
                    (*close_delim, *close_span),
                    ctx,
                )
                .await
            }
            SemanticKind::Accent {
                accent_ch,
                wide,
                body,
            } => {
                self.record_char(*accent_ch);
                self.compose_accent(node.src_len, *accent_ch, *wide, body, ctx)
                    .await
            }
            SemanticKind::BarLine { over, body } => {
                self.compose_bar_line(node.src_len, *over, body, ctx).await
            }
            SemanticKind::HorizBrace {
                ch,
                over,
                is_square_bracket,
                limits,
                rule_thickness,
                arm_len,
                body,
            } => {
                self.record_char(*ch);
                self.compose_horiz_brace(
                    node.src_len,
                    *ch,
                    *over,
                    (*is_square_bracket, *limits, *rule_thickness, *arm_len),
                    body,
                    ctx,
                )
                .await
            }
            SemanticKind::Stack {
                base,
                over,
                under,
                class,
            } => {
                self.compose_stack(
                    node.src_len,
                    base,
                    over.as_ref(),
                    under.as_ref(),
                    *class,
                    ctx,
                )
                .await
            }
            SemanticKind::ExtArrow {
                arrow_ch,
                over,
                under,
                min_width_em,
                custom_kerns_mu,
            } => {
                self.record_char(*arrow_ch);
                for mc in [
                    '\u{2212}', '\u{2190}', '\u{2192}', '\u{2194}', '\u{21C0}', '\u{21BD}',
                    '\u{21CC}', '\u{21C6}', '\u{27F5}', '\u{27F6}', '\u{27F7}', '\u{27F8}',
                    '\u{27F9}', ' ',
                ] {
                    self.record_char(mc);
                }
                self.compose_ext_arrow(
                    *arrow_ch,
                    over.as_ref(),
                    under.as_ref(),
                    *min_width_em,
                    *custom_kerns_mu,
                    ctx,
                )
                .await
            }
            SemanticKind::Boxed {
                body,
                ink,
                surface,
                border_ink,
                border_thickness,
                border_dashed,
                border_sides,
                padding,
                width_override,
                placement,
                class,
            } => {
                let mut inner_ctx = ctx;
                if ink.is_explicit() {
                    inner_ctx.ink = *ink;
                }
                let inner = self.compose_cached(&body.node, inner_ctx).await;
                let pad = self.resolve_dim(*padding, ctx).max(0);
                let sides = *border_sides;
                let raw_th = if sides != 0 {
                    self.resolve_dim(*border_thickness, ctx).max(0)
                } else {
                    0
                };
                let full_four_sides = sides == 0x0F && raw_th > 0;
                let has_top = (sides & 0x01) != 0 && raw_th > 0;
                let has_right = (sides & 0x02) != 0 && raw_th > 0;
                let has_bot = (sides & 0x04) != 0 && raw_th > 0;
                let has_left = (sides & 0x08) != 0 && raw_th > 0;
                let pad_all = sides == 0 || sides == 0x0F || surface.is_explicit();
                let l_off = if has_left {
                    em_add(pad, raw_th)
                } else if pad_all {
                    pad
                } else {
                    0
                };
                let r_off = if has_right {
                    em_add(pad, raw_th)
                } else if pad_all {
                    pad
                } else {
                    0
                };
                let t_off = if has_top {
                    em_add(pad, raw_th)
                } else if pad_all {
                    pad
                } else {
                    0
                };
                let b_off = if has_bot {
                    em_add(pad, raw_th)
                } else if pad_all {
                    pad
                } else {
                    0
                };
                let content_w =
                    width_override.map_or(inner.frame.bounds.width, |d| self.resolve_dim(d, ctx));
                let w = em_add(content_w, em_add(l_off, r_off));
                let slack = em_sub(content_w, inner.frame.bounds.width);
                let align_du = match *placement {
                    ColPlacement::Start => 0,
                    ColPlacement::Mid => slack / 2,
                    ColPlacement::End => slack,
                };
                let asc = em_add(inner.frame.bounds.ascent, t_off);
                let desc = em_add(inner.frame.bounds.descent, b_off);
                let border = full_four_sides.then_some(BorderSpec {
                    thickness: raw_th,
                    dashed: *border_dashed,
                    ink: *border_ink,
                });
                let mut children = Vec::with_capacity(5);
                children.push(ChildItem {
                    du: em_add(l_off, align_du),
                    dv: 0,
                    rel_src_start: body.rel_src_start,
                    src_len: body.src_len,
                    content: IrElement::SubFrame(inner.frame),
                });
                if raw_th > 0 && !full_four_sides {
                    if has_top && w > 0 {
                        children.push(ChildItem {
                            du: 0,
                            dv: em_sub(asc, raw_th),
                            rel_src_start: 0,
                            src_len: node.src_len,
                            content: IrElement::RuleBar {
                                width: w,
                                thickness: raw_th,
                                ink: *border_ink,
                            },
                        });
                    }
                    if has_bot && w > 0 {
                        children.push(ChildItem {
                            du: 0,
                            dv: -desc,
                            rel_src_start: 0,
                            src_len: node.src_len,
                            content: IrElement::RuleBar {
                                width: w,
                                thickness: raw_th,
                                ink: *border_ink,
                            },
                        });
                    }
                    let tot_v = em_add(asc, desc);
                    if has_left && tot_v > 0 {
                        children.push(ChildItem {
                            du: 0,
                            dv: -desc,
                            rel_src_start: 0,
                            src_len: node.src_len,
                            content: IrElement::RuleBar {
                                width: raw_th,
                                thickness: tot_v,
                                ink: *border_ink,
                            },
                        });
                    }
                    if has_right && tot_v > 0 {
                        children.push(ChildItem {
                            du: em_sub(w, raw_th).max(0),
                            dv: -desc,
                            rel_src_start: 0,
                            src_len: node.src_len,
                            content: IrElement::RuleBar {
                                width: raw_th,
                                thickness: tot_v,
                                ink: *border_ink,
                            },
                        });
                    }
                }
                let role = if surface.is_explicit() || raw_th > 0 {
                    FrameRole::Boxed
                } else {
                    FrameRole::GroupScope
                };
                let frame = Arc::new(Frame {
                    role,
                    bounds: Bounds::new(w, asc, desc),
                    ink: ink.resolve(ctx.ink),
                    surface: *surface,
                    border,
                    edit_zone: false,
                    items: children.into(),
                });
                let zero_geom = raw_th == 0 && pad == 0 && width_override.is_none();
                ComposedBox {
                    frame,
                    first_class: *class,
                    last_class: *class,
                    italic_corr: if zero_geom { inner.italic_corr } else { 0 },
                    accent_attach: if zero_geom {
                        inner.accent_attach
                    } else {
                        w / 2
                    },
                    is_one_char: zero_geom && inner.is_one_char && *class == inner.first_class,
                    slant_in_advance: zero_geom && inner.slant_in_advance,
                }
            }
            SemanticKind::Phantom {
                body,
                keep_w,
                keep_v,
            } => {
                let inner = self.compose_cached(&body.node, ctx).await;
                let b = Bounds::new(
                    if *keep_w { inner.frame.bounds.width } else { 0 },
                    if *keep_v {
                        inner.frame.bounds.ascent
                    } else {
                        0
                    },
                    if *keep_v {
                        inner.frame.bounds.descent
                    } else {
                        0
                    },
                );
                // Zero-draw frame preserving exact TeX phantom metrics + interactive `CaretStop`!
                let items: Arc<[ChildItem]> = if node.src_len > 0 {
                    Arc::from([ChildItem {
                        du: 0,
                        dv: 0,
                        rel_src_start: 0,
                        src_len: node.src_len,
                        content: IrElement::CaretStop {
                            width: b.width,
                            ascent: b.ascent,
                            descent: b.descent,
                        },
                    }])
                } else {
                    Arc::from(&[][..])
                };
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: b,
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items,
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: b.width / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::HalfPhantom(body) => {
                let inner = self.compose_cached(&body.node, ctx).await;
                let half_w = inner.frame.bounds.width / 2;
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: Bounds::new(half_w, 0, 0),
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from(&[][..]),
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: half_w / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::Enclose(enc) => self.compose_enclose(node.src_len, enc, ctx).await,
            SemanticKind::Smash {
                body,
                zero_ascent,
                zero_descent,
            } => {
                let inner = self.compose_cached(&body.node, ctx).await;
                let b = Bounds::new(
                    inner.frame.bounds.width,
                    if *zero_ascent {
                        0
                    } else {
                        inner.frame.bounds.ascent
                    },
                    if *zero_descent {
                        0
                    } else {
                        inner.frame.bounds.descent
                    },
                );
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: b,
                        ink: ctx.ink,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from([ChildItem {
                            du: 0,
                            dv: 0,
                            rel_src_start: body.rel_src_start,
                            src_len: body.src_len,
                            content: IrElement::SubFrame(inner.frame),
                        }]),
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: b.width / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::Lap { align, body } => {
                let inner = self.compose_cached(&body.node, ctx).await;
                let du = match align {
                    ColPlacement::Start => 0,
                    ColPlacement::Mid => -(inner.frame.bounds.width / 2),
                    ColPlacement::End => -inner.frame.bounds.width,
                };
                let b = Bounds::new(0, inner.frame.bounds.ascent, inner.frame.bounds.descent);
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: b,
                        ink: ctx.ink,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from([ChildItem {
                            du,
                            dv: 0,
                            rel_src_start: body.rel_src_start,
                            src_len: body.src_len,
                            content: IrElement::SubFrame(inner.frame),
                        }]),
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: 0,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::Shift { du, dv, body } => {
                let inner = self.compose_cached(&body.node, ctx).await;
                let shift_u = self.resolve_dim(*du, ctx);
                let shift_v = self.resolve_dim(*dv, ctx);
                let w = inner.frame.bounds.width;
                let asc = em_add(inner.frame.bounds.ascent, shift_v).max(0);
                let desc = em_sub(inner.frame.bounds.descent, shift_v).max(0);
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: Bounds::new(w, asc, desc),
                        ink: ctx.ink,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from([ChildItem {
                            du: shift_u,
                            dv: shift_v,
                            rel_src_start: body.rel_src_start,
                            src_len: body.src_len,
                            content: IrElement::SubFrame(inner.frame),
                        }]),
                    }),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: w / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::VBox {
                body,
                anchor,
                width,
                is_text_par,
            } => {
                self.compose_vbox(body, *anchor, *width, *is_text_par, ctx)
                    .await
            }
            SemanticKind::Strike {
                dir_mask,
                body,
                tip,
                stroke_thickness,
                stroke_ink,
                surface,
                padding,
                class,
            } => {
                self.compose_strike(
                    node.src_len,
                    *dir_mask,
                    body,
                    tip.as_ref(),
                    *stroke_thickness,
                    *stroke_ink,
                    *surface,
                    *padding,
                    *class,
                    ctx,
                )
                .await
            }
            SemanticKind::ClassOverride { class, body } => {
                let inner = self.compose_cached(&body.node, ctx).await;
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: inner.frame.bounds,
                        ink: ctx.ink,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from([ChildItem {
                            du: 0,
                            dv: 0,
                            rel_src_start: body.rel_src_start,
                            src_len: body.src_len,
                            content: IrElement::SubFrame(inner.frame),
                        }]),
                    }),
                    first_class: *class,
                    last_class: *class,
                    italic_corr: inner.italic_corr,
                    accent_attach: inner.accent_attach,
                    is_one_char: inner.is_one_char,
                    slant_in_advance: inner.slant_in_advance,
                }
            }
            SemanticKind::MathChoice { choices } => {
                let idx = match ctx.style {
                    MathLevel::Disp => 0,
                    MathLevel::Inline => 1,
                    MathLevel::Script => 2,
                    MathLevel::SubScript => 3,
                };
                let chosen = &choices[idx];
                let inner = match &chosen.node.kind {
                    SemanticKind::Row { items, .. } => {
                        self.compose_row_sequence(
                            items,
                            FrameRole::GroupScope,
                            false,
                            false,
                            ctx,
                            false,
                        )
                        .await
                    }
                    _ => self.compose_cached(&chosen.node, ctx).await,
                };
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: inner.frame.bounds,
                        ink: ctx.ink,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from([ChildItem {
                            du: 0,
                            dv: 0,
                            rel_src_start: chosen.rel_src_start,
                            src_len: chosen.src_len,
                            content: IrElement::SubFrame(inner.frame),
                        }]),
                    }),
                    ..inner
                }
            }
            SemanticKind::CenterOver { base, over, class } => {
                let b_box = self.compose_cached(&base.node, ctx).await;
                let o_box = self.compose_cached(&over.node, ctx).await;
                let w = b_box.frame.bounds.width;
                let o_du = (w - o_box.frame.bounds.width) / 2;
                let asc = b_box.frame.bounds.ascent.max(o_box.frame.bounds.ascent);
                let desc = b_box.frame.bounds.descent.max(o_box.frame.bounds.descent);
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: Bounds::new(w, asc, desc),
                        ink: ctx.ink,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from([
                            ChildItem {
                                du: 0,
                                dv: 0,
                                rel_src_start: base.rel_src_start,
                                src_len: base.src_len,
                                content: IrElement::SubFrame(b_box.frame),
                            },
                            ChildItem {
                                du: o_du,
                                dv: 0,
                                rel_src_start: over.rel_src_start,
                                src_len: over.src_len,
                                content: IrElement::SubFrame(o_box.frame),
                            },
                        ]),
                    }),
                    first_class: *class,
                    last_class: *class,
                    italic_corr: 0,
                    accent_attach: w / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::Table(spec) => {
                if let Some(ch) = spec.open_delim {
                    self.record_char(ch);
                }
                if let Some(ch) = spec.close_delim {
                    self.record_char(ch);
                }
                self.compose_table(node.src_len, spec, ctx).await
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn compose_strike(
        &self,
        src_len: u32,
        dir_mask: u8,
        body: &SemanticItem,
        tip: Option<&SemanticItem>,
        stroke_thickness: Option<SemDim>,
        stroke_ink: PaintToken,
        surface: PaintToken,
        padding: Option<SemDim>,
        class: SemAtomClass,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let ctx = if stroke_ink.is_explicit() {
            TypesetCtx {
                ink: stroke_ink,
                ..ctx
            }
        } else {
            ctx
        };
        const PT_F: f32 = 0.1;
        let case_idx = |r: f32| (r.max(0.0).floor() as usize).min(4);

        // 1. `\cancelto{tip}{body}` (`padding.is_none() && tip.is_some()`, `layout.rs:2710-2803`)!
        if padding.is_none()
            && let Some(t_item) = tip
        {
            let (to_level, body_level) = match ctx.style {
                MathLevel::Disp => (MathLevel::Inline, MathLevel::Disp),
                MathLevel::Inline => (MathLevel::Script, MathLevel::Inline),
                MathLevel::Script => (MathLevel::SubScript, MathLevel::Script),
                MathLevel::SubScript => (MathLevel::SubScript, MathLevel::SubScript),
            };
            let body_ctx = TypesetCtx {
                style: body_level,
                cramped: false,
                ..ctx
            };
            let tip_ctx = TypesetCtx {
                style: to_level,
                cramped: false,
                ..ctx
            };
            let inner = self.compose_cached(&body.node, body_ctx).await;
            let tip_box = self.compose_cached(&t_item.node, tip_ctx).await;

            let line_w_f =
                stroke_thickness.map_or(0.4 * PT_F, |d| em_to_f32(self.resolve_dim(d, ctx).max(0)));
            let b_bounds = inner.frame.bounds;
            let (w, h, d) = (
                em_to_f32(b_bounds.width),
                em_to_f32(b_bounds.ascent),
                em_to_f32(b_bounds.descent),
            );
            let mut dimen = w.max(2.0 * PT_F);
            let mut th_box = (h + d).max(4.0 * PT_F);
            let (digits, extent, start) = if th_box < dimen {
                let n = case_idx(5.0 * th_box / dimen);
                dimen += [5.0, 5.0, 4.0, 3.0, 2.0][n] * PT_F;
                dimen = dimen.max(9.0 * PT_F) + PT_F;
                let digits = [
                    [5, 4, 4, 1],
                    [5, 4, 4, 1],
                    [5, 4, 2, 1],
                    [4, 4, 4, 3],
                    [3, 6, 1, 1],
                ];
                (digits[n], dimen, 3.0 * PT_F)
            } else {
                th_box += 3.0 * PT_F;
                let n = case_idx(5.0 * dimen / th_box);
                th_box += 3.0 * PT_F;
                let digits = [
                    [0, 8, 1, 4],
                    [0, 8, 1, 4],
                    [1, 8, 1, 2],
                    [2, 7, 3, 4],
                    [3, 6, 1, 1],
                ];
                (
                    digits[n],
                    [0.25, 0.25, 0.5, 0.75, 1.0][n] * th_box,
                    [0.8, 0.8, 1.2, 1.5, 2.0][n] * PT_F,
                )
            };
            let [dx, dy, sx, sy] = digits.map(|v| v as f32);
            let slope = sy / sx;
            let below = start * slope;
            let rise = extent * slope;
            let row_width = start + extent;

            let half = 0.5 * PT_F;
            let lbl_asc = em_to_f32(tip_box.frame.bounds.ascent);
            let lbl_desc = em_to_f32(tip_box.frame.bounds.descent);
            let lift = (lbl_desc - half).max(0.0) + dy * half;
            let sup_ascent = (lbl_asc + lift).max(0.0);
            let sup_descent = (lbl_desc - lift).max(0.0);

            let text_s = em_to_f32(ctx.user_scale);
            let c = self.font.constants();
            let axis_f = c.axis_height * text_s;
            let vc_ascent = (below + rise) / 2.0 + axis_f;
            let shift = (c.superscript_shift_up * text_s)
                .max(vc_ascent - c.superscript_baseline_drop_max * text_s)
                .max(sup_descent + c.superscript_bottom_min * text_s);
            let row_height = vc_ascent.max(shift + sup_ascent);
            let raise = (h - d) / 2.0 - axis_f;

            let tot_asc = em_from_f32(row_height + raise);
            let x0 = (w - row_width) / 2.0;
            let base_y = (h - d) / 2.0 - (below + rise) / 2.0 + below;
            let vec_cmds = crate::shapes::vector(
                (x0 + start, base_y),
                (x0 + row_width, base_y + rise),
                line_w_f,
                PT_F,
            );
            let label_u = em_from_f32(x0 + row_width - 1.2 * PT_F + dx * half);
            let label_v = em_from_f32(raise + shift + lift);

            let mut children = Vec::with_capacity(3);
            children.push(ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: body.rel_src_start,
                src_len: body.src_len,
                content: IrElement::SubFrame(inner.frame),
            });
            if let Some(contour_child) = path_cmds_to_contour_child(&vec_cmds, stroke_ink, src_len)
            {
                children.push(contour_child);
            }
            children.push(ChildItem {
                du: label_u,
                dv: label_v,
                rel_src_start: t_item.rel_src_start,
                src_len: t_item.src_len,
                content: IrElement::SubFrame(tip_box.frame),
            });

            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Boxed,
                    bounds: Bounds::new(b_bounds.width, tot_asc, b_bounds.descent),
                    ink: ctx.ink,
                    surface,
                    border: None,
                    edit_zone: false,
                    items: children.into(),
                }),
                first_class: class,
                last_class: class,
                italic_corr: 0,
                accent_attach: b_bounds.width / 2,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        // 2. `\cancel`, `\bcancel`, `\xcancel` (`padding.is_none()`, `layout.rs:2661-2702`)!
        if padding.is_none() {
            let inner = self.compose_cached(&body.node, ctx).await;
            let b_bounds = inner.frame.bounds;
            let line_w_f =
                stroke_thickness.map_or(0.4 * PT_F, |d| em_to_f32(self.resolve_dim(d, ctx).max(0)));
            let (w, h, d) = (
                em_to_f32(b_bounds.width),
                em_to_f32(b_bounds.ascent),
                em_to_f32(b_bounds.descent),
            );
            let mut dimen = w.max(2.0 * PT_F);
            let mut th_box = (h + d).max(6.0 * PT_F);
            let ((sx, sy), extent) = if th_box < dimen {
                dimen = dimen.max(8.0 * PT_F);
                let n = case_idx(5.0 * th_box / dimen);
                dimen += 2.0 * PT_F;
                (
                    [(6.0, 1.0), (4.0, 1.0), (2.0, 1.0), (4.0, 3.0), (1.0, 1.0)][n],
                    dimen,
                )
            } else {
                th_box = th_box.max(8.0 * PT_F) + 2.0 * PT_F;
                let n = case_idx(5.0 * dimen / th_box);
                (
                    [(1.0, 6.0), (1.0, 4.0), (1.0, 2.0), (3.0, 4.0), (1.0, 1.0)][n],
                    [0.16, 0.25, 0.5, 0.75, 1.0][n] * th_box,
                )
            };
            let rise = extent * sy / sx;
            let (cx, cy) = (w / 2.0, (h - d) / 2.0);
            let tot_asc = em_from_f32(cy + rise / 2.0);
            let (left, right) = (cx - extent / 2.0, cx + extent / 2.0);
            let (bottom, top) = (cy - rise / 2.0, cy + rise / 2.0);

            let mut children = Vec::with_capacity(3);
            children.push(ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: body.rel_src_start,
                src_len: body.src_len,
                content: IrElement::SubFrame(inner.frame),
            });
            if (dir_mask & 0x01) != 0 {
                let cmds = crate::shapes::line((left, bottom), (right, top), line_w_f);
                if let Some(contour_child) = path_cmds_to_contour_child(&cmds, stroke_ink, src_len)
                {
                    children.push(contour_child);
                }
            }
            if (dir_mask & 0x02) != 0 {
                let cmds = crate::shapes::line((left, top), (right, bottom), line_w_f);
                if let Some(contour_child) = path_cmds_to_contour_child(&cmds, stroke_ink, src_len)
                {
                    children.push(contour_child);
                }
            }

            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Boxed,
                    bounds: Bounds::new(b_bounds.width, tot_asc, b_bounds.descent),
                    ink: ctx.ink,
                    surface,
                    border: None,
                    edit_zone: false,
                    items: children.into(),
                }),
                first_class: class,
                last_class: class,
                italic_corr: 0,
                accent_attach: b_bounds.width / 2,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        // 3. `\enclose` strikes (`padding.is_some()`, `layout.rs:2821-2994`)!
        let inner = self.compose_cached(&body.node, ctx).await;
        let bw = inner.frame.bounds.width;
        let basc = inner.frame.bounds.ascent;
        let bdesc = inner.frame.bounds.descent;
        let th =
            stroke_thickness.map_or(em_ratio(ONE_PT, 2, 5), |d| self.resolve_dim(d, ctx).max(0));
        let raw_pad = self.resolve_dim(padding.unwrap(), ctx).max(0);
        let (pad_h, pad_v) = if (dir_mask & 0x03) != 0 {
            let full = em_add(raw_pad, th);
            (full, full)
        } else {
            (
                if (dir_mask & 0x04) != 0 { raw_pad } else { 0 },
                if (dir_mask & 0x08) != 0 { raw_pad } else { 0 },
            )
        };
        let stroke_w = em_add(bw, em_add(pad_h, pad_h));
        let stroke_asc = em_add(basc, pad_v);
        let stroke_desc = em_add(bdesc, pad_v);

        let mut children = Vec::with_capacity(4);
        children.push(ChildItem {
            du: pad_h,
            dv: 0,
            rel_src_start: body.rel_src_start,
            src_len: body.src_len,
            content: IrElement::SubFrame(inner.frame),
        });
        let diag_mask = dir_mask & 0x03;
        if diag_mask != 0 && stroke_w > 0 && th > 0 {
            let w_f = em_to_f32(stroke_w);
            let h_f = em_to_f32(stroke_asc);
            let d_f = em_to_f32(stroke_desc);
            let t_f = em_to_f32(th);
            let half_f = t_f / 2.0;
            if (diag_mask & 0x01) != 0 {
                let cmds =
                    crate::shapes::line((half_f, half_f - d_f), (w_f - half_f, h_f - half_f), t_f);
                if let Some(contour_child) = path_cmds_to_contour_child(&cmds, stroke_ink, src_len)
                {
                    children.push(contour_child);
                }
            }
            if (diag_mask & 0x02) != 0 {
                let cmds =
                    crate::shapes::line((half_f, h_f - half_f), (w_f - half_f, half_f - d_f), t_f);
                if let Some(contour_child) = path_cmds_to_contour_child(&cmds, stroke_ink, src_len)
                {
                    children.push(contour_child);
                }
            }
        }
        if (dir_mask & 0x04) != 0 && stroke_w > 0 && th > 0 {
            let cy = em_sub(stroke_asc, stroke_desc) / 2;
            children.push(ChildItem {
                du: 0,
                dv: em_sub(cy, th / 2),
                rel_src_start: 0,
                src_len,
                content: IrElement::RuleBar {
                    width: stroke_w,
                    thickness: th,
                    ink: stroke_ink,
                },
            });
        }
        if (dir_mask & 0x08) != 0 && em_add(stroke_asc, stroke_desc) > 0 && th > 0 {
            children.push(ChildItem {
                du: em_sub(stroke_w / 2, th / 2).max(0),
                dv: -stroke_desc,
                rel_src_start: 0,
                src_len,
                content: IrElement::RuleBar {
                    width: th,
                    thickness: em_add(stroke_asc, stroke_desc),
                    ink: stroke_ink,
                },
            });
        }

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Boxed,
                bounds: Bounds::new(stroke_w, stroke_asc, stroke_desc),
                ink: ctx.ink,
                surface,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            first_class: class,
            last_class: class,
            italic_corr: 0,
            accent_attach: stroke_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_enclose(
        &self,
        src_len: u32,
        enc: &crate::semantic::EncloseSpec,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        use crate::enclose_util::Notation;
        use std::f32::consts::{FRAC_PI_2, PI};

        let ctx = if enc.stroke_ink.is_explicit() {
            TypesetCtx {
                ink: enc.stroke_ink,
                ..ctx
            }
        } else {
            ctx
        };
        let is_radical = enc.notations.contains(&Notation::Radical);
        let child_ctx = if is_radical { ctx.cramped_ctx() } else { ctx };
        let child_box = self.compose_cached(&enc.body.node, child_ctx).await;

        let s = em_to_f32(ctx.total_scale(&self.consts));
        let p = enc
            .padding
            .map_or(0.2 * s, |d| em_to_f32(self.resolve_dim(d, ctx)).max(0.0));
        let t = enc
            .thickness
            .map_or(0.067 * s, |d| em_to_f32(self.resolve_dim(d, ctx)).max(0.0));
        let [ax, ay, adx] = enc.arrowhead.map(em_to_f32);

        let cb = child_box.frame.bounds;
        let (cw, ch, cd) = (
            em_to_f32(cb.width),
            em_to_f32(cb.ascent),
            em_to_f32(cb.descent),
        );

        let (plain_child, radical_box) = if is_radical {
            let rad = self
                .compose_radical_with_body(src_len, None, &enc.body, child_box, ctx)
                .await;
            (None, Some(rad))
        } else {
            (Some(child_box), None)
        };

        let arrow_head = p.max(t * (ax + adx + 1.0));
        let arrow_hd = |trbl: [f32; 4]| {
            let v = (t * ay - (ch + cd) / 2.0).max(0.0);
            [v, trbl[1], v, trbl[3]]
        };
        let arrow_w = |trbl: [f32; 4]| {
            let v = (t * ay - cw / 2.0).max(0.0);
            [trbl[0], v, trbl[2], v]
        };
        let diagonal = || {
            let r = t * (ax + adx.max(1.0));
            let hd = ch + cd;
            let len = hd.hypot(cw).max(f32::EPSILON);
            let x = p.max(r * cw / len);
            let y = p.max(r * hd / len);
            let a = (hd + 2.0 * y).atan2(cw + 2.0 * x);
            let (b, ar) = (ay.atan2(ax + adx), (ax + adx).hypot(ay));
            let dy = y + if b > a { t * ar * (b - a).sin() } else { 0.0 };
            let dx = x + if b > FRAC_PI_2 - a {
                t * ar * (b + a - FRAC_PI_2).sin()
            } else {
                0.0
            };
            [dy, dx, dy, dx]
        };
        let full = [t + p; 4];
        let mut trbl = [0.0f32; 4];
        for n in enc.notations.iter() {
            let ext = match n {
                Notation::Top => [t + p, 0.0, 0.0, 0.0],
                Notation::Right => [0.0, t + p, 0.0, 0.0],
                Notation::Bottom => [0.0, 0.0, t + p, 0.0],
                Notation::Left => [0.0, 0.0, 0.0, t + p],
                Notation::Actuarial => [t + p, t + p, 0.0, 0.0],
                Notation::Madruwb => [0.0, t + p, t + p, 0.0],
                Notation::UpDiagonalStrike
                | Notation::DownDiagonalStrike
                | Notation::Box
                | Notation::RoundedBox
                | Notation::Circle => full,
                Notation::HorizontalStrike => [0.0, p, 0.0, p],
                Notation::VerticalStrike => [p, 0.0, p, 0.0],
                Notation::PhasorAngle => {
                    let q = p / 2.0;
                    [2.0 * q, q, q + t, 3.0 * q + t]
                }
                Notation::LongDiv => [p + t, p, p, 2.0 * p + t / 2.0],
                Notation::Radical => {
                    let rb = radical_box.as_ref().expect("radical composed").frame.bounds;
                    [
                        em_to_f32(rb.ascent) - ch,
                        0.0,
                        em_to_f32(rb.descent) - cd,
                        em_to_f32(rb.width) - cw,
                    ]
                }
                Notation::UpArrow => arrow_w([arrow_head, 0.0, p, 0.0]),
                Notation::DownArrow => arrow_w([p, 0.0, arrow_head, 0.0]),
                Notation::RightArrow => arrow_hd([0.0, arrow_head, 0.0, p]),
                Notation::LeftArrow => arrow_hd([0.0, p, 0.0, arrow_head]),
                Notation::UpDownArrow => arrow_w([arrow_head, 0.0, arrow_head, 0.0]),
                Notation::LeftRightArrow => arrow_hd([0.0, arrow_head, 0.0, arrow_head]),
                Notation::UpDiagonalArrow
                | Notation::NorthEastArrow
                | Notation::SouthEastArrow
                | Notation::NorthWestArrow
                | Notation::SouthWestArrow
                | Notation::NorthEastSouthWestArrow
                | Notation::NorthWestSouthEastArrow => diagonal(),
            };
            for (a, b) in trbl.iter_mut().zip(ext) {
                *a = a.max(b);
            }
        }
        let [top, right, bottom, left] = trbl;
        let (w, h, d) = (left + cw + right, ch + top, cd + bottom);
        let w_em = em_from_f32(w);
        let h_em = em_from_f32(h);
        let d_em = em_from_f32(d);

        let mut children: Vec<ChildItem> = Vec::with_capacity(enc.notations.len() + 2);
        if let Some(rad) = radical_box {
            let rw = em_to_f32(rad.frame.bounds.width);
            children.push(ChildItem {
                du: em_from_f32(left - (rw - cw)),
                dv: 0,
                rel_src_start: enc.body.rel_src_start,
                src_len: enc.body.src_len,
                content: IrElement::SubFrame(rad.frame),
            });
        }
        if let Some(cbox) = plain_child {
            children.push(ChildItem {
                du: em_from_f32(left),
                dv: 0,
                rel_src_start: enc.body.rel_src_start,
                src_len: enc.body.src_len,
                content: IrElement::SubFrame(cbox.frame),
            });
        }

        let push_cmds = |children: &mut Vec<ChildItem>, cmds: &[PathCmd]| {
            if let Some(child) = path_cmds_to_contour_child(cmds, enc.stroke_ink, src_len) {
                children.push(child);
            }
        };
        let push_rule = |children: &mut Vec<ChildItem>, x0: f32, y0: f32, x1: f32, y1: f32| {
            let u0 = em_from_f32(x0.min(x1));
            let u1 = em_from_f32(x0.max(x1));
            let v0 = em_from_f32(y0.min(y1));
            let v1 = em_from_f32(y0.max(y1));
            let rw = em_sub(u1, u0);
            let rt = em_sub(v1, v0);
            if rw > 0 && rt > 0 {
                children.push(ChildItem {
                    du: u0,
                    dv: v0,
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::RuleBar {
                        width: rw,
                        thickness: rt,
                        ink: enc.stroke_ink,
                    },
                });
            }
        };
        let half = t / 2.0;
        let m = (h - d) / 2.0;
        let (cx, cy) = (w / 2.0 - (right - left) / 2.0, m + (bottom - top) / 2.0);
        let push_arrow = |children: &mut Vec<ChildItem>,
                          len: f32,
                          angle: f32,
                          double: bool,
                          shift: (f32, f32)| {
            let dw = (len - w) / 2.0;
            let (x, y, dx) = (t * ax, t * ay, t * adx);
            let tip = (w + dw, m);
            let mut points = vec![tip, (tip.0 - x - dx, m + y), (tip.0 - x, m + half)];
            if double {
                points.extend([
                    (x - dw, m + half),
                    (x - dw + dx, m + y),
                    (-dw, m),
                    (x + dx - dw, m - y),
                    (x - dw, m - half),
                ]);
            } else {
                points.extend([(-dw, m + half), (-dw, m - half)]);
            }
            points.extend([(tip.0 - x, m - half), (tip.0 - x - dx, m - y)]);
            let (sin, cos) = (-angle).sin_cos();
            let (ox, oy) = (w / 2.0, m);
            let rotated: Vec<_> = points
                .into_iter()
                .map(|(px, py)| {
                    let (rx, ry) = (px - ox, py - oy);
                    (
                        ox + rx * cos - ry * sin + shift.0,
                        oy + rx * sin + ry * cos + shift.1,
                    )
                })
                .collect();
            let cmds = crate::shapes::polygon(&rotated);
            push_cmds(children, &cmds);
        };
        let (da, dlen) = ((h + d).atan2(w), w.hypot(h + d));
        for n in enc.notations.iter() {
            match n {
                Notation::Top => push_rule(&mut children, 0.0, h - t, w, h),
                Notation::Right => push_rule(&mut children, w - t, -d, w, h),
                Notation::Bottom => push_rule(&mut children, 0.0, -d, w, t - d),
                Notation::Left => push_rule(&mut children, 0.0, -d, t, h),
                Notation::Actuarial => {
                    push_rule(&mut children, 0.0, h - t, w, h);
                    push_rule(&mut children, w - t, -d, w, h);
                }
                Notation::Madruwb => {
                    push_rule(&mut children, 0.0, -d, w, t - d);
                    push_rule(&mut children, w - t, -d, w, h);
                }
                Notation::Box => {
                    push_rule(&mut children, 0.0, h - t, w, h);
                    push_rule(&mut children, 0.0, -d, w, t - d);
                    push_rule(&mut children, 0.0, -d, t, h);
                    push_rule(&mut children, w - t, -d, w, h);
                }
                Notation::UpDiagonalStrike => {
                    let cmds = crate::shapes::line((half, half - d), (w - half, h - half), t);
                    push_cmds(&mut children, &cmds);
                }
                Notation::DownDiagonalStrike => {
                    let cmds = crate::shapes::line((half, h - half), (w - half, half - d), t);
                    push_cmds(&mut children, &cmds);
                }
                Notation::HorizontalStrike => {
                    push_rule(&mut children, 0.0, cy - half, w, cy + half)
                }
                Notation::VerticalStrike => push_rule(&mut children, cx - half, -d, cx + half, h),
                Notation::RoundedBox => {
                    let cmds = crate::shapes::rounded_rect_ring(
                        half,
                        half - d,
                        w - half,
                        h - half,
                        t + p,
                        t,
                    );
                    push_cmds(&mut children, &cmds);
                }
                Notation::Circle => {
                    let cmds = crate::shapes::ellipse_ring(
                        (w / 2.0, m),
                        (w - t) / 2.0,
                        (h + d - t) / 2.0,
                        t,
                    );
                    push_cmds(&mut children, &cmds);
                }
                Notation::PhasorAngle => {
                    let hd = h + d;
                    let cos = hd.atan2(1.75 * p).cos();
                    let points = [
                        (w, half - d),
                        (half + cos * half, half - d),
                        (cos * hd + half, hd - d - half),
                    ];
                    let cmds = crate::shapes::stroke(
                        &[vec![points[0], points[1]], vec![points[1], points[2]]],
                        t,
                        crate::shapes::Join::Miter,
                        true,
                    );
                    push_cmds(&mut children, &cmds);
                }
                Notation::LongDiv => {
                    let ry = (h + d) / 2.0 - half;
                    let given = ((h + d) / 2.0 - 4.0 * half).abs();
                    let rx = (p - half / 2.0).abs() * if given > 0.0 { ry / given } else { 0.0 };
                    let center = (half, (h - d) / 2.0);
                    const STEPS: usize = 24;
                    let arc: Vec<_> = (0..=STEPS)
                        .map(|k| {
                            let a = -FRAC_PI_2 + PI * k as f32 / STEPS as f32;
                            (center.0 + rx * a.cos(), center.1 + ry * a.sin())
                        })
                        .collect();
                    let top_pt = (w - half, h - half);
                    let end = *arc.last().expect("points");
                    let cmds = crate::shapes::stroke(
                        &[arc, vec![end, top_pt]],
                        t,
                        crate::shapes::Join::Round,
                        true,
                    );
                    push_cmds(&mut children, &cmds);
                }
                Notation::Radical => {}
                Notation::UpArrow => {
                    push_arrow(&mut children, h + d, -FRAC_PI_2, false, (cx - w / 2.0, 0.0))
                }
                Notation::DownArrow => {
                    push_arrow(&mut children, h + d, FRAC_PI_2, false, (cx - w / 2.0, 0.0))
                }
                Notation::RightArrow => push_arrow(&mut children, w, 0.0, false, (0.0, cy - m)),
                Notation::LeftArrow => push_arrow(&mut children, w, PI, false, (0.0, cy - m)),
                Notation::UpDownArrow => {
                    push_arrow(&mut children, h + d, FRAC_PI_2, true, (cx - w / 2.0, 0.0))
                }
                Notation::LeftRightArrow => push_arrow(&mut children, w, 0.0, true, (0.0, cy - m)),
                Notation::UpDiagonalArrow | Notation::NorthEastArrow => {
                    push_arrow(&mut children, dlen, -da, false, (0.0, 0.0))
                }
                Notation::SouthEastArrow => push_arrow(&mut children, dlen, da, false, (0.0, 0.0)),
                Notation::NorthWestArrow => {
                    push_arrow(&mut children, dlen, da - PI, false, (0.0, 0.0))
                }
                Notation::SouthWestArrow => {
                    push_arrow(&mut children, dlen, PI - da, false, (0.0, 0.0))
                }
                Notation::NorthEastSouthWestArrow => {
                    push_arrow(&mut children, dlen, -da, true, (0.0, 0.0))
                }
                Notation::NorthWestSouthEastArrow => {
                    push_arrow(&mut children, dlen, da, true, (0.0, 0.0))
                }
            }
        }

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Boxed,
                bounds: Bounds::new(w_em, h_em, d_em),
                ink: ctx.ink,
                surface: enc.surface,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            first_class: enc.class,
            last_class: enc.class,
            italic_corr: 0,
            accent_attach: w_em / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    // ========================================================================
    // Seam-Only Horizontal Sequence Assembly (`Bin <-> Ord` & TeX Rule 20, INV-6)
    // ========================================================================

    async fn compose_row_sequence(
        &self,
        items: &[SemanticItem],
        role: FrameRole,
        edit_zone: bool,
        treat_as_ord_box: bool,
        init_ctx: TypesetCtx,
        leading_virtual_ord: bool,
    ) -> ComposedBox {
        self.compose_row_sequence_ext(
            items,
            role,
            edit_zone,
            treat_as_ord_box,
            init_ctx,
            leading_virtual_ord,
            false,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn compose_row_sequence_ext(
        &self,
        items: &[SemanticItem],
        role: FrameRole,
        edit_zone: bool,
        treat_as_ord_box: bool,
        init_ctx: TypesetCtx,
        leading_virtual_ord: bool,
        trailing_virtual_ord: bool,
    ) -> ComposedBox {
        let mut active_ctx = init_ctx;
        let mut non_script_next = false;

        struct PlacedEntry {
            rel_src_start: u32,
            src_len: u32,
            cbox: ComposedBox,
            is_glue: bool,
            drop_in_script: bool,
            style_at_entry: MathLevel,
            scale_at_entry: EmUnit,
        }

        struct SeqFrame<'a> {
            slice: &'a [SemanticItem],
            idx: usize,
            base_rel_start: u32,
            restore_scale_ink: Option<(EmUnit, PaintToken)>,
        }

        let mut entries: Vec<PlacedEntry> = Vec::with_capacity(items.len());
        let mut saw_list_decl = false;
        let mut saw_ink_reset_to_inherit = false;
        let mut stack: Vec<SeqFrame<'_>> = vec![SeqFrame {
            slice: items,
            idx: 0,
            base_rel_start: 0,
            restore_scale_ink: None,
        }];

        while let Some(top) = stack.last_mut() {
            if top.idx >= top.slice.len() {
                if let Some(finished) = stack.pop()
                    && let Some((saved_scale, saved_ink)) = finished.restore_scale_ink
                {
                    // Per TeX §731 / `layout.rs:4558-4584`, font size & color restore at the end
                    // of a `\mathchoice` branch, whereas `\textstyle` / `\displaystyle` persist!
                    active_ctx.user_scale = saved_scale;
                    active_ctx.ink = saved_ink;
                }
                continue;
            }

            let item = &top.slice[top.idx];
            top.idx += 1;
            let item_rel_start = top.base_rel_start.saturating_add(item.rel_src_start);

            if let SemanticKind::StyleChange {
                style,
                cramped,
                scale_factor,
                ink,
                non_script,
            } = &item.node.kind
            {
                if style.is_some() || cramped.is_some() || scale_factor.is_some() {
                    saw_list_decl = true;
                }
                if let Some(s) = style {
                    active_ctx.style = *s;
                }
                if let Some(c) = cramped {
                    active_ctx.cramped = *c;
                }
                if let Some(sc) = scale_factor {
                    active_ctx.user_scale = *sc;
                }
                if let Some(p) = ink {
                    if *p == PaintToken::Inherit && init_ctx.ink != PaintToken::Inherit {
                        saw_ink_reset_to_inherit = true;
                    }
                    active_ctx.ink = *p;
                }
                non_script_next = *non_script;
                continue;
            }

            // TeX §731: splice the active `\mathchoice` branch directly into the surrounding
            // math list so its atoms participate in neighbour spacing & `Bin <-> Ord` rules!
            if let SemanticKind::MathChoice { choices } = &item.node.kind {
                let c_idx = match active_ctx.style {
                    MathLevel::Disp => 0,
                    MathLevel::Inline => 1,
                    MathLevel::Script => 2,
                    MathLevel::SubScript => 3,
                };
                let chosen = &choices[c_idx];
                let restore = Some((active_ctx.user_scale, active_ctx.ink));
                match &chosen.node.kind {
                    SemanticKind::Row {
                        items: branch_items,
                        ..
                    } => {
                        stack.push(SeqFrame {
                            slice: branch_items,
                            idx: 0,
                            base_rel_start: item_rel_start.saturating_add(chosen.rel_src_start),
                            restore_scale_ink: restore,
                        });
                    }
                    _ => {
                        stack.push(SeqFrame {
                            slice: std::slice::from_ref(chosen),
                            idx: 0,
                            base_rel_start: item_rel_start,
                            restore_scale_ink: restore,
                        });
                    }
                }
                continue;
            }

            if let SemanticKind::Row {
                items: sub_items,
                is_brace_scope: false,
                edit_zone: false,
            } = &item.node.kind
                && !is_inline_math_row(&item.node)
            {
                stack.push(SeqFrame {
                    slice: sub_items,
                    idx: 0,
                    base_rel_start: item_rel_start,
                    restore_scale_ink: None,
                });
                continue;
            }

            if matches!(
                item.node.kind,
                SemanticKind::Penalty(_) | SemanticKind::Discretionary(_)
            ) {
                non_script_next = false;
                continue;
            }

            let is_glue = matches!(
                item.node.kind,
                SemanticKind::Kern(_) | SemanticKind::WordSpace { .. } | SemanticKind::LineBreak
            );
            let drop_in_script = non_script_next
                && is_glue
                && matches!(active_ctx.style, MathLevel::Script | MathLevel::SubScript);
            non_script_next = false;

            let cbox = self.compose_cached(&item.node, active_ctx).await;
            entries.push(PlacedEntry {
                rel_src_start: item_rel_start,
                src_len: item.src_len,
                cbox,
                is_glue,
                drop_in_script,
                style_at_entry: active_ctx.style,
                scale_at_entry: active_ctx.total_scale(&self.consts),
            });
        }

        if entries.is_empty() {
            return ComposedBox {
                frame: Arc::new(Frame::blank(role, edit_zone)),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: 0,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        // Resolve TeX Appendix G Rule 5 & 6 (`Bin -> Ord` context conversion) across non-glue atoms!
        // Collect indices of non-glue atoms so explicit kerns don't break `Bin` adjacency checks.
        let atom_indices: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.is_glue)
            .map(|(i, _)| i)
            .collect();

        let mut eff_first: Vec<SemAtomClass> = entries.iter().map(|e| e.cbox.first_class).collect();
        let mut eff_last: Vec<SemAtomClass> = entries.iter().map(|e| e.cbox.last_class).collect();

        for (pos, &e_idx) in atom_indices.iter().enumerate() {
            if eff_first[e_idx] == SemAtomClass::Bin {
                let prev_cls = if pos == 0 {
                    leading_virtual_ord.then_some(SemAtomClass::Ord)
                } else {
                    Some(eff_last[atom_indices[pos - 1]])
                };
                let next_cls = if pos + 1 < atom_indices.len() {
                    Some(eff_first[atom_indices[pos + 1]])
                } else {
                    trailing_virtual_ord.then_some(SemAtomClass::Ord)
                };

                let preceded_by_non_operand = match prev_cls {
                    None => true,
                    Some(
                        SemAtomClass::Bin
                        | SemAtomClass::Op
                        | SemAtomClass::Rel
                        | SemAtomClass::Open
                        | SemAtomClass::Punct,
                    ) => true,
                    Some(SemAtomClass::Ord | SemAtomClass::Close | SemAtomClass::Inner) => false,
                };
                let followed_by_closer = matches!(
                    next_cls,
                    None | Some(SemAtomClass::Rel | SemAtomClass::Close | SemAtomClass::Punct)
                );

                if preceded_by_non_operand || followed_by_closer {
                    eff_first[e_idx] = SemAtomClass::Ord;
                    if entries[e_idx].cbox.last_class == SemAtomClass::Bin {
                        eff_last[e_idx] = SemAtomClass::Ord;
                    }
                }
            }
        }

        // Place child `SubFrame`s (or single leaf) along horizontal baseline `(u, 0)` using Rule 20!
        let mut children: Vec<ChildItem> = Vec::with_capacity(entries.len());
        let mut cur_u: EmUnit = 0;
        let mut max_asc: EmUnit = 0;
        let mut max_desc: EmUnit = 0;
        let mut prev_atom_class: Option<SemAtomClass> =
            leading_virtual_ord.then_some(SemAtomClass::Ord);

        for (idx, entry) in entries.iter().enumerate() {
            if entry.drop_in_script {
                continue;
            }
            if !entry.is_glue {
                if let Some(left_cls) = prev_atom_class {
                    let right_cls = eff_first[idx];
                    let space_mu = inter_atom_mu(left_cls, right_cls, entry.style_at_entry);
                    if space_mu > 0 {
                        let space_em = em_mul(em_ratio(ONE_EM, space_mu, 18), entry.scale_at_entry);
                        cur_u = em_add(cur_u, space_em);
                    }
                }
                prev_atom_class = Some(eff_last[idx]);
            }

            let fb = entry.cbox.frame.bounds;
            max_asc = max_asc.max(fb.ascent);
            max_desc = max_desc.max(fb.descent);

            // Preserve `Arc<Frame>` identity (`SubFrame(Arc::clone(&entry.cbox.frame))`) for O(1) sharing!
            if !entry.is_glue {
                let ef = &entry.cbox.frame;
                let can_splice = !ef.edit_zone
                    && ef.ink == PaintToken::Inherit
                    && ef.surface == PaintToken::Inherit
                    && ef.border.is_none()
                    && matches!(ef.role, FrameRole::Row | FrameRole::Scripts)
                    && !ef.items.is_empty()
                    && {
                        let links = self.frame_links.borrow();
                        links.entries.is_empty()
                            || !links.entries.contains_key(&(Arc::as_ptr(ef) as usize))
                    };
                if can_splice {
                    let single_item = ef.items.len() == 1;
                    for sub_it in ef.items.iter() {
                        children.push(ChildItem {
                            du: em_add(cur_u, sub_it.du),
                            dv: sub_it.dv,
                            rel_src_start: entry.rel_src_start.saturating_add(sub_it.rel_src_start),
                            src_len: if single_item {
                                entry.src_len
                            } else {
                                sub_it.src_len
                            },
                            content: sub_it.content.clone(),
                        });
                    }
                } else {
                    children.push(ChildItem {
                        du: cur_u,
                        dv: 0,
                        rel_src_start: entry.rel_src_start,
                        src_len: entry.src_len,
                        content: IrElement::SubFrame(Arc::clone(ef)),
                    });
                }
            }
            cur_u = em_add(cur_u, fb.width);
        }

        let total_w = cur_u;
        let first_cls = if treat_as_ord_box {
            SemAtomClass::Ord
        } else {
            atom_indices
                .first()
                .map_or(SemAtomClass::Ord, |&i| eff_first[i])
        };
        let last_cls = if treat_as_ord_box {
            SemAtomClass::Ord
        } else {
            atom_indices
                .last()
                .map_or(SemAtomClass::Ord, |&i| eff_last[i])
        };
        // TeX `tex.web §1186` / `node_factory.rs::ord_atom`: a `{...}` brace group containing a
        // single `Ord` atom (without size/style list items) acts as that atom, whereas `{=}` or `{\Huge T}` is a box.
        let single_ord = !saw_list_decl
            && entries.len() == 1
            && !entries[0].is_glue
            && (!treat_as_ord_box || entries[0].cbox.first_class == SemAtomClass::Ord);
        let single = single_ord && entries[0].cbox.is_one_char;
        let slant_adv = single_ord && entries[0].cbox.slant_in_advance;
        let ic = if single_ord {
            entries[0].cbox.italic_corr
        } else {
            0
        };
        let acc = if single_ord {
            entries[0].cbox.accent_attach
        } else {
            total_w / 2
        };

        ComposedBox {
            frame: Arc::new(Frame {
                role,
                bounds: Bounds::new(total_w, max_asc, max_desc),
                ink: if saw_ink_reset_to_inherit {
                    PaintToken::Inherit
                } else {
                    init_ctx.ink
                },
                surface: PaintToken::Inherit,
                border: None,
                edit_zone,
                items: children.into(),
            }),
            first_class: first_cls,
            last_class: last_cls,
            italic_corr: ic,
            accent_attach: acc,
            is_one_char: single,
            slant_in_advance: slant_adv,
        }
    }

    // ========================================================================
    // Operators, Scripts, Fractions, Radicals, Delimiters, Accents, Arrows
    // ========================================================================

    #[allow(clippy::too_many_arguments)]
    fn compose_large_op_sym(
        &self,
        src_len: u32,
        raw_ch: char,
        styled_ch: char,
        fc: FontChoice,
        bold_mode: bool,
        is_large_op: bool,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        self.record_char(raw_ch);
        self.record_char(styled_ch);
        let scale = ctx.total_scale(&self.consts);
        let axis = em_mul(self.consts.axis_height, scale);
        let base_styled = self.cached_glyph(styled_ch, 0);
        let (lookup_ch, base_lookup) = if base_styled.is_some() {
            (styled_ch, base_styled)
        } else {
            (raw_ch, self.cached_glyph(raw_ch, 0))
        };

        if ctx.style == MathLevel::Disp {
            let target_f = em_to_f32(self.consts.display_operator_min_height);
            let variants = self.font.vertical_variants(lookup_ch);
            let picked = if variants.is_empty() {
                base_lookup.map(|bm| pick_vertical_variant(self.font, lookup_ch, bm, target_f))
            } else {
                variants
                    .iter()
                    .find(|v| v.ascent + v.descent >= target_f)
                    .or_else(|| variants.last())
                    .copied()
            };
            if let Some(m) = picked {
                self.cache.borrow_mut().record_glyph_ink(m);
                let is_variant = base_lookup.is_some_and(|bm| bm.glyph_id != m.glyph_id);
                let slot = if is_variant {
                    FontSlot::Size2Regular
                } else if is_large_op {
                    FontSlot::Size1Regular
                } else {
                    select_font_slot(raw_ch, styled_ch, fc, bold_mode, false)
                };
                let ic = em_mul(em_from_f32(m.italic_correction), scale);
                let w = em_mul(em_from_f32(m.advance), scale);
                let asc = em_mul(em_from_f32(m.ascent.max(0.0)), scale);
                let desc = em_mul(em_from_f32(m.descent.max(0.0)), scale);
                let ink_start = em_mul(em_from_f32(m.ink_left), scale);
                let ink_end = em_mul(em_from_f32(m.ink_right), scale);
                let acc = em_mul(em_from_f32(m.accent_attachment()), scale);
                // TeX Rule 13: center large operator symbol vertically on `axis_height`!
                let dv = em_sub(axis, em_sub(asc, desc) / 2);
                let final_asc = em_add(asc, dv);
                let final_desc = em_sub(desc, dv);
                return ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::Row,
                        bounds: Bounds::new(w, final_asc, final_desc),
                        ink: ctx.ink,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from([ChildItem {
                            du: 0,
                            dv,
                            rel_src_start: 0,
                            src_len,
                            content: IrElement::CharAtom {
                                slot,
                                shape_id: m.glyph_id,
                                scale,
                                codepoint: u32::from(raw_ch),
                                ink_start,
                                ink_end,
                                ink: PaintToken::Inherit,
                                bounds: Bounds::new(w, asc, desc),
                            },
                        }]),
                    }),
                    first_class: SemAtomClass::Op,
                    last_class: SemAtomClass::Op,
                    italic_corr: ic,
                    accent_attach: acc,
                    is_one_char: false,
                    slant_in_advance: is_large_op,
                };
            }
        }

        let rc = self.resolve_char(raw_ch, styled_ch, fc, bold_mode, false, ctx.style, scale);
        let slot = if is_large_op && rc.shape_id != 0 {
            FontSlot::Size1Regular
        } else {
            rc.slot
        };
        let dv = em_sub(axis, em_sub(rc.bounds.ascent, rc.bounds.descent) / 2);
        let final_asc = em_add(rc.bounds.ascent, dv);
        let final_desc = em_sub(rc.bounds.descent, dv);
        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Row,
                bounds: Bounds::new(rc.bounds.width, final_asc, final_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: Arc::from([ChildItem {
                    du: 0,
                    dv,
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::CharAtom {
                        slot,
                        shape_id: rc.shape_id,
                        scale,
                        codepoint: rc.codepoint,
                        ink_start: rc.ink_start,
                        ink_end: rc.ink_end,
                        ink: PaintToken::Inherit,
                        bounds: rc.bounds,
                    },
                }]),
            }),
            first_class: SemAtomClass::Op,
            last_class: SemAtomClass::Op,
            italic_corr: rc.italic_corr,
            accent_attach: rc.accent_attach,
            is_one_char: false,
            slant_in_advance: is_large_op,
        }
    }

    async fn compose_op_atom(
        &self,
        src_len: u32,
        large_ch: Option<char>,
        small_ch: Option<char>,
        label: Option<&str>,
        body: Option<&SemanticItem>,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        if let Some(ch) = large_ch {
            return self.compose_large_op_sym(src_len, ch, ch, FontChoice::Roman, false, true, ctx);
        }

        if let Some(ch) = small_ch {
            let rc = self.resolve_char(ch, ch, FontChoice::Roman, false, false, ctx.style, scale);
            let axis = em_mul(self.consts.axis_height, scale);
            let dv = em_sub(axis, em_sub(rc.bounds.ascent, rc.bounds.descent) / 2);
            let final_asc = em_add(rc.bounds.ascent, dv);
            let final_desc = em_sub(rc.bounds.descent, dv);
            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::new(rc.bounds.width, final_asc, final_desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from([ChildItem {
                        du: 0,
                        dv,
                        rel_src_start: 0,
                        src_len,
                        content: IrElement::CharAtom {
                            slot: FontSlot::MainRegular,
                            shape_id: rc.shape_id,
                            scale,
                            codepoint: rc.codepoint,
                            ink_start: rc.ink_start,
                            ink_end: rc.ink_end,
                            ink: PaintToken::Inherit,
                            bounds: rc.bounds,
                        },
                    }]),
                }),
                first_class: SemAtomClass::Op,
                last_class: SemAtomClass::Op,
                italic_corr: rc.italic_corr,
                accent_attach: rc.accent_attach,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        if let Some(text) = label {
            let mut items = Vec::with_capacity(text.len());
            let mut cur_u = 0;
            let mut max_asc = 0;
            let mut max_desc = 0;
            for ch in text.chars() {
                if ch == '\u{2009}' {
                    cur_u = em_add(cur_u, em_mul(em_ratio(ONE_EM, 3, 18), scale));
                    continue;
                }
                if ch == ' ' {
                    self.record_char(' ');
                    let sp = self
                        .font
                        .glyph(' ')
                        .map_or(ONE_EM / 4, |m| em_from_f32(m.advance));
                    cur_u = em_add(cur_u, em_mul(sp, scale));
                    continue;
                }
                let rc =
                    self.resolve_char(ch, ch, FontChoice::Roman, false, false, ctx.style, scale);
                max_asc = max_asc.max(rc.bounds.ascent);
                max_desc = max_desc.max(rc.bounds.descent);
                items.push(ChildItem {
                    du: cur_u,
                    dv: 0,
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::CharAtom {
                        slot: FontSlot::MainRegular,
                        shape_id: rc.shape_id,
                        scale,
                        codepoint: rc.codepoint,
                        ink_start: rc.ink_start,
                        ink_end: rc.ink_end,
                        ink: PaintToken::Inherit,
                        bounds: rc.bounds,
                    },
                });
                cur_u = em_add(cur_u, rc.bounds.width);
            }
            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::new(cur_u, max_asc, max_desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: items.into(),
                }),
                first_class: SemAtomClass::Op,
                last_class: SemAtomClass::Op,
                italic_corr: 0,
                accent_attach: cur_u / 2,
                is_one_char: true,
                slant_in_advance: false,
            };
        }

        if let Some(b_item) = body {
            // TeX Rule 13 & §1186 (`layout.rs:3128-3145`): a single `Ord` character inside
            // `\mathop{...}` is unwrapped and treated as a large operator!
            if let Some(sym) = peel_single_math_sym(&b_item.node, ctx, false) {
                let sym_op = self.compose_large_op_sym(
                    sym.src_len,
                    sym.raw_ch,
                    sym.styled_ch,
                    sym.fc,
                    sym.bold_mode,
                    false,
                    sym.ctx,
                );
                return ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::GroupScope,
                        bounds: sym_op.frame.bounds,
                        ink: ctx.ink,
                        surface: PaintToken::Inherit,
                        border: None,
                        edit_zone: false,
                        items: Arc::from([ChildItem {
                            du: 0,
                            dv: 0,
                            rel_src_start: b_item.rel_src_start.saturating_add(sym.rel_offset),
                            src_len: sym.src_len,
                            content: IrElement::SubFrame(sym_op.frame),
                        }]),
                    }),
                    first_class: SemAtomClass::Op,
                    last_class: SemAtomClass::Op,
                    italic_corr: sym_op.italic_corr,
                    accent_attach: sym_op.accent_attach,
                    is_one_char: false,
                    slant_in_advance: false,
                };
            }

            let b_box = self.compose_cached(&b_item.node, ctx).await;
            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::GroupScope,
                    bounds: b_box.frame.bounds,
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from([ChildItem {
                        du: 0,
                        dv: 0,
                        rel_src_start: b_item.rel_src_start,
                        src_len: b_item.src_len,
                        content: IrElement::SubFrame(b_box.frame),
                    }]),
                }),
                first_class: SemAtomClass::Op,
                last_class: SemAtomClass::Op,
                italic_corr: b_box.italic_corr,
                accent_attach: b_box.accent_attach,
                is_one_char: false,
                slant_in_advance: b_box.slant_in_advance,
            };
        }

        ComposedBox {
            frame: Arc::new(Frame::blank(FrameRole::Row, false)),
            first_class: SemAtomClass::Op,
            last_class: SemAtomClass::Op,
            italic_corr: 0,
            accent_attach: 0,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn attach_side_script_boxes(
        &self,
        base_rel_start: u32,
        base_src_len: u32,
        base_box: ComposedBox,
        char_base: bool,
        large_op: bool,
        sup_box: Option<(&SemanticItem, ComposedBox)>,
        sub_box: Option<(&SemanticItem, ComposedBox)>,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        // TeX Rule 18a (`tex.web` §756): baseline drops use the script style's scale!
        let script_scale = ctx.sup_ctx().total_scale(&self.consts);
        let b_bounds = base_box.frame.bounds;
        let (min_up, min_down) = if char_base {
            (0, 0)
        } else {
            (
                em_sub(
                    b_bounds.ascent,
                    em_mul(self.consts.superscript_baseline_drop_max, script_scale),
                ),
                em_add(
                    b_bounds.descent,
                    em_mul(self.consts.subscript_baseline_drop_min, script_scale),
                ),
            )
        };

        let mut u_up = 0;
        if let Some((_, ref sp)) = sup_box {
            let std_up = if ctx.cramped {
                em_mul(self.consts.superscript_shift_up_cramped, scale)
            } else {
                em_mul(self.consts.superscript_shift_up, scale)
            };
            let bot_min = em_mul(self.consts.superscript_bottom_min, scale);
            u_up = std_up
                .max(min_up)
                .max(em_add(sp.frame.bounds.descent, bot_min));
        }

        let mut v_down = 0;
        if let Some((_, ref sb)) = sub_box {
            let std_down = em_mul(self.consts.subscript_shift_down, scale);
            let top_max = em_mul(self.consts.subscript_top_max, scale);
            v_down = std_down
                .max(min_down)
                .max(em_sub(sb.frame.bounds.ascent, top_max));
        }

        // TeX Rule 18e (`tex.web` §759, `layout.rs:1678-1687`): lower subscript to `min_gap`,
        // then raise both by `psi` (unclamped to `deficit`!) if superscript bottom is too low.
        if let (Some((_, sp)), Some((_, sb))) = (&sup_box, &sub_box) {
            let gap_min = em_mul(self.consts.sub_superscript_gap_min, scale);
            let cur_gap = em_sub(
                em_sub(u_up, sp.frame.bounds.descent),
                em_sub(sb.frame.bounds.ascent, v_down),
            );
            if cur_gap < gap_min {
                v_down = em_add(v_down, em_sub(gap_min, cur_gap));
                let bot_max = em_mul(self.consts.superscript_bottom_max_with_subscript, scale);
                let psi = em_sub(bot_max, em_sub(u_up, sp.frame.bounds.descent));
                if psi > 0 {
                    u_up = em_add(u_up, psi);
                    v_down = em_sub(v_down, psi);
                }
            }
        }

        let has_scripts = sup_box.is_some() || sub_box.is_some();
        let base_glyph = if has_scripts {
            self.extract_single_glyph(&base_box.frame)
        } else {
            None
        };
        let (base_ink_bot, base_ink_top) = if let Some(bg) = base_glyph {
            (bg.ink_bottom_v, bg.ink_top_v)
        } else {
            (0, 0)
        };

        // Ordinary slanted characters place superscripts at `width + italic_corr` and subscripts
        // at `width`; OpenType large operators (integrals) already include their slant in `width`,
        // so superscripts start at `width` and subscripts pull left by `italic_corr`!
        let (sup_base_u, sub_base_u) = if large_op {
            (b_bounds.width, em_sub(b_bounds.width, base_box.italic_corr))
        } else {
            (em_add(b_bounds.width, base_box.italic_corr), b_bounds.width)
        };

        let mut children = Vec::with_capacity(3);
        let bf = &base_box.frame;
        if !bf.items.is_empty() || bf.surface.is_explicit() || bf.border.is_some() {
            let can_inline_base = !bf.edit_zone
                && bf.ink == PaintToken::Inherit
                && bf.surface == PaintToken::Inherit
                && bf.border.is_none()
                && bf.items.len() == 1
                && !matches!(bf.items[0].content, IrElement::SubFrame(_))
                && {
                    let links = self.frame_links.borrow();
                    links.entries.is_empty()
                        || !links.entries.contains_key(&(Arc::as_ptr(bf) as usize))
                };
            if can_inline_base {
                let leaf = &bf.items[0];
                children.push(ChildItem {
                    du: leaf.du,
                    dv: leaf.dv,
                    rel_src_start: base_rel_start,
                    src_len: base_src_len,
                    content: leaf.content.clone(),
                });
            } else {
                children.push(ChildItem {
                    du: 0,
                    dv: 0,
                    rel_src_start: base_rel_start,
                    src_len: base_src_len,
                    content: IrElement::SubFrame(Arc::clone(bf)),
                });
            }
        }

        let mut right_edge = b_bounds.width;
        let mut final_asc = b_bounds.ascent;
        let mut final_desc = b_bounds.descent;

        if let Some((s_it, sp)) = sup_box {
            let cut = if base_glyph.is_some() {
                let sp_glyph = self.extract_single_glyph(&sp.frame);
                let sp_ink_bot = if let Some(sg) = sp_glyph {
                    sg.ink_bottom_v
                } else {
                    self.frame_ink_v_extent(&sp.frame).0
                };
                script_cut_in_kern(
                    self.font,
                    base_glyph,
                    sp_glyph,
                    Corner::TopRight,
                    [base_ink_top, em_add(u_up, sp_ink_bot)],
                    u_up,
                )
            } else {
                0
            };
            let sup_du = em_add(sup_base_u, cut);
            right_edge = right_edge.max(em_add(sup_du, sp.frame.bounds.width));
            final_asc = final_asc.max(em_add(u_up, sp.frame.bounds.ascent));
            children.push(ChildItem {
                du: sup_du,
                dv: u_up,
                rel_src_start: s_it.rel_src_start,
                src_len: s_it.src_len,
                content: IrElement::SubFrame(sp.frame),
            });
        }

        if let Some((s_it, sb)) = sub_box {
            let cut = if base_glyph.is_some() {
                let sb_glyph = self.extract_single_glyph(&sb.frame);
                let sb_ink_top = if let Some(sg) = sb_glyph {
                    sg.ink_top_v
                } else {
                    self.frame_ink_v_extent(&sb.frame).1
                };
                script_cut_in_kern(
                    self.font,
                    base_glyph,
                    sb_glyph,
                    Corner::BottomRight,
                    [em_sub(sb_ink_top, v_down), base_ink_bot],
                    -v_down,
                )
            } else {
                0
            };
            let sub_du = em_add(sub_base_u, cut);
            right_edge = right_edge.max(em_add(sub_du, sb.frame.bounds.width));
            final_desc = final_desc.max(em_add(v_down, sb.frame.bounds.descent));
            children.push(ChildItem {
                du: sub_du,
                dv: -v_down,
                rel_src_start: s_it.rel_src_start,
                src_len: s_it.src_len,
                content: IrElement::SubFrame(sb.frame),
            });
        }

        // TeX `\scriptspace` (`SpaceAfterScript`): unscaled dimension unconditionally added after scripts!
        let total_w = if has_scripts {
            em_add(right_edge, self.consts.space_after_script)
        } else {
            right_edge
        };

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Scripts,
                bounds: Bounds::new(total_w, final_asc, final_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            first_class: base_box.first_class,
            last_class: base_box.last_class,
            italic_corr: 0,
            accent_attach: b_bounds.width / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_scripts(
        &self,
        src_len: u32,
        base: &SemanticItem,
        sup: Option<&SemanticItem>,
        sub: Option<&SemanticItem>,
        is_prescript: bool,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        self.compose_scripts_mode(src_len, base, sup, sub, is_prescript, false, ctx)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn compose_scripts_mode(
        &self,
        _src_len: u32,
        base: &SemanticItem,
        sup: Option<&SemanticItem>,
        sub: Option<&SemanticItem>,
        is_prescript: bool,
        force_side: bool,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);

        // 1. `\limits` above/below placement (TeX Rule 13a)!
        if !is_prescript && !force_side && should_place_limits_over_under(&base.node, ctx.style) {
            let base_box = self.compose_cached(&base.node, ctx).await;
            let sup_box = match sup {
                Some(s) => Some((s, self.compose_cached(&s.node, ctx.sup_ctx()).await)),
                None => None,
            };
            let sub_box = match sub {
                Some(s) => Some((s, self.compose_cached(&s.node, ctx.sub_ctx()).await)),
                None => None,
            };
            let first_cls = base_box.first_class;
            let last_cls = base_box.last_class;
            return place_limits_over_under(
                &self.consts,
                scale,
                ctx.ink,
                FrameRole::Scripts,
                (base.rel_src_start, base.src_len),
                base_box,
                sup_box,
                sub_box,
                first_cls,
                last_cls,
            );
        }

        // 2. `\prescript{sup}{sub}{arg}` (`mathtools`, `layout.rs:2550-2587`):
        // both scripts set uncramped in `script_style`, right-aligned, plus unscaled `space_after_script`.
        if is_prescript {
            let pre_script_ctx = TypesetCtx {
                style: ctx.script_style(),
                cramped: false,
                ..ctx
            };
            let base_box = self.compose_cached(&base.node, ctx).await;
            let sup_box = match sup {
                Some(s) => Some((s, self.compose_cached(&s.node, pre_script_ctx).await)),
                None => None,
            };
            let sub_box = match sub {
                Some(s) => Some((s, self.compose_cached(&s.node, pre_script_ctx).await)),
                None => None,
            };
            let b_bounds = base_box.frame.bounds;
            let script_scale = ctx.sup_ctx().total_scale(&self.consts);
            let min_up = em_sub(
                b_bounds.ascent,
                em_mul(self.consts.superscript_baseline_drop_max, script_scale),
            );
            let min_down = em_add(
                b_bounds.descent,
                em_mul(self.consts.subscript_baseline_drop_min, script_scale),
            );
            let std_up = if ctx.cramped {
                em_mul(self.consts.superscript_shift_up_cramped, scale)
            } else {
                em_mul(self.consts.superscript_shift_up, scale)
            };
            let bot_min = em_mul(self.consts.superscript_bottom_min, scale);
            let sp_desc = sup_box.as_ref().map_or(0, |(_, s)| s.frame.bounds.descent);
            let sb_asc = sub_box.as_ref().map_or(0, |(_, s)| s.frame.bounds.ascent);
            let mut u_up = std_up.max(min_up).max(em_add(sp_desc, bot_min));
            let mut v_down = em_mul(self.consts.subscript_shift_down, scale)
                .max(min_down)
                .max(em_sub(sb_asc, em_mul(self.consts.subscript_top_max, scale)));

            // `mathtools` passes both `{sup}` and `{sub}` boxes (even when empty `{}`), so Rule 18e always checks!
            let gap_min = em_mul(self.consts.sub_superscript_gap_min, scale);
            let cur_gap = em_sub(em_sub(u_up, sp_desc), em_sub(sb_asc, v_down));
            if cur_gap < gap_min {
                v_down = em_add(v_down, em_sub(gap_min, cur_gap));
                let bot_max = em_mul(self.consts.superscript_bottom_max_with_subscript, scale);
                let psi = em_sub(bot_max, em_sub(u_up, sp_desc));
                if psi > 0 {
                    u_up = em_add(u_up, psi);
                    v_down = em_sub(v_down, psi);
                }
            }

            let sup_w = sup_box.as_ref().map_or(0, |(_, s)| s.frame.bounds.width);
            let sub_w = sub_box.as_ref().map_or(0, |(_, s)| s.frame.bounds.width);
            let max_pre_w = sup_w.max(sub_w);
            let pre_w = em_add(max_pre_w, self.consts.space_after_script);
            let mut asc = b_bounds.ascent;
            let mut desc = b_bounds.descent;
            let mut children = Vec::with_capacity(3);
            if let Some((s_it, sp)) = sup_box {
                asc = asc.max(em_add(u_up, sp.frame.bounds.ascent));
                children.push(ChildItem {
                    du: em_sub(max_pre_w, sup_w),
                    dv: u_up,
                    rel_src_start: s_it.rel_src_start,
                    src_len: s_it.src_len,
                    content: IrElement::SubFrame(sp.frame),
                });
            } else {
                asc = asc.max(u_up);
            }
            if let Some((s_it, sb)) = sub_box {
                desc = desc.max(em_add(v_down, sb.frame.bounds.descent));
                children.push(ChildItem {
                    du: em_sub(max_pre_w, sub_w),
                    dv: -v_down,
                    rel_src_start: s_it.rel_src_start,
                    src_len: s_it.src_len,
                    content: IrElement::SubFrame(sb.frame),
                });
            } else {
                desc = desc.max(v_down);
            }
            if !base_box.frame.items.is_empty()
                || base_box.frame.surface.is_explicit()
                || base_box.frame.border.is_some()
            {
                children.push(ChildItem {
                    du: pre_w,
                    dv: 0,
                    rel_src_start: base.rel_src_start,
                    src_len: base.src_len,
                    content: IrElement::SubFrame(base_box.frame),
                });
            }
            let tot_w = em_add(pre_w, b_bounds.width);
            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Scripts,
                    bounds: Bounds::new(tot_w, asc, desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: children.into(),
                }),
                first_class: base_box.first_class,
                last_class: base_box.last_class,
                italic_corr: 0,
                accent_attach: tot_w / 2,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        // 3. Accented single-character script stripping (`tex.web §742`, `layout.rs:1549-1573, 2131-2164`):
        // peel `SemanticKind::Accent`(s) off a single math `Sym`, attach scripts to the bare char
        // (without folding italic correction), then place the accent(s) over the bare char!
        if !force_side && let Some((accents, sym)) = peel_accented_single_sym(&base.node, ctx) {
            for &(acc_ch, _, _) in &accents {
                self.record_char(acc_ch);
            }
            let bare_box = self.compose_sym(
                sym.src_len,
                sym.raw_ch,
                sym.styled_ch,
                sym.fc,
                sym.bold_mode,
                false,
                SemAtomClass::Ord,
                sym.ctx,
                false,
            );
            let bare_w = bare_box.frame.bounds.width;
            let mut cur_acc_asc = bare_box.frame.bounds.ascent;
            let bare_attach = bare_box.accent_attach;
            let sup_box = match sup {
                Some(s) => Some((s, self.compose_cached(&s.node, ctx.sup_ctx()).await)),
                None => None,
            };
            let sub_box = match sub {
                Some(s) => Some((s, self.compose_cached(&s.node, ctx.sub_ctx()).await)),
                None => None,
            };
            let mut scripted = self.attach_side_script_boxes(
                base.rel_src_start.saturating_add(sym.rel_offset),
                sym.src_len,
                bare_box,
                true,
                false,
                sup_box,
                sub_box,
                ctx,
            );
            let mut items_vec = scripted.frame.items.to_vec();
            let mut final_asc = scripted.frame.bounds.ascent;
            for (acc_ch, wide, acc_ctx) in accents.into_iter().rev() {
                let acc_scale = acc_ctx.total_scale(&self.consts);
                let acc_ink = if acc_ctx.ink == ctx.ink {
                    PaintToken::Inherit
                } else {
                    acc_ctx.ink
                };
                let stretched =
                    build_accent_stretched(self.font, acc_ch, wide, bare_w, acc_scale, 0, acc_ink);
                let x_h = em_mul(self.consts.accent_base_height, acc_scale);
                let lift = em_sub(cur_acc_asc, x_h).max(0);
                let acc_du = em_sub(bare_attach, stretched.attach);
                cur_acc_asc = cur_acc_asc.max(em_add(lift, stretched.ink_top));
                final_asc = final_asc.max(cur_acc_asc);
                items_vec.push(ChildItem {
                    du: acc_du,
                    dv: lift,
                    rel_src_start: 0,
                    src_len: 0,
                    content: IrElement::SubFrame(Arc::new(stretched.frame)),
                });
            }
            scripted.frame = Arc::new(Frame {
                role: FrameRole::Scripts,
                bounds: Bounds::new(
                    scripted.frame.bounds.width,
                    final_asc,
                    scripted.frame.bounds.descent,
                ),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: items_vec.into(),
            });
            return scripted;
        }

        // 4. Standard TeX Rule 18 side scripts!
        // When `base` is a single math `Sym` (or `{Sym}` with `class == Ord`), compose it WITHOUT
        // folding `italic_corr` into `bounds.width` (Rule 18 vs Rule 17)!
        let (base_rel_start, base_src_len, base_box) =
            if let Some(sym) = peel_single_math_sym(&base.node, ctx, false) {
                (
                    base.rel_src_start.saturating_add(sym.rel_offset),
                    sym.src_len,
                    self.compose_sym(
                        sym.src_len,
                        sym.raw_ch,
                        sym.styled_ch,
                        sym.fc,
                        sym.bold_mode,
                        false,
                        sym.class,
                        sym.ctx,
                        false,
                    ),
                )
            } else {
                (
                    base.rel_src_start,
                    base.src_len,
                    self.compose_cached(&base.node, ctx).await,
                )
            };

        let sup_box = match sup {
            Some(s) => Some((s, self.compose_cached(&s.node, ctx.sup_ctx()).await)),
            None => None,
        };
        let sub_box = match sub {
            Some(s) => Some((s, self.compose_cached(&s.node, ctx.sub_ctx()).await)),
            None => None,
        };
        let char_base = base_box.is_one_char;
        let large_op = base_box.slant_in_advance;
        self.attach_side_script_boxes(
            base_rel_start,
            base_src_len,
            base_box,
            char_base,
            large_op,
            sup_box,
            sub_box,
            ctx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    async fn compose_sideset(
        &self,
        _src_len: u32,
        l_sup: Option<&SemanticItem>,
        l_sub: Option<&SemanticItem>,
        r_sup: Option<&SemanticItem>,
        r_sub: Option<&SemanticItem>,
        op: &SemanticItem,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        // `amsmath` `\sideset{_a^b}{_c^d}\sum` (`layout.rs:3074-3116`):
        // left scripts attach to a zero-width phantom of `op` (left-aligned at `x = 0`, `l_sub` cramped,
        // plus unscaled `space_after_script`), followed by `op` with right scripts (`large_op = true`).
        let op_box = self.compose_cached(&op.node, ctx).await;
        let pre_opt = if l_sup.is_some() || l_sub.is_some() {
            let l_sup_box = match l_sup {
                Some(s) => Some((s, self.compose_cached(&s.node, ctx.sup_ctx()).await)),
                None => None,
            };
            let l_sub_box = match l_sub {
                Some(s) => Some((s, self.compose_cached(&s.node, ctx.sub_ctx()).await)),
                None => None,
            };
            let phantom = ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::new(0, op_box.frame.bounds.ascent, op_box.frame.bounds.descent),
                    ink: PaintToken::Inherit,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from(&[][..]),
                }),
                first_class: SemAtomClass::Op,
                last_class: SemAtomClass::Op,
                italic_corr: 0,
                accent_attach: 0,
                is_one_char: false,
                slant_in_advance: true,
            };
            Some(
                self.attach_side_script_boxes(
                    0, 0, phantom, false, true, l_sup_box, l_sub_box, ctx,
                ),
            )
        } else {
            None
        };

        let post_box = if r_sup.is_some() || r_sub.is_some() {
            let r_sup_box = match r_sup {
                Some(s) => Some((s, self.compose_cached(&s.node, ctx.sup_ctx()).await)),
                None => None,
            };
            let r_sub_box = match r_sub {
                Some(s) => Some((s, self.compose_cached(&s.node, ctx.sub_ctx()).await)),
                None => None,
            };
            self.attach_side_script_boxes(
                op.rel_src_start,
                op.src_len,
                op_box,
                false,
                true,
                r_sup_box,
                r_sub_box,
                ctx,
            )
        } else {
            let op_bounds = op_box.frame.bounds;
            ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Scripts,
                    bounds: op_bounds,
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from([ChildItem {
                        du: 0,
                        dv: 0,
                        rel_src_start: op.rel_src_start,
                        src_len: op.src_len,
                        content: IrElement::SubFrame(op_box.frame),
                    }]),
                }),
                first_class: SemAtomClass::Op,
                last_class: SemAtomClass::Op,
                italic_corr: 0,
                accent_attach: op_bounds.width / 2,
                is_one_char: false,
                slant_in_advance: false,
            }
        };

        let Some(pre) = pre_opt else {
            return ComposedBox {
                first_class: SemAtomClass::Op,
                last_class: SemAtomClass::Op,
                italic_corr: 0,
                ..post_box
            };
        };

        let pre_w = pre.frame.bounds.width;
        let tot_w = em_add(pre_w, post_box.frame.bounds.width);
        let asc = pre.frame.bounds.ascent.max(post_box.frame.bounds.ascent);
        let desc = pre.frame.bounds.descent.max(post_box.frame.bounds.descent);
        let mut combined = Vec::with_capacity(pre.frame.items.len() + post_box.frame.items.len());
        combined.extend(pre.frame.items.iter().cloned());
        for pit in post_box.frame.items.iter() {
            combined.push(ChildItem {
                du: em_add(pre_w, pit.du),
                dv: pit.dv,
                rel_src_start: pit.rel_src_start,
                src_len: pit.src_len,
                content: pit.content.clone(),
            });
        }

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Scripts,
                bounds: Bounds::new(tot_w, asc, desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: combined.into(),
            }),
            first_class: SemAtomClass::Op,
            last_class: SemAtomClass::Op,
            italic_corr: 0,
            accent_attach: tot_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn compose_fraction(
        &self,
        src_len: u32,
        num: &SemanticItem,
        den: &SemanticItem,
        rule_thickness: Option<SemDim>,
        (forced_style, size_factor, frac_ink): (
            Option<MathLevel>,
            Option<EmUnit>,
            Option<PaintToken>,
        ),
        open_delim: Option<char>,
        close_delim: Option<char>,
        num_align: ColPlacement,
        den_align: ColPlacement,
        nice: bool,
        mut ctx: TypesetCtx,
    ) -> ComposedBox {
        if let Some(fs) = forced_style {
            ctx.style = fs;
            ctx.cramped = false;
        }
        let outer_ink = ctx.ink;

        if nice {
            self.record_char('/');
            let scale = ctx.total_scale(&self.consts);
            let part_ctx = TypesetCtx {
                style: ctx.script_style(),
                ..ctx
            };
            let n_box = self.compose_cached(&num.node, part_ctx).await;
            let d_box = self.compose_cached(&den.node, part_ctx).await;
            let slash =
                self.resolve_char('/', '/', FontChoice::Roman, false, false, ctx.style, scale);
            let slash_w = em_add(slash.bounds.width, slash.italic_corr);
            let slash_bounds = Bounds::new(slash_w, slash.bounds.ascent, slash.bounds.descent);
            let n_v = em_mul(
                em_from_f32(
                    if matches!(ctx.style, MathLevel::Disp | MathLevel::Inline) {
                        0.205
                    } else {
                        0.137
                    },
                ),
                ctx.user_scale,
            );
            let k_before = -em_mul(em_ratio(ONE_EM, 2, 18), scale);
            let k_after = -em_mul(em_ratio(ONE_EM, 1, 18), scale);
            let s_du = em_add(n_box.frame.bounds.width, k_before);
            let d_du = em_add(em_add(s_du, slash_w), k_after);
            let tot_w = em_add(d_du, d_box.frame.bounds.width);
            let asc = slash
                .bounds
                .ascent
                .max(em_add(n_v, n_box.frame.bounds.ascent).max(0));
            let desc = slash
                .bounds
                .descent
                .max(em_sub(n_box.frame.bounds.descent, n_v).max(0))
                .max(d_box.frame.bounds.descent);
            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Fraction,
                    bounds: Bounds::new(tot_w, asc, desc),
                    ink: outer_ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from([
                        ChildItem {
                            du: 0,
                            dv: n_v,
                            rel_src_start: num.rel_src_start,
                            src_len: num.src_len,
                            content: IrElement::SubFrame(n_box.frame),
                        },
                        ChildItem {
                            du: s_du,
                            dv: 0,
                            rel_src_start: 0,
                            src_len,
                            content: IrElement::CharAtom {
                                slot: slash.slot,
                                shape_id: slash.shape_id,
                                scale,
                                codepoint: slash.codepoint,
                                ink_start: slash.ink_start,
                                ink_end: slash.ink_end,
                                ink: PaintToken::Inherit,
                                bounds: slash_bounds,
                            },
                        },
                        ChildItem {
                            du: d_du,
                            dv: 0,
                            rel_src_start: den.rel_src_start,
                            src_len: den.src_len,
                            content: IrElement::SubFrame(d_box.frame),
                        },
                    ]),
                }),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: tot_w / 2,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        // Compose `num` starting in outer `ctx` size/ink so inline size/color switches take effect at their exact position,
        // then hoist any trailing `size_factor` / `frac_ink` onto the fraction bar, `den`, and closing delimiter!
        let n_box = self.compose_cached(&num.node, ctx.num_ctx()).await;
        if let Some(sf) = size_factor {
            ctx.user_scale = sf;
        }
        if let Some(fi) = frac_ink {
            ctx.ink = fi;
        }
        let scale = ctx.total_scale(&self.consts);
        let d_box = self.compose_cached(&den.node, ctx.den_ctx()).await;
        let is_disp = ctx.style == MathLevel::Disp;
        let hoisted_ink = if frac_ink.is_some() {
            ctx.ink
        } else {
            PaintToken::Inherit
        };

        let explicit_zero_rule = rule_thickness.is_some_and(|d| d.value == 0);
        let th = match rule_thickness {
            Some(explicit) => self.resolve_dim(explicit, ctx).max(0),
            None => em_mul(self.consts.fraction_rule_thickness, scale),
        };
        let axis = em_mul(self.consts.axis_height, scale);

        let (num_v, den_v) = if explicit_zero_rule || th == 0 {
            // Atop / Binomial stack (TeX Rule 15c):
            let mut u = em_mul(
                if is_disp {
                    self.consts.stack_top_display_style_shift_up
                } else {
                    self.consts.stack_top_shift_up
                },
                scale,
            );
            let mut v = em_mul(
                if is_disp {
                    self.consts.stack_bottom_display_style_shift_down
                } else {
                    self.consts.stack_bottom_shift_down
                },
                scale,
            );
            let gap_min = em_mul(
                if is_disp {
                    self.consts.stack_display_style_gap_min
                } else {
                    self.consts.stack_gap_min
                },
                scale,
            );
            let cur_gap = em_sub(
                em_sub(u, n_box.frame.bounds.descent),
                em_sub(d_box.frame.bounds.ascent, v),
            );
            if cur_gap < gap_min {
                let half = (gap_min - cur_gap + 1) / 2;
                u = em_add(u, half);
                v = em_add(v, gap_min - cur_gap - half);
            }
            (u, -v)
        } else {
            // Standard ruled fraction (TeX Rule 15d):
            let mut u = em_mul(
                if is_disp {
                    self.consts.fraction_numerator_display_style_shift_up
                } else {
                    self.consts.fraction_numerator_shift_up
                },
                scale,
            );
            let mut v = em_mul(
                if is_disp {
                    self.consts.fraction_denominator_display_style_shift_down
                } else {
                    self.consts.fraction_denominator_shift_down
                },
                scale,
            );
            let (n_gap_min, d_gap_min) = if rule_thickness.is_some() {
                // Rule 15d with custom rule thickness `th`: `3 * th` in display style, `th` otherwise!
                if is_disp {
                    (em_ratio(th, 3, 1), em_ratio(th, 3, 1))
                } else {
                    (th, th)
                }
            } else {
                (
                    em_mul(
                        if is_disp {
                            self.consts.fraction_num_display_style_gap_min
                        } else {
                            self.consts.fraction_num_gap_min
                        },
                        scale,
                    ),
                    em_mul(
                        if is_disp {
                            self.consts.fraction_denom_display_style_gap_min
                        } else {
                            self.consts.fraction_denom_gap_min
                        },
                        scale,
                    ),
                )
            };
            let half_th = th / 2;
            let req_u = em_add(
                em_add(axis, half_th),
                em_add(n_gap_min, n_box.frame.bounds.descent),
            );
            if u < req_u {
                u = req_u;
            }
            let req_v = em_sub(
                em_add(d_gap_min, d_box.frame.bounds.ascent),
                em_sub(axis, half_th),
            );
            if v < req_v {
                v = req_v;
            }
            (u, -v)
        };

        let inner_w = n_box.frame.bounds.width.max(d_box.frame.bounds.width);
        let null_delim_space = em_from_f32(0.12); // TeX `\nulldelimiterspace` (1.2pt = 0.12em)
        let delimited = open_delim.is_some() || close_delim.is_some();

        let mut children: Vec<ChildItem> = Vec::with_capacity(5);
        let mut cur_u: EmUnit = 0;

        let frac_asc = em_add(num_v, n_box.frame.bounds.ascent);
        let frac_desc = em_sub(d_box.frame.bounds.descent, den_v);

        // Optional binomial / `\genfrac` delimiters (TeX Rule 15e: strictly fixed `\delim1` / `\delim2`
        // `2.39em` in display, `1.01em` otherwise — never stretched to `frac_asc + frac_desc`!).
        let delim_target = em_mul(
            if is_disp {
                em_from_f32(2.39)
            } else {
                em_from_f32(1.01)
            },
            scale,
        );

        let mut final_asc = frac_asc;
        let mut final_desc = frac_desc;

        if delimited {
            let od = build_vertical_delimiter(
                self.font,
                &self.consts,
                open_delim,
                delim_target,
                scale,
                PaintToken::Inherit,
            );
            final_asc = final_asc.max(od.bounds.ascent);
            final_desc = final_desc.max(od.bounds.descent);
            let ow = od.bounds.width;
            if !od.items.is_empty() {
                children.push(ChildItem {
                    du: cur_u,
                    dv: 0,
                    rel_src_start: 0,
                    src_len: 0,
                    content: IrElement::SubFrame(Arc::new(od)),
                });
            }
            cur_u = em_add(cur_u, ow);
        } else {
            cur_u = em_add(cur_u, null_delim_space);
        }

        let bar_u = cur_u;
        if !explicit_zero_rule && th > 0 {
            children.push(ChildItem {
                du: bar_u,
                dv: em_sub(axis, th / 2),
                rel_src_start: 0,
                src_len,
                content: IrElement::RuleBar {
                    width: inner_w,
                    thickness: th,
                    ink: hoisted_ink,
                },
            });
        }

        let num_du = em_add(
            bar_u,
            align_offset(num_align, em_sub(inner_w, n_box.frame.bounds.width)),
        );
        children.push(ChildItem {
            du: num_du,
            dv: num_v,
            rel_src_start: num.rel_src_start,
            src_len: num.src_len,
            content: IrElement::SubFrame(n_box.frame),
        });

        let den_du = em_add(
            bar_u,
            align_offset(den_align, em_sub(inner_w, d_box.frame.bounds.width)),
        );
        children.push(ChildItem {
            du: den_du,
            dv: den_v,
            rel_src_start: den.rel_src_start,
            src_len: den.src_len,
            content: IrElement::SubFrame(d_box.frame),
        });

        cur_u = em_add(cur_u, inner_w);
        if delimited {
            let cd = build_vertical_delimiter(
                self.font,
                &self.consts,
                close_delim,
                delim_target,
                scale,
                hoisted_ink,
            );
            final_asc = final_asc.max(cd.bounds.ascent);
            final_desc = final_desc.max(cd.bounds.descent);
            let cw = cd.bounds.width;
            if !cd.items.is_empty() {
                children.push(ChildItem {
                    du: cur_u,
                    dv: 0,
                    rel_src_start: 0,
                    src_len: 0,
                    content: IrElement::SubFrame(Arc::new(cd)),
                });
            }
            cur_u = em_add(cur_u, cw);
        } else {
            cur_u = em_add(cur_u, null_delim_space);
        }

        // Plain `\frac` and `\genfrac` are ALWAYS `Ord` in TeX (`Node::Frac` & `Node::GenFrac`)!
        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Fraction,
                bounds: Bounds::new(cur_u, final_asc, final_desc),
                ink: outer_ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            first_class: SemAtomClass::Ord,
            last_class: SemAtomClass::Ord,
            italic_corr: 0,
            accent_attach: cur_u / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_radical(
        &self,
        src_len: u32,
        deg: Option<&SemanticItem>,
        body: &SemanticItem,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let rad_box = self.compose_cached(&body.node, ctx.cramped_ctx()).await;
        self.compose_radical_with_body(src_len, deg, body, rad_box, ctx)
            .await
    }

    async fn compose_radical_with_body(
        &self,
        src_len: u32,
        deg: Option<&SemanticItem>,
        body: &SemanticItem,
        rad_box: ComposedBox,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let th = em_mul(self.consts.radical_rule_thickness, scale);
        let v_gap = em_mul(
            if ctx.style == MathLevel::Disp {
                self.consts.radical_display_style_vertical_gap
            } else {
                self.consts.radical_vertical_gap
            },
            scale,
        );
        let extra_asc = em_mul(self.consts.radical_extra_ascender, scale);

        let target_surd_h = em_add(
            em_add(rad_box.frame.bounds.ascent, rad_box.frame.bounds.descent),
            em_add(v_gap, th),
        );
        let surd_frame = build_vertical_stretch(
            self.font,
            '\u{221A}',
            target_surd_h,
            scale,
            FrameRole::Radical,
            PaintToken::Inherit,
        );

        // Align top of surd (`surd_dv + surd_frame.bounds.ascent`) with top of vinculum rule!
        let surd_total = em_add(surd_frame.bounds.ascent, surd_frame.bounds.descent);
        let slack = em_sub(surd_total, target_surd_h).max(0);
        let eff_gap = em_add(v_gap, slack / 2);
        let bar_bottom_v = em_add(rad_box.frame.bounds.ascent, eff_gap);
        let bar_top_v = em_add(bar_bottom_v, th);
        let surd_dv = em_sub(bar_top_v, surd_frame.bounds.ascent);

        let mut children: Vec<ChildItem> = Vec::with_capacity(4);
        let mut surd_du: EmUnit = 0;
        let unrooted_asc = em_add(bar_top_v, extra_asc);
        let final_desc = rad_box
            .frame
            .bounds
            .descent
            .max(em_sub(surd_frame.bounds.descent, surd_dv));
        let mut final_asc = unrooted_asc;

        if let Some(d_it) = deg {
            let deg_ctx = TypesetCtx {
                style: MathLevel::SubScript,
                cramped: false,
                ..ctx
            };
            let deg_box = self.compose_cached(&d_it.node, deg_ctx).await;
            let k_before = em_mul(self.consts.radical_kern_before_degree, scale);
            let k_after = em_mul(self.consts.radical_kern_after_degree, scale);
            let deg_du = k_before;
            surd_du = em_add(em_add(k_before, deg_box.frame.bounds.width), k_after).max(0);
            let deg_dv = em_mul(
                self.consts.radical_degree_bottom_raise,
                em_sub(unrooted_asc, final_desc),
            );
            final_asc = final_asc.max(em_add(deg_dv, deg_box.frame.bounds.ascent));
            children.push(ChildItem {
                du: deg_du,
                dv: deg_dv,
                rel_src_start: d_it.rel_src_start,
                src_len: d_it.src_len,
                content: IrElement::SubFrame(deg_box.frame),
            });
        }

        let body_du = em_add(surd_du, surd_frame.bounds.width);
        let body_w = rad_box.frame.bounds.width;
        let tot_w = em_add(body_du, body_w);

        children.push(ChildItem {
            du: surd_du,
            dv: surd_dv,
            rel_src_start: 0,
            src_len: 0,
            content: IrElement::SubFrame(Arc::new(surd_frame)),
        });
        if body_w > 0 && th > 0 {
            children.push(ChildItem {
                du: body_du,
                dv: bar_bottom_v,
                rel_src_start: 0,
                src_len,
                content: IrElement::RuleBar {
                    width: body_w,
                    thickness: th,
                    ink: PaintToken::Inherit,
                },
            });
        }
        children.push(ChildItem {
            du: body_du,
            dv: 0,
            rel_src_start: body.rel_src_start,
            src_len: body.src_len,
            content: IrElement::SubFrame(rad_box.frame),
        });

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Radical,
                bounds: Bounds::new(tot_w, final_asc, final_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            first_class: SemAtomClass::Ord,
            last_class: SemAtomClass::Ord,
            italic_corr: 0,
            accent_attach: tot_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_delim_group(
        &self,
        (open_delim, open_span): (Option<char>, (u32, u32)),
        segments: &[SemanticItem],
        middles: &[(Option<char>, u32, u32)],
        (close_delim, close_span): (Option<char>, (u32, u32)),
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let axis = em_mul(self.consts.axis_height, scale);

        let mut seg_boxes = Vec::with_capacity(segments.len());
        let mut middle_ctxs = Vec::with_capacity(middles.len());
        let mut max_seg_asc: EmUnit = 0;
        let mut max_seg_desc: EmUnit = 0;
        let mut cur_ctx = ctx;

        for (i, seg) in segments.iter().enumerate() {
            if i > 0 {
                middle_ctxs.push(cur_ctx);
            }
            let sb = self.compose_cached(&seg.node, cur_ctx).await;
            cur_ctx = advance_segment_ctx(&seg.node, cur_ctx);
            max_seg_asc = max_seg_asc.max(sb.frame.bounds.ascent);
            max_seg_desc = max_seg_desc.max(sb.frame.bounds.descent);
            seg_boxes.push(sb);
        }

        // TeX Rule 19: `delta = max(ascent - axis, descent + axis)`,
        // `target = max(2*delta*901/1000, 2*delta - 5pt)` (`5pt = 0.5em`).
        let delta = em_sub(max_seg_asc, axis)
            .max(em_add(max_seg_desc, axis))
            .max(0);
        let two_delta = em_add(delta, delta);
        let delim_h = em_ratio(two_delta, 901, 1000).max(em_sub(two_delta, em_from_f32(0.5)));

        let open_f = rebind_frame_span(
            build_vertical_delimiter(
                self.font,
                &self.consts,
                open_delim,
                delim_h,
                scale,
                PaintToken::Inherit,
            ),
            open_span.1,
        );
        let close_scale = cur_ctx.total_scale(&self.consts);
        let close_ink = if cur_ctx.ink == ctx.ink {
            PaintToken::Inherit
        } else {
            cur_ctx.ink
        };
        let close_f = rebind_frame_span(
            build_vertical_delimiter(
                self.font,
                &self.consts,
                close_delim,
                delim_h,
                close_scale,
                close_ink,
            ),
            close_span.1,
        );

        let mut children: Vec<ChildItem> = Vec::with_capacity(segments.len() + middles.len() + 2);
        let mut cur_u = 0;
        let mut final_asc = open_f.bounds.ascent.max(close_f.bounds.ascent);
        let mut final_desc = open_f.bounds.descent.max(close_f.bounds.descent);

        let ow = open_f.bounds.width;
        children.push(ChildItem {
            du: cur_u,
            dv: 0,
            rel_src_start: open_span.0,
            src_len: open_span.1,
            content: IrElement::SubFrame(Arc::new(open_f)),
        });
        cur_u = em_add(cur_u, ow);

        for (i, sb) in seg_boxes.into_iter().enumerate() {
            if i > 0
                && let Some(&(mid_ch, m_start, m_len)) = middles.get(i - 1)
            {
                let at_ctx = middle_ctxs.get(i - 1).copied().unwrap_or(ctx);
                let mid_scale = at_ctx.total_scale(&self.consts);
                let mid_ink = if at_ctx.ink == ctx.ink {
                    PaintToken::Inherit
                } else {
                    at_ctx.ink
                };
                let mf = rebind_frame_span(
                    build_vertical_delimiter(
                        self.font,
                        &self.consts,
                        mid_ch,
                        delim_h,
                        mid_scale,
                        mid_ink,
                    ),
                    m_len,
                );
                final_asc = final_asc.max(mf.bounds.ascent);
                final_desc = final_desc.max(mf.bounds.descent);
                let mw = mf.bounds.width;
                children.push(ChildItem {
                    du: cur_u,
                    dv: 0,
                    rel_src_start: m_start,
                    src_len: m_len,
                    content: IrElement::SubFrame(Arc::new(mf)),
                });
                cur_u = em_add(cur_u, mw);
            }

            final_asc = final_asc.max(sb.frame.bounds.ascent);
            final_desc = final_desc.max(sb.frame.bounds.descent);
            let sw = sb.frame.bounds.width;
            children.push(ChildItem {
                du: cur_u,
                dv: 0,
                rel_src_start: segments[i].rel_src_start,
                src_len: segments[i].src_len,
                content: IrElement::SubFrame(sb.frame),
            });
            cur_u = em_add(cur_u, sw);
        }

        let cw = close_f.bounds.width;
        children.push(ChildItem {
            du: cur_u,
            dv: 0,
            rel_src_start: close_span.0,
            src_len: close_span.1,
            content: IrElement::SubFrame(Arc::new(close_f)),
        });
        cur_u = em_add(cur_u, cw);

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Delimited,
                bounds: Bounds::new(cur_u, final_asc, final_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            first_class: SemAtomClass::Inner,
            last_class: SemAtomClass::Inner,
            italic_corr: 0,
            accent_attach: cur_u / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_accent(
        &self,
        _src_len: u32,
        accent_ch: char,
        wide: bool,
        body: &SemanticItem,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let b_box = self.compose_cached(&body.node, ctx.cramped_ctx()).await;
        let b_bounds = b_box.frame.bounds;
        let x_h = em_mul(self.consts.accent_base_height, scale);

        let stretched = build_accent_stretched(
            self.font,
            accent_ch,
            wide,
            b_bounds.width,
            scale,
            0,
            PaintToken::Inherit,
        );

        // TeX Rule 12 (`layout.rs:2122-2124`): raise accent by `max(0, body.ascent - accent_base_height)`,
        // align `stretched.attach` on `b_box.accent_attach`, and set `ascent = max(base.ascent, lift + accent.ink_top)`.
        let lift = em_sub(b_bounds.ascent, x_h).max(0);
        let acc_du = em_sub(b_box.accent_attach, stretched.attach);
        let final_asc = b_bounds.ascent.max(em_add(lift, stretched.ink_top));

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Accent,
                bounds: Bounds::new(b_bounds.width, final_asc, b_bounds.descent),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: Arc::from([
                    ChildItem {
                        du: 0,
                        dv: 0,
                        rel_src_start: body.rel_src_start,
                        src_len: body.src_len,
                        content: IrElement::SubFrame(b_box.frame),
                    },
                    ChildItem {
                        du: acc_du,
                        dv: lift,
                        rel_src_start: 0,
                        src_len: 0,
                        content: IrElement::SubFrame(Arc::new(stretched.frame)),
                    },
                ]),
            }),
            first_class: SemAtomClass::Ord,
            last_class: SemAtomClass::Ord,
            italic_corr: b_box.italic_corr,
            accent_attach: b_box.accent_attach,
            is_one_char: b_box.is_one_char,
            slant_in_advance: b_box.slant_in_advance,
        }
    }

    async fn compose_bar_line(
        &self,
        src_len: u32,
        over: bool,
        body: &SemanticItem,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let inner_ctx = if over { ctx.cramped_ctx() } else { ctx };
        let b_box = self.compose_cached(&body.node, inner_ctx).await;
        let b_bounds = b_box.frame.bounds;

        let (bar_dv, th, final_asc, final_desc) = if over {
            // TeX Rule 9 (`\overline`)
            let gap = em_mul(self.consts.overbar_vertical_gap, scale);
            let th = em_mul(self.consts.overbar_rule_thickness, scale);
            let extra = em_mul(self.consts.overbar_extra_ascender, scale);
            let dv = em_add(b_bounds.ascent, gap);
            (dv, th, em_add(em_add(dv, th), extra), b_bounds.descent)
        } else {
            // TeX Rule 10 (`\underline`)
            let gap = em_mul(self.consts.underbar_vertical_gap, scale);
            let th = em_mul(self.consts.underbar_rule_thickness, scale);
            let extra = em_mul(self.consts.underbar_extra_descender, scale);
            let dv = -em_add(em_add(b_bounds.descent, gap), th);
            (
                dv,
                th,
                b_bounds.ascent,
                em_add(em_add(em_add(b_bounds.descent, gap), th), extra),
            )
        };

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Accent,
                bounds: Bounds::new(b_bounds.width, final_asc, final_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: Arc::from([
                    ChildItem {
                        du: 0,
                        dv: 0,
                        rel_src_start: body.rel_src_start,
                        src_len: body.src_len,
                        content: IrElement::SubFrame(b_box.frame),
                    },
                    ChildItem {
                        du: 0,
                        dv: bar_dv,
                        rel_src_start: 0,
                        src_len,
                        content: IrElement::RuleBar {
                            width: b_bounds.width,
                            thickness: th,
                            ink: PaintToken::Inherit,
                        },
                    },
                ]),
            }),
            first_class: SemAtomClass::Ord,
            last_class: SemAtomClass::Ord,
            italic_corr: 0,
            accent_attach: b_bounds.width / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_horiz_brace(
        &self,
        src_len: u32,
        ch: char,
        over: bool,
        (is_square_bracket, limits, rule_thickness, arm_len): (
            bool,
            bool,
            Option<SemDim>,
            Option<SemDim>,
        ),
        body: &SemanticItem,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let cls = if limits {
            SemAtomClass::Op
        } else {
            SemAtomClass::Ord
        };

        // 1. `mathtools` `\overbracket` / `\underbracket` (`layout.rs:2492-2544`):
        // body in uncramped `MathLevel::Disp`, separated by `0.2 * cmsy_xheight` (`0.2 * 0.430555em`).
        if is_square_bracket {
            let body_ctx = TypesetCtx {
                style: MathLevel::Disp,
                cramped: false,
                ..ctx
            };
            let b_box = self.compose_cached(&body.node, body_ctx).await;
            let b_bounds = b_box.frame.bounds;
            let th = match rule_thickness {
                Some(d) => self.resolve_dim(d, ctx).max(0),
                None => em_mul(em_from_f32(0.12), ctx.user_scale),
            };
            let arm_h = match arm_len {
                Some(d) => self.resolve_dim(d, ctx).max(0),
                None => em_mul(em_from_f32(0.7 * 0.430_555), ctx.user_scale),
            };
            let gap = em_mul(em_from_f32(0.2 * 0.430_555), ctx.user_scale);
            let total_h = em_add(th, arm_h);
            let w = b_bounds.width;
            let (br_dv, final_asc, final_desc) = if over {
                let top = em_add(em_add(b_bounds.ascent, gap), total_h);
                (em_add(b_bounds.ascent, gap), top, b_bounds.descent)
            } else {
                let bottom = em_add(em_add(b_bounds.descent, gap), total_h);
                (-bottom, b_bounds.ascent, bottom)
            };

            let mut children = Vec::with_capacity(2);
            children.push(ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: body.rel_src_start,
                src_len: body.src_len,
                content: IrElement::SubFrame(b_box.frame),
            });
            if w > 0 && total_h > 0 {
                let leg_w = th.min(w);
                let brace_frame = Frame {
                    role: FrameRole::Accent,
                    bounds: Bounds::new(w, total_h, 0),
                    ink: PaintToken::Inherit,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from([
                        ChildItem {
                            du: 0,
                            dv: if over { arm_h } else { 0 },
                            rel_src_start: 0,
                            src_len,
                            content: IrElement::RuleBar {
                                width: w,
                                thickness: th,
                                ink: PaintToken::Inherit,
                            },
                        },
                        ChildItem {
                            du: 0,
                            dv: 0,
                            rel_src_start: 0,
                            src_len: 0,
                            content: IrElement::RuleBar {
                                width: leg_w,
                                thickness: total_h,
                                ink: PaintToken::Inherit,
                            },
                        },
                        ChildItem {
                            du: em_sub(w, leg_w).max(0),
                            dv: 0,
                            rel_src_start: 0,
                            src_len: 0,
                            content: IrElement::RuleBar {
                                width: leg_w,
                                thickness: total_h,
                                ink: PaintToken::Inherit,
                            },
                        },
                    ]),
                };
                children.push(ChildItem {
                    du: 0,
                    dv: br_dv,
                    rel_src_start: 0,
                    src_len: 0,
                    content: IrElement::SubFrame(Arc::new(brace_frame)),
                });
            }

            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Accent,
                    bounds: Bounds::new(w, final_asc, final_desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: children.into(),
                }),
                first_class: cls,
                last_class: cls,
                italic_corr: 0,
                accent_attach: w / 2,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        // 2. `\overbrace` / `\underbrace` / `\overparen` / `\overrightarrow` (`layout.rs:2225-2263`):
        // body in outer `ctx`, stretched glyph centered by ink bounds (`ink_end - ink_start`) and
        // separated by `StretchStackGapBelowMin` / `StretchStackGapAboveMin` when `limits == true`
        // (`0` gap for `\overrightarrow` / `\underrightarrow`!).
        let scale = ctx.total_scale(&self.consts);
        let b_box = self.compose_cached(&body.node, ctx).await;
        let b_bounds = b_box.frame.bounds;
        let stretched =
            stretch_horizontal_metrics(self.font, ch, b_bounds.width, scale, PaintToken::Inherit);
        let brace_w = em_sub(stretched.ink_end, stretched.ink_start);
        let tot_w = b_bounds.width.max(brace_w);
        let b_du = (tot_w - b_bounds.width) / 2;
        let br_du = em_sub((tot_w - brace_w) / 2, stretched.ink_start);

        let (br_dv, final_asc, final_desc) = if over {
            let gap = if limits {
                em_mul(self.consts.stretch_stack_gap_below_min, scale)
            } else {
                0
            };
            let lift = em_sub(em_add(b_bounds.ascent, gap), stretched.ink_bottom);
            (
                lift,
                b_bounds.ascent.max(em_add(lift, stretched.ink_top)),
                b_bounds.descent,
            )
        } else {
            let gap = if limits {
                em_mul(self.consts.stretch_stack_gap_above_min, scale)
            } else {
                0
            };
            let drop = em_add(em_add(b_bounds.descent, gap), stretched.ink_top);
            (
                -drop,
                b_bounds.ascent,
                b_bounds.descent.max(em_sub(drop, stretched.ink_bottom)),
            )
        };

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Accent,
                bounds: Bounds::new(tot_w, final_asc, final_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: Arc::from([
                    ChildItem {
                        du: b_du,
                        dv: 0,
                        rel_src_start: body.rel_src_start,
                        src_len: body.src_len,
                        content: IrElement::SubFrame(b_box.frame),
                    },
                    ChildItem {
                        du: br_du,
                        dv: br_dv,
                        rel_src_start: 0,
                        src_len: 0,
                        content: IrElement::SubFrame(Arc::new(stretched.frame)),
                    },
                ]),
            }),
            first_class: cls,
            last_class: cls,
            italic_corr: 0,
            accent_attach: tot_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_stack(
        &self,
        _src_len: u32,
        base: &SemanticItem,
        over: Option<&SemanticItem>,
        under: Option<&SemanticItem>,
        class: SemAtomClass,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let b_box = self.compose_cached(&base.node, ctx).await;
        let o_box = match over {
            Some(o) => Some((o, self.compose_cached(&o.node, ctx.sup_ctx()).await)),
            None => None,
        };
        let u_box = match under {
            Some(u) => Some((u, self.compose_cached(&u.node, ctx.sub_ctx()).await)),
            None => None,
        };
        place_limits_over_under(
            &self.consts,
            scale,
            ctx.ink,
            FrameRole::Scripts,
            (base.rel_src_start, base.src_len),
            b_box,
            o_box,
            u_box,
            class,
            class,
        )
    }

    async fn compose_arrow_label_once(
        &self,
        node: &Arc<SemanticNode>,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        if !self.oneshot {
            return self.compose_cached(node, ctx).await;
        }
        let key: ArrowLabelKey = (
            Arc::as_ptr(node) as usize,
            ctx.style,
            ctx.cramped,
            ctx.user_scale,
            ctx.ink,
            self.in_reference.get(),
        );
        if let Some((_, cached)) = self.arrow_labels.borrow().get(&key) {
            return cached.clone();
        }
        let prev_al = self.in_arrow_label.get();
        self.in_arrow_label.set(prev_al + 1);
        let built = self.compose_cached(node, ctx).await;
        self.in_arrow_label.set(prev_al);
        self.arrow_labels
            .borrow_mut()
            .insert(key, (Arc::clone(node), built.clone()));
        built
    }

    async fn compose_ext_arrow_label(
        &self,
        item: Option<&SemanticItem>,
        k: [i64; 4],
        pad: (bool, bool),
        at_ctx: TypesetCtx,
        outer_ctx: TypesetCtx,
    ) -> Option<((u32, u32), ComposedBox, EmUnit)> {
        if item.is_none() && !pad.0 && !pad.1 {
            return None;
        }
        let ctrl_space = em_mul(ONE_EM / 4, outer_ctx.user_scale);
        let pad_l = if pad.0 { ctrl_space } else { 0 };
        let pad_r = if pad.1 { ctrl_space } else { 0 };
        let pad_both = em_add(pad_l, pad_r);

        // `amsmath` `\ext@arrow` (`layout.rs:2296-2311`): measure label width in `MathLevel::Script`
        // with `(k[2] + k[3]) mu`, then set the placed label in `at_ctx` (`sup` / `sub`) with `k[0]`, `k[1]` mu!
        let measure_ctx = TypesetCtx {
            style: MathLevel::Script,
            ..outer_ctx
        };
        let measure_scale = measure_ctx.total_scale(&self.consts);
        let raw_measure_w = match item {
            Some(it) => {
                self.compose_arrow_label_once(&it.node, measure_ctx)
                    .await
                    .frame
                    .bounds
                    .width
            }
            None => 0,
        };
        let measured_w = em_add(
            em_add(raw_measure_w, pad_both),
            em_mul(em_ratio(ONE_EM, k[2] + k[3], 18), measure_scale),
        );

        let at_scale = at_ctx.total_scale(&self.consts);
        let before_w = em_add(em_mul(em_ratio(ONE_EM, k[0], 18), at_scale), pad_l);
        let after_w = em_add(em_mul(em_ratio(ONE_EM, k[1], 18), at_scale), pad_r);

        let (span, inner_w, asc, desc, items) = match item {
            Some(it) => {
                let b = self.compose_arrow_label_once(&it.node, at_ctx).await;
                let bw = b.frame.bounds.width;
                let basc = b.frame.bounds.ascent;
                let bdesc = b.frame.bounds.descent;
                let child = ChildItem {
                    du: before_w,
                    dv: 0,
                    rel_src_start: 0,
                    src_len: it.src_len,
                    content: IrElement::SubFrame(b.frame),
                };
                (
                    (it.rel_src_start, it.src_len),
                    bw,
                    basc,
                    bdesc,
                    Arc::from([child]),
                )
            }
            None => ((0, 0), 0, 0, 0, Arc::from(&[][..])),
        };

        let padded_w = em_add(before_w, em_add(inner_w, after_w));
        let cbox = ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Row,
                bounds: Bounds::new(padded_w, asc, desc),
                ink: at_ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items,
            }),
            first_class: SemAtomClass::Ord,
            last_class: SemAtomClass::Ord,
            italic_corr: 0,
            accent_attach: padded_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        };
        Some((span, cbox, measured_w))
    }

    async fn compose_ext_arrow(
        &self,
        arrow_ch: char,
        over: Option<&SemanticItem>,
        under: Option<&SemanticItem>,
        min_width_em: EmUnit,
        custom_kerns_mu: Option<(u16, u16)>,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let (kerns, under_kerns, natural_ch, pad) = match custom_kerns_mu {
            Some((l, r)) => {
                let (l64, r64) = (i64::from(l), i64::from(r));
                (
                    [l64, r64, l64, r64],
                    [l64, r64, l64, r64],
                    arrow_ch,
                    (false, false),
                )
            }
            None => ext_arrow_spec(arrow_ch, min_width_em),
        };
        self.record_char(natural_ch);

        let o_res = self
            .compose_ext_arrow_label(over, kerns, pad, ctx.sup_ctx(), ctx)
            .await;
        let u_res = self
            .compose_ext_arrow_label(under, under_kerns, pad, ctx.sub_ctx(), ctx)
            .await;

        let min_w = if min_width_em > 0 {
            em_mul(min_width_em, scale)
        } else {
            0
        };
        let nat_w = self
            .font
            .glyph(natural_ch)
            .map_or(min_w, |m| em_mul(em_from_f32(m.advance), scale).max(min_w));
        let target_w = nat_w
            .max(o_res.as_ref().map_or(0, |(_, _, mw)| *mw))
            .max(u_res.as_ref().map_or(0, |(_, _, mw)| *mw));

        let arr_frame = if matches!(arrow_ch, '\u{E408}'..='\u{E42E}') {
            compose_mhchem_stretched(self.font, &self.consts, arrow_ch, target_w, scale)
        } else {
            build_horizontal_stretchy(self.font, arrow_ch, target_w, scale, PaintToken::Inherit)
        };

        let arr_asc = arr_frame.bounds.ascent;
        let arr_desc = arr_frame.bounds.descent;
        let arr_du = em_sub(target_w, arr_frame.bounds.width) / 2;
        let op_box = ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Row,
                bounds: Bounds::new(target_w, arr_asc, arr_desc),
                ink: PaintToken::Inherit,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: Arc::from([ChildItem {
                    du: arr_du,
                    dv: 0,
                    rel_src_start: 0,
                    src_len: 0,
                    content: IrElement::SubFrame(Arc::new(arr_frame)),
                }]),
            }),
            first_class: SemAtomClass::Rel,
            last_class: SemAtomClass::Rel,
            italic_corr: 0,
            accent_attach: target_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        };

        let dummy_o;
        let o_pair = match o_res {
            Some(((rs, sl), cb, _)) => {
                dummy_o = SemanticItem {
                    rel_src_start: rs,
                    src_len: sl,
                    node: Arc::new(SemanticNode::new(sl, SemanticKind::Placeholder)),
                };
                Some((&dummy_o, cb))
            }
            None => None,
        };
        let dummy_u;
        let u_pair = match u_res {
            Some(((rs, sl), cb, _)) => {
                dummy_u = SemanticItem {
                    rel_src_start: rs,
                    src_len: sl,
                    node: Arc::new(SemanticNode::new(sl, SemanticKind::Placeholder)),
                };
                Some((&dummy_u, cb))
            }
            None => None,
        };

        place_limits_over_under(
            &self.consts,
            scale,
            ctx.ink,
            FrameRole::Scripts,
            (0, 0),
            op_box,
            o_pair,
            u_pair,
            SemAtomClass::Rel,
            SemAtomClass::Rel,
        )
    }

    // ========================================================================
    // Two-Tier `amsmath` / `array` Grid Decoupler (**INV-6**)
    // ========================================================================

    async fn compose_table(&self, src_len: u32, spec: &TableSpec, ctx: TypesetCtx) -> ComposedBox {
        self.compose_table_ext(src_len, spec, &TableOverrides::default(), ctx)
            .await
            .0
    }

    fn table_cell_ctx(&self, spec: &TableSpec, ctx: TypesetCtx) -> TypesetCtx {
        let mut cell_ctx = ctx;
        if let Some(cs) = spec.cell_style {
            cell_ctx.style = cs;
            cell_ctx.cramped = false;
        }
        if spec.cell_cramped {
            cell_ctx.cramped = true;
        }
        cell_ctx
    }

    async fn compose_table_cells_grid(
        &self,
        spec: &TableSpec,
        cell_ctx: TypesetCtx,
        col_gap_override_em: Option<&[f32]>,
    ) -> (Vec<Vec<(u32, u32, Arc<Frame>)>>, Vec<EmUnit>) {
        let num_rows = spec.rows.len();
        let is_intertext = |r: usize| spec.intertexts.get(r).copied().unwrap_or(false);
        let mut cell_grid: Vec<Vec<(u32, u32, Arc<Frame>)>> = Vec::with_capacity(num_rows);

        for (r, row) in spec.rows.iter().enumerate() {
            let inter = is_intertext(r);
            let mut row_frames = Vec::with_capacity(row.cells.len());
            for (c, cell_item) in row.cells.iter().enumerate() {
                let odd_pair_col = !inter && spec.is_pair_alignment && (c % 2 == 1);
                let bypass_cell_cache = self.oneshot
                    || self.in_reference.get()
                    || self.display_extent.get().is_some()
                    || self.labels.own.is_some()
                    || self.labels.host.is_some();
                let cell_key = (
                    cell_ctx.cache_key(cell_item.node.ir_hash128, &self.consts),
                    odd_pair_col,
                );
                let cached_opt = if bypass_cell_cache {
                    None
                } else {
                    self.cache.borrow().probe_cell(&cell_key, &cell_item.node)
                };
                let cell_frame = if let Some(cached_cell) = cached_opt {
                    self.inc_cells_reused();
                    cached_cell
                } else {
                    self.inc_cells_computed();
                    let built = match &cell_item.node.kind {
                        SemanticKind::Row { items, .. } => {
                            self.compose_row_sequence(
                                items,
                                FrameRole::TableCell,
                                true,
                                false,
                                cell_ctx,
                                odd_pair_col,
                            )
                            .await
                            .frame
                        }
                        _ => {
                            let b = self.compose_cached(&cell_item.node, cell_ctx).await;
                            Arc::new(Frame {
                                role: FrameRole::TableCell,
                                bounds: b.frame.bounds,
                                ink: cell_ctx.ink,
                                surface: PaintToken::Inherit,
                                border: None,
                                edit_zone: true,
                                items: Arc::from([ChildItem {
                                    du: 0,
                                    dv: 0,
                                    rel_src_start: 0,
                                    src_len: cell_item.src_len,
                                    content: IrElement::SubFrame(b.frame),
                                }]),
                            })
                        }
                    };
                    if !bypass_cell_cache {
                        self.cache.borrow_mut().insert_cell(
                            cell_key,
                            Arc::clone(&cell_item.node),
                            Arc::clone(&built),
                        );
                    }
                    built
                };
                row_frames.push((cell_item.rel_src_start, cell_item.src_len, cell_frame));
            }
            cell_grid.push(row_frames);
        }

        let max_row_cols = cell_grid
            .iter()
            .enumerate()
            .filter(|&(r, _)| !is_intertext(r))
            .map(|(_, row)| row.len())
            .max()
            .unwrap_or(0);
        let num_cols = if num_rows == 0 {
            0
        } else {
            spec.cols.len().max(max_row_cols)
        };
        let mut col_widths = vec![0; num_cols];

        // Pass 1: single-column cells (excluding `\intertext` rows and multi-column `\hdotsfor`).
        for (r, row_frames) in cell_grid.iter().enumerate() {
            if is_intertext(r) {
                continue;
            }
            for (c, (_, _, cf)) in row_frames.iter().enumerate() {
                let span = find_dots_for(&spec.rows[r].cells[c].node).map_or(1, |(n, _)| n);
                if span == 1 && c < col_widths.len() {
                    col_widths[c] = col_widths[c].max(cf.bounds.width);
                }
            }
        }
        if let Some(mw) = spec.min_width
            && let Some(first) = col_widths.first_mut()
        {
            *first = (*first).max(self.resolve_dim(mw, cell_ctx).max(0));
        }

        // Pass 2: multi-column `\hdotsfor` wider than spanned columns widens the last spanned column.
        let cell_scale = cell_ctx.total_scale(&self.consts);
        let col_gap_at = |k: usize| -> EmUnit {
            if let Some(ov) = col_gap_override_em {
                let g = ov.get(k).or_else(|| ov.last()).copied().unwrap_or(0.0);
                em_mul(em_from_f32(g), cell_scale)
            } else {
                spec.cols
                    .get(k)
                    .map_or(0, |cs| self.resolve_dim(cs.gap_after, cell_ctx))
            }
        };
        for (r, row_frames) in cell_grid.iter().enumerate() {
            if is_intertext(r) {
                continue;
            }
            for (c, (_, _, cf)) in row_frames.iter().enumerate() {
                if c >= num_cols {
                    continue;
                }
                let span = find_dots_for(&spec.rows[r].cells[c].node)
                    .map_or(1, |(n, _)| n)
                    .min(num_cols - c);
                if span > 1 {
                    let mut have: EmUnit = 0;
                    for (k, &cw) in col_widths.iter().enumerate().take(c + span).skip(c) {
                        have = em_add(have, cw);
                        if k + 1 < c + span {
                            have = em_add(have, col_gap_at(k));
                        }
                    }
                    if cf.bounds.width > have {
                        col_widths[c + span - 1] =
                            em_add(col_widths[c + span - 1], em_sub(cf.bounds.width, have));
                    }
                }
            }
        }

        (cell_grid, col_widths)
    }

    async fn compose_table_sides(
        &self,
        sides: &[SemanticItem; 2],
        extent: (EmUnit, EmUnit),
        ctx: TypesetCtx,
    ) -> (ComposedBox, ComposedBox) {
        let side_ctx = TypesetCtx {
            style: MathLevel::Inline,
            ..ctx
        };
        let outer = self.display_extent.replace(Some(extent));
        let left = self.compose_cached(&sides[0].node, side_ctx).await;
        let right = self.compose_cached(&sides[1].node, side_ctx).await;
        self.display_extent.set(outer);
        (left, right)
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_dots_for(
        &self,
        children: &mut Vec<ChildItem>,
        start_u: EmUnit,
        dots_w: EmUnit,
        rv: EmUnit,
        spread_em: EmUnit,
        cell_ctx: TypesetCtx,
        src_len: u32,
    ) {
        self.record_char('.');
        let scale = cell_ctx.total_scale(&self.consts);
        let dot = self.resolve_char(
            '.',
            '.',
            FontChoice::Roman,
            false,
            false,
            cell_ctx.style,
            scale,
        );
        let dot_w = em_add(dot.bounds.width, dot.italic_corr);
        let dot_bounds = Bounds::new(dot_w, dot.bounds.ascent, dot.bounds.descent);
        // `a = spread * 1.5mu` (`1.5 / 18 = 3 / 36`)
        let a = em_mul(spread_em, em_mul(em_ratio(ONE_EM, 3, 36), scale));
        let box_w = em_add(em_add(a, a), dot_w);
        let fill = em_add(dots_w, em_add(a, a));
        if box_w <= 0 || fill < box_w {
            return;
        }
        let k = ((fill / box_w) as usize).min(10_000);
        let rem = em_sub(fill, (k as i32) * box_w);
        for m in 0..k {
            let gap_step = em_ratio(rem, (m + 1) as i64, (k + 1) as i64);
            let du = em_add(start_u, em_add(gap_step, (m as i32) * box_w));
            children.push(ChildItem {
                du,
                dv: rv,
                rel_src_start: 0,
                src_len,
                content: IrElement::CharAtom {
                    slot: dot.slot,
                    shape_id: dot.shape_id,
                    scale,
                    codepoint: dot.codepoint,
                    ink_start: dot.ink_start,
                    ink_end: dot.ink_end,
                    ink: PaintToken::Inherit,
                    bounds: dot_bounds,
                },
            });
        }
    }

    async fn compose_table_grid_only(
        &self,
        src_len: u32,
        spec: &TableSpec,
        overrides: &TableOverrides,
        ctx: TypesetCtx,
    ) -> (ComposedBox, Vec<TableRowExtent>) {
        let cell_ctx = self.table_cell_ctx(spec, ctx);
        let num_rows = spec.rows.len();

        if num_rows == 0 {
            return (
                ComposedBox {
                    frame: Arc::new(Frame::blank(FrameRole::Table, false)),
                    first_class: SemAtomClass::Ord,
                    last_class: SemAtomClass::Ord,
                    italic_corr: 0,
                    accent_attach: 0,
                    is_one_char: false,
                    slant_in_advance: false,
                },
                Vec::new(),
            );
        }

        let is_intertext = |r: usize| spec.intertexts.get(r).copied().unwrap_or(false);
        let (cell_grid, mut col_widths) = self
            .compose_table_cells_grid(spec, cell_ctx, overrides.column_gaps_em.as_deref())
            .await;
        if col_widths.is_empty() {
            col_widths.push(0);
        }
        let num_cols = col_widths.len();

        let strut_asc = em_mul(spec.strut_ascent_em, cell_ctx.user_scale);
        let strut_desc = em_mul(spec.strut_descent_em, cell_ctx.user_scale);
        let mut row_ascents = Vec::with_capacity(num_rows);
        let mut row_descents = Vec::with_capacity(num_rows);
        for (r, row_frames) in cell_grid.iter().enumerate() {
            let (min_h, min_d) =
                overrides
                    .row_mins_em
                    .get(r)
                    .map_or((strut_asc, strut_desc), |&(mh, md)| {
                        (
                            em_from_f32(mh).max(strut_asc),
                            em_from_f32(md).max(strut_desc),
                        )
                    });
            let mut asc = min_h;
            let mut desc = min_d;
            for (_, _, cf) in row_frames {
                asc = asc.max(cf.bounds.ascent);
                desc = desc.max(cf.bounds.descent);
            }
            row_ascents.push(asc);
            row_descents.push(desc);
        }

        let cell_scale = cell_ctx.total_scale(&self.consts);
        let mut col_starts = vec![0; num_cols];
        let mut v_rule_u: Vec<EmUnit>;
        let grid_inner_w: EmUnit;
        type ExtraFrameSlot = Option<(usize, u32, u32, Arc<Frame>)>;
        let mut active_array_layout: Option<(&[TableSlot], Vec<EmUnit>, Vec<ExtraFrameSlot>)> =
            None;

        let mut col_rule_bounds: Vec<(EmUnit, EmUnit)> = vec![(0, 0); num_cols];
        if let Some(slots) = &spec.array_slots {
            let active_user_cols = spec
                .rows
                .iter()
                .enumerate()
                .filter(|&(r, _)| !is_intertext(r))
                .map(|(_, r)| r.cells.len())
                .max()
                .unwrap_or(1)
                .max(1);
            let active_len = slots
                .iter()
                .take_while(|s| match s {
                    TableSlot::UserCol { col_idx, .. } => *col_idx < active_user_cols,
                    TableSlot::ExtraCol { min_user_cols, .. } => *min_user_cols <= active_user_cols,
                })
                .count();
            let active_slots = &slots[..active_len];

            let mut slot_widths = Vec::with_capacity(active_len);
            let mut extra_frames: Vec<ExtraFrameSlot> = Vec::with_capacity(active_len);

            for slot in active_slots {
                match slot {
                    TableSlot::UserCol { col_idx, .. } => {
                        slot_widths.push(col_widths.get(*col_idx).copied().unwrap_or(0));
                        extra_frames.push(None);
                    }
                    TableSlot::ExtraCol {
                        min_user_cols,
                        item: Some(sep_it),
                        ..
                    } => {
                        let sep_box = self.compose_cached(&sep_it.node, cell_ctx).await;
                        let mut used_in_any_row = false;
                        for (r, row) in spec.rows.iter().enumerate() {
                            if !is_intertext(r) && row.cells.len() >= *min_user_cols {
                                used_in_any_row = true;
                                row_ascents[r] = row_ascents[r].max(sep_box.frame.bounds.ascent);
                                row_descents[r] = row_descents[r].max(sep_box.frame.bounds.descent);
                            }
                        }
                        slot_widths.push(if used_in_any_row {
                            sep_box.frame.bounds.width
                        } else {
                            0
                        });
                        extra_frames.push(Some((
                            *min_user_cols,
                            sep_it.rel_src_start,
                            sep_it.src_len,
                            sep_box.frame,
                        )));
                    }
                    TableSlot::ExtraCol { item: None, .. } => {
                        slot_widths.push(0);
                        extra_frames.push(None);
                    }
                }
            }

            v_rule_u = Vec::with_capacity(active_len + 1);
            let mut slot_starts = Vec::with_capacity(active_len);
            if active_slots.is_empty() {
                let edge_pad = em_mul(spec.edge_pad_em, cell_scale);
                v_rule_u.push(0);
                grid_inner_w = em_add(edge_pad, edge_pad);
                v_rule_u.push(grid_inner_w);
            } else {
                let scale_pad = |em: EmUnit| em_mul(em, cell_scale);
                let first_lpad = scale_pad(active_slots[0].left_pad_em());
                v_rule_u.push(0);
                let mut cur_u = first_lpad;

                for (k, slot) in active_slots.iter().enumerate() {
                    if k > 0 {
                        let prev_rpad = scale_pad(active_slots[k - 1].right_pad_em());
                        let cur_lpad = scale_pad(slot.left_pad_em());
                        v_rule_u.push(em_add(cur_u, prev_rpad));
                        cur_u = em_add(cur_u, em_add(prev_rpad, cur_lpad));
                    }
                    slot_starts.push(cur_u);
                    if let TableSlot::UserCol { col_idx, .. } = slot
                        && *col_idx < col_starts.len()
                    {
                        col_starts[*col_idx] = cur_u;
                    }
                    cur_u = em_add(cur_u, slot_widths[k]);
                }

                let last_rpad = scale_pad(active_slots[active_len - 1].right_pad_em());
                grid_inner_w = em_add(cur_u, last_rpad);
                v_rule_u.push(grid_inner_w);
                for (k, slot) in active_slots.iter().enumerate() {
                    if let TableSlot::UserCol { col_idx, .. } = slot
                        && *col_idx < col_rule_bounds.len()
                    {
                        col_rule_bounds[*col_idx] = (v_rule_u[k], v_rule_u[k + 1]);
                    }
                }
            }

            active_array_layout = Some((active_slots, slot_starts, extra_frames));
        } else {
            let edge_pad = em_mul(spec.edge_pad_em, cell_scale);
            v_rule_u = Vec::with_capacity(num_cols + 1);
            v_rule_u.push(0);
            let mut cur_col_u = edge_pad;

            for (c, &col_w) in col_widths.iter().enumerate().take(num_cols) {
                col_starts[c] = cur_col_u;
                cur_col_u = em_add(cur_col_u, col_w);
                if c + 1 < num_cols {
                    let gap = if let Some(ov) = &overrides.column_gaps_em {
                        let g = ov.get(c).or_else(|| ov.last()).copied().unwrap_or(0.0);
                        em_mul(em_from_f32(g), cell_scale)
                    } else {
                        spec.cols
                            .get(c)
                            .map_or(0, |cs| self.resolve_dim(cs.gap_after, cell_ctx))
                    };
                    v_rule_u.push(em_add(cur_col_u, gap / 2));
                    cur_col_u = em_add(cur_col_u, gap);
                }
            }
            grid_inner_w = em_add(cur_col_u, edge_pad);
            v_rule_u.push(grid_inner_w);
            for c in 0..num_cols {
                col_rule_bounds[c] = (v_rule_u[c], v_rule_u[c + 1]);
            }
        }

        // Compute row baselines & `\hline` positions downward from top (`layout.rs:3672-3776`)!
        let base_skip = em_mul(spec.row_baseline_em, cell_ctx.user_scale);
        let line_gap = em_mul(spec.row_line_gap_em, cell_ctx.user_scale);
        let raw_limit = if spec.cell_style == Some(MathLevel::Script)
            && spec.row_baseline_em <= em_from_f32(0.65)
        {
            em_from_f32(0.15)
        } else {
            em_sub(spec.row_line_gap_em, em_from_f32(0.10)).max(0)
        };
        let line_limit = em_mul(raw_limit, cell_ctx.user_scale);
        let interline_dist = |d: EmUnit, h: EmUnit| -> EmUnit {
            if spec.row_baseline_em == 0 && spec.row_line_gap_em == 0 {
                em_add(d, h)
            } else {
                let sep = em_add(d, h);
                if em_sub(base_skip, sep) >= line_limit {
                    base_skip
                } else {
                    em_add(sep, line_gap)
                }
            }
        };

        // Plain TeX `\matrix` `\mathstrut` (`(` in Text style).
        let (mstrut_h, mstrut_d) = if spec.mathstrut {
            self.record_char('(');
            let text_scale = TypesetCtx {
                style: MathLevel::Inline,
                ..ctx
            }
            .total_scale(&self.consts);
            let paren = self.resolve_char(
                '(',
                '(',
                FontChoice::Roman,
                false,
                false,
                MathLevel::Inline,
                text_scale,
            );
            (paren.bounds.ascent, paren.bounds.descent)
        } else {
            (0, 0)
        };

        let extra_row_space = |r: usize| -> EmUnit {
            let base = self.resolve_dim(spec.rows[r].extra_space, cell_ctx);
            let add_em = overrides.add_extra_gaps_em.get(r).copied().unwrap_or(0.0);
            if add_em == 0.0 {
                base
            } else {
                em_add(base, em_mul(em_from_f32(add_em), cell_ctx.user_scale))
            }
        };

        let rule_th = em_from_f32(0.04); // LaTeX `\arrayrulewidth = 0.4pt = 0.04em`
        let double_sep = em_from_f32(0.24); // `RULE_WIDTH (0.04em) + DOUBLE_RULE_SEP (0.20em)`
        let h_run_at = |idx: usize| -> &[StrokeKind] {
            if let Some(runs) = &spec.h_rule_runs {
                return runs.get(idx).map_or(&[][..], |v| v.as_ref());
            }
            match spec.h_rules.get(idx) {
                Some(rk) if *rk != StrokeKind::None => std::slice::from_ref(rk),
                _ => &[],
            }
        };
        let rules_height = |cnt: usize| -> EmUnit {
            if cnt == 0 {
                0
            } else {
                em_add(rule_th, (cnt as i32 - 1) * double_sep)
            }
        };

        let mut baselines_down: Vec<EmUnit> = Vec::with_capacity(num_rows);
        let mut h_rules_down: Vec<(EmUnit, &[StrokeKind])> = Vec::new();
        let mut v_down: EmUnit = 0;

        for r in 0..num_rows {
            let run = h_run_at(r);
            let h = row_ascents[r];
            if r > 0 {
                let b_prev = baselines_down[r - 1];
                let d_prev = row_descents[r - 1];
                let skip = extra_row_space(r - 1);
                if run.is_empty() {
                    v_down = em_add(em_add(b_prev, interline_dist(d_prev, h)), skip);
                    baselines_down.push(v_down);
                    continue;
                }
                // Interior `\hline`: suppress interline glue across the rule!
                v_down = em_add(em_add(b_prev, d_prev), skip);
            }
            if !run.is_empty() {
                h_rules_down.push((v_down, run));
                v_down = em_add(v_down, rules_height(run.len()));
                baselines_down.push(em_add(v_down, h));
            } else if spec.mathstrut {
                let b = em_add(v_down, mstrut_h);
                baselines_down.push(em_sub(em_add(b, interline_dist(mstrut_d, h)), base_skip));
            } else {
                baselines_down.push(em_add(v_down, h));
            }
        }

        let bot_run = h_run_at(num_rows);
        let mut bottom_down = {
            let b_last = baselines_down[num_rows - 1];
            let d_last = row_descents[num_rows - 1];
            if spec.mathstrut && bot_run.is_empty() {
                em_sub(
                    em_add(em_add(b_last, interline_dist(d_last, mstrut_h)), mstrut_d),
                    base_skip,
                )
            } else {
                em_add(b_last, d_last)
            }
        };
        if !bot_run.is_empty() {
            h_rules_down.push((bottom_down, bot_run));
            bottom_down = em_add(bottom_down, rules_height(bot_run.len()));
        }

        let top_edge_down = (0..num_rows)
            .map(|r| em_sub(baselines_down[r], row_ascents[r]))
            .min()
            .unwrap_or(0)
            .min(0);
        let bottom_edge_down = (0..num_rows)
            .map(|r| em_add(baselines_down[r], row_descents[r]))
            .fold(bottom_down, EmUnit::max)
            .max(top_edge_down);
        let total_grid_h = em_sub(bottom_edge_down, top_edge_down);

        let outer_scale = ctx.total_scale(&self.consts);
        let axis = em_mul(self.consts.axis_height, outer_scale);
        let grid_asc = match spec.anchor {
            VertAnchor::Axis => em_add(axis, total_grid_h / 2),
            VertAnchor::Top => em_sub(baselines_down[0], top_edge_down),
            VertAnchor::Bot => em_sub(baselines_down[num_rows - 1], top_edge_down),
        };
        let grid_desc = em_sub(total_grid_h, grid_asc);
        let to_up_v =
            |down_y: EmUnit| -> EmUnit { em_sub(em_add(grid_asc, top_edge_down), down_y) };

        let has_outer_delims = spec.open_delim.is_some() || spec.close_delim.is_some();
        let delta = em_sub(grid_asc, axis).max(em_add(grid_desc, axis)).max(0);
        let two_delta = em_add(delta, delta);
        let delim_target = em_ratio(two_delta, 901, 1000).max(em_sub(two_delta, em_from_f32(0.5)));

        let mut children: Vec<ChildItem> = Vec::with_capacity(num_rows * num_cols + 8);
        let mut grid_u_offset = 0;
        let mut final_asc = grid_asc;
        let mut final_desc = grid_desc;

        if has_outer_delims {
            let of = build_vertical_delimiter(
                self.font,
                &self.consts,
                spec.open_delim,
                delim_target,
                outer_scale,
                PaintToken::Inherit,
            );
            final_asc = final_asc.max(of.bounds.ascent);
            final_desc = final_desc.max(of.bounds.descent);
            let ow = of.bounds.width;
            if !of.items.is_empty() {
                children.push(ChildItem {
                    du: 0,
                    dv: 0,
                    rel_src_start: 0,
                    src_len: 0,
                    content: IrElement::SubFrame(Arc::new(of)),
                });
            }
            grid_u_offset = ow;
        }

        // 1. Emit `colortbl` backgrounds FIRST, under all cells & rules, spanning column rule boundaries!
        for r in 0..num_rows {
            if is_intertext(r) {
                continue;
            }
            let rv = to_up_v(baselines_down[r]);
            let bg_desc = em_add(row_descents[r], extra_row_space(r).max(0));
            if spec.rows[r].row_surface.is_explicit() && grid_inner_w > 0 {
                let bg_frame = Frame {
                    role: FrameRole::Boxed,
                    bounds: Bounds::new(grid_inner_w, row_ascents[r], bg_desc),
                    ink: PaintToken::Inherit,
                    surface: spec.rows[r].row_surface,
                    border: None,
                    edit_zone: false,
                    items: Arc::from(&[][..]),
                };
                children.push(ChildItem {
                    du: grid_u_offset,
                    dv: rv,
                    rel_src_start: 0,
                    src_len: 0,
                    content: IrElement::SubFrame(Arc::new(bg_frame)),
                });
            }
            for (c, &(left_u, right_u)) in col_rule_bounds.iter().enumerate() {
                let cell_surf = spec.rows[r]
                    .cell_surfaces
                    .get(c)
                    .copied()
                    .unwrap_or(PaintToken::Inherit);
                let col_surf = spec
                    .col_surfaces
                    .get(c)
                    .copied()
                    .unwrap_or(PaintToken::Inherit);
                let eff_surf = if cell_surf.is_explicit() {
                    cell_surf
                } else if !spec.rows[r].row_surface.is_explicit() && col_surf.is_explicit() {
                    col_surf
                } else {
                    PaintToken::Inherit
                };
                let bg_w = em_sub(right_u, left_u);
                if eff_surf.is_explicit() && bg_w > 0 {
                    let bg_frame = Frame {
                        role: FrameRole::Boxed,
                        bounds: Bounds::new(bg_w, row_ascents[r], bg_desc),
                        ink: PaintToken::Inherit,
                        surface: eff_surf,
                        border: None,
                        edit_zone: false,
                        items: Arc::from(&[][..]),
                    };
                    children.push(ChildItem {
                        du: em_add(grid_u_offset, left_u),
                        dv: rv,
                        rel_src_start: 0,
                        src_len: 0,
                        content: IrElement::SubFrame(Arc::new(bg_frame)),
                    });
                }
            }
        }

        // Track `\hdotsfor` column spans per row so vertical rules omit spanned interior boundaries.
        let mut dots_rule_gaps: Vec<(usize, usize, EmUnit, EmUnit)> = Vec::new();

        for (r, row_cells) in cell_grid.into_iter().enumerate() {
            let rv = to_up_v(baselines_down[r]);

            if is_intertext(r) {
                for (rel_s, s_len, cell_frame) in row_cells {
                    children.push(ChildItem {
                        du: grid_u_offset,
                        dv: rv,
                        rel_src_start: rel_s,
                        src_len: s_len,
                        content: IrElement::SubFrame(cell_frame),
                    });
                }
                continue;
            }

            if let Some((active_slots, slot_starts, extra_frames)) = &active_array_layout {
                let row_user_len = row_cells.len();
                let mut cell_opts: Vec<Option<(u32, u32, Arc<Frame>)>> =
                    row_cells.into_iter().map(Some).collect();
                let mut skip_until_user_col = 0usize;

                for (k, slot) in active_slots.iter().enumerate() {
                    match slot {
                        TableSlot::UserCol { col_idx, align, .. } => {
                            if *col_idx < skip_until_user_col {
                                continue;
                            }
                            if let Some((rel_s, s_len, cell_frame)) =
                                cell_opts.get_mut(*col_idx).and_then(Option::take)
                            {
                                if let Some((span_cols, spread_em)) = spec.rows[r]
                                    .cells
                                    .get(*col_idx)
                                    .and_then(|it| find_dots_for(&it.node))
                                {
                                    let n = span_cols.min(num_cols.saturating_sub(*col_idx)).max(1);
                                    let end_col = (*col_idx + n - 1).min(num_cols - 1);
                                    let room = em_sub(
                                        em_add(col_starts[end_col], col_widths[end_col]),
                                        col_starts[*col_idx],
                                    );
                                    let start_u = em_add(grid_u_offset, col_starts[*col_idx]);
                                    let at = em_add(
                                        start_u,
                                        em_sub(room, cell_frame.bounds.width).max(0),
                                    );
                                    self.emit_dots_for(
                                        &mut children,
                                        start_u,
                                        em_sub(at, start_u),
                                        rv,
                                        spread_em,
                                        cell_ctx,
                                        s_len,
                                    );
                                    children.push(ChildItem {
                                        du: at,
                                        dv: rv,
                                        rel_src_start: rel_s,
                                        src_len: s_len,
                                        content: IrElement::SubFrame(cell_frame),
                                    });
                                    // Record vertical-rule omission across spanned slot boundaries.
                                    let end_slot = active_slots
                                        .iter()
                                        .rposition(|s| matches!(s, TableSlot::UserCol { col_idx: ci, .. } if *ci <= end_col))
                                        .unwrap_or(k);
                                    dots_rule_gaps.push((
                                        k,
                                        end_slot.saturating_sub(k) + 1,
                                        em_sub(rv, row_descents[r]),
                                        em_add(rv, row_ascents[r]),
                                    ));
                                    skip_until_user_col = *col_idx + n;
                                    continue;
                                }

                                let slack =
                                    em_sub(col_widths[*col_idx], cell_frame.bounds.width).max(0);
                                let cell_du = em_add(
                                    grid_u_offset,
                                    em_add(slot_starts[k], align_offset(*align, slack)),
                                );
                                children.push(ChildItem {
                                    du: cell_du,
                                    dv: rv,
                                    rel_src_start: rel_s,
                                    src_len: s_len,
                                    content: IrElement::SubFrame(cell_frame),
                                });
                            }
                        }
                        TableSlot::ExtraCol { min_user_cols, .. } => {
                            if *min_user_cols <= skip_until_user_col {
                                continue;
                            }
                            if let Some((min_cols, rel_s, s_len, sep_frame)) = &extra_frames[k]
                                && row_user_len >= *min_cols
                                && (!sep_frame.items.is_empty()
                                    || sep_frame.surface.is_explicit()
                                    || sep_frame.border.is_some())
                            {
                                children.push(ChildItem {
                                    du: em_add(grid_u_offset, slot_starts[k]),
                                    dv: rv,
                                    rel_src_start: *rel_s,
                                    src_len: *s_len,
                                    content: IrElement::SubFrame(Arc::clone(sep_frame)),
                                });
                            }
                        }
                    }
                }
            } else {
                for (c, (rel_s, s_len, cell_frame)) in row_cells.into_iter().enumerate() {
                    if c >= num_cols {
                        continue;
                    }
                    if let Some((span_cols, spread_em)) = spec.rows[r]
                        .cells
                        .get(c)
                        .and_then(|it| find_dots_for(&it.node))
                    {
                        let n = span_cols.min(num_cols - c).max(1);
                        let end_col = c + n - 1;
                        let room = em_sub(
                            em_add(col_starts[end_col], col_widths[end_col]),
                            col_starts[c],
                        );
                        let start_u = em_add(grid_u_offset, col_starts[c]);
                        let at = em_add(start_u, em_sub(room, cell_frame.bounds.width).max(0));
                        self.emit_dots_for(
                            &mut children,
                            start_u,
                            em_sub(at, start_u),
                            rv,
                            spread_em,
                            cell_ctx,
                            s_len,
                        );
                        children.push(ChildItem {
                            du: at,
                            dv: rv,
                            rel_src_start: rel_s,
                            src_len: s_len,
                            content: IrElement::SubFrame(cell_frame),
                        });
                        dots_rule_gaps.push((
                            c,
                            n,
                            em_sub(rv, row_descents[r]),
                            em_add(rv, row_ascents[r]),
                        ));
                        continue;
                    }

                    let align = if c == 0 {
                        spec.rows[r].col0_placement.unwrap_or_else(|| {
                            spec.cols.first().map_or(ColPlacement::Mid, |cs| cs.align)
                        })
                    } else {
                        spec.cols.get(c).map_or(ColPlacement::Mid, |cs| cs.align)
                    };
                    let slack = em_sub(col_widths[c], cell_frame.bounds.width).max(0);
                    let cell_du = em_add(
                        grid_u_offset,
                        em_add(col_starts[c], align_offset(align, slack)),
                    );
                    children.push(ChildItem {
                        du: cell_du,
                        dv: rv,
                        rel_src_start: rel_s,
                        src_len: s_len,
                        content: IrElement::SubFrame(cell_frame),
                    });
                }
            }
        }

        // Horizontal `\hline` / `\hdashline` rules (top, interior, bottom).
        for (rule_top_down, run) in h_rules_down {
            for (k_rule, &rk) in run.iter().enumerate() {
                let top_down = em_add(rule_top_down, (k_rule as i32) * double_sep);
                let rule_bot_v = em_sub(to_up_v(top_down), rule_th);
                emit_styled_rule_segments(
                    &mut children,
                    rk,
                    grid_u_offset,
                    rule_bot_v,
                    grid_inner_w,
                    rule_th,
                    true,
                    src_len,
                );
            }
        }

        // Vertical `|` / `:` rules in `array`, centered on each boundary (omitting `\hdotsfor` spans)!
        for (v_idx, &v_kind) in spec.v_rules.iter().enumerate() {
            if v_kind != StrokeKind::None
                && let Some(&ru) = v_rule_u.get(v_idx)
            {
                let mut gaps: Vec<(EmUnit, EmUnit)> = dots_rule_gaps
                    .iter()
                    .filter(|&&(start, n, _, _)| {
                        (start + 1..=start + n).contains(&v_idx) || (v_idx == 0 && start == 0)
                    })
                    .map(|&(_, _, v_bot, v_top)| (v_bot, v_top))
                    .collect();
                if gaps.is_empty() {
                    emit_styled_rule_segments(
                        &mut children,
                        v_kind,
                        em_sub(em_add(grid_u_offset, ru), rule_th / 2),
                        -grid_desc,
                        em_add(grid_asc, grid_desc),
                        rule_th,
                        false,
                        src_len,
                    );
                } else {
                    gaps.sort_by_key(|&(b, _)| b);
                    let mut cur_bot = -grid_desc;
                    let top_lim = grid_asc;
                    for (g_bot, g_top) in gaps {
                        if g_bot > cur_bot {
                            emit_styled_rule_segments(
                                &mut children,
                                v_kind,
                                em_sub(em_add(grid_u_offset, ru), rule_th / 2),
                                cur_bot,
                                em_sub(g_bot, cur_bot),
                                rule_th,
                                false,
                                src_len,
                            );
                        }
                        cur_bot = cur_bot.max(g_top);
                    }
                    if top_lim > cur_bot {
                        emit_styled_rule_segments(
                            &mut children,
                            v_kind,
                            em_sub(em_add(grid_u_offset, ru), rule_th / 2),
                            cur_bot,
                            em_sub(top_lim, cur_bot),
                            rule_th,
                            false,
                            src_len,
                        );
                    }
                }
            }
        }

        let mut total_w = em_add(grid_u_offset, grid_inner_w);
        if has_outer_delims {
            let cf = build_vertical_delimiter(
                self.font,
                &self.consts,
                spec.close_delim,
                delim_target,
                outer_scale,
                PaintToken::Inherit,
            );
            final_asc = final_asc.max(cf.bounds.ascent);
            final_desc = final_desc.max(cf.bounds.descent);
            let cw = cf.bounds.width;
            if !cf.items.is_empty() {
                children.push(ChildItem {
                    du: total_w,
                    dv: 0,
                    rel_src_start: 0,
                    src_len: 0,
                    content: IrElement::SubFrame(Arc::new(cf)),
                });
            }
            total_w = em_add(total_w, cw);
        }

        let cls = if has_outer_delims {
            SemAtomClass::Inner
        } else {
            SemAtomClass::Ord
        };

        let row_extents: Vec<TableRowExtent> = (0..num_rows)
            .map(|r| TableRowExtent {
                baseline_down: -em_to_f32(to_up_v(baselines_down[r])),
                ascent: em_to_f32(row_ascents[r]),
                descent: em_to_f32(row_descents[r]),
            })
            .collect();

        (
            ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Table,
                    bounds: Bounds::new(total_w, final_asc, final_desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: children.into(),
                }),
                first_class: cls,
                last_class: cls,
                italic_corr: 0,
                accent_attach: total_w / 2,
                is_one_char: false,
                slant_in_advance: false,
            },
            row_extents,
        )
    }

    async fn compose_table_ext(
        &self,
        src_len: u32,
        spec: &TableSpec,
        overrides: &TableOverrides,
        ctx: TypesetCtx,
    ) -> (ComposedBox, Vec<TableRowExtent>) {
        let (grid_box, rows) = self
            .compose_table_grid_only(src_len, spec, overrides, ctx)
            .await;
        let Some(sides) = &spec.sides else {
            return (grid_box, rows);
        };
        let gb = grid_box.frame.bounds;
        let (left, right) = self
            .compose_table_sides(sides, (gb.ascent, gb.descent), ctx)
            .await;
        let lw = left.frame.bounds.width;
        let gw = gb.width;
        let rw = right.frame.bounds.width;
        let tot_w = em_add(lw, em_add(gw, rw));
        let asc = gb
            .ascent
            .max(left.frame.bounds.ascent)
            .max(right.frame.bounds.ascent);
        let desc = gb
            .descent
            .max(left.frame.bounds.descent)
            .max(right.frame.bounds.descent);
        let mut children = Vec::with_capacity(3);
        if !left.frame.items.is_empty()
            || left.frame.surface.is_explicit()
            || left.frame.border.is_some()
        {
            children.push(ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: sides[0].rel_src_start,
                src_len: sides[0].src_len,
                content: IrElement::SubFrame(left.frame),
            });
        }
        children.push(ChildItem {
            du: lw,
            dv: 0,
            rel_src_start: 0,
            src_len,
            content: IrElement::SubFrame(grid_box.frame),
        });
        if !right.frame.items.is_empty()
            || right.frame.surface.is_explicit()
            || right.frame.border.is_some()
        {
            children.push(ChildItem {
                du: em_add(lw, gw),
                dv: 0,
                rel_src_start: sides[1].rel_src_start,
                src_len: sides[1].src_len,
                content: IrElement::SubFrame(right.frame),
            });
        }
        (
            ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Table,
                    bounds: Bounds::new(tot_w, asc, desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: children.into(),
                }),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: tot_w / 2,
                is_one_char: false,
                slant_in_advance: false,
            },
            rows,
        )
    }

    fn compose_error_box(&self, src_len: u32, label: &str, ctx: TypesetCtx) -> ComposedBox {
        let scale = em_ratio(ctx.user_scale, 4, 5);
        let pad = 2 * ONE_PT;
        let rule_th = ONE_PT / 2;
        let mut children = Vec::with_capacity(label.len());
        let mut cur_u = pad + rule_th;
        let mut max_asc = em_mul(em_from_f32(0.65), scale);
        let mut max_desc = em_mul(em_from_f32(0.15), scale);

        for ch in label.chars().take(24) {
            self.record_char(ch);
            let rc = self.resolve_char(ch, ch, FontChoice::Mono, false, true, ctx.style, scale);
            max_asc = max_asc.max(rc.bounds.ascent);
            max_desc = max_desc.max(rc.bounds.descent);
            children.push(ChildItem {
                du: cur_u,
                dv: 0,
                rel_src_start: 0,
                src_len,
                content: IrElement::CharAtom {
                    slot: FontSlot::MonoRegular,
                    shape_id: rc.shape_id,
                    scale,
                    codepoint: rc.codepoint,
                    ink_start: rc.ink_start,
                    ink_end: rc.ink_end,
                    ink: PaintToken::Semantic(ThemeSlot::ErrorStroke),
                    bounds: rc.bounds,
                },
            });
            cur_u = em_add(cur_u, rc.bounds.width);
        }
        let tot_w = em_add(cur_u, pad + rule_th);
        let tot_asc = em_add(max_asc, pad + rule_th);
        let tot_desc = em_add(max_desc, pad + rule_th);

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::ErrorBox,
                bounds: Bounds::new(tot_w, tot_asc, tot_desc),
                ink: PaintToken::Semantic(ThemeSlot::ErrorStroke),
                surface: PaintToken::Semantic(ThemeSlot::ErrorSurface),
                border: Some(BorderSpec {
                    thickness: rule_th,
                    dashed: true,
                    ink: PaintToken::Semantic(ThemeSlot::ErrorStroke),
                }),
                edit_zone: true,
                items: children.into(),
            }),
            first_class: SemAtomClass::Ord,
            last_class: SemAtomClass::Ord,
            italic_corr: 0,
            accent_attach: tot_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    // ========================================================================
    // Paragraph & Multi-Line VBox Layout (`\parbox`, `p/m/b`, `\vbox{\hsize=...}`)
    // ========================================================================

    async fn compose_vbox(
        &self,
        body: &SemanticItem,
        anchor: VertAnchor,
        width: Option<SemDim>,
        is_text_par: bool,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        if width.is_none() && !vbox_has_linebreak(&body.node) {
            let inner = self.compose_cached(&body.node, ctx).await;
            let b = inner.frame.bounds;
            let axis = em_mul(self.consts.axis_height, ctx.total_scale(&self.consts));
            let (dv, asc, desc) = match anchor {
                VertAnchor::Top | VertAnchor::Bot => (0, b.ascent, b.descent),
                VertAnchor::Axis => {
                    let shift = em_sub(axis, em_sub(b.ascent, b.descent) / 2);
                    (shift, em_add(b.ascent, shift), em_sub(b.descent, shift))
                }
            };
            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::GroupScope,
                    bounds: Bounds::new(b.width, asc, desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from([ChildItem {
                        du: 0,
                        dv,
                        rel_src_start: body.rel_src_start,
                        src_len: body.src_len,
                        content: IrElement::SubFrame(inner.frame),
                    }]),
                }),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: b.width / 2,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        let target_w = width.map(|d| self.resolve_dim(d, ctx).max(0));
        let (lines, end_user_scale) = if is_text_par {
            (
                self.compose_text_par_lines(body, target_w, ctx).await,
                ctx.user_scale,
            )
        } else {
            self.compose_math_par_lines(body, target_w, ctx).await
        };

        let scale = ctx.total_scale(&self.consts);
        let baselineskip = em_mul(em_from_f32(1.2), end_user_scale);
        let lineskip = em_mul(em_from_f32(0.1), end_user_scale);

        let mut line_vs: Vec<EmUnit> = Vec::with_capacity(lines.len());
        let mut max_line_w: EmUnit = 0;
        let mut max_top: EmUnit = 0;
        let mut min_bot: EmUnit = 0;
        let mut cur_v: EmUnit = 0;
        let mut prev_desc: Option<EmUnit> = None;

        for ln in &lines {
            if let Some(d) = prev_desc {
                let sep = em_add(d, ln.bounds.ascent);
                let step = if baselineskip >= sep {
                    baselineskip
                } else {
                    em_add(sep, lineskip)
                };
                cur_v = em_sub(cur_v, step);
            } else {
                max_top = ln.bounds.ascent;
                min_bot = -ln.bounds.descent;
            }
            prev_desc = Some(ln.bounds.descent);
            max_line_w = max_line_w.max(ln.bounds.width);
            max_top = max_top.max(em_add(cur_v, ln.bounds.ascent));
            min_bot = min_bot.min(em_sub(cur_v, ln.bounds.descent));
            line_vs.push(cur_v);
        }

        let last_v = cur_v;
        let axis = em_mul(self.consts.axis_height, scale);
        let shift_v = match anchor {
            VertAnchor::Top => 0,
            VertAnchor::Bot => -last_v,
            VertAnchor::Axis => {
                let mid_v = em_add(max_top, min_bot) / 2;
                em_sub(axis, mid_v)
            }
        };

        let asc = em_add(max_top, shift_v).max(0);
        let desc = (-em_add(min_bot, shift_v)).max(0);
        let box_w = target_w.unwrap_or(max_line_w);

        let mut child_lines = Vec::with_capacity(lines.len());
        for (ln, base_v) in lines.into_iter().zip(line_vs) {
            child_lines.push(ChildItem {
                du: 0,
                dv: em_add(base_v, shift_v),
                rel_src_start: ln.rel_src_start,
                src_len: ln.src_len,
                content: IrElement::SubFrame(ln.frame),
            });
        }

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::GroupScope,
                bounds: Bounds::new(box_w, asc, desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: true,
                items: child_lines.into(),
            }),
            first_class: SemAtomClass::Ord,
            last_class: SemAtomClass::Ord,
            italic_corr: 0,
            accent_attach: box_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_text_par_lines(
        &self,
        body: &SemanticItem,
        target_w: Option<EmUnit>,
        init_ctx: TypesetCtx,
    ) -> Vec<StackedLine> {
        struct FlatSeqFrame<'a> {
            slice: &'a [SemanticItem],
            idx: usize,
            base_rel_start: u32,
            restore_scale_ink: Option<(EmUnit, PaintToken)>,
        }

        let mut active_ctx = init_ctx;
        let mut stack: Vec<FlatSeqFrame<'_>> = Vec::new();
        match &body.node.kind {
            SemanticKind::Row { items, .. } if !is_inline_math_row(&body.node) => {
                stack.push(FlatSeqFrame {
                    slice: items,
                    idx: 0,
                    base_rel_start: body.rel_src_start,
                    restore_scale_ink: None,
                });
            }
            _ => {
                stack.push(FlatSeqFrame {
                    slice: std::slice::from_ref(body),
                    idx: 0,
                    base_rel_start: 0,
                    restore_scale_ink: None,
                });
            }
        }

        let mut raw_items: Vec<ParItem> = Vec::new();
        let mut cur_word_parts: Vec<WordPart> = Vec::new();
        let mut pending_space: Option<(EmUnit, bool)> = None;
        let mut pending_nobreak = false;

        let flush_word = |parts: &mut Vec<WordPart>,
                          pending: &mut Option<(EmUnit, bool)>,
                          nobreak: &mut bool,
                          out: &mut Vec<ParItem>| {
            if parts.is_empty() {
                return;
            }
            let suppress_brk = std::mem::take(nobreak);
            if let Some((sp_w, breakable)) = pending.take()
                && !out.is_empty()
                && !matches!(out.last(), Some(ParItem::ForcedBreak(_)))
            {
                out.push(ParItem::Glue {
                    width: sp_w,
                    stretch: sp_w / 2,
                    shrink: sp_w / 3,
                    breakable: breakable && !suppress_brk,
                });
            }
            let mut w: EmUnit = 0;
            let mut asc: EmUnit = 0;
            let mut desc: EmUnit = 0;
            for p in parts.iter() {
                asc = asc.max(p.bounds.ascent);
                desc = desc.max(p.bounds.descent);
                w = em_add(w, p.bounds.width);
            }
            out.push(ParItem::Box(WordBox {
                width: w,
                ascent: asc,
                descent: desc,
                parts: std::mem::take(parts),
            }));
        };

        while let Some(top) = stack.last_mut() {
            if top.idx >= top.slice.len() {
                if let Some(finished) = stack.pop()
                    && let Some((saved_scale, saved_ink)) = finished.restore_scale_ink
                {
                    active_ctx.user_scale = saved_scale;
                    active_ctx.ink = saved_ink;
                }
                continue;
            }
            let item = &top.slice[top.idx];
            top.idx += 1;
            let item_rel_start = top.base_rel_start.saturating_add(item.rel_src_start);

            match &item.node.kind {
                SemanticKind::StyleChange {
                    style,
                    cramped,
                    scale_factor,
                    ink,
                    ..
                } => {
                    if let Some(st) = style {
                        active_ctx.style = *st;
                    }
                    if let Some(cr) = cramped {
                        active_ctx.cramped = *cr;
                    }
                    if let Some(sc) = scale_factor {
                        active_ctx.user_scale = *sc;
                    }
                    if let Some(paint) = ink {
                        active_ctx.ink = *paint;
                    }
                }
                SemanticKind::MathChoice { choices } => {
                    let c_idx = match active_ctx.style {
                        MathLevel::Disp => 0,
                        MathLevel::Inline => 1,
                        MathLevel::Script => 2,
                        MathLevel::SubScript => 3,
                    };
                    let chosen = &choices[c_idx];
                    let restore = Some((active_ctx.user_scale, active_ctx.ink));
                    match &chosen.node.kind {
                        SemanticKind::Row {
                            items: branch_items,
                            ..
                        } if !is_inline_math_row(&chosen.node) => {
                            stack.push(FlatSeqFrame {
                                slice: branch_items,
                                idx: 0,
                                base_rel_start: item_rel_start.saturating_add(chosen.rel_src_start),
                                restore_scale_ink: restore,
                            });
                        }
                        _ => {
                            stack.push(FlatSeqFrame {
                                slice: std::slice::from_ref(chosen),
                                idx: 0,
                                base_rel_start: item_rel_start,
                                restore_scale_ink: restore,
                            });
                        }
                    }
                }
                SemanticKind::Row {
                    items: sub_items, ..
                } if is_inline_math_row(&item.node) => {
                    flush_word(
                        &mut cur_word_parts,
                        &mut pending_space,
                        &mut pending_nobreak,
                        &mut raw_items,
                    );
                    let init_style = sub_items
                        .first()
                        .and_then(|first| match &first.node.kind {
                            SemanticKind::StyleChange { style: Some(s), .. } => Some(*s),
                            _ => None,
                        })
                        .unwrap_or(MathLevel::Inline);
                    let math_slice = if sub_items.is_empty() {
                        &[][..]
                    } else {
                        &sub_items[1..]
                    };
                    let math_ctx = TypesetCtx {
                        style: init_style,
                        cramped: false,
                        ..active_ctx
                    };
                    let (lead_items, segs) = self
                        .compose_open_inline_math(math_slice, item_rel_start, math_ctx)
                        .await;
                    if !lead_items.is_empty()
                        && !raw_items.is_empty()
                        && !matches!(raw_items.last(), Some(ParItem::ForcedBreak(_)))
                    {
                        let suppress_brk = std::mem::take(&mut pending_nobreak);
                        if let Some((sp_w, breakable)) = pending_space.take() {
                            raw_items.push(ParItem::Glue {
                                width: sp_w,
                                stretch: sp_w / 2,
                                shrink: sp_w / 3,
                                breakable: breakable && !suppress_brk,
                            });
                        }
                        for lead in lead_items {
                            match lead {
                                LeadMathItem::Penalty(p, rel) if p <= -10_000 => {
                                    pending_space = None;
                                    pending_nobreak = false;
                                    raw_items.push(ParItem::ForcedBreak(rel));
                                }
                                LeadMathItem::Penalty(p, _) if p >= 10_000 => {
                                    pending_nobreak = true;
                                }
                                LeadMathItem::Penalty(p, _) => {
                                    if !raw_items.is_empty()
                                        && !matches!(
                                            raw_items.last(),
                                            Some(ParItem::ForcedBreak(_))
                                        )
                                    {
                                        raw_items.push(ParItem::Penalty {
                                            penalty: p,
                                            pre_part: None,
                                        });
                                    }
                                }
                                LeadMathItem::Discretionary(part) => {
                                    if !raw_items.is_empty()
                                        && !matches!(
                                            raw_items.last(),
                                            Some(ParItem::ForcedBreak(_))
                                        )
                                    {
                                        raw_items.push(ParItem::Penalty {
                                            penalty: 50,
                                            pre_part: Some(part),
                                        });
                                    }
                                }
                                LeadMathItem::Glue(gw) => {
                                    if gw != 0
                                        && !raw_items.is_empty()
                                        && !matches!(
                                            raw_items.last(),
                                            Some(ParItem::ForcedBreak(_))
                                        )
                                    {
                                        raw_items.push(ParItem::Glue {
                                            width: gw,
                                            stretch: 0,
                                            shrink: 0,
                                            breakable: false,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    let n_segs = segs.len();
                    for (k, seg) in segs.into_iter().enumerate() {
                        let line = build_math_par_line(&seg.pieces, None, seg.fallback_rel);
                        let suppress_brk = std::mem::take(&mut pending_nobreak);
                        if let Some((sp_w, breakable)) = pending_space.take()
                            && !raw_items.is_empty()
                            && !matches!(raw_items.last(), Some(ParItem::ForcedBreak(_)))
                        {
                            raw_items.push(ParItem::Glue {
                                width: sp_w,
                                stretch: sp_w / 2,
                                shrink: sp_w / 3,
                                breakable: breakable && !suppress_brk,
                            });
                        }
                        raw_items.push(ParItem::Box(WordBox {
                            width: line.bounds.width,
                            ascent: line.bounds.ascent,
                            descent: line.bounds.descent,
                            parts: vec![WordPart {
                                rel_src_start: line.rel_src_start,
                                src_len: line.src_len,
                                bounds: line.bounds,
                                frame: line.frame,
                            }],
                        }));
                        if seg.penalty <= -10_000 {
                            pending_space = None;
                            pending_nobreak = false;
                            raw_items.push(ParItem::ForcedBreak(seg.fallback_rel));
                        } else if seg.penalty < 10_000 {
                            let pre_part = seg.pre_break.map(|(rs, sl, fr)| WordPart {
                                rel_src_start: rs,
                                src_len: sl,
                                bounds: fr.bounds,
                                frame: fr,
                            });
                            raw_items.push(ParItem::Penalty {
                                penalty: seg.penalty,
                                pre_part,
                            });
                        } else if k + 1 == n_segs && seg.penalty >= 10_000 {
                            // Note: explicit `\nobreak` at very end of `$...$` only sets
                            // `pending_nobreak` if `seg.explicit_end_nobreak` is true!
                            if seg.explicit_end_nobreak {
                                pending_nobreak = true;
                            }
                        }
                        if (k + 1 < n_segs || seg.glue_after != 0) && seg.penalty > -10_000 {
                            raw_items.push(ParItem::Glue {
                                width: seg.glue_after,
                                stretch: 0,
                                shrink: 0,
                                breakable: false,
                            });
                        }
                    }
                }
                SemanticKind::Row {
                    items: sub_items,
                    is_brace_scope,
                    ..
                } if !is_inline_math_row(&item.node) => {
                    let restore =
                        (*is_brace_scope).then_some((active_ctx.user_scale, active_ctx.ink));
                    stack.push(FlatSeqFrame {
                        slice: sub_items,
                        idx: 0,
                        base_rel_start: item_rel_start,
                        restore_scale_ink: restore,
                    });
                }
                SemanticKind::LineBreak => {
                    flush_word(
                        &mut cur_word_parts,
                        &mut pending_space,
                        &mut pending_nobreak,
                        &mut raw_items,
                    );
                    pending_space = None;
                    pending_nobreak = false;
                    raw_items.push(ParItem::ForcedBreak(item_rel_start));
                }
                SemanticKind::Penalty(p) => {
                    flush_word(
                        &mut cur_word_parts,
                        &mut pending_space,
                        &mut pending_nobreak,
                        &mut raw_items,
                    );
                    if *p <= -10_000 {
                        pending_space = None;
                        pending_nobreak = false;
                        raw_items.push(ParItem::ForcedBreak(item_rel_start));
                    } else if *p >= 10_000 {
                        if let Some((_, brk)) = &mut pending_space {
                            *brk = false;
                        }
                        pending_nobreak = true;
                    } else if !raw_items.is_empty()
                        && !matches!(raw_items.last(), Some(ParItem::ForcedBreak(_)))
                    {
                        raw_items.push(ParItem::Penalty {
                            penalty: *p,
                            pre_part: None,
                        });
                    }
                }
                SemanticKind::Discretionary(pre) => {
                    flush_word(
                        &mut cur_word_parts,
                        &mut pending_space,
                        &mut pending_nobreak,
                        &mut raw_items,
                    );
                    let disc_ctx = TypesetCtx {
                        style: MathLevel::Inline,
                        ..active_ctx
                    };
                    let pre_box = self.compose_cached(&pre.node, disc_ctx).await;
                    if !raw_items.is_empty()
                        && !matches!(raw_items.last(), Some(ParItem::ForcedBreak(_)))
                    {
                        raw_items.push(ParItem::Penalty {
                            penalty: 50,
                            pre_part: Some(WordPart {
                                rel_src_start: item_rel_start,
                                src_len: item.src_len,
                                bounds: pre_box.frame.bounds,
                                frame: pre_box.frame,
                            }),
                        });
                    }
                }
                SemanticKind::WordSpace { breakable } => {
                    flush_word(
                        &mut cur_word_parts,
                        &mut pending_space,
                        &mut pending_nobreak,
                        &mut raw_items,
                    );
                    self.record_char(' ');
                    let sp_adv = self
                        .font
                        .glyph(' ')
                        .map_or(ONE_EM / 4, |m| em_from_f32(m.advance));
                    let sp_w = em_mul(sp_adv, active_ctx.total_scale(&self.consts));
                    let can_break = *breakable
                        && !std::mem::take(&mut pending_nobreak)
                        && pending_space.is_none_or(|(_, b)| b);
                    pending_space = Some((sp_w, can_break));
                }
                _ => {
                    let cbox = self.compose_cached(&item.node, active_ctx).await;
                    cur_word_parts.push(WordPart {
                        rel_src_start: item_rel_start,
                        src_len: item.src_len,
                        bounds: cbox.frame.bounds,
                        frame: cbox.frame,
                    });
                }
            }
        }
        flush_word(
            &mut cur_word_parts,
            &mut pending_space,
            &mut pending_nobreak,
            &mut raw_items,
        );

        // Split on `ParItem::ForcedBreak` (`\\`, `\newline`, `\break`, `\cr`).
        let mut pieces: Vec<(Vec<ParItem>, u32)> = Vec::new();
        let mut cur_piece: Vec<ParItem> = Vec::new();
        let mut chunk_fallback_rel = body.rel_src_start;
        for it in raw_items {
            match it {
                ParItem::ForcedBreak(br_rel) => {
                    pieces.push((std::mem::take(&mut cur_piece), chunk_fallback_rel));
                    chunk_fallback_rel = br_rel;
                }
                other => cur_piece.push(other),
            }
        }
        pieces.push((cur_piece, chunk_fallback_rel));

        let mut stacked: Vec<StackedLine> = Vec::new();
        for (mut piece, fallback_rel) in pieces {
            let lead_non_box = piece
                .iter()
                .take_while(|i| !matches!(i, ParItem::Box(_)))
                .count();
            if lead_non_box > 0 {
                piece.drain(..lead_non_box);
            }
            while piece.last().is_some_and(|i| !matches!(i, ParItem::Box(_))) {
                piece.pop();
            }
            if piece.is_empty() {
                stacked.push(make_empty_stacked_line(fallback_rel));
                continue;
            }
            if let Some(tw) = target_w {
                stacked.extend(justify_par_piece(piece, tw, fallback_rel));
            } else {
                stacked.push(assemble_par_line(&piece, 0.0, None, fallback_rel));
            }
        }
        if stacked.is_empty() {
            stacked.push(make_empty_stacked_line(body.rel_src_start));
        }
        stacked
    }

    /// Collects raw math elements (`Atom`, `Penalty`, `Discretionary`) from `top_items`,
    /// flattening transparent (`!is_brace_scope`) `Row` scopes while keeping `{...}` subformulas intact.
    async fn collect_raw_math_elems(
        &self,
        top_items: &[SemanticItem],
        base_rel: u32,
        init_ctx: TypesetCtx,
    ) -> (Vec<RawMathElem>, EmUnit) {
        struct MathSeqFrame<'a> {
            slice: &'a [SemanticItem],
            idx: usize,
            base_rel_start: u32,
            restore_scale_ink: Option<(EmUnit, PaintToken)>,
        }

        let mut active_ctx = init_ctx;
        let mut non_script_next = false;
        let mut raw_elems: Vec<RawMathElem> = Vec::with_capacity(top_items.len());
        let mut stack: Vec<MathSeqFrame<'_>> = vec![MathSeqFrame {
            slice: top_items,
            idx: 0,
            base_rel_start: base_rel,
            restore_scale_ink: None,
        }];

        while let Some(top) = stack.last_mut() {
            if top.idx >= top.slice.len() {
                if let Some(finished) = stack.pop()
                    && let Some((saved_scale, saved_ink)) = finished.restore_scale_ink
                {
                    active_ctx.user_scale = saved_scale;
                    active_ctx.ink = saved_ink;
                }
                continue;
            }
            let item = &top.slice[top.idx];
            top.idx += 1;
            let item_rel_start = top.base_rel_start.saturating_add(item.rel_src_start);

            match &item.node.kind {
                SemanticKind::StyleChange {
                    style,
                    cramped,
                    scale_factor,
                    ink,
                    non_script,
                } => {
                    if let Some(s) = style {
                        active_ctx.style = *s;
                    }
                    if let Some(c) = cramped {
                        active_ctx.cramped = *c;
                    }
                    if let Some(sc) = scale_factor {
                        active_ctx.user_scale = *sc;
                    }
                    if let Some(paint) = ink {
                        active_ctx.ink = *paint;
                    }
                    non_script_next = *non_script;
                    continue;
                }
                SemanticKind::Row {
                    items: sub_items,
                    is_brace_scope: false,
                    ..
                } => {
                    let restore = Some((active_ctx.user_scale, active_ctx.ink));
                    stack.push(MathSeqFrame {
                        slice: sub_items,
                        idx: 0,
                        base_rel_start: item_rel_start,
                        restore_scale_ink: restore,
                    });
                    continue;
                }
                SemanticKind::MathChoice { choices } => {
                    let c_idx = match active_ctx.style {
                        MathLevel::Disp => 0,
                        MathLevel::Inline => 1,
                        MathLevel::Script => 2,
                        MathLevel::SubScript => 3,
                    };
                    let chosen = &choices[c_idx];
                    let restore = Some((active_ctx.user_scale, active_ctx.ink));
                    match &chosen.node.kind {
                        SemanticKind::Row {
                            items: branch_items,
                            ..
                        } => {
                            stack.push(MathSeqFrame {
                                slice: branch_items,
                                idx: 0,
                                base_rel_start: item_rel_start.saturating_add(chosen.rel_src_start),
                                restore_scale_ink: restore,
                            });
                        }
                        _ => {
                            stack.push(MathSeqFrame {
                                slice: std::slice::from_ref(chosen),
                                idx: 0,
                                base_rel_start: item_rel_start,
                                restore_scale_ink: restore,
                            });
                        }
                    }
                    continue;
                }
                SemanticKind::LineBreak => {
                    non_script_next = false;
                    raw_elems.push(RawMathElem::Penalty(-10_000, item_rel_start));
                    continue;
                }
                SemanticKind::Penalty(p) => {
                    non_script_next = false;
                    raw_elems.push(RawMathElem::Penalty(*p, item_rel_start));
                    continue;
                }
                SemanticKind::Discretionary(pre) => {
                    non_script_next = false;
                    let disc_ctx = TypesetCtx {
                        style: MathLevel::Inline,
                        ..active_ctx
                    };
                    let pre_box = self.compose_cached(&pre.node, disc_ctx).await;
                    raw_elems.push(RawMathElem::Discretionary {
                        abs_rel_start: item_rel_start,
                        src_len: item.src_len,
                        frame: pre_box.frame,
                    });
                    continue;
                }
                _ => {}
            }

            let is_glue = matches!(
                item.node.kind,
                SemanticKind::Kern(_) | SemanticKind::WordSpace { .. }
            );
            let drop_in_script = std::mem::take(&mut non_script_next)
                && is_glue
                && matches!(active_ctx.style, MathLevel::Script | MathLevel::SubScript);
            if drop_in_script {
                continue;
            }

            let cbox = self.compose_cached(&item.node, active_ctx).await;
            raw_elems.push(RawMathElem::Atom {
                abs_rel_start: item_rel_start,
                src_len: item.src_len,
                cbox,
                is_glue,
                style_at: active_ctx.style,
                scale_at: active_ctx.total_scale(&self.consts),
            });
        }

        (raw_elems, active_ctx.user_scale)
    }

    /// Composes an inline `$...$` math run inside a text paragraph (`open = true`),
    /// returning any leading breaks/penalties/glue preceding the first math atom plus
    /// the open breakable math segments.
    async fn compose_open_inline_math(
        &self,
        top_items: &[SemanticItem],
        base_rel: u32,
        init_ctx: TypesetCtx,
    ) -> (Vec<LeadMathItem>, Vec<MathParSeg>) {
        let (mut raw_elems, _) = self
            .collect_raw_math_elems(top_items, base_rel, init_ctx)
            .await;
        if raw_elems.is_empty() {
            return (Vec::new(), Vec::new());
        }

        let first_atom = raw_elems
            .iter()
            .position(|el| matches!(el, RawMathElem::Atom { is_glue: false, .. }))
            .unwrap_or(raw_elems.len());
        let has_lead_break = raw_elems[..first_atom].iter().any(|el| {
            matches!(
                el,
                RawMathElem::Penalty(..) | RawMathElem::Discretionary { .. }
            )
        });

        let mut lead_items = Vec::new();
        if has_lead_break {
            for el in raw_elems.drain(..first_atom) {
                match el {
                    RawMathElem::Atom { cbox, .. } => {
                        lead_items.push(LeadMathItem::Glue(cbox.frame.bounds.width));
                    }
                    RawMathElem::Penalty(p, rel) => {
                        lead_items.push(LeadMathItem::Penalty(p, rel));
                    }
                    RawMathElem::Discretionary {
                        abs_rel_start,
                        src_len,
                        frame,
                    } => {
                        lead_items.push(LeadMathItem::Discretionary(WordPart {
                            rel_src_start: abs_rel_start,
                            src_len,
                            bounds: frame.bounds,
                            frame,
                        }));
                    }
                }
            }
        }

        if raw_elems.is_empty() {
            return (lead_items, Vec::new());
        }

        let explicit_end_nobreak = matches!(
            raw_elems.last(),
            Some(RawMathElem::Penalty(p, _)) if *p >= 10_000
        );
        let flat_elems = flat_elems_from_raw(raw_elems);
        let mut segs = build_math_par_segs_from_flat(flat_elems, base_rel, true);
        if explicit_end_nobreak && let Some(last) = segs.last_mut() {
            last.explicit_end_nobreak = true;
        }
        (lead_items, segs)
    }

    /// Composes a math `\vbox{\hsize=...}` / `\vtop{\hsize=...}` paragraph using TeX's
    /// inline break rules (`Rel`, `Bin`, explicit `Penalty`, `Discretionary` `\*`, and
    /// discardable glue) + Knuth-Plass ragged-right paragraph DP (`linebreak.rs::paragraph`),
    /// returning `(stacked_lines, end_user_scale)`.
    async fn compose_math_par_lines(
        &self,
        body: &SemanticItem,
        target_w: Option<EmUnit>,
        init_ctx: TypesetCtx,
    ) -> (Vec<StackedLine>, EmUnit) {
        let top_items: &[SemanticItem] = match &body.node.kind {
            SemanticKind::Row { items, .. } => items,
            _ => std::slice::from_ref(body),
        };
        let base_rel = match &body.node.kind {
            SemanticKind::Row { .. } => body.rel_src_start,
            _ => 0,
        };

        let (raw_elems, end_user_scale) = self
            .collect_raw_math_elems(top_items, base_rel, init_ctx)
            .await;
        if raw_elems.is_empty() {
            return (vec![make_empty_stacked_line(base_rel)], end_user_scale);
        }

        let flat_elems = flat_elems_from_raw(raw_elems);

        // If there is no `target_w`, only forced breaks (`<= -10_000`) split lines, preserving empty lines around `\\`.
        let Some(tw) = target_w else {
            let mut lines = Vec::new();
            let mut cur_pieces: Vec<MathParPiece> = Vec::new();
            let mut fb_rel = base_rel;
            for item in flat_elems {
                match item {
                    Ok(p) => cur_pieces.push(p),
                    Err((pen, _, br_rel)) if pen <= -10_000 => {
                        let non_disc_start = if lines.is_empty() {
                            0
                        } else {
                            cur_pieces.iter().take_while(|p| p.discardable).count()
                        };
                        if non_disc_start > 0 {
                            cur_pieces.drain(..non_disc_start);
                        }
                        lines.push(build_math_par_line(&cur_pieces, None, fb_rel));
                        cur_pieces.clear();
                        fb_rel = br_rel;
                    }
                    Err(_) => {}
                }
            }
            let non_disc_start = if lines.is_empty() {
                0
            } else {
                cur_pieces.iter().take_while(|p| p.discardable).count()
            };
            if non_disc_start > 0 {
                cur_pieces.drain(..non_disc_start);
            }
            lines.push(build_math_par_line(&cur_pieces, None, fb_rel));
            return (lines, end_user_scale);
        };

        let segments = build_math_par_segs_from_flat(flat_elems, base_rel, false);

        let m = segments.len();
        if m == 0 {
            return (vec![make_empty_stacked_line(base_rel)], end_user_scale);
        }

        // Prefix positions `xs[i]` in `i64` fixed-point so candidate widths are `O(1)`!
        let mut xs: Vec<i64> = Vec::with_capacity(m);
        let mut at_x: i64 = 0;
        for seg in &segments {
            xs.push(at_x);
            at_x += i64::from(seg.width) + i64::from(seg.glue_after);
        }
        let natural_i64 =
            |s: usize, e: usize| -> i64 { xs[e - 1] + i64::from(segments[e - 1].width) - xs[s] };
        let pre_w_i64 = |e: usize| -> i64 {
            if e < m {
                segments[e - 1]
                    .pre_break
                    .as_ref()
                    .map_or(0, |(_, _, f)| i64::from(f.bounds.width))
            } else {
                0
            }
        };
        let hyphenated = |e: usize| e > 0 && e < m && segments[e - 1].pre_break.is_some();

        let tw_i64 = i64::from(tw);
        let tw_f = em_to_f32(tw);
        const LINE_PEN: f32 = 10.0;
        const RAGGED_STR: f32 = 2.0;
        const DOUBLE_HYPH: f64 = 10_000.0;
        const FINAL_HYPH: f64 = 5_000.0;

        let mut best: Vec<(f64, usize)> = vec![(f64::INFINITY, 0); m + 1];
        best[0] = (0.0, 0);
        for s in 0..m {
            let base = best[s].0;
            if !base.is_finite() {
                continue;
            }
            for e in (s + 1)..=m {
                let last = e == m;
                let penalty = if last { 0 } else { segments[e - 1].penalty };
                let nat = natural_i64(s, e);
                let w_tot = nat + pre_w_i64(e);
                let slack = tw_f - (w_tot as f32 / (ONE_EM as f32));
                let badness = if last || slack < 0.0 {
                    0.0
                } else {
                    (100.0 * (slack / RAGGED_STR).powi(3)).min(10_000.0)
                };
                let mut demerits = f64::from((LINE_PEN + badness).powi(2));
                let p = f64::from(penalty);
                if penalty > -10_000 {
                    demerits += if penalty >= 0 { p * p } else { -p * p };
                }
                if hyphenated(s) && hyphenated(e) {
                    demerits += DOUBLE_HYPH;
                }
                if hyphenated(s) && last {
                    demerits += FINAL_HYPH;
                }
                if slack < 0.0 {
                    demerits += 1e9 * f64::from(-slack);
                }
                if base + demerits < best[e].0 {
                    best[e] = (base + demerits, s);
                }
                if nat > tw_i64 || (!last && penalty <= -10_000) {
                    break;
                }
            }
        }

        let mut cuts = vec![m];
        let mut cur_e = m;
        while cur_e > 0 {
            cur_e = best[cur_e].1;
            cuts.push(cur_e);
        }
        cuts.reverse();

        let mut out_lines = Vec::with_capacity(cuts.len().saturating_sub(1));
        for win in cuts.windows(2) {
            let (s_idx, e_idx) = (win[0], win[1]);
            let mut line_pieces: Vec<MathParPiece> = Vec::new();
            for k in s_idx..e_idx {
                let extra_glue = if k > s_idx {
                    segments[k - 1].glue_after
                } else {
                    0
                };
                for (pi, p) in segments[k].pieces.iter().enumerate() {
                    line_pieces.push(MathParPiece {
                        abs_rel_start: p.abs_rel_start,
                        src_len: p.src_len,
                        frame: Arc::clone(&p.frame),
                        space_before: if pi == 0 && k > s_idx {
                            extra_glue
                        } else {
                            p.space_before
                        },
                        first_class: p.first_class,
                        last_class: p.last_class,
                        discardable: p.discardable,
                    });
                }
            }
            let pre_opt = if e_idx < m {
                segments[e_idx - 1].pre_break.clone()
            } else {
                None
            };
            out_lines.push(build_math_par_line(
                &line_pieces,
                pre_opt,
                segments[s_idx].fallback_rel,
            ));
        }

        if out_lines.is_empty() {
            out_lines.push(make_empty_stacked_line(base_rel));
        }
        (out_lines, end_user_scale)
    }

    // ========================================================================
    // References (`\ref`, `\eqref`), Display Delimiters, & `bussproofs`
    // ========================================================================

    async fn compose_ref(
        &self,
        src_len: u32,
        label: &str,
        eq_form: Option<&TagFormSpec>,
        env_snapshot: &MacroEnv,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let outer = self.in_reference.replace(true);
        let known = if !outer {
            self.labels
                .own
                .and_then(|m| m.get(label))
                .or_else(|| self.labels.host.and_then(|m| m.get(label)))
                .map(String::as_str)
        } else {
            None
        };
        if known.is_none() && !outer {
            self.missing_labels.borrow_mut().insert(label.to_string());
        }

        let ref_ctx = TypesetCtx {
            style: if ctx.style == MathLevel::Disp {
                MathLevel::Inline
            } else {
                ctx.style
            },
            ..ctx
        };

        let inner_frame = match (known, eq_form) {
            (Some(tag_str), Some(form)) => {
                let mid = crate::semantic::packages::lower_text_fragment(
                    tag_str,
                    &form.format,
                    env_snapshot,
                );
                self.compose_three_parts(&form.left.node, &mid, &form.right.node, src_len, ref_ctx)
                    .await
            }
            (Some(tag_str), None) => {
                let mid = crate::semantic::packages::lower_text_fragment(tag_str, "", env_snapshot);
                let b = self.compose_cached(&mid, ref_ctx).await;
                rebind_frame_span((*b.frame).clone(), src_len)
            }
            (None, _) => {
                let qmarks = crate::semantic::packages::lower_plain_text_symbols(
                    "???",
                    FontChoice::Roman,
                    false,
                );
                let b = self.compose_cached(&qmarks, ref_ctx).await;
                rebind_frame_span((*b.frame).clone(), src_len)
            }
        };

        self.in_reference.set(outer);

        let bounds = inner_frame.bounds;
        let ref_frame = Arc::new(Frame {
            role: FrameRole::TextRun,
            bounds,
            ink: ref_ctx.ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len,
                content: IrElement::SubFrame(Arc::new(inner_frame)),
            }]),
        });

        if !outer {
            self.frame_links.borrow_mut().record(
                Arc::clone(&ref_frame),
                LinkArea {
                    label: label.to_string(),
                    defined: known.is_some(),
                    u: 0,
                    v: 0,
                    width: bounds.width,
                    ascent: bounds.ascent,
                    descent: bounds.descent,
                },
            );
        }

        ComposedBox {
            frame: ref_frame,
            first_class: SemAtomClass::Ord,
            last_class: SemAtomClass::Ord,
            italic_corr: 0,
            accent_attach: bounds.width / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_three_parts(
        &self,
        left: &Arc<SemanticNode>,
        mid: &Arc<SemanticNode>,
        right: &Arc<SemanticNode>,
        src_len: u32,
        ctx: TypesetCtx,
    ) -> Frame {
        let mut cur_u: EmUnit = 0;
        let mut asc: EmUnit = 0;
        let mut desc: EmUnit = 0;
        let mut children = Vec::with_capacity(3);
        for part in [left, mid, right] {
            let b = self.compose_cached(part, ctx).await;
            let fb = b.frame.bounds;
            asc = asc.max(fb.ascent);
            desc = desc.max(fb.descent);
            let rebound = rebind_frame_span((*b.frame).clone(), src_len);
            if !rebound.items.is_empty()
                || rebound.surface.is_explicit()
                || rebound.border.is_some()
            {
                children.push(ChildItem {
                    du: cur_u,
                    dv: 0,
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::SubFrame(Arc::new(rebound)),
                });
            }
            cur_u = em_add(cur_u, fb.width);
        }
        Frame {
            role: FrameRole::TextRun,
            bounds: Bounds::new(cur_u, asc, desc),
            ink: ctx.ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: children.into(),
        }
    }

    fn compose_display_delimiter(
        &self,
        src_len: u32,
        delim: Option<char>,
        open: bool,
        numcases: bool,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let s = ctx.total_scale(&self.consts);
        let axis = em_mul(self.consts.axis_height, s);
        let (h, d) = self.display_extent.get().unwrap_or((0, 0));

        if numcases {
            let min_h = em_mul(em_from_f32(1.5), ctx.user_scale);
            let total = em_add(h, d).max(min_h);
            let target = em_ratio(total, 901, 1000).max(em_sub(total, 5 * ONE_PT));
            let brace = build_vertical_delimiter(
                self.font,
                &self.consts,
                delim,
                target,
                s,
                PaintToken::Inherit,
            );
            let thin = em_mul(em_ratio(ONE_EM, 3, 18), s);
            let inner = em_add(brace.bounds.width, thin);
            let width = ctx.user_scale;
            let asc = brace.bounds.ascent.max(em_add(total / 2, axis));
            let desc = brace.bounds.descent.max(em_sub(total / 2, axis));
            let du = em_sub(width, inner) / 2;
            let rebound = rebind_frame_span(brace, src_len);
            let items: Arc<[ChildItem]> = if rebound.items.is_empty() {
                Arc::from(&[][..])
            } else {
                Arc::from([ChildItem {
                    du,
                    dv: 0,
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::SubFrame(Arc::new(rebound)),
                }])
            };
            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Delimited,
                    bounds: Bounds::new(width, asc, desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items,
                }),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: width / 2,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        // `empheq`: `\delimiterfactor 950`, `\delimitershortfall 1pt`, `-3mu` thinmuskip kern.
        let delta = em_sub(h, axis).max(em_add(d, axis)).max(0);
        let two_delta = em_add(delta, delta);
        let target = em_ratio(two_delta, 950, 1000).max(em_sub(two_delta, ONE_PT));
        let b = build_vertical_delimiter(
            self.font,
            &self.consts,
            delim,
            target,
            s,
            PaintToken::Inherit,
        );
        let thin = em_mul(em_ratio(ONE_EM, 3, 18), s);
        let width = em_sub(b.bounds.width, thin).max(0);
        let asc = b.bounds.ascent.max(h);
        let desc = b.bounds.descent.max(d);
        let du = if open { 0 } else { -thin };
        let rebound = rebind_frame_span(b, src_len);
        let items: Arc<[ChildItem]> = if rebound.items.is_empty() {
            Arc::from(&[][..])
        } else {
            Arc::from([ChildItem {
                du,
                dv: 0,
                rel_src_start: 0,
                src_len,
                content: IrElement::SubFrame(Arc::new(rebound)),
            }])
        };
        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Delimited,
                bounds: Bounds::new(width, asc, desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items,
            }),
            first_class: SemAtomClass::Inner,
            last_class: SemAtomClass::Inner,
            italic_corr: 0,
            accent_attach: width / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_proof_tree(&self, proofs: &[SemanticItem], ctx: TypesetCtx) -> ComposedBox {
        let s = ctx.total_scale(&self.consts);
        let hyp_sep = em_mul(em_from_f32(1.4454), s);
        let disp_raise = em_mul(em_from_f32(0.3), s);

        let mut cur_u: EmUnit = 0;
        let mut max_asc: EmUnit = 0;
        let mut max_desc: EmUnit = 0;
        let mut children = Vec::with_capacity(proofs.len());

        for (i, item) in proofs.iter().enumerate() {
            if i > 0 {
                cur_u = em_add(cur_u, hyp_sep);
            }
            let pb = self.compose_proof(&item.node, ctx).await;
            let fb = pb.frame.bounds;
            let raise_v = em_sub(disp_raise, fb.ascent / 2);
            max_asc = max_asc.max(em_add(fb.ascent, raise_v));
            max_desc = max_desc.max(em_sub(fb.descent, raise_v));
            children.push(ChildItem {
                du: cur_u,
                dv: raise_v,
                rel_src_start: item.rel_src_start,
                src_len: item.src_len,
                content: IrElement::SubFrame(pb.frame),
            });
            cur_u = em_add(cur_u, fb.width);
        }

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::GroupScope,
                bounds: Bounds::new(cur_u, max_asc, max_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            first_class: SemAtomClass::Ord,
            last_class: SemAtomClass::Ord,
            italic_corr: 0,
            accent_attach: cur_u / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    async fn compose_proof(&self, node: &Arc<SemanticNode>, ctx: TypesetCtx) -> ProofBox {
        self.calls
            .call_with(|out| compose_proof_frame(self, node, ctx, out))
            .await
    }

    async fn compose_proof_formula(&self, node: &Arc<SemanticNode>, ctx: TypesetCtx) -> ProofBox {
        let s = ctx.total_scale(&self.consts);
        let overhang = em_mul(em_from_f32(0.4), s);
        let (inner_frame, center) = match &node.kind {
            SemanticKind::Sequent { parts } => {
                let (f, split) = self.compose_sequent_parts(parts, ctx).await;
                (f, em_add(split, overhang))
            }
            _ => {
                let b = self.compose_cached(node, ctx).await;
                let w_plus = em_add(b.frame.bounds.width, em_add(overhang, overhang));
                (b.frame, em_add(w_plus / 2, overhang))
            }
        };
        let fb = inner_frame.bounds;
        let width = em_add(fb.width, em_add(overhang, overhang));
        let out_frame = Arc::new(Frame {
            role: FrameRole::GroupScope,
            bounds: Bounds::new(width, fb.ascent, fb.descent),
            ink: ctx.ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: overhang,
                dv: 0,
                rel_src_start: 0,
                src_len: node.src_len,
                content: IrElement::SubFrame(inner_frame),
            }]),
        });
        ProofBox {
            frame: out_frame,
            start: 0,
            end: width,
            center,
        }
    }

    async fn compose_sequent_parts(
        &self,
        parts: &[SemanticItem; 3],
        ctx: TypesetCtx,
    ) -> (Arc<Frame>, EmUnit) {
        let [left, center, right] = parts;
        let ord_wrap = |it: &SemanticItem| SemanticItem {
            rel_src_start: it.rel_src_start,
            src_len: it.src_len,
            node: Arc::new(SemanticNode::new(
                it.src_len,
                SemanticKind::ClassOverride {
                    class: SemAtomClass::Ord,
                    body: it.clone(),
                },
            )),
        };
        let empty_ord = SemanticItem {
            rel_src_start: center.rel_src_start.saturating_add(center.src_len),
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::ClassOverride {
                    class: SemAtomClass::Ord,
                    body: SemanticItem {
                        rel_src_start: 0,
                        src_len: 0,
                        node: Arc::new(SemanticNode::new(
                            0,
                            SemanticKind::Row {
                                items: Arc::from(&[][..]),
                                is_brace_scope: false,
                                edit_zone: false,
                            },
                        )),
                    },
                },
            )),
        };
        let seq_a = [ord_wrap(left), center.clone(), empty_ord];
        let box_a = self
            .compose_row_sequence(&seq_a, FrameRole::Row, false, false, ctx, false)
            .await;
        let box_b = self.compose_cached(&right.node, ctx).await;
        let split = box_a.frame.bounds.width;
        let tot_w = em_add(split, box_b.frame.bounds.width);
        let asc = box_a.frame.bounds.ascent.max(box_b.frame.bounds.ascent);
        let desc = box_a.frame.bounds.descent.max(box_b.frame.bounds.descent);
        let frame = Arc::new(Frame {
            role: FrameRole::Row,
            bounds: Bounds::new(tot_w, asc, desc),
            ink: ctx.ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([
                ChildItem {
                    du: 0,
                    dv: 0,
                    rel_src_start: 0,
                    src_len: center.rel_src_start.saturating_add(center.src_len),
                    content: IrElement::SubFrame(box_a.frame),
                },
                ChildItem {
                    du: split,
                    dv: 0,
                    rel_src_start: right.rel_src_start,
                    src_len: right.src_len,
                    content: IrElement::SubFrame(box_b.frame),
                },
            ]),
        });
        (frame, split)
    }

    async fn compose_inference_proof(
        &self,
        src_len: u32,
        inf: &InferenceSpec,
        ctx: TypesetCtx,
    ) -> ProofBox {
        let s = ctx.total_scale(&self.consts);
        let top = inf.root_at_top;
        let mut conclusion = self.compose_proof_formula(&inf.conclusion.node, ctx).await;
        let mut hyps = self.compose_hypotheses(&inf.premises, top, ctx).await;
        if inf.premises.len() > 1 {
            let conc_mid = em_add(conclusion.start, conclusion.end) / 2;
            hyps.center = em_add(hyps.center, em_sub(conclusion.center, conc_mid));
        }
        if hyps.center < conclusion.center {
            hyps.kern(em_sub(conclusion.center, hyps.center));
        } else if conclusion.center < hyps.center {
            conclusion.kern(em_sub(hyps.center, conclusion.center));
        }
        let mut start = hyps.start.min(conclusion.start);
        let mut end = hyps.end.max(conclusion.end);

        let left_lbl = match &inf.left {
            Some(it) => Some((
                it.rel_src_start,
                it.src_len,
                self.compose_cached(&it.node, ctx).await.frame,
            )),
            None => None,
        };
        let right_lbl = match &inf.right {
            Some(it) => Some((
                it.rel_src_start,
                it.src_len,
                self.compose_cached(&it.node, ctx).await.frame,
            )),
            None => None,
        };
        let spacing = em_mul(em_from_f32(0.3), s);
        let ll = left_lbl
            .as_ref()
            .map_or(0, |(_, _, f)| em_add(f.bounds.width, spacing));
        if start < ll {
            let d = em_sub(ll, start);
            hyps.kern(d);
            conclusion.kern(d);
            start = em_add(start, d);
            end = em_add(end, d);
        }

        let score = self.compose_score(inf.line, em_sub(end, start).max(0), src_len, ctx);
        let (labeled_frame, labeled_asc, labeled_desc) =
            self.compose_score_labels(score, (start, ll), (left_lbl, right_lbl), spacing, ctx);

        let gap = em_mul(em_from_f32(0.2), s);
        let (first, last) = if top {
            (conclusion.frame, hyps.frame)
        } else {
            (hyps.frame, conclusion.frame)
        };
        let first_desc = first.bounds.descent;
        let score_top = em_add(first_desc, gap);
        let score_baseline = em_add(score_top, labeled_asc);
        let last_baseline = em_add(
            em_add(score_baseline, labeled_desc),
            em_add(gap, last.bounds.ascent),
        );
        let tot_w = first
            .bounds
            .width
            .max(labeled_frame.bounds.width)
            .max(last.bounds.width);
        let tot_asc = em_add(first.bounds.ascent, last_baseline);
        let tot_desc = last.bounds.descent;

        let out_frame = Arc::new(Frame {
            role: FrameRole::GroupScope,
            bounds: Bounds::new(tot_w, tot_asc, tot_desc),
            ink: ctx.ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([
                ChildItem {
                    du: 0,
                    dv: last_baseline,
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::SubFrame(first),
                },
                ChildItem {
                    du: 0,
                    dv: em_sub(last_baseline, score_baseline),
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::SubFrame(labeled_frame),
                },
                ChildItem {
                    du: 0,
                    dv: 0,
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::SubFrame(last),
                },
            ]),
        });
        ProofBox {
            frame: out_frame,
            start: conclusion.start,
            end: conclusion.end,
            center: conclusion.center,
        }
    }

    async fn compose_hypotheses(
        &self,
        premises: &[SemanticItem],
        top: bool,
        ctx: TypesetCtx,
    ) -> ProofBox {
        if let [premise] = premises {
            return self.compose_proof(&premise.node, ctx).await;
        }
        let sep = em_mul(em_from_f32(1.4454), ctx.total_scale(&self.consts));
        let mut cur_u: EmUnit = 0;
        let mut max_asc: EmUnit = 0;
        let mut max_desc: EmUnit = 0;
        let (mut start, mut end, mut center) = (0, 0, 0);
        let mut children = Vec::with_capacity(premises.len());

        for (i, premise) in premises.iter().enumerate() {
            let p = self.compose_proof(&premise.node, ctx).await;
            if i > 0 {
                cur_u = em_add(cur_u, sep);
            }
            let x = cur_u;
            if i == 0 {
                start = p.start;
                center = p.center;
            }
            end = em_add(x, p.end);
            let fb = p.frame.bounds;
            let dv = if top { -fb.ascent } else { 0 };
            max_asc = max_asc.max(em_add(fb.ascent, dv));
            max_desc = max_desc.max(em_sub(fb.descent, dv));
            cur_u = em_add(cur_u, fb.width);
            children.push(ChildItem {
                du: x,
                dv,
                rel_src_start: premise.rel_src_start,
                src_len: premise.src_len,
                content: IrElement::SubFrame(p.frame),
            });
        }
        if premises.len() > 1 {
            center = em_add(start, end) / 2;
        }
        ProofBox {
            frame: Arc::new(Frame {
                role: FrameRole::GroupScope,
                bounds: Bounds::new(cur_u, max_asc, max_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            start,
            end,
            center,
        }
    }

    fn compose_score(
        &self,
        line: ProofLineSpec,
        width: EmUnit,
        src_len: u32,
        ctx: TypesetCtx,
    ) -> Arc<Frame> {
        let s = ctx.total_scale(&self.consts);
        let t = em_mul(em_from_f32(0.04), s).max(1);
        match line {
            ProofLineSpec::None => Arc::new(Frame {
                role: FrameRole::Row,
                bounds: Bounds::new(0, em_mul(em_from_f32(0.1), s), 0),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: Arc::from(&[][..]),
            }),
            ProofLineSpec::Solid => Arc::new(Frame {
                role: FrameRole::Row,
                bounds: Bounds::new(width, t, 0),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: if width > 0 {
                    Arc::from([ChildItem {
                        du: 0,
                        dv: 0,
                        rel_src_start: 0,
                        src_len,
                        content: IrElement::RuleBar {
                            width,
                            thickness: t,
                            ink: PaintToken::Inherit,
                        },
                    }])
                } else {
                    Arc::from(&[][..])
                },
            }),
            ProofLineSpec::Double => {
                let raise = em_mul(em_from_f32(0.2), s);
                let items: Arc<[ChildItem]> = if width > 0 {
                    Arc::from([
                        ChildItem {
                            du: 0,
                            dv: 0,
                            rel_src_start: 0,
                            src_len,
                            content: IrElement::RuleBar {
                                width,
                                thickness: t,
                                ink: PaintToken::Inherit,
                            },
                        },
                        ChildItem {
                            du: 0,
                            dv: raise,
                            rel_src_start: 0,
                            src_len,
                            content: IrElement::RuleBar {
                                width,
                                thickness: t,
                                ink: PaintToken::Inherit,
                            },
                        },
                    ])
                } else {
                    Arc::from(&[][..])
                };
                Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::new(width, em_add(t, raise), 0),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items,
                })
            }
            ProofLineSpec::Dashed => {
                let dash_box = em_mul(em_from_f32(0.796_68), s);
                let dash = em_mul(em_from_f32(0.398_34), s);
                let pad = em_sub(dash_box, dash) / 2;
                let children: Vec<ChildItem> = xleaders_positions(width, dash_box)
                    .into_iter()
                    .map(|x| ChildItem {
                        du: em_add(x, pad),
                        dv: 0,
                        rel_src_start: 0,
                        src_len,
                        content: IrElement::RuleBar {
                            width: dash,
                            thickness: t,
                            ink: PaintToken::Inherit,
                        },
                    })
                    .collect();
                Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::new(width, t, 0),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: children.into(),
                })
            }
            ProofLineSpec::Dotted => {
                self.record_char('.');
                let dot =
                    self.resolve_char('.', '.', FontChoice::Roman, false, false, ctx.style, s);
                let dot_box = em_mul(em_from_f32(0.4), s);
                let pad = em_sub(dot_box, dot.bounds.width) / 2;
                let children: Vec<ChildItem> = xleaders_positions(width, dot_box)
                    .into_iter()
                    .map(|x| ChildItem {
                        du: em_add(x, pad),
                        dv: 0,
                        rel_src_start: 0,
                        src_len,
                        content: IrElement::CharAtom {
                            slot: dot.slot,
                            shape_id: dot.shape_id,
                            scale: s,
                            codepoint: dot.codepoint,
                            ink_start: dot.ink_start,
                            ink_end: dot.ink_end,
                            ink: PaintToken::Inherit,
                            bounds: dot.bounds,
                        },
                    })
                    .collect();
                Arc::new(Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::new(width, dot.bounds.ascent, dot.bounds.descent),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: children.into(),
                })
            }
        }
    }

    fn compose_score_labels(
        &self,
        score: Arc<Frame>,
        (start, ll): (EmUnit, EmUnit),
        (left, right): (SpannedFrameOpt, SpannedFrameOpt),
        spacing: EmUnit,
        ctx: TypesetCtx,
    ) -> (Arc<Frame>, EmUnit, EmUnit) {
        let height = score.bounds.ascent;
        let depth = score.bounds.descent;
        let mut tot_w = em_add(start, score.bounds.width);
        let mut children = Vec::with_capacity(3);
        let raise_v = |b: Bounds| -> EmUnit {
            em_sub(em_sub(height, depth), em_sub(b.ascent, b.descent)) / 2
        };

        if let Some((rs, sl, lf)) = left {
            let dv = raise_v(lf.bounds);
            children.push(ChildItem {
                du: em_sub(start, ll),
                dv,
                rel_src_start: rs,
                src_len: sl,
                content: IrElement::SubFrame(lf),
            });
        }
        let x_after = tot_w;
        children.push(ChildItem {
            du: start,
            dv: 0,
            rel_src_start: 0,
            src_len: 0,
            content: IrElement::SubFrame(score),
        });
        if let Some((rs, sl, rf)) = right {
            let dv = raise_v(rf.bounds);
            tot_w = em_add(em_add(x_after, spacing), rf.bounds.width);
            children.push(ChildItem {
                du: em_add(x_after, spacing),
                dv,
                rel_src_start: rs,
                src_len: sl,
                content: IrElement::SubFrame(rf),
            });
        }
        (
            Arc::new(Frame {
                role: FrameRole::GroupScope,
                bounds: Bounds::new(tot_w, height, depth),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            height,
            depth,
        )
    }
}

struct MathParPiece {
    abs_rel_start: u32,
    src_len: u32,
    frame: Arc<Frame>,
    space_before: EmUnit,
    first_class: Option<SemAtomClass>,
    last_class: Option<SemAtomClass>,
    discardable: bool,
}

fn build_math_par_line(
    pieces: &[MathParPiece],
    pre_break: Option<(u32, u32, Arc<Frame>)>,
    fallback_rel: u32,
) -> StackedLine {
    let mut min_rel = u32::MAX;
    let mut max_end = 0u32;
    let mut max_asc: EmUnit = 0;
    let mut max_desc: EmUnit = 0;
    let mut cur_u: EmUnit = 0;
    let mut placed: Vec<(EmUnit, u32, u32, Arc<Frame>)> = Vec::with_capacity(pieces.len() + 1);

    for (i, p) in pieces.iter().enumerate() {
        if i > 0 {
            cur_u = em_add(cur_u, p.space_before);
        }
        let s = p.abs_rel_start;
        let l = p.src_len;
        min_rel = min_rel.min(s);
        max_end = max_end.max(s.saturating_add(l));
        let fb = p.frame.bounds;
        max_asc = max_asc.max(fb.ascent);
        max_desc = max_desc.max(fb.descent);
        if !p.discardable {
            placed.push((cur_u, s, l, Arc::clone(&p.frame)));
        }
        cur_u = em_add(cur_u, fb.width);
    }
    if let Some((ps, pl, pf)) = pre_break {
        min_rel = min_rel.min(ps);
        max_end = max_end.max(ps.saturating_add(pl));
        let fb = pf.bounds;
        max_asc = max_asc.max(fb.ascent);
        max_desc = max_desc.max(fb.descent);
        placed.push((cur_u, ps, pl, pf));
        cur_u = em_add(cur_u, fb.width);
    }

    if min_rel == u32::MAX {
        return make_empty_stacked_line(fallback_rel);
    }

    let children: Vec<ChildItem> = placed
        .into_iter()
        .map(|(du, s, l, f)| ChildItem {
            du,
            dv: 0,
            rel_src_start: s.saturating_sub(min_rel),
            src_len: l,
            content: IrElement::SubFrame(f),
        })
        .collect();

    let bounds = Bounds::new(cur_u, max_asc, max_desc);
    StackedLine {
        frame: Arc::new(Frame {
            role: FrameRole::Row,
            bounds,
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: true,
            items: children.into(),
        }),
        bounds,
        rel_src_start: min_rel,
        src_len: max_end.saturating_sub(min_rel),
    }
}

struct StackedLine {
    frame: Arc<Frame>,
    bounds: Bounds,
    rel_src_start: u32,
    src_len: u32,
}

struct WordPart {
    rel_src_start: u32,
    src_len: u32,
    bounds: Bounds,
    frame: Arc<Frame>,
}

struct WordBox {
    width: EmUnit,
    ascent: EmUnit,
    descent: EmUnit,
    parts: Vec<WordPart>,
}

enum ParItem {
    Box(WordBox),
    Glue {
        width: EmUnit,
        stretch: EmUnit,
        shrink: EmUnit,
        breakable: bool,
    },
    Penalty {
        penalty: i32,
        pre_part: Option<WordPart>,
    },
    ForcedBreak(u32),
}

fn is_inline_math_row(node: &SemanticNode) -> bool {
    let SemanticKind::Row {
        items,
        is_brace_scope: true,
        ..
    } = &node.kind
    else {
        return false;
    };
    let Some(first) = items.first() else {
        return false;
    };
    first.src_len == 0
        && matches!(
            first.node.kind,
            SemanticKind::StyleChange {
                style: Some(_),
                cramped: Some(false),
                scale_factor: None,
                ink: None,
                non_script: false,
            }
        )
}

enum RawMathElem {
    Atom {
        abs_rel_start: u32,
        src_len: u32,
        cbox: ComposedBox,
        is_glue: bool,
        style_at: MathLevel,
        scale_at: EmUnit,
    },
    Penalty(i32, u32),
    Discretionary {
        abs_rel_start: u32,
        src_len: u32,
        frame: Arc<Frame>,
    },
}

struct MathParSeg {
    pieces: Vec<MathParPiece>,
    width: EmUnit,
    penalty: i32,
    glue_after: EmUnit,
    pre_break: Option<(u32, u32, Arc<Frame>)>,
    fallback_rel: u32,
    explicit_end_nobreak: bool,
}

enum LeadMathItem {
    Glue(EmUnit),
    Penalty(i32, u32),
    Discretionary(WordPart),
}

type FlatMathElem = Result<MathParPiece, (i32, Option<(u32, u32, Arc<Frame>)>, u32)>;

fn flat_elems_from_raw(raw_elems: Vec<RawMathElem>) -> Vec<FlatMathElem> {
    let non_glue_indices: Vec<usize> = raw_elems
        .iter()
        .enumerate()
        .filter_map(|(i, el)| match el {
            RawMathElem::Atom { is_glue: false, .. } => Some(i),
            _ => None,
        })
        .collect();

    let mut eff_first: Vec<Option<SemAtomClass>> = raw_elems
        .iter()
        .map(|el| match el {
            RawMathElem::Atom {
                cbox,
                is_glue: false,
                ..
            } => Some(cbox.first_class),
            _ => None,
        })
        .collect();
    let mut eff_last: Vec<Option<SemAtomClass>> = raw_elems
        .iter()
        .map(|el| match el {
            RawMathElem::Atom {
                cbox,
                is_glue: false,
                ..
            } => Some(cbox.last_class),
            _ => None,
        })
        .collect();

    for (pos, &e_idx) in non_glue_indices.iter().enumerate() {
        if eff_first[e_idx] == Some(SemAtomClass::Bin) {
            let prev_cls = if pos > 0 {
                eff_last[non_glue_indices[pos - 1]]
            } else {
                None
            };
            let next_cls = non_glue_indices.get(pos + 1).and_then(|&ni| eff_first[ni]);

            let preceded_by_non_operand = match prev_cls {
                None => true,
                Some(
                    SemAtomClass::Bin
                    | SemAtomClass::Op
                    | SemAtomClass::Rel
                    | SemAtomClass::Open
                    | SemAtomClass::Punct,
                ) => true,
                Some(SemAtomClass::Ord | SemAtomClass::Close | SemAtomClass::Inner) => false,
            };
            let followed_by_closer = matches!(
                next_cls,
                None | Some(SemAtomClass::Rel | SemAtomClass::Close | SemAtomClass::Punct)
            );

            if preceded_by_non_operand || followed_by_closer {
                eff_first[e_idx] = Some(SemAtomClass::Ord);
                if let RawMathElem::Atom { cbox, .. } = &raw_elems[e_idx]
                    && cbox.last_class == SemAtomClass::Bin
                {
                    eff_last[e_idx] = Some(SemAtomClass::Ord);
                }
            }
        }
    }

    let mut prev_atom_class: Option<SemAtomClass> = None;
    let mut flat_elems: Vec<FlatMathElem> = Vec::with_capacity(raw_elems.len());

    for (idx, el) in raw_elems.into_iter().enumerate() {
        match el {
            RawMathElem::Atom {
                abs_rel_start,
                src_len,
                cbox,
                is_glue,
                style_at,
                scale_at,
            } => {
                let mut space_before = 0;
                if !is_glue {
                    if let (Some(l_cls), Some(r_cls)) = (prev_atom_class, eff_first[idx]) {
                        let mu = inter_atom_mu(l_cls, r_cls, style_at);
                        if mu > 0 {
                            space_before = em_mul(em_ratio(ONE_EM, mu, 18), scale_at);
                        }
                    }
                    prev_atom_class = eff_last[idx];
                }
                flat_elems.push(Ok(MathParPiece {
                    abs_rel_start,
                    src_len,
                    frame: cbox.frame,
                    space_before,
                    first_class: eff_first[idx],
                    last_class: eff_last[idx],
                    discardable: is_glue,
                }));
            }
            RawMathElem::Penalty(p, rel) => flat_elems.push(Err((p, None, rel))),
            RawMathElem::Discretionary {
                abs_rel_start,
                src_len,
                frame,
            } => flat_elems.push(Err((
                50,
                Some((abs_rel_start, src_len, frame)),
                abs_rel_start,
            ))),
        }
    }
    flat_elems
}

type SpannedFrameOpt = Option<(u32, u32, Arc<Frame>)>;
type PieceBreakEntry = (MathParPiece, Option<i32>, SpannedFrameOpt, u32);
type RawMathSegTuple = (Vec<MathParPiece>, i32, SpannedFrameOpt, u32);

fn build_math_par_segs_from_flat(
    flat_elems: Vec<FlatMathElem>,
    base_rel: u32,
    open: bool,
) -> Vec<MathParSeg> {
    let mut piece_breaks: Vec<PieceBreakEntry> = Vec::new();
    let mut iter = flat_elems.into_iter().peekable();
    while let Some(elem) = iter.next() {
        match elem {
            Err((p, None, rel)) => {
                if let Some(last) = piece_breaks.last_mut() {
                    last.1 = Some(last.1.map_or(p, |q| q.min(p)));
                    last.3 = rel;
                }
            }
            Err((p, Some(pre), rel)) => {
                if let Some(last) = piece_breaks.last_mut() {
                    last.1 = Some(last.1.map_or(p, |q| q.min(p)));
                    last.2 = Some(pre);
                    last.3 = rel;
                }
            }
            Ok(piece) => {
                let auto = match (piece.last_class, iter.peek()) {
                    (Some(SemAtomClass::Rel), Some(Ok(next)))
                        if next.first_class != Some(SemAtomClass::Rel) =>
                    {
                        Some(500)
                    }
                    (Some(SemAtomClass::Bin), Some(Ok(_))) => Some(700),
                    _ => None,
                };
                let fb = piece.abs_rel_start;
                piece_breaks.push((piece, auto, None, fb));
            }
        }
    }

    let mut raw_segs: Vec<RawMathSegTuple> = Vec::new();
    let mut current: Vec<MathParPiece> = Vec::new();
    let mut cur_fb = base_rel;
    for (piece, pen, pre, fb) in piece_breaks {
        current.push(piece);
        if let Some(p) = pen.filter(|p| *p < 10_000) {
            raw_segs.push((std::mem::take(&mut current), p, pre, cur_fb));
            cur_fb = fb;
        }
    }
    if !current.is_empty() || raw_segs.is_empty() {
        raw_segs.push((current, 10_000, None, cur_fb));
    }

    let mut kept: Vec<RawMathSegTuple> = Vec::with_capacity(raw_segs.len());
    let mut dropped: Vec<EmUnit> = Vec::with_capacity(raw_segs.len());
    let mut carry: EmUnit = 0;
    for (k, (mut pieces, pen, pre, fb)) in raw_segs.into_iter().enumerate() {
        if k > 0 {
            let spaces = pieces.iter().take_while(|p| p.discardable).count();
            for sp in pieces.drain(..spaces) {
                carry = em_add(carry, em_add(sp.space_before, sp.frame.bounds.width));
            }
            if pieces.is_empty() {
                if let Some(last) = kept.last_mut() {
                    last.1 = last.1.min(pen);
                }
                continue;
            }
        }
        dropped.push(std::mem::take(&mut carry));
        kept.push((pieces, pen, pre, fb));
    }
    if !open && let Some(last) = kept.last_mut() {
        last.1 = 10_000;
        last.2 = None;
    }

    let mut segments: Vec<MathParSeg> = Vec::with_capacity(kept.len());
    let mut seg_iter = kept.into_iter().peekable();
    let mut k_idx = 0usize;
    while let Some((pieces, penalty, pre_break, fallback_rel)) = seg_iter.next() {
        k_idx += 1;
        let glue_after = match seg_iter.peek() {
            Some((next, ..)) => next
                .first()
                .map_or(dropped[k_idx], |p| em_add(p.space_before, dropped[k_idx])),
            None if open => carry,
            None => 0,
        };
        let mut seg_w: EmUnit = 0;
        for (i, p) in pieces.iter().enumerate() {
            if i > 0 {
                seg_w = em_add(seg_w, p.space_before);
            }
            seg_w = em_add(seg_w, p.frame.bounds.width);
        }
        segments.push(MathParSeg {
            pieces,
            width: seg_w,
            penalty,
            glue_after,
            pre_break,
            fallback_rel,
            explicit_end_nobreak: false,
        });
    }
    segments
}

fn vbox_has_linebreak(node: &SemanticNode) -> bool {
    match &node.kind {
        SemanticKind::LineBreak => true,
        SemanticKind::Penalty(p) => *p <= -10_000,
        SemanticKind::Row { items, .. } => items.iter().any(|it| vbox_has_linebreak(&it.node)),
        SemanticKind::MathChoice { choices } => {
            choices.iter().any(|it| vbox_has_linebreak(&it.node))
        }
        _ => false,
    }
}

fn make_empty_stacked_line(rel_src_start: u32) -> StackedLine {
    StackedLine {
        frame: Arc::new(Frame::blank(FrameRole::Row, true)),
        bounds: Bounds::ZERO,
        rel_src_start,
        src_len: 0,
    }
}

fn assemble_par_line(
    slice: &[ParItem],
    ratio: f64,
    trailing_pre: Option<&WordPart>,
    fallback_rel: u32,
) -> StackedLine {
    let mut cur_u: EmUnit = 0;
    let mut max_asc: EmUnit = 0;
    let mut max_desc: EmUnit = 0;
    let mut min_rel = u32::MAX;
    let mut max_end = 0u32;
    let mut placed_parts: Vec<(EmUnit, &WordPart)> = Vec::new();

    for item in slice {
        match item {
            ParItem::Box(wb) => {
                max_asc = max_asc.max(wb.ascent);
                max_desc = max_desc.max(wb.descent);
                for p in &wb.parts {
                    min_rel = min_rel.min(p.rel_src_start);
                    max_end = max_end.max(p.rel_src_start.saturating_add(p.src_len));
                    placed_parts.push((cur_u, p));
                    cur_u = em_add(cur_u, p.bounds.width);
                }
            }
            ParItem::Glue {
                width,
                stretch,
                shrink,
                ..
            } => {
                let adj = if ratio >= 0.0 {
                    (ratio * f64::from(*stretch)).round() as EmUnit
                } else {
                    (ratio * f64::from(*shrink)).round() as EmUnit
                };
                cur_u = em_add(cur_u, em_add(*width, adj).max(0));
            }
            ParItem::Penalty { .. } | ParItem::ForcedBreak(_) => {}
        }
    }
    if let Some(pp) = trailing_pre {
        max_asc = max_asc.max(pp.bounds.ascent);
        max_desc = max_desc.max(pp.bounds.descent);
        min_rel = min_rel.min(pp.rel_src_start);
        max_end = max_end.max(pp.rel_src_start.saturating_add(pp.src_len));
        placed_parts.push((cur_u, pp));
        cur_u = em_add(cur_u, pp.bounds.width);
    }

    if min_rel == u32::MAX {
        return make_empty_stacked_line(fallback_rel);
    }

    let children: Vec<ChildItem> = placed_parts
        .into_iter()
        .map(|(du, p)| ChildItem {
            du,
            dv: 0,
            rel_src_start: p.rel_src_start.saturating_sub(min_rel),
            src_len: p.src_len,
            content: IrElement::SubFrame(Arc::clone(&p.frame)),
        })
        .collect();

    let bounds = Bounds::new(cur_u, max_asc, max_desc);
    StackedLine {
        frame: Arc::new(Frame {
            role: FrameRole::Row,
            bounds,
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: true,
            items: children.into(),
        }),
        bounds,
        rel_src_start: min_rel,
        src_len: max_end.saturating_sub(min_rel),
    }
}

/// Knuth-Plass paragraph line-breaking (`paragraph.rs:331-544`) in deterministic fixed-point `EmUnit`.
fn justify_par_piece(items: Vec<ParItem>, width: EmUnit, fallback_rel: u32) -> Vec<StackedLine> {
    const TOLERANCE: f64 = 200.0;
    const LINE_PENALTY: f64 = 10.0;
    const INF_BAD: f64 = 10_000.0;

    let n = items.len();
    if n == 0 {
        return Vec::new();
    }

    let has_neg_penalty = items
        .iter()
        .any(|it| matches!(it, ParItem::Penalty { penalty, .. } if *penalty < 0));

    let mut pref_w = vec![0i64; n + 1];
    let mut pref_st = vec![0i64; n + 1];
    let mut pref_sh = vec![0i64; n + 1];
    for (i, it) in items.iter().enumerate() {
        let (iw, ist, ish) = match it {
            ParItem::Box(wb) => (i64::from(wb.width), 0, 0),
            ParItem::Glue {
                width: gw,
                stretch,
                shrink,
                ..
            } => (i64::from(*gw), i64::from(*stretch), i64::from(*shrink)),
            ParItem::Penalty { .. } | ParItem::ForcedBreak(_) => (0, 0, 0),
        };
        pref_w[i + 1] = pref_w[i] + iw;
        pref_st[i + 1] = pref_st[i] + ist;
        pref_sh[i + 1] = pref_sh[i] + ish;
    }

    if pref_w[n] <= i64::from(width) && !has_neg_penalty {
        return vec![assemble_par_line(&items, 0.0, None, fallback_rel)];
    }

    let line_start = |a: usize| -> usize {
        let mut i = a;
        while i < n && !matches!(items[i], ParItem::Box(_)) {
            i += 1;
        }
        i
    };

    let mut breaks: Vec<usize> = vec![0];
    for (i, it) in items.iter().enumerate() {
        let is_brk = match it {
            ParItem::Glue {
                breakable: true, ..
            } => i > 0 && matches!(items[i - 1], ParItem::Box(_)),
            ParItem::Penalty { penalty, .. } => *penalty < 10_000 && i > 0,
            _ => false,
        };
        if is_brk {
            breaks.push(i);
        }
    }
    breaks.push(n);
    let m = breaks.len();
    let starts: Vec<usize> = breaks
        .iter()
        .enumerate()
        .map(|(k, &i)| if k == 0 { 0 } else { line_start(i) })
        .collect();

    let w_target = i64::from(width);
    let line_from = |a: usize, b: usize| starts[a].min(breaks[b]);
    let break_extra_and_pen = |b: usize| -> (i64, i32) {
        if b + 1 >= m {
            return (0, 0);
        }
        match items.get(breaks[b]) {
            Some(ParItem::Penalty { penalty, pre_part }) => (
                pre_part.as_ref().map_or(0, |pp| i64::from(pp.bounds.width)),
                *penalty,
            ),
            _ => (0, 0),
        }
    };

    let fit = |a: usize, b: usize| -> (f64, f64) {
        let start = line_from(a, b);
        let end = breaks[b];
        let is_last = b + 1 == m;
        if start >= end {
            return if is_last {
                (0.0, 0.0)
            } else {
                (f64::INFINITY, INF_BAD)
            };
        }
        let (extra_w, _) = break_extra_and_pen(b);
        let nat = pref_w[end] - pref_w[start] + extra_w;
        let st = pref_st[end] - pref_st[start];
        let sh = pref_sh[end] - pref_sh[start];
        if nat <= w_target {
            if is_last || nat == w_target {
                return (0.0, 0.0);
            }
            if st <= 0 {
                return (f64::INFINITY, INF_BAD);
            }
            let r = (w_target - nat) as f64 / st as f64;
            (r, (100.0 * r.powi(3)).min(INF_BAD))
        } else {
            if sh <= 0 {
                return (f64::NEG_INFINITY, f64::INFINITY);
            }
            let r = (w_target - nat) as f64 / sh as f64;
            if r < -1.0 {
                return (r, f64::INFINITY);
            }
            (r, (100.0 * (-r).powi(3)).min(INF_BAD))
        }
    };

    let search = |tol: f64, allow_overfull: bool| -> Option<Vec<usize>> {
        let mut best: Vec<(f64, usize)> = vec![(f64::INFINITY, 0); m];
        best[0] = (0.0, 0);
        for a in 0..m - 1 {
            if !best[a].0.is_finite() {
                continue;
            }
            for b in a + 1..m {
                let (_, badness) = fit(a, b);
                let overfull = badness.is_infinite();
                if overfull && !allow_overfull {
                    let start = line_from(a, b);
                    let end = breaks[b];
                    if pref_w[end] - pref_w[start] - (pref_sh[end] - pref_sh[start]) > w_target {
                        break;
                    }
                    continue;
                }
                if !overfull && badness > tol {
                    continue;
                }
                let (extra_w, pen) = break_extra_and_pen(b);
                let mut d = (LINE_PENALTY + badness.min(INF_BAD)).powi(2);
                let pf = f64::from(pen);
                if pen > -10_000 {
                    d += if pen >= 0 { pf * pf } else { -pf * pf };
                }
                if overfull {
                    let start = line_from(a, b);
                    let end = breaks[b];
                    let excess = (pref_w[end] - pref_w[start] + extra_w)
                        - (pref_sh[end] - pref_sh[start])
                        - w_target;
                    d += 1e9 * (excess.max(0) as f64 / f64::from(ONE_EM));
                }
                if best[a].0 + d < best[b].0 {
                    best[b] = (best[a].0 + d, a);
                }
                if overfull {
                    let start = line_from(a, b);
                    let end = breaks[b];
                    if pref_w[end] - pref_w[start] - (pref_sh[end] - pref_sh[start]) > w_target {
                        break;
                    }
                }
            }
        }
        if !best[m - 1].0.is_finite() {
            return None;
        }
        let mut cuts = vec![m - 1];
        let mut cur = m - 1;
        while cur > 0 {
            cur = best[cur].1;
            cuts.push(cur);
        }
        cuts.reverse();
        Some(cuts)
    };

    let cuts = search(TOLERANCE, false)
        .or_else(|| search(INF_BAD, false))
        .or_else(|| search(INF_BAD, true))
        .unwrap_or_else(|| (0..m).collect());

    let mut out = Vec::with_capacity(cuts.len().saturating_sub(1));
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (r, _) = fit(a, b);
        let ratio = if r.is_finite() { r.max(-1.0) } else { 0.0 };
        let start = line_from(a, b);
        let end = breaks[b];
        let pre = if b + 1 < m {
            match items.get(breaks[b]) {
                Some(ParItem::Penalty { pre_part, .. }) => pre_part.as_ref(),
                _ => None,
            }
        } else {
            None
        };
        out.push(assemble_par_line(
            &items[start..end],
            ratio,
            pre,
            fallback_rel,
        ));
    }
    out
}

// ============================================================================
// TeXbook Chapter 18 Inter-Atom Spacing Table (Rule 20)
// ============================================================================

/// Returns TeX inter-atom spacing in `mu` (`0, 3, 4, 5`) for `(left, right)` in `style`.
fn inter_atom_mu(left: SemAtomClass, right: SemAtomClass, style: MathLevel) -> i64 {
    use SemAtomClass::*;
    let in_script = matches!(style, MathLevel::Script | MathLevel::SubScript);

    // `(always_mu, display_text_only_mu)` from The TeXbook p. 170!
    let (always, non_script) = match (left, right) {
        (Ord, Op) => (3, 0),
        (Ord, Bin) => (0, 4),
        (Ord, Rel) => (0, 5),
        (Ord, Inner) => (0, 3),

        (Op, Ord) | (Op, Op) => (3, 0),
        (Op, Rel) => (0, 5),
        (Op, Inner) => (0, 3),

        (Bin, Ord) | (Bin, Op) | (Bin, Open) | (Bin, Inner) => (0, 4),

        (Rel, Ord) | (Rel, Op) | (Rel, Open) | (Rel, Inner) => (0, 5),

        (Close, Op) => (3, 0),
        (Close, Bin) => (0, 4),
        (Close, Rel) => (0, 5),
        (Close, Inner) => (0, 3),

        (Punct, Ord)
        | (Punct, Op)
        | (Punct, Rel)
        | (Punct, Open)
        | (Punct, Close)
        | (Punct, Punct)
        | (Punct, Inner) => (0, 3),

        (Inner, Ord) => (0, 3),
        (Inner, Op) => (3, 0),
        (Inner, Bin) => (0, 4),
        (Inner, Rel) => (0, 5),
        (Inner, Open) | (Inner, Punct) | (Inner, Inner) => (0, 3),

        _ => (0, 0),
    };

    if in_script {
        always
    } else {
        always.max(non_script)
    }
}

#[inline]
fn align_offset(align: ColPlacement, slack: EmUnit) -> EmUnit {
    match align {
        ColPlacement::Start => 0,
        ColPlacement::Mid => slack / 2,
        ColPlacement::End => slack,
    }
}

/// Converts `shapes.rs` [`PathCmd`] outlines (`y` growing downward) into a positioned
/// [`IrElement::Contour`] [`ChildItem`] (`u` right, `v` up in `16.16` [`EmUnit`]).
fn path_cmds_to_contour_child(
    cmds: &[PathCmd],
    ink: PaintToken,
    src_len: u32,
) -> Option<ChildItem> {
    if cmds.is_empty() {
        return None;
    }
    let mut raw_steps = Vec::with_capacity(cmds.len());
    let mut min_u = EmUnit::MAX;
    let mut max_u = EmUnit::MIN;
    let mut min_v = EmUnit::MAX;
    let mut max_v = EmUnit::MIN;
    let mut track = |u: EmUnit, v: EmUnit| {
        min_u = min_u.min(u);
        max_u = max_u.max(u);
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    };

    for cmd in cmds {
        match *cmd {
            PathCmd::MoveTo(x, y) => {
                let (u, v) = (em_from_f32(x), em_from_f32(-y));
                track(u, v);
                raw_steps.push(PathStep {
                    verb: PathVerb::MoveTo,
                    reserved: [0; 3],
                    u1: 0,
                    v1: 0,
                    u2: 0,
                    v2: 0,
                    u,
                    v,
                });
            }
            PathCmd::LineTo(x, y) => {
                let (u, v) = (em_from_f32(x), em_from_f32(-y));
                track(u, v);
                raw_steps.push(PathStep {
                    verb: PathVerb::LineTo,
                    reserved: [0; 3],
                    u1: 0,
                    v1: 0,
                    u2: 0,
                    v2: 0,
                    u,
                    v,
                });
            }
            PathCmd::QuadTo(cx, cy, x, y) => {
                let (u1, v1) = (em_from_f32(cx), em_from_f32(-cy));
                let (u, v) = (em_from_f32(x), em_from_f32(-y));
                track(u1, v1);
                track(u, v);
                raw_steps.push(PathStep {
                    verb: PathVerb::QuadTo,
                    reserved: [0; 3],
                    u1,
                    v1,
                    u2: 0,
                    v2: 0,
                    u,
                    v,
                });
            }
            PathCmd::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                let (u1, v1) = (em_from_f32(c1x), em_from_f32(-c1y));
                let (u2, v2) = (em_from_f32(c2x), em_from_f32(-c2y));
                let (u, v) = (em_from_f32(x), em_from_f32(-y));
                track(u1, v1);
                track(u2, v2);
                track(u, v);
                raw_steps.push(PathStep {
                    verb: PathVerb::CubicTo,
                    reserved: [0; 3],
                    u1,
                    v1,
                    u2,
                    v2,
                    u,
                    v,
                });
            }
            PathCmd::Close => {
                raw_steps.push(PathStep {
                    verb: PathVerb::Close,
                    reserved: [0; 3],
                    u1: 0,
                    v1: 0,
                    u2: 0,
                    v2: 0,
                    u: 0,
                    v: 0,
                });
            }
        }
    }

    if min_u > max_u {
        return None;
    }
    for st in &mut raw_steps {
        if st.verb != PathVerb::Close {
            st.u = em_sub(st.u, min_u);
            if matches!(st.verb, PathVerb::QuadTo | PathVerb::CubicTo) {
                st.u1 = em_sub(st.u1, min_u);
            }
            if st.verb == PathVerb::CubicTo {
                st.u2 = em_sub(st.u2, min_u);
            }
        }
    }

    let bounds = Bounds::new(em_sub(max_u, min_u).max(0), max_v.max(0), (-min_v).max(0));
    Some(ChildItem {
        du: min_u,
        dv: 0,
        rel_src_start: 0,
        src_len,
        content: IrElement::Contour {
            bounds,
            steps: raw_steps.into(),
            ink,
        },
    })
}

#[derive(Copy, Clone)]
struct PeeledSym {
    raw_ch: char,
    styled_ch: char,
    fc: FontChoice,
    bold_mode: bool,
    class: SemAtomClass,
    ctx: TypesetCtx,
    rel_offset: u32,
    src_len: u32,
}

/// Peels single-item [`SemanticKind::Row`]s and unpadded/unbordered color [`SemanticKind::Boxed`]
/// wrappers down to a single math [`SemanticKind::Sym`] (excluding synthetic `mhchem` glyphs).
fn peel_single_math_sym(
    node: &SemanticNode,
    mut ctx: TypesetCtx,
    allow_any_class_in_brace: bool,
) -> Option<PeeledSym> {
    let mut cur = node;
    let mut rel_offset = 0u32;
    let mut inside_brace_scope = false;
    loop {
        match &cur.kind {
            SemanticKind::Row {
                items,
                is_brace_scope,
                ..
            } if items.len() == 1 => {
                if *is_brace_scope {
                    inside_brace_scope = true;
                }
                rel_offset = rel_offset.saturating_add(items[0].rel_src_start);
                cur = &items[0].node;
            }
            SemanticKind::Boxed {
                body,
                ink,
                surface,
                border_thickness,
                border_sides,
                padding,
                width_override: None,
                ..
            } if !surface.is_explicit()
                && (*border_sides == 0 || border_thickness.value == 0)
                && padding.value == 0 =>
            {
                if ink.is_explicit() {
                    ctx.ink = *ink;
                }
                rel_offset = rel_offset.saturating_add(body.rel_src_start);
                cur = &body.node;
            }
            SemanticKind::Sym {
                raw_ch,
                styled_ch,
                font: fc,
                bold_mode,
                in_text: false,
                class,
            } if !matches!(*raw_ch, '\u{E408}'..='\u{E42E}') => {
                if inside_brace_scope && !allow_any_class_in_brace && *class != SemAtomClass::Ord {
                    return None;
                }
                return Some(PeeledSym {
                    raw_ch: *raw_ch,
                    styled_ch: *styled_ch,
                    fc: *fc,
                    bold_mode: *bold_mode,
                    class: *class,
                    ctx,
                    rel_offset,
                    src_len: cur.src_len,
                });
            }
            _ => return None,
        }
    }
}

type AccentedSymResult = Option<(Vec<(char, bool, TypesetCtx)>, PeeledSym)>;

/// Peels one or more [`SemanticKind::Accent`] layers off a single math [`SemanticKind::Sym`]
/// (`tex.web §742`, `layout.rs:1549-1573`), returning `(accents_outer_to_inner, bare_sym)`.
fn peel_accented_single_sym(node: &SemanticNode, mut ctx: TypesetCtx) -> AccentedSymResult {
    let mut accents = Vec::new();
    let mut cur = node;
    let mut rel_offset = 0u32;
    loop {
        match &cur.kind {
            SemanticKind::Row { items, .. } if items.len() == 1 => {
                rel_offset = rel_offset.saturating_add(items[0].rel_src_start);
                cur = &items[0].node;
            }
            SemanticKind::Boxed {
                body,
                ink,
                surface,
                border_thickness,
                border_sides,
                padding,
                width_override: None,
                ..
            } if !surface.is_explicit()
                && (*border_sides == 0 || border_thickness.value == 0)
                && padding.value == 0 =>
            {
                if ink.is_explicit() {
                    ctx.ink = *ink;
                }
                rel_offset = rel_offset.saturating_add(body.rel_src_start);
                cur = &body.node;
            }
            SemanticKind::Accent {
                accent_ch,
                wide,
                body,
            } => {
                accents.push((*accent_ch, *wide, ctx));
                ctx = ctx.cramped_ctx();
                rel_offset = rel_offset.saturating_add(body.rel_src_start);
                cur = &body.node;
            }
            _ => break,
        }
    }
    if accents.is_empty() {
        return None;
    }
    let mut sym = peel_single_math_sym(cur, ctx, false)?;
    sym.rel_offset = rel_offset.saturating_add(sym.rel_offset);
    Some((accents, sym))
}

/// Shared TeX Rule 13a `\limits` / `\overset` / `\underset` / `\xrightarrow` placement
/// (`layout.rs:3232-3273`), including `stack_gap_min` (`\bigopspacing5`) outer clearance
/// and unclamped `±italic_corr / 2` horizontal shifts!
#[allow(clippy::too_many_arguments)]
fn place_limits_over_under(
    consts: &FixedMathConsts,
    scale: EmUnit,
    ink: PaintToken,
    role: FrameRole,
    (base_rel_start, base_src_len): (u32, u32),
    base_box: ComposedBox,
    sup_box: Option<(&SemanticItem, ComposedBox)>,
    sub_box: Option<(&SemanticItem, ComposedBox)>,
    first_class: SemAtomClass,
    last_class: SemAtomClass,
) -> ComposedBox {
    let b_w = base_box.frame.bounds.width;
    let sup_w = sup_box.as_ref().map_or(0, |(_, sb)| sb.frame.bounds.width);
    let sub_w = sub_box.as_ref().map_or(0, |(_, sb)| sb.frame.bounds.width);
    let max_w = b_w.max(sup_w).max(sub_w);
    let base_du = em_sub(max_w, b_w) / 2;
    let ic_half = base_box.italic_corr / 2;
    let clear = em_mul(consts.stack_gap_min, scale);

    let base_asc = base_box.frame.bounds.ascent;
    let base_desc = base_box.frame.bounds.descent;
    let mut children = Vec::with_capacity(3);
    children.push(ChildItem {
        du: base_du,
        dv: 0,
        rel_src_start: base_rel_start,
        src_len: base_src_len,
        content: IrElement::SubFrame(base_box.frame),
    });

    let mut final_asc = base_asc;
    let mut final_desc = base_desc;

    if let Some((s_it, sb)) = sup_box {
        let gap_min = em_mul(consts.upper_limit_gap_min, scale);
        let rise_min = em_mul(consts.upper_limit_baseline_rise_min, scale);
        let rise = em_add(gap_min, sb.frame.bounds.descent).max(rise_min);
        let sup_v = em_add(base_asc, rise);
        let sup_du = em_add(em_sub(max_w, sup_w) / 2, ic_half);
        final_asc = final_asc.max(em_add(em_add(sup_v, sb.frame.bounds.ascent), clear));
        children.push(ChildItem {
            du: sup_du,
            dv: sup_v,
            rel_src_start: s_it.rel_src_start,
            src_len: s_it.src_len,
            content: IrElement::SubFrame(sb.frame),
        });
    }

    if let Some((s_it, sb)) = sub_box {
        let gap_min = em_mul(consts.lower_limit_gap_min, scale);
        let drop_min = em_mul(consts.lower_limit_baseline_drop_min, scale);
        let drop = em_add(gap_min, sb.frame.bounds.ascent).max(drop_min);
        let sub_base_down = em_add(base_desc, drop);
        let sub_du = em_sub(em_sub(max_w, sub_w) / 2, ic_half);
        final_desc = final_desc.max(em_add(
            em_add(sub_base_down, sb.frame.bounds.descent),
            clear,
        ));
        children.push(ChildItem {
            du: sub_du,
            dv: -sub_base_down,
            rel_src_start: s_it.rel_src_start,
            src_len: s_it.src_len,
            content: IrElement::SubFrame(sb.frame),
        });
    }

    ComposedBox {
        frame: Arc::new(Frame {
            role,
            bounds: Bounds::new(max_w, final_asc, final_desc),
            ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: children.into(),
        }),
        first_class,
        last_class,
        italic_corr: 0,
        accent_attach: max_w / 2,
        is_one_char: false,
        slant_in_advance: false,
    }
}

/// Returns `(over_kerns_mu, under_kerns_mu, natural_glyph_ch, (pad_left_space, pad_right_space))`
/// matching `amsmath`'s `\ext@arrow` and `mathtools`'s `mt_arrow_spec` (`layout.rs:2269-2343`).
fn ext_arrow_spec(
    arrow_ch: char,
    min_width_em: EmUnit,
) -> ([i64; 4], [i64; 4], char, (bool, bool)) {
    const A0359: [i64; 4] = [0, 3, 5, 9];
    const A3095: [i64; 4] = [3, 0, 9, 5];
    const A0055: [i64; 4] = [0, 0, 5, 5];
    let is_long = min_width_em > ONE_EM;
    match (arrow_ch, is_long) {
        ('\u{21D0}', false) => (A0055, A0055, '\u{21D0}', (true, false)),
        ('\u{21D2}', false) => (A0055, A0055, '\u{21D2}', (false, true)),
        ('\u{21D4}', _) => (A0055, A0055, '\u{21D4}', (true, true)),
        ('\u{2192}', true) => (A0359, A0359, '\u{27F6}', (false, false)),
        ('\u{2190}', true) => (A3095, A3095, '\u{27F5}', (false, false)),
        ('\u{21D2}', true) => (A0359, A0359, '\u{27F9}', (false, true)),
        ('\u{21D0}', true) => (A3095, A3095, '\u{27F8}', (true, false)),
        ('\u{21CB}', _) => (A3095, A0359, '\u{21CB}', (false, false)),
        ('\u{21CC}', _) => (A0359, A3095, '\u{21CC}', (false, false)),
        ('\u{2190}' | '\u{2194}' | '\u{21A9}' | '\u{21AA}' | '\u{21BC}' | '\u{21BD}', false) => {
            (A3095, A3095, arrow_ch, (false, false))
        }
        ('\u{21A0}', _) => ([0, 5, 40, 0], [0, 5, 40, 0], '\u{21A0}', (false, false)),
        ('\u{219E}', _) => ([5, 0, 0, 40], [5, 0, 0, 40], '\u{219E}', (false, false)),
        ('\u{21A6}', _) => ([0, 5, 9, 9], [0, 5, 9, 9], '\u{21A6}', (false, false)),
        ('=', _) => ([5, 5, 9, 9], [5, 5, 9, 9], '=', (false, false)),
        ('\u{21C4}', _) => ([5, 5, 40, 0], [5, 5, 40, 0], '\u{21C4}', (false, false)),
        ('\u{E429}', _) => (A0359, A0359, '\u{27F6}', (false, false)),
        ('\u{E428}', _) => (A3095, A3095, '\u{27F5}', (false, false)),
        ('\u{E42A}', _) => ([3, 3, 6, 6], [3, 3, 6, 6], '\u{27F7}', (false, false)),
        ('\u{E42B}' | '\u{E408}' | '\u{E409}' | '\u{E40A}', _) => {
            ([3, 3, 6, 6], [3, 3, 6, 6], '\u{27F6}', (false, false))
        }
        _ => (A0359, A0359, arrow_ch, (false, false)),
    }
}

fn should_place_limits_over_under(base_node: &SemanticNode, style: MathLevel) -> bool {
    let mut cur = base_node;
    loop {
        match &cur.kind {
            SemanticKind::Row {
                items,
                is_brace_scope: false,
                ..
            } if items.len() == 1 => {
                cur = &items[0].node;
            }
            SemanticKind::Boxed {
                body,
                surface,
                border_thickness,
                border_sides,
                padding,
                width_override: None,
                class,
                ..
            } if *class == SemAtomClass::Op
                || (!surface.is_explicit()
                    && (*border_sides == 0 || border_thickness.value == 0)
                    && padding.value == 0) =>
            {
                cur = &body.node;
            }
            SemanticKind::OpAtom { limits, .. } => {
                return match limits {
                    SemLimits::AboveBelow => true,
                    SemLimits::Side => false,
                    SemLimits::AutoDisp => style == MathLevel::Disp,
                };
            }
            SemanticKind::SideSet { .. } => return style == MathLevel::Disp,
            SemanticKind::MathChoice { choices } => {
                let idx = match style {
                    MathLevel::Disp => 0,
                    MathLevel::Inline => 1,
                    MathLevel::Script => 2,
                    MathLevel::SubScript => 3,
                };
                let chosen = &choices[idx].node;
                match &chosen.kind {
                    SemanticKind::Row { items, .. } if items.len() == 1 => cur = &items[0].node,
                    _ => cur = chosen,
                }
            }
            SemanticKind::HorizBrace { limits, .. } => return *limits,
            _ => return false,
        }
    }
}

fn rebind_frame_span(mut frame: Frame, src_len: u32) -> Frame {
    if let Some(slice) = Arc::get_mut(&mut frame.items) {
        for item in slice.iter_mut() {
            item.src_len = src_len;
        }
    }
    frame
}

/// Emits either a single solid [`IrElement::RuleBar`] or `arydshln`-style dashed segments
/// (`\dashlinedash = 4pt`, `\dashlinegap = 4pt`: half-dash at each end and evenly spaced
/// whole dashes in between) along a horizontal (`\hdashline`) or vertical (`:`) table axis.
#[allow(clippy::too_many_arguments)]
fn emit_styled_rule_segments(
    children: &mut Vec<ChildItem>,
    stroke: StrokeKind,
    base_u: EmUnit,
    base_v: EmUnit,
    along_len: EmUnit,
    rule_th: EmUnit,
    horizontal: bool,
    src_len: u32,
) {
    let mut push_seg = |offset: EmUnit, seg_len: EmUnit| {
        if seg_len <= 0 {
            return;
        }
        let (du, dv, width, thickness) = if horizontal {
            (em_add(base_u, offset), base_v, seg_len, rule_th)
        } else {
            (base_u, em_add(base_v, offset), rule_th, seg_len)
        };
        children.push(ChildItem {
            du,
            dv,
            rel_src_start: 0,
            src_len,
            content: IrElement::RuleBar {
                width,
                thickness,
                ink: PaintToken::Inherit,
            },
        });
    };

    let dash = 4 * ONE_PT;
    let gap = 4 * ONE_PT;
    if stroke != StrokeKind::Dashed || along_len <= dash {
        push_seg(0, along_len);
        return;
    }

    let half_dash = 2 * ONE_PT;
    let half_gap = 2 * ONE_PT;
    let period = dash + gap;
    push_seg(0, half_dash);

    let middle = along_len - period;
    let n = if middle > 0 { middle / period } else { 0 };
    let spare = (middle - n * period).max(0) / (n + 1);
    for i in 0..n {
        let off = half_dash + half_gap + (i + 1) * spare + i * period + half_gap;
        push_seg(off, dash);
    }
    push_seg(along_len - half_dash, half_dash);
}

fn advance_segment_ctx(node: &SemanticNode, init_ctx: TypesetCtx) -> TypesetCtx {
    let SemanticKind::Row {
        items,
        is_brace_scope: false,
        ..
    } = &node.kind
    else {
        return init_ctx;
    };
    let mut active_ctx = init_ctx;
    for item in items.iter() {
        if let SemanticKind::StyleChange {
            style,
            cramped,
            scale_factor,
            ink,
            ..
        } = &item.node.kind
        {
            if let Some(s) = style {
                active_ctx.style = *s;
            }
            if let Some(c) = cramped {
                active_ctx.cramped = *c;
            }
            if let Some(sc) = scale_factor {
                active_ctx.user_scale = *sc;
            }
            if let Some(p) = ink {
                active_ctx.ink = *p;
            }
        }
    }
    active_ctx
}

// ============================================================================
// `mhchem` Reaction Arrows & Bonds (`U+E408`..`U+E42E`)
// ============================================================================

fn compose_mhchem_bond(
    font: &dyn MathFont,
    consts: &FixedMathConsts,
    lines: &[(f32, bool)],
    scale: EmUnit,
    src_len: u32,
    ink: PaintToken,
) -> Frame {
    let (adv, left_u, right_u, th) = if let Some(m) = font.glyph('\u{2212}') {
        (
            em_mul(em_from_f32(m.advance), scale),
            em_mul(em_from_f32(m.ink_left), scale),
            em_mul(em_from_f32(m.ink_right), scale),
            em_mul(em_from_f32((m.ink_top - m.ink_bottom).abs()), scale).max(ONE_PT / 3),
        )
    } else {
        (
            em_mul(em_from_f32(0.778), scale),
            em_mul(em_from_f32(0.056), scale),
            em_mul(em_from_f32(0.722), scale),
            em_mul(em_from_f32(0.04), scale).max(ONE_PT / 3),
        )
    };
    let axis = em_mul(consts.axis_height, scale);
    let span_w = em_sub(right_u, left_u).max(ONE_PT);
    let mut asc: EmUnit = 0;
    let mut desc: EmUnit = 0;
    let mut children = Vec::with_capacity(lines.len() * 3);
    for &(dv_em, dashed) in lines {
        let center_v = em_add(axis, em_mul(em_from_f32(dv_em), scale));
        let bar_v = em_sub(center_v, th / 2);
        asc = asc.max(em_add(bar_v, th));
        desc = desc.max(-bar_v);
        if dashed {
            let gap = em_ratio(span_w, 2, 13).max(1);
            let dash = em_ratio(gap, 3, 2).max(1);
            for k in 0..3i64 {
                let u = em_add(left_u, (k as i32) * (dash + gap));
                children.push(ChildItem {
                    du: u,
                    dv: bar_v,
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::RuleBar {
                        width: dash,
                        thickness: th,
                        ink: PaintToken::Inherit,
                    },
                });
            }
        } else {
            children.push(ChildItem {
                du: left_u,
                dv: bar_v,
                rel_src_start: 0,
                src_len,
                content: IrElement::RuleBar {
                    width: span_w,
                    thickness: th,
                    ink: PaintToken::Inherit,
                },
            });
        }
    }
    Frame {
        role: FrameRole::Row,
        bounds: Bounds::new(adv, asc, desc),
        ink,
        surface: PaintToken::Inherit,
        border: None,
        edit_zone: false,
        items: children.into(),
    }
}

fn compose_mhchem_harpoons(
    font: &dyn MathFont,
    long_upper: bool,
    width: EmUnit,
    scale: EmUnit,
) -> Frame {
    let (upper, lower, pair) = ('\u{21C0}', '\u{21BD}', '\u{21CC}');
    let up = match (font.glyph(pair), font.glyph(upper)) {
        (Some(p), Some(u)) => em_mul(em_from_f32(p.ink_top - u.ink_top), scale),
        _ => em_mul(em_from_f32(0.10), scale),
    };
    let down = match (font.glyph(pair), font.glyph(lower)) {
        (Some(p), Some(l)) => em_mul(em_from_f32(p.ink_bottom - l.ink_bottom), scale),
        _ => -em_mul(em_from_f32(0.10), scale),
    };
    let ink_w = |c: char| -> EmUnit {
        font.glyph(c).map_or(ONE_EM / 2, |m| {
            em_mul(em_from_f32(m.ink_right - m.ink_left), scale)
        })
    };
    let (wu, wl) = if long_upper {
        (width, (width / 2).max(ink_w(lower)))
    } else {
        ((width / 2).max(ink_w(upper)), width)
    };
    let u_frame = build_horizontal_stretchy(font, upper, wu, scale, PaintToken::Inherit);
    let l_frame = build_horizontal_stretchy(font, lower, wl, scale, PaintToken::Inherit);
    let full_w = u_frame.bounds.width.max(l_frame.bounds.width);
    let asc = em_add(u_frame.bounds.ascent, up)
        .max(em_add(l_frame.bounds.ascent, down))
        .max(0);
    let desc = em_sub(u_frame.bounds.descent, up)
        .max(em_sub(l_frame.bounds.descent, down))
        .max(0);
    let du_u = (full_w - u_frame.bounds.width) / 2;
    let du_l = (full_w - l_frame.bounds.width) / 2;
    Frame {
        role: FrameRole::Row,
        bounds: Bounds::new(full_w, asc, desc),
        ink: PaintToken::Inherit,
        surface: PaintToken::Inherit,
        border: None,
        edit_zone: false,
        items: Arc::from([
            ChildItem {
                du: du_u,
                dv: up,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::SubFrame(Arc::new(u_frame)),
            },
            ChildItem {
                du: du_l,
                dv: down,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::SubFrame(Arc::new(l_frame)),
            },
        ]),
    }
}

fn compose_mhchem_stretched(
    font: &dyn MathFont,
    consts: &FixedMathConsts,
    ch: char,
    width: EmUnit,
    scale: EmUnit,
) -> Frame {
    match ch {
        '\u{E410}' => {
            compose_mhchem_bond(font, consts, &[(0.0, true)], scale, 0, PaintToken::Inherit)
        }
        '\u{E411}' => compose_mhchem_bond(
            font,
            consts,
            &[(-0.1, false), (0.1, true)],
            scale,
            0,
            PaintToken::Inherit,
        ),
        '\u{E412}' => compose_mhchem_bond(
            font,
            consts,
            &[(-0.2, false), (0.2, true), (0.0, false)],
            scale,
            0,
            PaintToken::Inherit,
        ),
        '\u{E413}' => compose_mhchem_bond(
            font,
            consts,
            &[(-0.2, false), (0.2, false), (0.0, true)],
            scale,
            0,
            PaintToken::Inherit,
        ),
        '\u{E409}' => compose_mhchem_harpoons(font, true, width, scale),
        '\u{E40A}' => compose_mhchem_harpoons(font, false, width, scale),
        _ => {
            let base_arrow = match ch {
                '\u{E428}' | '\u{E42C}' => '\u{2190}',
                '\u{E42A}' | '\u{E42E}' => '\u{2194}',
                '\u{E42B}' => '\u{21C6}',
                '\u{E408}' => '\u{21CC}',
                _ => '\u{2192}',
            };
            build_horizontal_stretchy(font, base_arrow, width, scale, PaintToken::Inherit)
        }
    }
}

fn compose_mhchem_glyph(
    font: &dyn MathFont,
    consts: &FixedMathConsts,
    ch: char,
    scale: EmUnit,
    src_len: u32,
    ink: PaintToken,
) -> Frame {
    match ch {
        '\u{E410}' => compose_mhchem_bond(font, consts, &[(0.0, true)], scale, src_len, ink),
        '\u{E411}' => compose_mhchem_bond(
            font,
            consts,
            &[(-0.1, false), (0.1, true)],
            scale,
            src_len,
            ink,
        ),
        '\u{E412}' => compose_mhchem_bond(
            font,
            consts,
            &[(-0.2, false), (0.2, true), (0.0, false)],
            scale,
            src_len,
            ink,
        ),
        '\u{E413}' => compose_mhchem_bond(
            font,
            consts,
            &[(-0.2, false), (0.2, false), (0.0, true)],
            scale,
            src_len,
            ink,
        ),
        _ => {
            let nat_ch = match ch {
                '\u{E428}' => '\u{27F5}',
                '\u{E42A}' => '\u{27F7}',
                '\u{E42C}' => '\u{2190}',
                '\u{E42D}' => '\u{2192}',
                '\u{E42E}' => '\u{2194}',
                _ => '\u{27F6}',
            };
            let target_w = font
                .glyph(nat_ch)
                .map_or(em_mul(em_from_f32(1.45), scale), |m| {
                    em_mul(em_from_f32(m.ink_right - m.ink_left), scale)
                });
            let nat_adv = font
                .glyph(nat_ch)
                .map_or(target_w, |m| em_mul(em_from_f32(m.advance), scale));
            let mut f = compose_mhchem_stretched(font, consts, ch, target_w, scale);
            f.ink = ink;
            let rebound = rebind_frame_span(f, src_len);
            if nat_adv > rebound.bounds.width {
                let du = (nat_adv - rebound.bounds.width) / 2;
                let asc = rebound.bounds.ascent;
                let desc = rebound.bounds.descent;
                Frame {
                    role: FrameRole::Row,
                    bounds: Bounds::new(nat_adv, asc, desc),
                    ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from([ChildItem {
                        du,
                        dv: 0,
                        rel_src_start: 0,
                        src_len,
                        content: IrElement::SubFrame(Arc::new(rebound)),
                    }]),
                }
            } else {
                rebound
            }
        }
    }
}

fn find_dots_for(node: &SemanticNode) -> Option<(usize, EmUnit)> {
    match &node.kind {
        SemanticKind::DotsFor { columns, spread_em } => {
            Some(((*columns as usize).max(1), *spread_em))
        }
        SemanticKind::Row { items, .. } => items.iter().find_map(|it| find_dots_for(&it.node)),
        _ => None,
    }
}

fn xleaders_positions(width: EmUnit, box_w: EmUnit) -> Vec<EmUnit> {
    if box_w <= 0 || width < box_w {
        return Vec::new();
    }
    let n = ((width / box_w) as usize).min(10_000);
    let rem = em_sub(width, (n as i32) * box_w);
    (0..n)
        .map(|k| {
            let spare = em_ratio(rem, (k + 1) as i64, (n + 1) as i64);
            em_add(spare, (k as i32) * box_w)
        })
        .collect()
}

// ============================================================================
// Internal Helpers for `linebreak.rs`, `equations.rs`, & `render.rs`
// ============================================================================

fn new_composer_with_labels<'a, 'b>(
    font: &'a dyn MathFont,
    is_default_font: bool,
    consts: FixedMathConsts,
    labels: LabelRefs<'a>,
    cache: &'b mut ComposeCache,
    calls: crate::stack::Calls,
) -> Composer<'a, 'b> {
    let oneshot = cache.oneshot;
    Composer {
        font,
        is_default_font,
        oneshot,
        consts,
        cache: RefCell::new(cache),
        arrow_labels: RefCell::new(FxHashMap::default()),
        ink_extents: RefCell::new(FxHashMap::default()),
        in_arrow_label: Cell::new(0),
        counts: Cell::new(ComposeStepCounts::default()),
        depth: Cell::new(0),
        labels,
        in_reference: Cell::new(false),
        missing_labels: RefCell::new(BTreeSet::new()),
        frame_links: RefCell::new(FrameLinkMap::default()),
        display_extent: Cell::new(None),
        calls,
    }
}

/// Returns the math axis height in `f32` em for `style`.
pub(crate) fn font_axis_em(font: &dyn MathFont, style: MathLevel) -> f32 {
    let consts = FixedMathConsts::from_math_constants(font.constants());
    let scale = TypesetCtx::new(style).total_scale(&consts);
    em_to_f32(em_mul(consts.axis_height, scale))
}

/// Composes a single [`SemanticNode`] into a [`Snapshot`] with `\ref`/`\eqref` [`LinkArea`]s
/// and returns `(snapshot, missing_labels)`.
pub(crate) fn compose_node_snapshot(
    node: &Arc<SemanticNode>,
    font: &dyn MathFont,
    init_style: MathLevel,
    labels: LabelRefs<'_>,
    cache: &mut ComposeCache,
) -> (Snapshot, BTreeSet<String>) {
    let is_default_font = prepare_compose_cache(font, cache);
    let consts = FixedMathConsts::from_math_constants(font.constants());
    let ctx = TypesetCtx::new(init_style);
    let root_scale = ctx.total_scale(&consts);

    crate::stack::run(|calls| async move {
        let comp = new_composer_with_labels(font, is_default_font, consts, labels, cache, calls);
        let root_frame = match &node.kind {
            SemanticKind::Row {
                items, edit_zone, ..
            } => {
                comp.compose_row_sequence(items, FrameRole::Row, *edit_zone, false, ctx, false)
                    .await
                    .frame
            }
            _ => comp.compose_cached(node, ctx).await.frame,
        };
        let links = comp.frame_links.borrow().collect_links(&root_frame);
        let missing = comp.missing_labels.take();
        let snap = Snapshot::new(
            root_frame,
            node.src_len,
            root_scale,
            Arc::from(&[][..]),
            TapeDiff::default(),
        )
        .with_annotations(Arc::from(&[][..]), links.into());
        (snap, missing)
    })
}

/// Composes an equation tag (`(3)` or `\tag{...}` or `\tag*{...}`) in `MathLevel::Inline`.
pub(crate) fn compose_tag_snapshot(
    form: Option<&TagFormSpec>,
    plain_text: &str,
    explicit_node: Option<&Arc<SemanticNode>>,
    env: &MacroEnv,
    font: &dyn MathFont,
    labels: LabelRefs<'_>,
    cache: &mut ComposeCache,
) -> (Snapshot, BTreeSet<String>) {
    let is_default_font = prepare_compose_cache(font, cache);
    let consts = FixedMathConsts::from_math_constants(font.constants());
    let ctx = TypesetCtx::new(MathLevel::Inline);
    let root_scale = ctx.total_scale(&consts);

    crate::stack::run(|calls| async move {
        let comp = new_composer_with_labels(font, is_default_font, consts, labels, cache, calls);
        let root_frame = match form {
            Some(f) => {
                let mid = if !f.format.trim().is_empty() {
                    crate::semantic::packages::lower_text_fragment(plain_text, &f.format, env)
                } else if let Some(node) = explicit_node {
                    Arc::clone(node)
                } else {
                    crate::semantic::packages::lower_text_fragment(plain_text, "", env)
                };
                Arc::new(
                    comp.compose_three_parts(&f.left.node, &mid, &f.right.node, 0, ctx)
                        .await,
                )
            }
            None => {
                let mid = match explicit_node {
                    Some(node) => Arc::clone(node),
                    None => crate::semantic::packages::lower_text_fragment(plain_text, "", env),
                };
                comp.compose_cached(&mid, ctx).await.frame
            }
        };
        let links = comp.frame_links.borrow().collect_links(&root_frame);
        let missing = comp.missing_labels.take();
        let snap = Snapshot::new(
            root_frame,
            0,
            root_scale,
            Arc::from(&[][..]),
            TapeDiff::default(),
        )
        .with_annotations(Arc::from(&[][..]), links.into());
        (snap, missing)
    })
}

fn is_empty_brace_node(node: &SemanticNode) -> bool {
    match &node.kind {
        SemanticKind::Placeholder => true,
        SemanticKind::Row { items, .. } => {
            items.is_empty()
                || (items.len() == 1 && matches!(items[0].node.kind, SemanticKind::Placeholder))
        }
        _ => false,
    }
}

/// Computes `amsmath`'s `\shoveleft` margin adjustment (`(w(rest) - w({}rest)) / 2`).
pub(crate) fn compose_shove_left_fix(
    cell_node: &Arc<SemanticNode>,
    font: &dyn MathFont,
    labels: LabelRefs<'_>,
    cache: &mut ComposeCache,
) -> (f32, BTreeSet<String>) {
    let SemanticKind::Row { items, .. } = &cell_node.kind else {
        return (0.0, BTreeSet::new());
    };
    let Some((first, rest)) = items.split_first() else {
        return (0.0, BTreeSet::new());
    };
    if !is_empty_brace_node(&first.node) {
        return (0.0, BTreeSet::new());
    }
    let plain = Arc::new(SemanticNode::new(
        cell_node.src_len,
        SemanticKind::Row {
            items: rest.into(),
            is_brace_scope: false,
            edit_zone: false,
        },
    ));
    let (plain_snap, mut missing) =
        compose_node_snapshot(&plain, font, MathLevel::Disp, labels, cache);
    let (full_snap, missing2) =
        compose_node_snapshot(cell_node, font, MathLevel::Disp, labels, cache);
    missing.extend(missing2);
    let diff = em_to_f32(plain_snap.bounds().width) - em_to_f32(full_snap.bounds().width);
    (diff / 2.0, missing)
}

/// Measures per-cell widths and per-column widths of `spec` in `init_style`.
pub(crate) fn compose_table_cells(
    spec: &TableSpec,
    font: &dyn MathFont,
    init_style: MathLevel,
    labels: LabelRefs<'_>,
    cache: &mut ComposeCache,
) -> (Vec<Vec<f32>>, Vec<f32>, BTreeSet<String>) {
    let is_default_font = prepare_compose_cache(font, cache);
    let consts = FixedMathConsts::from_math_constants(font.constants());
    let ctx = TypesetCtx::new(init_style);

    crate::stack::run(|calls| async move {
        let comp = new_composer_with_labels(font, is_default_font, consts, labels, cache, calls);
        let cell_ctx = comp.table_cell_ctx(spec, ctx);
        let (cell_grid, col_widths) = comp.compose_table_cells_grid(spec, cell_ctx, None).await;
        let cell_ws: Vec<Vec<f32>> = cell_grid
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|(_, _, f)| em_to_f32(f.bounds.width))
                    .collect()
            })
            .collect();
        let col_ws: Vec<f32> = col_widths.into_iter().map(em_to_f32).collect();
        (cell_ws, col_ws, comp.missing_labels.take())
    })
}

/// Returns the horizontal width added by `spec.sides` (`empheq` / `numcases`) in `init_style`.
pub(crate) fn compose_table_sides_width(
    spec: &TableSpec,
    font: &dyn MathFont,
    init_style: MathLevel,
    labels: LabelRefs<'_>,
    cache: &mut ComposeCache,
) -> (f32, BTreeSet<String>) {
    let Some(sides) = &spec.sides else {
        return (0.0, BTreeSet::new());
    };
    let is_default_font = prepare_compose_cache(font, cache);
    let consts = FixedMathConsts::from_math_constants(font.constants());
    let ctx = TypesetCtx::new(init_style);

    crate::stack::run(|calls| async move {
        let comp = new_composer_with_labels(font, is_default_font, consts, labels, cache, calls);
        let (grid_box, _) = comp
            .compose_table_grid_only(0, spec, &TableOverrides::default(), ctx)
            .await;
        let gb = grid_box.frame.bounds;
        let (left, right) = comp
            .compose_table_sides(sides, (gb.ascent, gb.descent), ctx)
            .await;
        let w = em_to_f32(em_add(left.frame.bounds.width, right.frame.bounds.width));
        (w, comp.missing_labels.take())
    })
}

/// Composes `[left, right]` side nodes at display extent `extent_em = (ascent, descent)`.
pub(crate) fn compose_table_sides_at_extent(
    sides: &[SemanticItem; 2],
    extent_em: (f32, f32),
    font: &dyn MathFont,
    init_style: MathLevel,
    labels: LabelRefs<'_>,
    cache: &mut ComposeCache,
) -> (Snapshot, Snapshot, BTreeSet<String>) {
    let is_default_font = prepare_compose_cache(font, cache);
    let consts = FixedMathConsts::from_math_constants(font.constants());
    let ctx = TypesetCtx::new(init_style);
    let side_scale = TypesetCtx {
        style: MathLevel::Inline,
        ..ctx
    }
    .total_scale(&consts);
    let extent = (em_from_f32(extent_em.0), em_from_f32(extent_em.1));

    crate::stack::run(|calls| async move {
        let comp = new_composer_with_labels(font, is_default_font, consts, labels, cache, calls);
        let (left, right) = comp.compose_table_sides(sides, extent, ctx).await;
        let left_links = comp.frame_links.borrow().collect_links(&left.frame);
        let right_links = comp.frame_links.borrow().collect_links(&right.frame);
        let missing = comp.missing_labels.take();
        let left_snap = Snapshot::new(
            left.frame,
            sides[0].src_len,
            side_scale,
            Arc::from(&[][..]),
            TapeDiff::default(),
        )
        .with_annotations(Arc::from(&[][..]), left_links.into());
        let right_snap = Snapshot::new(
            right.frame,
            sides[1].src_len,
            side_scale,
            Arc::from(&[][..]),
            TapeDiff::default(),
        )
        .with_annotations(Arc::from(&[][..]), right_links.into());
        (left_snap, right_snap, missing)
    })
}

/// Composes `spec` with `overrides`, returning `(snapshot, row_extents, missing_labels)`.
pub(crate) fn compose_table_with_overrides(
    src_len: u32,
    spec: &TableSpec,
    overrides: &TableOverrides,
    font: &dyn MathFont,
    init_style: MathLevel,
    labels: LabelRefs<'_>,
    cache: &mut ComposeCache,
) -> (Snapshot, Vec<TableRowExtent>, BTreeSet<String>) {
    let is_default_font = prepare_compose_cache(font, cache);
    let consts = FixedMathConsts::from_math_constants(font.constants());
    let ctx = TypesetCtx::new(init_style);
    let root_scale = ctx.total_scale(&consts);

    crate::stack::run(|calls| async move {
        let comp = new_composer_with_labels(font, is_default_font, consts, labels, cache, calls);
        let (cbox, rows) = comp.compose_table_ext(src_len, spec, overrides, ctx).await;
        let links = comp.frame_links.borrow().collect_links(&cbox.frame);
        let missing = comp.missing_labels.take();
        let snap = Snapshot::new(
            cbox.frame,
            src_len,
            root_scale,
            Arc::from(&[][..]),
            TapeDiff::default(),
        )
        .with_annotations(Arc::from(&[][..]), links.into());
        (snap, rows, missing)
    })
}

/// Lays out top-level `items` into [`LineElem`]s for `linebreak.rs` (`segments_for` & `display_lines`),
/// splicing top-level `\mathchoice`, applying inline `StyleChange` & `\nonscript`, and resolving
/// TeX Rule 5/6 (`Bin -> Ord`) and Rule 20 (`space_before`).
pub(crate) fn compose_line_elems(
    items: &[SemanticItem],
    font: &dyn MathFont,
    init_style: MathLevel,
    labels: LabelRefs<'_>,
    cache: &mut ComposeCache,
) -> (Vec<LineElem>, EmUnit, FrameLinkMap, BTreeSet<String>) {
    enum RawLineElem {
        Atom {
            rel_src_start: u32,
            src_len: u32,
            cbox: ComposedBox,
            is_glue: bool,
            style_at: MathLevel,
            scale_at: EmUnit,
        },
        Penalty(i32),
        Discretionary(Arc<Frame>),
    }

    struct SeqFrame<'a> {
        slice: &'a [SemanticItem],
        idx: usize,
        base_rel_start: u32,
        restore_scale_ink: Option<(EmUnit, PaintToken)>,
    }

    let is_default_font = prepare_compose_cache(font, cache);
    let consts = FixedMathConsts::from_math_constants(font.constants());
    let init_ctx = TypesetCtx::new(init_style);
    let root_scale = init_ctx.total_scale(&consts);

    crate::stack::run(|calls| async move {
        let comp = new_composer_with_labels(font, is_default_font, consts, labels, cache, calls);
        let mut active_ctx = init_ctx;
        let mut non_script_next = false;
        let mut raw_elems: Vec<RawLineElem> = Vec::with_capacity(items.len());
        let mut stack = vec![SeqFrame {
            slice: items,
            idx: 0,
            base_rel_start: 0,
            restore_scale_ink: None,
        }];

        while let Some(top) = stack.last_mut() {
            if top.idx >= top.slice.len() {
                if let Some(finished) = stack.pop()
                    && let Some((saved_scale, saved_ink)) = finished.restore_scale_ink
                {
                    active_ctx.user_scale = saved_scale;
                    active_ctx.ink = saved_ink;
                }
                continue;
            }
            let item = &top.slice[top.idx];
            top.idx += 1;
            let item_rel_start = top.base_rel_start.saturating_add(item.rel_src_start);

            match &item.node.kind {
                SemanticKind::StyleChange {
                    style,
                    cramped,
                    scale_factor,
                    ink,
                    non_script,
                } => {
                    if let Some(s) = style {
                        active_ctx.style = *s;
                    }
                    if let Some(c) = cramped {
                        active_ctx.cramped = *c;
                    }
                    if let Some(sc) = scale_factor {
                        active_ctx.user_scale = *sc;
                    }
                    if let Some(paint) = ink {
                        active_ctx.ink = *paint;
                    }
                    non_script_next = *non_script;
                    continue;
                }
                SemanticKind::MathChoice { choices } => {
                    let c_idx = match active_ctx.style {
                        MathLevel::Disp => 0,
                        MathLevel::Inline => 1,
                        MathLevel::Script => 2,
                        MathLevel::SubScript => 3,
                    };
                    let chosen = &choices[c_idx];
                    let restore = Some((active_ctx.user_scale, active_ctx.ink));
                    match &chosen.node.kind {
                        SemanticKind::Row {
                            items: branch_items,
                            ..
                        } => {
                            stack.push(SeqFrame {
                                slice: branch_items,
                                idx: 0,
                                base_rel_start: item_rel_start.saturating_add(chosen.rel_src_start),
                                restore_scale_ink: restore,
                            });
                        }
                        _ => {
                            stack.push(SeqFrame {
                                slice: std::slice::from_ref(chosen),
                                idx: 0,
                                base_rel_start: item_rel_start,
                                restore_scale_ink: restore,
                            });
                        }
                    }
                    continue;
                }
                SemanticKind::Row {
                    items: sub_items,
                    is_brace_scope: false,
                    ..
                } => {
                    stack.push(SeqFrame {
                        slice: sub_items,
                        idx: 0,
                        base_rel_start: item_rel_start,
                        restore_scale_ink: None,
                    });
                    continue;
                }
                SemanticKind::LineBreak => {
                    non_script_next = false;
                    raw_elems.push(RawLineElem::Penalty(-10_000));
                    continue;
                }
                SemanticKind::Penalty(p) => {
                    non_script_next = false;
                    raw_elems.push(RawLineElem::Penalty(*p));
                    continue;
                }
                SemanticKind::Discretionary(pre) => {
                    non_script_next = false;
                    let disc_ctx = TypesetCtx {
                        style: MathLevel::Inline,
                        ..active_ctx
                    };
                    let pre_box = comp.compose_cached(&pre.node, disc_ctx).await;
                    raw_elems.push(RawLineElem::Discretionary(pre_box.frame));
                    continue;
                }
                _ => {}
            }

            let is_glue = matches!(
                item.node.kind,
                SemanticKind::Kern(_) | SemanticKind::WordSpace { .. }
            );
            let drop_in_script = std::mem::take(&mut non_script_next)
                && is_glue
                && matches!(active_ctx.style, MathLevel::Script | MathLevel::SubScript);
            if drop_in_script {
                continue;
            }

            let cbox = comp.compose_cached(&item.node, active_ctx).await;
            raw_elems.push(RawLineElem::Atom {
                rel_src_start: item_rel_start,
                src_len: item.src_len,
                cbox,
                is_glue,
                style_at: active_ctx.style,
                scale_at: active_ctx.total_scale(&comp.consts),
            });
        }

        // Resolve TeX Rule 5 & 6 (`Bin -> Ord`) across non-glue atoms.
        let non_glue_indices: Vec<usize> = raw_elems
            .iter()
            .enumerate()
            .filter_map(|(i, el)| match el {
                RawLineElem::Atom { is_glue: false, .. } => Some(i),
                _ => None,
            })
            .collect();

        let mut eff_first: Vec<Option<SemAtomClass>> = raw_elems
            .iter()
            .map(|el| match el {
                RawLineElem::Atom {
                    cbox,
                    is_glue: false,
                    ..
                } => Some(cbox.first_class),
                _ => None,
            })
            .collect();
        let mut eff_last: Vec<Option<SemAtomClass>> = raw_elems
            .iter()
            .map(|el| match el {
                RawLineElem::Atom {
                    cbox,
                    is_glue: false,
                    ..
                } => Some(cbox.last_class),
                _ => None,
            })
            .collect();

        for (pos, &e_idx) in non_glue_indices.iter().enumerate() {
            if eff_first[e_idx] == Some(SemAtomClass::Bin) {
                let prev_cls = if pos > 0 {
                    eff_last[non_glue_indices[pos - 1]]
                } else {
                    None
                };
                let next_cls = if pos + 1 < non_glue_indices.len() {
                    eff_first[non_glue_indices[pos + 1]]
                } else {
                    None
                };
                let bad_prev = match prev_cls {
                    None => true,
                    Some(
                        SemAtomClass::Bin
                        | SemAtomClass::Op
                        | SemAtomClass::Rel
                        | SemAtomClass::Open
                        | SemAtomClass::Punct,
                    ) => true,
                    Some(SemAtomClass::Ord | SemAtomClass::Close | SemAtomClass::Inner) => false,
                };
                let bad_next = matches!(
                    next_cls,
                    None | Some(SemAtomClass::Rel | SemAtomClass::Close | SemAtomClass::Punct)
                );
                if bad_prev || bad_next {
                    eff_first[e_idx] = Some(SemAtomClass::Ord);
                    if eff_last[e_idx] == Some(SemAtomClass::Bin) {
                        eff_last[e_idx] = Some(SemAtomClass::Ord);
                    }
                }
            }
        }

        let mut out = Vec::with_capacity(raw_elems.len());
        let mut prev_atom_class: Option<SemAtomClass> = None;
        for (idx, el) in raw_elems.into_iter().enumerate() {
            match el {
                RawLineElem::Atom {
                    rel_src_start,
                    src_len,
                    cbox,
                    is_glue,
                    style_at,
                    scale_at,
                } => {
                    let mut space_before = 0;
                    if !is_glue {
                        if let (Some(l_cls), Some(r_cls)) = (prev_atom_class, eff_first[idx]) {
                            let mu = inter_atom_mu(l_cls, r_cls, style_at);
                            if mu > 0 {
                                space_before = em_mul(em_ratio(ONE_EM, mu, 18), scale_at);
                            }
                        }
                        prev_atom_class = eff_last[idx];
                    }
                    out.push(LineElem::Piece(LinePiece {
                        frame: cbox.frame,
                        rel_src_start,
                        src_len,
                        space_before,
                        first_class: eff_first[idx],
                        last_class: eff_last[idx],
                        discardable: is_glue,
                    }));
                }
                RawLineElem::Penalty(p) => out.push(LineElem::Penalty(p)),
                RawLineElem::Discretionary(f) => out.push(LineElem::Discretionary(f)),
            }
        }

        (
            out,
            root_scale,
            comp.frame_links.take(),
            comp.missing_labels.take(),
        )
    })
}

/// Uniformly scales a [`Snapshot`] (root [`Frame`], glyph scales, rules, contours,
/// [`crate::tape::EqMark`]s, and [`LinkArea`]s) by `factor` for `Overflow::Scale`.
pub(crate) fn scale_snapshot(snap: Snapshot, factor: f32) -> Snapshot {
    if !(factor > 0.0 && factor.is_finite()) || (factor - 1.0).abs() < 1e-7 {
        return snap;
    }
    let f64_k = f64::from(factor);
    let sc = |v: EmUnit| -> EmUnit { em_clamp((f64::from(v) * f64_k).round() as i64) };
    let sc_bounds = |b: Bounds| -> Bounds {
        Bounds::new(sc(b.width), sc(b.ascent).max(0), sc(b.descent).max(0))
    };

    // Iterative post-order DAG traversal preserving `Arc<Frame>` sharing without deep recursion.
    let root = Arc::clone(snap.root_frame());
    let mut memo: FxHashMap<usize, Arc<Frame>> = FxHashMap::default();
    let mut stack: Vec<(Arc<Frame>, bool)> = vec![(Arc::clone(&root), false)];

    while let Some((cur, visited)) = stack.pop() {
        let ptr = Arc::as_ptr(&cur) as usize;
        if memo.contains_key(&ptr) {
            continue;
        }
        if !visited {
            stack.push((Arc::clone(&cur), true));
            for child in cur.items.iter().rev() {
                if let IrElement::SubFrame(sub) = &child.content {
                    let sub_ptr = Arc::as_ptr(sub) as usize;
                    if !memo.contains_key(&sub_ptr) {
                        stack.push((Arc::clone(sub), false));
                    }
                }
            }
            continue;
        }

        let new_items: Vec<ChildItem> = cur
            .items
            .iter()
            .map(|child| {
                let content = match &child.content {
                    IrElement::SubFrame(sub) => {
                        let sub_ptr = Arc::as_ptr(sub) as usize;
                        IrElement::SubFrame(Arc::clone(
                            memo.get(&sub_ptr).expect("child frame scaled"),
                        ))
                    }
                    IrElement::CharAtom {
                        slot,
                        shape_id,
                        scale,
                        codepoint,
                        ink_start,
                        ink_end,
                        ink,
                        bounds,
                    } => {
                        let nb = sc_bounds(*bounds);
                        IrElement::CharAtom {
                            slot: *slot,
                            shape_id: *shape_id,
                            scale: sc(*scale).max(1),
                            codepoint: *codepoint,
                            ink_start: sc(*ink_start).min(0),
                            ink_end: sc(*ink_end).max(nb.width),
                            ink: *ink,
                            bounds: nb,
                        }
                    }
                    IrElement::RuleBar {
                        width,
                        thickness,
                        ink,
                    } => IrElement::RuleBar {
                        width: sc(*width).max(0),
                        thickness: sc(*thickness).max(0),
                        ink: *ink,
                    },
                    IrElement::SlantStroke {
                        width,
                        ascent,
                        descent,
                        thickness,
                        dir_mask,
                        ink,
                    } => IrElement::SlantStroke {
                        width: sc(*width).max(0),
                        ascent: sc(*ascent).max(0),
                        descent: sc(*descent).max(0),
                        thickness: sc(*thickness).max(0),
                        dir_mask: *dir_mask,
                        ink: *ink,
                    },
                    IrElement::Contour { bounds, steps, ink } => {
                        let new_steps: Vec<PathStep> = steps
                            .iter()
                            .map(|st| PathStep {
                                verb: st.verb,
                                reserved: st.reserved,
                                u1: sc(st.u1),
                                v1: sc(st.v1),
                                u2: sc(st.u2),
                                v2: sc(st.v2),
                                u: sc(st.u),
                                v: sc(st.v),
                            })
                            .collect();
                        IrElement::Contour {
                            bounds: sc_bounds(*bounds),
                            steps: new_steps.into(),
                            ink: *ink,
                        }
                    }
                    IrElement::CaretStop {
                        width,
                        ascent,
                        descent,
                    } => IrElement::CaretStop {
                        width: sc(*width).max(0),
                        ascent: sc(*ascent).max(0),
                        descent: sc(*descent).max(0),
                    },
                };
                ChildItem {
                    du: sc(child.du),
                    dv: sc(child.dv),
                    rel_src_start: child.rel_src_start,
                    src_len: child.src_len,
                    content,
                }
            })
            .collect();

        let new_border = cur.border.map(|b| BorderSpec {
            thickness: sc(b.thickness).max(0),
            dashed: b.dashed,
            ink: b.ink,
        });
        let scaled_frame = Arc::new(Frame {
            role: cur.role,
            bounds: sc_bounds(cur.bounds),
            ink: cur.ink,
            surface: cur.surface,
            border: new_border,
            edit_zone: cur.edit_zone,
            items: new_items.into(),
        });
        memo.insert(ptr, scaled_frame);
    }

    let root_ptr = Arc::as_ptr(&root) as usize;
    let scaled_root = memo.remove(&root_ptr).unwrap_or(root);

    let scaled_marks: Vec<crate::tape::EqMark> = snap
        .marks()
        .iter()
        .map(|m| crate::tape::EqMark {
            text: m.text.clone(),
            number: m.number,
            reference: m.reference.clone(),
            label: m.label.clone(),
            u: sc(m.u),
            v: sc(m.v),
            width: sc(m.width).max(0),
        })
        .collect();

    let scaled_links: Vec<LinkArea> = snap
        .links()
        .iter()
        .map(|l| LinkArea {
            label: l.label.clone(),
            defined: l.defined,
            u: sc(l.u),
            v: sc(l.v),
            width: sc(l.width).max(0),
            ascent: sc(l.ascent).max(0),
            descent: sc(l.descent).max(0),
        })
        .collect();

    Snapshot::new(
        scaled_root,
        snap.source_len() as u32,
        sc(ONE_EM).max(1),
        Arc::from(snap.issues()),
        snap.diff(),
    )
    .with_annotations(scaled_marks.into(), scaled_links.into())
}
