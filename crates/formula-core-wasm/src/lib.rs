//! WebAssembly entry points. Layout runs in WASM; the JS side only paints.
//!
//! A [`Renderer`] holds the options and lays out [`Formula`]s, which the
//! page reads through their metrics and their packed form (`docs/ir.md`,
//! "Packed form"). Public names are single words where one says it.

use wasm_bindgen::prelude::*;

use serde_json::Value;

fn js_error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// Render options from JSON, every field optional: `{"overflow":
/// "linebreak" | "scale" | "overflow", "tags": "none" | "ams" | "all",
/// "side": "right" | "left", "counter": 0, "labels": {"name": "reference",
/// ...}, "packages": ["physics"], "physics": {"arrowdel": true}, ...}`, as
/// MathJax 4's `displayOverflow`, `tags`, `tagSide` and `packages` (those
/// to load beyond the default ones), `counter` the equations before the
/// first formula, and a package's options in a block named after it (an
/// object in it, as setoptions' `"allowOptions": {"ams": {"multlineWidth":
/// true}}`, is given as dotted keys, `allowOptions.ams.multlineWidth`).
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
    // MathJax's `packages`: those to load beyond the ones always loaded.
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
    // A package's options: a block named after it, as in MathJax's
    // configuration (the core checks the package and its keys).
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
            // A nested object (setoptions' `allowOptions`) as dotted keys.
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

/// The version of the display list and of its packed form.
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
/// baseline, as JSON: `{"ascender", "descender", "gap", "ex", "cap",
/// "axis"}` (`ex` the x-height, `cap` the height of capitals, `axis` the
/// math axis).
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

/// A laid-out formula, held in WASM memory: the page reads its metrics
/// and its packed form (`docs/ir.md`, "Packed form") as one `Uint8Array`
/// instead of parsing JSON.
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct Formula(std::rc::Rc<FormulaData>);

#[derive(Debug)]
struct FormulaData {
    list: formula_core::DisplayList,
    packed: formula_core::PackedList,
    alt: String,
}

impl Formula {
    fn new(list: formula_core::DisplayList, latex: &str) -> Formula {
        let packed = formula_core::PackedList::new(&list);
        Formula(std::rc::Rc::new(FormulaData {
            list,
            packed,
            alt: formula_core::alt_text(latex),
        }))
    }
}

#[wasm_bindgen]
impl Formula {
    /// The advance (em).
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> f32 {
        self.0.list.width
    }
    #[wasm_bindgen(getter)]
    pub fn ascent(&self) -> f32 {
        self.0.list.ascent
    }
    #[wasm_bindgen(getter)]
    pub fn descent(&self) -> f32 {
        self.0.list.descent
    }
    /// Where the ink starts, from the left (em; italic glyphs can overhang
    /// the advance).
    #[wasm_bindgen(getter)]
    pub fn start(&self) -> f32 {
        self.0.list.ink_left
    }
    /// Where the ink ends, on the right (em).
    #[wasm_bindgen(getter)]
    pub fn end(&self) -> f32 {
        self.0.list.ink_right
    }
    /// The packed form: glyph runs, rules and paths as little-endian
    /// arrays, each 4-byte aligned.
    pub fn packed(&self) -> Vec<u8> {
        self.0.packed.to_bytes()
    }
    /// The outlines of the formula's distinct glyphs, packed likewise (a
    /// page cannot draw a glyph by id).
    pub fn outlines(&self) -> Vec<u8> {
        formula_core::GlyphOutlines::new(&self.0.packed, &formula_core::bundled_font()).to_bytes()
    }
    /// Its description for accessibility and copying (the source, white
    /// space collapsed; the whole formula's, for a piece).
    #[wasm_bindgen(getter)]
    pub fn alt(&self) -> String {
        self.0.alt.clone()
    }
    /// Equation numbers and tags as JSON, as in the display list's `tags`
    /// (`docs/ir.md`).
    pub fn tags(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.0.list.tags).map_err(js_error)
    }
    /// `\ref` / `\eqref` areas as JSON, as in the display list's `links`.
    pub fn links(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.0.list.links).map_err(js_error)
    }
    /// An SVG string drawn from the bundled font's outlines, `size` px to
    /// the em.
    pub fn svg(&self, size: f32) -> String {
        formula_core::svg::to_svg(&self.0.list, &formula_core::bundled_font(), size)
    }
    /// The display list itself as JSON (`docs/ir.md`).
    pub fn json(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.0.list).map_err(js_error)
    }
}

/// A piece of an in-line formula: break the line after it at `penalty`
/// (10000 never, -10000 always), with `glue` em of space before the next
/// piece, and `discretionary` (the pre-break material of TeX's
/// `\discretionary`, as the `×` of `\*`) drawn at the end of the line if it
/// breaks here.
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

