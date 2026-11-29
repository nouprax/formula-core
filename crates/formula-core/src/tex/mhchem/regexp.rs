//! JavaScript's `RegExp`, as far as mhchemParser's patterns and MathJax's
//! `MhchemReplacements` use it: a backtracking matcher of the same syntax
//! and semantics, so that their patterns are written here as they are in
//! JavaScript.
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
//! The patterns are compiled when the program is built: [`super::regexps`]
//! holds them, made by the compiler here (in the tests).

/// A compiled pattern.
#[derive(Debug)]
pub(crate) struct RegExp {
    pub(super) alt: Alt,
    pub(super) groups: usize,
    pub(super) anchored: bool,
    /// Text every match has, at or after its start: the runs of characters
    /// of a pattern of one alternative, outside its groups.
    pub(super) required: &'static [&'static str],
}

/// Whether a match can start with the character `c` (`None`: the end of
/// the input), as far as the pattern's first node tells: `None` if it
/// does not.
fn can_start(seq: &[Node], c: Option<char>) -> Option<bool> {
    let first = seq.first()?;
    match first {
        Node::Char(_) | Node::Any | Node::Class(_) => {
            Some(c.is_some_and(|c| first.single(c) == Some(true)))
        }
        Node::Repeat { node, min, .. } if *min > 0 => can_start(std::slice::from_ref(*node), c),
        Node::Group(alt, _) => {
            let mut any = false;
            for seq in alt.0 {
                any |= can_start(seq, c)?;
            }
            Some(any)
        }
        _ => None,
    }
}

/// Alternatives, each a sequence.
#[derive(Debug)]
pub(super) struct Alt(pub(super) &'static [&'static [Node]]);

#[derive(Debug)]
pub(super) enum Node {
    Char(char),
    Any,
    Class(Class),
    Start,
    End,
    /// A group, capturing (its index) or not.
    Group(Alt, Option<usize>),
    /// A lookahead, negative or not.
    Look(Alt, bool),
    Repeat {
        node: &'static Node,
        min: usize,
        max: usize,
        greedy: bool,
    },
}

#[derive(Debug)]
pub(super) struct Class {
    pub(super) negated: bool,
    pub(super) items: &'static [ClassItem],
}

#[derive(Debug)]
pub(super) enum ClassItem {
    Range(char, char),
    Space,
    Digit,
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

impl Class {
    fn matches(&self, c: char) -> bool {
        let found = self.items.iter().any(|item| match *item {
            ClassItem::Range(a, b) => a <= c && c <= b,
            ClassItem::Space => is_js_space(c),
            ClassItem::Digit => c.is_ascii_digit(),
        });
        found != self.negated
    }
}

impl Node {
    /// Whether the node is one character, and if so whether `c` is it.
    fn single(&self, c: char) -> Option<bool> {
        match self {
            Node::Char(x) => Some(*x == c),
            // `.`: anything but a line terminator.
            Node::Any => Some(!matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')),
            Node::Class(class) => Some(class.matches(c)),
            _ => None,
        }
    }
}

/// The compiler of patterns (when the program is built: see
/// [`super::regexps`]), whose trees it leaks.
#[cfg(test)]
struct Parser<'a> {
    src: &'a [char],
    i: usize,
    groups: usize,
}

#[cfg(test)]
fn leak<T>(v: Vec<T>) -> &'static [T] {
    Vec::leak(v)
}

