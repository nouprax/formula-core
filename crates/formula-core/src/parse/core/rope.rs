//! Persistent 4-metric UTF-8 `TextRope` ($B = 16..32$, `<= 1024`-byte leaves).
//!
//! Guarantees (`INV-7`):
//! - $O(1)$ snapshot cloning via `Arc::clone`.
//! - $O(\log N + |\text{insert}|)$ local edits across prefix, middle, and suffix without
//!   full-buffer `memmove`.
//! - $O(\log N)$ bidirectional `(line, col) <-> byte_offset` conversion for all three
//!   [`CodeUnit`]s (`Utf8`, `Utf16`, `Utf32`) directly on 16-byte internal [`TextSummary`]
//!   aggregates (`scalar_len` distinguishes 4-byte supplementary scalars from pairs of
//!   2-byte BMP scalars without scanning leaves!).
//! - Iterative $O(1)$-machine-stack `Drop`.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use crate::parse::notice::CodeUnit;

const MIN_LEAF_BYTES: usize = 512;
const MAX_LEAF_BYTES: usize = 1024;
const MAX_BRANCH: usize = 32;
const MIN_BRANCH: usize = 16;

/// 16-byte associative 4-metric text summary stored at every `TextRope` node.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TextSummary {
    pub(crate) byte_len: u32,
    pub(crate) utf16_len: u32,
    pub(crate) scalar_len: u32,
    pub(crate) line_breaks: u32,
}

impl TextSummary {
    pub(crate) const ZERO: Self = Self {
        byte_len: 0,
        utf16_len: 0,
        scalar_len: 0,
        line_breaks: 0,
    };

    #[inline]
    pub(crate) fn of_str(s: &str) -> Self {
        let mut utf16 = 0u32;
        let mut scalars = 0u32;
        let mut lines = 0u32;
        let mut chars = s.chars().peekable();
        while let Some(ch) = chars.next() {
            utf16 += ch.len_utf16() as u32;
            scalars += 1;
            if ch == '\n' {
                lines += 1;
            } else if ch == '\r' {
                lines += 1;
                if chars.peek() == Some(&'\n') {
                    let _ = chars.next();
                    utf16 += 1;
                    scalars += 1;
                }
            }
        }
        Self {
            byte_len: s.len() as u32,
            utf16_len: utf16,
            scalar_len: scalars,
            line_breaks: lines,
        }
    }

    #[inline]
    pub(crate) const fn add(self, rhs: Self) -> Self {
        Self {
            byte_len: self.byte_len.saturating_add(rhs.byte_len),
            utf16_len: self.utf16_len.saturating_add(rhs.utf16_len),
            scalar_len: self.scalar_len.saturating_add(rhs.scalar_len),
            line_breaks: self.line_breaks.saturating_add(rhs.line_breaks),
        }
    }
}

#[derive(Clone, Debug)]
enum RopeNode {
    Leaf {
        summary: TextSummary,
        text: Arc<str>,
    },
    Internal {
        summary: TextSummary,
        height: u8,
        children: Vec<Arc<RopeNode>>,
    },
}

impl RopeNode {
    #[inline]
    fn summary(&self) -> TextSummary {
        match self {
            Self::Leaf { summary, .. } | Self::Internal { summary, .. } => *summary,
        }
    }

    #[inline]
    fn height(&self) -> u8 {
        match self {
            Self::Leaf { .. } => 0,
            Self::Internal { height, .. } => *height,
        }
    }

    fn leaf(s: &str) -> Arc<Self> {
        Arc::new(Self::Leaf {
            summary: TextSummary::of_str(s),
            text: Arc::from(s),
        })
    }

    fn internal(children: Vec<Arc<Self>>) -> Arc<Self> {
        debug_assert!(!children.is_empty() && children.len() <= MAX_BRANCH);
        let mut sum = TextSummary::ZERO;
        let mut h = 0u8;
        for c in &children {
            sum = sum.add(c.summary());
            h = h.max(c.height());
        }
        Arc::new(Self::Internal {
            summary: sum,
            height: h.saturating_add(1),
            children,
        })
    }
}

