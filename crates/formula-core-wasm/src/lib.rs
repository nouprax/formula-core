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

#[cfg(test)]
mod tests {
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
