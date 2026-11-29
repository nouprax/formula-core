// mhchem's regular expressions, compiled (`regexps.rs`), made by
// `FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core regexps`;
// do not edit.

/// Each pattern's source, and the pattern compiled.
pub(super) const ALL: &[(&str, RegExp)] = &[
    ("^$", RegExp { at: r0::at, groups: 0, anchored: true, required: &[] }),
    ("^.", RegExp { at: r1::at, groups: 0, anchored: true, required: &[] }),
    ("^\\s", RegExp { at: r2::at, groups: 0, anchored: true, required: &[] }),
    ("^\\s(?=[A-Z\\\\$])", RegExp { at: r3::at, groups: 0, anchored: true, required: &[] }),
    ("^\\s$", RegExp { at: r4::at, groups: 0, anchored: true, required: &[] }),
    ("^[a-z]", RegExp { at: r5::at, groups: 0, anchored: true, required: &[] }),
    ("^x", RegExp { at: r6::at, groups: 0, anchored: true, required: &["x"] }),
    ("^x$", RegExp { at: r7::at, groups: 0, anchored: true, required: &["x"] }),
    ("^i$", RegExp { at: r8::at, groups: 0, anchored: true, required: &["i"] }),
    ("^(?:[a-zA-Z\\u03B1-\\u03C9\\u0391-\\u03A9?@]|(?:\\\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\\s+|\\{\\}|(?![a-zA-Z]))))+", RegExp { at: r9::at, groups: 0, anchored: true, required: &[] }),
    ("^\\\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\\s+|\\{\\}|(?![a-zA-Z]))", RegExp { at: r10::at, groups: 0, anchored: true, required: &["\\"] }),
    ("^(?:([a-z])(?:$|[^a-zA-Z]))$", RegExp { at: r11::at, groups: 1, anchored: true, required: &[] }),
    ("^\\$(?:([a-z])(?:$|[^a-zA-Z]))\\$$", RegExp { at: r12::at, groups: 1, anchored: true, required: &["$", "$"] }),
    ("^(?:\\$?[\\u03B1-\\u03C9]\\$?|\\$?\\\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega)\\s*\\$?)(?:\\s+|\\{\\}|(?![a-zA-Z]))$", RegExp { at: r13::at, groups: 0, anchored: true, required: &[] }),
    ("^[0-9]+", RegExp { at: r14::at, groups: 0, anchored: true, required: &[] }),
    ("^[+\\-]?(?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\\.[0-9]+))", RegExp { at: r15::at, groups: 0, anchored: true, required: &[] }),
    ("^[+\\-]?[0-9]+(?:[.,][0-9]+)?", RegExp { at: r16::at, groups: 0, anchored: true, required: &[] }),
    ("^(\\+\\-|\\+\\/\\-|\\+|\\-|\\\\pm\\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\\.[0-9]+)?)\\^([+\\-]?[0-9]+|\\{[+\\-]?[0-9]+\\})", RegExp { at: r17::at, groups: 3, anchored: true, required: &["^"] }),
    ("^_\\{(\\([a-z]{1,3}\\))\\}", RegExp { at: r18::at, groups: 1, anchored: true, required: &["_{", "}"] }),
    ("^(?:\\\\\\{|\\[|\\()", RegExp { at: r19::at, groups: 0, anchored: true, required: &[] }),
    ("^(?:\\)|\\]|\\\\\\})", RegExp { at: r20::at, groups: 0, anchored: true, required: &[] }),
    ("^[,;]\\s*", RegExp { at: r21::at, groups: 0, anchored: true, required: &[] }),
    ("^[,;]", RegExp { at: r22::at, groups: 0, anchored: true, required: &[] }),
    ("^[.]", RegExp { at: r23::at, groups: 0, anchored: true, required: &[] }),
    ("^([.\\u22C5\\u00B7\\u2022]|[*])\\s*", RegExp { at: r24::at, groups: 1, anchored: true, required: &[] }),
    ("^\\.\\.\\.(?=$|[^.])", RegExp { at: r25::at, groups: 0, anchored: true, required: &["..."] }),
    ("^\\^([0-9]+|[^\\\\_])", RegExp { at: r26::at, groups: 1, anchored: true, required: &["^"] }),
    ("^\\^(\\\\[a-zA-Z]+)\\s*", RegExp { at: r27::at, groups: 1, anchored: true, required: &["^"] }),
    ("^\\^(-?\\d+)", RegExp { at: r28::at, groups: 1, anchored: true, required: &["^"] }),
    ("^'", RegExp { at: r29::at, groups: 0, anchored: true, required: &["'"] }),
    ("^_([+\\-]?[0-9]+|[^\\\\])", RegExp { at: r30::at, groups: 1, anchored: true, required: &["_"] }),
    ("^_(\\\\[a-zA-Z]+)\\s*", RegExp { at: r31::at, groups: 1, anchored: true, required: &["_"] }),
    ("^(?:\\^(?=_)|\\_(?=\\^)|[\\^_]$)", RegExp { at: r32::at, groups: 0, anchored: true, required: &[] }),
    ("^\\{\\}(?=\\^)", RegExp { at: r33::at, groups: 0, anchored: true, required: &["{}"] }),
    ("^\\{\\}", RegExp { at: r34::at, groups: 0, anchored: true, required: &["{}"] }),
    ("^[=<>]", RegExp { at: r35::at, groups: 0, anchored: true, required: &[] }),
    ("^[#\\u2261]", RegExp { at: r36::at, groups: 0, anchored: true, required: &[] }),
    ("^\\+", RegExp { at: r37::at, groups: 0, anchored: true, required: &["+"] }),
    ("^-(?=[\\s_},;\\]/]|$|\\([a-z]+\\))", RegExp { at: r38::at, groups: 0, anchored: true, required: &["-"] }),
    ("^-(?=[0-9])", RegExp { at: r39::at, groups: 0, anchored: true, required: &["-"] }),
    ("^-(?=(?:[spd]|sp)(?:$|[\\s,;\\)\\]\\}]))", RegExp { at: r40::at, groups: 0, anchored: true, required: &["-"] }),
    ("^-", RegExp { at: r41::at, groups: 0, anchored: true, required: &["-"] }),
    ("^(?:\\\\pm|\\$\\\\pm\\$|\\+-|\\+\\/-)", RegExp { at: r42::at, groups: 0, anchored: true, required: &[] }),
    ("^(?:\\+|(?:[\\-=<>]|<<|>>|\\\\approx|\\$\\\\approx\\$)(?=\\s|$|-?[0-9]))", RegExp { at: r43::at, groups: 0, anchored: true, required: &[] }),
    ("^(?:v|\\(v\\)|\\^|\\(\\^\\))(?=$|[\\s,;\\)\\]\\}])", RegExp { at: r44::at, groups: 0, anchored: true, required: &[] }),
    ("^(?:<->|<-->|->|<-|<=>>|<<=>|<=>|[\\u2192\\u27F6\\u21CC])", RegExp { at: r45::at, groups: 0, anchored: true, required: &[] }),
    ("^[CMT](?=\\[)", RegExp { at: r46::at, groups: 0, anchored: true, required: &[] }),
    ("^(&|\\\\\\\\|\\\\hline)\\s*", RegExp { at: r47::at, groups: 1, anchored: true, required: &[] }),
    ("^(?:\\\\[,\\ ;:])", RegExp { at: r48::at, groups: 0, anchored: true, required: &[] }),
    ("^\\\\ca(?:\\s+|(?![a-zA-Z]))", RegExp { at: r49::at, groups: 0, anchored: true, required: &["\\ca"] }),
    ("^(?:\\\\[a-zA-Z]+\\s*|\\\\[_&{}%])", RegExp { at: r50::at, groups: 0, anchored: true, required: &[] }),
    ("^(?:[0-9]{1,2}[spdfgh]|[0-9]{0,2}sp)(?=$|[^a-zA-Z])", RegExp { at: r51::at, groups: 0, anchored: true, required: &[] }),
    ("^[\\/~|]", RegExp { at: r52::at, groups: 0, anchored: true, required: &[] }),
    ("^(?:[+-][IVX]+|(?:\\\\pm|\\$\\\\pm\\$|\\+-|\\+\\/-)\\s*0)$", RegExp { at: r53::at, groups: 0, anchored: true, required: &[] }),
    ("^(?:[+-]?[IVX]+|(?:\\\\pm|\\$\\\\pm\\$|\\+-|\\+\\/-)\\s*0)$", RegExp { at: r54::at, groups: 0, anchored: true, required: &[] }),
    ("^[+\\-]?(?:[0-9]+|\\$[a-z]\\$|[a-z])\\/[0-9]+(?:\\$[a-z]\\$|[a-z])?$", RegExp { at: r55::at, groups: 0, anchored: true, required: &["/"] }),
    ("^(?:[A-Z][a-z]{0,2}|i)(?=,)", RegExp { at: r56::at, groups: 0, anchored: true, required: &[] }),
    ("^(?:pH|pOH|pC|pK|iPr|iBu)(?=$|[^a-zA-Z])", RegExp { at: r57::at, groups: 0, anchored: true, required: &[] }),
    ("^\\s*(\\/)\\s*", RegExp { at: r58::at, groups: 1, anchored: true, required: &[] }),
    ("^\\s*(\\/\\/)\\s*", RegExp { at: r59::at, groups: 1, anchored: true, required: &[] }),
    ("^\\s*[*.]\\s*", RegExp { at: r60::at, groups: 0, anchored: true, required: &[] }),
    ("^\\\\[a-zA-Z]+\\{", RegExp { at: r61::at, groups: 0, anchored: true, required: &["\\", "{"] }),
    ("^(\\+\\-|\\+\\/\\-|\\+|\\-|\\\\pm\\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\\.[0-9]+))?(\\((?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\\.[0-9]+))\\))?(?:(?:([eE])|\\s*(\\*|x|\\\\times|\\u00D7)\\s*10\\^)([+\\-]?[0-9]+|\\{[+\\-]?[0-9]+\\}))?", RegExp { at: r62::at, groups: 6, anchored: true, required: &[] }),
    ("^\\([a-z]{1,3}(?=[\\),])", RegExp { at: r63::at, groups: 0, anchored: true, required: &["("] }),
    ("^($|[\\s,;\\)\\]\\}])", RegExp { at: r64::at, groups: 1, anchored: true, required: &[] }),
    ("^(?:\\((?:\\\\ca\\s?)?\\$[amothc]\\$\\))", RegExp { at: r65::at, groups: 0, anchored: true, required: &[] }),
    ("^(?=\\{)", RegExp { at: r66::at, groups: 0, anchored: true, required: &[] }),
    ("^(?:(?:(?:\\([+\\-]?[0-9]+\\/[0-9]+\\)|[+\\-]?(?:[0-9]+|\\$[a-z]\\$|[a-z])\\/[0-9]+|[+\\-]?[0-9]+[.,][0-9]+|[+\\-]?\\.[0-9]+|[+\\-]?[0-9]+)(?:[a-z](?=\\s*[A-Z]))?)|[+\\-]?[a-z](?=\\s*[A-Z])|\\+(?!\\s))", RegExp { at: r67::at, groups: 0, anchored: true, required: &[] }),
    ("^\\$(?:\\(?[+\\-]?(?:[0-9]*[a-z]?[+\\-])?[0-9]*[a-z](?:[+\\-][0-9]*[a-z]?)?\\)?|\\+|-)\\$$", RegExp { at: r68::at, groups: 0, anchored: true, required: &["$", "$"] }),
    ("^\\([a-z]+\\)$", RegExp { at: r69::at, groups: 0, anchored: true, required: &["(", ")"] }),
    ("^(?:[a-z]|(?:[0-9\\ \\+\\-\\,\\.\\(\\)]+[a-z])+[0-9\\ \\+\\-\\,\\.\\(\\)]*|(?:[a-z][0-9\\ \\+\\-\\,\\.\\(\\)]+)+[a-z]?)$", RegExp { at: r70::at, groups: 0, anchored: true, required: &[] }),
    ("^[+\\-]", RegExp { at: r71::at, groups: 0, anchored: true, required: &[] }),
    ("^([0-9]+|\\$[a-z]\\$|[a-z])\\/([0-9]+)(\\$[a-z]\\$|[a-z])?$", RegExp { at: r72::at, groups: 3, anchored: true, required: &["/"] }),
    ("^[1-9][0-9]*$", RegExp { at: r73::at, groups: 0, anchored: true, required: &[] }),
    ("[,.]", RegExp { at: r74::at, groups: 0, anchored: false, required: &[] }),
    ("\\u00B0C|\\^oC|\\^{o}C", RegExp { at: r75::at, groups: 0, anchored: false, required: &[] }),
    ("\\u00B0F|\\^oF|\\^{o}F", RegExp { at: r76::at, groups: 0, anchored: false, required: &[] }),
    ("[\\^_]", RegExp { at: r77::at, groups: 0, anchored: false, required: &[] }),
    ("\\\\underset{\\\\lower2mu{(.*?)}}{\\\\overset{(.*?)}{\\\\long(.*?)}}", RegExp { at: r78::at, groups: 3, anchored: false, required: &["\\underset{\\lower2mu{", "}}{\\overset{", "}{\\long", "}}"] }),
    ("\\\\overset{(.*?)}{\\\\long(.*?)}", RegExp { at: r79::at, groups: 2, anchored: false, required: &["\\overset{", "}{\\long", "}"] }),
    ("\\\\rlap\\{\\\\lower\\.1em\\{-\\}\\}\\\\raise\\.1em\\{\\\\tripledash\\}", RegExp { at: r80::at, groups: 0, anchored: false, required: &["\\rlap{\\lower.1em{-}}\\raise.1em{\\tripledash}"] }),
    ("\\\\rlap\\{\\\\lower\\.2em\\{-\\}\\}\\\\rlap\\{\\\\raise\\.2em\\{\\\\tripledash\\}\\}-", RegExp { at: r81::at, groups: 0, anchored: false, required: &["\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{\\tripledash}}-"] }),
    ("\\\\rlap\\{\\\\lower\\.2em\\{-\\}\\}\\\\rlap\\{\\\\raise.2em\\{-\\}\\}\\\\tripledash", RegExp { at: r82::at, groups: 0, anchored: false, required: &["\\rlap{\\lower.2em{-}}\\rlap{\\raise", "2em{-}}\\tripledash"] }),
    ("\\\\(x?(?:long)?(?:left|right|[Ll]eftright|[Rr]ightleft)(?:arrow|harpoons))", RegExp { at: r83::at, groups: 1, anchored: false, required: &["\\"] }),
];

