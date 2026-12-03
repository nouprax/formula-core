//! Fixed-point `EmUnit` OpenType `MATH` & split-font metric resolver (`FontSlot`).

use std::sync::Arc;

use crate::font::{Corner, GlyphMetrics, MathConstants, MathFont};
use crate::ir::{
    Bounds, ChildItem, EmUnit, FontSlot, Frame, FrameRole, IrElement, ONE_EM, ONE_PT, PaintToken,
    em_add, em_from_f32, em_mul, em_ratio, em_sub, em_to_f32,
};
use crate::semantic::{FontChoice, MathLevel};

/// Pre-converted fixed-point OpenType `MATH` constants in [`EmUnit`] at `1.0 em`.
#[derive(Copy, Clone, Debug)]
pub(crate) struct FixedMathConsts {
    pub(crate) script_scale: EmUnit,
    pub(crate) script_script_scale: EmUnit,
    pub(crate) axis_height: EmUnit,
    pub(crate) accent_base_height: EmUnit,
    pub(crate) subscript_shift_down: EmUnit,
    pub(crate) subscript_top_max: EmUnit,
    pub(crate) subscript_baseline_drop_min: EmUnit,
    pub(crate) superscript_baseline_drop_max: EmUnit,
    pub(crate) superscript_bottom_min: EmUnit,
    pub(crate) superscript_shift_up: EmUnit,
    pub(crate) superscript_shift_up_cramped: EmUnit,
    pub(crate) sub_superscript_gap_min: EmUnit,
    pub(crate) superscript_bottom_max_with_subscript: EmUnit,
    pub(crate) space_after_script: EmUnit,
    pub(crate) display_operator_min_height: EmUnit,
    pub(crate) stack_top_shift_up: EmUnit,
    pub(crate) stack_top_display_style_shift_up: EmUnit,
    pub(crate) stack_bottom_shift_down: EmUnit,
    pub(crate) stack_bottom_display_style_shift_down: EmUnit,
    pub(crate) stack_gap_min: EmUnit,
    pub(crate) stack_display_style_gap_min: EmUnit,
    pub(crate) stretch_stack_gap_above_min: EmUnit,
    pub(crate) stretch_stack_gap_below_min: EmUnit,
    pub(crate) fraction_numerator_shift_up: EmUnit,
    pub(crate) fraction_numerator_display_style_shift_up: EmUnit,
    pub(crate) fraction_denominator_shift_down: EmUnit,
    pub(crate) fraction_denominator_display_style_shift_down: EmUnit,
    pub(crate) fraction_num_gap_min: EmUnit,
    pub(crate) fraction_num_display_style_gap_min: EmUnit,
    pub(crate) fraction_rule_thickness: EmUnit,
    pub(crate) fraction_denom_gap_min: EmUnit,
    pub(crate) fraction_denom_display_style_gap_min: EmUnit,
    pub(crate) overbar_vertical_gap: EmUnit,
    pub(crate) overbar_rule_thickness: EmUnit,
    pub(crate) overbar_extra_ascender: EmUnit,
    pub(crate) underbar_vertical_gap: EmUnit,
    pub(crate) underbar_rule_thickness: EmUnit,
    pub(crate) underbar_extra_descender: EmUnit,
    pub(crate) radical_vertical_gap: EmUnit,
    pub(crate) radical_display_style_vertical_gap: EmUnit,
    pub(crate) radical_rule_thickness: EmUnit,
    pub(crate) radical_extra_ascender: EmUnit,
    pub(crate) radical_kern_before_degree: EmUnit,
    pub(crate) radical_kern_after_degree: EmUnit,
    pub(crate) radical_degree_bottom_raise: EmUnit,
    pub(crate) upper_limit_gap_min: EmUnit,
    pub(crate) upper_limit_baseline_rise_min: EmUnit,
    pub(crate) lower_limit_gap_min: EmUnit,
    pub(crate) lower_limit_baseline_drop_min: EmUnit,
}

impl FixedMathConsts {
    pub(crate) fn from_math_constants(c: &MathConstants) -> Self {
        Self {
            script_scale: em_from_f32(c.script_percent_scale_down),
            script_script_scale: em_from_f32(c.script_script_percent_scale_down),
            axis_height: em_from_f32(c.axis_height),
            accent_base_height: em_from_f32(c.accent_base_height),
            subscript_shift_down: em_from_f32(c.subscript_shift_down),
            subscript_top_max: em_from_f32(c.subscript_top_max),
            subscript_baseline_drop_min: em_from_f32(c.subscript_baseline_drop_min),
            superscript_baseline_drop_max: em_from_f32(c.superscript_baseline_drop_max),
            superscript_bottom_min: em_from_f32(c.superscript_bottom_min),
            superscript_shift_up: em_from_f32(c.superscript_shift_up),
            superscript_shift_up_cramped: em_from_f32(c.superscript_shift_up_cramped),
            sub_superscript_gap_min: em_from_f32(c.sub_superscript_gap_min),
            superscript_bottom_max_with_subscript: em_from_f32(
                c.superscript_bottom_max_with_subscript,
            ),
            space_after_script: em_from_f32(c.space_after_script),
            display_operator_min_height: em_from_f32(c.display_operator_min_height),
            stack_top_shift_up: em_from_f32(c.stack_top_shift_up),
            stack_top_display_style_shift_up: em_from_f32(c.stack_top_display_style_shift_up),
            stack_bottom_shift_down: em_from_f32(c.stack_bottom_shift_down),
            stack_bottom_display_style_shift_down: em_from_f32(
                c.stack_bottom_display_style_shift_down,
            ),
            stack_gap_min: em_from_f32(c.stack_gap_min),
            stack_display_style_gap_min: em_from_f32(c.stack_display_style_gap_min),
            stretch_stack_gap_above_min: em_from_f32(c.stretch_stack_gap_above_min),
            stretch_stack_gap_below_min: em_from_f32(c.stretch_stack_gap_below_min),
            fraction_numerator_shift_up: em_from_f32(c.fraction_numerator_shift_up),
            fraction_numerator_display_style_shift_up: em_from_f32(
                c.fraction_numerator_display_style_shift_up,
            ),
            fraction_denominator_shift_down: em_from_f32(c.fraction_denominator_shift_down),
            fraction_denominator_display_style_shift_down: em_from_f32(
                c.fraction_denominator_display_style_shift_down,
            ),
            fraction_num_gap_min: em_from_f32(c.fraction_numerator_gap_min),
            fraction_num_display_style_gap_min: em_from_f32(c.fraction_num_display_style_gap_min),
            fraction_rule_thickness: em_from_f32(c.fraction_rule_thickness),
            fraction_denom_gap_min: em_from_f32(c.fraction_denominator_gap_min),
            fraction_denom_display_style_gap_min: em_from_f32(
                c.fraction_denom_display_style_gap_min,
            ),
            overbar_vertical_gap: em_from_f32(c.overbar_vertical_gap),
            overbar_rule_thickness: em_from_f32(c.overbar_rule_thickness),
            overbar_extra_ascender: em_from_f32(c.overbar_extra_ascender),
            underbar_vertical_gap: em_from_f32(c.underbar_vertical_gap),
            underbar_rule_thickness: em_from_f32(c.underbar_rule_thickness),
            underbar_extra_descender: em_from_f32(c.underbar_extra_descender),
            radical_vertical_gap: em_from_f32(c.radical_vertical_gap),
            radical_display_style_vertical_gap: em_from_f32(c.radical_display_style_vertical_gap),
            radical_rule_thickness: em_from_f32(c.radical_rule_thickness),
            radical_extra_ascender: em_from_f32(c.radical_extra_ascender),
            radical_kern_before_degree: em_from_f32(c.radical_kern_before_degree),
            radical_kern_after_degree: em_from_f32(c.radical_kern_after_degree),
            radical_degree_bottom_raise: em_from_f32(c.radical_degree_bottom_raise),
            upper_limit_gap_min: em_from_f32(c.upper_limit_gap_min),
            upper_limit_baseline_rise_min: em_from_f32(c.upper_limit_baseline_rise_min),
            lower_limit_gap_min: em_from_f32(c.lower_limit_gap_min),
            lower_limit_baseline_drop_min: em_from_f32(c.lower_limit_baseline_drop_min),
        }
    }

