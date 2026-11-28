//! The public entry points: parse LaTeX with the TeX parser ([`crate::tex`])
//! and lay it out into a [`DisplayList`].

use crate::ast::Style;
use crate::display::DisplayList;
use crate::equations::{self, TagMode, TagSide};
use crate::error::Error;
use crate::font::MathFont;
use crate::linebreak::{self, Overflow, Segment};
use crate::parse::{parse, tex_engine};
use crate::{layout, tex};
use std::collections::BTreeMap;

/// How a formula is rendered.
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
    /// Which margin equation numbers and tags go in (MathJax's `tagSide`,
    /// which setoptions' `\setOptions{tagSide=left}` changes from there on).
    pub tag_side: TagSide,
    /// The number of equations before this formula, like LaTeX's equation
    /// counter: the first automatic number is one more.
    pub equation_counter: u32,
    /// Labels defined elsewhere and what `\ref` shows for them (the
    /// [`Tag::reference`](crate::Tag::reference) of the equation that defines them).
    pub labels: BTreeMap<String, String>,
    /// The packages to load beyond the default ones, by MathJax's names, as
    /// MathJax's `packages` configuration adds them (`"physics"`). Their
    /// commands replace those of the same name. A formula can load one
    /// itself with `\require{name}`.
    pub packages: Vec<String>,
    /// Packages' options, by package and key, as MathJax's configuration
    /// gives them in a block named after the package: physics's `arrowdel`
    /// and `italicdiff`, mathtools's (those `\mathtoolsset` sets), units's
    /// `loose` and `ugly`, bbm's `bold`, dsfont's `sans`, bboldx's `bfbb`
    /// and `light`, tagformat's templates (`number = "A{n}"`, `tag =
    /// "[{tag}]"`, `ref = "**{tag}**"`; MathJax's functions), setoptions'
    /// policy (`allowPackageDefault`, `allowOptionsDefault`, and
    /// `allowOptions` with dotted keys: `allowOptions.ams = "false"`,
    /// `allowOptions.units.loose = "true"`). They are the values a
    /// document starts with (setoptions' `\setOptions` changes them for
    /// the formulas after it).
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

/// A formula parsed: its AST, and how its equations are tagged after it
/// (the tag form in effect, which its equation numbers take, and
/// tagformat's number template).
struct Parsed {
    ast: crate::ast::Node,
    tagging: equations::Tagging,
}

/// Parses `latex` as `options.style` says, with the TeX parser `tex`
/// (whose definitions persist from formula to formula).
fn parse_formula(latex: &str, options: &RenderOptions, tex: &tex::TeX) -> Result<Parsed, Error> {
    let ast = parse(latex, options.style == Style::Display, tex)?;
    let parse_options = tex.parse_options();
    let tagging = equations::Tagging {
        form: tex::mathtools::methods::current_tag_form(parse_options),
        number: tex::tagformat::configuration::number_format(parse_options),
        // The jax's `tagSide`: the host's, unless `\setOptions` changed it.
        side: match parse_options
            .options()
            .get("tagSide")
            .and_then(tex::options::OptValue::as_str)
        {
            Some("left") => TagSide::Left,
            Some("right") => TagSide::Right,
            _ => options.tag_side,
        },
    };
    Ok(Parsed { ast, tagging })
}

/// Lays out a parsed formula, also returning the labels referred to but
/// not known. The labels are looked up here, so a formula can be laid out
/// again once more of them are known.
fn lay_out(
    parsed: &Parsed,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> (DisplayList, std::collections::BTreeSet<String>) {
    if options.style == Style::Display {
        return equations::display(&parsed.ast, font, options, &parsed.tagging);
    }
    // In-line formulas have no equation numbers.
    let ctx = layout::Ctx::with_labels(font, &options.labels);
    let (list, _) = linebreak::display_lines(
        &ctx,
        &parsed.ast,
        options.style,
        options.max_width,
        options.overflow,
    );
    (list, ctx.take_missing())
}

/// [`render_latex`] with the TeX parser `tex`, also returning the labels
/// referred to but not known.
fn render(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
    tex: &tex::TeX,
) -> Result<(DisplayList, std::collections::BTreeSet<String>), Error> {
    Ok(lay_out(&parse_formula(latex, options, tex)?, font, options))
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
    // The formulas that referred to a label not yet defined, parsed.
    let mut forward: Vec<Option<Parsed>> = Vec::with_capacity(formulas.len());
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
        let rendered = parse_formula(latex, &opts, &tex).map(|parsed| {
            let (list, missing) = lay_out(&parsed, font, &opts);
            forward.push((!missing.is_empty()).then_some(parsed));
            list
        });
        if rendered.is_err() {
            forward.push(None);
        }
        let result = rendered.and_then(|list| {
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
    // label is known (their ASTs are as parsed: only the labels change).
    for (i, &(_, style)) in formulas.iter().enumerate() {
        // Including references drawn nowhere (in a \phantom), which still
        // size the formula.
        let Some(parsed) = &forward[i] else { continue };
        if results[i].is_err() {
            continue;
        }
        let opts = RenderOptions {
            style,
            equation_counter: counters[i],
            labels: labels.clone(),
            ..options.clone()
        };
        results[i] = Ok(lay_out(parsed, font, &opts).0);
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
    let ast = parse(latex, options.style == Style::Display, &tex)?;
    let ctx = layout::Ctx::with_labels(font, &options.labels);
    Ok(linebreak::segments_with(&ctx, &ast, options.style))
}
