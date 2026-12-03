//! Standalone key-value, `\enclose`, `\cancel`, and `\bbox` option parsers.

#![allow(dead_code)]

use std::fmt;

use crate::color::Color;
use crate::ir::em_from_f32;
use crate::regexp::{is_js_space, re};
use crate::semantic::{SemAtomClass, SemDim, SemanticKind, SemanticNode, StrokeKind};
use crate::unit_util::{EM_PER_INCH, PX_PER_INCH, bounded, parse_length_f32, parse_sem_dim};

/// Default `\enclose` stroke thickness in `em` (`0.067em`).
pub(crate) const DEFAULT_THICKNESS_EM: f32 = 0.067;
/// Default `\enclose` padding in `em` (`0.2em`).
pub(crate) const DEFAULT_PADDING_EM: f32 = 0.2;

/// MathJax-compatible error returned while parsing key-value options, `\enclose`
/// attributes, or `\bbox` options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EncloseError {
    pub(crate) id: &'static str,
    pub(crate) message: String,
}

impl EncloseError {
    #[inline]
    pub(crate) fn new(id: &'static str, message: impl Into<String>) -> Self {
        Self {
            id,
            message: message.into(),
        }
    }
}

impl fmt::Display for EncloseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for EncloseError {}

/// Parses a TeX dimension string into [`SemDim`], or returns MathJax's
/// `MissingDimOrUnits` error.
pub(crate) fn dimen(text: &str) -> Result<SemDim, EncloseError> {
    parse_sem_dim(text.trim()).ok_or_else(|| {
        EncloseError::new(
            "MissingDimOrUnits",
            format!("Missing dimension or its units for {text}"),
        )
    })
}

/// The atom spacing class MathJax's `\centerOver` takes: its base's, or that of
/// the first atom inside a braced row, else [`SemAtomClass::Ord`].
pub(crate) fn centered_class(base: &SemanticNode) -> SemAtomClass {
    fn node_class(node: &SemanticNode) -> Option<SemAtomClass> {
        Some(match &node.kind {
            SemanticKind::Sym { class, .. }
            | SemanticKind::FixedDelim { class, .. }
            | SemanticKind::Stack { class, .. }
            | SemanticKind::Boxed { class, .. }
            | SemanticKind::Strike { class, .. }
            | SemanticKind::ClassOverride { class, .. }
            | SemanticKind::CenterOver { class, .. } => *class,
            SemanticKind::OpAtom { .. } | SemanticKind::SideSet { .. } => SemAtomClass::Op,
            SemanticKind::HorizBrace { limits: true, .. } => SemAtomClass::Op,
            SemanticKind::ExtArrow { .. } => SemAtomClass::Rel,
            SemanticKind::DelimGroup { .. } => SemAtomClass::Inner,
            SemanticKind::Frac {
                open_delim: Some(_),
                ..
            }
            | SemanticKind::Frac {
                close_delim: Some(_),
                ..
            } => SemAtomClass::Inner,
            SemanticKind::Scripts { base, .. } => return node_class(&base.node),
            SemanticKind::Row { items, .. } if !items.is_empty() => {
                return node_class(&items[0].node);
            }
            SemanticKind::Row { .. } | SemanticKind::StyleChange { .. } => return None,
            _ => SemAtomClass::Ord,
        })
    }

    match &base.kind {
        SemanticKind::Row { items, .. } => items.first().and_then(|it| node_class(&it.node)),
        _ => node_class(base),
    }
    .unwrap_or(SemAtomClass::Ord)
}

/// `readKeyval(text, l3keys)` (`ParseUtil.keyvalOptions`): parses `key=value`
/// pairs separated by commas outside braces. A key alone has value `"true"`; a
/// repeated key keeps its position and takes the later value.
pub(crate) fn read_keyval(text: &str, l3keys: bool) -> Result<Vec<(String, String)>, EncloseError> {
    let mut options: Vec<(String, String)> = Vec::new();
    let mut set = |key: String, value: String| match options.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => options.push((key, value)),
    };
    let mut rest = text.to_string();
    let mut drop_brace = true;
    while !rest.is_empty() {
        let (key, end, after) = read_value(&rest, &['=', ','], l3keys, drop_brace)?;
        rest = after;
        drop_brace = false;
        if end == Some('=') {
            let (value, _, after) = read_value(&rest, &[','], l3keys, false)?;
            rest = after;
            set(key, value);
        } else if !key.is_empty() {
            set(key, "true".to_string());
        }
    }
    Ok(options)
}

