//! Public LaTeX compilation and layout entry points producing immutable
//! Composition IR [`Snapshot`]s.

use std::collections::{BTreeMap, BTreeSet};

use crate::compose::LabelRefs;
use crate::equations::{self, TagMode, TagSide};
use crate::error::Error;
use crate::font::MathFont;
use crate::linebreak::{self, Overflow, Segment};
use crate::semantic::LoweredFormula;
use crate::semantic::packages::RenderEngine;
use crate::tape::Snapshot;

/// Top-level TeX math style (`\displaystyle`, `\textstyle`, `\scriptstyle`, `\scriptscriptstyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Style {
    Display,
    #[default]
    Text,
    Script,
    ScriptScript,
}

/// How a formula or document is rendered.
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
    /// which `setoptions`' `\setOptions{tagSide=left}` changes from there on).
    pub tag_side: TagSide,
    /// The number of equations before this formula, like LaTeX's equation
    /// counter: the first automatic number is one more.
    pub equation_counter: u32,
    /// Labels defined elsewhere and what `\ref` shows for them (the
    /// [`EqMark::reference`](crate::EqMark::reference) of the equation that defines them).
    pub labels: BTreeMap<String, String>,
    /// The packages to load beyond the default ones, by MathJax's names, as
    /// MathJax's `packages` configuration adds them (`"physics"`).
    pub packages: Vec<String>,
    /// Packages' options, by package and key, as MathJax's configuration
    /// gives them in a block named after the package.
    pub package_options: BTreeMap<String, BTreeMap<String, String>>,
}

/// A formula laid out by [`render_latex_recover`] or [`render_document_recover`]:
/// its [`Snapshot`], and the [`Error`] it had when `noerrors` rendered its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub snapshot: Snapshot,
    pub error: Option<Error>,
}

struct ParsedFormula {
    lowered: LoweredFormula,
    error: Option<Error>,
}

fn compile_formula(
    latex: &str,
    options: &RenderOptions,
    engine: &mut RenderEngine,
    recover: bool,
) -> Result<ParsedFormula, Error> {
    match engine.compile_strict(latex, options.style == Style::Display) {
        Ok(lowered) => Ok(ParsedFormula {
            lowered,
            error: None,
        }),
        Err(e) => {
            let err = Error::parse(e.message.clone(), e.offset);
            if recover && let Some(lowered) = engine.format_noerrors(&e.message, e.id, latex) {
                return Ok(ParsedFormula {
                    lowered,
                    error: Some(err),
                });
            }
            Err(err)
        }
    }
}

fn lay_out(
    parsed: &ParsedFormula,
    font: &dyn MathFont,
    options: &RenderOptions,
    labels: &BTreeMap<String, String>,
) -> (Snapshot, BTreeSet<String>) {
    if options.style == Style::Display && parsed.error.is_none() {
        return equations::display(&parsed.lowered, font, options, labels);
    }
    let (snap, _, missing) = linebreak::display_lines(
        &parsed.lowered.root,
        font,
        options.style,
        options.max_width,
        options.overflow,
        LabelRefs {
            own: None,
            host: Some(labels),
        },
    );
    (snap, missing)
}

