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
//! compiles its patterns to C: [`sources`] lists them and `data.rs` holds
//! the code, made by the generator of `tree` (in the tests), which checks it
//! against a matcher of the patterns' trees. Nothing is compiled or
//! interpreted while the program runs.

pub(crate) mod sources;
#[cfg(test)]
mod tree;

pub(crate) use sources::{compiled, compiled_with, same};

/// A regular expression of the code, by its source (and flags), compiled
/// when the program is built and found when it is compiled
/// ([`sources`]).
macro_rules! re {
    ($src:expr) => {
        $crate::tex::regexp::re!($src, "")
    };
    ($src:expr, $flags:expr) => {{
        const RE: &$crate::tex::regexp::RegExp = $crate::tex::regexp::compiled_with($src, $flags);
        RE
    }};
}
pub(crate) use re;

/// A compiled pattern.
#[derive(Debug)]
pub(crate) struct RegExp {
    /// Whether the pattern matches `input` at `i`, the groups' spans
    /// (group 0 the match's) then in `out`.
    pub(super) at: fn(&str, usize, &mut [Span]) -> bool,
    pub(super) groups: usize,
    pub(super) anchored: bool,
    /// The `g` flag: `replace` replaces every match.
    pub(super) global: bool,
    /// Text every match has, at or after its start: the runs of characters
    /// of a pattern of one alternative, outside its groups.
    pub(super) required: &'static [&'static str],
    /// Where the first match from `from` to `last` starts, its spans then
    /// in `out` (unless it is empty): the pattern's own search
    /// ([`search_with`] with its `at`).
    pub(super) search: fn(&str, usize, usize, &mut [Span]) -> Option<usize>,
}

/// A group's span, `None` where it took no part.
pub(crate) type Span = Option<(usize, usize)>;

/// More groups than any pattern has.
pub(super) const MAX_GROUPS: usize = 8;

/// The spans of a match's groups (group 0 the match's).
pub(crate) type Spans = [Span; MAX_GROUPS];

/// The state of a match in generated code: the spans of the `G - 1`
/// groups (and the match's), where each open group starts, and each of
/// the `R` repetitions' count of iterations and the start of its last.
pub(super) struct St<const G: usize, const R: usize> {
    pub(super) caps: [Span; G],
    pub(super) open: [usize; G],
    pub(super) start: [usize; R],
    pub(super) count: [usize; R],
    /// Where `rec` records the ends an iteration of the innermost
    /// unbounded repetition whose body is being matched can have, and the
    /// spans there ([`repeat`]).
    pub(super) ends: Vec<(usize, [Span; G])>,
    /// The vectors of ends of the repetitions that are done, to use again.
    pub(super) spare: Vec<Vec<(usize, [Span; G])>>,
    /// The iterations of the unbounded repetitions being matched.
    pub(super) path: Vec<Iteration>,
}

impl<const G: usize, const R: usize> St<G, R> {
    pub(super) const fn new() -> Self {
        St {
            caps: [None; G],
            open: [0; G],
            start: [0; R],
            count: [0; R],
            ends: Vec::new(),
            spare: Vec::new(),
            path: Vec::new(),
        }
    }
}

/// An iteration of a [`repeat`], on its path: where it starts, which of
/// the ends of the one before it that is (`None` for the first), and
/// which of the ends it can have (`[lo..hi]` of the repetition's ends,
/// once looked for)
/// is to be tried next.
#[derive(Clone, Copy)]
pub(super) struct Iteration {
    at: usize,
    from: Option<usize>,
    lo: usize,
    hi: Option<usize>,
    next: usize,
}

