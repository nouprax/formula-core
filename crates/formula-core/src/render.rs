//! The public entry points: parse LaTeX with the TeX parser ([`crate::tex`])
//! and lay it out into a [`DisplayList`].

use crate::ast::Style;
use crate::display::DisplayList;
use crate::equations::{self, TagMode, TagSide};
use crate::error::Error;
use crate::font::MathFont;
use crate::linebreak::{self, Overflow, Segment};
use crate::parse::{parse, tex_engine, tex_error};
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
    /// texhtml's `allowTexHTML` may only be `"false"`: formula-core has no
    /// HTML layout, so `"true"` is an [`Error::Options`](crate::Error::Options).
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
    let parsed = parse_formula(latex, options, &tex, false)?;
    Ok(lay_out(&parsed, font, options, &options.labels).0)
}

/// A formula laid out by [`render_latex_recover`] or
/// [`render_document_recover`]: its display list, and the error it has, if
/// MathJax's `noerrors` package (`RenderOptions::packages`) showed its
/// source instead, red on a yellow background.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendered {
    pub list: DisplayList,
    pub error: Option<Error>,
}

/// [`render_latex`], and with the `noerrors` package loaded, a formula
/// with an error is shown as its source, as MathJax's noerrors shows it
/// (its `merror` of an `mtext`, red on yellow), and the error is returned
/// with it. Without noerrors, or for an error in `options`, the error
/// alone.
pub fn render_latex_recover(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<Rendered, Error> {
    let tex = tex_engine(options)?;
    let parsed = parse_formula(latex, options, &tex, true)?;
    Ok(Rendered {
        list: lay_out(&parsed, font, options, &options.labels).0,
        error: parsed.error,
    })
}

/// A formula parsed: its AST, and how its equations are tagged after it
/// (the tag form in effect, which its equation numbers take, and
/// tagformat's number template). For a formula with an error that
/// noerrors shows, the node it shows, and the error.
struct Parsed {
    ast: crate::ast::Node,
    tagging: equations::Tagging,
    error: Option<Error>,
}

/// Parses `latex` as `options.style` says, with the TeX parser `tex`
/// (whose definitions persist from formula to formula). With `recover`, an
/// error the TeX parser shows a node for (noerrors') is that node.
fn parse_formula(
    latex: &str,
    options: &RenderOptions,
    tex: &tex::TeX,
    recover: bool,
) -> Result<Parsed, Error> {
    let (ast, error) = match tex.compile(latex, options.style == Style::Display) {
        Ok(ast) => (ast, None),
        Err(e) => match tex
            .format_error(&e.message, e.id, latex)
            .filter(|_| recover)
        {
            Some(node) => (node, Some(tex_error(e))),
            None => return Err(tex_error(e)),
        },
    };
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
    Ok(Parsed {
        ast,
        tagging,
        error,
    })
}

/// Lays out a parsed formula with the known `labels` (not
/// `options.labels`), also returning the labels referred to but not known.
/// The labels are looked up here, so a formula can be laid out again once
/// more of them are known.
fn lay_out(
    parsed: &Parsed,
    font: &dyn MathFont,
    options: &RenderOptions,
    labels: &BTreeMap<String, String>,
) -> (DisplayList, std::collections::BTreeSet<String>) {
    if options.style == Style::Display && parsed.error.is_none() {
        return equations::display(&parsed.ast, font, options, labels, &parsed.tagging);
    }
    // In-line formulas have no equation numbers, nor has noerrors' node
    // (MathJax's tags do not finish a formula that has an error).
    let ctx = layout::Ctx::with_labels(font, labels);
    let (list, _) = ctx.run(linebreak::display_lines(
        &ctx,
        &parsed.ast,
        options.style,
        options.max_width,
        options.overflow,
    ));
    (list, ctx.take_missing())
}

/// Renders the formulas of a document, each displayed or in-line, in order,
/// as MathJax typesets a page (`options.style` is not used):
/// automatic numbers continue from one formula to the next, starting after
/// `options.equation_counter`, and `\ref` / `\eqref` see every formula's
/// `\label`, even one defined further on (such formulas are laid out a
/// second time, keeping their own numbers). A label defined twice is an
/// error for the formula that defines it again. Operators defined with
/// `\DeclareMathOperator` and column types defined with `\newcolumntype`
/// can be used in the formulas after the definition. With the `noerrors`
/// package loaded, a formula with an error (a label defined twice too) is
/// its source, shown as [`render_latex_recover`] shows it; use
/// [`render_document_recover`] for its error.
pub fn render_document(
    formulas: &[(&str, Style)],
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Vec<Result<DisplayList, Error>> {
    render_document_recover(formulas, font, options)
        .into_iter()
        .map(|r| r.map(|r| r.list))
        .collect()
}

/// [`render_document`], each formula with the error noerrors shows its
/// source for (see [`render_latex_recover`]).
pub fn render_document_recover(
    formulas: &[(&str, Style)],
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Vec<Result<Rendered, Error>> {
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
    // The options each formula is laid out with, but the labels, which
    // are looked up in `labels` (each formula given a copy of them would
    // make a document's time grow with the square of its labels).
    let base = RenderOptions {
        labels: BTreeMap::new(),
        ..options.clone()
    };
    for &(latex, style) in formulas {
        let opts = RenderOptions {
            style,
            equation_counter: counter,
            ..base.clone()
        };
        counters.push(counter);
        let rendered = parse_formula(latex, &opts, &tex, true).map(|parsed| {
            let (list, missing) = lay_out(&parsed, font, &opts, &labels);
            let error = parsed.error.clone();
            forward.push((!missing.is_empty()).then_some(parsed));
            Rendered { list, error }
        });
        if rendered.is_err() {
            forward.push(None);
        }
        let result = rendered.and_then(|rendered| {
            let defined = equations::defined_labels(&rendered.list);
            if let Some(label) = defined.keys().find(|l| labels.contains_key(*l)) {
                // MathJax's `MultipleLabel` error, which noerrors shows.
                let message = format!("Label '{label}' multiply defined");
                let error = Error::DuplicateLabel(label.clone());
                return match tex.format_error(&message, "MultipleLabel", latex) {
                    Some(node) => {
                        let parsed = Parsed {
                            ast: node,
                            tagging: equations::Tagging::default(),
                            error: Some(error.clone()),
                        };
                        Ok(Rendered {
                            list: lay_out(&parsed, font, &opts, &labels).0,
                            error: Some(error),
                        })
                    }
                    None => Err(error),
                };
            }
            labels.extend(defined);
            let list = &rendered.list;
            // The numbers the formula took (one for a block of subnumcases'
            // lettered rows, which share it).
            if let Some(last) = list.tags.iter().filter_map(|t| t.number).max() {
                counter = counter.max(last);
            }
            Ok(rendered)
        });
        results.push(result);
    }
    // Forward references: lay those formulas out again, now that every
    // label is known (their ASTs are as parsed: only the labels change).
    for (i, &(_, style)) in formulas.iter().enumerate() {
        // Including references drawn nowhere (in a \phantom), which still
        // size the formula.
        let Some(parsed) = &forward[i] else { continue };
        if !matches!(results[i], Ok(Rendered { error: None, .. })) {
            continue;
        }
        let opts = RenderOptions {
            style,
            equation_counter: counters[i],
            ..base.clone()
        };
        results[i] = Ok(Rendered {
            list: lay_out(parsed, font, &opts, &labels).0,
            error: None,
        });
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
    Ok(ctx.run(linebreak::segments_with(&ctx, &ast, options.style)))
}
