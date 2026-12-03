//! Self-contained `mhchem` package support: `mhchemParser` 4.2.1 state
//! machines (`\ce`, `\cf`, `\pu`), `MhchemReplacements` post-processing,
//! standalone `\bond` / `\ca` expansions, and PUA arrow/bond tables.

#![allow(dead_code)]

pub(crate) mod machines;
pub(crate) mod parser;
#[cfg(test)]
mod tests;
pub(crate) mod texify;

use crate::regexp::{RegExp, compiled_with};

/// Semantic macro classification for `mhchem` control words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MhchemMacroKind {
    /// Chemical formula or physical unit state machine (`"ce"` or `"pu"`).
    Machine(&'static str),
    /// Extensible `mhchem` arrow (`\mhchemxrightarrow[under]{over}`, etc.) with
    /// PUA arrow glyph and MathJax left/right label padding in `mu`.
    XArrow {
        ch: char,
        lspace_mu: u16,
        rspace_mu: u16,
    },
    /// `\ca` (`{\sim}`).
    Ca,
    /// `\bond{kind}`.
    Bond,
    /// `\mhchemtextchoice{X}` (`\mathchoice{\textstyle X}{X}{X}{X}` evaluated once).
    TextChoice,
}

/// Macro commands provided by `mhchem` (`mappings.rs` + `\cf`, `\ca`, `\bond`, `\mhchemtextchoice`).
pub(crate) const MHCHEM_MACROS: &[(&str, MhchemMacroKind)] = &[
    ("ce", MhchemMacroKind::Machine("ce")),
    ("cf", MhchemMacroKind::Machine("ce")),
    ("pu", MhchemMacroKind::Machine("pu")),
    ("ca", MhchemMacroKind::Ca),
    ("bond", MhchemMacroKind::Bond),
    ("mhchemtextchoice", MhchemMacroKind::TextChoice),
    (
        "mhchemxrightarrow",
        MhchemMacroKind::XArrow {
            ch: '\u{E429}',
            lspace_mu: 5,
            rspace_mu: 9,
        },
    ),
    (
        "mhchemxleftarrow",
        MhchemMacroKind::XArrow {
            ch: '\u{E428}',
            lspace_mu: 9,
            rspace_mu: 5,
        },
    ),
    (
        "mhchemxleftrightarrow",
        MhchemMacroKind::XArrow {
            ch: '\u{E42A}',
            lspace_mu: 9,
            rspace_mu: 9,
        },
    ),
    (
        "mhchemxleftrightarrows",
        MhchemMacroKind::XArrow {
            ch: '\u{E42B}',
            lspace_mu: 9,
            rspace_mu: 9,
        },
    ),
    (
        "mhchemxrightleftharpoons",
        MhchemMacroKind::XArrow {
            ch: '\u{E408}',
            lspace_mu: 5,
            rspace_mu: 9,
        },
    ),
    (
        "mhchemxRightleftharpoons",
        MhchemMacroKind::XArrow {
            ch: '\u{E409}',
            lspace_mu: 5,
            rspace_mu: 9,
        },
    ),
    (
        "mhchemxLeftrightharpoons",
        MhchemMacroKind::XArrow {
            ch: '\u{E40A}',
            lspace_mu: 9,
            rspace_mu: 11,
        },
    ),
];

/// Relation symbol commands of MathJax's `mhchem-chars` map: `(name, ch, stretchy)`.
pub(crate) const MHCHEM_CHARS: &[(&str, char, bool)] = &[
    ("tripledash", '\u{E410}', false),
    ("mhchemBondTD", '\u{E411}', false),
    ("mhchemBondTDD", '\u{E412}', false),
    ("mhchemBondDTD", '\u{E413}', false),
    ("mhchemlongleftarrow", '\u{E428}', true),
    ("mhchemlongrightarrow", '\u{E429}', true),
    ("mhchemlongleftrightarrow", '\u{E42A}', true),
    ("mhchemlongrightleftharpoons", '\u{E408}', true),
    ("mhchemlongRightleftharpoons", '\u{E409}', true),
    ("mhchemlongLeftrightharpoons", '\u{E40A}', true),
    ("mhchemlongleftrightarrows", '\u{E42B}', true),
    ("mhchemrightarrow", '\u{E42D}', true),
    ("mhchemleftarrow", '\u{E42C}', true),
    ("mhchemleftrightarrow", '\u{E42E}', true),
];

