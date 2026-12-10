//! Provenance-preserving `CoreCursor`, `ProvenanceBuf`, and virtual `SpliceFrame` stack.
//!
//! Eliminates `reconstruct_text() -> lex_tokens() -> parse_cst()` round-trips (`§1.2`):
//! user macros (`\def`, `\newcommand`), environments (`\newenvironment`), `array` `>{...}` / `<{...}`
//! column templates, `physics` `xparse` expansions, and `mhchem` (`\ce`, `\pu`) push pre-tokenized
//! or provenance-mapped [`SpliceFrame`]s directly onto [`CoreCursor`] while retaining exact
//! 1-to-1 or call-site [`RelSpan`]s.

use std::fmt;
use std::sync::Arc;

use crate::parse::core::lexer::{AtomScanner, LexAtom, LexAtomKind};
use crate::parse::core::rope::TextRope;
use crate::parse::element::{ElementId, LexMode};
use crate::parse::notice::RelSpan;
use crate::parse::symbol::{DefId, SymbolId};

/// Inline-optimized token text (`<= 22` bytes inline, zero heap alloc for 99.9% of TeX tokens).
#[derive(Clone)]
pub(crate) enum CompactAtomText {
    Inline { len: u8, buf: [u8; 22] },
    Heap(Arc<str>),
}

impl CompactAtomText {
    #[inline]
    pub(crate) fn from_str_slice(s: &str) -> Self {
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
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Inline { len, buf } => {
                std::str::from_utf8(&buf[..usize::from(*len)]).unwrap_or("")
            }
            Self::Heap(arc) => arc,
        }
    }
}

impl fmt::Debug for CompactAtomText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl PartialEq for CompactAtomText {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for CompactAtomText {}

/// Virtual lexical atom inside a [`SpliceFrame`] carrying exact source provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VirtualAtom {
    pub(crate) kind: LexAtomKind,
    pub(crate) text: CompactAtomText,
    pub(crate) origin_span: RelSpan,
    /// Set on `\let\alias=\prim` tokens so Tier-1 frozen builtin dispatch wins even if `\prim` is redefined!
    pub(crate) frozen_elem: Option<ElementId>,
    pub(crate) alias_sym: Option<SymbolId>,
}

impl VirtualAtom {
    #[inline]
    pub(crate) fn plain(kind: LexAtomKind, text: &str, origin_span: RelSpan) -> Self {
        Self {
            kind,
            text: CompactAtomText::from_str_slice(text),
            origin_span,
            frozen_elem: None,
            alias_sym: None,
        }
    }
}

/// Provenance-mapped buffer used by `mhchem` (`\ce`, `\pu`, including cross-boundary `REPLACEMENTS`)
/// and template splices to map generated TeX byte ranges back to exact source [`RelSpan`]s.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProvenanceBuf {
    buf: String,
    /// Sorted non-overlapping `(gen_start, gen_end, src_rel_span, one_to_one)` segments.
    segments: Vec<(u32, u32, RelSpan, bool)>,
}

impl ProvenanceBuf {
    #[inline]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Appends literal generated TeX (e.g., `\mathrm{`, `\rightarrow`) mapped to `call_span`.
    pub(crate) fn push_synthetic(&mut self, generated: &str, origin: RelSpan) {
        if generated.is_empty() {
            return;
        }
        let s = self.buf.len() as u32;
        self.buf.push_str(generated);
        let e = self.buf.len() as u32;
        self.segments.push((s, e, origin, false));
    }

    /// Appends verbatim user source text (e.g., `$...$` escape inside `\ce{...}`) preserving 1-to-1 byte offsets!
    pub(crate) fn push_verbatim(&mut self, raw_src: &str, src_rel_start: u32) {
        if raw_src.is_empty() {
            return;
        }
        let s = self.buf.len() as u32;
        self.buf.push_str(raw_src);
        let e = self.buf.len() as u32;
        self.segments.push((
            s,
            e,
            RelSpan::new(src_rel_start, raw_src.len() as u32),
            true,
        ));
    }

    #[inline]
    pub(crate) fn as_str(&self) -> &str {
        &self.buf
    }

    /// Maps `[gen_start, gen_start + gen_len)` back to its exact source [`RelSpan`].
    pub(crate) fn map_span(&self, gen_start: u32, gen_len: u32, fallback: RelSpan) -> RelSpan {
        let gen_end = gen_start.saturating_add(gen_len);
        let mut first_span: Option<RelSpan> = None;
        for &(seg_s, seg_e, src_span, one_to_one) in &self.segments {
            if seg_e <= gen_start {
                continue;
            }
            if seg_s >= gen_end && gen_len > 0 {
                break;
            }
            let sub = if one_to_one {
                let off_s = gen_start.max(seg_s) - seg_s;
                let off_e = gen_end.min(seg_e) - seg_s;
                RelSpan::new(
                    src_span.rel_start.saturating_add(off_s),
                    off_e.saturating_sub(off_s),
                )
            } else {
                src_span
            };
            first_span = Some(match first_span {
                Some(acc) => acc.cover(sub),
                None => sub,
            });
            if gen_len == 0 {
                break;
            }
        }
        first_span.unwrap_or(fallback)
    }

