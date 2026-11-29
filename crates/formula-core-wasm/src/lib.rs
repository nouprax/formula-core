//! WebAssembly entry points. Layout runs in WASM; the JS side only paints.

use wasm_bindgen::prelude::*;

use serde_json::Value;

fn js_error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// Equation numbering and packages from JSON, every field optional:
/// `{"tags": "none" | "ams" | "all", "tagSide": "right" | "left",
/// "equationCounter": 0, "labels": {"name": "reference", ...},
/// "packages": ["physics"], "physics": {"arrowdel": true}, ...}`, as
/// MathJax 4's `tags`, `tagSide` and `packages` (those to load beyond the
/// default ones), and a package's options in a block named after it (an
/// object in it, as setoptions' `"allowOptions": {"ams": {"multlineWidth":
/// true}}`, is given as dotted keys, `allowOptions.ams.multlineWidth`).
fn numbering(
    json: Option<String>,
    options: &mut formula_core::RenderOptions,
) -> Result<(), JsError> {
    let Some(json) = json else { return Ok(()) };
    let value: Value = serde_json::from_str(&json).map_err(js_error)?;
    let field = |name: &str| value.get(name).filter(|v| !v.is_null());
    if let Some(tags) = field("tags") {
        options.tags = match tags.as_str() {
            Some("none") => formula_core::TagMode::None,
            Some("ams") => formula_core::TagMode::Ams,
            Some("all") => formula_core::TagMode::All,
            _ => return Err(JsError::new(&format!("unknown tags {tags}"))),
        };
    }
    if let Some(side) = field("tagSide") {
        options.tag_side = match side.as_str() {
            Some("right") => formula_core::TagSide::Right,
            Some("left") => formula_core::TagSide::Left,
            _ => return Err(JsError::new(&format!("unknown tagSide {side}"))),
        };
    }
    if let Some(counter) = field("equationCounter") {
        options.equation_counter = counter
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| JsError::new("equationCounter must be a whole number"))?;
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
    const KNOWN: [&str; 5] = ["tags", "tagSide", "equationCounter", "labels", "packages"];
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
    Ok(())
}

/// Render options from JS arguments. `overflow` is `"linebreak"` (default),
/// `"scale"` or `"overflow"`, as in MathJax 4's `displayOverflow`.
fn options(
    display: bool,
    max_width: Option<f32>,
    overflow: Option<String>,
) -> Result<formula_core::RenderOptions, JsError> {
    let overflow = match overflow.as_deref() {
        None | Some("linebreak") => formula_core::Overflow::Linebreak,
        Some("scale") => formula_core::Overflow::Scale,
        Some("overflow") => formula_core::Overflow::Overflow,
        Some(other) => return Err(JsError::new(&format!("unknown overflow '{other}'"))),
    };
    Ok(formula_core::RenderOptions {
        style: if display {
            formula_core::Style::Display
        } else {
            formula_core::Style::Text
        },
        max_width,
        overflow,
        ..Default::default()
    })
}

fn render(
    latex: &str,
    display: bool,
    max_width: Option<f32>,
    overflow: Option<String>,
    numbering_json: Option<String>,
) -> Result<formula_core::DisplayList, JsError> {
    let mut options = options(display, max_width, overflow)?;
    numbering(numbering_json, &mut options)?;
    formula_core::render_latex(latex, &formula_core::bundled_font(), &options).map_err(js_error)
}

#[wasm_bindgen(js_name = irVersion)]
pub fn ir_version() -> u32 {
    formula_core::IR_VERSION
}

/// The bundled math font (OpenType), e.g. for `new FontFace(...)` or for
/// extracting outlines on the JS side.
#[wasm_bindgen(js_name = bundledFontData)]
pub fn bundled_font_data() -> Vec<u8> {
    formula_core::BUNDLED_FONT_DATA.to_vec()
}

/// Returns the display list as JSON (see docs/ir.md). `maxWidth` (em) and
/// `overflow` control line breaking; `numbering` is a JSON object of
/// equation numbering options (see `numbering`).
#[wasm_bindgen(js_name = renderJson)]
pub fn render_json(
    latex: &str,
    display: bool,
    max_width: Option<f32>,
    overflow: Option<String>,
    numbering: Option<String>,
) -> Result<String, JsError> {
    let dl = render(latex, display, max_width, overflow, numbering)?;
    serde_json::to_string(&dl).map_err(js_error)
}