/// Convenience wrapper for `read_keyval(text, false)`.
#[inline]
pub(crate) fn keyval(text: &str) -> Result<Vec<(String, String)>, EncloseError> {
    read_keyval(text, false)
}

/// `readValue(text, end, l3keys, dropBrace)`: reads up to one of `end` outside
/// braces (or the end of `text`), removing enclosing braces; returns
/// `(value, delimiter_char, remainder)`.
fn read_value(
    text: &str,
    end: &[char],
    l3keys: bool,
    drop_brace: bool,
) -> Result<(String, Option<char>, String), EncloseError> {
    let mut braces = 0usize;
    let mut start = 0usize;
    let mut count_braces = true;
    let count = |start: usize| if l3keys { start.min(1) } else { start };
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
                start = start.min(braces);
                count_braces = false;
            }
            ' ' => {}
            '{' => {
                if count_braces {
                    start += 1;
                } else {
                    start = start.min(braces);
                }
                braces += 1;
            }
            '}' => {
                if braces == 0 {
                    return Err(EncloseError::new(
                        "ExtraCloseMissingOpen",
                        "Extra close brace or missing open brace",
                    ));
                }
                braces -= 1;
                count_braces = false;
            }
            c => {
                if braces == 0 && end.contains(&c) {
                    let value = remove_braces(&text[..i], count(start));
                    return Ok((value, Some(c), text[i + c.len_utf8()..].to_string()));
                }
                if start > braces {
                    start = braces;
                }
                count_braces = false;
            }
        }
    }
    if braces > 0 {
        return Err(EncloseError::new(
            "ExtraOpenMissingClose",
            "Extra open brace or missing close brace",
        ));
    }
    Ok(if drop_brace && start > 0 {
        (String::new(), None, remove_braces(text, 1))
    } else {
        (remove_braces(text, count(start)), None, String::new())
    })
}

/// `removeBraces(text, count)`: strips `count` pairs of outer braces, or for
/// `0` trims leading/trailing spaces while preserving a trailing control space.
fn remove_braces(text: &str, count: usize) -> String {
    if count == 0 {
        let text = &text[re!(r"^\s+").end(text).unwrap_or(0)..];
        let Some(m) = re!(r"([^\\\s]|^)((?:\\\\)*(?:\\\s)?)?\s+$").find(text) else {
            return text.to_string();
        };
        let (start, end) = m[0].expect("a match's span");
        let kept = m[2].or(m[1]).map_or(start, |(_, e)| e);
        let mut out = String::with_capacity(kept + (text.len() - end));
        out.push_str(&text[..kept]);
        out.push_str(&text[end..]);
        return out;
    }
    let mut s = text;
    for _ in 0..count {
        let t = s.trim_matches(is_js_space);
        let first = t.chars().next().map_or(0, char::len_utf8);
        let last = t.chars().next_back().map_or(0, char::len_utf8);
        s = if t.len() >= first + last && first > 0 && t.chars().nth(1).is_some() {
            &t[first..t.len() - last]
        } else {
            ""
        };
    }
    s.to_string()
}

