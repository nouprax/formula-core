//! 100% syntax-agnostic, lossless `AtomScanner` parameterized by [`LexMode`].
//!
//! Architectural guarantee (`INV-1` & `INV-7`):
//! - Zero command-name branches (`\verb`, `\begin`, environment tables) live here.
//! - Every byte in the scanned `TextRope` slice belongs to exactly one [`LexAtom`].
//! - Opaque raw spans (`\verb|...|`, verbatim bodies) are scanned *only* on demand when
//!   an `Element` callback invokes `host.scan_opaque_until(rule, role)`.

use std::ops::Range;

use crate::parse::core::rope::TextRope;
use crate::parse::element::LexMode;
use crate::parse::notice::RelSpan;

/// Syntax-agnostic lexical atom classification.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum LexAtomKind {
    /// Alphabetic control word or solitary trailing `\`.
    ControlWord = 0,
    /// Single-character non-alphabetic control symbol.
    ControlChar = 1,
    /// Unescaped `{`.
    OpenBrace = 2,
    /// Unescaped `}`.
    CloseBrace = 3,
    /// `[`.
    OpenBracket = 4,
    /// `]`.
    CloseBracket = 5,
    /// `^`.
    SuperMark = 6,
    /// `_`.
    SubMark = 7,
    /// `&`.
    CellSep = 8,
    /// `#`.
    HashMark = 9,
    /// `~`.
    TildeSpace = 10,
    /// Single `$`.
    DollarMark = 11,
    /// Double `$$`.
    DoubleDollar = 12,
    /// `'`.
    PrimeMark = 13,
    /// Contiguous ASCII whitespace (` `, `\t`, `\r`, `\n`).
    Whitespace = 14,
    /// `%` comment up to and including `\n` (or end of slice).
    Comment = 15,
    /// Element-driven opaque payload.
    OpaqueRaw = 16,
    /// Ordinary Unicode scalar (`x`, `1`, `+`, `α`, `中`).
    CharTok = 17,
}

impl LexAtomKind {
    #[inline]
    pub(crate) const fn is_trivia(self) -> bool {
        matches!(self, Self::Whitespace | Self::Comment)
    }
}

/// Compact 8-byte slice-relative lexical atom (`rel_start` is relative to the scanned range start).
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct LexAtom {
    pub(crate) kind: LexAtomKind,
    pub(crate) rel_start: u32,
    pub(crate) len: u32,
}

impl LexAtom {
    #[inline]
    pub(crate) const fn span(self) -> RelSpan {
        RelSpan::new(self.rel_start, self.len)
    }
}

/// Parameterized opaque raw-scan rule requested explicitly by an `Element` callback
/// (`host.scan_opaque_until(rule, role)`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum OpaqueScanRule {
    /// Delimiter-matched single-line opaque payload (`[*]<delim>...<delim>`).
    VerbDelimiter { allow_star: bool },
    /// Raw text up to the next unescaped byte `terminator`.
    UntilUnescapedByte(u8),
    /// Optional leading whitespace/`%`-comments followed by a brace-balanced `{...}` raw argument.
    BracedRawArg,
}

/// Syntax-agnostic opaque-scan termination failure converted to a diagnostic by grammar hooks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum OpaqueScanFailure {
    MissingDelimiter { at_rel: u32 },
    WhitespaceDelimiter { span: RelSpan },
    UnterminatedLine { delim: char, span: RelSpan },
    UnterminatedByte { target: u8, span: RelSpan },
}

/// Stateless lossless `AtomScanner`.
#[derive(Copy, Clone, Debug, Default)]
pub(in crate::parse::core) struct AtomScanner;

