//! `formula-core`: a platform-independent math formula layout engine.
//!
//! Pipeline: LaTeX → the TeX parser (`tex`, a translation of MathJax's TeX
//! input) → [`ast::Node`] → [`layout`] → [`DisplayList`].
//!
//! The [`DisplayList`] is the platform-independent IR: positioned glyph ids
//! and rules in em units. Platform renderers (CoreText, Android Canvas,
//! DirectWrite, Canvas2D/WebGPU) only draw it; they never measure text.
//!
//! ```
//! let font = formula_core::bundled_font();
//! let dl = formula_core::render_latex(r"\frac{a+b}{2}", font, &Default::default()).unwrap();
//! assert!(dl.width > 0.0);
//! ```

pub mod ast;
mod color;
#[rustfmt::skip]
mod color_table;
pub mod display;
pub mod equations;
pub mod error;
pub mod font;
pub mod layout;
pub mod linebreak;
pub mod opentype;
mod paragraph;
mod shapes;
mod stack;
pub mod svg;
pub(crate) mod tex;
#[rustfmt::skip]
mod symbol_table;
mod symbols;
pub mod variants;

pub use ast::{
    Array, ColumnAlign, GenFrac, Interline, Length, LengthUnit, Limits, LineStyle, Operator,
    PairSpacing, Position, Style,
};
pub use display::{
    Color, DisplayList, FontId, Glyph, IR_VERSION, Item, Link, Path, Rule, Tag, parse_path_data,
    path_data,
};
pub use equations::{TagMode, TagSide};
pub use error::Error;
pub use font::{
    Corner, GlyphAssembly, GlyphMetrics, GlyphPart, MathConstants, MathFont, PathCmd, StubFont,
};
pub use linebreak::{Overflow, Segment};
#[cfg(feature = "bundled-font")]
pub use opentype::{BUNDLED_FONT_DATA, bundled_font};
pub use opentype::{FontError, OpenTypeMathFont};

use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct RenderOptions {
    pub style: Style,
    /// Available width in em. A wider formula is handled per `overflow`;
    /// `None` means unlimited (only forced breaks such as `\\` apply).
    /// Displays with equation numbers take this whole width, the numbers
    /// at its margin.
    pub max_width: Option<f32>,
    pub overflow: Overflow,
    /// Which displays get automatic equation numbers.
    pub tags: TagMode,
    /// Which margin equation numbers and tags go in.
    pub tag_side: TagSide,
    /// The number of equations before this formula, like LaTeX's equation
    /// counter: the first automatic number is one more.
    pub equation_counter: u32,
    /// Labels defined elsewhere and what `\ref` shows for them (the
    /// [`Tag::reference`] of the equation that defines them).
    pub labels: BTreeMap<String, String>,
    /// The packages to load beyond the default ones, by MathJax's names, as
    /// MathJax's `packages` configuration adds them (`"physics"`). Their
    /// commands replace those of the same name. A formula can load one
    /// itself with `\require{name}`.
    pub packages: Vec<String>,
    /// Packages' options, by package and key, as MathJax's configuration
    /// gives them in a block named after the package: physics's `arrowdel`
    /// and `italicdiff`, mathtools's (those `\mathtoolsset` sets). They are
    /// the values a document starts with.
    pub package_options: BTreeMap<String, BTreeMap<String, String>>,
}

