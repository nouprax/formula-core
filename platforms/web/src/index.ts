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
    /** What is drawn spans [left, right]; italic glyphs overhang the advance. */
    readonly left: number;
    readonly right: number;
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
        this.left = this.list.left;
        this.right = this.list.right;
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
     * its left edge `left` em from the formula's origin and its top
     * `ascent` em above the baseline.
     */
    svg(): string {
        const w = this.right - this.left;
        const h = this.ascent + this.descent;
        return (
            `<svg xmlns="http://www.w3.org/2000/svg" aria-hidden="true" focusable="false" ` +
            `viewBox="${this.left} ${-this.ascent} ${w} ${h}" ` +
            `style="position:absolute;left:${this.left}em;top:0;width:${w}em;height:${h}em;overflow:visible">` +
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
export interface Segment {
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
export interface Placement {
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
    segments(latex: string): Segment[] {
        return this.core.segments(latex).map((s) => {
            const pre = s.discretionary;
            const segment: Segment = {
                formula: new Formula(s.formula),
                penalty: s.penalty,
                glue: s.glue,
                discretionary: pre ? new Formula(pre) : undefined
            };
            s.free();
            return segment;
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
     * rendering on a server). In-line, one box per segment on the
     * baseline with breakable spaces between them; after it is in the
     * page, `reflow` shows a `\*`'s `×` where a line broke. Displayed, a
     * block `width` em wide, centered, or at the start of the line when
     * numbered (a numbered display is as wide as `width`).
     */
    html(latex: string, placement: Placement = {}): string {
        return placement.display ? this.block(latex, placement) : this.run(latex, placement.formula);
    }

    /** An in-line formula as a DOM node (`html`'s). */
    inline(latex: string, placement: Pick<Placement, "formula"> = {}, doc: Document = document): HTMLElement {
        return element(doc, this.run(latex, placement.formula));
    }

    /** A displayed formula as a DOM node (`html`'s). */
    display(latex: string, placement: Omit<Placement, "display"> = {}, doc: Document = document): HTMLElement {
        return element(doc, this.block(latex, placement));
    }

    private run(latex: string, formula?: Formula): string {
        const segments: Segment[] = formula ? [{ formula, penalty: 10000, glue: 0 }] : this.segments(latex);
        const alt = escape(segments[0]?.formula.alt ?? latex);
        const open = `<span class="fc-group" style="white-space:nowrap">`;
        // dir="ltr" isolates the formula: in right-to-left text its boxes,
        // which hold no letters, would otherwise run right to left.
        let html = `<span class="fc-math" role="math" dir="ltr" aria-label="${alt}">${source(latex, false)}${open}`;
        segments.forEach((s, i) => {
            html += this.box(s.formula, s.discretionary);
            // After the last group comes the text: a break that ends the
            // formula (a final \\ or \allowbreak) stays, as in TeX.
            const next = i === segments.length - 1 ? "" : open;
            if (s.penalty <= -10000) {
                html += `</span><br>${next}`;
            } else if (s.penalty < 10000) {
                // A break may come only between groups, where the glue is a
                // space the browser drops at a line end, as TeX drops glue.
                html += `</span>${glue(s.glue)}${next}`;
            } else if (next) {
                if (s.glue > 0) html += glue(s.glue);
            } else {
                html += "</span>";
            }
        });
        return `${html}</span>`;
    }

    private block(latex: string, placement: Omit<Placement, "display">): string {
        const f = placement.formula ?? this.formula(latex, true, placement.width);
        const align = f.tags.length > 0 ? "left" : "center";
        return (
            `<div class="fc-display" role="math" dir="ltr" aria-label="${escape(f.alt)}" ` +
            `style="text-align:${align};margin:0.5em 0">${source(latex, true)}${this.box(f)}</div>`
        );
    }

    /** A box as wide as the advance, from ascent above to descent below the baseline. */
    private box(f: Formula, discretionary?: Formula): string {
        let html =
            `<span class="fc-box" aria-hidden="true" style="display:inline-block;position:relative;` +
            `width:${em(f.width)};height:${em(f.ascent + f.descent)};vertical-align:${em(-f.descent)};` +
            `text-indent:0;line-height:normal">${f.svg()}`;
        for (const t of f.tags) {
            if (t.label) {
                html +=
                    `<span id="${escape(this.prefix + t.label)}" style="position:absolute;` +
                    `left:${em(t.x)};top:${em(f.ascent + t.y - 1)};width:${em(t.width)};height:1em"></span>`;
            }
        }
        for (const l of f.links) {
            html +=
                `<a class="fc-link" href="#${escape(this.prefix + l.label)}" style="position:absolute;` +
                `left:${em(l.x)};top:${em(f.ascent + l.y)};width:${em(l.width)};height:${em(l.height)}"></a>`;
        }
        if (discretionary) {
            const d = discretionary;
            html +=
                `<span class="fc-break" style="display:none;position:absolute;left:${em(f.width)};` +
                `top:${em(f.ascent - d.ascent)};width:${em(d.width)};` +
                `height:${em(d.ascent + d.descent)}">${d.svg()}</span>`;
        }
        return `${html}</span>`;
    }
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

/** Where a box's baseline is on the page: its bottom less its descent. */
function baseline(box: HTMLElement): number {
    const descent = -parseFloat(box.style.verticalAlign) * parseFloat(getComputedStyle(box).fontSize);
    return box.getBoundingClientRect().bottom - descent;
}

function element(doc: Document, html: string): HTMLElement {
    const t = doc.createElement("template");
    t.innerHTML = html;
    return t.content.firstElementChild as HTMLElement;
}

/**
 * Shows the material of a `\*` (a `×`) at the end of each line that broke
 * after its segment, and hides it elsewhere. Call it after inserting
 * formulas and whenever the text is laid out again; `observe` does the
 * latter.
 */
export function reflow(root: ParentNode = document): void {
    for (const mark of Array.from(root.querySelectorAll<HTMLElement>(".fc-break"))) {
        const box = mark.parentElement;
        let next = mark.closest(".fc-group")?.nextElementSibling;
        while (next && !next.classList.contains("fc-group")) next = next.nextElementSibling;
        const first = next?.querySelector<HTMLElement>(".fc-box");
        // Compare baselines: a tall box's top is above a short one's on the
        // same line.
        const broke = !!box && !!first && baseline(first) > baseline(box) + 1;
        mark.style.display = broke ? "block" : "none";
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
