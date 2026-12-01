//! `formula-core`: a platform-independent math formula layout engine.
//!
//! Pipeline ([`render_latex`], in `render.rs`; the parser's set-up in
//! `parse.rs`): LaTeX → the TeX parser (`tex`, a translation of MathJax's
//! TeX input) → [`ast::Node`] → [`layout`] → [`DisplayList`].
//!
//! The [`DisplayList`] is the platform-independent IR: positioned glyph ids
//! and rules in em units. Platform renderers (CoreText, Android Canvas,
//! DirectWrite, Canvas2D/WebGPU) only draw it; they never measure text.
//!
//! ```
//! let font = &formula_core::bundled_font();
//! let dl = formula_core::render_latex(r"\frac{a+b}{2}", font, &Default::default()).unwrap();
//! assert!(dl.width > 0.0);
//! ```

pub mod ast;
mod color;
#[rustfmt::skip]
mod color_table;
pub mod compose;
pub mod cst;
pub mod display;
pub mod equations;
pub mod error;
pub mod font;
pub mod ir;
pub mod layout;
pub mod linebreak;
pub mod opentype;
pub mod packed;
mod paragraph;
mod parse;
mod render;
pub mod semantic;
pub mod session;
mod shapes;
mod stack;
pub mod svg;
pub mod tape;
pub(crate) mod tex;
#[rustfmt::skip]
mod symbol_table;
mod symbols;
pub mod variants;

pub use ast::{
    Array, ColumnAlign, GenFrac, Interline, Length, LengthUnit, Limits, LineStyle, Operator,
    PairSpacing, Position, Span, Style,
};
pub use compose::{ComposeCache, ComposeStepCounts, ComposedBox, MemoSlot, compose_root};
pub use cst::{
    CstElement, CstNode, CstStepCounts, CstToken, Edit, NodeKind, ScopeBalance, ScopeMark,
    TokenKind, lex_tokens, parse_cst, reparse_cst, token_slice_balance,
};
pub use display::{
    Color, DisplayList, FontId, Glyph, IR_VERSION, Item, Link, Path, Rule, Tag, parse_path_data,
    path_data,
};
pub use equations::{TagMode, TagSide};
pub use error::Error;
pub use font::{
    Corner, GlyphAssembly, GlyphMetrics, GlyphPart, MathConstants, MathFont, PathCmd, StubFont,
};
pub use ir::{
    BorderSpec, Bounds, ChildItem, EmUnit, FontSlot, Frame, FrameRole, HALF_EM, IrElement,
    MAX_DIMEN, ONE_EM, ONE_PT, PaintToken, SLANT_CROSS, SLANT_DOWN, SLANT_UP, ThemeSlot,
};
pub use linebreak::{Overflow, Segment};
#[cfg(feature = "bundled-font")]
pub use opentype::{BUNDLED_FONT_DATA, bundled_font};
pub use opentype::{FontError, FontMetrics, OpenTypeMathFont};
pub use packed::{GlyphOutlines, PackedList, Paths, alt_text};
#[cfg(test)]
pub(crate) use parse::parse_default as parse;
pub use render::{
    RenderOptions, Rendered, render_document, render_document_recover, render_latex,
    render_latex_recover, render_latex_segments,
};
pub use session::{MathMode, Session, SessionOpts, StepStats, compile_math, compile_with_font};
pub use tape::{
    CaretBox, CaretSide, FlatCmd, FlatOp, HitOutcome, ParseIssue, RectBox, RenderTape, Snapshot,
    TapeDiff,
};
