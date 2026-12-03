//! WebAssembly entry points. Layout and incremental editing run in WASM;
//! the JavaScript/TypeScript side only paints from binary `FCTP` / `FCGO` buffers.
//!
//! [`Renderer`] holds options and lays out immutable [`Formula`]s, while
//! [`Session`] drives sub-millisecond incremental TeX editing and interactive
//! spatial queries (`hit`, `caret`, `selection`).

use serde_json::Value;
use wasm_bindgen::prelude::*;

fn js_error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// Render options from JSON, every field optional: `{"overflow":
/// "linebreak" | "scale" | "overflow", "tags": "none" | "ams" | "all",
/// "side": "right" | "left", "counter": 0, "labels": {"name": "reference",
/// ...}, "packages": ["physics"], "physics": {"arrowdel": true}, ...}`.
fn parse_options(json: Option<String>) -> Result<formula_core::RenderOptions, JsError> {
    let mut options = formula_core::RenderOptions::default();
    let Some(json) = json else {
        return Ok(options);
    };
    let value: Value = serde_json::from_str(&json).map_err(js_error)?;
    let field = |name: &str| value.get(name).filter(|v| !v.is_null());
    if let Some(overflow) = field("overflow") {
        options.overflow = match overflow.as_str() {
            Some("linebreak") => formula_core::Overflow::Linebreak,
            Some("scale") => formula_core::Overflow::Scale,
            Some("overflow") => formula_core::Overflow::Overflow,
            _ => return Err(JsError::new(&format!("unknown overflow {overflow}"))),
        };
    }
    if let Some(tags) = field("tags") {
        options.tags = match tags.as_str() {
            Some("none") => formula_core::TagMode::None,
            Some("ams") => formula_core::TagMode::Ams,
            Some("all") => formula_core::TagMode::All,
            _ => return Err(JsError::new(&format!("unknown tags {tags}"))),
        };
    }
    if let Some(side) = field("side") {
        options.tag_side = match side.as_str() {
            Some("right") => formula_core::TagSide::Right,
            Some("left") => formula_core::TagSide::Left,
            _ => return Err(JsError::new(&format!("unknown side {side}"))),
        };
    }
    if let Some(counter) = field("counter") {
        options.equation_counter = counter
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| JsError::new("counter must be a whole number"))?;
    }
    if let Some(packages) = field("packages") {
        let packages = packages
            .as_array()
            .ok_or_else(|| JsError::new("packages must be an array"))?;
        for package in packages {
            let name = package
                .as_str()
                .ok_or_else(|| JsError::new("package names must be strings"))?;
            options.packages.push(name.to_string());
        }
    }
    const KNOWN: [&str; 6] = ["overflow", "tags", "side", "counter", "labels", "packages"];
    if let Some(object) = value.as_object() {
        for (name, block) in object {
            let Some(block) = block
                .as_object()
                .filter(|_| !KNOWN.contains(&name.as_str()))
            else {
                continue;
            };
            let values = options.package_options.entry(name.clone()).or_default();
            fn add(
                values: &mut std::collections::BTreeMap<String, String>,
                key: String,
                v: &Value,
            ) {
                match v {
                    Value::String(s) => {
                        values.insert(key, s.clone());
                    }
                    Value::Object(object) => {
                        for (k, v) in object {
                            add(values, format!("{key}.{k}"), v);
                        }
                    }
                    other => {
                        values.insert(key, other.to_string());
                    }
                }
            }
            for (key, v) in block {
                add(values, key.clone(), v);
            }
        }
    }
    if let Some(labels) = field("labels") {
        let labels = labels
            .as_object()
            .ok_or_else(|| JsError::new("labels must be an object"))?;
        for (name, reference) in labels {
            let reference = reference
                .as_str()
                .ok_or_else(|| JsError::new("label references must be strings"))?;
            options.labels.insert(name.clone(), reference.to_string());
        }
    }
    Ok(options)
}

/// Format version of the Composition IR and its binary `FCTP` / `FCGO` buffers.
#[wasm_bindgen]
pub fn version() -> u32 {
    formula_core::IR_VERSION
}

/// The bundled math font (OpenType), e.g. for `new FontFace(...)`.
#[wasm_bindgen]
pub fn font() -> Vec<u8> {
    formula_core::BUNDLED_FONT_DATA.to_vec()
}

