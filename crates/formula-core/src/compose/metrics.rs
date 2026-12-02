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
    pub(crate) stack_top_shift_up: EmUnit,
    pub(crate) stack_top_display_style_shift_up: EmUnit,
    pub(crate) stack_bottom_shift_down: EmUnit,
    pub(crate) stack_bottom_display_style_shift_down: EmUnit,
    pub(crate) stack_gap_min: EmUnit,
    pub(crate) stack_display_style_gap_min: EmUnit,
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
    pub(crate) radical_degree_bottom_raise_percent: i64,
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
            stack_top_shift_up: em_from_f32(c.stack_top_shift_up),
            stack_top_display_style_shift_up: em_from_f32(c.stack_top_display_style_shift_up),
            stack_bottom_shift_down: em_from_f32(c.stack_bottom_shift_down),
            stack_bottom_display_style_shift_down: em_from_f32(
                c.stack_bottom_display_style_shift_down,
            ),
            stack_gap_min: em_from_f32(c.stack_gap_min),
            stack_display_style_gap_min: em_from_f32(c.stack_display_style_gap_min),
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
            radical_degree_bottom_raise_percent: (c.radical_degree_bottom_raise * 100.0).round()
                as i64,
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

/// Resolved metrics and [`FontSlot`] for a character at `total_scale`.
#[derive(Copy, Clone, Debug)]
pub(crate) struct ResolvedChar {
    pub(crate) slot: FontSlot,
    pub(crate) codepoint: u32,
    pub(crate) bounds: Bounds,
    pub(crate) italic_corr: EmUnit,
    pub(crate) accent_attach: EmUnit,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_char_metrics(
    font: &dyn MathFont,
    raw_ch: char,
    styled_ch: char,
    font_choice: FontChoice,
    bold_sym: bool,
    in_text: bool,
    style: MathLevel,
    total_scale: EmUnit,
) -> ResolvedChar {
    let base_slot = select_font_slot(raw_ch, styled_ch, font_choice, bold_sym, in_text);

    // Look up OpenType glyph (and `ssty` optical script alternate `1 | 2` in Script / SubScript!).
    let lookup_ch = if font.glyph(styled_ch).is_some() {
        styled_ch
    } else {
        raw_ch
    };
    let gm_opt = if !in_text {
        match style {
            MathLevel::Script => font.script_glyph(lookup_ch, 1),
            MathLevel::SubScript => font.script_glyph(lookup_ch, 2),
            _ => font.glyph(lookup_ch),
        }
    } else {
        font.glyph(lookup_ch)
    };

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
            codepoint: u32::from(raw_ch),
            bounds: Bounds::new(w, asc, desc),
            italic_corr: 0,
            accent_attach: w / 2,
        };
    };

    let ic = em_mul(em_from_f32(m.italic_correction), total_scale);
    let w = em_mul(em_from_f32(m.advance), total_scale);
    let asc = em_mul(em_from_f32(m.ascent.max(0.0)), total_scale);
    let desc = em_mul(em_from_f32(m.descent.max(0.0)), total_scale);
    let acc = m
        .top_accent
        .map_or(w / 2, |a| em_mul(em_from_f32(a), total_scale));

    ResolvedChar {
        slot: base_slot,
        codepoint: u32::from(raw_ch),
        bounds: Bounds::new(w, asc, desc),
        italic_corr: ic,
        accent_attach: acc,
    }
}

