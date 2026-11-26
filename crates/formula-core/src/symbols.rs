//! Character and control-sequence tables.

use crate::ast::AtomClass::{self, *};
use crate::ast::Limits;
pub(crate) use crate::symbol_table::Kind;
use crate::symbol_table::{DELIMITERS, LARGE_OPERATORS, NOT_REMAP, OPERATOR_NAMES, SYMBOLS};
use crate::variants::Variant;

/// The ASCII letter of a math italic one (used by the test font).
pub fn upright(c: char) -> char {
    let back = |base: u32, first: char| char::from_u32(first as u32 + (c as u32 - base));
    match c as u32 {
        0x210E => 'h',
        0x1D44E..=0x1D467 => back(0x1D44E, 'a').unwrap_or(c),
        0x1D434..=0x1D44D => back(0x1D434, 'A').unwrap_or(c),
        _ => c,
    }
}

/// Classifies a literal input character, mapping ASCII operators to their
/// proper math codepoints (e.g. `-` → U+2212 MINUS SIGN). Letters, digits
/// and Greek are returned as typed, with the kind that says how the math
/// font sets them.
pub fn classify_char(c: char) -> (char, AtomClass, Kind) {
    match c {
        '-' => ('\u{2212}', Bin, Kind::Fixed),
        '*' => ('\u{2217}', Bin, Kind::Fixed),
        '+' => ('+', Bin, Kind::Fixed),
        '=' | '<' | '>' | ':' => (c, Rel, Kind::Fixed),
        '(' | '[' => (c, Open, Kind::Fixed),
        ')' | ']' => (c, Close, Kind::Fixed),
        ',' | ';' => (c, Punct, Kind::Fixed),
        'a'..='z' | 'A'..='Z' => (c, Ord, Kind::Letter),
        '0'..='9' => (c, Ord, Kind::Digit),
        '\u{0391}'..='\u{03A9}' => (c, Ord, Kind::Variable),
        '\u{03B1}'..='\u{03C9}' | 'ϵ' | 'ϑ' | 'ϕ' | 'ϱ' | 'ϖ' | 'ϰ' => {
            (c, Ord, Kind::GreekLower)
        }
        _ => (c, Ord, Kind::Fixed),
    }
}

/// How a character of `kind` is set: TeX's defaults (italic letters and
/// lowercase Greek, upright digits and capital Greek), or the math font
/// (`\mathbf`, ...) where TeX applies it, made bold by `\boldsymbol`.
pub fn styled(c: char, kind: Kind, font: Option<Variant>, bold: bool) -> char {
    use Variant::*;
    let v = match kind {
        // A math alphabet leaves fixed-family symbols alone, but
        // \boldsymbol makes bold those Unicode has bold forms of: ∇
        // (upright, as TeX's) and ∂ (italic, as TeX's).
        Kind::Fixed if bold => {
            let v = if c == '\u{2202}' { BoldItalic } else { Bold };
            return crate::variants::styled(c, v);
        }
        Kind::Fixed => return c,
        Kind::Letter => font.unwrap_or(Italic),
        Kind::Digit | Kind::Variable => font.unwrap_or(Normal),
        // TeX's lowercase Greek is a fixed-family letter: only \boldsymbol
        // changes it.
        Kind::GreekLower => Italic,
    };
    crate::variants::styled(c, if bold { v.bold() } else { v })
}

/// Explicit spacing commands, in em.
pub fn space_command(name: &str) -> Option<f32> {
    Some(match name {
        "," => 3.0 / 18.0,
        ":" | ">" => 4.0 / 18.0,
        ";" => 5.0 / 18.0,
        "!" => -3.0 / 18.0,
        " " => 0.25,
        "quad" => 1.0,
        "qquad" => 2.0,
        _ => return None,
    })
}

/// Looks `name` up in a generated table sorted by command.
fn lookup<T: Copy>(table: &[(&str, T)], name: &str) -> Option<T> {
    table
        .binary_search_by(|(n, _)| (*n).cmp(name))
        .ok()
        .map(|i| table[i].1)
}

/// Control sequences that map to a single symbol: the character, its atom
/// class, and how the math font changes it.
pub fn symbol_command(name: &str) -> Option<(char, AtomClass, Kind)> {
    let i = SYMBOLS.binary_search_by(|(n, ..)| (*n).cmp(name)).ok()?;
    let (_, ch, class, kind) = SYMBOLS[i];
    Some((ch, class, kind))
}

/// Large operators, with where their scripts go by default.
pub fn large_operator(name: &str) -> Option<(char, Limits)> {
    let i = LARGE_OPERATORS
        .binary_search_by(|(n, ..)| (*n).cmp(name))
        .ok()?;
    let (_, ch, limits) = LARGE_OPERATORS[i];
    Some((ch, limits))
}

