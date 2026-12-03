//! mhchemParser 4.2.1's `_mhchemParser` (`mhchemParser.ts`): the state
//! machines that read `\ce` and `\pu` syntax into a list of parts
//! ([`Parsed`]), which [`super::texify`] writes as TeX.
//!
//! The patterns, the machines' transition tables and their actions are
//! mhchemParser's, in its order and under its names; the patterns that are
//! regular expressions are its JavaScript sources, matched by
//! [`crate::regexp`].
//!
//! mhchemParser is Copyright (c) 2015-2023 Martin Hensel, under the Apache
//! License 2.0.

use crate::regexp::{RegExp, is_js_space, re};
use crate::stack::{Calls, Frame, Out};

/// Maximum recursion depth for mhchem nested expressions.
pub(crate) const MAX_DEPTH: usize = 800;

/// An error mhchemParser throws: `[id, message]`.
pub(crate) type Error = (&'static str, String);

/// `Parsed`: a part of the parse.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Parsed {
    /// A string, written as it is.
    Str(String),
    /// `{ type_ }`.
    Type(&'static str),
    /// `{ type_, p1 }`, `p1` a string.
    P1(&'static str, String),
    /// `{ type_, p1 }`, `p1` parsed.
    P1List(&'static str, Vec<Parsed>),
    /// `{ type_, p1, p2 }`, strings.
    P1P2(&'static str, String, String),
    /// `{ type_, p1, p2 }`, parsed.
    P1P2List(&'static str, Vec<Parsed>, Vec<Parsed>),
    /// `{ type_: 'chemfive', a, b, p, o, q, d, dType }`.
    Chemfive(Box<Chemfive>),
    /// `{ type_: 'bond', kind_ }`.
    Bond(String),
    /// `{ type_: 'operator', kind_ }`.
    Operator(String),
    /// `{ type_: 'color', color1, color2 }`.
    Color(String, Vec<Parsed>),
    /// `{ type_: 'color0', color }`.
    Color0(String),
    /// `{ type_: 'arrow', r, rd, rq }`.
    Arrow(String, Vec<Parsed>, Vec<Parsed>),
}

/// The parts of a `chemfive`: amount, superscript and subscript before,
/// the formula, subscript and superscript after, and the superscript's
/// kind (`dType`: `kv`, `oxidation` or none).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chemfive {
    pub a: Vec<Parsed>,
    pub b: Vec<Parsed>,
    pub p: Vec<Parsed>,
    pub o: Vec<Parsed>,
    pub q: Vec<Parsed>,
    pub d: Vec<Parsed>,
    pub d_type: Option<&'static str>,
}

/// A pattern's match (`match_`): a string, or the groups of a regular
/// expression with more than one (`undefined` for those not matched).
#[derive(Debug, Clone)]
pub(crate) enum M {
    S(String),
    A(Vec<Option<String>>),
}

impl M {
    /// The match as JavaScript makes it a string (an array joined by `,`).
    fn s(&self) -> String {
        match self {
            M::S(s) => s.clone(),
            M::A(v) => v
                .iter()
                .map(|s| s.as_deref().unwrap_or(""))
                .collect::<Vec<_>>()
                .join(","),
        }
    }

    /// `m[i]` of an array (`undefined` as `None`).
    fn at(&self, i: usize) -> Option<&str> {
        match self {
            M::A(v) => v.get(i).and_then(|s| s.as_deref()),
            M::S(s) => s.get(i..i + 1),
        }
    }
}

/// A match and the input after it (`{ match_, remainder }`).
type MatchResult<'a> = Option<(M, &'a str)>;

/// An action's option.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Opt {
    None,
    Str(&'static str),
    Num(u8),
    Bool(bool),
}

/// `{ type_, option }`: an action of a task.
#[derive(Debug)]
pub(crate) struct Act {
    pub type_: &'static str,
    pub option: Opt,
}

/// A task: its actions, the next state, whether the input is read again
/// (`revisit`) and whether the next transitions are tried too
/// (`toContinue`).
#[derive(Debug)]
pub(crate) struct Task {
    pub action: &'static [Act],
    /// The next state's name (the built machine has its number).
    #[cfg(test)]
    pub next_state: Option<&'static str>,
    pub revisit: bool,
    pub to_continue: bool,
}

/// A machine's transitions as written (`TransitionsRaw`): for each pattern
/// (or `|`-separated patterns), for each state (or `|`-separated states,
/// `*` for all) the task.
pub(crate) type TransitionsRaw = &'static [(&'static str, &'static [(&'static str, Task)])];

/// A built machine (`Transitions`), made when the program is built
/// ([`super::machines`]): each state's transitions, the states by number.
pub(crate) struct Machine {
    pub name: &'static str,
    /// The number of the state `0`, where the machine starts.
    pub start: u8,
    /// The states' names, by number: first those with transitions of their
    /// own (`_mhchemCreateTransitions`'s), then those only gone to.
    #[cfg(test)]
    pub state_names: &'static [&'static str],
    /// How many states have transitions of their own.
    #[cfg(test)]
    pub own_states: usize,
    /// Each state's transitions, in order: a state without its own has
    /// those of `*` (`machine[state] || machine['*']`).
    pub states: &'static [&'static [Transition]],
}

/// A transition: a pattern, and the task when it matches.
pub(crate) struct Transition {
    /// The pattern's name.
    #[cfg(test)]
    pub name: &'static str,
    pub pattern: Pattern,
    pub task: &'static Task,
    /// The number of the task's next state.
    pub next: Option<u8>,
}

/// Whether a JavaScript property name is an array index, which objects
/// list first, in ascending order.
#[cfg(test)]
fn integer_key(key: &str) -> Option<u32> {
    if key == "0" || (!key.starts_with('0') && key.bytes().all(|b| b.is_ascii_digit())) {
        key.parse().ok()
    } else {
        None
    }
}

/// The places of `o`'s entries in JavaScript's property order.
#[cfg(test)]
fn js_order<T>(entries: &[(&'static str, T)]) -> Vec<usize> {
    let mut ints: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| integer_key(e.0).map(|n| (n, i)))
        .collect();
    ints.sort_by_key(|(n, _)| *n);
    let mut out: Vec<_> = ints.into_iter().map(|(_, i)| i).collect();
    out.extend((0..entries.len()).filter(|&i| integer_key(entries[i].0).is_none()));
    out
}

/// A state and its transitions: each pattern with its task's place in
/// the raw transitions (see [`create_transitions`]).
#[cfg(test)]
pub(crate) type StateTransitions = (&'static str, Vec<(&'static str, (usize, usize))>);

/// `_mhchemCreateTransitions`: the transitions of each state, with `a|b`
/// patterns and states expanded and `*` put into every state, each task
/// by its place in `o` (pattern, state). Made when the program is built.
#[cfg(test)]
pub(crate) fn create_transitions(o: TransitionsRaw) -> Vec<StateTransitions> {
    let mut transitions: Vec<StateTransitions> = Vec::new();
    for i in js_order(o) {
        for j in js_order(o[i].1) {
            for s in o[i].1[j].0.split('|') {
                if !transitions.iter().any(|(t, _)| *t == s) {
                    transitions.push((s, Vec::new()));
                }
            }
        }
    }
    let states: Vec<&'static str> = transitions.iter().map(|(s, _)| *s).collect();
    for i in js_order(o) {
        let (pattern, by_state) = o[i];
        for j in js_order(by_state) {
            for s in by_state[j].0.split('|') {
                for p in pattern.split('|') {
                    let targets: Vec<&str> = if s == "*" { states.clone() } else { vec![s] };
                    for t in targets {
                        let list = &mut transitions
                            .iter_mut()
                            .find(|(x, _)| *x == t)
                            .expect("a state")
                            .1;
                        list.push((p, (i, j)));
                    }
                }
            }
        }
    }
    transitions
}