    #[inline]
    pub(crate) fn style_scale(&self, style: MathLevel) -> EmUnit {
        match style {
            MathLevel::Disp | MathLevel::Inline => ONE_EM,
            MathLevel::Script => self.script_scale,
            MathLevel::SubScript => self.script_script_scale,
        }
    }
}

/// Resolved metrics, OpenType `shape_id`, ink extents, and [`FontSlot`] for a character.
#[derive(Copy, Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct ResolvedChar {
    pub(crate) slot: FontSlot,
    pub(crate) shape_id: u16,
    pub(crate) codepoint: u32,
    pub(crate) bounds: Bounds,
    pub(crate) italic_corr: EmUnit,
    pub(crate) accent_attach: EmUnit,
    pub(crate) ink_start: EmUnit,
    pub(crate) ink_end: EmUnit,
    pub(crate) ink_top: EmUnit,
    pub(crate) ink_bottom: EmUnit,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_char_metrics(
    font: &dyn MathFont,
    cache: &mut super::ComposeCache,
    raw_ch: char,
    styled_ch: char,
    font_choice: FontChoice,
    bold_sym: bool,
    in_text: bool,
    style: MathLevel,
    total_scale: EmUnit,
) -> ResolvedChar {
    let base_slot = select_font_slot(raw_ch, styled_ch, font_choice, bold_sym, in_text);

    // Look up OpenType glyph (and `ssty` optical script alternate `1 | 2` in Script / SubScript!),
    // memoized per `(char, script_level)` in `ComposeCache`.
    let script_level: u8 = if in_text {
        0
    } else {
        match style {
            MathLevel::Disp | MathLevel::Inline => 0,
            MathLevel::Script => 1,
            MathLevel::SubScript => 2,
        }
    };
    let lookup_for = |cache: &mut super::ComposeCache, ch: char| -> Option<GlyphMetrics> {
        let primary = cache.lookup_glyph(font, ch, script_level);
        if primary.is_some() || script_level == 0 {
            primary
        } else {
            cache.lookup_glyph(font, ch, 0)
        }
    };
    let gm_opt = lookup_for(cache, styled_ch).or_else(|| {
        if styled_ch != raw_ch {
            lookup_for(cache, raw_ch)
        } else {
            None
        }
    });

    let Some(m) = gm_opt else {
        let is_wide = is_cjk_or_fullwidth(raw_ch);
        let w = em_mul(
            if is_wide { ONE_EM } else { em_from_f32(0.55) },
            total_scale,
        );
        let asc = em_mul(em_from_f32(0.80), total_scale);
        let desc = em_mul(em_from_f32(0.20), total_scale);
        return ResolvedChar {
            slot: FontSlot::TextFallback,
            shape_id: 0,
            codepoint: u32::from(raw_ch),
            bounds: Bounds::new(w, asc, desc),
            italic_corr: 0,
            accent_attach: w / 2,
            ink_start: 0,
            ink_end: w,
            ink_top: asc,
            ink_bottom: -desc,
        };
    };

    let ic = em_mul(em_from_f32(m.italic_correction), total_scale);
    let w = em_mul(em_from_f32(m.advance), total_scale);
    let asc = em_mul(em_from_f32(m.ascent.max(0.0)), total_scale);
    let desc = em_mul(em_from_f32(m.descent.max(0.0)), total_scale);
    let acc = em_mul(em_from_f32(m.accent_attachment()), total_scale);
    let ink_start = em_mul(em_from_f32(m.ink_left), total_scale);
    let ink_end = em_mul(em_from_f32(m.ink_right), total_scale);
    let ink_top = em_mul(em_from_f32(m.ink_top), total_scale);
    let ink_bottom = em_mul(em_from_f32(m.ink_bottom), total_scale);

    ResolvedChar {
        slot: base_slot,
        shape_id: m.glyph_id,
        codepoint: u32::from(raw_ch),
        bounds: Bounds::new(w, asc, desc),
        italic_corr: ic,
        accent_attach: acc,
        ink_start,
        ink_end,
        ink_top,
        ink_bottom,
    }
}

