//! The patterns of [`super::regexp`] as trees: what the code generator
//! (here, in the tests) compiles to Rust, and a backtracking matcher of
//! them, which the generated code is checked against.

use std::fmt::Write;

use super::{MAX_GROUPS, Search, Span, is_js_space, is_word, next_char, past_run, search_with};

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
struct Alt(&'static [&'static [Node]]);

#[derive(Debug)]
enum Node {
    Char(char),
    Any,
    Class(Class),
    Start,
    End,
    /// A group, capturing (its index) or not.
    Group(Alt, Option<usize>),
    /// A lookahead, negative or not.
    Look(Alt, bool),
    /// `\n`: what group `n` matched.
    Backref(usize),
    Repeat {
        node: &'static Node,
        min: usize,
        max: usize,
        greedy: bool,
    },
}

#[derive(Debug)]
struct Class {
    negated: bool,
    items: &'static [ClassItem],
}

#[derive(Debug)]
enum ClassItem {
    Range(char, char),
    Space,
    NotSpace,
    Digit,
    NotDigit,
    Word,
    NotWord,
}

impl ClassItem {
    fn matches(&self, c: char) -> bool {
        match *self {
            ClassItem::Range(a, b) => a <= c && c <= b,
            ClassItem::Space => is_js_space(c),
            ClassItem::NotSpace => !is_js_space(c),
            ClassItem::Digit => c.is_ascii_digit(),
            ClassItem::NotDigit => !c.is_ascii_digit(),
            ClassItem::Word => is_word(c),
            ClassItem::NotWord => !is_word(c),
        }
    }
}

impl Class {
    fn matches(&self, c: char) -> bool {
        let found = self.items.iter().any(|item| item.matches(c));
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
struct Parser<'a> {
    src: &'a [char],
    i: usize,
    groups: usize,
    /// The `i` flag.
    ignore_case: bool,
    /// The `u` flag.
    unicode: bool,
}

/// A code point of the pattern as a character: `None` for a UTF-16
/// surrogate, which no character is (the input's characters are whole:
/// JavaScript's `[\uD800-\uDBFF].`, half of a character outside the BMP
/// and then the other half, is the character `.` matches anyway).
fn scalar(code: u32) -> Option<char> {
    char::from_u32(code)
}

/// JavaScript's `Canonicalize` without the `u` flag: the character's
/// upper case, if it is one character and not ASCII for a non-ASCII one.
fn canonicalize(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) if !(c as u32 >= 128 && (u as u32) < 128) => u,
        _ => c,
    }
}

/// The characters `items` match with the `i` flag: those whose
/// canonical form is one of theirs, as ranges.
fn case_folded(items: &[ClassItem]) -> Vec<ClassItem> {
    use std::collections::BTreeSet;
    let all = || (0..=0x10_FFFFu32).filter_map(char::from_u32);
    let canons: BTreeSet<char> = all()
        .filter(|&c| items.iter().any(|item| item.matches(c)))
        .map(canonicalize)
        .collect();
    let mut out: Vec<ClassItem> = Vec::new();
    for c in all().filter(|&c| canons.contains(&canonicalize(c))) {
        match out.last_mut() {
            Some(ClassItem::Range(_, b)) if (*b as u32) + 1 == c as u32 => *b = c,
            _ => out.push(ClassItem::Range(c, c)),
        }
    }
    out
}

/// Pushes the range from `a` to `b` of code points onto `items`, the
/// surrogates left out.
fn push_range(items: &mut Vec<ClassItem>, a: u32, b: u32) {
    let (low, high) = (0xD800, 0xDFFF);
    if a < low {
        items.push(ClassItem::Range(
            scalar(a).expect("a char"),
            scalar(b.min(low - 1)).expect("a char"),
        ));
    }
    if b > high {
        items.push(ClassItem::Range(
            scalar(a.max(high + 1)).expect("a char"),
            scalar(b).expect("a char"),
        ));
    }
}