/// The machine named `name`, found when the program is compiled.
macro_rules! machine {
    ($name:expr) => {{
        const M: &Machine = crate::mhchem::machines::named($name);
        M
    }};
}

/// `patterns.patterns`: those that are regular expressions, by name, with
/// their JavaScript sources.
pub(crate) const REGEXP_PATTERNS: &[(&str, &str)] = &[
    ("empty", r"^$"),
    ("else", r"^."),
    ("else2", r"^."),
    ("space", r"^\s"),
    ("space A", r"^\s(?=[A-Z\\$])"),
    ("space$", r"^\s$"),
    ("a-z", r"^[a-z]"),
    ("x", r"^x"),
    ("x$", r"^x$"),
    ("i$", r"^i$"),
    (
        "letters",
        r"^(?:[a-zA-Z\u03B1-\u03C9\u0391-\u03A9?@]|(?:\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\s+|\{\}|(?![a-zA-Z]))))+",
    ),
    (
        "\\greek",
        r"^\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\s+|\{\}|(?![a-zA-Z]))",
    ),
    (
        "one lowercase latin letter $",
        r"^(?:([a-z])(?:$|[^a-zA-Z]))$",
    ),
    (
        "$one lowercase latin letter$ $",
        r"^\$(?:([a-z])(?:$|[^a-zA-Z]))\$$",
    ),
    (
        "one lowercase greek letter $",
        r"^(?:\$?[\u03B1-\u03C9]\$?|\$?\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega)\s*\$?)(?:\s+|\{\}|(?![a-zA-Z]))$",
    ),
    ("digits", r"^[0-9]+"),
    (
        "-9.,9",
        r"^[+\-]?(?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))",
    ),
    ("-9.,9 no missing 0", r"^[+\-]?[0-9]+(?:[.,][0-9]+)?"),
    (
        "(-)(9)^(-9)",
        r"^(\+\-|\+\/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+)?)\^([+\-]?[0-9]+|\{[+\-]?[0-9]+\})",
    ),
    ("_{(state of aggregation)}$", r"^_\{(\([a-z]{1,3}\))\}"),
    ("{[(", r"^(?:\\\{|\[|\()"),
    (")]}", r"^(?:\)|\]|\\\})"),
    (", ", r"^[,;]\s*"),
    (",", r"^[,;]"),
    (".", r"^[.]"),
    (". __* ", r"^([.\u22C5\u00B7\u2022]|[*])\s*"),
    ("...", r"^\.\.\.(?=$|[^.])"),
    ("^a", r"^\^([0-9]+|[^\\_])"),
    ("^\\x", r"^\^(\\[a-zA-Z]+)\s*"),
    ("^(-1)", r"^\^(-?\d+)"),
    ("'", r"^'"),
    ("_9", r"^_([+\-]?[0-9]+|[^\\])"),
    ("_\\x", r"^_(\\[a-zA-Z]+)\s*"),
    ("^_", r"^(?:\^(?=_)|\_(?=\^)|[\^_]$)"),
    ("{}^", r"^\{\}(?=\^)"),
    ("{}", r"^\{\}"),
    ("=<>", r"^[=<>]"),
    ("#", r"^[#\u2261]"),
    ("+", r"^\+"),
    ("-$", r"^-(?=[\s_},;\]/]|$|\([a-z]+\))"),
    ("-9", r"^-(?=[0-9])"),
    ("- orbital overlap", r"^-(?=(?:[spd]|sp)(?:$|[\s,;\)\]\}]))"),
    ("-", r"^-"),
    ("pm-operator", r"^(?:\\pm|\$\\pm\$|\+-|\+\/-)"),
    (
        "operator",
        r"^(?:\+|(?:[\-=<>]|<<|>>|\\approx|\$\\approx\$)(?=\s|$|-?[0-9]))",
    ),
    ("arrowUpDown", r"^(?:v|\(v\)|\^|\(\^\))(?=$|[\s,;\)\]\}])"),
    (
        "->",
        r"^(?:<->|<-->|->|<-|<=>>|<<=>|<=>|[\u2192\u27F6\u21CC])",
    ),
    ("CMT", r"^[CMT](?=\[)"),
    ("1st-level escape", r"^(&|\\\\|\\hline)\s*"),
    ("\\,", r"^(?:\\[,\ ;:])"),
    ("\\ca", r"^\\ca(?:\s+|(?![a-zA-Z]))"),
    ("\\x", r"^(?:\\[a-zA-Z]+\s*|\\[_&{}%])"),
    (
        "orbital",
        r"^(?:[0-9]{1,2}[spdfgh]|[0-9]{0,2}sp)(?=$|[^a-zA-Z])",
    ),
    ("others", r"^[\/~|]"),
    (
        "oxidation$",
        r"^(?:[+-][IVX]+|(?:\\pm|\$\\pm\$|\+-|\+\/-)\s*0)$",
    ),
    (
        "d-oxidation$",
        r"^(?:[+-]?[IVX]+|(?:\\pm|\$\\pm\$|\+-|\+\/-)\s*0)$",
    ),
    (
        "1/2$",
        r"^[+\-]?(?:[0-9]+|\$[a-z]\$|[a-z])\/[0-9]+(?:\$[a-z]\$|[a-z])?$",
    ),
    ("(KV letters),", r"^(?:[A-Z][a-z]{0,2}|i)(?=,)"),
    (
        "uprightEntities",
        r"^(?:pH|pOH|pC|pK|iPr|iBu)(?=$|[^a-zA-Z])",
    ),
    ("/", r"^\s*(\/)\s*"),
    ("//", r"^\s*(\/\/)\s*"),
    ("*", r"^\s*[*.]\s*"),
];