/// A MathML length as MathJax reads one (`length2em`): a number with a unit, a
/// unit alone (`1` of it), a percentage of `size`, or a unitless multiplier
/// times `size` (`size` in `em`). Returns `None` when MathJax falls back to
/// `size`. Absolute units stay fixed; `em`, `ex`, `mu`, `%`, and unitless
/// multipliers scale with the math style.
pub(crate) fn mathml_length(text: &str, size: f32) -> Option<SemDim> {
    let text = text.trim();
    let end = text
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+'))))
        .map_or(text.len(), |(i, _)| i);
    let (number, rest) = text.split_at(end);
    let m: f32 = if number.is_empty() {
        1.0
    } else {
        number.parse().ok()?
    };
    let unit = ["pt", "em", "ex", "mu", "px", "pc", "in", "mm", "cm", "%"]
        .into_iter()
        .find(|u| rest.starts_with(u));
    if number.is_empty() && unit.is_none() {
        return None;
    }
    Some(match unit {
        Some("%") => SemDim::math_mu(em_from_f32(bounded(m / 100.0 * size))),
        Some(u @ ("em" | "ex" | "mu")) => {
            let (em, _) = parse_length_f32(&format!("{m}{u}"))?;
            SemDim::math_mu(em_from_f32(em))
        }
        Some(u) => {
            let (em, _) = parse_length_f32(&format!("{m}{u}"))?;
            SemDim::fixed_em(em_from_f32(em))
        }
        None => SemDim::math_mu(em_from_f32(bounded(m * size))),
    })
}

/// A notation of `\enclose` (MathML's `menclose`), named as MathML names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Notation {
    Top,
    Right,
    Bottom,
    Left,
    /// Top and right.
    Actuarial,
    /// Bottom and right.
    Madruwb,
    UpDiagonalStrike,
    DownDiagonalStrike,
    HorizontalStrike,
    VerticalStrike,
    Box,
    RoundedBox,
    Circle,
    PhasorAngle,
    LongDiv,
    /// The body under a radical sign.
    Radical,
    UpArrow,
    DownArrow,
    LeftArrow,
    RightArrow,
    UpDownArrow,
    LeftRightArrow,
    /// Northeast, as MathML 2 had it.
    UpDiagonalArrow,
    NorthEastArrow,
    SouthEastArrow,
    NorthWestArrow,
    SouthWestArrow,
    NorthEastSouthWestArrow,
    NorthWestSouthEastArrow,
}

impl Notation {
    /// Looks up a MathML `menclose` notation by name.
    pub(crate) fn from_name(name: &str) -> Option<Notation> {
        use Notation::*;
        Some(match name {
            "top" => Top,
            "right" => Right,
            "bottom" => Bottom,
            "left" => Left,
            "actuarial" => Actuarial,
            "madruwb" => Madruwb,
            "updiagonalstrike" => UpDiagonalStrike,
            "downdiagonalstrike" => DownDiagonalStrike,
            "horizontalstrike" => HorizontalStrike,
            "verticalstrike" => VerticalStrike,
            "box" => Box,
            "roundedbox" => RoundedBox,
            "circle" => Circle,
            "phasorangle" => PhasorAngle,
            "longdiv" => LongDiv,
            "radical" => Radical,
            "uparrow" => UpArrow,
            "downarrow" => DownArrow,
            "leftarrow" => LeftArrow,
            "rightarrow" => RightArrow,
            "updownarrow" => UpDownArrow,
            "leftrightarrow" => LeftRightArrow,
            "updiagonalarrow" => UpDiagonalArrow,
            "northeastarrow" => NorthEastArrow,
            "southeastarrow" => SouthEastArrow,
            "northwestarrow" => NorthWestArrow,
            "southwestarrow" => SouthWestArrow,
            "northeastsouthwestarrow" => NorthEastSouthWestArrow,
            "northwestsoutheastarrow" => NorthWestSouthEastArrow,
            _ => return None,
        })
    }

    /// The notations this one makes redundant (MathJax's `remove`).
    pub(crate) fn removes(self) -> &'static [Notation] {
        use Notation::*;
        match self {
            Actuarial => &[Top, Right],
            Madruwb => &[Bottom, Right],
            Box => &[Left, Right, Top, Bottom],
            PhasorAngle => &[Bottom],
            UpArrow | DownArrow => &[VerticalStrike],
            LeftArrow | RightArrow => &[HorizontalStrike],
            UpDownArrow => &[VerticalStrike, UpArrow, DownArrow],
            LeftRightArrow => &[HorizontalStrike, LeftArrow, RightArrow],
            UpDiagonalArrow => &[UpDiagonalStrike, NorthEastArrow],
            NorthEastArrow => &[UpDiagonalStrike, UpDiagonalArrow],
            SouthEastArrow => &[DownDiagonalStrike],
            NorthWestArrow => &[DownDiagonalStrike],
            SouthWestArrow => &[UpDiagonalStrike],
            NorthEastSouthWestArrow => &[
                UpDiagonalStrike,
                NorthEastArrow,
                UpDiagonalArrow,
                SouthWestArrow,
            ],
            NorthWestSouthEastArrow => &[DownDiagonalStrike, NorthWestArrow, SouthEastArrow],
            _ => &[],
        }
    }
}