pub(crate) fn select_font_slot(
    raw_ch: char,
    styled_ch: char,
    fc: FontChoice,
    bold_sym: bool,
    in_text: bool,
) -> FontSlot {
    if in_text {
        return match fc {
            FontChoice::Bold => FontSlot::MainBold,
            FontChoice::Italic => FontSlot::MainItalic,
            FontChoice::BoldItalic => FontSlot::MainBoldItalic,
            FontChoice::Cal => FontSlot::CalRegular,
            FontChoice::BoldCal => FontSlot::CalBold,
            FontChoice::ScriptFont => FontSlot::ScriptRegular,
            FontChoice::Frak => FontSlot::FrakRegular,
            FontChoice::BoldFrak => FontSlot::FrakBold,
            FontChoice::DoubleStruck => FontSlot::AmsRegular,
            FontChoice::Sans => FontSlot::SansRegular,
            FontChoice::SansBold => FontSlot::SansBold,
            FontChoice::SansItalic => FontSlot::SansItalic,
            FontChoice::Mono => FontSlot::MonoRegular,
            _ => FontSlot::MainRegular,
        };
    }

    match fc {
        FontChoice::Roman => FontSlot::MainRegular,
        FontChoice::Bold => {
            if styled_ch != raw_ch
                && styled_ch == crate::variants::styled(raw_ch, crate::variants::Variant::Italic)
            {
                FontSlot::MathItalic
            } else {
                FontSlot::MainBold
            }
        }
        FontChoice::Italic => FontSlot::MainItalic,
        FontChoice::BoldItalic => {
            if raw_ch.is_ascii_alphabetic() {
                FontSlot::MathBoldItalic
            } else {
                FontSlot::MainBoldItalic
            }
        }
        FontChoice::Cal => FontSlot::CalRegular,
        FontChoice::BoldCal => FontSlot::CalBold,
        FontChoice::ScriptFont => FontSlot::ScriptRegular,
        FontChoice::Frak => FontSlot::FrakRegular,
        FontChoice::BoldFrak => FontSlot::FrakBold,
        FontChoice::DoubleStruck => FontSlot::AmsRegular,
        FontChoice::Sans => FontSlot::SansRegular,
        FontChoice::SansBold => FontSlot::SansBold,
        FontChoice::SansItalic => FontSlot::SansItalic,
        FontChoice::Mono => FontSlot::MonoRegular,
        FontChoice::DefaultMath => {
            if bold_sym {
                if raw_ch.is_ascii_digit()
                    || styled_ch == crate::variants::styled(raw_ch, crate::variants::Variant::Bold)
                {
                    return FontSlot::MainBold;
                }
                return FontSlot::MathBoldItalic;
            }
            if styled_ch != raw_ch || raw_ch == '∂' {
                FontSlot::MathItalic
            } else {
                FontSlot::MainRegular
            }
        }
    }
}

fn is_cjk_or_fullwidth(ch: char) -> bool {
    let u = u32::from(ch);
    matches!(
        u,
        0x1100..=0x115F
            | 0x2E80..=0x303F
            | 0x3040..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF01..=0xFF60
            | 0x1F300..=0x1FAFF
    )
}

/// Extracted single-glyph metadata for a [`Frame`] holding exactly one [`IrElement::CharAtom`]
/// at horizontal origin `du == 0` (matching `layout.rs::single_glyph`).
#[derive(Copy, Clone, Debug)]
pub(crate) struct SingleGlyphAtOrigin {
    pub(crate) shape_id: u16,
    pub(crate) scale: EmUnit,
    pub(crate) dv: EmUnit,
    pub(crate) ink_top_v: EmUnit,
    pub(crate) ink_bottom_v: EmUnit,
}

pub(crate) fn extract_single_glyph_at_origin(
    font: &dyn MathFont,
    cache: &mut super::ComposeCache,
    frame: &Frame,
) -> Option<SingleGlyphAtOrigin> {
    let mut cur = frame;
    let mut acc_du: EmUnit = 0;
    let mut acc_dv: EmUnit = 0;
    loop {
        let mut drawn_iter = cur
            .items
            .iter()
            .filter(|it| !matches!(it.content, IrElement::CaretStop { .. }));
        let only = drawn_iter.next()?;
        if drawn_iter.next().is_some() {
            return None;
        }
        acc_du = em_add(acc_du, only.du);
        acc_dv = em_add(acc_dv, only.dv);
        match &only.content {
            IrElement::SubFrame(sub) => {
                cur = sub;
            }
            IrElement::CharAtom {
                shape_id,
                scale,
                codepoint,
                bounds,
                ..
            } => {
                if acc_du != 0 || *shape_id == 0 || *scale <= 0 {
                    return None;
                }
                let mut ink_top_v = em_add(acc_dv, bounds.ascent);
                let mut ink_bottom_v = em_sub(acc_dv, bounds.descent);
                if bounds.ascent == 0 || bounds.descent == 0 {
                    let cached_ink = cache.glyph_by_id.get(shape_id).copied().or_else(|| {
                        let ch = char::from_u32(*codepoint)?;
                        let m = cache
                            .lookup_glyph(font, ch, 0)
                            .filter(|m| m.glyph_id == *shape_id)
                            .or_else(|| {
                                cache
                                    .lookup_glyph(font, ch, 1)
                                    .filter(|m| m.glyph_id == *shape_id)
                            })
                            .or_else(|| {
                                cache
                                    .lookup_glyph(font, ch, 2)
                                    .filter(|m| m.glyph_id == *shape_id)
                            })?;
                        Some((m.ink_bottom, m.ink_top))
                    });
                    if let Some((ink_bot, ink_top)) = cached_ink {
                        ink_top_v = em_add(acc_dv, em_mul(em_from_f32(ink_top), *scale));
                        ink_bottom_v = em_add(acc_dv, em_mul(em_from_f32(ink_bot), *scale));
                    }
                }
                return Some(SingleGlyphAtOrigin {
                    shape_id: *shape_id,
                    scale: *scale,
                    dv: acc_dv,
                    ink_top_v,
                    ink_bottom_v,
                });
            }
            _ => return None,
        }
    }
}

/// Computes OpenType `MathKernInfo` two-height cut-in kern in [`EmUnit`], summing the base
/// corner and script opposite corner and taking the smaller of the two heights (`layout.rs::script_kern`).
pub(crate) fn script_cut_in_kern(
    font: &dyn MathFont,
    base: Option<SingleGlyphAtOrigin>,
    script: Option<SingleGlyphAtOrigin>,
    corner: Corner,
    heights_v: [EmUnit; 2],
    shift_v: EmUnit,
) -> EmUnit {
    let Some(b) = base else {
        return 0;
    };
    let opposite = match corner {
        Corner::TopRight => Corner::BottomLeft,
        Corner::BottomRight => Corner::TopLeft,
        Corner::TopLeft => Corner::BottomRight,
        Corner::BottomLeft => Corner::TopRight,
    };
    let kern_one = |g: SingleGlyphAtOrigin, c: Corner, h_v: EmUnit| -> f32 {
        let s_f = em_to_f32(g.scale);
        if s_f <= 1e-6 {
            return 0.0;
        }
        let unscaled_h = em_to_f32(em_sub(h_v, g.dv)) / s_f;
        s_f * font.math_kern(g.shape_id, c, unscaled_h)
    };
    let best_f = heights_v
        .iter()
        .map(|&h_v| {
            let kb = kern_one(b, corner, h_v);
            let ks = script.map_or(0.0, |sg| kern_one(sg, opposite, em_sub(h_v, shift_v)));
            kb + ks
        })
        .fold(f32::INFINITY, f32::min);
    if best_f.is_finite() {
        em_from_f32(best_f)
    } else {
        0
    }
}

