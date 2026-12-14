//! Zero-`g/j/y` diagnostic, span, edit, and deterministic structural hashing primitives
//! for the unified `parse` & LSP subsystem.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

// ============================================================================
// Deterministic 128-bit Structural Hasher (`ParseHasher128`)
// ============================================================================

/// Deterministic 128-bit wyhash-style structural hasher for green tokens,
/// chunks, syntax subtrees, and binding witnesses.
#[derive(Copy, Clone, Debug)]
pub(crate) struct ParseHasher128 {
    s0: u64,
    s1: u64,
    len: u64,
}

impl ParseHasher128 {
    const P0: u64 = 0xA076_1D64_78BD_642F;
    const P1: u64 = 0xE703_7ED1_A0B4_28DB;
    const P2: u64 = 0x8EBC_6AF0_9C88_C6E3;
    const P3: u64 = 0x5899_65CC_7537_4CC3;

    #[inline]
    const fn wymix(a: u64, b: u64) -> (u64, u64) {
        let full = (a as u128).wrapping_mul(b as u128);
        let lo = full as u64;
        let hi = (full >> 64) as u64;
        (lo ^ hi, lo.wrapping_add(hi))
    }

    #[inline]
    pub(crate) const fn new(seed: u64) -> Self {
        Self {
            s0: seed ^ Self::P0,
            s1: seed.rotate_left(29) ^ Self::P1,
            len: 0,
        }
    }

    #[inline]
    pub(crate) fn write_u8(&mut self, v: u8) {
        self.write_u64(u64::from(v) | 0x0100);
    }

    #[inline]
    pub(crate) fn write_u16(&mut self, v: u16) {
        self.write_u64(u64::from(v) | (1u64 << 17));
    }

    #[inline]
    pub(crate) fn write_u32(&mut self, v: u32) {
        self.write_u64(u64::from(v) | (1u64 << 33));
    }

    #[inline]
    pub(crate) fn write_u64(&mut self, v: u64) {
        let (m0, m1) = Self::wymix(self.s0 ^ Self::P2, v ^ self.s1);
        self.s0 = m0;
        self.s1 = m1 ^ self.s0.rotate_left(17);
        self.len = self.len.wrapping_add(8);
    }

    #[inline]
    pub(crate) fn write_u128(&mut self, v: u128) {
        self.write_u64(v as u64);
        self.write_u64((v >> 64) as u64);
    }

    pub(crate) fn write_bytes(&mut self, bytes: &[u8]) {
        self.write_u64(bytes.len() as u64);
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            let mut arr = [0u8; 8];
            arr.copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(arr));
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            let mut arr = [0u8; 8];
            arr[..rem.len()].copy_from_slice(rem);
            arr[rem.len()] = 0x80;
            self.write_u64(u64::from_le_bytes(arr));
        }
    }

    #[inline]
    pub(crate) fn finish(self) -> u128 {
        let (f0, f1) = Self::wymix(self.s0 ^ self.len, self.s1 ^ Self::P3);
        let (h0, h1) = Self::wymix(f0 ^ Self::P0, f1 ^ Self::P2);
        u128::from(h0) | (u128::from(h1) << 64)
    }
}

// ============================================================================
// Zero-Dependency Safe Inline Small Slice (`InlineSlice<T, N>`)
// ============================================================================

/// Safe zero-dependency small-buffer collection storing up to `N` `Copy + Default`
/// items inline on the stack before spilling to a heap `Vec<T>` (`INV-9`).
#[derive(Clone)]
pub(crate) enum InlineSlice<T: Copy + Default, const N: usize> {
    Inline { len: u8, buf: [T; N] },
    Heap(Vec<T>),
}

impl<T: Copy + Default, const N: usize> Default for InlineSlice<T, N> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy + Default, const N: usize> InlineSlice<T, N> {
    #[inline]
    pub(crate) fn new() -> Self {
        Self::Inline {
            len: 0,
            buf: [T::default(); N],
        }
    }

    #[inline]
    pub(crate) fn single(item: T) -> Self {
        let mut s = Self::new();
        s.push(item);
        s
    }