/// Parses the notations of `\enclose` named in `names` (separated by spaces or
/// commas), dropping unknown ones and removing redundant notations in MathJax
/// order (`removeRedundantNotations`).
pub(crate) fn notations(names: &str) -> Vec<Notation> {
    let mut out: Vec<Notation> = Vec::new();
    let names = re!(",", "g").replace(names, " ");
    for name in names.split_whitespace() {
        if let Some(n) = Notation::from_name(name)
            && !out.contains(&n)
        {
            out.push(n);
        }
    }
    let mut k = 0;
    while k < out.len() {
        let removes = out[k].removes();
        let before = out[..k].iter().filter(|n| removes.contains(n)).count();
        out.retain(|n| !removes.contains(n));
        k = k + 1 - before;
    }
    out
}

/// Parsed attributes of MathJax's `\enclose`, `\cancel`, and `\cancelto`
/// (`ENCLOSE_OPTIONS`); unknown keys are ignored as in MathJax.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EncloseOptions {
    /// `mathcolor` (or `color`): foreground stroke/text color.
    pub(crate) color: Option<Color>,
    /// `mathbackground` (or `background`): background surface color.
    pub(crate) background: Option<Color>,
    /// `data-thickness`: line thickness.
    pub(crate) thickness: Option<SemDim>,
    /// `data-padding`: padding between body and notations.
    pub(crate) padding: Option<SemDim>,
    /// `data-arrowhead`: raw arrowhead shape specification.
    pub(crate) arrowhead: Option<String>,
}

impl EncloseOptions {
    /// `data-arrowhead`'s three numbers (`[length, half_width, notch]` in
    /// multiples of thickness), falling back to MathJax's `[4.0, 2.0, 1.0]`.
    pub(crate) fn arrowhead(&self) -> [f32; 3] {
        let mut out = [4.0, 2.0, 1.0];
        if let Some(text) = &self.arrowhead {
            for (slot, part) in out.iter_mut().zip(text.split_whitespace()) {
                // JS `parseFloat`: longest valid finite number prefix.
                if let Some(v) = (1..=part.len())
                    .rev()
                    .filter(|&n| part.is_char_boundary(n))
                    .find_map(|n| part[..n].parse::<f32>().ok().filter(|v| v.is_finite()))
                {
                    *slot = v;
                }
            }
        }
        out
    }

    /// Parses optional `[...]` key-value attributes for `\enclose` / `\cancel`.
    pub(crate) fn read(text: &str) -> Result<EncloseOptions, EncloseError> {
        let mut out = EncloseOptions::default();
        let (mut color, mut mathcolor, mut background, mut mathbackground) =
            (None, None, None, None);
        for (key, value) in keyval(text)? {
            match key.as_str() {
                "color" => color = Some(crate::color::css(&value)),
                "mathcolor" => mathcolor = Some(crate::color::css(&value)),
                "background" => background = Some(crate::color::css(&value)),
                "mathbackground" => mathbackground = Some(crate::color::css(&value)),
                "data-thickness" => out.thickness = mathml_length(&value, DEFAULT_THICKNESS_EM),
                "data-padding" => out.padding = mathml_length(&value, DEFAULT_PADDING_EM),
                "data-arrowhead" => out.arrowhead = Some(value),
                _ => {}
            }
        }
        // MathJax precedence: `mathcolor || color`, `mathbackground || background`.
        out.color = mathcolor.or(color).flatten();
        out.background = mathbackground.or(background).flatten();
        Ok(out)
    }
}

