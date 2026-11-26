# Web

Bindings: `crates/mathcore-wasm` via `wasm-bindgen`. Layout runs in WASM; the
JavaScript side is only a thin paint loop, because WASM cannot reach the DOM
or Canvas directly.

```bash
cargo install wasm-pack
```

```bash
wasm-pack build crates/mathcore-wasm --target web --release
```

Exports: `irVersion()`, `renderJson(latex, display)`, `renderSvg(latex, display, fontSizePx)`.

Renderer plan:

* Short term: `renderSvg` for debugging.
* Production: export glyph outlines from the core (it already parses the font)
  and draw them as `Path2D` on a canvas, or emit SVG `<path>` elements, so
  output does not depend on which fonts the browser has. A custom element
  such as `<math-core>` can wrap this.
