//! MathJax's `UnitUtil.ts`: dimensions.
//!
//! MathJax turns `mu` into `em` when it reads a dimension, so that a
//! dimension in `mu` is the same in every style. In TeX a `mu` is an
//! eighteenth of the quad of the current style's math font (the TeXbook,
//! chapter 18), so `mu` is kept here, and the AST's [`Length`] in math
//! units follows the style.

use crate::ast::{Length, LengthUnit};
use crate::tex::regexp::{is_js_space, re};

/// `emPerInch`: an inch in em of a 10pt font, as TeX has it (72.27pt;
/// MathJax's is 7.2 em, 72pt).
const EM_PER_INCH: f32 = 7.227;
/// TeX's big points (`bp`, and `px`, pdfTeX's `\pdfpxdimen`) to an inch.
const PX_PER_INCH: f32 = 72.0;

/// `UNIT_CASES`: the units, and each one in em: TeX's units (MathJax lacks
/// `bp`, `dd`, `cc` and `sp`; its `ex` is .43, TeX's Computer Modern
/// x-height is 4.31pt).
pub(crate) const UNIT_CASES: [(&str, f32); 13] = [
    ("em", 1.0),
    ("ex", 0.431),
    ("pt", 1.0 / 10.0),
    ("pc", 1.2),
    ("px", EM_PER_INCH / PX_PER_INCH),
    ("bp", EM_PER_INCH / PX_PER_INCH),
    ("in", EM_PER_INCH),
    ("cm", EM_PER_INCH / 2.54),
    ("mm", EM_PER_INCH / 25.4),
    ("dd", 0.1 * 1238.0 / 1157.0),
    ("cc", 1.2 * 1238.0 / 1157.0),
    ("sp", 0.1 / 65536.0),
    ("mu", 1.0 / 18.0),
];

/// TeX's largest dimension, `\maxdimen` (16383.99999pt, 2^30 - 1 sp), in
/// em: TeX takes no larger one ("Dimension too large", the TeXbook,
/// chapter 10), and goes on with this (MathJax has no bound).
pub(crate) const MAX_DIMEN_EM: f32 = 1_638.4;

/// The largest factor TeX takes for a dimension, below 16384 (so that the
/// product of one point is a dimension).
pub(crate) const MAX_FACTOR: f32 = 16_383.999_99;

/// `em` within TeX's bound on dimensions: at most [`MAX_DIMEN_EM`] either
/// way.
pub(crate) fn bounded(em: f32) -> f32 {
    em.clamp(-MAX_DIMEN_EM, MAX_DIMEN_EM)
}

/// A unit's size in em (`UNIT_CASES.get`: `pt`'s for a unit not known).
pub(crate) fn unit_em(unit: &str) -> f32 {
    UNIT_CASES
        .iter()
        .find(|(u, _)| *u == unit)
        .or_else(|| UNIT_CASES.iter().find(|(u, _)| *u == "pt"))
        .map_or(0.1, |(_, em)| *em)
}

/// `matchDimen(dim, rest)`: a number and a unit, the whole string
/// (`rest` false: `dimenEnd`) or its start (`rest` true: `dimenRest`, with
/// one space after the unit). The value has `.` for a decimal comma; the
/// third item is how much of the string the dimension takes.
pub(crate) fn match_dimen(dim: &str, rest: bool) -> Option<(String, String, usize)> {
    let b = dim.as_bytes();
    let mut i = 0;
    let spaces = |i: &mut usize| {
        while *i < b.len() && (b[*i] as char).is_ascii_whitespace() {
            *i += 1;
        }
    };
    spaces(&mut i);
    // TeX's `<optional signs>`: any run of `+` and `-` (and spaces), an odd
    // number of `-` making the number negative (MathJax takes one sign).
    let mut negative = false;
    while i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        negative ^= b[i] == b'-';
        i += 1;
        spaces(&mut i);
    }
    let start = i;
    let digits = |i: &mut usize| {
        let s = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i > s
    };
    // `[.,]\d+` or `\d+([.,]\d*)?`.
    if i < b.len() && (b[i] == b'.' || b[i] == b',') {
        i += 1;
        if !digits(&mut i) {
            return None;
        }
    } else {
        if !digits(&mut i) {
            return None;
        }
        if i < b.len() && (b[i] == b'.' || b[i] == b',') {
            i += 1;
            digits(&mut i);
        }
    }
    let value = format!(
        "{}{}",
        if negative { "-" } else { "" },
        re!(",").replace(&dim[start..i], ".")
    );
    spaces(&mut i);
    let unit = UNIT_CASES
        .iter()
        .map(|(u, _)| *u)
        .find(|u| dim[i..].starts_with(u))?;
    i += unit.len();
    if rest {
        if i < b.len() && b[i] == b' ' {
            i += 1;
        }
    } else {
        spaces(&mut i);
        if i != b.len() {
            return None;
        }
    }
    Some((value, unit.to_string(), i))
}

/// `dimen2em`: a dimension in em (1 of the unit if there is no number).
pub(crate) fn dimen2em(dim: &str) -> f32 {
    match match_dimen(dim, false) {
        Some((value, unit, _)) => bounded(value.parse::<f32>().unwrap_or(1.0) * unit_em(&unit)),
        None => unit_em(""),
    }
}

/// `trimSpaces`: trims spaces, keeping one after a final backslash (a
/// control space).
pub(crate) fn trim_spaces(text: &str) -> String {
    // JavaScript's `trim`: white space and line terminators, as `\s`.
    let mut t = text.trim_matches(is_js_space).to_string();
    if re!(r"\\$").test(&t) && re!(" $").test(text) {
        t.push(' ');
    }
    t
}

/// A dimension as an AST length, in em at the base size: `em` and `ex`
/// follow the font size, `mu` the math style, the others neither.
pub(crate) fn length(dim: &str) -> Option<Length> {
    let (value, unit, _) = match_dimen(dim, false)?;
    let em = bounded(value.parse::<f32>().ok()? * unit_em(&unit));
    Some(Length {
        em,
        unit: match unit.as_str() {
            "em" | "ex" => LengthUnit::Font,
            "mu" => LengthUnit::Math,
            _ => LengthUnit::Absolute,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_match_as_mathjax_matches_them() {
        assert_eq!(
            match_dimen(" 1.5 em ", false),
            Some(("1.5".into(), "em".into(), 8))
        );
        assert_eq!(
            match_dimen("-,5pt", false),
            Some(("-.5".into(), "pt".into(), 5))
        );
        assert_eq!(
            match_dimen("3mu x", true),
            Some(("3".into(), "mu".into(), 4))
        );
        assert_eq!(match_dimen("3 x", false), None);
        assert_eq!(match_dimen("em", false), None);
        assert_eq!(trim_spaces(" a\\ "), "a\\ ");
    }
}