#[cfg(test)]
impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.src.get(self.i).copied()
    }

    fn alt(&mut self) -> Alt {
        let mut alts = vec![self.seq()];
        while self.peek() == Some('|') {
            self.i += 1;
            alts.push(self.seq());
        }
        Alt(leak(alts.into_iter().map(leak).collect()))
    }

    fn seq(&mut self) -> Vec<Node> {
        let mut seq = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom();
            let atom = self.quantified(atom);
            seq.push(atom);
        }
        seq
    }

    /// A `{n}`, `{n,}` or `{n,m}` at `i`, if there is one: its bounds and
    /// length.
    fn braces(&self) -> Option<(usize, usize, usize)> {
        let rest = &self.src[self.i..];
        let end = rest.iter().position(|&c| c == '}')?;
        let inner: String = rest[1..end].iter().collect();
        let (min, max) = match inner.split_once(',') {
            Some((a, "")) => (a.parse().ok()?, usize::MAX),
            Some((a, b)) => (a.parse().ok()?, b.parse().ok()?),
            None => {
                let n = inner.parse().ok()?;
                (n, n)
            }
        };
        if !inner.chars().all(|c| c.is_ascii_digit() || c == ',') {
            return None;
        }
        Some((min, max, end + 1))
    }

    fn quantified(&mut self, atom: Node) -> Node {
        let (min, max) = match self.peek() {
            Some('?') => (0, 1),
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('{') => match self.braces() {
                Some((min, max, len)) => {
                    self.i += len - 1;
                    (min, max)
                }
                None => return atom,
            },
            _ => return atom,
        };
        self.i += 1;
        let greedy = if self.peek() == Some('?') {
            self.i += 1;
            false
        } else {
            true
        };
        Node::Repeat {
            node: Box::leak(Box::new(atom)),
            min,
            max,
            greedy,
        }
    }

    fn hex(&mut self, n: usize) -> char {
        let digits: String = self.src[self.i..self.i + n].iter().collect();
        self.i += n;
        char::from_u32(u32::from_str_radix(&digits, 16).expect("hex digits")).expect("a char")
    }

    /// The escape after a `\` (at `i`): a character, or a class.
    fn escape(&mut self) -> Result<char, ClassItem> {
        let c = self.peek().expect("an escape");
        self.i += 1;
        match c {
            's' => Err(ClassItem::Space),
            'd' => Err(ClassItem::Digit),
            'u' => Ok(self.hex(4)),
            'n' => Ok('\n'),
            't' => Ok('\t'),
            'r' => Ok('\r'),
            c => Ok(c),
        }
    }

    fn atom(&mut self) -> Node {
        let c = self.peek().expect("an atom");
        self.i += 1;
        match c {
            '^' => Node::Start,
            '$' => Node::End,
            '.' => Node::Any,
            '\\' => match self.escape() {
                Ok(c) => Node::Char(c),
                Err(item) => Node::Class(Class {
                    negated: false,
                    items: leak(vec![item]),
                }),
            },
            '[' => self.class(),
            '(' => {
                let (look, capture) = if self.peek() == Some('?') {
                    let kind = self.src[self.i + 1];
                    self.i += 2;
                    match kind {
                        ':' => (None, false),
                        '=' => (Some(false), false),
                        '!' => (Some(true), false),
                        _ => panic!("unsupported group"),
                    }
                } else {
                    (None, true)
                };
                let index = capture.then(|| {
                    self.groups += 1;
                    self.groups
                });
                let alt = self.alt();
                assert_eq!(self.peek(), Some(')'), "an unclosed group");
                self.i += 1;
                match look {
                    Some(negated) => Node::Look(alt, negated),
                    None => Node::Group(alt, index),
                }
            }
            c => Node::Char(c),
        }
    }

    fn class(&mut self) -> Node {
        let negated = self.peek() == Some('^');
        if negated {
            self.i += 1;
        }
        let mut items = Vec::new();
        loop {
            let c = self.peek().expect("an unclosed class");
            self.i += 1;
            if c == ']' {
                break;
            }
            let first = if c == '\\' {
                match self.escape() {
                    Ok(c) => c,
                    Err(item) => {
                        items.push(item);
                        continue;
                    }
                }
            } else {
                c
            };
            if self.peek() == Some('-') && self.src.get(self.i + 1).is_some_and(|&c| c != ']') {
                self.i += 1;
                let c = self.peek().expect("a range's end");
                self.i += 1;
                let last = if c == '\\' {
                    self.escape().expect("a character")
                } else {
                    c
                };
                items.push(ClassItem::Range(first, last));
            } else {
                items.push(ClassItem::Range(first, first));
            }
        }
        Node::Class(Class {
            negated,
            items: leak(items),
        })
    }
}

/// The groups of a match: `(start, end)` of each, `None` where a group
/// did not take part.
pub(crate) type Captures = Vec<Option<(usize, usize)>>;

/// A continuation: what must match after a node, from a position.
type Cont<'k> = &'k mut dyn FnMut(usize, &mut Captures) -> bool;

/// The matcher of one input.
struct Matcher<'a> {
    input: &'a str,
}