/// Parses and lays out a LaTeX math expression. Wider than
/// `options.max_width`, it is broken into lines (TeXbook chapter 19) or
/// scaled, per `options.overflow`.
pub fn render_latex(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<DisplayList, Error> {
    let tex = tex_engine(options)?;
    render(latex, font, options, &tex).map(|(list, _)| list)
}

/// The packages a formula always has: MathJax's defaults and the
/// extensions formula-core has always loaded.
const DEFAULT_PACKAGES: [&str; 19] = [
    "base",
    "ams",
    "newcommand",
    "textmacros",
    "require",
    "autoload",
    "configmacros",
    "color",
    "colortbl",
    "cancel",
    "enclose",
    "bbox",
    "boldsymbol",
    "centernot",
    "upgreek",
    "gensymb",
    "extpfeil",
    "mathtools",
    "braket",
];

/// The TeX parser for `options`: the default packages, the packages
/// `options.packages` adds, with `options.package_options`.
fn tex_engine(options: &RenderOptions) -> Result<tex::TeX, Error> {
    use tex::options::{OptValue, OptionList};
    let mut packages: Vec<String> = DEFAULT_PACKAGES.iter().map(|p| p.to_string()).collect();
    for package in &options.packages {
        if tex::configuration::configuration_handler::get(package).is_none() {
            return Err(Error::Options(format!("unknown package '{package}'")));
        }
        if !packages.contains(package) {
            packages.push(package.clone());
        }
    }
    let mut user = OptionList::new();
    user.insert(
        "packages".into(),
        OptValue::List(
            packages
                .iter()
                .map(|p| OptValue::from(p.as_str()))
                .collect(),
        ),
    );
    for (package, values) in &options.package_options {
        if tex::configuration::configuration_handler::get(package).is_none() {
            return Err(Error::Options(format!("unknown package '{package}'")));
        }
        // Checked against the package's own options (loaded or not: a
        // formula may load it with `\require`).
        let defaults = tex::configuration::configuration_handler::get(package)
            .map(|c| (c.options)())
            .unwrap_or_default();
        let own = defaults
            .get(package)
            .and_then(OptValue::as_map)
            .cloned()
            .unwrap_or_default();
        for (key, value) in values {
            match own.get(key) {
                None => return Err(Error::Options(format!("Invalid option: {key}"))),
                Some(OptValue::Bool(_)) if !matches!(value.trim(), "true" | "false") => {
                    return Err(Error::Options(format!(
                        "Value for key '{key}' is not of the expected type"
                    )));
                }
                _ => {}
            }
            if package == "mathtools" {
                tex::mathtools::methods::mt_option_check(key, value).map_err(Error::Options)?;
            }
        }
        let mut block = OptionList::new();
        for (key, value) in values {
            let value = match value.trim() {
                "true" => OptValue::Bool(true),
                "false" => OptValue::Bool(false),
                v => OptValue::Str(v.to_string()),
            };
            block.insert(key.clone(), value);
        }
        user.insert(package.clone(), OptValue::Map(block));
    }
    tex::TeX::new(&user).map_err(Error::Options)
}

/// A formula parsed as a display with the default packages (for tests).
#[cfg(test)]
pub(crate) fn parse(latex: &str) -> Result<ast::Node, Error> {
    tex_engine(&RenderOptions::default())?
        .compile(latex, true)
        .map_err(tex_error)
}

/// A TeX parser's error as formula-core's.
fn tex_error(e: tex::tex_error::TexError) -> Error {
    Error::parse(e.message, e.at.unwrap_or(0) as usize)
}

/// [`render_latex`] with the TeX parser `tex` (whose definitions persist
/// from formula to formula), also returning the labels referred to but
/// not known.
fn render(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
    tex: &tex::TeX,
) -> Result<(DisplayList, std::collections::BTreeSet<String>), Error> {
    let display = options.style == Style::Display;
    let ast = tex.compile(latex, display).map_err(tex_error)?;
    if display {
        let tag_form = tex::mathtools::methods::current_tag_form(tex.parse_options());
        return Ok(equations::display(&ast, font, options, tag_form));
    }
    // In-line formulas have no equation numbers.
    let ctx = layout::Ctx::with_labels(font, &options.labels);
    let (list, _) = linebreak::display_lines(
        &ctx,
        &ast,
        options.style,
        options.max_width,
        options.overflow,
    );
    Ok((list, ctx.take_missing()))
}

/// Renders the formulas of a document, each displayed or in-line, in order,
/// as MathJax typesets a page (`options.style` is not used):
/// automatic numbers continue from one formula to the next, starting after
/// `options.equation_counter`, and `\ref` / `\eqref` see every formula's
/// `\label`, even one defined further on (such formulas are laid out a
/// second time, keeping their own numbers). A label defined twice is an
/// error for the formula that defines it again. Operators defined with
/// `\DeclareMathOperator` and column types defined with `\newcolumntype`
/// can be used in the formulas after the definition.
pub fn render_document(
    formulas: &[(&str, Style)],
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Vec<Result<DisplayList, Error>> {
    let mut labels = options.labels.clone();
    let mut counter = options.equation_counter;
    let mut counters = Vec::with_capacity(formulas.len());
    let mut results = Vec::with_capacity(formulas.len());
    // Whether each formula referred to a label not yet defined.
    let mut forward = Vec::with_capacity(formulas.len());
    let tex = match tex_engine(options) {
        Ok(tex) => tex,
        Err(e) => return formulas.iter().map(|_| Err(e.clone())).collect(),
    };
    for &(latex, style) in formulas {
        let opts = RenderOptions {
            style,
            equation_counter: counter,
            labels: labels.clone(),
            ..options.clone()
        };
        counters.push(counter);
        let rendered = render(latex, font, &opts, &tex);
        forward.push(matches!(&rendered, Ok((_, missing)) if !missing.is_empty()));
        let result = rendered.and_then(|(list, _)| {
            let defined = equations::defined_labels(&list);
            if let Some(label) = defined.keys().find(|l| labels.contains_key(*l)) {
                return Err(Error::DuplicateLabel(label.clone()));
            }
            labels.extend(defined);
            counter += list.tags.iter().filter(|t| t.number.is_some()).count() as u32;
            Ok(list)
        });
        results.push(result);
    }
    // Forward references: lay those formulas out again, now that every
    // label is known.
    for (i, &(latex, style)) in formulas.iter().enumerate() {
        // Including references drawn nowhere (in a \phantom), which still
        // size the formula.
        if results[i].is_err() || !forward[i] {
            continue;
        }
        let opts = RenderOptions {
            style,
            equation_counter: counters[i],
            labels: labels.clone(),
            ..options.clone()
        };
        // The definitions made before it: the formulas before it, parsed
        // again in a parser of its own.
        let Ok(again) = tex_engine(options) else {
            continue;
        };
        for &(before, style) in &formulas[..i] {
            let _ = again.compile(before, style == Style::Display);
        }
        results[i] = render(latex, font, &opts, &again).map(|(list, _)| list);
    }
    results
}

/// Parses an in-line LaTeX math expression and cuts it where TeX allows a
/// line break (after top-level relations and binary operators), so a host
/// text engine can wrap it with the surrounding text. `max_width` and
/// `overflow` are not used.
pub fn render_latex_segments(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<Vec<Segment>, Error> {
    let tex = tex_engine(options)?;
    let ast = tex
        .compile(latex, options.style == Style::Display)
        .map_err(tex_error)?;
    let ctx = layout::Ctx::with_labels(font, &options.labels);
    Ok(linebreak::segments_with(&ctx, &ast, options.style))
}
