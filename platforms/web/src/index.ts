// formula-core for the web: formulas as building blocks for a host's rich
// text (docs/platform-api.md), plus incremental interactive editing via
// `Session`. Layout runs in WASM; this module decodes `FCTP` binary tapes
// (`tape()`) and `FCGO` glyph outlines (`outlines()`) into DOM, HTML strings,
// SVG, or Canvas2D (`Path2D`) drawing.
//
// Every length on `Formula` is in em of the surrounding text, so formulas
// follow the host's font-size, sit on its baseline (vertical-align) and take
// its color (currentColor) without measuring anything in JavaScript.

import initWasm, {
    Renderer as Core,
    Session as WasmSession,
    type Formula as Laid,
    type InitInput,
    font as bundled,
    metrics as measure,
    version as ir
} from "../pkg/formula_core_wasm.js";
import { type CaretGeometry, type SelectionRect, canvasToEm, drawCaret, drawSelection, drawTape } from "./canvas.js";
import {
    CaretSide,
    FontSlot,
    FrameRole,
    IR_VERSION,
    ONE_EM,
    OP_DRAW_CHAR,
    OP_DRAW_LINE,
    OP_FILL_CONTOUR,
    OP_FILL_RECT,
    OP_STROKE_RECT,
    PAINT_FIXED_SRGB,
    PAINT_INHERIT,
    PAINT_SEMANTIC,
    SLANT_CROSS,
    SLANT_DOWN,
    SLANT_UP,
    ThemeSlot,
    VERB_CLOSE,
    VERB_CUBIC,
    VERB_LINE,
    VERB_MOVE,
    VERB_QUAD,
    type FlatCmd,
    type OutlinePaths,
    type PathStep,
    type ShapeOutlines,
    type Tape,
    type TapeBoundsEm,
    type TapeLink,
    type TapeMark,
    type ThemePalette,
    findOutline,
    readCmd,
    readOutlines,
    readStep,
    readTape,
    resolvePaint,
    tapeSvgContent
} from "./ir.js";

export {
    CaretSide,
    FontSlot,
    FrameRole,
    IR_VERSION,
    ONE_EM,
    OP_DRAW_CHAR,
    OP_DRAW_LINE,
    OP_FILL_CONTOUR,
    OP_FILL_RECT,
    OP_STROKE_RECT,
    PAINT_FIXED_SRGB,
    PAINT_INHERIT,
    PAINT_SEMANTIC,
    SLANT_CROSS,
    SLANT_DOWN,
    SLANT_UP,
    ThemeSlot,
    VERB_CLOSE,
    VERB_CUBIC,
    VERB_LINE,
    VERB_MOVE,
    VERB_QUAD,
    canvasToEm,
    drawCaret,
    drawSelection,
    drawTape,
    findOutline,
    readCmd,
    readOutlines,
    readStep,
    readTape,
    resolvePaint,
    tapeSvgContent
};
export type {
    CaretGeometry,
    FlatCmd,
    OutlinePaths,
    PathStep,
    SelectionRect,
    ShapeOutlines,
    Tape,
    TapeBoundsEm,
    TapeLink,
    TapeMark,
    ThemePalette
};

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

/** The Composition IR version (`1`). */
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

interface RawTagJson {
    text: string;
    number?: number | null;
    reference: string;
    label?: string | null;
    x?: number;
    y?: number;
    u?: number;
    v?: number;
    width: number;
}

interface RawLinkJson {
    label: string;
    defined: boolean;
    x?: number;
    y?: number;
    width: number;
    height?: number;
    u?: number;
    v?: number;
    ascent?: number;
    descent?: number;
}

function normalizeTags(json: string, fallback: readonly TapeMark[]): Tag[] {
    const raw = JSON.parse(json) as RawTagJson[];
    if (raw.length === 0 && fallback.length > 0) {
        return fallback.map((m) => ({
            text: m.text,
            number: m.number,
            reference: m.reference,
            label: m.label,
            x: m.u / ONE_EM,
            y: -m.v / ONE_EM,
            width: m.width / ONE_EM
        }));
    }
    return raw.map((t) => {
        if (typeof t.x === "number" && typeof t.y === "number") {
            return {
                text: t.text,
                number: t.number ?? undefined,
                reference: t.reference,
                label: t.label ?? undefined,
                x: t.x,
                y: t.y,
                width: t.width
            };
        }
        return {
            text: t.text,
            number: t.number ?? undefined,
            reference: t.reference,
            label: t.label ?? undefined,
            x: (t.u ?? 0) / ONE_EM,
            y: -(t.v ?? 0) / ONE_EM,
            width: t.width / ONE_EM
        };
    });
}