impl Drop for RopeNode {
    fn drop(&mut self) {
        let Self::Internal { children, .. } = self else {
            return;
        };
        let mut worklist: Vec<Vec<Arc<RopeNode>>> = vec![std::mem::take(children)];
        while let Some(batch) = worklist.pop() {
            for child_arc in batch {
                if let Ok(mut owned) = Arc::try_unwrap(child_arc)
                    && let Self::Internal {
                        children: sub_children,
                        ..
                    } = &mut owned
                    && !sub_children.is_empty()
                {
                    worklist.push(std::mem::take(sub_children));
                }
            }
        }
    }
}

/// Persistent `Arc`-shared 4-metric UTF-8 B-tree rope.
#[derive(Clone, Debug)]
pub(crate) struct TextRope {
    root: Arc<RopeNode>,
}

impl Default for TextRope {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for TextRope {
    fn eq(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.root, &other.root) {
            return true;
        }
        if self.summary() != other.summary() {
            return false;
        }
        // Stream comparison across leaf chunks with zero heap String allocation!
        let mut it_a = self.chunks_in_range(0..self.byte_len());
        let mut it_b = other.chunks_in_range(0..other.byte_len());
        let mut rem_a = "";
        let mut rem_b = "";
        loop {
            if rem_a.is_empty() {
                match it_a.next() {
                    Some(s) => rem_a = s,
                    None => return rem_b.is_empty() && it_b.next().is_none(),
                }
            }
            if rem_b.is_empty() {
                match it_b.next() {
                    Some(s) => rem_b = s,
                    None => return false,
                }
            }
            let n = rem_a.len().min(rem_b.len());
            if rem_a.as_bytes()[..n] != rem_b.as_bytes()[..n] {
                return false;
            }
            rem_a = &rem_a[n..];
            rem_b = &rem_b[n..];
        }
    }
}

impl Eq for TextRope {}

impl fmt::Display for TextRope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for chunk in self.chunks_in_range(0..self.byte_len()) {
            f.write_str(chunk)?;
        }
        Ok(())
    }
}

