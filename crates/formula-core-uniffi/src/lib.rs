//! UniFFI bindings: generates Swift and Kotlin APIs over `formula-core`.
//!
//! The exported types mirror `formula_core::display` one to one. Generate the
//! bindings with `scripts/gen-bindings.sh`.

use std::sync::Arc;

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum MathStyle {
    Text,
    Display,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum DisplayItem {
    /// `(x, y)` is the baseline origin.
    Glyph {
        font: u16,
        glyph_id: u16,
        codepoint: u32,
        x: f32,
        y: f32,
        scale: f32,
        /// `None`: the host's text color.
        color: Option<Color>,
    },
    /// `(x, y)` is the top-left corner.
    Rule {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        /// `None`: the host's text color.
        color: Option<Color>,
    },
    /// A filled outline (nonzero winding), in em.
    Path {
        commands: Vec<PathCommand>,
        /// `None`: the host's text color.
        color: Option<Color>,
    },
}

/// One command of a path.
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum PathCommand {
    MoveTo {
        x: f32,
        y: f32,
    },
    LineTo {
        x: f32,
        y: f32,
    },
    QuadTo {
        x1: f32,
        y1: f32,
        x: f32,
        y: f32,
    },
    CubicTo {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        x: f32,
        y: f32,
    },
    Close,
}

impl From<formula_core::PathCmd> for PathCommand {
    fn from(c: formula_core::PathCmd) -> PathCommand {
        use formula_core::PathCmd as C;
        match c {
            C::MoveTo(x, y) => PathCommand::MoveTo { x, y },
            C::LineTo(x, y) => PathCommand::LineTo { x, y },
            C::QuadTo(x1, y1, x, y) => PathCommand::QuadTo { x1, y1, x, y },
            C::CubicTo(x1, y1, x2, y2, x, y) => PathCommand::CubicTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            },
            C::Close => PathCommand::Close,
        }
    }
}

/// An sRGB color with alpha (255 is opaque), from `\color` and friends.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl From<formula_core::Color> for Color {
    fn from(c: formula_core::Color) -> Color {
        Color {
            r: c.r,
            g: c.g,
            b: c.b,
            a: c.a,
        }
    }
}

/// Lengths in em; origin at the left end of the baseline; y grows downwards.
/// `width` is the advance; the ink spans `[ink_left, ink_right]` horizontally
/// (italic glyphs can overhang the advance), so size views from those.
#[derive(Debug, Clone, uniffi::Record)]
pub struct DisplayList {
    pub version: u32,
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub ink_left: f32,
    pub ink_right: f32,
    pub items: Vec<DisplayItem>,
    /// Equation numbers and tags; their glyphs are among `items`.
    pub tags: Vec<EquationTag>,
    /// `\ref` / `\eqref` areas, for the host to make clickable.
    pub links: Vec<Link>,
}

/// An equation number or `\tag`, already drawn by the items; `(x, y)` is
/// the left end of its baseline.
#[derive(Debug, Clone, uniffi::Record)]
pub struct EquationTag {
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
    /// `render_document`: a `\label` defined twice.
    #[error("label '{label}' multiply defined")]
    DuplicateLabel { label: String },
    /// A package not known, or an option it does not have or a value it
    /// may not take.
    #[error("render options: {message}")]
    Options { message: String },
}

#[uniffi::export]
pub fn ir_version() -> u32 {
    formula_core::IR_VERSION
}

/// The bundled math font (OpenType). Load it (CTFontManager / Typeface) to
/// draw the glyph ids in a display list.
#[uniffi::export]
pub fn bundled_font_data() -> Vec<u8> {
    formula_core::BUNDLED_FONT_DATA.to_vec()
}

/// What to do with a formula wider than `max_width` (MathJax 4's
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
pub enum TagMode {
    /// Only explicit `\tag`s.
    #[default]
    None,
    /// The unstarred amsmath environments.
    Ams,
    /// Also every display without an environment.
    All,
}

