// Canvas2D (`Path2D`) renderer for `FCTP` (`Tape`) + `FCGO` (`ShapeOutlines`),
// plus interactive `Session` caret, selection, and hit-test coordinate helpers.
//
// Canvas2D uses `y`-down pixel coordinates while Composition IR uses `16.16`
// fixed-point `EmUnit` (`1 em == 65536`, `u` right, `v` UP above baseline):
//   x = originX + (u / 65536) * fontSize
//   y = baselineY - (v / 65536) * fontSize

import {
    CMD_STRIDE,
    ONE_EM,
    OP_DRAW_CHAR,
    OP_DRAW_LINE,
    OP_FILL_CONTOUR,
    OP_FILL_RECT,
    OP_STROKE_RECT,
    SLANT_DOWN,
    SLANT_UP,
    STEP_STRIDE,
    ThemeSlot,
    VERB_CUBIC,
    VERB_LINE,
    VERB_MOVE,
    VERB_QUAD,
    type OutlinePaths,
    type ShapeOutlines,
    type Tape,
    type ThemePalette,
    findOutline,
    outlinePathData,
    resolvePaint
} from "./ir.js";

/** Caret geometry in `EmUnit` (`1 em == 65536`, `u` right, `vBase` up). */
export interface CaretGeometry {
    u: number;
    vBase: number;
    ascent: number;
    descent: number;
    scale: number;
    role: number;
}

/** Selection highlight rectangle `[u, u + width] × [v, v + extentV]` in `EmUnit`. */
export interface SelectionRect {
    u: number;
    v: number;
    width: number;
    extentV: number;
}

function glyphPath2D(outlines: ShapeOutlines, index: number): Path2D {
    let cache = outlines.cache;
    if (!cache) {
        cache = new Array<Path2D | undefined>(outlines.ids.length);
        outlines.cache = cache;
    }
    let path = cache[index];
    if (!path) {
        path = new Path2D(outlinePathData(outlines.paths, index));
        cache[index] = path;
    }
    return path;
}

function traceOutlineOnContext(
    ctx: CanvasRenderingContext2D,
    paths: OutlinePaths,
    index: number,
    scalePx: number,
    gx: number,
    gy: number
): void {
    let c = paths.start.coords[index];
    const p = paths.coords;
    ctx.beginPath();
    for (let v = paths.start.verbs[index]; v < paths.start.verbs[index + 1]; v++) {
        switch (paths.verbs[v]) {
            case VERB_MOVE:
                ctx.moveTo(gx + p[c] * scalePx, gy + p[c + 1] * scalePx);
                c += 2;
                break;
            case VERB_LINE:
                ctx.lineTo(gx + p[c] * scalePx, gy + p[c + 1] * scalePx);
                c += 2;
                break;
            case VERB_QUAD:
                ctx.quadraticCurveTo(
                    gx + p[c] * scalePx,
                    gy + p[c + 1] * scalePx,
                    gx + p[c + 2] * scalePx,
                    gy + p[c + 3] * scalePx
                );
                c += 4;
                break;
            case VERB_CUBIC:
                ctx.bezierCurveTo(
                    gx + p[c] * scalePx,
                    gy + p[c + 1] * scalePx,
                    gx + p[c + 2] * scalePx,
                    gy + p[c + 3] * scalePx,
                    gx + p[c + 4] * scalePx,
                    gy + p[c + 5] * scalePx
                );
                c += 6;
                break;
            default:
                ctx.closePath();
        }
    }
    ctx.fill("nonzero");
}

function traceContourSteps(
    target: Path2D | CanvasRenderingContext2D,
    tape: Tape,
    stepStart: number,
    stepCount: number,
    originX: number,
    baselineY: number,
    pxPerUnit: number
): void {
    const view = tape.view;
    const end = Math.min(tape.stepCount, stepStart + stepCount);
    for (let j = stepStart; j < end; j++) {
        const b = tape.stepsOffset + j * STEP_STRIDE;
        const verb = view.getUint8(b);
        switch (verb) {
            case VERB_MOVE:
                target.moveTo(
                    originX + view.getInt32(b + 20, true) * pxPerUnit,
                    baselineY - view.getInt32(b + 24, true) * pxPerUnit
                );
                break;
            case VERB_LINE:
                target.lineTo(
                    originX + view.getInt32(b + 20, true) * pxPerUnit,
                    baselineY - view.getInt32(b + 24, true) * pxPerUnit
                );
                break;
            case VERB_QUAD:
                target.quadraticCurveTo(
                    originX + view.getInt32(b + 4, true) * pxPerUnit,
                    baselineY - view.getInt32(b + 8, true) * pxPerUnit,
                    originX + view.getInt32(b + 20, true) * pxPerUnit,
                    baselineY - view.getInt32(b + 24, true) * pxPerUnit
                );
                break;
            case VERB_CUBIC:
                target.bezierCurveTo(
                    originX + view.getInt32(b + 4, true) * pxPerUnit,
                    baselineY - view.getInt32(b + 8, true) * pxPerUnit,
                    originX + view.getInt32(b + 12, true) * pxPerUnit,
                    baselineY - view.getInt32(b + 16, true) * pxPerUnit,
                    originX + view.getInt32(b + 20, true) * pxPerUnit,
                    baselineY - view.getInt32(b + 24, true) * pxPerUnit
                );
                break;
            default:
                target.closePath();
        }
    }
}

