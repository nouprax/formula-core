//! Room on the stack for a formula's nesting.
//!
//! Parsing and layout recurse once per level of nesting. [`grown`] wraps
//! each recursive step: when less than [`RED_ZONE`] of the stack is left,
//! the step goes on on a new [`SEGMENT`] allocated on the heap (stacker,
//! through psm: on every target, wasm32 included), so a deep formula does
//! not overflow the caller's stack, whatever its size. The parser's
//! [`MAX_DEPTH`](crate::tex::parse_options::MAX_DEPTH) still bounds nesting: a formula too deep is
//! the same error everywhere, and the memory it takes stays bounded.
//! Dropping an AST does not recurse at all (`Node`'s `Drop`), since the
//! compiler's drop of nested nodes cannot be wrapped by [`grown`].

/// The stack a step may need before the next one checks again: a few
/// frames of the parser or layout, at most some tens of KB in a debug
/// build.
const RED_ZONE: usize = 128 * 1024;

/// The size of each segment of stack allocated when one runs low.
const SEGMENT: usize = 1024 * 1024;

/// Runs `step`, on a new segment of stack if this one runs low.
#[inline]
pub(crate) fn grown<R>(step: impl FnOnce() -> R) -> R {
    stacker::maybe_grow(RED_ZONE, SEGMENT, step)
}
