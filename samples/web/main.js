// The sample page: the same document through the HTML-string host, a DOM
// insertion, the custom element and Canvas2D.

import { Renderer, define, font, init, observe } from "formula-core";
import { render } from "./host.js";

// tutorial:init
await init(); // loads the WASM module once
const math = new Renderer();
// end

// tutorial:font
// Optional: set the text in the formulas' face (Computer Modern), as LaTeX
// does. Formulas look the same in any text font.
const face = new FontFace("Computer Modern", font());
document.fonts.add(await face.load());
// end

// The document, through the Markdown-like host (HTML strings).
const column = document.getElementById("document");
const markdown = await (await fetch(column.dataset.source)).text();
const size = parseFloat(getComputedStyle(column).fontSize);
// tutorial:width
column.innerHTML = render(markdown, column.clientWidth / size);
observe(column); // shows a \*'s × where a line breaks after it
// end

// tutorial:dom
const paragraph = document.getElementById("dom");
paragraph.append(" ", math.inline("\\pi r^2"), ".");
// end

// tutorial:element
define(math); // <fc-math> and <fc-math display>
// end

// tutorial:canvas
const canvas = document.getElementById("canvas");
const ctx = canvas.getContext("2d");
ctx.fillStyle = getComputedStyle(canvas).color;
math.formula("\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", true).draw(ctx, 16, 64, 32);
// end

document.documentElement.dataset.ready = "true";