fn leak<T>(v: Vec<T>) -> &'static [T] {
    Vec::leak(v)
}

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

    fn hex(&mut self, n: usize) -> u32 {
        let digits: String = self.src[self.i..self.i + n].iter().collect();
        self.i += n;
        u32::from_str_radix(&digits, 16).expect("hex digits")
    }

    /// The escape after a `\` (at `i`): a code point, or a class.
    fn escape(&mut self) -> Result<u32, ClassItem> {
        let c = self.peek().expect("an escape");
        self.i += 1;
        Ok(match c {
            's' => return Err(ClassItem::Space),
            'S' => return Err(ClassItem::NotSpace),
            'd' => return Err(ClassItem::Digit),
            'D' => return Err(ClassItem::NotDigit),
            'w' => return Err(ClassItem::Word),
            'W' => return Err(ClassItem::NotWord),
            'u' if self.unicode && self.peek() == Some('{') => {
                let end = self.src[self.i..]
                    .iter()
                    .position(|&c| c == '}')
                    .expect("a closed \\u{");
                self.i += 1;
                let code = self.hex(end - 1);
                self.i += 1;
                code
            }
            'u' => self.hex(4),
            'x' => self.hex(2),
            'n' => 0x0A,
            't' => 0x09,
            'r' => 0x0D,
            'f' => 0x0C,
            'v' => 0x0B,
            '0' => 0,
            c => c as u32,
        })
    }

    /// `node` as the `i` flag makes it.
    fn folded(&self, node: Node) -> Node {
        if !self.ignore_case {
            return node;
        }
        match node {
            Node::Char(c) => Node::Class(Class {
                negated: false,
                items: leak(case_folded(&[ClassItem::Range(c, c)])),
            }),
            Node::Class(class) => {
                assert!(
                    class.items.iter().all(|i| matches!(
                        i,
                        ClassItem::Range(..)
                            | ClassItem::Space
                            | ClassItem::Digit
                            | ClassItem::Word
                    )),
                    "a negated escape in a class with the i flag"
                );
                Node::Class(Class {
                    negated: class.negated,
                    items: leak(case_folded(class.items)),
                })
            }
            node => node,
        }
    }

    fn atom(&mut self) -> Node {
        let c = self.peek().expect("an atom");
        self.i += 1;
        match c {
            '^' => Node::Start,
            '$' => Node::End,
            '.' => Node::Any,
            '\\' if self.peek().is_some_and(|c| c.is_ascii_digit() && c != '0') => {
                let c = self.peek().expect("a digit");
                self.i += 1;
                assert!(!self.ignore_case, "a backreference with the i flag");
                Node::Backref(c.to_digit(10).expect("a digit") as usize)
            }
            '\\' => match self.escape() {
                Ok(code) => match scalar(code) {
                    Some(c) => self.folded(Node::Char(c)),
                    None => Node::Class(Class {
                        negated: false,
                        items: &[],
                    }),
                },
                Err(item) => Node::Class(Class {
                    negated: false,
                    items: leak(vec![item]),
                }),
            },
            '[' => {
                let class = self.class();
                self.folded(class)
            }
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
            c => self.folded(Node::Char(c)),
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
                    Ok(code) => code,
                    Err(item) => {
                        items.push(item);
                        continue;
                    }
                }
            } else {
                c as u32
            };
            if self.peek() == Some('-') && self.src.get(self.i + 1).is_some_and(|&c| c != ']') {
                self.i += 1;
                let c = self.peek().expect("a range's end");
                self.i += 1;
                let last = if c == '\\' {
                    self.escape().expect("a character")
                } else {
                    c as u32
                };
                push_range(&mut items, first, last);
            } else {
                push_range(&mut items, first, first);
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
type Captures = Vec<Option<(usize, usize)>>;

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
            Node::Backref(n) => match caps.get(*n).copied().flatten() {
                Some((a, b)) => {
                    let text = &self.input[a..b];
                    self.input[i..].starts_with(text) && self.seq(rest, i + text.len(), caps, k)
                }
                None => self.seq(rest, i, caps, k),
            },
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
        // The tests match short inputs: a call per iteration will do.
        {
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
        }
    }
}

/// A pattern's tree.
#[derive(Debug)]
pub(super) struct Tree {
    alt: Alt,
    groups: usize,
    anchored: bool,
    global: bool,
    /// Text every match has, at or after its start: the runs of characters
    /// of a pattern of one alternative, outside its groups.
    pub(super) required: &'static [&'static str],
}

impl Tree {
    /// The tree of `source` (a pattern known to be valid).
    pub(super) fn new(source: &str, flags: &str) -> Tree {
        assert!(
            flags.chars().all(|f| "giuy".contains(f)),
            "unsupported flags {flags:?}"
        );
        let src: Vec<char> = source.chars().collect();
        let mut parser = Parser {
            src: &src,
            i: 0,
            groups: 0,
            ignore_case: flags.contains('i'),
            unicode: flags.contains('u'),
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
        Tree {
            alt,
            groups: parser.groups,
            anchored,
            global: flags.contains('g'),
            required: leak(required),
        }
    }
}

#[cfg(test)]
impl Tree {
    fn new_plain(source: &str) -> Tree {
        Tree::new(source, "")
    }
}

impl Search for Tree {
    fn groups(&self) -> usize {
        self.groups
    }

