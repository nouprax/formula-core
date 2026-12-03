// Unified Composition IR (`IR_VERSION = 1`) binary decoders for the web:
// - `FCTP` (`tape()`): little-endian header, 60-byte `FlatCmd` table, 28-byte
//   `PathStep` contour table, equation marks and interactive link hit areas,
//   all in deterministic 16.16 fixed-point `EmUnit` (`1 em == 65536`, `u` right, `v` up).
// - `FCGO` (`outlines()`): sorted distinct OpenType glyph outlines (`u16` shape ids,
//   `u8` verbs, `f32` coords in glyph-local `y`-down em).

export const IR_VERSION = 1;
export const ONE_EM = 65536;
const INV_EM = 1 / ONE_EM;

export const TAPE_MAGIC = 0x50544346; // "FCTP"
export const OUTLINES_MAGIC = 0x4f474346; // "FCGO"

export const CMD_STRIDE = 60;
export const STEP_STRIDE = 28;

// FlatOp discriminants (`+0`)
export const OP_FILL_RECT = 0;
export const OP_STROKE_RECT = 1;
export const OP_DRAW_CHAR = 2;
export const OP_DRAW_LINE = 3;
export const OP_FILL_CONTOUR = 4;

// Diagonal slant stroke bits (`+2`)
export const SLANT_UP = 1;
export const SLANT_DOWN = 2;
export const SLANT_CROSS = 3;

// PaintToken discriminants (`+4`)
export const PAINT_INHERIT = 0;
export const PAINT_SEMANTIC = 1;
export const PAINT_FIXED_SRGB = 2;

// PathVerb discriminants
export const VERB_MOVE = 0;
export const VERB_LINE = 1;
export const VERB_QUAD = 2;
export const VERB_CUBIC = 3;
export const VERB_CLOSE = 4;

/** KaTeX / MathJax split-font slot identifier (`0..=20`). */
export const FontSlot = {
    MainRegular: 0,
    MainBold: 1,
    MainItalic: 2,
    MainBoldItalic: 3,
    MathItalic: 4,
    MathBoldItalic: 5,
    Size1Regular: 6,
    Size2Regular: 7,
    Size3Regular: 8,
    Size4Regular: 9,
    AmsRegular: 10,
    CalRegular: 11,
    CalBold: 12,
    FrakRegular: 13,
    FrakBold: 14,
    SansRegular: 15,
    SansBold: 16,
    SansItalic: 17,
    MonoRegular: 18,
    ScriptRegular: 19,
    TextFallback: 20
} as const;

/** Host-themeable semantic color design-token slot (`0..=13`). */
export const ThemeSlot = {
    InkPrimary: 0,
    InkMuted: 1,
    ErrorStroke: 2,
    ErrorSurface: 3,
    TokenRed: 4,
    TokenBlue: 5,
    TokenGreen: 6,
    TokenOrange: 7,
    TokenPurple: 8,
    TokenCyan: 9,
    TokenYellow: 10,
    TokenNeutral: 11,
    SelectionSurface: 12,
    CaretStroke: 13
} as const;

/** Semantic role of a `Frame` in the Composition IR (`0..=11`). */
export const FrameRole = {
    Row: 0,
    GroupScope: 1,
    Fraction: 2,
    Radical: 3,
    Scripts: 4,
    Delimited: 5,
    Accent: 6,
    Table: 7,
    TableCell: 8,
    Boxed: 9,
    TextRun: 10,
    ErrorBox: 11
} as const;

/** Caret attachment side at a UTF-8 byte boundary. */
export const CaretSide = {
    Upstream: 0,
    Downstream: 1
} as const;

/** Optional host CSS color overrides indexed by `ThemeSlot` (`0..=13`). */
export type ThemePalette = Partial<Record<number, string>>;

/** Root box and horizontal ink bounds in 16.16 `EmUnit` (`1 em == 65536`). */
export interface TapeBoundsEm {
    width: number;
    ascent: number;
    descent: number;
    inkStart: number;
    inkEnd: number;
}

/** One decoded 60-byte `FlatCmd` from an `FCTP` tape (`u` right, `v` up in `EmUnit`). */
export interface FlatCmd {
    op: number;
    slot: number;
    dirMask: number;
    dashed: number;
    paintKind: number;
    themeSlot: number;
    shapeId: number;
    fixedColor: number;
    u: number;
    v: number;
    width: number;
    ascent: number;
    descent: number;
    thickness: number;
    scale: number;
    codepoint: number;
    stepStart: number;
    stepCount: number;
    srcStart: number;
    srcEnd: number;
}

