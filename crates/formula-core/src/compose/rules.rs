//! TeX Appendix G fixed-point layout rules, `MemoSlot` memoization (**INV-5**),
//! seam-only horizontal sequence assembly (`Bin <-> Ord` & Rule 20), and two-tier
//! `amsmath` grid layout (**INV-6**).

use std::sync::Arc;

use crate::font::{Corner, MathFont};
use crate::ir::{
    BorderSpec, Bounds, ChildItem, EmUnit, FontSlot, Frame, FrameRole, IrElement, ONE_EM, ONE_PT,
    PaintToken, ThemeSlot, em_add, em_from_f32, em_mul, em_ratio, em_sub,
};
use crate::semantic::{
    ColPlacement, DimUnit, FontChoice, MathLevel, SemAtomClass, SemDim, SemLimits, SemanticItem,
    SemanticKind, SemanticNode, StrokeKind, TableSlot, TableSpec, VertAnchor,
};

use super::metrics::{
    DEFAULT_FONT_HASH128, FixedMathConsts, build_horizontal_stretchy, build_vertical_delimiter,
    build_wide_accent, compute_font_hash128, encode_char_probe, math_cut_in_kern,
    pick_vertical_variant, resolve_char_metrics,
};
use super::{ComposeCache, ComposeStepCounts, ComposedBox, MemoSlot};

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

const MAX_COMPOSE_DEPTH: usize = 256;

struct Composer<'a, 'b> {
    font: &'a dyn MathFont,
    is_default_font: bool,
    consts: FixedMathConsts,
    cache: &'b mut ComposeCache,
    counts: ComposeStepCounts,
    depth: usize,
}

/// Composes a Stage-2 [`SemanticNode`] root into a root [`Frame`] (`(0, 0)` local baseline).
pub fn compose_root(
    sem_root: &Arc<SemanticNode>,
    font: &dyn MathFont,
    init_style: MathLevel,
    cache: &mut ComposeCache,
) -> (Arc<Frame>, EmUnit, ComposeStepCounts) {
    let is_default_font = crate::session::is_default_math_font(font);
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

    let consts = FixedMathConsts::from_math_constants(font.constants());
    let ctx = TypesetCtx::new(init_style);
    let root_scale = ctx.total_scale(&consts);
    let mut comp = Composer {
        font,
        is_default_font,
        consts,
        cache,
        counts: ComposeStepCounts::default(),
        depth: 0,
    };

    // Assemble the top-level `Root` row directly without caching the whole-document root,
    // so prepending `a + ` at byte 0 has `frame_misses <= 2` and reuses 100% of shifted terms!
    let root_frame = match &sem_root.kind {
        SemanticKind::Row {
            items, edit_zone, ..
        } => {
            comp.compose_row_sequence(items, FrameRole::Row, *edit_zone, false, ctx, false)
                .frame
        }
        _ => comp.compose_cached(sem_root, ctx).frame,
    };

    (root_frame, root_scale, comp.counts)
}

impl Composer<'_, '_> {
    #[inline]
    fn record_char(&mut self, ch: char) {
        if !self.is_default_font {
            let f = self.font;
            self.cache
                .char_probes
                .entry(ch)
                .or_insert_with(|| encode_char_probe(f, ch));
        }
    }