/// Looks up a symbol command in [`MHCHEM_CHARS`], returning `(codepoint, stretchy)`.
#[inline]
pub(crate) fn lookup_mhchem_char(name: &str) -> Option<(char, bool)> {
    MHCHEM_CHARS
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|&(_, ch, stretchy)| (ch, stretchy))
}

/// Looks up a macro command in [`MHCHEM_MACROS`].
#[inline]
pub(crate) fn lookup_mhchem_macro(name: &str) -> Option<MhchemMacroKind> {
    MHCHEM_MACROS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, kind)| kind)
}

/// Looks up an extensible `mhchemx*` arrow command, returning `(ch, lspace_mu, rspace_mu)`.
#[inline]
pub(crate) fn lookup_mhchem_xarrow(name: &str) -> Option<(char, u16, u16)> {
    match lookup_mhchem_macro(name)? {
        MhchemMacroKind::XArrow {
            ch,
            lspace_mu,
            rspace_mu,
        } => Some((ch, lspace_mu, rspace_mu)),
        _ => None,
    }
}

/// Exact membership test matching MathJax's `mhchem` + `mhchem-chars` maps.
pub(crate) fn is_mhchem_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "ce" | "pu"
            | "mhchemxrightarrow"
            | "mhchemxleftarrow"
            | "mhchemxleftrightarrow"
            | "mhchemxleftrightarrows"
            | "mhchemxrightleftharpoons"
            | "mhchemxRightleftharpoons"
            | "mhchemxLeftrightharpoons"
            | "tripledash"
            | "mhchemBondTD"
            | "mhchemBondTDD"
            | "mhchemBondDTD"
            | "mhchemlongleftarrow"
            | "mhchemlongrightarrow"
            | "mhchemlongleftrightarrow"
            | "mhchemlongrightleftharpoons"
            | "mhchemlongRightleftharpoons"
            | "mhchemlongLeftrightharpoons"
            | "mhchemlongleftrightarrows"
            | "mhchemrightarrow"
            | "mhchemleftarrow"
            | "mhchemleftrightarrow"
    )
}

/// A replacement of `MhchemReplacements`: a string with `$n` for the
/// groups, or MathJax's function for the arrows.
enum Replacement {
    With(&'static str),
    Arrow,
}

/// `MhchemReplacements`: the patterns (MathJax's JavaScript sources, all
/// global) whose matches in mhchemParser's TeX are replaced, in order.
const REPLACEMENTS: &[(Replacement, &RegExp)] = &[
    (
        Replacement::With("\\mhchemx$3[$1]{$2}"),
        compiled_with(
            r"\\underset{\\lower2mu{(.*?)}}{\\overset{(.*?)}{\\long(.*?)}}",
            "g",
        ),
    ),
    (
        Replacement::With("\\mhchemx$2{$1}"),
        compiled_with(r"\\overset{(.*?)}{\\long(.*?)}", "g"),
    ),
    (
        Replacement::With("\\mhchemBondTD"),
        compiled_with(
            r"\\rlap\{\\lower\.1em\{-\}\}\\raise\.1em\{\\tripledash\}",
            "g",
        ),
    ),
    (
        Replacement::With("\\mhchemBondTDD"),
        compiled_with(
            r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise\.2em\{\\tripledash\}\}-",
            "g",
        ),
    ),
    (
        Replacement::With("\\mhchemBondDTD"),
        compiled_with(
            r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise.2em\{-\}\}\\tripledash",
            "g",
        ),
    ),
    (
        Replacement::Arrow,
        compiled_with(
            r"\\(x?(?:long)?(?:left|right|[Ll]eftright|[Rr]ightleft)(?:arrow|harpoons))",
            "g",
        ),
    ),
];

