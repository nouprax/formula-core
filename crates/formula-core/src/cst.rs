//! Position-independent lossless Concrete Syntax Tree (CST) and non-commutative
//! typed-Dyck incremental scope reparser (**INV-1** & **INV-2**).
//!
//! Architectural guarantees:
//! - **INV-1**: [`CstNode`] stores *only* `kind`, `text_len`, `hash128`, and
//!   `Arc`-shared `children`. Neither [`CstNode`] nor [`CstToken`] stores
//!   absolute byte offsets, line/column coordinates, or parent pointers.
//! - **INV-2**: Edits expand outward only to the innermost enclosing balanced
//!   lexical scope (`{...}`, `\begingroup...\endgroup`, `\begin{...}...\end{...}`
//!   cell/environment, or `Root`) verified via an associative non-commutative
//!   typed Dyck monoid ([`ScopeBalance`]). Unmodified sibling and exterior
//!   `CstNode`s are preserved via `Arc::clone` (`Arc::ptr_eq`).

use std::ops::Range;
use std::sync::Arc;

/// Incremental UTF-8 text edit (`delete` byte span in previous source, replaced by `insert`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit<'a> {
    pub delete: Range<usize>,
    pub insert: &'a str,
}

/// CST instrumentation counters produced by [`parse_cst`] and [`reparse_cst`].
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct CstStepCounts {
    pub cst_rebuilt: u32,
    pub cst_reused: u32,
}

/// Lexical token classification in the lossless TeX CST.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// Alphabetic control sequence (`\frac`, `\alpha`, `\begin`, `\end`) or trailing solitary `\`.
    ControlWord = 0,
    /// Single-character escaped symbol (`\{`, `\}`, `\\`, `\,`, `\;`, `\!`, `\ `).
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
    /// `$` or `$$`.
    DollarMark = 11,
    /// `'`.
    PrimeMark = 12,
    /// Contiguous ASCII whitespace (` `, `\t`, `\r`, `\n`).
    Whitespace = 13,
    /// `%` comment up to and including `\n` (or EOF).
    Comment = 14,
    /// `\verb|...|` or `\verb*|...|` literal span.
    VerbSpan = 15,
    /// Single ordinary Unicode character (`x`, `1`, `+`, `-`, `α`, `中`).
    CharTok = 16,
}

impl TokenKind {
    /// Converts a raw `u8` discriminant back to [`TokenKind`].
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::ControlWord,
            1 => Self::ControlChar,
            2 => Self::OpenBrace,
            3 => Self::CloseBrace,
            4 => Self::OpenBracket,
            5 => Self::CloseBracket,
            6 => Self::SuperMark,
            7 => Self::SubMark,
            8 => Self::CellSep,
            9 => Self::HashMark,
            10 => Self::TildeSpace,
            11 => Self::DollarMark,
            12 => Self::PrimeMark,
            13 => Self::Whitespace,
            14 => Self::Comment,
            15 => Self::VerbSpan,
            16 => Self::CharTok,
            _ => return None,
        })
    }
}

/// Composite syntax node classification in the lossless TeX CST.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// Top-level formula root.
    Root = 0,
    /// Balanced `{ ... }` lexical group.
    BraceScope = 1,
    /// Balanced `\begingroup ... \endgroup` lexical group.
    CmdScope = 2,
    /// Balanced `\begin{name} ... \end{name}` environment.
    EnvScope = 3,
    /// Row inside an [`NodeKind::EnvScope`] delimited by `\\` or `\cr`.
    EnvRow = 4,
    /// Cell inside an [`NodeKind::EnvRow`] delimited by `&`.
    EnvCell = 5,
    /// Unclosed, stray, or crossed delimiter scope (`{ \begin{matrix} } \end{matrix}`).
    MalformedScope = 6,
}

impl NodeKind {
    /// Converts a raw `u8` discriminant back to [`NodeKind`].
    pub const fn from_u8(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::Root,
            1 => Self::BraceScope,
            2 => Self::CmdScope,
            3 => Self::EnvScope,
            4 => Self::EnvRow,
            5 => Self::EnvCell,
            6 => Self::MalformedScope,
            _ => return None,
        })
    }
}

/// Inline-optimized immutable UTF-8 slice (up to 22 bytes inline, zero heap alloc for 99.9% of TeX tokens).
#[derive(Clone)]
enum CompactText {
    Inline { len: u8, buf: [u8; 22] },
    Heap(Arc<str>),
}

impl CompactText {
    #[inline]
    fn from_str_slice(s: &str) -> Self {
        let bytes = s.as_bytes();
        if bytes.len() <= 22 {
            let mut buf = [0u8; 22];
            buf[..bytes.len()].copy_from_slice(bytes);
            Self::Inline {
                len: bytes.len() as u8,
                buf,
            }
        } else {
            Self::Heap(Arc::from(s))
        }
    }

    #[inline]
    fn as_str(&self) -> &str {
        match self {
            Self::Inline { len, buf } => {
                // Invariant: `buf[..*len]` was copied from a valid `&str`.
                std::str::from_utf8(&buf[..usize::from(*len)]).unwrap_or("")
            }
            Self::Heap(arc) => arc,
        }
    }
}

impl std::fmt::Debug for CompactText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl PartialEq for CompactText {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for CompactText {}

/// Position-independent lossless CST leaf token (**INV-1**).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CstToken {
    kind: TokenKind,
    text: CompactText,
}

impl CstToken {
    /// Constructs a new position-independent [`CstToken`].
    #[inline]
    pub fn new(kind: TokenKind, text: &str) -> Self {
        Self {
            kind,
            text: CompactText::from_str_slice(text),
        }
    }

    #[inline]
    pub fn kind(&self) -> TokenKind {
        self.kind
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        self.text.as_str()
    }

    #[inline]
    pub fn text_len(&self) -> u32 {
        self.as_str().len() as u32
    }

    /// Deterministic 128-bit structural hash of `(kind, text)`.
    #[inline]
    pub fn hash128(&self) -> u128 {
        let mut h = Hasher128::new(0x544F_4B45_4E5F_5632);
        h.write_u8(self.kind as u8);
        h.write_bytes(self.as_str().as_bytes());
        h.finish()
    }
}

/// Child element of a [`CstNode`]: either a shared subtree or a leaf token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CstElement {
    Node(Arc<CstNode>),
    Token(CstToken),
}

impl CstElement {
    #[inline]
    pub fn text_len(&self) -> u32 {
        match self {
            Self::Node(n) => n.text_len,
            Self::Token(t) => t.text_len(),
        }
    }

    #[inline]
    pub fn hash128(&self) -> u128 {
        match self {
            Self::Node(n) => n.hash128,
            Self::Token(t) => t.hash128(),
        }
    }

    #[inline]
    pub fn as_node(&self) -> Option<&Arc<CstNode>> {
        match self {
            Self::Node(n) => Some(n),
            Self::Token(_) => None,
        }
    }

    #[inline]
    pub fn as_token(&self) -> Option<&CstToken> {
        match self {
            Self::Token(t) => Some(t),
            Self::Node(_) => None,
        }
    }
}

/// Position-independent immutable Concrete Syntax Tree node (**INV-1**).
///
/// Contains *only* `kind`, `text_len`, `hash128`, and `Arc`-shared `children` —
/// zero absolute offsets, line/column numbers, or parent pointers.
#[derive(Clone, Debug, Eq)]
pub struct CstNode {
    pub kind: NodeKind,
    pub text_len: u32,
    pub hash128: u128,
    pub children: Arc<[CstElement]>,
}

impl PartialEq for CstNode {
    fn eq(&self, other: &Self) -> bool {
        if self.hash128 != other.hash128
            || self.kind != other.kind
            || self.text_len != other.text_len
            || self.children.len() != other.children.len()
        {
            return false;
        }
        if Arc::ptr_eq(&self.children, &other.children) {
            return true;
        }
        let mut stack: Vec<(&[CstElement], &[CstElement])> =
            vec![(&self.children, &other.children)];
        while let Some((a_slice, b_slice)) = stack.pop() {
            for (a, b) in a_slice.iter().zip(b_slice.iter()) {
                match (a, b) {
                    (CstElement::Token(ta), CstElement::Token(tb)) => {
                        if ta != tb {
                            return false;
                        }
                    }
                    (CstElement::Node(na), CstElement::Node(nb)) => {
                        if Arc::ptr_eq(na, nb) {
                            continue;
                        }
                        if na.hash128 != nb.hash128
                            || na.kind != nb.kind
                            || na.text_len != nb.text_len
                            || na.children.len() != nb.children.len()
                        {
                            return false;
                        }
                        if !Arc::ptr_eq(&na.children, &nb.children) && !na.children.is_empty() {
                            stack.push((&na.children, &nb.children));
                        }
                    }
                    _ => return false,
                }
            }
        }
        true
    }
}

impl CstNode {
    /// Constructs a [`CstNode`] and computes its `text_len` and 128-bit `hash128` bottom-up.
    pub fn new(kind: NodeKind, children: Arc<[CstElement]>) -> Self {
        let mut text_len = 0u32;
        let mut h = Hasher128::new(0x4E4F_4445_5F56_3200 | u64::from(kind as u8));
        h.write_u64(children.len() as u64);
        for child in children.iter() {
            text_len = text_len.saturating_add(child.text_len());
            h.write_u128(child.hash128());
        }
        Self {
            kind,
            text_len,
            hash128: h.finish(),
            children,
        }
    }

    /// Reconstructs the exact source string represented by this subtree (100% lossless).
    pub fn reconstruct_text(&self) -> String {
        let mut out = String::with_capacity(self.text_len as usize);
        self.write_text(&mut out);
        out
    }

    /// Appends this subtree's exact source text to `out` using an iterative heap stack.
    pub fn write_text(&self, out: &mut String) {
        let mut stack: Vec<&[CstElement]> = Vec::with_capacity(16);
        stack.push(&self.children);
        while let Some(slice) = stack.pop() {
            if let Some((first, rest)) = slice.split_first() {
                if !rest.is_empty() {
                    stack.push(rest);
                }
                match first {
                    CstElement::Token(tok) => out.push_str(tok.as_str()),
                    CstElement::Node(node) => {
                        if !node.children.is_empty() {
                            stack.push(&node.children);
                        }
                    }
                }
            }
        }
    }

    /// If `self.kind == NodeKind::EnvScope`, returns the parsed environment name (e.g. `"pmatrix"`).
    pub fn env_name(&self) -> Option<String> {
        if self.kind != NodeKind::EnvScope {
            return None;
        }
        extract_env_name_from_elements(&self.children).map(|(name, _)| name)
    }
}