/// A formula of a document or of `recover`: its `formula` (absent
/// if it failed) and its `error` (absent if it was laid out without one).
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

/// Renders formulas with one set of options, which the page creates and
/// keeps; it holds nothing else, so calls do not depend on each other.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Renderer {
    options: formula_core::RenderOptions,
}

#[wasm_bindgen]
impl Renderer {
    /// `options` is JSON: overflow, equation numbering, labels, packages
    /// and their options (see `parse_options`).
    #[wasm_bindgen(constructor)]
    pub fn new(options: Option<String>) -> Result<Renderer, JsError> {
        Ok(Renderer {
            options: parse_options(options)?,
        })
    }
}

impl Renderer {
    fn with(&self, display: bool, width: Option<f32>) -> formula_core::RenderOptions {
        formula_core::RenderOptions {
            style: if display {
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
    /// Parses and lays out `latex`; `width` (em) is the width it may take,
    /// beyond which it is broken into lines or scaled, per the overflow
    /// option.
    pub fn formula(
        &self,
        latex: &str,
        display: bool,
        width: Option<f32>,
    ) -> Result<Formula, JsError> {
        let list = formula_core::render_latex(
            latex,
            &formula_core::bundled_font(),
            &self.with(display, width),
        )
        .map_err(js_error)?;
        Ok(Formula::new(list, latex))
    }

    /// `formula`, and with the `noerrors` package a formula with an error
    /// is laid out as its source and returned with its error.
    pub fn recover(
        &self,
        latex: &str,
        display: bool,
        width: Option<f32>,
    ) -> Result<Outcome, JsError> {
        let rendered = formula_core::render_latex_recover(
            latex,
            &formula_core::bundled_font(),
            &self.with(display, width),
        )
        .map_err(js_error)?;
        Ok(Outcome {
            formula: Some(Formula::new(rendered.list, latex)),
            error: rendered.error.map(|e| e.to_string()),
        })
    }

    /// An in-line formula cut where TeX allows a line break.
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
                formula: Formula::new(s.list, latex),
                penalty: s.penalty,
                glue: s.glue_after,
                discretionary: s.pre_break.map(|p| Formula::new(p, latex)),
            })
            .collect())
    }

    /// A page's formulas in order (`latex` and `display`, as arrays of the
    /// same length): numbers continue and `\ref` sees every `\label`.
    pub fn document(
        &self,
        latex: Vec<String>,
        display: Vec<u8>,
        width: Option<f32>,
    ) -> Result<Vec<Outcome>, JsError> {
        if latex.len() != display.len() {
            return Err(JsError::new("latex and display differ in length"));
        }
        let sources: Vec<(&str, formula_core::Style)> = latex
            .iter()
            .zip(&display)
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
                formula: Some(Formula::new(rendered.list, l)),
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
// Composition IR v2 & Incremental LiveSession (WebAssembly)
// ============================================================================

/// Stateful incremental TeX session exposing a linear `Int32Array` command tape
/// (`14` `i32` words per `FlatCmd`) and built-in spatial/caret queries.
#[wasm_bindgen]
#[derive(Debug)]
pub struct LiveSession {
    inner: formula_core::Session,
    tape_buf: formula_core::RenderTape,
}

#[wasm_bindgen]
impl LiveSession {
    #[wasm_bindgen(constructor)]
    pub fn new(disp_mode: bool) -> LiveSession {
        let opts = formula_core::SessionOpts {
            mode: if disp_mode {
                formula_core::MathMode::Disp
            } else {
                formula_core::MathMode::Inline
            },
            ..Default::default()
        };
        LiveSession {
            inner: formula_core::Session::new(opts),
            tape_buf: formula_core::RenderTape::reserved(32),
        }
    }

    pub fn with_source(src: &str, disp_mode: bool) -> LiveSession {
        let opts = formula_core::SessionOpts {
            mode: if disp_mode {
                formula_core::MathMode::Disp
            } else {
                formula_core::MathMode::Inline
            },
            ..Default::default()
        };
        LiveSession {
            inner: formula_core::Session::with_text(src, opts),
            tape_buf: formula_core::RenderTape::reserved(32),
        }
    }

    pub fn set_source(&mut self, src: &str) {
        self.inner.set_source(src);
    }

    pub fn edit(&mut self, del_start: usize, del_end: usize, insert_text: &str) {
        self.inner.edit(formula_core::Edit {
            delete: del_start..del_end,
            insert: insert_text,
        });
    }

    /// `[width, ascent, descent]` in 16.16 `EmUnit`.
    pub fn bounds_em(&self) -> Vec<i32> {
        let b = self.inner.snapshot().bounds();
        vec![b.width, b.ascent, b.descent]
    }

    /// `[cst_rebuilt, cst_reused, ir_rebuilt, ir_reused, frame_hits, frame_misses, cells_computed, cells_reused]`.
    pub fn stats_words(&self) -> Vec<u32> {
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

    /// Contiguous flat command buffer (`14` `i32` words per `FlatCmd`, zero JSON overhead):
    /// `[op_slot_dir_dash, paint_packed, fixed_rgba, u, v, width, ascent, descent, thickness, scale, codepoint, src_start, src_end, 0]`.
    pub fn tape_words(&mut self) -> Vec<i32> {
        self.inner.snapshot().emit_tape_into(&mut self.tape_buf);
        let slice = self.tape_buf.as_slice();
        let mut out = Vec::with_capacity(slice.len() * 14);
        for cmd in slice {
            let head = i32::from_le_bytes([cmd.op as u8, cmd.slot as u8, cmd.dir_mask, cmd.dashed]);
            let (paint_kind, theme_slot, fixed_rgba) = match cmd.ink {
                formula_core::PaintToken::Inherit => (0u8, 0u8, 0i32),
                formula_core::PaintToken::Semantic(slot) => (1u8, slot as u8, 0i32),
                formula_core::PaintToken::FixedSrgb(r, ch_2, b, a) => {
                    (2u8, 0u8, i32::from_be_bytes([r, ch_2, b, a]))
                }
            };
            let paint_word = i32::from_le_bytes([paint_kind, theme_slot, 0, 0]);
            out.extend_from_slice(&[
                head,
                paint_word,
                fixed_rgba,
                cmd.u,
                cmd.v,
                cmd.width,
                cmd.ascent,
                cmd.descent,
                cmd.thickness,
                cmd.scale,
                cmd.codepoint as i32,
                cmd.src_start as i32,
                cmd.src_end as i32,
                0,
            ]);
        }
        out
    }

    /// `[utf8_offset, side, role, src_start, src_len, distance]`.
    pub fn hit_test(&self, u: i32, v: i32) -> Vec<i32> {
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
    pub fn caret_rect(&self, utf8_offset: usize, upstream: bool) -> Vec<i32> {
        let side = if upstream {
            formula_core::CaretSide::Upstream
        } else {
            formula_core::CaretSide::Downstream
        };
        let c = self.inner.snapshot().caret_rect(utf8_offset, side);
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
    pub fn selection_rects(&self, start_utf8: usize, end_utf8: usize) -> Vec<i32> {
        let rects = self.inner.snapshot().selection_rects(start_utf8..end_utf8);
        let mut out = Vec::with_capacity(rects.len() * 4);
        for r in rects {
            out.extend_from_slice(&[r.u, r.v, r.width, r.extent_v]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::{LiveSession, Renderer, metrics, parse_options};
    use formula_core::{Color, Item, RenderOptions, bundled_font, render_latex};

    #[test]
    fn live_session_wasm_round_trip() {
        let mut s = LiveSession::with_source(r"\frac{a+b}{c+d}", true);
        assert!(s.bounds_em()[0] > 0);
        assert!(s.tape_words().len() >= 14 * 5);
        s.edit(6, 7, "x_1");
        assert!(s.stats_words()[4] >= 2);
        let caret = s.caret_rect(6, false);
        assert!(caret[4] > 0);
        let hit = s.hit_test(caret[0] + 1000, caret[1] + 4000);
        assert!(hit[0] >= 0);
        assert!(!s.selection_rects(6, 9).is_empty());
    }

    #[test]
    fn recovered_formulas_have_a_list_and_an_error() {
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
        assert_eq!(&f.packed()[..4], b"FCPL");
        assert_eq!(&f.outlines()[..4], b"FCGO");
        assert_eq!(f.alt(), r"\frac{a}{b}");
        assert!(f.svg(16.0).starts_with("<svg"));
        assert!(f.json().unwrap().contains("\"items\""));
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
    fn colors_in_json() {
        let dl = render_latex(
            r"a \color{red} b",
            &bundled_font(),
            &RenderOptions::default(),
        )
        .unwrap();
        let json = serde_json::to_value(&dl).unwrap();
        let items = json["items"].as_array().unwrap();
        // Uncolored items have no `color`; colored ones a hex string.
        assert!(items[0].get("color").is_none());
        assert_eq!(items[1]["color"], "#ff0000");
        let back: formula_core::DisplayList = serde_json::from_value(json).unwrap();
        assert_eq!(back, dl);
        let translucent = Color {
            r: 1,
            g: 2,
            b: 3,
            a: 4,
        };
        assert_eq!(serde_json::to_value(translucent).unwrap(), "#01020304");
        assert!(matches!(&dl.items[1], Item::Glyph(g) if g.color == Some(Color::rgb(255, 0, 0))));
    }
}
