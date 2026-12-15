//! Provenance-preserving `CoreCursor`, `ProvenanceBuf`, and virtual `SpliceFrame` stack.
//!
//! Eliminates `reconstruct_text() -> lex_tokens() -> parse_cst()` round-trips (`§1.2`):
//! user macros (`\def`, `\newcommand`), environments (`\newenvironment`), `array` `>{...}` / `<{...}`
//! column templates, `physics` `xparse` expansions, and `mhchem` (`\ce`, `\pu`) push pre-tokenized
//! or provenance-mapped [`SpliceFrame`]s directly onto [`CoreCursor`] while retaining exact
//! 1-to-1 or call-site [`RelSpan`]s.

use std::collections::VecDeque;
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
            isolated_eof: false,
            after_eof_atom: None,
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
    /// When `true`, `CoreCursor` treats the end of this splice frame as a local EOF fence
    /// (preventing nested commands from stealing tokens past the call site) until the driving
    /// sequence loop calls `release_exhausted_isolated_splice`.
    pub(crate) isolated_eof: bool,
    /// Optional synthetic post-fence atom emitted immediately when `release_exhausted_isolated_splice`
    /// retires this isolated frame.
    pub(crate) after_eof_atom: Option<VirtualAtom>,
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
            isolated_eof: false,
            after_eof_atom: None,
        }
    }

    pub(crate) fn from_isolated_virtual_atoms(
        atoms: Arc<[VirtualAtom]>,
        call_span: RelSpan,
        def_id: Option<DefId>,
        after_eof_atom: Option<VirtualAtom>,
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
            isolated_eof: true,
            after_eof_atom,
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

/// Linear lookahead outcome for `CoreCursor::scan_matching_bracket` (`Claude #4912511934`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(in crate::parse::core) enum BracketScanOutcome {
    /// Found a matching `]` at `{...}` brace depth `0` after `raw_before` raw atoms.
    Closed { raw_before: usize },
    /// Hit an unmatched `}` at `{...}` brace depth `0` after `raw_before` raw atoms.
    StrayCloseBrace { raw_before: usize },
    /// Hit an `isolated_eof: true` virtual fence before finding `]`.
    UnclosedAtIsolatedFence { raw_before: usize },
    /// Exhausted `base_atoms` (`EOF`) before finding `]`.
    UnclosedAtEof { raw_before: usize },
}