    /// Tokenizes this `ProvenanceBuf` once into a ready-to-push [`SpliceFrame`].
    pub(crate) fn into_splice_frame(
        self,
        mode: LexMode,
        call_span: RelSpan,
        def_id: Option<DefId>,
    ) -> SpliceFrame {
        let raw_atoms = AtomScanner::scan_str(&self.buf, mode);
        let mut virtuals = Vec::with_capacity(raw_atoms.len());
        let mut byte_total = 0u32;
        for a in raw_atoms {
            let txt = &self.buf[a.rel_start as usize..(a.rel_start + a.len) as usize];
            byte_total = byte_total.saturating_add(a.len);
            let mapped = self.map_span(a.rel_start, a.len, call_span);
            virtuals.push(VirtualAtom::plain(a.kind, txt, mapped));
        }
        SpliceFrame {
            atoms: virtuals.into(),
            idx: 0,
            byte_len: byte_total,
            call_span,
            def_id,
        }
    }
}

/// Active virtual expansion frame pushed onto [`CoreCursor`] without touching green source buffers.
#[derive(Clone, Debug)]
pub(crate) struct SpliceFrame {
    pub(crate) atoms: Arc<[VirtualAtom]>,
    pub(crate) idx: usize,
    pub(crate) byte_len: u32,
    pub(crate) call_span: RelSpan,
    pub(crate) def_id: Option<DefId>,
}

impl SpliceFrame {
    pub(crate) fn from_virtual_atoms(
        atoms: Arc<[VirtualAtom]>,
        call_span: RelSpan,
        def_id: Option<DefId>,
    ) -> Self {
        let byte_len = atoms.iter().fold(0u32, |acc, a| {
            acc.saturating_add(a.text.as_str().len() as u32)
        });
        Self {
            atoms,
            idx: 0,
            byte_len,
            call_span,
            def_id,
        }
    }

    #[inline]
    pub(crate) fn remaining_bytes(&self) -> u32 {
        self.atoms[self.idx..].iter().fold(0u32, |acc, a| {
            acc.saturating_add(a.text.as_str().len() as u32)
        })
    }
}

/// Read-only borrowed view of the next atom on [`CoreCursor`] (`source` or `virtual` splice).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct LexAtomView<'a> {
    pub(crate) kind: LexAtomKind,
    pub(crate) text: &'a str,
    pub(crate) span: RelSpan,
    pub(crate) from_splice: bool,
    pub(crate) frozen_elem: Option<ElementId>,
    pub(crate) alias_sym: Option<SymbolId>,
}

/// Unified source + virtual-splice cursor owned exclusively by `parse::core`.
#[derive(Debug)]
pub(in crate::parse::core) struct CoreCursor<'a> {
    rope: &'a TextRope,
    /// Contiguous UTF-8 slice when `scope_range` fits in a single rope leaf, or owned fallback
    /// so `peek_atom` always returns a direct `&'a str` / `&str` borrow with zero per-token allocation!
    source_backing: SourceBacking<'a>,
    scope_base: u32,
    scope_end: u32,
    mode: LexMode,
    base_atoms: Vec<LexAtom>,
    base_idx: usize,
    splices: Vec<SpliceFrame>,
    last_rel_end: u32,
    peeked_past_consumed: bool,
}

#[derive(Debug)]
enum SourceBacking<'a> {
    Borrowed(&'a str),
    Owned(Box<str>),
}

impl SourceBacking<'_> {
    #[inline]
    fn as_str(&self) -> &str {
        match self {
            Self::Borrowed(s) => s,
            Self::Owned(b) => b,
        }
    }
}

impl<'a> CoreCursor<'a> {
    pub(in crate::parse::core) fn new(
        rope: &'a TextRope,
        scope_base: u32,
        scope_end: u32,
        mode: LexMode,
        pre_scanned: Option<Vec<LexAtom>>,
    ) -> Self {
        let cow = rope.slice_to_cow(scope_base..scope_end);
        let atoms = pre_scanned.unwrap_or_else(|| AtomScanner::scan_str(&cow, mode));
        let backing = match cow {
            std::borrow::Cow::Borrowed(s) => SourceBacking::Borrowed(s),
            std::borrow::Cow::Owned(s) => SourceBacking::Owned(s.into_boxed_str()),
        };
        Self {
            rope,
            source_backing: backing,
            scope_base,
            scope_end,
            mode,
            base_atoms: atoms,
            base_idx: 0,
            splices: Vec::new(),
            last_rel_end: 0,
            peeked_past_consumed: false,
        }
    }

