package formula.core

import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import android.os.Build
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.max
import kotlin.math.min

/** One em in 16.16 fixed-point `EmUnit`s (`2^16`). */
const val ONE_EM: Int = 65_536

internal const val EM_SCALE: Float = 1f / 65_536f

/** Host-themeable semantic color design-token slot (`IR_VERSION = 1`). */
enum class ThemeSlot(val code: Int) {
    InkPrimary(0),
    InkMuted(1),
    ErrorStroke(2),
    ErrorSurface(3),
    TokenRed(4),
    TokenBlue(5),
    TokenGreen(6),
    TokenOrange(7),
    TokenPurple(8),
    TokenCyan(9),
    TokenYellow(10),
    TokenNeutral(11);

    companion object {
        private val byCode = entries.associateBy { it.code }
        fun fromCode(code: Int): ThemeSlot? = byCode[code]
    }
}

internal object FlatOp {
    const val FILL_RECT = 0
    const val STROKE_RECT = 1
    const val DRAW_CHAR = 2
    const val DRAW_LINE = 3
    const val FILL_CONTOUR = 4
}

/**
 * Filled paths in glyph-local `y`-down em (`FCGO`): path [i] has
 * `verbs[verbStart[i] until verbStart[i + 1]]` and `(x, y)` pairs starting at
 * `coords[coordStart[i]]`.
 */
internal class Paths(
    val verbStart: IntArray,
    val coordStart: IntArray,
    val verbs: ByteArray,
    val coords: FloatArray,
) {
    val count get() = verbStart.size - 1

    fun path(i: Int): Path {
        val out = Path()
        out.fillType = Path.FillType.WINDING
        var c = coordStart[i]
        for (v in verbStart[i] until verbStart[i + 1]) {
            when (verbs[v].toInt() and 0xFF) {
                0 -> out.moveTo(coords[c], coords[c + 1]).also { c += 2 }
                1 -> out.lineTo(coords[c], coords[c + 1]).also { c += 2 }
                2 -> out.quadTo(coords[c], coords[c + 1], coords[c + 2], coords[c + 3]).also { c += 4 }
                3 -> out.cubicTo(
                    coords[c], coords[c + 1], coords[c + 2], coords[c + 3], coords[c + 4], coords[c + 5],
                ).also { c += 6 }
                else -> out.close()
            }
        }
        return out
    }
}

/**
 * Decodes a 4-byte-aligned little-endian `FCTP` (`IR_VERSION = 1`) command tape.
 */
internal class Tape(bytes: ByteArray) {
    val width: Int
    val ascent: Int
    val descent: Int
    val inkStart: Int
    val inkEnd: Int
    val cmdCount: Int

    val op: ByteArray
    val slot: ByteArray
    val dirMask: ByteArray
    val dashed: ByteArray
    val paintKind: ByteArray
    val themeSlot: ByteArray
    val shapeId: IntArray
    val fixedColor: IntArray
    val u: IntArray
    val v: IntArray
    val cmdWidth: IntArray
    val cmdAscent: IntArray
    val cmdDescent: IntArray
    val thickness: IntArray
    val scale: IntArray
    val codepoint: IntArray
    val stepStart: IntArray
    val stepCount: IntArray
    val srcStart: IntArray
    val srcEnd: IntArray

    val stepVerb: ByteArray
    val stepU1: IntArray
    val stepV1: IntArray
    val stepU2: IntArray
    val stepV2: IntArray
    val stepU: IntArray
    val stepV: IntArray

    val tags: List<Tag>
    val links: List<Link>
    val colored: Boolean
    val maxRunLen: Int

    private val contours: Array<Path?>