impl AtomScanner {
    ///Losslessly scans forward from `abs_start` past arbitrary whitespace/comment trivia and
    /// returns the first non-trivia `(atom_abs_start, LexAtom)` without allocating a full slice Vec.
    pub(in crate::parse::core) fn first_non_trivia_atom(
        rope: &TextRope,
        abs_start: u32,
        mode: LexMode,
    ) -> Option<(u32, LexAtom)> {
        #[inline]
        fn snap_utf8_end(rope: &TextRope, mut idx: u32, total: u32) -> u32 {
            while idx < total
                && matches!(rope.byte_at(idx), Some(b) if (b & 0b1100_0000) == 0b1000_0000)
            {
                idx += 1;
            }
            idx
        }

        let total = rope.byte_len();
        let mut cur = abs_start;
        while cur < total {
            let chunk_end = snap_utf8_end(rope, cur.saturating_add(256).min(total), total);
            let cow = rope.slice_to_cow(cur..chunk_end);
            let bytes = cow.as_bytes();
            if bytes[0] == b'%' {
                // Skip full comment line (\n, \r\n, or standalone \r) across arbitrary rope length:
                let mut saw_cr_at_end = false;
                if let Some(nl) = bytes.iter().position(|&b| b == b'\n' || b == b'\r') {
                    if bytes[nl] == b'\r' {
                        if nl + 1 < bytes.len() {
                            cur += (nl as u32) + if bytes[nl + 1] == b'\n' { 2 } else { 1 };
                            continue;
                        }
                        saw_cr_at_end = true;
                        cur += (nl as u32) + 1;
                    } else {
                        cur += (nl as u32) + 1;
                        continue;
                    }
                } else {
                    cur = chunk_end;
                }
                if saw_cr_at_end {
                    if rope.byte_at(cur) == Some(b'\n') {
                        cur += 1;
                    }
                    continue;
                }
                while cur < total {
                    let sub_end = snap_utf8_end(rope, cur.saturating_add(256).min(total), total);
                    let sub = rope.slice_to_cow(cur..sub_end);
                    let sb = sub.as_bytes();
                    if let Some(nl) = sb.iter().position(|&b| b == b'\n' || b == b'\r') {
                        cur += (nl as u32) + 1;
                        if sb[nl] == b'\r' && rope.byte_at(cur) == Some(b'\n') {
                            cur += 1;
                        }
                        break;
                    }
                    cur = sub_end;
                }
                continue;
            }
            if matches!(bytes[0], b' ' | b'\t' | b'\r' | b'\n') {
                let ws = bytes
                    .iter()
                    .take_while(|&&b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
                    .count();
                cur += ws as u32;
                continue;
            }
            // Non-trivia start at `cur`: ensure a control word isn't truncated at `chunk_end`!
            let is_word_cont =
                |b: u8| b.is_ascii_alphabetic() || (mode == LexMode::InternalAtLetter && b == b'@');
            let mut scan_end = chunk_end;
            while scan_end < total {
                if rope.byte_at(scan_end - 1).is_some_and(is_word_cont)
                    && rope.byte_at(scan_end).is_some_and(is_word_cont)
                {
                    scan_end = snap_utf8_end(rope, scan_end.saturating_add(64).min(total), total);
                } else {
                    break;
                }
            }
            let atoms = Self::scan_rope_slice(rope, cur..scan_end, mode);
            let first = atoms.into_iter().find(|a| !a.kind.is_trivia())?;
            return Some((cur + first.rel_start, first));
        }
        None
    }

    /// Losslessly tokenizes `rope[range]` under `mode` with zero command-specific branches.
    pub(in crate::parse::core) fn scan_rope_slice(
        rope: &TextRope,
        range: Range<u32>,
        mode: LexMode,
    ) -> Vec<LexAtom> {
        let cow = rope.slice_to_cow(range);
        Self::scan_str(&cow, mode)
    }

    /// Scans a single [`LexAtom`] starting at byte offset `start_rel` in `src` under `mode`
    /// in $O(\text{token\_len})$ time (`Claude #4921446839`).
    pub(in crate::parse::core) fn scan_next_in_str(
        src: &str,
        start_rel: u32,
        mode: LexMode,
    ) -> Option<LexAtom> {
        let bytes = src.as_bytes();
        let n = bytes.len();
        let start = start_rel as usize;
        if start >= n {
            return None;
        }
        let mut i = start;
        let kind = match bytes[i] {
            b'%' => {
                i += 1;
                while i < n && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
                if i < n {
                    if bytes[i] == b'\r' {
                        i += 1;
                        if i < n && bytes[i] == b'\n' {
                            i += 1;
                        }
                    } else if bytes[i] == b'\n' {
                        i += 1;
                    }
                }
                LexAtomKind::Comment
            }
            b' ' | b'\t' | b'\r' | b'\n' => {
                i += 1;
                while i < n && matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
                    i += 1;
                }
                LexAtomKind::Whitespace
            }
            b'\\' => {
                i += 1;
                if i >= n {
                    LexAtomKind::ControlWord
                } else if bytes[i].is_ascii_alphabetic()
                    || (mode == LexMode::InternalAtLetter && bytes[i] == b'@')
                {
                    i += 1;
                    while i < n
                        && (bytes[i].is_ascii_alphabetic()
                            || (mode == LexMode::InternalAtLetter && bytes[i] == b'@'))
                    {
                        i += 1;
                    }
                    LexAtomKind::ControlWord
                } else {
                    let ch_len = utf8_char_len(bytes[i]);
                    i = (i + ch_len).min(n);
                    LexAtomKind::ControlChar
                }
            }
            b'{' => {
                i += 1;
                LexAtomKind::OpenBrace
            }
            b'}' => {
                i += 1;
                LexAtomKind::CloseBrace
            }
            b'[' => {
                i += 1;
                LexAtomKind::OpenBracket
            }
            b']' => {
                i += 1;
                LexAtomKind::CloseBracket
            }
            b'^' if mode.recognizes_math_specials() => {
                i += 1;
                LexAtomKind::SuperMark
            }
            b'_' if mode.recognizes_math_specials() => {
                i += 1;
                LexAtomKind::SubMark
            }
            b'\'' if mode.recognizes_math_specials() => {
                i += 1;
                LexAtomKind::PrimeMark
            }
            b'&' => {
                i += 1;
                LexAtomKind::CellSep
            }
            b'#' => {
                i += 1;
                LexAtomKind::HashMark
            }
            b'~' => {
                i += 1;
                LexAtomKind::TildeSpace
            }
            b'$' => {
                if i + 1 < n && bytes[i + 1] == b'$' {
                    i += 2;
                    LexAtomKind::DoubleDollar
                } else {
                    i += 1;
                    LexAtomKind::DollarMark
                }
            }
            b => {
                let ch_len = utf8_char_len(b);
                i = (i + ch_len).min(n);
                LexAtomKind::CharTok
            }
        };
        Some(LexAtom {
            kind,
            rel_start: start_rel,
            len: (i - start) as u32,
        })
    }

