package formula.core

import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.os.Build
import android.annotation.TargetApi
import formula.core.bindings.Formula as CoreFormula
import java.io.File
import java.nio.ByteBuffer
import kotlin.math.ceil

/**
 * The bundled math font, made from its bytes for one [Renderer] (not a
 * process-wide cache). Glyphs are drawn by id on API 31 and later, and
 * from their outlines before.
 */
internal class Face {
    private val bytes: ByteArray = formula.core.bindings.font()

    /** Whether to draw glyphs by id ([Canvas.drawGlyphs], API 31). */
    val glyphs = Build.VERSION.SDK_INT >= 31

    /** The font for [Canvas.drawGlyphs]. */
    val font: android.graphics.fonts.Font by lazy { font29() }

    @TargetApi(29)
    private fun font29(): android.graphics.fonts.Font {
        // Font.Builder takes a direct buffer.
        val buffer = ByteBuffer.allocateDirect(bytes.size).put(bytes)
        buffer.flip()
        return android.graphics.fonts.Font.Builder(buffer).build()
    }

    val typeface: Typeface by lazy {
        if (Build.VERSION.SDK_INT >= 29) {
            Typeface.CustomFallbackBuilder(android.graphics.fonts.FontFamily.Builder(font).build()).build()
        } else {
            // Before API 29 a Typeface comes from a file only; it stays
            // mapped once made.
            val file = File.createTempFile("formula", ".otf")
            try {
                file.writeBytes(bytes)
                Typeface.createFromFile(file)
            } finally {
                file.delete()
            }
        }
    }
}

/**
 * An equation number or `\tag` the formula draws; ([x], [y]) is the left
 * end of its baseline, in em from the formula's baseline origin, y down.
 */
data class Tag(
    /** As shown, e.g. `(3)`. */
    val text: String,
    /** The automatic number, or null for a `\tag`. */
    val number: Int?,
    /** As `\ref` shows it, e.g. `3`. */
    val reference: String,
    val label: String?,
    val x: Float,
    val y: Float,
    val width: Float,
)

/**
 * A `\ref` or `\eqref` area, in em from the formula's baseline origin, y
 * down; ([x], [y]) is its top-left corner. [defined] is false for a label no
 * formula defines (shown as `???`).
 */
data class Link(
    val label: String,
    val defined: Boolean,
    val x: Float,
    val y: Float,
    val width: Float,
    val height: Float,
)

/**
 * A laid-out formula. Lengths are in em of the text it sits in: multiply by
 * the text size in pixels.
 */
class Formula internal constructor(private val core: CoreFormula, private val face: Face) {
    private val packed = Packed(core.packed())

    /** The advance. */
    val width get() = packed.width

    /** Above the baseline. */
    val ascent get() = packed.ascent

    /** Below the baseline. */
    val descent get() = packed.descent

    /** The ink's horizontal extent: italic letters can overhang the advance. */
    val start get() = packed.start
    val end get() = packed.end

    /** A description for accessibility: the source, white space collapsed. */
    val alt: String = core.alt()

    val tags: List<Tag> = core.tags().map {
        Tag(it.text, it.number?.toInt(), it.reference, it.label, it.x, it.y, it.width)
    }

    val links: List<Link> = core.links().map { Link(it.label, it.defined, it.x, it.y, it.width, it.height) }

    /** Whether any part has its own color (`\color`); the rest takes the text's. */
    val colored get() = packed.palette.isNotEmpty()

    /** Draw glyphs by id; false draws their outlines (tests compare the two). */
    internal var glyphs = face.glyphs