/// Picks a vertical variant of `ch` at least `unscaled_target` tall (or largest available).
pub(crate) fn pick_vertical_variant(
    font: &dyn MathFont,
    ch: char,
    base: GlyphMetrics,
    unscaled_target: f32,
) -> GlyphMetrics {
    let variants = font.vertical_variants(ch);
    if variants.is_empty() {
        return base;
    }
    for v in &variants {
        if v.ascent + v.descent >= unscaled_target {
            return *v;
        }
    }
    *variants.last().unwrap_or(&base)
}

/// Plans an OpenType [`crate::font::GlyphAssembly`] reaching `target_f` at scale `s_f`
/// (`layout.rs::assembly_plan`): repeats extenders as few times as possible, then spreads
/// connector overlap evenly within `[min_overlap, max_overlap]`.
fn assembly_plan_indexed(
    asm: &crate::font::GlyphAssembly,
    target_f: f32,
    s_f: f32,
) -> (Vec<(usize, &crate::font::GlyphPart)>, f32) {
    let min_overlap = asm.min_connector_overlap * s_f;
    let mut fixed = 0.0f32;
    let mut n_fixed = 0usize;
    let mut ext = 0.0f32;
    let mut n_ext = 0usize;
    for p in &asm.parts {
        let adv = p.full_advance * s_f;
        if p.extender {
            ext += adv;
            n_ext += 1;
        } else {
            fixed += adv;
            n_fixed += 1;
        }
    }
    let mut repeats = 1usize;
    if n_ext > 0 {
        while repeats < 1000 {
            let count = n_fixed + repeats * n_ext;
            let max_len =
                fixed + (repeats as f32) * ext - (count.saturating_sub(1) as f32) * min_overlap;
            if max_len >= target_f {
                break;
            }
            repeats += 1;
        }
    }
    let mut seq = Vec::with_capacity(n_fixed + repeats * n_ext);
    for (p_idx, p) in asm.parts.iter().enumerate() {
        let count = if p.extender { repeats } else { 1 };
        for _ in 0..count {
            seq.push((p_idx, p));
        }
    }
    let total: f32 = seq.iter().map(|(_, p)| p.full_advance * s_f).sum();
    let joins = seq.len().saturating_sub(1);
    let overlap = if joins == 0 {
        0.0
    } else {
        let max_overlap = seq
            .windows(2)
            .map(|w| w[0].1.end_connector.min(w[1].1.start_connector) * s_f)
            .fold(f32::INFINITY, f32::min);
        ((total - target_f) / (joins as f32)).clamp(min_overlap, max_overlap.max(min_overlap))
    };
    (seq, overlap)
}

/// Builds a vertically stretched glyph or assembly [`Frame`] on its natural baseline
/// (matching `layout.rs::stretch`, used directly by `\sqrt` and centered on `axis_height`
/// by [`build_vertical_delimiter`]).
pub(crate) fn build_vertical_stretch(
    font: &dyn MathFont,
    ch: char,
    min_total_height: EmUnit,
    scale: EmUnit,
    role: FrameRole,
    ink: PaintToken,
) -> Frame {
    let Some(base_m) = font.glyph(ch) else {
        let fallback_w = em_mul(em_from_f32(0.4), scale);
        let asc = min_total_height.max(0);
        return Frame {
            role,
            bounds: Bounds::new(fallback_w, asc, 0),
            ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::CharAtom {
                    slot: FontSlot::MainRegular,
                    shape_id: 0,
                    scale,
                    codepoint: u32::from(ch),
                    ink_start: 0,
                    ink_end: fallback_w,
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(fallback_w, asc, 0),
                },
            }]),
        };
    };

    let s_f = em_to_f32(scale).max(1e-6);
    let target_f = em_to_f32(min_total_height);
    let mut candidates = font.vertical_variants(ch);
    if candidates.is_empty() {
        candidates.push(base_m);
    }

    if let Some(&var_m) = candidates
        .iter()
        .find(|m| (m.ascent + m.descent) * s_f >= target_f)
    {
        let var_total_f = var_m.ascent + var_m.descent;
        let slot = size_slot_for_variant(base_m.glyph_id, var_m.glyph_id, var_total_f);
        let w = em_mul(em_from_f32(var_m.advance), scale);
        let asc = em_mul(em_from_f32(var_m.ascent), scale);
        let desc = em_mul(em_from_f32(var_m.descent), scale);
        let ink_start = em_mul(em_from_f32(var_m.ink_left), scale);
        let ink_end = em_mul(em_from_f32(var_m.ink_right), scale);
        return Frame {
            role,
            bounds: Bounds::new(w, asc, desc),
            ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::CharAtom {
                    slot,
                    shape_id: var_m.glyph_id,
                    scale,
                    codepoint: u32::from(ch),
                    ink_start,
                    ink_end,
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(w, asc, desc),
                },
            }]),
        };
    }

    if let Some(asm) = font.vertical_assembly(ch) {
        let (seq, overlap_f) = assembly_plan_indexed(&asm, target_f, s_f);
        if seq.is_empty() {
            return Frame::blank(role, false);
        }
        let mut children: Vec<ChildItem> = Vec::with_capacity(seq.len());
        let mut bottom_f = 0.0f32;
        let mut max_w: EmUnit = 0;
        let total_parts = asm.parts.len();

        for &(p_idx, part) in &seq {
            let pm = part.glyph;
            let pw = em_mul(em_from_f32(pm.advance), scale);
            let p_asc = em_mul(em_from_f32(pm.ascent), scale);
            let p_desc = em_mul(em_from_f32(pm.descent), scale);
            let p_ink_s = em_mul(em_from_f32(pm.ink_left), scale);
            let p_ink_e = em_mul(em_from_f32(pm.ink_right), scale);
            let dv = em_from_f32(bottom_f + pm.descent * s_f);
            max_w = max_w.max(pw);
            let piece_cp = extensible_piece_codepoint(ch, p_idx, total_parts, part.extender);

            children.push(ChildItem {
                du: 0,
                dv,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::CharAtom {
                    slot: FontSlot::Size4Regular,
                    shape_id: pm.glyph_id,
                    scale,
                    codepoint: piece_cp,
                    ink_start: p_ink_s,
                    ink_end: p_ink_e,
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(pw, p_asc, p_desc),
                },
            });
            bottom_f += part.full_advance * s_f - overlap_f;
        }

        let assembled_asc = em_from_f32(bottom_f + overlap_f);
        return Frame {
            role,
            bounds: Bounds::new(max_w, assembled_asc, 0),
            ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: children.into(),
        };
    }

    // Non-assemblable delimiter taller than its largest variant (`layout.rs:3931-3935`): scale largest variant up!
    let var_m = *candidates.last().unwrap_or(&base_m);
    let var_total_f = var_m.ascent + var_m.descent;
    let slot = size_slot_for_variant(base_m.glyph_id, var_m.glyph_id, var_total_f);
    let h_f = (var_total_f * s_f).max(f32::EPSILON);
    let k = (target_f / h_f).max(1.0);
    let eff_scale = em_from_f32(s_f * k);
    let w = em_mul(em_from_f32(var_m.advance), eff_scale);
    let asc = em_mul(em_from_f32(var_m.ascent), eff_scale);
    let desc = em_mul(em_from_f32(var_m.descent), eff_scale);
    let ink_start = em_mul(em_from_f32(var_m.ink_left), eff_scale);
    let ink_end = em_mul(em_from_f32(var_m.ink_right), eff_scale);
    Frame {
        role,
        bounds: Bounds::new(w, asc, desc),
        ink,
        surface: PaintToken::Inherit,
        border: None,
        edit_zone: false,
        items: Arc::from([ChildItem {
            du: 0,
            dv: 0,
            rel_src_start: 0,
            src_len: 0,
            content: IrElement::CharAtom {
                slot,
                shape_id: var_m.glyph_id,
                scale: eff_scale,
                codepoint: u32::from(ch),
                ink_start,
                ink_end,
                ink: PaintToken::Inherit,
                bounds: Bounds::new(w, asc, desc),
            },
        }]),
    }
}

