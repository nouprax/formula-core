// Unit & integration tests for the Composition IR (`IR_VERSION = 1`) web decoders
// (`FCTP` tape + `FCGO` glyph outlines), `y`-down Canvas2D (`Path2D`) rendering,
// and live WASM `Formula` / `Session` bindings when `pkg/` is built.

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import {
    IR_VERSION,
    ONE_EM,
    OP_DRAW_CHAR,
    OP_DRAW_LINE,
    OP_FILL_CONTOUR,
    OP_FILL_RECT,
    OP_STROKE_RECT,
    OUTLINES_MAGIC,
    PAINT_FIXED_SRGB,
    PAINT_INHERIT,
    PAINT_SEMANTIC,
    SLANT_CROSS,
    TAPE_MAGIC,
    ThemeSlot,
    VERB_CLOSE,
    VERB_CUBIC,
    VERB_LINE,
    VERB_MOVE,
    VERB_QUAD,
    findOutline,
    readCmd,
    readOutlines,
    readStep,
    readTape,
    resolvePaint,
    tapeSvgContent
} from "../dist/ir.js";
import { canvasToEm, drawCaret, drawSelection, drawTape } from "../dist/canvas.js";

function buildBuffer(chunks) {
    const total = chunks.reduce((s, c) => s + c.byteLength, 0);
    const out = new Uint8Array(total);
    let offset = 0;
    for (const c of chunks) {
        out.set(c, offset);
        offset += c.byteLength;
    }
    return out;
}

function u32(v) {
    const b = new Uint8Array(4);
    new DataView(b.buffer).setUint32(0, v >>> 0, true);
    return b;
}

function i32(v) {
    const b = new Uint8Array(4);
    new DataView(b.buffer).setInt32(0, v | 0, true);
    return b;
}

function f32(v) {
    const b = new Uint8Array(4);
    new DataView(b.buffer).setFloat32(0, v, true);
    return b;
}

function u8Slice(str) {
    const raw = new TextEncoder().encode(str);
    const padded = Math.ceil(raw.byteLength / 4) * 4;
    const body = new Uint8Array(padded);
    body.set(raw);
    return buildBuffer([u32(raw.byteLength), body]);
}

function packCmd(fields) {
    const b = new Uint8Array(60);
    const v = new DataView(b.buffer);
    v.setUint8(0, fields.op ?? 0);
    v.setUint8(1, fields.slot ?? 0);
    v.setUint8(2, fields.dirMask ?? 0);
    v.setUint8(3, fields.dashed ?? 0);
    v.setUint8(4, fields.paintKind ?? PAINT_INHERIT);
    v.setUint8(5, fields.themeSlot ?? 0);
    v.setUint16(6, fields.shapeId ?? 0, true);
    v.setUint32(8, (fields.fixedColor ?? 0) >>> 0, true);
    v.setInt32(12, fields.u ?? 0, true);
    v.setInt32(16, fields.v ?? 0, true);
    v.setInt32(20, fields.width ?? 0, true);
    v.setInt32(24, fields.ascent ?? 0, true);
    v.setInt32(28, fields.descent ?? 0, true);
    v.setInt32(32, fields.thickness ?? 0, true);
    v.setInt32(36, fields.scale ?? ONE_EM, true);
    v.setUint32(40, fields.codepoint ?? 0, true);
    v.setUint32(44, fields.stepStart ?? 0, true);
    v.setUint32(48, fields.stepCount ?? 0, true);
    v.setUint32(52, fields.srcStart ?? 0, true);
    v.setUint32(56, fields.srcEnd ?? 0, true);
    return b;
}

function packStep(verb, u1 = 0, v1 = 0, u2 = 0, v2 = 0, u = 0, v = 0) {
    const b = new Uint8Array(28);
    const dv = new DataView(b.buffer);
    dv.setUint8(0, verb);
    dv.setInt32(4, u1, true);
    dv.setInt32(8, v1, true);
    dv.setInt32(12, u2, true);
    dv.setInt32(16, v2, true);
    dv.setInt32(20, u, true);
    dv.setInt32(24, v, true);
    return b;
}

