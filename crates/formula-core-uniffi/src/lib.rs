//! UniFFI bindings: generates Swift and Kotlin APIs over `formula-core`.
//!
//! The exported types mirror `formula_core::display` one to one. Generate the
//! bindings with `scripts/gen-bindings.sh`.

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum MathStyle {
    Text,
    Display,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum DisplayItem {
    /// `(x, y)` is the baseline origin.
    Glyph {
        font: u16,
        glyph_id: u16,
        codepoint: u32,
        x: f32,
        y: f32,
        scale: f32,
    },
    /// `(x, y)` is the top-left corner.
    Rule {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
}

/// Lengths in em; origin at the left end of the baseline; y grows downwards.
/// `width` is the advance; the ink spans `[ink_left, ink_right]` horizontally
/// (italic glyphs can overhang the advance), so size views from those.
#[derive(Debug, Clone, uniffi::Record)]
pub struct DisplayList {
    pub version: u32,
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub ink_left: f32,
    pub ink_right: f32,
    pub items: Vec<DisplayItem>,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MathError {
    #[error("parse error at byte {offset}: {message}")]
    Parse { message: String, offset: u64 },
}

#[uniffi::export]
pub fn ir_version() -> u32 {
    formula_core::IR_VERSION
}

/// The bundled math font (OpenType). Load it (CTFontManager / Typeface) to
/// draw the glyph ids in a display list.
#[uniffi::export]
pub fn bundled_font_data() -> Vec<u8> {
    formula_core::BUNDLED_FONT_DATA.to_vec()
}

/// What to do with a formula wider than `max_width` (MathJax 4's
/// `displayOverflow`).
#[derive(Debug, Clone, Copy, Default, uniffi::Enum)]
pub enum Overflow {
    /// Break it into lines (TeXbook chapter 19).
    #[default]
    Linebreak,
    /// Scale it down to fit.
    Scale,
    /// Leave it as it is (the host may scroll it).
    Overflow,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct RenderOptions {
    pub style: MathStyle,
    /// Available width in em; `None` for unlimited (only forced breaks such
    /// as `\\` apply).
    #[uniffi(default = None)]
    pub max_width: Option<f32>,
    pub overflow: Overflow,
}

/// A piece of an in-line formula, the penalty for breaking the line after it
/// (TeX's scale: 10000 never, -10000 always), and the space (em) before the
/// next segment, to keep on the same line and drop at a break.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Segment {
    pub list: DisplayList,
    pub penalty: i32,
    pub glue_after: f32,
}

fn core_options(options: &RenderOptions) -> formula_core::RenderOptions {
    formula_core::RenderOptions {
        style: match options.style {
            MathStyle::Text => formula_core::Style::Text,
            MathStyle::Display => formula_core::Style::Display,
        },
        max_width: options.max_width,
        overflow: match options.overflow {
            Overflow::Linebreak => formula_core::Overflow::Linebreak,
            Overflow::Scale => formula_core::Overflow::Scale,
            Overflow::Overflow => formula_core::Overflow::Overflow,
        },
    }
}

fn error(e: formula_core::Error) -> MathError {
    match e {
        formula_core::Error::Parse { message, offset } => MathError::Parse {
            message,
            offset: offset as u64,
        },
    }
}

/// Parses and lays out `latex`; wider than `options.max_width` it is broken
/// into lines or scaled, per `options.overflow`.
#[uniffi::export]
pub fn render_latex(latex: String, options: RenderOptions) -> Result<DisplayList, MathError> {
    formula_core::render_latex(
        &latex,
        formula_core::bundled_font(),
        &core_options(&options),
    )
    .map(convert)
    .map_err(error)
}

/// Cuts an in-line formula where TeX allows a line break, for the host's
/// text engine to wrap (e.g. one text attachment per segment).
#[uniffi::export]
pub fn render_latex_segments(
    latex: String,
    options: RenderOptions,
) -> Result<Vec<Segment>, MathError> {
    let segments = formula_core::render_latex_segments(
        &latex,
        formula_core::bundled_font(),
        &core_options(&options),
    )
    .map_err(error)?;
    Ok(segments
        .into_iter()
        .map(|s| Segment {
            list: convert(s.list),
            penalty: s.penalty,
            glue_after: s.glue_after,
        })
        .collect())
}

fn convert(dl: formula_core::DisplayList) -> DisplayList {
    DisplayList {
        version: dl.version,
        width: dl.width,
        ascent: dl.ascent,
        descent: dl.descent,
        ink_left: dl.ink_left,
        ink_right: dl.ink_right,
        items: dl
            .items
            .into_iter()
            .map(|item| match item {
                formula_core::Item::Glyph(g) => DisplayItem::Glyph {
                    font: g.font,
                    glyph_id: g.glyph_id,
                    codepoint: g.codepoint.into(),
                    x: g.x,
                    y: g.y,
                    scale: g.scale,
                },
                formula_core::Item::Rule(r) => DisplayItem::Rule {
                    x: r.x,
                    y: r.y,
                    width: r.width,
                    height: r.height,
                },
            })
            .collect(),
    }
}
