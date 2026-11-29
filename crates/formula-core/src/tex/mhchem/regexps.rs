//! The regular expressions of mhchemParser and of MathJax's mhchem
//! package, compiled to Rust when the program is built: `regexps_data.rs`
//! holds a matcher of each, made from [`super::parser::REGEXP_PATTERNS`] and [`SOURCES`] by
//! `FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core regexps` (a
//! test checks it is current). A pattern is found by its source when the
//! program is compiled ([`compiled`], in a constant), so nothing is
//! compiled or looked up while it runs.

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

#[allow(clippy::all, clippy::pedantic)]
mod data {
    use super::super::regexp::{RegExp, Span, St, is_dot, is_js_space};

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
    use super::super::regexp::{Search, Span};
    use super::super::regexp_tree::Tree;
    use super::*;

    /// Every pattern, each once.
    fn all() -> Vec<&'static str> {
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
        all
    }

    /// What `regexps_data.rs` should hold.
    fn generate() -> String {
        let all = all();
        let mut out = String::from(
            "// mhchem's regular expressions, compiled (`regexps.rs`), made by\n\
             // `FORMULA_CORE_UPDATE_REGEXPS=1 cargo test -p formula-core regexps`;\n\
             // do not edit.\n\n\
             /// Each pattern's source, and the pattern compiled.\n\
             pub(super) const ALL: &[(&str, RegExp)] = &[\n",
        );
        for (n, src) in all.iter().enumerate() {
            let tree = Tree::new(src);
            writeln!(
                out,
                "    ({src:?}, {}),",
                tree.regexp_rust(&format!("r{n}"))
            )
            .expect("a string");
        }
        out.push_str("];\n");
        for (n, src) in all.iter().enumerate() {
            writeln!(out, "\n// /{src}/").expect("a string");
            out.push_str(&Tree::new(src).to_rust(&format!("r{n}")));
        }
        out.push_str(
            "\n\n/// `REGEXP_PATTERNS`'s pattern named `name`.\n\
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

    /// Inputs for a pattern: the formulas of the cases and their ends, and
    /// strings of the pattern's own characters.
    fn inputs(src: &str, cases: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for case in cases {
            for (i, _) in case.char_indices() {
                out.push(case[i..].to_string());
            }
            out.push(String::new());
        }
        let mut chars: Vec<char> = src.chars().filter(|c| *c != '\\').collect();
        chars.extend([
            'a', 'Z', '0', '9', ' ', '\\', '{', '}', '$', '\u{3b1}', '\n',
        ]);
        chars.sort_unstable();
        chars.dedup();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for _ in 0..3000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let len = (seed % 14) as usize;
            let mut s = String::new();
            for k in 0..len {
                let x = seed.rotate_left(5 * k as u32 + 3);
                s.push(chars[(x % chars.len() as u64) as usize]);
            }
            out.push(s);
        }
        out
    }

    #[test]
    fn compiled_patterns_match_as_their_trees() {
        let cases: Vec<String> = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/testdata/mhchem/cases.tsv"
        ))
        .expect("cases.tsv is read")
        .lines()
        .filter_map(|l| l.split('\t').nth(1).map(str::to_string))
        .collect();
        let mut checked = 0usize;
        for (n, src) in all().into_iter().enumerate() {
            let (tree, compiled) = (Tree::new(src), &data::ALL[n].1);
            assert_eq!(data::ALL[n].0, src);
            for input in inputs(src, &cases) {
                for (i, _) in input.char_indices().chain([(input.len(), ' ')]) {
                    let mut a = [None; 8];
                    let mut b = [None; 8];
                    let found = Search::at(&tree, &input, i, &mut a);
                    assert_eq!(
                        (found, a),
                        (compiled.at(&input, i, &mut b), b as [Span; 8]),
                        "/{src}/ at {i} of {input:?}"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 1_000_000, "{checked} matches");
    }
}
