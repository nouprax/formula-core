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

Exports: `irVersion()`, `bundledFontData()`,
`renderJson(latex, display, maxWidth?, overflow?)`, `renderSegmentsJson(latex)`,
`renderSvg(latex, display, fontSizePx, maxWidth?, overflow?)`. The SVG already draws glyph outlines
from the bundled font.

Renderer plan:

* Short term: `renderSvg` (outline-based, independent of installed fonts).
* Production: export glyph outlines from the core (it already parses the font)
  and draw them as `Path2D` on a canvas, or emit SVG `<path>` elements, so
  output does not depend on which fonts the browser has. A custom element
  such as `<formula-core>` can wrap this.

Line breaking: `renderJson(latex, true, maxWidth, overflow)` breaks or
scales displayed formulas (`overflow` is `"linebreak"`, `"scale"` or
`"overflow"`, as in MathJax 4). `renderSegmentsJson(latex)` cuts in-line
math into segments; render each as its own `inline-block` so the browser
wraps between them. Separate them with a space sized to `glue_after` em
(e.g. via `word-spacing`): the browser keeps it within a line and drops it
at a line end.