    fn compose_cached(&mut self, node: &Arc<SemanticNode>, ctx: TypesetCtx) -> ComposedBox {
        if self.depth > MAX_COMPOSE_DEPTH {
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
        let key = ctx.cache_key(node.ir_hash128, &self.consts);
        if let Some(hit) = self.cache.frames.get(&key) {
            self.counts.frame_hits = self.counts.frame_hits.saturating_add(1);
            return hit.clone();
        }
        self.counts.frame_misses = self.counts.frame_misses.saturating_add(1);
        self.depth += 1;
        let built = self.compose_uncached(node, ctx);
        self.depth -= 1;
        self.cache.frames.insert(key, built.clone());
        built
    }

    fn resolve_dim(&self, dim: SemDim, ctx: TypesetCtx) -> EmUnit {
        match dim.unit {
            DimUnit::FixedEm => dim.value,
            DimUnit::FontEm => em_mul(dim.value, ctx.user_scale),
            DimUnit::MathMu => em_mul(dim.value, ctx.total_scale(&self.consts)),
        }
    }

    fn compose_uncached(&mut self, node: &Arc<SemanticNode>, ctx: TypesetCtx) -> ComposedBox {
        match &node.kind {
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
            }
            SemanticKind::Sym {
                raw_ch,
                styled_ch,
                font: fc,
                bold_mode,
                in_text,
                class,
            } => {
                self.record_char(*raw_ch);
                self.record_char(*styled_ch);
                let scale = ctx.total_scale(&self.consts);
                if matches!(*raw_ch, '\u{E408}'..='\u{E42E}') {
                    for mc in [
                        '\u{2212}', '\u{2190}', '\u{2192}', '\u{2194}', '\u{21C0}', '\u{21BD}',
                        '\u{21CC}', '\u{21C6}',
                    ] {
                        self.record_char(mc);
                    }
                    let mh_frame = compose_mhchem_glyph(
                        self.font,
                        &self.consts,
                        *raw_ch,
                        scale,
                        node.src_len,
                        ctx.ink,
                    );
                    return ComposedBox {
                        accent_attach: mh_frame.bounds.width / 2,
                        frame: Arc::new(mh_frame),
                        first_class: *class,
                        last_class: *class,
                        italic_corr: 0,
                        is_one_char: false,
                        slant_in_advance: false,
                    };
                }
                let rc = resolve_char_metrics(
                    self.font, *raw_ch, *styled_ch, *fc, *bold_mode, *in_text, ctx.style, scale,
                );
                let role = if *in_text {
                    FrameRole::TextRun
                } else {
                    FrameRole::Row
                };
                let frame = Arc::new(Frame {
                    role,
                    bounds: rc.bounds,
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from([ChildItem {
                        du: 0,
                        dv: 0,
                        rel_src_start: 0,
                        src_len: node.src_len,
                        content: IrElement::CharAtom {
                            slot: rc.slot,
                            scale,
                            codepoint: rc.codepoint,
                            ink: PaintToken::Inherit,
                            bounds: rc.bounds,
                        },
                    }]),
                });
                ComposedBox {
                    frame,
                    first_class: *class,
                    last_class: *class,
                    italic_corr: rc.italic_corr,
                    accent_attach: rc.accent_attach,
                    is_one_char: true,
                    slant_in_advance: false,
                }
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
            }
            SemanticKind::Scripts {
                base,
                sup,
                sub,
                is_prescript,
            } => self.compose_scripts(
                node.src_len,
                base,
                sup.as_ref(),
                sub.as_ref(),
                *is_prescript,
                ctx,
            ),
            SemanticKind::SideSet {
                left_sup,
                left_sub,
                right_sup,
                right_sub,
                op,
            } => self.compose_sideset(
                node.src_len,
                left_sup.as_ref(),
                left_sub.as_ref(),
                right_sup.as_ref(),
                right_sub.as_ref(),
                op,
                ctx,
            ),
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
            }
            SemanticKind::Radical { deg, body } => {
                self.record_char('\u{221A}');
                self.compose_radical(node.src_len, deg.as_ref(), body, ctx)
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
            }
            SemanticKind::FixedDelim {
                delim,
                target_total_em,
                class,
            } => {
                if let Some(ch) = *delim {
                    self.record_char(ch);
                }
                // `\big`, `\Big`, `\bigg`, `\Bigg` scale with `ctx.user_scale` (not script style)
                // and sit in a centered vbox strut of height `target_raw` around the math axis!
                let d_scale = ctx.user_scale;
                let target_raw = em_mul(*target_total_em, d_scale);
                let target_h = em_ratio(target_raw, 901, 1000).max(em_sub(target_raw, 5 * ONE_PT));
                let mut d_frame = build_vertical_delimiter(
                    self.font,
                    &self.consts,
                    *delim,
                    target_h,
                    d_scale,
                    ctx.ink,
                );
                let axis = em_mul(self.consts.axis_height, ctx.total_scale(&self.consts));
                let strut_asc = em_add(axis, target_raw / 2).max(0);
                let strut_desc = em_sub(target_raw / 2, axis).max(0);
                d_frame.bounds.ascent = d_frame.bounds.ascent.max(strut_asc);
                d_frame.bounds.descent = d_frame.bounds.descent.max(strut_desc);
                // Rebind leaf spans to `0..node.src_len` so clicking/selecting fixed delims maps cleanly.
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
            SemanticKind::Accent {
                accent_ch,
                wide,
                body,
            } => {
                self.record_char(*accent_ch);
                self.compose_accent(node.src_len, *accent_ch, *wide, body, ctx)
            }
            SemanticKind::BarLine { over, body } => {
                self.compose_bar_line(node.src_len, *over, body, ctx)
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
            }
            SemanticKind::Stack {
                base,
                over,
                under,
                class,
            } => self.compose_stack(
                node.src_len,
                base,
                over.as_ref(),
                under.as_ref(),
                *class,
                ctx,
            ),
            SemanticKind::ExtArrow {
                arrow_ch,
                over,
                under,
                min_width_em,
            } => {
                self.record_char(*arrow_ch);
                if matches!(*arrow_ch, '\u{E408}'..='\u{E42E}') {
                    for mc in [
                        '\u{2212}', '\u{2190}', '\u{2192}', '\u{2194}', '\u{21C0}', '\u{21BD}',
                        '\u{21CC}', '\u{21C6}',
                    ] {
                        self.record_char(mc);
                    }
                }
                self.compose_ext_arrow(
                    node.src_len,
                    *arrow_ch,
                    over.as_ref(),
                    under.as_ref(),
                    *min_width_em,
                    ctx,
                )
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
                let inner = self.compose_cached(&body.node, inner_ctx);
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
                let content_w = width_override.map_or(inner.frame.bounds.width, |d| {
                    self.resolve_dim(d, ctx).max(0)
                });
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
                ComposedBox {
                    frame,
                    first_class: *class,
                    last_class: *class,
                    italic_corr: 0,
                    accent_attach: w / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::Phantom {
                body,
                keep_w,
                keep_v,
            } => {
                let inner = self.compose_cached(&body.node, ctx);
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
            SemanticKind::Smash {
                body,
                zero_ascent,
                zero_descent,
            } => {
                let inner = self.compose_cached(&body.node, ctx);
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
                let inner = self.compose_cached(&body.node, ctx);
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
                let inner = self.compose_cached(&body.node, ctx);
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
                let w = self.resolve_dim(*width, ctx).max(0);
                let asc = self.resolve_dim(*ascent, ctx).max(0);
                let desc = self.resolve_dim(*descent, ctx).max(0);
                let r = self.resolve_dim(*raise, ctx);
                let th = em_add(asc, desc);
                let final_asc = em_add(asc, r).max(0);
                let final_desc = em_sub(desc, r).max(0);
                let items: Arc<[ChildItem]> = if *visible && w > 0 && th > 0 {
                    Arc::from([ChildItem {
                        du: 0,
                        dv: em_sub(r, desc),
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
                let paren = resolve_char_metrics(
                    self.font,
                    '(',
                    '(',
                    FontChoice::Roman,
                    false,
                    false,
                    ctx.style,
                    scale,
                );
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
            SemanticKind::VBox {
                body,
                anchor,
                width,
                is_text_par,
            } => self.compose_vbox(body, *anchor, *width, *is_text_par, ctx),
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
                let w = self.resolve_dim(SemDim::font_em(ONE_EM / 4), ctx);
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
                let inner = self.compose_cached(&body.node, ctx);
                let bw = inner.frame.bounds.width;
                let basc = inner.frame.bounds.ascent;
                let bdesc = inner.frame.bounds.descent;
                let th = stroke_thickness
                    .map_or(em_ratio(ONE_PT, 2, 5), |d| self.resolve_dim(d, ctx).max(0));

                // Distinguish cancellation (`padding.is_none()`: `\cancel`, `\bcancel`, `\xcancel`, `\cancelto`)
                // — which keeps nucleus origin `du = 0` and nucleus advance `bw` while overhanging the stroke
                // and arrow tip (`layout.rs::cancel` / `cancel_to`) — from `\enclose` (`padding.is_some()`).
                let (body_du, stroke_du, stroke_w, stroke_asc, stroke_desc, box_w, box_desc) =
                    if let Some(pad_dim) = *padding {
                        let raw_pad = self.resolve_dim(pad_dim, ctx).max(0);
                        let (pad_h, pad_v) = if (*dir_mask & 0x03) != 0 {
                            let full = em_add(raw_pad, th);
                            (full, full)
                        } else {
                            (
                                if (*dir_mask & 0x04) != 0 { raw_pad } else { 0 },
                                if (*dir_mask & 0x08) != 0 { raw_pad } else { 0 },
                            )
                        };
                        let sw = em_add(bw, em_add(pad_h, pad_h));
                        let sa = em_add(basc, pad_v);
                        let sd = em_add(bdesc, pad_v);
                        (pad_h, 0, sw, sa, sd, sw, sd)
                    } else {
                        let ov_h = ONE_PT;
                        let ov_v = em_ratio(ONE_PT, 3, 2);
                        let sw = em_add(bw, em_add(ov_h, ov_h));
                        let sa = em_add(basc, ov_v);
                        let sd = em_add(bdesc, ov_v);
                        (0, -ov_h, sw, sa, sd, bw, bdesc)
                    };

                let mut children = Vec::with_capacity(5);
                children.push(ChildItem {
                    du: body_du,
                    dv: 0,
                    rel_src_start: body.rel_src_start,
                    src_len: body.src_len,
                    content: IrElement::SubFrame(inner.frame),
                });
                let diag_mask = *dir_mask & 0x03;
                if diag_mask != 0 && stroke_w > 0 && th > 0 {
                    children.push(ChildItem {
                        du: stroke_du,
                        dv: 0,
                        rel_src_start: 0,
                        src_len: node.src_len,
                        content: IrElement::SlantStroke {
                            width: stroke_w,
                            ascent: stroke_asc,
                            descent: stroke_desc,
                            thickness: th,
                            dir_mask: diag_mask,
                            ink: *stroke_ink,
                        },
                    });
                }
                if (*dir_mask & 0x04) != 0 && stroke_w > 0 && th > 0 {
                    let axis = em_mul(self.consts.axis_height, ctx.total_scale(&self.consts));
                    children.push(ChildItem {
                        du: stroke_du,
                        dv: em_sub(axis, th / 2),
                        rel_src_start: 0,
                        src_len: node.src_len,
                        content: IrElement::RuleBar {
                            width: stroke_w,
                            thickness: th,
                            ink: *stroke_ink,
                        },
                    });
                }
                if (*dir_mask & 0x08) != 0 && em_add(stroke_asc, stroke_desc) > 0 && th > 0 {
                    children.push(ChildItem {
                        du: em_add(stroke_du, em_sub(stroke_w / 2, th / 2).max(0)),
                        dv: -stroke_desc,
                        rel_src_start: 0,
                        src_len: node.src_len,
                        content: IrElement::RuleBar {
                            width: th,
                            thickness: em_add(stroke_asc, stroke_desc),
                            ink: *stroke_ink,
                        },
                    });
                }
                let mut tot_asc = stroke_asc;
                if let Some(t) = tip {
                    let tip_ctx = if ctx.style == MathLevel::Disp {
                        TypesetCtx {
                            style: MathLevel::Inline,
                            cramped: false,
                            ..ctx
                        }
                    } else {
                        ctx.sup_ctx()
                    };
                    let tip_box = self.compose_cached(&t.node, tip_ctx);
                    let tip_u = em_add(stroke_du, stroke_w);
                    let tip_v = stroke_asc;
                    tot_asc = stroke_asc.max(em_add(tip_v, tip_box.frame.bounds.ascent));
                    children.push(ChildItem {
                        du: tip_u,
                        dv: tip_v,
                        rel_src_start: t.rel_src_start,
                        src_len: t.src_len,
                        content: IrElement::SubFrame(tip_box.frame),
                    });
                }
                ComposedBox {
                    frame: Arc::new(Frame {
                        role: FrameRole::Boxed,
                        bounds: Bounds::new(box_w, tot_asc, box_desc),
                        ink: ctx.ink,
                        surface: *surface,
                        border: None,
                        edit_zone: false,
                        items: children.into(),
                    }),
                    first_class: *class,
                    last_class: *class,
                    italic_corr: 0,
                    accent_attach: box_w / 2,
                    is_one_char: false,
                    slant_in_advance: false,
                }
            }
            SemanticKind::ClassOverride { class, body } => {
                let inner = self.compose_cached(&body.node, ctx);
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
                    SemanticKind::Row { items, .. } => self.compose_row_sequence(
                        items,
                        FrameRole::GroupScope,
                        false,
                        false,
                        ctx,
                        false,
                    ),
                    _ => self.compose_cached(&chosen.node, ctx),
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
                let b_box = self.compose_cached(&base.node, ctx);
                let o_box = self.compose_cached(&over.node, ctx);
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
                self.compose_table(node.src_len, spec, ctx)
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
        }
    }

    // ========================================================================
    // Seam-Only Horizontal Sequence Assembly (`Bin <-> Ord` & TeX Rule 20, INV-6)
    // ========================================================================

    fn compose_row_sequence(
        &mut self,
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
    }

    #[allow(clippy::too_many_arguments)]
    fn compose_row_sequence_ext(
        &mut self,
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

            let is_glue = matches!(
                item.node.kind,
                SemanticKind::Kern(_) | SemanticKind::WordSpace { .. } | SemanticKind::LineBreak
            );
            let drop_in_script = non_script_next
                && is_glue
                && matches!(active_ctx.style, MathLevel::Script | MathLevel::SubScript);
            non_script_next = false;

            let cbox = self.compose_cached(&item.node, active_ctx);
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
                children.push(ChildItem {
                    du: cur_u,
                    dv: 0,
                    rel_src_start: entry.rel_src_start,
                    src_len: entry.src_len,
                    content: IrElement::SubFrame(Arc::clone(&entry.cbox.frame)),
                });
            }
            cur_u = em_add(cur_u, fb.width);
        }

        let total_w = cur_u.max(0);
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
        let single = entries.len() == 1 && entries[0].cbox.is_one_char;
        let slant_adv = entries.len() == 1 && entries[0].cbox.slant_in_advance;
        let ic = if entries.len() == 1 {
            entries[0].cbox.italic_corr
        } else {
            0
        };
        let acc = if entries.len() == 1 {
            entries[0].cbox.accent_attach
        } else {
            total_w / 2
        };

        ComposedBox {
            frame: Arc::new(Frame {
                role,
                bounds: Bounds::new(total_w, max_asc, max_desc),
                ink: init_ctx.ink,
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

    fn compose_op_atom(
        &mut self,
        src_len: u32,
        large_ch: Option<char>,
        small_ch: Option<char>,
        label: Option<&str>,
        body: Option<&SemanticItem>,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        if let Some(ch) = large_ch
            && let Some(base_m) = self.font.glyph(ch)
        {
            let m = if ctx.style == MathLevel::Disp {
                let target_f = (self.font.constants().display_operator_min_height).max(1.35);
                pick_vertical_variant(self.font, ch, base_m, target_f)
            } else {
                base_m
            };
            let ic = em_mul(em_from_f32(m.italic_correction), scale);
            let w = em_mul(em_from_f32(m.advance), scale);
            let asc = em_mul(em_from_f32(m.ascent), scale);
            let desc = em_mul(em_from_f32(m.descent), scale);
            let axis = em_mul(self.consts.axis_height, scale);
            // TeX Rule 13: center large operator symbol vertically on `axis_height`!
            let mid = (asc - desc) / 2;
            let dv = em_sub(axis, mid);
            let final_asc = em_add(asc, dv).max(0);
            let final_desc = em_sub(desc, dv).max(0);
            let slot = if m.glyph_id == base_m.glyph_id {
                FontSlot::Size1Regular
            } else {
                FontSlot::Size2Regular
            };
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
                            scale,
                            codepoint: u32::from(ch),
                            ink: PaintToken::Inherit,
                            bounds: Bounds::new(w, asc, desc),
                        },
                    }]),
                }),
                first_class: SemAtomClass::Op,
                last_class: SemAtomClass::Op,
                italic_corr: ic,
                accent_attach: w / 2,
                is_one_char: false,
                slant_in_advance: true,
            };
        }

        if let Some(ch) = small_ch {
            let rc = resolve_char_metrics(
                self.font,
                ch,
                ch,
                FontChoice::Roman,
                false,
                false,
                ctx.style,
                scale,
            );
            let axis = em_mul(self.consts.axis_height, scale);
            let mid = (rc.bounds.ascent - rc.bounds.descent) / 2;
            let dv = em_sub(axis, mid);
            let final_asc = em_add(rc.bounds.ascent, dv).max(0);
            let final_desc = em_sub(rc.bounds.descent, dv).max(0);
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
                            scale,
                            codepoint: rc.codepoint,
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
                slant_in_advance: true,
            };
        }

        if let Some(text) = label {
            let mut items = Vec::with_capacity(text.len());
            let mut cur_u = 0;
            let mut max_asc = 0;
            let mut max_desc = 0;
            for ch in text.chars() {
                if ch == ' ' {
                    cur_u = em_add(cur_u, em_mul(em_ratio(ONE_EM, 3, 18), scale));
                    continue;
                }
                let rc = resolve_char_metrics(
                    self.font,
                    ch,
                    ch,
                    FontChoice::Roman,
                    false,
                    false,
                    ctx.style,
                    scale,
                );
                max_asc = max_asc.max(rc.bounds.ascent);
                max_desc = max_desc.max(rc.bounds.descent);
                items.push(ChildItem {
                    du: cur_u,
                    dv: 0,
                    rel_src_start: 0,
                    src_len,
                    content: IrElement::CharAtom {
                        slot: FontSlot::MainRegular,
                        scale,
                        codepoint: u32::from(ch),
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
            let b_box = self.compose_cached(&b_item.node, ctx);
            let axis = em_mul(self.consts.axis_height, scale);
            let dv = if b_box.is_one_char {
                let mid = (b_box.frame.bounds.ascent - b_box.frame.bounds.descent) / 2;
                em_sub(axis, mid)
            } else {
                0
            };
            let final_asc = em_add(b_box.frame.bounds.ascent, dv).max(0);
            let final_desc = em_sub(b_box.frame.bounds.descent, dv).max(0);
            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::GroupScope,
                    bounds: Bounds::new(b_box.frame.bounds.width, final_asc, final_desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: Arc::from([ChildItem {
                        du: 0,
                        dv,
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

    fn compose_scripts(
        &mut self,
        src_len: u32,
        base: &SemanticItem,
        sup: Option<&SemanticItem>,
        sub: Option<&SemanticItem>,
        is_prescript: bool,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        self.compose_scripts_mode(src_len, base, sup, sub, is_prescript, false, ctx)
    }

    #[allow(clippy::too_many_arguments)]
    fn compose_scripts_mode(
        &mut self,
        _src_len: u32,
        base: &SemanticItem,
        sup: Option<&SemanticItem>,
        sub: Option<&SemanticItem>,
        is_prescript: bool,
        force_side: bool,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let base_box = self.compose_cached(&base.node, ctx);
        let scale = ctx.total_scale(&self.consts);

        // Check if `base` uses `\limits` above/below placement (TeX Rule 13a)!
        let use_limits =
            !is_prescript && !force_side && should_place_limits_over_under(&base.node, ctx.style);
        let sup_box = sup.map(|s| (s, self.compose_cached(&s.node, ctx.sup_ctx())));
        let sub_ctx = if is_prescript {
            ctx.sup_ctx()
        } else {
            ctx.sub_ctx()
        };
        let sub_box = sub.map(|s| (s, self.compose_cached(&s.node, sub_ctx)));

        if use_limits {
            let b_w = base_box.frame.bounds.width;
            let sup_w = sup_box.as_ref().map_or(0, |(_, sb)| sb.frame.bounds.width);
            let sub_w = sub_box.as_ref().map_or(0, |(_, sb)| sb.frame.bounds.width);
            let max_w = b_w.max(sup_w).max(sub_w);
            let base_du = (max_w - b_w) / 2;
            let ic_half = base_box.italic_corr / 2;

            let mut children = Vec::with_capacity(3);
            children.push(ChildItem {
                du: base_du,
                dv: 0,
                rel_src_start: base.rel_src_start,
                src_len: base.src_len,
                content: IrElement::SubFrame(Arc::clone(&base_box.frame)),
            });

            let mut final_asc = base_box.frame.bounds.ascent;
            let mut final_desc = base_box.frame.bounds.descent;

            if let Some((s_it, sb)) = sup_box {
                let gap_min = em_mul(self.consts.upper_limit_gap_min, scale);
                let rise_min = em_mul(self.consts.upper_limit_baseline_rise_min, scale);
                let shift_up = rise_min.max(em_add(gap_min, sb.frame.bounds.descent));
                let sup_v = em_add(base_box.frame.bounds.ascent, shift_up);
                let sup_du = em_add((max_w - sup_w) / 2, ic_half).max(0);
                final_asc = final_asc.max(em_add(sup_v, sb.frame.bounds.ascent));
                children.push(ChildItem {
                    du: sup_du,
                    dv: sup_v,
                    rel_src_start: s_it.rel_src_start,
                    src_len: s_it.src_len,
                    content: IrElement::SubFrame(sb.frame),
                });
            }

            if let Some((s_it, sb)) = sub_box {
                let gap_min = em_mul(self.consts.lower_limit_gap_min, scale);
                let drop_min = em_mul(self.consts.lower_limit_baseline_drop_min, scale);
                let shift_down = drop_min.max(em_add(gap_min, sb.frame.bounds.ascent));
                let sub_v = -em_add(base_box.frame.bounds.descent, shift_down);
                let sub_du = em_sub((max_w - sub_w) / 2, ic_half).max(0);
                final_desc = final_desc.max(em_sub(sb.frame.bounds.descent, sub_v));
                children.push(ChildItem {
                    du: sub_du,
                    dv: sub_v,
                    rel_src_start: s_it.rel_src_start,
                    src_len: s_it.src_len,
                    content: IrElement::SubFrame(sb.frame),
                });
            }

            return ComposedBox {
                frame: Arc::new(Frame {
                    role: FrameRole::Scripts,
                    bounds: Bounds::new(max_w, final_asc, final_desc),
                    ink: ctx.ink,
                    surface: PaintToken::Inherit,
                    border: None,
                    edit_zone: false,
                    items: children.into(),
                }),
                first_class: base_box.first_class,
                last_class: base_box.last_class,
                italic_corr: 0,
                accent_attach: max_w / 2,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        // TeX Rule 18a–18f side scripts!
        // Rule 18a (`tex.web` §756): baseline drops use the script style's scale!
        let script_scale = ctx.sup_ctx().total_scale(&self.consts);
        let b_bounds = base_box.frame.bounds;
        let mut u_up = if base_box.is_one_char {
            0
        } else {
            em_sub(
                b_bounds.ascent,
                em_mul(self.consts.superscript_baseline_drop_max, script_scale),
            )
            .max(0)
        };
        let mut v_down = if base_box.is_one_char {
            0
        } else {
            em_add(
                b_bounds.descent,
                em_mul(self.consts.subscript_baseline_drop_min, script_scale),
            )
            .max(0)
        };

        if let Some((_, ref sp)) = sup_box {
            let std_up = if ctx.cramped {
                em_mul(self.consts.superscript_shift_up_cramped, scale)
            } else {
                em_mul(self.consts.superscript_shift_up, scale)
            };
            let bot_min = em_mul(self.consts.superscript_bottom_min, scale);
            u_up = u_up
                .max(std_up)
                .max(em_add(sp.frame.bounds.descent, bot_min));
        }

        if let Some((_, ref sb)) = sub_box {
            let std_down = em_mul(self.consts.subscript_shift_down, scale);
            let top_max = em_mul(self.consts.subscript_top_max, scale);
            v_down = v_down
                .max(std_down)
                .max(em_sub(sb.frame.bounds.ascent, top_max));
        }

        if let (Some((_, sp)), Some((_, sb))) = (&sup_box, &sub_box) {
            let gap_min = em_mul(self.consts.sub_superscript_gap_min, scale);
            let cur_gap = em_sub(
                em_sub(u_up, sp.frame.bounds.descent),
                em_sub(sb.frame.bounds.ascent, v_down),
            );
            if cur_gap < gap_min {
                let deficit = em_sub(gap_min, cur_gap);
                let bot_max = em_mul(self.consts.superscript_bottom_max_with_subscript, scale);
                let push_up =
                    em_sub(bot_max, em_sub(u_up, sp.frame.bounds.descent)).clamp(0, deficit);
                u_up = em_add(u_up, push_up);
                v_down = em_add(v_down, em_sub(deficit, push_up));
            }
        }

        let after_space = em_mul(self.consts.space_after_script, scale);
        let mut children = Vec::with_capacity(3);

        if is_prescript {
            let sup_w = sup_box.as_ref().map_or(0, |(_, s)| s.frame.bounds.width);
            let sub_w = sub_box.as_ref().map_or(0, |(_, s)| s.frame.bounds.width);
            let pre_w = em_add(sup_w.max(sub_w), after_space / 2);
            let mut asc = b_bounds.ascent;
            let mut desc = b_bounds.descent;
            if let Some((s_it, sp)) = sup_box {
                asc = asc.max(em_add(u_up, sp.frame.bounds.ascent));
                children.push(ChildItem {
                    du: sup_w.max(sub_w) - sup_w,
                    dv: u_up,
                    rel_src_start: s_it.rel_src_start,
                    src_len: s_it.src_len,
                    content: IrElement::SubFrame(sp.frame),
                });
            }
            if let Some((s_it, sb)) = sub_box {
                desc = desc.max(em_add(v_down, sb.frame.bounds.descent));
                children.push(ChildItem {
                    du: sup_w.max(sub_w) - sub_w,
                    dv: -v_down,
                    rel_src_start: s_it.rel_src_start,
                    src_len: s_it.src_len,
                    content: IrElement::SubFrame(sb.frame),
                });
            }
            children.push(ChildItem {
                du: pre_w,
                dv: 0,
                rel_src_start: base.rel_src_start,
                src_len: base.src_len,
                content: IrElement::SubFrame(base_box.frame),
            });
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

        children.push(ChildItem {
            du: 0,
            dv: 0,
            rel_src_start: base.rel_src_start,
            src_len: base.src_len,
            content: IrElement::SubFrame(Arc::clone(&base_box.frame)),
        });

        let base_gid = extract_single_char_gid(self.font, &base.node, ctx.style);
        // Ordinary slanted characters place superscripts at `width + italic_corr` and subscripts
        // at `width`; OpenType large operators (integrals) already include their slant in `width`,
        // so superscripts start at `width` and subscripts pull left by `italic_corr`!
        let (sup_base_u, sub_base_u) = if base_box.slant_in_advance {
            (b_bounds.width, em_sub(b_bounds.width, base_box.italic_corr))
        } else {
            (em_add(b_bounds.width, base_box.italic_corr), b_bounds.width)
        };
        let mut right_edge = b_bounds.width;
        let mut final_asc = b_bounds.ascent;
        let mut final_desc = b_bounds.descent;

        if let Some((s_it, sp)) = sup_box {
            let cut = math_cut_in_kern(
                self.font,
                base_gid,
                Corner::TopRight,
                em_sub(u_up, sp.frame.bounds.descent),
                scale,
            );
            let sup_du = em_add(sup_base_u, cut).max(0);
            right_edge = right_edge.max(em_add(em_add(sup_du, sp.frame.bounds.width), after_space));
            final_asc = final_asc.max(em_add(u_up, sp.frame.bounds.ascent));
            final_desc = final_desc.max(em_sub(sp.frame.bounds.descent, u_up));
            children.push(ChildItem {
                du: sup_du,
                dv: u_up,
                rel_src_start: s_it.rel_src_start,
                src_len: s_it.src_len,
                content: IrElement::SubFrame(sp.frame),
            });
        }

        if let Some((s_it, sb)) = sub_box {
            let cut = math_cut_in_kern(
                self.font,
                base_gid,
                Corner::BottomRight,
                em_sub(sb.frame.bounds.ascent, v_down),
                scale,
            );
            let sub_du = em_add(sub_base_u, cut).max(0);
            right_edge = right_edge.max(em_add(em_add(sub_du, sb.frame.bounds.width), after_space));
            final_desc = final_desc.max(em_add(v_down, sb.frame.bounds.descent));
            final_asc = final_asc.max(em_sub(sb.frame.bounds.ascent, v_down));
            children.push(ChildItem {
                du: sub_du,
                dv: -v_down,
                rel_src_start: s_it.rel_src_start,
                src_len: s_it.src_len,
                content: IrElement::SubFrame(sb.frame),
            });
        }

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Scripts,
                bounds: Bounds::new(right_edge, final_asc, final_desc),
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

    #[allow(clippy::too_many_arguments)]
    fn compose_sideset(
        &mut self,
        src_len: u32,
        l_sup: Option<&SemanticItem>,
        l_sub: Option<&SemanticItem>,
        r_sup: Option<&SemanticItem>,
        r_sub: Option<&SemanticItem>,
        op: &SemanticItem,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        if r_sup.is_none() && r_sub.is_none() {
            let mut out = self.compose_scripts_mode(src_len, op, l_sup, l_sub, true, true, ctx);
            out.first_class = SemAtomClass::Op;
            out.last_class = SemAtomClass::Op;
            return out;
        }
        if l_sup.is_none() && l_sub.is_none() {
            let mut out = self.compose_scripts_mode(src_len, op, r_sup, r_sub, false, true, ctx);
            out.first_class = SemAtomClass::Op;
            out.last_class = SemAtomClass::Op;
            return out;
        }

        let op_box = self.compose_cached(&op.node, ctx);
        let op_w = op_box.frame.bounds.width;
        let with_left = self.compose_scripts_mode(src_len, op, l_sup, l_sub, true, true, ctx);
        let r_part = self.compose_scripts_mode(src_len, op, r_sup, r_sub, false, true, ctx);
        let left_pad = em_sub(with_left.frame.bounds.width, op_w).max(0);
        let tot_w = em_add(left_pad, r_part.frame.bounds.width);
        let asc = with_left
            .frame
            .bounds
            .ascent
            .max(r_part.frame.bounds.ascent);
        let desc = with_left
            .frame
            .bounds
            .descent
            .max(r_part.frame.bounds.descent);

        // `with_left.frame.items` holds `l_sup`, `l_sub`, and `op` (shifted right by `left_pad`);
        // `r_part.frame.items[1..]` holds `r_sup` and/or `r_sub` with command-relative spans!
        let mut combined = Vec::with_capacity(
            with_left.frame.items.len() + r_part.frame.items.len().saturating_sub(1),
        );
        combined.extend(with_left.frame.items.iter().cloned());
        for rit in r_part.frame.items.iter().skip(1) {
            combined.push(ChildItem {
                du: em_add(left_pad, rit.du),
                dv: rit.dv,
                rel_src_start: rit.rel_src_start,
                src_len: rit.src_len,
                content: rit.content.clone(),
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
    fn compose_fraction(
        &mut self,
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
        }
        let outer_ink = ctx.ink;

        if nice {
            let scale = ctx.total_scale(&self.consts);
            let n_box = self.compose_cached(&num.node, ctx.sup_ctx());
            let d_box = self.compose_cached(&den.node, ctx.sup_ctx());
            let slash = resolve_char_metrics(
                self.font,
                '/',
                '/',
                FontChoice::Roman,
                false,
                false,
                ctx.style,
                scale,
            );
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
            let kern_neg = -em_mul(em_ratio(ONE_EM, 2, 18), scale);
            let s_du = em_add(n_box.frame.bounds.width, kern_neg).max(0);
            let d_du = em_add(em_add(s_du, slash.bounds.width), kern_neg / 2).max(0);
            let tot_w = em_add(d_du, d_box.frame.bounds.width);
            let asc = slash
                .bounds
                .ascent
                .max(em_add(n_v, n_box.frame.bounds.ascent));
            let desc = slash.bounds.descent.max(d_box.frame.bounds.descent);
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
                                slot: FontSlot::MainRegular,
                                scale,
                                codepoint: u32::from('/'),
                                ink: PaintToken::Inherit,
                                bounds: slash.bounds,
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

        // Compose `num` starting in outer `ctx` so inline size/color switches take effect at their exact position,
        // then hoist any trailing `size_factor` / `frac_ink` onto the fraction bar, `den`, and closing delimiter!
        let n_box = self.compose_cached(&num.node, ctx.num_ctx());
        if let Some(sf) = size_factor {
            ctx.user_scale = sf;
        }
        if let Some(fi) = frac_ink {
            ctx.ink = fi;
        }
        let scale = ctx.total_scale(&self.consts);
        let d_box = self.compose_cached(&den.node, ctx.den_ctx());
        let is_disp = ctx.style == MathLevel::Disp;
        let hoisted_ink = if frac_ink.is_some() {
            ctx.ink
        } else {
            PaintToken::Inherit
        };

        let th = match rule_thickness {
            Some(explicit) => self.resolve_dim(explicit, ctx).max(0),
            None => em_mul(self.consts.fraction_rule_thickness, scale),
        };
        let axis = em_mul(self.consts.axis_height, scale);

        let (num_v, den_v) = if th == 0 {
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
            let n_gap_min = em_mul(
                if is_disp {
                    self.consts.fraction_num_display_style_gap_min
                } else {
                    self.consts.fraction_num_gap_min
                },
                scale,
            );
            let d_gap_min = em_mul(
                if is_disp {
                    self.consts.fraction_denom_display_style_gap_min
                } else {
                    self.consts.fraction_denom_gap_min
                },
                scale,
            );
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
        let null_delim_space = em_ratio(ONE_PT, 6, 5); // 1.2pt `\nulldelimiterspace`

        let mut children: Vec<ChildItem> = Vec::with_capacity(5);
        let mut cur_u: EmUnit = 0;

        let frac_asc = em_add(num_v, n_box.frame.bounds.ascent).max(em_add(axis, th / 2));
        let frac_desc = em_sub(d_box.frame.bounds.descent, den_v).max(em_sub(th / 2, axis));

        // Optional binomial / `\genfrac` delimiters (TeX Rule 15e: `2.4em` in display, `1.2em` otherwise).
        let delim_target = em_mul(
            if is_disp {
                em_from_f32(2.39)
            } else {
                em_from_f32(1.01)
            },
            scale,
        )
        .max(em_add(frac_asc, frac_desc));

        let mut final_asc = frac_asc;
        let mut final_desc = frac_desc;

        if open_delim.is_some() {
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
            children.push(ChildItem {
                du: cur_u,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::SubFrame(Arc::new(od)),
            });
            cur_u = em_add(cur_u, ow);
        } else {
            cur_u = em_add(cur_u, null_delim_space);
        }

        let bar_u = cur_u;
        if th > 0 {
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
        if close_delim.is_some() {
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
            children.push(ChildItem {
                du: cur_u,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::SubFrame(Arc::new(cd)),
            });
            cur_u = em_add(cur_u, cw);
        } else {
            cur_u = em_add(cur_u, null_delim_space);
        }

        let cls = if open_delim.is_some() || close_delim.is_some() {
            SemAtomClass::Ord
        } else {
            SemAtomClass::Inner
        };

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
            first_class: cls,
            last_class: cls,
            italic_corr: 0,
            accent_attach: cur_u / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    fn compose_radical(
        &mut self,
        src_len: u32,
        deg: Option<&SemanticItem>,
        body: &SemanticItem,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let rad_box = self.compose_cached(&body.node, ctx.cramped_ctx());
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
        let surd_frame = build_vertical_delimiter(
            self.font,
            &self.consts,
            Some('\u{221A}'),
            target_surd_h,
            scale,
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
        let mut final_asc = em_add(bar_top_v, extra_asc);
        let final_desc = rad_box
            .frame
            .bounds
            .descent
            .max(em_sub(surd_frame.bounds.descent, surd_dv));

        if let Some(d_it) = deg {
            let deg_ctx = TypesetCtx {
                style: MathLevel::SubScript,
                cramped: false,
                ..ctx
            };
            let deg_box = self.compose_cached(&d_it.node, deg_ctx);
            let k_before = em_mul(self.consts.radical_kern_before_degree, scale);
            let k_after = em_mul(self.consts.radical_kern_after_degree, scale);
            let deg_du = k_before.max(0);
            surd_du = em_add(em_add(deg_du, deg_box.frame.bounds.width), k_after).max(0);
            let surd_bot = em_sub(surd_dv, surd_frame.bounds.descent);
            let deg_bot = em_add(
                surd_bot,
                em_ratio(
                    surd_total,
                    self.consts.radical_degree_bottom_raise_percent,
                    100,
                ),
            );
            let deg_dv = em_add(deg_bot, deg_box.frame.bounds.descent);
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
        children.push(ChildItem {
            du: body_du,
            dv: bar_bottom_v,
            rel_src_start: 0,
            src_len,
            content: IrElement::RuleBar {
                width: body_w.max(ONE_EM / 4),
                thickness: th,
                ink: PaintToken::Inherit,
            },
        });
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

    fn compose_delim_group(
        &mut self,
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
        let mut max_above_axis = 0;
        let mut max_below_axis = 0;
        let mut cur_ctx = ctx;

        for (i, seg) in segments.iter().enumerate() {
            if i > 0 {
                middle_ctxs.push(cur_ctx);
            }
            let sb = self.compose_cached(&seg.node, cur_ctx);
            cur_ctx = advance_segment_ctx(&seg.node, cur_ctx);
            max_above_axis = max_above_axis.max(em_sub(sb.frame.bounds.ascent, axis));
            max_below_axis = max_below_axis.max(em_add(sb.frame.bounds.descent, axis));
            seg_boxes.push(sb);
        }

        // TeX Rule 19: `delta = max(above_axis, below_axis)`, target = `max(2*delta*901/1000, 2*delta - 5pt)`.
        let delta = max_above_axis.max(max_below_axis).max(0);
        let two_delta = em_add(delta, delta);
        let scaled_target = em_ratio(two_delta, 901, 1000);
        let shortfall_target = em_sub(two_delta, 5 * ONE_PT);
        let delim_h = scaled_target
            .max(shortfall_target)
            .max(em_ratio(ONE_EM, 4, 5));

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
                let mid_gap = em_mul(em_ratio(ONE_EM, 4, 18), mid_scale);
                cur_u = em_add(cur_u, mid_gap);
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
                cur_u = em_add(em_add(cur_u, mw), mid_gap);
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

    fn compose_accent(
        &mut self,
        src_len: u32,
        accent_ch: char,
        wide: bool,
        body: &SemanticItem,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let b_box = self.compose_cached(&body.node, ctx.cramped_ctx());
        let b_bounds = b_box.frame.bounds;
        let x_h = em_mul(self.consts.accent_base_height, scale);

        let acc_frame = if wide {
            build_wide_accent(
                self.font,
                accent_ch,
                b_bounds.width,
                scale,
                PaintToken::Inherit,
            )
        } else {
            let rc = resolve_char_metrics(
                self.font,
                accent_ch,
                accent_ch,
                FontChoice::Roman,
                false,
                false,
                ctx.style,
                scale,
            );
            Frame {
                role: FrameRole::Accent,
                bounds: rc.bounds,
                ink: PaintToken::Inherit,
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
                        scale,
                        codepoint: rc.codepoint,
                        ink: PaintToken::Inherit,
                        bounds: rc.bounds,
                    },
                }]),
            }
        };

        // TeX Rule 12: raise combining accent by `max(0, body.ascent - accent_base_height)`
        // and center on `b_box.accent_attach` (supporting both italic `top_accent` and `\skew`).
        let acc_dv = em_sub(b_bounds.ascent, x_h).max(0);
        let acc_du = em_sub(b_box.accent_attach, acc_frame.bounds.width / 2);
        let final_asc = b_bounds
            .ascent
            .max(em_add(acc_dv, acc_frame.bounds.ascent))
            .max(em_add(b_bounds.ascent, ONE_PT * 2));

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
                        dv: acc_dv,
                        rel_src_start: 0,
                        src_len: 0,
                        content: IrElement::SubFrame(Arc::new(acc_frame)),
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

    fn compose_bar_line(
        &mut self,
        src_len: u32,
        over: bool,
        body: &SemanticItem,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let inner_ctx = if over { ctx.cramped_ctx() } else { ctx };
        let b_box = self.compose_cached(&body.node, inner_ctx);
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

    fn compose_horiz_brace(
        &mut self,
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
        let scale = ctx.total_scale(&self.consts);
        let body_ctx = if is_square_bracket {
            TypesetCtx {
                style: MathLevel::Disp,
                cramped: over,
                ..ctx
            }
        } else {
            TypesetCtx {
                cramped: ctx.cramped || over,
                ..ctx
            }
        };
        let b_box = self.compose_cached(&body.node, body_ctx);
        let b_bounds = b_box.frame.bounds;
        let gap = em_mul(em_from_f32(0.15), scale);

        let brace_frame = if is_square_bracket {
            let th = match rule_thickness {
                Some(d) => self.resolve_dim(d, ctx).max(0),
                None => em_mul(em_from_f32(0.12), ctx.user_scale),
            };
            let arm_h = match arm_len {
                Some(d) => self.resolve_dim(d, ctx).max(0),
                None => em_mul(em_from_f32(0.7 * 0.430_555), ctx.user_scale),
            };
            let total_h = em_add(th, arm_h);
            let w = b_bounds.width.max(ONE_EM / 2);
            let leg_w = th.min(w);
            Frame {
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
            }
        } else {
            build_horizontal_stretchy(self.font, ch, b_bounds.width, scale, PaintToken::Inherit)
        };

        let tot_w = b_bounds.width.max(brace_frame.bounds.width);
        let b_du = (tot_w - b_bounds.width) / 2;
        let br_du = (tot_w - brace_frame.bounds.width) / 2;

        let (br_dv, final_asc, final_desc) = if over {
            let dv = em_add(em_add(b_bounds.ascent, gap), brace_frame.bounds.descent);
            (dv, em_add(dv, brace_frame.bounds.ascent), b_bounds.descent)
        } else {
            let dv = -em_add(em_add(b_bounds.descent, gap), brace_frame.bounds.ascent);
            (dv, b_bounds.ascent, em_sub(brace_frame.bounds.descent, dv))
        };
        let cls = if limits {
            SemAtomClass::Op
        } else {
            SemAtomClass::Ord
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
                        content: IrElement::SubFrame(Arc::new(brace_frame)),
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

    fn compose_stack(
        &mut self,
        _src_len: u32,
        base: &SemanticItem,
        over: Option<&SemanticItem>,
        under: Option<&SemanticItem>,
        class: SemAtomClass,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let b_box = self.compose_cached(&base.node, ctx);
        let o_box = over.map(|o| (o, self.compose_cached(&o.node, ctx.sup_ctx())));
        let u_box = under.map(|u| (u, self.compose_cached(&u.node, ctx.sub_ctx())));

        let max_w = b_box
            .frame
            .bounds
            .width
            .max(o_box.as_ref().map_or(0, |(_, b)| b.frame.bounds.width))
            .max(u_box.as_ref().map_or(0, |(_, b)| b.frame.bounds.width));

        let mut children = Vec::with_capacity(3);
        children.push(ChildItem {
            du: (max_w - b_box.frame.bounds.width) / 2,
            dv: 0,
            rel_src_start: base.rel_src_start,
            src_len: base.src_len,
            content: IrElement::SubFrame(b_box.frame.clone()),
        });

        let mut final_asc = b_box.frame.bounds.ascent;
        let mut final_desc = b_box.frame.bounds.descent;

        if let Some((o_it, ob)) = o_box {
            let gap = em_mul(self.consts.upper_limit_gap_min, scale);
            let dv = em_add(
                em_add(b_box.frame.bounds.ascent, gap),
                ob.frame.bounds.descent,
            );
            final_asc = final_asc.max(em_add(dv, ob.frame.bounds.ascent));
            children.push(ChildItem {
                du: (max_w - ob.frame.bounds.width) / 2,
                dv,
                rel_src_start: o_it.rel_src_start,
                src_len: o_it.src_len,
                content: IrElement::SubFrame(ob.frame),
            });
        }
        if let Some((u_it, ub)) = u_box {
            let gap = em_mul(self.consts.lower_limit_gap_min, scale);
            let dv = -em_add(
                em_add(b_box.frame.bounds.descent, gap),
                ub.frame.bounds.ascent,
            );
            final_desc = final_desc.max(em_sub(ub.frame.bounds.descent, dv));
            children.push(ChildItem {
                du: (max_w - ub.frame.bounds.width) / 2,
                dv,
                rel_src_start: u_it.rel_src_start,
                src_len: u_it.src_len,
                content: IrElement::SubFrame(ub.frame),
            });
        }

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Scripts,
                bounds: Bounds::new(max_w, final_asc, final_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            first_class: class,
            last_class: class,
            italic_corr: 0,
            accent_attach: max_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    fn compose_ext_arrow(
        &mut self,
        _src_len: u32,
        arrow_ch: char,
        over: Option<&SemanticItem>,
        under: Option<&SemanticItem>,
        min_width_em: EmUnit,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        let scale = ctx.total_scale(&self.consts);
        let pad = em_mul(em_ratio(ONE_EM, 6, 18), scale);
        let o_box = over.map(|o| (o, self.compose_cached(&o.node, ctx.sup_ctx())));
        let u_box = under.map(|u| (u, self.compose_cached(&u.node, ctx.sub_ctx())));
        let label_w = o_box
            .as_ref()
            .map_or(0, |(_, b)| b.frame.bounds.width)
            .max(u_box.as_ref().map_or(0, |(_, b)| b.frame.bounds.width));
        let target_w = em_add(label_w, em_add(pad, pad)).max(em_mul(min_width_em, scale));

        let arr_frame = if matches!(arrow_ch, '\u{E408}'..='\u{E42E}') {
            compose_mhchem_stretched(self.font, &self.consts, arrow_ch, target_w, scale)
        } else {
            build_horizontal_stretchy(self.font, arrow_ch, target_w, scale, PaintToken::Inherit)
        };
        let tot_w = arr_frame.bounds.width.max(target_w);
        let gap = em_mul(em_from_f32(0.10), scale);

        let mut final_asc = arr_frame.bounds.ascent;
        let mut final_desc = arr_frame.bounds.descent;
        let mut children = Vec::with_capacity(3);
        children.push(ChildItem {
            du: (tot_w - arr_frame.bounds.width) / 2,
            dv: 0,
            rel_src_start: 0,
            src_len: 0,
            content: IrElement::SubFrame(Arc::new(arr_frame)),
        });

        if let Some((o_it, ob)) = o_box {
            let dv = em_add(em_add(final_asc, gap), ob.frame.bounds.descent);
            final_asc = final_asc.max(em_add(dv, ob.frame.bounds.ascent));
            children.push(ChildItem {
                du: (tot_w - ob.frame.bounds.width) / 2,
                dv,
                rel_src_start: o_it.rel_src_start,
                src_len: o_it.src_len,
                content: IrElement::SubFrame(ob.frame),
            });
        }
        if let Some((u_it, ub)) = u_box {
            let dv = -em_add(em_add(final_desc, gap), ub.frame.bounds.ascent);
            final_desc = final_desc.max(em_sub(ub.frame.bounds.descent, dv));
            children.push(ChildItem {
                du: (tot_w - ub.frame.bounds.width) / 2,
                dv,
                rel_src_start: u_it.rel_src_start,
                src_len: u_it.src_len,
                content: IrElement::SubFrame(ub.frame),
            });
        }

        ComposedBox {
            frame: Arc::new(Frame {
                role: FrameRole::Scripts,
                bounds: Bounds::new(tot_w, final_asc, final_desc),
                ink: ctx.ink,
                surface: PaintToken::Inherit,
                border: None,
                edit_zone: false,
                items: children.into(),
            }),
            first_class: SemAtomClass::Rel,
            last_class: SemAtomClass::Rel,
            italic_corr: 0,
            accent_attach: tot_w / 2,
            is_one_char: false,
            slant_in_advance: false,
        }
    }

    // ========================================================================
    // Two-Tier `amsmath` / `array` Grid Decoupler (**INV-6**)
    // ========================================================================

    fn compose_table(&mut self, src_len: u32, spec: &TableSpec, ctx: TypesetCtx) -> ComposedBox {
        let mut cell_ctx = ctx;
        if let Some(cs) = spec.cell_style {
            cell_ctx.style = cs;
            cell_ctx.cramped = false;
        }
        if spec.cell_cramped {
            cell_ctx.cramped = true;
        }
        let scale = cell_ctx.total_scale(&self.consts);
        let num_rows = spec.rows.len();
        let num_cols = spec.cols.len().max(1);

        if num_rows == 0 {
            return ComposedBox {
                frame: Arc::new(Frame::blank(FrameRole::Table, false)),
                first_class: SemAtomClass::Ord,
                last_class: SemAtomClass::Ord,
                italic_corr: 0,
                accent_attach: 0,
                is_one_char: false,
                slant_in_advance: false,
            };
        }

        // TIER 1: Compose each `(row, col)` cell independently into `Arc<Frame>` (`FrameRole::TableCell`),
        // hitting `cache.table_cells` (`cells_reused`) when untouched (**INV-6**)!
        let mut cell_grid: Vec<Vec<(u32, u32, Arc<Frame>)>> = Vec::with_capacity(num_rows);
        let mut col_widths = vec![0; num_cols];
        let strut_asc = em_mul(spec.strut_ascent_em, cell_ctx.user_scale);
        let strut_desc = em_mul(spec.strut_descent_em, cell_ctx.user_scale);
        let mut row_ascents = vec![strut_asc; num_rows];
        let mut row_descents = vec![strut_desc; num_rows];

        for (r, row) in spec.rows.iter().enumerate() {
            let mut row_frames = Vec::with_capacity(row.cells.len());
            for (c, cell_item) in row.cells.iter().enumerate() {
                let odd_pair_col = spec.is_pair_alignment && (c % 2 == 1);
                let cell_key = (
                    cell_ctx.cache_key(cell_item.node.ir_hash128, &self.consts),
                    odd_pair_col,
                );
                let cell_frame = if let Some(cached_cell) = self.cache.table_cells.get(&cell_key) {
                    self.counts.cells_reused = self.counts.cells_reused.saturating_add(1);
                    Arc::clone(cached_cell)
                } else {
                    self.counts.cells_computed = self.counts.cells_computed.saturating_add(1);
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
                            .frame
                        }
                        _ => {
                            let b = self.compose_cached(&cell_item.node, cell_ctx);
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
                    self.cache.table_cells.insert(cell_key, Arc::clone(&built));
                    built
                };

                if c < col_widths.len() {
                    col_widths[c] = col_widths[c].max(cell_frame.bounds.width);
                }
                row_ascents[r] = row_ascents[r].max(cell_frame.bounds.ascent);
                row_descents[r] = row_descents[r].max(cell_frame.bounds.descent);
                row_frames.push((cell_item.rel_src_start, cell_item.src_len, cell_frame));
            }
            cell_grid.push(row_frames);
        }

        // TIER 2: Compute column `u` positions, row `v` baselines, rules, backgrounds, and delimiters
        // strictly from cached `Bounds` (**INV-6**)!
        if let Some(mw) = spec.min_width
            && !col_widths.is_empty()
        {
            col_widths[0] = col_widths[0].max(self.resolve_dim(mw, cell_ctx).max(0));
        }
        let mut col_starts = vec![0; num_cols];
        let mut v_rule_u: Vec<EmUnit>;
        let grid_inner_w: EmUnit;
        type ExtraFrameSlot = Option<(usize, u32, u32, Arc<Frame>)>;
        let mut active_array_layout: Option<(&[TableSlot], Vec<EmUnit>, Vec<ExtraFrameSlot>)> =
            None;

        if let Some(slots) = &spec.array_slots {
            let active_user_cols = spec
                .rows
                .iter()
                .map(|r| r.cells.len())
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
                        let sep_box = self.compose_cached(&sep_it.node, cell_ctx);
                        let mut used_in_any_row = false;
                        for (r, row) in spec.rows.iter().enumerate() {
                            if row.cells.len() >= *min_user_cols {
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
                let edge_pad = em_mul(spec.edge_pad_em, cell_ctx.user_scale);
                v_rule_u.push(edge_pad / 2);
                grid_inner_w = em_add(edge_pad, edge_pad);
            } else {
                let scale_pad = |em: EmUnit| em_mul(em, cell_ctx.user_scale);
                let first_lpad = scale_pad(active_slots[0].left_pad_em());
                v_rule_u.push(first_lpad / 2);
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
                v_rule_u.push(em_add(cur_u, last_rpad / 2));
                grid_inner_w = em_add(cur_u, last_rpad);
            }

            active_array_layout = Some((active_slots, slot_starts, extra_frames));
        } else {
            let edge_pad = em_mul(spec.edge_pad_em, cell_ctx.user_scale);
            v_rule_u = Vec::with_capacity(num_cols + 1);
            let mut cur_col_u = edge_pad;
            v_rule_u.push(edge_pad / 2);

            for (c, &col_w) in col_widths.iter().enumerate().take(num_cols) {
                col_starts[c] = cur_col_u;
                cur_col_u = em_add(cur_col_u, col_w);
                let gap = spec
                    .cols
                    .get(c)
                    .map_or(0, |cs| self.resolve_dim(cs.gap_after, cell_ctx));
                v_rule_u.push(em_add(cur_col_u, gap / 2));
                cur_col_u = em_add(cur_col_u, gap);
            }
            grid_inner_w = em_add(cur_col_u, edge_pad);
        }

        // Compute relative row baselines downward from row 0 (`rel_v[0] = 0`).
        let base_skip = em_mul(spec.row_baseline_em, cell_ctx.user_scale);
        let line_gap = em_mul(spec.row_line_gap_em, cell_ctx.user_scale);
        let rule_th = em_ratio(ONE_PT, 2, 5);
        let mut rel_row_v = vec![0; num_rows];
        for r in 1..num_rows {
            let extra = self.resolve_dim(spec.rows[r - 1].extra_space, cell_ctx);
            let h_rule_pad = if spec
                .h_rules
                .get(r)
                .is_some_and(|&rk| rk != StrokeKind::None)
            {
                4 * ONE_PT
            } else {
                0
            };
            let min_dist = em_add(em_add(row_descents[r - 1], row_ascents[r]), line_gap);
            let step = base_skip.max(min_dist);
            rel_row_v[r] = em_sub(rel_row_v[r - 1], em_add(em_add(step, extra), h_rule_pad));
        }

        let top_rel = (0..num_rows)
            .map(|r| em_add(rel_row_v[r], row_ascents[r]))
            .max()
            .unwrap_or(0);
        let bot_rel = (0..num_rows)
            .map(|r| em_sub(rel_row_v[r], row_descents[r]))
            .min()
            .unwrap_or(0);
        let total_grid_h = em_sub(top_rel, bot_rel).max(0);
        let axis = em_mul(self.consts.axis_height, ctx.total_scale(&self.consts));

        // Shift `rel_row_v` so the table's vertical anchor (`Top`, `Axis`, or `Bot`) sits at `v = 0`!
        let anchor_shift = match spec.anchor {
            VertAnchor::Top => 0,
            VertAnchor::Bot => -rel_row_v[num_rows - 1],
            VertAnchor::Axis => {
                let cur_mid = (top_rel + bot_rel) / 2;
                em_sub(axis, cur_mid)
            }
        };

        let grid_asc = em_add(top_rel, anchor_shift).max(0);
        let grid_desc = (-em_add(bot_rel, anchor_shift)).max(0);

        // Optional outer extensible delimiters (`pmatrix`, `bmatrix`, `cases`, `rcases`).
        let open_f = spec.open_delim.map(|ch| {
            build_vertical_delimiter(
                self.font,
                &self.consts,
                Some(ch),
                total_grid_h,
                scale,
                PaintToken::Inherit,
            )
        });
        let close_f = spec.close_delim.map(|ch| {
            build_vertical_delimiter(
                self.font,
                &self.consts,
                Some(ch),
                total_grid_h,
                scale,
                PaintToken::Inherit,
            )
        });

        let delim_pad = if open_f.is_some() || close_f.is_some() {
            em_mul(em_ratio(ONE_EM, 2, 18), scale)
        } else {
            0
        };

        let mut children: Vec<ChildItem> = Vec::with_capacity(num_rows * num_cols + 8);
        let mut grid_u_offset = 0;
        let mut final_asc = grid_asc;
        let mut final_desc = grid_desc;

        if let Some(of) = open_f {
            final_asc = final_asc.max(of.bounds.ascent);
            final_desc = final_desc.max(of.bounds.descent);
            let ow = of.bounds.width;
            children.push(ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::SubFrame(Arc::new(of)),
            });
            grid_u_offset = em_add(ow, delim_pad);
        }

        // Column, row, & cell background fills (`\columncolor`, `\rowcolor`, `\cellcolor`),
        // horizontal `\hline`s, and positioned `TableCell` `SubFrame`s!
        for (r, row_cells) in cell_grid.into_iter().enumerate() {
            let rv = em_add(rel_row_v[r], anchor_shift);

            if spec.rows[r].row_surface.is_explicit() {
                let bg_frame = Frame {
                    role: FrameRole::Boxed,
                    bounds: Bounds::new(grid_inner_w, row_ascents[r], row_descents[r]),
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

            // Per-cell / per-column background fills (`\cellcolor` overrides `\rowcolor` > `\columncolor`).
            for (c, &c_start) in col_starts.iter().enumerate() {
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
                if eff_surf.is_explicit() && col_widths[c] > 0 {
                    let bg_frame = Frame {
                        role: FrameRole::Boxed,
                        bounds: Bounds::new(col_widths[c], row_ascents[r], row_descents[r]),
                        ink: PaintToken::Inherit,
                        surface: eff_surf,
                        border: None,
                        edit_zone: false,
                        items: Arc::from(&[][..]),
                    };
                    children.push(ChildItem {
                        du: em_add(grid_u_offset, c_start),
                        dv: rv,
                        rel_src_start: 0,
                        src_len: 0,
                        content: IrElement::SubFrame(Arc::new(bg_frame)),
                    });
                }
            }

            if let Some(&rk) = spec.h_rules.get(r)
                && rk != StrokeKind::None
            {
                let h_v = if r == 0 {
                    em_add(rv, row_ascents[0] + ONE_PT)
                } else {
                    let prev_bot =
                        em_sub(em_add(rel_row_v[r - 1], anchor_shift), row_descents[r - 1]);
                    let cur_top = em_add(rv, row_ascents[r]);
                    (prev_bot + cur_top) / 2
                };
                emit_styled_rule_segments(
                    &mut children,
                    rk,
                    grid_u_offset,
                    h_v,
                    grid_inner_w,
                    rule_th,
                    true,
                    src_len,
                );
            }

            if let Some((active_slots, slot_starts, extra_frames)) = &active_array_layout {
                let row_user_len = row_cells.len();
                let mut cell_opts: Vec<Option<(u32, u32, Arc<Frame>)>> =
                    row_cells.into_iter().map(Some).collect();
                for (k, slot) in active_slots.iter().enumerate() {
                    match slot {
                        TableSlot::UserCol { col_idx, align, .. } => {
                            if let Some((rel_s, s_len, cell_frame)) =
                                cell_opts.get_mut(*col_idx).and_then(Option::take)
                            {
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
                        TableSlot::ExtraCol { .. } => {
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

        // Bottom `\hline` / `\hdashline` if present.
        if let Some(&bot_rk) = spec.h_rules.get(num_rows)
            && bot_rk != StrokeKind::None
        {
            let bot_v = em_sub(
                em_add(rel_row_v[num_rows - 1], anchor_shift),
                row_descents[num_rows - 1] + ONE_PT,
            );
            emit_styled_rule_segments(
                &mut children,
                bot_rk,
                grid_u_offset,
                bot_v,
                grid_inner_w,
                rule_th,
                true,
                src_len,
            );
        }

        // Vertical `|` / `:` rules in `array`!
        for (v_idx, &v_kind) in spec.v_rules.iter().enumerate() {
            if v_kind != StrokeKind::None
                && let Some(&ru) = v_rule_u.get(v_idx)
            {
                emit_styled_rule_segments(
                    &mut children,
                    v_kind,
                    em_add(grid_u_offset, ru),
                    -grid_desc,
                    em_add(grid_asc, grid_desc),
                    rule_th,
                    false,
                    src_len,
                );
            }
        }

        let mut total_w = em_add(grid_u_offset, grid_inner_w);
        if let Some(cf) = close_f {
            total_w = em_add(total_w, delim_pad);
            final_asc = final_asc.max(cf.bounds.ascent);
            final_desc = final_desc.max(cf.bounds.descent);
            let cw = cf.bounds.width;
            children.push(ChildItem {
                du: total_w,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::SubFrame(Arc::new(cf)),
            });
            total_w = em_add(total_w, cw);
        }

        let cls = if spec.open_delim.is_some() || spec.close_delim.is_some() {
            SemAtomClass::Inner
        } else {
            SemAtomClass::Ord
        };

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
        }
    }

    fn compose_error_box(&mut self, src_len: u32, label: &str, ctx: TypesetCtx) -> ComposedBox {
        let scale = em_ratio(ctx.user_scale, 4, 5);
        let pad = 2 * ONE_PT;
        let rule_th = ONE_PT / 2;
        let mut children = Vec::with_capacity(label.len());
        let mut cur_u = pad + rule_th;
        let mut max_asc = em_mul(em_from_f32(0.65), scale);
        let mut max_desc = em_mul(em_from_f32(0.15), scale);

        for ch in label.chars().take(24) {
            let rc = resolve_char_metrics(
                self.font,
                ch,
                ch,
                FontChoice::Mono,
                false,
                true,
                ctx.style,
                scale,
            );
            max_asc = max_asc.max(rc.bounds.ascent);
            max_desc = max_desc.max(rc.bounds.descent);
            children.push(ChildItem {
                du: cur_u,
                dv: 0,
                rel_src_start: 0,
                src_len,
                content: IrElement::CharAtom {
                    slot: FontSlot::MonoRegular,
                    scale,
                    codepoint: u32::from(ch),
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

    fn compose_vbox(
        &mut self,
        body: &SemanticItem,
        anchor: VertAnchor,
        width: Option<SemDim>,
        is_text_par: bool,
        ctx: TypesetCtx,
    ) -> ComposedBox {
        if width.is_none() && !vbox_has_linebreak(&body.node, is_text_par) {
            let inner = self.compose_cached(&body.node, ctx);
            let b = inner.frame.bounds;
            let axis = em_mul(self.consts.axis_height, ctx.total_scale(&self.consts));
            let (dv, asc, desc) = match anchor {
                VertAnchor::Top | VertAnchor::Bot => (0, b.ascent, b.descent),
                VertAnchor::Axis => {
                    let mid = (b.ascent - b.descent) / 2;
                    let shift = em_sub(axis, mid);
                    (
                        shift,
                        em_add(b.ascent, shift).max(0),
                        em_sub(b.descent, shift).max(0),
                    )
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
        let lines = if is_text_par {
            self.compose_text_par_lines(body, target_w, ctx)
        } else {
            self.compose_math_par_lines(body, target_w, ctx)
        };

        let scale = ctx.total_scale(&self.consts);
        let baselineskip = em_mul(em_from_f32(1.2), scale);
        let lineskip = em_mul(em_from_f32(0.1), scale);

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

    fn compose_text_par_lines(
        &mut self,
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

        let flush_word = |parts: &mut Vec<WordPart>,
                          pending: &mut Option<(EmUnit, bool)>,
                          out: &mut Vec<ParItem>| {
            if parts.is_empty() {
                return;
            }
            if let Some((sp_w, breakable)) = pending.take()
                && !out.is_empty()
                && !matches!(out.last(), Some(ParItem::ForcedBreak(_)))
            {
                out.push(ParItem::Glue {
                    width: sp_w,
                    stretch: sp_w / 2,
                    shrink: sp_w / 3,
                    breakable,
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
                    flush_word(&mut cur_word_parts, &mut pending_space, &mut raw_items);
                    pending_space = None;
                    raw_items.push(ParItem::ForcedBreak(item_rel_start));
                }
                SemanticKind::WordSpace { breakable } => {
                    flush_word(&mut cur_word_parts, &mut pending_space, &mut raw_items);
                    let sp_w = self.resolve_dim(SemDim::font_em(ONE_EM / 4), active_ctx);
                    let can_break = *breakable && pending_space.is_none_or(|(_, b)| b);
                    pending_space = Some((sp_w, can_break));
                }
                _ => {
                    let cbox = self.compose_cached(&item.node, active_ctx);
                    cur_word_parts.push(WordPart {
                        rel_src_start: item_rel_start,
                        src_len: item.src_len,
                        bounds: cbox.frame.bounds,
                        frame: cbox.frame,
                    });
                }
            }
        }
        flush_word(&mut cur_word_parts, &mut pending_space, &mut raw_items);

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
                stacked.push(assemble_par_line(&piece, 0.0, fallback_rel));
            }
        }
        if stacked.is_empty() {
            stacked.push(make_empty_stacked_line(body.rel_src_start));
        }
        stacked
    }

    fn compose_math_par_lines(
        &mut self,
        body: &SemanticItem,
        target_w: Option<EmUnit>,
        init_ctx: TypesetCtx,
    ) -> Vec<StackedLine> {
        let top_items: &[SemanticItem] = match &body.node.kind {
            SemanticKind::Row { items, .. } => items,
            _ => std::slice::from_ref(body),
        };
        let base_rel = match &body.node.kind {
            SemanticKind::Row { .. } => body.rel_src_start,
            _ => 0,
        };

        // Split top-level items on `LineBreak`.
        let mut chunks: Vec<(&[SemanticItem], u32)> = Vec::new();
        let mut start = 0usize;
        let mut fallback_rel = base_rel;
        for (i, it) in top_items.iter().enumerate() {
            if matches!(it.node.kind, SemanticKind::LineBreak) {
                chunks.push((&top_items[start..i], fallback_rel));
                fallback_rel = base_rel.saturating_add(it.rel_src_start);
                start = i + 1;
            }
        }
        chunks.push((&top_items[start..], fallback_rel));

        let mut out_lines: Vec<StackedLine> = Vec::new();
        for (slice, fb_rel) in chunks {
            self.compose_math_chunk_lines(
                slice,
                base_rel,
                fb_rel,
                target_w,
                init_ctx,
                &mut out_lines,
            );
        }
        if out_lines.is_empty() {
            out_lines.push(make_empty_stacked_line(base_rel));
        }
        out_lines
    }

    /// Single-pass `O(N)` math chunk composer and line cutter:
    /// composes each atom once, resolves TeX Appendix G Rule 5/6 & Rule 20 spacing once,
    /// and cuts lines at `Bin` / `Rel` / `Punct` break candidates in `O(1)` per candidate
    /// via cumulative baseline offsets.
    fn compose_math_chunk_lines(
        &mut self,
        slice: &[SemanticItem],
        base_rel: u32,
        fallback_rel: u32,
        target_w: Option<EmUnit>,
        init_ctx: TypesetCtx,
        out_lines: &mut Vec<StackedLine>,
    ) {
        struct MathParEntry {
            abs_rel_start: u32,
            src_len: u32,
            cbox: ComposedBox,
            is_glue: bool,
            style_at_entry: MathLevel,
            scale_at_entry: EmUnit,
        }

        struct MathSeqFrame<'a> {
            slice: &'a [SemanticItem],
            idx: usize,
            base_rel_start: u32,
            restore_scale_ink: Option<(EmUnit, PaintToken)>,
        }

        if slice.is_empty() {
            out_lines.push(make_empty_stacked_line(fallback_rel));
            return;
        }

        let mut active_ctx = init_ctx;
        let mut non_script_next = false;
        let mut entries: Vec<MathParEntry> = Vec::with_capacity(slice.len());
        let mut stack: Vec<MathSeqFrame<'_>> = vec![MathSeqFrame {
            slice,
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

            if let SemanticKind::StyleChange {
                style,
                cramped,
                scale_factor,
                ink,
                non_script,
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
                if let Some(paint) = ink {
                    active_ctx.ink = *paint;
                }
                if *non_script {
                    non_script_next = true;
                }
                continue;
            }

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

            let is_glue = matches!(
                item.node.kind,
                SemanticKind::Kern(_) | SemanticKind::WordSpace { .. } | SemanticKind::LineBreak
            );
            let drop_in_script = non_script_next
                && is_glue
                && matches!(active_ctx.style, MathLevel::Script | MathLevel::SubScript);
            non_script_next = false;
            if drop_in_script {
                continue;
            }

            let cbox = self.compose_cached(&item.node, active_ctx);
            entries.push(MathParEntry {
                abs_rel_start: item_rel_start,
                src_len: item.src_len,
                cbox,
                is_glue,
                style_at_entry: active_ctx.style,
                scale_at_entry: active_ctx.total_scale(&self.consts),
            });
        }

        if entries.is_empty() {
            out_lines.push(make_empty_stacked_line(fallback_rel));
            return;
        }

        // Resolve TeX Rule 5 & 6 (`Bin -> Ord`) once across the full math chunk!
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
                let prev_cls = (pos > 0).then(|| eff_last[atom_indices[pos - 1]]);
                let next_cls = atom_indices.get(pos + 1).map(|&ni| eff_first[ni]);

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

        // Compute cumulative unbroken `u_pos[idx]` in O(N) using TeX Rule 20 spacing!
        let mut u_pos: Vec<EmUnit> = Vec::with_capacity(entries.len());
        let mut cur_u: EmUnit = 0;
        let mut prev_atom_class: Option<SemAtomClass> = None;
        for (idx, entry) in entries.iter().enumerate() {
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
            u_pos.push(cur_u);
            cur_u = em_add(cur_u, entry.cbox.frame.bounds.width);
        }
        let total_unbroken_w = cur_u;

        // Collect allowed top-level break points (`Bin`, `Rel` not before `Rel`, `Punct`).
        let mut break_atoms: Vec<usize> = Vec::new();
        for (pos, &e_idx) in atom_indices.iter().enumerate() {
            if pos + 1 >= atom_indices.len() {
                break;
            }
            let cls = eff_last[e_idx];
            let next_cls = eff_first[atom_indices[pos + 1]];
            let allowed = matches!(cls, SemAtomClass::Bin | SemAtomClass::Punct)
                || (cls == SemAtomClass::Rel && next_cls != SemAtomClass::Rel);
            if allowed {
                break_atoms.push(e_idx);
            }
        }

        let build_line_range =
            |start_idx: usize, end_excl: usize, u_origin: EmUnit, end_u: EmUnit| -> StackedLine {
                let mut min_rel = u32::MAX;
                let mut max_end = 0u32;
                let mut max_asc: EmUnit = 0;
                let mut max_desc: EmUnit = 0;
                let mut atom_count = 0usize;

                for e in &entries[start_idx..end_excl] {
                    let s = e.abs_rel_start;
                    min_rel = min_rel.min(s);
                    max_end = max_end.max(s.saturating_add(e.src_len));
                    let fb = e.cbox.frame.bounds;
                    max_asc = max_asc.max(fb.ascent);
                    max_desc = max_desc.max(fb.descent);
                    if !e.is_glue {
                        atom_count += 1;
                    }
                }
                if min_rel == u32::MAX {
                    return make_empty_stacked_line(fallback_rel);
                }

                let mut children = Vec::with_capacity(atom_count);
                for idx in start_idx..end_excl {
                    let e = &entries[idx];
                    if !e.is_glue {
                        children.push(ChildItem {
                            du: em_sub(u_pos[idx], u_origin),
                            dv: 0,
                            rel_src_start: e.abs_rel_start.saturating_sub(min_rel),
                            src_len: e.src_len,
                            content: IrElement::SubFrame(Arc::clone(&e.cbox.frame)),
                        });
                    }
                }

                let line_w = em_sub(end_u, u_origin).max(0);
                let bounds = Bounds::new(line_w, max_asc, max_desc);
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
            };

        let Some(tw) = target_w else {
            out_lines.push(build_line_range(0, entries.len(), 0, total_unbroken_w));
            return;
        };
        if total_unbroken_w <= tw || break_atoms.is_empty() {
            out_lines.push(build_line_range(0, entries.len(), 0, total_unbroken_w));
            return;
        }

        // Strict O(N) two-pointer greedy cut over `break_atoms` (`b_cursor` only advances!).
        let mut line_start = 0usize;
        let mut is_first_line = true;
        let mut b_cursor = 0usize;

        while line_start < entries.len() {
            let u_origin = if is_first_line { 0 } else { u_pos[line_start] };
            let rem_w = em_sub(total_unbroken_w, u_origin);
            if rem_w <= tw {
                out_lines.push(build_line_range(
                    line_start,
                    entries.len(),
                    u_origin,
                    total_unbroken_w,
                ));
                break;
            }

            while b_cursor < break_atoms.len() && break_atoms[b_cursor] < line_start {
                b_cursor += 1;
            }
            if b_cursor >= break_atoms.len() {
                out_lines.push(build_line_range(
                    line_start,
                    entries.len(),
                    u_origin,
                    total_unbroken_w,
                ));
                break;
            }

            let mut best_brk: Option<usize> = None;
            while b_cursor < break_atoms.len() {
                let brk = break_atoms[b_cursor];
                let end_u = em_add(u_pos[brk], entries[brk].cbox.frame.bounds.width);
                if em_sub(end_u, u_origin) <= tw {
                    best_brk = Some(brk);
                    b_cursor += 1;
                } else {
                    break;
                }
            }

            let chosen_brk = best_brk.unwrap_or_else(|| {
                let brk = break_atoms[b_cursor];
                b_cursor += 1;
                brk
            });
            let end_u = em_add(
                u_pos[chosen_brk],
                entries[chosen_brk].cbox.frame.bounds.width,
            );
            out_lines.push(build_line_range(
                line_start,
                chosen_brk + 1,
                u_origin,
                end_u,
            ));

            // Discard glue immediately following the break (`tex.web §879`).
            let mut next_start = chosen_brk + 1;
            while next_start < entries.len() && entries[next_start].is_glue {
                next_start += 1;
            }
            line_start = next_start;
            is_first_line = false;
        }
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

fn vbox_has_linebreak(node: &SemanticNode, is_text_par: bool) -> bool {
    match &node.kind {
        SemanticKind::LineBreak => true,
        SemanticKind::Row { items, .. } => {
            if is_text_par && is_inline_math_row(node) {
                return false;
            }
            items
                .iter()
                .any(|it| vbox_has_linebreak(&it.node, is_text_par))
        }
        SemanticKind::MathChoice { choices } => choices
            .iter()
            .any(|it| vbox_has_linebreak(&it.node, is_text_par)),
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

fn assemble_par_line(slice: &[ParItem], ratio: f64, fallback_rel: u32) -> StackedLine {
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
            ParItem::ForcedBreak(_) => {}
        }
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
            ParItem::ForcedBreak(_) => (0, 0, 0),
        };
        pref_w[i + 1] = pref_w[i] + iw;
        pref_st[i + 1] = pref_st[i] + ist;
        pref_sh[i + 1] = pref_sh[i] + ish;
    }

    if pref_w[n] <= i64::from(width) {
        return vec![assemble_par_line(&items, 0.0, fallback_rel)];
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
        if matches!(
            it,
            ParItem::Glue {
                breakable: true,
                ..
            }
        ) && i > 0
            && matches!(items[i - 1], ParItem::Box(_))
        {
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
        let nat = pref_w[end] - pref_w[start];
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
                    break;
                }
                if !overfull && badness > tol {
                    continue;
                }
                let mut d = (LINE_PENALTY + badness.min(INF_BAD)).powi(2);
                if overfull {
                    let start = line_from(a, b);
                    let end = breaks[b];
                    let excess =
                        (pref_w[end] - pref_w[start]) - (pref_sh[end] - pref_sh[start]) - w_target;
                    d += 1e9 * (excess.max(0) as f64 / f64::from(ONE_EM));
                }
                if best[a].0 + d < best[b].0 {
                    best[b] = (best[a].0 + d, a);
                }
                if overfull {
                    break;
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
        out.push(assemble_par_line(&items[start..end], ratio, fallback_rel));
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
            SemanticKind::OpAtom { limits, .. } => {
                return match limits {
                    SemLimits::AboveBelow => true,
                    SemLimits::Side => false,
                    SemLimits::AutoDisp => style == MathLevel::Disp,
                };
            }
            SemanticKind::SideSet { op, .. } => cur = &op.node,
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

fn extract_single_char_gid(
    font: &dyn MathFont,
    node: &SemanticNode,
    style: MathLevel,
) -> Option<u16> {
    let mut cur = node;
    while let SemanticKind::Row {
        items,
        is_brace_scope: false,
        ..
    } = &cur.kind
        && items.len() == 1
    {
        cur = &items[0].node;
    }
    if let SemanticKind::Sym {
        raw_ch,
        styled_ch,
        in_text: false,
        ..
    } = &cur.kind
    {
        let ch = if font.glyph(*styled_ch).is_some() {
            *styled_ch
        } else {
            *raw_ch
        };
        let gm = match style {
            MathLevel::Script => font.script_glyph(ch, 1),
            MathLevel::SubScript => font.script_glyph(ch, 2),
            _ => font.glyph(ch),
        }?;
        return Some(gm.glyph_id);
    }
    None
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