impl Drop for CstNode {
    /// Iterative drop so deeply nested `Arc<CstNode>` trees (2,000+ levels)
    /// never overflow small thread stacks, without allocating for flat/shallow scopes.
    fn drop(&mut self) {
        let Some(root_slice) = Arc::get_mut(&mut self.children) else {
            return;
        };
        let mut stack: Vec<Arc<CstNode>> = Vec::new();
        let placeholder = CstElement::Token(CstToken::new(TokenKind::Whitespace, ""));
        for elem in root_slice.iter_mut() {
            let has_nested = match elem {
                CstElement::Node(sub) => {
                    Arc::strong_count(sub) == 1
                        && sub
                            .children
                            .iter()
                            .any(|g| matches!(g, CstElement::Node(_)))
                }
                CstElement::Token(_) => false,
            };
            if has_nested
                && let CstElement::Node(sub_arc) = std::mem::replace(elem, placeholder.clone())
            {
                stack.push(sub_arc);
            }
        }
        while let Some(sub_arc) = stack.pop() {
            if let Ok(mut sub_node) = Arc::try_unwrap(sub_arc)
                && let Some(inner_slice) = Arc::get_mut(&mut sub_node.children)
            {
                for elem in inner_slice.iter_mut() {
                    let has_nested = match elem {
                        CstElement::Node(sub) => {
                            Arc::strong_count(sub) == 1
                                && sub
                                    .children
                                    .iter()
                                    .any(|g| matches!(g, CstElement::Node(_)))
                        }
                        CstElement::Token(_) => false,
                    };
                    if has_nested
                        && let CstElement::Node(next_arc) =
                            std::mem::replace(elem, placeholder.clone())
                    {
                        stack.push(next_arc);
                    }
                }
            }
        }
    }
}

// ============================================================================
// Collision-Resistant 128-Bit Structural Hasher (`Hasher128`)
// ============================================================================

/// Platform-independent 128-bit multiplicative avalanche hasher (wyhash-inspired).
#[derive(Copy, Clone, Debug)]
pub(crate) struct Hasher128 {
    s0: u64,
    s1: u64,
    len: u64,
}

impl Hasher128 {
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
    #[allow(dead_code)]
    pub(crate) fn write_u32(&mut self, v: u32) {
        self.write_u64(u64::from(v) | (1u64 << 33));
    }

    #[inline]
    #[allow(dead_code)]
    pub(crate) fn write_i32(&mut self, v: i32) {
        self.write_u32(v as u32);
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
        let (g0, g1) = Self::wymix(f0 ^ Self::P0, f1 ^ Self::P2);
        u128::from(g0) | (u128::from(g1) << 64)
    }
}

// ============================================================================
// Associative Non-Commutative Typed Dyck Monoid (`ScopeBalance`, INV-2)
// ============================================================================

/// Typed lexical scope delimiter marker for [`ScopeBalance`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ScopeMark {
    /// `{` .. `}`
    Brace,
    /// `\begingroup` .. `\endgroup`
    Cmd,
    /// `\begin{name}` .. `\end{name}`
    Env(String),
    /// Unclosed `\begin` without a valid `{name}` header
    MalformedOpen,
}

impl ScopeMark {
    #[inline]
    pub fn env(name: &str) -> Self {
        Self::Env(name.to_owned())
    }
}

/// Associative non-commutative syntactic monoid over typed lexical delimiters (**INV-2**).
///
/// Normal form of a string over typed parentheses $\{(+_t, -_t) \mid t \in \Sigma\}$:
/// - `Crossed` ($\bot$): absorbing element for mismatched pairs such as `{ \begin{matrix} } \end{matrix}`.
/// - `Reduced { closes, opens }`: reduced word $-_{c_1} \cdots -_{c_m} +_{o_1} \cdots +_{o_n}$.
///
/// Neutral (balanced) iff `closes` and `opens` are both empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScopeBalance {
    Crossed,
    Reduced {
        closes: Vec<ScopeMark>,
        opens: Vec<ScopeMark>,
    },
}

impl ScopeBalance {
    /// Monoid identity element $e$.
    pub fn neutral() -> Self {
        Self::Reduced {
            closes: Vec::new(),
            opens: Vec::new(),
        }
    }

    /// Single opening delimiter $+_t$.
    pub fn open(mark: ScopeMark) -> Self {
        Self::Reduced {
            closes: Vec::new(),
            opens: vec![mark],
        }
    }

    /// Single closing delimiter $-_t$.
    pub fn close(mark: ScopeMark) -> Self {
        Self::Reduced {
            closes: vec![mark],
            opens: Vec::new(),
        }
    }

    /// Returns `true` iff `self` is the neutral identity element $e$ (completely balanced).
    #[inline]
    pub fn is_neutral(&self) -> bool {
        matches!(
            self,
            Self::Reduced { closes, opens } if closes.is_empty() && opens.is_empty()
        )
    }

    /// Associative monoid product `self · rhs`.
    pub fn combine(&self, rhs: &Self) -> Self {
        let (
            Self::Reduced {
                closes: l_closes,
                opens: l_opens,
            },
            Self::Reduced {
                closes: r_closes,
                opens: r_opens,
            },
        ) = (self, rhs)
        else {
            return Self::Crossed;
        };

        let mut closes = l_closes.clone();
        let mut opens = l_opens.clone();

        for close_mark in r_closes {
            if let Some(open_mark) = opens.pop() {
                if &open_mark != close_mark {
                    return Self::Crossed;
                }
            } else {
                closes.push(close_mark.clone());
            }
        }
        opens.extend(r_opens.iter().cloned());
        Self::Reduced { closes, opens }
    }
}

// ============================================================================
// Lossless Lexer
// ============================================================================

/// Losslessly tokenizes `src` into a contiguous sequence of [`CstToken`]s whose
/// concatenated `as_str()` equals `src` byte-for-byte.
pub fn lex_tokens(src: &str) -> Vec<CstToken> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut out = Vec::with_capacity((len / 2).max(4));
    let mut i = 0;

    while i < len {
        let b = bytes[i];
        match b {
            b'\\' => {
                if i + 1 >= len {
                    out.push(CstToken::new(TokenKind::ControlWord, "\\"));
                    i += 1;
                } else if bytes[i + 1].is_ascii_alphabetic() {
                    let mut end = i + 2;
                    while end < len && bytes[end].is_ascii_alphabetic() {
                        end += 1;
                    }
                    let word = &src[i..end];
                    if word == "\\verb" {
                        let mut v_end = end;
                        if v_end < len && !matches!(bytes[v_end], b' ' | b'\t' | b'\r' | b'\n') {
                            if bytes[v_end] == b'*'
                                && v_end + 1 < len
                                && !matches!(bytes[v_end + 1], b' ' | b'\t' | b'\r' | b'\n')
                            {
                                v_end += 1;
                            }
                            let delim_ch = src[v_end..].chars().next().unwrap_or('|');
                            v_end += delim_ch.len_utf8();
                            while v_end < len {
                                let ch = src[v_end..].chars().next().unwrap_or('\n');
                                if ch == '\n' || ch == '\r' {
                                    break;
                                }
                                v_end += ch.len_utf8();
                                if ch == delim_ch {
                                    break;
                                }
                            }
                            out.push(CstToken::new(TokenKind::VerbSpan, &src[i..v_end]));
                            i = v_end;
                            continue;
                        }
                    }
                    out.push(CstToken::new(TokenKind::ControlWord, word));
                    i = end;
                } else {
                    let ch_len = src[i + 1..].chars().next().map_or(1, char::len_utf8);
                    let end = i + 1 + ch_len;
                    out.push(CstToken::new(TokenKind::ControlChar, &src[i..end]));
                    i = end;
                }
            }
            b'%' => {
                let mut end = i + 1;
                while end < len && bytes[end] != b'\n' {
                    end += 1;
                }
                if end < len && bytes[end] == b'\n' {
                    end += 1;
                }
                out.push(CstToken::new(TokenKind::Comment, &src[i..end]));
                i = end;
            }
            b'{' => {
                out.push(CstToken::new(TokenKind::OpenBrace, "{"));
                i += 1;
            }
            b'}' => {
                out.push(CstToken::new(TokenKind::CloseBrace, "}"));
                i += 1;
            }
            b'[' => {
                out.push(CstToken::new(TokenKind::OpenBracket, "["));
                i += 1;
            }
            b']' => {
                out.push(CstToken::new(TokenKind::CloseBracket, "]"));
                i += 1;
            }
            b'^' => {
                out.push(CstToken::new(TokenKind::SuperMark, "^"));
                i += 1;
            }
            b'_' => {
                out.push(CstToken::new(TokenKind::SubMark, "_"));
                i += 1;
            }
            b'&' => {
                out.push(CstToken::new(TokenKind::CellSep, "&"));
                i += 1;
            }
            b'#' => {
                out.push(CstToken::new(TokenKind::HashMark, "#"));
                i += 1;
            }
            b'~' => {
                out.push(CstToken::new(TokenKind::TildeSpace, "~"));
                i += 1;
            }
            b'$' => {
                if i + 1 < len && bytes[i + 1] == b'$' {
                    out.push(CstToken::new(TokenKind::DollarMark, "$$"));
                    i += 2;
                } else {
                    out.push(CstToken::new(TokenKind::DollarMark, "$"));
                    i += 1;
                }
            }
            b'\'' => {
                out.push(CstToken::new(TokenKind::PrimeMark, "'"));
                i += 1;
            }
            0xE2 if i + 2 < len && bytes[i + 1] == 0x80 && bytes[i + 2] == 0x99 => {
                out.push(CstToken::new(TokenKind::PrimeMark, &src[i..i + 3]));
                i += 3;
            }
            b' ' | b'\t' | b'\r' | b'\n' => {
                let mut end = i + 1;
                while end < len && matches!(bytes[end], b' ' | b'\t' | b'\r' | b'\n') {
                    end += 1;
                }
                out.push(CstToken::new(TokenKind::Whitespace, &src[i..end]));
                i = end;
            }
            _ => {
                let ch_len = src[i..].chars().next().map_or(1, char::len_utf8);
                let end = i + ch_len;
                out.push(CstToken::new(TokenKind::CharTok, &src[i..end]));
                i = end;
            }
        }
    }

    out
}