/// Builds a vertically stretched delimiter [`Frame`] (`Size1Regular`..`Size4Regular` or
/// multi-piece extensible assembly `[top, mid, bot, repeaters]`) centered on `axis_height`!
pub(crate) fn build_vertical_delimiter(
    font: &dyn MathFont,
    consts: &FixedMathConsts,
    delim_ch: Option<char>,
    min_total_height: EmUnit,
    scale: EmUnit,
    ink: PaintToken,
) -> Frame {
    let Some(ch) = delim_ch else {
        let null_w = em_from_f32(0.12);
        return Frame {
            role: FrameRole::Delimited,
            bounds: Bounds::new(null_w, 0, 0),
            ink: PaintToken::Inherit,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from(&[][..]),
        };
    };

    let mut frame =
        build_vertical_stretch(font, ch, min_total_height, scale, FrameRole::Delimited, ink);
    let axis = em_mul(consts.axis_height, scale);
    let mid = em_sub(frame.bounds.ascent, frame.bounds.descent) / 2;
    let shift_v = em_sub(axis, mid);
    if let Some(slice) = Arc::get_mut(&mut frame.items) {
        for child in slice.iter_mut() {
            child.dv = em_add(child.dv, shift_v);
        }
    }
    frame.bounds.ascent = em_add(frame.bounds.ascent, shift_v);
    frame.bounds.descent = em_sub(frame.bounds.descent, shift_v);
    frame
}

fn horiz_slot_for_variant(base_gid: u16, variants: &[GlyphMetrics], var_gid: u16) -> FontSlot {
    if var_gid == base_gid {
        return FontSlot::MainRegular;
    }
    let rank = variants
        .iter()
        .filter(|v| v.glyph_id != base_gid)
        .position(|v| v.glyph_id == var_gid)
        .unwrap_or(0);
    match rank {
        0 => FontSlot::Size1Regular,
        1 => FontSlot::Size2Regular,
        2 => FontSlot::Size3Regular,
        _ => FontSlot::Size4Regular,
    }
}

/// Horizontally stretched glyph or assembly with unclamped ink extents and accent attachment
/// (`layout.rs::Stretched`).
pub(crate) struct StretchedHoriz {
    pub(crate) frame: Frame,
    pub(crate) attach: EmUnit,
    pub(crate) ink_start: EmUnit,
    pub(crate) ink_end: EmUnit,
    pub(crate) ink_bottom: EmUnit,
    pub(crate) ink_top: EmUnit,
}

impl StretchedHoriz {
    fn from_glyph(
        ch: char,
        var_m: GlyphMetrics,
        slot: FontSlot,
        scale: EmUnit,
        src_len: u32,
        ink: PaintToken,
    ) -> Self {
        let adv_w = em_mul(em_from_f32(var_m.advance), scale);
        let asc = em_mul(em_from_f32(var_m.ascent.max(0.0)), scale);
        let desc = em_mul(em_from_f32(var_m.descent.max(0.0)), scale);
        let ink_start = em_mul(em_from_f32(var_m.ink_left), scale);
        let ink_end = em_mul(em_from_f32(var_m.ink_right), scale);
        let ink_top = em_mul(em_from_f32(var_m.ink_top), scale);
        let ink_bottom = em_mul(em_from_f32(var_m.ink_bottom), scale);
        let attach = em_mul(em_from_f32(var_m.accent_attachment()), scale);
        let atom_w = adv_w.min(ink_end.max(0));
        let frame = Frame {
            role: FrameRole::Accent,
            bounds: Bounds::new(adv_w, asc, desc),
            ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len,
                content: IrElement::CharAtom {
                    slot,
                    shape_id: var_m.glyph_id,
                    scale,
                    codepoint: u32::from(ch),
                    ink_start,
                    ink_end,
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(atom_w, asc, desc),
                },
            }]),
        };
        Self {
            frame,
            attach,
            ink_start,
            ink_end,
            ink_bottom,
            ink_top,
        }
    }
}