function normalizeLinks(json: string, fallback: readonly TapeLink[]): Link[] {
    const raw = JSON.parse(json) as RawLinkJson[];
    if (raw.length === 0 && fallback.length > 0) {
        return fallback.map((l) => ({
            label: l.label,
            defined: l.defined,
            x: l.u / ONE_EM,
            y: -(l.v + l.ascent) / ONE_EM,
            width: l.width / ONE_EM,
            height: (l.ascent + l.descent) / ONE_EM
        }));
    }
    return raw.map((l) => {
        if (typeof l.x === "number" && typeof l.y === "number" && typeof l.height === "number") {
            return {
                label: l.label,
                defined: Boolean(l.defined),
                x: l.x,
                y: l.y,
                width: l.width,
                height: l.height
            };
        }
        const asc = l.ascent ?? 0;
        const desc = l.descent ?? 0;
        return {
            label: l.label,
            defined: Boolean(l.defined),
            x: (l.u ?? 0) / ONE_EM,
            y: -((l.v ?? 0) + asc) / ONE_EM,
            width: l.width / ONE_EM,
            height: (asc + desc) / ONE_EM
        };
    });
}

/**
 * A laid-out formula: its metrics in em and its `FCTP` tape + `FCGO` outlines.
 * Hosts that lay text out themselves use it directly (`draw`, `svg`).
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
    /** Decoded `FCTP` flat command tape (`IR_VERSION = 1`). */
    readonly tape: Tape;
    /** Decoded `FCGO` distinct glyph outlines (`IR_VERSION = 1`). */
    readonly outlines: ShapeOutlines;
    readonly tags: Tag[];
    readonly links: Link[];

    /** @internal */
    constructor(formula: Laid) {
        this.tape = readTape(formula.tape());
        this.outlines = readOutlines(formula.outlines());
        this.width = formula.width;
        this.ascent = formula.ascent;
        this.descent = formula.descent;
        this.start = formula.start;
        this.end = formula.end;
        this.alt = formula.alt;
        this.tags = normalizeTags(formula.tags(), this.tape.marks);
        this.links = normalizeLinks(formula.links(), this.tape.links);
        formula.free();
    }

    /** The SVG elements that draw it, in em, origin at the left end of the baseline. */
    content(theme?: ThemePalette): string {
        return tapeSvgContent(this.tape, this.outlines, theme);
    }

    /**
     * An `<svg>` as wide as the ink and as tall as the formula, in em: place
     * its left edge `start` em from the formula's origin and its top
     * `ascent` em above the baseline.
     */
    svg(theme?: ThemePalette): string {
        const w = this.end - this.start;
        const h = this.ascent + this.descent;
        return (
            `<svg xmlns="http://www.w3.org/2000/svg" aria-hidden="true" focusable="false" ` +
            `viewBox="${this.start} ${-this.ascent} ${w} ${h}" ` +
            `style="position:absolute;left:${this.start}em;top:0;width:${w}em;height:${h}em;overflow:visible">` +
            `${this.content(theme)}</svg>`
        );
    }

    /**
     * Draws it on a Canvas2D (`y`-down) with its baseline origin at `(x, y)`
     * and `size` pixels to the em; inherited items take `ctx.fillStyle`.
     */
    draw(ctx: CanvasRenderingContext2D, x: number, y: number, size: number, theme?: ThemePalette): void {
        drawTape(ctx, this.tape, this.outlines, x, y, size, theme);
    }
}

/** Incremental step reuse counters returned by `Session.stats()`. */
export interface StepStats {
    cstRebuilt: number;
    cstReused: number;
    irRebuilt: number;
    irReused: number;
    frameHits: number;
    frameMisses: number;
    cellsComputed: number;
    cellsReused: number;
}

/** Spatial hit-test result returned by `Session.hit(u, v)`. */
export interface HitResult {
    offset: number;
    side: number;
    role: number;
    start: number;
    len: number;
    distance: number;
}

/**
 * Stateful incremental TeX editing session backed by the unified Composition IR
 * (`FCTP` tape + `FCGO` outlines) and built-in hit-test, caret, and selection queries.
 */
export class Session {
    private core: WasmSession | null;