/// Evaluates the typed-Dyck [`ScopeBalance`] of a token slice.
pub fn token_slice_balance(tokens: &[CstToken]) -> ScopeBalance {
    let mut acc = ScopeBalance::neutral();
    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        let step = match tok.kind() {
            TokenKind::OpenBrace => {
                i += 1;
                ScopeBalance::open(ScopeMark::Brace)
            }
            TokenKind::CloseBrace => {
                i += 1;
                ScopeBalance::close(ScopeMark::Brace)
            }
            TokenKind::ControlWord => match tok.as_str() {
                "\\begingroup" => {
                    i += 1;
                    ScopeBalance::open(ScopeMark::Cmd)
                }
                "\\endgroup" => {
                    i += 1;
                    ScopeBalance::close(ScopeMark::Cmd)
                }
                "\\begin" => {
                    if let Some((env_name, consumed)) = parse_env_tag_tokens(&tokens[i..]) {
                        i += consumed;
                        ScopeBalance::open(ScopeMark::env(&env_name))
                    } else {
                        i += 1;
                        ScopeBalance::open(ScopeMark::MalformedOpen)
                    }
                }
                "\\end" => {
                    if let Some((env_name, consumed)) = parse_env_tag_tokens(&tokens[i..]) {
                        i += consumed;
                        ScopeBalance::close(ScopeMark::env(&env_name))
                    } else {
                        return ScopeBalance::Crossed;
                    }
                }
                _ => {
                    i += 1;
                    continue;
                }
            },
            _ => {
                i += 1;
                continue;
            }
        };
        acc = acc.combine(&step);
        if matches!(acc, ScopeBalance::Crossed) {
            return ScopeBalance::Crossed;
        }
    }
    acc
}

/// Parses `\begin{name}` or `\end{name}` at `tokens[0]`, returning `(trimmed_name, token_count)`.
fn parse_env_tag_tokens(tokens: &[CstToken]) -> Option<(String, usize)> {
    let first = tokens.first()?;
    if first.kind() != TokenKind::ControlWord || !matches!(first.as_str(), "\\begin" | "\\end") {
        return None;
    }
    let mut j = 1;
    while j < tokens.len() && matches!(tokens[j].kind(), TokenKind::Whitespace | TokenKind::Comment)
    {
        j += 1;
    }
    if j >= tokens.len() || tokens[j].kind() != TokenKind::OpenBrace {
        return None;
    }
    j += 1;
    let mut name = String::new();
    while j < tokens.len() {
        match tokens[j].kind() {
            TokenKind::CloseBrace => {
                let trimmed = name.trim().to_owned();
                if trimmed.is_empty() {
                    return None;
                }
                return Some((trimmed, j + 1));
            }
            TokenKind::CharTok | TokenKind::Whitespace | TokenKind::PrimeMark => {
                name.push_str(tokens[j].as_str());
                j += 1;
            }
            _ => return None,
        }
    }
    None
}

fn extract_env_name_from_elements(elems: &[CstElement]) -> Option<(String, usize)> {
    let first = elems.first()?.as_token()?;
    if first.kind() != TokenKind::ControlWord || first.as_str() != "\\begin" {
        return None;
    }
    let mut j = 1;
    while j < elems.len() {
        let tok = elems[j].as_token()?;
        if matches!(tok.kind(), TokenKind::Whitespace | TokenKind::Comment) {
            j += 1;
        } else {
            break;
        }
    }
    if j >= elems.len() || elems[j].as_token().map(CstToken::kind) != Some(TokenKind::OpenBrace) {
        return None;
    }
    j += 1;
    let mut name = String::new();
    while j < elems.len() {
        let tok = elems[j].as_token()?;
        match tok.kind() {
            TokenKind::CloseBrace => return Some((name.trim().to_owned(), j + 1)),
            TokenKind::CharTok | TokenKind::Whitespace | TokenKind::PrimeMark => {
                name.push_str(tok.as_str());
                j += 1;
            }
            _ => return None,
        }
    }
    None
}

/// Environments that accept an optional `[...]` argument immediately after `\begin{env}`.
fn env_accepts_opt_bracket(env_name: &str) -> bool {
    matches!(
        env_name,
        "array"
            | "darray"
            | "aligned"
            | "alignedat"
            | "gathered"
            | "lgathered"
            | "rgathered"
            | "multlined"
            | "empheq"
            | "indentalign"
            | "matrix*"
            | "pmatrix*"
            | "bmatrix*"
            | "Bmatrix*"
            | "vmatrix*"
            | "Vmatrix*"
            | "smallmatrix*"
            | "psmallmatrix*"
            | "bsmallmatrix*"
            | "Bsmallmatrix*"
            | "vsmallmatrix*"
            | "Vsmallmatrix*"
    )
}

/// Environments that require a `{...}` header argument (preamble or column-pair count) after `\begin{env}`.
fn env_accepts_mand_brace(env_name: &str) -> bool {
    matches!(
        env_name,
        "array"
            | "darray"
            | "subarray"
            | "crampedsubarray"
            | "spreadlines"
            | "empheq"
            | "indentalign"
            | "alignat"
            | "alignat*"
            | "alignedat"
            | "xalignat"
            | "xalignat*"
            | "xxalignat"
            | "numcases"
            | "subnumcases"
    )
}

// ============================================================================
// Full & Sub-Slice Stack CST Parser
// ============================================================================

#[derive(Debug)]
enum OpenTagKind {
    Root,
    Brace { crossed: bool },
    Cmd { crossed: bool },
    Env { name: String, crossed: bool },
}

#[derive(Debug)]
struct OpenScope {
    tag: OpenTagKind,
    items: Vec<CstElement>,
}

/// Parses a full TeX source string into a lossless [`CstNode`] root.
pub fn parse_cst(src: &str) -> (Arc<CstNode>, CstStepCounts) {
    let tokens = lex_tokens(src);
    let mut counts = CstStepCounts::default();
    let children = parse_tokens_to_elements(&tokens, &mut counts);
    counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
    let root = Arc::new(CstNode::new(NodeKind::Root, children.into()));
    (root, counts)
}

/// Parses an already-tokenized slice directly into a [`CstNode`] root without re-lexing.
pub(crate) fn parse_cst_tokens(tokens: &[CstToken]) -> Arc<CstNode> {
    let mut counts = CstStepCounts::default();
    let children = parse_tokens_to_elements(tokens, &mut counts);
    Arc::new(CstNode::new(NodeKind::Root, children.into()))
}

fn parse_tokens_to_elements(tokens: &[CstToken], counts: &mut CstStepCounts) -> Vec<CstElement> {
    let mut stack: Vec<OpenScope> = Vec::with_capacity(16);
    stack.push(OpenScope {
        tag: OpenTagKind::Root,
        items: Vec::with_capacity(tokens.len().min(64)),
    });

    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.kind() {
            TokenKind::OpenBrace => {
                let mut items = Vec::with_capacity(8);
                items.push(CstElement::Token(tok.clone()));
                stack.push(OpenScope {
                    tag: OpenTagKind::Brace { crossed: false },
                    items,
                });
                i += 1;
            }
            TokenKind::CloseBrace => {
                close_matching_or_malformed(
                    &mut stack,
                    CstElement::Token(tok.clone()),
                    |tag| matches!(tag, OpenTagKind::Brace { .. }),
                    counts,
                );
                i += 1;
            }
            TokenKind::ControlWord => match tok.as_str() {
                "\\begingroup" => {
                    let mut items = Vec::with_capacity(8);
                    items.push(CstElement::Token(tok.clone()));
                    stack.push(OpenScope {
                        tag: OpenTagKind::Cmd { crossed: false },
                        items,
                    });
                    i += 1;
                }
                "\\endgroup" => {
                    close_matching_or_malformed(
                        &mut stack,
                        CstElement::Token(tok.clone()),
                        |tag| matches!(tag, OpenTagKind::Cmd { .. }),
                        counts,
                    );
                    i += 1;
                }
                "\\begin" => {
                    if let Some((env_name, consumed)) = parse_env_tag_tokens(&tokens[i..]) {
                        let mut items = Vec::with_capacity(16);
                        for t in &tokens[i..i + consumed] {
                            items.push(CstElement::Token(t.clone()));
                        }
                        stack.push(OpenScope {
                            tag: OpenTagKind::Env {
                                name: env_name,
                                crossed: false,
                            },
                            items,
                        });
                        i += consumed;
                    } else {
                        // Malformed `\begin` without `{name}`: wrap in MalformedScope so parent sees error.
                        counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
                        let node = Arc::new(CstNode::new(
                            NodeKind::MalformedScope,
                            Arc::from([CstElement::Token(tok.clone())]),
                        ));
                        stack
                            .last_mut()
                            .expect("Root always present")
                            .items
                            .push(CstElement::Node(node));
                        i += 1;
                    }
                }
                "\\end" => {
                    if let Some((env_name, consumed)) = parse_env_tag_tokens(&tokens[i..]) {
                        let close_tokens: Vec<CstElement> = tokens[i..i + consumed]
                            .iter()
                            .cloned()
                            .map(CstElement::Token)
                            .collect();
                        close_env_or_malformed(&mut stack, &env_name, close_tokens, counts);
                        i += consumed;
                    } else {
                        counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
                        let node = Arc::new(CstNode::new(
                            NodeKind::MalformedScope,
                            Arc::from([CstElement::Token(tok.clone())]),
                        ));
                        stack
                            .last_mut()
                            .expect("Root always present")
                            .items
                            .push(CstElement::Node(node));
                        i += 1;
                    }
                }
                _ => {
                    stack
                        .last_mut()
                        .expect("Root always present")
                        .items
                        .push(CstElement::Token(tok.clone()));
                    i += 1;
                }
            },
            _ => {
                stack
                    .last_mut()
                    .expect("Root always present")
                    .items
                    .push(CstElement::Token(tok.clone()));
                i += 1;
            }
        }
    }

    // Any unclosed scopes above Root become `MalformedScope`.
    while stack.len() > 1 {
        let unclosed = stack.pop().expect("len > 1");
        counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
        let node = Arc::new(CstNode::new(
            NodeKind::MalformedScope,
            unclosed.items.into(),
        ));
        stack
            .last_mut()
            .expect("Root always present")
            .items
            .push(CstElement::Node(node));
    }

    stack.pop().expect("Root present").items
}