/// An argument of `findObserveGroups`: a string (`""` for none) or a
/// regular expression.
#[derive(Clone, Copy)]
enum Pat {
    S(&'static str),
    R(&'static RegExp),
}

impl Pat {
    /// JavaScript's truth of the argument: a regular expression, or a
    /// string that is not empty.
    fn truthy(self) -> bool {
        match self {
            S(s) => !s.is_empty(),
            Pat::R(_) => true,
        }
    }

    /// `_match`: the length of what `self` matches at the start of `input`.
    fn match_len(self, input: &str) -> Option<usize> {
        match self {
            S(s) => input.starts_with(s).then_some(s.len()),
            Pat::R(re) => re.end(input),
        }
    }
}

/// The second group of `findObserveGroups`: `beg2Excl`, `beg2Incl`,
/// `end2Incl`, `end2Excl`.
type Second = (Pat, Pat, Pat, Pat);

/// `findObserveGroups(input, begExcl, begIncl, endIncl, endExcl, ...)`: a
/// group from `begExcl` (left out) and `begIncl` (kept) to `endIncl`
/// (kept) or `endExcl` (left out), braces in it balanced; then, with
/// `second`, a second group after it, the two joined if `combine`.
fn find_observe_groups(
    input: &str,
    (beg_excl, beg_incl, end_incl, end_excl): (Pat, Pat, Pat, Pat),
    second: Option<Second>,
    combine: bool,
) -> Result<MatchResult<'_>, Error> {
    // `_findObserveGroups`: where `end_chars` matches at brace level 0.
    let find =
        |input: &str, mut i: usize, end_chars: Pat| -> Result<Option<(usize, usize)>, Error> {
            let mut braces = 0usize;
            while i < input.len() {
                let a = input[i..].chars().next().expect("a character");
                let found = end_chars.match_len(&input[i..]);
                if let (Some(len), 0) = (found, braces) {
                    return Ok(Some((i, i + len)));
                } else if a == '{' {
                    braces += 1;
                } else if a == '}' {
                    if braces == 0 {
                        return Err((
                            "ExtraCloseMissingOpen",
                            "Extra close brace or missing open brace".into(),
                        ));
                    }
                    braces -= 1;
                }
                i += a.len_utf8();
            }
            Ok(None)
        };
    let Some(len) = beg_excl.match_len(input) else {
        return Ok(None);
    };
    let input = &input[len..];
    let Some(len) = beg_incl.match_len(input) else {
        return Ok(None);
    };
    let end_chars = if end_incl.truthy() {
        end_incl
    } else {
        end_excl
    };
    let Some((begin, end)) = find(input, len, end_chars)? else {
        return Ok(None);
    };
    let match1 = &input[..if end_incl.truthy() { end } else { begin }];
    match second {
        Some(second) if second.0.truthy() || second.1.truthy() => {
            let Some((group2, rest)) = find_observe_groups(&input[end..], second, None, false)?
            else {
                return Ok(None);
            };
            let group2 = group2.s();
            let m = if combine {
                M::S(format!("{match1}{group2}"))
            } else {
                M::A(vec![Some(match1.to_string()), Some(group2)])
            };
            Ok(Some((m, rest)))
        }
        _ => Ok(Some((M::S(match1.to_string()), &input[end..]))),
    }
}

/// `findObserveGroups` of one group.
fn fog<'a>(
    input: &'a str,
    beg_excl: Pat,
    beg_incl: Pat,
    end_incl: Pat,
    end_excl: Pat,
) -> Result<MatchResult<'a>, Error> {
    find_observe_groups(input, (beg_excl, beg_incl, end_incl, end_excl), None, false)
}

/// `findObserveGroups` of two groups.
fn fog2<'a>(
    input: &'a str,
    first: (Pat, Pat, Pat, Pat),
    second: Second,
    combine: bool,
) -> Result<MatchResult<'a>, Error> {
    find_observe_groups(input, first, Some(second), combine)
}

use Pat::S;

/// `/^\\[a-zA-Z]+\{/`.
fn cs_brace() -> Pat {
    Pat::R(re!(r"^\\[a-zA-Z]+\{"))
}

/// The input from `m`'s end: `input.substr(match[0].length)`.
fn after(input: &str, len: usize) -> &str {
    &input[len..]
}

/// A pattern's matcher: what it matches at the start of the input.
pub(crate) type PatternFn = for<'a> fn(&'a str) -> Result<MatchResult<'a>, Error>;

/// A pattern of `patterns.patterns`: a regular expression, or a function.
#[derive(Clone, Copy)]
pub(crate) enum Pattern {
    Re(&'static RegExp),
    Fn(PatternFn),
}

impl Pattern {
    /// `patterns.match_(m, input)`: whether the pattern matches at the
    /// start of `input`, and what.
    pub(crate) fn matches(self, input: &str) -> Result<MatchResult<'_>, Error> {
        match self {
            Pattern::Fn(f) => f(input),
            Pattern::Re(re) => {
                let Some(found) = re.exec(input) else {
                    return Ok(None);
                };
                let rest = after(input, found.end);
                if found.groups.len() > 2 {
                    Ok(Some((M::A(found.groups[1..].to_vec()), rest)))
                } else {
                    let m = match found.groups.get(1) {
                        Some(Some(g)) if !g.is_empty() => g.clone(),
                        _ => found.get(0).to_string(),
                    };
                    Ok(Some((M::S(m), rest)))
                }
            }
        }
    }
}

/// The patterns that are functions, by name.
const FN_PATTERNS: &[(&str, PatternFn)] = &[
    ("(-)(9.,9)(e)(99)", patterns::number_with_exponent),
    ("state of aggregation $", patterns::state_of_aggregation),
    ("^{(...)}", patterns::sup_braced),
    ("^($...$)", patterns::sup_math),
    ("^\\x{}{}", patterns::sup_command2),
    ("^\\x{}", patterns::sup_command),
    ("_{(...)}", patterns::sub_braced),
    ("_($...$)", patterns::sub_math),
    ("_\\x{}{}", patterns::sub_command2),
    ("_\\x{}", patterns::sub_command),
    ("{...}", patterns::braces),
    ("{(...)}", patterns::braced),
    ("$...$", patterns::math),
    ("${(...)}$__$(...)$", patterns::math_group),
    ("\\bond{(...)}", patterns::bond),
    ("[(...)]", patterns::brackets),
    ("\\x{}{}", patterns::command2),
    ("\\x{}", patterns::command),
    ("\\frac{(...)}", patterns::frac),
    ("\\overset{(...)}", patterns::overset),
    ("\\underset{(...)}", patterns::underset),
    ("\\underbrace{(...)}", patterns::underbrace),
    ("\\color{(...)}", patterns::color),
    ("\\color{(...)}{(...)}", patterns::color2),
    ("\\ce{(...)}", patterns::ce),
    ("\\pu{(...)}", patterns::pu),
    ("amount", patterns::amount),
    ("amount2", patterns::amount),
    ("formula$", patterns::formula),
];

/// The pattern named `name`. Used in a constant (as `pattern!` does), it
/// is found when the program is compiled, and a name not in
/// `patterns.patterns` is an error then.
pub(crate) const fn pattern(name: &str) -> Pattern {
    let mut i = 0;
    while i < FN_PATTERNS.len() {
        if crate::regexp::same(FN_PATTERNS[i].0, name) {
            return Pattern::Fn(FN_PATTERNS[i].1);
        }
        i += 1;
    }
    let mut i = 0;
    while i < REGEXP_PATTERNS.len() {
        if crate::regexp::same(REGEXP_PATTERNS[i].0, name) {
            return Pattern::Re(crate::regexp::compiled(REGEXP_PATTERNS[i].1));
        }
        i += 1;
    }
    panic!("a pattern mhchemParser does not have")
}

/// Whether mhchemParser's pattern `name` is a function.
#[cfg(test)]
pub(crate) fn is_fn_pattern(name: &str) -> bool {
    FN_PATTERNS.iter().any(|(n, _)| *n == name)
}

/// `patterns.match_(m, input)` of the pattern named `m`, found when the
/// program is compiled.
macro_rules! match_ {
    ($name:expr, $input:expr) => {{
        const P: Pattern = pattern($name);
        P.matches($input)
    }};
}

/// The patterns that are functions (`patterns.patterns`).
mod patterns {
    use super::*;

