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
`renderJson(latex, display, maxWidth?, overflow?, numbering?)`,
`renderSegmentsJson(latex, numbering?)`,
`renderDocumentJson(formulas, maxWidth?, overflow?, numbering?)`,
`renderRecoverJson(latex, display, maxWidth?, overflow?, numbering?)`,
`renderSvg(latex, display, fontSizePx, maxWidth?, overflow?, numbering?)`. The SVG already draws glyph outlines
from the bundled font.

`new Renderer(numbering?, overflow?)` renders without JSON:
`formula(latex, display, maxWidth?)`, `formulaRecover(...)`,
`segments(latex)` and `document(latex[], display[], maxWidth?)` return
`Formula` objects, whose `packed()` and `glyphOutlines()` are the packed
form of [docs/ir.md](../../docs/ir.md#packed-form) as a `Uint8Array`,
with `width`, `ascent`, `descent`, `inkLeft`, `inkRight` and `altText`.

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
at a line end. A segment's `pre_break` (from `\*`), if not null, is drawn at
the end of the line when the line breaks after it.

Equation numbers: pass a JSON `numbering` argument to `renderJson` or
`renderSvg`, e.g. `{"tags": "ams", "tagSide": "right", "equationCounter": 0,
"labels": {"eq:a": "1"}}`, as MathJax 4's `tags` and `tagSide`. A numbered
display is as wide as `maxWidth`: place it at the start of the line instead
of centering it. Turn each of its `links` into an `<a>` over that area, with
an `id` on each tag's position as the target. For a page,
`renderDocumentJson('[{"latex": "...", "display": true}, ...]', maxWidth,
overflow, numbering)` numbers all formulas in order and resolves
references, even to later equations.

Packages: `numbering` also takes `"packages": [...]` (MathJax's names) and
each package's options in a block named after it, as MathJax's
configuration has them: `{"packages": ["tagformat", "setoptions"],
"tagformat": {"number": "A{n}", "tag": "[{tag}]"}, "setoptions":
{"allowOptions": {"ams": false}}}` (tagformat's functions are templates;
a nested object is read as dotted keys, `allowOptions.ams`).

Errors: with `"packages": ["noerrors"]`, `renderRecoverJson` returns
`{"list": {...}, "error": "message"}` for a formula with an error, the list
showing its source (red on yellow), and `{"list": {...}, "error": null}`
otherwise; `renderDocumentJson` gives such a formula both `list` and
`error`.