#[derive(Debug, Clone, Copy, Default, uniffi::Enum)]
pub enum TagSide {
    #[default]
    Right,
    Left,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct RenderOptions {
    pub style: MathStyle,
    /// Available width in em; `None` for unlimited (only forced breaks such
    /// as `\\` apply). Displays with equation numbers take the whole width.
    #[uniffi(default = None)]
    pub max_width: Option<f32>,
    pub overflow: Overflow,
    pub tags: TagMode,
    pub tag_side: TagSide,
    /// Equations before this formula: the first automatic number is one more.
    #[uniffi(default = 0)]
    pub equation_counter: u32,
    /// Labels defined elsewhere, and what `\ref` shows for them.
    #[uniffi(default)]
    pub labels: std::collections::HashMap<String, String>,
    /// Packages to load beyond the default ones, by MathJax's names
    /// (`"physics"`), as MathJax's `packages`.
    #[uniffi(default)]
    pub packages: Vec<String>,
    /// Packages' options, by package and key (`physics` → `arrowdel` →
    /// `true`), as MathJax's configuration block named after the package.
    #[uniffi(default)]
    pub package_options:
        std::collections::HashMap<String, std::collections::HashMap<String, String>>,
}

/// A piece of an in-line formula, the penalty for breaking the line after it
/// (TeX's scale: 10000 never, -10000 always), the space (em) before the
/// next segment, to keep on the same line and drop at a break, and what to
/// draw at the end of the line, on its baseline, if it breaks there (`\*`
/// shows a `×`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct Segment {
    pub list: DisplayList,
    pub penalty: i32,
    pub glue_after: f32,
    pub pre_break: Option<DisplayList>,
}

fn style(style: MathStyle) -> formula_core::Style {
    match style {
        MathStyle::Text => formula_core::Style::Text,
        MathStyle::Display => formula_core::Style::Display,
    }
}

fn core_options(options: &RenderOptions) -> formula_core::RenderOptions {
    formula_core::RenderOptions {
        style: style(options.style),
        max_width: options.max_width,
        overflow: match options.overflow {
            Overflow::Linebreak => formula_core::Overflow::Linebreak,
            Overflow::Scale => formula_core::Overflow::Scale,
            Overflow::Overflow => formula_core::Overflow::Overflow,
        },
        tags: match options.tags {
            TagMode::None => formula_core::TagMode::None,
            TagMode::Ams => formula_core::TagMode::Ams,
            TagMode::All => formula_core::TagMode::All,
        },
        tag_side: match options.tag_side {
            TagSide::Right => formula_core::TagSide::Right,
            TagSide::Left => formula_core::TagSide::Left,
        },
        equation_counter: options.equation_counter,
        labels: options
            .labels
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        packages: options.packages.clone(),
        package_options: options
            .package_options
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
        formula_core::Error::DuplicateLabel(label) => MathError::DuplicateLabel { label },
        formula_core::Error::Options(message) => MathError::Options { message },
    }
}

/// One formula of [`render_document`]: laid out, or why not.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum DocumentFormula {
    Rendered {
        list: DisplayList,
    },
    /// With the `noerrors` package: the formula has an error, and `list`
    /// shows its source, red on yellow.
    Recovered {
        list: DisplayList,
        message: String,
    },
    Failed {
        message: String,
    },
}

/// A formula of [`render_latex_recover`]: its list, and its error if the
/// `noerrors` package showed its source instead.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RecoveredFormula {
    pub list: DisplayList,
    pub error: Option<MathError>,
}

/// A formula of a document and its style.
#[derive(Debug, Clone, uniffi::Record)]
pub struct DocumentInput {
    pub latex: String,
    pub style: MathStyle,
}