    fn start_from(&self, input: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {
        let at = |s: &str, i: usize, out: &mut [Span]| Search::at(self, s, i, out);
        search_with(input, from, last, out, self.anchored, at, |s, i| {
            self.next(s, i)
        })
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
            return false;
        }
        let matcher = Matcher { input };
        let mut caps: Captures = vec![None; self.groups + 1];
        let mut end = None;
        let found = matcher.alt(&self.alt, i, &mut caps, &mut |j, c| {
            c[0] = Some((i, j));
            end = Some(c.clone());
            true
        });
        match end.filter(|_| found) {
            Some(caps) => {
                if !out.is_empty() {
                    out[..caps.len()].copy_from_slice(&caps);
                }
                true
            }
            None => false,
        }
    }
}

/// The code generator of one pattern: its functions, each matching from
/// a place in the pattern and calling what follows (its continuation).
struct Gen {
    fns: Vec<String>,
    names: usize,
    repeats: usize,
    /// Whether a lookahead calls `yes`.
    yes: bool,
}

/// The parameters of every generated function.
const PARAMS: &str = "s: &str, i: usize, st: &mut S";

impl Gen {
    fn name(&mut self) -> String {
        self.names += 1;
        format!("f{}", self.names)
    }

    fn define(&mut self, name: &str, body: &str) {
        self.fns
            .push(format!("fn {name}({PARAMS}) -> bool {{\n{body}\n}}\n"));
    }

    fn function(&mut self, body: &str) -> String {
        let name = self.name();
        self.define(&name, body);
        name
    }

    /// An expression: whether one of `alt`'s alternatives, then `k`,
    /// matches at `i`.
    fn alt(&mut self, alt: &Alt, k: &str) -> String {
        let calls: Vec<String> = alt
            .0
            .iter()
            .map(|seq| format!("{}(s, i, st)", self.seq(seq, k)))
            .collect();
        calls.join(" || ")
    }

    /// The function matching `seq`, then `k`.
    fn seq(&mut self, seq: &[Node], k: &str) -> String {
        let mut k = k.to_string();
        let mut end = seq.len();
        while end > 0 {
            let mut start = end;
            while start > 0 && matches!(seq[start - 1], Node::Char(_)) {
                start -= 1;
            }
            if start < end {
                let text: String = seq[start..end]
                    .iter()
                    .map(|n| match n {
                        Node::Char(c) => *c,
                        _ => unreachable!(),
                    })
                    .collect();
                k = self.function(&format!(
                    "s[i..].starts_with({text:?}) && {k}(s, i + {}, st)",
                    text.len()
                ));
                end = start;
            } else {
                k = self.node(&seq[end - 1], &k);
                end -= 1;
            }
        }
        k
    }

    /// The function matching `node`, then `k`.
    fn node(&mut self, node: &Node, k: &str) -> String {
        if let Some(test) = single(node) {
            return self.function(&format!(
                "match s[i..].chars().next() {{\n    Some(c) if {test} => {k}(s, i + c.len_utf8(), st),\n    _ => false,\n}}"
            ));
        }
        match node {
            Node::Start => self.function(&format!("i == 0 && {k}(s, i, st)")),
            Node::End => self.function(&format!("i == s.len() && {k}(s, i, st)")),
            Node::Group(alt, None) if alt.0.len() == 1 => self.seq(alt.0[0], k),
            Node::Group(alt, None) => {
                let body = self.alt(alt, k);
                self.function(&body)
            }
            Node::Group(alt, Some(g)) => {
                let close = self.function(&format!(
                    "let before = st.caps[{g}];\n\
                     st.caps[{g}] = Some((st.open[{g}], i));\n\
                     if {k}(s, i, st) {{\n    return true;\n}}\n\
                     st.caps[{g}] = before;\n\
                     false"
                ));
                let body = self.alt(alt, &close);
                self.function(&format!(
                    "let saved = st.open[{g}];\n\
                     st.open[{g}] = i;\n\
                     let found = {body};\n\
                     st.open[{g}] = saved;\n\
                     found"
                ))
            }
            Node::Backref(n) => self.function(&format!(
                "match st.caps[{n}] {{\n    Some((a, b)) => {{\n        let len = b - a;\n        \
                 s[i..].starts_with(&s[a..b]) && {k}(s, i + len, st)\n    }}\n    \
                 None => {k}(s, i, st),\n}}"
            )),
            Node::Look(alt, negated) => {
                self.yes = true;
                let body = self.alt(alt, "yes");
                self.function(&format!(
                    "let saved = st.caps;\n\
                     let found = {body};\n\
                     if found == {negated} {{\n    st.caps = saved;\n    return false;\n}}\n\
                     {k}(s, i, st)"
                ))
            }
            Node::Repeat {
                node: inner,
                min,
                max,
                greedy,
            } => match single(inner) {
                Some(test) => self.function(&repeat_chars(&test, *min, *max, *greedy, k)),
                None => self.repeat(inner, (*min, *max, *greedy), k),
            },
            Node::Char(_) | Node::Any | Node::Class(_) => unreachable!(),
        }
    }