    #[inline]
    pub(in crate::parse::core) fn lex_mode(&self) -> LexMode {
        self.mode
    }

    pub(in crate::parse::core) fn set_lex_mode(&mut self, next_mode: LexMode) {
        if self.mode == next_mode {
            return;
        }
        self.mode = next_mode;
        // Re-tokenize only the unconsumed base tail if mode switched mid-stream!
        if self.base_idx < self.base_atoms.len() {
            let tail_rel = self.base_atoms[self.base_idx].rel_start;
            let src = self.source_backing.as_str();
            let mut rescanned = AtomScanner::scan_str(&src[tail_rel as usize..], next_mode);
            for a in &mut rescanned {
                a.rel_start += tail_rel;
            }
            self.base_atoms.truncate(self.base_idx);
            self.base_atoms.extend(rescanned);
        }
    }

    #[inline]
    pub(in crate::parse::core) fn scope_base(&self) -> u32 {
        self.scope_base
    }

    #[inline]
    pub(in crate::parse::core) fn scope_len(&self) -> u32 {
        self.scope_end.saturating_sub(self.scope_base)
    }

    #[inline]
    pub(in crate::parse::core) fn last_rel_end(&self) -> u32 {
        self.last_rel_end
    }

    #[inline]
    pub(in crate::parse::core) fn in_splice(&self) -> bool {
        self.splices.iter().any(|f| f.idx < f.atoms.len())
    }

    #[inline]
    pub(in crate::parse::core) fn splice_depth(&self) -> u16 {
        self.splices.len() as u16
    }

    #[inline]
    pub(in crate::parse::core) fn take_peeked_flag(&mut self) -> bool {
        std::mem::replace(&mut self.peeked_past_consumed, false)
    }

    #[inline]
    pub(in crate::parse::core) fn progress_stamp(&self) -> (usize, usize, usize) {
        let top_idx = self.splices.last().map_or(0, |f| f.idx);
        (self.base_idx, self.splices.len(), top_idx)
    }

    #[inline]
    pub(in crate::parse::core) fn remaining_splice_bytes(&self) -> u32 {
        self.splices.iter().map(SpliceFrame::remaining_bytes).sum()
    }

    pub(in crate::parse::core) fn remaining_buffer_bytes(&self) -> u32 {
        let splice_b = self.remaining_splice_bytes();
        let next_abs = match self.base_atoms.get(self.base_idx) {
            Some(a) => self.scope_base.saturating_add(a.rel_start),
            None => self.scope_end,
        };
        let base_rem = self.rope.byte_len().saturating_sub(next_abs);
        splice_b.saturating_add(base_rem)
    }

    pub(in crate::parse::core) fn prune_exhausted_splices(&mut self) {
        while self
            .splices
            .last()
            .is_some_and(|top| top.idx >= top.atoms.len())
        {
            self.splices.pop();
        }
    }

    pub(in crate::parse::core) fn push_splice(&mut self, frame: SpliceFrame) {
        self.prune_exhausted_splices();
        if !frame.atoms.is_empty() {
            self.splices.push(frame);
        }
    }

    /// Peeks the `k`-th upcoming atom (0-indexed, including trivia if `include_trivia`, else skipping trivia).
    pub(in crate::parse::core) fn peek_nth(
        &mut self,
        mut k: usize,
        include_trivia: bool,
    ) -> Option<LexAtomView<'_>> {
        self.prune_exhausted_splices();
        self.peeked_past_consumed = true;

        for frame in self.splices.iter().rev() {
            for va in &frame.atoms[frame.idx..] {
                if !include_trivia && va.kind.is_trivia() {
                    continue;
                }
                if k == 0 {
                    return Some(LexAtomView {
                        kind: va.kind,
                        text: va.text.as_str(),
                        span: va.origin_span,
                        from_splice: true,
                        frozen_elem: va.frozen_elem,
                        alias_sym: va.alias_sym,
                    });
                }
                k -= 1;
            }
        }

