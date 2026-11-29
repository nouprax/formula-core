//! [`MathFont`] backed by an OpenType font with a `MATH` table.

use std::fmt;

use ttf_parser::gsub::{SingleSubstitution, SubstitutionSubtable};
use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag, math};

use crate::font::{
    Corner, GlyphAssembly, GlyphMetrics, GlyphPart, MathConstants, MathFont, PathCmd, kern_at,
};

/// The bundled font: New Computer Modern Math 4.0, Regular (from New
/// Computer Modern 8.1.1; GUST Font License, see
/// `fonts/new-computer-modern-math/`).
#[cfg(feature = "bundled-font")]
pub static BUNDLED_FONT_DATA: &[u8] =
    include_bytes!("../../../fonts/new-computer-modern-math/NewCMMath-Regular.otf");

/// The bundled New Computer Modern Math font, parsed (its table
/// directory read, about 8,000 instructions) on each call: nothing is kept
/// between calls.
#[cfg(feature = "bundled-font")]
pub fn bundled_font() -> OpenTypeMathFont<'static> {
    OpenTypeMathFont::from_bytes(BUNDLED_FONT_DATA).expect("bundled font is a valid math font")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontError {
    /// The data is not a parsable OpenType/TrueType font.
    Invalid,
    /// The font has no `MATH` table (or no `MathConstants`).
    NoMathTable,
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            FontError::Invalid => "not a valid OpenType font",
            FontError::NoMathTable => "font has no OpenType MATH table",
        })
    }
}

impl std::error::Error for FontError {}

/// A font's vertical metrics in em, all positive distances from the
/// baseline (`descender` below it): `hhea` ascender, descender and line
/// gap, `OS/2` x-height and cap height (0 if the font has none), and the
/// `MATH` axis height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    pub ascender: f32,
    pub descender: f32,
    pub line_gap: f32,
    pub x_height: f32,
    pub cap_height: f32,
    pub axis_height: f32,
}

pub struct OpenTypeMathFont<'a> {
    face: Face<'a>,
    /// 1 / unitsPerEm: converts font units to em.
    scale: f32,
    constants: MathConstants,
}

impl fmt::Debug for OpenTypeMathFont<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenTypeMathFont")
            .field("units_per_em", &self.face.units_per_em())
            .field("glyphs", &self.face.number_of_glyphs())
            .finish_non_exhaustive()
    }
}