/// `renderJson`, and with the `noerrors` package loaded (`numbering`'s
/// `packages`), a formula with an error is laid out as its source, red on
/// yellow (MathJax's noerrors). Returns JSON `{"list": {...}, "error":
/// null}`, or `{"list": {...}, "error": "message"}` for a formula noerrors
/// shows; throws for an error it does not show.
#[wasm_bindgen(js_name = renderRecoverJson)]
pub fn render_recover_json(
    latex: &str,
    display: bool,
    max_width: Option<f32>,
    overflow: Option<String>,
    numbering: Option<String>,
) -> Result<String, JsError> {
    let mut options = options(display, max_width, overflow)?;
    self::numbering(numbering, &mut options)?;
    let rendered =
        formula_core::render_latex_recover(latex, &formula_core::bundled_font(), &options)
            .map_err(js_error)?;
    serde_json::to_string(&recovered_json(rendered)).map_err(js_error)
}

/// A recovered formula as JSON: `{"list": ..., "error": null | "message"}`.
fn recovered_json(rendered: formula_core::Rendered) -> Value {
    serde_json::json!({
        "list": rendered.list,
        "error": rendered.error.map(|e| e.to_string()),
    })
}

/// Cuts an in-line formula where TeX allows a line break; returns JSON
/// `[{list, penalty, glue_after, pre_break}, ...]` for the page to place as
/// separate inline boxes; `pre_break` (or null) goes at the end of the line
/// if it breaks after that segment. `numbering` supplies the labels `\ref` can show.
#[wasm_bindgen(js_name = renderSegmentsJson)]
pub fn render_segments_json(latex: &str, numbering: Option<String>) -> Result<String, JsError> {
    let mut options = options(false, None, None)?;
    self::numbering(numbering, &mut options)?;
    let segments =
        formula_core::render_latex_segments(latex, &formula_core::bundled_font(), &options)
            .map_err(js_error)?;
    serde_json::to_string(&segments).map_err(js_error)
}

/// Renders the formulas of a page in order, as MathJax does: numbers
/// continue from one to the next and `\ref` sees every `\label`.
/// `formulas` is JSON `[{"latex": "...", "display": true}, ...]`; returns
/// JSON `[{"list": {...}} or {"error": "..."}, ...]`, both `list` and
/// `error` for a formula whose source the `noerrors` package shows.
#[wasm_bindgen(js_name = renderDocumentJson)]
pub fn render_document_json(
    formulas: &str,
    max_width: Option<f32>,
    overflow: Option<String>,
    numbering: Option<String>,
) -> Result<String, JsError> {
    let formulas: Value = serde_json::from_str(formulas).map_err(js_error)?;
    let formulas = formulas
        .as_array()
        .ok_or_else(|| JsError::new("formulas must be an array"))?;
    let mut sources = Vec::with_capacity(formulas.len());
    for f in formulas {
        let latex = f
            .get("latex")
            .and_then(Value::as_str)
            .ok_or_else(|| JsError::new("each formula needs a latex string"))?;
        let style = if f.get("display").and_then(Value::as_bool).unwrap_or(false) {
            formula_core::Style::Display
        } else {
            formula_core::Style::Text
        };
        sources.push((latex, style));
    }
    let mut options = options(false, max_width, overflow)?;
    self::numbering(numbering, &mut options)?;
    let results: Vec<Value> =
        formula_core::render_document_recover(&sources, &formula_core::bundled_font(), &options)
            .into_iter()
            .map(|r| match r {
                Ok(formula_core::Rendered { list, error: None }) => {
                    serde_json::json!({ "list": list })
                }
                Ok(recovered) => recovered_json(recovered),
                Err(e) => serde_json::json!({ "error": e.to_string() }),
            })
            .collect();
    serde_json::to_string(&results).map_err(js_error)
}

