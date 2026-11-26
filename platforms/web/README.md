# Web

Bindings: `crates/formula-core-wasm` via `wasm-bindgen`. Layout runs in WASM; the
JavaScript side is only a thin paint loop, because WASM cannot reach the DOM
or Canvas directly.

```bash
cargo install wasm-pack
```

```bash
wasm-pack build crates/formula-core-wasm --target web --release
```

Exports: `irVersion()`, `bundledFontData()`, `renderJson(latex, display)`,
`renderSvg(latex, display, fontSizePx)`. The SVG already draws glyph outlines
from the bundled font.

Renderer plan:

* Short term: `renderSvg` (outline-based, independent of installed fonts).
* Production: export glyph outlines from the core (it already parses the font)
  and draw them as `Path2D` on a canvas, or emit SVG `<path>` elements, so
  output does not depend on which fonts the browser has. A custom element
  such as `<formula-core>` can wrap this.