/// `tex` with `MhchemReplacements` made: MathJax's mhchem arrows and
/// bonds for the TeX that mhchemParser writes for them.
pub(crate) fn replace(tex: &str) -> String {
    let mut tex = tex.to_string();
    for (replacement, pattern) in REPLACEMENTS {
        tex = match replacement {
            Replacement::With(with) => pattern.replace(&tex, with),
            Replacement::Arrow => pattern.replace_with(&tex, |m| {
                let mharrow = format!("mhchem{}", m.get(1));
                if is_mhchem_cmd(&mharrow) {
                    format!("\\{mharrow}")
                } else {
                    m.get(0).to_string()
                }
            }),
        };
    }
    tex
}

/// Expands `\bond{kind}` to its TeX representation (with `MhchemReplacements`
/// applied), or returns MathJax's exact `MhchemBugT` error message on unknown bond.
pub(crate) fn bond_tex(kind: &str) -> Result<&'static str, String> {
    let kind = kind.trim();
    Ok(match kind {
        "-" | "1" => "{-}",
        "=" | "2" => "{=}",
        "#" | "3" => "{\\equiv}",
        "~" => "{\\tripledash}",
        "~-" => "{\\mhchemBondTD}",
        "~=" | "~--" => "{\\mhchemBondTDD}",
        "-~-" => "{\\mhchemBondDTD}",
        "..." => "{{\\cdot}{\\cdot}{\\cdot}}",
        "...." => "{{\\cdot}{\\cdot}{\\cdot}{\\cdot}}",
        "->" => "{\\mhchemrightarrow}",
        "<-" => "{\\mhchemleftarrow}",
        "<" => "{<}",
        ">" => "{>}",
        _ => return Err("mhchem bug T. Please report.".into()),
    })
}

/// Translates `\ce{input}` / `\cf{input}` into compact TeX with `MhchemReplacements` applied.
pub(crate) fn ce_to_tex(input: &str, limit: usize, depth: usize) -> Result<String, parser::Error> {
    const CE: &parser::Machine = machines::named("ce");
    texify::to_tex_compact(input, CE, limit, depth).map(|t| replace(&t))
}

/// Translates `\pu{input}` into compact TeX with `MhchemReplacements` applied.
pub(crate) fn pu_to_tex(input: &str, limit: usize, depth: usize) -> Result<String, parser::Error> {
    const PU: &parser::Machine = machines::named("pu");
    texify::to_tex_compact(input, PU, limit, depth).map(|t| replace(&t))
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn bond_tex_and_replacements_match_mathjax() {
        assert_eq!(bond_tex("-"), Ok("{-}"));
        assert_eq!(bond_tex("1"), Ok("{-}"));
        assert_eq!(bond_tex("="), Ok("{=}"));
        assert_eq!(bond_tex("2"), Ok("{=}"));
        assert_eq!(bond_tex("#"), Ok("{\\equiv}"));
        assert_eq!(bond_tex("3"), Ok("{\\equiv}"));
        assert_eq!(bond_tex("~"), Ok("{\\tripledash}"));
        assert_eq!(bond_tex("~-"), Ok("{\\mhchemBondTD}"));
        assert_eq!(bond_tex("~="), Ok("{\\mhchemBondTDD}"));
        assert_eq!(bond_tex("~--"), Ok("{\\mhchemBondTDD}"));
        assert_eq!(bond_tex("-~-"), Ok("{\\mhchemBondDTD}"));
        assert_eq!(bond_tex("..."), Ok("{{\\cdot}{\\cdot}{\\cdot}}"));
        assert_eq!(bond_tex("...."), Ok("{{\\cdot}{\\cdot}{\\cdot}{\\cdot}}"));
        assert_eq!(bond_tex("->"), Ok("{\\mhchemrightarrow}"));
        assert_eq!(bond_tex("<-"), Ok("{\\mhchemleftarrow}"));
        assert_eq!(
            bond_tex("x"),
            Err("mhchem bug T. Please report.".to_string())
        );
        assert_eq!(
            bond_tex("-!"),
            Err("mhchem bug T. Please report.".to_string())
        );
        assert_eq!(
            replace(r"\rightleftharpoons \longrightleftharpoons \xrightarrow{a}"),
            r"\rightleftharpoons \mhchemlongrightleftharpoons \mhchemxrightarrow{a}"
        );
    }
}