/// Returns an SVG string drawn from the bundled font's outlines.
#[wasm_bindgen(js_name = renderSvg)]
pub fn render_svg(
    latex: &str,
    display: bool,
    font_size_px: f32,
    max_width: Option<f32>,
    overflow: Option<String>,
    numbering: Option<String>,
) -> Result<String, JsError> {
    Ok(formula_core::svg::to_svg(
        &render(latex, display, max_width, overflow, numbering)?,
        &formula_core::bundled_font(),
        font_size_px,
    ))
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
    #[wasm_bindgen(getter, js_name = inkLeft)]
    pub fn ink_left(&self) -> f32 {
        self.0.list.ink_left
    }
    #[wasm_bindgen(getter, js_name = inkRight)]
    pub fn ink_right(&self) -> f32 {
        self.0.list.ink_right
    }
    /// The packed form: glyph runs, rules and paths as little-endian
    /// arrays, each 4-byte aligned.
    pub fn packed(&self) -> Vec<u8> {
        self.0.packed.to_bytes()
    }
    /// The outlines of the formula's distinct glyphs, packed likewise (a
    /// page cannot draw a glyph by id).
    #[wasm_bindgen(js_name = glyphOutlines)]
    pub fn glyph_outlines(&self) -> Vec<u8> {
        formula_core::GlyphOutlines::new(&self.0.packed, &formula_core::bundled_font()).to_bytes()
    }
    /// Its description for accessibility and copying (the source, white
    /// space collapsed; the whole formula's, for a segment).
    #[wasm_bindgen(getter, js_name = altText)]
    pub fn alt_text(&self) -> String {
        self.0.alt.clone()
    }
    /// Equation numbers and tags as JSON, as in `renderJson`'s `tags`.
    #[wasm_bindgen(js_name = tagsJson)]
    pub fn tags_json(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.0.list.tags).map_err(js_error)
    }
    /// `\ref` / `\eqref` areas as JSON, as in `renderJson`'s `links`.
    #[wasm_bindgen(js_name = linksJson)]
    pub fn links_json(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.0.list.links).map_err(js_error)
    }
    /// An SVG string drawn from the bundled font's outlines.
    #[wasm_bindgen(js_name = toSvg)]
    pub fn to_svg(&self, font_size_px: f32) -> String {
        formula_core::svg::to_svg(&self.0.list, &formula_core::bundled_font(), font_size_px)
    }
}

/// A piece of an in-line formula: break the line after it at `penalty`
/// (10000 never, -10000 always), with `glueAfter` em of space before the
/// next piece, and `preBreak` drawn at the end of the line if it breaks
/// here.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Segment {
    formula: Formula,
    penalty: i32,
    glue_after: f32,
    pre_break: Option<Formula>,
}

#[wasm_bindgen]
impl Segment {
    #[wasm_bindgen(getter)]
    pub fn formula(&self) -> Formula {
        self.formula.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn penalty(&self) -> i32 {
        self.penalty
    }
    #[wasm_bindgen(getter, js_name = glueAfter)]
    pub fn glue_after(&self) -> f32 {
        self.glue_after
    }
    #[wasm_bindgen(getter, js_name = preBreak)]
    pub fn pre_break(&self) -> Option<Formula> {
        self.pre_break.clone()
    }
}

/// A formula of a document or of `formulaRecover`: its `formula` (absent
/// if it failed) and its `error` (absent if it was laid out without one).
#[wasm_bindgen]
#[derive(Debug)]
pub struct FormulaResult {
    formula: Option<Formula>,
    error: Option<String>,
}

#[wasm_bindgen]
impl FormulaResult {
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
    /// `options` is the JSON of `numbering` (tags, labels, packages and
    /// their options); `overflow` as `renderJson`'s.
    #[wasm_bindgen(constructor)]
    pub fn new(options: Option<String>, overflow: Option<String>) -> Result<Renderer, JsError> {
        let mut o = self::options(false, None, overflow)?;
        numbering(options, &mut o)?;
        Ok(Renderer { options: o })
    }

    fn with(&self, display: bool, max_width: Option<f32>) -> formula_core::RenderOptions {
        formula_core::RenderOptions {
            style: if display {
                formula_core::Style::Display
            } else {
                formula_core::Style::Text
            },
            max_width,
            ..self.options.clone()
        }
    }

    /// `maxWidth` (em) is the width a display may take.
    pub fn formula(
        &self,
        latex: &str,
        display: bool,
        max_width: Option<f32>,
    ) -> Result<Formula, JsError> {
        let list = formula_core::render_latex(
            latex,
            &formula_core::bundled_font(),
            &self.with(display, max_width),
        )
        .map_err(js_error)?;
        Ok(Formula::new(list, latex))
    }

    /// `formula`, and with the `noerrors` package a formula with an error
    /// is laid out as its source and returned with its error.
    #[wasm_bindgen(js_name = formulaRecover)]
    pub fn formula_recover(
        &self,
        latex: &str,
        display: bool,
        max_width: Option<f32>,
    ) -> Result<FormulaResult, JsError> {
        let rendered = formula_core::render_latex_recover(
            latex,
            &formula_core::bundled_font(),
            &self.with(display, max_width),
        )
        .map_err(js_error)?;
        Ok(FormulaResult {
            formula: Some(Formula::new(rendered.list, latex)),
            error: rendered.error.map(|e| e.to_string()),
        })
    }