/// Parses and lays out a LaTeX math expression into a [`Snapshot`].
/// Wider than `options.max_width`, it is broken into lines (TeXbook chapter 19)
/// or scaled per `options.overflow`.
pub fn render_latex(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<Snapshot, Error> {
    let mut engine = RenderEngine::from_render_options(options)?;
    let parsed = compile_formula(latex, options, &mut engine, false)?;
    Ok(lay_out(&parsed, font, options, &options.labels).0)
}

/// [`render_latex`], and with the `noerrors` package loaded, a formula with a
/// parse error is rendered as its source box (red on yellow) and returned with
/// `error: Some(...)`.
pub fn render_latex_recover(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<Rendered, Error> {
    let mut engine = RenderEngine::from_render_options(options)?;
    let parsed = compile_formula(latex, options, &mut engine, true)?;
    Ok(Rendered {
        snapshot: lay_out(&parsed, font, options, &options.labels).0,
        error: parsed.error,
    })
}

/// Renders the formulas of a document in order, advancing equation numbers
/// across formulas and resolving both backward and forward `\ref` / `\eqref`
/// references via a second layout pass on formulas with unresolved forward refs.
pub fn render_document(
    formulas: &[(&str, Style)],
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Vec<Result<Snapshot, Error>> {
    render_document_recover(formulas, font, options)
        .into_iter()
        .map(|r| r.map(|r| r.snapshot))
        .collect()
}

/// [`render_document`], preserving `noerrors` error metadata on each [`Rendered`] formula.
pub fn render_document_recover(
    formulas: &[(&str, Style)],
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Vec<Result<Rendered, Error>> {
    let mut labels = options.labels.clone();
    let mut counter = options.equation_counter;
    let mut counters = Vec::with_capacity(formulas.len());
    let mut results = Vec::with_capacity(formulas.len());
    let mut forward: Vec<Option<ParsedFormula>> = Vec::with_capacity(formulas.len());

    let mut engine = match RenderEngine::from_render_options(options) {
        Ok(eng) => eng,
        Err(e) => return formulas.iter().map(|_| Err(e.clone())).collect(),
    };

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

        let compiled = compile_formula(latex, &opts, &mut engine, true);
        let rendered = match compiled {
            Ok(parsed) => {
                let (snapshot, missing) = lay_out(&parsed, font, &opts, &labels);
                let error = parsed.error.clone();
                forward.push((!missing.is_empty()).then_some(parsed));
                Ok(Rendered { snapshot, error })
            }
            Err(e) => {
                forward.push(None);
                Err(e)
            }
        };

        let result = rendered.and_then(|rendered| {
            let defined = equations::defined_labels(&rendered.snapshot);
            if let Some(label) = defined.keys().find(|l| labels.contains_key(*l)) {
                let message = format!("Label '{label}' multiply defined");
                let error = Error::DuplicateLabel(label.clone());
                return match engine.format_noerrors(&message, "MultipleLabel", latex) {
                    Some(lowered) => {
                        let parsed = ParsedFormula {
                            lowered,
                            error: Some(error.clone()),
                        };
                        Ok(Rendered {
                            snapshot: lay_out(&parsed, font, &opts, &labels).0,
                            error: Some(error),
                        })
                    }
                    None => Err(error),
                };
            }
            labels.extend(defined);
            if let Some(last) = rendered
                .snapshot
                .marks()
                .iter()
                .filter_map(|m| m.number)
                .max()
            {
                counter = counter.max(last);
            }
            Ok(rendered)
        });
        results.push(result);
    }

    // Second pass: re-compose formulas that had forward `\ref` / `\eqref` references.
    for (i, &(_, style)) in formulas.iter().enumerate() {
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
            snapshot: lay_out(parsed, font, &opts, &labels).0,
            error: None,
        });
    }

    results
}

/// Parses an in-line LaTeX math expression and splits it into [`Segment`]s at
/// TeX's allowed inline break points (after top-level relations and binary operators).
pub fn render_latex_segments(
    latex: &str,
    font: &dyn MathFont,
    options: &RenderOptions,
) -> Result<Vec<Segment>, Error> {
    let mut engine = RenderEngine::from_render_options(options)?;
    let parsed = compile_formula(latex, options, &mut engine, false)?;
    Ok(linebreak::segments_for(
        &parsed.lowered.root,
        font,
        options.style,
        LabelRefs {
            own: None,
            host: Some(&options.labels),
        },
    )
    .0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::StubFont;

    #[test]
    fn render_latex_and_noerrors_recovery() {
        let font = StubFont::default();
        let snap = render_latex(r"\frac{x+1}{2}", &font, &RenderOptions::default()).unwrap();
        assert!(snap.bounds().width > 0);

        // Unclosed brace produces a strict parse error, which `noerrors` renders as a source box.
        let strict_err = render_latex(r"\frac{1", &font, &RenderOptions::default());
        assert!(matches!(strict_err, Err(Error::Parse { .. })));

        let recovered = render_latex_recover(
            r"\frac{1",
            &font,
            &RenderOptions {
                packages: vec!["noerrors".to_string()],
                ..RenderOptions::default()
            },
        )
        .unwrap();
        assert!(matches!(recovered.error, Some(Error::Parse { .. })));
        assert!(recovered.snapshot.bounds().width > 0);
    }

    #[test]
    fn render_document_advances_equation_counter() {
        let font = StubFont::default();
        let opts = RenderOptions {
            tags: TagMode::All,
            equation_counter: 0,
            ..RenderOptions::default()
        };
        let docs = render_document(
            &[
                ("a = b", Style::Display),
                ("c + d", Style::Text),
                ("e = f", Style::Display),
            ],
            &font,
            &opts,
        );
        assert_eq!(docs.len(), 3);
        let d0 = docs[0].as_ref().unwrap();
        let d1 = docs[1].as_ref().unwrap();
        let d2 = docs[2].as_ref().unwrap();
        assert_eq!(d0.marks()[0].text, "(1)");
        assert!(d1.marks().is_empty());
        assert_eq!(d2.marks()[0].text, "(2)");
    }
}