impl Matcher<'_> {
    fn char_at(&self, i: usize) -> Option<char> {
        self.input[i..].chars().next()
    }

    fn alt(&self, alt: &Alt, i: usize, caps: &mut Captures, k: Cont<'_>) -> bool {
        for seq in alt.0 {
            if self.seq(seq, i, caps, k) {
                return true;
            }
        }
        false
    }

    fn seq(&self, seq: &[Node], i: usize, caps: &mut Captures, k: Cont<'_>) -> bool {
        let Some((node, rest)) = seq.split_first() else {
            return k(i, caps);
        };
        if let Some(c) = self.char_at(i) {
            if let Some(m) = node.single(c) {
                return m && self.seq(rest, i + c.len_utf8(), caps, k);
            }
        } else if node.single('\0').is_some() {
            return false;
        }
        match node {
            Node::Start => i == 0 && self.seq(rest, i, caps, k),
            Node::End => i == self.input.len() && self.seq(rest, i, caps, k),
            Node::Group(alt, index) => self.alt(alt, i, caps, &mut |j, caps: &mut Captures| {
                let Some(g) = *index else {
                    return self.seq(rest, j, caps, &mut *k);
                };
                let before = caps[g];
                caps[g] = Some((i, j));
                if self.seq(rest, j, caps, &mut *k) {
                    return true;
                }
                caps[g] = before;
                false
            }),
            Node::Look(alt, negated) => {
                let mut inner = caps.clone();
                let found = self.alt(alt, i, &mut inner, &mut |_, _| true);
                if found == *negated {
                    return false;
                }
                if found {
                    *caps = inner;
                }
                self.seq(rest, i, caps, k)
            }
            Node::Repeat {
                node,
                min,
                max,
                greedy,
            } => {
                if node.single('\0').is_some() && !*greedy {
                    // Characters, as few as will do: one more at a time,
                    // as far as the rest needs (not to the end of the
                    // run first, which made `(.*?)` in `(.*?)` quadratic).
                    let mut j = i;
                    let mut count = 0;
                    loop {
                        if count >= *min && self.seq(rest, j, caps, k) {
                            return true;
                        }
                        if count == *max {
                            return false;
                        }
                        match self.char_at(j) {
                            Some(c) if node.single(c) == Some(true) => {
                                j += c.len_utf8();
                                count += 1;
                            }
                            _ => return false,
                        }
                    }
                }
                if node.single('\0').is_some() {
                    // Characters, as many as will do: where each count of
                    // them ends, the most first.
                    let mut ends = vec![i];
                    let mut j = i;
                    while ends.len() <= *max {
                        match self.char_at(j) {
                            Some(c) if node.single(c) == Some(true) => {
                                j += c.len_utf8();
                                ends.push(j);
                            }
                            _ => break,
                        }
                    }
                    let n = ends.len() - 1;
                    if n < *min {
                        return false;
                    }
                    return (*min..=n)
                        .rev()
                        .any(|count| self.seq(rest, ends[count], caps, k));
                }
                self.repeat(node, (*min, *max, *greedy), 0, i, caps, &mut |j, caps| {
                    self.seq(rest, j, caps, &mut *k)
                })
            }
            Node::Char(_) | Node::Any | Node::Class(_) => unreachable!(),
        }
    }

    /// `node` repeated, `count` times so far, then `k`.
    fn repeat(
        &self,
        node: &Node,
        (min, max, greedy): (usize, usize, bool),
        count: usize,
        i: usize,
        caps: &mut Captures,
        k: Cont<'_>,
    ) -> bool {
        crate::stack::grown(|| {
            let more = |caps: &mut Captures, k: Cont<'_>| {
                count < max
                    && self.seq(std::slice::from_ref(node), i, caps, &mut |j, caps| {
                        // An empty iteration ends the repetition (as
                        // JavaScript's does).
                        j != i && self.repeat(node, (min, max, greedy), count + 1, j, caps, &mut *k)
                    })
            };
            if greedy {
                if more(caps, &mut *k) {
                    return true;
                }
                count >= min && k(i, caps)
            } else {
                if count >= min && k(i, caps) {
                    return true;
                }
                more(caps, &mut *k)
            }
        })
    }
}

/// A match: the groups' text (group 0 the whole match), `None` for those
/// that took no part.
#[derive(Debug, Clone)]
pub(crate) struct Match {
    pub groups: Vec<Option<String>>,
    pub start: usize,
    pub end: usize,
}

impl Match {
    /// Group `n`'s text, `""` if it took no part.
    pub(crate) fn get(&self, n: usize) -> &str {
        self.groups.get(n).and_then(|g| g.as_deref()).unwrap_or("")
    }
}

impl RegExp {
    /// Compiles `source` (a pattern known to be valid), when the program is
    /// built.
    #[cfg(test)]
    pub(crate) fn new(source: &str) -> RegExp {
        let src: Vec<char> = source.chars().collect();
        let mut parser = Parser {
            src: &src,
            i: 0,
            groups: 0,
        };
        let alt = parser.alt();
        assert_eq!(parser.i, src.len(), "a pattern parsed to its end: {source}");
        let anchored = alt.0.iter().all(|s| matches!(s.first(), Some(Node::Start)));
        let mut required = Vec::new();
        if let [seq] = alt.0 {
            let mut run = String::new();
            for node in seq.iter().chain([&Node::Start]) {
                match node {
                    Node::Char(c) => run.push(*c),
                    _ if !run.is_empty() => {
                        required.push(&*String::leak(std::mem::take(&mut run)));
                    }
                    _ => {}
                }
            }
        }
        RegExp {
            alt,
            groups: parser.groups,
            anchored,
            required: leak(required),
        }
    }