    pub(in crate::parse::core) fn scan_str(src: &str, mode: LexMode) -> Vec<LexAtom> {
        let mut out = Vec::with_capacity(src.len() / 2 + 1);
        let mut pos = 0u32;
        while let Some(atom) = Self::scan_next_in_str(src, pos, mode) {
            pos = atom.rel_start.saturating_add(atom.len);
            out.push(atom);
        }
        out
    }

    /// Executes an element-requested opaque raw scan starting at `abs_cursor_byte` in `rope[..limit_end]`
    /// by streaming lazily over `TextRope` leaf chunks (`O(\log N + |\text{matched}|)`, zero tail copy,
    /// `Claude #4922732138`).
    /// Returns `(consumed_rel_span_from_scope_base, payload_rel_span, starred)` or a syntax-agnostic [`OpaqueScanFailure`].
    pub(in crate::parse::core) fn scan_opaque(
        rope: &TextRope,
        scope_base: u32,
        abs_cursor_byte: u32,
        limit_end: u32,
        rule: OpaqueScanRule,
    ) -> Result<(RelSpan, RelSpan, bool), OpaqueScanFailure> {
        let total = rope.byte_len();
        let start = abs_cursor_byte.min(total);
        let end = limit_end.min(total).max(start);
        let rel_base = abs_cursor_byte.saturating_sub(scope_base);
        Self::scan_opaque_from_chunks(
            rope.chunks_in_range(start..end),
            (end - start) as usize,
            rel_base,
            rule,
        )
    }

    /// Executes an opaque raw scan directly over an already-materialized contiguous `&str` tail
    /// starting at `rel_base` in $O(|\text{matched}|)$ with zero allocation (`Claude #4922732138`).
    #[inline]
    pub(in crate::parse::core) fn scan_opaque_str(
        tail: &str,
        rel_base: u32,
        rule: OpaqueScanRule,
    ) -> Result<(RelSpan, RelSpan, bool), OpaqueScanFailure> {
        Self::scan_opaque_from_chunks(std::iter::once(tail), tail.len(), rel_base, rule)
    }