impl<'a> OpenTypeMathFont<'a> {
    pub fn from_bytes(data: &'a [u8]) -> Result<Self, FontError> {
        let face = Face::parse(data, 0).map_err(|_| FontError::Invalid)?;
        let scale = 1.0 / f32::from(face.units_per_em());
        let c = face
            .tables()
            .math
            .and_then(|m| m.constants)
            .ok_or(FontError::NoMathTable)?;
        let v = |m: math::MathValue| f32::from(m.value) * scale;
        let constants = MathConstants {
            script_percent_scale_down: f32::from(c.script_percent_scale_down()) / 100.0,
            script_script_percent_scale_down: f32::from(c.script_script_percent_scale_down())
                / 100.0,
            axis_height: v(c.axis_height()),
            fraction_rule_thickness: v(c.fraction_rule_thickness()),
            fraction_numerator_shift_up: v(c.fraction_numerator_shift_up()),
            fraction_numerator_display_style_shift_up: v(
                c.fraction_numerator_display_style_shift_up()
            ),
            fraction_denominator_shift_down: v(c.fraction_denominator_shift_down()),
            fraction_denominator_display_style_shift_down: v(
                c.fraction_denominator_display_style_shift_down()
            ),
            fraction_numerator_gap_min: v(c.fraction_numerator_gap_min()),
            fraction_num_display_style_gap_min: v(c.fraction_num_display_style_gap_min()),
            fraction_denominator_gap_min: v(c.fraction_denominator_gap_min()),
            fraction_denom_display_style_gap_min: v(c.fraction_denom_display_style_gap_min()),
            superscript_shift_up: v(c.superscript_shift_up()),
            superscript_shift_up_cramped: v(c.superscript_shift_up_cramped()),
            superscript_bottom_min: v(c.superscript_bottom_min()),
            superscript_bottom_max_with_subscript: v(c.superscript_bottom_max_with_subscript()),
            superscript_baseline_drop_max: v(c.superscript_baseline_drop_max()),
            subscript_shift_down: v(c.subscript_shift_down()),
            subscript_top_max: v(c.subscript_top_max()),
            subscript_baseline_drop_min: v(c.subscript_baseline_drop_min()),
            sub_superscript_gap_min: v(c.sub_superscript_gap_min()),
            space_after_script: v(c.space_after_script()),
            display_operator_min_height: f32::from(c.display_operator_min_height()) * scale,
            upper_limit_gap_min: v(c.upper_limit_gap_min()),
            upper_limit_baseline_rise_min: v(c.upper_limit_baseline_rise_min()),
            lower_limit_gap_min: v(c.lower_limit_gap_min()),
            lower_limit_baseline_drop_min: v(c.lower_limit_baseline_drop_min()),
            radical_vertical_gap: v(c.radical_vertical_gap()),
            radical_display_style_vertical_gap: v(c.radical_display_style_vertical_gap()),
            radical_rule_thickness: v(c.radical_rule_thickness()),
            radical_extra_ascender: v(c.radical_extra_ascender()),
            radical_kern_before_degree: v(c.radical_kern_before_degree()),
            radical_kern_after_degree: v(c.radical_kern_after_degree()),
            radical_degree_bottom_raise: f32::from(c.radical_degree_bottom_raise_percent()) / 100.0,
            accent_base_height: v(c.accent_base_height()),
            overbar_vertical_gap: v(c.overbar_vertical_gap()),
            overbar_rule_thickness: v(c.overbar_rule_thickness()),
            overbar_extra_ascender: v(c.overbar_extra_ascender()),
            underbar_vertical_gap: v(c.underbar_vertical_gap()),
            underbar_rule_thickness: v(c.underbar_rule_thickness()),
            underbar_extra_descender: v(c.underbar_extra_descender()),
            stack_top_shift_up: v(c.stack_top_shift_up()),
            stack_top_display_style_shift_up: v(c.stack_top_display_style_shift_up()),
            stack_bottom_shift_down: v(c.stack_bottom_shift_down()),
            stack_bottom_display_style_shift_down: v(c.stack_bottom_display_style_shift_down()),
            stack_gap_min: v(c.stack_gap_min()),
            stack_display_style_gap_min: v(c.stack_display_style_gap_min()),
            stretch_stack_gap_above_min: v(c.stretch_stack_gap_above_min()),
            stretch_stack_gap_below_min: v(c.stretch_stack_gap_below_min()),
        };
        Ok(Self {
            face,
            scale,
            constants,
        })
    }

    /// The font's vertical metrics in em, for renderers that place it next
    /// to the host's text font.
    pub fn font_metrics(&self) -> FontMetrics {
        let s = self.scale;
        FontMetrics {
            ascender: f32::from(self.face.ascender()) * s,
            descender: -f32::from(self.face.descender()) * s,
            line_gap: f32::from(self.face.line_gap()) * s,
            x_height: self.face.x_height().map_or(0.0, |v| f32::from(v) * s),
            cap_height: self.face.capital_height().map_or(0.0, |v| f32::from(v) * s),
            axis_height: self.constants.axis_height,
        }
    }

    fn metrics(&self, gid: GlyphId) -> GlyphMetrics {
        let s = self.scale;
        let advance = self
            .face
            .glyph_hor_advance(gid)
            .map_or(0.0, |a| f32::from(a) * s);
        let bbox = self.face.glyph_bounding_box(gid);
        let (ascent, descent) = bbox.map_or((0.0, 0.0), |b| {
            (f32::from(b.y_max) * s, -f32::from(b.y_min) * s)
        });
        let (ink_left, ink_right) = bbox.map_or((0.0, 0.0), |b| {
            (f32::from(b.x_min) * s, f32::from(b.x_max) * s)
        });
        let ink_bottom = bbox.map_or(0.0, |b| f32::from(b.y_min) * s);
        let ink_top = bbox.map_or(0.0, |b| f32::from(b.y_max) * s);
        let top_accent = self
            .face
            .tables()
            .math
            .and_then(|m| m.glyph_info)
            .and_then(|gi| gi.top_accent_attachments)
            .and_then(|ta| ta.get(gid))
            .map(|v| f32::from(v.value) * s);
        let italic_correction = self
            .face
            .tables()
            .math
            .and_then(|m| m.glyph_info)
            .and_then(|gi| gi.italic_corrections)
            .and_then(|ic| ic.get(gid))
            .map_or(0.0, |v| f32::from(v.value) * s);
        GlyphMetrics {
            glyph_id: gid.0,
            advance,
            ascent: ascent.max(0.0),
            descent: descent.max(0.0),
            italic_correction,
            ink_left,
            ink_right,
            ink_bottom,
            ink_top,
            top_accent,
        }
    }