    /// The function matching `node` repeated (not one character) up to a
    /// bound, then `k`: as [`Matcher::repeat`] does, the count and the
    /// start of the iteration kept in the state (at most `max` calls
    /// deep; a pattern that repeats without bound is generated as states,
    /// by [`Machine`]).
    fn repeat(&mut self, node: &Node, (min, max, greedy): (usize, usize, bool), k: &str) -> String {
        let r = self.repeats;
        self.repeats += 1;
        assert!(
            max != usize::MAX,
            "a repetition of more than one character without bound is matched by states \
             (`Machine`), not in a lookahead"
        );
        let (enter, again, next) = (self.name(), self.name(), self.name());
        // After an iteration: another, unless it was empty (which ends the
        // repetition, as JavaScript's does).
        self.define(
            &next,
            &format!(
                "if i == st.start[{r}] {{\n    return false;\n}}\n\
                 let count = st.count[{r}];\n\
                 st.count[{r}] = count + 1;\n\
                 let found = {again}(s, i, st);\n\
                 st.count[{r}] = count;\n\
                 found"
            ),
        );
        let body = self.node(node, &next);
        let mut more = format!(
            "let saved = st.start[{r}];\n\
             st.start[{r}] = i;\n\
             let found = {body}(s, i, st);\n\
             st.start[{r}] = saved;\n\
             found"
        );
        more = format!("st.count[{r}] < {max} && {{\n{more}\n}}");
        let done = if min > 0 {
            format!("(st.count[{r}] >= {min} && {k}(s, i, st))")
        } else {
            format!("{k}(s, i, st)")
        };
        let body = if greedy {
            format!("{more} || {done}")
        } else {
            format!("{done} || {more}")
        };
        self.define(&again, &body);
        self.define(
            &enter,
            &format!(
                "let saved = (st.count[{r}], st.start[{r}]);\n\
                 st.count[{r}] = 0;\n\
                 let found = {again}(s, i, st);\n\
                 (st.count[{r}], st.start[{r}]) = saved;\n\
                 found"
            ),
        );
        enter
    }
}

/// Whether `alt`, outside its lookaheads, repeats more than one character
/// without bound: what [`Machine`] matches, as states.
fn repeats_groups(alt: &Alt) -> bool {
    fn node(n: &Node) -> bool {
        match n {
            Node::Group(alt, _) => repeats_groups(alt),
            Node::Repeat { node: n, max, .. } => {
                (*max == usize::MAX && single(n).is_none()) || node(n)
            }
            _ => false,
        }
    }
    alt.0.iter().any(|seq| seq.iter().any(node))
}

/// The code generator of a pattern that repeats more than one character
/// without bound: states of one loop, each matching a place in the
/// pattern and going on to the next (`pc`), the places to go back to on
/// a trail ([`super::Trail`]) rather than in calls, so that the match
/// goes on however long the input is, and goes back as a backtracking
/// matcher does, to the last place first (what a lookahead matches is
/// generated as calls, by `Gen`).
struct Machine {
    states: Vec<String>,
    calls: Gen,
}

impl Machine {
    /// A state, defined later.
    fn state(&mut self) -> usize {
        self.states.push(String::new());
        self.states.len() - 1
    }

    fn define(&mut self, n: usize, body: String) {
        self.states[n] = body;
    }

    fn defined(&mut self, body: String) -> usize {
        let n = self.state();
        self.define(n, body);
        n
    }

    /// The state matching one of `alt`'s alternatives, then `k`: each,
    /// and the next if what follows fails.
    fn alt(&mut self, alt: &Alt, k: usize) -> usize {
        let entries: Vec<usize> = alt.0.iter().map(|seq| self.seq(seq, k)).collect();
        let (&last, rest) = entries.split_last().expect("an alternative");
        rest.iter().rev().fold(last, |next, &entry| {
            self.defined(format!(
                "trail.push(Back::Try({next}, i));\npc = {entry};\ncontinue;"
            ))
        })
    }

    /// The state matching `seq`, then `k`.
    fn seq(&mut self, seq: &[Node], k: usize) -> usize {
        let mut k = k;
        let mut end = seq.len();
        while end > 0 {
            let mut start = end;
            while start > 0 && matches!(seq[start - 1], Node::Char(_)) {
                start -= 1;
            }
            if start + 1 < end {
                let text: String = seq[start..end]
                    .iter()
                    .map(|n| match n {
                        Node::Char(c) => *c,
                        _ => unreachable!(),
                    })
                    .collect();
                k = self.defined(format!(
                    "if s[i..].starts_with({text:?}) {{\ni += {};\npc = {k};\ncontinue;\n}}",
                    text.len()
                ));
                end = start;
            } else {
                k = self.node(&seq[end - 1], k);
                end -= 1;
            }
        }
        k
    }