/** One decoded 28-byte `PathStep` from an `FCTP` tape (`u` right, `v` up in `EmUnit`). */
export interface PathStep {
    verb: number;
    u1: number;
    v1: number;
    u2: number;
    v2: number;
    u: number;
    v: number;
}

/** Equation number or `\tag` attached to a tape (`u` right, `v` up in `EmUnit`). */
export interface TapeMark {
    text: string;
    reference: string;
    label?: string;
    number?: number;
    u: number;
    v: number;
    width: number;
}

/** Interactive `\ref` / `\eqref` hit area attached to a tape (`u` right, `v` up in `EmUnit`). */
export interface TapeLink {
    label: string;
    defined: boolean;
    u: number;
    v: number;
    width: number;
    ascent: number;
    descent: number;
}

/**
 * Zero-copy view over an `FCTP` (`IR_VERSION = 1`) command tape.
 * Commands and contour steps stay backed by `view` so large formulas decode in O(1).
 */
export interface Tape {
    /** Advance width in em. */
    width: number;
    /** Ascent above baseline in em. */
    ascent: number;
    /** Descent below baseline in em. */
    descent: number;
    /** Horizontal ink start in em (`<= 0` when italic glyphs overhang left). */
    start: number;
    /** Horizontal ink end in em (`>= width` when italic glyphs overhang right). */
    end: number;
    /** Exact 16.16 fixed-point `EmUnit` header bounds. */
    boundsEm: TapeBoundsEm;
    /** Number of 60-byte `FlatCmd` records in the tape. */
    cmdCount: number;
    /** Number of 28-byte `PathStep` records in the tape. */
    stepCount: number;
    /** Backing `DataView` over the `FCTP` buffer. */
    view: DataView;
    /** Byte offset within `view` of command `0`. */
    cmdsOffset: number;
    /** Byte offset within `view` of contour step `0`. */
    stepsOffset: number;
    /** Equation marks (`\tag` and automatic numbers). */
    marks: TapeMark[];
    /** `\ref` / `\eqref` hit areas. */
    links: TapeLink[];
}

/** Flat glyph outline arrays in glyph-local `y`-down em (`FCGO`). */
export interface OutlinePaths {
    start: { verbs: Uint32Array; coords: Uint32Array };
    verbs: Uint8Array;
    coords: Float32Array;
}

/** Deduplicated vector outlines sorted by `shapeId` (`FCGO`, `IR_VERSION = 1`). */
export interface ShapeOutlines {
    ids: Uint16Array;
    paths: OutlinePaths;
    /** Lazily populated `Path2D` cache indexed by outline slot. */
    cache?: (Path2D | undefined)[];
}

const utf8Decoder = new TextDecoder();

function aligned(bytes: Uint8Array): Uint8Array {
    return bytes.byteOffset % 4 === 0 ? bytes : bytes.slice();
}

