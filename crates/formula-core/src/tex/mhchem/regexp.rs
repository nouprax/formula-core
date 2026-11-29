//! JavaScript's `RegExp`, as far as mhchemParser's patterns and MathJax's
//! `MhchemReplacements` use it: the same syntax and semantics (those of a
//! backtracking matcher), so that their patterns are written here as they
//! are in JavaScript.
//!
//! Supported: `^`, `$` (without the `m` flag: the start and end of the
//! input), `.`, `\s`, `\d`, `\uXXXX`, escaped characters, character
//! classes with ranges and negation, capturing and `(?:...)` groups,
//! lookaheads `(?=...)` and `(?!...)`, alternation, and the quantifiers
//! `?`, `*`, `+`, `{n}`, `{n,}`, `{n,m}`, greedy or lazy (`*?`). A `{`
//! that does not start a quantifier is a literal (JavaScript's Annex B).
//! Positions are byte offsets, and `.` and classes match a character
//! (JavaScript matches UTF-16 units, which differs only for characters
//! outside the BMP).
//!
//! The patterns are compiled to Rust when the program is built, as re2c
//! compiles its patterns to C: [`super::regexps`] holds the code, made by
//! the generator of [`super::regexp_tree`] (in the tests), which checks it
//! against a matcher of the patterns' trees. Nothing is compiled or
//! interpreted while the program runs.

/// A compiled pattern.
#[derive(Debug)]
pub(crate) struct RegExp {
    /// Whether the pattern matches `input` at `i`, the groups' spans
    /// (group 0 the match's) then in `out`.
    pub(super) at: fn(&str, usize, &mut [Span]) -> bool,
    pub(super) groups: usize,
    pub(super) anchored: bool,
    /// Text every match has, at or after its start: the runs of characters
    /// of a pattern of one alternative, outside its groups.
    pub(super) required: &'static [&'static str],
}

/// A group's span, `None` where it took no part.
pub(crate) type Span = Option<(usize, usize)>;

/// More groups than any pattern has.
pub(super) const MAX_GROUPS: usize = 8;

/// The spans of a match's groups (group 0 the match's).
pub(super) type Spans = [Span; MAX_GROUPS];

/// The state of a match in generated code: the spans of the `G - 1`
/// groups (and the match's), where each open group starts, and each of
/// the `R` repetitions' count of iterations and the start of its last.
pub(super) struct St<const G: usize, const R: usize> {
    pub(super) caps: [Span; G],
    pub(super) open: [usize; G],
    pub(super) start: [usize; R],
    pub(super) count: [usize; R],
}

impl<const G: usize, const R: usize> St<G, R> {
    pub(super) const fn new() -> Self {
        St {
            caps: [None; G],
            open: [0; G],
            start: [0; R],
            count: [0; R],
        }
    }
}

