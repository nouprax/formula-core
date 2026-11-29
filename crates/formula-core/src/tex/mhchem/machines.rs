//! mhchemParser 4.2.1's state machines (`_mhchemParser.stateMachines`):
//! each machine's transitions as mhchemParser writes them, in its order
//! (for each pattern, for each state, the task), which
//! `_mhchemCreateTransitions` ([`super::parser`]) builds into tables when
//! the program is built: `machines_data.rs`, made by
//! `FORMULA_CORE_UPDATE_MACHINES=1 cargo test -p formula-core machines` (a
//! test checks it is current). Their actions are in [`super::parser`].

use super::parser::{Act, Machine, Opt, Task, TransitionsRaw};

#[allow(clippy::all)]
mod data {
    use super::super::parser::{Machine, Transition, pattern};
    #[allow(unused)]
    use super::RAW;

    include!("machines_data.rs");
}

/// The machine named `name`, built. Used in a constant, it is found when
/// the program is compiled, and a name not in [`RAW`] is an error then.
pub(crate) const fn named(name: &str) -> &'static Machine {
    let mut i = 0;
    while i < data::MACHINES.len() {
        if crate::tex::regexp::same(data::MACHINES[i].name, name) {
            return &data::MACHINES[i];
        }
        i += 1;
    }
    panic!("a state machine mhchemParser does not have")
}

/// The machines, built.
#[cfg(test)]
pub(crate) fn machines() -> &'static [Machine] {
    data::MACHINES
}

/// An action without an option (`'name'`).
const fn a(type_: &'static str) -> Act {
    Act {
        type_,
        option: Opt::None,
    }
}

/// `{ type_, option }` with a string option.
const fn s(type_: &'static str, option: &'static str) -> Act {
    Act {
        type_,
        option: Opt::Str(option),
    }
}

/// `{ type_, option }` with a number option.
const fn n(type_: &'static str, option: u8) -> Act {
    Act {
        type_,
        option: Opt::Num(option),
    }
}

/// `{ type_, option }` with a boolean option.
const fn b(type_: &'static str, option: bool) -> Act {
    Act {
        type_,
        option: Opt::Bool(option),
    }
}