    fn scan_opaque_from_chunks<'a, I>(
        chunks: I,
        total_len: usize,
        rel_base: u32,
        rule: OpaqueScanRule,
    ) -> Result<(RelSpan, RelSpan, bool), OpaqueScanFailure>
    where
        I: Iterator<Item = &'a str>,
    {
        match rule {
            OpaqueScanRule::VerbDelimiter { allow_star } => {
                let mut byte_off = 0usize;
                let mut chars = chunks
                    .flat_map(str::chars)
                    .map(|ch| {
                        let cur = byte_off;
                        byte_off += ch.len_utf8();
                        (cur, ch)
                    })
                    .peekable();

                let mut starred = false;
                let (delim, body_start) =
                    if allow_star && chars.peek().is_some_and(|&(_, ch)| ch == '*') {
                        chars.next();
                        if let Some(&(_, second_ch)) = chars.peek()
                            && !matches!(second_ch, ' ' | '\t' | '\r' | '\n')
                        {
                            let (_, d) = chars.next().unwrap();
                            starred = true;
                            (d, 1 + d.len_utf8())
                        } else {
                            ('*', 1)
                        }
                    } else {
                        while chars
                            .peek()
                            .is_some_and(|&(_, ch)| matches!(ch, ' ' | '\t' | '\r' | '\n'))
                        {
                            chars.next();
                        }
                        let Some((idx, d)) = chars.next() else {
                            return Err(OpaqueScanFailure::MissingDelimiter {
                                at_rel: rel_base + (total_len as u32),
                            });
                        };
                        (d, idx + d.len_utf8())
                    };

                let dlen = delim.len_utf8();
                for (off, ch) in chars {
                    if ch == delim {
                        let total = (off + dlen) as u32;
                        let body_span =
                            RelSpan::new(rel_base + (body_start as u32), (off - body_start) as u32);
                        return Ok((RelSpan::new(rel_base, total), body_span, starred));
                    }
                    if ch == '\n' || ch == '\r' {
                        return Err(OpaqueScanFailure::UnterminatedLine {
                            delim,
                            span: RelSpan::new(rel_base, off as u32),
                        });
                    }
                }
                Err(OpaqueScanFailure::UnterminatedLine {
                    delim,
                    span: RelSpan::new(rel_base, total_len as u32),
                })
            }
            OpaqueScanRule::UntilUnescapedByte(target) => {
                let mut i = 0usize;
                let mut skip_next = false;
                for chunk in chunks {
                    for &b in chunk.as_bytes() {
                        if skip_next {
                            skip_next = false;
                            i += 1;
                            continue;
                        }
                        if b == b'\\' {
                            skip_next = true;
                            i += 1;
                            continue;
                        }
                        if b == target {
                            let body = RelSpan::new(rel_base, i as u32);
                            let total = RelSpan::new(rel_base, (i + 1) as u32);
                            return Ok((total, body, false));
                        }
                        i += 1;
                    }
                }
                Err(OpaqueScanFailure::UnterminatedByte {
                    target,
                    span: RelSpan::new(rel_base, total_len as u32),
                })
            }
            OpaqueScanRule::BracedRawArg => {
                let mut byte_off = 0usize;
                let mut chars = chunks
                    .flat_map(str::chars)
                    .map(|ch| {
                        let cur = byte_off;
                        byte_off += ch.len_utf8();
                        (cur, ch)
                    })
                    .peekable();

                let mut open_idx = None;
                while let Some(&(off, ch)) = chars.peek() {
                    if ch.is_ascii_whitespace() {
                        chars.next();
                    } else if ch == '%' {
                        chars.next();
                        while let Some((_, c)) = chars.next() {
                            if c == '\r' {
                                if chars.peek().is_some_and(|&(_, nc)| nc == '\n') {
                                    chars.next();
                                }
                                break;
                            }
                            if c == '\n' {
                                break;
                            }
                        }
                    } else {
                        if ch == '{' {
                            open_idx = Some(off);
                            chars.next();
                        }
                        break;
                    }
                }
                let Some(open_off) = open_idx else {
                    let at_off = chars.peek().map_or(total_len, |&(off, _)| off);
                    return Err(OpaqueScanFailure::MissingDelimiter {
                        at_rel: rel_base + (at_off as u32),
                    });
                };

                let mut depth = 1u32;
                while let Some((off, ch)) = chars.next() {
                    if ch == '\\' {
                        if chars.next().is_none() {
                            break;
                        }
                        continue;
                    }
                    if ch == '{' {
                        depth += 1;
                    } else if ch == '}' {
                        depth -= 1;
                        if depth == 0 {
                            let body = RelSpan::new(
                                rel_base + (open_off as u32) + 1,
                                (off - open_off - 1) as u32,
                            );
                            let total = RelSpan::new(rel_base, (off + 1) as u32);
                            return Ok((total, body, false));
                        }
                    }
                }
                Err(OpaqueScanFailure::UnterminatedByte {
                    target: b'}',
                    span: RelSpan::new(rel_base + (open_off as u32), (total_len - open_off) as u32),
                })
            }
        }
    }
}

#[inline]
const fn utf8_char_len(first_byte: u8) -> usize {
    if first_byte < 0x80 {
        1
    } else if (first_byte & 0xE0) == 0xC0 {
        2
    } else if (first_byte & 0xF0) == 0xE0 {
        3
    } else {
        4
    }
}
