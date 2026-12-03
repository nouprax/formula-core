//! Pure, stateless lookup and character-mapping helpers for `bbm`, `dsfont`,
//! `bboldx` (math and `text-bboldx`), and TeX/LaTeX/`fontsizev3` size switches.

#![allow(dead_code)]

use crate::ir::{EmUnit, em_from_f32};
use crate::semantic::{FontChoice, SemAtomClass};
use crate::symbols::{classify_char, styled as style_char};
use crate::variants::Variant;

/// Returns `true` if `name` is a math command from `bbm`, `dsfont`, or `bboldx`
/// (`mathversion`, `mathbbm`, `mathbbmss`, `mathbbmtt`, `mathds`, `mathbfbb`,
/// `imathbb`, `jmathbb`, `imathbfbb`, `jmathbfbb`, `bbLparen`..`bbRangle`,
/// `bfbbLparen`..`bfbbRangle`, `bbGamma`..`bbdotlessj`, `bfbbGamma`..`bfbbdotlessj`).
pub(crate) fn is_font_pkg_math_cmd(name: &str) -> bool {
    let cs = name.strip_prefix('\\').unwrap_or(name);
    matches!(
        cs,
        "mathversion" | "mathbbm" | "mathbbmss" | "mathbbmtt" | "mathds" | "mathbfbb"
    ) || lookup_bboldx_math_symbol(cs, false, false).is_some()
}

/// Returns `true` if `name` is a text-mode command from `text-bboldx`
/// (`textbb`, `textbfbb`, `itextbb`, `jtextbb`, `itextbfbb`, `jtextbfbb`, `txtbb*`, `txtbfbb*`).
pub(crate) fn is_font_pkg_text_cmd(name: &str) -> bool {
    let cs = name.strip_prefix('\\').unwrap_or(name);
    matches!(cs, "textbb" | "textbfbb") || lookup_bboldx_text_symbol(cs, false, false).is_some()
}

#[inline]
fn map_double_struck_math_char(ch: char) -> (char, FontChoice, bool) {
    let (mapped_ch, _, kind) = classify_char(ch);
    let styled = style_char(mapped_ch, kind, Some(Variant::DoubleStruck), false);
    (styled, FontChoice::DoubleStruck, false)
}

/// Maps a single char for `\mathbbm` (`cmd == "mathbbm"`), `\mathbbmss`, or `\mathbbmtt`
/// given `bbm`'s `bold` option (`\mathversion{bold}`).
///
/// Unicode provides one double-struck math alphabet (`Variant::DoubleStruck`), so
/// `-bbm-normal`, `-bbm-bold`, `-bbm-sans-serif`, `-bbm-sans-serif-bold`, and
/// `-bbm-monospace` all map letters and digits to Unicode double-struck codepoints.
pub(crate) fn map_bbm_char(cmd: &str, ch: char, bold_version: bool) -> (char, FontChoice, bool) {
    let _ = (cmd, bold_version);
    map_double_struck_math_char(ch)
}

/// Maps a single char for `\mathds` (`dsfont`), given `sans: bool`.
pub(crate) fn map_dsfont_char(ch: char, sans: bool) -> (char, FontChoice, bool) {
    let _ = sans;
    map_double_struck_math_char(ch)
}

/// Maps a single char for `bboldx`'s `\mathbb` (`force_bold == false`) or `\mathbfbb` (`force_bold == true`),
/// given `bboldx` options `(bfbb, light)`.
pub(crate) fn map_bboldx_mathbb_char(
    ch: char,
    force_bold: bool,
    bfbb: bool,
    light: bool,
) -> (char, FontChoice, bool) {
    let _ = (force_bold, bfbb, light);
    map_double_struck_math_char(ch)
}