/// The bundled font's vertical metrics in em, positive distances from the
/// baseline, as JSON: `{"ascender", "descender", "gap", "ex", "cap", "axis"}`.
#[wasm_bindgen]
pub fn metrics() -> String {
    let m = formula_core::bundled_font().font_metrics();
    serde_json::json!({
        "ascender": m.ascender,
        "descender": m.descender,
        "gap": m.line_gap,
        "ex": m.x_height,
        "cap": m.cap_height,
        "axis": m.axis_height,
    })
    .to_string()
}

/// A laid-out formula held in WASM memory: the page reads its metrics and its
/// binary command tape (`FCTP`) as a `Uint8Array` without parsing JSON.
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct Formula(std::rc::Rc<FormulaData>);

#[derive(Debug)]
struct FormulaData {
    snapshot: formula_core::Snapshot,
    tape: formula_core::RenderTape,
    alt: String,
}

impl Formula {
    fn new(snapshot: formula_core::Snapshot, latex: &str) -> Formula {
        let tape = snapshot.emit_tape();
        Formula(std::rc::Rc::new(FormulaData {
            snapshot,
            tape,
            alt: formula_core::alt_text(latex),
        }))
    }
}

#[wasm_bindgen]
impl Formula {
    /// The advance (em).
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> f32 {
        formula_core::em_to_f32(self.0.snapshot.bounds().width)
    }

    #[wasm_bindgen(getter)]
    pub fn ascent(&self) -> f32 {
        formula_core::em_to_f32(self.0.snapshot.bounds().ascent)
    }

    #[wasm_bindgen(getter)]
    pub fn descent(&self) -> f32 {
        formula_core::em_to_f32(self.0.snapshot.bounds().descent)
    }

    /// Where the ink starts horizontally, from the left (em).
    #[wasm_bindgen(getter)]
    pub fn start(&self) -> f32 {
        formula_core::em_to_f32(self.0.snapshot.ink_start())
    }

    /// Where the ink ends horizontally, on the right (em).
    #[wasm_bindgen(getter)]
    pub fn end(&self) -> f32 {
        formula_core::em_to_f32(self.0.snapshot.ink_end())
    }

    /// Binary command tape (`FCTP`, `docs/ir.md`) as a 4-byte-aligned `Uint8Array`.
    pub fn tape(&self) -> Vec<u8> {
        self.0.tape.encode_tape()
    }

    /// Deduplicated vector outlines (`FCGO`, `docs/ir.md`) of distinct `shape_id`s.
    pub fn outlines(&self) -> Vec<u8> {
        self.0.tape.encode_outlines(&formula_core::bundled_font())
    }

    /// Accessibility / copy description (source with whitespace collapsed).
    #[wasm_bindgen(getter)]
    pub fn alt(&self) -> String {
        self.0.alt.clone()
    }

    /// Equation numbers and tags as JSON (`[{text, number, reference, label, x, y, width}]`, `y` down).
    pub fn tags(&self) -> Result<String, JsError> {
        let items: Vec<Value> = self
            .0
            .snapshot
            .marks()
            .iter()
            .map(|m| {
                let mut obj = serde_json::Map::new();
                obj.insert("text".into(), Value::String(m.text.clone()));
                if let Some(n) = m.number {
                    obj.insert("number".into(), Value::from(n));
                }
                obj.insert("reference".into(), Value::String(m.reference.clone()));
                if let Some(lbl) = &m.label {
                    obj.insert("label".into(), Value::String(lbl.clone()));
                }
                obj.insert("x".into(), Value::from(formula_core::em_to_f32(m.u)));
                obj.insert("y".into(), Value::from(-formula_core::em_to_f32(m.v)));
                obj.insert(
                    "width".into(),
                    Value::from(formula_core::em_to_f32(m.width)),
                );
                Value::Object(obj)
            })
            .collect();
        serde_json::to_string(&items).map_err(js_error)
    }

    /// `\ref` / `\eqref` hit areas as JSON (`[{label, defined, x, y, width, height}]`, `y` down).
    pub fn links(&self) -> Result<String, JsError> {
        let items: Vec<Value> = self
            .0
            .snapshot
            .links()
            .iter()
            .map(|l| {
                serde_json::json!({
                    "label": l.label,
                    "defined": l.defined,
                    "x": formula_core::em_to_f32(l.u),
                    "y": -formula_core::em_to_f32(formula_core::em_add(l.v, l.ascent)),
                    "width": formula_core::em_to_f32(l.width),
                    "height": formula_core::em_to_f32(formula_core::em_add(l.ascent, l.descent)),
                })
            })
            .collect();
        serde_json::to_string(&items).map_err(js_error)
    }

