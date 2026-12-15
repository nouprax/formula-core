//! Syntax-agnostic parse kernel (`parse::core`).
//!
//! All submodules and `Host` internal fields have `pub(in crate::parse::core)` visibility
//! (`§7.1 #1`), enforcing a compile-time zero-leak boundary between `parse::core` and
//! `parse::elements` / `lsp`.

pub(in crate::parse::core) mod cache;
pub(in crate::parse::core) mod cursor;
pub(in crate::parse::core) mod driver;
pub(in crate::parse::core) mod dyck;
pub(in crate::parse::core) mod env;
pub(in crate::parse::core) mod incremental;
pub(in crate::parse::core) mod lexer;
pub(in crate::parse::core) mod rope;
pub(in crate::parse::core) mod sink;

pub(crate) use cache::{ParseCache, ScopeStyle};
pub(crate) use cursor::{
    CompactAtomText, LexAtomView, OpaqueScanMatch, ProvenanceBuf, SpliceFrame, SubBufferCloser,
    VirtualAtom,
};
pub(crate) use driver::{Host, drive_batch, drive_batch_probes_with_guard, drive_full};
pub(crate) use dyck::DyckSummary;
pub(crate) use env::{
    BindingEnv, BindingValue, CapturedTagBindings, ChunkEnvDelta, ColorBinding, CompactReadSet,
    EnvDeltaMap, EnvEpoch, LabelBinding, MacroBodyPiece, TagFormBinding, UserControlSeqDef,
    UserEnvDef, tokenize_virtual_atoms,
};
pub(crate) use incremental::reparse_incremental;
pub(crate) use lexer::{LexAtomKind, OpaqueScanFailure, OpaqueScanRule};
pub(crate) use rope::{RopeChunks, TextRope, TextSummary};
pub(crate) use sink::NodeMarker;
