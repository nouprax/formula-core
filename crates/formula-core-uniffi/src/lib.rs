//! UniFFI bindings: generates Swift and Kotlin APIs over `formula-core`.
//!
//! The exported types mirror `formula_core::display` one to one. Generate the
//! bindings with `scripts/gen-bindings.sh`.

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
        tags: dl
            .tags
            .into_iter()
            .map(|t| EquationTag {
                text: t.text,
                number: t.number,
                reference: t.reference,
                label: t.label,
                x: t.x,
                y: t.y,
                width: t.width,
            })
            .collect(),
        links: dl
            .links
            .into_iter()
            .map(|l| Link {
                label: l.label,
                defined: l.defined,
                x: l.x,
                y: l.y,
                width: l.width,
                height: l.height,
            })
            .collect(),
    }
}