    #[inline]
    pub(crate) fn as_slice(&self) -> &[T] {
        match self {
            Self::Inline { len, buf } => &buf[..usize::from(*len)],
            Self::Heap(vec) => vec.as_slice(),
        }
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.as_slice().len()
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn push(&mut self, item: T) {
        match self {
            Self::Inline { len, buf } => {
                let cur = usize::from(*len);
                if cur < N {
                    buf[cur] = item;
                    *len += 1;
                } else {
                    let mut vec = Vec::with_capacity(N * 2);
                    vec.extend_from_slice(&buf[..cur]);
                    vec.push(item);
                    *self = Self::Heap(vec);
                }
            }
            Self::Heap(vec) => vec.push(item),
        }
    }

    pub(crate) fn pop(&mut self) -> Option<T> {
        match self {
            Self::Inline { len, buf } => {
                if *len == 0 {
                    None
                } else {
                    *len -= 1;
                    Some(buf[usize::from(*len)])
                }
            }
            Self::Heap(vec) => vec.pop(),
        }
    }

    pub(crate) fn extend_from_slice(&mut self, items: &[T]) {
        for &it in items {
            self.push(it);
        }
    }
}

impl<T: Copy + Default + fmt::Debug, const N: usize> fmt::Debug for InlineSlice<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl<T: Copy + Default + PartialEq, const N: usize> PartialEq for InlineSlice<T, N> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + Default + Eq, const N: usize> Eq for InlineSlice<T, N> {}

// ============================================================================
// Spans, Position Units & Multi-Error Notices (Zero `g/j/y` Public Identifiers)
// ============================================================================

/// LSP / host position encoding unit negotiation (`utf-8`, `utf-16`, `utf-32`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) enum CodeUnit {
    Utf8 = 0,
    #[default]
    Utf16 = 1,
    Utf32 = 2,
}

/// Absolute UTF-8 byte span `[start, start + len)` within a formula or document slot.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct TextSpan {
    pub(crate) start: u32,
    pub(crate) len: u32,
}

impl TextSpan {
    #[inline]
    pub(crate) const fn new(start: u32, len: u32) -> Self {
        Self { start, len }
    }

    #[inline]
    pub(crate) const fn end(self) -> u32 {
        self.start.saturating_add(self.len)
    }

    #[inline]
    pub(crate) const fn is_zero_len(self) -> bool {
        self.len == 0
    }

    #[inline]
    pub(crate) fn bounds(self) -> Range<u32> {
        self.start..self.end()
    }

    #[inline]
    pub(crate) fn cover(self, other: Self) -> Self {
        let s = self.start.min(other.start);
        let e = self.end().max(other.end());
        Self {
            start: s,
            len: e.saturating_sub(s),
        }
    }

    #[inline]
    pub(crate) const fn contains_offset(self, off: u32) -> bool {
        off >= self.start && off <= self.end()
    }
}

/// Scope-relative or container-relative UTF-8 byte span `[rel_start, rel_start + len)`.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct RelSpan {
    pub(crate) rel_start: u32,
    pub(crate) len: u32,
}

impl RelSpan {
    #[inline]
    pub(crate) const fn new(rel_start: u32, len: u32) -> Self {
        Self { rel_start, len }
    }

    #[inline]
    pub(crate) const fn end(self) -> u32 {
        self.rel_start.saturating_add(self.len)
    }

    #[inline]
    pub(crate) fn cover(self, other: Self) -> Self {
        let s = self.rel_start.min(other.rel_start);
        let e = self.end().max(other.end());
        Self {
            rel_start: s,
            len: e.saturating_sub(s),
        }
    }

    #[inline]
    pub(crate) const fn to_abs(self, base: u32) -> TextSpan {
        TextSpan {
            start: base.saturating_add(self.rel_start),
            len: self.len,
        }
    }

    #[inline]
    pub(crate) const fn rebase(self, sub_base: u32) -> Self {
        Self {
            rel_start: self.rel_start.saturating_sub(sub_base),
            len: self.len,
        }
    }
}

/// Diagnostic severity level (strictly zero `g/j/y` letters).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) enum NoticeLevel {
    #[default]
    Error = 0,
    Warn = 1,
    Info = 2,
    Hint = 3,
}