    init {
        val r = TapeReader(bytes, MAGIC)
        width = r.i32()
        ascent = r.i32()
        descent = r.i32()
        inkStart = r.i32()
        inkEnd = r.i32()

        val nCmd = r.count(60)
        cmdCount = nCmd
        op = ByteArray(nCmd)
        slot = ByteArray(nCmd)
        dirMask = ByteArray(nCmd)
        dashed = ByteArray(nCmd)
        paintKind = ByteArray(nCmd)
        themeSlot = ByteArray(nCmd)
        shapeId = IntArray(nCmd)
        fixedColor = IntArray(nCmd)
        u = IntArray(nCmd)
        v = IntArray(nCmd)
        cmdWidth = IntArray(nCmd)
        cmdAscent = IntArray(nCmd)
        cmdDescent = IntArray(nCmd)
        thickness = IntArray(nCmd)
        scale = IntArray(nCmd)
        codepoint = IntArray(nCmd)
        stepStart = IntArray(nCmd)
        stepCount = IntArray(nCmd)
        srcStart = IntArray(nCmd)
        srcEnd = IntArray(nCmd)

        var hasColor = false
        val b = r.buffer
        for (i in 0 until nCmd) {
            op[i] = b.get()
            slot[i] = b.get()
            dirMask[i] = b.get()
            dashed[i] = b.get()
            val pk = b.get()
            val ts = b.get()
            paintKind[i] = pk
            themeSlot[i] = ts
            shapeId[i] = b.short.toInt() and 0xFFFF
            fixedColor[i] = b.int
            u[i] = b.int
            v[i] = b.int
            cmdWidth[i] = b.int
            cmdAscent[i] = b.int
            cmdDescent[i] = b.int
            thickness[i] = b.int
            scale[i] = b.int
            codepoint[i] = b.int
            stepStart[i] = b.int
            stepCount[i] = b.int
            srcStart[i] = b.int
            srcEnd[i] = b.int
            val pkInt = pk.toInt() and 0xFF
            val tsInt = ts.toInt() and 0xFF
            if (pkInt == 2 || (pkInt == 1 && tsInt != 0)) hasColor = true
        }

        val nStep = r.count(28)
        stepVerb = ByteArray(nStep)
        stepU1 = IntArray(nStep)
        stepV1 = IntArray(nStep)
        stepU2 = IntArray(nStep)
        stepV2 = IntArray(nStep)
        stepU = IntArray(nStep)
        stepV = IntArray(nStep)
        for (s in 0 until nStep) {
            stepVerb[s] = b.get()
            b.get()
            b.get()
            b.get()
            stepU1[s] = b.int
            stepV1[s] = b.int
            stepU2[s] = b.int
            stepV2[s] = b.int
            stepU[s] = b.int
            stepV[s] = b.int
        }

        for (i in 0 until nCmd) {
            if ((op[i].toInt() and 0xFF) == FlatOp.FILL_CONTOUR) {
                val st = stepStart[i].toLong() and 0xFFFF_FFFFL
                val cnt = stepCount[i].toLong() and 0xFFFF_FFFFL
                if (st + cnt > nStep.toLong()) throw MathException.Tape()
            }
        }

        val parsedTags = mutableListOf<Tag>()
        if (b.remaining() >= 4) {
            val markCount = r.count(28)
            for (m in 0 until markCount) {
                val text = r.utf8()
                val reference = r.utf8()
                val rawLabel = r.utf8()
                val hasLabel = r.i32() != 0
                val hasNumber = r.i32() != 0
                val numberVal = r.i32()
                val mu = r.i32()
                val mv = r.i32()
                val mw = r.i32()
                parsedTags.add(
                    Tag(
                        text = text,
                        number = if (hasNumber) numberVal else null,
                        reference = reference,
                        label = if (hasLabel) rawLabel else null,
                        x = mu * EM_SCALE,
                        y = -mv * EM_SCALE,
                        width = mw * EM_SCALE,
                    ),
                )
            }
        }

        val parsedLinks = mutableListOf<Link>()
        if (b.remaining() >= 4) {
            val linkCount = r.count(28)
            for (l in 0 until linkCount) {
                val label = r.utf8()
                val defined = r.i32() != 0
                val lu = r.i32()
                val lv = r.i32()
                val lw = r.i32()
                val lasc = r.i32()
                val ldesc = r.i32()
                parsedLinks.add(
                    Link(
                        label = label,
                        defined = defined,
                        x = lu * EM_SCALE,
                        y = -(lv.toLong() + lasc.toLong()) * EM_SCALE,
                        width = lw * EM_SCALE,
                        height = (lasc.toLong() + ldesc.toLong()) * EM_SCALE,
                    ),
                )
            }
        }

        var longestRun = 0
        var idx = 0
        while (idx < nCmd) {
            if ((op[idx].toInt() and 0xFF) == FlatOp.DRAW_CHAR && shapeId[idx] != 0) {
                var j = idx + 1
                while (j < nCmd && sameGlyphRun(idx, j)) j++
                if (j - idx > longestRun) longestRun = j - idx
                idx = j
            } else {
                idx++
            }
        }

        tags = parsedTags
        links = parsedLinks
        colored = hasColor
        maxRunLen = longestRun
        contours = arrayOfNulls(nCmd)
    }