    /// The pattern `(-)(9.,9)(e)(99)`.
    pub(super) fn number_with_exponent(input: &str) -> Result<MatchResult<'_>, Error> {
        let re = re!(
            r"^(\+\-|\+\/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))?(\((?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))\))?(?:(?:([eE])|\s*(\*|x|\\times|\u00D7)\s*10\^)([+\-]?[0-9]+|\{[+\-]?[0-9]+\}))?"
        );
        match re.exec(input) {
            Some(found) if found.end > 0 => Ok(Some((
                M::A(found.groups[1..].to_vec()),
                after(input, found.end),
            ))),
            _ => Ok(None),
        }
    }

    /// The pattern `state of aggregation $`.
    pub(super) fn state_of_aggregation(input: &str) -> Result<MatchResult<'_>, Error> {
        // ... or crystal system
        let a = fog(
            input,
            S(""),
            Pat::R(re!(r"^\([a-z]{1,3}(?=[\),])")),
            S(")"),
            S(""),
        )?;
        if let Some((_, rest)) = &a
            && re!(r"^($|[\s,;\)\]\}])").test(rest)
        {
            return Ok(a);
        }
        if let Some(found) = re!(r"^(?:\((?:\\ca\s?)?\$[amothc]\$\))").exec(input) {
            return Ok(Some((M::S(found.get(0).into()), after(input, found.end))));
        }
        Ok(None)
    }

    /// The pattern `^{(...)}`.
    pub(super) fn sup_braced(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("^{"), S(""), S(""), S("}"))
    }

    /// The pattern `^($...$)`.
    pub(super) fn sup_math(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("^"), S("$"), S("$"), S(""))
    }

    /// The pattern `^\x{}{}`.
    pub(super) fn sup_command2(input: &str) -> Result<MatchResult<'_>, Error> {
        fog2(
            input,
            (S("^"), cs_brace(), S("}"), S("")),
            (S(""), S("{"), S("}"), S("")),
            true,
        )
    }

    /// The pattern `^\x{}`.
    pub(super) fn sup_command(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("^"), cs_brace(), S("}"), S(""))
    }

    /// The pattern `_{(...)}`.
    pub(super) fn sub_braced(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("_{"), S(""), S(""), S("}"))
    }

    /// The pattern `_($...$)`.
    pub(super) fn sub_math(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("_"), S("$"), S("$"), S(""))
    }

    /// The pattern `_\x{}{}`.
    pub(super) fn sub_command2(input: &str) -> Result<MatchResult<'_>, Error> {
        fog2(
            input,
            (S("_"), cs_brace(), S("}"), S("")),
            (S(""), S("{"), S("}"), S("")),
            true,
        )
    }

    /// The pattern `_\x{}`.
    pub(super) fn sub_command(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("_"), cs_brace(), S("}"), S(""))
    }

    /// The pattern `{...}`.
    pub(super) fn braces(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S(""), S("{"), S("}"), S(""))
    }

    /// The pattern `{(...)}`.
    pub(super) fn braced(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("{"), S(""), S(""), S("}"))
    }

    /// The pattern `$...$`.
    pub(super) fn math(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S(""), S("$"), S("$"), S(""))
    }

    /// The pattern `${(...)}$__$(...)$`.
    pub(super) fn math_group(input: &str) -> Result<MatchResult<'_>, Error> {
        match fog(input, S("${"), S(""), S(""), S("}$"))? {
            Some(found) => Ok(Some(found)),
            None => fog(input, S("$"), S(""), S(""), S("$")),
        }
    }

    /// The pattern `\bond{(...)}`.
    pub(super) fn bond(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("\\bond{"), S(""), S(""), S("}"))
    }

    /// The pattern `[(...)]`.
    pub(super) fn brackets(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("["), S(""), S(""), S("]"))
    }

    /// The pattern `\x{}{}`.
    pub(super) fn command2(input: &str) -> Result<MatchResult<'_>, Error> {
        fog2(
            input,
            (S(""), cs_brace(), S("}"), S("")),
            (S(""), S("{"), S("}"), S("")),
            true,
        )
    }

    /// The pattern `\x{}`.
    pub(super) fn command(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S(""), cs_brace(), S("}"), S(""))
    }

    /// The pattern `\frac{(...)}`.
    pub(super) fn frac(input: &str) -> Result<MatchResult<'_>, Error> {
        fog2(
            input,
            (S("\\frac{"), S(""), S(""), S("}")),
            (S("{"), S(""), S(""), S("}")),
            false,
        )
    }

    /// The pattern `\overset{(...)}`.
    pub(super) fn overset(input: &str) -> Result<MatchResult<'_>, Error> {
        fog2(
            input,
            (S("\\overset{"), S(""), S(""), S("}")),
            (S("{"), S(""), S(""), S("}")),
            false,
        )
    }

    /// The pattern `\underset{(...)}`.
    pub(super) fn underset(input: &str) -> Result<MatchResult<'_>, Error> {
        fog2(
            input,
            (S("\\underset{"), S(""), S(""), S("}")),
            (S("{"), S(""), S(""), S("}")),
            false,
        )
    }

    /// The pattern `\underbrace{(...)}`.
    pub(super) fn underbrace(input: &str) -> Result<MatchResult<'_>, Error> {
        fog2(
            input,
            (S("\\underbrace{"), S(""), S(""), S("}_")),
            (S("{"), S(""), S(""), S("}")),
            false,
        )
    }

    /// The pattern `\color{(...)}`.
    pub(super) fn color(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("\\color{"), S(""), S(""), S("}"))
    }

    /// The pattern `\color{(...)}{(...)}`.
    pub(super) fn color2(input: &str) -> Result<MatchResult<'_>, Error> {
        let first = fog2(
            input,
            (S("\\color{"), S(""), S(""), S("}")),
            (S("{"), S(""), S(""), S("}")),
            false,
        )?;
        if first.is_some() {
            return Ok(first);
        }
        fog2(
            input,
            (S("\\color"), S("\\"), S(""), Pat::R(re!(r"^(?=\{)"))),
            (S("{"), S(""), S(""), S("}")),
            false,
        )
    }

    /// The pattern `\ce{(...)}`.
    pub(super) fn ce(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("\\ce{"), S(""), S(""), S("}"))
    }

    /// The pattern `\pu{(...)}`.
    pub(super) fn pu(input: &str) -> Result<MatchResult<'_>, Error> {
        fog(input, S("\\pu{"), S(""), S(""), S("}"))
    }

    /// The pattern `amount` and `amount2`.
    pub(super) fn amount(input: &str) -> Result<MatchResult<'_>, Error> {
        // e.g. 2, 0.5, 1/2, -2, n/2, +;  $a$ could be added later in parsing
        let re = re!(
            r"^(?:(?:(?:\([+\-]?[0-9]+\/[0-9]+\)|[+\-]?(?:[0-9]+|\$[a-z]\$|[a-z])\/[0-9]+|[+\-]?[0-9]+[.,][0-9]+|[+\-]?\.[0-9]+|[+\-]?[0-9]+)(?:[a-z](?=\s*[A-Z]))?)|[+\-]?[a-z](?=\s*[A-Z])|\+(?!\s))"
        );
        if let Some(found) = re.exec(input) {
            return Ok(Some((M::S(found.get(0).into()), after(input, found.end))));
        }
        if let Some((a, _)) = fog(input, S(""), S("$"), S("$"), S(""))? {
            // e.g. $2n-1$, $-$
            let a = a.s();
            let re = re!(
                r"^\$(?:\(?[+\-]?(?:[0-9]*[a-z]?[+\-])?[0-9]*[a-z](?:[+\-][0-9]*[a-z]?)?\)?|\+|-)\$$"
            );
            if let Some(found) = re.exec(&a) {
                let len = found.get(0).len();
                return Ok(Some((M::S(found.get(0).into()), after(input, len))));
            }
        }
        Ok(None)
    }

    /// The pattern `formula$`.
    pub(super) fn formula(input: &str) -> Result<MatchResult<'_>, Error> {
        if re!(r"^\([a-z]+\)$").test(input) {
            // state of aggregation = no formula
            return Ok(None);
        }
        let re = re!(
            r"^(?:[a-z]|(?:[0-9\ \+\-\,\.\(\)]+[a-z])+[0-9\ \+\-\,\.\(\)]*|(?:[a-z][0-9\ \+\-\,\.\(\)]+)+[a-z]?)$"
        );
        match re.exec(input) {
            Some(found) => Ok(Some((M::S(found.get(0).into()), after(input, found.end)))),
            None => Ok(None),
        }
    }
}