/// Renders formulas in order, as a document: automatic numbers continue from
/// one to the next and `\ref` sees every `\label`, even a later one.
/// `options.style` is not used.
#[uniffi::export]
pub fn render_document(
    formulas: Vec<DocumentInput>,
    options: RenderOptions,
) -> Vec<DocumentFormula> {
    let sources: Vec<(&str, formula_core::Style)> = formulas
        .iter()
        .map(|f| (f.latex.as_str(), style(f.style)))
        .collect();
    formula_core::render_document_recover(
        &sources,
        &formula_core::bundled_font(),
        &core_options(&options),
    )
    .into_iter()
    .map(|r| match r {
        Ok(formula_core::Rendered { list, error: None }) => DocumentFormula::Rendered {
            list: convert(list),
        },
        Ok(formula_core::Rendered {
            list,
            error: Some(e),
        }) => DocumentFormula::Recovered {
            list: convert(list),
            message: e.to_string(),
        },
        Err(e) => DocumentFormula::Failed {
            message: e.to_string(),
        },
    })
    .collect()
}

/// [`render_latex`], and with the `noerrors` package loaded
/// (`options.packages`), a formula with an error is laid out as its
/// source, red on yellow (MathJax's noerrors), and returned with its
/// error.
#[uniffi::export]
pub fn render_latex_recover(
    latex: String,
    options: RenderOptions,
) -> Result<RecoveredFormula, MathError> {
    let rendered = formula_core::render_latex_recover(
        &latex,
        &formula_core::bundled_font(),
        &core_options(&options),
    )
    .map_err(error)?;
    Ok(RecoveredFormula {
        list: convert(rendered.list),
        error: rendered.error.map(error),
    })
}

/// Parses and lays out `latex`; wider than `options.max_width` it is broken
/// into lines or scaled, per `options.overflow`.
#[uniffi::export]
pub fn render_latex(latex: String, options: RenderOptions) -> Result<DisplayList, MathError> {
    formula_core::render_latex(
        &latex,
        &formula_core::bundled_font(),
        &core_options(&options),
    )
    .map(convert)
    .map_err(error)
}

/// Cuts an in-line formula where TeX allows a line break, for the host's
/// text engine to wrap (e.g. one text attachment per segment).
#[uniffi::export]
pub fn render_latex_segments(
    latex: String,
    options: RenderOptions,
) -> Result<Vec<Segment>, MathError> {
    let segments = formula_core::render_latex_segments(
        &latex,
        &formula_core::bundled_font(),
        &core_options(&options),
    )
    .map_err(error)?;
    Ok(segments
        .into_iter()
        .map(|s| Segment {
            list: convert(s.list),
            penalty: s.penalty,
            glue_after: s.glue_after,
            pre_break: s.pre_break.map(convert),
        })
        .collect())
}

fn convert(dl: formula_core::DisplayList) -> DisplayList {
    DisplayList {
        version: dl.version,
        width: dl.width,
        ascent: dl.ascent,
        descent: dl.descent,
        ink_left: dl.ink_left,
        ink_right: dl.ink_right,
        items: dl
            .items
            .into_iter()
            .map(|item| match item {
                formula_core::Item::Glyph(g) => DisplayItem::Glyph {
                    font: g.font,
                    glyph_id: g.glyph_id,
                    codepoint: g.codepoint.into(),
                    x: g.x,
                    y: g.y,
                    scale: g.scale,
                    color: g.color.map(Color::from),
                },
                formula_core::Item::Rule(r) => DisplayItem::Rule {
                    x: r.x,
                    y: r.y,
                    width: r.width,
                    height: r.height,
                    color: r.color.map(Color::from),
                },
                formula_core::Item::Path(p) => DisplayItem::Path {
                    commands: p.commands.into_iter().map(PathCommand::from).collect(),
                    color: p.color.map(Color::from),
                },
            })
            .collect(),
        tags: dl.tags.into_iter().map(tag).collect(),
        links: dl.links.into_iter().map(link).collect(),
    }
}

