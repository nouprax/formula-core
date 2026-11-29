// formula-core for the web: formulas as building blocks for a host's rich
// text (docs/platform-api.md). Layout runs in WASM; this module turns its
// packed output into DOM, HTML strings or Canvas2D drawing. Glyphs are drawn
// from their outlines, as a page cannot draw a font's glyph by id.
//
// Every length is in em of the surrounding text, so formulas follow the
// host's font-size, sit on its baseline (vertical-align) and take its color
// (currentColor) without measuring anything in JavaScript.

import initWasm, {
    Renderer as Core,
    type Formula as Laid,
    type InitInput,
    font as bundled,
    metrics as measure,
    version as ir
} from "../pkg/formula_core_wasm.js";
import {
    OP_PATH,
    OP_RULE,
    OP_RUN,
    type GlyphOutlines,
    type PackedList,
    cssColor,
    findOutline,
    pathData,
    readGlyphOutlines,
    readPackedList
} from "./packed.js";

export type { GlyphOutlines, PackedList } from "./packed.js";

/** Loads the WASM module; call once before rendering. */
export async function init(module?: InitInput | Promise<InitInput>): Promise<void> {
    await initWasm(module === undefined ? undefined : { module_or_path: module });
}

/**
 * The bundled math font (New Computer Modern Math, OpenType), e.g. for
 * `new FontFace(name, font())` to set the text in the same face.
 */
export function font(): Uint8Array {
    return bundled();
}

/**
 * The bundled font's vertical metrics in em, positive distances from the
 * baseline: `ex` is the x-height, `cap` the height of capitals, `axis` the
 * math axis (where fraction bars sit).
 */
export interface FontMetrics {
    ascender: number;
    descender: number;
    gap: number;
    ex: number;
    cap: number;
    axis: number;
}

/** The bundled font's `FontMetrics`. */
export function metrics(): FontMetrics {
    return JSON.parse(measure()) as FontMetrics;
}

/** The version of the display list and of its packed form (docs/ir.md). */
export function version(): number {
    return ir();
}

/** MathJax 4's options for the TeX input (all optional). */
export interface Options {
    /** Which displays get automatic numbers, as MathJax's `tags`. */
    tags?: "none" | "ams" | "all";
    /** The side numbers go on, as MathJax's `tagSide`. */
    side?: "right" | "left";
    /** Equations before the first formula. */
    counter?: number;
    /** Labels defined elsewhere and what `\ref` shows for them. */
    labels?: Record<string, string>;
    /** Packages to load beyond the default ones (`"physics"`, `"noerrors"`). */
    packages?: string[];
    /** A display wider than its width: break it (default), scale it or leave it. */
    overflow?: "linebreak" | "scale" | "overflow";
    /** The prefix of the ids of equation anchors that `\ref` links point to (`"eq-"`). */
    prefix?: string;
    /** A package's options, in a block named after it, as MathJax's configuration. */
    [pkg: string]: unknown;
}

export interface Tag {
    text: string;
    number?: number;
    reference: string;
    label?: string;
    x: number;
    y: number;
    width: number;
}

export interface Link {
    label: string;
    defined: boolean;
    x: number;
    y: number;
    width: number;
    height: number;
}

/**
 * A laid-out formula: its metrics in em and what draws it. Hosts that lay
 * text out themselves use it directly (`draw`, `svg`).
 */
export class Formula {
    /** The advance: where text after the formula starts. */
    readonly width: number;
    readonly ascent: number;
    readonly descent: number;
    /** What is drawn spans [start, end], left to right; italic glyphs overhang the advance. */
    readonly start: number;
    readonly end: number;
    /** A description for accessibility (its source, white space collapsed). */
    readonly alt: string;
    readonly list: PackedList;
    readonly outlines: GlyphOutlines;
    readonly tags: Tag[];
    readonly links: Link[];