    /// The `ssty` substitute of `gid` for script `level` (1 or 2): the
    /// alternate at index `level - 1` (the last one if there are fewer), or
    /// a single substitution.
    fn script_alternate(&self, gid: GlyphId, level: u8) -> Option<GlyphId> {
        let gsub = self.face.tables().gsub?;
        let feature = gsub
            .features
            .into_iter()
            .find(|f| f.tag == Tag::from_bytes(b"ssty"))?;
        for index in feature.lookup_indices {
            let Some(lookup) = gsub.lookups.get(index) else {
                continue;
            };
            for subtable in lookup.subtables.into_iter::<SubstitutionSubtable>() {
                match subtable {
                    SubstitutionSubtable::Alternate(a) => {
                        if let Some(set) = a.coverage.get(gid).and_then(|i| a.alternate_sets.get(i))
                        {
                            let n = set.alternates.len();
                            if n > 0 {
                                return set.alternates.get(u16::from(level - 1).min(n - 1));
                            }
                        }
                    }
                    SubstitutionSubtable::Single(SingleSubstitution::Format1 {
                        coverage,
                        delta,
                    }) => {
                        if coverage.contains(gid) {
                            return Some(GlyphId(gid.0.wrapping_add_signed(delta)));
                        }
                    }
                    SubstitutionSubtable::Single(SingleSubstitution::Format2 {
                        coverage,
                        substitutes,
                    }) => {
                        if let Some(g) = coverage.get(gid).and_then(|i| substitutes.get(i)) {
                            return Some(g);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    fn construction(&self, ch: char, horizontal: bool) -> Option<math::GlyphConstruction<'_>> {
        let gid = self.face.glyph_index(ch)?;
        let variants = self.face.tables().math?.variants?;
        if horizontal {
            variants.horizontal_constructions.get(gid)
        } else {
            variants.vertical_constructions.get(gid)
        }
    }

    fn assembly(&self, ch: char, horizontal: bool) -> Option<GlyphAssembly> {
        let variants = self.face.tables().math?.variants?;
        let assembly = self.construction(ch, horizontal)?.assembly?;
        let s = self.scale;
        Some(GlyphAssembly {
            parts: assembly
                .parts
                .into_iter()
                .map(|p| GlyphPart {
                    glyph: self.metrics(p.glyph_id),
                    full_advance: f32::from(p.full_advance) * s,
                    start_connector: f32::from(p.start_connector_length) * s,
                    end_connector: f32::from(p.end_connector_length) * s,
                    extender: p.part_flags.extender(),
                })
                .collect(),
            min_connector_overlap: f32::from(variants.min_connector_overlap) * s,
        })
    }

    fn variants(&self, ch: char, horizontal: bool) -> Vec<GlyphMetrics> {
        self.construction(ch, horizontal)
            .map(|c| {
                c.variants
                    .into_iter()
                    .map(|v| self.metrics(v.variant_glyph))
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl MathFont for OpenTypeMathFont<'_> {
    fn glyph(&self, ch: char) -> Option<GlyphMetrics> {
        self.face.glyph_index(ch).map(|gid| self.metrics(gid))
    }

    fn script_glyph(&self, ch: char, level: u8) -> Option<GlyphMetrics> {
        let gid = self.face.glyph_index(ch)?;
        let gid = if level == 0 {
            gid
        } else {
            self.script_alternate(gid, level.min(2)).unwrap_or(gid)
        };
        Some(self.metrics(gid))
    }

    fn math_kern(&self, glyph_id: u16, corner: Corner, height: f32) -> f32 {
        let info = self
            .face
            .tables()
            .math
            .and_then(|m| m.glyph_info)
            .and_then(|gi| gi.kern_infos)
            .and_then(|k| k.get(GlyphId(glyph_id)));
        let Some(info) = info else { return 0.0 };
        let kern = match corner {
            Corner::TopRight => info.top_right,
            Corner::TopLeft => info.top_left,
            Corner::BottomRight => info.bottom_right,
            Corner::BottomLeft => info.bottom_left,
        };
        let Some(kern) = kern else { return 0.0 };
        let s = self.scale;
        let heights: Vec<f32> = (0..kern.count())
            .filter_map(|i| kern.height(i))
            .map(|v| f32::from(v.value) * s)
            .collect();
        let kerns: Vec<f32> = (0..=kern.count())
            .filter_map(|i| kern.kern(i))
            .map(|v| f32::from(v.value) * s)
            .collect();
        kern_at(&heights, &kerns, height)
    }

    fn constants(&self) -> &MathConstants {
        &self.constants
    }

    fn vertical_variants(&self, ch: char) -> Vec<GlyphMetrics> {
        self.variants(ch, false)
    }

    fn vertical_assembly(&self, ch: char) -> Option<GlyphAssembly> {
        self.assembly(ch, false)
    }

    fn horizontal_variants(&self, ch: char) -> Vec<GlyphMetrics> {
        self.variants(ch, true)
    }

    fn horizontal_assembly(&self, ch: char) -> Option<GlyphAssembly> {
        self.assembly(ch, true)
    }

    fn glyph_outline(&self, glyph_id: u16) -> Option<Vec<PathCmd>> {
        let mut sink = Sink {
            s: self.scale,
            cmds: Vec::new(),
        };
        self.face.outline_glyph(GlyphId(glyph_id), &mut sink)?;
        Some(sink.cmds)
    }
}

/// Converts font-unit, y-up outlines into em, y-down [`PathCmd`]s.
struct Sink {
    s: f32,
    cmds: Vec<PathCmd>,
}

impl OutlineBuilder for Sink {
    fn move_to(&mut self, x: f32, y: f32) {
        let s = self.s;
        self.cmds.push(PathCmd::MoveTo(x * s, -y * s));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let s = self.s;
        self.cmds.push(PathCmd::LineTo(x * s, -y * s));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let s = self.s;
        self.cmds
            .push(PathCmd::QuadTo(x1 * s, -y1 * s, x * s, -y * s));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let s = self.s;
        self.cmds.push(PathCmd::CubicTo(
            x1 * s,
            -y1 * s,
            x2 * s,
            -y2 * s,
            x * s,
            -y * s,
        ));
    }
    fn close(&mut self) {
        self.cmds.push(PathCmd::Close);
    }
}

#[cfg(all(test, feature = "bundled-font"))]
mod tests {
    use super::*;

    #[test]
    fn reads_bundled_math_constants() {
        let font = bundled_font();
        let c = font.constants();
        // New Computer Modern Math values (1000 units per em).
        assert_eq!(c.script_percent_scale_down, 0.70);
        assert_eq!(c.script_script_percent_scale_down, 0.50);
        assert!((c.axis_height - 0.250).abs() < 1e-6);
        assert!((c.fraction_rule_thickness - 0.040).abs() < 1e-6);
    }

    #[test]
    fn maps_math_italic_letters_with_italic_correction() {
        let f = &bundled_font();
        let x = f.glyph('\u{1D465}').expect("math italic x");
        assert!(x.advance > 0.4 && x.advance < 0.7);
        let upright = f.glyph('x').unwrap();
        assert_ne!(x.glyph_id, upright.glyph_id);
        let italic_f = f.glyph('\u{1D453}').unwrap();
        assert!(
            italic_f.italic_correction > 0.0,
            "italic f has an italic correction"
        );
    }

    #[test]
    fn script_styles_use_the_ssty_optical_sizes() {
        // The font's ssty alternates are the 7 pt and 5 pt designs (TeX's
        // cmmi7, cmmi5): wider, so they read well when scaled down.
        let f = &bundled_font();
        let x = '\u{1D465}';
        let [text, script, scriptscript] = [0, 1, 2].map(|l| f.script_glyph(x, l).unwrap());
        assert_eq!(text, f.glyph(x).unwrap());
        assert_ne!(script.glyph_id, text.glyph_id);
        assert_ne!(scriptscript.glyph_id, script.glyph_id);
        assert!(text.advance < script.advance && script.advance < scriptscript.advance);
        // Levels past scriptscript keep the last alternate; glyphs without
        // one (here `∑`) are unchanged.
        assert_eq!(f.script_glyph(x, 3), Some(scriptscript));
        assert_eq!(f.script_glyph('∑', 1), f.glyph('∑'));
    }

    #[test]
    fn reads_math_kerns() {
        // Italic F cuts in at its bottom right (-110 units at every height),
        // so a subscript tucks under it; it has no top-right kern.
        let f = &bundled_font();
        let italic_f = f.glyph('\u{1D439}').unwrap().glyph_id;
        assert!((f.math_kern(italic_f, Corner::BottomRight, 0.0) + 0.11).abs() < 1e-6);
        assert!((f.math_kern(italic_f, Corner::BottomRight, 0.5) + 0.11).abs() < 1e-6);
        assert_eq!(f.math_kern(italic_f, Corner::TopRight, 0.5), 0.0);
    }

    #[test]
    fn kern_heights_split_the_kern_values() {
        let (heights, kerns) = ([0.2, 0.5], [-0.3, -0.2, -0.1]);
        assert_eq!(kern_at(&heights, &kerns, 0.0), -0.3);
        assert_eq!(kern_at(&heights, &kerns, 0.2), -0.3);
        assert_eq!(kern_at(&heights, &kerns, 0.3), -0.2);
        assert_eq!(kern_at(&heights, &kerns, 0.9), -0.1);
        assert_eq!(kern_at(&[], &[0.05], 1.0), 0.05);
        assert_eq!(kern_at(&[], &[], 1.0), 0.0);
    }

    #[test]
    fn radical_has_growing_variants() {
        let v = bundled_font().vertical_variants('√');
        assert!(v.len() > 3);
        let h = |m: &GlyphMetrics| m.ascent + m.descent;
        assert!(v.windows(2).all(|w| h(&w[1]) > h(&w[0])));
    }

    #[test]
    fn parenthesis_has_an_assembly_with_an_extender() {
        let a = bundled_font()
            .vertical_assembly('(')
            .expect("assembly for (");
        assert_eq!(a.parts.len(), 3);
        assert_eq!(
            a.parts.iter().map(|p| p.extender).collect::<Vec<_>>(),
            [false, true, false]
        );
        assert!((a.min_connector_overlap - 0.020).abs() < 1e-6);
        assert!(bundled_font().vertical_assembly('⟨').is_none());
    }

    #[test]
    fn outlines_are_in_em_and_y_down() {
        let f = &bundled_font();
        let one = f.glyph('1').unwrap();
        let path = f.glyph_outline(one.glyph_id).unwrap();
        let ys: Vec<f32> = path
            .iter()
            .filter_map(|c| match c {
                PathCmd::MoveTo(_, y) | PathCmd::LineTo(_, y) => Some(*y),
                _ => None,
            })
            .collect();
        let top = ys.iter().cloned().fold(f32::INFINITY, f32::min);
        assert!(
            top < -0.6 && top > -0.8,
            "digit top is above the baseline: {top}"
        );
    }

    #[test]
    fn italic_capital_ink_extends_past_its_advance() {
        let v = bundled_font().glyph('\u{1D449}').unwrap();
        assert!((v.advance - 0.583).abs() < 1e-3);
        assert!((v.ink_right - 0.769).abs() < 1e-3);
    }

    #[test]
    fn font_metrics_are_in_em() {
        let m = bundled_font().font_metrics();
        // New Computer Modern Math: 1000 units per em.
        assert!((m.axis_height - 0.25).abs() < 1e-6);
        assert!(m.ascender > 0.5 && m.descender > 0.1, "{m:?}");
        assert!(m.x_height > 0.4 && m.x_height < 0.5, "{m:?}");
    }

    #[test]
    fn rejects_non_fonts() {
        assert_eq!(
            OpenTypeMathFont::from_bytes(b"not a font").unwrap_err(),
            FontError::Invalid
        );
    }
}