/** Decodes an `FCTP` binary tape (`IR_VERSION = 1`). */
export function readTape(bytes: Uint8Array): Tape {
    if (bytes.byteLength < 32) {
        throw new Error("formula-core: truncated FCTP header");
    }
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    if (view.getUint32(0, true) !== TAPE_MAGIC) {
        throw new Error("formula-core: invalid FCTP magic");
    }
    if (view.getUint32(4, true) !== IR_VERSION) {
        throw new Error("formula-core: unsupported IR version");
    }

    const widthEm = view.getInt32(8, true);
    const ascentEm = view.getInt32(12, true);
    const descentEm = view.getInt32(16, true);
    const inkStartEm = view.getInt32(20, true);
    const inkEndEm = view.getInt32(24, true);

    const cmdCount = view.getUint32(28, true);
    const cmdsOffset = 32;
    const stepsCountOffset = cmdsOffset + cmdCount * CMD_STRIDE;
    if (stepsCountOffset + 4 > bytes.byteLength) {
        throw new Error("formula-core: truncated FCTP commands");
    }

    const stepCount = view.getUint32(stepsCountOffset, true);
    const stepsOffset = stepsCountOffset + 4;
    let cursor = stepsOffset + stepCount * STEP_STRIDE;
    if (cursor > bytes.byteLength) {
        throw new Error("formula-core: truncated FCTP contour steps");
    }

    const readU32 = (): number => {
        if (cursor + 4 > bytes.byteLength) {
            throw new Error("formula-core: truncated FCTP trailer");
        }
        const v = view.getUint32(cursor, true);
        cursor += 4;
        return v;
    };
    const readI32 = (): number => {
        if (cursor + 4 > bytes.byteLength) {
            throw new Error("formula-core: truncated FCTP trailer");
        }
        const v = view.getInt32(cursor, true);
        cursor += 4;
        return v;
    };
    const readStr = (): string => {
        const len = readU32();
        const padded = Math.ceil(len / 4) * 4;
        if (cursor + padded > bytes.byteLength) {
            throw new Error("formula-core: truncated FCTP string");
        }
        const str = utf8Decoder.decode(bytes.subarray(cursor, cursor + len));
        cursor += padded;
        return str;
    };

    const marks: TapeMark[] = [];
    if (cursor < bytes.byteLength) {
        const markCount = readU32();
        for (let i = 0; i < markCount; i++) {
            const text = readStr();
            const reference = readStr();
            const rawLabel = readStr();
            const hasLabel = readU32() !== 0;
            const hasNumber = readU32() !== 0;
            const numVal = readU32();
            const u = readI32();
            const v = readI32();
            const width = readI32();
            marks.push({
                text,
                reference,
                label: hasLabel ? rawLabel : undefined,
                number: hasNumber ? numVal : undefined,
                u,
                v,
                width
            });
        }
    }

    const links: TapeLink[] = [];
    if (cursor < bytes.byteLength) {
        const linkCount = readU32();
        for (let i = 0; i < linkCount; i++) {
            const label = readStr();
            const defined = readU32() !== 0;
            const u = readI32();
            const v = readI32();
            const width = readI32();
            const ascent = readI32();
            const descent = readI32();
            links.push({ label, defined, u, v, width, ascent, descent });
        }
    }

    return {
        width: widthEm * INV_EM,
        ascent: ascentEm * INV_EM,
        descent: descentEm * INV_EM,
        start: inkStartEm * INV_EM,
        end: inkEndEm * INV_EM,
        boundsEm: {
            width: widthEm,
            ascent: ascentEm,
            descent: descentEm,
            inkStart: inkStartEm,
            inkEnd: inkEndEm
        },
        cmdCount,
        stepCount,
        view,
        cmdsOffset,
        stepsOffset,
        marks,
        links
    };
}

/** Reads command `index` (`0 <= index < tape.cmdCount`) from `tape`. */
export function readCmd(tape: Tape, index: number): FlatCmd {
    if (index < 0 || index >= tape.cmdCount) {
        throw new RangeError(`formula-core: command index ${index} out of bounds`);
    }
    const v = tape.view;
    const b = tape.cmdsOffset + index * CMD_STRIDE;
    return {
        op: v.getUint8(b),
        slot: v.getUint8(b + 1),
        dirMask: v.getUint8(b + 2),
        dashed: v.getUint8(b + 3),
        paintKind: v.getUint8(b + 4),
        themeSlot: v.getUint8(b + 5),
        shapeId: v.getUint16(b + 6, true),
        fixedColor: v.getUint32(b + 8, true),
        u: v.getInt32(b + 12, true),
        v: v.getInt32(b + 16, true),
        width: v.getInt32(b + 20, true),
        ascent: v.getInt32(b + 24, true),
        descent: v.getInt32(b + 28, true),
        thickness: v.getInt32(b + 32, true),
        scale: v.getInt32(b + 36, true),
        codepoint: v.getUint32(b + 40, true),
        stepStart: v.getUint32(b + 44, true),
        stepCount: v.getUint32(b + 48, true),
        srcStart: v.getUint32(b + 52, true),
        srcEnd: v.getUint32(b + 56, true)
    };
}