fn tag(t: formula_core::Tag) -> EquationTag {
    EquationTag {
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
/// `width` is the advance; the ink spans `[ink_left, ink_right]`.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct FormulaMetrics {
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub ink_left: f32,
    pub ink_right: f32,
}

#[uniffi::export]
impl Formula {
    pub fn metrics(&self) -> FormulaMetrics {
        FormulaMetrics {
            width: self.list.width,
            ascent: self.list.ascent,
            descent: self.list.descent,
            ink_left: self.list.ink_left,
            ink_right: self.list.ink_right,
        }
    }

    /// The packed form (`docs/ir.md`, "Packed form"): glyph runs, rules
    /// and paths as little-endian arrays in one buffer.
    pub fn packed(&self) -> Vec<u8> {
        self.packed.to_bytes()
    }

    /// The outlines of the formula's distinct glyphs, packed likewise, for
    /// renderers that cannot draw a glyph by id (Android before API 31).
    pub fn glyph_outlines(&self) -> Vec<u8> {
        formula_core::GlyphOutlines::new(&self.packed, &formula_core::bundled_font()).to_bytes()
    }

    /// Its description for accessibility and copying (the source, white
    /// space collapsed; the whole formula's, for a segment).
    pub fn alt_text(&self) -> String {
        self.alt.clone()
    }

    /// Equation numbers and tags; their glyphs are drawn by the formula.
    pub fn tags(&self) -> Vec<EquationTag> {
        self.list.tags.iter().cloned().map(tag).collect()
    }

    /// `\ref` / `\eqref` areas, for the host to make clickable.
    pub fn links(&self) -> Vec<Link> {
        self.list.links.iter().cloned().map(link).collect()
    }

    /// The display list itself, item by item.
    pub fn display_list(&self) -> DisplayList {
        convert(self.list.clone())
    }
}

/// A piece of an in-line formula, as [`Segment`], held as [`Formula`]s.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FormulaSegment {
    pub formula: Arc<Formula>,
    pub penalty: i32,
    pub glue_after: f32,
    pub pre_break: Option<Arc<Formula>>,
}

/// A formula of [`MathRenderer::formula_recover`]: laid out, and its error
/// if the `noerrors` package showed its source instead.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RecoveredFormulaHandle {
    pub formula: Arc<Formula>,
    pub error: Option<MathError>,
}

/// One formula of [`MathRenderer::document`].
#[derive(Debug, Clone, uniffi::Enum)]
pub enum DocumentEntry {
    Rendered {
        formula: Arc<Formula>,
    },
    /// With `noerrors`: the formula has an error and shows its source.
    Recovered {
        formula: Arc<Formula>,
        message: String,
    },
    Failed {
        message: String,
    },
}

/// The bundled font's vertical metrics in em, positive distances from the
/// baseline.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct FontMetrics {
    pub ascender: f32,
    pub descender: f32,
    pub line_gap: f32,
    pub x_height: f32,
    pub cap_height: f32,
    pub axis_height: f32,
}

#[uniffi::export]
pub fn bundled_font_metrics() -> FontMetrics {
    let m = formula_core::bundled_font().font_metrics();
    FontMetrics {
        ascender: m.ascender,
        descender: m.descender,
        line_gap: m.line_gap,
        x_height: m.x_height,
        cap_height: m.cap_height,
        axis_height: m.axis_height,
    }
}

/// Renders formulas with one set of options, which the host creates and
/// keeps; it holds nothing else, so calls do not depend on each other.
#[derive(Debug, uniffi::Object)]
pub struct MathRenderer {
    options: formula_core::RenderOptions,
}

#[uniffi::export]
impl MathRenderer {
    /// `options.style` is replaced by each call's style.
    #[uniffi::constructor]
    pub fn new(options: RenderOptions) -> Arc<MathRenderer> {
        Arc::new(MathRenderer {
            options: core_options(&options),
        })
    }

    pub fn formula(&self, latex: String, style: MathStyle) -> Result<Arc<Formula>, MathError> {
        let list = formula_core::render_latex(
            &latex,
            &formula_core::bundled_font(),
            &self.with_style(style),
        )
        .map_err(error)?;
        Ok(Formula::new(list, &latex))
    }

