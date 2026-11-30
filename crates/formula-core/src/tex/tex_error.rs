//! MathJax's `TexError.ts`: an error with MathJax's id and message.

use std::fmt;

use crate::tex::regexp::re;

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

/// `TexError.processString`: `%n` and `%{n}` replaced by the n-th
/// argument (nothing if there is none: `join` writes `undefined` as
/// nothing), `%c` by `c` for any other character. `%{name:%n|...}` (a
/// plural form) is kept, with its `%`, as MathJax keeps it.
fn process_string(message: &str, args: &[&str]) -> String {
    let arg = |n: &str| -> &str {
        n.parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| args.get(n))
            .copied()
            .unwrap_or_default()
    };
    let parts = re!(
        r"%(\d+|\{\d+\}|\{[a-z]+:%\d+(?:\|(?:%\{\d+\}|%.|[^}])*)+\}|.)",
        "g"
    )
    .split(message);
    let mut out = String::new();
    for (i, part) in parts.into_iter().enumerate() {
        // The pattern's group: what follows each `%`, between the text.
        if i % 2 == 0 {
            out.push_str(part);
        } else if part.starts_with(|c: char| c.is_ascii_digit()) {
            out.push_str(arg(part));
        } else if let Some(c) = part.strip_prefix('{') {
            // JavaScript compares the strings: `c >= '0' && c <= '9'`.
            if ("0"..="9").contains(&c) {
                out.push_str(arg(&c[..c.len() - 1]));
            } else if re!(r"^\{([a-z]+):%(\d+)\|(.*)\}$").test(part) {
                out.push('%');
                out.push_str(part);
            } else {
                out.push_str(part);
            }
        } else {
            out.push_str(part);
        }
    }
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
        // A plural form is kept whole, with its `%`.
        let e = TexError::new("X", "%1 %{plural:%1|item|items}.", &["2"]);
        assert_eq!(e.message, "2 %{plural:%1|item|items}.");
    }
}