/// Builds a combining or wide math accent (`\hat`, `\widehat`, `\widetilde`, `\widecheck`, ...),
/// matching `layout.rs::put_accent`!
pub(crate) fn build_accent_stretched(
    font: &dyn MathFont,
    ch: char,
    wide: bool,
    base_width: EmUnit,
    scale: EmUnit,
    src_len: u32,
    ink: PaintToken,
) -> StretchedHoriz {
    if wide && font.horizontal_assembly(ch).is_none() {
        let variants = font.horizontal_variants(ch);
        let s_f = em_to_f32(scale);
        let base_w_f = em_to_f32(base_width);
        let picked = variants
            .iter()
            .rev()
            .find(|m| (m.ink_right - m.ink_left) * s_f <= base_w_f)
            .or_else(|| variants.first())
            .copied();
        if let Some(var_m) = picked {
            let base_gid = font.glyph(ch).map_or(var_m.glyph_id, |bm| bm.glyph_id);
            let slot = horiz_slot_for_variant(base_gid, &variants, var_m.glyph_id);
            return StretchedHoriz::from_glyph(ch, var_m, slot, scale, src_len, ink);
        }
        return stretch_horizontal_metrics(font, ch, base_width, scale, ink);
    }
    if wide {
        return stretch_horizontal_metrics(font, ch, base_width, scale, ink);
    }
    if let Some(m) = font.glyph(ch) {
        return StretchedHoriz::from_glyph(ch, m, FontSlot::MainRegular, scale, src_len, ink);
    }
    StretchedHoriz {
        frame: Frame::blank(FrameRole::Accent, false),
        attach: 0,
        ink_start: 0,
        ink_end: 0,
        ink_bottom: 0,
        ink_top: 0,
    }
}

/// Stretches `ch` horizontally to at least `min_width` (`layout.rs::stretch_horizontal`),
/// returning both the [`Frame`] and unclamped ink metrics for `\overbrace`/`\underbrace`/accents.
pub(crate) fn stretch_horizontal_metrics(
    font: &dyn MathFont,
    ch: char,
    min_width: EmUnit,
    scale: EmUnit,
    ink: PaintToken,
) -> StretchedHoriz {
    let Some(base_m) = font.glyph(ch) else {
        let th = em_ratio(ONE_PT, 2, 5);
        let frame = Frame {
            role: FrameRole::Accent,
            bounds: Bounds::new(min_width, th, 0),
            ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: 0,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::RuleBar {
                    width: min_width,
                    thickness: th,
                    ink: PaintToken::Inherit,
                },
            }]),
        };
        return StretchedHoriz {
            frame,
            attach: min_width / 2,
            ink_start: 0,
            ink_end: min_width,
            ink_bottom: 0,
            ink_top: th,
        };
    };

    let s_f = em_to_f32(scale).max(1e-6);
    let target_f = em_to_f32(min_width);
    let variants = font.horizontal_variants(ch);
    let mut candidates = variants.clone();
    if candidates.is_empty() {
        candidates.push(base_m);
    }

    if let Some(&var_m) = candidates
        .iter()
        .find(|m| (m.ink_right - m.ink_left) * s_f >= target_f)
    {
        let slot = horiz_slot_for_variant(base_m.glyph_id, &variants, var_m.glyph_id);
        return StretchedHoriz::from_glyph(ch, var_m, slot, scale, 0, ink);
    }

    if let Some(asm) = font.horizontal_assembly(ch) {
        let (seq, overlap_f) = assembly_plan_indexed(&asm, target_f, s_f);
        let mut children = Vec::with_capacity(seq.len());
        let mut x_f = 0.0f32;
        let mut bottom_f = f32::INFINITY;
        let mut top_f = f32::NEG_INFINITY;
        let mut max_asc: EmUnit = 0;
        let mut max_desc: EmUnit = 0;
        let mut min_ink_u: EmUnit = EmUnit::MAX;
        let mut max_ink_u: EmUnit = EmUnit::MIN;
        let total_parts = asm.parts.len();

        for &(p_idx, part) in &seq {
            let pm = part.glyph;
            let p_asc = em_mul(em_from_f32(pm.ascent.max(0.0)), scale);
            let p_desc = em_mul(em_from_f32(pm.descent.max(0.0)), scale);
            let p_ink_s = em_mul(em_from_f32(pm.ink_left), scale);
            let p_ink_e = em_mul(em_from_f32(pm.ink_right), scale);
            let pw = em_mul(em_from_f32(pm.advance), scale).min(p_ink_e.max(0));
            bottom_f = bottom_f.min(pm.ink_bottom * s_f);
            top_f = top_f.max(pm.ink_top * s_f);
            max_asc = max_asc.max(p_asc);
            max_desc = max_desc.max(p_desc);
            // Put the part's ink left edge at `x_f` (`layout.rs:3987`: `dx = x - g.ink.0`).
            let dx = em_from_f32(x_f - pm.ink_left * s_f);
            min_ink_u = min_ink_u.min(em_add(dx, p_ink_s));
            max_ink_u = max_ink_u.max(em_add(dx, p_ink_e));
            let piece_cp = horizontal_piece_codepoint(ch, p_idx, total_parts, part.extender);
            children.push(ChildItem {
                du: dx,
                dv: 0,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::CharAtom {
                    slot: FontSlot::Size4Regular,
                    shape_id: pm.glyph_id,
                    scale,
                    codepoint: piece_cp,
                    ink_start: p_ink_s,
                    ink_end: p_ink_e,
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(pw, p_asc, p_desc),
                },
            });
            x_f += part.full_advance * s_f - overlap_f;
        }

        let assembled_w = if seq.is_empty() {
            min_width
        } else {
            em_from_f32(x_f + overlap_f)
        };
        let ink_start = if seq.is_empty() { 0 } else { min_ink_u };
        let ink_end = if seq.is_empty() {
            assembled_w
        } else {
            max_ink_u
        };
        let attach = em_add(ink_start, ink_end) / 2;
        let (ink_bottom, ink_top) = if seq.is_empty() {
            (0, 0)
        } else {
            (
                em_from_f32(bottom_f.min(top_f)),
                em_from_f32(top_f.max(bottom_f)),
            )
        };

        let frame = Frame {
            role: FrameRole::Accent,
            bounds: Bounds::new(assembled_w, max_asc, max_desc),
            ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: children.into(),
        };
        return StretchedHoriz {
            frame,
            attach,
            ink_start,
            ink_end,
            ink_bottom,
            ink_top,
        };
    }

    let var_m = *candidates.last().unwrap_or(&base_m);
    let slot = horiz_slot_for_variant(base_m.glyph_id, &variants, var_m.glyph_id);
    StretchedHoriz::from_glyph(ch, var_m, slot, scale, 0, ink)
}

/// Builds a horizontally stretched brace / arrow [`Frame`] of at least `min_width`.
pub(crate) fn build_horizontal_stretchy(
    font: &dyn MathFont,
    ch: char,
    min_width: EmUnit,
    scale: EmUnit,
    ink: PaintToken,
) -> Frame {
    stretch_horizontal_metrics(font, ch, min_width, scale, ink).frame
}