/**
 * Renders an `FCTP` `tape` and `FCGO` `outlines` onto `ctx` (`y`-down) with root
 * baseline origin at `(originX, baselineY)` and `fontSize` pixels per em.
 * Inherited ink uses `ctx.fillStyle` at entry.
 */
export function drawTape(
    ctx: CanvasRenderingContext2D,
    tape: Tape,
    outlines: ShapeOutlines,
    originX: number,
    baselineY: number,
    fontSize: number,
    theme?: ThemePalette
): void {
    const hostFill = ctx.fillStyle;
    const hostStroke = ctx.strokeStyle;
    const pxPerUnit = fontSize / ONE_EM;
    const hasPath2D = typeof Path2D === "function";
    const v = tape.view;

    ctx.save();
    for (let i = 0; i < tape.cmdCount; i++) {
        const b = tape.cmdsOffset + i * CMD_STRIDE;
        const op = v.getUint8(b);
        const paintKind = v.getUint8(b + 4);
        const themeSlot = v.getUint8(b + 5);
        const fixedColor = v.getUint32(b + 8, true);
        const explicitColor = resolvePaint(paintKind, themeSlot, fixedColor, theme);

        if (op === OP_FILL_RECT) {
            const u = v.getInt32(b + 12, true);
            const cv = v.getInt32(b + 16, true);
            const w = v.getInt32(b + 20, true);
            const asc = v.getInt32(b + 24, true);
            const desc = v.getInt32(b + 28, true);
            ctx.fillStyle = explicitColor ?? hostFill;
            ctx.fillRect(
                originX + u * pxPerUnit,
                baselineY - (cv + asc) * pxPerUnit,
                w * pxPerUnit,
                (asc + desc) * pxPerUnit
            );
        } else if (op === OP_STROKE_RECT) {
            const dashed = v.getUint8(b + 3) !== 0;
            const u = v.getInt32(b + 12, true);
            const cv = v.getInt32(b + 16, true);
            const wPx = v.getInt32(b + 20, true) * pxPerUnit;
            const asc = v.getInt32(b + 24, true);
            const desc = v.getInt32(b + 28, true);
            const hPx = (asc + desc) * pxPerUnit;
            const th = v.getInt32(b + 32, true) * pxPerUnit;
            if (th > 0) {
                ctx.strokeStyle = explicitColor ?? (typeof hostFill === "string" ? hostFill : hostStroke);
                ctx.lineWidth = th;
                ctx.setLineDash(dashed ? [3 * th, 2 * th] : []);
                ctx.strokeRect(
                    originX + u * pxPerUnit + th * 0.5,
                    baselineY - (cv + asc) * pxPerUnit + th * 0.5,
                    Math.max(0, wPx - th),
                    Math.max(0, hPx - th)
                );
                if (dashed) ctx.setLineDash([]);
            }
        } else if (op === OP_DRAW_CHAR) {
            const shapeId = v.getUint16(b + 6, true);
            const u = v.getInt32(b + 12, true);
            const cv = v.getInt32(b + 16, true);
            const scalePx = (v.getInt32(b + 36, true) / ONE_EM) * fontSize;
            const gx = originX + u * pxPerUnit;
            const gy = baselineY - cv * pxPerUnit;
            ctx.fillStyle = explicitColor ?? hostFill;

            const outlineIdx = shapeId !== 0 ? findOutline(outlines, shapeId) : -1;
            if (outlineIdx >= 0) {
                if (hasPath2D) {
                    ctx.save();
                    ctx.translate(gx, gy);
                    ctx.scale(scalePx, scalePx);
                    ctx.fill(glyphPath2D(outlines, outlineIdx), "nonzero");
                    ctx.restore();
                } else {
                    traceOutlineOnContext(ctx, outlines.paths, outlineIdx, scalePx, gx, gy);
                }
            } else {
                const cp = v.getUint32(b + 40, true);
                if (cp !== 0) {
                    ctx.save();
                    ctx.font = `${scalePx}px serif`;
                    ctx.textAlign = "left";
                    ctx.textBaseline = "alphabetic";
                    ctx.fillText(String.fromCodePoint(cp), gx, gy);
                    ctx.restore();
                }
            }
        } else if (op === OP_DRAW_LINE) {
            const dirMask = v.getUint8(b + 2);
            const dashed = v.getUint8(b + 3) !== 0;
            const u = v.getInt32(b + 12, true);
            const cv = v.getInt32(b + 16, true);
            const w = v.getInt32(b + 20, true);
            const asc = v.getInt32(b + 24, true);
            const desc = v.getInt32(b + 28, true);
            const th = v.getInt32(b + 32, true) * pxPerUnit;
            if (dirMask !== 0 && th > 0) {
                const x0 = originX + u * pxPerUnit;
                const x1 = originX + (u + w) * pxPerUnit;
                const yTop = baselineY - (cv + asc) * pxPerUnit;
                const yBot = baselineY - (cv - desc) * pxPerUnit;
                ctx.strokeStyle = explicitColor ?? (typeof hostFill === "string" ? hostFill : hostStroke);
                ctx.lineWidth = th;
                ctx.lineCap = "butt";
                ctx.setLineDash(dashed ? [3 * th, 2 * th] : []);
                ctx.beginPath();
                if (dirMask & SLANT_UP) {
                    ctx.moveTo(x0, yBot);
                    ctx.lineTo(x1, yTop);
                }
                if (dirMask & SLANT_DOWN) {
                    ctx.moveTo(x0, yTop);
                    ctx.lineTo(x1, yBot);
                }
                ctx.stroke();
                if (dashed) ctx.setLineDash([]);
            }
        } else if (op === OP_FILL_CONTOUR) {
            const stepStart = v.getUint32(b + 44, true);
            const stepCount = v.getUint32(b + 48, true);
            if (stepCount > 0) {
                ctx.fillStyle = explicitColor ?? hostFill;
                if (hasPath2D) {
                    const p = new Path2D();
                    traceContourSteps(p, tape, stepStart, stepCount, originX, baselineY, pxPerUnit);
                    ctx.fill(p, "nonzero");
                } else {
                    ctx.beginPath();
                    traceContourSteps(ctx, tape, stepStart, stepCount, originX, baselineY, pxPerUnit);
                    ctx.fill("nonzero");
                }
            }
        }
    }
    ctx.restore();
    ctx.fillStyle = hostFill;
    ctx.strokeStyle = hostStroke;
}

