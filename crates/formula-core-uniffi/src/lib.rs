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
pub enum Mode {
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
    #[error("parse error at byte {offset}: {reason}")]
    Parse { reason: String, offset: u64 },
    /// [`Renderer::document`]: a `\label` defined twice.
    #[error("label '{label}' multiply defined")]
    Duplicate { label: String },
    /// A package not known, or an option it does not have or a value it
    /// may not take.
    #[error("render options: {reason}")]
    Options { reason: String },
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
pub enum Numbers {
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
    pub tags: Numbers,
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

fn mode(mode: Mode) -> formula_core::Style {
    match mode {
        Mode::Text => formula_core::Style::Text,
        Mode::Display => formula_core::Style::Display,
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
            Numbers::None => formula_core::TagMode::None,
            Numbers::Ams => formula_core::TagMode::Ams,
            Numbers::All => formula_core::TagMode::All,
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
            reason: message,
            offset: offset as u64,
        },
        formula_core::Error::DuplicateLabel(label) => MathError::Duplicate { label },
        formula_core::Error::Options(reason) => MathError::Options { reason },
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
/// `width` is the advance; the ink spans `[start, end]` horizontally, from
/// left to right (italic glyphs can overhang the advance), so size views
/// from those.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct Metrics {
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub start: f32,
    pub end: f32,
}

#[uniffi::export]
impl Formula {
    pub fn metrics(&self) -> Metrics {
        Metrics {
            width: self.list.width,
            ascent: self.list.ascent,
            descent: self.list.descent,
            start: self.list.ink_left,
            end: self.list.ink_right,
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
    /// space collapsed; the whole formula's, for a piece).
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
/// next piece, to keep on the same line and drop at a break, and what to
/// draw at the end of the line, on its baseline, if it breaks there: the
/// pre-break material of TeX's `\discretionary` (`\*` shows a `×`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct Piece {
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

/// A formula of a document and its mode.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Source {
    pub latex: String,
    pub mode: Mode,
}

/// One formula of [`Renderer::document`]: laid out, or why not.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum Outcome {
    Rendered {
        formula: Arc<Formula>,
    },
    /// With `noerrors`: the formula has an error and shows its source, red
    /// on yellow.
    Recovered {
        formula: Arc<Formula>,
        error: String,
    },
    Failed {
        error: String,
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
    pub fn formula(&self, latex: String, mode: Mode) -> Result<Arc<Formula>, MathError> {
        let list =
            formula_core::render_latex(&latex, &formula_core::bundled_font(), &self.with(mode))
                .map_err(error)?;
        Ok(Formula::new(list, &latex))
    }

    /// [`Renderer::formula`], and with the `noerrors` package loaded
    /// (`options.packages`) a formula with an error is laid out as its
    /// source, red on yellow (MathJax's noerrors), with its error.
    pub fn recover(&self, latex: String, mode: Mode) -> Result<Recovered, MathError> {
        let rendered = formula_core::render_latex_recover(
            &latex,
            &formula_core::bundled_font(),
            &self.with(mode),
        )
        .map_err(error)?;
        Ok(Recovered {
            formula: Formula::new(rendered.list, &latex),
            error: rendered.error.map(error),
        })
    }

    /// An in-line formula cut where TeX allows a line break, for the
    /// host's text engine to wrap (one inline object per piece).
    pub fn pieces(&self, latex: String) -> Result<Vec<Piece>, MathError> {
        let segments = formula_core::render_latex_segments(
            &latex,
            &formula_core::bundled_font(),
            &self.with(Mode::Text),
        )
        .map_err(error)?;
        Ok(segments
            .into_iter()
            .map(|s| Piece {
                formula: Formula::new(s.list, &latex),
                penalty: s.penalty,
                glue: s.glue_after,
                discretionary: s.pre_break.map(|p| Formula::new(p, &latex)),
            })
            .collect())
    }

    /// A page's formulas in order: numbers continue from one to the next
    /// and `\ref` sees every `\label`, even a later one.
    pub fn document(&self, formulas: Vec<Source>) -> Vec<Outcome> {
        let sources: Vec<(&str, formula_core::Style)> = formulas
            .iter()
            .map(|f| (f.latex.as_str(), mode(f.mode)))
            .collect();
        formula_core::render_document_recover(
            &sources,
            &formula_core::bundled_font(),
            &self.options,
        )
        .into_iter()
        .zip(&sources)
        .map(|(r, &(latex, _))| match r {
            Ok(formula_core::Rendered { list, error: None }) => Outcome::Rendered {
                formula: Formula::new(list, latex),
            },
            Ok(formula_core::Rendered {
                list,
                error: Some(e),
            }) => Outcome::Recovered {
                formula: Formula::new(list, latex),
                error: e.to_string(),
            },
            Err(e) => Outcome::Failed {
                error: e.to_string(),
            },
        })
        .collect()
    }
}

impl Renderer {
    fn with(&self, m: Mode) -> formula_core::RenderOptions {
        formula_core::RenderOptions {
            style: mode(m),
            ..self.options.clone()
        }
    }
}

// ============================================================================
// Composition IR v2 & Incremental LiveSession (Swift / Kotlin UniFFI)
// ============================================================================

#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct BoundsItem {
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
}

#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct FlatCmdItem {
    pub op: u8,
    pub slot: u8,
    pub dir_mask: u8,
    pub dashed: u8,
    pub paint_kind: u8,
    pub theme_slot: u8,
    pub fixed_color: u32,
    pub u: i32,
    pub v: i32,
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
    pub thickness: i32,
    pub scale: i32,
    pub codepoint: u32,
    pub src_start: u32,
    pub src_end: u32,
}

#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct StepStatsItem {
    pub cst_rebuilt: u32,
    pub cst_reused: u32,
    pub ir_rebuilt: u32,
    pub ir_reused: u32,
    pub frame_hits: u32,
    pub frame_misses: u32,
    pub cells_computed: u32,
    pub cells_reused: u32,
}

#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct HitOutcomeItem {
    pub utf8_offset: u64,
    pub side: u8,
    pub role: u8,
    pub src_start: u32,
    pub src_len: u32,
    pub distance: i32,
}