/// The buffer a machine fills as it reads (`Buffer`). JavaScript's
/// `undefined` is `None`; an empty string is as false as it.
#[derive(Debug, Default)]
struct Buffer {
    a: Option<String>,
    b: Option<String>,
    p: Option<String>,
    o: Option<String>,
    q: Option<String>,
    d: Option<String>,
    d_type: Option<&'static str>,
    r: Option<String>,
    rdt: Option<String>,
    rd: Option<String>,
    rqt: Option<String>,
    rq: Option<String>,
    rm: Option<String>,
    text: Option<String>,
    sb: bool,
    begins_with_bond: bool,
    parenthesis_level: i32,
    /// How much deeper [`go`] may recurse (not mhchemParser's).
    depth: usize,
}

impl Buffer {
    /// `for (const p in buffer) delete buffer[p]`, keeping `keep`'s
    /// (`parenthesisLevel` and `beginsWithBond`) if asked.
    fn clear(&mut self, keep: bool) {
        let (level, bond) = (self.parenthesis_level, self.begins_with_bond);
        *self = Buffer {
            depth: self.depth,
            ..Buffer::default()
        };
        if keep {
            self.parenthesis_level = level;
            self.begins_with_bond = bond;
        }
    }
}

/// JavaScript's truth of a buffer field.
fn t(s: &Option<String>) -> bool {
    s.as_deref().is_some_and(|s| !s.is_empty())
}

/// `field = (field || "") + m`.
fn append(field: &mut Option<String>, m: &str) {
    let mut s = field.take().unwrap_or_default();
    s.push_str(m);
    *field = Some(s);
}

/// What an action gives: nothing, a part, or parts.
enum Ret {
    None,
    One(Parsed),
    Many(Vec<Parsed>),
}

impl Ret {
    fn into_vec(self) -> Vec<Parsed> {
        let mut out = Vec::new();
        concat_array(&mut out, self);
        out
    }
}

/// `concatArray(a, b)`: `b`'s parts after `a`'s; a part that is a false
/// value (an empty string) is left out, as are none.
fn concat_array(a: &mut Vec<Parsed>, b: Ret) {
    match b {
        Ret::None => {}
        Ret::One(Parsed::Str(s)) if s.is_empty() => {}
        Ret::One(p) => a.push(p),
        Ret::Many(v) => a.extend(v),
    }
}

/// `go(input, stateMachine)`: parses `input` with `machine`, recursing (into `\ce{...}` in `\ce{...}`, ...) at most
/// `depth` deep (not mhchemParser's: deeper, its parse is the error for a
/// formula nested too deeply, as `\ce` in `\ce` nests the TeX it makes).
/// Grows the stack as it recurses.
pub(crate) async fn go(
    input: Option<&str>,
    machine: &'static Machine,
    depth: usize,
    calls: &Calls,
) -> Result<Vec<Parsed>, Error> {
    let Some(depth) = depth.checked_sub(1) else {
        return Err((
            "MaxDepth",
            format!("formula nested too deeply (more than {MAX_DEPTH} levels)"),
        ));
    };
    // Nothing to parse: no call.
    let Some(input) = input.filter(|s| !s.is_empty()) else {
        return Ok(Vec::new());
    };
    calls
        .call_with(|out| go_frame(input, machine, depth, calls, out))
        .await
}

/// [`go_in`]'s frame on the stack of calls (made by a function of its
/// own, as `go_in` calls [`go`], which calls it).
fn go_frame<'a>(
    input: &'a str,
    machine: &'static Machine,
    depth: usize,
    calls: &'a Calls,
    out: Out<Result<Vec<Parsed>, Error>>,
) -> Frame<'a> {
    calls.frame(|| async move { out.set(go_in(input, machine, depth, calls).await) })
}

async fn go_in(
    input: &str,
    machine: &'static Machine,
    depth: usize,
    calls: &Calls,
) -> Result<Vec<Parsed>, Error> {
    let mut state = machine.start;
    let mut buffer = Buffer {
        depth,
        ..Buffer::default()
    };
    let special = |c: char| {
        matches!(
            c,
            '\n' | '\u{2212}' | '\u{2013}' | '\u{2014}' | '\u{2010}' | '\u{2026}'
        )
    };
    let owned: std::borrow::Cow<'_, str> = if input.contains(special) {
        let mut s = String::with_capacity(input.len());
        for c in input.chars() {
            match c {
                '\n' => s.push(' '),
                '\u{2212}' | '\u{2013}' | '\u{2014}' | '\u{2010}' => s.push('-'),
                '\u{2026}' => s.push_str("..."),
                c => s.push(c),
            }
        }
        s.into()
    } else {
        input.into()
    };
    let mut input: &str = &owned;
    // Looks through the transitions, to execute a matching action.
    let mut last_input: Option<usize> = None;
    let mut watchdog = 10;
    let mut output: Vec<Parsed> = Vec::new();
    loop {
        if last_input != Some(input.len()) {
            watchdog = 10;
            last_input = Some(input.len());
        } else {
            watchdog -= 1;
        }
        // Find actions in transition table
        for t in machine.states[usize::from(state)] {
            let Some((m, remainder)) = t.pattern.matches(input)? else {
                continue;
            };
            let task = t.task;
            // Execute actions
            for act in task.action {
                let o = match machine_action(machine.name, act, &mut buffer, &m, calls).await? {
                    Some(o) => o,
                    None => match action(act, &mut buffer, &m, calls).await? {
                        Some(o) => o,
                        // Trying to use non-existing action
                        None => {
                            return Err((
                                "MhchemBugA",
                                format!("mhchem bug A. Please report. ({})", act.type_),
                            ));
                        }
                    },
                };
                concat_array(&mut output, o);
            }
            // Set next state, shorten input, continue with next character
            // (= apply only one transition per position).
            state = t.next.unwrap_or(state);
            if input.is_empty() {
                return Ok(output);
            }
            if !task.revisit {
                input = remainder;
            }
            if !task.to_continue {
                break;
            }
        }
        // Prevent infinite loop
        if watchdog <= 0 {
            // Unexpected character
            return Err(("MhchemBugU", "mhchem bug U. Please report.".into()));
        }
    }
}

/// The string option of an action.
fn opt_str(o: Opt) -> Option<&'static str> {
    match o {
        Opt::Str(s) => Some(s),
        _ => None,
    }
}

