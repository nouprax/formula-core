//! UniFFI bindings: generates Swift and Kotlin APIs over `mathcore`.
//!
//! The exported types mirror `mathcore::display` one to one. Generate the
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
#[derive(Debug, Clone, uniffi::Record)]
pub struct DisplayList {
    pub version: u32,
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub items: Vec<DisplayItem>,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MathError {
    #[error("parse error at byte {offset}: {message}")]
    Parse { message: String, offset: u64 },
}

#[uniffi::export]
pub fn ir_version() -> u32 {
    mathcore::IR_VERSION
}

#[uniffi::export]
pub fn render_latex(latex: String, style: MathStyle) -> Result<DisplayList, MathError> {
    let options = mathcore::RenderOptions {
        style: match style {
            MathStyle::Text => mathcore::Style::Text,
            MathStyle::Display => mathcore::Style::Display,
        },
    };
    let dl =
        mathcore::render_latex(&latex, &mathcore::StubFont::default(), &options).map_err(|e| {
            match e {
                mathcore::Error::Parse { message, offset } => MathError::Parse {
                    message,
                    offset: offset as u64,
                },
            }
        })?;
    Ok(DisplayList {
        version: dl.version,
        width: dl.width,
        ascent: dl.ascent,
        descent: dl.descent,
        items: dl
            .items
            .into_iter()
            .map(|item| match item {
                mathcore::Item::Glyph(g) => DisplayItem::Glyph {
                    font: g.font,
                    glyph_id: g.glyph_id,
                    codepoint: g.codepoint.into(),
                    x: g.x,
                    y: g.y,
                    scale: g.scale,
                },
                mathcore::Item::Rule(r) => DisplayItem::Rule {
                    x: r.x,
                    y: r.y,
                    width: r.width,
                    height: r.height,
                },
            })
            .collect(),
    })
}