/// Maps the core `bboldx` Greek / dotless / delimiter suffix (after stripping `bb` / `bfbb` / `txtbb` / `txtbfbb`)
/// to `(unicode_str, atom_class, is_delimiter)`.
fn lookup_bboldx_core(suffix: &str) -> Option<(&'static str, SemAtomClass, bool)> {
    Some(match suffix {
        // Uppercase Greek (ℾ, ℿ, ⅀ where Unicode has double-struck forms; standard elsewhere)
        "Gamma" => ("\u{213E}", SemAtomClass::Ord, false),
        "Delta" => ("\u{2206}", SemAtomClass::Ord, false),
        "Theta" => ("\u{0398}", SemAtomClass::Ord, false),
        "Lambda" => ("\u{039B}", SemAtomClass::Ord, false),
        "Xi" => ("\u{039E}", SemAtomClass::Ord, false),
        "Pi" => ("\u{213F}", SemAtomClass::Ord, false),
        "Sigma" => ("\u{2140}", SemAtomClass::Ord, false),
        "Upsilon" => ("\u{03A5}", SemAtomClass::Ord, false),
        "Phi" => ("\u{03A6}", SemAtomClass::Ord, false),
        "Psi" => ("\u{03A8}", SemAtomClass::Ord, false),
        "Omega" => ("\u{2126}", SemAtomClass::Ord, false),

        // Lowercase Greek & dotless letters (ℽ, ℼ where Unicode has double-struck forms;
        // `bfbblambda` fixed to U+03BB `λ` per bboldx.sty)
        "alpha" => ("\u{03B1}", SemAtomClass::Ord, false),
        "beta" => ("\u{03B2}", SemAtomClass::Ord, false),
        "gamma" => ("\u{213D}", SemAtomClass::Ord, false),
        "delta" => ("\u{03B4}", SemAtomClass::Ord, false),
        "epsilon" => ("\u{03B5}", SemAtomClass::Ord, false),
        "zeta" => ("\u{03B6}", SemAtomClass::Ord, false),
        "eta" => ("\u{03B7}", SemAtomClass::Ord, false),
        "theta" => ("\u{03B8}", SemAtomClass::Ord, false),
        "iota" => ("\u{03B9}", SemAtomClass::Ord, false),
        "kappa" => ("\u{03BA}", SemAtomClass::Ord, false),
        "lambda" => ("\u{03BB}", SemAtomClass::Ord, false),
        "mu" => ("\u{00B5}", SemAtomClass::Ord, false),
        "nu" => ("\u{03BD}", SemAtomClass::Ord, false),
        "xi" => ("\u{03BE}", SemAtomClass::Ord, false),
        "pi" => ("\u{213C}", SemAtomClass::Ord, false),
        "rho" => ("\u{03C1}", SemAtomClass::Ord, false),
        "sigma" => ("\u{03C3}", SemAtomClass::Ord, false),
        "tau" => ("\u{03C4}", SemAtomClass::Ord, false),
        "upsilon" => ("\u{03C5}", SemAtomClass::Ord, false),
        "phi" => ("\u{03C6}", SemAtomClass::Ord, false),
        "chi" => ("\u{03C7}", SemAtomClass::Ord, false),
        "psi" => ("\u{03C8}", SemAtomClass::Ord, false),
        "omega" => ("\u{03C9}", SemAtomClass::Ord, false),
        "dotlessi" => ("\u{0131}", SemAtomClass::Ord, false),
        "dotlessj" => ("\u{0237}", SemAtomClass::Ord, false),

        // Double-struck delimiters (⦅ ⦆, ⟦ ⟧, ⟪ ⟫)
        "Lparen" => ("\u{2985}", SemAtomClass::Open, true),
        "Rparen" => ("\u{2986}", SemAtomClass::Close, true),
        "Lbrack" => ("\u{27E6}", SemAtomClass::Open, true),
        "Rbrack" => ("\u{27E7}", SemAtomClass::Close, true),
        "Langle" => ("\u{27EA}", SemAtomClass::Open, true),
        "Rangle" => ("\u{27EB}", SemAtomClass::Close, true),

        _ => return None,
    })
}

