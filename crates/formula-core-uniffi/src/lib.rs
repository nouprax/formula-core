//! UniFFI bindings: generates Swift and Kotlin APIs over `formula-core`.
//!
//! A [`Renderer`] holds the options and lays out [`Formula`]s, which
//! wrappers read through their metrics and their packed form (`docs/ir.md`,
//! "Packed form"). Public names are single words where one says it, since
//! UniFFI turns Rust's snake_case into the camelCase that Swift and Kotlin
//! show. Generate the bindings with `scripts/gen-bindings.sh`.

use std::collections::HashMap;
use std::sync::Arc;

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum Style {
    Text,
    Display,
}

/// An equation number or `\tag`, already drawn by the formula; `(x, y)` is
/// the left end of its baseline.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Tag {
    /// As shown, e.g. `(3)`.
    pub text: String,
    /// The automatic number, or `None` for a `\tag`.
    pub number: Option<u32>,
    /// As `\ref` shows it, e.g. `3`.
    pub reference: String,
    pub label: Option<String>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
}

/// A `\ref` or `\eqref` area; `(x, y)` is its top-left corner. `defined` is
/// false for an unknown label, shown as `???`.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Link {
    pub label: String,
    pub defined: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, thiserror::Error, uniffi::Error)]
pub enum MathError {
    #[error("parse error at byte {offset}: {message}")]
    Parse { message: String, offset: u64 },
    /// [`Renderer::document`]: a `\label` defined twice.
    #[error("label '{label}' multiply defined")]
    Duplicate { label: String },
    /// A package not known, or an option it does not have or a value it
    /// may not take.
    #[error("render options: {message}")]
    Options { message: String },
}

/// The version of the display list and of its packed form.
#[uniffi::export]
pub fn version() -> u32 {
    formula_core::IR_VERSION
}

/// The bundled math font (OpenType). Load it (CTFontManager / Typeface) to
/// draw the glyph ids of a formula's packed form.
#[uniffi::export]
pub fn font() -> Vec<u8> {
    formula_core::BUNDLED_FONT_DATA.to_vec()
}

/// The bundled font's vertical metrics in em, positive distances from the
/// baseline: `ex` is the x-height, `cap` the height of capitals and `axis`
/// the math axis (where fraction bars sit).
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct FontMetrics {
    pub ascender: f32,
    pub descender: f32,
    pub gap: f32,
    pub ex: f32,
    pub cap: f32,
    pub axis: f32,
}

/// The bundled font's [`FontMetrics`].
#[uniffi::export]
pub fn metrics() -> FontMetrics {
    let m = formula_core::bundled_font().font_metrics();
    FontMetrics {
        ascender: m.ascender,
        descender: m.descender,
        gap: m.line_gap,
        ex: m.x_height,
        cap: m.cap_height,
        axis: m.axis_height,
    }
}

/// What to do with a formula wider than [`Options::width`] (MathJax 4's
/// `displayOverflow`).
#[derive(Debug, Clone, Copy, Default, uniffi::Enum)]
pub enum Overflow {
    /// Break it into lines (TeXbook chapter 19).
    #[default]
    Linebreak,
    /// Scale it down to fit.
    Scale,
    /// Leave it as it is (the host may scroll it).
    Overflow,
}

/// Which displays get automatic equation numbers (MathJax's `tags`).
#[derive(Debug, Clone, Copy, Default, uniffi::Enum)]
pub enum Numbering {
    /// Only explicit `\tag`s.
    #[default]
    None,
    /// The unstarred amsmath environments.
    Ams,
    /// Also every display without an environment.
    All,
}