fn select_font_slot(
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
            FontChoice::Sans => FontSlot::SansRegular,
            FontChoice::SansBold => FontSlot::SansBold,
            FontChoice::SansItalic => FontSlot::SansItalic,
            FontChoice::Mono => FontSlot::MonoRegular,
            _ => FontSlot::MainRegular,
        };
    }

    match fc {
        FontChoice::Roman => FontSlot::MainRegular,
        FontChoice::Bold => FontSlot::MainBold,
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
                return FontSlot::MathBoldItalic;
            }
            if styled_ch != raw_ch
                || raw_ch.is_ascii_alphabetic()
                || matches!(
                    raw_ch,
                    '\u{03B1}'..='\u{03C9}' | 'ϵ' | 'ϑ' | 'ϕ' | 'ϱ' | 'ϖ' | 'ϰ' | '∂'
                )
            {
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

/// Computes OpenType `MathKernInfo` cut-in kern in [`EmUnit`] if available.
pub(crate) fn math_cut_in_kern(
    font: &dyn MathFont,
    gid: Option<u16>,
    corner: Corner,
    cut_height: EmUnit,
    scale: EmUnit,
) -> EmUnit {
    let Some(g) = gid else {
        return 0;
    };
    if scale <= 0 {
        return 0;
    }
    let unscaled_h = em_to_f32(cut_height) / em_to_f32(scale).max(0.01);
    em_mul(em_from_f32(font.math_kern(g, corner, unscaled_h)), scale)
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
        if v.ascent + v.descent + 0.01 >= unscaled_target {
            return *v;
        }
    }
    *variants.last().unwrap_or(&base)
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
        let null_w = em_ratio(ONE_PT, 6, 5);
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

    let axis = em_mul(consts.axis_height, scale);
    let Some(base_m) = font.glyph(ch) else {
        let fallback_w = em_mul(em_from_f32(0.4), scale);
        let half = min_total_height / 2;
        return Frame {
            role: FrameRole::Delimited,
            bounds: Bounds::new(fallback_w, em_add(axis, half), em_sub(half, axis).max(0)),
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
                    scale,
                    codepoint: u32::from(ch),
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(fallback_w, em_add(axis, half), em_sub(half, axis).max(0)),
                },
            }]),
        };
    };

    let unscaled_target = if scale > 0 {
        em_to_f32(min_total_height) / em_to_f32(scale).max(0.05)
    } else {
        em_to_f32(min_total_height)
    };

    let var_m = pick_vertical_variant(font, ch, base_m, unscaled_target);
    let var_total_f = var_m.ascent + var_m.descent;

    if var_total_f + 0.02 >= unscaled_target || font.vertical_assembly(ch).is_none() {
        let slot = size_slot_for_variant(base_m.glyph_id, var_m.glyph_id, var_total_f);
        let w = em_mul(em_from_f32(var_m.advance), scale);
        let asc = em_mul(em_from_f32(var_m.ascent), scale);
        let desc = em_mul(em_from_f32(var_m.descent), scale);
        let glyph_mid = (asc - desc) / 2;
        let dv = em_sub(axis, glyph_mid);
        let final_asc = em_add(asc, dv).max(0);
        let final_desc = em_sub(desc, dv).max(0);
        return Frame {
            role: FrameRole::Delimited,
            bounds: Bounds::new(w, final_asc, final_desc),
            ink,
            surface: PaintToken::Inherit,
            border: None,
            edit_zone: false,
            items: Arc::from([ChildItem {
                du: 0,
                dv,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::CharAtom {
                    slot,
                    scale,
                    codepoint: u32::from(ch),
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(w, asc, desc),
                },
            }]),
        };
    }

    // Extensible multi-piece assembly (`top`, `mid`, `bot`, `extender` repeaters) in `Size4Regular`!
    let asm = font.vertical_assembly(ch).unwrap();
    let min_overlap = em_mul(em_from_f32(asm.min_connector_overlap.max(0.02)), scale);
    let non_ext_sum: EmUnit = asm
        .parts
        .iter()
        .filter(|p| !p.extender)
        .map(|p| em_mul(em_from_f32(p.full_advance), scale))
        .fold(0, em_add);
    let ext_count = asm.parts.iter().filter(|p| p.extender).count().max(1);
    let ext_adv = asm
        .parts
        .iter()
        .find(|p| p.extender)
        .map_or(ONE_EM / 2, |p| {
            em_mul(em_from_f32(p.full_advance), scale).max(ONE_PT)
        });
    let eff_step = em_sub(ext_adv, min_overlap).max(ONE_PT);
    let needed = em_sub(min_total_height, non_ext_sum).max(0);
    let reps = (((needed as i64) + (eff_step as i64 * ext_count as i64) - 1)
        / (eff_step as i64 * ext_count as i64))
        .clamp(1, 64) as usize;

    let mut children: Vec<ChildItem> = Vec::with_capacity(asm.parts.len() + reps * ext_count);
    let mut cur_bottom: EmUnit = 0;
    let mut max_w: EmUnit = 0;
    let total_parts = asm.parts.len();

    for (p_idx, part) in asm.parts.iter().enumerate() {
        let count = if part.extender { reps } else { 1 };
        let pm = part.glyph;
        let pw = em_mul(em_from_f32(pm.advance), scale);
        let p_asc = em_mul(em_from_f32(pm.ascent), scale);
        let p_desc = em_mul(em_from_f32(pm.descent), scale);
        let p_full = em_mul(em_from_f32(part.full_advance), scale);
        max_w = max_w.max(pw);
        let piece_cp = extensible_piece_codepoint(ch, p_idx, total_parts, part.extender);

        for r in 0..count {
            if !(p_idx == 0 && r == 0) {
                cur_bottom = em_sub(cur_bottom, min_overlap);
            }
            let dv = em_add(cur_bottom, p_desc);
            children.push(ChildItem {
                du: 0,
                dv,
                rel_src_start: 0,
                src_len: 0,
                content: IrElement::CharAtom {
                    slot: FontSlot::Size4Regular,
                    scale,
                    codepoint: piece_cp,
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(pw, p_asc, p_desc),
                },
            });
            cur_bottom = em_add(cur_bottom, p_full);
        }
    }

    let assembled_h = cur_bottom.max(min_total_height);
    let shift_v = em_sub(axis, assembled_h / 2);
    for child in &mut children {
        child.dv = em_add(child.dv, shift_v);
    }
    let final_asc = em_add(assembled_h, shift_v).max(0);
    let final_desc = (-shift_v).max(0);

    Frame {
        role: FrameRole::Delimited,
        bounds: Bounds::new(max_w, final_asc, final_desc),
        ink,
        surface: PaintToken::Inherit,
        border: None,
        edit_zone: false,
        items: children.into(),
    }
}