// /^$/
mod r0 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^./
mod r1 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\s/
mod r2 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\s(?=[A-Z\\$])/
mod r3 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z' | '\\' | '$') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\s$/
mod r4 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[a-z]/
mod r5 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^x/
mod r6 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("x") && done(s, i + 1, st)
    }
}

// /^x$/
mod r7 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("x") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^i$/
mod r8 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("i") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:[a-zA-Z\u03B1-\u03C9\u0391-\u03A9?@]|(?:\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\s+|\{\}|(?![a-zA-Z]))))+/
mod r9 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f48(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f48(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f2(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f47(s, i, st);
            st.start[0] = saved;
            found
        } || (st.count[0] >= 1 && done(s, i, st)))
    }

    fn f47(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f46(s, i, st)
    }

    fn f46(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f45(s, i + 1, st)
    }

    fn f45(s: &str, i: usize, st: &mut S) -> bool {
        f10(s, i, st) || f11(s, i, st) || f12(s, i, st) || f13(s, i, st) || f14(s, i, st) || f15(s, i, st) || f16(s, i, st) || f17(s, i, st) || f18(s, i, st) || f19(s, i, st) || f20(s, i, st) || f21(s, i, st) || f22(s, i, st) || f23(s, i, st) || f24(s, i, st) || f25(s, i, st) || f26(s, i, st) || f27(s, i, st) || f28(s, i, st) || f29(s, i, st) || f30(s, i, st) || f31(s, i, st) || f32(s, i, st) || f33(s, i, st) || f34(s, i, st) || f35(s, i, st) || f36(s, i, st) || f37(s, i, st) || f38(s, i, st) || f39(s, i, st) || f40(s, i, st) || f41(s, i, st) || f42(s, i, st) || f43(s, i, st) || f44(s, i, st)
    }

    fn f44(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Omega") && f9(s, i + 5, st)
    }

    fn f43(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Psi") && f9(s, i + 3, st)
    }

    fn f42(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Phi") && f9(s, i + 3, st)
    }

    fn f41(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Upsilon") && f9(s, i + 7, st)
    }

    fn f40(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Sigma") && f9(s, i + 5, st)
    }

    fn f39(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Pi") && f9(s, i + 2, st)
    }

    fn f38(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Xi") && f9(s, i + 2, st)
    }

    fn f37(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Lambda") && f9(s, i + 6, st)
    }

    fn f36(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Theta") && f9(s, i + 5, st)
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Delta") && f9(s, i + 5, st)
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Gamma") && f9(s, i + 5, st)
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omega") && f9(s, i + 5, st)
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("psi") && f9(s, i + 3, st)
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("chi") && f9(s, i + 3, st)
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("phi") && f9(s, i + 3, st)
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("upsilon") && f9(s, i + 7, st)
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("tau") && f9(s, i + 3, st)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("sigma") && f9(s, i + 5, st)
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("rho") && f9(s, i + 3, st)
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pi") && f9(s, i + 2, st)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omicron") && f9(s, i + 7, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("xi") && f9(s, i + 2, st)
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("nu") && f9(s, i + 2, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("mu") && f9(s, i + 2, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("lambda") && f9(s, i + 6, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("kappa") && f9(s, i + 5, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("iota") && f9(s, i + 4, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("theta") && f9(s, i + 5, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("eta") && f9(s, i + 3, st)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("zeta") && f9(s, i + 4, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("epsilon") && f9(s, i + 7, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("delta") && f9(s, i + 5, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("gamma") && f9(s, i + 5, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("beta") && f9(s, i + 4, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("alpha") && f9(s, i + 5, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        f5(s, i, st) || f6(s, i, st) || f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f7(s, i, st);
        if found == true {
            st.caps = saved;
            return false;
        }
        f3(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{}") && f3(s, i + 2, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z' | 'α'..='ω' | 'Α'..='Ω' | '?' | '@') => f3(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f2(s, i, st);
        st.count[0] = count;
        found
    }
}

// /^\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega|Gamma|Delta|Theta|Lambda|Xi|Pi|Sigma|Upsilon|Phi|Psi|Omega)(?:\s+|\{\}|(?![a-zA-Z]))/
mod r10 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f43(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f43(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f42(s, i, st)
    }

    fn f42(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f41(s, i + 1, st)
    }

    fn f41(s: &str, i: usize, st: &mut S) -> bool {
        f6(s, i, st) || f7(s, i, st) || f8(s, i, st) || f9(s, i, st) || f10(s, i, st) || f11(s, i, st) || f12(s, i, st) || f13(s, i, st) || f14(s, i, st) || f15(s, i, st) || f16(s, i, st) || f17(s, i, st) || f18(s, i, st) || f19(s, i, st) || f20(s, i, st) || f21(s, i, st) || f22(s, i, st) || f23(s, i, st) || f24(s, i, st) || f25(s, i, st) || f26(s, i, st) || f27(s, i, st) || f28(s, i, st) || f29(s, i, st) || f30(s, i, st) || f31(s, i, st) || f32(s, i, st) || f33(s, i, st) || f34(s, i, st) || f35(s, i, st) || f36(s, i, st) || f37(s, i, st) || f38(s, i, st) || f39(s, i, st) || f40(s, i, st)
    }

    fn f40(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Omega") && f5(s, i + 5, st)
    }

    fn f39(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Psi") && f5(s, i + 3, st)
    }

    fn f38(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Phi") && f5(s, i + 3, st)
    }

    fn f37(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Upsilon") && f5(s, i + 7, st)
    }

    fn f36(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Sigma") && f5(s, i + 5, st)
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Pi") && f5(s, i + 2, st)
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Xi") && f5(s, i + 2, st)
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Lambda") && f5(s, i + 6, st)
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Theta") && f5(s, i + 5, st)
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Delta") && f5(s, i + 5, st)
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("Gamma") && f5(s, i + 5, st)
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omega") && f5(s, i + 5, st)
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("psi") && f5(s, i + 3, st)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("chi") && f5(s, i + 3, st)
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("phi") && f5(s, i + 3, st)
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("upsilon") && f5(s, i + 7, st)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("tau") && f5(s, i + 3, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("sigma") && f5(s, i + 5, st)
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("rho") && f5(s, i + 3, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pi") && f5(s, i + 2, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omicron") && f5(s, i + 7, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("xi") && f5(s, i + 2, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("nu") && f5(s, i + 2, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("mu") && f5(s, i + 2, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("lambda") && f5(s, i + 6, st)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("kappa") && f5(s, i + 5, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("iota") && f5(s, i + 4, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("theta") && f5(s, i + 5, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("eta") && f5(s, i + 3, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("zeta") && f5(s, i + 4, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("epsilon") && f5(s, i + 7, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("delta") && f5(s, i + 5, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("gamma") && f5(s, i + 5, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("beta") && f5(s, i + 4, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("alpha") && f5(s, i + 5, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f3(s, i, st);
        if found == true {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{}") && done(s, i + 2, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:([a-z])(?:$|[^a-zA-Z]))$/
mod r11 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f6(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f5(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f4(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f2(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^\$(?:([a-z])(?:$|[^a-zA-Z]))\$$/
mod r12 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f8(s, i + 1, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f7(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:\$?[\u03B1-\u03C9]\$?|\$?\\(?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega)\s*\$?)(?:\s+|\{\}|(?![a-zA-Z]))$/
mod r13 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f40(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f40(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f39(s, i, st)
    }

    fn f39(s: &str, i: usize, st: &mut S) -> bool {
        f9(s, i, st) || f38(s, i, st)
    }

    fn f38(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '$' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f37(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f37(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f36(s, i + 1, st)
    }

    fn f36(s: &str, i: usize, st: &mut S) -> bool {
        f12(s, i, st) || f13(s, i, st) || f14(s, i, st) || f15(s, i, st) || f16(s, i, st) || f17(s, i, st) || f18(s, i, st) || f19(s, i, st) || f20(s, i, st) || f21(s, i, st) || f22(s, i, st) || f23(s, i, st) || f24(s, i, st) || f25(s, i, st) || f26(s, i, st) || f27(s, i, st) || f28(s, i, st) || f29(s, i, st) || f30(s, i, st) || f31(s, i, st) || f32(s, i, st) || f33(s, i, st) || f34(s, i, st) || f35(s, i, st)
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omega") && f11(s, i + 5, st)
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("psi") && f11(s, i + 3, st)
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("chi") && f11(s, i + 3, st)
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("phi") && f11(s, i + 3, st)
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("upsilon") && f11(s, i + 7, st)
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("tau") && f11(s, i + 3, st)
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("sigma") && f11(s, i + 5, st)
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("rho") && f11(s, i + 3, st)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pi") && f11(s, i + 2, st)
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("omicron") && f11(s, i + 7, st)
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("xi") && f11(s, i + 2, st)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("nu") && f11(s, i + 2, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("mu") && f11(s, i + 2, st)
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("lambda") && f11(s, i + 6, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("kappa") && f11(s, i + 5, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("iota") && f11(s, i + 4, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("theta") && f11(s, i + 5, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("eta") && f11(s, i + 3, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("zeta") && f11(s, i + 4, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("epsilon") && f11(s, i + 7, st)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("delta") && f11(s, i + 5, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("gamma") && f11(s, i + 5, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("beta") && f11(s, i + 4, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("alpha") && f11(s, i + 5, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f10(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '$' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '$' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'α'..='ω') => f7(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '$' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        f2(s, i, st) || f3(s, i, st) || f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f4(s, i, st);
        if found == true {
            st.caps = saved;
            return false;
        }
        f1(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{}") && f1(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[0-9]+/
mod r14 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^[+\-]?(?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))/
mod r15 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f12(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f11(s, i, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f10(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        f6(s, i, st) || f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f7(s, i + 1, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f2(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f5(s, i, st);
            st.start[0] = saved;
            found
        } || done(s, i, st))
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f2(s, i, st);
        st.count[0] = count;
        found
    }
}

// /^[+\-]?[0-9]+(?:[.,][0-9]+)?/
mod r16 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f2(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f5(s, i, st);
            st.start[0] = saved;
            found
        } || done(s, i, st))
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '.' | ',') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f2(s, i, st);
        st.count[0] = count;
        found
    }
}

// /^(\+\-|\+\/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+)?)\^([+\-]?[0-9]+|\{[+\-]?[0-9]+\})/
mod r17 {
    use super::*;

    type S = St<4, 3>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f35(s, i, st) {
            out[..4].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f24(s, i, st)
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[2], st.start[2]);
        st.count[2] = 0;
        let found = f25(s, i, st);
        (st.count[2], st.start[2]) = saved;
        found
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[2] < 1 && {
            let saved = st.start[2];
            st.start[2] = i;
            let found = f34(s, i, st);
            st.start[2] = saved;
            found
        } || f23(s, i, st))
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f28(s, i, st) || f29(s, i, st) || f30(s, i, st) || f31(s, i, st) || f33(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && f32(s, i + 3, st)
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f27(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f27(s, i + 1, st)
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && f27(s, i + 1, st)
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && f27(s, i + 3, st)
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && f27(s, i + 2, st)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f26(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[2] {
            return false;
        }
        let count = st.count[2];
        st.count[2] = count + 1;
        let found = f25(s, i, st);
        st.count[2] = count;
        found
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f16(s, i, st) || f22(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f17(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[1], st.start[1]);
        st.count[1] = 0;
        let found = f18(s, i, st);
        (st.count[1], st.start[1]) = saved;
        found
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[1] < 1 && {
            let saved = st.start[1];
            st.start[1] = i;
            let found = f21(s, i, st);
            st.start[1] = saved;
            found
        } || f10(s, i, st))
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f20(s, i + 1, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f19(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[1] {
            return false;
        }
        let count = st.count[1];
        st.count[1] = count + 1;
        let found = f18(s, i, st);
        st.count[1] = count;
        found
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f12(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f15(s, i, st);
            st.start[0] = saved;
            found
        } || f10(s, i, st))
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => f14(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f13(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f12(s, i, st);
        st.count[0] = count;
        found
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f9(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f8(s, i + 1, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f3(s, i, st) || f7(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && f6(s, i + 1, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f5(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && f1(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }
}

// /^_\{(\([a-z]{1,3}\))\}/
mod r18 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_{") && f6(s, i + 2, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f5(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 3 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && done(s, i + 1, st)
    }
}

// /^(?:\\\{|\[|\()/
mod r19 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && done(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("[") && done(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\{") && done(s, i + 2, st)
    }
}

// /^(?:\)|\]|\\\})/
mod r20 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\}") && done(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("]") && done(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && done(s, i + 1, st)
    }
}

// /^[,;]\s*/
mod r21 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | ';') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^[,;]/
mod r22 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | ';') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^[.]/
mod r23 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '.') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^([.\u22C5\u00B7\u2022]|[*])\s*/
mod r24 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '*') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '.' | '⋅' | '·' | '•') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\.\.\.(?=$|[^.])/
mod r25 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("...") && f3(s, i + 3, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, '.')) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^\^([0-9]+|[^\\_])/
mod r26 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f2(s, i, st) || f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, '\\' | '_')) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^\^(\\[a-zA-Z]+)\s*/
mod r27 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\^(-?\d+)/
mod r28 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '-' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if c.is_ascii_digit() => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^'/
mod r29 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("'") && done(s, i + 1, st)
    }
}

// /^_([+\-]?[0-9]+|[^\\])/
mod r30 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, '\\')) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^_(\\[a-zA-Z]+)\s*/
mod r31 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f4(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:\^(?=_)|\_(?=\^)|[\^_]$)/
mod r32 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f6(s, i, st) || f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '^' | '_') => f7(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f4(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && yes(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("_") && yes(s, i + 1, st)
    }
}

// /^\{\}(?=\^)/
mod r33 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{}") && f2(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && yes(s, i + 1, st)
    }
}

// /^\{\}/
mod r34 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{}") && done(s, i + 2, st)
    }
}

// /^[=<>]/
mod r35 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '=' | '<' | '>') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^[#\u2261]/
mod r36 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '#' | '≡') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\+/
mod r37 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && done(s, i + 1, st)
    }
}

// /^-(?=[\s_},;\]/]|$|\([a-z]+\))/
mod r38 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f8(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f6(s, i + 1, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st) || f5(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f3(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && yes(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if (matches!(c, '_' | '}' | ',' | ';' | ']' | '/') || is_js_space(c)) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^-(?=[0-9])/
mod r39 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '0'..='9') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^-(?=(?:[spd]|sp)(?:$|[\s,;\)\]\}]))/
mod r40 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f7(s, i + 1, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f6(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("sp") && f3(s, i + 2, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 's' | 'p' | 'd') => f3(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if (matches!(c, ',' | ';' | ')' | ']' | '}') || is_js_space(c)) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^-/
mod r41 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && done(s, i + 1, st)
    }
}

// /^(?:\\pm|\$\\pm\$|\+-|\+\/-)/
mod r42 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f3(s, i, st) || f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && done(s, i + 3, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && done(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$\\pm$") && done(s, i + 5, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && done(s, i + 3, st)
    }
}

// /^(?:\+|(?:[\-=<>]|<<|>>|\\approx|\$\\approx\$)(?=\s|$|-?[0-9]))/
mod r43 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f14(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f13(s, i, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f12(s, i, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        f7(s, i, st) || f8(s, i, st) || f9(s, i, st) || f10(s, i, st) || f11(s, i, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$\\approx$") && f6(s, i + 9, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\approx") && f6(s, i + 7, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(">>") && f6(s, i + 2, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<<") && f6(s, i + 2, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '-' | '=' | '<' | '>') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f2(s, i, st) || f3(s, i, st) || f5(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '-' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '0'..='9') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && done(s, i + 1, st)
    }
}

// /^(?:v|\(v\)|\^|\(\^\))(?=$|[\s,;\)\]\}])/
mod r44 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f5(s, i, st) || f6(s, i, st) || f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(^)") && f3(s, i + 3, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^") && f3(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(v)") && f3(s, i + 3, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("v") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if (matches!(c, ',' | ';' | ')' | ']' | '}') || is_js_space(c)) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^(?:<->|<-->|->|<-|<=>>|<<=>|<=>|[\u2192\u27F6\u21CC])/
mod r45 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f2(s, i, st) || f3(s, i, st) || f4(s, i, st) || f5(s, i, st) || f6(s, i, st) || f7(s, i, st) || f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '→' | '⟶' | '⇌') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<=>") && done(s, i + 3, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<<=>") && done(s, i + 4, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<=>>") && done(s, i + 4, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<-") && done(s, i + 2, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("->") && done(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<-->") && done(s, i + 4, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("<->") && done(s, i + 3, st)
    }
}

// /^[CMT](?=\[)/
mod r46 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'C' | 'M' | 'T') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("[") && yes(s, i + 1, st)
    }
}

// /^(&|\\\\|\\hline)\s*/
mod r47 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st) || f4(s, i, st) || f5(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\hline") && f2(s, i + 6, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\\\") && f2(s, i + 2, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("&") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:\\[,\ ;:])/
mod r48 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | ' ' | ';' | ':') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^\\ca(?:\s+|(?![a-zA-Z]))/
mod r49 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\ca") && f4(s, i + 3, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f1(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f2(s, i, st);
        if found == true {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:\\[a-zA-Z]+\s*|\\[_&{}%])/
mod r50 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '_' | '&' | '{' | '}' | '%') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^(?:[0-9]{1,2}[spdfgh]|[0-9]{0,2}sp)(?=$|[^a-zA-Z])/
mod r51 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        f5(s, i, st) || f7(s, i, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 2 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("sp") && f3(s, i + 2, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 2 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 's' | 'p' | 'd' | 'f' | 'g' | 'h') => f3(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^[\/~|]/
mod r52 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '/' | '~' | '|') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^(?:[+-][IVX]+|(?:\\pm|\$\\pm\$|\+-|\+\/-)\s*0)$/
mod r53 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f12(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f11(s, i, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        f6(s, i, st) || f7(s, i, st) || f8(s, i, st) || f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && f5(s, i + 3, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && f5(s, i + 2, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$\\pm$") && f5(s, i + 5, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && f5(s, i + 3, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("0") && f1(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '+' | '-') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'I' | 'V' | 'X') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:[+-]?[IVX]+|(?:\\pm|\$\\pm\$|\+-|\+\/-)\s*0)$/
mod r54 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f12(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f11(s, i, st)
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        f3(s, i, st) || f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        f6(s, i, st) || f7(s, i, st) || f8(s, i, st) || f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && f5(s, i + 3, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && f5(s, i + 2, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$\\pm$") && f5(s, i + 5, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && f5(s, i + 3, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("0") && f1(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'I' | 'V' | 'X') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[+\-]?(?:[0-9]+|\$[a-z]\$|[a-z])\/[0-9]+(?:\$[a-z]\$|[a-z])?$/
mod r55 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f19(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f18(s, i, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f17(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        f12(s, i, st) || f15(s, i, st) || f16(s, i, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f11(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f14(s, i + 1, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f13(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f11(s, i + 1, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f10(s, i + 1, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f3(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f9(s, i, st);
            st.start[0] = saved;
            found
        } || f1(s, i, st))
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        f7(s, i, st) || f8(s, i, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f6(s, i + 1, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f5(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f3(s, i, st);
        st.count[0] = count;
        found
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:[A-Z][a-z]{0,2}|i)(?=,)/
mod r56 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f7(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f6(s, i, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("i") && f2(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z') => f3(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 2 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(",") && yes(s, i + 1, st)
    }
}

// /^(?:pH|pOH|pC|pK|iPr|iBu)(?=$|[^a-zA-Z])/
mod r57 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f11(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        f4(s, i, st) || f5(s, i, st) || f6(s, i, st) || f7(s, i, st) || f8(s, i, st) || f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("iBu") && f3(s, i + 3, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("iPr") && f3(s, i + 3, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pK") && f3(s, i + 2, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pC") && f3(s, i + 2, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pOH") && f3(s, i + 3, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("pH") && f3(s, i + 2, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st) || f2(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if !(matches!(c, 'a'..='z' | 'A'..='Z')) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && yes(s, i, st)
    }
}

// /^\s*(\/)\s*/
mod r58 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\s*(\/\/)\s*/
mod r59 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f6(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f5(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("//") && f2(s, i + 2, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\s*[*.]\s*/
mod r60 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '*' | '.') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if done(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }
}

// /^\\[a-zA-Z]+\{/
mod r61 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z' | 'A'..='Z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && done(s, i + 1, st)
    }
}

// /^(\+\-|\+\/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))?(\((?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))\))?(?:(?:([eE])|\s*(\*|x|\\times|\u00D7)\s*10\^)([+\-]?[0-9]+|\{[+\-]?[0-9]+\}))?/
mod r62 {
    use super::*;

    type S = St<7, 6>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f67(s, i, st) {
            out[..7].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f67(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f56(s, i, st)
    }

    fn f56(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[5], st.start[5]);
        st.count[5] = 0;
        let found = f57(s, i, st);
        (st.count[5], st.start[5]) = saved;
        found
    }

    fn f57(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[5] < 1 && {
            let saved = st.start[5];
            st.start[5] = i;
            let found = f66(s, i, st);
            st.start[5] = saved;
            found
        } || f42(s, i, st))
    }

    fn f66(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f60(s, i, st) || f61(s, i, st) || f62(s, i, st) || f63(s, i, st) || f65(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f65(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\pm") && f64(s, i + 3, st)
    }

    fn f64(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f59(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f63(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f59(s, i + 1, st)
    }

    fn f62(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && f59(s, i + 1, st)
    }

    fn f61(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+/-") && f59(s, i + 3, st)
    }

    fn f60(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+-") && f59(s, i + 2, st)
    }

    fn f59(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f58(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f58(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[5] {
            return false;
        }
        let count = st.count[5];
        st.count[5] = count + 1;
        let found = f57(s, i, st);
        st.count[5] = count;
        found
    }

    fn f42(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[3], st.start[3]);
        st.count[3] = 0;
        let found = f43(s, i, st);
        (st.count[3], st.start[3]) = saved;
        found
    }

    fn f43(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[3] < 1 && {
            let saved = st.start[3];
            st.start[3] = i;
            let found = f55(s, i, st);
            st.start[3] = saved;
            found
        } || f25(s, i, st))
    }

    fn f55(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f51(s, i, st) || f54(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f54(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f53(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f53(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f52(s, i + 1, st)
    }

    fn f52(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f45(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f51(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f46(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f46(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[4], st.start[4]);
        st.count[4] = 0;
        let found = f47(s, i, st);
        (st.count[4], st.start[4]) = saved;
        found
    }

    fn f47(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[4] < 1 && {
            let saved = st.start[4];
            st.start[4] = i;
            let found = f50(s, i, st);
            st.start[4] = saved;
            found
        } || f45(s, i, st))
    }

    fn f50(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => f49(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f49(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f48(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f48(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[4] {
            return false;
        }
        let count = st.count[4];
        st.count[4] = count + 1;
        let found = f47(s, i, st);
        st.count[4] = count;
        found
    }

    fn f45(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f44(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f44(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[3] {
            return false;
        }
        let count = st.count[3];
        st.count[3] = count + 1;
        let found = f43(s, i, st);
        st.count[3] = count;
        found
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[1], st.start[1]);
        st.count[1] = 0;
        let found = f26(s, i, st);
        (st.count[1], st.start[1]) = saved;
        found
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[1] < 1 && {
            let saved = st.start[1];
            st.start[1] = i;
            let found = f41(s, i, st);
            st.start[1] = saved;
            found
        } || f1(s, i, st))
    }

    fn f41(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f40(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f40(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f39(s, i + 1, st)
    }

    fn f39(s: &str, i: usize, st: &mut S) -> bool {
        f35(s, i, st) || f38(s, i, st)
    }

    fn f38(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f37(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f37(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f36(s, i + 1, st)
    }

    fn f36(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f29(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f30(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[2], st.start[2]);
        st.count[2] = 0;
        let found = f31(s, i, st);
        (st.count[2], st.start[2]) = saved;
        found
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[2] < 1 && {
            let saved = st.start[2];
            st.start[2] = i;
            let found = f34(s, i, st);
            st.start[2] = saved;
            found
        } || f29(s, i, st))
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => f33(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f32(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[2] {
            return false;
        }
        let count = st.count[2];
        st.count[2] = count + 1;
        let found = f31(s, i, st);
        st.count[2] = count;
        found
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && f28(s, i + 1, st)
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if f27(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[1] {
            return false;
        }
        let count = st.count[1];
        st.count[1] = count + 1;
        let found = f26(s, i, st);
        st.count[1] = count;
        found
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f2(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f24(s, i, st);
            st.start[0] = saved;
            found
        } || done(s, i, st))
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        f14(s, i, st) || f23(s, i, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f22(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[5];
        st.open[5] = i;
        let found = f18(s, i, st) || f19(s, i, st) || f20(s, i, st) || f21(s, i, st);
        st.open[5] = saved;
        found
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("×") && f17(s, i + 2, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\times") && f17(s, i + 6, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("x") && f17(s, i + 1, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("*") && f17(s, i + 1, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[5];
        st.caps[5] = Some((st.open[5], i));
        if f16(s, i, st) {
            return true;
        }
        st.caps[5] = before;
        false
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("10^") && f11(s, i + 3, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[4];
        st.open[4] = i;
        let found = f13(s, i, st);
        st.open[4] = saved;
        found
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'e' | 'E') => f12(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[4];
        st.caps[4] = Some((st.open[4], i));
        if f11(s, i, st) {
            return true;
        }
        st.caps[4] = before;
        false
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[6];
        st.open[6] = i;
        let found = f6(s, i, st) || f10(s, i, st);
        st.open[6] = saved;
        found
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && f9(s, i + 1, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f7(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && f4(s, i + 1, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f5(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[6];
        st.caps[6] = Some((st.open[6], i));
        if f3(s, i, st) {
            return true;
        }
        st.caps[6] = before;
        false
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f2(s, i, st);
        st.count[0] = count;
        found
    }
}

// /^\([a-z]{1,3}(?=[\),])/
mod r63 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 3 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ')' | ',') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^($|[\s,;\)\]\}])/
mod r64 {
    use super::*;

    type S = St<2, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f2(s, i, st) || f3(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if (matches!(c, ',' | ';' | ')' | ']' | '}') || is_js_space(c)) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}

// /^(?:\((?:\\ca\s?)?\$[amothc]\$\))/
mod r65 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f10(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f9(s, i, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f4(s, i + 1, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f5(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f8(s, i, st);
            st.start[0] = saved;
            found
        } || f3(s, i, st))
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\ca") && f7(s, i + 3, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f5(s, i, st);
        st.count[0] = count;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f2(s, i + 1, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a' | 'm' | 'o' | 't' | 'h' | 'c') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$)") && done(s, i + 2, st)
    }
}

// /^(?=\{)/
mod r66 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f2(s, i, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f1(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("{") && yes(s, i + 1, st)
    }
}

// /^(?:(?:(?:\([+\-]?[0-9]+\/[0-9]+\)|[+\-]?(?:[0-9]+|\$[a-z]\$|[a-z])\/[0-9]+|[+\-]?[0-9]+[.,][0-9]+|[+\-]?\.[0-9]+|[+\-]?[0-9]+)(?:[a-z](?=\s*[A-Z]))?)|[+\-]?[a-z](?=\s*[A-Z])|\+(?!\s))/
mod r67 {
    use super::*;

    type S = St<1, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f42(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn yes(_: &str, _: usize, _: &mut S) -> bool {
        true
    }

    fn f42(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f41(s, i, st)
    }

    fn f41(s: &str, i: usize, st: &mut S) -> bool {
        f32(s, i, st) || f37(s, i, st) || f40(s, i, st)
    }

    fn f40(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && f39(s, i + 1, st)
    }

    fn f39(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f38(s, i, st);
        if found == true {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f38(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_js_space(c) => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f37(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f36(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f36(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f35(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f35(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f34(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        done(s, i, st)
    }

    fn f34(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f33(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f33(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f32(s: &str, i: usize, st: &mut S) -> bool {
        f13(s, i, st) || f22(s, i, st) || f26(s, i, st) || f29(s, i, st) || f31(s, i, st)
    }

    fn f31(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f30(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f30(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f29(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f28(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f28(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(".") && f27(s, i + 1, st)
    }

    fn f27(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f26(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f25(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f25(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f24(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '.' | ',') => f23(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f21(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        f16(s, i, st) || f19(s, i, st) || f20(s, i, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f15(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f18(s, i + 1, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f17(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f15(s, i + 1, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f14(s, i + 1, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f12(s, i + 1, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f10(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f9(s, i + 1, st)
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f8(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f2(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f7(s, i, st);
            st.start[0] = saved;
            found
        } || done(s, i, st))
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.caps;
        let found = f5(s, i, st);
        if found == false {
            st.caps = saved;
            return false;
        }
        f3(s, i, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if is_js_space(c) => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f4(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'A'..='Z') => yes(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f2(s, i, st);
        st.count[0] = count;
        found
    }
}

// /^\$(?:\(?[+\-]?(?:[0-9]*[a-z]?[+\-])?[0-9]*[a-z](?:[+\-][0-9]*[a-z]?)?\)?|\+|-)\$$/
mod r68 {
    use super::*;

    type S = St<1, 2>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f24(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f24(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f23(s, i, st)
    }

    fn f23(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f22(s, i + 1, st)
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        f19(s, i, st) || f20(s, i, st) || f21(s, i, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("-") && f2(s, i + 1, st)
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("+") && f2(s, i + 1, st)
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == '(' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f18(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '+' | '-') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f12(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[1], st.start[1]);
        st.count[1] = 0;
        let found = f13(s, i, st);
        (st.count[1], st.start[1]) = saved;
        found
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[1] < 1 && {
            let saved = st.start[1];
            st.start[1] = i;
            let found = f17(s, i, st);
            st.start[1] = saved;
            found
        } || f11(s, i, st))
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f16(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '+' | '-') => f14(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[1] {
            return false;
        }
        let count = st.count[1];
        st.count[1] = count + 1;
        let found = f13(s, i, st);
        st.count[1] = count;
        found
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f10(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f4(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f5(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f9(s, i, st);
            st.start[0] = saved;
            found
        } || f3(s, i, st))
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '+' | '-') => f8(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f7(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f6(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f5(s, i, st);
        st.count[0] = count;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == ')' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^\([a-z]+\)$/
mod r69 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f5(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f4(s, i, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("(") && f3(s, i + 1, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f2(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with(")") && f1(s, i + 1, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^(?:[a-z]|(?:[0-9\ \+\-\,\.\(\)]+[a-z])+[0-9\ \+\-\,\.\(\)]*|(?:[a-z][0-9\ \+\-\,\.\(\)]+)+[a-z]?)$/
mod r70 {
    use super::*;

    type S = St<1, 2>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f16(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f15(s, i, st)
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        f2(s, i, st) || f4(s, i, st) || f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[1], st.start[1]);
        st.count[1] = 0;
        let found = f11(s, i, st);
        (st.count[1], st.start[1]) = saved;
        found
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| {
            let saved = st.start[1];
            st.start[1] = i;
            let found = f14(s, i, st);
            st.start[1] = saved;
            found
        } || (st.count[1] >= 1 && f9(s, i, st)))
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f13(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | ' ' | '+' | '-' | ',' | '.' | '(' | ')') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f12(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[1] {
            return false;
        }
        let count = st.count[1];
        st.count[1] = count + 1;
        let found = f11(s, i, st);
        st.count[1] = count;
        found
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if matches!(c, 'a'..='z') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f5(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f8(s, i, st);
            st.start[0] = saved;
            found
        } || (st.count[0] >= 1 && f3(s, i, st)))
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | ' ' | '+' | '-' | ',' | '.' | '(' | ')') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f7(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f5(s, i, st);
        st.count[0] = count;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9' | ' ' | '+' | '-' | ',' | '.' | '(' | ')') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[+\-]/
mod r71 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f2(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f1(s, i, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '+' | '-') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /^([0-9]+|\$[a-z]\$|[a-z])\/([0-9]+)(\$[a-z]\$|[a-z])?$/
mod r72 {
    use super::*;

    type S = St<4, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f22(s, i, st) {
            out[..4].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f22(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f21(s, i, st)
    }

    fn f21(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f16(s, i, st) || f19(s, i, st) || f20(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f20(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f15(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f19(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f18(s, i + 1, st)
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f17(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f15(s, i + 1, st)
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f15(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f14(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("/") && f13(s, i + 1, st)
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f12(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        if n < 1 {
            return false;
        }
        loop {
            if f11(s, j, st) {
                return true;
            }
            if n == 1 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f2(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f3(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f10(s, i, st);
            st.start[0] = saved;
            found
        } || f1(s, i, st))
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f8(s, i, st) || f9(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f5(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f7(s, i + 1, st)
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'a'..='z') => f6(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("$") && f5(s, i + 1, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if f4(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f3(s, i, st);
        st.count[0] = count;
        found
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /^[1-9][0-9]*$/
mod r73 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f4(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        i == 0 && f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '1'..='9') => f2(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        loop {
            match s[j..].chars().next() {
                Some(c) if matches!(c, '0'..='9') => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f1(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        i == s.len() && done(s, i, st)
    }
}

// /[,.]/
mod r74 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, ',' | '.') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /\u00B0C|\^oC|\^{o}C/
mod r75 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) || f2(s, i, st) || f3(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^{o}C") && done(s, i + 5, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^oC") && done(s, i + 3, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("°C") && done(s, i + 3, st)
    }
}

// /\u00B0F|\^oF|\^{o}F/
mod r76 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) || f2(s, i, st) || f3(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^{o}F") && done(s, i + 5, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("^oF") && done(s, i + 3, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("°F") && done(s, i + 3, st)
    }
}

// /[\^_]/
mod r77 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, '^' | '_') => done(s, i + c.len_utf8(), st),
            _ => false,
        }
    }
}

// /\\underset{\\lower2mu{(.*?)}}{\\overset{(.*?)}{\\long(.*?)}}/
mod r78 {
    use super::*;

    type S = St<4, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f13(s, i, st) {
            out[..4].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\underset{\\lower2mu{") && f12(s, i + 20, st)
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f11(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f10(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f9(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}}{\\overset{") && f8(s, i + 12, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f7(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f6(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}{\\long") && f4(s, i + 7, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[3];
        st.open[3] = i;
        let found = f3(s, i, st);
        st.open[3] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f2(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[3];
        st.caps[3] = Some((st.open[3], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[3] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}}") && done(s, i + 2, st)
    }
}

// /\\overset{(.*?)}{\\long(.*?)}/
mod r79 {
    use super::*;

    type S = St<3, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f9(s, i, st) {
            out[..3].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\overset{") && f8(s, i + 9, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f7(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f6(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if f5(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}{\\long") && f4(s, i + 7, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[2];
        st.open[2] = i;
        let found = f3(s, i, st);
        st.open[2] = saved;
        found
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        loop {
            if f2(s, j, st) {
                return true;
            }
            match s[j..].chars().next() {
                Some(c) if is_dot(c) => {
                    j += c.len_utf8();
                }
                _ => return false,
            }
        }
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[2];
        st.caps[2] = Some((st.open[2], i));
        if f1(s, i, st) {
            return true;
        }
        st.caps[2] = before;
        false
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("}") && done(s, i + 1, st)
    }
}

// /\\rlap\{\\lower\.1em\{-\}\}\\raise\.1em\{\\tripledash\}/
mod r80 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\rlap{\\lower.1em{-}}\\raise.1em{\\tripledash}") && done(s, i + 43, st)
    }
}

// /\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise\.2em\{\\tripledash\}\}-/
mod r81 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f1(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{\\tripledash}}-") && done(s, i + 51, st)
    }
}

// /\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise.2em\{-\}\}\\tripledash/
mod r82 {
    use super::*;

    type S = St<1, 0>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f3(s, i, st) {
            out[..1].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\rlap{\\lower.2em{-}}\\rlap{\\raise") && f2(s, i + 32, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if is_dot(c) => f1(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("2em{-}}\\tripledash") && done(s, i + 18, st)
    }
}

// /\\(x?(?:long)?(?:left|right|[Ll]eftright|[Rr]ightleft)(?:arrow|harpoons))/
mod r83 {
    use super::*;

    type S = St<2, 1>;

    pub(super) fn at(s: &str, i: usize, out: &mut [Span]) -> bool {
        let mut st = S::new();
        st.open[0] = i;
        let st = &mut st;
        if f18(s, i, st) {
            out[..2].copy_from_slice(&st.caps);
            true
        } else {
            false
        }
    }

    fn done(s: &str, i: usize, st: &mut S) -> bool {
        st.caps[0] = Some((st.open[0], i));
        let _ = s;
        true
    }

    fn f18(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("\\") && f17(s, i + 1, st)
    }

    fn f17(s: &str, i: usize, st: &mut S) -> bool {
        let saved = st.open[1];
        st.open[1] = i;
        let found = f16(s, i, st);
        st.open[1] = saved;
        found
    }

    fn f16(s: &str, i: usize, st: &mut S) -> bool {
        let mut j = i;
        let mut n = 0usize;
        while n < 1 {
            match s[j..].chars().next() {
                Some(c) if c == 'x' => {
                    j += c.len_utf8();
                    n += 1;
                }
                _ => break,
            }
        }
        loop {
            if f12(s, j, st) {
                return true;
            }
            if n == 0 {
                return false;
            }
            j -= s[..j].chars().next_back().map_or(0, char::len_utf8);
            n -= 1;
        }
    }

    fn f12(s: &str, i: usize, st: &mut S) -> bool {
        let saved = (st.count[0], st.start[0]);
        st.count[0] = 0;
        let found = f13(s, i, st);
        (st.count[0], st.start[0]) = saved;
        found
    }

    fn f13(s: &str, i: usize, st: &mut S) -> bool {
        crate::stack::grown(|| st.count[0] < 1 && {
            let saved = st.start[0];
            st.start[0] = i;
            let found = f15(s, i, st);
            st.start[0] = saved;
            found
        } || f11(s, i, st))
    }

    fn f15(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("long") && f14(s, i + 4, st)
    }

    fn f14(s: &str, i: usize, st: &mut S) -> bool {
        if i == st.start[0] {
            return false;
        }
        let count = st.count[0];
        st.count[0] = count + 1;
        let found = f13(s, i, st);
        st.count[0] = count;
        found
    }

    fn f11(s: &str, i: usize, st: &mut S) -> bool {
        f5(s, i, st) || f6(s, i, st) || f8(s, i, st) || f10(s, i, st)
    }

    fn f10(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'R' | 'r') => f9(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f9(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("ightleft") && f4(s, i + 8, st)
    }

    fn f8(s: &str, i: usize, st: &mut S) -> bool {
        match s[i..].chars().next() {
            Some(c) if matches!(c, 'L' | 'l') => f7(s, i + c.len_utf8(), st),
            _ => false,
        }
    }

    fn f7(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("eftright") && f4(s, i + 8, st)
    }

    fn f6(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("right") && f4(s, i + 5, st)
    }

    fn f5(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("left") && f4(s, i + 4, st)
    }

    fn f4(s: &str, i: usize, st: &mut S) -> bool {
        f2(s, i, st) || f3(s, i, st)
    }

    fn f3(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("harpoons") && f1(s, i + 8, st)
    }

    fn f2(s: &str, i: usize, st: &mut S) -> bool {
        s[i..].starts_with("arrow") && f1(s, i + 5, st)
    }

    fn f1(s: &str, i: usize, st: &mut S) -> bool {
        let before = st.caps[1];
        st.caps[1] = Some((st.open[1], i));
        if done(s, i, st) {
            return true;
        }
        st.caps[1] = before;
        false
    }
}


/// `REGEXP_PATTERNS`'s pattern named `name`.
pub(super) fn pattern(name: &str) -> Option<&'static RegExp> {
    match name {
        "empty" => Some(&ALL[0].1),
        "else" => Some(&ALL[1].1),
        "else2" => Some(&ALL[1].1),
        "space" => Some(&ALL[2].1),
        "space A" => Some(&ALL[3].1),
        "space$" => Some(&ALL[4].1),
        "a-z" => Some(&ALL[5].1),
        "x" => Some(&ALL[6].1),
        "x$" => Some(&ALL[7].1),
        "i$" => Some(&ALL[8].1),
        "letters" => Some(&ALL[9].1),
        "\\greek" => Some(&ALL[10].1),
        "one lowercase latin letter $" => Some(&ALL[11].1),
        "$one lowercase latin letter$ $" => Some(&ALL[12].1),
        "one lowercase greek letter $" => Some(&ALL[13].1),
        "digits" => Some(&ALL[14].1),
        "-9.,9" => Some(&ALL[15].1),
        "-9.,9 no missing 0" => Some(&ALL[16].1),
        "(-)(9)^(-9)" => Some(&ALL[17].1),
        "_{(state of aggregation)}$" => Some(&ALL[18].1),
        "{[(" => Some(&ALL[19].1),
        ")]}" => Some(&ALL[20].1),
        ", " => Some(&ALL[21].1),
        "," => Some(&ALL[22].1),
        "." => Some(&ALL[23].1),
        ". __* " => Some(&ALL[24].1),
        "..." => Some(&ALL[25].1),
        "^a" => Some(&ALL[26].1),
        "^\\x" => Some(&ALL[27].1),
        "^(-1)" => Some(&ALL[28].1),
        "'" => Some(&ALL[29].1),
        "_9" => Some(&ALL[30].1),
        "_\\x" => Some(&ALL[31].1),
        "^_" => Some(&ALL[32].1),
        "{}^" => Some(&ALL[33].1),
        "{}" => Some(&ALL[34].1),
        "=<>" => Some(&ALL[35].1),
        "#" => Some(&ALL[36].1),
        "+" => Some(&ALL[37].1),
        "-$" => Some(&ALL[38].1),
        "-9" => Some(&ALL[39].1),
        "- orbital overlap" => Some(&ALL[40].1),
        "-" => Some(&ALL[41].1),
        "pm-operator" => Some(&ALL[42].1),
        "operator" => Some(&ALL[43].1),
        "arrowUpDown" => Some(&ALL[44].1),
        "->" => Some(&ALL[45].1),
        "CMT" => Some(&ALL[46].1),
        "1st-level escape" => Some(&ALL[47].1),
        "\\," => Some(&ALL[48].1),
        "\\ca" => Some(&ALL[49].1),
        "\\x" => Some(&ALL[50].1),
        "orbital" => Some(&ALL[51].1),
        "others" => Some(&ALL[52].1),
        "oxidation$" => Some(&ALL[53].1),
        "d-oxidation$" => Some(&ALL[54].1),
        "1/2$" => Some(&ALL[55].1),
        "(KV letters)," => Some(&ALL[56].1),
        "uprightEntities" => Some(&ALL[57].1),
        "/" => Some(&ALL[58].1),
        "//" => Some(&ALL[59].1),
        "*" => Some(&ALL[60].1),
        _ => None,
    }
}