fn close_matching_or_malformed(
    stack: &mut Vec<OpenScope>,
    close_elem: CstElement,
    matches_fn: impl Fn(&OpenTagKind) -> bool,
    counts: &mut CstStepCounts,
) {
    let found_idx = stack[1..]
        .iter()
        .rposition(|s| matches_fn(&s.tag))
        .map(|p| p + 1);
    let Some(target_idx) = found_idx else {
        // Orphan closer at root or with no matching opener on stack.
        counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
        let node = Arc::new(CstNode::new(
            NodeKind::MalformedScope,
            Arc::from([close_elem]),
        ));
        if stack.len() > 1 {
            mark_scope_crossed(stack.last_mut().expect("non-empty"));
        }
        stack
            .last_mut()
            .expect("Root always present")
            .items
            .push(CstElement::Node(node));
        return;
    };

    let had_crossed_inner = target_idx + 1 < stack.len();
    while stack.len() > target_idx + 1 {
        let inner = stack.pop().expect("above target");
        counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
        let node = Arc::new(CstNode::new(NodeKind::MalformedScope, inner.items.into()));
        stack
            .last_mut()
            .expect("target present")
            .items
            .push(CstElement::Node(node));
    }

    let mut matched = stack.pop().expect("target present");
    matched.items.push(close_elem);
    let was_crossed = had_crossed_inner
        || match &matched.tag {
            OpenTagKind::Brace { crossed } | OpenTagKind::Cmd { crossed } => *crossed,
            OpenTagKind::Env { crossed, .. } => *crossed,
            OpenTagKind::Root => true,
        };
    let kind = if was_crossed {
        NodeKind::MalformedScope
    } else {
        match matched.tag {
            OpenTagKind::Brace { .. } => NodeKind::BraceScope,
            OpenTagKind::Cmd { .. } => NodeKind::CmdScope,
            OpenTagKind::Env { .. } | OpenTagKind::Root => NodeKind::MalformedScope,
        }
    };
    counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
    let node = Arc::new(CstNode::new(kind, matched.items.into()));
    stack
        .last_mut()
        .expect("Root always present")
        .items
        .push(CstElement::Node(node));
}

fn close_env_or_malformed(
    stack: &mut Vec<OpenScope>,
    env_name: &str,
    close_tokens: Vec<CstElement>,
    counts: &mut CstStepCounts,
) {
    let found_idx = stack[1..]
        .iter()
        .rposition(|s| matches!(&s.tag, OpenTagKind::Env { name, .. } if name == env_name))
        .map(|p| p + 1);
    let Some(target_idx) = found_idx else {
        counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
        let node = Arc::new(CstNode::new(NodeKind::MalformedScope, close_tokens.into()));
        if stack.len() > 1 {
            mark_scope_crossed(stack.last_mut().expect("non-empty"));
        }
        stack
            .last_mut()
            .expect("Root always present")
            .items
            .push(CstElement::Node(node));
        return;
    };

    let had_crossed_inner = target_idx + 1 < stack.len();
    while stack.len() > target_idx + 1 {
        let inner = stack.pop().expect("above target");
        counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
        let node = Arc::new(CstNode::new(NodeKind::MalformedScope, inner.items.into()));
        stack
            .last_mut()
            .expect("target present")
            .items
            .push(CstElement::Node(node));
    }

    let matched = stack.pop().expect("target present");
    let OpenTagKind::Env { name, crossed } = matched.tag else {
        unreachable!();
    };
    let is_crossed = had_crossed_inner || crossed;
    let node = if is_crossed {
        let mut all = matched.items;
        all.extend(close_tokens);
        counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
        Arc::new(CstNode::new(NodeKind::MalformedScope, all.into()))
    } else {
        build_structured_env_scope(&name, matched.items, close_tokens, counts)
    };
    stack
        .last_mut()
        .expect("Root always present")
        .items
        .push(CstElement::Node(node));
}

fn mark_scope_crossed(scope: &mut OpenScope) {
    match &mut scope.tag {
        OpenTagKind::Brace { crossed }
        | OpenTagKind::Cmd { crossed }
        | OpenTagKind::Env { crossed, .. } => *crossed = true,
        OpenTagKind::Root => {}
    }
}

/// Organizes a balanced `\begin{name} ... \end{name}` into:
/// `[header_tokens_and_args..., EnvRow, row_sep_tokens..., EnvRow, ..., close_tokens...]`.
fn build_structured_env_scope(
    env_name: &str,
    open_and_body: Vec<CstElement>,
    close_tokens: Vec<CstElement>,
    counts: &mut CstStepCounts,
) -> Arc<CstNode> {
    let base_header_elems =
        extract_env_name_from_elements(&open_and_body).map_or(0, |(_, count)| count);
    let header_end = compute_env_header_end(env_name, &open_and_body, base_header_elems);

    let mut env_children: Vec<CstElement> =
        Vec::with_capacity(open_and_body.len() + close_tokens.len());
    env_children.extend_from_slice(&open_and_body[..header_end]);

    let body = &open_and_body[header_end..];
    partition_env_body_into_rows(body, &mut env_children, counts);

    env_children.extend(close_tokens);
    counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
    Arc::new(CstNode::new(NodeKind::EnvScope, env_children.into()))
}

/// Computes the element index where an `EnvScope`'s header ends (after optional `[...]` / `{...}`).
fn compute_env_header_end(env_name: &str, elems: &[CstElement], start: usize) -> usize {
    let mut pos = start;

    if env_accepts_opt_bracket(env_name) {
        let mut p = pos;
        while p < elems.len() && is_ws_or_comment(&elems[p]) {
            p += 1;
        }
        if p < elems.len()
            && elems[p]
                .as_token()
                .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
            && let Some(close_idx) = find_matching_bracket(elems, p)
        {
            pos = close_idx + 1;
            // `mathtools` `multlined[pos][width]`: consume an immediately adjacent second `[...]`!
            if env_name == "multlined"
                && pos < elems.len()
                && elems[pos]
                    .as_token()
                    .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
                && let Some(close_idx2) = find_matching_bracket(elems, pos)
            {
                pos = close_idx2 + 1;
            } else if env_name == "indentalign" {
                for _ in 0..2 {
                    let mut q = pos;
                    while q < elems.len() && is_ws_or_comment(&elems[q]) {
                        q += 1;
                    }
                    if q < elems.len()
                        && elems[q]
                            .as_token()
                            .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
                        && let Some(close_idx_next) = find_matching_bracket(elems, q)
                    {
                        pos = close_idx_next + 1;
                    } else {
                        break;
                    }
                }
            }
        }
    }

    if env_accepts_mand_brace(env_name) {
        let mut p = pos;
        while p < elems.len() && is_ws_or_comment(&elems[p]) {
            p += 1;
        }
        if p < elems.len()
            && elems[p]
                .as_node()
                .is_some_and(|n| n.kind == NodeKind::BraceScope)
        {
            pos = p + 1;
        }
    }

    pos
}

fn find_matching_bracket(elems: &[CstElement], open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, el) in elems.iter().enumerate().skip(open_idx) {
        if let Some(tok) = el.as_token() {
            match tok.kind() {
                TokenKind::OpenBracket => depth += 1,
                TokenKind::CloseBracket => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(idx);
                    }
                }
                TokenKind::CellSep => return None,
                TokenKind::ControlChar if tok.as_str() == "\\\\" => return None,
                TokenKind::ControlWord if tok.as_str() == "\\cr" => return None,
                _ => {}
            }
        }
    }
    None
}

#[inline]
fn is_ws_or_comment(el: &CstElement) -> bool {
    el.as_token()
        .is_some_and(|t| matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
}

/// Splits `body` at top-level `\\` (with optional `*` and `[...]`) or `\cr` into [`NodeKind::EnvRow`]s.
fn partition_env_body_into_rows(
    body: &[CstElement],
    out: &mut Vec<CstElement>,
    counts: &mut CstStepCounts,
) {
    let mut row_start = 0usize;
    let mut i = 0usize;
    while i < body.len() {
        if let Some(sep_end) = match_row_separator(body, i) {
            let row_node = build_env_row(&body[row_start..i], counts);
            out.push(CstElement::Node(row_node));
            out.extend_from_slice(&body[i..sep_end]);
            i = sep_end;
            row_start = i;
        } else {
            i += 1;
        }
    }
    let last_row = build_env_row(&body[row_start..], counts);
    out.push(CstElement::Node(last_row));
}

/// Matches `\\` (plus optional whitespace + `*` + optional whitespace + `[...]`) or `\cr` at `body[idx]`.
fn match_row_separator(body: &[CstElement], idx: usize) -> Option<usize> {
    let tok = body.get(idx)?.as_token()?;
    if tok.kind() == TokenKind::ControlWord && tok.as_str() == "\\cr" {
        return Some(idx + 1);
    }
    if tok.kind() == TokenKind::ControlChar && tok.as_str() == "\\\\" {
        let mut end = idx + 1;
        // Optional `*` (with optional whitespace before `*`).
        let mut p = end;
        while p < body.len() && is_ws_or_comment(&body[p]) {
            p += 1;
        }
        if p < body.len()
            && body[p]
                .as_token()
                .is_some_and(|t| t.kind() == TokenKind::CharTok && t.as_str() == "*")
        {
            end = p + 1;
        }
        // Optional `[len]` spacing argument (with optional whitespace before `[`).
        let mut q = end;
        while q < body.len() && is_ws_or_comment(&body[q]) {
            q += 1;
        }
        if q < body.len()
            && body[q]
                .as_token()
                .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
            && let Some(close_idx) = find_matching_bracket(body, q)
        {
            end = close_idx + 1;
        }
        return Some(end);
    }
    None
}

fn build_env_row(row_elems: &[CstElement], counts: &mut CstStepCounts) -> Arc<CstNode> {
    let mut children: Vec<CstElement> = Vec::with_capacity(8);
    let mut cell_start = 0usize;
    for (idx, el) in row_elems.iter().enumerate() {
        if el
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::CellSep)
        {
            counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
            let cell = Arc::new(CstNode::new(
                NodeKind::EnvCell,
                row_elems[cell_start..idx].into(),
            ));
            children.push(CstElement::Node(cell));
            children.push(el.clone());
            cell_start = idx + 1;
        }
    }
    counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
    let last_cell = Arc::new(CstNode::new(
        NodeKind::EnvCell,
        row_elems[cell_start..].into(),
    ));
    children.push(CstElement::Node(last_cell));

    counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
    Arc::new(CstNode::new(NodeKind::EnvRow, children.into()))
}

// ============================================================================
// Typed-Dyck Scope-Isolated Incremental Reparser (`reparse_cst`, INV-2)
// ============================================================================