/// The side equation numbers go on (MathJax's `tagSide`).
#[derive(Debug, Clone, Copy, Default, uniffi::Enum)]
pub enum Side {
    #[default]
    Right,
    Left,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Options {
    /// Available width in em; `None` for unlimited (only forced breaks such
    /// as `\\` apply). Displays with equation numbers take the whole width.
    #[uniffi(default = None)]
    pub width: Option<f32>,
    pub overflow: Overflow,
    pub tags: Numbering,
    pub side: Side,
    /// Equations before the first formula: its first automatic number is
    /// one more.
    #[uniffi(default = 0)]
    pub counter: u32,
    /// Labels defined elsewhere, and what `\ref` shows for them.
    #[uniffi(default)]
    pub labels: HashMap<String, String>,
    /// Packages to load beyond the default ones, by MathJax's names
    /// (`"physics"`), as MathJax's `packages`.
    #[uniffi(default)]
    pub packages: Vec<String>,
    /// Packages' options, by package and key (`physics` → `arrowdel` →
    /// `true`), as MathJax's configuration block named after the package.
    #[uniffi(default)]
    pub config: HashMap<String, HashMap<String, String>>,
}

fn style(style: Style) -> formula_core::Style {
    match style {
        Style::Text => formula_core::Style::Text,
        Style::Display => formula_core::Style::Display,
    }
}

fn core_options(options: &Options) -> formula_core::RenderOptions {
    formula_core::RenderOptions {
        style: formula_core::Style::Text,
        max_width: options.width,
        overflow: match options.overflow {
            Overflow::Linebreak => formula_core::Overflow::Linebreak,
            Overflow::Scale => formula_core::Overflow::Scale,
            Overflow::Overflow => formula_core::Overflow::Overflow,
        },
        tags: match options.tags {
            Numbering::None => formula_core::TagMode::None,
            Numbering::Ams => formula_core::TagMode::Ams,
            Numbering::All => formula_core::TagMode::All,
        },
        tag_side: match options.side {
            Side::Right => formula_core::TagSide::Right,
            Side::Left => formula_core::TagSide::Left,
        },
        equation_counter: options.counter,
        labels: options
            .labels
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        packages: options.packages.clone(),
        package_options: options
            .config
            .iter()
            .map(|(p, o)| {
                (
                    p.clone(),
                    o.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                )
            })
            .collect(),
    }
}

fn error(e: formula_core::Error) -> MathError {
    match e {
        formula_core::Error::Parse { message, offset } => MathError::Parse {
            message,
            offset: offset as u64,
        },
        formula_core::Error::DuplicateLabel(label) => MathError::Duplicate { label },
        formula_core::Error::Options(message) => MathError::Options { message },
    }
}

fn tag(t: formula_core::Tag) -> Tag {
    Tag {
        text: t.text,
        number: t.number,
        reference: t.reference,
        label: t.label,
        x: t.x,
        y: t.y,
        width: t.width,
    }
}

fn link(l: formula_core::Link) -> Link {
    Link {
        label: l.label,
        defined: l.defined,
        x: l.x,
        y: l.y,
        width: l.width,
        height: l.height,
    }
}

/// A laid-out formula, held on the Rust side: wrappers read its metrics
/// and its packed form (one byte buffer) instead of copying it item by
/// item.
#[derive(Debug, uniffi::Object)]
pub struct Formula {
    list: formula_core::DisplayList,
    packed: formula_core::PackedList,
    alt: String,
}

impl Formula {
    fn new(list: formula_core::DisplayList, latex: &str) -> Arc<Formula> {
        let packed = formula_core::PackedList::new(&list);
        Arc::new(Formula {
            list,
            packed,
            alt: formula_core::alt_text(latex),
        })
    }
}

/// Lengths in em; origin at the left end of the baseline; y grows downwards.
/// `width` is the advance; the ink spans `[left, right]` horizontally
/// (italic glyphs can overhang the advance), so size views from those.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct Metrics {
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub left: f32,
    pub right: f32,
}

#[uniffi::export]
impl Formula {
    pub fn metrics(&self) -> Metrics {
        Metrics {
            width: self.list.width,
            ascent: self.list.ascent,
            descent: self.list.descent,
            left: self.list.ink_left,
            right: self.list.ink_right,
        }
    }

    /// The packed form (`docs/ir.md`, "Packed form"): glyph runs, rules
    /// and paths as little-endian arrays in one buffer.
    pub fn packed(&self) -> Vec<u8> {
        self.packed.to_bytes()
    }

    /// The outlines of the formula's distinct glyphs, packed likewise, for
    /// renderers that cannot draw a glyph by id (Android before API 31).
    pub fn outlines(&self) -> Vec<u8> {
        formula_core::GlyphOutlines::new(&self.packed, &formula_core::bundled_font()).to_bytes()
    }

    /// Its description for accessibility and copying (the source, white
    /// space collapsed; the whole formula's, for a segment).
    pub fn alt(&self) -> String {
        self.alt.clone()
    }

    /// Equation numbers and tags; their glyphs are drawn by the formula.
    pub fn tags(&self) -> Vec<Tag> {
        self.list.tags.iter().cloned().map(tag).collect()
    }

    /// `\ref` / `\eqref` areas, for the host to make clickable.
    pub fn links(&self) -> Vec<Link> {
        self.list.links.iter().cloned().map(link).collect()
    }
}

/// A piece of an in-line formula, the penalty for breaking the line after it
/// (TeX's scale: 10000 never, -10000 always), the space (em) before the
/// next segment, to keep on the same line and drop at a break, and what to
/// draw at the end of the line, on its baseline, if it breaks there: the
/// pre-break material of TeX's `\discretionary` (`\*` shows a `×`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct Segment {
    pub formula: Arc<Formula>,
    pub penalty: i32,
    pub glue: f32,
    pub discretionary: Option<Arc<Formula>>,
}

/// A formula of [`Renderer::recover`]: laid out, and its error if the
/// `noerrors` package showed its source instead.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Recovered {
    pub formula: Arc<Formula>,
    pub error: Option<MathError>,
}

/// A formula of a document and its style.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Source {
    pub latex: String,
    pub style: Style,
}

/// One formula of [`Renderer::document`]: laid out, or why not.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum Entry {
    Rendered {
        formula: Arc<Formula>,
    },
    /// With `noerrors`: the formula has an error and shows its source, red
    /// on yellow.
    Recovered {
        formula: Arc<Formula>,
        message: String,
    },
    Failed {
        message: String,
    },
}