/** Reads contour step `index` (`0 <= index < tape.stepCount`) from `tape`. */
export function readStep(tape: Tape, index: number): PathStep {
    if (index < 0 || index >= tape.stepCount) {
        throw new RangeError(`formula-core: step index ${index} out of bounds`);
    }
    const v = tape.view;
    const b = tape.stepsOffset + index * STEP_STRIDE;
    return {
        verb: v.getUint8(b),
        u1: v.getInt32(b + 4, true),
        v1: v.getInt32(b + 8, true),
        u2: v.getInt32(b + 12, true),
        v2: v.getInt32(b + 16, true),
        u: v.getInt32(b + 20, true),
        v: v.getInt32(b + 24, true)
    };
}

/** Decodes an `FCGO` binary glyph-outlines buffer (`IR_VERSION = 1`). */
export function readOutlines(bytes: Uint8Array): ShapeOutlines {
    const buf = aligned(bytes);
    if (buf.byteLength < 8) {
        throw new Error("formula-core: truncated FCGO header");
    }
    const view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
    let offset = 0;
    const u32 = (): number => {
        if (offset + 4 > buf.byteLength) {
            throw new Error("formula-core: truncated FCGO buffer");
        }
        const val = view.getUint32(offset, true);
        offset += 4;
        return val;
    };
    if (u32() !== OUTLINES_MAGIC) {
        throw new Error("formula-core: invalid FCGO magic");
    }
    if (u32() !== IR_VERSION) {
        throw new Error("formula-core: unsupported IR version");
    }
    const array = <T>(elemSize: number, make: (ab: ArrayBuffer, byteOff: number, len: number) => T): T => {
        const count = u32();
        const start = buf.byteOffset + offset;
        offset += Math.ceil((elemSize * count) / 4) * 4;
        if (offset > buf.byteLength) {
            throw new Error("formula-core: truncated FCGO array");
        }
        return make(buf.buffer as ArrayBuffer, start, count);
    };

    const ids = array(2, (b, o, n) => new Uint16Array(b, o, n));
    const verbStart = array(4, (b, o, n) => new Uint32Array(b, o, n));
    const coordStart = array(4, (b, o, n) => new Uint32Array(b, o, n));
    const verbs = array(1, (b, o, n) => new Uint8Array(b, o, n));
    const coords = array(4, (b, o, n) => new Float32Array(b, o, n));
    return {
        ids,
        paths: {
            start: { verbs: verbStart, coords: coordStart },
            verbs,
            coords
        }
    };
}

/** Binary search for `shapeId` in sorted `outlines.ids`; returns index or `-1`. */
export function findOutline(outlines: ShapeOutlines, shapeId: number): number {
    let lo = 0;
    let hi = outlines.ids.length - 1;
    while (lo <= hi) {
        const mid = (lo + hi) >> 1;
        const v = outlines.ids[mid];
        if (v === shapeId) return mid;
        if (v < shapeId) lo = mid + 1;
        else hi = mid - 1;
    }
    return -1;
}

const DEFAULT_THEME_COLORS: Readonly<Record<number, number>> = {
    [ThemeSlot.InkMuted]: 0x808080a0,
    [ThemeSlot.ErrorStroke]: 0xff0000ff,
    [ThemeSlot.ErrorSurface]: 0xffff00ff,
    [ThemeSlot.TokenRed]: 0xff0000ff,
    [ThemeSlot.TokenBlue]: 0x0000ffff,
    [ThemeSlot.TokenGreen]: 0x008000ff,
    [ThemeSlot.TokenOrange]: 0xffa500ff,
    [ThemeSlot.TokenPurple]: 0x800080ff,
    [ThemeSlot.TokenCyan]: 0x00ffffff,
    [ThemeSlot.TokenYellow]: 0xffff00ff,
    [ThemeSlot.TokenNeutral]: 0x000000ff,
    [ThemeSlot.SelectionSurface]: 0x3b82f640,
    [ThemeSlot.CaretStroke]: 0x2563ebff
};

export function num(v: number): string {
    const s = (Math.round(v * 10000) / 10000).toString();
    return s === "-0" ? "0" : s;
}