fn horizontal_piece_codepoint(ch: char, idx: usize, total: usize, is_ext: bool) -> u32 {
    let is_left = idx == 0;
    let is_right = idx + 1 == total;
    let cp = match ch {
        '\u{23DE}' => {
            if is_ext {
                '\u{E154}'
            } else if is_left {
                '\u{E150}'
            } else if is_right {
                '\u{E151}'
            } else {
                '\u{E152}'
            }
        }
        '\u{23DF}' => {
            if is_ext {
                '\u{E154}'
            } else if is_left {
                '\u{E152}'
            } else if is_right {
                '\u{E153}'
            } else {
                '\u{E151}'
            }
        }
        '\u{21D0}' | '\u{21D2}' | '\u{21D4}' => {
            if is_ext {
                '\u{2550}'
            } else if is_left && ch != '\u{21D2}' {
                '\u{21D0}'
            } else if is_right && ch != '\u{21D0}' {
                '\u{21D2}'
            } else {
                '\u{2550}'
            }
        }
        _ => {
            if is_ext {
                '\u{23AF}'
            } else if is_left && ch == '\u{2194}' {
                '\u{2190}'
            } else if is_right && ch == '\u{2194}' {
                '\u{2192}'
            } else {
                ch
            }
        }
    };
    u32::from(cp)
}

fn size_slot_for_variant(base_gid: u16, var_gid: u16, total_em_f: f32) -> FontSlot {
    if var_gid == base_gid {
        FontSlot::MainRegular
    } else if total_em_f < 1.5 {
        FontSlot::Size1Regular
    } else if total_em_f < 2.1 {
        FontSlot::Size2Regular
    } else if total_em_f < 2.7 {
        FontSlot::Size3Regular
    } else {
        FontSlot::Size4Regular
    }
}

fn extensible_piece_codepoint(ch: char, idx: usize, total: usize, is_ext: bool) -> u32 {
    let is_bot = idx == 0;
    let is_top = idx + 1 == total;
    let cp = match ch {
        '(' => {
            if is_ext {
                '\u{239C}'
            } else if is_top {
                '\u{239B}'
            } else {
                '\u{239D}'
            }
        }
        ')' => {
            if is_ext {
                '\u{239F}'
            } else if is_top {
                '\u{239E}'
            } else {
                '\u{23A0}'
            }
        }
        '[' => {
            if is_ext {
                '\u{23A2}'
            } else if is_top {
                '\u{23A1}'
            } else {
                '\u{23A3}'
            }
        }
        ']' => {
            if is_ext {
                '\u{23A5}'
            } else if is_top {
                '\u{23A4}'
            } else {
                '\u{23A6}'
            }
        }
        '{' => {
            if is_ext {
                '\u{23AA}'
            } else if is_top {
                '\u{23A7}'
            } else if is_bot {
                '\u{23A9}'
            } else {
                '\u{23A8}'
            }
        }
        '}' => {
            if is_ext {
                '\u{23AA}'
            } else if is_top {
                '\u{23AB}'
            } else if is_bot {
                '\u{23AD}'
            } else {
                '\u{23AC}'
            }
        }
        '|' | '\u{2223}' => '\u{23D0}',
        '\u{2016}' | '\u{2225}' => '\u{2016}',
        '\u{221A}' => {
            if is_ext {
                '\u{E000}'
            } else if is_top {
                '\u{E001}'
            } else {
                '\u{23B7}'
            }
        }
        '\u{2308}' => {
            if is_top && !is_ext {
                '\u{23A1}'
            } else {
                '\u{23A2}'
            }
        }
        '\u{2309}' => {
            if is_top && !is_ext {
                '\u{23A4}'
            } else {
                '\u{23A5}'
            }
        }
        '\u{230A}' => {
            if is_bot && !is_ext {
                '\u{23A3}'
            } else {
                '\u{23A2}'
            }
        }
        '\u{230B}' => {
            if is_bot && !is_ext {
                '\u{23A6}'
            } else {
                '\u{23A5}'
            }
        }
        '\u{27EE}' => {
            if is_ext {
                '\u{23AA}'
            } else if is_top {
                '\u{23A7}'
            } else {
                '\u{23A9}'
            }
        }
        '\u{27EF}' => {
            if is_ext {
                '\u{23AA}'
            } else if is_top {
                '\u{23AB}'
            } else {
                '\u{23AD}'
            }
        }
        '\u{23B0}' => {
            if is_ext {
                '\u{23AA}'
            } else if is_top {
                '\u{23A7}'
            } else {
                '\u{23AD}'
            }
        }
        '\u{23B1}' => {
            if is_ext {
                '\u{23AA}'
            } else if is_top {
                '\u{23AB}'
            } else {
                '\u{23A9}'
            }
        }
        '\u{222B}' => {
            if is_ext {
                '\u{23AE}'
            } else if is_top {
                '\u{2320}'
            } else {
                '\u{2321}'
            }
        }
        '\u{2191}' => {
            if is_top && !is_ext {
                '\u{2191}'
            } else {
                '\u{23D0}'
            }
        }
        '\u{2193}' => {
            if is_bot && !is_ext {
                '\u{2193}'
            } else {
                '\u{23D0}'
            }
        }
        '\u{2195}' => {
            if is_ext {
                '\u{23D0}'
            } else if is_top {
                '\u{2191}'
            } else {
                '\u{2193}'
            }
        }
        '\u{21D1}' => {
            if is_top && !is_ext {
                '\u{21D1}'
            } else {
                '\u{2016}'
            }
        }
        '\u{21D3}' => {
            if is_bot && !is_ext {
                '\u{21D3}'
            } else {
                '\u{2016}'
            }
        }
        '\u{21D5}' => {
            if is_ext {
                '\u{2016}'
            } else if is_top {
                '\u{21D1}'
            } else {
                '\u{21D3}'
            }
        }
        '\u{27E6}' => {
            if is_ext {
                '\u{E003}'
            } else if is_top {
                '\u{E002}'
            } else {
                '\u{E004}'
            }
        }
        '\u{27E7}' => {
            if is_ext {
                '\u{E006}'
            } else if is_top {
                '\u{E005}'
            } else {
                '\u{E007}'
            }
        }
        _ => ch,
    };
    u32::from(cp)
}

pub(crate) const DEFAULT_FONT_HASH128: u128 = 0x4445_4641_554C_545F_4D41_5448_464F_4E54;

