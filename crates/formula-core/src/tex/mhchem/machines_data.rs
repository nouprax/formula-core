// mhchemParser's state machines, built (`machines.rs`), made by
// `FORMULA_CORE_UPDATE_MACHINES=1 cargo test -p formula-core machines`;
// do not edit.

/// The machines: for each state (by number), its transitions, each
/// pattern found by name when the program is compiled.
pub(super) static MACHINES: &[Machine] = &[
    Machine {
        name: "tex",
        start: 0,
        #[cfg(test)]
        state_names: &["0"],
        #[cfg(test)]
        own_states: 1,
        states: &[
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[0].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[0].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[0].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[0].1[3].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "ce",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0", "1", "2", "r", "rd", "as", "3", "a", "o", "d", "D", "q", "qd", "qD", "dq", "b", "p", "bp", "rt", "rdt", "rdq", "c0"],
        #[cfg(test)]
        own_states: 23,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[1].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "oxidation$",
                    pattern: pattern("oxidation$"),
                    task: &RAW[1].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "arrowUpDown",
                    pattern: pattern("arrowUpDown"),
                    task: &RAW[1].1[4].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "uprightEntities",
                    pattern: pattern("uprightEntities"),
                    task: &RAW[1].1[5].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "orbital",
                    pattern: pattern("orbital"),
                    task: &RAW[1].1[6].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[0].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "amount",
                    pattern: pattern("amount"),
                    task: &RAW[1].1[9].1[0].1,
                    next: Some(8),
                },
                Transition {
                    #[cfg(test)]
                    name: "pm-operator",
                    pattern: pattern("pm-operator"),
                    task: &RAW[1].1[10].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "operator",
                    pattern: pattern("operator"),
                    task: &RAW[1].1[11].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[1].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[1].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "#",
                    pattern: pattern("#"),
                    task: &RAW[1].1[35].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // 1
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[1].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "arrowUpDown",
                    pattern: pattern("arrowUpDown"),
                    task: &RAW[1].1[4].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "uprightEntities",
                    pattern: pattern("uprightEntities"),
                    task: &RAW[1].1[5].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "orbital",
                    pattern: pattern("orbital"),
                    task: &RAW[1].1[6].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[0].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "pm-operator",
                    pattern: pattern("pm-operator"),
                    task: &RAW[1].1[10].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "operator",
                    pattern: pattern("operator"),
                    task: &RAW[1].1[11].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "amount2",
                    pattern: pattern("amount2"),
                    task: &RAW[1].1[16].1[0].1,
                    next: Some(8),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[2].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[1].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "#",
                    pattern: pattern("#"),
                    task: &RAW[1].1[35].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // 2
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[1].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "arrowUpDown",
                    pattern: pattern("arrowUpDown"),
                    task: &RAW[1].1[4].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "uprightEntities",
                    pattern: pattern("uprightEntities"),
                    task: &RAW[1].1[5].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "orbital",
                    pattern: pattern("orbital"),
                    task: &RAW[1].1[6].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[0].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "amount",
                    pattern: pattern("amount"),
                    task: &RAW[1].1[9].1[0].1,
                    next: Some(8),
                },
                Transition {
                    #[cfg(test)]
                    name: "pm-operator",
                    pattern: pattern("pm-operator"),
                    task: &RAW[1].1[10].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "operator",
                    pattern: pattern("operator"),
                    task: &RAW[1].1[11].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[2].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[1].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "#",
                    pattern: pattern("#"),
                    task: &RAW[1].1[35].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // r
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "CMT",
                    pattern: pattern("CMT"),
                    task: &RAW[1].1[3].1[0].1,
                    next: Some(19),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[3].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "[(...)]",
                    pattern: pattern("[(...)]"),
                    task: &RAW[1].1[22].1[0].1,
                    next: Some(5),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[2].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // rd
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "CMT",
                    pattern: pattern("CMT"),
                    task: &RAW[1].1[3].1[1].1,
                    next: Some(20),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[3].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "[(...)]",
                    pattern: pattern("[(...)]"),
                    task: &RAW[1].1[22].1[1].1,
                    next: Some(21),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[2].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // as
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "arrowUpDown",
                    pattern: pattern("arrowUpDown"),
                    task: &RAW[1].1[4].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[1].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "pm-operator",
                    pattern: pattern("pm-operator"),
                    task: &RAW[1].1[10].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "operator",
                    pattern: pattern("operator"),
                    task: &RAW[1].1[11].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[3].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[0].1,
                    next: Some(16),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[0].1,
                    next: Some(17),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "#",
                    pattern: pattern("#"),
                    task: &RAW[1].1[35].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[2].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // 3
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "orbital",
                    pattern: pattern("orbital"),
                    task: &RAW[1].1[6].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[0].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[1].1[8].1[5].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "-9",
                    pattern: pattern("-9"),
                    task: &RAW[1].1[13].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[1].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "amount2",
                    pattern: pattern("amount2"),
                    task: &RAW[1].1[16].1[0].1,
                    next: Some(8),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[1].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[2].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[2].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "#",
                    pattern: pattern("#"),
                    task: &RAW[1].1[35].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // a
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[1].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "pm-operator",
                    pattern: pattern("pm-operator"),
                    task: &RAW[1].1[10].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "operator",
                    pattern: pattern("operator"),
                    task: &RAW[1].1[11].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "digits",
                    pattern: pattern("digits"),
                    task: &RAW[1].1[18].1[3].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[0].1,
                    next: Some(6),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "#",
                    pattern: pattern("#"),
                    task: &RAW[1].1[35].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // o
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[1].1[8].1[0].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "-$",
                    pattern: pattern("-$"),
                    task: &RAW[1].1[12].1[0].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "-9",
                    pattern: pattern("-9"),
                    task: &RAW[1].1[13].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "- orbital overlap",
                    pattern: pattern("- orbital overlap"),
                    task: &RAW[1].1[14].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[5].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "digits",
                    pattern: pattern("digits"),
                    task: &RAW[1].1[18].1[0].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[2].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[2].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[2].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[2].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "#",
                    pattern: pattern("#"),
                    task: &RAW[1].1[35].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[2].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // d
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[1].1[8].1[1].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "-$",
                    pattern: pattern("-$"),
                    task: &RAW[1].1[12].1[1].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "- orbital overlap",
                    pattern: pattern("- orbital overlap"),
                    task: &RAW[1].1[14].1[1].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[7].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[2].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "digits",
                    pattern: pattern("digits"),
                    task: &RAW[1].1[18].1[1].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(state of aggregation)}$",
                    pattern: pattern("_{(state of aggregation)}$"),
                    task: &RAW[1].1[32].1[0].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[3].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // D
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[1].1[8].1[1].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "-$",
                    pattern: pattern("-$"),
                    task: &RAW[1].1[12].1[2].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[8].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[2].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "digits",
                    pattern: pattern("digits"),
                    task: &RAW[1].1[18].1[1].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(state of aggregation)}$",
                    pattern: pattern("_{(state of aggregation)}$"),
                    task: &RAW[1].1[32].1[0].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[3].1,
                    next: Some(15),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[3].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // q
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[1].1[8].1[2].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "-$",
                    pattern: pattern("-$"),
                    task: &RAW[1].1[12].1[0].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "-$",
                    pattern: pattern("-$"),
                    task: &RAW[1].1[12].1[3].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[6].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "digits",
                    pattern: pattern("digits"),
                    task: &RAW[1].1[18].1[2].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[3].1,
                    next: Some(14),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[3].1,
                    next: Some(14),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[3].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[3].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[3].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[3].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[3].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(state of aggregation)}$",
                    pattern: pattern("_{(state of aggregation)}$"),
                    task: &RAW[1].1[32].1[0].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[3].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // qd
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[1].1[8].1[3].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "-$",
                    pattern: pattern("-$"),
                    task: &RAW[1].1[12].1[4].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[7].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[2].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(state of aggregation)}$",
                    pattern: pattern("_{(state of aggregation)}$"),
                    task: &RAW[1].1[32].1[0].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[3].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // qD
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[1].1[8].1[3].1,
                    next: Some(13),
                },
                Transition {
                    #[cfg(test)]
                    name: "-$",
                    pattern: pattern("-$"),
                    task: &RAW[1].1[12].1[5].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[8].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[2].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(state of aggregation)}$",
                    pattern: pattern("_{(state of aggregation)}$"),
                    task: &RAW[1].1[32].1[0].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[3].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // dq
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[1].1[8].1[4].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "-$",
                    pattern: pattern("-$"),
                    task: &RAW[1].1[12].1[5].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[7].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[4].1,
                    next: Some(11),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[5].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[5].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[5].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[5].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[5].1,
                    next: Some(10),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(state of aggregation)}$",
                    pattern: pattern("_{(state of aggregation)}$"),
                    task: &RAW[1].1[32].1[0].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[4].1,
                    next: Some(12),
                },
                Transition {
                    #[cfg(test)]
                    name: "=<>",
                    pattern: pattern("=<>"),
                    task: &RAW[1].1[34].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[3].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // b
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[4].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space A",
                    pattern: pattern("space A"),
                    task: &RAW[1].1[19].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "_{(...)}",
                    pattern: pattern("_{(...)}"),
                    task: &RAW[1].1[33].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "_($...$)",
                    pattern: pattern("_($...$)"),
                    task: &RAW[1].1[33].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "_9",
                    pattern: pattern("_9"),
                    task: &RAW[1].1[33].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}{}",
                    pattern: pattern("_\\x{}{}"),
                    task: &RAW[1].1[33].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x{}",
                    pattern: pattern("_\\x{}"),
                    task: &RAW[1].1[33].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "_\\x",
                    pattern: pattern("_\\x"),
                    task: &RAW[1].1[33].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // p
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[1].1[15].1[8].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space A",
                    pattern: pattern("space A"),
                    task: &RAW[1].1[19].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[1].1[30].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "^($...$)",
                    pattern: pattern("^($...$)"),
                    task: &RAW[1].1[30].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "^a",
                    pattern: pattern("^a"),
                    task: &RAW[1].1[31].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}{}",
                    pattern: pattern("^\\x{}{}"),
                    task: &RAW[1].1[31].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x{}",
                    pattern: pattern("^\\x{}"),
                    task: &RAW[1].1[31].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "^\\x",
                    pattern: pattern("^\\x"),
                    task: &RAW[1].1[31].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[1].1[31].1[1].1,
                    next: Some(18),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // bp
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[1].1[17].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "space A",
                    pattern: pattern("space A"),
                    task: &RAW[1].1[19].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[1].1[27].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[1].1[38].1[0].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "$...$",
                    pattern: pattern("$...$"),
                    task: &RAW[1].1[39].1[1].1,
                    next: Some(9),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // rt
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[3].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "[(...)]",
                    pattern: pattern("[(...)]"),
                    task: &RAW[1].1[22].1[0].1,
                    next: Some(5),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[2].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // rdt
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[3].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "[(...)]",
                    pattern: pattern("[(...)]"),
                    task: &RAW[1].1[22].1[1].1,
                    next: Some(21),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[2].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // rdq
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[3].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[2].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
            // c0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[1].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "->",
                    pattern: pattern("->"),
                    task: &RAW[1].1[7].1[2].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[1].1[20].1[4].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1st-level escape",
                    pattern: pattern("1st-level escape"),
                    task: &RAW[1].1[21].1[1].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "...",
                    pattern: pattern("..."),
                    task: &RAW[1].1[23].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ". __* ",
                    pattern: pattern(". __* "),
                    task: &RAW[1].1[24].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[1].1[25].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[1].1[26].1[2].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: ", ",
                    pattern: pattern(", "),
                    task: &RAW[1].1[28].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "^_",
                    pattern: pattern("^_"),
                    task: &RAW[1].1[29].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{}^",
                    pattern: pattern("{}^"),
                    task: &RAW[1].1[36].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{}",
                    pattern: pattern("{}"),
                    task: &RAW[1].1[37].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\bond{(...)}",
                    pattern: pattern("\\bond{(...)}"),
                    task: &RAW[1].1[40].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\frac{(...)}",
                    pattern: pattern("\\frac{(...)}"),
                    task: &RAW[1].1[41].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\overset{(...)}",
                    pattern: pattern("\\overset{(...)}"),
                    task: &RAW[1].1[42].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underset{(...)}",
                    pattern: pattern("\\underset{(...)}"),
                    task: &RAW[1].1[43].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\underbrace{(...)}",
                    pattern: pattern("\\underbrace{(...)}"),
                    task: &RAW[1].1[44].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[1].1[45].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[1].1[46].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[1].1[47].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[1].1[48].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[1].1[49].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[1].1[50].1[1].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "others",
                    pattern: pattern("others"),
                    task: &RAW[1].1[51].1[0].1,
                    next: Some(7),
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[1].1[52].1[3].1,
                    next: Some(7),
                },
            ],
        ],
    },
    Machine {
        name: "a",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0", "1"],
        #[cfg(test)]
        own_states: 2,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[2].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[2].1[3].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[2].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[2].1[5].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[2].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "1/2$",
                    pattern: pattern("1/2$"),
                    task: &RAW[2].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[2].1[2].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[2].1[3].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[2].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[2].1[5].1[0].1,
                    next: None,
                },
            ],
            // 1
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[2].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[2].1[3].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[2].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[2].1[5].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "o",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0", "1"],
        #[cfg(test)]
        own_states: 2,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[3].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[3].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ca",
                    pattern: pattern("\\ca"),
                    task: &RAW[3].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[3].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[3].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[3].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[3].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[3].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[3].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[3].1[9].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[3].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "1/2$",
                    pattern: pattern("1/2$"),
                    task: &RAW[3].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[3].1[2].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[3].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ca",
                    pattern: pattern("\\ca"),
                    task: &RAW[3].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[3].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[3].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[3].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[3].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[3].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[3].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[3].1[9].1[0].1,
                    next: None,
                },
            ],
            // 1
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[3].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[3].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ca",
                    pattern: pattern("\\ca"),
                    task: &RAW[3].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[3].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[3].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[3].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[3].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[3].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[3].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[3].1[9].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "text",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0"],
        #[cfg(test)]
        own_states: 1,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[4].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[4].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[4].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\greek",
                    pattern: pattern("\\greek"),
                    task: &RAW[4].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[4].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[4].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[4].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[4].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[4].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[4].1[6].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[4].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[4].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[4].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\greek",
                    pattern: pattern("\\greek"),
                    task: &RAW[4].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[4].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[4].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[4].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[4].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[4].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[4].1[6].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "pq",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0", "f", "!f"],
        #[cfg(test)]
        own_states: 3,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[5].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[5].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[5].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[5].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[5].1[10].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9",
                    pattern: pattern("-9.,9"),
                    task: &RAW[5].1[11].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[5].1[12].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[5].1[13].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[5].1[14].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[5].1[15].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[5].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[5].1[18].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[5].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[5].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "i$",
                    pattern: pattern("i$"),
                    task: &RAW[5].1[2].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "(KV letters),",
                    pattern: pattern("(KV letters),"),
                    task: &RAW[5].1[3].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "formula$",
                    pattern: pattern("formula$"),
                    task: &RAW[5].1[4].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "1/2$",
                    pattern: pattern("1/2$"),
                    task: &RAW[5].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[5].1[6].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[5].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[5].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[5].1[10].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9",
                    pattern: pattern("-9.,9"),
                    task: &RAW[5].1[11].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[5].1[12].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[5].1[13].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[5].1[14].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[5].1[15].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[5].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[5].1[18].1[0].1,
                    next: None,
                },
            ],
            // f
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[5].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[5].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[5].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[5].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "a-z",
                    pattern: pattern("a-z"),
                    task: &RAW[5].1[9].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[5].1[10].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9",
                    pattern: pattern("-9.,9"),
                    task: &RAW[5].1[11].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[5].1[12].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[5].1[13].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[5].1[14].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[5].1[15].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[5].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[5].1[18].1[0].1,
                    next: None,
                },
            ],
            // !f
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[5].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "state of aggregation $",
                    pattern: pattern("state of aggregation $"),
                    task: &RAW[5].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[5].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[5].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[5].1[10].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9",
                    pattern: pattern("-9.,9"),
                    task: &RAW[5].1[11].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[5].1[12].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[5].1[13].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[5].1[14].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[5].1[15].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[5].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[5].1[17].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[5].1[18].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "bd",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0", "f", "!f"],
        #[cfg(test)]
        own_states: 3,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[6].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9 no missing 0",
                    pattern: pattern("-9.,9 no missing 0"),
                    task: &RAW[6].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ".",
                    pattern: pattern("."),
                    task: &RAW[6].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "x",
                    pattern: pattern("x"),
                    task: &RAW[6].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[6].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[6].1[9].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[6].1[10].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[6].1[11].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[6].1[12].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[6].1[13].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[6].1[14].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[6].1[15].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[6].1[17].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[6].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "x$",
                    pattern: pattern("x$"),
                    task: &RAW[6].1[1].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "formula$",
                    pattern: pattern("formula$"),
                    task: &RAW[6].1[2].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[6].1[3].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9 no missing 0",
                    pattern: pattern("-9.,9 no missing 0"),
                    task: &RAW[6].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ".",
                    pattern: pattern("."),
                    task: &RAW[6].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "x",
                    pattern: pattern("x"),
                    task: &RAW[6].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[6].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[6].1[9].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[6].1[10].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[6].1[11].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[6].1[12].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[6].1[13].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[6].1[14].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[6].1[15].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[6].1[17].1[0].1,
                    next: None,
                },
            ],
            // f
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[6].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9 no missing 0",
                    pattern: pattern("-9.,9 no missing 0"),
                    task: &RAW[6].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ".",
                    pattern: pattern("."),
                    task: &RAW[6].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "a-z",
                    pattern: pattern("a-z"),
                    task: &RAW[6].1[6].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "x",
                    pattern: pattern("x"),
                    task: &RAW[6].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[6].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[6].1[9].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[6].1[10].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[6].1[11].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[6].1[12].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[6].1[13].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[6].1[14].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[6].1[15].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[6].1[17].1[0].1,
                    next: None,
                },
            ],
            // !f
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[6].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9 no missing 0",
                    pattern: pattern("-9.,9 no missing 0"),
                    task: &RAW[6].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ".",
                    pattern: pattern("."),
                    task: &RAW[6].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "x",
                    pattern: pattern("x"),
                    task: &RAW[6].1[7].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "letters",
                    pattern: pattern("letters"),
                    task: &RAW[6].1[8].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "'",
                    pattern: pattern("'"),
                    task: &RAW[6].1[9].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "${(...)}$__$(...)$",
                    pattern: pattern("${(...)}$__$(...)$"),
                    task: &RAW[6].1[10].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{(...)}",
                    pattern: pattern("{(...)}"),
                    task: &RAW[6].1[11].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}{(...)}",
                    pattern: pattern("\\color{(...)}{(...)}"),
                    task: &RAW[6].1[12].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\color{(...)}",
                    pattern: pattern("\\color{(...)}"),
                    task: &RAW[6].1[13].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[6].1[14].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[6].1[15].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[6].1[16].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else2",
                    pattern: pattern("else2"),
                    task: &RAW[6].1[17].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "oxidation",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0"],
        #[cfg(test)]
        own_states: 1,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[7].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "pm-operator",
                    pattern: pattern("pm-operator"),
                    task: &RAW[7].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[7].1[2].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[7].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "pm-operator",
                    pattern: pattern("pm-operator"),
                    task: &RAW[7].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[7].1[2].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "tex-math",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0"],
        #[cfg(test)]
        own_states: 1,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[8].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[8].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[8].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[8].1[4].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[8].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[8].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[8].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[8].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[8].1[4].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "tex-math tight",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0"],
        #[cfg(test)]
        own_states: 1,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[9].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[9].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[9].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[9].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[9].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[9].1[5].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[9].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\ce{(...)}",
                    pattern: pattern("\\ce{(...)}"),
                    task: &RAW[9].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\pu{(...)}",
                    pattern: pattern("\\pu{(...)}"),
                    task: &RAW[9].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\,",
                    pattern: pattern("\\,"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}{}",
                    pattern: pattern("\\x{}{}"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x{}",
                    pattern: pattern("\\x{}"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[9].1[3].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-",
                    pattern: pattern("-"),
                    task: &RAW[9].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "+",
                    pattern: pattern("+"),
                    task: &RAW[9].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[9].1[5].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "9,9",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0"],
        #[cfg(test)]
        own_states: 1,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[10].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[10].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[10].1[2].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[10].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[10].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[10].1[2].1[0].1,
                    next: None,
                },
            ],
        ],
    },
    Machine {
        name: "pu",
        start: 1,
        #[cfg(test)]
        state_names: &["*", "0", "a", "d", "/", "q"],
        #[cfg(test)]
        own_states: 6,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[11].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space$",
                    pattern: pattern("space$"),
                    task: &RAW[11].1[1].1[0].1,
                    next: None,
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[11].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space$",
                    pattern: pattern("space$"),
                    task: &RAW[11].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[11].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[11].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "(-)(9)^(-9)",
                    pattern: pattern("(-)(9)^(-9)"),
                    task: &RAW[11].1[3].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "(-)(9.,9)(e)(99)",
                    pattern: pattern("(-)(9.,9)(e)(99)"),
                    task: &RAW[11].1[4].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[11].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "pm-operator",
                    pattern: pattern("pm-operator"),
                    task: &RAW[11].1[6].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "operator",
                    pattern: pattern("operator"),
                    task: &RAW[11].1[7].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[11].1[10].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[11].1[10].1[0].1,
                    next: Some(3),
                },
            ],
            // a
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[11].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space$",
                    pattern: pattern("space$"),
                    task: &RAW[11].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{[(",
                    pattern: pattern("{[("),
                    task: &RAW[11].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ")]}",
                    pattern: pattern(")]}"),
                    task: &RAW[11].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[11].1[5].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "pm-operator",
                    pattern: pattern("pm-operator"),
                    task: &RAW[11].1[6].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "operator",
                    pattern: pattern("operator"),
                    task: &RAW[11].1[7].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[11].1[10].1[1].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[11].1[10].1[1].1,
                    next: Some(3),
                },
            ],
            // d
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[11].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space$",
                    pattern: pattern("space$"),
                    task: &RAW[11].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "//",
                    pattern: pattern("//"),
                    task: &RAW[11].1[8].1[0].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "/",
                    pattern: pattern("/"),
                    task: &RAW[11].1[9].1[0].1,
                    next: Some(4),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[11].1[10].1[0].1,
                    next: Some(3),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[11].1[10].1[0].1,
                    next: Some(3),
                },
            ],
            // /
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[11].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space$",
                    pattern: pattern("space$"),
                    task: &RAW[11].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[11].1[10].1[2].1,
                    next: Some(5),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[11].1[10].1[2].1,
                    next: Some(5),
                },
            ],
            // q
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[11].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space$",
                    pattern: pattern("space$"),
                    task: &RAW[11].1[1].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[11].1[10].1[2].1,
                    next: Some(5),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[11].1[10].1[2].1,
                    next: Some(5),
                },
            ],
        ],
    },
    Machine {
        name: "pu-2",
        start: 2,
        #[cfg(test)]
        state_names: &["*", "1", "0"],
        #[cfg(test)]
        own_states: 3,
        states: &[
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[12].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "*",
                    pattern: pattern("*"),
                    task: &RAW[12].1[1].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[12].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[12].1[3].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[12].1[6].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[12].1[6].1[0].1,
                    next: Some(1),
                },
            ],
            // 1
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[12].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "*",
                    pattern: pattern("*"),
                    task: &RAW[12].1[1].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[12].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[12].1[3].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "^{(...)}",
                    pattern: pattern("^{(...)}"),
                    task: &RAW[12].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "^(-1)",
                    pattern: pattern("^(-1)"),
                    task: &RAW[12].1[4].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9",
                    pattern: pattern("-9.,9"),
                    task: &RAW[12].1[5].1[1].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[12].1[6].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[12].1[6].1[0].1,
                    next: Some(1),
                },
            ],
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[12].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "*",
                    pattern: pattern("*"),
                    task: &RAW[12].1[1].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "\\x",
                    pattern: pattern("\\x"),
                    task: &RAW[12].1[2].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "space",
                    pattern: pattern("space"),
                    task: &RAW[12].1[3].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "-9.,9",
                    pattern: pattern("-9.,9"),
                    task: &RAW[12].1[5].1[0].1,
                    next: Some(2),
                },
                Transition {
                    #[cfg(test)]
                    name: "{...}",
                    pattern: pattern("{...}"),
                    task: &RAW[12].1[6].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[12].1[6].1[0].1,
                    next: Some(1),
                },
            ],
        ],
    },
    Machine {
        name: "pu-9,9",
        start: 0,
        #[cfg(test)]
        state_names: &["0", "o", "*"],
        #[cfg(test)]
        own_states: 3,
        states: &[
            // 0
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[13].1[0].1[0].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: ",",
                    pattern: pattern(","),
                    task: &RAW[13].1[1].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: ".",
                    pattern: pattern("."),
                    task: &RAW[13].1[2].1[0].1,
                    next: Some(1),
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[13].1[3].1[0].1,
                    next: None,
                },
            ],
            // o
            &[
                Transition {
                    #[cfg(test)]
                    name: "empty",
                    pattern: pattern("empty"),
                    task: &RAW[13].1[0].1[1].1,
                    next: None,
                },
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[13].1[3].1[0].1,
                    next: None,
                },
            ],
            // *
            &[
                Transition {
                    #[cfg(test)]
                    name: "else",
                    pattern: pattern("else"),
                    task: &RAW[13].1[3].1[0].1,
                    next: None,
                },
            ],
        ],
    },
];