    /** @internal */
    constructor(formula: Laid) {
        this.list = readPackedList(formula.packed());
        this.outlines = readGlyphOutlines(formula.outlines());
        this.width = this.list.width;
        this.ascent = this.list.ascent;
        this.descent = this.list.descent;
        this.start = this.list.start;
        this.end = this.list.end;
        this.alt = formula.alt;
        this.tags = JSON.parse(formula.tags()) as Tag[];
        this.links = JSON.parse(formula.links()) as Link[];
        formula.free();
    }

    /** The SVG elements that draw it, in em, origin at the left end of the baseline. */
    content(): string {
        const l = this.list;
        let out = "";
        this.paint({
            run: (d, color) => (out += `<path fill="${cssColor(l, color)}" d="${d}"/>`),
            rule: (x, y, w, h, color) =>
                (out += `<rect fill="${cssColor(l, color)}" x="${x}" y="${y}" width="${w}" height="${h}"/>`),
            path: (d, color) => (out += `<path fill="${cssColor(l, color)}" d="${d}"/>`)
        });
        return out;
    }

    /** Walks the ops in painting order, a glyph run as the path data of its outlines. */
    private paint(to: {
        run(d: string, color: number): void;
        rule(x: number, y: number, w: number, h: number, color: number): void;
        path(d: string, color: number): void;
    }): void {
        const { runs, glyphs, rules, paths } = this.list;
        let run = 0;
        let rule = 0;
        let path = 0;
        for (const op of this.list.ops) {
            if (op === OP_RUN) {
                let d = "";
                for (let g = runs.start[run]; g < runs.start[run + 1]; g++) {
                    const i = findOutline(this.outlines, glyphs.ids[g]);
                    if (i >= 0) {
                        const [x, y] = [glyphs.positions[2 * g], glyphs.positions[2 * g + 1]];
                        d += pathData(this.outlines.paths, i, runs.scale[run], x, y);
                    }
                }
                to.run(d, runs.color[run]);
                run++;
            } else if (op === OP_RULE) {
                const b = rules.boxes;
                to.rule(b[4 * rule], b[4 * rule + 1], b[4 * rule + 2], b[4 * rule + 3], rules.color[rule]);
                rule++;
            } else if (op === OP_PATH) {
                to.path(pathData(paths, path), paths.color[path]);
                path++;
            }
        }
    }

    /**
     * An `<svg>` as wide as the ink and as tall as the formula, in em: place
     * its left edge `start` em from the formula's origin and its top
     * `ascent` em above the baseline.
     */
    svg(): string {
        const w = this.end - this.start;
        const h = this.ascent + this.descent;
        return (
            `<svg xmlns="http://www.w3.org/2000/svg" aria-hidden="true" focusable="false" ` +
            `viewBox="${this.start} ${-this.ascent} ${w} ${h}" ` +
            `style="position:absolute;left:${this.start}em;top:0;width:${w}em;height:${h}em;overflow:visible">` +
            `${this.content()}</svg>`
        );
    }

    /**
     * Draws it on a canvas with its baseline origin at (x, y), `size`
     * pixels to the em; items without a color take `ctx.fillStyle`.
     */
    draw(ctx: CanvasRenderingContext2D, x: number, y: number, size: number): void {
        const l = this.list;
        const text = ctx.fillStyle;
        const fill = (color: number): void => {
            ctx.fillStyle = color === 0 ? text : cssColor(l, color);
        };
        ctx.save();
        ctx.translate(x, y);
        ctx.scale(size, size);
        this.paint({
            run: (d, color) => {
                fill(color);
                ctx.fill(new Path2D(d));
            },
            rule: (rx, ry, w, h, color) => {
                fill(color);
                ctx.fillRect(rx, ry, w, h);
            },
            path: (d, color) => {
                fill(color);
                ctx.fill(new Path2D(d));
            }
        });
        ctx.restore();
        ctx.fillStyle = text;
    }
}

/** A piece of an in-line formula, as the core cuts it (docs/ir.md, "Line breaking"). */
export interface Piece {
    formula: Formula;
    /** 10000: never break after it; -10000: always. */
    penalty: number;
    /** The space (em) before the next piece, dropped at a line break. */
    glue: number;
    /**
     * Drawn at the end of the line if it breaks after this piece: the
     * pre-break material of TeX's `\discretionary` (the `×` of `\*`).
     */
    discretionary?: Formula;
}