/// Maps a 0-arg `bboldx` math symbol or delimiter command (`\imathbb`, `\bbGamma`, `\bfbblambda`, `\bbLparen`, etc.)
/// given `(bfbb, light)`. Returns `Some((text_or_chars, class, is_delimiter))`.
pub(crate) fn lookup_bboldx_math_symbol(
    name: &str,
    bfbb: bool,
    light: bool,
) -> Option<(&'static str, SemAtomClass, bool)> {
    let _ = (bfbb, light);
    let cs = name.strip_prefix('\\').unwrap_or(name);
    match cs {
        "imathbb" | "imathbfbb" => return Some(("\u{0131}", SemAtomClass::Ord, false)),
        "jmathbb" | "jmathbfbb" => return Some(("\u{0237}", SemAtomClass::Ord, false)),
        _ => {}
    }
    let suffix = cs.strip_prefix("bfbb").or_else(|| cs.strip_prefix("bb"))?;
    lookup_bboldx_core(suffix)
}

/// Maps a `bboldx` delimiter name (without `\`, e.g. `"bbLparen"`, `"bfbbRangle"`) to its delimiter `char` for `\left`/`\big`.
pub(crate) fn lookup_bboldx_delim(name: &str) -> Option<char> {
    let cs = name.strip_prefix('\\').unwrap_or(name);
    let (s, _, is_delim) = lookup_bboldx_math_symbol(cs, false, false)?;
    if is_delim { s.chars().next() } else { None }
}

/// Maps a single char for `text-bboldx`'s `\textbb` / `\textbfbb`.
pub(crate) fn map_bboldx_textbb_char(ch: char, force_bold: bool, bfbb: bool, light: bool) -> char {
    let _ = (force_bold, bfbb, light);
    crate::variants::styled(ch, Variant::DoubleStruck)
}

/// Maps a 0-arg `text-bboldx` command (`\txtbbGamma`, `\itextbb`, etc.) to its output string.
pub(crate) fn lookup_bboldx_text_symbol(
    name: &str,
    bfbb: bool,
    light: bool,
) -> Option<&'static str> {
    let _ = (bfbb, light);
    let cs = name.strip_prefix('\\').unwrap_or(name);
    match cs {
        "itextbb" | "itextbfbb" => return Some("\u{0131}"),
        "jtextbb" | "jtextbfbb" => return Some("\u{0237}"),
        _ => {}
    }
    let suffix = cs
        .strip_prefix("txtbfbb")
        .or_else(|| cs.strip_prefix("txtbb"))?;
    lookup_bboldx_core(suffix).map(|(s, _, _)| s)
}

/// Returns the `EmUnit` scale factor for TeX/LaTeX size switch declarations (`\Tiny`, `\tiny`, `\scriptsize`,
/// `\SMALL`, `\Small`, `\footnotesize`, `\small`, `\normalsize`, `\large`, `\Large`, `\LARGE`, `\huge`, `\Huge`, `\HUGE`).
///
/// LaTeX commands keep `size10.clo` factors (`0.5`, `0.7`, `0.8`, `0.9`, `1.0`, `1.2`, `1.44`, `1.728`, `2.074`, `2.488`);
/// MathJax-only commands keep MathJax factors (`\SMALL` `0.7`, `\Small` `0.8`, `\HUGE` `2.49`, and `\Tiny` `0.6` when
/// `fontsizev3_active` is `true`, otherwise `0.5`).
pub(crate) fn lookup_size_scale(name: &str, fontsizev3_active: bool) -> Option<EmUnit> {
    let cs = name.strip_prefix('\\').unwrap_or(name);
    let factor = match cs {
        "Tiny" => {
            if fontsizev3_active {
                0.6
            } else {
                0.5
            }
        }
        "tiny" => 0.5,
        "scriptsize" | "SMALL" => 0.7,
        "Small" | "footnotesize" => 0.8,
        "small" => 0.9,
        "normalsize" => 1.0,
        "large" => 1.2,
        "Large" => 1.44,
        "LARGE" => 1.728,
        "huge" => 2.074,
        "Huge" => 2.488,
        "HUGE" => 2.49,
        _ => return None,
    };
    Some(em_from_f32(factor))
}
