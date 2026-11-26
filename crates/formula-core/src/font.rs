//! Font abstraction used by layout.
//!
//! Layout only ever talks to a [`MathFont`]. The production implementation is
//! [`crate::OpenTypeMathFont`], which reads an OpenType font with a `MATH`
//! table inside the core, so every platform gets identical metrics.
//! [`StubFont`] provides simple deterministic metrics for unit tests.

/// Metrics of a single glyph, in em at scale 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphMetrics {
    pub glyph_id: u16,
    pub advance: f32,
    pub ascent: f32,
    pub descent: f32,
    pub italic_correction: f32,
    /// Horizontal ink extent (bounding-box x-min / x-max). Italic glyphs can
    /// extend past `advance`, so this is needed to avoid clipping.
    pub ink_left: f32,
    pub ink_right: f32,
}

/// The subset of OpenType `MATH` table constants used by layout, in em.
/// Field names follow the OpenType spec so a real font maps one to one.
#[derive(Debug, Clone, PartialEq)]
pub struct MathConstants {
    pub script_percent_scale_down: f32,
    pub script_script_percent_scale_down: f32,
    pub axis_height: f32,
    pub fraction_rule_thickness: f32,
    pub fraction_numerator_shift_up: f32,
    pub fraction_numerator_display_style_shift_up: f32,
    pub fraction_denominator_shift_down: f32,
    pub fraction_denominator_display_style_shift_down: f32,
    pub fraction_numerator_gap_min: f32,
    pub fraction_num_display_style_gap_min: f32,
    pub fraction_denominator_gap_min: f32,
    pub fraction_denom_display_style_gap_min: f32,
    pub superscript_shift_up: f32,
    pub superscript_shift_up_cramped: f32,
    pub superscript_bottom_min: f32,
    pub superscript_bottom_max_with_subscript: f32,
    pub superscript_baseline_drop_max: f32,
    pub subscript_shift_down: f32,
    pub subscript_top_max: f32,
    pub subscript_baseline_drop_min: f32,
    pub sub_superscript_gap_min: f32,
    pub space_after_script: f32,
    pub display_operator_min_height: f32,
    pub upper_limit_gap_min: f32,
    pub upper_limit_baseline_rise_min: f32,
    pub lower_limit_gap_min: f32,
    pub lower_limit_baseline_drop_min: f32,
    pub radical_vertical_gap: f32,
    pub radical_display_style_vertical_gap: f32,
    pub radical_rule_thickness: f32,
    pub radical_extra_ascender: f32,
}

impl Default for MathConstants {
    /// Values close to Latin Modern Math, converted to em.
    fn default() -> Self {
        Self {
            script_percent_scale_down: 0.70,
            script_script_percent_scale_down: 0.50,
            axis_height: 0.250,
            fraction_rule_thickness: 0.040,
            fraction_numerator_shift_up: 0.394,
            fraction_numerator_display_style_shift_up: 0.677,
            fraction_denominator_shift_down: 0.345,
            fraction_denominator_display_style_shift_down: 0.686,
            fraction_numerator_gap_min: 0.040,
            fraction_num_display_style_gap_min: 0.120,
            fraction_denominator_gap_min: 0.040,
            fraction_denom_display_style_gap_min: 0.120,
            superscript_shift_up: 0.363,
            superscript_shift_up_cramped: 0.289,
            superscript_bottom_min: 0.108,
            superscript_bottom_max_with_subscript: 0.344,
            superscript_baseline_drop_max: 0.250,
            subscript_shift_down: 0.247,
            subscript_top_max: 0.344,
            subscript_baseline_drop_min: 0.200,
            sub_superscript_gap_min: 0.160,
            space_after_script: 0.056,
            display_operator_min_height: 1.300,
            upper_limit_gap_min: 0.200,
            upper_limit_baseline_rise_min: 0.111,
            lower_limit_gap_min: 0.167,
            lower_limit_baseline_drop_min: 0.600,
            radical_vertical_gap: 0.050,
            radical_display_style_vertical_gap: 0.148,
            radical_rule_thickness: 0.040,
            radical_extra_ascender: 0.040,
        }
    }
}

