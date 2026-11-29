// A tiny stand-in for "your Markdown renderer": it knows paragraphs,
// `# headings`, `*emphasis*`, `[links](url)`, `$…$` and `$$…$$`, and builds
// HTML with formula-core's pieces, as a real host would at its math nodes.
// It is sample code, not part of the package.

import { Renderer } from "formula-core";

/** Splits a document into blocks: headings, paragraphs and displays. */
export function parse(markdown) {
    const blocks = [];
    const lines = markdown.split("\n");
    let paragraph = [];
    const flush = () => {
        if (paragraph.length > 0) blocks.push({ kind: "paragraph", text: paragraph.join(" ") });
        paragraph = [];
    };
    for (let i = 0; i < lines.length; i++) {
        const line = lines[i].trim();
        if (line === "$$") {
            flush();
            const body = [];
            while (++i < lines.length && lines[i].trim() !== "$$") body.push(lines[i]);
            blocks.push({ kind: "display", latex: body.join("\n").trim() });
        } else if (line.startsWith("# ")) {
            flush();
            blocks.push({ kind: "heading", text: line.slice(2) });
        } else if (line === "") {
            flush();
        } else {
            paragraph.push(line);
        }
    }
    flush();
    return blocks;
}

/** The pieces of a line of text: text, math, emphasis and links. */
export function inlines(text) {
    const out = [];
    const pattern = /\$([^$]+)\$|\*([^*]+)\*|\[([^\]]+)\]\(([^)]+)\)/g;
    let last = 0;
    for (const m of text.matchAll(pattern)) {
        if (m.index > last) out.push({ kind: "text", text: text.slice(last, m.index) });
        if (m[1] !== undefined) out.push({ kind: "math", latex: m[1] });
        else if (m[2] !== undefined) out.push({ kind: "emphasis", children: inlines(m[2]) });
        else out.push({ kind: "link", href: m[4], children: inlines(m[3]) });
        last = m.index + m[0].length;
    }
    if (last < text.length) out.push({ kind: "text", text: text.slice(last) });
    return out;
}

const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/** Every formula of the blocks, in order, as `Renderer.document` takes them. */
function formulas(blocks) {
    const out = [];
    const walk = (pieces) => {
        for (const p of pieces) {
            if (p.kind === "math") out.push({ latex: p.latex, display: false });
            else if (p.children) walk(p.children);
        }
    };
    for (const b of blocks) {
        if (b.kind === "display") out.push({ latex: b.latex, display: true });
        else walk(inlines(b.text));
    }
    return out;
}

/**
 * The document as HTML. `width` is the text column's width in em (its
 * width in pixels over its font size), for displays.
 */
export function render(markdown, width) {
    // tutorial:document
    const math = new Renderer({ tags: "ams", packages: ["noerrors"] });
    const blocks = parse(markdown);
    // Lay the page's formulas out together, so that numbers continue and
    // \eqref finds every \label; in-line formulas then know those labels.
    const outcomes = math.document(formulas(blocks), width);
    const inline = math.extend(Renderer.labels(outcomes));
    // end
    let next = 0;
    const piece = (p) => {
        switch (p.kind) {
            case "text":
                return escape(p.text);
            case "emphasis":
                return `<em>${p.children.map(piece).join("")}</em>`;
            case "link":
                return `<a href="${escape(p.href)}">${p.children.map(piece).join("")}</a>`;
            default:
                return formula(inline, p.latex, outcomes[next++]);
        }
    };
    let html = "";
    for (const b of blocks) {
        if (b.kind === "heading") {
            html += `<h1>${inlines(b.text).map(piece).join("")}</h1>`;
        } else if (b.kind === "paragraph") {
            html += `<p dir="auto">${inlines(b.text).map(piece).join("")}</p>`;
        } else {
            const outcome = outcomes[next++];
            // tutorial:display
            html += outcome.formula
                ? math.html(b.latex, { display: true, formula: outcome.formula })
                : `<pre class="math-error" title="${escape(outcome.error)}">${escape(b.latex)}</pre>`;
            // end
        }
    }
    return html;
}

/** An in-line formula: wrapped at TeX's break points, or the host's fallback. */
function formula(math, latex, outcome) {
    // tutorial:inline
    if (!outcome.error) return math.html(latex);
    // With noerrors the formula shows its source, red on yellow, as one box;
    // without a formula at all, the host shows the source as code.
    if (outcome.formula) return math.html(latex, { formula: outcome.formula });
    return `<code class="math-error" title="${escape(outcome.error)}">$${escape(latex)}$</code>`;
    // end
}