    /// The state matching `node`, then `k`.
    fn node(&mut self, node: &Node, k: usize) -> usize {
        if let Some(test) = single(node) {
            return self.defined(format!(
                "if let Some(c) = s[i..].chars().next() {{\nif {test} {{\ni += c.len_utf8();\npc = {k};\ncontinue;\n}}\n}}"
            ));
        }
        match node {
            Node::Start => self.defined(format!("if i == 0 {{\npc = {k};\ncontinue;\n}}")),
            Node::End => self.defined(format!("if i == s.len() {{\npc = {k};\ncontinue;\n}}")),
            Node::Group(alt, None) => self.alt(alt, k),
            Node::Group(alt, Some(g)) => {
                let close = self.defined(format!(
                    "trail.push(Back::Cap({g}, st.caps[{g}]));\n\
                     st.caps[{g}] = Some((st.open[{g}], i));\n\
                     pc = {k};\ncontinue;"
                ));
                let body = self.alt(alt, close);
                self.defined(format!(
                    "trail.push(Back::Open({g}, st.open[{g}]));\n\
                     st.open[{g}] = i;\n\
                     pc = {body};\ncontinue;"
                ))
            }
            Node::Backref(n) => self.defined(format!(
                "match st.caps[{n}] {{\nSome((a, b)) => {{\nif s[i..].starts_with(&s[a..b]) {{\n\
                 i += b - a;\npc = {k};\ncontinue;\n}}\n}}\nNone => {{\npc = {k};\ncontinue;\n}}\n}}"
            )),
            Node::Look(alt, negated) => {
                self.calls.yes = true;
                let body = self.calls.alt(alt, "yes");
                // What the lookahead captured is undone as the rest is.
                let undo = if *negated {
                    ""
                } else {
                    "for (g, span) in saved.iter().enumerate() {\n\
                     if st.caps[g] != *span {\n\
                     trail.push(Back::Cap(g as u8, *span));\n}\n}\n"
                };
                self.defined(format!(
                    "let saved = st.caps;\n\
                     let found = {body};\n\
                     if found != {negated} {{\n{undo}pc = {k};\ncontinue;\n}}\n\
                     st.caps = saved;"
                ))
            }
            Node::Repeat {
                node: inner,
                min,
                max,
                greedy,
            } => match single(inner) {
                Some(test) => self.chars(&test, (*min, *max, *greedy), k),
                None => self.repeat(inner, (*min, *max, *greedy), k),
            },
            Node::Char(_) | Node::Any | Node::Class(_) => unreachable!(),
        }
    }

    /// The state matching characters that pass `test`, `min` to `max` of
    /// them, then `k`: the most first if `greedy` (then one fewer at a
    /// time, `Back::Fewer`), the fewest otherwise (then one more,
    /// `Back::More`).
    fn chars(&mut self, test: &str, (min, max, greedy): (usize, usize, bool), k: usize) -> usize {
        // One more character, at `j`.
        let take = format!(
            "match s[j..].chars().next() {{\nSome(c) if {test} => {{\nj += c.len_utf8();\nn += 1;\n}}\n_ => break,\n}}\n"
        );
        if greedy {
            let read = if max == usize::MAX {
                format!("loop {{\n{take}}}\n")
            } else {
                format!("while n < {max} {{\n{take}}}\n")
            };
            let fewer = format!(
                "if n > {min} {{\ntrail.push(Back::Fewer({k}, j, n, {min}));\n}}\ni = j;\npc = {k};\ncontinue;"
            );
            let go = if min > 0 {
                format!("if n >= {min} {{\n{fewer}\n}}")
            } else {
                fewer
            };
            return self.defined(format!("let mut j = i;\nlet mut n = 0usize;\n{read}{go}"));
        }
        let (more, step) = (self.state(), self.state());
        let bound = if max == usize::MAX {
            String::new()
        } else {
            format!("if run < {max} ")
        };
        self.define(
            more,
            format!("{bound}{{\ntrail.push(Back::More({step}, i, run));\n}}\npc = {k};\ncontinue;"),
        );
        self.define(
            step,
            format!(
                "if let Some(c) = s[i..].chars().next() {{\nif {test} {{\ni += c.len_utf8();\nrun += 1;\npc = {more};\ncontinue;\n}}\n}}"
            ),
        );
        if min == 0 {
            return self.defined(format!("run = 0;\npc = {more};\ncontinue;"));
        }
        self.defined(format!(
            "let mut j = i;\nlet mut n = 0usize;\nwhile n < {min} {{\n{take}}}\n\
             if n == {min} {{\ni = j;\nrun = n;\npc = {more};\ncontinue;\n}}"
        ))
    }