/// JavaScript's `\s`: white space and line terminators.
pub(crate) fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `.`: anything but a line terminator.
pub(super) fn is_dot(c: char) -> bool {
    !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// A match: the groups' text (group 0 the whole match), `None` for those
/// that took no part.
#[derive(Debug, Clone)]
pub(crate) struct Match {
    pub groups: Vec<Option<String>>,
    pub end: usize,
}

impl Match {
    /// Group `n`'s text, `""` if it took no part.
    pub(crate) fn get(&self, n: usize) -> &str {
        self.groups.get(n).and_then(|g| g.as_deref()).unwrap_or("")
    }
}

/// A matcher: the compiled patterns, and (in the tests) the trees they
/// are compiled from. The searches are the same for both.
pub(super) trait Search {
    fn groups(&self) -> usize;
    fn anchored(&self) -> bool;
    fn required(&self) -> &'static [&'static str];
    /// Whether the pattern matches `input` at `i`, the groups' spans then
    /// in `out`.
    fn at(&self, input: &str, i: usize, out: &mut [Span]) -> bool;

    /// The last position a match in `input` may start at, `None` if there
    /// is none: no later than the last of each text every match has. (A
    /// search tries each start, and a pattern like `a(.*?)b` reads to the
    /// end of the line from each `a`: without the bound, a long input with
    /// no `b` takes time quadratic in its length.)
    fn last_start(&self, input: &str) -> Option<usize> {
        self.required().iter().try_fold(input.len(), |last, text| {
            Some(last.min(input.rfind(*text)?))
        })
    }

    /// The spans of the match starting at `i`, if any.
    fn spans_at(&self, input: &str, i: usize) -> Option<Spans> {
        let mut spans: Spans = [None; MAX_GROUPS];
        self.at(input, i, &mut spans[..=self.groups()])
            .then_some(spans)
    }

    /// The spans of the first match starting from `from` to `last`.
    fn find_from(&self, input: &str, from: usize, last: usize) -> Option<Spans> {
        if self.anchored() {
            return if from == 0 {
                self.spans_at(input, 0)
            } else {
                None
            };
        }
        let mut i = from;
        while i <= last {
            if let Some(spans) = self.spans_at(input, i) {
                return Some(spans);
            }
            let c = input[i..].chars().next()?;
            i += c.len_utf8();
        }
        None
    }

    /// The spans of the first match.
    fn find(&self, input: &str) -> Option<Spans> {
        if self.anchored() {
            return self.spans_at(input, 0);
        }
        self.find_from(input, 0, self.last_start(input)?)
    }

    /// The match of `spans`, its groups' text.
    fn to_match(&self, input: &str, spans: &Spans) -> Match {
        Match {
            groups: spans[..=self.groups()]
                .iter()
                .map(|g| g.map(|(a, b)| input[a..b].to_string()))
                .collect(),
            end: spans[0].map_or(0, |(_, end)| end),
        }
    }

    /// `input.match(re)` (without `g`): the first match.
    fn exec(&self, input: &str) -> Option<Match> {
        self.find(input).map(|spans| self.to_match(input, &spans))
    }

    /// `re.test(input)`.
    fn test(&self, input: &str) -> bool {
        self.find(input).is_some()
    }

    /// Where the first match ends.
    fn end(&self, input: &str) -> Option<usize> {
        self.find(input)
            .and_then(|spans| spans[0])
            .map(|(_, end)| end)
    }

    /// `input.replace(re, f)` with the `g` flag: each match (its spans)
    /// replaced by what `f` makes of it.
    fn replace_spans(&self, input: &str, mut f: impl FnMut(&Spans) -> String) -> String {
        let mut out = String::new();
        let mut last = 0;
        let mut from = 0;
        let last_start = self.last_start(input);
        while from <= input.len() {
            let Some(spans) = last_start.and_then(|l| self.find_from(input, from, l)) else {
                break;
            };
            let (start, end) = spans[0].expect("a match's span");
            out.push_str(&input[last..start]);
            out.push_str(&f(&spans));
            last = end;
            from = if end == start {
                match input[end..].chars().next() {
                    Some(c) => end + c.len_utf8(),
                    None => break,
                }
            } else {
                end
            };
        }
        out.push_str(&input[last..]);
        out
    }

    /// `input.replace(re, f)` with the `g` flag: each match replaced by
    /// what `f` makes of it.
    fn replace_all(&self, input: &str, mut f: impl FnMut(&Match) -> String) -> String {
        self.replace_spans(input, |spans| f(&self.to_match(input, spans)))
    }

    /// `input.replace(re, replacement)` with the `g` flag, `$n` in
    /// `replacement` standing for group `n`.
    fn replace_all_with(&self, input: &str, replacement: &str) -> String {
        self.replace_spans(input, |spans| {
            let mut out = String::new();
            let mut chars = replacement.chars().peekable();
            while let Some(c) = chars.next() {
                match (c, chars.peek()) {
                    ('$', Some(d)) if d.is_ascii_digit() => {
                        let n = d.to_digit(10).expect("a digit") as usize;
                        chars.next();
                        if let Some(Some((a, b))) = spans[..=self.groups()].get(n) {
                            out.push_str(&input[*a..*b]);
                        }
                    }
                    _ => out.push(c),
                }
            }
            out
        })
    }
}

impl Search for RegExp {
    fn groups(&self) -> usize {
        self.groups
    }

    fn anchored(&self) -> bool {
        self.anchored
    }

    fn required(&self) -> &'static [&'static str] {
        self.required
    }

    fn at(&self, input: &str, i: usize, out: &mut [Span]) -> bool {
        (self.at)(input, i, out)
    }
}

impl RegExp {
    /// `input.match(re)` (without `g`): the first match.
    pub(crate) fn exec(&self, input: &str) -> Option<Match> {
        Search::exec(self, input)
    }

    /// `re.test(input)`.
    pub(crate) fn test(&self, input: &str) -> bool {
        Search::test(self, input)
    }

    /// Where the first match ends (`input.match(re)[0]`'s end).
    pub(crate) fn end(&self, input: &str) -> Option<usize> {
        Search::end(self, input)
    }

    /// `input.replace(re, f)` with the `g` flag.
    pub(crate) fn replace_all(&self, input: &str, f: impl FnMut(&Match) -> String) -> String {
        Search::replace_all(self, input, f)
    }

    /// `input.replace(re, replacement)` with the `g` flag.
    pub(crate) fn replace_all_with(&self, input: &str, replacement: &str) -> String {
        Search::replace_all_with(self, input, replacement)
    }
}
