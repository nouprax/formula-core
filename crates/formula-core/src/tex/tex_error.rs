//! MathJax's `TexError.ts`: an error with MathJax's id and message.

use std::fmt;

/// `TexError`: `id` names the error (`'MissingArgFor'`), `message` is the
/// text with its `%1`, `%2` arguments filled in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TexError {
    pub id: &'static str,
    pub message: String,
    /// Where the parser was in the formula, as a byte offset: the
    /// innermost parser's position (MathJax's errors have none).
    pub at: Option<u32>,
}

impl TexError {
    /// `new TexError(id, message, ...rest)`.
    pub(crate) fn new(id: &'static str, message: &str, args: &[&str]) -> Self {
        TexError {
            id,
            message: process_string(message, args),
            at: None,
        }
    }
}

impl fmt::Display for TexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for TexError {}

/// `TexError.processString`: replaces `%n` and `%{n}` by the n-th argument
/// (nothing if there is none: `join` writes `undefined` as nothing)
/// and `%c` by `c` for any other character. `%{name:%n|...}` (a plural
/// form) is kept, with its `%`, as MathJax keeps it.
fn process_string(message: &str, args: &[&str]) -> String {
    let arg = |n: &str| -> String {
        n.parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| args.get(n))
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    let mut out = String::new();
    let mut rest = message;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let Some(c) = rest.chars().next() else {
            out.push('%');
            break;
        };
        if c.is_ascii_digit() {
            let n = rest.chars().take_while(char::is_ascii_digit).count();
            out.push_str(&arg(&rest[..n]));
            rest = &rest[n..];
        } else if c == '{' {
            let Some(close) = rest.find('}') else {
                out.push('%');
                continue;
            };
            let inner = &rest[1..close];
            if inner.chars().all(|c| c.is_ascii_digit()) && !inner.is_empty() {
                out.push_str(&arg(inner));
                rest = &rest[close + 1..];
            } else {
                out.push('%');
            }
        } else {
            rest = &rest[c.len_utf8()..];
            out.push(c);
        }
    }
    out.push_str(rest);
    out
}

impl TexError {
    /// Sets where the error is, in the formula, if no inner parser has.
    pub(crate) fn locate(&mut self, at: u32) {
        if self.at.is_none() {
            self.at = Some(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_filled_in() {
        let e = TexError::new("MissingArgFor", "Missing argument for %1", &["\\frac"]);
        assert_eq!(e.message, "Missing argument for \\frac");
        let e = TexError::new("X", "Missing \\begin{%1} or extra \\end{%1}", &["a"]);
        assert_eq!(e.message, "Missing \\begin{a} or extra \\end{a}");
        let e = TexError::new("X", "%{1} and 100%%", &["one"]);
        assert_eq!(e.message, "one and 100%");
    }
}