#[inline]
fn horiz_ink_width(m: &GlyphMetrics) -> f32 {
    if m.ink_right > m.ink_left {
        m.ink_right - m.ink_left
    } else {
        m.advance
    }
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

/// Builds a wide math accent (`\widehat`, `\widetilde`, `\widecheck`, `\overrightarrow`, ...).
///
/// Per TeX Rule 12 and `layout.rs::put_accent`, non-assemblable wide accents (`\widehat`,
/// `\widetilde`, `\widecheck`) pick the **widest discrete variant not wider than `base_width`**
/// (falling back to the smallest variant) so they never overhang the base, whereas assemblable
/// accents (`\overrightarrow`, `\overleftarrow`, `\overleftrightarrow`) stretch to at least
/// `base_width`.
pub(crate) fn build_wide_accent(
    font: &dyn MathFont,
    ch: char,
    base_width: EmUnit,
    scale: EmUnit,
    ink: PaintToken,
) -> Frame {
    if font.horizontal_assembly(ch).is_some() {
        return build_horizontal_stretchy(font, ch, base_width, scale, ink);
    }
    let variants = font.horizontal_variants(ch);
    if variants.is_empty() {
        return build_horizontal_stretchy(font, ch, base_width, scale, ink);
    }
    let var_m = variants
        .iter()
        .rev()
        .find(|v| em_mul(em_from_f32(horiz_ink_width(v)), scale) <= base_width)
        .or_else(|| variants.first())
        .copied()
        .unwrap();
    let var_w_f = horiz_ink_width(&var_m);
    let vw = em_mul(em_from_f32(var_w_f), scale);
    let v_asc = em_mul(em_from_f32(var_m.ascent.max(0.05)), scale);
    let v_desc = em_mul(em_from_f32(var_m.descent.max(0.0)), scale);
    let base_gid = font.glyph(ch).map_or(var_m.glyph_id, |bm| bm.glyph_id);
    let slot = horiz_slot_for_variant(base_gid, &variants, var_m.glyph_id);

    Frame {
        role: FrameRole::Accent,
        bounds: Bounds::new(vw, v_asc, v_desc),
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
                scale,
                codepoint: u32::from(ch),
                ink: PaintToken::Inherit,
                bounds: Bounds::new(vw, v_asc, v_desc),
            },
        }]),
    }
}