impl TextRope {
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            root: RopeNode::leaf(""),
        }
    }

    pub(crate) fn from_str_slice(src: &str) -> Self {
        if src.is_empty() {
            return Self::new();
        }
        let leaves = split_str_into_leaves(src);
        Self {
            root: build_balanced_from_nodes(leaves),
        }
    }

    #[inline]
    pub(crate) fn summary(&self) -> TextSummary {
        self.root.summary()
    }

    #[inline]
    pub(crate) fn byte_len(&self) -> u32 {
        self.root.summary().byte_len
    }

    #[inline]
    pub(crate) fn utf16_len(&self) -> u32 {
        self.root.summary().utf16_len
    }

    #[inline]
    pub(crate) fn scalar_len(&self) -> u32 {
        self.root.summary().scalar_len
    }

    #[inline]
    pub(crate) fn line_count(&self) -> u32 {
        self.root.summary().line_breaks.saturating_add(1)
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.byte_len() == 0
    }

    /// Returns a `Cow::Borrowed(&str)` in $O(\log N)$ when `range` lies inside a single leaf
    /// (`<= 1024` bytes), allocating a `String` only when crossing leaf boundaries.
    pub(crate) fn slice_to_cow(&self, range: Range<u32>) -> Cow<'_, str> {
        let start = range.start.min(self.byte_len());
        let end = range.end.min(self.byte_len()).max(start);
        if start == end {
            return Cow::Borrowed("");
        }
        // Fast single-leaf descent:
        let mut cur = self.root.as_ref();
        let mut rel_s = start;
        let len = end - start;
        'descend: loop {
            match cur {
                RopeNode::Leaf { text, .. } => {
                    return Cow::Borrowed(&text[rel_s as usize..(rel_s + len) as usize]);
                }
                RopeNode::Internal { children, .. } => {
                    let mut acc = 0u32;
                    for child in children {
                        let c_len = child.summary().byte_len;
                        if rel_s < acc + c_len {
                            if rel_s + len <= acc + c_len {
                                cur = child.as_ref();
                                rel_s -= acc;
                                continue 'descend;
                            }
                            break 'descend;
                        }
                        acc += c_len;
                    }
                    break 'descend;
                }
            }
        }
        let mut out = String::with_capacity(len as usize);
        for chunk in self.chunks_in_range(start..end) {
            out.push_str(chunk);
        }
        Cow::Owned(out)
    }

    /// Yields borrowed `&str` leaf slices covering `range` in $O(\log N + k)$ with zero string copies.
    pub(crate) fn chunks_in_range(&self, range: Range<u32>) -> RopeChunks<'_> {
        let total = self.byte_len();
        let start = range.start.min(total);
        let end = range.end.min(total).max(start);
        let mut stack = Vec::new();
        if start < end {
            stack.push((self.root.as_ref(), 0u32));
        }
        RopeChunks { start, end, stack }
    }

    pub(crate) fn byte_at(&self, byte_idx: u32) -> Option<u8> {
        if byte_idx >= self.byte_len() {
            return None;
        }
        let mut cur = self.root.as_ref();
        let mut rel = byte_idx;
        loop {
            match cur {
                RopeNode::Leaf { text, .. } => return text.as_bytes().get(rel as usize).copied(),
                RopeNode::Internal { children, .. } => {
                    let mut acc = 0u32;
                    for child in children {
                        let c_len = child.summary().byte_len;
                        if rel < acc + c_len {
                            rel -= acc;
                            cur = child.as_ref();
                            break;
                        }
                        acc += c_len;
                    }
                }
            }
        }
    }

    /// Returns a new persistent `TextRope` with byte range `delete` replaced by `insert`
    /// in $O(\log N + |\text{insert}|)$ (`INV-7`), preserving the structural invariant that
    /// no `\r\n` pair is ever split across two adjacent leaves.
    ///
    /// Panics if `delete.start` or `delete.end` is not on a valid UTF-8 character boundary.
    pub(crate) fn edit(&self, delete: Range<u32>, insert: &str) -> Self {
        let total = self.byte_len();
        assert!(
            delete.start <= delete.end && delete.end <= total,
            "TextRope::edit range {delete:?} out of bounds (len={total})"
        );
        if delete.start == delete.end && insert.is_empty() {
            return self.clone();
        }
        let pull_left_cr = delete.start > 0 && self.byte_at(delete.start - 1) == Some(b'\r');
        let pull_right_lf = delete.end < total && self.byte_at(delete.end) == Some(b'\n');
        let eff_start = if pull_left_cr {
            delete.start - 1
        } else {
            delete.start
        };
        let eff_end = if pull_right_lf {
            delete.end + 1
        } else {
            delete.end
        };

        let left = prefix_tree(&self.root, eff_start);
        let right = suffix_tree(&self.root, eff_end);
        let mid = if !pull_left_cr && !pull_right_lf {
            if insert.is_empty() {
                None
            } else {
                Some(build_balanced_from_nodes(split_str_into_leaves(insert)))
            }
        } else {
            let mut mid_buf = String::with_capacity(insert.len() + 2);
            if pull_left_cr {
                mid_buf.push('\r');
            }
            mid_buf.push_str(insert);
            if pull_right_lf {
                mid_buf.push('\n');
            }
            Some(build_balanced_from_nodes(split_str_into_leaves(&mid_buf)))
        };
        let joined = join_opt(join_opt(left, mid), right);
        Self {
            root: joined.unwrap_or_else(|| RopeNode::leaf("")),
        }
    }

    /// Converts a UTF-8 `byte_offset` into 0-indexed `(line, column)` under `unit` (`Utf8`,
    /// `Utf16`, or `Utf32`) in **$O(\log N)$** using 4-metric internal summaries (LSP 3.17
    /// line terminators: `\n`, `\r\n`, and standalone `\r`).
    pub(crate) fn byte_to_line_col(&self, byte_offset: u32, unit: CodeUnit) -> (u32, u32) {
        let target = byte_offset.min(self.byte_len());
        let mut cur = self.root.as_ref();
        let mut cur_base = 0u32;
        let mut lines_before = 0u32;
        let mut col_since_last_nl = MetricAcc::ZERO;

        loop {
            match cur {
                RopeNode::Leaf { text, .. } => {
                    let rel = (target - cur_base) as usize;
                    let prefix = &text[..rel];
                    let next_is_lf = text.as_bytes().get(rel) == Some(&b'\n');
                    // If `target` sits right between `\r` and `\n` of `\r\n`, that `\r` has not yet
                    // completed the `\r\n` terminator!
                    let scan_slice = if next_is_lf && prefix.ends_with('\r') {
                        &prefix[..prefix.len() - 1]
                    } else {
                        prefix
                    };
                    if let Some((breaks, last_end)) = count_line_breaks_and_last_end(scan_slice) {
                        lines_before += breaks;
                        col_since_last_nl = MetricAcc::of_str(&prefix[last_end..]);
                    } else {
                        col_since_last_nl = col_since_last_nl.add_str(prefix);
                    }
                    return (lines_before, col_since_last_nl.in_unit(unit));
                }
                RopeNode::Internal { children, .. } => {
                    let mut chosen = None;
                    for child in children {
                        let sum = child.summary();
                        if cur_base + sum.byte_len < target {
                            lines_before += sum.line_breaks;
                            if sum.line_breaks > 0 {
                                col_since_last_nl = tail_after_last_newline(child.as_ref());
                            } else {
                                col_since_last_nl = col_since_last_nl.add_summary(sum);
                            }
                            cur_base += sum.byte_len;
                        } else {
                            chosen = Some(child.as_ref());
                            break;
                        }
                    }
                    match chosen {
                        Some(next) => cur = next,
                        None => return (lines_before, col_since_last_nl.in_unit(unit)),
                    }
                }
            }
        }
    }

    /// Converts 0-indexed `(line, column)` in `unit` (`Utf8`, `Utf16`, `Utf32`) back to a
    /// clamped UTF-8 byte offset in **$O(\log N)$** (LSP 3.17 `\n`, `\r\n`, `\r`).
    pub(crate) fn line_col_to_byte(&self, line: u32, col: u32, unit: CodeUnit) -> u32 {
        let line_start = if line == 0 {
            0
        } else {
            match nth_newline_end_byte(self.root.as_ref(), line) {
                Some(off) => off,
                None => return self.byte_len(),
            }
        };
        if col == 0 {
            return line_start;
        }
        advance_col_from_byte(self.root.as_ref(), line_start, col, unit)
    }
}