    /// Standalone SVG string drawn from the bundled font's outlines at `size` px/em.
    pub fn svg(&self, size: f32) -> String {
        formula_core::svg::to_svg(&self.0.snapshot, &formula_core::bundled_font(), size)
    }
}

/// A piece of an in-line formula between allowed line breaks.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Piece {
    formula: Formula,
    penalty: i32,
    glue: f32,
    discretionary: Option<Formula>,
}

#[wasm_bindgen]
impl Piece {
    #[wasm_bindgen(getter)]
    pub fn formula(&self) -> Formula {
        self.formula.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn penalty(&self) -> i32 {
        self.penalty
    }
    #[wasm_bindgen(getter)]
    pub fn glue(&self) -> f32 {
        self.glue
    }
    #[wasm_bindgen(getter)]
    pub fn discretionary(&self) -> Option<Formula> {
        self.discretionary.clone()
    }
}

/// A formula of a document or of `recover`.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Outcome {
    formula: Option<Formula>,
    error: Option<String>,
}

#[wasm_bindgen]
impl Outcome {
    #[wasm_bindgen(getter)]
    pub fn formula(&self) -> Option<Formula> {
        self.formula.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn error(&self) -> Option<String> {
        self.error.clone()
    }
}

/// Renders formulas with one set of options.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Renderer {
    options: formula_core::RenderOptions,
}

#[wasm_bindgen]
impl Renderer {
    #[wasm_bindgen(constructor)]
    pub fn new(options: Option<String>) -> Result<Renderer, JsError> {
        Ok(Renderer {
            options: parse_options(options)?,
        })
    }
}

impl Renderer {
    fn with(&self, disp: bool, width: Option<f32>) -> formula_core::RenderOptions {
        formula_core::RenderOptions {
            style: if disp {
                formula_core::Style::Display
            } else {
                formula_core::Style::Text
            },
            max_width: width,
            ..self.options.clone()
        }
    }
}

#[wasm_bindgen]
impl Renderer {
    pub fn formula(&self, latex: &str, disp: bool, width: Option<f32>) -> Result<Formula, JsError> {
        let snap = formula_core::render_latex(
            latex,
            &formula_core::bundled_font(),
            &self.with(disp, width),
        )
        .map_err(js_error)?;
        Ok(Formula::new(snap, latex))
    }

    pub fn recover(&self, latex: &str, disp: bool, width: Option<f32>) -> Result<Outcome, JsError> {
        let rendered = formula_core::render_latex_recover(
            latex,
            &formula_core::bundled_font(),
            &self.with(disp, width),
        )
        .map_err(js_error)?;
        Ok(Outcome {
            formula: Some(Formula::new(rendered.snapshot, latex)),
            error: rendered.error.map(|e| e.to_string()),
        })
    }

    pub fn pieces(&self, latex: &str) -> Result<Vec<Piece>, JsError> {
        let segments = formula_core::render_latex_segments(
            latex,
            &formula_core::bundled_font(),
            &self.with(false, None),
        )
        .map_err(js_error)?;
        Ok(segments
            .into_iter()
            .map(|s| Piece {
                formula: Formula::new(s.snapshot, latex),
                penalty: s.penalty,
                glue: s.glue_after,
                discretionary: s.pre_break.map(|p| Formula::new(p, latex)),
            })
            .collect())
    }

    pub fn document(
        &self,
        latex: Vec<String>,
        disp: Vec<u8>,
        width: Option<f32>,
    ) -> Result<Vec<Outcome>, JsError> {
        if latex.len() != disp.len() {
            return Err(JsError::new("latex and display differ in length"));
        }
        let sources: Vec<(&str, formula_core::Style)> = latex
            .iter()
            .zip(&disp)
            .map(|(l, &d)| {
                (
                    l.as_str(),
                    if d != 0 {
                        formula_core::Style::Display
                    } else {
                        formula_core::Style::Text
                    },
                )
            })
            .collect();
        Ok(formula_core::render_document_recover(
            &sources,
            &formula_core::bundled_font(),
            &self.with(false, width),
        )
        .into_iter()
        .zip(&sources)
        .map(|(r, &(l, _))| match r {
            Ok(rendered) => Outcome {
                formula: Some(Formula::new(rendered.snapshot, l)),
                error: rendered.error.map(|e| e.to_string()),
            },
            Err(e) => Outcome {
                formula: None,
                error: Some(e.to_string()),
            },
        })
        .collect())
    }
}