/**
 * A formula of `recover` or `document`: laid out, or why not; both with
 * `noerrors`, which shows a formula with an error as its source.
 */
export interface Outcome {
    formula?: Formula;
    error?: string;
}

/** Where `html`, `inline` and `display` put a formula, and how wide. */
export interface Place {
    /** A displayed formula (a block of its own) rather than an in-line one. */
    display?: boolean;
    /** The width (em) a display may take: the text's width over its font size. */
    width?: number;
    /**
     * A formula already laid out, e.g. by `document` or `recover`; an
     * in-line one is then one box, with no line breaks inside.
     */
    formula?: Formula;
}

const escape = (s: string): string =>
    s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

const em = (v: number): string => `${Math.round(v * 10000) / 10000}em`;

/** Hidden text holding the source, so that copying the formula gives it back. */
const source = (latex: string, display: boolean): string =>
    `<span class="fc-source" aria-hidden="true" style="position:absolute;width:1px;height:1px;overflow:hidden;` +
    `clip-path:inset(50%);white-space:nowrap">${escape(display ? `$$${latex}$$` : `$${latex}$`)}</span>`;

/**
 * Renders formulas with one set of options, which the host creates and
 * keeps. It holds nothing between calls: the same input gives the same
 * output, whatever was rendered before.
 */
export class Renderer {
    private readonly core: Core;
    private readonly prefix: string;

    constructor(readonly options: Options = {}) {
        const { prefix, ...rest } = options;
        this.core = new Core(JSON.stringify(rest));
        this.prefix = prefix ?? "eq-";
    }

    /** These options with more labels defined (e.g. from `Renderer.labels`). */
    extend(labels: Record<string, string>): Renderer {
        return new Renderer({ ...this.options, labels: { ...this.options.labels, ...labels } });
    }

    /** One formula, measured; `width` (em) is the width a display may take. */
    formula(latex: string, display = false, width?: number): Formula {
        return new Formula(this.core.formula(latex, display, width));
    }

    /**
     * `formula`, and with the `noerrors` package a formula with an error is
     * laid out as its source and comes with its error; throws otherwise.
     */
    recover(latex: string, display = false, width?: number): Outcome {
        return outcome(this.core.recover(latex, display, width));
    }

    /** An in-line formula cut where TeX allows a line break. */
    pieces(latex: string): Piece[] {
        return this.core.pieces(latex).map((s) => {
            const pre = s.discretionary;
            const piece: Piece = {
                formula: new Formula(s.formula),
                penalty: s.penalty,
                glue: s.glue,
                discretionary: pre ? new Formula(pre) : undefined
            };
            s.free();
            return piece;
        });
    }

    /**
     * A page's formulas in order, numbered together; `\ref` sees every
     * `\label`, even a later one.
     */
    document(formulas: { latex: string; display: boolean }[], width?: number): Outcome[] {
        return this.core
            .document(
                formulas.map((f) => f.latex),
                Uint8Array.from(formulas, (f) => (f.display ? 1 : 0)),
                width
            )
            .map(outcome);
    }

    /** The labels a document's formulas define, for `extend`. */
    static labels(outcomes: Outcome[]): Record<string, string> {
        const labels: Record<string, string> = {};
        for (const o of outcomes) {
            for (const t of o.formula?.tags ?? []) {
                if (t.label) labels[t.label] = t.reference;
            }
        }
        return labels;
    }

    /**
     * A formula as HTML, for hosts that build HTML strings (and for
     * rendering on a server). In-line, one box per piece on the
     * baseline with breakable spaces between them; after it is in the
     * page, `reflow` shows a `\*`'s `×` where a line broke. Displayed, a
     * block `width` em wide, centered, or at the start of the line when
     * numbered (a numbered display is as wide as `width`).
     */
    html(latex: string, place: Place = {}): string {
        return place.display ? this.block(latex, place) : this.run(latex, place.formula);
    }