/// The generic actions (`actions`); `None` for one there is not.
async fn action(
    act: &Act,
    buffer: &mut Buffer,
    m: &M,
    calls: &Calls,
) -> Result<Option<Ret>, Error> {
    let ms = || m.s();
    Ok(Some(match act.type_ {
        "a=" => {
            append(&mut buffer.a, &ms());
            Ret::None
        }
        "b=" => {
            append(&mut buffer.b, &ms());
            Ret::None
        }
        "p=" => {
            append(&mut buffer.p, &ms());
            Ret::None
        }
        "o=" => {
            append(&mut buffer.o, &ms());
            Ret::None
        }
        "o=+p1" => {
            append(&mut buffer.o, opt_str(act.option).unwrap_or("undefined"));
            Ret::None
        }
        "q=" => {
            append(&mut buffer.q, &ms());
            Ret::None
        }
        "d=" => {
            append(&mut buffer.d, &ms());
            Ret::None
        }
        "rm=" => {
            append(&mut buffer.rm, &ms());
            Ret::None
        }
        "text=" => {
            append(&mut buffer.text, &ms());
            Ret::None
        }
        "insert" => Ret::One(Parsed::Type(opt_str(act.option).unwrap_or(""))),
        "insert+p1" => Ret::One(Parsed::P1(opt_str(act.option).unwrap_or(""), ms())),
        "insert+p1+p2" => Ret::One(Parsed::P1P2(
            opt_str(act.option).unwrap_or(""),
            m.at(0).unwrap_or("").into(),
            m.at(1).unwrap_or("").into(),
        )),
        "copy" => match m {
            M::S(s) => Ret::One(Parsed::Str(s.clone())),
            M::A(v) => Ret::Many(
                v.iter()
                    .map(|s| Parsed::Str(s.clone().unwrap_or_default()))
                    .collect(),
            ),
        },
        "write" => Ret::One(Parsed::Str(opt_str(act.option).unwrap_or("").into())),
        "rm" => Ret::One(Parsed::P1("rm", ms())),
        "text" => Ret::Many(go(Some(&ms()), machine!("text"), buffer.depth, calls).await?),
        "tex-math" => Ret::Many(go(Some(&ms()), machine!("tex-math"), buffer.depth, calls).await?),
        "tex-math tight" => {
            Ret::Many(go(Some(&ms()), machine!("tex-math tight"), buffer.depth, calls).await?)
        }
        "bond" => bond(m, act.option),
        "color0-output" => Ret::One(Parsed::Color0(ms())),
        "ce" => Ret::Many(go(Some(&ms()), machine!("ce"), buffer.depth, calls).await?),
        "pu" => Ret::Many(go(Some(&ms()), machine!("pu"), buffer.depth, calls).await?),
        "1/2" => {
            let mut m = ms();
            let mut ret = Vec::new();
            if re!(r"^[+\-]").test(&m) {
                ret.push(Parsed::Str(m[..1].into()));
                m = m[1..].into();
            }
            let Some(n) = re!(r"^([0-9]+|\$[a-z]\$|[a-z])\/([0-9]+)(\$[a-z]\$|[a-z])?$").exec(&m)
            else {
                return Err(("MhchemBugT", "mhchem bug T. Please report.".into()));
            };
            let n1 = n.get(1).replace('$', "");
            ret.push(Parsed::P1P2("frac", n1, n.get(2).into()));
            if let Some(Some(n3)) = n.groups.get(3)
                && !n3.is_empty()
            {
                ret.push(Parsed::P1("tex-math", n3.replace('$', "")));
            }
            Ret::Many(ret)
        }
        "9,9" => Ret::Many(go(Some(&ms()), machine!("9,9"), buffer.depth, calls).await?),
        _ => return Ok(None),
    }))
}

/// `actions.bond`: `{ type_: 'bond', kind_: k || m }`.
fn bond(m: &M, k: Opt) -> Ret {
    let kind = opt_str(k)
        .filter(|k| !k.is_empty())
        .map_or_else(|| m.s(), String::from);
    Ret::One(Parsed::Bond(kind))
}

/// The actions of the machine named `machine` (its `actions`), looked in
/// before the generic ones; `None` for one it does not have.
async fn machine_action(
    machine: &str,
    act: &Act,
    buffer: &mut Buffer,
    m: &M,
    calls: &Calls,
) -> Result<Option<Ret>, Error> {
    Ok(Some(match (machine, act.type_) {
        ("ce", name) => match ce_action(name, act.option, buffer, m, calls).await? {
            Some(r) => r,
            None => return Ok(None),
        },
        ("text", "output") => {
            if t(&buffer.text) {
                let ret = Parsed::P1("text", buffer.text.take().unwrap_or_default());
                buffer.clear(false);
                Ret::One(ret)
            } else {
                Ret::None
            }
        }
        ("pq", "state of aggregation") => Ret::One(Parsed::P1List(
            "state of aggregation subscript",
            go(Some(&m.s()), machine!("o"), buffer.depth, calls).await?,
        )),
        ("pq", "color-output") => Ret::One(Parsed::Color(
            m.at(0).unwrap_or("").into(),
            go(m.at(1), machine!("pq"), buffer.depth, calls).await?,
        )),
        ("bd", "color-output") => Ret::One(Parsed::Color(
            m.at(0).unwrap_or("").into(),
            go(m.at(1), machine!("bd"), buffer.depth, calls).await?,
        )),
        ("oxidation", "roman-numeral") => Ret::One(Parsed::P1(
            "roman numeral",
            buffer.o.clone().unwrap_or_default(),
        )),
        ("tex-math" | "tex-math tight", "output") => {
            if t(&buffer.o) {
                let ret = Parsed::P1("tex-math", buffer.o.take().unwrap_or_default());
                buffer.clear(false);
                Ret::One(ret)
            } else {
                Ret::None
            }
        }
        ("tex-math tight", "tight operator") => {
            let o = format!("{}{{{}}}", buffer.o.take().unwrap_or_default(), m.s());
            buffer.o = Some(o);
            Ret::None
        }
        ("9,9", "comma") => Ret::One(Parsed::Type("commaDecimal")),
        ("pu", name) => match pu_action(name, act.option, buffer, m, calls).await? {
            Some(r) => r,
            None => return Ok(None),
        },
        ("pu-2", "cdot") => Ret::One(Parsed::Type("tight cdot")),
        ("pu-2", "^(-1)") => {
            let rm = buffer.rm.take().unwrap_or_else(|| "undefined".into());
            buffer.rm = Some(format!("{rm}^{{{}}}", m.s()));
            Ret::None
        }
        ("pu-2", "space") => Ret::One(Parsed::Type("pu-space-2")),
        ("pu-2", "output") => {
            let mut ret = Ret::Many(Vec::new());
            if t(&buffer.rm) {
                let rm = buffer.rm.clone().unwrap_or_default();
                match match_!("{(...)}", &rm)? {
                    Some((inner, "")) => {
                        ret = Ret::Many(
                            go(Some(&inner.s()), machine!("pu"), buffer.depth, calls).await?,
                        )
                    }
                    _ => ret = Ret::One(Parsed::P1("rm", rm)),
                }
            }
            buffer.clear(false);
            ret
        }
        ("pu-9,9", "comma") => Ret::One(Parsed::Type("commaDecimal")),
        ("pu-9,9", "output-0") => {
            let text = buffer.text.take().unwrap_or_default();
            let mut ret = Vec::new();
            if text.len() > 4 {
                let mut a = text.len() % 3;
                if a == 0 {
                    a = 3;
                }
                let mut i = text.len() as isize - 3;
                while i > 0 {
                    let i_ = i as usize;
                    ret.push(Parsed::Str(text[i_..(i_ + 3).min(text.len())].into()));
                    ret.push(Parsed::Type("1000 separator"));
                    i -= 3;
                }
                ret.push(Parsed::Str(text[..a.min(text.len())].into()));
                ret.reverse();
            } else {
                ret.push(Parsed::Str(text));
            }
            buffer.clear(false);
            Ret::Many(ret)
        }
        ("pu-9,9", "output-o") => {
            let text = buffer.text.take().unwrap_or_default();
            let mut ret = Vec::new();
            if text.len() > 4 {
                let a = text.len() - 3;
                let mut i = 0;
                while i < a {
                    ret.push(Parsed::Str(text[i..(i + 3).min(text.len())].into()));
                    ret.push(Parsed::Type("1000 separator"));
                    i += 3;
                }
                ret.push(Parsed::Str(text[i.min(text.len())..].into()));
            } else {
                ret.push(Parsed::Str(text));
            }
            buffer.clear(false);
            Ret::Many(ret)
        }
        _ => return Ok(None),
    }))
}

