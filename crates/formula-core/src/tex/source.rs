//! A string being parsed, with where each of its bytes comes from in the
//! formula.
//!
//! MathJax parses arguments as substrings and expands macros by splicing
//! text into the string it parses; it keeps no positions (its `data-latex`
//! attributes hold source text instead). Here each byte of a parsed string
//! remembers its offset in the formula; text a macro produces takes the
//! offset where the macro was called. A node's span is thus always a span
//! of what was typed.

use std::ops::{Deref, Range};

/// A string and, for each of its bytes, the offset in the formula it comes
/// from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Source {
    text: String,
    origin: Vec<u32>,
}

impl Source {
    /// The formula itself: each byte is where it is.
    pub(crate) fn new(text: &str) -> Self {
        Source {
            text: text.to_string(),
            origin: (0..text.len() as u32).collect(),
        }
    }

    /// Text produced at `at` (a macro's expansion, text a method makes).
    pub(crate) fn synthetic(text: &str, at: u32) -> Self {
        Source {
            text: text.to_string(),
            origin: vec![at; text.len()],
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    /// The part `range` (byte offsets) of the string.
    pub(crate) fn slice(&self, range: Range<usize>) -> Source {
        Source {
            text: self.text[range.clone()].to_string(),
            origin: self.origin[range].to_vec(),
        }
    }

    /// The string from `start` on.
    pub(crate) fn slice_from(&self, start: usize) -> Source {
        self.slice(start..self.text.len())
    }

    /// `a + b`.
    pub(crate) fn concat(&self, other: &Source) -> Source {
        let mut s = self.clone();
        s.push(other);
        s
    }

    pub(crate) fn push(&mut self, other: &Source) {
        self.text.push_str(&other.text);
        self.origin.extend_from_slice(&other.origin);
    }

    /// Appends text produced at `at`.
    pub(crate) fn push_str_at(&mut self, text: &str, at: u32) {
        self.text.push_str(text);
        self.origin.extend(std::iter::repeat_n(at, text.len()));
    }

    /// The offset in the formula of byte `i` (the end of the formula for
    /// the end of the string).
    pub(crate) fn origin(&self, i: usize) -> u32 {
        match self.origin.get(i) {
            Some(&o) => o,
            None => self.origin.last().map_or(0, |&o| o + 1),
        }
    }

    /// The span in the formula of bytes `range`: from the first byte's
    /// offset to just past the last's.
    #[cfg_attr(not(test), expect(dead_code, reason = "for the AST's spans"))]
    pub(crate) fn span(&self, range: Range<usize>) -> Range<u32> {
        if range.is_empty() {
            let at = self.origin(range.start);
            return at..at;
        }
        let part = &self.origin[range.start..range.end.min(self.origin.len())];
        let start = part.iter().copied().min().unwrap_or(0);
        let end = part.iter().copied().max().map_or(start, |o| o + 1);
        start..end
    }

    /// `trim()`, keeping origins.
    pub(crate) fn trim_source(&self) -> Source {
        let start = self.text.len() - self.text.trim_start().len();
        let end = self.text.trim_end().len().max(start);
        self.slice(start..end)
    }
}

impl Deref for Source {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spliced_text_maps_to_where_it_was_made() {
        let formula = Source::new(r"\x+y");
        let expansion = Source::synthetic("ab", 0);
        let spliced = expansion.concat(&formula.slice_from(2));
        assert_eq!(spliced.as_str(), "ab+y");
        assert_eq!(spliced.span(0..2), 0..1);
        assert_eq!(spliced.span(2..4), 2..4);
        assert_eq!(spliced.span(0..4), 0..4);
    }
}