#[derive(Clone)]
struct AncestorStep {
    node: Arc<CstNode>,
    child_idx: usize,
    old_start: usize,
    env_context: Option<EnvCellContext>,
}

#[derive(Clone, Debug)]
struct EnvCellContext {
    is_first_cell_after_header: bool,
    env_takes_opt_bracket: bool,
    env_takes_mand_brace: bool,
    after_backslash_break_without_bracket: bool,
    after_cr_word: bool,
}

/// Incrementally reparses `next_src` from `prev_root` after `edit`, isolating damage
/// to the innermost balanced lexical scope (**INV-2**) and preserving untouched
/// `Arc<CstNode>` subtrees (`Arc::ptr_eq`).
pub fn reparse_cst(
    prev_root: &Arc<CstNode>,
    prev_src: &str,
    next_src: &str,
    edit: &Edit<'_>,
) -> (Arc<CstNode>, CstStepCounts) {
    let del_start = edit.delete.start;
    let del_end = edit.delete.end;
    let ins_len = edit.insert.len();

    // Defensive sanity check on edit metadata: if caller passed inconsistent slices, fall back to full parse.
    if del_start > del_end
        || del_end > prev_src.len()
        || prev_root.text_len as usize != prev_src.len()
        || prev_src.len() - (del_end - del_start) + ins_len != next_src.len()
        || !prev_src.is_char_boundary(del_start)
        || !prev_src.is_char_boundary(del_end)
        || !next_src.is_char_boundary(del_start)
        || !next_src.is_char_boundary(del_start + ins_len)
    {
        return parse_cst(next_src);
    }

    // Fast no-op check.
    if del_start == del_end && ins_len == 0 {
        return (Arc::clone(prev_root), CstStepCounts::default());
    }

    // 1. Collect candidate enclosing balanced scopes from `Root` down to innermost scope.
    let chain = collect_enclosing_scopes(prev_root, del_start, del_end);

    // 2. Try candidate scopes from innermost outward; first balanced, boundary-clean scope wins!
    for depth in (0..=chain.len()).rev() {
        let (target_node, target_old_start, cell_ctx) = if depth == 0 {
            (prev_root, 0usize, None)
        } else {
            let step = &chain[depth - 1];
            let child_node = step.node.children[step.child_idx]
                .as_node()
                .expect("chain only records Node children");
            (child_node, step.old_start, step.env_context.as_ref())
        };

        let target_old_len = target_node.text_len as usize;
        let rel_del = (del_start - target_old_start)..(del_end - target_old_start);
        let target_next_len = target_old_len - rel_del.len() + ins_len;
        let target_next_slice = &next_src[target_old_start..target_old_start + target_next_len];

        if let Some((rebuilt_target, mut counts)) =
            try_reparse_scope(target_node, target_next_slice, rel_del, ins_len, cell_ctx)
        {
            // Rebuild ancestor spine bottom-up, cloning untouched sibling `Arc<CstNode>`s!
            let mut cur_arc = rebuilt_target;
            for step in chain[..depth].iter().rev() {
                let mut new_children: Vec<CstElement> =
                    Vec::with_capacity(step.node.children.len());
                for (idx, existing) in step.node.children.iter().enumerate() {
                    if idx == step.child_idx {
                        new_children.push(CstElement::Node(Arc::clone(&cur_arc)));
                    } else {
                        if let CstElement::Node(sib) = existing {
                            counts.cst_reused =
                                counts.cst_reused.saturating_add(count_subtree_nodes(sib));
                        }
                        new_children.push(existing.clone());
                    }
                }
                counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
                cur_arc = Arc::new(CstNode::new(step.node.kind, new_children.into()));
            }
            return (cur_arc, counts);
        }
    }

    parse_cst(next_src)
}

fn collect_enclosing_scopes(
    root: &Arc<CstNode>,
    del_start: usize,
    del_end: usize,
) -> Vec<AncestorStep> {
    let mut chain = Vec::new();
    let mut cur = Arc::clone(root);
    let mut cur_start = 0usize;
    let mut pending_env_row0_ctx: Option<EnvCellContext> = None;

    'descend: loop {
        let mut child_offset = cur_start;

        // Precompute header/trailer bounds if `cur` is `EnvScope`.
        let env_bounds = if cur.kind == NodeKind::EnvScope {
            env_interior_bounds(&cur)
        } else {
            None
        };

        for (idx, child) in cur.children.iter().enumerate() {
            let c_len = child.text_len() as usize;
            let c_start = child_offset;
            let c_end = c_start + c_len;
            child_offset = c_end;

            let Some(child_node) = child.as_node() else {
                continue;
            };

            match child_node.kind {
                NodeKind::BraceScope => {
                    // Interior strictly between `{` (1 byte) and `}` (1 byte), and not
                    // immediately preceded by a dangling `\begin` / `\end` whose tag
                    // parse depends on this brace scope's interior tokens!
                    let preceded_by_env_kw = cur.children[..idx]
                        .iter()
                        .rev()
                        .find(|e| !is_ws_or_comment(e))
                        .is_some_and(is_dangling_env_keyword);
                    if !preceded_by_env_kw && c_len >= 2 && c_start < del_start && del_end < c_end {
                        chain.push(AncestorStep {
                            node: Arc::clone(&cur),
                            child_idx: idx,
                            old_start: c_start,
                            env_context: None,
                        });
                        cur = Arc::clone(child_node);
                        cur_start = c_start;
                        pending_env_row0_ctx = None;
                        continue 'descend;
                    }
                }
                NodeKind::CmdScope => {
                    // Interior strictly between `\begingroup` (11) and `\endgroup` (9).
                    if c_len >= 20 && c_start + 11 <= del_start && del_end <= c_end - 9 {
                        chain.push(AncestorStep {
                            node: Arc::clone(&cur),
                            child_idx: idx,
                            old_start: c_start,
                            env_context: None,
                        });
                        cur = Arc::clone(child_node);
                        cur_start = c_start;
                        pending_env_row0_ctx = None;
                        continue 'descend;
                    }
                }
                NodeKind::EnvScope => {
                    // Either inside a header `{...}` BraceScope or strictly inside the env body!
                    if let Some((hdr_bytes, trl_bytes, _)) = env_interior_bounds(child_node)
                        && c_start + hdr_bytes <= del_start
                        && del_end <= c_end - trl_bytes
                    {
                        chain.push(AncestorStep {
                            node: Arc::clone(&cur),
                            child_idx: idx,
                            old_start: c_start,
                            env_context: None,
                        });
                        cur = Arc::clone(child_node);
                        cur_start = c_start;
                        pending_env_row0_ctx = None;
                        continue 'descend;
                    }
                }
                NodeKind::EnvRow => {
                    if let Some((hdr_bytes, trl_bytes, ref env_meta)) = env_bounds
                        && cur_start + hdr_bytes <= del_start
                        && del_end <= cur_start + (cur.text_len as usize) - trl_bytes
                        && c_start <= del_start
                        && del_end <= c_end
                    {
                        let row_ctx = build_row_start_context(&cur, idx, env_meta);
                        chain.push(AncestorStep {
                            node: Arc::clone(&cur),
                            child_idx: idx,
                            old_start: c_start,
                            env_context: None,
                        });
                        cur = Arc::clone(child_node);
                        cur_start = c_start;
                        pending_env_row0_ctx = Some(row_ctx);
                        continue 'descend;
                    }
                }
                NodeKind::EnvCell => {
                    if c_start <= del_start && del_end <= c_end {
                        let cell_ctx = if idx == 0 {
                            pending_env_row0_ctx.clone()
                        } else {
                            Some(EnvCellContext {
                                is_first_cell_after_header: false,
                                env_takes_opt_bracket: false,
                                env_takes_mand_brace: false,
                                after_backslash_break_without_bracket: false,
                                after_cr_word: false,
                            })
                        };
                        chain.push(AncestorStep {
                            node: Arc::clone(&cur),
                            child_idx: idx,
                            old_start: c_start,
                            env_context: cell_ctx,
                        });
                        cur = Arc::clone(child_node);
                        cur_start = c_start;
                        pending_env_row0_ctx = None;
                        continue 'descend;
                    }
                }
                NodeKind::Root | NodeKind::MalformedScope => {}
            }
        }
        break;
    }

    chain
}

#[derive(Clone, Debug)]
struct EnvMeta {
    can_take_opt_bracket: bool,
    has_mand_brace: bool,
    accepts_mand_brace: bool,
    header_elem_count: usize,
}

/// Returns `(header_bytes, trailer_bytes, EnvMeta)` for a balanced `EnvScope`.
fn env_interior_bounds(env_node: &CstNode) -> Option<(usize, usize, EnvMeta)> {
    let first_row_idx = env_node
        .children
        .iter()
        .position(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))?;
    let last_row_idx = env_node
        .children
        .iter()
        .rposition(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))?;

    let header_bytes: usize = env_node.children[..first_row_idx]
        .iter()
        .map(|c| c.text_len() as usize)
        .sum();
    let trailer_bytes: usize = env_node.children[last_row_idx + 1..]
        .iter()
        .map(|c| c.text_len() as usize)
        .sum();

    let (env_name, base_hdr) = extract_env_name_from_elements(&env_node.children)?;
    let extra_hdr = &env_node.children[base_hdr..first_row_idx];
    let mut opt_bracket_count = 0usize;
    let mut bracket_depth = 0usize;
    for c in extra_hdr {
        if let Some(tok) = c.as_token() {
            match tok.kind() {
                TokenKind::OpenBracket => {
                    if bracket_depth == 0 {
                        opt_bracket_count += 1;
                    }
                    bracket_depth += 1;
                }
                TokenKind::CloseBracket => {
                    bracket_depth = bracket_depth.saturating_sub(1);
                }
                _ => {}
            }
        }
    }
    let has_mand_brace = extra_hdr
        .iter()
        .any(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::BraceScope));
    let max_opt_brackets = match env_name.as_str() {
        "indentalign" => 3,
        "multlined" => 2,
        _ if env_accepts_opt_bracket(&env_name) => 1,
        _ => 0,
    };
    let can_take_opt_bracket = !has_mand_brace && opt_bracket_count < max_opt_brackets;

    Some((
        header_bytes,
        trailer_bytes,
        EnvMeta {
            can_take_opt_bracket,
            has_mand_brace,
            accepts_mand_brace: env_accepts_mand_brace(&env_name),
            header_elem_count: first_row_idx,
        },
    ))
}