/// The `ce` machine's actions.
async fn ce_action(
    name: &str,
    option: Opt,
    buffer: &mut Buffer,
    m: &M,
    calls: &Calls,
) -> Result<Option<Ret>, Error> {
    Ok(Some(match name {
        "o after d" => {
            let mut ret;
            if re!(r"^[1-9][0-9]*$").test(buffer.d.as_deref().unwrap_or("")) {
                let tmp = buffer.d.take();
                ret = ce_output(buffer, None, calls).await?.into_vec();
                ret.push(Parsed::Type("tinySkip"));
                buffer.b = tmp;
            } else {
                ret = ce_output(buffer, None, calls).await?.into_vec();
            }
            append(&mut buffer.o, &m.s());
            Ret::Many(ret)
        }
        "d= kv" => {
            buffer.d = Some(m.s());
            buffer.d_type = Some("kv");
            Ret::None
        }
        "charge or bond" => {
            if buffer.begins_with_bond {
                let mut ret = Vec::new();
                concat_array(&mut ret, ce_output(buffer, None, calls).await?);
                concat_array(&mut ret, bond(m, Opt::Str("-")));
                Ret::Many(ret)
            } else {
                buffer.d = Some(m.s());
                Ret::None
            }
        }
        "- after o/d" => {
            let is_after_d = option == Opt::Bool(true);
            let o = buffer.o.clone().unwrap_or_default();
            let c1 = match_!("orbital", &o)?;
            let c2 = match_!("one lowercase greek letter $", &o)?.is_some();
            let c3 = match_!("one lowercase latin letter $", &o)?.is_some();
            let c4 = match_!("$one lowercase latin letter$ $", &o)?.is_some();
            let hyphen_follows = m.s() == "-"
                && (c1.as_ref().is_some_and(|(_, rest)| rest.is_empty()) || c2 || c3 || c4);
            if hyphen_follows
                && !t(&buffer.a)
                && !t(&buffer.b)
                && !t(&buffer.p)
                && !t(&buffer.d)
                && !t(&buffer.q)
                && c1.is_none()
                && c3
            {
                buffer.o = Some(format!("${o}$"));
            }
            let mut ret = Vec::new();
            if hyphen_follows {
                concat_array(&mut ret, ce_output(buffer, None, calls).await?);
                ret.push(Parsed::Type("hyphen"));
            } else {
                let c1 = match_!("digits", buffer.d.as_deref().unwrap_or(""))?;
                if is_after_d && c1.is_some_and(|(_, rest)| rest.is_empty()) {
                    append(&mut buffer.d, &m.s());
                    concat_array(&mut ret, ce_output(buffer, None, calls).await?);
                } else {
                    concat_array(&mut ret, ce_output(buffer, None, calls).await?);
                    concat_array(&mut ret, bond(m, Opt::Str("-")));
                }
            }
            Ret::Many(ret)
        }
        "a to o" => {
            buffer.o = buffer.a.take();
            Ret::None
        }
        "sb=true" => {
            buffer.sb = true;
            Ret::None
        }
        "sb=false" => {
            buffer.sb = false;
            Ret::None
        }
        "beginsWithBond=true" => {
            buffer.begins_with_bond = true;
            Ret::None
        }
        "beginsWithBond=false" => {
            buffer.begins_with_bond = false;
            Ret::None
        }
        "parenthesisLevel++" => {
            buffer.parenthesis_level += 1;
            Ret::None
        }
        "parenthesisLevel--" => {
            buffer.parenthesis_level -= 1;
            Ret::None
        }
        "state of aggregation" => Ret::One(Parsed::P1List(
            "state of aggregation",
            go(Some(&m.s()), machine!("o"), buffer.depth, calls).await?,
        )),
        "comma" => {
            let m = m.s();
            let a = m.trim_end_matches(is_js_space).to_string();
            let with_space = a != m;
            if with_space && buffer.parenthesis_level == 0 {
                Ret::One(Parsed::P1("comma enumeration L", a))
            } else {
                Ret::One(Parsed::P1("comma enumeration M", a))
            }
        }
        "output" => {
            ce_output(
                buffer,
                match option {
                    Opt::Num(n) => Some(n),
                    _ => None,
                },
                calls,
            )
            .await?
        }
        "oxidation-output" => {
            let mut ret = vec![Parsed::Str("{".into())];
            ret.extend(go(Some(&m.s()), machine!("oxidation"), buffer.depth, calls).await?);
            ret.push(Parsed::Str("}".into()));
            Ret::Many(ret)
        }
        "frac-output" | "overset-output" | "underset-output" | "underbrace-output" => {
            let type_ = match name {
                "frac-output" => "frac-ce",
                "overset-output" => "overset",
                "underset-output" => "underset",
                _ => "underbrace",
            };
            Ret::One(Parsed::P1P2List(
                type_,
                go(m.at(0), machine!("ce"), buffer.depth, calls).await?,
                go(m.at(1), machine!("ce"), buffer.depth, calls).await?,
            ))
        }
        "color-output" => Ret::One(Parsed::Color(
            m.at(0).unwrap_or("").into(),
            go(m.at(1), machine!("ce"), buffer.depth, calls).await?,
        )),
        "r=" => {
            buffer.r = Some(m.s());
            Ret::None
        }
        "rdt=" => {
            buffer.rdt = Some(m.s());
            Ret::None
        }
        "rd=" => {
            buffer.rd = Some(m.s());
            Ret::None
        }
        "rqt=" => {
            buffer.rqt = Some(m.s());
            Ret::None
        }
        "rq=" => {
            buffer.rq = Some(m.s());
            Ret::None
        }
        "operator" => {
            let kind = opt_str(option)
                .filter(|k| !k.is_empty())
                .map_or_else(|| m.s(), String::from);
            Ret::One(Parsed::Operator(kind))
        }
        _ => return Ok(None),
    }))
}