function sampleOutlines() {
    // Two sorted glyph ids: 42 (triangle) and 108 (quad + cubic).
    const ids = new Uint8Array(4);
    const idView = new DataView(ids.buffer);
    idView.setUint16(0, 42, true);
    idView.setUint16(2, 108, true);

    const verbsRaw = new Uint8Array([
        VERB_MOVE,
        VERB_LINE,
        VERB_LINE,
        VERB_CLOSE,
        VERB_MOVE,
        VERB_QUAD,
        VERB_CUBIC,
        VERB_CLOSE
    ]);
    const coords = [
        // glyph 42
        0.1, -0.7, 0.5, -0.7, 0.3, 0.0,
        // glyph 108
        0.0, 0.0, 0.2, -0.5, 0.4, 0.0, 0.5, -0.2, 0.6, -0.2, 0.7, 0.0
    ];

    return buildBuffer([
        u32(OUTLINES_MAGIC),
        u32(IR_VERSION),
        u32(2),
        ids,
        u32(3),
        u32(0),
        u32(4),
        u32(8),
        u32(3),
        u32(0),
        u32(6),
        u32(18),
        u32(verbsRaw.length),
        verbsRaw,
        u32(coords.length),
        ...coords.map(f32)
    ]);
}

function sampleTape() {
    const cmds = [
        // 0: FillRect (surface / rule)
        packCmd({
            op: OP_FILL_RECT,
            paintKind: PAINT_INHERIT,
            u: ONE_EM / 2,
            v: ONE_EM / 4,
            width: 2 * ONE_EM,
            ascent: ONE_EM / 8,
            descent: ONE_EM / 8,
            thickness: ONE_EM / 4
        }),
        // 1: StrokeRect (dashed semantic error border)
        packCmd({
            op: OP_STROKE_RECT,
            dashed: 1,
            paintKind: PAINT_SEMANTIC,
            themeSlot: ThemeSlot.ErrorStroke,
            fixedColor: 0xff0000ff,
            u: 0,
            v: 0,
            width: 3 * ONE_EM,
            ascent: ONE_EM,
            descent: ONE_EM / 2,
            thickness: ONE_EM / 16
        }),
        // 2: DrawChar (glyph 42 at half scale)
        packCmd({
            op: OP_DRAW_CHAR,
            shapeId: 42,
            paintKind: PAINT_FIXED_SRGB,
            fixedColor: 0x10203080,
            u: ONE_EM,
            v: ONE_EM / 2,
            scale: ONE_EM / 2,
            codepoint: 0x61,
            srcStart: 0,
            srcEnd: 1
        }),
        // 3: DrawLine (cross cancel)
        packCmd({
            op: OP_DRAW_LINE,
            dirMask: SLANT_CROSS,
            paintKind: PAINT_INHERIT,
            u: 0,
            v: 0,
            width: ONE_EM,
            ascent: ONE_EM,
            descent: ONE_EM / 4,
            thickness: ONE_EM / 16
        }),
        // 4: FillContour (triangle in v-up EmUnit)
        packCmd({
            op: OP_FILL_CONTOUR,
            paintKind: PAINT_SEMANTIC,
            themeSlot: ThemeSlot.TokenBlue,
            fixedColor: 0x0000ffff,
            stepStart: 0,
            stepCount: 5
        })
    ];

    const steps = [
        packStep(VERB_MOVE, 0, 0, 0, 0, 0, ONE_EM),
        packStep(VERB_LINE, 0, 0, 0, 0, ONE_EM, ONE_EM / 2),
        packStep(VERB_QUAD, ONE_EM / 2, -ONE_EM / 4, 0, 0, 0, -ONE_EM / 2),
        packStep(VERB_CUBIC, -ONE_EM / 4, 0, -ONE_EM / 4, ONE_EM / 2, 0, ONE_EM),
        packStep(VERB_CLOSE)
    ];

    // 1 mark, 1 link
    const mark = buildBuffer([
        u8Slice("(1)"),
        u8Slice("1"),
        u8Slice("eq:euler"),
        u32(1),
        u32(1),
        u32(1),
        i32(4 * ONE_EM),
        i32(0),
        i32(ONE_EM)
    ]);
    const link = buildBuffer([
        u8Slice("eq:euler"),
        u32(1),
        i32(ONE_EM),
        i32(0),
        i32(ONE_EM),
        i32((3 * ONE_EM) / 4),
        i32(ONE_EM / 4)
    ]);

    return buildBuffer([
        u32(TAPE_MAGIC),
        u32(IR_VERSION),
        i32(5 * ONE_EM),
        i32(ONE_EM),
        i32(ONE_EM / 2),
        i32(-ONE_EM / 8),
        i32(5 * ONE_EM + ONE_EM / 8),
        u32(cmds.length),
        ...cmds,
        u32(steps.length),
        ...steps,
        u32(1),
        mark,
        u32(1),
        link
    ]);
}

