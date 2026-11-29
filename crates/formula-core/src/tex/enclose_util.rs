//! The options of MathJax's `\\enclose`, `\\cancel` and `\\bbox`, as the
//! AST takes them.

#![allow(dead_code)]

use crate::ast::Span;
use crate::ast::{AtomClass, ColumnAlign, Enclose, Length, LineStyle, Node, Notation};
use crate::tex::unit_util::bounded;

const THICKNESS: f32 = 0.067;
/// MathJax's menclose defaults, in em: the padding and the lines'
/// thickness.
const PADDING: f32 = 0.2;

use crate::display::Color;

use super::tex_error::TexError;

/// A dimension in em, or an error.
fn dimen(text: &str, _at: usize) -> Result<f32, TexError> {
    super::unit_util::length(text.trim())
        .map(|l| l.em)
        .ok_or_else(|| {
            TexError::new(
                "MissingDimOrUnits",
                "Missing dimension or its units for %1",
                &[text],
            )
        })
}

/// The unit kind of a dimension.
fn length_unit(text: &str) -> crate::ast::LengthUnit {
    super::unit_util::length(text.trim()).map_or_else(Default::default, |l| l.unit)
}

/// The class MathJax's `\centerOver` takes: its base's, that of the first
/// atom in the base's braces, else Ord.
pub(crate) fn centered_class(base: &Node) -> AtomClass {
    match base {
        Node::Row(items, _) => items.first().and_then(Node::class),
        other => other.class(),
    }
    .unwrap_or(AtomClass::Ord)
}

/// MathJax's `readKeyval`: `key=value` pairs separated by commas outside
/// braces, each trimmed and its outer braces removed; a key alone is
/// `true`.
pub(crate) fn keyval(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut parts = Vec::new();
    let (mut depth, mut from) = (0usize, 0);
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[from..]);
    let clean = |t: &str| {
        let mut t = t.trim();
        while t.starts_with('{') && braced(t) {
            t = &t[1..t.len() - 1];
        }
        t.to_string()
    };
    for part in parts {
        let (key, value) = match split_top_level(part, '=') {
            Some((k, v)) => (clean(k), clean(v)),
            None => (clean(part), "true".to_string()),
        };
        if !key.is_empty() {
            out.push((key, value));
        }
    }
    out
}

/// Whether `text`'s first brace closes at its end.
fn braced(text: &str) -> bool {
    let mut depth = 0;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1 == text.len();
                }
            }
            _ => {}
        }
    }
    false
}

/// `text` split at its first `sep` outside braces.
fn split_top_level(text: &str, sep: char) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            c if c == sep && depth == 0 => return Some((&text[..i], &text[i + 1..])),
            _ => {}
        }
    }
    None
}

/// A MathML length as MathJax reads one (`length2em`): a number with a
/// unit, a unit alone (1 of it), a percentage of `size` or a number times
/// `size` (`size` in em). `None` where MathJax falls back to `size`.
/// Absolute units stay absolute; em, ex and mu follow the style.
fn mathml_length(text: &str, size: f32) -> Option<Length> {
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
        Some("%") => Length::math(bounded(m / 100.0 * size)),
        Some(u @ ("em" | "ex" | "mu")) => Length::math(dimen(&format!("{m}{u}"), 0).ok()?),
        Some(u) => Length::absolute(dimen(&format!("{m}{u}"), 0).ok()?),
        None => Length::math(bounded(m * size)),
    })
}

/// The attributes of MathJax's `\enclose`, `\cancel` and `\cancelto`
/// (ENCLOSE_OPTIONS); other keys are dropped, as MathJax drops them.
#[derive(Debug, Default)]
pub(crate) struct EncloseOptions {
    /// `mathcolor` (or the older `color`): everything's color.
    color: Option<Color>,
    /// `mathbackground` (or `background`): the color behind.
    background: Option<Color>,
    /// `data-thickness`: the lines' thickness.
    pub(crate) thickness: Option<Length>,
    /// `data-padding`.
    padding: Option<Length>,
    /// `data-arrowhead`: the arrowheads' shape, as MathJax gives it.
    arrowhead: Option<String>,
}

