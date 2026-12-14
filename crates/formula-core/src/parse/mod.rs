//! Unified Zero-Leak Parse & LSP Subsystem (`docs/parse-lsp-architecture.md`).
//!
//! Architecture:
//! - **`parse::core`**: 100% syntax-agnostic kernel owning `TextRope`, `AtomScanner`,
//!   `CoreCursor`, `BindingEnv`, `ParseCache`, `Sink<'s>` (`Batch` vs. `Full`), and the
//!   `src/stack.rs` `Calls` driver.
//! - **`parse::element` & `parse::host`**: Stateless `ElementSpec` descriptor contract and
//!   concrete `Host<'a, 's>` callback facade.

mod core;
pub(crate) mod element;
pub(crate) mod elements;
pub(crate) mod host;
pub(crate) mod notice;
pub(crate) mod symbol;
#[cfg(test)]
mod tests;
pub(crate) mod tree;

use std::ops::Range;

use crate::semantic::MathLevel;

#[allow(unused_imports)]
pub(crate) use core::{
    BindingEnv, BindingValue, ChunkEnvDelta, ColorBinding, CompactAtomText, CompactReadSet,
    EnvDeltaMap, EnvEpoch, LabelBinding, LexAtomKind, MacroBodyPiece, ParseCache, RopeChunks,
    TagFormBinding, TextRope, TextSummary, UserControlSeqDef, UserEnvDef, VirtualAtom,
    tokenize_virtual_atoms,
};
#[allow(unused_imports)]
pub(crate) use element::tex_fraction_split_finalizer;
pub(crate) use tree::{LoweredProgram, ParsedFormula};

/// One-shot batch parse (`Sink::Batch`: zero `SyntaxNode` / `SymbolTable` / `Fix` allocations).
#[inline]
pub(crate) fn parse_batch(
    latex: &str,
    registry: &element::ElementRegistry,
    env: &mut BindingEnv,
    math_level: MathLevel,
) -> Result<LoweredProgram, (notice::ErrorId, String, u32)> {
    let rope = TextRope::from_str_slice(latex);
    core::drive_batch(&rope, registry, env, math_level, None)
}

/// Cold full parse (`Sink::Full`: builds persistent `TextRope`, $B = 32$ `SyntaxChunk` B-trees,
/// `SymbolTable`, `NodeSemanticIndex`, multi-error `Notice`s, and populates `ParseCache`).
#[inline]
pub(crate) fn parse_full(
    latex: &str,
    registry: &element::ElementRegistry,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
    math_level: MathLevel,
) -> ParsedFormula {
    let rope = TextRope::from_str_slice(latex);
    core::drive_full(&rope, registry, env_in, cache, math_level)
}

/// Sublinear incremental edit on an existing [`ParsedFormula`] (`§5.2`).
#[inline]
pub(crate) fn edit_parsed_formula(
    prev: &ParsedFormula,
    delete: Range<u32>,
    insert: &str,
    registry: &element::ElementRegistry,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
    math_level: MathLevel,
) -> ParsedFormula {
    let next_rope = prev.rope.edit(delete.clone(), insert);
    core::reparse_incremental(
        prev,
        &next_rope,
        delete,
        insert.len() as u32,
        registry,
        env_in,
        cache,
        math_level,
    )
}