    /// The state matching `node` repeated (not one character), then `k`:
    /// as [`Matcher::repeat`] does, the count and the start of the
    /// iteration kept in the state, and an empty iteration ending the
    /// repetition (as JavaScript's does).
    fn repeat(&mut self, node: &Node, (min, max, greedy): (usize, usize, bool), k: usize) -> usize {
        let r = self.calls.repeats;
        self.calls.repeats += 1;
        let (again, next, more) = (self.state(), self.state(), self.state());
        let body = self.node(node, next);
        self.define(
            next,
            format!(
                "if i != st.start[{r}] {{\n\
                 trail.push(Back::Count({r}, st.count[{r}]));\n\
                 st.count[{r}] += 1;\n\
                 pc = {again};\ncontinue;\n}}"
            ),
        );
        self.define(
            more,
            format!(
                "trail.push(Back::Start({r}, st.start[{r}]));\n\
                 st.start[{r}] = i;\n\
                 pc = {body};\ncontinue;"
            ),
        );
        let enough = |then: String| {
            if min > 0 {
                format!("if st.count[{r}] >= {min} {{\n{then}\n}}")
            } else {
                then
            }
        };
        let below = |then: String| {
            if max == usize::MAX {
                then
            } else {
                format!("if st.count[{r}] < {max} {{\n{then}\n}}")
            }
        };
        let again_body = if greedy {
            // Another iteration, then (if it fails) the rest.
            let more = below(format!(
                "{}\npc = {more};\ncontinue;",
                enough(format!("trail.push(Back::Try({k}, i));"))
            ));
            if max == usize::MAX {
                more
            } else {
                format!("{more}\npc = {k};\ncontinue;")
            }
        } else {
            // The rest, then (if it fails) another iteration.
            let done = enough(format!(
                "{}\npc = {k};\ncontinue;",
                below(format!("trail.push(Back::Try({more}, i));"))
            ));
            if min > 0 {
                format!("{done}\npc = {more};\ncontinue;")
            } else {
                done
            }
        };
        self.define(again, again_body);
        self.defined(format!(
            "trail.push(Back::Count({r}, st.count[{r}]));\n\
             st.count[{r}] = 0;\n\
             pc = {again};\ncontinue;"
        ))
    }

    /// The module's `at`: the states, from `entry`, state 0 the end of a
    /// match.
    fn at(&self, entry: usize, groups: usize) -> String {
        assert!(
            self.states.len() <= usize::from(u16::MAX),
            "too many states"
        );
        let mut out = format!(
            "pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {{\n\
             let mut st = S::new();\n\
             st.open[0] = i;\n\
             let st = &mut st;\n\
             let mut trail = Trail::new();\n\
             let mut i = i;\n\
             let mut run = 0usize;\n\
             let mut pc = {entry};\n\
             loop {{\n\
             match pc {{\n\
             0 => {{\n\
             st.caps[0] = Some((st.open[0], i));\n\
             if !out.is_empty() {{\n\
             out[..{groups}].copy_from_slice(&st.caps);\n\
             }}\n\
             return true;\n\
             }}\n"
        );
        for (n, body) in self.states.iter().enumerate().skip(1) {
            writeln!(out, "{n} => {{\n{body}\n}}").expect("a string");
        }
        out.push_str(
            "_ => unreachable!(),\n\
             }\n\
             match back(s, &mut trail, st, &mut i, &mut run) {\n\
             Some(p) => pc = p,\n\
             None => return false,\n\
             }\n\
             }\n\
             }",
        );
        out
    }
}

/// `code` indented by its braces (the generated code is written flush
/// left).
fn indented(code: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for line in code.lines() {
        let line = line.trim();
        let code = without_literals(line);
        let closes = code.chars().take_while(|&c| c == '}').count();
        let opens = code.matches('{').count();
        let shuts = code.matches('}').count();
        if !line.is_empty() {
            let d = depth.saturating_sub(closes);
            out.push_str(&"    ".repeat(d));
            out.push_str(line);
        }
        out.push('\n');
        depth = (depth + opens).saturating_sub(shuts);
    }
    out
}

/// `line` without its character and string literals.
fn without_literals(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                        }
                        '"' => break,
                        _ => {}
                    }
                }
            }
            // A character literal (the code has no lifetimes).
            '\'' => {
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                        }
                        '\'' => break,
                        _ => {}
                    }
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// A Rust test of `c` for a node of one character.
/// Whether `alt` has a backreference.
fn has_backref(alt: &Alt) -> bool {
    fn node(n: &Node) -> bool {
        match n {
            Node::Backref(_) => true,
            Node::Group(alt, _) | Node::Look(alt, _) => has_backref(alt),
            Node::Repeat { node: n, .. } => node(n),
            _ => false,
        }
    }
    alt.0.iter().any(|seq| seq.iter().any(node))
}

