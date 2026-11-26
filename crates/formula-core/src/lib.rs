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
pub mod opentype;
pub mod parser;
pub mod svg;
mod symbols;

pub use ast::{Array, CellStyle, ColumnAlign, Limits, Operator};
pub use display::{DisplayList, FontId, Glyph, IR_VERSION, Item, Rule};
pub use error::Error;
pub use font::{
    GlyphAssembly, GlyphMetrics, GlyphPart, MathConstants, MathFont, PathCmd, StubFont,
};
pub use layout::Style;
#[cfg(feature = "bundled-font")]
pub use opentype::{BUNDLED_FONT_DATA, bundled_font};
pub use opentype::{FontError, OpenTypeMathFont};

#[derive(Debug, Clone, Default)]
pub struct RenderOptions {
    pub style: Style,
}

/// Parses and lays out a LaTeX math expression.
pub fn render_latex(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<DisplayList, Error> {
    let ast = parser::parse(latex)?;
    Ok(layout::layout(&ast, font, options.style))
}
