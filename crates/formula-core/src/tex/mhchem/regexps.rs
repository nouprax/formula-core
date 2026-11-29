//! The regular expressions of mhchemParser and of MathJax's mhchem
//! package, compiled when the program is built: `regexps_data.rs` holds
//! them, made from [`super::parser::REGEXP_PATTERNS`] and [`SOURCES`] by
//! `FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core regexps` (a
//! test checks it is current). A pattern is found by its source when the
//! program is compiled ([`compiled`], in a constant), so nothing is
//! compiled while it runs.

use super::regexp::RegExp;

/// The patterns the code uses by their sources (with [`compiled`]),
/// besides those of [`super::parser::REGEXP_PATTERNS`].
#[cfg(test)]
pub(crate) const SOURCES: &[&str] = &[
    r"^\\[a-zA-Z]+\{",
    r"^(\+\-|\+\/\-|\+|\-|\\pm\s?)?([0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))?(\((?:[0-9]+(?:[,.][0-9]+)?|[0-9]*(?:\.[0-9]+))\))?(?:(?:([eE])|\s*(\*|x|\\times|\u00D7)\s*10\^)([+\-]?[0-9]+|\{[+\-]?[0-9]+\}))?",
    r"^\([a-z]{1,3}(?=[\),])",
    r"^($|[\s,;\)\]\}])",
    r"^(?:\((?:\\ca\s?)?\$[amothc]\$\))",
    r"^(?=\{)",
    r"^(?:(?:(?:\([+\-]?[0-9]+\/[0-9]+\)|[+\-]?(?:[0-9]+|\$[a-z]\$|[a-z])\/[0-9]+|[+\-]?[0-9]+[.,][0-9]+|[+\-]?\.[0-9]+|[+\-]?[0-9]+)(?:[a-z](?=\s*[A-Z]))?)|[+\-]?[a-z](?=\s*[A-Z])|\+(?!\s))",
    r"^\$(?:\(?[+\-]?(?:[0-9]*[a-z]?[+\-])?[0-9]*[a-z](?:[+\-][0-9]*[a-z]?)?\)?|\+|-)\$$",
    r"^\([a-z]+\)$",
    r"^(?:[a-z]|(?:[0-9\ \+\-\,\.\(\)]+[a-z])+[0-9\ \+\-\,\.\(\)]*|(?:[a-z][0-9\ \+\-\,\.\(\)]+)+[a-z]?)$",
    r"^[+\-]",
    r"^([0-9]+|\$[a-z]\$|[a-z])\/([0-9]+)(\$[a-z]\$|[a-z])?$",
    r"^[1-9][0-9]*$",
    r"[,.]",
    r"\u00B0C|\^oC|\^{o}C",
    r"\u00B0F|\^oF|\^{o}F",
    r"[\^_]",
    r"\\underset{\\lower2mu{(.*?)}}{\\overset{(.*?)}{\\long(.*?)}}",
    r"\\overset{(.*?)}{\\long(.*?)}",
    r"\\rlap\{\\lower\.1em\{-\}\}\\raise\.1em\{\\tripledash\}",
    r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise\.2em\{\\tripledash\}\}-",
    r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise.2em\{-\}\}\\tripledash",
    r"\\(x?(?:long)?(?:left|right|[Ll]eftright|[Rr]ightleft)(?:arrow|harpoons))",
];

#[allow(clippy::all)]
mod data {
    use super::super::regexp::ClassItem::*;
    use super::super::regexp::Node::*;
    use super::super::regexp::{Alt, Class, RegExp};

    include!("regexps_data.rs");
}

/// Whether `a` and `b` are the same text (`==`, in a constant).
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The pattern `source`, compiled. Used in a constant, it is found when
/// the program is compiled, and a source not in [`SOURCES`] is an error
/// then.
pub(crate) const fn compiled(source: &str) -> &'static RegExp {
    let mut i = 0;
    while i < data::ALL.len() {
        if same(data::ALL[i].0, source) {
            return &data::ALL[i].1;
        }
        i += 1;
    }
    panic!("a pattern not in regexps::SOURCES (add it, and regenerate regexps_data.rs)")
}

/// The pattern of [`super::parser::REGEXP_PATTERNS`] named `name`.
pub(crate) fn pattern(name: &str) -> Option<&'static RegExp> {
    data::pattern(name)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use super::super::parser::REGEXP_PATTERNS;
    use super::*;

    /// What `regexps_data.rs` should hold.
    fn generate() -> String {
        let mut all: Vec<&str> = Vec::new();
        for src in REGEXP_PATTERNS
            .iter()
            .map(|(_, s)| *s)
            .chain(SOURCES.iter().copied())
        {
            if !all.contains(&src) {
                all.push(src);
            }
        }
        let mut out = String::from(
            "// mhchem's regular expressions, compiled (`regexps.rs`), made by\n\
             // `FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core regexps`;\n\
             // do not edit.\n\n\
             /// Each pattern's source, and the pattern compiled.\n\
             pub(super) const ALL: &[(&str, RegExp)] = &[\n",
        );
        for src in &all {
            writeln!(out, "    ({src:?}, {}),", RegExp::new(src).to_rust()).expect("a string");
        }
        out.push_str(
            "];\n\n/// `REGEXP_PATTERNS`'s pattern named `name`.\n\
             pub(super) fn pattern(name: &str) -> Option<&'static RegExp> {\n    match name {\n",
        );
        for (name, src) in REGEXP_PATTERNS {
            let at = all.iter().position(|s| s == src).expect("listed");
            writeln!(out, "        {name:?} => Some(&ALL[{at}].1),").expect("a string");
        }
        out.push_str("        _ => None,\n    }\n}\n");
        out
    }

    #[test]
    fn regexps_are_current() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/tex/mhchem/regexps_data.rs"
        );
        let generated = generate();
        if std::env::var_os("FORMULA_CORE_UPDATE_REGEXPS").is_some() {
            std::fs::write(path, &generated).expect("regexps_data.rs is written");
            return;
        }
        let current = std::fs::read_to_string(path).expect("regexps_data.rs is read");
        assert!(
            current == generated,
            "regexps_data.rs is not current: run \
             FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core regexps"
        );
    }
}
