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

Exports: `version()`, `font()` (the bundled font's bytes), `metrics()`
(its vertical metrics as JSON: `ascender`, `descender`, `gap`, `ex`,
`cap`, `axis`) and `Renderer`.

`new Renderer(options?)` holds the options, a JSON string with every field
optional: `{"overflow": "linebreak", "tags": "ams", "side": "right",
"counter": 0, "labels": {"eq:a": "1"}, "packages": ["physics"]}`, as
MathJax 4's `displayOverflow`, `tags`, `tagSide` and `packages`; `counter`
is the number of equations before the first formula. Its
`formula(latex, display, width?)`, `recover(latex, display, width?)`,
`segments(latex)` and `document(latex[], display[], width?)` return
`Formula` objects, whose `packed()` and `outlines()` are the packed form of
[docs/ir.md](../../docs/ir.md#packed-form) as a `Uint8Array`, with `width`,
`ascent`, `descent`, `left` and `right` (the ink) in em, `alt` (the alt
text), `tags()` and `links()` (JSON), `svg(size)` (an SVG drawn from the
bundled font's outlines, `size` px to the em) and `json()` (the display
list).

Line breaking: `formula(latex, true, width)` breaks or scales a displayed
formula wider than `width` em, per the `overflow` option (`"linebreak"`,
`"scale"` or `"overflow"`, as in MathJax 4). `segments(latex)` cuts in-line
math into segments; render each as its own `inline-block` so the browser
wraps between them. Separate them with a space sized to `glue` em (e.g. via
`word-spacing`): the browser keeps it within a line and drops it at a line
end. A segment's `discretionary` (from `\*`), if not null, is drawn at the
end of the line when the line breaks after it.

Equation numbers: a numbered display is as wide as `width`: place it at the
start of the line instead of centering it. Turn each of its `links` into an
`<a>` over that area, with an `id` on each tag's position as the target. For
a page, `document(latex[], display[], width)` numbers all formulas in order
and resolves references, even to later equations.

Packages: the options also take each package's options in a block named
after it, as MathJax's configuration has them: `{"packages": ["tagformat",
"setoptions"], "tagformat": {"number": "A{n}", "tag": "[{tag}]"},
"setoptions": {"allowOptions": {"ams": false}}}` (tagformat's functions are
templates; a nested object is read as dotted keys, `allowOptions.ams`).

Errors: with `"packages": ["noerrors"]`, `recover` returns an `Outcome`
whose `formula` shows a formula with an error as its source (red on yellow)
and whose `error` is the message (`undefined` otherwise); `document` gives
such a formula both. A formula `document` cannot lay out has only an
`error`.
