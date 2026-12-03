//! UniFFI bindings: generates Swift and Kotlin APIs over `formula-core`.
//!
//! A [`Renderer`] holds options and lays out immutable [`Formula`] snapshots,
//! while [`Session`] drives sub-millisecond incremental TeX editing and
//! interactive spatial queries (`hit`, `caret`, `selection`). Hosts read
//! binary command tapes (`FCTP`) and deduplicated glyph outlines (`FCGO`)
//! documented in `docs/ir.md`. Generate bindings with `scripts/gen-bindings.sh`.

use std::collections::HashMap;
use std::sync::Arc;

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum Mode {
    Text,
    Display,
}

/// An equation number or `\tag`, already drawn by the formula; `(x, y)` is
/// the left end of its baseline (`y` grows downwards).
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

/// A `\ref` or `\eqref` area; `(x, y)` is its top-left corner (`y` downwards).
/// `defined` is false for an unknown label, shown as `???`.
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

/// Format version of the Composition IR and its binary `FCTP` / `FCGO` buffers.
#[uniffi::export]
pub fn version() -> u32 {
    formula_core::IR_VERSION
}

/// The bundled math font (OpenType). Load it (CTFontManager / Typeface) to
/// draw the `shape_id`s in a formula's command tape.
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

fn session_mode(m: Mode) -> formula_core::MathMode {
    match m {
        Mode::Text => formula_core::MathMode::Inline,
        Mode::Display => formula_core::MathMode::Disp,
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

fn tag_from_mark(m: &formula_core::EqMark) -> Tag {
    Tag {
        text: m.text.clone(),
        number: m.number,
        reference: m.reference.clone(),
        label: m.label.clone(),
        x: formula_core::em_to_f32(m.u),
        y: -formula_core::em_to_f32(m.v),
        width: formula_core::em_to_f32(m.width),
    }
}

fn link_from_area(l: &formula_core::LinkArea) -> Link {
    Link {
        label: l.label.clone(),
        defined: l.defined,
        x: formula_core::em_to_f32(l.u),
        y: -formula_core::em_to_f32(formula_core::em_add(l.v, l.ascent)),
        width: formula_core::em_to_f32(l.width),
        height: formula_core::em_to_f32(formula_core::em_add(l.ascent, l.descent)),
    }
}

/// A laid-out formula held on the Rust side: wrappers read its metrics and its
/// binary command tape (`FCTP`) in one buffer rather than copying item by item.
#[derive(Debug, uniffi::Object)]
pub struct Formula {
    snapshot: formula_core::Snapshot,
    tape: formula_core::RenderTape,
    alt: String,
}

impl Formula {
    fn new(snapshot: formula_core::Snapshot, latex: &str) -> Arc<Formula> {
        let tape = snapshot.emit_tape();
        Arc::new(Formula {
            snapshot,
            tape,
            alt: formula_core::alt_text(latex),
        })
    }
}

/// Lengths in em; origin at the left end of the baseline.
/// `width` is the advance; the ink spans `[start, end]` horizontally, from
/// left to right (italic shapes can overhang the advance), so size views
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
        let b = self.snapshot.bounds();
        Metrics {
            width: formula_core::em_to_f32(b.width),
            ascent: formula_core::em_to_f32(b.ascent),
            descent: formula_core::em_to_f32(b.descent),
            start: formula_core::em_to_f32(self.snapshot.ink_start()),
            end: formula_core::em_to_f32(self.snapshot.ink_end()),
        }
    }

    /// Binary command tape (`FCTP`, `docs/ir.md`): flat commands, contour steps,
    /// equation marks, and link areas in one 4-byte-aligned little-endian buffer.
    pub fn tape(&self) -> Vec<u8> {
        self.tape.encode_tape()
    }

    /// Deduplicated vector outlines (`FCGO`, `docs/ir.md`) of the formula's
    /// distinct `shape_id`s, for renderers that draw paths rather than glyph indices.
    pub fn outlines(&self) -> Vec<u8> {
        self.tape.encode_outlines(&formula_core::bundled_font())
    }

    /// Accessibility / copy description (source with whitespace collapsed).
    pub fn alt(&self) -> String {
        self.alt.clone()
    }

    /// Equation numbers and tags; their characters are drawn by the tape.
    pub fn tags(&self) -> Vec<Tag> {
        self.snapshot.marks().iter().map(tag_from_mark).collect()
    }

    /// `\ref` / `\eqref` hit areas for interactive navigation.
    pub fn links(&self) -> Vec<Link> {
        self.snapshot.links().iter().map(link_from_area).collect()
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
        let snap =
            formula_core::render_latex(&latex, &formula_core::bundled_font(), &self.with(mode))
                .map_err(error)?;
        Ok(Formula::new(snap, &latex))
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
            formula: Formula::new(rendered.snapshot, &latex),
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
                formula: Formula::new(s.snapshot, &latex),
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
            Ok(formula_core::Rendered {
                snapshot,
                error: None,
            }) => Outcome::Rendered {
                formula: Formula::new(snapshot, latex),
            },
            Ok(formula_core::Rendered {
                snapshot,
                error: Some(e),
            }) => Outcome::Recovered {
                formula: Formula::new(snapshot, latex),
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
// Incremental Session & Spatial Queries (Swift / Kotlin UniFFI)
// ============================================================================

/// Fixed-point 16.16 `EmUnit` bounds (`1 em == 65536`, `u` right, `v` up).
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct Bounds {
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
    pub ink_start: i32,
    pub ink_end: i32,
}

/// Decoded flat tape command in 16.16 `EmUnit` (`u` right, `v` up).
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct Command {
    pub op: u8,
    pub slot: u8,
    pub dir_mask: u8,
    pub dashed: u8,
    pub paint_kind: u8,
    pub theme_slot: u8,
    pub shape_id: u16,
    pub fixed_color: u32,
    pub u: i32,
    pub v: i32,
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
    pub thickness: i32,
    pub scale: i32,
    pub codepoint: u32,
    pub step_start: u32,
    pub step_count: u32,
    pub src_start: u32,
    pub src_end: u32,
}

/// Incremental pipeline reuse counters from the most recent compile or `edit`.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct Stats {
    pub cst_rebuilt: u32,
    pub cst_reused: u32,
    pub ir_rebuilt: u32,
    pub ir_reused: u32,
    pub frame_hits: u32,
    pub frame_misses: u32,
    pub cells_computed: u32,
    pub cells_reused: u32,
}

/// Result of `Session::hit` (`u` right, `v` up in `EmUnit`).
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct Hit {
    pub utf8_offset: u64,
    pub side: u8,
    pub role: u8,
    pub src_start: u32,
    pub src_len: u32,
    pub distance: i32,
}

/// Scaled caret geometry returned by `Session::caret` (`u` right, `v` up in `EmUnit`).
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct Caret {
    pub u: i32,
    pub v_base: i32,
    pub ascent: i32,
    pub descent: i32,
    pub scale: i32,
    pub role: u8,
}

/// Highlight box returned by `Session::selection` (`[u, u + width] × [v, v + extent_v]`).
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct Rect {
    pub u: i32,
    pub v: i32,
    pub width: i32,
    pub extent_v: i32,
}

/// Thread-safe incremental Composition IR session for Swift & Kotlin hosts.
#[derive(Debug, uniffi::Object)]
pub struct Session {
    inner: std::sync::Mutex<formula_core::Session>,
}

#[uniffi::export]
impl Session {
    #[uniffi::constructor]
    pub fn new(mode: Mode) -> Arc<Session> {
        let opts = formula_core::SessionOpts {
            mode: session_mode(mode),
            ..Default::default()
        };
        Arc::new(Session {
            inner: std::sync::Mutex::new(formula_core::Session::new(opts)),
        })
    }

    #[uniffi::constructor]
    pub fn source(latex: String, mode: Mode) -> Arc<Session> {
        let opts = formula_core::SessionOpts {
            mode: session_mode(mode),
            ..Default::default()
        };
        Arc::new(Session {
            inner: std::sync::Mutex::new(formula_core::Session::with_text(&latex, opts)),
        })
    }

    pub fn reset(&self, latex: String) {
        if let Ok(mut s) = self.inner.lock() {
            s.set_source(&latex);
        }
    }

    pub fn edit(&self, start: u64, end: u64, text: String) {
        if let Ok(mut s) = self.inner.lock() {
            s.edit(formula_core::Edit {
                delete: (start as usize)..(end as usize),
                insert: &text,
            });
        }
    }

    pub fn bounds(&self) -> Bounds {
        let s = self.inner.lock().expect("session lock");
        let snap = s.snapshot();
        let b = snap.bounds();
        Bounds {
            width: b.width,
            ascent: b.ascent,
            descent: b.descent,
            ink_start: snap.ink_start(),
            ink_end: snap.ink_end(),
        }
    }

    pub fn stats(&self) -> Stats {
        let s = self.inner.lock().expect("session lock");
        let st = s.last_stats();
        Stats {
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

    pub fn tape(&self) -> Vec<u8> {
        let s = self.inner.lock().expect("session lock");
        s.snapshot().encode_tape()
    }

    pub fn outlines(&self) -> Vec<u8> {
        let s = self.inner.lock().expect("session lock");
        s.snapshot().encode_outlines(s.font())
    }

    pub fn commands(&self) -> Vec<Command> {
        let s = self.inner.lock().expect("session lock");
        let t = s.snapshot().emit_tape();
        t.as_slice()
            .iter()
            .map(|cmd| {
                let (paint_kind, theme_slot, fixed_color) = match cmd.ink {
                    formula_core::PaintToken::Inherit => (0u8, 0u8, 0u32),
                    formula_core::PaintToken::Semantic(slot) => {
                        let (r, c2, b, a) = slot.default_channels();
                        (1u8, slot as u8, u32::from_be_bytes([r, c2, b, a]))
                    }
                    formula_core::PaintToken::FixedSrgb(r, c2, b, a) => {
                        (2u8, 0u8, u32::from_be_bytes([r, c2, b, a]))
                    }
                };
                Command {
                    op: cmd.op as u8,
                    slot: cmd.slot as u8,
                    dir_mask: cmd.dir_mask,
                    dashed: cmd.dashed,
                    paint_kind,
                    theme_slot,
                    shape_id: cmd.shape_id,
                    fixed_color,
                    u: cmd.u,
                    v: cmd.v,
                    width: cmd.width,
                    ascent: cmd.ascent,
                    descent: cmd.descent,
                    thickness: cmd.thickness,
                    scale: cmd.scale,
                    codepoint: cmd.codepoint,
                    step_start: cmd.step_start,
                    step_count: cmd.step_count,
                    src_start: cmd.src_start,
                    src_end: cmd.src_end,
                }
            })
            .collect()
    }

    pub fn hit(&self, u: i32, v: i32) -> Hit {
        let s = self.inner.lock().expect("session lock");
        let h = s.snapshot().hit_test(u, v);
        Hit {
            utf8_offset: h.utf8_offset as u64,
            side: h.side as u8,
            role: h.role as u8,
            src_start: h.src_start,
            src_len: h.src_len,
            distance: h.distance,
        }
    }

    pub fn caret(&self, offset: u64, upstream: bool) -> Caret {
        let s = self.inner.lock().expect("session lock");
        let side = if upstream {
            formula_core::CaretSide::Upstream
        } else {
            formula_core::CaretSide::Downstream
        };
        let c = s.snapshot().caret_rect(offset as usize, side);
        Caret {
            u: c.u,
            v_base: c.v_base,
            ascent: c.ascent,
            descent: c.descent,
            scale: c.scale,
            role: c.role as u8,
        }
    }

    pub fn selection(&self, start: u64, end: u64) -> Vec<Rect> {
        let s = self.inner.lock().expect("session lock");
        s.snapshot()
            .selection_rects((start as usize)..(end as usize))
            .into_iter()
            .map(|r| Rect {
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
    fn session_uniffi_round_trip() {
        let s = Session::source(r"\frac{a+b}{c+d}".into(), Mode::Display);
        let b = s.bounds();
        assert!(b.width > 0 && b.ink_end >= b.width);
        assert_eq!(&s.tape()[..4], b"FCTP");
        assert_eq!(&s.outlines()[..4], b"FCGO");
        assert!(s.commands().len() >= 5);
        s.edit(6, 7, "x_1".into());
        assert!(s.stats().frame_hits >= 2);
        let c = s.caret(6, false);
        assert!(c.scale > 0);
        let h = s.hit(c.u + 1000, c.v_base + 4000);
        assert!(h.utf8_offset <= 20);
        assert!(!s.selection(6, 9).is_empty());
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
    fn formulas_carry_metrics_tape_outlines_and_alt_text() {
        let f = renderer()
            .formula(r"\frac{a}{b}".into(), Mode::Display)
            .unwrap();
        let m = f.metrics();
        assert!(m.width > 0.0 && m.ascent > 0.0);
        assert!(m.end > m.start);
        assert_eq!(&f.tape()[..4], b"FCTP");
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