/// Diagnostic provenance distinguishing strict TeX / MathJax errors from recovery notes (`INV-2`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) enum NoticeSource {
    /// Genuine strict TeX / MathJax 4.1.3 error (`seq == 0` is the exact `render_latex` error).
    Strict { seq: u32, strict_offset: u32 },
    /// Secondary editor recovery diagnostic or lint hint emitted after healing.
    Recover,
}

/// Stable MathJax 4.1.3 / `formula-core` diagnostic identifier.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ErrorId(pub(crate) &'static str);

impl ErrorId {
    pub(crate) const AMBIGUOUS_USE_OF: Self = Self("AmbiguousUseOf");
    pub(crate) const DOUBLE_EXPONENT: Self = Self("DoubleExponent");
    pub(crate) const DOUBLE_EXPONENT_PRIME: Self = Self("DoubleExponentPrime");
    pub(crate) const DOUBLE_SUBSCRIPTS: Self = Self("DoubleSubscripts");
    pub(crate) const MISPLACED_LIMITS: Self = Self("MisplacedLimits");
    pub(crate) const EXTRA_OPEN_MISSING_CLOSE: Self = Self("ExtraOpenMissingClose");
    pub(crate) const EXTRA_CLOSE_MISSING_OPEN: Self = Self("ExtraCloseMissingOpen");
    pub(crate) const EXTRA_CLOSE_LOOKING: Self = Self("ExtraCloseLooking");
    pub(crate) const MISSING_LEFT_EXTRA_RIGHT: Self = Self("MissingLeftExtraRight");
    pub(crate) const EXTRA_LEFT_MISSING_RIGHT: Self = Self("ExtraLeftMissingRight");
    pub(crate) const EXTRA_MIDDLE: Self = Self("ExtraMiddle");
    pub(crate) const ENV_BAD_END: Self = Self("EnvBadEnd");
    pub(crate) const ENV_MISSING_END: Self = Self("EnvMissingEnd");
    pub(crate) const MISSING_BEGIN_EXTRA_END: Self = Self("MissingBeginExtraEnd");
    pub(crate) const MISPLACED: Self = Self("Misplaced");
    pub(crate) const MISSING_ARG_FOR: Self = Self("MissingArgFor");
    pub(crate) const UNDEFINED_CONTROL_SEQ: Self = Self("UndefinedControlSequence");
    pub(crate) const NESTING_TOO_DEEP: Self = Self("FormulaNestedTooDeep");
    pub(crate) const MAX_MACRO_SUB_1: Self = Self("MaxMacroSub1");
    pub(crate) const MAX_MACRO_SUB_2: Self = Self("MaxMacroSub2");
    pub(crate) const BUFFER_EXCEEDED: Self = Self("MaxBufferSize");
    pub(crate) const MISSING_BEGINGROUP: Self = Self("MissingBegingroup");
    pub(crate) const MISSING_CLOSE_BRACKET: Self = Self("MissingCloseBracket");
    pub(crate) const MISSING_CLOSE_BRACE: Self = Self("MissingCloseBrace");
    pub(crate) const RUNAWAY_ARGUMENT: Self = Self("RunawayArgument");
    pub(crate) const MISMATCH_USE_DEF: Self = Self("MismatchUseDef");
    pub(crate) const MISSING_CS: Self = Self("MissingCS");
    pub(crate) const MISSING_REPLACEMENT_STRING: Self = Self("MissingReplacementString");
    pub(crate) const CANT_USE_HASH_1: Self = Self("CantUseHash1");
    pub(crate) const CANT_USE_HASH_2: Self = Self("CantUseHash2");
    pub(crate) const SEQUENTIAL_PARAM: Self = Self("SequentialParam");
    pub(crate) const ILLEGAL_MACRO_PARAM: Self = Self("IllegalMacroParam");
    pub(crate) const ILLEGAL_CONTROL_SEQ_NAME: Self = Self("IllegalControlSequenceName");
    pub(crate) const ILLEGAL_PARAM_NUMBER: Self = Self("IllegalParamNumber");
    pub(crate) const CANT_DEFINE_CS: Self = Self("CantDefineCS");
    pub(crate) const NEW_EXT_DEFINED: Self = Self("NewextDefined");
    pub(crate) const NEW_EXT_UNDEFINED: Self = Self("NewextUndefined");
    pub(crate) const MISSING_EQUALS: Self = Self("MissingEquals");
    pub(crate) const INVALID_GLOBAL: Self = Self("InvalidGlobal");
    pub(crate) const RETRY: Self = Self("Retry");
    pub(crate) const MISSING_DIM_OR_UNITS: Self = Self("MissingDimOrUnits");
    pub(crate) const BRACKET_MUST_BE_DIMEN: Self = Self("BracketMustBeDimension");
    pub(crate) const MISSING_OR_UNRECOGNIZED_DELIM: Self = Self("MissingOrUnrecognizedDelim");
    pub(crate) const NO_CLOSING_DELIM: Self = Self("NoClosingDelim");
    pub(crate) const MISSING_OPEN_BRACE_SUB: Self = Self("MissingOpenBraceSub");
    pub(crate) const MISSING_OPEN_BRACE_SUP: Self = Self("MissingOpenBraceSup");
    pub(crate) const MISSING_SCRIPT_ARG: Self = Self("MissingScriptArg");
    pub(crate) const BAD_MATH_STYLE: Self = Self("BadMathStyleFor");
    pub(crate) const ILLEGAL_ALIGNMENT: Self = Self("IllegalAlign");
    pub(crate) const MULTIPLE_ROOT_SHIFT: Self = Self("MultipleBBoxProperty");
    pub(crate) const INTEGER_ARG: Self = Self("IntegerArg");
    pub(crate) const ROOT_ONLY: Self = Self("CommandNotAllowedInEnv");
    pub(crate) const MISSING_OF: Self = Self("NoClosingChar");
    pub(crate) const MISSING_BOX: Self = Self("MissingBoxFor");
    pub(crate) const UNSUPPORTED_HFILL: Self = Self("UnsupportedHFill");
    pub(crate) const INVALID_MML_TOKEN: Self = Self("NotMathMLToken");
    pub(crate) const INVALID_MML_ATTR: Self = Self("InvalidMathMLAttr");
    pub(crate) const UNKNOWN_MML_ATTR: Self = Self("UnknownAttrForElement");
    pub(crate) const INVALID_OPERATOR: Self = Self("InvalidOperator");
    pub(crate) const MATH_MODE_ONLY: Self = Self("MathModeOnly");
    pub(crate) const MATH_MACRO: Self = Self("MathMacro");
    pub(crate) const MATH_NOT_TERMINATED: Self = Self("MathNotTerminated");
    pub(crate) const BAD_UNICODE_HEX: Self = Self("BadRawUnicode");
    pub(crate) const BAD_UNICODE_NUM: Self = Self("NumericArg");
    pub(crate) const BAD_UNICODE_FONT: Self = Self("BadFont");
    pub(crate) const BAD_CHAR_CONST: Self = Self("InvalidAlphanumeric");
    pub(crate) const MISSING_CHAR_CONST: Self = Self("MissingNumber");
    pub(crate) const INVALID_COLOR_MODEL: Self = Self("UndefinedColorModel");
    pub(crate) const INVALID_COLOR_VALUE: Self = Self("InvalidColor");
    pub(crate) const COLOR_MODEL_RANGE: Self = Self("ModelArg1");
    pub(crate) const COLOR_MODEL_COUNT: Self = Self("ModelArg2");
    pub(crate) const INVALID_DECIMAL_NUMBER: Self = Self("InvalidDecimalNumber");
    pub(crate) const INVALID_NUMBER: Self = Self("InvalidNumber");
    pub(crate) const INVALID_BBOX_PROPERTY: Self = Self("InvalidBBoxProperty");
    pub(crate) const UNKNOWN_NOTATION: Self = Self("UnknownNotation");
    pub(crate) const ENV_INVALID_NAME: Self = Self("InvalidEnv");
    pub(crate) const ENV_UNKNOWN: Self = Self("NoSuchEnvironment");
    pub(crate) const ERRONEOUS_NESTING_EQ: Self = Self("ErroneousNestingEq");
    pub(crate) const EQUATIONS_NOT_WHOLE: Self = Self("EquationsNotWhole");
    pub(crate) const POSITIVE_INTEGER_ARG: Self = Self("PositiveIntegerArg");
    pub(crate) const EXTRA_ALIGN_TAB: Self = Self("ExtraAlignTab");
    pub(crate) const MULTLINE_ONE_COL: Self = Self("MultlineRowsOneCol");
    pub(crate) const SHOVE_ENV_ONLY: Self = Self("CommandOnlyAllowedInEnv");
    pub(crate) const SHOVE_AT_START: Self = Self("CommandAtTheBeginingOfLine");
    pub(crate) const BREAK_ALIGN_CONTEXT: Self = Self("BreakAlignContext");
    pub(crate) const ILLEGAL_PREAM_TOKEN: Self = Self("IllegalPreamToken");
    pub(crate) const COL_SPEC_ONE_CHAR: Self = Self("ColSpecOneChar");
    pub(crate) const TOO_MANY_COLS: Self = Self("TooManyCols");
    pub(crate) const MAX_TEMPLATE_SUB: Self = Self("MaxTemplateSub");
    pub(crate) const INVALID_ALIGN_CHAR: Self = Self("InvalidAlignChar");
    pub(crate) const TOO_MANY_ALIGN_CHARS: Self = Self("TooManyAlignChars");
    pub(crate) const LABEL_MULTIPLY_DEFINED: Self = Self("LabelMultiplyDefined");
    pub(crate) const MULTIPLE_COMMAND: Self = Self("MultipleCommand");
    pub(crate) const TAG_NOT_ALLOWED: Self = Self("TagNotAllowed");
    pub(crate) const DUPLICATE_TAG_FORM: Self = Self("DuplicateTagForm");
    pub(crate) const UNDEFINED_TAG_FORM: Self = Self("UndefinedTagForm");
    pub(crate) const EMPTY_TAG_FORM: Self = Self("EmptyTagForm");
    pub(crate) const PROTECTED_MACRO: Self = Self("ProtectedMacro");
    pub(crate) const BAD_PACKAGE_NAME: Self = Self("BadPackageName");
    pub(crate) const BAD_REQUIRE: Self = Self("BadRequire");
    pub(crate) const REQUIRE_FAIL: Self = Self("RequireFail");
    pub(crate) const BAD_ALIGNMENT: Self = Self("BadAlignment");
    pub(crate) const BAD_WIDTH: Self = Self("BadWidth");
    pub(crate) const MISSING_ARG_FOR_COLUMN: Self = Self("MissingArgForColumn");
    pub(crate) const MISSING_COL_DIM_OR_UNITS: Self = Self("MissingColumnDimOrUnits");
    pub(crate) const COL_ARG_NOT_NUM: Self = Self("ColArgNotNum");
    pub(crate) const XALIGN_OVERFLOW: Self = Self("XalignOverflow");
    pub(crate) const INVALID_USE: Self = Self("InvalidUse");
    pub(crate) const MULTIPLE_BBOX_PROPERTY: Self = Self("MultipleBBoxProperty");
    pub(crate) const BBOX_STYLE: Self = Self("BBoxStyle");
    pub(crate) const INVALID_SMASH_ARG: Self = Self("InvalidSmashArg");
    pub(crate) const ILLEGAL_GLOBAL: Self = Self("InvalidGlobal");
    pub(crate) const CANT_USE_HASH2: Self = Self("CantUseHash2");
    pub(crate) const ILLEGAL_ALIGN: Self = Self("IllegalAlign");
    pub(crate) const BAD_MATH_STYLE_FOR: Self = Self("BadMathStyleFor");
    pub(crate) const EXTRA_RIGHT_MISSING_LEFT: Self = Self("MissingLeftExtraRight");
    pub(crate) const MISSING_SCRIPT: Self = Self("MissingScriptArg");
    pub(crate) const MISSING_OPEN_FOR_SUP: Self = Self("MissingOpenBraceSup");
    pub(crate) const MISSING_OPEN_FOR_SUB: Self = Self("MissingOpenBraceSub");
    pub(crate) const MISPLACED_MOVE_ROOT: Self = Self("CommandNotAllowedInEnv");
    pub(crate) const MULTIPLE_MOVE_ROOT: Self = Self("MultipleBBoxProperty");
    pub(crate) const TOKEN_NOT_FOUND_FOR_COMMAND: Self = Self("NoClosingChar");
    pub(crate) const BAD_RAW_UNICODE: Self = Self("BadRawUnicode");
    pub(crate) const BAD_UNICODE_DIMEN: Self = Self("NumericArg");
    pub(crate) const BAD_FONT: Self = Self("BadFont");
    pub(crate) const BAD_UNICODE: Self = Self("BadRawUnicode");
    pub(crate) const INVALID_ALPHANUMERIC: Self = Self("InvalidAlphanumeric");
    pub(crate) const MISSING_NUMBER: Self = Self("MissingNumber");
}