    /// An in-line formula cut where TeX allows a line break.
    pub fn segments(&self, latex: &str) -> Result<Vec<Segment>, JsError> {
        let segments = formula_core::render_latex_segments(
            latex,
            &formula_core::bundled_font(),
            &self.with(false, None),
        )
        .map_err(js_error)?;
        Ok(segments
            .into_iter()
            .map(|s| Segment {
                formula: Formula::new(s.list, latex),
                penalty: s.penalty,
                glue_after: s.glue_after,
                pre_break: s.pre_break.map(|p| Formula::new(p, latex)),
            })
            .collect())
    }

    /// A page's formulas in order (`latex` and `display`, as arrays of the
    /// same length): numbers continue and `\ref` sees every `\label`.
    pub fn document(
        &self,
        latex: Vec<String>,
        display: Vec<u8>,
        max_width: Option<f32>,
    ) -> Result<Vec<FormulaResult>, JsError> {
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
            &self.with(false, max_width),
        )
        .into_iter()
        .zip(&sources)
        .map(|(r, &(l, _))| match r {
            Ok(rendered) => FormulaResult {
                formula: Some(Formula::new(rendered.list, l)),
                error: rendered.error.map(|e| e.to_string()),
            },
            Err(e) => FormulaResult {
                formula: None,
                error: Some(e.to_string()),
            },
        })
        .collect())
    }
}

/// The bundled font's vertical metrics in em, positive distances from the
/// baseline, as JSON: `{"ascender", "descender", "lineGap", "xHeight",
/// "capHeight", "axisHeight"}`.
#[wasm_bindgen(js_name = bundledFontMetricsJson)]
pub fn bundled_font_metrics_json() -> String {
    let m = formula_core::bundled_font().font_metrics();
    serde_json::json!({
        "ascender": m.ascender,
        "descender": m.descender,
        "lineGap": m.line_gap,
        "xHeight": m.x_height,
        "capHeight": m.cap_height,
        "axisHeight": m.axis_height,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::{Renderer, bundled_font_metrics_json};
    use formula_core::{Color, Item, RenderOptions, bundled_font, render_latex};

    #[test]
    fn recovered_formulas_have_a_list_and_an_error() {
        let numbering = r#"{"packages": ["noerrors"]}"#;
        let json =
            super::render_recover_json(r"\frac{a}", false, None, None, Some(numbering.into()))
                .ok()
                .unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(value["error"].as_str().unwrap().contains("parse error"));
        assert!(!value["list"]["items"].as_array().unwrap().is_empty());
        let json = super::render_recover_json("x", false, None, None, Some(numbering.into()))
            .ok()
            .unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(value["error"].is_null() && value["list"].is_object());
        let formulas = r#"[{"latex": "x"}, {"latex": "\\frac{a}"}]"#;
        let json = super::render_document_json(formulas, None, None, Some(numbering.into()))
            .ok()
            .unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(value[0]["list"].is_object() && value[0].get("error").is_none());
        assert!(value[1]["list"].is_object() && value[1]["error"].is_string());
    }

    #[test]
    fn nested_package_options_are_dotted_keys() {
        let mut options = RenderOptions::default();
        let json = r#"{"packages": ["setoptions", "units"], "setoptions": {"allowPackageDefault": false,
            "allowOptions": {"units": true, "ams": {"multlineWidth": true}}}}"#;
        assert!(super::numbering(Some(json.into()), &mut options).is_ok());
        let block = &options.package_options["setoptions"];
        assert_eq!(block["allowPackageDefault"], "false");
        assert_eq!(block["allowOptions.units"], "true");
        assert_eq!(block["allowOptions.ams.multlineWidth"], "true");
        assert!(render_latex(r"\setOptions[units]{loose}", &bundled_font(), &options).is_ok());
    }

    #[test]
    fn renderer_formulas_segments_and_documents() {
        let r = Renderer::new(Some(r#"{"tags": "ams"}"#.into()), None).unwrap();
        let f = r.formula(r"\frac{a}{b}", true, None).unwrap();
        assert!(f.width() > 0.0);
        assert_eq!(&f.packed()[..4], b"FCPL");
        assert_eq!(&f.glyph_outlines()[..4], b"FCGO");
        assert_eq!(f.alt_text(), r"\frac{a}{b}");
        let segs = r.segments("a+b=c").unwrap();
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
        assert!(
            doc[0]
                .formula()
                .unwrap()
                .tags_json()
                .unwrap()
                .contains("(1)")
        );
        assert!(doc[1].error().is_none());
        assert!(bundled_font_metrics_json().contains("axisHeight"));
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
