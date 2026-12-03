# Web

Bindings: `crates/formula-core-wasm` via `wasm-bindgen`. Layout runs in WASM; the
JavaScript side is a thin zero-copy paint loop over the unified Composition IR
(`IR_VERSION = 1`: `FCTP` binary command tapes + `FCGO` glyph outlines).

The package here (`formula-core`, TypeScript, not published yet) wraps the
WASM module for pages: `Renderer.inline` / `display` (DOM) and `html`
(strings, also on a server) put formulas into a host's own text as
`inline-block`s in em, on the baseline and in `currentColor`; `Formula`
draws as SVG or on a `Canvas2D` (`Path2D`); `Session` supports incremental
sub-millisecond editing with spatial hit-testing, carets, and selection
highlights; `define` registers `<fc-math>`. The
[tutorial](../../docs/tutorial/web.md) walks through it, quoting the sample
page [`samples/web`](../../samples/web) (plus [`samples/web/editor.html`](../../samples/web/editor.html)),
which is also its test:

```bash
platforms/web/build.sh                      # needs wasm-bindgen-cli 0.2.130
cd platforms/web && npm run test:ir         # binary FCTP/FCGO & Canvas2D tests
npx playwright test                         # geometry and screenshots
npm run test:deep                           # the deepest formulas, on a small stack
```

The WASM module underneath:

Exports: `version()`, `font()` (the bundled font's bytes), `metrics()`
(its vertical metrics as JSON: `ascender`, `descender`, `gap`, `ex`,
`cap`, `axis`), `Renderer`, and `Session`.

`new Renderer(options?)` holds the options, a JSON string with every field
optional: `{"overflow": "linebreak", "tags": "ams", "side": "right",
"counter": 0, "labels": {"eq:a": "1"}, "packages": ["physics"]}`, as
MathJax 4's `displayOverflow`, `tags`, `tagSide` and `packages`; `counter`
is the number of equations before the first formula. Its
`formula(latex, display, width?)`, `recover(latex, display, width?)`,
`pieces(latex)` and `document(latex[], display[], width?)` return
`Formula` objects, whose `tape()` (`FCTP`) and `outlines()` (`FCGO`) are
4-byte-aligned little-endian `Uint8Array`s (`1 em == 65536`), with `width`,
`ascent`, `descent`, `start` and `end` (the ink) in em, `alt` (the alt
text), `tags()` and `links()` (JSON), and `svg(size)`.

`Session` (`new Session(display)` or `Session.source(latex, display)`)
maintains incremental CST/IR caches across `reset(latex)` and
`edit(start, end, text)`, exposing `bounds()`, `stats()`, `tape()`,
`outlines()`, `hit(u, v)`, `caret(offset, upstream)` and
`selection(start, end)`.