// 1. Binary FCTP + FCGO decoding
{
    const tape = readTape(sampleTape());
    assert.equal(tape.width, 5);
    assert.equal(tape.ascent, 1);
    assert.equal(tape.descent, 0.5);
    assert.equal(tape.start, -0.125);
    assert.equal(tape.end, 5.125);
    assert.equal(tape.cmdCount, 5);
    assert.equal(tape.stepCount, 5);

    const c2 = readCmd(tape, 2);
    assert.equal(c2.op, OP_DRAW_CHAR);
    assert.equal(c2.shapeId, 42);
    assert.equal(c2.scale, ONE_EM / 2);
    assert.equal(c2.codepoint, 0x61);

    const st2 = readStep(tape, 2);
    assert.equal(st2.verb, VERB_QUAD);
    assert.equal(st2.u1, ONE_EM / 2);
    assert.equal(st2.v1, -ONE_EM / 4);

    assert.equal(tape.marks.length, 1);
    assert.equal(tape.marks[0].text, "(1)");
    assert.equal(tape.marks[0].label, "eq:euler");
    assert.equal(tape.marks[0].number, 1);

    assert.equal(tape.links.length, 1);
    assert.equal(tape.links[0].label, "eq:euler");
    assert.equal(tape.links[0].defined, true);

    const outlines = readOutlines(sampleOutlines());
    assert.equal(findOutline(outlines, 42), 0);
    assert.equal(findOutline(outlines, 108), 1);
    assert.equal(findOutline(outlines, 99), -1);

    // Semantic theme override vs fallback
    assert.equal(resolvePaint(PAINT_INHERIT, 0, 0), null);
    assert.equal(resolvePaint(PAINT_SEMANTIC, ThemeSlot.TokenBlue, 0x0000ffff), "rgb(0, 0, 255)");
    assert.equal(
        resolvePaint(PAINT_SEMANTIC, ThemeSlot.TokenBlue, 0x0000ffff, { [ThemeSlot.TokenBlue]: "#38bdf8" }),
        "#38bdf8"
    );
    assert.equal(resolvePaint(PAINT_FIXED_SRGB, 0, 0x10203080), "rgba(16, 32, 48, 0.502)");

    const svg = tapeSvgContent(tape, outlines);
    assert.ok(svg.includes('<rect fill="currentColor"'));
    assert.ok(svg.includes("stroke-dasharray="));
    assert.ok(svg.includes("rgba(16, 32, 48, 0.502)"));
    assert.ok(svg.includes("rgb(0, 0, 255)"));

    // Validation errors on bad magic / version / truncation
    assert.throws(() => readTape(new Uint8Array(12)), /truncated FCTP header/);
    const badMagic = sampleTape();
    badMagic[0] = 0;
    assert.throws(() => readTape(badMagic), /invalid FCTP magic/);
}

