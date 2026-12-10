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
use crate::parse::notice::{ErrorId, Notice, NoticeLevel, NoticeSource, RelSpan, TextSpan};

/// Syntax-agnostic lexical atom classification.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum LexAtomKind {
    /// Alphabetic control word (`\frac`, `\alpha`) or solitary trailing `\`.
    ControlWord = 0,
    /// Single-character non-alphabetic control symbol (`\{`, `\}`, `\\`, `\,`, `\ `, `\$`).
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
    /// Element-driven opaque payload (`\verb|...|`, raw verbatim body).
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
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum OpaqueScanRule {
    /// TeX / LaTeX `\verb[*]<delim>...<delim>`: optional `*`, then non-space delimiter char
    /// (excluding `\n` / `\r`) scanned up to the matching delimiter on the same line.
    VerbDelimiter { allow_star: bool },
    /// Raw text up to the next unescaped byte `terminator` (e.g., `$` for `$...\fCenter...$`).
    UntilUnescapedByte(u8),
}

/// Stateless lossless `AtomScanner`.
#[derive(Copy, Clone, Debug, Default)]
pub(in crate::parse::core) struct AtomScanner;

impl AtomScanner {
    /// Losslessly tokenizes `rope[range]` under `mode` with zero command-specific branches.
    pub(in crate::parse::core) fn scan_rope_slice(
        rope: &TextRope,
        range: Range<u32>,
        mode: LexMode,
    ) -> Vec<LexAtom> {
        let cow = rope.slice_to_cow(range);
        Self::scan_str(&cow, mode)
    }

    pub(in crate::parse::core) fn scan_str(src: &str, mode: LexMode) -> Vec<LexAtom> {
        let bytes = src.as_bytes();
        let n = bytes.len();
        let mut out = Vec::with_capacity(n / 2 + 1);
        let mut i = 0usize;

        while i < n {
            let start = i;
            let b = bytes[i];

            match b {
                b'%' => {
                    i += 1;
                    while i < n && bytes[i] != b'\n' {
                        i += 1;
                    }
                    if i < n && bytes[i] == b'\n' {
                        i += 1;
                    }
                    out.push(LexAtom {
                        kind: LexAtomKind::Comment,
                        rel_start: start as u32,
                        len: (i - start) as u32,
                    });
                }
                b' ' | b'\t' | b'\r' | b'\n' => {
                    i += 1;
                    while i < n && matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
                        i += 1;
                    }
                    out.push(LexAtom {
                        kind: LexAtomKind::Whitespace,
                        rel_start: start as u32,
                        len: (i - start) as u32,
                    });
                }
                b'\\' => {
                    i += 1;
                    if i >= n {
                        out.push(LexAtom {
                            kind: LexAtomKind::ControlWord,
                            rel_start: start as u32,
                            len: 1,
                        });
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
                        out.push(LexAtom {
                            kind: LexAtomKind::ControlWord,
                            rel_start: start as u32,
                            len: (i - start) as u32,
                        });
                    } else {
                        let ch_len = utf8_char_len(bytes[i]);
                        i = (i + ch_len).min(n);
                        out.push(LexAtom {
                            kind: LexAtomKind::ControlChar,
                            rel_start: start as u32,
                            len: (i - start) as u32,
                        });
                    }
                }
                b'{' => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::OpenBrace,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b'}' => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::CloseBrace,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b'[' => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::OpenBracket,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b']' => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::CloseBracket,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b'^' if mode.recognizes_math_specials() => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::SuperMark,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b'_' if mode.recognizes_math_specials() => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::SubMark,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b'\'' if mode.recognizes_math_specials() => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::PrimeMark,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b'&' => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::CellSep,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b'#' => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::HashMark,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b'~' => {
                    i += 1;
                    out.push(LexAtom {
                        kind: LexAtomKind::TildeSpace,
                        rel_start: start as u32,
                        len: 1,
                    });
                }
                b'$' => {
                    if i + 1 < n && bytes[i + 1] == b'$' {
                        i += 2;
                        out.push(LexAtom {
                            kind: LexAtomKind::DoubleDollar,
                            rel_start: start as u32,
                            len: 2,
                        });
                    } else {
                        i += 1;
                        out.push(LexAtom {
                            kind: LexAtomKind::DollarMark,
                            rel_start: start as u32,
                            len: 1,
                        });
                    }
                }
                _ => {
                    let ch_len = utf8_char_len(b);
                    i = (i + ch_len).min(n);
                    out.push(LexAtom {
                        kind: LexAtomKind::CharTok,
                        rel_start: start as u32,
                        len: (i - start) as u32,
                    });
                }
            }
        }