#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct CaretBoxItem {
    pub u: i32,
    pub v_base: i32,
    pub ascent: i32,
    pub descent: i32,
    pub scale: i32,
    pub role: u8,
}

#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct RectBoxItem {
    pub u: i32,
    pub v: i32,
    pub width: i32,
    pub extent_v: i32,
}

/// Thread-safe incremental Composition IR v2 session for Swift & Kotlin hosts.
#[derive(Debug, uniffi::Object)]
pub struct LiveSession {
    inner: std::sync::Mutex<formula_core::Session>,
}

#[uniffi::export]
impl LiveSession {
    #[uniffi::constructor]
    pub fn new(disp_mode: bool) -> Arc<LiveSession> {
        let opts = formula_core::SessionOpts {
            mode: if disp_mode {
                formula_core::MathMode::Disp
            } else {
                formula_core::MathMode::Inline
            },
            ..Default::default()
        };
        Arc::new(LiveSession {
            inner: std::sync::Mutex::new(formula_core::Session::new(opts)),
        })
    }

    #[uniffi::constructor]
    pub fn with_source(src: String, disp_mode: bool) -> Arc<LiveSession> {
        let opts = formula_core::SessionOpts {
            mode: if disp_mode {
                formula_core::MathMode::Disp
            } else {
                formula_core::MathMode::Inline
            },
            ..Default::default()
        };
        Arc::new(LiveSession {
            inner: std::sync::Mutex::new(formula_core::Session::with_text(&src, opts)),
        })
    }

    pub fn set_source(&self, src: String) {
        if let Ok(mut s) = self.inner.lock() {
            s.set_source(&src);
        }
    }

    pub fn edit(&self, del_start: u64, del_end: u64, insert_text: String) {
        if let Ok(mut s) = self.inner.lock() {
            s.edit(formula_core::Edit {
                delete: (del_start as usize)..(del_end as usize),
                insert: &insert_text,
            });
        }
    }

    pub fn bounds(&self) -> BoundsItem {
        let s = self.inner.lock().expect("session lock");
        let b = s.snapshot().bounds();
        BoundsItem {
            width: b.width,
            ascent: b.ascent,
            descent: b.descent,
        }
    }

    pub fn stats(&self) -> StepStatsItem {
        let s = self.inner.lock().expect("session lock");
        let st = s.last_stats();
        StepStatsItem {
            cst_rebuilt: st.cst_rebuilt,
            cst_reused: st.cst_reused,
            ir_rebuilt: st.ir_rebuilt,
            ir_reused: st.ir_reused,
            frame_hits: st.frame_hits,
            frame_misses: st.frame_misses,
            cells_computed: st.cells_computed,
            cells_reused: st.cells_reused,
        }
    }