    private fun sameGlyphRun(a: Int, b: Int): Boolean =
        (op[b].toInt() and 0xFF) == FlatOp.DRAW_CHAR &&
            shapeId[b] != 0 &&
            scale[b] == scale[a] &&
            paintKind[b] == paintKind[a] &&
            themeSlot[b] == themeSlot[a] &&
            fixedColor[b] == fixedColor[a]

    private fun resolveColor(i: Int, foreground: Int, theme: Map<ThemeSlot, Int>): Int {
        val pk = paintKind[i].toInt() and 0xFF
        val ts = themeSlot[i].toInt() and 0xFF
        val fc = fixedColor[i]
        return when (pk) {
            0 -> foreground
            1 -> {
                val slot = ThemeSlot.fromCode(ts)
                if (slot != null && theme.containsKey(slot)) {
                    theme.getValue(slot)
                } else if (ts == 0) {
                    foreground
                } else {
                    rgbaToArgb(fc)
                }
            }
            2 -> rgbaToArgb(fc)
            else -> foreground
        }
    }

    private fun contour(cmdIdx: Int): Path = contours[cmdIdx] ?: Path().apply {
        fillType = Path.FillType.WINDING
        val start = stepStart[cmdIdx]
        val end = start + stepCount[cmdIdx]
        for (s in start until end) {
            val ux = stepU[s] * EM_SCALE
            val vy = -stepV[s] * EM_SCALE
            when (stepVerb[s].toInt() and 0xFF) {
                0 -> moveTo(ux, vy)
                1 -> lineTo(ux, vy)
                2 -> quadTo(stepU1[s] * EM_SCALE, -stepV1[s] * EM_SCALE, ux, vy)
                3 -> cubicTo(
                    stepU1[s] * EM_SCALE, -stepV1[s] * EM_SCALE,
                    stepU2[s] * EM_SCALE, -stepV2[s] * EM_SCALE,
                    ux, vy,
                )
                else -> close()
            }
        }
    }.also { contours[cmdIdx] = it }