/// Counts LSP 3.17 line breaks (`\r\n`, `\n`, standalone `\r`) in `s`, returning
/// `Some((break_count, byte_offset_after_last_break))` when `break_count > 0`.
fn count_line_breaks_and_last_end(s: &str) -> Option<(u32, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut count = 0u32;
    let mut last_end = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            count += 1;
            i += 1;
            last_end = i;
        } else if bytes[i] == b'\r' {
            count += 1;
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 2;
            } else {
                i += 1;
            }
            last_end = i;
        } else {
            i += 1;
        }
    }
    (count > 0).then_some((count, last_end))
}

#[derive(Copy, Clone, Default)]
struct MetricAcc {
    bytes: u32,
    utf16: u32,
    scalars: u32,
}

impl MetricAcc {
    const ZERO: Self = Self {
        bytes: 0,
        utf16: 0,
        scalars: 0,
    };

    #[inline]
    fn of_str(s: &str) -> Self {
        let sum = TextSummary::of_str(s);
        Self {
            bytes: sum.byte_len,
            utf16: sum.utf16_len,
            scalars: sum.scalar_len,
        }
    }

    #[inline]
    const fn add_summary(self, sum: TextSummary) -> Self {
        Self {
            bytes: self.bytes + sum.byte_len,
            utf16: self.utf16 + sum.utf16_len,
            scalars: self.scalars + sum.scalar_len,
        }
    }

