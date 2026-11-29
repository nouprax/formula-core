//! Colors as MathJax's `color` package reads them (`ColorUtil.ts`): a name,
//! or a value in the `rgb`, `RGB` or `gray` model.
//!
//! A name is one defined with `\definecolor`, one of the 68 dvips names of
//! MathJax's color package (case sensitive, as in LaTeX), a CSS name (which
//! MathJax hands to the browser, case insensitive there), or a CSS hex
//! value (`#f80`, `#ff8800`). Errors are MathJax's.

use std::collections::BTreeMap;

use crate::color_table::{CSS, DVIPS};
use crate::display::Color;
use crate::tex::regexp::{is_js_space, re};

/// The color `spec` in `model` (empty or `named` for a name), with the
/// colors defined so far.
pub(crate) fn color(
    model: &str,
    spec: &str,
    defined: &BTreeMap<String, Color>,
) -> Result<Color, String> {
    let model = model.trim();
    if model.is_empty() || model == "named" {
        return named(spec.trim(), defined);
    }
    normalize(model, spec, defined)
}

/// A color by name.
fn named(name: &str, defined: &BTreeMap<String, Color>) -> Result<Color, String> {
    if let Some(c) = defined.get(name) {
        return Ok(*c);
    }
    let lookup = |table: &[(&str, Color)], name: &str| {
        table
            .binary_search_by(|(n, _)| (*n).cmp(name))
            .ok()
            .map(|i| table[i].1)
    };
    if let Some(c) = lookup(DVIPS, name) {
        return Ok(c);
    }
    if re!(";").test(name) {
        return Err("invalid color value".into());
    }
    if let Some(c) = lookup(CSS, &name.to_ascii_lowercase()) {
        return Ok(c);
    }
    Color::from_hex(name).ok_or_else(|| format!("undefined color '{name}'"))
}

/// A CSS color: a name (case insensitive) or a hex value, as MathJax hands
/// `\bbox`'s colors to the browser.
pub(crate) fn css(text: &str) -> Option<Color> {
    let name = text.trim().to_ascii_lowercase();
    CSS.binary_search_by(|(n, _)| (*n).cmp(name.as_str()))
        .ok()
        .map(|i| CSS[i].1)
        .or_else(|| Color::from_hex(&name))
}

/// A value in `model` (MathJax's ColorModelProcessors).
fn normalize(model: &str, spec: &str, defined: &BTreeMap<String, Color>) -> Result<Color, String> {
    // MathJax: Math.floor(n * 255) for the decimal models.
    let decimal = |part: &str| -> Result<u8, String> {
        let n: f32 = part
            .trim_matches(is_js_space)
            .parse()
            .map_err(|_| "invalid decimal number")?;
        if !(0.0..=1.0).contains(&n) {
            return Err(format!(
                "color values for the {model} model must be between 0 and 1"
            ));
        }
        Ok((n * 255.0).floor() as u8)
    };
    match model {
        "rgb" | "RGB" => {
            let parts = re!(r"\s*,\s*").split(spec.trim_matches(is_js_space));
            if parts.len() != 3 {
                return Err(format!(
                    "color values for the {model} model require 3 numbers"
                ));
            }
            let mut rgb = [0u8; 3];
            for (slot, part) in rgb.iter_mut().zip(parts) {
                *slot = if model == "rgb" {
                    if !re!(r"^(\d+(\.\d*)?|\.\d+)$").test(part) {
                        return Err("invalid decimal number".into());
                    }
                    decimal(part)?
                } else {
                    if !re!(r"^\d+$").test(part) {
                        return Err("invalid number".into());
                    }
                    match part.parse::<u32>() {
                        Ok(n) if n <= 255 => n as u8,
                        _ => {
                            return Err(
                                "color values for the RGB model must be between 0 and 255".into()
                            );
                        }
                    }
                };
            }
            Ok(Color::rgb(rgb[0], rgb[1], rgb[2]))
        }
        "gray" => {
            if !re!(r"^\s*(\d+(\.\d*)?|\.\d+)\s*$").test(spec) {
                return Err("invalid decimal number".into());
            }
            let v = decimal(spec)?;
            Ok(Color::rgb(v, v, v))
        }
        "named" => named(spec.trim(), defined),
        _ => Err(format!("color model '{model}' not defined")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_and_models() {
        let none = BTreeMap::new();
        let c = |m: &str, s: &str| color(m, s, &none);
        // dvips names first (case sensitive), then CSS names (not).
        assert_eq!(c("", "Red"), Ok(Color::rgb(0xed, 0x1b, 0x23)));
        assert_eq!(c("", "red"), Ok(Color::rgb(255, 0, 0)));
        assert_eq!(c("", "RED"), Ok(Color::rgb(255, 0, 0)));
        assert_eq!(c("named", "orange"), Ok(Color::rgb(255, 165, 0)));
        assert_eq!(c("", "#f80"), Ok(Color::rgb(0xff, 0x88, 0x00)));
        assert_eq!(c("", "#12345678").map(|c| c.a), Ok(0x78));
        // MathJax's models: floor(n * 255).
        assert_eq!(c("rgb", "1, .5,0"), Ok(Color::rgb(255, 127, 0)));
        assert_eq!(c("RGB", "255,128,0"), Ok(Color::rgb(255, 128, 0)));
        assert_eq!(c("gray", "0.5"), Ok(Color::rgb(127, 127, 127)));
        // MathJax's errors.
        assert_eq!(c("", "nope"), Err("undefined color 'nope'".into()));
        assert_eq!(c("", "red;x"), Err("invalid color value".into()));
        assert_eq!(
            c("rgb", "1,2"),
            Err("color values for the rgb model require 3 numbers".into())
        );
        assert_eq!(
            c("rgb", "1,2,0"),
            Err("color values for the rgb model must be between 0 and 1".into())
        );
        assert_eq!(c("rgb", "a,0,0"), Err("invalid decimal number".into()));
        assert_eq!(c("RGB", "1.5,0,0"), Err("invalid number".into()));
        assert_eq!(
            c("RGB", "256,0,0"),
            Err("color values for the RGB model must be between 0 and 255".into())
        );
        assert_eq!(
            c("cmyk", "0,0,0,1"),
            Err("color model 'cmyk' not defined".into())
        );
        // Defined colors come first.
        let mut defined = BTreeMap::new();
        defined.insert("red".to_string(), Color::rgb(1, 2, 3));
        assert_eq!(color("", "red", &defined), Ok(Color::rgb(1, 2, 3)));
    }

    #[test]
    fn tables_are_sorted() {
        for table in [DVIPS, CSS] {
            assert!(table.windows(2).all(|w| w[0].0 < w[1].0));
        }
        assert_eq!(DVIPS.len(), 68);
        assert_eq!(CSS.len(), 148);
    }
}