    /** An in-line formula as a DOM node (`html`'s). */
    inline(latex: string, place: Pick<Place, "formula"> = {}, doc: Document = document): HTMLElement {
        return element(doc, this.run(latex, place.formula));
    }

    /** A displayed formula as a DOM node (`html`'s). */
    display(latex: string, place: Omit<Place, "display"> = {}, doc: Document = document): HTMLElement {
        return element(doc, this.block(latex, place));
    }

    private run(latex: string, formula?: Formula): string {
        const pieces: Piece[] = formula ? [{ formula, penalty: 10000, glue: 0 }] : this.pieces(latex);
        const alt = escape(pieces[0]?.formula.alt ?? latex);
        // Pieces with no break between them share a run, which never wraps.
        const open = (back: number): string =>
            `<span class="fc-run" style="white-space:nowrap${back ? `;margin-left:${em(-back)}` : ""}">`;
        // dir="ltr" isolates the formula: in right-to-left text its boxes,
        // which hold no letters, would otherwise run right to left.
        let html = `<span class="fc-math" role="math" dir="ltr" aria-label="${alt}">${source(latex, false)}${open(0)}`;
        pieces.forEach((p, i) => {
            html += this.box(p.formula);
            // A discretionary's × ends the run, hidden until the line breaks
            // there, so the line must have room for it to break there, as TeX
            // counts the pre-break material. What follows the break takes
            // its width back, unless it starts the next line (`reflow`).
            const d = p.discretionary;
            if (d) html += frame("fc-break", d, "visibility:hidden");
            const back = d?.width ?? 0;
            const last = i === pieces.length - 1;
            if (p.penalty <= -10000) {
                html += `</span><br>${last ? "" : open(0)}`;
            } else if (p.penalty < 10000) {
                // A break may come only between runs, where the glue is a
                // space the browser drops at a line end, as TeX drops glue.
                // After the last run comes the text: a break that ends the
                // formula (a final \allowbreak or \*) stays, as in TeX, and
                // an empty box after it shows where the text goes on.
                html += `</span>${glue(p.glue)}`;
                if (!last) html += open(back);
                else if (d)
                    html += `<span class="fc-end" style="display:inline-block;margin-left:${em(-back)}"></span>`;
            } else if (!last) {
                if (p.glue > 0) html += glue(p.glue);
            } else {
                html += "</span>";
            }
        });
        return `${html}</span>`;
    }

    private block(latex: string, place: Omit<Place, "display">): string {
        const f = place.formula ?? this.formula(latex, true, place.width);
        const align = f.tags.length > 0 ? "left" : "center";
        return (
            `<div class="fc-display" role="math" dir="ltr" aria-label="${escape(f.alt)}" ` +
            `style="text-align:${align};margin:0.5em 0">${source(latex, true)}${this.box(f)}</div>`
        );
    }

    /** A formula's box, with anchors for its numbers and links for its references. */
    private box(f: Formula): string {
        let html = "";
        for (const t of f.tags) {
            if (t.label) {
                html +=
                    `<span id="${escape(this.prefix + t.label)}" style="position:absolute;` +
                    `left:${em(t.x)};top:${em(f.ascent + t.y - 1)};width:${em(t.width)};height:1em"></span>`;
            }
        }
        for (const l of f.links) {
            // The link's name is what the reference shows, where the labels
            // are known, else the label itself.
            const name = this.options.labels?.[l.label] ?? l.label;
            html +=
                `<a class="fc-link" href="#${escape(this.prefix + l.label)}" aria-label="${escape(name)}" style="position:absolute;` +
                `left:${em(l.x)};top:${em(f.ascent + l.y)};width:${em(l.width)};height:${em(l.height)}"></a>`;
        }
        // Not hidden from assistive technology, so that its links are not:
        // the drawing itself (the svg) is.
        return frame("fc-box", f, "", html, false);
    }
}

/**
 * An inline-block as wide as a formula's advance, from its ascent above to
 * its descent below the baseline, drawing it.
 */