    constructor(display = true) {
        this.core = new WasmSession(display);
    }

    private static wrap(core: WasmSession): Session {
        const s = Object.create(Session.prototype) as Session;
        s.core = core;
        return s;
    }

    /** Creates an incremental `Session` initialized with `latex`. */
    static source(latex: string, display = true): Session {
        return Session.wrap(WasmSession.source(latex, display));
    }

    private handle(): WasmSession {
        if (!this.core) {
            throw new Error("formula-core: Session has already been freed");
        }
        return this.core;
    }

    /** Replaces the entire TeX source buffer. */
    reset(latex: string): void {
        this.handle().reset(latex);
    }

    /** Applies an incremental UTF-8 byte edit `[start, end)` -> `text`. */
    edit(start: number, end: number, text: string): void {
        this.handle().edit(start, end, text);
    }

    /** Root box and ink bounds `[width, ascent, descent, inkStart, inkEnd]` in `EmUnit`. */
    bounds(): TapeBoundsEm {
        const b = this.handle().bounds();
        return {
            width: b[0] ?? 0,
            ascent: b[1] ?? 0,
            descent: b[2] ?? 0,
            inkStart: b[3] ?? 0,
            inkEnd: b[4] ?? 0
        };
    }

    /** Incremental CST/IR/frame/table reuse counters from the last step. */
    stats(): StepStats {
        const s = this.handle().stats();
        return {
            cstRebuilt: s[0] ?? 0,
            cstReused: s[1] ?? 0,
            irRebuilt: s[2] ?? 0,
            irReused: s[3] ?? 0,
            frameHits: s[4] ?? 0,
            frameMisses: s[5] ?? 0,
            cellsComputed: s[6] ?? 0,
            cellsReused: s[7] ?? 0
        };
    }

    /** Current `FCTP` flat command tape. */
    tape(): Tape {
        return readTape(this.handle().tape());
    }

    /** Current `FCGO` distinct glyph outlines. */
    outlines(): ShapeOutlines {
        return readOutlines(this.handle().outlines());
    }

    /** Spatial hit-test at `(u, v)` (`u` right, `v` up in `EmUnit`). */
    hit(u: number, v: number): HitResult {
        const h = this.handle().hit(u, v);
        return {
            offset: h[0] ?? 0,
            side: h[1] ?? 0,
            role: h[2] ?? 0,
            start: h[3] ?? 0,
            len: h[4] ?? 0,
            distance: h[5] ?? 0
        };
    }

    /** Scaled caret geometry at `offset` (UTF-8 byte index). */
    caret(offset: number, upstream = false): CaretGeometry {
        const c = this.handle().caret(offset, upstream);
        return {
            u: c[0] ?? 0,
            vBase: c[1] ?? 0,
            ascent: c[2] ?? 0,
            descent: c[3] ?? 0,
            scale: c[4] ?? ONE_EM,
            role: c[5] ?? 0
        };
    }

    /** Highlight rectangles `[u, v, width, extentV]` in `EmUnit` for UTF-8 span `[start, end)`. */
    selection(start: number, end: number): SelectionRect[] {
        const raw = this.handle().selection(start, end);
        const out: SelectionRect[] = [];
        for (let i = 0; i + 3 < raw.length; i += 4) {
            out.push({
                u: raw[i],
                v: raw[i + 1],
                width: raw[i + 2],
                extentV: raw[i + 3]
            });
        }
        return out;
    }

    /** Draws the current snapshot onto a Canvas2D at baseline `(x, y)` and `size` px/em. */
    draw(ctx: CanvasRenderingContext2D, x: number, y: number, size: number, theme?: ThemePalette): void {
        drawTape(ctx, this.tape(), this.outlines(), x, y, size, theme);
    }

    /** Renders the current snapshot as a standalone `<svg>` in em units. */
    svg(theme?: ThemePalette): string {
        const t = this.tape();
        const o = this.outlines();
        const w = Math.max(0, t.end - t.start);
        const h = Math.max(0, t.ascent + t.descent);
        return (
            `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${t.start} ${-t.ascent} ${w} ${h}" ` +
            `style="width:${w}em;height:${h}em;overflow:visible">` +
            `${tapeSvgContent(t, o, theme)}</svg>`
        );
    }

    /** Releases the underlying WASM session handle. */
    free(): void {
        if (this.core) {
            this.core.free();
            this.core = null;
        }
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