/// The `ce` machine's `output(buffer, _m, entityFollows)`.
///
/// `entityFollows`: none, if there is nothing else to output, also ignore
/// the space just read (`buffer.sb`); 1, an entity follows, never omit the
/// space just read (only in state 1); 2, as 1, and the entity can have an
/// amount, so output `a\,` instead of making it `o` (only in states `a`
/// and `as`).
async fn ce_output(
    buffer: &mut Buffer,
    entity_follows: Option<u8>,
    calls: &Calls,
) -> Result<Ret, Error> {
    let ret;
    if !t(&buffer.r) {
        let mut v = Vec::new();
        if !t(&buffer.a)
            && !t(&buffer.b)
            && !t(&buffer.p)
            && !t(&buffer.o)
            && !t(&buffer.q)
            && !t(&buffer.d)
            && entity_follows.is_none()
        {
        } else {
            if buffer.sb {
                v.push(Parsed::Type("entitySkip"));
            }
            if !t(&buffer.o)
                && !t(&buffer.q)
                && !t(&buffer.d)
                && !t(&buffer.b)
                && !t(&buffer.p)
                && entity_follows != Some(2)
            {
                buffer.o = buffer.a.take();
            } else if !t(&buffer.o)
                && !t(&buffer.q)
                && !t(&buffer.d)
                && (t(&buffer.b) || t(&buffer.p))
            {
                buffer.o = buffer.a.take();
                buffer.d = buffer.b.take();
                buffer.q = buffer.p.take();
            } else if t(&buffer.o)
                && buffer.d_type == Some("kv")
                && match_!("d-oxidation$", buffer.d.as_deref().unwrap_or(""))?.is_some()
            {
                buffer.d_type = Some("oxidation");
            } else if t(&buffer.o) && buffer.d_type == Some("kv") && !t(&buffer.q) {
                buffer.d_type = None;
            }
            let d_machine = if buffer.d_type == Some("oxidation") {
                machine!("oxidation")
            } else {
                machine!("bd")
            };
            v.push(Parsed::Chemfive(Box::new(Chemfive {
                a: go(buffer.a.as_deref(), machine!("a"), buffer.depth, calls).await?,
                b: go(buffer.b.as_deref(), machine!("bd"), buffer.depth, calls).await?,
                p: go(buffer.p.as_deref(), machine!("pq"), buffer.depth, calls).await?,
                o: go(buffer.o.as_deref(), machine!("o"), buffer.depth, calls).await?,
                q: go(buffer.q.as_deref(), machine!("pq"), buffer.depth, calls).await?,
                d: go(buffer.d.as_deref(), d_machine, buffer.depth, calls).await?,
                d_type: buffer.d_type,
            })));
        }
        ret = Ret::Many(v);
    } else {
        let part = async |t: &Option<String>, s: &Option<String>| -> Result<Vec<Parsed>, Error> {
            match t.as_deref() {
                Some("M") => go(s.as_deref(), machine!("tex-math"), buffer.depth, calls).await,
                Some("T") => Ok(vec![Parsed::P1("text", s.clone().unwrap_or_default())]),
                _ => go(s.as_deref(), machine!("ce"), buffer.depth, calls).await,
            }
        };
        let rd = part(&buffer.rdt, &buffer.rd).await?;
        let rq = part(&buffer.rqt, &buffer.rq).await?;
        ret = Ret::One(Parsed::Arrow(buffer.r.clone().unwrap_or_default(), rd, rq));
    }
    buffer.clear(true);
    Ok(ret)
}

/// The `pu` machine's actions.
async fn pu_action(
    name: &str,
    option: Opt,
    buffer: &mut Buffer,
    m: &M,
    calls: &Calls,
) -> Result<Option<Ret>, Error> {
    Ok(Some(match name {
        "enumber" => {
            let mut ret = Vec::new();
            match m.at(0) {
                Some("+-" | "+/-") => ret.push(Parsed::Str("\\pm ".into())),
                Some(s) if !s.is_empty() => ret.push(Parsed::Str(s.into())),
                _ => {}
            }
            let some = |i: usize| m.at(i).filter(|s| !s.is_empty());
            if let Some(m1) = some(1) {
                // 1.2
                ret.extend(go(Some(m1), machine!("pu-9,9"), buffer.depth, calls).await?);
                if let Some(m2) = some(2) {
                    if re!(r"[,.]").test(m2) {
                        // 1.23456(0.01111)
                        ret.extend(go(Some(m2), machine!("pu-9,9"), buffer.depth, calls).await?);
                    } else {
                        // 1.23456(1111) - without spacings
                        ret.push(Parsed::Str(m2.into()));
                    }
                }
                if some(3).is_some() || some(4).is_some() {
                    // 1.2e7 1.2x10^7
                    if some(3) == Some("e") || some(4) == Some("*") {
                        ret.push(Parsed::Type("cdot"));
                    } else {
                        ret.push(Parsed::Type("times"));
                    }
                }
            }
            if let Some(m5) = some(5) {
                // 10^7
                ret.push(Parsed::Str(format!("10^{{{m5}}}")));
            }
            Ret::Many(ret)
        }
        "number^" => {
            let mut ret = Vec::new();
            match m.at(0) {
                Some("+-" | "+/-") => ret.push(Parsed::Str("\\pm ".into())),
                Some(s) if !s.is_empty() => ret.push(Parsed::Str(s.into())),
                _ => {}
            }
            ret.extend(go(m.at(1), machine!("pu-9,9"), buffer.depth, calls).await?);
            ret.push(Parsed::Str(format!(
                "^{{{}}}",
                m.at(2).unwrap_or("undefined")
            )));
            Ret::Many(ret)
        }
        "operator" => {
            let kind = opt_str(option)
                .filter(|k| !k.is_empty())
                .map_or_else(|| m.s(), String::from);
            Ret::One(Parsed::Operator(kind))
        }
        "space" => Ret::One(Parsed::Type("pu-space-1")),
        "output" => {
            let ret;
            let whole = |s: &Option<String>| -> Result<Option<String>, Error> {
                Ok(match match_!("{(...)}", s.as_deref().unwrap_or(""))? {
                    Some((inner, "")) => Some(inner.s()),
                    _ => None,
                })
            };
            if let Some(d) = whole(&buffer.d)? {
                buffer.d = Some(d);
            }
            if let Some(q) = whole(&buffer.q)? {
                buffer.q = Some(q);
            }
            let degrees = |s: &str| {
                let s = re!(r"\u00B0C|\^oC|\^{o}C", "g").replace(s, "{}^{\\circ}C");
                re!(r"\u00B0F|\^oF|\^{o}F", "g").replace(&s, "{}^{\\circ}F")
            };
            if t(&buffer.d) {
                buffer.d = buffer.d.as_deref().map(degrees);
            }
            if t(&buffer.q) {
                // fraction
                buffer.q = buffer.q.as_deref().map(degrees);
                let d = go(buffer.d.as_deref(), machine!("pu"), buffer.depth, calls).await?;
                let q = go(buffer.q.as_deref(), machine!("pu"), buffer.depth, calls).await?;
                if buffer.o.as_deref() == Some("//") {
                    ret = Ret::One(Parsed::P1P2List("pu-frac", d, q));
                } else {
                    let long = d.len() > 1 || q.len() > 1;
                    let mut v = d;
                    v.push(Parsed::Type(if long { " / " } else { "/" }));
                    v.extend(q);
                    ret = Ret::Many(v);
                }
            } else {
                // no fraction
                ret = Ret::Many(
                    go(buffer.d.as_deref(), machine!("pu-2"), buffer.depth, calls).await?,
                );
            }
            buffer.clear(false);
            ret
        }
        _ => return Ok(None),
    }))
}