function frame(name: string, f: Formula, style: string, extra = "", hidden = true): string {
    return (
        `<span class="${name}"${hidden ? ' aria-hidden="true"' : ""} style="display:inline-block;position:relative;` +
        `width:${em(f.width)};height:${em(f.ascent + f.descent)};vertical-align:${em(-f.descent)};` +
        `text-indent:0;line-height:normal;${style}">${f.svg()}${extra}</span>`
    );
}

function outcome(o: { formula?: Laid; error?: string; free(): void }): Outcome {
    const f = o.formula;
    const out: Outcome = { formula: f ? new Formula(f) : undefined, error: o.error };
    o.free();
    return out;
}

/**
 * A space `width` em wide: a real (collapsible) space, so the browser may
 * break there and drops it at a line end. Its own font size is 0, so its
 * width is the word spacing alone, which it inherits already computed in
 * the text's em.
 */
const glue = (width: number): string =>
    `<span class="fc-glue" style="word-spacing:${em(width)}"><span style="font-size:0"> </span></span>`;

/** Where a box's baseline is on the page: its bottom less its descent (an empty box sits on it). */
function baseline(box: HTMLElement): number {
    const descent = -(parseFloat(box.style.verticalAlign) || 0) * parseFloat(getComputedStyle(box).fontSize);
    return box.getBoundingClientRect().bottom - descent;
}

function element(doc: Document, html: string): HTMLElement {
    const t = doc.createElement("template");
    t.innerHTML = html;
    return t.content.firstElementChild as HTMLElement;
}

/**
 * Shows the material of a `\*` (a `×`) at the end of each line that broke
 * after its piece, and hides it elsewhere. Call it after inserting
 * formulas and whenever the text is laid out again; `observe` does the
 * latter.
 */
export function reflow(root: ParentNode = document): void {
    const breaks: { mark: HTMLElement; box: HTMLElement; after: HTMLElement }[] = [];
    for (const mark of Array.from(root.querySelectorAll<HTMLElement>(".fc-break"))) {
        const box = mark.previousElementSibling as HTMLElement | null;
        // What comes after the break: the next run, or the empty box where
        // the text after the formula goes on.
        let after = mark.closest(".fc-run")?.nextElementSibling as HTMLElement | null | undefined;
        while (after && !after.matches(".fc-run, .fc-end")) after = after.nextElementSibling as HTMLElement | null;
        if (!box || !after) continue;
        // Start from no breaks: what follows each hidden × takes back its
        // width, so a wider column can join lines that a narrower one broke.
        mark.style.visibility = "hidden";
        after.style.marginLeft = `-${mark.style.width}`;
        breaks.push({ mark, box, after });
    }
    // In order: each change moves only what comes after it.
    for (const { mark, box, after } of breaks) {
        const first = after.matches(".fc-end") ? after : after.querySelector<HTMLElement>(".fc-box");
        // Compare baselines: a tall box's top is above a short one's on the
        // same line.
        if (!first || baseline(first) <= baseline(box) + 1) continue;
        mark.style.visibility = "visible";
        after.style.marginLeft = "0";
    }
}

/** Calls `reflow(root)` whenever `root` changes size; returns a function that stops it. */
export function observe(root: HTMLElement): () => void {
    const observer = new ResizeObserver(() => reflow(root));
    observer.observe(root);
    reflow(root);
    return () => observer.disconnect();
}

/**
 * Defines a custom element (`<fc-math>` by default) that renders its text
 * with `renderer`: `<fc-math>e^{i\\pi}</fc-math>` in-line,
 * `<fc-math display>…</fc-math>` displayed, its `width` attribute in em.
 */
export function define(renderer: Renderer, name = "fc-math"): void {
    if (customElements.get(name)) return;
    customElements.define(
        name,
        class extends HTMLElement {
            private latex?: string;

            connectedCallback(): void {
                this.latex ??= this.textContent ?? "";
                const width = this.getAttribute("width");
                const node = this.hasAttribute("display")
                    ? renderer.display(this.latex, { width: width ? Number(width) : undefined }, this.ownerDocument)
                    : renderer.inline(this.latex, {}, this.ownerDocument);
                this.replaceChildren(node);
                reflow(this);
            }
        }
    );
}