/// A task: `{ action_, nextState, revisit, toContinue }`.
macro_rules! t {
    ([$($act:expr),* $(,)?]) => {
        Task { action: &[$($act),*], #[cfg(test)] next_state: None, revisit: false, to_continue: false }
    };
    ([$($act:expr),* $(,)?], $next:literal) => {
        Task { action: &[$($act),*], #[cfg(test)] next_state: Some($next), revisit: false, to_continue: false }
    };
    ([$($act:expr),* $(,)?], $next:literal, revisit) => {
        Task { action: &[$($act),*], #[cfg(test)] next_state: Some($next), revisit: true, to_continue: false }
    };
    ([$($act:expr),* $(,)?], revisit, continue) => {
        Task { action: &[$($act),*], #[cfg(test)] next_state: None, revisit: true, to_continue: true }
    };
}

/// The machines, by name.
pub(crate) static RAW: &[(&str, TransitionsRaw)] = &[
    ("tex", TEX),
    ("ce", CE),
    ("a", A),
    ("o", O),
    ("text", TEXT),
    ("pq", PQ),
    ("bd", BD),
    ("oxidation", OXIDATION),
    ("tex-math", TEX_MATH),
    ("tex-math tight", TEX_MATH_TIGHT),
    ("9,9", NINE_NINE),
    ("pu", PU),
    ("pu-2", PU_2),
    ("pu-9,9", PU_NINE_NINE),
];

/// TeX state machine.
static TEX: TransitionsRaw = &[
    ("empty", &[("0", t!([a("copy")]))]),
    (
        "\\ce{(...)}",
        &[("0", t!([s("write", "{"), a("ce"), s("write", "}")]))],
    ),
    (
        "\\pu{(...)}",
        &[("0", t!([s("write", "{"), a("pu"), s("write", "}")]))],
    ),
    ("else", &[("0", t!([a("copy")]))]),
];

/// The main `\ce` parser.
static CE: TransitionsRaw = &[
    ("empty", &[("*", t!([a("output")]))]),
    (
        "else",
        &[("0|1|2", t!([a("beginsWithBond=false")], revisit, continue))],
    ),
    ("oxidation$", &[("0", t!([a("oxidation-output")]))]),
    (
        "CMT",
        &[("r", t!([a("rdt=")], "rt")), ("rd", t!([a("rqt=")], "rdt"))],
    ),
    (
        "arrowUpDown",
        &[(
            "0|1|2|as",
            t!([a("sb=false"), a("output"), a("operator")], "1"),
        )],
    ),
    (
        "uprightEntities",
        &[("0|1|2", t!([a("o="), a("output")], "1"))],
    ),
    ("orbital", &[("0|1|2|3", t!([a("o=")], "o"))]),
    (
        "->",
        &[
            ("0|1|2|3", t!([a("r=")], "r")),
            ("a|as", t!([a("output"), a("r=")], "r")),
            ("*", t!([a("output"), a("r=")], "r")),
        ],
    ),
    (
        "+",
        &[
            ("o", t!([a("d= kv")], "d")),
            ("d|D", t!([a("d=")], "d")),
            ("q", t!([a("d=")], "qd")),
            ("qd|qD", t!([a("d=")], "qd")),
            ("dq", t!([a("output"), a("d=")], "d")),
            ("3", t!([a("sb=false"), a("output"), a("operator")], "0")),
        ],
    ),
    ("amount", &[("0|2", t!([a("a=")], "a"))]),
    (
        "pm-operator",
        &[(
            "0|1|2|a|as",
            t!([a("sb=false"), a("output"), s("operator", "\\pm")], "0"),
        )],
    ),
    (
        "operator",
        &[(
            "0|1|2|a|as",
            t!([a("sb=false"), a("output"), a("operator")], "0"),
        )],
    ),
    (
        "-$",
        &[
            ("o|q", t!([a("charge or bond"), a("output")], "qd")),
            ("d", t!([a("d=")], "d")),
            ("D", t!([a("output"), s("bond", "-")], "3")),
            ("q", t!([a("d=")], "qd")),
            ("qd", t!([a("d=")], "qd")),
            ("qD|dq", t!([a("output"), s("bond", "-")], "3")),
        ],
    ),
    (
        "-9",
        &[("3|o", t!([a("output"), s("insert", "hyphen")], "3"))],
    ),
    (
        "- orbital overlap",
        &[
            ("o", t!([a("output"), s("insert", "hyphen")], "2")),
            ("d", t!([a("output"), s("insert", "hyphen")], "2")),
        ],
    ),
    (
        "-",
        &[
            (
                "0|1|2",
                t!(
                    [n("output", 1), a("beginsWithBond=true"), s("bond", "-")],
                    "3"
                ),
            ),
            ("3", t!([s("bond", "-")])),
            ("a", t!([a("output"), s("insert", "hyphen")], "2")),
            ("as", t!([n("output", 2), s("bond", "-")], "3")),
            ("b", t!([a("b=")])),
            ("o", t!([b("- after o/d", false)], "2")),
            ("q", t!([b("- after o/d", false)], "2")),
            ("d|qd|dq", t!([b("- after o/d", true)], "2")),
            ("D|qD|p", t!([a("output"), s("bond", "-")], "3")),
        ],
    ),
    ("amount2", &[("1|3", t!([a("a=")], "a"))]),
    (
        "letters",
        &[
            ("0|1|2|3|a|as|b|p|bp|o", t!([a("o=")], "o")),
            ("q|dq", t!([a("output"), a("o=")], "o")),
            ("d|D|qd|qD", t!([a("o after d")], "o")),
        ],
    ),
    (
        "digits",
        &[
            ("o", t!([a("q=")], "q")),
            ("d|D", t!([a("q=")], "dq")),
            ("q", t!([a("output"), a("o=")], "o")),
            ("a", t!([a("o=")], "o")),
        ],
    ),
    ("space A", &[("b|p|bp", t!([]))]),
    (
        "space",
        &[
            ("a", t!([], "as")),
            ("0", t!([a("sb=false")])),
            ("1|2", t!([a("sb=true")])),
            ("r|rt|rd|rdt|rdq", t!([a("output")], "0")),
            ("*", t!([a("output"), a("sb=true")], "1")),
        ],
    ),
    (
        "1st-level escape",
        &[
            ("1|2", t!([a("output"), s("insert+p1", "1st-level escape")])),
            (
                "*",
                t!([a("output"), s("insert+p1", "1st-level escape")], "0"),
            ),
        ],
    ),
    (
        "[(...)]",
        &[
            ("r|rt", t!([a("rd=")], "rd")),
            ("rd|rdt", t!([a("rq=")], "rdq")),
        ],
    ),
    (
        "...",
        &[
            ("o|d|D|dq|qd|qD", t!([a("output"), s("bond", "...")], "3")),
            ("*", t!([n("output", 1), s("insert", "ellipsis")], "1")),
        ],
    ),
    (
        ". __* ",
        &[(
            "*",
            t!([a("output"), s("insert", "addition compound")], "1"),
        )],
    ),
    (
        "state of aggregation $",
        &[("*", t!([a("output"), a("state of aggregation")], "1"))],
    ),
    (
        "{[(",
        &[
            (
                "a|as|o",
                t!([a("o="), a("output"), a("parenthesisLevel++")], "2"),
            ),
            (
                "0|1|2|3",
                t!([a("o="), a("output"), a("parenthesisLevel++")], "2"),
            ),
            (
                "*",
                t!(
                    [a("output"), a("o="), a("output"), a("parenthesisLevel++")],
                    "2"
                ),
            ),
        ],
    ),
    (
        ")]}",
        &[
            (
                "0|1|2|3|b|p|bp|o",
                t!([a("o="), a("parenthesisLevel--")], "o"),
            ),
            (
                "a|as|d|D|q|qd|qD|dq",
                t!([a("output"), a("o="), a("parenthesisLevel--")], "o"),
            ),
        ],
    ),
    (", ", &[("*", t!([a("output"), a("comma")], "0"))]),
    // ^ and _ without a sensible argument
    ("^_", &[("*", t!([]))]),
    (
        "^{(...)}|^($...$)",
        &[
            ("0|1|2|as", t!([a("b=")], "b")),
            ("p", t!([a("b=")], "bp")),
            ("3|o", t!([a("d= kv")], "D")),
            ("q", t!([a("d=")], "qD")),
            ("d|D|qd|qD|dq", t!([a("output"), a("d=")], "D")),
        ],
    ),
    (
        "^a|^\\x{}{}|^\\x{}|^\\x|'",
        &[
            ("0|1|2|as", t!([a("b=")], "b")),
            ("p", t!([a("b=")], "bp")),
            ("3|o", t!([a("d= kv")], "d")),
            ("q", t!([a("d=")], "qd")),
            ("d|qd|D|qD", t!([a("d=")])),
            ("dq", t!([a("output"), a("d=")], "d")),
        ],
    ),
    (
        "_{(state of aggregation)}$",
        &[("d|D|q|qd|qD|dq", t!([a("output"), a("q=")], "q"))],
    ),
    (
        "_{(...)}|_($...$)|_9|_\\x{}{}|_\\x{}|_\\x",
        &[
            ("0|1|2|as", t!([a("p=")], "p")),
            ("b", t!([a("p=")], "bp")),
            ("3|o", t!([a("q=")], "q")),
            ("d|D", t!([a("q=")], "dq")),
            ("q|qd|qD|dq", t!([a("output"), a("q=")], "q")),
        ],
    ),
    (
        "=<>",
        &[(
            "0|1|2|3|a|as|o|q|d|D|qd|qD|dq",
            t!([n("output", 2), a("bond")], "3"),
        )],
    ),
    (
        "#",
        &[("0|1|2|3|a|as|o", t!([n("output", 2), s("bond", "#")], "3"))],
    ),
    (
        "{}^",
        &[("*", t!([n("output", 1), s("insert", "tinySkip")], "1"))],
    ),
    ("{}", &[("*", t!([n("output", 1)], "1"))]),
    (
        "{...}",
        &[
            ("0|1|2|3|a|as|b|p|bp", t!([a("o=")], "o")),
            ("o|d|D|q|qd|qD|dq", t!([a("output"), a("o=")], "o")),
        ],
    ),
    (
        "$...$",
        &[
            // 2$n$
            ("a", t!([a("a=")])),
            // not 'amount'
            ("0|1|2|3|as|b|p|bp|o", t!([a("o=")], "o")),
            ("as|o", t!([a("o=")])),
            ("q|d|D|qd|qD|dq", t!([a("output"), a("o=")], "o")),
        ],
    ),
    (
        "\\bond{(...)}",
        &[("*", t!([n("output", 2), a("bond")], "3"))],
    ),
    (
        "\\frac{(...)}",
        &[("*", t!([n("output", 1), a("frac-output")], "3"))],
    ),
    (
        "\\overset{(...)}",
        &[("*", t!([n("output", 2), a("overset-output")], "3"))],
    ),
    (
        "\\underset{(...)}",
        &[("*", t!([n("output", 2), a("underset-output")], "3"))],
    ),
    (
        "\\underbrace{(...)}",
        &[("*", t!([n("output", 2), a("underbrace-output")], "3"))],
    ),
    (
        "\\color{(...)}{(...)}",
        &[("*", t!([n("output", 2), a("color-output")], "3"))],
    ),
    (
        "\\color{(...)}",
        &[("*", t!([n("output", 2), a("color0-output")]))],
    ),
    ("\\ce{(...)}", &[("*", t!([n("output", 2), a("ce")], "3"))]),
    ("\\,", &[("*", t!([n("output", 1), a("copy")], "1"))]),
    (
        "\\pu{(...)}",
        &[(
            "*",
            t!(
                [a("output"), s("write", "{"), a("pu"), s("write", "}")],
                "3"
            ),
        )],
    ),
    (
        "\\x{}{}|\\x{}|\\x",
        &[
            ("0|1|2|3|a|as|b|p|bp|o|c0", t!([a("o="), a("output")], "3")),
            ("*", t!([a("output"), a("o="), a("output")], "3")),
        ],
    ),
    ("others", &[("*", t!([n("output", 1), a("copy")], "3"))]),
    (
        "else2",
        &[
            ("a", t!([a("a to o")], "o", revisit)),
            ("as", t!([a("output"), a("sb=true")], "1", revisit)),
            ("r|rt|rd|rdt|rdq", t!([a("output")], "0", revisit)),
            ("*", t!([a("output"), a("copy")], "3")),
        ],
    ),
];

static A: TransitionsRaw = &[
    ("empty", &[("*", t!([]))]),
    ("1/2$", &[("0", t!([a("1/2")]))]),
    ("else", &[("0", t!([], "1", revisit))]),
    (
        "${(...)}$__$(...)$",
        &[("*", t!([a("tex-math tight")], "1"))],
    ),
    (",", &[("*", t!([s("insert", "commaDecimal")]))]),
    ("else2", &[("*", t!([a("copy")]))]),
];

static O: TransitionsRaw = &[
    ("empty", &[("*", t!([]))]),
    ("1/2$", &[("0", t!([a("1/2")]))]),
    ("else", &[("0", t!([], "1", revisit))]),
    ("letters", &[("*", t!([a("rm")]))]),
    ("\\ca", &[("*", t!([s("insert", "circa")]))]),
    (
        "\\pu{(...)}",
        &[("*", t!([s("write", "{"), a("pu"), s("write", "}")]))],
    ),
    ("\\x{}{}|\\x{}|\\x", &[("*", t!([a("copy")]))]),
    ("${(...)}$__$(...)$", &[("*", t!([a("tex-math")]))]),
    (
        "{(...)}",
        &[("*", t!([s("write", "{"), a("text"), s("write", "}")]))],
    ),
    ("else2", &[("*", t!([a("copy")]))]),
];

static TEXT: TransitionsRaw = &[
    ("empty", &[("*", t!([a("output")]))]),
    ("{...}", &[("*", t!([a("text=")]))]),
    ("${(...)}$__$(...)$", &[("*", t!([a("tex-math")]))]),
    ("\\greek", &[("*", t!([a("output"), a("rm")]))]),
    (
        "\\pu{(...)}",
        &[(
            "*",
            t!([a("output"), s("write", "{"), a("pu"), s("write", "}")]),
        )],
    ),
    (
        "\\,|\\x{}{}|\\x{}|\\x",
        &[("*", t!([a("output"), a("copy")]))],
    ),
    ("else", &[("*", t!([a("text=")]))]),
];

static PQ: TransitionsRaw = &[
    ("empty", &[("*", t!([]))]),
    (
        "state of aggregation $",
        &[("*", t!([a("state of aggregation")]))],
    ),
    ("i$", &[("0", t!([], "!f", revisit))]),
    ("(KV letters),", &[("0", t!([a("rm")], "0"))]),
    ("formula$", &[("0", t!([], "f", revisit))]),
    ("1/2$", &[("0", t!([a("1/2")]))]),
    ("else", &[("0", t!([], "!f", revisit))]),
    ("${(...)}$__$(...)$", &[("*", t!([a("tex-math")]))]),
    ("{(...)}", &[("*", t!([a("text")]))]),
    ("a-z", &[("f", t!([a("tex-math")]))]),
    ("letters", &[("*", t!([a("rm")]))]),
    ("-9.,9", &[("*", t!([a("9,9")]))]),
    (",", &[("*", t!([s("insert+p1", "comma enumeration S")]))]),
    ("\\color{(...)}{(...)}", &[("*", t!([a("color-output")]))]),
    ("\\color{(...)}", &[("*", t!([a("color0-output")]))]),
    ("\\ce{(...)}", &[("*", t!([a("ce")]))]),
    (
        "\\pu{(...)}",
        &[("*", t!([s("write", "{"), a("pu"), s("write", "}")]))],
    ),
    ("\\,|\\x{}{}|\\x{}|\\x", &[("*", t!([a("copy")]))]),
    ("else2", &[("*", t!([a("copy")]))]),
];

static BD: TransitionsRaw = &[
    ("empty", &[("*", t!([]))]),
    ("x$", &[("0", t!([], "!f", revisit))]),
    ("formula$", &[("0", t!([], "f", revisit))]),
    ("else", &[("0", t!([], "!f", revisit))]),
    ("-9.,9 no missing 0", &[("*", t!([a("9,9")]))]),
    (".", &[("*", t!([s("insert", "electron dot")]))]),
    ("a-z", &[("f", t!([a("tex-math")]))]),
    ("x", &[("*", t!([s("insert", "KV x")]))]),
    ("letters", &[("*", t!([a("rm")]))]),
    ("'", &[("*", t!([s("insert", "prime")]))]),
    ("${(...)}$__$(...)$", &[("*", t!([a("tex-math")]))]),
    ("{(...)}", &[("*", t!([a("text")]))]),
    ("\\color{(...)}{(...)}", &[("*", t!([a("color-output")]))]),
    ("\\color{(...)}", &[("*", t!([a("color0-output")]))]),
    ("\\ce{(...)}", &[("*", t!([a("ce")]))]),
    (
        "\\pu{(...)}",
        &[("*", t!([s("write", "{"), a("pu"), s("write", "}")]))],
    ),
    ("\\,|\\x{}{}|\\x{}|\\x", &[("*", t!([a("copy")]))]),
    ("else2", &[("*", t!([a("copy")]))]),
];

static OXIDATION: TransitionsRaw = &[
    ("empty", &[("*", t!([a("roman-numeral")]))]),
    ("pm-operator", &[("*", t!([s("o=+p1", "\\pm")]))]),
    ("else", &[("*", t!([a("o=")]))]),
];

static TEX_MATH: TransitionsRaw = &[
    ("empty", &[("*", t!([a("output")]))]),
    ("\\ce{(...)}", &[("*", t!([a("output"), a("ce")]))]),
    (
        "\\pu{(...)}",
        &[(
            "*",
            t!([a("output"), s("write", "{"), a("pu"), s("write", "}")]),
        )],
    ),
    ("{...}|\\,|\\x{}{}|\\x{}|\\x", &[("*", t!([a("o=")]))]),
    ("else", &[("*", t!([a("o=")]))]),
];

static TEX_MATH_TIGHT: TransitionsRaw = &[
    ("empty", &[("*", t!([a("output")]))]),
    ("\\ce{(...)}", &[("*", t!([a("output"), a("ce")]))]),
    (
        "\\pu{(...)}",
        &[(
            "*",
            t!([a("output"), s("write", "{"), a("pu"), s("write", "}")]),
        )],
    ),
    ("{...}|\\,|\\x{}{}|\\x{}|\\x", &[("*", t!([a("o=")]))]),
    ("-|+", &[("*", t!([a("tight operator")]))]),
    ("else", &[("*", t!([a("o=")]))]),
];

static NINE_NINE: TransitionsRaw = &[
    ("empty", &[("*", t!([]))]),
    (",", &[("*", t!([a("comma")]))]),
    ("else", &[("*", t!([a("copy")]))]),
];

/// The `\pu` parser.
static PU: TransitionsRaw = &[
    ("empty", &[("*", t!([a("output")]))]),
    ("space$", &[("*", t!([a("output"), a("space")]))]),
    ("{[(|)]}", &[("0|a", t!([a("copy")]))]),
    ("(-)(9)^(-9)", &[("0", t!([a("number^")], "a"))]),
    ("(-)(9.,9)(e)(99)", &[("0", t!([a("enumber")], "a"))]),
    ("space", &[("0|a", t!([]))]),
    ("pm-operator", &[("0|a", t!([s("operator", "\\pm")], "0"))]),
    ("operator", &[("0|a", t!([a("copy")], "0"))]),
    ("//", &[("d", t!([a("o=")], "/"))]),
    ("/", &[("d", t!([a("o=")], "/"))]),
    (
        "{...}|else",
        &[
            ("0|d", t!([a("d=")], "d")),
            ("a", t!([a("space"), a("d=")], "d")),
            ("/|q", t!([a("q=")], "q")),
        ],
    ),
];

static PU_2: TransitionsRaw = &[
    ("empty", &[("*", t!([a("output")]))]),
    ("*", &[("*", t!([a("output"), a("cdot")], "0"))]),
    ("\\x", &[("*", t!([a("rm=")]))]),
    ("space", &[("*", t!([a("output"), a("space")], "0"))]),
    ("^{(...)}|^(-1)", &[("1", t!([a("^(-1)")]))]),
    (
        "-9.,9",
        &[("0", t!([a("rm=")], "0")), ("1", t!([a("^(-1)")], "0"))],
    ),
    ("{...}|else", &[("*", t!([a("rm=")], "1"))]),
];

static PU_NINE_NINE: TransitionsRaw = &[
    (
        "empty",
        &[("0", t!([a("output-0")])), ("o", t!([a("output-o")]))],
    ),
    (",", &[("0", t!([a("output-0"), a("comma")], "o"))]),
    (".", &[("0", t!([a("output-0"), a("copy")], "o"))]),
    ("else", &[("*", t!([a("text=")]))]),
];

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    #[allow(unused)]
    use super::RAW;
    use crate::tex::mhchem::parser::create_transitions;

    /// What `machines_data.rs` should hold.
    fn generate() -> String {
        let mut out = String::from(
            "// mhchemParser's state machines, built (`machines.rs`), made by\n\
             // `FORMULA_CORE_UPDATE_MACHINES=1 cargo test -p formula-core machines`;\n\
             // do not edit.\n\n\
             /// The machines: for each state (by number), its transitions, each\n\
             /// pattern found by name when the program is compiled.\n\
             pub(super) static MACHINES: &[Machine] = &[\n",
        );
        for (m, (name, raw)) in RAW.iter().enumerate() {
            let built = create_transitions(raw);
            let mut states: Vec<&str> = built.iter().map(|(s, _)| *s).collect();
            let own_states = states.len();
            // The machine starts at `0`, which may have no transitions of
            // its own.
            if !states.contains(&"0") {
                states.push("0");
            }
            for (_, by_state) in raw.iter() {
                for (_, task) in by_state.iter() {
                    if let Some(next) = task.next_state {
                        if !states.contains(&next) {
                            states.push(next);
                        }
                    }
                }
            }
            let number = |s: &str| states.iter().position(|x| *x == s).expect("a state");
            let start = number("0");
            writeln!(
                out,
                "    Machine {{\n        name: {name:?},\n        start: {start},\n        \
                 #[cfg(test)]\n        state_names: &{states:?},\n        \
                 #[cfg(test)]\n        own_states: {own_states},\n        states: &["
            )
            .expect("a string");
            let star = built.iter().find(|(s, _)| *s == "*").map(|(_, l)| l);
            for state in &states {
                let list = built
                    .iter()
                    .find(|(s, _)| s == state)
                    .map(|(_, l)| l)
                    .or(star);
                writeln!(out, "            // {state}").expect("a string");
                out.push_str("            &[\n");
                for (pattern, (i, j)) in list.into_iter().flatten() {
                    let next = raw[*i].1[*j].1.next_state.map(number);
                    writeln!(
                        out,
                        "                Transition {{\n                    #[cfg(test)]\n                    name: {pattern:?},\n                    \
                         pattern: pattern({pattern:?}),\n                    \
                         task: &RAW[{m}].1[{i}].1[{j}].1,\n                    next: {next:?},\n                }},"
                    )
                    .expect("a string");
                }
                out.push_str("            ],\n");
            }
            out.push_str("        ],\n    },\n");
        }
        out.push_str("];\n");
        out
    }

    #[test]
    fn machines_are_current() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/tex/mhchem/machines_data.rs"
        );
        let generated = generate();
        if std::env::var_os("FORMULA_CORE_UPDATE_MACHINES").is_some() {
            std::fs::write(path, &generated).expect("machines_data.rs is written");
            return;
        }
        let current = std::fs::read_to_string(path).expect("machines_data.rs is read");
        assert!(
            current == generated,
            "machines_data.rs is not current: run \
             FORMULA_CORE_UPDATE_MACHINES=1 cargo test -p formula-core machines"
        );
    }
}
