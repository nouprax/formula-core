//! WebAssembly entry points. Layout runs in WASM; the JS side only paints.

use wasm_bindgen::prelude::*;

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
    })
}

fn render(
    latex: &str,
    display: bool,
    max_width: Option<f32>,
    overflow: Option<String>,
) -> Result<formula_core::DisplayList, JsError> {
    let options = options(display, max_width, overflow)?;
    formula_core::render_latex(latex, formula_core::bundled_font(), &options)
        .map_err(|e| JsError::new(&e.to_string()))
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
/// `overflow` control line breaking.
#[wasm_bindgen(js_name = renderJson)]
pub fn render_json(
    latex: &str,
    display: bool,
    max_width: Option<f32>,
    overflow: Option<String>,
) -> Result<String, JsError> {
    let dl = render(latex, display, max_width, overflow)?;
    serde_json::to_string(&dl).map_err(|e| JsError::new(&e.to_string()))
}

/// Cuts an in-line formula where TeX allows a line break; returns JSON
/// `[{list, penalty, glue_after}, ...]` for the page to place as separate inline boxes.
#[wasm_bindgen(js_name = renderSegmentsJson)]
pub fn render_segments_json(latex: &str) -> Result<String, JsError> {
    let options = options(false, None, None)?;
    let segments =
        formula_core::render_latex_segments(latex, formula_core::bundled_font(), &options)
            .map_err(|e| JsError::new(&e.to_string()))?;
    serde_json::to_string(&segments).map_err(|e| JsError::new(&e.to_string()))
}

/// Returns an SVG string drawn from the bundled font's outlines.
#[wasm_bindgen(js_name = renderSvg)]
pub fn render_svg(
    latex: &str,
    display: bool,
    font_size_px: f32,
    max_width: Option<f32>,
    overflow: Option<String>,
) -> Result<String, JsError> {
    Ok(formula_core::svg::to_svg(
        &render(latex, display, max_width, overflow)?,
        formula_core::bundled_font(),
        font_size_px,
    ))
}