/// Syntax-agnostic closer descriptor for bounded sub-parser buffer horizons (`Claude #4915252103`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum SubBufferCloser<'a> {
    /// Closes at the matching `CloseBrace` (`}`) of the upcoming `OpenBrace` (`{`).
    MatchingBrace,
    /// Closes at the next depth-0 `DollarMark` (or first byte of `DoubleDollar`), or at an
    /// unmatched outer `CloseBrace` when `stop_at_outer_brace` is `true`.
    Dollar { stop_at_outer_brace: bool },
    /// Closes at the next depth-0 `ControlChar` / `ControlWord` matching `raw_cs_text`, or at an
    /// unmatched outer `CloseBrace` when `stop_at_outer_brace` is `true`.
    ControlToken {
        raw_cs_text: &'a str,
        stop_at_outer_brace: bool,
    },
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
    /// Small on-demand unconsumed lookahead window (`Claude #4921446839`); `set_lex_mode` discards
    /// only this lookahead in $O(1)$ rather than re-lexing the entire remaining tail.
    base_lookahead: VecDeque<LexAtom>,
    /// Monotonic absolute indices (`base_popped + look_idx`) of non-trivia atoms inside
    /// `base_lookahead` so `peek_nth(k, false)` indexes directly in $O(1)$ (`Claude #4922388701`).
    base_non_trivia: VecDeque<usize>,
    /// Total number of atoms popped from the front of `base_lookahead` since the last lookahead reset.
    base_popped: usize,
    /// Byte offset relative to `scope_base` immediately past the last atom in `base_lookahead`
    /// (or current unconsumed byte offset when `base_lookahead` is empty).
    base_scan_rel: u32,
    splices: Vec<SpliceFrame>,
    /// Parallel per-frame sorted non-trivia indices (`None` when a `SpliceFrame` contains zero trivia,
    /// avoiding allocation on the common path while enabling $O(1)$ / $O(\log M)$ non-trivia splice peeks).
    splice_non_trivia: Vec<Option<Box<[u32]>>>,
    buffer_horizons: Vec<u32>,
    last_rel_end: u32,
    peeked_past_consumed: bool,
    hit_base_eof: bool,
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
        let slice_len = cow.len() as u32;
        let backing = match cow {
            std::borrow::Cow::Borrowed(s) => SourceBacking::Borrowed(s),
            std::borrow::Cow::Owned(s) => SourceBacking::Owned(s.into_boxed_str()),
        };
        let (base_lookahead, base_non_trivia, base_scan_rel) = match pre_scanned {
            Some(atoms) => {
                let nt: VecDeque<usize> = atoms
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| (!a.kind.is_trivia()).then_some(i))
                    .collect();
                (VecDeque::from(atoms), nt, slice_len)
            }
            None => (VecDeque::with_capacity(8), VecDeque::with_capacity(8), 0),
        };
        Self {
            rope,
            source_backing: backing,
            scope_base,
            scope_end,
            mode,
            base_lookahead,
            base_non_trivia,
            base_popped: 0,
            base_scan_rel,
            splices: Vec::new(),
            splice_non_trivia: Vec::new(),
            buffer_horizons: Vec::new(),
            last_rel_end: 0,
            peeked_past_consumed: false,
            hit_base_eof: false,
        }
    }

    #[inline]
    fn next_base_rel(&self) -> u32 {
        self.base_lookahead
            .front()
            .map_or(self.base_scan_rel, |a| a.rel_start)
    }

    #[inline]
    fn scan_and_push_one_base_atom(&mut self) -> Option<LexAtom> {
        let src = self.source_backing.as_str();
        let a = AtomScanner::scan_next_in_str(src, self.base_scan_rel, self.mode)?;
        self.base_scan_rel = a.rel_start.saturating_add(a.len);
        if !a.kind.is_trivia() {
            self.base_non_trivia
                .push_back(self.base_popped + self.base_lookahead.len());
        }
        self.base_lookahead.push_back(a);
        Some(a)
    }

    #[inline]
    fn fill_base_to(&mut self, idx: usize) -> Option<LexAtom> {
        while self.base_lookahead.len() <= idx {
            self.scan_and_push_one_base_atom()?;
        }
        self.base_lookahead.get(idx).copied()
    }

    #[inline]
    fn fill_base_non_trivia_to(&mut self, nt_idx: usize) -> Option<LexAtom> {
        while self.base_non_trivia.len() <= nt_idx {
            self.scan_and_push_one_base_atom()?;
        }
        let abs_idx = self.base_non_trivia[nt_idx];
        self.base_lookahead.get(abs_idx - self.base_popped).copied()
    }

    #[inline]
    fn pop_front_base(&mut self) -> Option<LexAtom> {
        let a = self.base_lookahead.pop_front()?;
        if !a.kind.is_trivia() {
            let popped = self.base_non_trivia.pop_front();
            debug_assert_eq!(popped, Some(self.base_popped));
        }
        self.base_popped += 1;
        Some(a)
    }

    #[inline]
    fn clear_base_lookahead(&mut self) {
        self.base_lookahead.clear();
        self.base_non_trivia.clear();
        self.base_popped = 0;
    }

    #[inline]
    fn push_splice_raw(&mut self, frame: SpliceFrame) {
        let has_trivia = frame.atoms[frame.idx..].iter().any(|a| a.kind.is_trivia());
        let nt = has_trivia.then(|| {
            frame
                .atoms
                .iter()
                .enumerate()
                .filter_map(|(i, a)| (!a.kind.is_trivia()).then_some(i as u32))
                .collect::<Vec<_>>()
                .into_boxed_slice()
        });
        self.splices.push(frame);
        self.splice_non_trivia.push(nt);
    }

    #[inline]
    fn pop_splice_raw(&mut self) -> Option<SpliceFrame> {
        let _ = self.splice_non_trivia.pop();
        self.splices.pop()
    }

    #[inline]
    pub(in crate::parse::core) fn lex_mode(&self) -> LexMode {
        self.mode
    }

    #[inline]
    pub(in crate::parse::core) fn set_lex_mode(&mut self, next_mode: LexMode) {
        if self.mode == next_mode {
            return;
        }
        self.mode = next_mode;
        if let Some(front) = self.base_lookahead.front() {
            self.base_scan_rel = front.rel_start;
            self.clear_base_lookahead();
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
        self.splices
            .iter()
            .any(|f| f.isolated_eof || f.idx < f.atoms.len())
    }

    #[inline]
    pub(in crate::parse::core) fn has_isolated_fence(&self) -> bool {
        self.splices.iter().any(|f| f.isolated_eof)
    }

    #[inline]
    pub(in crate::parse::core) fn isolated_fence_count(&self) -> usize {
        self.splices.iter().filter(|f| f.isolated_eof).count()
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
    pub(in crate::parse::core) fn take_hit_base_eof(&mut self) -> bool {
        std::mem::replace(&mut self.hit_base_eof, false)
    }

    #[inline]
    pub(in crate::parse::core) fn progress_stamp(&self) -> (usize, usize, usize) {
        let top_idx = self.splices.last().map_or(0, |f| f.idx);
        (self.next_base_rel() as usize, self.splices.len(), top_idx)
    }

    #[inline]
    pub(in crate::parse::core) fn is_buffer_bounded(&self) -> bool {
        !self.buffer_horizons.is_empty() || self.splices.iter().any(|f| f.isolated_eof)
    }

    #[inline]
    pub(in crate::parse::core) fn remaining_splice_bytes(&self) -> u32 {
        let mut total = 0u32;
        for frame in self.splices.iter().rev() {
            total = total.saturating_add(frame.remaining_bytes());
            if frame.isolated_eof {
                break;
            }
        }
        total
    }

    pub(in crate::parse::core) fn remaining_buffer_bytes(&self) -> u32 {
        let mut splice_b = 0u32;
        for frame in self.splices.iter().rev() {
            splice_b = splice_b.saturating_add(frame.remaining_bytes());
            if frame.isolated_eof {
                return splice_b;
            }
        }
        let next_abs = self
            .scope_base
            .saturating_add(self.next_base_rel())
            .min(self.scope_end);
        let horizon_abs = self
            .buffer_horizons
            .last()
            .copied()
            .unwrap_or_else(|| self.rope.byte_len());
        let base_rem = horizon_abs.saturating_sub(next_abs);
        splice_b.saturating_add(base_rem)
    }

    /// Scans at most `limit_bytes` ahead on `base_lookahead` (when not inside a virtual splice) to
    /// establish a sub-parser buffer horizon (`Claude #4915252103`) in $O(\min(k, \text{max\_buffer}))$
    /// constant-bounded time.
    pub(in crate::parse::core) fn push_sub_buffer_horizon(
        &mut self,
        closer: SubBufferCloser<'_>,
        limit_bytes: u32,
    ) -> bool {
        self.prune_exhausted_splices();
        if self.in_splice() {
            return false;
        }
        let Some(open_atom) = self.fill_base_to(0) else {
            return false;
        };
        if matches!(closer, SubBufferCloser::Dollar { .. })
            && open_atom.kind == LexAtomKind::DoubleDollar
            && open_atom.len >= 2
        {
            let h = self
                .scope_base
                .saturating_add(open_atom.rel_start)
                .saturating_add(2);
            let clamped = self.buffer_horizons.last().map_or(h, |&outer| outer.min(h));
            self.buffer_horizons.push(clamped);
            return true;
        }

        let mut brace_depth = 0u32;
        let mut found_end_rel: Option<u32> = None;
        let mut look_idx = 1usize;

        while let Some(a) = self.fill_base_to(look_idx) {
            look_idx += 1;
            if a.rel_start.saturating_sub(open_atom.rel_start) > limit_bytes {
                found_end_rel = Some(a.rel_start.saturating_add(a.len));
                break;
            }
            match closer {
                SubBufferCloser::MatchingBrace => match a.kind {
                    LexAtomKind::OpenBrace => brace_depth += 1,
                    LexAtomKind::CloseBrace => {
                        if brace_depth == 0 {
                            found_end_rel = Some(a.rel_start.saturating_add(a.len));
                            break;
                        }
                        brace_depth -= 1;
                    }
                    _ => {}
                },
                SubBufferCloser::Dollar {
                    stop_at_outer_brace,
                } => match a.kind {
                    LexAtomKind::OpenBrace => brace_depth += 1,
                    LexAtomKind::CloseBrace => {
                        if brace_depth > 0 {
                            brace_depth -= 1;
                        } else if stop_at_outer_brace {
                            found_end_rel = Some(a.rel_start);
                            break;
                        }
                    }
                    LexAtomKind::DollarMark | LexAtomKind::DoubleDollar if brace_depth == 0 => {
                        found_end_rel = Some(a.rel_start.saturating_add(1));
                        break;
                    }
                    _ => {}
                },
                SubBufferCloser::ControlToken {
                    raw_cs_text,
                    stop_at_outer_brace,
                } => match a.kind {
                    LexAtomKind::OpenBrace => brace_depth += 1,
                    LexAtomKind::CloseBrace => {
                        if brace_depth > 0 {
                            brace_depth -= 1;
                        } else if stop_at_outer_brace {
                            found_end_rel = Some(a.rel_start);
                            break;
                        }
                    }
                    LexAtomKind::ControlChar | LexAtomKind::ControlWord if brace_depth == 0 => {
                        let s = a.rel_start as usize;
                        let e = (a.rel_start + a.len) as usize;
                        if &self.source_backing.as_str()[s..e] == raw_cs_text {
                            found_end_rel = Some(a.rel_start.saturating_add(a.len));
                            break;
                        }
                    }
                    _ => {}
                },
            }
        }

        let end_abs = match found_end_rel {
            Some(rel_end) => self.scope_base.saturating_add(rel_end),
            None => self.scope_end,
        };
        let clamped = self
            .buffer_horizons
            .last()
            .map_or(end_abs, |&outer| outer.min(end_abs));
        self.buffer_horizons.push(clamped);
        true
    }

    #[inline]
    pub(in crate::parse::core) fn pop_sub_buffer_horizon(&mut self, pushed: bool) {
        if pushed {
            self.buffer_horizons.pop();
        }
    }

    pub(in crate::parse::core) fn prune_exhausted_splices(&mut self) {
        while self
            .splices
            .last()
            .is_some_and(|top| !top.isolated_eof && top.idx >= top.atoms.len())
        {
            self.pop_splice_raw();
        }
    }

    /// Retires the top `isolated_eof` splice frame once it is exhausted (`idx >= atoms.len()`),
    /// emitting its optional `after_eof_atom` onto `splices` and returning `true` if a fence was released.
    pub(in crate::parse::core) fn release_exhausted_isolated_splice(&mut self) -> bool {
        self.prune_exhausted_splices();
        if self
            .splices
            .last()
            .is_some_and(|top| top.isolated_eof && top.idx >= top.atoms.len())
        {
            let retired = self.pop_splice_raw().unwrap();
            if let Some(after) = retired.after_eof_atom {
                self.push_splice_raw(SpliceFrame::from_virtual_atoms(
                    Arc::from([after]),
                    retired.call_span,
                    retired.def_id,
                ));
            }
            return true;
        }
        false
    }

    pub(in crate::parse::core) fn push_splice(&mut self, frame: SpliceFrame) {
        self.prune_exhausted_splices();
        if frame.isolated_eof || !frame.atoms.is_empty() {
            self.push_splice_raw(frame);
        }
    }

    /// Pops splice frames down to `target` active `isolated_eof` fences and prunes exhausted frames.
    pub(in crate::parse::core) fn unwind_to_isolated_fence_count(&mut self, target: usize) {
        while self.isolated_fence_count() > target {
            self.pop_splice_raw();
        }
        self.prune_exhausted_splices();
    }

    /// Peeks the `k`-th upcoming atom in $O(1)$ amortized time (`Claude #4922388701`),
    /// including trivia if `include_trivia`, else indexing directly via `base_non_trivia` / `splice_non_trivia`.
    pub(in crate::parse::core) fn peek_nth(
        &mut self,
        mut k: usize,
        include_trivia: bool,
    ) -> Option<LexAtomView<'_>> {
        self.prune_exhausted_splices();
        self.peeked_past_consumed = true;

        let mut hit_splice = None;
        for (f_idx, frame) in self.splices.iter().enumerate().rev() {
            if include_trivia {
                let rem = frame.atoms.len().saturating_sub(frame.idx);
                if k < rem {
                    hit_splice = Some((f_idx, frame.idx + k));
                    break;
                }
                k -= rem;
            } else if let Some(ref nt) = self.splice_non_trivia[f_idx] {
                let start_nt = nt.partition_point(|&pos| (pos as usize) < frame.idx);
                let rem = nt.len().saturating_sub(start_nt);
                if k < rem {
                    hit_splice = Some((f_idx, nt[start_nt + k] as usize));
                    break;
                }
                k -= rem;
            } else {
                let rem = frame.atoms.len().saturating_sub(frame.idx);
                if k < rem {
                    hit_splice = Some((f_idx, frame.idx + k));
                    break;
                }
                k -= rem;
            }
            if frame.isolated_eof {
                return None;
            }
        }
        if let Some((f_idx, a_idx)) = hit_splice {
            let va = &self.splices[f_idx].atoms[a_idx];
            return Some(LexAtomView {
                kind: va.kind,
                text: va.text.as_str(),
                span: va.origin_span,
                from_splice: true,
                frozen_elem: va.frozen_elem,
                alias_sym: va.alias_sym,
            });
        }

        let found = if include_trivia {
            self.fill_base_to(k)
        } else {
            self.fill_base_non_trivia_to(k)
        };
        if let Some(a) = found {
            let s = a.rel_start as usize;
            let e = (a.rel_start + a.len) as usize;
            return Some(LexAtomView {
                kind: a.kind,
                text: &self.source_backing.as_str()[s..e],
                span: a.span(),
                from_splice: false,
                frozen_elem: None,
                alias_sym: None,
            });
        }
        self.hit_base_eof = true;
        None
    }

    /// Scans upcoming raw atoms in a single $O(k)$ linear pass to check whether an optional `[...]`
    /// bracket argument is properly closed by `]` at `{...}` brace depth `0` (`Claude #4912511934`).
    pub(in crate::parse::core) fn scan_matching_bracket(&mut self) -> BracketScanOutcome {
        self.prune_exhausted_splices();
        self.peeked_past_consumed = true;
        let mut brace_depth = 0u32;
        let mut raw_before = 0usize;

        for frame in self.splices.iter().rev() {
            for va in &frame.atoms[frame.idx..] {
                match va.kind {
                    LexAtomKind::OpenBrace => {
                        brace_depth += 1;
                    }
                    LexAtomKind::CloseBrace => {
                        if brace_depth == 0 {
                            return BracketScanOutcome::StrayCloseBrace { raw_before };
                        }
                        brace_depth -= 1;
                    }
                    LexAtomKind::CloseBracket if brace_depth == 0 => {
                        return BracketScanOutcome::Closed { raw_before };
                    }
                    _ => {}
                }
                raw_before += 1;
            }
            if frame.isolated_eof {
                return BracketScanOutcome::UnclosedAtIsolatedFence { raw_before };
            }
        }

        let mut look_idx = 0usize;
        while let Some(a) = self.fill_base_to(look_idx) {
            look_idx += 1;
            match a.kind {
                LexAtomKind::OpenBrace => {
                    brace_depth += 1;
                }
                LexAtomKind::CloseBrace => {
                    if brace_depth == 0 {
                        return BracketScanOutcome::StrayCloseBrace { raw_before };
                    }
                    brace_depth -= 1;
                }
                LexAtomKind::CloseBracket if brace_depth == 0 => {
                    return BracketScanOutcome::Closed { raw_before };
                }
                _ => {}
            }
            raw_before += 1;
        }
        self.hit_base_eof = true;
        BracketScanOutcome::UnclosedAtEof { raw_before }
    }

    /// Advances past the current front atom (`peek_nth(0, true)`), returning its owned snapshot.
    pub(in crate::parse::core) fn bump_raw(&mut self) -> Option<ConsumedAtom> {
        self.prune_exhausted_splices();
        self.peeked_past_consumed = false;

        if let Some(top) = self.splices.last_mut() {
            if top.idx >= top.atoms.len() {
                return None;
            }
            let va = top.atoms[top.idx].clone();
            top.idx += 1;
            self.last_rel_end = self.last_rel_end.max(va.origin_span.end());
            if self.mode == LexMode::Text
                && va.kind == LexAtomKind::ControlWord
                && top
                    .atoms
                    .get(top.idx)
                    .is_some_and(|n| n.kind == LexAtomKind::Whitespace)
            {
                let ws_end = top.atoms[top.idx].origin_span.end();
                top.idx += 1;
                self.last_rel_end = self.last_rel_end.max(ws_end);
            }
            self.prune_exhausted_splices();
            return Some(ConsumedAtom::Virtual(va));
        }

        if self.fill_base_to(0).is_some()
            && let Some(a) = self.pop_front_base()
        {
            self.last_rel_end = self.last_rel_end.max(a.span().end());
            return Some(ConsumedAtom::Source(a));
        }
        self.hit_base_eof = true;
        None
    }

    /// Consumes a single-character front delimiter atom, splitting a 2-byte `DoubleDollar` (`$$`)
    /// in-place into two 1-byte `DollarMark` (`$`) atoms with zero loss of source provenance.
    pub(in crate::parse::core) fn bump_single_char_raw(&mut self) -> Option<ConsumedAtom> {
        self.prune_exhausted_splices();
        self.peeked_past_consumed = false;

        if let Some(top) = self.splices.last() {
            if top.idx >= top.atoms.len() {
                return None;
            }
            if top.atoms[top.idx].kind == LexAtomKind::DoubleDollar {
                let (va, def_id) = self.pop_front_virtual_atom().unwrap();
                let sp = va.origin_span;
                let first_sp = if sp.len >= 2 {
                    RelSpan::new(sp.rel_start, 1)
                } else {
                    sp
                };
                let rem_sp = if sp.len >= 2 {
                    RelSpan::new(sp.rel_start + 1, sp.len - 1)
                } else {
                    sp
                };
                self.push_splice_raw(SpliceFrame::from_virtual_atoms(
                    Arc::from([VirtualAtom::plain(LexAtomKind::DollarMark, "$", rem_sp)]),
                    rem_sp,
                    def_id,
                ));
                self.last_rel_end = self.last_rel_end.max(first_sp.end());
                return Some(ConsumedAtom::Virtual(VirtualAtom::plain(
                    LexAtomKind::DollarMark,
                    "$",
                    first_sp,
                )));
            }
            return self.bump_raw();
        }

        if let Some(a) = self.fill_base_to(0) {
            if a.kind == LexAtomKind::DoubleDollar && a.len >= 2 {
                let first = LexAtom {
                    kind: LexAtomKind::DollarMark,
                    rel_start: a.rel_start,
                    len: 1,
                };
                self.base_lookahead[0] = LexAtom {
                    kind: LexAtomKind::DollarMark,
                    rel_start: a.rel_start + 1,
                    len: a.len - 1,
                };
                self.last_rel_end = self.last_rel_end.max(first.span().end());
                return Some(ConsumedAtom::Source(first));
            }
            return self.bump_raw();
        }
        self.hit_base_eof = true;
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

    fn skip_virtual_trivia(&mut self) {
        loop {
            self.prune_exhausted_splices();
            let Some(top) = self.splices.last_mut() else {
                break;
            };
            if top.idx >= top.atoms.len() {
                break;
            }
            if top.atoms[top.idx].kind.is_trivia() {
                let sp_end = top.atoms[top.idx].origin_span.end();
                top.idx += 1;
                self.last_rel_end = self.last_rel_end.max(sp_end);
            } else {
                break;
            }
        }
        self.prune_exhausted_splices();
    }

    fn pop_front_virtual_atom(&mut self) -> Option<(VirtualAtom, Option<DefId>)> {
        self.prune_exhausted_splices();
        let top = self.splices.last_mut()?;
        if top.idx >= top.atoms.len() {
            return None;
        }
        let def_id = top.def_id;
        let va = top.atoms[top.idx].clone();
        top.idx += 1;
        self.last_rel_end = self.last_rel_end.max(va.origin_span.end());
        self.prune_exhausted_splices();
        Some((va, def_id))
    }

    fn push_virtual_remainder(
        &mut self,
        rem_txt: &str,
        origin_span: RelSpan,
        def_id: Option<DefId>,
    ) {
        if rem_txt.is_empty() {
            return;
        }
        let rem_atoms = AtomScanner::scan_str(rem_txt, self.mode);
        if rem_atoms.is_empty() {
            return;
        }
        let one_to_one = origin_span.len as usize >= rem_txt.len()
            && self.source_text(origin_span).ends_with(rem_txt);
        let base_shift = if one_to_one {
            Some(origin_span.end().saturating_sub(rem_txt.len() as u32))
        } else {
            None
        };
        let virtuals: Vec<VirtualAtom> = rem_atoms
            .into_iter()
            .map(|a| {
                let piece = &rem_txt[a.rel_start as usize..(a.rel_start + a.len) as usize];
                let sp = match base_shift {
                    Some(b0) => RelSpan::new(b0.saturating_add(a.rel_start), a.len),
                    None => origin_span,
                };
                VirtualAtom::plain(a.kind, piece, sp)
            })
            .collect();
        self.push_splice_raw(SpliceFrame::from_virtual_atoms(
            virtuals.into(),
            origin_span,
            def_id,
        ));
    }

    fn append_virtual_slice_to_prov(
        &self,
        prov: &mut ProvenanceBuf,
        full_va_txt: &str,
        slice_start: usize,
        slice_end: usize,
        origin_span: RelSpan,
    ) -> RelSpan {
        let sub = &full_va_txt[slice_start..slice_end];
        if origin_span.len as usize == full_va_txt.len()
            && self.source_text(origin_span) == full_va_txt
        {
            let rel_s = origin_span.rel_start.saturating_add(slice_start as u32);
            prov.push_verbatim(sub, rel_s);
            RelSpan::new(rel_s, sub.len() as u32)
        } else {
            prov.push_synthetic(sub, origin_span);
            origin_span
        }
    }

    /// Executes an element-requested opaque raw scan across active virtual `SpliceFrame`s and/or
    /// the underlying source stream (`Codex #4876272197`), advancing `base_atoms` ONLY by actual
    /// source bytes consumed so the lossless green tree never duplicates virtual tokens or drops
    /// skipped source trivia bytes!
    pub(in crate::parse::core) fn scan_opaque_source(
        &mut self,
        rule: crate::parse::core::lexer::OpaqueScanRule,
    ) -> Result<OpaqueScanMatch, (RelSpan, crate::parse::core::lexer::OpaqueScanFailure)> {
        if matches!(
            rule,
            crate::parse::core::lexer::OpaqueScanRule::BracedRawArg
        ) {
            self.skip_virtual_trivia();
        }
        self.prune_exhausted_splices();
        let rel_cursor = self.next_base_rel().min(self.scope_len());
        if self.in_splice() {
            return self.scan_opaque_in_splice(rule, rel_cursor);
        }
        let res = {
            let backing = self.source_backing.as_str();
            let tail = backing.get(rel_cursor as usize..).unwrap_or("");
            AtomScanner::scan_opaque_str(tail, rel_cursor, rule)
        };
        let consumed_end = match &res {
            Ok((tot, _, _)) => tot.end().min(self.scope_len()),
            Err(fail) => match *fail {
                crate::parse::core::lexer::OpaqueScanFailure::MissingDelimiter { at_rel } => {
                    if at_rel >= self.scope_len() {
                        self.hit_base_eof = true;
                    }
                    at_rel.min(self.scope_len())
                }
                crate::parse::core::lexer::OpaqueScanFailure::WhitespaceDelimiter { span } => {
                    span.end().min(self.scope_len())
                }
                crate::parse::core::lexer::OpaqueScanFailure::UnterminatedLine { span, .. } => {
                    if span.end() >= self.scope_len() {
                        self.hit_base_eof = true;
                    }
                    span.end().min(self.scope_len())
                }
                crate::parse::core::lexer::OpaqueScanFailure::UnterminatedByte { span, .. } => {
                    self.hit_base_eof = true;
                    span.end().min(self.scope_len())
                }
            },
        };
        let consumed_span = RelSpan::new(rel_cursor, consumed_end.saturating_sub(rel_cursor));
        self.advance_base_to_rel_byte(consumed_end);
        self.last_rel_end = self.last_rel_end.max(consumed_end);
        res.map(|(total_span, body_span, starred)| OpaqueScanMatch {
            total_span,
            body_span,
            starred,
            consumed_source_span: consumed_span,
            virtual_body: None,
        })
        .map_err(|fail| (consumed_span, fail))
    }

    fn scan_opaque_in_splice(
        &mut self,
        rule: crate::parse::core::lexer::OpaqueScanRule,
        rel_cursor: u32,
    ) -> Result<OpaqueScanMatch, (RelSpan, crate::parse::core::lexer::OpaqueScanFailure)> {
        use crate::parse::core::lexer::{OpaqueScanFailure, OpaqueScanRule};

        let top = self
            .splices
            .last()
            .expect("in_splice verified non-empty top splice");
        if top.idx >= top.atoms.len() {
            let at_rel = self.last_rel_end.min(self.scope_len());
            return Err((
                RelSpan::new(rel_cursor, 0),
                match rule {
                    OpaqueScanRule::UntilUnescapedByte(target) => {
                        OpaqueScanFailure::UnterminatedByte {
                            target,
                            span: RelSpan::new(at_rel, 0),
                        }
                    }
                    OpaqueScanRule::BracedRawArg | OpaqueScanRule::VerbDelimiter { .. } => {
                        OpaqueScanFailure::MissingDelimiter { at_rel }
                    }
                },
            ));
        }

        match rule {
            OpaqueScanRule::BracedRawArg => {
                let first_va = &top.atoms[top.idx];
                if !first_va.text.as_str().starts_with('{') {
                    return Err((
                        RelSpan::new(rel_cursor, 0),
                        OpaqueScanFailure::MissingDelimiter {
                            at_rel: first_va.origin_span.rel_start.min(self.scope_len()),
                        },
                    ));
                }
                let (open_va, open_def) = self.pop_front_virtual_atom().unwrap();
                let open_sp = open_va.origin_span;
                self.scan_until_unescaped_byte_from_splice(
                    b'}', true, open_va, 1, open_def, open_sp, rel_cursor,
                )
            }
            OpaqueScanRule::UntilUnescapedByte(target) => {
                let (first_va, first_def) = self.pop_front_virtual_atom().unwrap();
                let init_sp = first_va.origin_span;
                self.scan_until_unescaped_byte_from_splice(
                    target, false, first_va, 0, first_def, init_sp, rel_cursor,
                )
            }
            OpaqueScanRule::VerbDelimiter { allow_star } => {
                self.scan_verb_from_splice(allow_star, rel_cursor)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_until_unescaped_byte_from_splice(
        &mut self,
        target: u8,
        balance_braces: bool,
        first_va: VirtualAtom,
        first_off: usize,
        first_def: Option<DefId>,
        initial_total_span: RelSpan,
        rel_cursor: u32,
    ) -> Result<OpaqueScanMatch, (RelSpan, crate::parse::core::lexer::OpaqueScanFailure)> {
        let mut prov = ProvenanceBuf::new();
        let mut total_span = initial_total_span;
        let mut body_span: Option<RelSpan> = None;
        let mut escaped = false;
        let mut brace_depth = 1u32;
        let mut cur_opt = Some((first_va, first_off, first_def));

        while let Some((va, start_off, def_id)) = cur_opt.take() {
            let txt = va.text.as_str();
            let bytes = txt.as_bytes();
            if start_off < bytes.len() {
                total_span = total_span.cover(va.origin_span);
            }
            let mut i = start_off;
            while i < bytes.len() {
                if escaped {
                    i += utf8_step_at(bytes, i);
                    escaped = false;
                    continue;
                }
                if bytes[i] == b'\\' {
                    escaped = true;
                    i += 1;
                    continue;
                }
                if balance_braces && bytes[i] == b'{' {
                    brace_depth += 1;
                    i += 1;
                    continue;
                }
                let hit_end = if balance_braces {
                    if bytes[i] == b'}' {
                        brace_depth -= 1;
                        brace_depth == 0
                    } else {
                        false
                    }
                } else {
                    bytes[i] == target
                };
                if hit_end {
                    if i > start_off {
                        let piece_sp = self.append_virtual_slice_to_prov(
                            &mut prov,
                            txt,
                            start_off,
                            i,
                            va.origin_span,
                        );
                        body_span = Some(body_span.map_or(piece_sp, |acc| acc.cover(piece_sp)));
                    }
                    total_span = total_span.cover(va.origin_span);
                    if i + 1 < bytes.len() {
                        self.push_virtual_remainder(&txt[i + 1..], va.origin_span, def_id);
                    }
                    let b_sp = body_span.unwrap_or_else(|| RelSpan::new(total_span.rel_start, 0));
                    return Ok(OpaqueScanMatch {
                        total_span,
                        body_span: b_sp,
                        starred: false,
                        consumed_source_span: RelSpan::new(rel_cursor, 0),
                        virtual_body: Some(prov),
                    });
                }
                i += 1;
            }
            if start_off < bytes.len() {
                let piece_sp = self.append_virtual_slice_to_prov(
                    &mut prov,
                    txt,
                    start_off,
                    bytes.len(),
                    va.origin_span,
                );
                body_span = Some(body_span.map_or(piece_sp, |acc| acc.cover(piece_sp)));
            }
            cur_opt = self
                .pop_front_virtual_atom()
                .map(|(nva, ndef)| (nva, 0, ndef));
        }

        if self.has_isolated_fence() {
            return Err((
                RelSpan::new(rel_cursor, 0),
                crate::parse::core::lexer::OpaqueScanFailure::UnterminatedByte {
                    target,
                    span: total_span,
                },
            ));
        }

        // Virtual splices exhausted mid-payload: continue seamlessly into raw source `base_atoms`
        // without copying the remaining document tail (`Claude #4922732138`)!
        let found_j = {
            let src_tail = self
                .source_backing
                .as_str()
                .get(rel_cursor as usize..)
                .unwrap_or("");
            let tail_bytes = src_tail.as_bytes();
            let mut j = 0usize;
            let mut matched = None;
            while j < tail_bytes.len() {
                if escaped {
                    j += utf8_step_at(tail_bytes, j);
                    escaped = false;
                    continue;
                }
                if tail_bytes[j] == b'\\' {
                    escaped = true;
                    j += 1;
                    continue;
                }
                if balance_braces && tail_bytes[j] == b'{' {
                    brace_depth += 1;
                    j += 1;
                    continue;
                }
                let hit_end = if balance_braces {
                    if tail_bytes[j] == b'}' {
                        brace_depth -= 1;
                        brace_depth == 0
                    } else {
                        false
                    }
                } else {
                    tail_bytes[j] == target
                };
                if hit_end {
                    if j > 0 {
                        prov.push_verbatim(&src_tail[..j], rel_cursor);
                        let src_sp = RelSpan::new(rel_cursor, j as u32);
                        body_span = Some(body_span.map_or(src_sp, |acc| acc.cover(src_sp)));
                    }
                    matched = Some(j);
                    break;
                }
                j += 1;
            }
            matched
        };

        if let Some(j) = found_j {
            let consumed_end = rel_cursor
                .saturating_add((j + 1) as u32)
                .min(self.scope_len());
            let consumed_source_span =
                RelSpan::new(rel_cursor, consumed_end.saturating_sub(rel_cursor));
            total_span = total_span.cover(consumed_source_span);
            self.advance_base_to_rel_byte(consumed_end);
            self.last_rel_end = self.last_rel_end.max(consumed_end);
            let b_sp = body_span.unwrap_or_else(|| RelSpan::new(rel_cursor, 0));
            return Ok(OpaqueScanMatch {
                total_span,
                body_span: b_sp,
                starred: false,
                consumed_source_span,
                virtual_body: Some(prov),
            });
        }

        self.hit_base_eof = true;
        let consumed_end = self.scope_len();
        let consumed_source_span =
            RelSpan::new(rel_cursor, consumed_end.saturating_sub(rel_cursor));
        if consumed_source_span.len > 0 {
            total_span = total_span.cover(consumed_source_span);
        }
        self.advance_base_to_rel_byte(consumed_end);
        self.last_rel_end = self.last_rel_end.max(consumed_end);
        Err((
            consumed_source_span,
            crate::parse::core::lexer::OpaqueScanFailure::UnterminatedByte {
                target,
                span: total_span,
            },
        ))
    }

    fn scan_verb_from_splice(
        &mut self,
        allow_star: bool,
        rel_cursor: u32,
    ) -> Result<OpaqueScanMatch, (RelSpan, crate::parse::core::lexer::OpaqueScanFailure)> {
        use crate::parse::core::lexer::OpaqueScanFailure;

        let (first_va, first_def) = self.pop_front_virtual_atom().unwrap();
        let mut total_span = first_va.origin_span;
        let mut cur_opt = Some((first_va, 0usize, first_def));
        let mut starred = false;

        if allow_star
            && let Some((ref va, ref mut off, _)) = cur_opt
            && va.text.as_str()[*off..].starts_with('*')
        {
            let after_star_byte = if *off + 1 < va.text.as_str().len() {
                va.text.as_str().as_bytes().get(*off + 1).copied()
            } else if let Some(next_view) = self.peek_nth(0, true) {
                next_view.text.as_bytes().first().copied()
            } else if self.has_isolated_fence() {
                None
            } else {
                self.source_backing
                    .as_str()
                    .as_bytes()
                    .get(rel_cursor as usize)
                    .copied()
            };
            if after_star_byte.is_some_and(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n')) {
                starred = true;
                *off += 1;
                if *off >= va.text.as_str().len() {
                    cur_opt = self
                        .pop_front_virtual_atom()
                        .map(|(nva, ndef)| (nva, 0, ndef));
                }
            }
        }

        if !starred {
            while let Some((va, mut off, def_id)) = cur_opt.take() {
                let txt = va.text.as_str();
                let bytes = txt.as_bytes();
                while off < bytes.len() && matches!(bytes[off], b' ' | b'\t' | b'\r' | b'\n') {
                    off += 1;
                }
                total_span = total_span.cover(va.origin_span);
                if off < bytes.len() {
                    cur_opt = Some((va, off, def_id));
                    break;
                }
                cur_opt = self
                    .pop_front_virtual_atom()
                    .map(|(nva, ndef)| (nva, 0, ndef));
            }
        }

        let mut source_consumed_prefix = 0usize;
        let delim = if let Some((ref va, ref mut off, _)) = cur_opt {
            let txt = va.text.as_str();
            let ch = txt[*off..].chars().next().expect("non-empty virtual atom");
            total_span = total_span.cover(va.origin_span);
            *off += ch.len_utf8();
            ch
        } else if self.has_isolated_fence() {
            return Err((
                RelSpan::new(rel_cursor, 0),
                OpaqueScanFailure::MissingDelimiter {
                    at_rel: total_span.end().min(self.scope_len()),
                },
            ));
        } else {
            let src_tail = self
                .source_backing
                .as_str()
                .get(rel_cursor as usize..)
                .unwrap_or("");
            let mut ws_bytes = 0usize;
            if !starred {
                while ws_bytes < src_tail.len()
                    && matches!(src_tail.as_bytes()[ws_bytes], b' ' | b'\t' | b'\r' | b'\n')
                {
                    ws_bytes += 1;
                }
            }
            let Some(ch) = src_tail[ws_bytes..].chars().next() else {
                self.hit_base_eof = true;
                let c_end = rel_cursor
                    .saturating_add(ws_bytes as u32)
                    .min(self.scope_len());
                let c_sp = RelSpan::new(rel_cursor, c_end.saturating_sub(rel_cursor));
                self.advance_base_to_rel_byte(c_end);
                self.last_rel_end = self.last_rel_end.max(c_end);
                return Err((
                    c_sp,
                    OpaqueScanFailure::MissingDelimiter {
                        at_rel: c_end.min(self.scope_len()),
                    },
                ));
            };
            source_consumed_prefix = ws_bytes + ch.len_utf8();
            ch
        };

        let mut prov = ProvenanceBuf::new();
        let mut body_span: Option<RelSpan> = None;

        while let Some((va, start_off, def_id)) = cur_opt.take() {
            let txt = va.text.as_str();
            if start_off < txt.len() {
                total_span = total_span.cover(va.origin_span);
            }
            for (rel_off, ch) in txt[start_off..].char_indices() {
                let idx = start_off + rel_off;
                if ch == delim {
                    if idx > start_off {
                        let piece_sp = self.append_virtual_slice_to_prov(
                            &mut prov,
                            txt,
                            start_off,
                            idx,
                            va.origin_span,
                        );
                        body_span = Some(body_span.map_or(piece_sp, |acc| acc.cover(piece_sp)));
                    }
                    total_span = total_span.cover(va.origin_span);
                    let after_delim = idx + ch.len_utf8();
                    if after_delim < txt.len() {
                        self.push_virtual_remainder(&txt[after_delim..], va.origin_span, def_id);
                    }
                    let b_sp = body_span.unwrap_or_else(|| RelSpan::new(total_span.rel_start, 0));
                    return Ok(OpaqueScanMatch {
                        total_span,
                        body_span: b_sp,
                        starred,
                        consumed_source_span: RelSpan::new(rel_cursor, 0),
                        virtual_body: Some(prov),
                    });
                }
                if ch == '\n' || ch == '\r' {
                    self.push_virtual_remainder(&txt[idx..], va.origin_span, def_id);
                    return Err((
                        RelSpan::new(rel_cursor, 0),
                        OpaqueScanFailure::UnterminatedLine {
                            delim,
                            span: total_span,
                        },
                    ));
                }
            }
            if start_off < txt.len() {
                let piece_sp = self.append_virtual_slice_to_prov(
                    &mut prov,
                    txt,
                    start_off,
                    txt.len(),
                    va.origin_span,
                );
                body_span = Some(body_span.map_or(piece_sp, |acc| acc.cover(piece_sp)));
            }
            cur_opt = self
                .pop_front_virtual_atom()
                .map(|(nva, ndef)| (nva, 0, ndef));
        }

        if self.has_isolated_fence() {
            return Err((
                RelSpan::new(rel_cursor, 0),
                OpaqueScanFailure::UnterminatedLine {
                    delim,
                    span: total_span,
                },
            ));
        }

        let body_rel_start = rel_cursor.saturating_add(source_consumed_prefix as u32);
        let outcome = {
            let src_tail = self
                .source_backing
                .as_str()
                .get(rel_cursor as usize..)
                .unwrap_or("");
            let after_prefix = &src_tail[source_consumed_prefix..];
            let mut matched = None;
            let mut hit_nl_at = None;
            for (off, ch) in after_prefix.char_indices() {
                if ch == delim {
                    if off > 0 {
                        prov.push_verbatim(&after_prefix[..off], body_rel_start);
                        let src_sp = RelSpan::new(body_rel_start, off as u32);
                        body_span = Some(body_span.map_or(src_sp, |acc| acc.cover(src_sp)));
                    }
                    matched = Some(off + ch.len_utf8());
                    break;
                }
                if ch == '\n' || ch == '\r' {
                    hit_nl_at = Some(off);
                    break;
                }
            }
            match matched {
                Some(body_plus_delim_len) => Ok(body_plus_delim_len),
                None => Err((hit_nl_at, after_prefix.len())),
            }
        };

        match outcome {
            Ok(body_plus_delim_len) => {
                let consumed_len = (source_consumed_prefix + body_plus_delim_len) as u32;
                let consumed_end = rel_cursor
                    .saturating_add(consumed_len)
                    .min(self.scope_len());
                let consumed_source_span =
                    RelSpan::new(rel_cursor, consumed_end.saturating_sub(rel_cursor));
                total_span = total_span.cover(consumed_source_span);
                self.advance_base_to_rel_byte(consumed_end);
                self.last_rel_end = self.last_rel_end.max(consumed_end);
                let b_sp = body_span.unwrap_or_else(|| RelSpan::new(body_rel_start, 0));
                Ok(OpaqueScanMatch {
                    total_span,
                    body_span: b_sp,
                    starred,
                    consumed_source_span,
                    virtual_body: Some(prov),
                })
            }
            Err((nl_pos, tail_len)) => {
                if nl_pos.is_none() {
                    self.hit_base_eof = true;
                }
                let line_end = nl_pos.unwrap_or(tail_len);
                let consumed_len = (source_consumed_prefix + line_end) as u32;
                let consumed_end = rel_cursor
                    .saturating_add(consumed_len)
                    .min(self.scope_len());
                let consumed_source_span =
                    RelSpan::new(rel_cursor, consumed_end.saturating_sub(rel_cursor));
                if consumed_source_span.len > 0 {
                    total_span = total_span.cover(consumed_source_span);
                }
                self.advance_base_to_rel_byte(consumed_end);
                self.last_rel_end = self.last_rel_end.max(consumed_end);
                Err((
                    consumed_source_span,
                    OpaqueScanFailure::UnterminatedLine {
                        delim,
                        span: total_span,
                    },
                ))
            }
        }
    }

    fn advance_base_to_rel_byte(&mut self, target_rel: u32) {
        let clamped = target_rel.min(self.scope_len());
        while let Some(&a) = self.base_lookahead.front() {
            if a.span().end() <= clamped {
                self.pop_front_base();
            } else if a.rel_start < clamped {
                self.clear_base_lookahead();
                self.base_scan_rel = clamped;
                return;
            } else {
                return;
            }
        }
        if self.base_scan_rel < clamped {
            self.base_scan_rel = clamped;
        }
    }
}

#[inline]
fn utf8_step_at(bytes: &[u8], idx: usize) -> usize {
    let rem = bytes.len().saturating_sub(idx);
    if rem == 0 {
        return 0;
    }
    let b = bytes[idx];
    let ch_len = if b < 0x80 {
        1
    } else if (b & 0xE0) == 0xC0 {
        2
    } else if (b & 0xF0) == 0xE0 {
        3
    } else {
        4
    };
    ch_len.min(rem)
}

/// Provenance-preserving result of `host.scan_opaque_until(rule, role)` (`Codex #4876272197`).
///
/// Zero-alloc on direct source scans (`virtual_body == None`, borrowing directly from `CoreCursor`'s
/// source slice), while seamlessly supporting macro-expanded `SpliceFrame` arguments with exact
/// per-character / call-site provenance via [`ProvenanceBuf`].
#[derive(Clone, Debug)]
pub(crate) struct OpaqueScanMatch {
    pub(crate) total_span: RelSpan,
    pub(crate) body_span: RelSpan,
    pub(crate) starred: bool,
    pub(in crate::parse::core) consumed_source_span: RelSpan,
    pub(in crate::parse::core) virtual_body: Option<ProvenanceBuf>,
}

impl OpaqueScanMatch {
    /// Borrows the raw payload text (`0` heap allocations on direct source scans).
    #[inline]
    pub(crate) fn as_str<'a>(
        &'a self,
        host: &'a crate::parse::core::driver::Host<'_, '_>,
    ) -> &'a str {
        match &self.virtual_body {
            Some(pb) => pb.as_str(),
            None => host.slice_rel_str(self.body_span),
        }
    }

    /// Maps a byte sub-range `[rel_byte_off, rel_byte_off + byte_len)` inside `self.as_str(host)`
    /// back to its exact source [`RelSpan`] (1-to-1 source bytes OR macro parameter / call-site span).
    #[inline]
    pub(crate) fn map_body_subspan(&self, rel_byte_off: u32, byte_len: u32) -> RelSpan {
        match &self.virtual_body {
            Some(pb) => pb.map_span(rel_byte_off, byte_len, self.body_span),
            None => RelSpan::new(
                self.body_span.rel_start.saturating_add(rel_byte_off),
                byte_len,
            ),
        }
    }

    /// Converts this opaque scan payload into a [`ProvenanceBuf`] ready for `into_splice_frame(...)`.
    pub(crate) fn into_provenance_buf(
        self,
        host: &crate::parse::core::driver::Host<'_, '_>,
    ) -> ProvenanceBuf {
        match self.virtual_body {
            Some(pb) => pb,
            None => {
                let mut pb = ProvenanceBuf::new();
                pb.push_verbatim(host.slice_rel_str(self.body_span), self.body_span.rel_start);
                pb
            }
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::parse::core) enum ConsumedAtom {
    Source(LexAtom),
    Virtual(VirtualAtom),
}