/// Operator names set in upright letters (`\lim`, `\sin`, ...): the text
/// shown (`\liminf` is "lim inf", with a thin space) and where their scripts
/// go by default.
pub fn operator_name(name: &str) -> Option<(&'static str, Limits)> {
    let i = OPERATOR_NAMES
        .binary_search_by(|(n, ..)| (*n).cmp(name))
        .ok()?;
    let (_, text, limits) = OPERATOR_NAMES[i];
    Some((text, limits))
}

/// The negated form of a relation, for `\\not`.
pub fn negated(c: char) -> Option<char> {
    let i = NOT_REMAP.binary_search_by(|(k, _)| k.cmp(&c)).ok()?;
    Some(NOT_REMAP[i].1)
}

/// Delimiters given as a control sequence after `\left`, `\right` or `\big`.
pub fn delimiter_command(name: &str) -> Option<char> {
    lookup(DELIMITERS, name)
}

/// Delimiters given as a literal character; `None` for the null delimiter `.`.
pub fn delimiter_char(c: char) -> Option<Option<char>> {
    Some(match c {
        '.' => None,
        '<' => Some('⟨'),
        '>' => Some('⟩'),
        '(' | ')' | '[' | ']' | '|' | '/' => Some(c),
        _ => return None,
    })
}

/// Accent commands: the combining accent character, and whether it stretches
/// to the width of its body (`\\widehat`) or keeps its size (`\\hat`).
pub fn accent_command(name: &str) -> Option<(char, bool)> {
    Some(match name {
        "hat" => ('\u{0302}', false),
        "check" => ('\u{030C}', false),
        "tilde" => ('\u{0303}', false),
        "acute" => ('\u{0301}', false),
        "grave" => ('\u{0300}', false),
        "dot" => ('\u{0307}', false),
        "ddot" => ('\u{0308}', false),
        "breve" => ('\u{0306}', false),
        "bar" => ('\u{0304}', false),
        "vec" => ('\u{20D7}', false),
        "mathring" => ('\u{030A}', false),
        "dddot" => ('\u{20DB}', false),
        "ddddot" => ('\u{20DC}', false),
        "widehat" => ('\u{0302}', true),
        "widetilde" => ('\u{0303}', true),
        "widecheck" => ('\u{030C}', true),
        "overrightarrow" => ('\u{20D7}', true),
        "overleftarrow" => ('\u{20D6}', true),
        "overleftrightarrow" => ('\u{20E1}', true),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::MathFont;
    use crate::parser::parse;

    /// Symbols whose MathJax character Latin Modern Math has no glyph for,
    /// nor a stand-in: they render as the font's replacement glyph.
    const NOT_IN_LATIN_MODERN: [&str; 16] = [
        "Finv",
        "Game",
        "bigstar",
        "blacklozenge",
        "circledS",
        "dashleftarrow",
        "dashrightarrow",
        "diagdown",
        "diagup",
        "digamma",
        "doublebarwedge",
        "lmoustache",
        "pitchfork",
        "rmoustache",
        "subseteqq",
        "supseteqq",
    ];

    #[test]
    fn tables_are_sorted_for_binary_search() {
        assert!(SYMBOLS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(LARGE_OPERATORS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(OPERATOR_NAMES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(DELIMITERS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(NOT_REMAP.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn every_command_parses_and_has_a_glyph() {
        let font = crate::bundled_font();
        let mut missing = Vec::new();
        for (name, ch, ..) in SYMBOLS {
            parse(&format!("\\{name}")).unwrap_or_else(|e| panic!("\\{name}: {e}"));
            let ch = styled(*ch, symbol_command(name).unwrap().2, None, false);
            if font.glyph(ch).is_none() {
                missing.push(*name);
            }
        }
        for (name, ch, _) in LARGE_OPERATORS {
            parse(&format!("\\{name}")).unwrap();
            assert!(font.glyph(*ch).is_some(), "\\{name}");
        }
        for (name, ..) in OPERATOR_NAMES {
            parse(&format!("\\{name}")).unwrap();
        }
        for (_, negated) in NOT_REMAP {
            assert!(font.glyph(*negated).is_some(), "{negated}");
        }
        // The precedence relations of amssymb with approx / neqq are missing
        // too; the list above names one of each family.
        missing.retain(|n| {
            !NOT_IN_LATIN_MODERN.contains(n)
                && !n.starts_with("prec")
                && !n.starts_with("succ")
                && !n.ends_with("neqq")
        });
        assert!(missing.is_empty(), "no glyph for {missing:?}");
    }

    #[test]
    fn classes_follow_tex() {
        // A few whose class TeX defines differently from the look of the
        // character.
        let class = |n: &str| symbol_command(n).unwrap().1;
        assert_eq!(class("surd"), Ord, "\\def\\surd{{\\mathchar\"1270}}");
        assert_eq!(class("ldots"), Inner, "\\mathinner");
        assert_eq!(class("vdots"), Ord, "a \\vbox");
        assert_eq!(class("colon"), Punct);
        assert_eq!(class("uparrow"), Rel);
        assert_eq!(class("ulcorner"), Open);
        assert_eq!(class("setminus"), Bin);
        assert_eq!(class("models"), Rel);
    }
}
