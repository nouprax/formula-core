//! `formula-core`: a platform-independent math formula layout & incremental editing engine.
//!
//! Pipeline:
//! - Batch rendering ([`render_latex`], [`render_document`]): LaTeX -> CST -> Semantic IR ->
//!   memoized fixed-point [`Frame`] composition -> [`Snapshot`] / [`RenderTape`].
//! - Sub-millisecond incremental editing ([`Session`]): [`Edit`] -> [`reparse_cst`] ->
//!   [`semantic::lower_cst`] -> [`compose_root`] -> [`Snapshot`].
//!
//! ```
//! let font = &formula_core::bundled_font();
//! let snap = formula_core::render_latex(r"\frac{a+b}{2}", font, &Default::default()).unwrap();
//! assert!(snap.bounds().width > 0);
//! ```

pub(crate) mod color;
#[rustfmt::skip]
pub(crate) mod color_table;
pub mod compose;
pub mod cst;
pub(crate) mod enclose_util;
pub mod equations;
pub mod error;
pub mod font;
pub mod ir;
pub mod linebreak;
pub(crate) mod mhchem;
pub mod opentype;
#[allow(unused_macros, unused_imports)]
pub(crate) mod options;
#[allow(dead_code)]
pub(crate) mod parse;
pub(crate) mod regexp;
pub mod render;
pub mod semantic;
pub mod session;
#[allow(dead_code, unreachable_pub)]
mod shapes;
mod stack;
pub mod svg;
#[rustfmt::skip]
#[allow(dead_code, unreachable_pub)]
mod symbol_table;
#[allow(dead_code, unreachable_pub)]
mod symbols;
pub mod tape;
pub(crate) mod unit_util;
pub mod variants;

pub use color::Color;
pub use compose::{ComposeCache, ComposeStepCounts, ComposedBox, MemoSlot, compose_root};
pub use cst::{
    CstElement, CstNode, CstStepCounts, CstToken, Edit, NodeKind, ScopeBalance, ScopeMark,
    TokenKind, lex_tokens, parse_cst, reparse_cst, token_slice_balance,
};
pub use equations::{TagMode, TagSide};
pub use error::Error;
pub use font::{
    Corner, GlyphAssembly, GlyphMetrics, GlyphPart, MathConstants, MathFont, PathCmd, StubFont,
};
pub use ir::{
    BorderSpec, Bounds, ChildItem, EmUnit, FontSlot, Frame, FrameRole, HALF_EM, IR_VERSION,
    IrElement, MAX_DIMEN, ONE_EM, ONE_PT, PaintToken, PathStep, PathVerb, SLANT_CROSS, SLANT_DOWN,
    SLANT_UP, ThemeSlot, em_add, em_clamp, em_div, em_from_f32, em_from_font_units, em_mul,
    em_ratio, em_sub, em_to_f32,
};
pub use linebreak::{
    BINOP_PENALTY, FORCE_BREAK, HYPHEN_PENALTY, NO_BREAK, Overflow, REL_PENALTY, Segment,
};
#[cfg(feature = "bundled-font")]
pub use opentype::{BUNDLED_FONT_DATA, bundled_font};
pub use opentype::{FontError, FontMetrics, OpenTypeMathFont};
pub use render::{
    RenderOptions, Rendered, Style, render_document, render_document_recover, render_latex,
    render_latex_recover, render_latex_segments,
};
pub use session::{MathMode, Session, SessionOpts, StepStats, compile_math, compile_with_font};
pub use tape::{
    CaretBox, CaretSide, EqMark, FlatCmd, FlatOp, HitOutcome, LinkArea, ParseIssue, RectBox,
    RenderTape, ShapeOutlines, Snapshot, TapeDiff, alt_text,
};