fn build_row_start_context(
    env_node: &CstNode,
    row_child_idx: usize,
    meta: &EnvMeta,
) -> EnvCellContext {
    if row_child_idx == meta.header_elem_count {
        return EnvCellContext {
            is_first_cell_after_header: true,
            env_takes_opt_bracket: meta.can_take_opt_bracket,
            env_takes_mand_brace: meta.accepts_mand_brace && !meta.has_mand_brace,
            after_backslash_break_without_bracket: false,
            after_cr_word: false,
        };
    }
    // Preceding elements between previous `EnvRow` and `row_child_idx` are the row separator!
    let mut prev_idx = row_child_idx.saturating_sub(1);
    while prev_idx > 0
        && !env_node.children[prev_idx]
            .as_node()
            .is_some_and(|n| n.kind == NodeKind::EnvRow)
    {
        prev_idx -= 1;
    }
    let sep_slice = &env_node.children[prev_idx + 1..row_child_idx];
    let is_cr = sep_slice.len() == 1
        && sep_slice[0]
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::ControlWord && t.as_str() == "\\cr");
    let has_bracket = sep_slice.iter().any(|c| {
        c.as_token()
            .is_some_and(|t| t.kind() == TokenKind::CloseBracket)
    });
    EnvCellContext {
        is_first_cell_after_header: false,
        env_takes_opt_bracket: false,
        env_takes_mand_brace: false,
        after_backslash_break_without_bracket: !is_cr && !has_bracket,
        after_cr_word: is_cr,
    }
}

/// Attempts to reparse `target_node` against `target_next_slice`. Returns `None` if the
/// edit breaks `target_node`'s delimiter balance or escapes across its boundary.
fn try_reparse_scope(
    old_node: &CstNode,
    next_slice: &str,
    rel_del: Range<usize>,
    ins_len: usize,
    cell_ctx: Option<&EnvCellContext>,
) -> Option<(Arc<CstNode>, CstStepCounts)> {
    match old_node.kind {
        NodeKind::Root => {
            let mut counts = CstStepCounts::default();
            let children = reparse_sequence_with_reuse(
                &old_node.children,
                next_slice,
                rel_del,
                ins_len,
                true,
                true,
                &mut counts,
            )?;
            counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
            Some((
                Arc::new(CstNode::new(NodeKind::Root, children.into())),
                counts,
            ))
        }
        NodeKind::BraceScope => {
            if next_slice.len() < 2 || !next_slice.starts_with('{') || !next_slice.ends_with('}') {
                return None;
            }
            let interior = &next_slice[1..next_slice.len() - 1];
            if ends_with_boundary_escape(interior) {
                return None;
            }
            let inner_old = &old_node.children[1..old_node.children.len() - 1];
            let inner_del = (rel_del.start - 1)..(rel_del.end - 1);
            let mut counts = CstStepCounts::default();
            let mid = reparse_sequence_with_reuse(
                inner_old,
                interior,
                inner_del,
                ins_len,
                false,
                true,
                &mut counts,
            )?;
            let mut full = Vec::with_capacity(mid.len() + 2);
            full.push(old_node.children[0].clone());
            full.extend(mid);
            full.push(old_node.children[old_node.children.len() - 1].clone());
            counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
            Some((
                Arc::new(CstNode::new(NodeKind::BraceScope, full.into())),
                counts,
            ))
        }
        NodeKind::CmdScope => {
            if next_slice.len() < 20
                || !next_slice.starts_with("\\begingroup")
                || !next_slice.ends_with("\\endgroup")
            {
                return None;
            }
            let interior = &next_slice[11..next_slice.len() - 9];
            // Guard against `\begingroup` + `x` merging into `\begingroupx`!
            if interior
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
            {
                return None;
            }
            if ends_with_boundary_escape(interior) {
                return None;
            }
            let inner_old = &old_node.children[1..old_node.children.len() - 1];
            let inner_del = (rel_del.start - 11)..(rel_del.end - 11);
            let mut counts = CstStepCounts::default();
            let mid = reparse_sequence_with_reuse(
                inner_old,
                interior,
                inner_del,
                ins_len,
                false,
                true,
                &mut counts,
            )?;
            let mut full = Vec::with_capacity(mid.len() + 2);
            full.push(old_node.children[0].clone());
            full.extend(mid);
            full.push(old_node.children[old_node.children.len() - 1].clone());
            counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
            Some((
                Arc::new(CstNode::new(NodeKind::CmdScope, full.into())),
                counts,
            ))
        }
        NodeKind::EnvCell => {
            let ctx = cell_ctx?;
            if ends_with_boundary_escape(next_slice) {
                return None;
            }
            if ctx.after_cr_word
                && next_slice
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphabetic)
            {
                return None;
            }
            let mut counts = CstStepCounts::default();
            let children = reparse_sequence_with_reuse(
                &old_node.children,
                next_slice,
                rel_del,
                ins_len,
                false,
                false,
                &mut counts,
            )?;
            // Check left-boundary attachment hazards (`\begin{aligned}[t]` or `\\[4pt]` / `\\*`).
            if let Some(first_sig) = children.iter().find(|e| !is_ws_or_comment(e)) {
                if ctx.is_first_cell_after_header {
                    if ctx.env_takes_opt_bracket
                        && first_sig
                            .as_token()
                            .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
                    {
                        return None;
                    }
                    if ctx.env_takes_mand_brace
                        && first_sig
                            .as_node()
                            .is_some_and(|n| n.kind == NodeKind::BraceScope)
                    {
                        return None;
                    }
                }
                if ctx.after_backslash_break_without_bracket
                    && let Some(tok) = first_sig.as_token()
                    && ((tok.kind() == TokenKind::CharTok && tok.as_str() == "*")
                        || tok.kind() == TokenKind::OpenBracket)
                {
                    return None;
                }
            }
            counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
            Some((
                Arc::new(CstNode::new(NodeKind::EnvCell, children.into())),
                counts,
            ))
        }
        NodeKind::EnvScope => {
            // Re-lex/parse the environment interior when `&` or `\\` changed inside `EnvScope`.
            let (hdr_bytes, trl_bytes, meta) = env_interior_bounds(old_node)?;
            if next_slice.len() < hdr_bytes + trl_bytes {
                return None;
            }
            let interior = &next_slice[hdr_bytes..next_slice.len() - trl_bytes];
            if ends_with_boundary_escape(interior) {
                return None;
            }
            let tokens = lex_tokens(interior);
            if !token_slice_balance(&tokens).is_neutral() {
                return None;
            }
            // Guard against newly introduced optional header `[...]` / `{...}` right after header.
            if let Some(first_tok) = tokens
                .iter()
                .find(|t| !matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
            {
                if meta.can_take_opt_bracket && first_tok.kind() == TokenKind::OpenBracket {
                    return None;
                }
                if meta.accepts_mand_brace
                    && !meta.has_mand_brace
                    && first_tok.kind() == TokenKind::OpenBrace
                {
                    return None;
                }
            }

            let mut counts = CstStepCounts::default();
            let body_elems = parse_tokens_to_elements(&tokens, &mut counts);
            if body_elems.iter().any(|e| {
                e.as_node()
                    .is_some_and(|n| n.kind == NodeKind::MalformedScope)
            }) {
                return None;
            }

            let last_row_idx = old_node
                .children
                .iter()
                .rposition(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))?;
            let mut env_children = Vec::with_capacity(old_node.children.len() + 4);
            for el in &old_node.children[..meta.header_elem_count] {
                if let CstElement::Node(n) = el {
                    counts.cst_reused = counts.cst_reused.saturating_add(count_subtree_nodes(n));
                }
                env_children.push(el.clone());
            }
            partition_env_body_into_rows(&body_elems, &mut env_children, &mut counts);
            env_children.extend_from_slice(&old_node.children[last_row_idx + 1..]);

            counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(1);
            Some((
                Arc::new(CstNode::new(NodeKind::EnvScope, env_children.into())),
                counts,
            ))
        }
        // `EnvRow` escalates directly to `EnvScope` whenever `EnvCell` could not absorb `&` / `\\`.
        NodeKind::EnvRow | NodeKind::MalformedScope => None,
    }
}

/// Checks if `interior` ends with an unclosed `%` comment, solitary `\`, or unclosed `\verb`
/// that would swallow the closing delimiter immediately following `interior`.
fn ends_with_boundary_escape(interior: &str) -> bool {
    if interior.is_empty() {
        return false;
    }
    // Quick check: scan from the start of the last line in `interior`!
    let line_start = interior.rfind('\n').map_or(0, |p| p + 1);
    let tail_line = &interior[line_start..];
    if tail_line.is_empty() {
        return false;
    }
    let tail_tokens = lex_tokens(tail_line);
    let Some(last) = tail_tokens.last() else {
        return false;
    };
    match last.kind() {
        TokenKind::Comment => !last.as_str().ends_with('\n'),
        TokenKind::ControlWord => {
            matches!(last.as_str(), "\\" | "\\begin" | "\\end" | "\\verb")
        }
        TokenKind::VerbSpan => !verb_span_is_closed(last.as_str()),
        _ => false,
    }
}