impl EncloseOptions {
    /// `data-arrowhead`'s three numbers, MathJax's defaults for those
    /// missing or not numbers.
    fn arrowhead(&self) -> [f32; 3] {
        let mut out = [4.0, 2.0, 1.0];
        if let Some(text) = &self.arrowhead {
            for (slot, part) in out.iter_mut().zip(text.split_whitespace()) {
                // parseFloat: the longest number at the start.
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

    pub(crate) fn read(text: &str) -> EncloseOptions {
        let mut out = EncloseOptions::default();
        let (mut color, mut mathcolor, mut background, mut mathbackground) =
            (None, None, None, None);
        for (key, value) in keyval(text) {
            // MathML hands colors to CSS, which ignores what it can't read.
            match key.as_str() {
                "color" => color = Some(crate::color::css(&value)),
                "mathcolor" => mathcolor = Some(crate::color::css(&value)),
                "background" => background = Some(crate::color::css(&value)),
                "mathbackground" => mathbackground = Some(crate::color::css(&value)),
                "data-thickness" => out.thickness = mathml_length(&value, THICKNESS),
                "data-padding" => out.padding = mathml_length(&value, PADDING),
                "data-arrowhead" => out.arrowhead = Some(value),
                _ => {}
            }
        }
        // MathJax: mathcolor || color, mathbackground || background.
        out.color = mathcolor.or(color).flatten();
        out.background = mathbackground.or(background).flatten();
        out
    }

    /// `node` in the options' colors, keeping its class: MathJax colors
    /// the menclose itself.
    /// `body` enclosed in the `notations` with these options.
    #[inline(never)]
    pub(crate) fn enclose(&self, notations: Vec<Notation>, body: Node) -> Node {
        self.wrap(Node::Enclose(
            Box::new(Enclose {
                notations,
                body,
                padding: self.padding,
                thickness: self.thickness,
                arrowhead: self.arrowhead(),
            }),
            Span::NONE,
        ))
    }

    pub(crate) fn wrap(&self, node: Node) -> Node {
        let class = node.class();
        let node = match self.background {
            Some(background) => Node::Frame {
                body: Box::new(node),
                padding: Length::default(),
                rule: Length::default(),
                width: None,
                align: ColumnAlign::Center,
                background: Some(background),
                rule_color: None,
                rule_style: LineStyle::Solid,
                span: Span::NONE,
            },
            None => node,
        };
        let node = match self.color {
            Some(color) => Node::Colored {
                color,
                body: Box::new(node),
                span: Span::NONE,
            },
            None => node,
        };
        match class {
            Some(class) if node.class() != Some(class) => Node::Atom {
                class,
                body: Box::new(node),
                span: Span::NONE,
            },
            _ => node,
        }
    }
}

/// Whether `part` of `\bbox`'s options is its padding (MathJax's pattern).
/// The notations of `\enclose` named in `names` (separated by spaces or
/// commas), unknown ones dropped as MathJax drops them.
#[inline(never)]
pub(crate) fn notations(names: &str) -> Vec<Notation> {
    let mut notations: Vec<Notation> = Vec::new();
    let names = names.split(|c: char| c == ',' || c.is_whitespace());
    for name in names.filter(|n| !n.is_empty()) {
        if let Some(n) = Notation::from_name(name)
            && !notations.contains(&n)
        {
            notations.push(n);
        }
    }
    // MathJax's removeRedundantNotations: in order, each notation still
    // there removes those it makes redundant.
    let mut k = 0;
    while k < notations.len() {
        let removes = notations[k].removes();
        let before = notations[..k]
            .iter()
            .filter(|n| removes.contains(n))
            .count();
        notations.retain(|n| !removes.contains(n));
        k = k + 1 - before;
    }
    notations
}

/// MathJax's `\bbox[options]{math}` of `body`, its options given at `at`.
#[inline(never)]
pub(crate) fn bbox(options: &str, at: usize, body: Node) -> Result<Node, TexError> {
    let twice = |what: &str| {
        TexError::new(
            "MultipleBBoxProperty",
            "%1 specified twice in %2",
            &[what, "\\bbox"],
        )
    };
    let (mut padding, mut background, mut border) = (None, None, None);
    for part in options.split(',').map(str::trim) {
        if part.is_empty() {
            continue;
        }
        if bbox_padding(part) {
            if padding.is_some() {
                return Err(twice("Padding"));
            }
            padding = Some(Length {
                em: dimen(part, at)?,
                unit: length_unit(part),
            });
        } else if part
            .strip_prefix('#')
            .map_or(part.chars().all(|c| c.is_ascii_alphanumeric()), |hex| {
                matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
            })
        {
            if background.is_some() {
                return Err(twice("Background"));
            }
            background =
                Some(crate::color::css(part).ok_or_else(|| {
                    TexError::new("BBox", &format!("undefined color '{part}'"), &[])
                })?);
        } else if part.split_once(':').is_some_and(|(k, _)| {
            !k.is_empty() && k.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
        }) {
            if border.is_some() {
                return Err(twice("Style"));
            }
            border = Some(css_border(part, at, true)?);
        } else {
            return Err(TexError::new(
                "BBox",
                &format!("\"{part}\" doesn't look like a color, a padding dimension, or a style"),
                &[],
            ));
        }
    }
    let border = border.unwrap_or_default();
    Ok(Node::Frame {
        body: Box::new(body),
        padding: padding.unwrap_or_default(),
        rule: border.width,
        width: None,
        align: ColumnAlign::Center,
        background,
        rule_color: border.color,
        rule_style: border.style,
        span: Span::NONE,
    })
}

fn bbox_padding(part: &str) -> bool {
    let unit_at = part
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(part.len());
    let (number, unit) = part.split_at(unit_at);
    // `\.\d+` or `\d+(\.\d*)?`.
    let all_digits = |t: &str| t.chars().all(|c| c.is_ascii_digit());
    let digits = match number.split_once('.') {
        Some(("", frac)) => !frac.is_empty() && all_digits(frac),
        Some((int, frac)) => !int.is_empty() && all_digits(int) && all_digits(frac),
        None => !number.is_empty() && all_digits(number),
    };
    digits && matches!(unit, "pt" | "em" | "ex" | "mu" | "px" | "in" | "cm" | "mm")
}

/// The border of a CSS style, as `\bbox` takes it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Border {
    pub(crate) width: Length,
    pub(crate) style: LineStyle,
    pub(crate) color: Option<Color>,
}

/// The border that the CSS declarations `style` give: `border` (width,
/// style and color, in any order) and `border-width`, `border-style`,
/// `border-color`. Other properties have nothing to draw here. As in CSS,
/// a border has a style or none at all, is 3px (`medium`) unless given,
/// and is in the text's color unless given. `strict`: a color or width
/// that cannot be read is `\bbox`'s error; otherwise it is dropped, as CSS
/// drops what it cannot read (`\style`).
pub(crate) fn css_border(style: &str, at: usize, strict: bool) -> Result<Border, TexError> {
    let mut width = None;
    let mut line = None;
    let mut color = None;
    for declaration in style.split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        let property = property.trim().to_ascii_lowercase();
        let words: Vec<&str> = value.split_whitespace().collect();
        let all = |kinds: &[&str]| property == "border" || kinds.contains(&property.as_str());
        for word in words {
            let lower = word.to_ascii_lowercase();
            if all(&["border-style"])
                && matches!(
                    lower.as_str(),
                    "solid" | "dashed" | "dotted" | "double" | "none" | "hidden"
                )
            {
                line = Some(lower);
            } else if all(&["border-width"]) && (bbox_padding(word) || lower.ends_with("px")) {
                match dimen(word, at) {
                    Ok(em) => {
                        width = Some(Length {
                            em,
                            unit: length_unit(word),
                        })
                    }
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
                width = Some(Length::absolute(px * 7.227 / 72.0));
            } else if all(&["border-color"]) {
                match crate::color::css(word) {
                    Some(c) => color = Some(c),
                    None if strict => {
                        return Err(TexError::new(
                            "BBox",
                            &format!("undefined color '{word}'"),
                            &[],
                        ));
                    }
                    None => {}
                }
            }
        }
    }
    let style = match line.as_deref() {
        Some("dashed" | "dotted") => LineStyle::Dashed,
        Some("solid" | "double") => LineStyle::Solid,
        _ => return Ok(Border::default()),
    };
    Ok(Border {
        width: width.unwrap_or(Length::absolute(3.0 * 7.227 / 72.0)),
        style,
        color,
    })
}
