//! WebAssembly entry points. Layout runs in WASM; the JS side only paints.

use wasm_bindgen::prelude::*;

fn options(display: bool) -> mathcore::RenderOptions {
    mathcore::RenderOptions {
        style: if display {
            mathcore::Style::Display
        } else {
            mathcore::Style::Text
        },
    }
}

fn render(latex: &str, display: bool) -> Result<mathcore::DisplayList, JsError> {
    mathcore::render_latex(latex, &mathcore::StubFont::default(), &options(display))
        .map_err(|e| JsError::new(&e.to_string()))
}

#[wasm_bindgen(js_name = irVersion)]
pub fn ir_version() -> u32 {
    mathcore::IR_VERSION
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
    Ok(mathcore::svg::to_svg(
        &render(latex, display)?,
        font_size_px,
    ))
}