    fun draw(
        canvas: Canvas,
        originX: Float,
        baselineY: Float,
        size: Float,
        color: Int,
        theme: Map<ThemeSlot, Int>,
        face: Face,
        useGlyphs: Boolean,
        outlines: () -> Outlines,
        paint: Paint,
        glyphIds: IntArray,
        glyphPos: FloatArray,
    ) {
        if (size <= 0f || cmdCount == 0) return
        val unit = size * EM_SCALE
        var i = 0
        while (i < cmdCount) {
            when (op[i].toInt() and 0xFF) {
                FlatOp.DRAW_CHAR -> {
                    val sid = shapeId[i]
                    if (sid != 0) {
                        var j = i + 1
                        while (j < cmdCount && sameGlyphRun(i, j)) j++
                        if (scale[i] > 0) {
                            paint.style = Paint.Style.FILL
                            paint.color = resolveColor(i, color, theme)
                            val scalePx = scale[i] * unit
                            if (useGlyphs && Build.VERSION.SDK_INT >= 31) {
                                val count = j - i
                                for (k in 0 until count) {
                                    val idx = i + k
                                    glyphIds[k] = shapeId[idx]
                                    glyphPos[2 * k] = originX + u[idx] * unit
                                    glyphPos[2 * k + 1] = baselineY - v[idx] * unit
                                }
                                paint.textSize = scalePx
                                canvas.drawGlyphs(glyphIds, 0, glyphPos, 0, count, face.font, paint)
                            } else {
                                val ol = outlines()
                                for (idx in i until j) {
                                    val shape = ol.path(shapeId[idx]) ?: continue
                                    canvas.save()
                                    canvas.translate(originX + u[idx] * unit, baselineY - v[idx] * unit)
                                    canvas.scale(scalePx, scalePx)
                                    canvas.drawPath(shape, paint)
                                    canvas.restore()
                                }
                            }
                        }
                        i = j
                        continue
                    } else if (codepoint[i] != 0 && scale[i] > 0 && Character.isValidCodePoint(codepoint[i])) {
                        paint.style = Paint.Style.FILL
                        paint.color = resolveColor(i, color, theme)
                        paint.textSize = scale[i] * unit
                        paint.typeface = Typeface.DEFAULT
                        val str = String(Character.toChars(codepoint[i]))
                        canvas.drawText(str, originX + u[i] * unit, baselineY - v[i] * unit, paint)
                    }
                }

                FlatOp.FILL_RECT -> {
                    val w = cmdWidth[i].toLong() * unit
                    val h = (cmdAscent[i].toLong() + cmdDescent[i].toLong()) * unit
                    if (w > 0f && h > 0f) {
                        paint.style = Paint.Style.FILL
                        paint.color = resolveColor(i, color, theme)
                        val left = originX + u[i] * unit
                        val top = baselineY - (v[i].toLong() + cmdAscent[i].toLong()) * unit
                        val bottom = baselineY - (v[i].toLong() - cmdDescent[i].toLong()) * unit
                        canvas.drawRect(left, top, left + w, bottom, paint)
                    }
                }

                FlatOp.STROKE_RECT -> {
                    val w = cmdWidth[i].toLong() * unit
                    val h = (cmdAscent[i].toLong() + cmdDescent[i].toLong()) * unit
                    val th = thickness[i] * unit
                    if (w > 0f && h > 0f && th > 0f) {
                        val left = originX + u[i] * unit
                        val top = baselineY - (v[i].toLong() + cmdAscent[i].toLong()) * unit
                        val right = left + w
                        val bottom = baselineY - (v[i].toLong() - cmdDescent[i].toLong()) * unit
                        val half = min(th * 0.5f, min(w, h) * 0.5f)
                        paint.style = Paint.Style.STROKE
                        paint.strokeWidth = th
                        paint.strokeJoin = Paint.Join.MITER
                        paint.strokeCap = Paint.Cap.BUTT
                        paint.color = resolveColor(i, color, theme)
                        if ((dashed[i].toInt() and 0xFF) != 0) {
                            paint.pathEffect = DashPathEffect(
                                floatArrayOf(max(th * 3f, size * 0.1f), max(th * 2f, size * 0.08f)),
                                0f,
                            )
                        }
                        canvas.drawRect(left + half, top + half, right - half, bottom - half, paint)
                        paint.pathEffect = null
                        paint.style = Paint.Style.FILL
                    }
                }

                FlatOp.DRAW_LINE -> {
                    val dir = dirMask[i].toInt() and 0xFF
                    val th = thickness[i] * unit
                    if (dir != 0 && th > 0f) {
                        val x0 = originX + u[i] * unit
                        val x1 = originX + (u[i].toLong() + cmdWidth[i].toLong()) * unit
                        val yTop = baselineY - (v[i].toLong() + cmdAscent[i].toLong()) * unit
                        val yBot = baselineY - (v[i].toLong() - cmdDescent[i].toLong()) * unit
                        paint.style = Paint.Style.STROKE
                        paint.strokeWidth = th
                        paint.strokeCap = Paint.Cap.BUTT
                        paint.color = resolveColor(i, color, theme)
                        if ((dashed[i].toInt() and 0xFF) != 0) {
                            paint.pathEffect = DashPathEffect(
                                floatArrayOf(max(th * 3f, size * 0.1f), max(th * 2f, size * 0.08f)),
                                0f,
                            )
                        }
                        if ((dir and 1) != 0) canvas.drawLine(x0, yBot, x1, yTop, paint)
                        if ((dir and 2) != 0) canvas.drawLine(x0, yTop, x1, yBot, paint)
                        paint.pathEffect = null
                        paint.style = Paint.Style.FILL
                    }
                }

                FlatOp.FILL_CONTOUR -> {
                    if (stepCount[i] > 0) {
                        paint.style = Paint.Style.FILL
                        paint.color = resolveColor(i, color, theme)
                        canvas.save()
                        canvas.translate(originX, baselineY)
                        canvas.scale(size, size)
                        canvas.drawPath(contour(i), paint)
                        canvas.restore()
                    }
                }
            }
            i++
        }
    }

