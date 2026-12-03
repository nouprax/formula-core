//! MathJax's `UnitUtil.ts` and TeX dimension parsing, producing deterministic
//! [`SemDim`] and `(f32, DimUnit)` values.
//!
//! MathJax turns `mu` into `em` when it reads a dimension, so that a dimension
//! in `mu` is the same in every style. In TeX a `mu` is an eighteenth of the
//! quad of the current style's math font (the TeXbook, chapter 18), so `mu` is
//! kept here as [`DimUnit::MathMu`].

#![allow(dead_code)]

use crate::ir::em_from_f32;
use crate::regexp::{is_js_space, re};
use crate::semantic::{DimUnit, SemDim};

/// `emPerInch`: an inch in em of a 10pt font, as TeX has it (`72.27pt`;
/// MathJax's is `7.2 em`, `72pt`).
pub(crate) const EM_PER_INCH: f32 = 7.227;
/// TeX's big points (`bp`, and `px`, pdfTeX's `\pdfpxdimen`) to an inch.
pub(crate) const PX_PER_INCH: f32 = 72.0;

/// `UNIT_CASES`: the 13 TeX units and each one in `em` at a nominal 10pt font.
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

/// TeX's largest dimension, `\maxdimen` (`16383.99999pt`, `2^30 - 1 sp`), in
/// `em`.
pub(crate) const MAX_DIMEN_EM: f32 = 1_638.4;

/// The largest factor TeX takes for a dimension, below `16384`.
pub(crate) const MAX_FACTOR: f32 = 16_383.999_99;

/// `em` clamped within TeX's bound on dimensions: `[-MAX_DIMEN_EM, MAX_DIMEN_EM]`.
#[inline]
pub(crate) fn bounded(em: f32) -> f32 {
    em.clamp(-MAX_DIMEN_EM, MAX_DIMEN_EM)
}

/// A unit's size in `em` (`UNIT_CASES.get`: `pt`'s for an unknown unit).
pub(crate) fn unit_em(unit: &str) -> f32 {
    UNIT_CASES
        .iter()
        .find(|(u, _)| *u == unit)
        .or_else(|| UNIT_CASES.iter().find(|(u, _)| *u == "pt"))
        .map_or(0.1, |(_, em)| *em)
}

/// Maps a unit string (`"em"`, `"mu"`, `"pt"`, ...) to its [`DimUnit`] scaling domain.
#[inline]
pub(crate) fn unit_domain(unit: &str) -> DimUnit {
    match unit {
        "em" | "ex" => DimUnit::FontEm,
        "mu" => DimUnit::MathMu,
        _ => DimUnit::FixedEm,
    }
}

/// `matchDimen(dim, rest)`: a number and a unit, either the whole string
/// (`rest == false`: `dimenEnd`) or its prefix (`rest == true`: `dimenRest`,
/// consuming up to one trailing space after the unit). The returned number
/// string has `.` for any decimal comma; the third tuple element is the
/// consumed byte length.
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
    // number of `-` making the number negative.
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

/// `dimen2em`: a dimension in `em` (`1` of the unit if there is no number).
pub(crate) fn dimen2em(dim: &str) -> f32 {
    match match_dimen(dim, false) {
        Some((value, unit, _)) => bounded(value.parse::<f32>().unwrap_or(1.0) * unit_em(&unit)),
        None => unit_em(""),
    }
}

/// `trimSpaces`: trims JS spaces, keeping one space after a final backslash
/// (a TeX control space `\ `).
pub(crate) fn trim_spaces(text: &str) -> String {
    let mut t = text.trim_matches(is_js_space).to_string();
    if re!(r"\\$").test(&t) && re!(" $").test(text) {
        t.push(' ');
    }
    t
}

/// Parses a dimension string into `(em_at_base_size, DimUnit)`.
pub(crate) fn parse_length_f32(s: &str) -> Option<(f32, DimUnit)> {
    let (value, unit, _) = match_dimen(s, false)?;
    let em = bounded(value.parse::<f32>().ok()? * unit_em(&unit));
    Some((em, unit_domain(&unit)))
}

/// Parses a dimension string directly into a fixed-point [`SemDim`].
pub(crate) fn parse_sem_dim(s: &str) -> Option<SemDim> {
    let (em, unit) = parse_length_f32(s)?;
    Some(SemDim {
        value: em_from_f32(em),
        unit,
    })
}

/// Alias for [`parse_sem_dim`].
#[inline]
pub(crate) fn length(s: &str) -> Option<SemDim> {
    parse_sem_dim(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::ONE_EM;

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
        assert_eq!(
            parse_sem_dim("1em"),
            Some(SemDim {
                value: ONE_EM,
                unit: DimUnit::FontEm,
            })
        );
        assert_eq!(parse_length_f32("18mu"), Some((1.0, DimUnit::MathMu)));
        assert_eq!(parse_length_f32("10pt"), Some((1.0, DimUnit::FixedEm)));
    }
}
