//! WebAssembly entry points. Layout runs in WASM; the JS side only paints.

use wasm_bindgen::prelude::*;

fn options(display: bool) -> formula_core::RenderOptions {
    formula_core::RenderOptions {
        style: if display {
            formula_core::Style::Display
        } else {
            formula_core::Style::Text
        },
    }
}

fn render(latex: &str, display: bool) -> Result<formula_core::DisplayList, JsError> {
    formula_core::render_latex(latex, formula_core::bundled_font(), &options(display))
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

/// Returns the display list as JSON (see docs/ir.md).
#[wasm_bindgen(js_name = renderJson)]
pub fn render_json(latex: &str, display: bool) -> Result<String, JsError> {
    let dl = render(latex, display)?;
    serde_json::to_string(&dl).map_err(|e| JsError::new(&e.to_string()))
}

/// Returns a debug SVG string.
#[wasm_bindgen(js_name = renderSvg)]
pub fn render_svg(latex: &str, display: bool, font_size_px: f32) -> Result<String, JsError> {
    Ok(formula_core::svg::to_svg(
        &render(latex, display)?,
        formula_core::bundled_font(),
        font_size_px,
    ))
}