    fun path(size: Float, outlines: Outlines): Path {
        val out = Path()
        out.fillType = Path.FillType.WINDING
        if (size <= 0f || cmdCount == 0) return out
        val unit = size * EM_SCALE
        val m = Matrix()
        var strokePaint: Paint? = null
        val tmpSrc = Path()
        val tmpDst = Path()

        for (i in 0 until cmdCount) {
            when (op[i].toInt() and 0xFF) {
                FlatOp.DRAW_CHAR -> {
                    val sid = shapeId[i]
                    if (sid != 0 && scale[i] > 0) {
                        val shape = outlines.path(sid) ?: continue
                        val scalePx = scale[i] * unit
                        m.setScale(scalePx, scalePx)
                        m.postTranslate(u[i] * unit, -v[i] * unit)
                        out.addPath(shape, m)
                    }
                }

                FlatOp.FILL_RECT -> {
                    val w = cmdWidth[i].toLong() * unit
                    val h = (cmdAscent[i].toLong() + cmdDescent[i].toLong()) * unit
                    if (w > 0f && h > 0f) {
                        val left = u[i] * unit
                        val top = -(v[i].toLong() + cmdAscent[i].toLong()) * unit
                        val bottom = -(v[i].toLong() - cmdDescent[i].toLong()) * unit
                        out.addRect(left, top, left + w, bottom, Path.Direction.CW)
                    }
                }

                FlatOp.STROKE_RECT -> {
                    val w = cmdWidth[i].toLong() * unit
                    val h = (cmdAscent[i].toLong() + cmdDescent[i].toLong()) * unit
                    val th = thickness[i] * unit
                    if (w > 0f && h > 0f && th > 0f) {
                        val sp = strokePaint ?: Paint().also { strokePaint = it }
                        val left = u[i] * unit
                        val top = -(v[i].toLong() + cmdAscent[i].toLong()) * unit
                        val right = left + w
                        val bottom = -(v[i].toLong() - cmdDescent[i].toLong()) * unit
                        val half = min(th * 0.5f, min(w, h) * 0.5f)
                        tmpSrc.rewind()
                        tmpSrc.addRect(left + half, top + half, right - half, bottom - half, Path.Direction.CW)
                        sp.style = Paint.Style.STROKE
                        sp.strokeWidth = th
                        sp.strokeJoin = Paint.Join.MITER
                        sp.strokeCap = Paint.Cap.BUTT
                        sp.pathEffect = if ((dashed[i].toInt() and 0xFF) != 0) {
                            DashPathEffect(floatArrayOf(max(th * 3f, size * 0.1f), max(th * 2f, size * 0.08f)), 0f)
                        } else {
                            null
                        }
                        tmpDst.rewind()
                        sp.getFillPath(tmpSrc, tmpDst)
                        out.addPath(tmpDst)
                    }
                }

                FlatOp.DRAW_LINE -> {
                    val dir = dirMask[i].toInt() and 0xFF
                    val th = thickness[i] * unit
                    if (dir != 0 && th > 0f) {
                        val sp = strokePaint ?: Paint().also { strokePaint = it }
                        val x0 = u[i] * unit
                        val x1 = (u[i].toLong() + cmdWidth[i].toLong()) * unit
                        val yTop = -(v[i].toLong() + cmdAscent[i].toLong()) * unit
                        val yBot = -(v[i].toLong() - cmdDescent[i].toLong()) * unit
                        tmpSrc.rewind()
                        if ((dir and 1) != 0) {
                            tmpSrc.moveTo(x0, yBot)
                            tmpSrc.lineTo(x1, yTop)
                        }
                        if ((dir and 2) != 0) {
                            tmpSrc.moveTo(x0, yTop)
                            tmpSrc.lineTo(x1, yBot)
                        }
                        sp.style = Paint.Style.STROKE
                        sp.strokeWidth = th
                        sp.strokeCap = Paint.Cap.BUTT
                        sp.pathEffect = if ((dashed[i].toInt() and 0xFF) != 0) {
                            DashPathEffect(floatArrayOf(max(th * 3f, size * 0.1f), max(th * 2f, size * 0.08f)), 0f)
                        } else {
                            null
                        }
                        tmpDst.rewind()
                        sp.getFillPath(tmpSrc, tmpDst)
                        out.addPath(tmpDst)
                    }
                }

                FlatOp.FILL_CONTOUR -> {
                    if (stepCount[i] > 0) {
                        m.setScale(size, size)
                        out.addPath(contour(i), m)
                    }
                }
            }
        }
        return out
    }