/// Single UTF-8 text replacement edit attached to a [`Fix`] or formatter pass.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct TextEdit {
    pub(crate) span: TextSpan,
    pub(crate) insert: String,
}

/// Structured quick-fix or code-action edit bundle attached to a [`Notice`].
#[cfg(feature = "serde")]
mod arc_slice_codec {
    use std::sync::Arc;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(super) fn serialize<T: Serialize, S: Serializer>(
        val: &Arc<[T]>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        (**val).serialize(s)
    }

    pub(super) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Arc<[T]>, D::Error> {
        Vec::<T>::deserialize(d).map(Arc::from)
    }
}

#[cfg(feature = "serde")]
mod opt_arc_slice_codec {
    use std::sync::Arc;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(super) fn serialize<T: Serialize, S: Serializer>(
        val: &Option<Arc<[T]>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        val.as_deref().serialize(s)
    }

    pub(super) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Arc<[T]>>, D::Error> {
        Option::<Vec<T>>::deserialize(d).map(|opt| opt.map(Arc::from))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Fix {
    pub(crate) label: String,
    #[cfg_attr(feature = "serde", serde(with = "arc_slice_codec"))]
    pub(crate) edits: Arc<[TextEdit]>,
}

/// Secondary source location linked to a [`Notice`] (e.g., matching `\begin{align}` opener).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct RelatedSpan {
    pub(crate) span: TextSpan,
    pub(crate) label: String,
}

/// Unified diagnostic record produced by `Sink::Full` (`Session`, `Document`, and LSP).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Notice {
    pub(crate) code: &'static str,
    pub(crate) level: NoticeLevel,
    pub(crate) reason: String,
    pub(crate) span: TextSpan,
    pub(crate) source: NoticeSource,
    #[cfg_attr(feature = "serde", serde(with = "opt_arc_slice_codec"))]
    pub(crate) related: Option<Arc<[RelatedSpan]>>,
    #[cfg_attr(feature = "serde", serde(with = "opt_arc_slice_codec"))]
    pub(crate) fixes: Option<Arc<[Fix]>>,
}