        let src = self.source_backing.as_str();
        for a in &self.base_atoms[self.base_idx..] {
            if !include_trivia && a.kind.is_trivia() {
                continue;
            }
            if k == 0 {
                let s = a.rel_start as usize;
                let e = (a.rel_start + a.len) as usize;
                return Some(LexAtomView {
                    kind: a.kind,
                    text: &src[s..e],
                    span: a.span(),
                    from_splice: false,
                    frozen_elem: None,
                    alias_sym: None,
                });
            }
            k -= 1;
        }
        None
    }

    /// Advances past the current front atom (`peek_nth(0, true)`), returning its owned snapshot.
    pub(in crate::parse::core) fn bump_raw(&mut self) -> Option<ConsumedAtom> {
        self.prune_exhausted_splices();
        self.peeked_past_consumed = false;

        if let Some(top) = self.splices.last_mut() {
            let va = top.atoms[top.idx].clone();
            top.idx += 1;
            self.last_rel_end = self.last_rel_end.max(va.origin_span.end());
            self.prune_exhausted_splices();
            return Some(ConsumedAtom::Virtual(va));
        }

        if self.base_idx < self.base_atoms.len() {
            let a = self.base_atoms[self.base_idx];
            self.base_idx += 1;
            self.last_rel_end = self.last_rel_end.max(a.span().end());
            return Some(ConsumedAtom::Source(a));
        }
        None
    }

    #[inline]
    pub(in crate::parse::core) fn source_text(&self, rel: RelSpan) -> &str {
        let s = rel.rel_start as usize;
        let e = rel.end() as usize;
        let backing = self.source_backing.as_str();
        if s <= e && e <= backing.len() {
            &backing[s..e]
        } else {
            ""
        }
    }

    /// Executes an element-requested opaque raw scan on the underlying source stream
    /// (advancing `base_atoms` past the opaque byte span and returning the exact consumed `RelSpan`
    /// even on failure so the lossless green tree never drops skipped trivia bytes!).
    pub(in crate::parse::core) fn scan_opaque_source(
        &mut self,
        rule: crate::parse::core::lexer::OpaqueScanRule,
    ) -> Result<(RelSpan, RelSpan), (RelSpan, crate::parse::core::lexer::OpaqueScanFailure)> {
        if matches!(
            rule,
            crate::parse::core::lexer::OpaqueScanRule::BracedRawArg
        ) {
            loop {
                self.prune_exhausted_splices();
                let Some(top) = self.splices.last_mut() else {
                    break;
                };
                if top.atoms[top.idx].kind.is_trivia() {
                    top.idx += 1;
                } else {
                    break;
                }
            }
        }
        self.prune_exhausted_splices();
        let rel_cursor = self
            .base_atoms
            .get(self.base_idx)
            .map_or(self.scope_len(), |a| a.rel_start);
        if self.in_splice() {
            return Err((
                RelSpan::new(rel_cursor, 0),
                crate::parse::core::lexer::OpaqueScanFailure::MissingDelimiter {
                    at_rel: rel_cursor,
                },
            ));
        }
        let abs_cursor = self.scope_base.saturating_add(rel_cursor);
        let res =
            AtomScanner::scan_opaque(self.rope, self.scope_base, abs_cursor, self.scope_end, rule);
        let consumed_end = match &res {
            Ok((tot, _)) => tot.end().min(self.scope_len()),
            Err(fail) => match *fail {
                crate::parse::core::lexer::OpaqueScanFailure::MissingDelimiter { at_rel } => {
                    at_rel.min(self.scope_len())
                }
                crate::parse::core::lexer::OpaqueScanFailure::WhitespaceDelimiter { span }
                | crate::parse::core::lexer::OpaqueScanFailure::UnterminatedLine { span, .. }
                | crate::parse::core::lexer::OpaqueScanFailure::UnterminatedByte { span, .. } => {
                    span.end().min(self.scope_len())
                }
            },
        };
        let consumed_span = RelSpan::new(rel_cursor, consumed_end.saturating_sub(rel_cursor));
        self.advance_base_to_rel_byte(consumed_end);
        self.last_rel_end = self.last_rel_end.max(consumed_end);
        res.map_err(|fail| (consumed_span, fail))
    }

    fn advance_base_to_rel_byte(&mut self, target_rel: u32) {
        let src = self.source_backing.as_str();
        while self.base_idx < self.base_atoms.len() {
            let a = self.base_atoms[self.base_idx];
            if a.span().end() <= target_rel {
                self.base_idx += 1;
            } else if a.rel_start < target_rel {
                // Re-lex the remainder of this split token from `target_rel`:
                let mut tail = AtomScanner::scan_str(&src[target_rel as usize..], self.mode);
                for t in &mut tail {
                    t.rel_start += target_rel;
                }
                self.base_atoms.truncate(self.base_idx);
                self.base_atoms.extend(tail);
                break;
            } else {
                break;
            }
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::parse::core) enum ConsumedAtom {
    Source(LexAtom),
    Virtual(VirtualAtom),
}
