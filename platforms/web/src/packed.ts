// Reads the packed form of a display list and of its glyph outlines
// (docs/ir.md, "Packed form"): one little-endian buffer whose arrays are
// each a u32 count and its elements, 4-byte aligned, viewed in place.

export const OP_RUN = 0;
export const OP_RULE = 1;
export const OP_PATH = 2;

const VERB_MOVE = 0;
const VERB_LINE = 1;
const VERB_QUAD = 2;
const VERB_CUBIC = 3;

const PACKED_LIST_MAGIC = 0x4c504346; // "FCPL"
const GLYPH_OUTLINES_MAGIC = 0x4f474346; // "FCGO"
const IR_VERSION = 1;

/**
 * Filled paths as flat arrays: path i has verbs[start.verbs[i]..start.verbs[i + 1]]
 * and its coordinates (x, y pairs) from coords[start.coords[i]].
 */
export interface Paths {
    start: { verbs: Uint32Array; coords: Uint32Array };
    verbs: Uint8Array;
    coords: Float32Array;
}

/**
 * The packed form of a display list (docs/ir.md, "Packed form"), as
 * typed-array views. Color indices: 0 is the text color, n is palette[n - 1].
 */
export interface PackedList {
    width: number;
    ascent: number;
    descent: number;
    /** The ink's horizontal extent, from left to right. */
    start: number;
    end: number;
    /** Painting order: OP_RUN, OP_RULE or OP_PATH, each taking the next of its kind. */
    ops: Uint8Array;
    /** 0xRRGGBBAA. */
    palette: Uint32Array;
    /** Run i is glyphs start[i]..start[i + 1], in one font, scale and color. */
    runs: { start: Uint32Array; font: Uint16Array; scale: Float32Array; color: Uint32Array };
    /** Glyph ids, their characters, and their baseline origins (x, y pairs). */
    glyphs: { ids: Uint16Array; codepoints: Uint32Array; positions: Float32Array };
    /** Rule i is boxes[4i..4i + 4]: x, y (top left), width, height. */
    rules: { boxes: Float32Array; color: Uint32Array };
    paths: Paths & { color: Uint32Array };
}

export interface GlyphOutlines {
    ids: Uint16Array;
    paths: Paths;
}

class Reader {
    private offset = 0;
    private readonly view: DataView;

    constructor(private readonly bytes: Uint8Array) {
        this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    }

    u32(): number {
        const v = this.view.getUint32(this.offset, true);
        this.offset += 4;
        return v;
    }

    f32(): number {
        const v = this.view.getFloat32(this.offset, true);
        this.offset += 4;
        return v;
    }

    private array<T>(size: number, make: (buffer: ArrayBuffer, offset: number, length: number) => T): T {
        const count = this.u32();
        const start = this.bytes.byteOffset + this.offset;
        this.offset += Math.ceil((size * count) / 4) * 4;
        if (this.offset > this.bytes.byteLength) {
            throw new Error("formula-core: truncated packed buffer");
        }
        return make(this.bytes.buffer as ArrayBuffer, start, count);
    }

    u8s(): Uint8Array {
        return this.array(1, (b, o, n) => new Uint8Array(b, o, n));
    }
    u16s(): Uint16Array {
        return this.array(2, (b, o, n) => new Uint16Array(b, o, n));
    }
    u32s(): Uint32Array {
        return this.array(4, (b, o, n) => new Uint32Array(b, o, n));
    }
    f32s(): Float32Array {
        return this.array(4, (b, o, n) => new Float32Array(b, o, n));
    }

    paths(): Paths {
        const verbs = this.u32s();
        const coords = this.u32s();
        return { start: { verbs, coords }, verbs: this.u8s(), coords: this.f32s() };
    }

    header(magic: number): void {
        if (this.u32() !== magic) {
            throw new Error("formula-core: not a packed buffer");
        }
        if (this.u32() !== IR_VERSION) {
            throw new Error("formula-core: unsupported IR version");
        }
    }
}

/**
 * Typed arrays view the buffer in place, so the buffer must start 4-byte
 * aligned; a copy made by wasm-bindgen (a fresh `Uint8Array`) is.
 */
export function readPackedList(bytes: Uint8Array): PackedList {
    const r = new Reader(aligned(bytes));
    r.header(PACKED_LIST_MAGIC);
    // Fields in the buffer's order (object literals evaluate in order).
    return {
        width: r.f32(),
        ascent: r.f32(),
        descent: r.f32(),
        start: r.f32(),
        end: r.f32(),
        ops: r.u8s(),
        palette: r.u32s(),
        runs: { start: r.u32s(), font: r.u16s(), scale: r.f32s(), color: r.u32s() },
        glyphs: { ids: r.u16s(), codepoints: r.u32s(), positions: r.f32s() },
        rules: { boxes: r.f32s(), color: r.u32s() },
        paths: { ...r.paths(), color: r.u32s() }
    };
}

export function readGlyphOutlines(bytes: Uint8Array): GlyphOutlines {
    const r = new Reader(aligned(bytes));
    r.header(GLYPH_OUTLINES_MAGIC);
    return { ids: r.u16s(), paths: r.paths() };
}

function aligned(bytes: Uint8Array): Uint8Array {
    return bytes.byteOffset % 4 === 0 ? bytes : bytes.slice();
}

/** Glyph id → index of its outline (ids are sorted). */
export function findOutline(outlines: GlyphOutlines, id: number): number {
    let lo = 0;
    let hi = outlines.ids.length - 1;
    while (lo <= hi) {
        const mid = (lo + hi) >> 1;
        const v = outlines.ids[mid];
        if (v === id) return mid;
        if (v < id) lo = mid + 1;
        else hi = mid - 1;
    }
    return -1;
}

const num = (v: number): string => {
    const s = (Math.round(v * 10000) / 10000).toString();
    return s === "-0" ? "0" : s;
};

/**
 * SVG path data for path `index` of `paths`, scaled by `scale` and moved by
 * (dx, dy): a glyph's outline placed at its baseline origin.
 */
export function pathData(paths: Paths, index: number, scale = 1, dx = 0, dy = 0): string {
    let d = "";
    let c = paths.start.coords[index];
    const p = paths.coords;
    const pt = (): string => {
        const x = num(p[c] * scale + dx);
        const y = num(p[c + 1] * scale + dy);
        c += 2;
        return `${x} ${y}`;
    };
    for (let v = paths.start.verbs[index]; v < paths.start.verbs[index + 1]; v++) {
        switch (paths.verbs[v]) {
            case VERB_MOVE:
                d += `M${pt()}`;
                break;
            case VERB_LINE:
                d += `L${pt()}`;
                break;
            case VERB_QUAD:
                d += `Q${pt()} ${pt()}`;
                break;
            case VERB_CUBIC:
                d += `C${pt()} ${pt()} ${pt()}`;
                break;
            default:
                d += "Z";
        }
    }
    return d;
}

/** A color index as CSS: `currentColor` for the text color. */
export function cssColor(list: PackedList, index: number): string {
    if (index === 0 || index > list.palette.length) return "currentColor";
    const c = list.palette[index - 1];
    const a = c & 0xff;
    const rgb = `${(c >>> 24) & 0xff}, ${(c >>> 16) & 0xff}, ${(c >>> 8) & 0xff}`;
    return a === 255 ? `rgb(${rgb})` : `rgba(${rgb}, ${num(a / 255)})`;
}