    #[inline]
    fn add_str(self, s: &str) -> Self {
        self.add_summary(TextSummary::of_str(s))
    }

    #[inline]
    const fn in_unit(self, unit: CodeUnit) -> u32 {
        match unit {
            CodeUnit::Utf8 => self.bytes,
            CodeUnit::Utf16 => self.utf16,
            CodeUnit::Utf32 => self.scalars,
        }
    }
}

/// Computes the metric width after the last line break (`\r\n`, `\n`, `\r`) in `node` in $O(\text{height})$.
fn tail_after_last_newline(mut node: &RopeNode) -> MetricAcc {
    let mut tail = MetricAcc::ZERO;
    loop {
        match node {
            RopeNode::Leaf { text, .. } => {
                let after = match count_line_breaks_and_last_end(text) {
                    Some((_, end_pos)) => &text[end_pos..],
                    None => text.as_ref(),
                };
                return MetricAcc::of_str(after).add_summary(TextSummary {
                    byte_len: tail.bytes,
                    utf16_len: tail.utf16,
                    scalar_len: tail.scalars,
                    line_breaks: 0,
                });
            }
            RopeNode::Internal { children, .. } => {
                let mut found = None;
                for child in children.iter().rev() {
                    let sum = child.summary();
                    if sum.line_breaks > 0 {
                        found = Some(child.as_ref());
                        break;
                    }
                    tail = tail.add_summary(sum);
                }
                match found {
                    Some(c) => node = c,
                    None => return tail,
                }
            }
        }
    }
}

/// Finds the byte offset immediately after the `rem_newlines`-th (1-indexed) line break in `node` in $O(\log N)$.
fn nth_newline_end_byte(mut node: &RopeNode, mut rem_newlines: u32) -> Option<u32> {
    if node.summary().line_breaks < rem_newlines {
        return None;
    }
    let mut base = 0u32;
    loop {
        match node {
            RopeNode::Leaf { text, .. } => {
                let bytes = text.as_bytes();
                let mut i = 0usize;
                while i < bytes.len() {
                    if bytes[i] == b'\n' {
                        rem_newlines -= 1;
                        i += 1;
                        if rem_newlines == 0 {
                            return Some(base + (i as u32));
                        }
                    } else if bytes[i] == b'\r' {
                        rem_newlines -= 1;
                        if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                            i += 2;
                        } else {
                            i += 1;
                        }
                        if rem_newlines == 0 {
                            return Some(base + (i as u32));
                        }
                    } else {
                        i += 1;
                    }
                }
                return None;
            }
            RopeNode::Internal { children, .. } => {
                for child in children {
                    let sum = child.summary();
                    if sum.line_breaks < rem_newlines {
                        rem_newlines -= sum.line_breaks;
                        base += sum.byte_len;
                    } else {
                        node = child.as_ref();
                        break;
                    }
                }
            }
        }
    }
}

