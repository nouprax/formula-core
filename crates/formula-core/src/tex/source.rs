//! A string being parsed, with where each of its bytes comes from in the
//! formula.
//!
//! MathJax parses arguments as substrings and expands macros by splicing
//! text into the string it parses; it keeps no positions (its `data-latex`
//! attributes hold source text instead). Here each byte of a parsed string
//! remembers the span of the formula it comes from; text a macro
//! produces takes the span of the macro's call. A node's span is thus
//! always a span of what was typed.

use crate::ast::Span;
use crate::tex::regexp::{RegExp, is_js_space};
use std::ops::{Deref, Range};

/// A string and, for each of its bytes, the span of the formula it comes
/// from (its own byte, or the call of the macro that made it).
///
/// The string is `buf[start..]`: what is before `start` is room to put
/// text in front of it ([`Source::replace_front`]), spaces (so `buf` stays
/// a string) whose origins are not used.
#[derive(Debug, Clone, Default)]
pub(crate) struct Source {
    buf: String,
    origins: Vec<Span>,
    start: usize,
}

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        self.text() == other.text() && self.origins() == other.origins()
    }
}

impl Eq for Source {}

impl Source {
    /// The formula itself: each byte is where it is.
    pub(crate) fn new(text: &str) -> Self {
        Source {
            buf: text.to_string(),
            origins: (0..text.len() as u32)
                .map(|i| Span::new(i, i + 1))
                .collect(),
            start: 0,
        }
    }

    /// Text produced by the call at `at` (a macro's expansion, text a
    /// method makes).
    pub(crate) fn synthetic(text: &str, at: Span) -> Self {
        Source {
            buf: text.to_string(),
            origins: vec![at; text.len()],
            start: 0,
        }
    }

    #[inline]
    fn text(&self) -> &str {
        &self.buf[self.start..]
    }

    /// The character at byte `i`, if `i` is at one: reading a character
    /// takes one check, not one for the string and one for `i`.
    #[inline]
    pub(crate) fn char_at(&self, i: usize) -> Option<char> {
        self.buf.get(self.start + i..)?.chars().next()
    }

    fn origins(&self) -> &[Span] {
        &self.origins[self.start..]
    }

    pub(crate) fn as_str(&self) -> &str {
        self.text()
    }

    /// The part `range` (byte offsets) of the string.
    pub(crate) fn slice(&self, range: Range<usize>) -> Source {
        Source {
            buf: self.text()[range.clone()].to_string(),
            origins: self.origins()[range].to_vec(),
            start: 0,
        }
    }

    /// The string from `start` on.
    pub(crate) fn slice_from(&self, start: usize) -> Source {
        self.slice(start..self.len())
    }

    /// `text + string.slice(consumed)`, in place: the time it takes is
    /// that of writing `text` (amortized), not of copying what follows, so
    /// that a parser putting each macro's expansion in front of the rest
    /// of its string does work in step with the expansions (MathJax's
    /// `parser.string = text + parser.string.slice(parser.i)` copies the
    /// rest each time).
    pub(crate) fn replace_front(&mut self, consumed: usize, text: &Source) {
        assert!(self.is_char_boundary(consumed), "not at a character");
        let kept = self.start + consumed;
        let n = text.len();
        if n <= kept {
            // Into the room in front: what was consumed becomes room
            // (spaces, so that no character is left cut).
            let start = kept - n;
            let from = start.min(self.start);
            let mut fill = String::with_capacity(kept - from);
            fill.extend(std::iter::repeat_n(' ', start - from));
            fill.push_str(text.text());
            // The same length as it replaces: nothing after it moves.
            self.buf.replace_range(from..kept, &fill);
            self.origins[start..kept].copy_from_slice(text.origins());
            self.start = start;
            return;
        }
        // Too little room: made anew, with as much room again in front as
        // the string then has, so that the copies take time in step with
        // what was put in front.
        let rest = self.buf.len() - kept;
        let room = n + rest;
        let mut buf = String::with_capacity(room + n + rest);
        buf.extend(std::iter::repeat_n(' ', room));
        buf.push_str(text.text());
        buf.push_str(&self.buf[kept..]);
        let mut origins = Vec::with_capacity(room + n + rest);
        origins.resize(room, Span::NONE);
        origins.extend_from_slice(text.origins());
        origins.extend_from_slice(&self.origins[kept..]);
        *self = Source {
            buf,
            origins,
            start: room,
        };
    }