    /// [`MathRenderer::formula`], and with the `noerrors` package a
    /// formula with an error is laid out as its source, with its error.
    pub fn formula_recover(
        &self,
        latex: String,
        style: MathStyle,
    ) -> Result<RecoveredFormulaHandle, MathError> {
        let rendered = formula_core::render_latex_recover(
            &latex,
            &formula_core::bundled_font(),
            &self.with_style(style),
        )
        .map_err(error)?;
        Ok(RecoveredFormulaHandle {
            formula: Formula::new(rendered.list, &latex),
            error: rendered.error.map(error),
        })
    }

    /// An in-line formula cut where TeX allows a line break.
    pub fn segments(&self, latex: String) -> Result<Vec<FormulaSegment>, MathError> {
        let segments = formula_core::render_latex_segments(
            &latex,
            &formula_core::bundled_font(),
            &self.with_style(MathStyle::Text),
        )
        .map_err(error)?;
        Ok(segments
            .into_iter()
            .map(|s| FormulaSegment {
                formula: Formula::new(s.list, &latex),
                penalty: s.penalty,
                glue_after: s.glue_after,
                pre_break: s.pre_break.map(|p| Formula::new(p, &latex)),
            })
            .collect())
    }

    /// A page's formulas in order: numbers continue and `\ref` sees every
    /// `\label`, even a later one.
    pub fn document(&self, formulas: Vec<DocumentInput>) -> Vec<DocumentEntry> {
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
            Ok(formula_core::Rendered { list, error: None }) => DocumentEntry::Rendered {
                formula: Formula::new(list, latex),
            },
            Ok(formula_core::Rendered {
                list,
                error: Some(e),
            }) => DocumentEntry::Recovered {
                formula: Formula::new(list, latex),
                message: e.to_string(),
            },
            Err(e) => DocumentEntry::Failed {
                message: e.to_string(),
            },
        })
        .collect()
    }
}

impl MathRenderer {
    fn with_style(&self, s: MathStyle) -> formula_core::RenderOptions {
        formula_core::RenderOptions {
            style: style(s),
            ..self.options.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renderer() -> Arc<MathRenderer> {
        MathRenderer::new(RenderOptions {
            style: MathStyle::Text,
            max_width: None,
            overflow: Overflow::Linebreak,
            tags: TagMode::Ams,
            tag_side: TagSide::Right,
            equation_counter: 0,
            labels: Default::default(),
            packages: vec!["noerrors".into()],
            package_options: Default::default(),
        })
    }

    #[test]
    fn formulas_carry_metrics_packed_form_and_alt_text() {
        let f = renderer()
            .formula(r"\frac{a}{b}".into(), MathStyle::Display)
            .unwrap();
        let m = f.metrics();
        assert!(m.width > 0.0 && m.ascent > 0.0);
        let bytes = f.packed();
        assert_eq!(&bytes[..4], b"FCPL");
        assert_eq!(&f.glyph_outlines()[..4], b"FCGO");
        assert_eq!(f.alt_text(), r"\frac{a}{b}");
        assert_eq!(f.display_list().items.len(), 3);
    }

    #[test]
    fn segments_recovery_and_documents() {
        let r = renderer();
        let segs = r.segments("a+b=c".into()).unwrap();
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].formula.alt_text(), "a+b=c");
        let rec = r.formula_recover(r"\nope".into(), MathStyle::Text).unwrap();
        assert!(rec.error.is_some());
        let doc = r.document(vec![
            DocumentInput {
                latex: r"\begin{equation}x\label{a}\end{equation}".into(),
                style: MathStyle::Display,
            },
            DocumentInput {
                latex: r"\eqref{a}".into(),
                style: MathStyle::Text,
            },
        ]);
        match &doc[0] {
            DocumentEntry::Rendered { formula } => assert_eq!(formula.tags()[0].text, "(1)"),
            other => panic!("{other:?}"),
        }
        match &doc[1] {
            DocumentEntry::Rendered { formula } => assert!(formula.links()[0].defined),
            other => panic!("{other:?}"),
        }
    }
}