/// One outline command, in em with `y` growing downwards (same convention as
/// the display list), relative to the glyph's baseline origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCmd {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

/// One part of a [`GlyphAssembly`], in em at scale 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphPart {
    pub glyph: GlyphMetrics,
    /// Length of the part along the stretch direction.
    pub full_advance: f32,
    /// Length of the connector at the start (bottom, for vertical assemblies).
    pub start_connector: f32,
    /// Length of the connector at the end (top, for vertical assemblies).
    pub end_connector: f32,
    /// Whether the part may be repeated to reach a larger size.
    pub extender: bool,
}

/// How to build an arbitrarily large glyph from parts (OpenType
/// `GlyphAssembly`). Vertical parts are listed bottom to top.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphAssembly {
    pub parts: Vec<GlyphPart>,
    /// Minimum overlap between consecutive parts, in em.
    pub min_connector_overlap: f32,
}

pub trait MathFont {
    /// Looks up the glyph for `ch`. `None` means the font cannot render it.
    fn glyph(&self, ch: char) -> Option<GlyphMetrics>;

    fn constants(&self) -> &MathConstants;

    /// Pre-built vertical size variants of `ch`, smallest first (from the
    /// `MATH` table's `MathVariants`). Empty if the font has none.
    fn vertical_variants(&self, _ch: char) -> Vec<GlyphMetrics> {
        Vec::new()
    }

    /// How to assemble `ch` from parts when it must be taller than its
    /// largest variant. `None` if the font has no assembly for it.
    fn vertical_assembly(&self, _ch: char) -> Option<GlyphAssembly> {
        None
    }

    /// The outline of a glyph, if the font can provide it.
    fn glyph_outline(&self, _glyph_id: u16) -> Option<Vec<PathCmd>> {
        None
    }
}

/// Test font with approximate, deterministic metrics.
///
/// Glyph ids are the low 16 bits of the codepoint, which is **not** what any
/// real font uses. Use [`crate::OpenTypeMathFont`] for real rendering.
#[derive(Debug, Default)]
pub struct StubFont {
    constants: MathConstants,
}

impl MathFont for StubFont {
    fn glyph(&self, ch: char) -> Option<GlyphMetrics> {
        let (advance, ascent, descent, italic_correction) = match crate::symbols::upright(ch) {
            '0'..='9' => (0.50, 0.65, 0.0, 0.0),
            'b' | 'd' | 'f' | 'h' | 'k' | 'l' | 't' => (0.50, 0.70, 0.0, 0.05),
            'g' | 'j' | 'p' | 'q' | 'y' => (0.50, 0.45, 0.20, 0.03),
            'a'..='z' => (0.50, 0.45, 0.0, 0.03),
            'A'..='Z' => (0.72, 0.68, 0.0, 0.05),
            '(' | ')' | '[' | ']' | '{' | '}' | '⟨' | '⟩' => (0.39, 0.75, 0.25, 0.0),
            '√' => (0.83, 0.80, 0.20, 0.0),
            '∑' | '∏' => (1.00, 0.75, 0.25, 0.0),
            '∫' | '∮' => (0.55, 0.80, 0.30, 0.15),
            '+' | '\u{2212}' | '=' | '<' | '>' | '±' | '∓' | '×' | '÷' | '≤' | '≥' | '≠' | '≈'
            | '≡' | '∼' | '→' | '←' | '⇒' => (0.78, 0.58, 0.08, 0.0),
            ',' | ';' | '.' => (0.28, 0.10, 0.19, 0.0),
            _ => (0.60, 0.68, 0.0, 0.0),
        };
        Some(GlyphMetrics {
            glyph_id: (u32::from(ch) & 0xFFFF) as u16,
            advance,
            ascent,
            descent,
            italic_correction,
            ink_left: 0.0,
            ink_right: advance + italic_correction,
        })
    }

    fn constants(&self) -> &MathConstants {
        &self.constants
    }
}