fn single(node: &Node) -> Option<String> {
    Some(match node {
        Node::Char(x) => format!("c == {x:?}"),
        Node::Any => "is_dot(c)".into(),
        Node::Class(class) => {
            let mut ranges = Vec::new();
            let mut tests = Vec::new();
            for item in class.items {
                match *item {
                    ClassItem::Range(a, b) if a == b => ranges.push(format!("{a:?}")),
                    ClassItem::Range(a, b) => ranges.push(format!("{a:?}..={b:?}")),
                    ClassItem::Space => tests.push("is_js_space(c)".to_string()),
                    ClassItem::NotSpace => tests.push("!is_js_space(c)".to_string()),
                    ClassItem::Digit => tests.push("c.is_ascii_digit()".to_string()),
                    ClassItem::NotDigit => tests.push("!c.is_ascii_digit()".to_string()),
                    ClassItem::Word => tests.push("is_word(c)".to_string()),
                    ClassItem::NotWord => tests.push("!is_word(c)".to_string()),
                }
            }
            if !ranges.is_empty() {
                tests.insert(0, format!("matches!(c, {})", ranges.join(" | ")));
            }
            let test = if tests.is_empty() {
                "false".to_string()
            } else {
                tests.join(" || ")
            };
            if class.negated {
                format!("!({test})")
            } else if tests.len() > 1 {
                format!("({test})")
            } else {
                test
            }
        }
        _ => return None,
    })
}

/// The body of a function matching characters that pass `test`, `min` to
/// `max` of them, then `k`: as [`Matcher::seq`] does.
fn repeat_chars(test: &str, min: usize, max: usize, greedy: bool, k: &str) -> String {
    let step = format!(
        "match s[j..].chars().next() {{\nSome(c) if {test} => {{\nj += c.len_utf8();\nn += 1;\n}}\n_ => {},\n}}\n",
        if greedy { "break" } else { "return false" }
    );
    let mut out = String::from("let mut j = i;\nlet mut n = 0usize;\n");
    if greedy {
        // As many as there are, then fewer, the most first.
        if max == usize::MAX {
            writeln!(out, "loop {{\n{step}}}").expect("a string");
        } else {
            writeln!(out, "while n < {max} {{\n{step}}}").expect("a string");
        }
        if min > 0 {
            writeln!(out, "if n < {min} {{\nreturn false;\n}}").expect("a string");
        }
        write!(
            out,
            "loop {{\nif {k}(s, j, st) {{\nreturn true;\n}}\nif n == {min} {{\nreturn false;\n}}\n\
             j -= s[..j].chars().next_back().map_or(0, char::len_utf8);\nn -= 1;\n}}"
        )
        .expect("a string");
    } else {
        // As few as will do: one more at a time.
        let done = if min > 0 {
            format!("n >= {min} && {k}(s, j, st)")
        } else {
            format!("{k}(s, j, st)")
        };
        let at_max = if max == usize::MAX {
            String::new()
        } else {
            format!("if n == {max} {{\nreturn false;\n}}\n")
        };
        write!(
            out,
            "loop {{\nif {done} {{\nreturn true;\n}}\n{at_max}{step}}}"
        )
        .expect("a string");
        if min == 0 && max == usize::MAX {
            out = out
                .replace("n += 1;\n", "")
                .replace("let mut n = 0usize;\n", "");
        }
    }
    out
}

