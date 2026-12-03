//! Character and control-sequence tables.

pub(crate) use crate::symbol_table::Kind;
use crate::symbol_table::{LARGE_OPERATORS, NOT_REMAP, OPERATOR_NAMES, SYMBOLS};
use crate::variants::Variant;

/// TeX math atom class used by [`crate::symbol_table`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomClass {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
}

/// Operator script placement policy used by [`crate::symbol_table`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limits {
    Display,
    Always,
    Never,
}

/// Unit domain of a [`Length`] returned by [`space_command`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LengthUnit {
    #[default]
    Font,
    Math,
    Absolute,
}

/// Explicit spacing dimension returned by [`space_command`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Length {
    pub em: f32,
    pub unit: LengthUnit,
}

impl Length {
    pub const fn font(em: f32) -> Self {
        Self {
            em,
            unit: LengthUnit::Font,
        }
    }

    pub const fn math(em: f32) -> Self {
        Self {
            em,
            unit: LengthUnit::Math,
        }
    }

    pub const fn absolute(em: f32) -> Self {
        Self {
            em,
            unit: LengthUnit::Absolute,
        }
    }
}

impl std::ops::Neg for Length {
    type Output = Length;
    fn neg(self) -> Length {
        Length {
            em: -self.em,
            unit: self.unit,
        }
    }
}

use AtomClass::*;

/// The ASCII letter of a math italic one (used by the test font).
pub(crate) fn upright(c: char) -> char {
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
pub(crate) fn classify_char(c: char) -> (char, AtomClass, Kind) {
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
        '\u{03B1}'..='\u{03C9}' | 'ϵ' | 'ϑ' | 'ϕ' | 'ϱ' | 'ϖ' | 'ϰ' | '∂' => {
            (c, Ord, Kind::GreekLower)
        }
        _ => (c, Ord, Kind::Fixed),
    }
}

/// How a character of `kind` is set: TeX's defaults (italic letters and
/// lowercase Greek, upright digits and capital Greek), or the math font
/// (`\mathbf`, ...) where TeX applies it, made bold by `\boldsymbol`.
pub(crate) fn styled(c: char, kind: Kind, font: Option<Variant>, bold: bool) -> char {
    use Variant::*;
    let v = match kind {
        // A math alphabet leaves fixed-family symbols alone, but
        // \boldsymbol makes bold those Unicode has bold forms of: ∇
        // (upright, as TeX's). ∂ is an italic letter, as TeX's (cmmi's).
        Kind::Fixed if bold => return crate::variants::styled(c, Bold),
        Kind::Fixed => return c,
        Kind::Letter => font.unwrap_or(Italic),
        Kind::Digit | Kind::Variable => font.unwrap_or(Normal),
        // TeX's lowercase Greek is a fixed-family letter: only \boldsymbol
        // changes it.
        Kind::GreekLower => Italic,
    };
    crate::variants::styled(c, if bold { v.bold() } else { v })
}

/// Explicit spacing commands. amsmath's `\,` and friends are math glue
/// (`\mskip\thinmuskip`, in mu, smaller in scripts); plain TeX's `\quad`,
/// `\qquad` and `\enspace` are `\hskip1em`, `\hskip2em`, `\kern.5em`, and
/// `\ ` and `~` the text font's interword space, in the text font's em,
/// which the math style does not change.
pub(crate) fn space_command(name: &str) -> Option<Length> {
    let mu = |n: f32| Some(Length::math(n / 18.0));
    let em = |n: f32| Some(Length::font(n));
    match name {
        "," | "thinspace" => mu(3.0),
        ":" | ">" | "medspace" => mu(4.0),
        ";" | "thickspace" => mu(5.0),
        "!" | "negthinspace" => mu(-3.0),
        "negmedspace" => mu(-4.0),
        "negthickspace" => mu(-5.0),
        " " | "space" | "nobreakspace" => em(0.25),
        "quad" => em(1.0),
        "qquad" => em(2.0),
        "enspace" => em(0.5),
        // Fill glue matters only in table cells; elsewhere it is empty.
        "hfill" | "hfil" | "hfilll" => mu(0.0),
        _ => None,
    }
}

/// Control sequences that map to a single symbol: the character, its atom
/// class, and how the math font changes it.
pub(crate) fn symbol_command(name: &str) -> Option<(char, AtomClass, Kind)> {
    let i = SYMBOLS.binary_search_by(|(n, ..)| (*n).cmp(name)).ok()?;
    let (_, ch, class, kind) = SYMBOLS[i];
    Some((ch, class, kind))
}

/// Large operators, with where their scripts go by default.
pub(crate) fn large_operator(name: &str) -> Option<(char, Limits)> {
    let i = LARGE_OPERATORS
        .binary_search_by(|(n, ..)| (*n).cmp(name))
        .ok()?;
    let (_, ch, limits) = LARGE_OPERATORS[i];
    Some((ch, limits))
}

/// Operator names set in upright letters (`\lim`, `\sin`, ...): the text
/// shown (`\liminf` is "lim inf", with a thin space) and where their scripts
/// go by default.
pub(crate) fn operator_name(name: &str) -> Option<(&'static str, Limits)> {
    let i = OPERATOR_NAMES
        .binary_search_by(|(n, ..)| (*n).cmp(name))
        .ok()?;
    let (_, text, limits) = OPERATOR_NAMES[i];
    Some((text, limits))
}

/// The negated form of a relation, for `\not`.
pub(crate) fn negated(c: char) -> Option<char> {
    let i = NOT_REMAP.binary_search_by(|(k, _)| k.cmp(&c)).ok()?;
    Some(NOT_REMAP[i].1)
}

/// Accent commands: the combining accent character, and whether it stretches
/// to the width of its body (`\widehat`) or keeps its size (`\hat`).
pub(crate) fn accent_command(name: &str) -> Option<(char, bool)> {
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

    #[test]
    fn tables_are_sorted_for_binary_search() {
        assert!(SYMBOLS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(LARGE_OPERATORS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(OPERATOR_NAMES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(NOT_REMAP.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[cfg(feature = "bundled-font")]
    #[test]
    fn every_command_compiles_and_has_a_glyph() {
        let font = &crate::bundled_font();
        let mut missing = Vec::new();
        for (name, ch, ..) in SYMBOLS {
            let snap =
                crate::compile_with_font(&format!("\\{name}"), crate::MathMode::Inline, font);
            assert!(snap.issues().is_empty(), "\\{name}: {:?}", snap.issues());
            let ch = styled(*ch, symbol_command(name).unwrap().2, None, false);
            if font.glyph(ch).is_none() {
                missing.push(*name);
            }
        }
        for (name, ch, _) in LARGE_OPERATORS {
            let snap =
                crate::compile_with_font(&format!("\\{name}"), crate::MathMode::Inline, font);
            assert!(snap.issues().is_empty(), "\\{name}: {:?}", snap.issues());
            assert!(font.glyph(*ch).is_some(), "\\{name}");
        }
        for (name, ..) in OPERATOR_NAMES {
            let snap =
                crate::compile_with_font(&format!("\\{name}"), crate::MathMode::Inline, font);
            assert!(snap.issues().is_empty(), "\\{name}: {:?}", snap.issues());
        }
        for (_, negated) in NOT_REMAP {
            assert!(font.glyph(*negated).is_some(), "{negated}");
        }
        assert!(missing.is_empty(), "no glyph for {missing:?}");
    }

    #[test]
    fn classes_follow_tex() {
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