/// Advances up to `rem_col` units in `unit` starting at `start_byte`, stopping at `\r`, `\n`, or EOF,
/// skipping whole subtrees in $O(\log N)$ whenever a subtree contains zero line breaks and fits within `rem_col`!
fn advance_col_from_byte(
    root: &RopeNode,
    start_byte: u32,
    mut rem_col: u32,
    unit: CodeUnit,
) -> u32 {
    let unit_len = |sum: TextSummary| match unit {
        CodeUnit::Utf8 => sum.byte_len,
        CodeUnit::Utf16 => sum.utf16_len,
        CodeUnit::Utf32 => sum.scalar_len,
    };
    let mut stack: Vec<(&RopeNode, u32)> = vec![(root, 0)];
    let mut cur_byte = start_byte;

    while let Some((node, base)) = stack.pop() {
        let sum = node.summary();
        let node_end = base + sum.byte_len;
        if node_end <= cur_byte {
            continue;
        }
        // Subtree skip fast-path: starts at `cur_byte`, zero line breaks, and total units <= `rem_col`!
        if base == cur_byte && sum.line_breaks == 0 {
            let u = unit_len(sum);
            if u < rem_col {
                rem_col -= u;
                cur_byte = node_end;
                continue;
            }
            if u == rem_col {
                return node_end;
            }
        }
        match node {
            RopeNode::Leaf { text, .. } => {
                let rel = (cur_byte - base) as usize;
                for (off, ch) in text[rel..].char_indices() {
                    if ch == '\n' || ch == '\r' || rem_col == 0 {
                        return cur_byte + (off as u32);
                    }
                    let step = match unit {
                        CodeUnit::Utf8 => ch.len_utf8() as u32,
                        CodeUnit::Utf16 => ch.len_utf16() as u32,
                        CodeUnit::Utf32 => 1,
                    };
                    if step > rem_col {
                        return cur_byte + (off as u32);
                    }
                    rem_col -= step;
                    if rem_col == 0 {
                        return cur_byte + (off as u32) + (ch.len_utf8() as u32);
                    }
                }
                cur_byte = node_end;
            }
            RopeNode::Internal { children, .. } => {
                let mut child_base = node_end;
                for child in children.iter().rev() {
                    child_base -= child.summary().byte_len;
                    if child_base + child.summary().byte_len > cur_byte {
                        stack.push((child.as_ref(), child_base));
                    }
                }
            }
        }
    }
    cur_byte
}

/// Iterator over borrowed `&str` leaf slices in a [`TextRope`] byte range.
#[derive(Debug)]
pub(crate) struct RopeChunks<'a> {
    start: u32,
    end: u32,
    stack: Vec<(&'a RopeNode, u32)>,
}

impl<'a> Iterator for RopeChunks<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some((node, base)) = self.stack.pop() {
            let len = node.summary().byte_len;
            let node_end = base + len;
            if node_end <= self.start || base >= self.end {
                continue;
            }
            match node {
                RopeNode::Leaf { text, .. } => {
                    let s = self.start.saturating_sub(base) as usize;
                    let e = (self.end.min(node_end) - base) as usize;
                    if s < e {
                        return Some(&text[s..e]);
                    }
                }
                RopeNode::Internal { children, .. } => {
                    let mut child_base = node_end;
                    for child in children.iter().rev() {
                        child_base -= child.summary().byte_len;
                        if child_base < self.end
                            && child_base + child.summary().byte_len > self.start
                        {
                            self.stack.push((child.as_ref(), child_base));
                        }
                    }
                }
            }
        }
        None
    }
}

// ============================================================================
// Persistent B-Tree Split, Join & Rebalance Helpers ($B = 16..32$)
// ============================================================================

fn split_str_into_leaves(mut src: &str) -> Vec<Arc<RopeNode>> {
    let mut out = Vec::with_capacity(src.len() / MIN_LEAF_BYTES + 1);
    while !src.is_empty() {
        if src.len() <= MAX_LEAF_BYTES {
            out.push(RopeNode::leaf(src));
            break;
        }
        // Prefer splitting right after a newline in `[MIN_LEAF_BYTES..=MAX_LEAF_BYTES]`, else
        // floor to a valid UTF-8 char boundary at `MAX_LEAF_BYTES`, and NEVER split `\r\n`!
        let mut cut = floor_char_boundary(src, MAX_LEAF_BYTES);
        let min_cut = floor_char_boundary(src, MIN_LEAF_BYTES);
        if min_cut < cut
            && let Some(nl_rel) = src[min_cut..cut].rfind(['\n', '\r'])
        {
            let cand = min_cut + nl_rel + 1;
            cut = if cand < src.len()
                && src.as_bytes()[cand - 1] == b'\r'
                && src.as_bytes()[cand] == b'\n'
            {
                cand + 1
            } else {
                cand
            };
        }
        if cut > 0
            && cut < src.len()
            && src.as_bytes()[cut - 1] == b'\r'
            && src.as_bytes()[cut] == b'\n'
        {
            cut -= 1;
        }
        out.push(RopeNode::leaf(&src[..cut]));
        src = &src[cut..];
    }
    out
}

