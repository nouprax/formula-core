# Math in your web text

This tutorial puts TeX formulas into text that your own code lays out: a
Markdown renderer, a chat view, an editor preview. formula-core lays the
formula out (in WebAssembly) and hands you boxes that sit in your text as
the browser lays it out: on the baseline, at the text's size and color,
wrapping between them where TeX would break a line.

Every snippet below is quoted from the sample page,
[`samples/web`](../../samples/web), which renders
[`samples/document.md`](../../samples/document.md) and is the package's
integration test. To run it:

```sh
platforms/web/build.sh            # WASM into platforms/web/pkg, TypeScript into dist
node samples/web/serve.mjs        # then open http://localhost:8080/samples/web/
```

## Load it once

```js samples/web/main.js#init
await init(); // loads the WASM module once
const math = new Renderer();
```

`Renderer` holds options (`tags`, `labels`, `packages`, `overflow`, …,
MathJax 4's names) and nothing else: the same input always gives the same
output, so you can make one per page, or one per set of options.

Lengths are in em of the surrounding text. As in TeX, 1 em of a formula is
1 em of its text, so a formula follows `font-size` and needs no measuring
in JavaScript. The text font does not matter; the sample sets its text in
the formulas' own face, which is optional:

```js samples/web/main.js#font
// Optional: set the text in the formulas' face (Computer Modern), as LaTeX
// does. Formulas look the same in any text font.
const face = new FontFace("Computer Modern", font());
document.fonts.add(await face.load());
```

## In-line formulas in your text

At an in-line math node, insert `math.inline(latex)` (a DOM node) or
`math.html(latex)` (a string, for renderers that build HTML). It is a
`<span role="math">` with one `inline-block` per piece TeX may break
between, joined by spaces the browser drops at a line end, so a long
formula wraps with the paragraph:

```js samples/web/main.js#dom
const paragraph = document.getElementById("dom");
paragraph.append(" ", math.inline("\\pi r^2"), ".");
```

The pieces use `currentColor`, so they take the text's color (and dark
mode), unless the formula sets its own with `\color`. Copying the text gives
back `$latex$`.

A `\*` (a discretionary times) shows `×` only where the line breaks after
it, which is known only once the browser has laid the text out. `observe`
keeps that up to date as the text reflows:

```js samples/web/main.js#width
column.innerHTML = render(markdown, column.clientWidth / size);
observe(column); // shows a \*'s × where a line breaks after it
```

## Displays, numbers and references

A displayed formula takes the width of your text column, in em: `width`
above is the column's width over its font size. Pass the page's formulas
to `document`, in order, so that equation numbers continue and `\eqref`
sees every `\label`, even a later one; in-line formulas get those labels
through `extend`:

```js samples/web/host.js#document
const math = new Renderer({ tags: "ams", packages: ["noerrors"] });
const blocks = parse(markdown);
// Lay the page's formulas out together, so that numbers continue and
// \eqref finds every \label; in-line formulas then know those labels.
const outcomes = math.document(formulas(blocks), width);
const inline = math.extend(Renderer.labels(outcomes));
```

Then use each display as `document` laid it out. A numbered display is as
wide as `width` and starts the line; each number gets an anchor
(`id="eq-<label>"`) that `\eqref` links to:

```js samples/web/host.js#display
html += outcome.formula
    ? math.html(b.latex, { display: true, formula: outcome.formula })
    : `<pre class="math-error" title="${escape(outcome.error)}">${escape(b.latex)}</pre>`;
```

## Formulas with errors

With the `noerrors` package, a formula with an error is laid out as its
source, red on yellow, as MathJax shows it, and comes with its error. It is
your choice what to show; the sample uses the recovered formula, or its own
fallback:

```js samples/web/host.js#inline
if (!outcome.error) return math.html(latex);
// With noerrors the formula shows its source, red on yellow, as one box;
// without a formula at all, the host shows the source as code.
if (outcome.formula) return math.html(latex, { formula: outcome.formula });
return `<code class="math-error" title="${escape(outcome.error)}">$${escape(latex)}$</code>`;
```

## Without a host

`define` registers `<fc-math>` for pages that write math by hand:

```js samples/web/main.js#element
define(math); // <fc-math> and <fc-math display>
```

and a `Formula` draws itself on a canvas, its baseline origin at (x, y),
`size` pixels to the em, uncolored parts in `fillStyle`:

```js samples/web/main.js#canvas
const canvas = document.getElementById("canvas");
const ctx = canvas.getContext("2d");
ctx.fillStyle = getComputedStyle(canvas).color;
math.formula("\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", true).draw(ctx, 16, 64, 32);
```

## What you get from a formula

`math.formula(latex, display, width)` returns a `Formula`: `width` (the
advance), `ascent` and `descent` in em, the ink's `left` and `right` (italic
letters can overhang the advance), `alt` (a description for accessibility),
`tags` and `links`, `svg()`, `draw()`, and `list`, the packed display list
itself ([docs/ir.md](../ir.md#packed-form)) for drawing it any other way.