/// Builds a horizontally stretched brace / arrow [`Frame`] of at least `min_width`.
pub(crate) fn build_horizontal_stretchy(
    font: &dyn MathFont,
    ch: char,
    min_width: EmUnit,
    scale: EmUnit,
    ink: PaintToken,
) -> Frame {
    let Some(base_m) = font.glyph(ch) else {
        let th = em_ratio(ONE_PT, 2, 5);
        return Frame {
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
    };

    let unscaled_w = if scale > 0 {
        em_to_f32(min_width) / em_to_f32(scale).max(0.05)
    } else {
        em_to_f32(min_width)
    };
    let variants = font.horizontal_variants(ch);
    let var_m = variants
        .iter()
        .find(|v| horiz_ink_width(v) + 0.01 >= unscaled_w)
        .or_else(|| variants.last())
        .copied()
        .unwrap_or(base_m);
    let var_w_f = horiz_ink_width(&var_m);

    if var_w_f + 0.01 >= unscaled_w || font.horizontal_assembly(ch).is_none() {
        let vw = em_mul(em_from_f32(var_w_f), scale);
        let v_asc = em_mul(em_from_f32(var_m.ascent.max(0.05)), scale);
        let v_desc = em_mul(em_from_f32(var_m.descent.max(0.0)), scale);
        let slot = horiz_slot_for_variant(base_m.glyph_id, &variants, var_m.glyph_id);

        return Frame {
            role: FrameRole::Accent,
            bounds: Bounds::new(vw, v_asc, v_desc),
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
                    scale,
                    codepoint: u32::from(ch),
                    ink: PaintToken::Inherit,
                    bounds: Bounds::new(vw, v_asc, v_desc),
                },
            }]),
        };
    }

    // Extensible multi-piece horizontal assembly (`left`, `mid`, `right`, `extender` repeaters) in `Size4Regular`!
    let asm = font.horizontal_assembly(ch).unwrap();
    let min_overlap = em_mul(em_from_f32(asm.min_connector_overlap.max(0.0)), scale).max(0);
    let mut fixed_sum: EmUnit = 0;
    let mut n_fixed: usize = 0;
    let mut ext_sum: EmUnit = 0;
    let mut n_ext: usize = 0;
    for p in &asm.parts {
        let adv = em_mul(em_from_f32(p.full_advance), scale);
        if p.extender {
            ext_sum = em_add(ext_sum, adv);
            n_ext += 1;
        } else {
            fixed_sum = em_add(fixed_sum, adv);
            n_fixed += 1;
        }
    }

    let mut repeats: usize = 1;
    if n_ext > 0 {
        while repeats < 256 {
            let count = n_fixed + repeats * n_ext;
            let joins_min = (count.saturating_sub(1) as i64) * i64::from(min_overlap);
            let span = i64::from(fixed_sum) + (repeats as i64) * i64::from(ext_sum) - joins_min;
            if span >= i64::from(min_width) {
                break;
            }
            repeats += 1;
        }
    }

    let mut seq = Vec::with_capacity(n_fixed + repeats * n_ext);
    for (p_idx, part) in asm.parts.iter().enumerate() {
        let count = if part.extender { repeats } else { 1 };
        for _ in 0..count {
            seq.push((p_idx, part));
        }
    }

    let total_adv: i64 = seq
        .iter()
        .map(|(_, p)| i64::from(em_mul(em_from_f32(p.full_advance), scale)))
        .sum();
    let joins = seq.len().saturating_sub(1);
    let overlap: EmUnit = if joins == 0 {
        0
    } else {
        let max_ov = seq
            .windows(2)
            .map(|w| {
                let conn = w[0].1.end_connector.min(w[1].1.start_connector);
                em_mul(em_from_f32(conn), scale)
            })
            .min()
            .unwrap_or(min_overlap)
            .max(min_overlap);
        let ideal = ((total_adv - i64::from(min_width)) / (joins as i64))
            .clamp(i64::from(min_overlap), i64::from(max_ov));
        ideal as EmUnit
    };

    let mut children = Vec::with_capacity(seq.len());
    let mut cur_u: EmUnit = 0;
    let mut max_asc: EmUnit = 0;
    let mut max_desc: EmUnit = 0;
    let total_parts = asm.parts.len();

    for (p_idx, part) in &seq {
        let pm = part.glyph;
        let pw = em_mul(em_from_f32(horiz_ink_width(&pm)), scale);
        let p_asc = em_mul(em_from_f32(pm.ascent.max(0.05)), scale);
        let p_desc = em_mul(em_from_f32(pm.descent.max(0.0)), scale);
        let p_full = em_mul(em_from_f32(part.full_advance), scale);
        max_asc = max_asc.max(p_asc);
        max_desc = max_desc.max(p_desc);
        let piece_cp = horizontal_piece_codepoint(ch, *p_idx, total_parts, part.extender);
        children.push(ChildItem {
            du: cur_u,
            dv: 0,
            rel_src_start: 0,
            src_len: 0,
            content: IrElement::CharAtom {
                slot: FontSlot::Size4Regular,
                scale,
                codepoint: piece_cp,
                ink: PaintToken::Inherit,
                bounds: Bounds::new(pw, p_asc, p_desc),
            },
        });
        cur_u = em_sub(em_add(cur_u, p_full), overlap);
    }

    let assembled_w = if seq.is_empty() {
        min_width
    } else {
        em_add(cur_u, overlap)
    };

    Frame {
        role: FrameRole::Accent,
        bounds: Bounds::new(assembled_w, max_asc, max_desc),
        ink,
        surface: PaintToken::Inherit,
        border: None,
        edit_zone: false,
        items: children.into(),
    }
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