impl Tree {
    /// The pattern as Rust: a module whose `at` matches it (what
    /// `regexps_data.rs` holds), named `name`.
    pub(super) fn to_rust(&self, name: &str) -> String {
        assert!(self.groups < MAX_GROUPS, "more groups than MAX_GROUPS");
        let mut g = Gen {
            fns: Vec::new(),
            names: 0,
            repeats: 0,
            yes: false,
        };
        let states = repeats_groups(&self.alt);
        let (body, at) = if states {
            let mut m = Machine {
                states: vec![String::new()],
                calls: g,
            };
            let entry = m.alt(&self.alt, 0);
            let at = m.at(entry, self.groups + 1);
            g = m.calls;
            (String::new(), at)
        } else {
            (g.alt(&self.alt, "done"), String::new())
        };
        let (groups, repeats) = (self.groups + 1, g.repeats);
        let mut out = String::new();
        writeln!(
            out,
            "mod {name} {{\n\
             use super::*;\n\n\
             type S = St<{groups}, {repeats}>;\n"
        )
        .expect("a string");
        if states {
            out.push_str(&at);
            out.push('\n');
        } else {
            writeln!(
                out,
                "pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {{\n\
                 let mut st = S::new();\n\
                 st.open[0] = i;\n\
                 let st = &mut st;\n\
                 if {body} {{\n\
                 if !out.is_empty() {{\n\
                 out[..{groups}].copy_from_slice(&st.caps);\n\
                 }}\n\
                 true\n\
                 }} else {{\n\
                 false\n\
                 }}\n\
                 }}\n\n\
                 fn done({PARAMS}) -> bool {{\n\
                 st.caps[0] = Some((st.open[0], i));\n\
                 let _ = s;\n\
                 true\n\
                 }}"
            )
            .expect("a string");
        }
        if g.yes {
            out.push_str("\nfn yes(_: &str, _: usize, _: &mut S) -> bool {\ntrue\n}\n");
        }
        let search = match (self.one_char(), self.lead()) {
            (Some(node), _) => {
                let test = single(node).expect("one character");
                format!("search_char(s, from, last, out, |c| {test})")
            }
            (None, Some(node)) => {
                let test = single(node).expect("one character");
                format!(
                    "search_with(s, from, last, out, false, at, |s, i| past_run(s, i, |c| {test}))"
                )
            }
            (None, None) => format!(
                "search_with(s, from, last, out, {}, at, next_char)",
                self.anchored
            ),
        };
        write!(
            out,
            "\npub(super) fn search(s: &str, from: usize, last: usize, out: &mut [Span]) -> Option<usize> {{\n\
             {search}\n\
             }}\n"
        )
        .expect("a string");
        for f in g.fns.iter().rev() {
            write!(out, "\n{f}").expect("a string");
        }
        out.push_str("}\n");
        indented(&out)
    }

    /// The pattern's `RegExp`, its matcher the module `name`.
    pub(super) fn regexp_rust(&self, name: &str) -> String {
        format!(
            "RegExp {{ at: {name}::at, groups: {}, anchored: {}, global: {}, required: &{:?}, search: {name}::search }}",
            self.groups, self.anchored, self.global, self.required
        )
    }

    /// Where a search tries next after a failed try at `i`: past the run
    /// [`Tree::lead`] starts a match with, if any.
    pub(super) fn next(&self, input: &str, i: usize) -> Option<usize> {
        match self.lead() {
            Some(node) => past_run(input, i, |c| node.single(c) == Some(true)),
            None => next_char(input, i),
        }
    }

    /// The character the pattern is, when it is one (not anchored, and
    /// without groups): its search is for the first character it is
    /// ([`super::search_char`]).
    fn one_char(&self) -> Option<&'static Node> {
        let [[node]] = self.alt.0 else { return None };
        (!self.anchored && self.groups == 0 && node.single(' ').is_some()).then_some(node)
    }

    /// The character a match may start with a run of, when a failed try
    /// at one of them means a failed try after it (so a search goes past
    /// the run): the pattern is one alternative that starts with a
    /// repetition of one character without bound, and has no
    /// backreferences. (A match after the character, the repetition
    /// taking `n` of the run, is a match at it, the repetition taking
    /// `n + 1`: so `\s+$` searches a run of spaces once, not from each.)
    fn lead(&self) -> Option<&'static Node> {
        let [seq] = self.alt.0 else { return None };
        let Some(Node::Repeat {
            node,
            max: usize::MAX,
            ..
        }) = seq.first()
        else {
            return None;
        };
        (node.single(' ').is_some() && !has_backref(&self.alt)).then_some(*node)
    }
}

#[cfg(test)]
mod tests {
    use super::Tree;
    use crate::tex::regexp::Search;

    fn m(re: &str, s: &str) -> Option<String> {
        Tree::new(re, "").exec(s).map(|m| m.get(0).to_string())
    }

    #[test]
    fn searches_only_where_a_match_can_start() {
        // Every match of `a(.*?)b` has a `b` at or after its start.
        let re = Tree::new(r"\\a(.*?)b(.*?)c", "g");
        assert_eq!(re.required, ["\\a", "b", "c"]);
        assert_eq!(m(r"\\a(.*?)b(.*?)c", r"\a\a1b2c"), Some(r"\a\a1b2c".into()));
        assert_eq!(m(r"\\a(.*?)b(.*?)c", r"\a1b2\a"), None);
        assert_eq!(m(r"x(.*?)b", "x\nb xb"), Some("xb".into()));
        assert_eq!(
            re.replace(&r"\a b c\a".repeat(3), "[$1|$2]"),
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
        let re = Tree::new(r"\\overset{(.*?)}{\\long(.*?)}", "g");
        assert_eq!(
            re.replace(r"\overset{A}{\longrightarrow}x", "[$2:$1]"),
            "[rightarrow:A]x"
        );
        assert_eq!(Tree::new(r"\s*$", "g").replace("a, ", ""), "a,");
        let groups = Tree::new_plain(r"^(a)?(b)").exec("b").unwrap();
        assert_eq!(groups.groups[1], None);
    }
}