// 2. Canvas2D y-down coordinate conversion
{
    const tape = readTape(sampleTape());
    const outlines = readOutlines(sampleOutlines());
    const calls = [];
    const stateStack = [];
    const mockCtx = {
        fillStyle: "#111111",
        strokeStyle: "#111111",
        lineWidth: 1,
        lineCap: "butt",
        font: "",
        textAlign: "center",
        textBaseline: "top",
        save() {
            stateStack.push({
                fillStyle: this.fillStyle,
                strokeStyle: this.strokeStyle,
                lineWidth: this.lineWidth,
                lineCap: this.lineCap,
                font: this.font,
                textAlign: this.textAlign,
                textBaseline: this.textBaseline
            });
        },
        restore() {
            Object.assign(this, stateStack.pop());
        },
        setLineDash(d) {
            calls.push(["dash", d.slice()]);
        },
        fillRect(x, y, w, h) {
            calls.push(["fillRect", x, y, w, h, this.fillStyle]);
        },
        strokeRect(x, y, w, h) {
            calls.push(["strokeRect", x, y, w, h, this.lineWidth, this.strokeStyle]);
        },
        fillText(text, x, y) {
            calls.push(["fillText", text, x, y, this.textAlign, this.textBaseline]);
        },
        beginPath() {
            calls.push(["beginPath"]);
        },
        moveTo(x, y) {
            calls.push(["moveTo", x, y]);
        },
        lineTo(x, y) {
            calls.push(["lineTo", x, y]);
        },
        quadraticCurveTo(x1, y1, x, y) {
            calls.push(["quadTo", x1, y1, x, y]);
        },
        bezierCurveTo(x1, y1, x2, y2, x, y) {
            calls.push(["cubicTo", x1, y1, x2, y2, x, y]);
        },
        closePath() {
            calls.push(["closePath"]);
        },
        fill() {
            calls.push(["fill", this.fillStyle]);
        },
        stroke() {
            calls.push(["stroke", this.strokeStyle]);
        }
    };

    const originX = 20;
    const baselineY = 100;
    const fontSize = 32;
    drawTape(mockCtx, tape, outlines, originX, baselineY, fontSize);

    // FillRect: u=0.5em, v=0.25em, ascent=0.125em, descent=0.125em -> x=20+16=36, y=100-(0.375*32)=88, w=64, h=8
    const fillRectCall = calls.find((c) => c[0] === "fillRect");
    assert.deepEqual(fillRectCall, ["fillRect", 36, 88, 64, 8, "#111111"]);

    // FillContour first MoveTo: st.u=0, st.v=+1em -> y = baselineY - 32 = 68 (negating v!)
    const contourMoves = calls.filter((c) => c[0] === "moveTo");
    assert.ok(contourMoves.some((m) => m[1] === 20 && m[2] === 68));

    // Fallback glyph path (no outline entry for shapeId): forces left/alphabetic and restores host state
    const emptyOutlines = readOutlines(
        new Uint8Array([
            0x46, 0x43, 0x47, 0x4f, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0
        ])
    );
    drawTape(mockCtx, tape, emptyOutlines, originX, baselineY, fontSize);
    const fillTextCall = calls.find((c) => c[0] === "fillText");
    assert.ok(fillTextCall);
    assert.equal(fillTextCall[4], "left");
    assert.equal(fillTextCall[5], "alphabetic");
    assert.equal(mockCtx.textAlign, "center");
    assert.equal(mockCtx.textBaseline, "top");

    // Caret & Selection & canvasToEm round-trip
    const [emU, emV] = canvasToEm(52, 68, originX, baselineY, fontSize);
    assert.equal(emU, ONE_EM);
    assert.equal(emV, ONE_EM);

    drawSelection(
        mockCtx,
        [{ u: ONE_EM, v: -ONE_EM / 4, width: 2 * ONE_EM, extentV: ONE_EM }],
        originX,
        baselineY,
        fontSize
    );
    drawCaret(
        mockCtx,
        { u: ONE_EM, vBase: 0, ascent: (3 * ONE_EM) / 4, descent: ONE_EM / 4, scale: ONE_EM, role: 0 },
        originX,
        baselineY,
        fontSize
    );
    assert.equal(mockCtx.fillStyle, "#111111");
}

// 3. Optional live WASM round-trip if pkg/ has been built
const wasmUrl = new URL("../pkg/formula_core_wasm_bg.wasm", import.meta.url);
if (existsSync(wasmUrl)) {
    const { Renderer, Session, init, version } = await import("../dist/index.js");
    await init(readFileSync(wasmUrl));
    assert.equal(version(), IR_VERSION);

    const math = new Renderer({ tags: "ams", packages: ["noerrors"] });
    const f = math.formula("\\frac{a+b}{\\cancel{c}}", true);
    assert.ok(f.width > 0 && f.ascent > 0 && f.descent > 0);
    assert.ok(f.tape.cmdCount >= 4);
    assert.ok(f.outlines.ids.length >= 3);
    assert.ok(f.svg().startsWith("<svg"));

    const session = Session.source("\\frac{a+b}{c+d}", true);
    const b0 = session.bounds();
    assert.ok(b0.width > 0 && b0.ascent > 0 && b0.descent > 0);
    session.edit(6, 7, "x_1");
    const st = session.stats();
    assert.ok(st.frameHits >= 1);
    const caret = session.caret(6, false);
    assert.ok(caret.scale > 0);
    const hit = session.hit(caret.u + 1000, caret.vBase + 4000);
    assert.ok(hit.offset >= 0);
    const sel = session.selection(6, 9);
    assert.ok(sel.length >= 1);
    session.free();
}

console.log("ir.test.mjs: ok");
