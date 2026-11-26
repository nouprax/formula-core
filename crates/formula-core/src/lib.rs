//! `formula-core`: a platform-independent math formula layout engine.
//!
//! Pipeline: LaTeX → [`parser`] → [`ast::Node`] → [`layout`] → [`DisplayList`].
//!
//! The [`DisplayList`] is the platform-independent IR: positioned glyph ids
//! and rules in em units. Platform renderers (CoreText, Android Canvas,
//! DirectWrite, Canvas2D/WebGPU) only draw it; they never measure text.
//!
//! ```
//! let font = formula_core::bundled_font();
//! let dl = formula_core::render_latex(r"\frac{a+b}{2}", font, &Default::default()).unwrap();
//! assert!(dl.width > 0.0);
//! ```

pub mod ast;
pub mod display;
pub mod error;
pub mod font;
pub mod layout;
pub mod linebreak;
pub mod opentype;
pub mod parser;
pub mod svg;
mod symbols;

pub use ast::{Array, ColumnAlign, GenFrac, Limits, Operator, Style};
pub use display::{DisplayList, FontId, Glyph, IR_VERSION, Item, Rule};
pub use error::Error;
pub use font::{
    Corner, GlyphAssembly, GlyphMetrics, GlyphPart, MathConstants, MathFont, PathCmd, StubFont,
};
pub use linebreak::{Overflow, Segment};
#[cfg(feature = "bundled-font")]
pub use opentype::{BUNDLED_FONT_DATA, bundled_font};
pub use opentype::{FontError, OpenTypeMathFont};

#[derive(Debug, Clone, Default)]
pub struct RenderOptions {
    pub style: Style,
    /// Available width in em. A wider formula is handled per `overflow`;
    /// `None` means unlimited (only forced breaks such as `\\` apply).
    pub max_width: Option<f32>,
    pub overflow: Overflow,
}

/// Parses and lays out a LaTeX math expression. Wider than
/// `options.max_width`, it is broken into lines (TeXbook chapter 19) or
/// scaled, per `options.overflow`.
pub fn render_latex(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<DisplayList, Error> {
    let ast = parser::parse(latex)?;
    Ok(linebreak::layout_display(
        &ast,
        font,
        options.style,
        options.max_width,
        options.overflow,
    ))
}

/// Parses an in-line LaTeX math expression and cuts it where TeX allows a
/// line break (after top-level relations and binary operators), so a host
/// text engine can wrap it with the surrounding text. `max_width` and
/// `overflow` are not used.
pub fn render_latex_segments(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<Vec<Segment>, Error> {
    let ast = parser::parse(latex)?;
    Ok(linebreak::segments(&ast, font, options.style))
}