/// `\bbox`'s padding matcher: `/^(\.\d+|\d+(\.\d*)?)(pt|em|ex|mu|px|in|cm|mm)$/`.
pub(crate) fn bbox_padding(part: &str) -> bool {
    re!(r"^(\.\d+|\d+(\.\d*)?)(pt|em|ex|mu|px|in|cm|mm)$").test(part)
}

/// Parsed CSS border from `\bbox` or `\style`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CssBorder {
    pub(crate) width: SemDim,
    pub(crate) style: StrokeKind,
    pub(crate) color: Option<Color>,
}

/// Parses CSS border declarations (`border`, `border-width`, `border-style`,
/// `border-color`). As in CSS, a border without an active style draws nothing,
/// defaults to `3px` (`medium`) width when styled, and defaults to inherited
/// text color. When `strict` is `true` (`\bbox`), unreadable colors/widths
/// return MathJax's `BBox` / `MissingDimOrUnits` errors; when `false` (`\style`),
/// they are ignored as in CSS.
pub(crate) fn css_border(style: &str, strict: bool) -> Result<CssBorder, EncloseError> {
    let mut width = None;
    let mut line = None;
    let mut color = None;
    for declaration in style.split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        let property = property.trim().to_ascii_lowercase();
        let all = |kinds: &[&str]| property == "border" || kinds.contains(&property.as_str());
        for word in value.split_whitespace() {
            let lower = word.to_ascii_lowercase();
            if all(&["border-style"])
                && matches!(
                    lower.as_str(),
                    "solid" | "dashed" | "dotted" | "double" | "none" | "hidden"
                )
            {
                line = Some(lower);
            } else if all(&["border-width"]) && (bbox_padding(word) || lower.ends_with("px")) {
                match dimen(word) {
                    Ok(d) => width = Some(d),
                    Err(e) if strict => return Err(e),
                    Err(_) => {}
                }
            } else if all(&["border-width"])
                && matches!(lower.as_str(), "thin" | "medium" | "thick")
            {
                let px = match lower.as_str() {
                    "thin" => 1.0,
                    "medium" => 3.0,
                    _ => 5.0,
                };
                width = Some(SemDim::fixed_em(em_from_f32(
                    px * EM_PER_INCH / PX_PER_INCH,
                )));
            } else if all(&["border-color"]) {
                match crate::color::css(word) {
                    Some(c) => color = Some(c),
                    None if strict => {
                        return Err(EncloseError::new(
                            "BBox",
                            format!("undefined color '{word}'"),
                        ));
                    }
                    None => {}
                }
            }
        }
    }
    let stroke = match line.as_deref() {
        Some("dashed" | "dotted") => StrokeKind::Dashed,
        Some("solid" | "double") => StrokeKind::Solid,
        _ => return Ok(CssBorder::default()),
    };
    Ok(CssBorder {
        width: width
            .unwrap_or_else(|| SemDim::fixed_em(em_from_f32(3.0 * EM_PER_INCH / PX_PER_INCH))),
        style: stroke,
        color,
    })
}

/// Parsed options of MathJax's `\bbox[options]{math}`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BboxOptions {
    pub(crate) padding: SemDim,
    pub(crate) background: Option<Color>,
    pub(crate) border: CssBorder,
}

impl BboxOptions {
    /// Parses `\bbox[options]` with exact MathJax validation and error messages.
    pub(crate) fn read(options: &str) -> Result<BboxOptions, EncloseError> {
        let twice = |what: &str| {
            EncloseError::new(
                "MultipleBBoxProperty",
                format!("{what} specified twice in \\bbox"),
            )
        };
        let (mut padding, mut background, mut border) = (None, None, None);
        for part in re!(",").split(options) {
            let part = part.trim_matches(is_js_space);
            if part.is_empty() {
                continue;
            }
            if bbox_padding(part) {
                if padding.is_some() {
                    return Err(twice("Padding"));
                }
                padding = Some(dimen(part)?);
            } else if re!("^([a-z0-9]+|#[0-9a-f]{6}|#[0-9a-f]{3})$", "i").test(part) {
                if background.is_some() {
                    return Err(twice("Background"));
                }
                background = Some(crate::color::css(part).ok_or_else(|| {
                    EncloseError::new("BBox", format!("undefined color '{part}'"))
                })?);
            } else if re!("^[-a-z]+:", "i").test(part) {
                if border.is_some() {
                    return Err(twice("Style"));
                }
                border = Some(css_border(part, true)?);
            } else {
                return Err(EncloseError::new(
                    "BBox",
                    format!(
                        "\"{part}\" doesn't look like a color, a padding dimension, or a style"
                    ),
                ));
            }
        }
        Ok(BboxOptions {
            padding: padding.unwrap_or(SemDim::ZERO),
            background,
            border: border.unwrap_or_default(),
        })
    }
}