#[inline]
fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn build_balanced_from_nodes(mut level: Vec<Arc<RopeNode>>) -> Arc<RopeNode> {
    if level.is_empty() {
        return RopeNode::leaf("");
    }
    while level.len() > 1 {
        level = pack_parent_level(level);
    }
    level.pop().unwrap()
}

fn pack_parent_level(nodes: Vec<Arc<RopeNode>>) -> Vec<Arc<RopeNode>> {
    let n = nodes.len();
    if n <= MAX_BRANCH {
        return vec![RopeNode::internal(nodes)];
    }
    let mut parents = Vec::with_capacity(n.div_ceil(MAX_BRANCH));
    let mut idx = 0;
    while idx < n {
        let rem = n - idx;
        let take = if rem > MAX_BRANCH && rem < MAX_BRANCH + MIN_BRANCH {
            rem / 2
        } else {
            rem.min(MAX_BRANCH)
        };
        parents.push(RopeNode::internal(nodes[idx..idx + take].to_vec()));
        idx += take;
    }
    parents
}

fn prefix_tree(node: &Arc<RopeNode>, byte_len: u32) -> Option<Arc<RopeNode>> {
    if byte_len == 0 {
        return None;
    }
    let total = node.summary().byte_len;
    if byte_len >= total {
        return Some(Arc::clone(node));
    }
    match node.as_ref() {
        RopeNode::Leaf { text, .. } => {
            let cut = byte_len as usize;
            assert!(
                text.is_char_boundary(cut),
                "TextRope split at non-UTF-8 char boundary {cut}"
            );
            Some(RopeNode::leaf(&text[..cut]))
        }
        RopeNode::Internal { children, .. } => {
            let mut acc = 0u32;
            let mut result: Option<Arc<RopeNode>> = None;
            let mut kept: Vec<Arc<RopeNode>> = Vec::new();
            for child in children {
                let c_len = child.summary().byte_len;
                if acc + c_len <= byte_len {
                    kept.push(Arc::clone(child));
                    acc += c_len;
                    if acc == byte_len {
                        break;
                    }
                } else {
                    if !kept.is_empty() {
                        result = Some(if kept.len() == 1 {
                            kept.pop().unwrap()
                        } else {
                            RopeNode::internal(std::mem::take(&mut kept))
                        });
                    }
                    let sub = prefix_tree(child, byte_len - acc);
                    return join_opt(result, sub);
                }
            }
            if kept.is_empty() {
                result
            } else if kept.len() == 1 {
                Some(kept.pop().unwrap())
            } else {
                Some(RopeNode::internal(kept))
            }
        }
    }
}

fn suffix_tree(node: &Arc<RopeNode>, start_byte: u32) -> Option<Arc<RopeNode>> {
    let total = node.summary().byte_len;
    if start_byte >= total {
        return None;
    }
    if start_byte == 0 {
        return Some(Arc::clone(node));
    }
    match node.as_ref() {
        RopeNode::Leaf { text, .. } => {
            let cut = start_byte as usize;
            assert!(
                text.is_char_boundary(cut),
                "TextRope split at non-UTF-8 char boundary {cut}"
            );
            Some(RopeNode::leaf(&text[cut..]))
        }
        RopeNode::Internal { children, .. } => {
            let mut acc = 0u32;
            let mut split_head: Option<Arc<RopeNode>> = None;
            let mut rest: Vec<Arc<RopeNode>> = Vec::new();
            let mut past = false;
            for child in children {
                let c_len = child.summary().byte_len;
                if past {
                    rest.push(Arc::clone(child));
                } else if acc + c_len <= start_byte {
                    acc += c_len;
                    if acc == start_byte {
                        past = true;
                    }
                } else {
                    split_head = suffix_tree(child, start_byte - acc);
                    past = true;
                }
            }
            let tail = if rest.is_empty() {
                None
            } else if rest.len() == 1 {
                Some(rest.pop().unwrap())
            } else {
                Some(RopeNode::internal(rest))
            };
            join_opt(split_head, tail)
        }
    }
}