    /// `a + b`.
    pub(crate) fn concat(&self, other: &Source) -> Source {
        let mut s = self.clone();
        s.push(other);
        s
    }

    pub(crate) fn push(&mut self, other: &Source) {
        self.buf.push_str(other.text());
        self.origins.extend_from_slice(other.origins());
    }

    /// Appends text produced by the call at `at`.
    pub(crate) fn push_str_at(&mut self, text: &str, at: Span) {
        self.buf.push_str(text);
        self.origins.extend(std::iter::repeat_n(at, text.len()));
    }

    /// The offset in the formula of byte `i` (the end of the formula for
    /// the end of the string).
    pub(crate) fn origin(&self, i: usize) -> u32 {
        self.byte_span(i).start
    }

    /// The span byte `i` comes from (empty, at the end of the formula, for
    /// the end of the string).
    pub(crate) fn byte_span(&self, i: usize) -> Span {
        match self.origins().get(i) {
            Some(&o) => o,
            None => {
                let end = self.origins().last().map_or(0, |o| o.end);
                Span::new(end, end)
            }
        }
    }

    /// Gives the bytes made by the call `call` (those whose span starts
    /// where it does) its whole span.
    pub(crate) fn widen_from(&mut self, call: Span) {
        for o in &mut self.origins[self.start..] {
            if o.start == call.start {
                *o = o.union(call);
            }
        }
    }

    /// `replace(re, with)` (each match with the `g` flag), keeping
    /// origins: `with` is made at `at`.
    pub(crate) fn replace_re(&self, re: &RegExp, with: &str, at: Span) -> Source {
        let mut out = Source::default();
        let mut last = 0;
        for (start, end) in re.match_spans(self.text()) {
            out.push(&self.slice(last..start));
            out.push_str_at(with, at);
            last = end;
        }
        out.push(&self.slice_from(last));
        out
    }

    /// `trimSpaces` ([`trim_spaces`](super::unit_util::trim_spaces)),
    /// keeping origins: the result is a part of the string.
    pub(crate) fn trim_spaces(&self) -> Source {
        let text = self.text();
        let start = text.len() - text.trim_start_matches(is_js_space).len();
        let end = text.trim_end_matches(is_js_space).len().max(start);
        let mut out = self.slice(start..end);
        // A control space kept (`\` and the space trimmed): the space after
        // the `\` may have been another white character, so it is made.
        if super::unit_util::trim_spaces(text).len() > end - start {
            out.push_str_at(" ", self.byte_span(end));
        }
        out
    }

    /// `trim()`, keeping origins.
    pub(crate) fn trim_source(&self) -> Source {
        let text = self.text();
        let start = text.len() - text.trim_start_matches(is_js_space).len();
        let end = text.trim_end_matches(is_js_space).len().max(start);
        self.slice(start..end)
    }
}

impl Deref for Source {
    type Target = str;

    fn deref(&self) -> &str {
        self.text()
    }
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spliced_text_maps_to_where_it_was_made() {
        let formula = Source::new(r"\x+y");
        let expansion = Source::synthetic("ab", Span::new(0, 2));
        let spliced = expansion.concat(&formula.slice_from(2));
        assert_eq!(spliced.as_str(), "ab+y");
        assert_eq!(spliced.byte_span(1), Span::new(0, 2));
        assert_eq!(spliced.byte_span(3), Span::new(3, 4));
        assert_eq!(spliced.byte_span(4), Span::new(4, 4));
    }

    #[test]
    fn trimming_keeps_a_control_space_whatever_white_character_it_was() {
        for text in ["a\\ ", "a\\\u{2003} ", " a\\\u{2003}"] {
            let t = Source::new(text).trim_spaces();
            assert_eq!(
                t.as_str(),
                super::super::unit_util::trim_spaces(text),
                "{text:?}"
            );
        }
    }
}