/** Draws `Session.selection(...)` highlight boxes in `y`-down Canvas2D coordinates. */
export function drawSelection(
    ctx: CanvasRenderingContext2D,
    rects: readonly SelectionRect[],
    originX: number,
    baselineY: number,
    fontSize: number,
    theme?: ThemePalette
): void {
    if (rects.length === 0) return;
    const prevFill = ctx.fillStyle;
    const pxPerUnit = fontSize / ONE_EM;
    ctx.save();
    ctx.fillStyle = theme?.[ThemeSlot.SelectionSurface] ?? "rgba(59, 130, 246, 0.25)";
    for (const r of rects) {
        ctx.fillRect(
            originX + r.u * pxPerUnit,
            baselineY - (r.v + r.extentV) * pxPerUnit,
            r.width * pxPerUnit,
            r.extentV * pxPerUnit
        );
    }
    ctx.restore();
    ctx.fillStyle = prevFill;
}

/** Draws `Session.caret(...)` vertical caret bar in `y`-down Canvas2D coordinates. */
export function drawCaret(
    ctx: CanvasRenderingContext2D,
    caret: CaretGeometry,
    originX: number,
    baselineY: number,
    fontSize: number,
    theme?: ThemePalette,
    widthPx = 2
): void {
    const prevFill = ctx.fillStyle;
    const pxPerUnit = fontSize / ONE_EM;
    const x = originX + caret.u * pxPerUnit;
    const yTop = baselineY - (caret.vBase + caret.ascent) * pxPerUnit;
    const height = (caret.ascent + caret.descent) * pxPerUnit;
    ctx.save();
    ctx.fillStyle = theme?.[ThemeSlot.CaretStroke] ?? "rgb(37, 99, 235)";
    ctx.fillRect(x - widthPx * 0.5, yTop, widthPx, Math.max(2, height));
    ctx.restore();
    ctx.fillStyle = prevFill;
}

/** Converts Canvas2D `(x, y)` coordinates (`y`-down) to `EmUnit` `[u, v]` (`v`-up). */
export function canvasToEm(
    x: number,
    y: number,
    originX: number,
    baselineY: number,
    fontSize: number
): [number, number] {
    const u = Math.round(((x - originX) / fontSize) * ONE_EM);
    const v = Math.round(((baselineY - y) / fontSize) * ONE_EM);
    return [u, v];
}