impl Notice {
    /// Rebases all spans in this notice by adding `delta` (saturating).
    #[inline]
    pub(crate) fn shift_offset(&self, delta: u32) -> Self {
        self.rebase_delta(i64::from(delta))
    }

    /// Rebases all spans in this notice by a signed byte `delta` (clamped to `>= 0`).
    pub(crate) fn rebase_delta(&self, delta: i64) -> Self {
        let shift_u32 = |v: u32| -> u32 { ((i64::from(v)) + delta).max(0) as u32 };
        let shift_span = |s: TextSpan| TextSpan::new(shift_u32(s.start), s.len);
        let related = self.related.as_ref().map(|rel| {
            rel.iter()
                .map(|r| RelatedSpan {
                    span: shift_span(r.span),
                    label: r.label.clone(),
                })
                .collect::<Vec<_>>()
                .into()
        });
        let fixes = self.fixes.as_ref().map(|fxs| {
            fxs.iter()
                .map(|fx| Fix {
                    label: fx.label.clone(),
                    edits: fx
                        .edits
                        .iter()
                        .map(|e| TextEdit {
                            span: shift_span(e.span),
                            insert: e.insert.clone(),
                        })
                        .collect::<Vec<_>>()
                        .into(),
                })
                .collect::<Vec<_>>()
                .into()
        });
        Self {
            code: self.code,
            level: self.level,
            reason: self.reason.clone(),
            span: shift_span(self.span),
            source: match self.source {
                NoticeSource::Strict { seq, strict_offset } => NoticeSource::Strict {
                    seq,
                    strict_offset: shift_u32(strict_offset),
                },
                NoticeSource::Recover => NoticeSource::Recover,
            },
            related,
            fixes,
        }
    }
}