    /// The pattern as Rust, a constant (what [`super::regexps`] holds).
    #[cfg(test)]
    pub(super) fn to_rust(&self) -> String {
        fn alt(a: &Alt) -> String {
            let seqs: Vec<String> =
                a.0.iter()
                    .map(|s| format!("&[{}]", s.iter().map(node).collect::<Vec<_>>().join(", ")))
                    .collect();
            format!("Alt(&[{}])", seqs.join(", "))
        }
        fn bound(n: usize) -> String {
            if n == usize::MAX {
                "usize::MAX".into()
            } else {
                n.to_string()
            }
        }
        fn node(n: &Node) -> String {
            match n {
                Node::Char(c) => format!("Char({c:?})"),
                Node::Any => "Any".into(),
                Node::Start => "Start".into(),
                Node::End => "End".into(),
                Node::Class(c) => {
                    let items: Vec<String> = c
                        .items
                        .iter()
                        .map(|i| match i {
                            ClassItem::Range(a, b) => format!("Range({a:?}, {b:?})"),
                            ClassItem::Space => "Space".into(),
                            ClassItem::Digit => "Digit".into(),
                        })
                        .collect();
                    format!(
                        "Class(Class {{ negated: {}, items: &[{}] }})",
                        c.negated,
                        items.join(", ")
                    )
                }
                Node::Group(a, index) => format!("Group({}, {index:?})", alt(a)),
                Node::Look(a, negated) => format!("Look({}, {negated})", alt(a)),
                Node::Repeat {
                    node: inner,
                    min,
                    max,
                    greedy,
                } => format!(
                    "Repeat {{ node: &{}, min: {}, max: {}, greedy: {greedy} }}",
                    node(inner),
                    bound(*min),
                    bound(*max)
                ),
            }
        }
        format!(
            "RegExp {{ alt: {}, groups: {}, anchored: {}, required: &{:?} }}",
            alt(&self.alt),
            self.groups,
            self.anchored,
            self.required
        )
    }

    /// The last position a match in `input` may start at, `None` if there
    /// is none: no later than the last of each text every match has. (A
    /// search tries each start, and a pattern like `a(.*?)b` reads to the
    /// end of the line from each `a`: without the bound, a long input with
    /// no `b` takes time quadratic in its length.)
    fn last_start(&self, input: &str) -> Option<usize> {
        self.required.iter().try_fold(input.len(), |last, text| {
            Some(last.min(input.rfind(*text)?))
        })
    }

    /// The match starting at `i`, if any.
    fn match_at(&self, input: &str, i: usize) -> Option<Match> {
        // Most patterns are anchored and start with a character or a
        // class: most inputs fail at once.
        let c = input[i..].chars().next();
        let rest = |seq: &[Node]| -> Option<bool> {
            match seq.split_first() {
                Some((Node::Start, rest)) if i == 0 => can_start(rest, c),
                _ => None,
            }
        };
        if self.alt.0.iter().all(|seq| rest(seq) == Some(false)) {
            return None;
        }
        let matcher = Matcher { input };
        let mut caps: Captures = vec![None; self.groups + 1];
        let mut end = None;
        let found = matcher.alt(&self.alt, i, &mut caps, &mut |j, c| {
            c[0] = Some((i, j));
            end = Some(c.clone());
            true
        });
        let caps = end.filter(|_| found)?;
        Some(Match {
            groups: caps
                .iter()
                .map(|g| g.map(|(a, b)| input[a..b].to_string()))
                .collect(),
            start: i,
            end: caps[0].map_or(i, |g| g.1),
        })
    }

    /// `input.match(re)` (without `g`): the first match.
    pub(crate) fn exec(&self, input: &str) -> Option<Match> {
        if self.anchored {
            return self.match_at(input, 0);
        }
        self.exec_from(input, 0, self.last_start(input)?)
    }

    /// The first match starting from `from` to `last`.
    fn exec_from(&self, input: &str, from: usize, last: usize) -> Option<Match> {
        if self.anchored {
            return if from == 0 {
                self.match_at(input, 0)
            } else {
                None
            };
        }
        let mut i = from;
        while i <= last {
            if let Some(m) = self.match_at(input, i) {
                return Some(m);
            }
            let c = input[i..].chars().next()?;
            i += c.len_utf8();
        }
        None
    }