/// Alias for [`BboxOptions::read`].
#[inline]
pub(crate) fn parse_bbox(options: &str) -> Result<BboxOptions, EncloseError> {
    BboxOptions::read(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyvals_are_read_as_mathjax_reads_them() {
        let read = |t: &str| -> Result<Vec<(String, String)>, String> {
            read_keyval(t, false).map_err(|e| e.id.to_string())
        };
        let ok = |pairs: &[(&str, &str)]| -> Result<Vec<(String, String)>, String> {
            Ok(pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect())
        };
        assert_eq!(read("a=1,b=2"), ok(&[("a", "1"), ("b", "2")]));
        assert_eq!(read(" a = {x} , b"), ok(&[("a", "x"), ("b", "true")]));
        assert_eq!(read("{a=1,b=2}"), ok(&[("a", "1"), ("b", "2")]));
        assert_eq!(read("a={{x}}"), ok(&[("a", "x")]));
        assert_eq!(read("a= {x}y "), ok(&[("a", "{x}y")]));
        assert_eq!(read("a=x\\ "), ok(&[("a", "x\\ ")]));
        assert_eq!(read("a=x\\  "), ok(&[("a", "x\\ ")]));
        assert_eq!(read("k={a,b},c=d"), ok(&[("k", "a,b"), ("c", "d")]));
        assert_eq!(read("a=1,a=2,b"), ok(&[("a", "2"), ("b", "true")]));
        assert_eq!(read("a={x"), Err("ExtraOpenMissingClose".into()));
        assert_eq!(read("a=}"), Err("ExtraCloseMissingOpen".into()));
        assert_eq!(read("=v"), ok(&[("", "v")]));
        assert_eq!(read(",,a"), ok(&[("a", "true")]));
        assert_eq!(read("a = { x } "), ok(&[("a", " x ")]));
        assert_eq!(read("a={\\b}"), ok(&[("a", "\\b")]));
        assert_eq!(read("a={L}{R}"), ok(&[("a", "{L}{R}")]));
        assert_eq!(read("a={{L}{R}}"), ok(&[("a", "{L}{R}")]));
        assert_eq!(read("a= {L} {R} "), ok(&[("a", "{L} {R}")]));
        assert_eq!(read("a={L}\\b{R}"), ok(&[("a", "{L}\\b{R}")]));
        assert_eq!(read("{a}{b}"), ok(&[("{a}{b}", "true")]));
    }

    #[test]
    fn redundant_notations_and_bbox_errors_match_mathjax() {
        assert_eq!(
            notations("top, right, box, updiagonalstrike, northeastarrow"),
            vec![Notation::Box, Notation::NorthEastArrow]
        );
        assert_eq!(
            BboxOptions::read("yellow,green").map_err(|e| e.message),
            Err("Background specified twice in \\bbox".into())
        );
        assert_eq!(
            BboxOptions::read("5px,6px").map_err(|e| e.message),
            Err("Padding specified twice in \\bbox".into())
        );
        assert_eq!(
            BboxOptions::read("border:2px solid red,border:2px solid green").map_err(|e| e.message),
            Err("Style specified twice in \\bbox".into())
        );
        assert_eq!(
            BboxOptions::read("22-11=color").map_err(|e| e.message),
            Err(
                "\"22-11=color\" doesn't look like a color, a padding dimension, or a style".into()
            )
        );
        // Border without style is ignored as in CSS.
        assert_eq!(
            BboxOptions::read("border:2px red").unwrap().border.style,
            StrokeKind::None
        );
    }
}