// ============================================================================
// Incremental Session & Spatial Queries (WebAssembly)
// ============================================================================

/// Stateful incremental TeX session exposing binary `FCTP` / `FCGO` buffers
/// and built-in spatial/caret queries.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Session {
    inner: formula_core::Session,
    tape_buf: formula_core::RenderTape,
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new(disp: bool) -> Session {
        let opts = formula_core::SessionOpts {
            mode: if disp {
                formula_core::MathMode::Disp
            } else {
                formula_core::MathMode::Inline
            },
            ..Default::default()
        };
        Session {
            inner: formula_core::Session::new(opts),
            tape_buf: formula_core::RenderTape::reserved(32),
        }
    }

    pub fn source(latex: &str, disp: bool) -> Session {
        let opts = formula_core::SessionOpts {
            mode: if disp {
                formula_core::MathMode::Disp
            } else {
                formula_core::MathMode::Inline
            },
            ..Default::default()
        };
        Session {
            inner: formula_core::Session::with_text(latex, opts),
            tape_buf: formula_core::RenderTape::reserved(32),
        }
    }

    pub fn reset(&mut self, latex: &str) {
        self.inner.set_source(latex);
    }

    pub fn edit(&mut self, start: usize, end: usize, text: &str) {
        self.inner.edit(formula_core::Edit {
            delete: start..end,
            insert: text,
        });
    }

    /// `[width, ascent, descent, ink_start, ink_end]` in 16.16 `EmUnit`.
    pub fn bounds(&self) -> Vec<i32> {
        let snap = self.inner.snapshot();
        let b = snap.bounds();
        vec![
            b.width,
            b.ascent,
            b.descent,
            snap.ink_start(),
            snap.ink_end(),
        ]
    }

    /// `[cst_rebuilt, cst_reused, ir_rebuilt, ir_reused, frame_hits, frame_misses, cells_computed, cells_reused]`.
    pub fn stats(&self) -> Vec<u32> {
        let st = self.inner.last_stats();
        vec![
            st.cst_rebuilt,
            st.cst_reused,
            st.ir_rebuilt,
            st.ir_reused,
            st.frame_hits,
            st.frame_misses,
            st.cells_computed,
            st.cells_reused,
        ]
    }

    /// Binary `FCTP` command tape (`Uint8Array`).
    pub fn tape(&mut self) -> Vec<u8> {
        self.inner.snapshot().emit_tape_into(&mut self.tape_buf);
        self.tape_buf.encode_tape()
    }

    /// Binary `FCGO` deduplicated glyph outlines (`Uint8Array`).
    pub fn outlines(&mut self) -> Vec<u8> {
        self.inner.snapshot().emit_tape_into(&mut self.tape_buf);
        self.tape_buf.encode_outlines(self.inner.font())
    }

    /// `[utf8_offset, side, role, src_start, src_len, distance]`.
    pub fn hit(&self, u: i32, v: i32) -> Vec<i32> {
        let h = self.inner.snapshot().hit_test(u, v);
        vec![
            h.utf8_offset as i32,
            i32::from(h.side as u8),
            i32::from(h.role as u8),
            h.src_start as i32,
            h.src_len as i32,
            h.distance,
        ]
    }

    /// `[u, v_base, ascent, descent, scale, role]`.
    pub fn caret(&self, offset: usize, upstream: bool) -> Vec<i32> {
        let side = if upstream {
            formula_core::CaretSide::Upstream
        } else {
            formula_core::CaretSide::Downstream
        };
        let c = self.inner.snapshot().caret_rect(offset, side);
        vec![
            c.u,
            c.v_base,
            c.ascent,
            c.descent,
            c.scale,
            i32::from(c.role as u8),
        ]
    }

    /// Packed `[u, v, width, extent_v, ...]` (`4` `i32`s per highlight box).
    pub fn selection(&self, start: usize, end: usize) -> Vec<i32> {
        let rects = self.inner.snapshot().selection_rects(start..end);
        let mut out = Vec::with_capacity(rects.len() * 4);
        for r in rects {
            out.extend_from_slice(&[r.u, r.v, r.width, r.extent_v]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::{Renderer, Session, metrics, parse_options};
    use formula_core::{Color, FlatOp, PaintToken, RenderOptions, bundled_font, render_latex};

    #[test]
    fn session_wasm_round_trip() {
        let mut s = Session::source(r"\frac{a+b}{c+d}", true);
        assert!(s.bounds()[0] > 0);
        assert_eq!(&s.tape()[..4], b"FCTP");
        assert_eq!(&s.outlines()[..4], b"FCGO");
        s.edit(6, 7, "x_1");
        assert!(s.stats()[4] >= 2);
        let caret = s.caret(6, false);
        assert!(caret[4] > 0);
        let hit = s.hit(caret[0] + 1000, caret[1] + 4000);
        assert!(hit[0] >= 0);
        assert!(!s.selection(6, 9).is_empty());
    }

    #[test]
    fn recovered_formulas_have_a_snapshot_and_an_error() {
        let r = Renderer::new(Some(r#"{"packages": ["noerrors"]}"#.into())).unwrap();
        let rec = r.recover(r"\frac{a}", false, None).ok().unwrap();
        assert!(rec.error().unwrap().contains("parse error"));
        assert!(rec.formula().unwrap().width() > 0.0);
        let rec = r.recover("x", false, None).ok().unwrap();
        assert!(rec.error().is_none() && rec.formula().is_some());
        let doc = r
            .document(vec!["x".into(), r"\frac{a}".into()], vec![0, 0], None)
            .ok()
            .unwrap();
        assert!(doc[0].formula().is_some() && doc[0].error().is_none());
        assert!(doc[1].formula().is_some() && doc[1].error().is_some());
    }

    #[test]
    fn nested_package_options_are_dotted_keys() {
        let json = r#"{"packages": ["setoptions", "units"], "setoptions": {"allowPackageDefault": false,
            "allowOptions": {"units": true, "ams": {"multlineWidth": true}}}}"#;
        let options = parse_options(Some(json.into())).ok().unwrap();
        let block = &options.package_options["setoptions"];
        assert_eq!(block["allowPackageDefault"], "false");
        assert_eq!(block["allowOptions.units"], "true");
        assert_eq!(block["allowOptions.ams.multlineWidth"], "true");
        assert!(render_latex(r"\setOptions[units]{loose}", &bundled_font(), &options).is_ok());
    }

    #[test]
    fn options_by_their_names() {
        let json = r#"{"overflow": "scale", "tags": "all", "side": "left", "counter": 4}"#;
        let options = parse_options(Some(json.into())).ok().unwrap();
        assert_eq!(options.overflow, formula_core::Overflow::Scale);
        assert_eq!(options.tags, formula_core::TagMode::All);
        assert_eq!(options.tag_side, formula_core::TagSide::Left);
        assert_eq!(options.equation_counter, 4);
    }

    #[test]
    fn renderer_formulas_pieces_and_documents() {
        let r = Renderer::new(Some(r#"{"tags": "ams"}"#.into())).unwrap();
        let f = r.formula(r"\frac{a}{b}", true, None).unwrap();
        assert!(f.width() > 0.0 && f.end() > f.start());
        assert_eq!(&f.tape()[..4], b"FCTP");
        assert_eq!(&f.outlines()[..4], b"FCGO");
        assert_eq!(f.alt(), r"\frac{a}{b}");
        assert!(f.svg(16.0).starts_with("<svg"));
        let segs = r.pieces("a+b=c").unwrap();
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[2].penalty(), 10000);
        let doc = r
            .document(
                vec![
                    r"\begin{equation}x\label{a}\end{equation}".into(),
                    r"\eqref{a}".into(),
                ],
                vec![1, 0],
                None,
            )
            .unwrap();
        assert!(doc[0].formula().unwrap().tags().unwrap().contains("(1)"));
        assert!(doc[1].error().is_none());
        assert!(metrics().contains("\"axis\""));
    }

    #[test]
    fn colors_on_tape_and_serde() {
        let snap = render_latex(
            r"a \color{red} b",
            &bundled_font(),
            &RenderOptions::default(),
        )
        .unwrap();
        let tape = snap.emit_tape();
        let chars: Vec<_> = tape
            .as_slice()
            .iter()
            .filter(|c| c.op == FlatOp::DrawChar)
            .collect();
        assert_eq!(chars.len(), 2);
        assert_eq!(chars[0].ink, PaintToken::Inherit);
        assert_eq!(chars[1].ink.default_channels(), Some((255, 0, 0, 255)));
        let json = serde_json::to_value(chars[1].ink).unwrap();
        let back: PaintToken = serde_json::from_value(json).unwrap();
        assert_eq!(back, chars[1].ink);
        let translucent = Color {
            r: 1,
            g: 2,
            b: 3,
            a: 4,
        };
        assert_eq!(serde_json::to_value(translucent).unwrap(), "#01020304");
    }
}