    companion object {
        const val MAGIC = 0x50544346 // "FCTP"
        const val VERSION = 1

        private fun rgbaToArgb(c: Int): Int = (c ushr 8) or (c shl 24)
    }
}

/**
 * The outlines of distinct glyphs (`FCGO`, `IR_VERSION = 1`), sorted by `shape_id`,
 * in glyph-local `y`-down em; each made into a [Path] once, when first drawn.
 */
internal class Outlines(bytes: ByteArray) {
    private val ids: IntArray
    private val paths: Paths
    private val made: Array<Path?>

    init {
        val r = TapeReader(bytes, MAGIC)
        ids = r.u16()
        paths = r.paths()
        if (paths.verbStart.size != ids.size + 1 || paths.coordStart.size != ids.size + 1) {
            throw MathException.Tape()
        }
        made = arrayOfNulls(ids.size)
    }

    val count get() = ids.size

    fun path(id: Int): Path? {
        val i = ids.binarySearch(id)
        if (i < 0) return null
        return made[i] ?: paths.path(i).also { made[i] = it }
    }

    companion object {
        const val MAGIC = 0x4F474346 // "FCGO"
    }
}

internal class TapeReader(bytes: ByteArray, magic: Int) {
    val buffer: ByteBuffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)

    init {
        if (buffer.remaining() < 8 || buffer.int != magic || buffer.int != Tape.VERSION) {
            throw MathException.Tape()
        }
    }

    fun i32(): Int = check(4).int

    fun count(elementBytes: Int): Int {
        val n = check(4).int
        if (n < 0 || n.toLong() * elementBytes > buffer.remaining()) throw MathException.Tape()
        return n
    }

    private fun check(bytes: Int): ByteBuffer {
        if (buffer.remaining() < bytes) throw MathException.Tape()
        return buffer
    }

    private fun pad(bytes: Int) {
        val skip = (4 - bytes % 4) % 4
        buffer.position(minOf(buffer.limit(), buffer.position() + skip))
    }

    fun u8(): ByteArray {
        val n = count(1)
        val out = ByteArray(n)
        buffer.get(out)
        pad(n)
        return out
    }

    fun utf8(): String = u8().decodeToString()

    fun u16(): IntArray {
        val n = count(2)
        val out = IntArray(n) { buffer.short.toInt() and 0xFFFF }
        pad(2 * n)
        return out
    }

    fun u32(): IntArray {
        val n = count(4)
        return IntArray(n) { buffer.int }
    }

    fun f32s(): FloatArray {
        val n = count(4)
        return FloatArray(n) { buffer.float }
    }

    fun paths() = Paths(u32(), u32(), u8(), f32s())
}