/// Renders formulas with one set of options, which the host creates and
/// keeps; it holds nothing else, so calls do not depend on each other.
#[derive(Debug, uniffi::Object)]
pub struct Renderer {
    options: formula_core::RenderOptions,
}

#[uniffi::export]
impl Renderer {
    #[uniffi::constructor]
    pub fn new(options: Options) -> Arc<Renderer> {
        Arc::new(Renderer {
            options: core_options(&options),
        })
    }

    /// Parses and lays out `latex`; wider than `options.width` it is
    /// broken into lines or scaled, per `options.overflow`.
    pub fn formula(&self, latex: String, style: Style) -> Result<Arc<Formula>, MathError> {
        let list =
            formula_core::render_latex(&latex, &formula_core::bundled_font(), &self.with(style))
                .map_err(error)?;
        Ok(Formula::new(list, &latex))
    }

    /// [`Renderer::formula`], and with the `noerrors` package loaded
    /// (`options.packages`) a formula with an error is laid out as its
    /// source, red on yellow (MathJax's noerrors), with its error.
    pub fn recover(&self, latex: String, style: Style) -> Result<Recovered, MathError> {
        let rendered = formula_core::render_latex_recover(
            &latex,
            &formula_core::bundled_font(),
            &self.with(style),
        )
        .map_err(error)?;
        Ok(Recovered {
            formula: Formula::new(rendered.list, &latex),
            error: rendered.error.map(error),
        })
    }

    /// An in-line formula cut where TeX allows a line break, for the
    /// host's text engine to wrap (one inline object per segment).
    pub fn segments(&self, latex: String) -> Result<Vec<Segment>, MathError> {
        let segments = formula_core::render_latex_segments(
            &latex,
            &formula_core::bundled_font(),
            &self.with(Style::Text),
        )
        .map_err(error)?;
        Ok(segments
            .into_iter()
            .map(|s| Segment {
                formula: Formula::new(s.list, &latex),
                penalty: s.penalty,
                glue: s.glue_after,
                discretionary: s.pre_break.map(|p| Formula::new(p, &latex)),
            })
            .collect())
    }

    /// A page's formulas in order: numbers continue from one to the next
    /// and `\ref` sees every `\label`, even a later one.
    pub fn document(&self, formulas: Vec<Source>) -> Vec<Entry> {
        let sources: Vec<(&str, formula_core::Style)> = formulas
            .iter()
            .map(|f| (f.latex.as_str(), style(f.style)))
            .collect();
        formula_core::render_document_recover(
            &sources,
            &formula_core::bundled_font(),
            &self.options,
        )
        .into_iter()
        .zip(&sources)
        .map(|(r, &(latex, _))| match r {
            Ok(formula_core::Rendered { list, error: None }) => Entry::Rendered {
                formula: Formula::new(list, latex),
            },
            Ok(formula_core::Rendered {
                list,
                error: Some(e),
            }) => Entry::Recovered {
                formula: Formula::new(list, latex),
                message: e.to_string(),
            },
            Err(e) => Entry::Failed {
                message: e.to_string(),
            },
        })
        .collect()
    }
}

impl Renderer {
    fn with(&self, s: Style) -> formula_core::RenderOptions {
        formula_core::RenderOptions {
            style: style(s),
            ..self.options.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renderer() -> Arc<Renderer> {
        Renderer::new(Options {
            width: None,
            overflow: Overflow::Linebreak,
            tags: Numbering::Ams,
            side: Side::Right,
            counter: 0,
            labels: Default::default(),
            packages: vec!["noerrors".into()],
            config: Default::default(),
        })
    }

    #[test]
    fn formulas_carry_metrics_packed_form_and_alt_text() {
        let f = renderer()
            .formula(r"\frac{a}{b}".into(), Style::Display)
            .unwrap();
        let m = f.metrics();
        assert!(m.width > 0.0 && m.ascent > 0.0);
        assert!(m.right > m.left);
        assert_eq!(&f.packed()[..4], b"FCPL");
        assert_eq!(&f.outlines()[..4], b"FCGO");
        assert_eq!(f.alt(), r"\frac{a}{b}");
        assert!(metrics().axis > 0.0);
        assert!(!font().is_empty());
    }

    #[test]
    fn segments_recovery_and_documents() {
        let r = renderer();
        let segs = r.segments("a+b=c".into()).unwrap();
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].formula.alt(), "a+b=c");
        assert_eq!(segs[2].penalty, 10000);
        let rec = r.recover(r"\nope".into(), Style::Text).unwrap();
        assert!(rec.error.is_some());
        let doc = r.document(vec![
            Source {
                latex: r"\begin{equation}x\label{a}\end{equation}".into(),
                style: Style::Display,
            },
            Source {
                latex: r"\eqref{a}".into(),
                style: Style::Text,
            },
        ]);
        match &doc[0] {
            Entry::Rendered { formula } => assert_eq!(formula.tags()[0].text, "(1)"),
            other => panic!("{other:?}"),
        }
        match &doc[1] {
            Entry::Rendered { formula } => assert!(formula.links()[0].defined),
            other => panic!("{other:?}"),
        }
    }
}