    pub fn tape(&self) -> Vec<FlatCmdItem> {
        let s = self.inner.lock().expect("session lock");
        let t = s.snapshot().emit_tape();
        t.as_slice()
            .iter()
            .map(|cmd| {
                let (paint_kind, theme_slot, fixed_color) = match cmd.ink {
                    formula_core::PaintToken::Inherit => (0u8, 0u8, 0u32),
                    formula_core::PaintToken::Semantic(slot) => (1u8, slot as u8, 0u32),
                    formula_core::PaintToken::FixedSrgb(r, ch_2, b, a) => {
                        (2u8, 0u8, u32::from_be_bytes([r, ch_2, b, a]))
                    }
                };
                FlatCmdItem {
                    op: cmd.op as u8,
                    slot: cmd.slot as u8,
                    dir_mask: cmd.dir_mask,
                    dashed: cmd.dashed,
                    paint_kind,
                    theme_slot,
                    fixed_color,
                    u: cmd.u,
                    v: cmd.v,
                    width: cmd.width,
                    ascent: cmd.ascent,
                    descent: cmd.descent,
                    thickness: cmd.thickness,
                    scale: cmd.scale,
                    codepoint: cmd.codepoint,
                    src_start: cmd.src_start,
                    src_end: cmd.src_end,
                }
            })
            .collect()
    }

    pub fn hit_test(&self, u: i32, v: i32) -> HitOutcomeItem {
        let s = self.inner.lock().expect("session lock");
        let h = s.snapshot().hit_test(u, v);
        HitOutcomeItem {
            utf8_offset: h.utf8_offset as u64,
            side: h.side as u8,
            role: h.role as u8,
            src_start: h.src_start,
            src_len: h.src_len,
            distance: h.distance,
        }
    }

    pub fn caret_rect(&self, utf8_offset: u64, upstream: bool) -> CaretBoxItem {
        let s = self.inner.lock().expect("session lock");
        let side = if upstream {
            formula_core::CaretSide::Upstream
        } else {
            formula_core::CaretSide::Downstream
        };
        let c = s.snapshot().caret_rect(utf8_offset as usize, side);
        CaretBoxItem {
            u: c.u,
            v_base: c.v_base,
            ascent: c.ascent,
            descent: c.descent,
            scale: c.scale,
            role: c.role as u8,
        }
    }

    pub fn selection_rects(&self, start_utf8: u64, end_utf8: u64) -> Vec<RectBoxItem> {
        let s = self.inner.lock().expect("session lock");
        s.snapshot()
            .selection_rects((start_utf8 as usize)..(end_utf8 as usize))
            .into_iter()
            .map(|r| RectBoxItem {
                u: r.u,
                v: r.v,
                width: r.width,
                extent_v: r.extent_v,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_session_uniffi_round_trip() {
        let ls = LiveSession::with_source(r"\frac{a+b}{c+d}".into(), true);
        assert!(ls.bounds().width > 0);
        assert!(ls.tape().len() >= 5);
        ls.edit(6, 7, "x_1".into());
        assert!(ls.stats().frame_hits >= 2);
        let c = ls.caret_rect(6, false);
        assert!(c.scale > 0);
        let h = ls.hit_test(c.u + 1000, c.v_base + 4000);
        assert!(h.utf8_offset <= 20);
        assert!(!ls.selection_rects(6, 9).is_empty());
    }

    fn renderer() -> Arc<Renderer> {
        Renderer::new(Options {
            width: None,
            overflow: Overflow::Linebreak,
            tags: Numbers::Ams,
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
            .formula(r"\frac{a}{b}".into(), Mode::Display)
            .unwrap();
        let m = f.metrics();
        assert!(m.width > 0.0 && m.ascent > 0.0);
        assert!(m.end > m.start);
        assert_eq!(&f.packed()[..4], b"FCPL");
        assert_eq!(&f.outlines()[..4], b"FCGO");
        assert_eq!(f.alt(), r"\frac{a}{b}");
        assert!(metrics().axis > 0.0);
        assert!(!font().is_empty());
    }

    #[test]
    fn pieces_recovery_and_documents() {
        let r = renderer();
        let segs = r.pieces("a+b=c".into()).unwrap();
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].formula.alt(), "a+b=c");
        assert_eq!(segs[2].penalty, 10000);
        let rec = r.recover(r"\nope".into(), Mode::Text).unwrap();
        assert!(rec.error.is_some());
        let doc = r.document(vec![
            Source {
                latex: r"\begin{equation}x\label{a}\end{equation}".into(),
                mode: Mode::Display,
            },
            Source {
                latex: r"\eqref{a}".into(),
                mode: Mode::Text,
            },
        ]);
        match &doc[0] {
            Outcome::Rendered { formula } => assert_eq!(formula.tags()[0].text, "(1)"),
            other => panic!("{other:?}"),
        }
        match &doc[1] {
            Outcome::Rendered { formula } => assert!(formula.links()[0].defined),
            other => panic!("{other:?}"),
        }
    }
}