/** Formats packed `0xRRGGBBAA` (`R = (c >>> 24) & 0xFF`, ..., `A = c & 0xFF`) as CSS `rgb`/`rgba`. */
export function rgbaCss(packed: number): string {
    const r = (packed >>> 24) & 0xff;
    const g = (packed >>> 16) & 0xff;
    const b = (packed >>> 8) & 0xff;
    const a = packed & 0xff;
    return a === 255 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${num(a / 255)})`;
}

/**
 * Resolves a command's `(paintKind, themeSlot, fixedColor)` to an explicit CSS color,
 * or `null` when it inherits the host foreground.
 */
export function resolvePaint(
    paintKind: number,
    themeSlot: number,
    fixedColor: number,
    theme?: ThemePalette
): string | null {
    if (paintKind === PAINT_INHERIT) {
        return null;
    }
    if (paintKind === PAINT_SEMANTIC) {
        const override = theme?.[themeSlot];
        if (override !== undefined) {
            return override;
        }
        if (themeSlot === ThemeSlot.InkPrimary) {
            return null;
        }
        const fallback = fixedColor !== 0 ? fixedColor : DEFAULT_THEME_COLORS[themeSlot];
        return fallback !== undefined ? rgbaCss(fallback) : null;
    }
    if (paintKind === PAINT_FIXED_SRGB) {
        return rgbaCss(fixedColor);
    }
    return null;
}

/** SVG path data for glyph outline `index` in `outlines.paths` (`y`-down em), scaled by `scale` at `(dx, dy)`. */
export function outlinePathData(paths: OutlinePaths, index: number, scale = 1, dx = 0, dy = 0): string {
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

/** SVG path data (`y`-down em) for `FillContour` steps `[stepStart, stepStart + stepCount)`. */
export function contourPathData(tape: Tape, stepStart: number, stepCount: number): string {
    const view = tape.view;
    let d = "";
    const end = Math.min(tape.stepCount, stepStart + stepCount);
    const pt = (uEm: number, vEm: number): string => `${num(uEm * INV_EM)} ${num(-vEm * INV_EM)}`;
    for (let i = stepStart; i < end; i++) {
        const b = tape.stepsOffset + i * STEP_STRIDE;
        const verb = view.getUint8(b);
        switch (verb) {
            case VERB_MOVE:
                d += `M${pt(view.getInt32(b + 20, true), view.getInt32(b + 24, true))}`;
                break;
            case VERB_LINE:
                d += `L${pt(view.getInt32(b + 20, true), view.getInt32(b + 24, true))}`;
                break;
            case VERB_QUAD:
                d += `Q${pt(view.getInt32(b + 4, true), view.getInt32(b + 8, true))} ${pt(
                    view.getInt32(b + 20, true),
                    view.getInt32(b + 24, true)
                )}`;
                break;
            case VERB_CUBIC:
                d += `C${pt(view.getInt32(b + 4, true), view.getInt32(b + 8, true))} ${pt(
                    view.getInt32(b + 12, true),
                    view.getInt32(b + 16, true)
                )} ${pt(view.getInt32(b + 20, true), view.getInt32(b + 24, true))}`;
                break;
            default:
                d += "Z";
        }
    }
    return d;
}

/** SVG polygon path data (`y`-down em) for `DrawLine` diagonal stroke(s). */
export function slantPathData(
    u: number,
    v: number,
    width: number,
    ascent: number,
    descent: number,
    thickness: number,
    dirMask: number
): string {
    const x0 = u * INV_EM;
    const x1 = (u + width) * INV_EM;
    const yTop = -(v + ascent) * INV_EM;
    const yBot = -(v - descent) * INV_EM;
    const half = thickness * INV_EM * 0.5;
    if (half <= 0) return "";

    const quad = (ax: number, ay: number, bx: number, by: number): string => {
        const dx = bx - ax;
        const dy = by - ay;
        const len = Math.hypot(dx, dy);
        if (len <= 0) return "";
        const nx = (-dy / len) * half;
        const ny = (dx / len) * half;
        return (
            `M${num(ax + nx)} ${num(ay + ny)}` +
            `L${num(bx + nx)} ${num(by + ny)}` +
            `L${num(bx - nx)} ${num(by - ny)}` +
            `L${num(ax - nx)} ${num(ay - ny)}Z`
        );
    };

    let d = "";
    if (dirMask & SLANT_UP) d += quad(x0, yBot, x1, yTop);
    if (dirMask & SLANT_DOWN) d += quad(x0, yTop, x1, yBot);
    return d;
}

function escapeXml(s: string): string {
    return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

/** Renders `tape` + `outlines` into SVG inner elements in `1 em` `y`-down coordinates. */
export function tapeSvgContent(tape: Tape, outlines: ShapeOutlines, theme?: ThemePalette): string {
    const v = tape.view;
    let out = "";
    let runPath = "";
    let runColor = "";

    const flushRun = (): void => {
        if (runPath.length > 0) {
            out += `<path fill="${runColor}" d="${runPath}"/>`;
            runPath = "";
        }
    };

    for (let i = 0; i < tape.cmdCount; i++) {
        const b = tape.cmdsOffset + i * CMD_STRIDE;
        const op = v.getUint8(b);
        const paintKind = v.getUint8(b + 4);
        const themeSlot = v.getUint8(b + 5);
        const fixedColor = v.getUint32(b + 8, true);
        const css = resolvePaint(paintKind, themeSlot, fixedColor, theme) ?? "currentColor";

        if (op === OP_DRAW_CHAR) {
            const shapeId = v.getUint16(b + 6, true);
            const u = v.getInt32(b + 12, true);
            const cv = v.getInt32(b + 16, true);
            const scale = v.getInt32(b + 36, true) * INV_EM;
            const outlineIdx = shapeId !== 0 ? findOutline(outlines, shapeId) : -1;
            if (outlineIdx >= 0) {
                if (runPath.length > 0 && runColor !== css) {
                    flushRun();
                }
                runColor = css;
                runPath += outlinePathData(outlines.paths, outlineIdx, scale, u * INV_EM, -cv * INV_EM);
            } else {
                flushRun();
                const cp = v.getUint32(b + 40, true);
                if (cp !== 0) {
                    const ch = escapeXml(String.fromCodePoint(cp));
                    out += `<text fill="${css}" x="${num(u * INV_EM)}" y="${num(-cv * INV_EM)}" font-size="${num(scale)}">${ch}</text>`;
                }
            }
            continue;
        }

        flushRun();

        if (op === OP_FILL_RECT) {
            const u = v.getInt32(b + 12, true);
            const cv = v.getInt32(b + 16, true);
            const w = v.getInt32(b + 20, true);
            const asc = v.getInt32(b + 24, true);
            const desc = v.getInt32(b + 28, true);
            out +=
                `<rect fill="${css}" x="${num(u * INV_EM)}" y="${num(-(cv + asc) * INV_EM)}" ` +
                `width="${num(w * INV_EM)}" height="${num((asc + desc) * INV_EM)}"/>`;
        } else if (op === OP_STROKE_RECT) {
            const dashed = v.getUint8(b + 3) !== 0;
            const u = v.getInt32(b + 12, true);
            const cv = v.getInt32(b + 16, true);
            const w = v.getInt32(b + 20, true) * INV_EM;
            const asc = v.getInt32(b + 24, true);
            const desc = v.getInt32(b + 28, true);
            const h = (asc + desc) * INV_EM;
            const th = v.getInt32(b + 32, true) * INV_EM;
            const sx = u * INV_EM + th * 0.5;
            const sy = -(cv + asc) * INV_EM + th * 0.5;
            const sw = Math.max(0, w - th);
            const sh = Math.max(0, h - th);
            const dashAttr = dashed ? ` stroke-dasharray="${num(3 * th)} ${num(2 * th)}"` : "";
            out +=
                `<rect fill="none" stroke="${css}" stroke-width="${num(th)}"${dashAttr} ` +
                `x="${num(sx)}" y="${num(sy)}" width="${num(sw)}" height="${num(sh)}"/>`;
        } else if (op === OP_DRAW_LINE) {
            const dirMask = v.getUint8(b + 2);
            const u = v.getInt32(b + 12, true);
            const cv = v.getInt32(b + 16, true);
            const w = v.getInt32(b + 20, true);
            const asc = v.getInt32(b + 24, true);
            const desc = v.getInt32(b + 28, true);
            const th = v.getInt32(b + 32, true);
            const d = slantPathData(u, cv, w, asc, desc, th, dirMask);
            if (d.length > 0) {
                out += `<path fill="${css}" d="${d}"/>`;
            }
        } else if (op === OP_FILL_CONTOUR) {
            const stepStart = v.getUint32(b + 44, true);
            const stepCount = v.getUint32(b + 48, true);
            const d = contourPathData(tape, stepStart, stepCount);
            if (d.length > 0) {
                out += `<path fill="${css}" d="${d}"/>`;
            }
        }
    }

    flushRun();
    return out;
}