fn verb_span_is_closed(span: &str) -> bool {
    let mut rest = span.strip_prefix("\\verb").unwrap_or("");
    if let Some(after_star) = rest.strip_prefix('*')
        && after_star
            .as_bytes()
            .first()
            .is_some_and(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
    {
        rest = after_star;
    }
    let mut chars = rest.chars();
    let Some(delim) = chars.next() else {
        return false;
    };
    let body = chars.as_str();
    !body.is_empty() && body.ends_with(delim)
}

/// Reparses `next_interior` using prefix/suffix child reuse from `old_children` when possible.
///
/// - If `allow_malformed == false`, returns `None` if `next_interior` does not have neutral
///   [`ScopeBalance`].
/// - If `allow_grid_seps == false`, returns `None` if `next_interior` contains top-level `&`,
///   `\\`, or `\cr`.
fn reparse_sequence_with_reuse(
    old_children: &[CstElement],
    next_interior: &str,
    rel_del: Range<usize>,
    _ins_len: usize,
    allow_malformed: bool,
    allow_grid_seps: bool,
    counts: &mut CstStepCounts,
) -> Option<Vec<CstElement>> {
    let mut old_total_len = 0usize;
    let mut prefix_safe = Vec::with_capacity(old_children.len() + 1);
    prefix_safe.push(true);
    let mut last_sig_safe = true;
    for el in old_children {
        old_total_len += el.text_len() as usize;
        if !is_ws_or_comment(el) {
            last_sig_safe = element_is_safe_last_sig(el);
        }
        prefix_safe.push(last_sig_safe && element_ends_cleanly(el));
    }
    let next_total_len = next_interior.len();

    // 1. Find largest safe prefix `old_children[..prefix_count]` ending strictly before `rel_del.start`.
    let mut prefix_count = 0usize;
    let mut prefix_bytes = 0usize;
    let mut acc_bytes = 0usize;
    for (i, el) in old_children.iter().enumerate() {
        let next_acc = acc_bytes + (el.text_len() as usize);
        if next_acc >= rel_del.start {
            break;
        }
        acc_bytes = next_acc;
        if prefix_safe[i + 1] {
            prefix_count = i + 1;
            prefix_bytes = acc_bytes;
        }
    }

    // 2. Find smallest safe suffix `old_children[suffix_start..]` starting strictly after `rel_del.end`.
    let mut suffix_start = old_children.len();
    let mut suffix_bytes = 0usize;
    let mut tail_acc = 0usize;
    for i in (prefix_count..old_children.len()).rev() {
        let el_len = old_children[i].text_len() as usize;
        let cand_tail = tail_acc + el_len;
        let cand_old_off = old_total_len - cand_tail;
        if cand_old_off <= rel_del.end {
            break;
        }
        tail_acc = cand_tail;
        if is_safe_suffix_boundary_at(&prefix_safe, old_children, i) {
            suffix_start = i;
            suffix_bytes = tail_acc;
        }
    }

    // 3. Fast path: lex ONLY the damaged middle window `mid_str`, advancing `suffix_start`
    //    if a greedy token at the end of `mid_tokens` (`\f` + `rac`, whitespace, `$` + `$`)
    //    merges into the first byte of the suffix!
    if prefix_count > 0 || suffix_start < old_children.len() {
        let mut seam_advances = 0usize;
        while prefix_count > 0 || suffix_start < old_children.len() {
            let mid_end = next_total_len - suffix_bytes;
            if prefix_bytes > mid_end
                || !next_interior.is_char_boundary(prefix_bytes)
                || !next_interior.is_char_boundary(mid_end)
            {
                break;
            }
            let mid_str = &next_interior[prefix_bytes..mid_end];
            let mid_tokens = lex_tokens(mid_str);

            if suffix_start < old_children.len()
                && seam_merges_into_suffix(&mid_tokens, &old_children[suffix_start..])
            {
                if seam_advances >= 8 {
                    break;
                }
                seam_advances += 1;
                // Advance `suffix_start` past the merging token(s) to the next safe suffix boundary.
                let mut advanced = false;
                let mut cur_idx = suffix_start;
                let mut cur_bytes = suffix_bytes;
                while cur_idx < old_children.len() {
                    cur_bytes -= old_children[cur_idx].text_len() as usize;
                    cur_idx += 1;
                    if cur_idx == old_children.len()
                        || is_safe_suffix_boundary_at(&prefix_safe, old_children, cur_idx)
                    {
                        suffix_start = cur_idx;
                        suffix_bytes = cur_bytes;
                        advanced = true;
                        break;
                    }
                }
                if advanced {
                    continue;
                }
                break;
            }

            let mid_balanced = token_slice_balance(&mid_tokens).is_neutral();
            let prefix_clean = prefix_count == 0
                || !old_children[..prefix_count].iter().any(|e| {
                    e.as_node()
                        .is_some_and(|n| n.kind == NodeKind::MalformedScope)
                });
            let suffix_clean = suffix_start == old_children.len()
                || !old_children[suffix_start..].iter().any(|e| {
                    e.as_node()
                        .is_some_and(|n| n.kind == NodeKind::MalformedScope)
                });

            if mid_balanced && prefix_clean && suffix_clean {
                let mut sub_counts = CstStepCounts::default();
                let mid_elems = parse_tokens_to_elements(&mid_tokens, &mut sub_counts);
                let grid_ok = allow_grid_seps || !has_top_level_grid_sep(&mid_elems);
                if !grid_ok {
                    return None;
                }

                counts.cst_rebuilt = counts.cst_rebuilt.saturating_add(sub_counts.cst_rebuilt);
                let mut combined = Vec::with_capacity(
                    prefix_count + mid_elems.len() + (old_children.len() - suffix_start),
                );
                for el in &old_children[..prefix_count] {
                    if let CstElement::Node(n) = el {
                        counts.cst_reused =
                            counts.cst_reused.saturating_add(count_subtree_nodes(n));
                    }
                    combined.push(el.clone());
                }
                combined.extend(mid_elems);
                for el in &old_children[suffix_start..] {
                    if let CstElement::Node(n) = el {
                        counts.cst_reused =
                            counts.cst_reused.saturating_add(count_subtree_nodes(n));
                    }
                    combined.push(el.clone());
                }
                return Some(combined);
            }
            break;
        }
    }

    // 4. Fallback within this scope: lex & parse the whole `next_interior`.
    let tokens = lex_tokens(next_interior);
    if !allow_malformed && !token_slice_balance(&tokens).is_neutral() {
        return None;
    }
    let elems = parse_tokens_to_elements(&tokens, counts);
    if !allow_malformed
        && elems.iter().any(|e| {
            e.as_node()
                .is_some_and(|n| n.kind == NodeKind::MalformedScope)
        })
    {
        return None;
    }
    if !allow_grid_seps && has_top_level_grid_sep(&elems) {
        return None;
    }
    Some(elems)
}

fn is_dangling_env_keyword(el: &CstElement) -> bool {
    match el {
        CstElement::Token(t) => {
            t.kind() == TokenKind::ControlWord && matches!(t.as_str(), "\\begin" | "\\end")
        }
        CstElement::Node(n) => {
            n.kind == NodeKind::MalformedScope
                && n.children.first().is_some_and(|first| {
                    first.as_token().is_some_and(|t| {
                        t.kind() == TokenKind::ControlWord
                            && matches!(t.as_str(), "\\begin" | "\\end")
                    })
                })
        }
    }
}

fn element_is_safe_last_sig(el: &CstElement) -> bool {
    if is_dangling_env_keyword(el) {
        return false;
    }
    if let Some(tok) = el.as_token() {
        match tok.kind() {
            TokenKind::ControlWord
                if matches!(tok.as_str(), "\\" | "\\begin" | "\\end" | "\\cr" | "\\verb") =>
            {
                return false;
            }
            TokenKind::ControlChar if tok.as_str() == "\\\\" => return false,
            TokenKind::VerbSpan if !verb_span_is_closed(tok.as_str()) => return false,
            _ => {}
        }
    }
    true
}

fn element_ends_cleanly(last: &CstElement) -> bool {
    if let Some(node) = last.as_node()
        && node.kind == NodeKind::MalformedScope
    {
        return false;
    }
    if let Some(tok) = last.as_token()
        && tok.kind() == TokenKind::Comment
        && !tok.as_str().ends_with('\n')
    {
        return false;
    }
    true
}

fn is_safe_suffix_boundary_at(prefix_safe: &[bool], children: &[CstElement], idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    if !prefix_safe[idx] {
        return false;
    }
    if let Some(node) = children[idx].as_node()
        && node.kind == NodeKind::MalformedScope
    {
        return false;
    }
    // Avoid cutting between `\\` and `*`/`[...]` or between `\begin`/`\end` and `{...}`.
    if let Some(tok) = children[idx].as_token()
        && matches!(tok.kind(), TokenKind::OpenBracket | TokenKind::CloseBracket)
    {
        return false;
    }
    true
}

fn first_byte_of_elements(elems: &[CstElement]) -> Option<u8> {
    let mut stack: Vec<&[CstElement]> = Vec::with_capacity(8);
    stack.push(elems);
    while let Some(slice) = stack.pop() {
        if let Some((first, rest)) = slice.split_first() {
            if !rest.is_empty() {
                stack.push(rest);
            }
            match first {
                CstElement::Token(t) => {
                    if let Some(&b) = t.as_str().as_bytes().first() {
                        return Some(b);
                    }
                }
                CstElement::Node(n) => {
                    if !n.children.is_empty() {
                        stack.push(&n.children);
                    }
                }
            }
        }
    }
    None
}

fn seam_merges_into_suffix(mid_tokens: &[CstToken], suffix: &[CstElement]) -> bool {
    let Some(last) = mid_tokens.last() else {
        return false;
    };
    if last.kind() == TokenKind::Comment && !last.as_str().ends_with('\n') {
        return true;
    }
    if last.kind() == TokenKind::VerbSpan && !verb_span_is_closed(last.as_str()) {
        return true;
    }
    if let Some(last_sig) = mid_tokens
        .iter()
        .rev()
        .find(|t| !matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
    {
        match last_sig.kind() {
            TokenKind::ControlWord
                if matches!(
                    last_sig.as_str(),
                    "\\" | "\\begin" | "\\end" | "\\cr" | "\\verb"
                ) =>
            {
                return true;
            }
            TokenKind::ControlChar if last_sig.as_str() == "\\\\" => return true,
            _ => {}
        }
    }
    let Some(next_byte) = first_byte_of_elements(suffix) else {
        return false;
    };
    match last.kind() {
        TokenKind::ControlWord => next_byte.is_ascii_alphabetic(),
        TokenKind::Whitespace => matches!(next_byte, b' ' | b'\t' | b'\r' | b'\n'),
        TokenKind::DollarMark if last.as_str() == "$" => next_byte == b'$',
        _ => false,
    }
}

fn has_top_level_grid_sep(elems: &[CstElement]) -> bool {
    elems.iter().any(|el| {
        el.as_token().is_some_and(|t| {
            t.kind() == TokenKind::CellSep
                || (t.kind() == TokenKind::ControlChar && t.as_str() == "\\\\")
                || (t.kind() == TokenKind::ControlWord && t.as_str() == "\\cr")
        })
    })
}

fn count_subtree_nodes(node: &Arc<CstNode>) -> u32 {
    let mut count = 0u32;
    let mut stack: Vec<&CstNode> = vec![node];
    while let Some(cur) = stack.pop() {
        count = count.saturating_add(1);
        for child in cur.children.iter() {
            if let CstElement::Node(sub) = child {
                stack.push(sub);
            }
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_balance_monoid_is_associative_and_flags_crossed_delimiters() {
        let samples = [
            ScopeBalance::neutral(),
            ScopeBalance::open(ScopeMark::Brace),
            ScopeBalance::close(ScopeMark::Brace),
            ScopeBalance::open(ScopeMark::Cmd),
            ScopeBalance::close(ScopeMark::Cmd),
            ScopeBalance::open(ScopeMark::env("matrix")),
            ScopeBalance::close(ScopeMark::env("matrix")),
            ScopeBalance::open(ScopeMark::env("pmatrix")),
            ScopeBalance::Crossed,
        ];
        for a in &samples {
            assert_eq!(&a.combine(&ScopeBalance::neutral()), a);
            assert_eq!(&ScopeBalance::neutral().combine(a), a);
            for b in &samples {
                for c in &samples {
                    assert_eq!(a.combine(b).combine(c), a.combine(&b.combine(c)));
                }
            }
        }

        // Crossed `{ \begin{matrix} } \end{matrix}` MUST evaluate to `ScopeBalance::Crossed`!
        let crossed_toks = lex_tokens(r"{ \begin{matrix} a } \end{matrix}");
        assert_eq!(token_slice_balance(&crossed_toks), ScopeBalance::Crossed);

        let (crossed_cst, _) = parse_cst(r"{ \begin{matrix} a } \end{matrix}");
        assert_eq!(
            crossed_cst.reconstruct_text(),
            r"{ \begin{matrix} a } \end{matrix}"
        );
        assert!(crossed_cst.children.iter().any(|c| {
            c.as_node()
                .is_some_and(|n| n.kind == NodeKind::MalformedScope)
        }));
    }

    #[test]
    fn reparse_isolates_brace_and_matrix_cell_scopes_with_arc_ptr_eq() {
        // 1. BraceScope isolation: `{p_1} + {a + b} + {q_1}`
        let src0 = "{p_1} + {a + b} + {q_1}";
        let (root0, _) = parse_cst(src0);
        let p_arc = Arc::clone(root0.children[0].as_node().unwrap());
        let q_arc = Arc::clone(root0.children.last().unwrap().as_node().unwrap());

        let src1 = "{p_1} + {a + 42 + b} + {q_1}";
        let edit = Edit {
            delete: 11..11,
            insert: "+ 42 ",
        };
        let (root1, stats) = reparse_cst(&root0, src0, src1, &edit);
        let (expected1, _) = parse_cst(src1);
        assert_eq!(root1, expected1);
        assert_eq!(root1.reconstruct_text(), src1);
        assert!(Arc::ptr_eq(root1.children[0].as_node().unwrap(), &p_arc));
        assert!(Arc::ptr_eq(
            root1.children.last().unwrap().as_node().unwrap(),
            &q_arc
        ));
        assert!(stats.cst_reused >= 2);

        // 2. Matrix EnvCell isolation: `\begin{pmatrix} a & b \\ c & d \end{pmatrix}`
        let m0 = r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}";
        let (mroot0, _) = parse_cst(m0);
        let env0 = mroot0.children[0].as_node().unwrap();
        let row0_before = Arc::clone(
            env0.children
                .iter()
                .find_map(|c| c.as_node().filter(|n| n.kind == NodeKind::EnvRow))
                .unwrap(),
        );
        let cell00_before = Arc::clone(row0_before.children[0].as_node().unwrap());
        let row1_before = Arc::clone(
            env0.children
                .iter()
                .rev()
                .find_map(|c| c.as_node().filter(|n| n.kind == NodeKind::EnvRow))
                .unwrap(),
        );

        let b_pos = m0.find("& b").unwrap() + 2;
        let m1 = r"\begin{pmatrix} a & b + 1 \\ c & d \end{pmatrix}";
        let (mroot1, mstats) = reparse_cst(
            &mroot0,
            m0,
            m1,
            &Edit {
                delete: b_pos..b_pos + 1,
                insert: "b + 1",
            },
        );
        let (m_expected, _) = parse_cst(m1);
        assert_eq!(mroot1, m_expected);

        let env1 = mroot1.children[0].as_node().unwrap();
        let row0_after = env1
            .children
            .iter()
            .find_map(|c| c.as_node().filter(|n| n.kind == NodeKind::EnvRow))
            .unwrap();
        let cell00_after = row0_after.children[0].as_node().unwrap();
        let row1_after = env1
            .children
            .iter()
            .rev()
            .find_map(|c| c.as_node().filter(|n| n.kind == NodeKind::EnvRow))
            .unwrap();

        assert!(Arc::ptr_eq(cell00_after, &cell00_before));
        assert!(Arc::ptr_eq(row1_after, &row1_before));
        assert!(mstats.cst_reused >= 2);
    }

    #[test]
    fn randomized_500_step_edits_match_full_parse_bit_for_bit() {
        let fragments = [
            "x",
            "1",
            " + ",
            "{",
            "}",
            r"\frac{a}{b}",
            r"\begingroup x \endgroup",
            r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
            r"\begin{array}{cc} p & q \end{array}",
            "&",
            r"\\",
            r"\\[4pt]",
            "% comment\n",
            "%",
            "\\",
            r"\{",
            r"\}",
            r"\verb",
            r"\verb*",
            r"\verb|{x}|",
            r"\verb*|{x}|",
            "*",
            "α",
            "中",
            "^2",
            "_i",
            "$",
            "$$",
        ];

        for seed in 1u64..=20 {
            let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut next_u64 = || {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                rng
            };

            let mut cur_text =
                String::from(r"\frac{x_1 + y_1}{\begin{pmatrix} a & b \\ c & d \end{pmatrix}}");
            let (mut cur_cst, _) = parse_cst(&cur_text);

            for step in 0..500 {
                // Pick valid UTF-8 char boundaries `start..end`.
                let boundaries: Vec<usize> = cur_text
                    .char_indices()
                    .map(|(i, _)| i)
                    .chain(std::iter::once(cur_text.len()))
                    .collect();
                let a = (next_u64() as usize) % boundaries.len();
                let b = (next_u64() as usize) % boundaries.len();
                let (lo_idx, hi_idx) = if a <= b {
                    (a, (a + (b - a).min(6)).min(boundaries.len() - 1))
                } else {
                    (b, (b + (a - b).min(6)).min(boundaries.len() - 1))
                };
                let del = boundaries[lo_idx]..boundaries[hi_idx];
                let ins = if (next_u64() % 4) == 0 {
                    ""
                } else {
                    fragments[(next_u64() as usize) % fragments.len()]
                };

                let mut next_text = String::with_capacity(cur_text.len() + ins.len());
                next_text.push_str(&cur_text[..del.start]);
                next_text.push_str(ins);
                next_text.push_str(&cur_text[del.end..]);

                let edit = Edit {
                    delete: del.clone(),
                    insert: ins,
                };
                let (inc_cst, _) = reparse_cst(&cur_cst, &cur_text, &next_text, &edit);
                let (full_cst, _) = parse_cst(&next_text);

                assert_eq!(
                    inc_cst.reconstruct_text(),
                    next_text,
                    "lossless round-trip failed at seed={seed} step={step}"
                );
                assert_eq!(
                    inc_cst.hash128, full_cst.hash128,
                    "CST hash mismatch at seed={seed} step={step}\nprev={cur_text:?}\nedit={edit:?}\nnext={next_text:?}\ninc={inc_cst:#?}\nfull={full_cst:#?}"
                );
                assert_eq!(inc_cst, full_cst);

                cur_text = next_text;
                cur_cst = inc_cst;
            }
        }
    }

    #[test]
    fn deep_cst_parse_and_drop_are_stack_safe() {
        let thread = std::thread::Builder::new()
            .stack_size(256 << 10)
            .spawn(|| {
                let mut s = String::with_capacity(4010);
                for _ in 0..1_500 {
                    s.push('{');
                }
                s.push('x');
                for _ in 0..1_500 {
                    s.push('}');
                }
                let (cst, _) = parse_cst(&s);
                assert_eq!(cst.reconstruct_text(), s);
                drop(cst);
            })
            .unwrap();
        thread.join().unwrap();
    }

    #[test]
    fn reparse_escalates_bare_verb_at_scope_boundary() {
        let cases = [
            ("{}a}b}", 1..1, r"\verb", r"{\verb}a}b}"),
            ("{}a}b}", 1..1, r"\verb*", r"{\verb*}a}b}"),
            ("{}*", 1..1, r"\verb*|a|", r"{\verb*|a|}*"),
            (
                r"\begingroup\endgroup+x\endgroup",
                11..11,
                r"\verb",
                r"\begingroup\verb\endgroup+x\endgroup",
            ),
            (
                r"\begin{matrix} & a \end{matrix}",
                15..15,
                r"\verb",
                r"\begin{matrix} \verb& a \end{matrix}",
            ),
        ];

        for (prev, delete, insert, next) in cases {
            let (prev_cst, _) = parse_cst(prev);
            let (inc_cst, _) = reparse_cst(&prev_cst, prev, next, &Edit { delete, insert });
            let (full_cst, _) = parse_cst(next);
            assert_eq!(inc_cst.reconstruct_text(), next);
            assert_eq!(inc_cst.hash128, full_cst.hash128, "next={next:?}");
            assert_eq!(inc_cst, full_cst, "next={next:?}");
        }
    }

    #[test]
    fn reparse_after_long_comment_runs_is_linear_and_exact() {
        let prev = "%x\n".repeat(40_000);
        let (prev_cst, _) = parse_cst(&prev);

        // 1. Appending after 40,000 comment lines reuses the prefix in O(N) without quadratic rescans.
        let mut next_tail = prev.clone();
        next_tail.push('x');
        let edit_tail = Edit {
            delete: prev.len()..prev.len(),
            insert: "x",
        };
        let (inc_tail, _) = reparse_cst(&prev_cst, &prev, &next_tail, &edit_tail);
        let (full_tail, _) = parse_cst(&next_tail);
        assert_eq!(inc_tail.hash128, full_tail.hash128);

        // 2. Inserting an unclosed `\verb|` before 40,000 comment lines bails out of seam stepping in O(1)
        //    steps and falls back to linear lexing cleanly.
        let mut next_head = String::with_capacity(prev.len() + 6);
        next_head.push_str(r"\verb|");
        next_head.push_str(&prev);
        let edit_head = Edit {
            delete: 0..0,
            insert: r"\verb|",
        };
        let (inc_head, _) = reparse_cst(&prev_cst, &prev, &next_head, &edit_head);
        let (full_head, _) = parse_cst(&next_head);
        assert_eq!(inc_head.hash128, full_head.hash128);
    }
}