        out
    }

    /// Executes an element-requested opaque raw scan starting at `abs_cursor_byte` in `rope[limit_end]`.
    /// Returns `(consumed_rel_span_from_scope_base, payload_rel_span)` or a strict [`Notice`] on
    /// missing/unterminated delimiter.
    pub(in crate::parse::core) fn scan_opaque(
        rope: &TextRope,
        scope_base: u32,
        abs_cursor_byte: u32,
        limit_end: u32,
        rule: OpaqueScanRule,
    ) -> Result<(RelSpan, RelSpan), Notice> {
        let tail = rope.slice_to_cow(abs_cursor_byte..limit_end);
        let rel_base = abs_cursor_byte.saturating_sub(scope_base);

        match rule {
            OpaqueScanRule::VerbDelimiter { allow_star } => {
                let mut idx = 0usize;
                if allow_star && tail.as_bytes().first() == Some(&b'*') {
                    idx += 1;
                }
                let rest = &tail[idx..];
                let Some(delim) = rest.chars().next() else {
                    return Err(Notice {
                        code: ErrorId::MISSING_ARG_FOR.0,
                        level: NoticeLevel::Error,
                        reason: "Missing delimiter for verbatim argument".to_owned(),
                        span: TextSpan::new(abs_cursor_byte, 0),
                        source: NoticeSource::Strict {
                            seq: 0,
                            strict_offset: abs_cursor_byte,
                        },
                        related: None,
                        fixes: None,
                    });
                };
                if delim == ' ' || delim == '\n' || delim == '\r' || delim == '\t' {
                    return Err(Notice {
                        code: ErrorId::MISSING_ARG_FOR.0,
                        level: NoticeLevel::Error,
                        reason: "Invalid whitespace delimiter for verbatim argument".to_owned(),
                        span: TextSpan::new(abs_cursor_byte, idx as u32 + delim.len_utf8() as u32),
                        source: NoticeSource::Strict {
                            seq: 0,
                            strict_offset: abs_cursor_byte,
                        },
                        related: None,
                        fixes: None,
                    });
                }
                let dlen = delim.len_utf8();
                let body_start = idx + dlen;
                let after_open = &tail[body_start..];
                for (off, ch) in after_open.char_indices() {
                    if ch == delim {
                        let total = (body_start + off + dlen) as u32;
                        let body_span = RelSpan::new(rel_base + body_start as u32, off as u32);
                        return Ok((RelSpan::new(rel_base, total), body_span));
                    }
                    if ch == '\n' || ch == '\r' {
                        break;
                    }
                }
                let consumed = tail.find(['\n', '\r']).unwrap_or(tail.len()) as u32;
                Err(Notice {
                    code: ErrorId::MISSING_ARG_FOR.0,
                    level: NoticeLevel::Error,
                    reason: format!("Couldn't find closing '{delim}' for verbatim argument"),
                    span: TextSpan::new(abs_cursor_byte, consumed),
                    source: NoticeSource::Strict {
                        seq: 0,
                        strict_offset: abs_cursor_byte.saturating_add(consumed),
                    },
                    related: None,
                    fixes: None,
                })
            }
            OpaqueScanRule::UntilUnescapedByte(target) => {
                let bytes = tail.as_bytes();
                let mut i = 0usize;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i = (i + 2).min(bytes.len());
                        continue;
                    }
                    if bytes[i] == target {
                        let body = RelSpan::new(rel_base, i as u32);
                        let total = RelSpan::new(rel_base, (i + 1) as u32);
                        return Ok((total, body));
                    }
                    i += 1;
                }
                Err(Notice {
                    code: ErrorId::EXTRA_OPEN_MISSING_CLOSE.0,
                    level: NoticeLevel::Error,
                    reason: format!("Missing closing '{}'", char::from(target)),
                    span: TextSpan::new(abs_cursor_byte, bytes.len() as u32),
                    source: NoticeSource::Strict {
                        seq: 0,
                        strict_offset: limit_end,
                    },
                    related: None,
                    fixes: None,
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