    /// `re.test(input)`.
    pub(crate) fn test(&self, input: &str) -> bool {
        self.exec(input).is_some()
    }

    /// `input.replace(re, f)` with the `g` flag: each match replaced by
    /// what `f` makes of it.
    pub(crate) fn replace_all(&self, input: &str, mut f: impl FnMut(&Match) -> String) -> String {
        let mut out = String::new();
        let mut last = 0;
        let mut from = 0;
        let last_start = self.last_start(input);
        while from <= input.len() {
            let Some(m) = last_start.and_then(|l| self.exec_from(input, from, l)) else {
                break;
            };
            out.push_str(&input[last..m.start]);
            out.push_str(&f(&m));
            last = m.end;
            from = if m.end == m.start {
                match input[m.end..].chars().next() {
                    Some(c) => m.end + c.len_utf8(),
                    None => break,
                }
            } else {
                m.end
            };
        }
        out.push_str(&input[last..]);
        out
    }

    /// `input.replace(re, replacement)` with the `g` flag, `$n` in
    /// `replacement` standing for group `n`.
    pub(crate) fn replace_all_with(&self, input: &str, replacement: &str) -> String {
        self.replace_all(input, |m| {
            let mut out = String::new();
            let mut chars = replacement.chars().peekable();
            while let Some(c) = chars.next() {
                match (c, chars.peek()) {
                    ('$', Some(d)) if d.is_ascii_digit() => {
                        let n = d.to_digit(10).expect("a digit") as usize;
                        chars.next();
                        out.push_str(m.get(n));
                    }
                    _ => out.push(c),
                }
            }
            out
        })
    }
}

#[cfg(test)]
mod tests {
    use super::RegExp;

    fn m(re: &str, s: &str) -> Option<String> {
        RegExp::new(re).exec(s).map(|m| m.get(0).to_string())
    }

    #[test]
    fn searches_only_where_a_match_can_start() {
        // Every match of `a(.*?)b` has a `b` at or after its start.
        let re = RegExp::new(r"\\a(.*?)b(.*?)c");
        assert_eq!(re.required, ["\\a", "b", "c"]);
        assert_eq!(m(r"\\a(.*?)b(.*?)c", r"\a\a1b2c"), Some(r"\a\a1b2c".into()));
        assert_eq!(m(r"\\a(.*?)b(.*?)c", r"\a1b2\a"), None);
        assert_eq!(m(r"x(.*?)b", "x\nb xb"), Some("xb".into()));
        assert_eq!(
            re.replace_all_with(&r"\a b c\a".repeat(3), "[$1|$2]"),
            r"[ | ][\a | ][\a | ]\a"
        );
        // Lazy repetitions take as few as will do.
        assert_eq!(m(r"a(.*?)b", "a1b2b"), Some("a1b".into()));
        assert_eq!(m(r"a(.{2,}?)b", "abbbb"), Some("abbb".into()));
        assert_eq!(m(r"a(.{0,1}?)c", "abbc"), None);
    }

    #[test]
    fn matches_as_javascript_does() {
        assert_eq!(m(r"^(?:[\-=<>]|<<)(?=\s|$)", "<<"), Some("<<".into()));
        assert_eq!(
            m(
                r"^(?:[0-9]{1,2}[spdfgh]|[0-9]{0,2}sp)(?=$|[^a-zA-Z])",
                "2sp"
            ),
            Some("2sp".into())
        );
        assert_eq!(m(r"^x{o}C", "x{o}C"), Some("x{o}C".into()));
        assert_eq!(m(r"^[^a-z]", "A"), Some("A".into()));
        assert_eq!(m(r"a(.*?)b", "xaxxbb"), Some("axxb".into()));
        assert_eq!(
            m(r"^(?:left|[Ll]eftright)arrow", "leftrightarrow"),
            Some("leftrightarrow".into())
        );
        let re = RegExp::new(r"\\overset{(.*?)}{\\long(.*?)}");
        assert_eq!(
            re.replace_all_with(r"\overset{A}{\longrightarrow}x", "[$2:$1]"),
            "[rightarrow:A]x"
        );
        assert_eq!(RegExp::new(r"\s*$").replace_all_with("a, ", ""), "a,");
        let groups = RegExp::new(r"^(a)?(b)").exec("b").unwrap();
        assert_eq!(groups.groups[1], None);
    }
}