fn hash_glyph_metrics(h: &mut crate::cst::Hasher128, opt: Option<GlyphMetrics>) {
    match opt {
        None => h.write_u8(0),
        Some(m) => {
            h.write_u8(1);
            h.write_u32(u32::from(m.glyph_id));
            h.write_u32(m.advance.to_bits());
            h.write_u32(m.ascent.to_bits());
            h.write_u32(m.descent.to_bits());
            h.write_u32(m.italic_correction.to_bits());
            h.write_u32(m.ink_left.to_bits());
            h.write_u32(m.ink_right.to_bits());
            h.write_u32(m.ink_bottom.to_bits());
            h.write_u32(m.ink_top.to_bits());
            match m.top_accent {
                None => h.write_u8(0),
                Some(ta) => {
                    h.write_u8(1);
                    h.write_u32(ta.to_bits());
                }
            }
        }
    }
}

pub(crate) fn encode_char_probe(font: &dyn MathFont, ch: char) -> u128 {
    let mut h = crate::cst::Hasher128::new(0x4348_4152_5052_4F42 ^ u64::from(ch));
    hash_glyph_metrics(&mut h, font.glyph(ch));
    hash_glyph_metrics(&mut h, font.script_glyph(ch, 1));
    hash_glyph_metrics(&mut h, font.script_glyph(ch, 2));
    let vv = font.vertical_variants(ch);
    h.write_u32(vv.len() as u32);
    for gm in vv {
        hash_glyph_metrics(&mut h, Some(gm));
    }
    if let Some(va) = font.vertical_assembly(ch) {
        h.write_u8(1);
        h.write_u32(va.min_connector_overlap.to_bits());
        h.write_u32(va.parts.len() as u32);
        for p in va.parts {
            hash_glyph_metrics(&mut h, Some(p.glyph));
            h.write_u32(p.full_advance.to_bits());
            h.write_u32(p.start_connector.to_bits());
            h.write_u32(p.end_connector.to_bits());
            h.write_u8(u8::from(p.extender));
        }
    } else {
        h.write_u8(0);
    }
    let hv = font.horizontal_variants(ch);
    h.write_u32(hv.len() as u32);
    for gm in hv {
        hash_glyph_metrics(&mut h, Some(gm));
    }
    if let Some(ha) = font.horizontal_assembly(ch) {
        h.write_u8(1);
        h.write_u32(ha.min_connector_overlap.to_bits());
        h.write_u32(ha.parts.len() as u32);
        for p in ha.parts {
            hash_glyph_metrics(&mut h, Some(p.glyph));
            h.write_u32(p.full_advance.to_bits());
            h.write_u32(p.start_connector.to_bits());
            h.write_u32(p.end_connector.to_bits());
            h.write_u8(u8::from(p.extender));
        }
    } else {
        h.write_u8(0);
    }
    h.finish()
}

pub(crate) fn compute_font_hash128(font: &dyn MathFont) -> u128 {
    let mut h = crate::cst::Hasher128::new(0x464F_4E54_4944_5F32);
    let c = font.constants();
    for val in [
        c.script_percent_scale_down,
        c.script_script_percent_scale_down,
        c.axis_height,
        c.fraction_rule_thickness,
        c.fraction_numerator_shift_up,
        c.fraction_numerator_display_style_shift_up,
        c.fraction_denominator_shift_down,
        c.fraction_denominator_display_style_shift_down,
        c.fraction_numerator_gap_min,
        c.fraction_num_display_style_gap_min,
        c.fraction_denominator_gap_min,
        c.fraction_denom_display_style_gap_min,
        c.superscript_shift_up,
        c.superscript_shift_up_cramped,
        c.superscript_bottom_min,
        c.superscript_bottom_max_with_subscript,
        c.superscript_baseline_drop_max,
        c.subscript_shift_down,
        c.subscript_top_max,
        c.subscript_baseline_drop_min,
        c.sub_superscript_gap_min,
        c.space_after_script,
        c.display_operator_min_height,
        c.upper_limit_gap_min,
        c.upper_limit_baseline_rise_min,
        c.lower_limit_gap_min,
        c.lower_limit_baseline_drop_min,
        c.radical_vertical_gap,
        c.radical_display_style_vertical_gap,
        c.radical_rule_thickness,
        c.radical_extra_ascender,
        c.radical_kern_before_degree,
        c.radical_kern_after_degree,
        c.radical_degree_bottom_raise,
        c.accent_base_height,
        c.overbar_vertical_gap,
        c.overbar_rule_thickness,
        c.overbar_extra_ascender,
        c.underbar_vertical_gap,
        c.underbar_rule_thickness,
        c.underbar_extra_descender,
        c.stack_top_shift_up,
        c.stack_top_display_style_shift_up,
        c.stack_bottom_shift_down,
        c.stack_bottom_display_style_shift_down,
        c.stack_gap_min,
        c.stack_display_style_gap_min,
        c.stretch_stack_gap_above_min,
        c.stretch_stack_gap_below_min,
    ] {
        h.write_u32(val.to_bits());
    }

    for b in b'!'..=b'~' {
        hash_glyph_metrics(&mut h, font.glyph(char::from(b)));
    }
    for ch in [
        '\u{03B1}',
        '\u{03B2}',
        '\u{03C0}',
        '\u{0394}',
        '\u{03A9}',
        '\u{1D44E}',
        '\u{1D453}',
        '\u{1D465}',
        '\u{1D434}',
        '\u{2211}',
        '\u{220F}',
        '\u{222B}',
        '\u{222E}',
        '\u{221A}',
        '\u{27E8}',
        '\u{27E9}',
        '\u{2190}',
        '\u{2192}',
        '\u{21D2}',
        '\u{2212}',
        '\u{0302}',
        '\u{23DE}',
    ] {
        hash_glyph_metrics(&mut h, font.glyph(ch));
    }
    for ch in ['x', 'f', '2', '\u{1D465}', '\u{1D453}'] {
        hash_glyph_metrics(&mut h, font.script_glyph(ch, 1));
        hash_glyph_metrics(&mut h, font.script_glyph(ch, 2));
        if let Some(gm) = font.glyph(ch) {
            for corner in [Corner::TopRight, Corner::BottomRight] {
                for ht in [0.0, 0.25, 0.5] {
                    h.write_u32(font.math_kern(gm.glyph_id, corner, ht).to_bits());
                }
            }
        }
    }
    for ch in [
        '(', ')', '[', '{', '\u{222B}', '\u{2211}', '\u{221A}', '\u{0302}', '\u{0303}', '\u{030C}',
        '\u{2192}',
    ] {
        h.write_u128(encode_char_probe(font, ch));
    }

    let out = h.finish();
    if out == DEFAULT_FONT_HASH128 {
        out ^ 1
    } else {
        out
    }
}