/// The repetition `r` of a group or of more than one node, at least `min`
/// times and as often as there are (`*`, `+`, `{n,}`), the most first if
/// `greedy`, then `k`: as the generated code's other repetitions match,
/// but without a call per iteration, which would make the stack as deep
/// as the input is long. Each iteration's ends, where `body` can end
/// (which it records: `rec`, which then fails, so that `body` tries every
/// way it matches) and the spans there, are found in the order `body`
/// tries them; then the first is followed, as the recursion would, and
/// the next only if what follows it fails.
pub(super) fn repeat<const G: usize, const R: usize>(
    s: &str,
    i: usize,
    st: &mut St<G, R>,
    r: usize,
    (min, greedy): (usize, bool),
    body: fn(&str, usize, &mut St<G, R>) -> bool,
    k: fn(&str, usize, &mut St<G, R>) -> bool,
) -> bool {
    let saved = st.start[r];
    let caps = st.caps;
    let path = st.path.len();
    // The ends of this repetition's iterations, apart from those of the
    // repetitions around it: what follows it (`k`) records theirs in
    // `st.ends`, and the body this repetition's, in these.
    let mut ends = st.spare.pop().unwrap_or_default();
    st.path.push(Iteration {
        at: i,
        from: None,
        lo: 0,
        hi: None,
        next: 0,
    });
    let found = loop {
        let top = st.path.len() - 1;
        let it = st.path[top];
        // The iterations before this one.
        let n = top - path;
        let here = |st: &mut St<G, R>, ends: &[(usize, [Span; G])]| {
            st.caps = it.from.map_or(caps, |e| ends[e].1);
        };
        let Some(hi) = it.hi else {
            here(st, &ends);
            if !greedy && n >= min && k(s, it.at, st) {
                break true;
            }
            here(st, &ends);
            let lo = ends.len();
            st.start[r] = it.at;
            std::mem::swap(&mut st.ends, &mut ends);
            body(s, it.at, st);
            std::mem::swap(&mut st.ends, &mut ends);
            let hi = ends.len();
            st.path[top] = Iteration {
                lo,
                hi: Some(hi),
                next: lo,
                ..it
            };
            continue;
        };
        if it.next < hi {
            st.path[top].next += 1;
            st.path.push(Iteration {
                at: ends[it.next].0,
                from: Some(it.next),
                lo: 0,
                hi: None,
                next: 0,
            });
            continue;
        }
        here(st, &ends);
        if greedy && n >= min && k(s, it.at, st) {
            break true;
        }
        st.path.pop();
        ends.truncate(it.lo);
        if top == path {
            break false;
        }
    };
    st.path.truncate(path);
    ends.clear();
    st.spare.push(ends);
    st.start[r] = saved;
    if !found {
        st.caps = caps;
    }
    found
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

/// JavaScript's `\w`.
#[cfg_attr(not(test), allow(dead_code))] // No pattern has `\w` yet.
pub(super) fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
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
    fn global(&self) -> bool;
    fn anchored(&self) -> bool;
    fn required(&self) -> &'static [&'static str];
    /// Whether the pattern matches `input` at `i`, the groups' spans then
    /// in `out` (unless it is empty).
    fn at(&self, input: &str, i: usize, out: &mut [Span]) -> bool;
    /// Where the first match starting from `from` to `last` starts, its
    /// spans then in `out` (unless it is empty).
    fn start_from(&self, input: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize>;

    /// The last position a match in `input` may start at, `None` if there
    /// is none: no later than the last of each text every match has. (A
    /// search tries each start, and a pattern like `a(.*?)b` reads to the
    /// end of the line from each `a`: without the bound, a long input with
    /// no `b` takes time quadratic in its length.)
    fn last_start(&self, input: &str) -> Option<usize> {
        let required = self.required();
        if required.is_empty() {
            return Some(input.len());
        }
        required.iter().try_fold(input.len(), |last, text| {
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
        let mut spans: Spans = [None; MAX_GROUPS];
        self.start_from(input, from, last, &mut spans[..=self.groups()])?;
        Some(spans)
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
        if self.anchored() {
            return self.at(input, 0, &mut []);
        }
        self.last_start(input)
            .is_some_and(|last| self.start_from(input, 0, last, &mut []).is_some())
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

    /// `input.replace(re, f)`: the first match (each, with the `g` flag)
    /// replaced by what `f` makes of its spans.
    fn replace_spans_as_js(&self, input: &str, mut f: impl FnMut(&Spans) -> String) -> String {
        if self.global() {
            return self.replace_spans(input, f);
        }
        match self.find(input) {
            Some(spans) => {
                let (start, end) = spans[0].expect("a match's span");
                format!("{}{}{}", &input[..start], f(&spans), &input[end..])
            }
            None => input.to_string(),
        }
    }

    /// `input.replace(re, replacement)`: `$n` in `replacement` stands for
    /// group `n`, `$&` for the match and `$$` for `$`.
    fn replace(&self, input: &str, replacement: &str) -> String {
        self.replace_spans_as_js(input, |spans| {
            let mut out = String::new();
            let mut chars = replacement.chars().peekable();
            while let Some(c) = chars.next() {
                match (c, chars.peek().copied()) {
                    ('$', Some(d)) if d.is_ascii_digit() && d != '0' => {
                        let n = d.to_digit(10).expect("a digit") as usize;
                        if n <= self.groups() {
                            chars.next();
                            if let Some((a, b)) = spans[n] {
                                out.push_str(&input[a..b]);
                            }
                        } else {
                            out.push(c);
                        }
                    }
                    ('$', Some('&')) => {
                        chars.next();
                        let (a, b) = spans[0].expect("a match's span");
                        out.push_str(&input[a..b]);
                    }
                    ('$', Some('$')) => {
                        chars.next();
                        out.push('$');
                    }
                    _ => out.push(c),
                }
            }
            out
        })
    }

    /// `input.replace(re, f)`: `f` of each match (with the `g` flag) or the
    /// first.
    fn replace_with(&self, input: &str, mut f: impl FnMut(&Match) -> String) -> String {
        self.replace_spans_as_js(input, |spans| f(&self.to_match(input, spans)))
    }

    /// `input.split(re)`: the text between the matches (JavaScript's
    /// `@@split`: a match is tried at each place, and one that is empty
    /// at the place a piece starts does not end it), with each match's
    /// groups after the piece before it (`""` for one that took no part).
    fn split<'a>(&self, input: &'a str) -> Vec<&'a str> {
        let mut out = Vec::new();
        let mut spans: Spans = [None; MAX_GROUPS];
        if input.is_empty() {
            if !self.at(input, 0, &mut spans[..=self.groups()]) {
                out.push(input);
            }
            return out;
        }
        // The last place a match may start: before the end.
        let Some(last) = self.last_start(input).map(|l| l.min(input.len() - 1)) else {
            return vec![input];
        };
        let (mut p, mut q) = (0, 0);
        while q < input.len() {
            spans = [None; MAX_GROUPS];
            let Some(at) = self.start_from(input, q, last, &mut spans[..=self.groups()]) else {
                break;
            };
            q = at;
            let e = spans[0].map_or(q, |(_, e)| e);
            if e == p {
                // An empty match where the last ended: the search goes on
                // after the next character.
                q += input[q..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            out.push(&input[p..q]);
            for g in &spans[1..=self.groups()] {
                out.push(g.map_or("", |(a, b)| &input[a..b]));
            }
            p = e;
            q = p;
        }
        out.push(&input[p..]);
        out
    }
}

/// Where the first match from `from` to `last` starts, its spans then in
/// `out` (unless it is empty): the tries `at` each place from `from`, and
/// after a failed one at `i`, at `next(input, i)` ([`next_char`], or
/// [`past_run`] where the failed try means failed tries after it). Each
/// pattern's search is this with its own `at` and `next` (generated
/// code), so that they are called directly, and inlined.
#[inline(always)]
pub(super) fn search_with(
    input: &str,
    from: usize,
    last: usize,
    out: &mut [Span],
    anchored: bool,
    at: impl Fn(&str, usize, &mut [Span]) -> bool,
    next: impl Fn(&str, usize) -> Option<usize>,
) -> Option<usize> {
    if anchored {
        return (from == 0 && at(input, 0, out)).then_some(0);
    }
    // A failed try leaves `out` as it was.
    let mut i = from;
    while i <= last {
        if at(input, i, out) {
            return Some(i);
        }
        i = next(input, i)?;
    }
    None
}

/// [`search_with`] for a pattern that is one character, `test` (not
/// anchored, and without groups): the first character from `from` to
/// `last` it holds for.
#[inline(always)]
pub(super) fn search_char(
    input: &str,
    from: usize,
    last: usize,
    out: &mut [Span],
    test: impl Fn(char) -> bool,
) -> Option<usize> {
    let (k, c) = input[from..].char_indices().find(|&(_, c)| test(c))?;
    let i = from + k;
    if i > last {
        return None;
    }
    if let [span, ..] = out {
        *span = Some((i, i + c.len_utf8()));
    }
    Some(i)
}

/// The start of the character after the one at `i`, `None` at the end.
pub(super) fn next_char(input: &str, i: usize) -> Option<usize> {
    Some(
        i + match *input.as_bytes().get(i)? {
            b if b < 0x80 => 1,
            b if b < 0xE0 => 2,
            b if b < 0xF0 => 3,
            _ => 4,
        },
    )
}

/// The search's next try after a failed one at `i`, for a pattern a
/// failed try of which at a character in `run` means a failed try at the
/// next (`Tree::lead`): past the run of them at `i`, and the character
/// that ends it.
#[inline]
pub(super) fn past_run(input: &str, i: usize, run: impl Fn(char) -> bool) -> Option<usize> {
    let rest = &input[i..];
    let end = i + rest.find(|c| !run(c)).unwrap_or(rest.len());
    next_char(input, end)
}

impl Search for RegExp {
    fn groups(&self) -> usize {
        self.groups
    }

    fn global(&self) -> bool {
        self.global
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

    fn start_from(&self, input: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        (self.search)(input, from, last, out)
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

    /// `re.test(c)`, of one character.
    pub(crate) fn test_char(&self, c: char) -> bool {
        Search::test(self, c.encode_utf8(&mut [0; 4]))
    }

    /// The spans of the first match's groups (group 0 the match's), in
    /// bytes of `input`.
    pub(crate) fn find(&self, input: &str) -> Option<Spans> {
        Search::find(self, input)
    }

    /// Where the first match ends (`input.match(re)[0]`'s end).
    pub(crate) fn end(&self, input: &str) -> Option<usize> {
        Search::end(self, input)
    }

    /// `input.replace(re, replacement)`: see [`Search::replace`].
    pub(crate) fn replace(&self, input: &str, replacement: &str) -> String {
        Search::replace(self, input, replacement)
    }

    /// `input.replace(re, f)`, `f` a function of each match.
    pub(crate) fn replace_with(&self, input: &str, f: impl FnMut(&Match) -> String) -> String {
        Search::replace_with(self, input, f)
    }

    /// Where each match is (with the `g` flag; the first otherwise), as
    /// `input.replace(re, ...)` finds them.
    pub(crate) fn match_spans(&self, input: &str) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        Search::replace_spans_as_js(self, input, |spans| {
            out.push(spans[0].expect("a match's span"));
            String::new()
        });
        out
    }

    /// `input.split(re)`: see [`Search::split`].
    pub(crate) fn split<'a>(&self, input: &'a str) -> Vec<&'a str> {
        Search::split(self, input)
    }
}