    // Made once per formula, when first drawn: the outlines (before API
    // 31), the filled paths in em, and the glyph positions in pixels.
    private val outlines by lazy { Outlines(core.outlines()) }
    private val shapes by lazy { Array(packed.paths.count) { packed.paths.path(it) } }
    private val points by lazy { FloatArray(packed.positions.size) }
    // Unhinted glyphs at fractional positions, as the outlines are drawn
    // (by default Android hints glyphs and rounds their positions).
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
        hinting = Paint.HINTING_OFF
    }

    /**
     * Draws it with its baseline origin at ([x], [y]), [size] pixels to the
     * em. Parts without a color of their own take [color] (ARGB).
     */
    fun draw(canvas: Canvas, x: Float, y: Float, size: Float, color: Int) {
        val p = packed
        var run = 0
        var rule = 0
        var path = 0
        paint.style = Paint.Style.FILL
        for (op in p.ops) {
            when (op.toInt()) {
                Op.RUN -> {
                    paint.color = fill(p.runColor[run], color)
                    run(canvas, run, x, y, size)
                    run++
                }
                Op.RULE -> {
                    paint.color = fill(p.ruleColor[rule], color)
                    val r = p.rules
                    val left = x + r[4 * rule] * size
                    val top = y + r[4 * rule + 1] * size
                    canvas.drawRect(left, top, left + r[4 * rule + 2] * size, top + r[4 * rule + 3] * size, paint)
                    rule++
                }
                Op.PATH -> {
                    paint.color = fill(p.pathColor[path], color)
                    canvas.save()
                    canvas.translate(x, y)
                    canvas.scale(size, size)
                    canvas.drawPath(shapes[path], paint)
                    canvas.restore()
                    path++
                }
            }
        }
    }

    private fun run(canvas: Canvas, run: Int, x: Float, y: Float, size: Float) {
        val p = packed
        val a = p.runStart[run]
        val b = p.runStart[run + 1]
        val scale = size * p.runScale[run]
        if (glyphs && Build.VERSION.SDK_INT >= 31) {
            val at = points
            for (i in 2 * a until 2 * b step 2) {
                at[i] = x + p.positions[i] * size
                at[i + 1] = y + p.positions[i + 1] * size
            }
            paint.textSize = scale
            canvas.drawGlyphs(p.ids, a, at, 2 * a, b - a, face.font, paint)
        } else {
            for (g in a until b) {
                val shape = outlines.path(p.ids[g]) ?: continue
                canvas.save()
                canvas.translate(x + p.positions[2 * g] * size, y + p.positions[2 * g + 1] * size)
                canvas.scale(scale, scale)
                canvas.drawPath(shape, paint)
                canvas.restore()
            }
        }
    }

    /**
     * Its outline as one path, [size] pixels to the em, y down from the
     * baseline origin; for drawing without glyphs (a mask, an export).
     */
    fun path(size: Float): Path {
        val out = Path()
        val p = packed
        val m = Matrix()
        var run = 0
        var rule = 0
        var path = 0
        for (op in p.ops) {
            when (op.toInt()) {
                Op.RUN -> {
                    val scale = size * p.runScale[run]
                    for (g in p.runStart[run] until p.runStart[run + 1]) {
                        val shape = outlines.path(p.ids[g]) ?: continue
                        m.setScale(scale, scale)
                        m.postTranslate(p.positions[2 * g] * size, p.positions[2 * g + 1] * size)
                        out.addPath(shape, m)
                    }
                    run++
                }
                Op.RULE -> {
                    val r = p.rules
                    val left = r[4 * rule] * size
                    val top = r[4 * rule + 1] * size
                    out.addRect(left, top, left + r[4 * rule + 2] * size, top + r[4 * rule + 3] * size, Path.Direction.CW)
                    rule++
                }
                Op.PATH -> {
                    m.setScale(size, size)
                    out.addPath(shapes[path], m)
                    path++
                }
            }
        }
        return out
    }

    /**
     * A drawable of it, [size] pixels to the em, as large as its box (the
     * ink may overhang): e.g. for an ImageView or a compound drawable.
     */
    fun drawable(size: Float, color: Int): Drawable = Picture(this, size, color)

    /** Color index → its color (ARGB), or null for the text's. */
    internal fun palette(index: Int): Int? {
        if (index <= 0 || index > packed.palette.size) return null
        val c = packed.palette[index - 1]
        return (c ushr 8) or (c shl 24)
    }

    private fun fill(index: Int, text: Int) = palette(index) ?: text
}

private class Picture(val formula: Formula, val size: Float, val color: Int) : Drawable() {
    private var alpha = 255

    override fun draw(canvas: Canvas) {
        val b = bounds
        // The alpha applies to every part, colored ones too.
        val layer = if (alpha < 255) canvas.saveLayerAlpha(null, alpha) else -1
        formula.draw(canvas, b.left.toFloat(), b.top + formula.ascent * size, size, color)
        if (layer >= 0) canvas.restoreToCount(layer)
    }

    override fun getIntrinsicWidth() = ceil(formula.width * size).toInt()

    override fun getIntrinsicHeight() = ceil((formula.ascent + formula.descent) * size).toInt()

    override fun setAlpha(alpha: Int) {
        this.alpha = alpha
        invalidateSelf()
    }

    override fun getAlpha() = alpha

    override fun setColorFilter(filter: ColorFilter?) {}

    @Deprecated("Deprecated in Java")
    override fun getOpacity() = PixelFormat.TRANSLUCENT
}