fn join_opt(left: Option<Arc<RopeNode>>, right: Option<Arc<RopeNode>>) -> Option<Arc<RopeNode>> {
    match (left, right) {
        (None, r) => r,
        (l, None) => l,
        (Some(l), Some(r)) => Some(join_trees(l, r)),
    }
}

fn join_trees(left: Arc<RopeNode>, right: Arc<RopeNode>) -> Arc<RopeNode> {
    if left.summary().byte_len == 0 {
        return right;
    }
    if right.summary().byte_len == 0 {
        return left;
    }
    // Coalesce two adjacent tiny leaves (`<= MAX_LEAF_BYTES` combined) to prevent fragmentation!
    if let (
        RopeNode::Leaf {
            text: tl,
            summary: sl,
        },
        RopeNode::Leaf {
            text: tr,
            summary: sr,
        },
    ) = (left.as_ref(), right.as_ref())
        && (sl.byte_len as usize) + (sr.byte_len as usize) <= MAX_LEAF_BYTES
    {
        let mut merged = String::with_capacity((sl.byte_len + sr.byte_len) as usize);
        merged.push_str(tl);
        merged.push_str(tr);
        return RopeNode::leaf(&merged);
    }

    let hl = left.height();
    let hr = right.height();
    if hl == hr {
        return merge_same_height(left, right);
    }
    if hl > hr {
        let RopeNode::Internal { children, .. } = left.as_ref() else {
            return RopeNode::internal(vec![left, right]);
        };
        let mut next_children = children[..children.len() - 1].to_vec();
        let merged_tail = join_trees(Arc::clone(children.last().unwrap()), right);
        if merged_tail.height() == hl {
            if let RopeNode::Internal {
                children: tail_kids,
                ..
            } = merged_tail.as_ref()
            {
                next_children.extend(tail_kids.iter().cloned());
            } else {
                next_children.push(merged_tail);
            }
        } else {
            next_children.push(merged_tail);
        }
        let packed = pack_parent_level(next_children);
        if packed.len() == 1 {
            packed.into_iter().next().unwrap()
        } else {
            RopeNode::internal(packed)
        }
    } else {
        let RopeNode::Internal { children, .. } = right.as_ref() else {
            return RopeNode::internal(vec![left, right]);
        };
        let merged_head = join_trees(left, Arc::clone(&children[0]));
        let mut next_children = Vec::with_capacity(children.len() + 2);
        if merged_head.height() == hr {
            if let RopeNode::Internal {
                children: head_kids,
                ..
            } = merged_head.as_ref()
            {
                next_children.extend(head_kids.iter().cloned());
            } else {
                next_children.push(merged_head);
            }
        } else {
            next_children.push(merged_head);
        }
        next_children.extend(children[1..].iter().cloned());
        let packed = pack_parent_level(next_children);
        if packed.len() == 1 {
            packed.into_iter().next().unwrap()
        } else {
            RopeNode::internal(packed)
        }
    }
}

fn merge_same_height(left: Arc<RopeNode>, right: Arc<RopeNode>) -> Arc<RopeNode> {
    if let (RopeNode::Internal { children: cl, .. }, RopeNode::Internal { children: cr, .. }) =
        (left.as_ref(), right.as_ref())
        && cl.len() + cr.len() <= MAX_BRANCH
    {
        let mut combined = Vec::with_capacity(cl.len() + cr.len());
        combined.extend(cl.iter().cloned());
        combined.extend(cr.iter().cloned());
        return RopeNode::internal(combined);
    }
    RopeNode::internal(vec![left, right])
}
