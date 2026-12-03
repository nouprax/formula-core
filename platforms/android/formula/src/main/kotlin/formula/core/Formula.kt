package formula.core

import android.annotation.TargetApi
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.os.Build
import formula.core.bindings.Formula as CoreFormula
import java.io.File
import java.nio.ByteBuffer
import kotlin.math.ceil

/**
 * The bundled math font, made from its bytes for one [Renderer] or [Session]
 * (not a process-wide cache). Glyphs are drawn by id on API 31 and later, and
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
    internal val tape = Tape(core.tape())
    private val metrics = core.metrics()

    /** The advance. */
    val width: Float get() = metrics.width

    /** Above the baseline. */
    val ascent: Float get() = metrics.ascent

    /** Below the baseline. */
    val descent: Float get() = metrics.descent

    /** The ink's horizontal extent: italic letters can overhang the advance. */
    val start: Float get() = metrics.start
    val end: Float get() = metrics.end

    /** A description for accessibility: the source, white space collapsed. */
    val alt: String = core.alt()

    val tags: List<Tag> = core.tags().map {
        Tag(it.text, it.number?.toInt(), it.reference, it.label, it.x, it.y, it.width)
    }

    val links: List<Link> = core.links().map { Link(it.label, it.defined, it.x, it.y, it.width, it.height) }

    /** Whether any part has an explicit or semantic color (`\color`, `noerrors`); the rest takes the text's. */
    val colored: Boolean get() = tape.colored

    /** Draw glyphs by id; false draws their outlines (tests compare the two). */
    internal var glyphs = face.glyphs

    internal val outlines by lazy { Outlines(core.outlines()) }
    private val glyphIds by lazy { IntArray(tape.maxRunLen) }
    private val glyphPos by lazy { FloatArray(2 * tape.maxRunLen) }

    // Unhinted glyphs at fractional positions, matching vector outline placement.
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
        hinting = Paint.HINTING_OFF
    }

    /**
     * Draws it with its baseline origin at ([x], [y]), [size] pixels to the
     * em. Parts without a color of their own take [color] (ARGB), and semantic
     * design tokens may be overridden in [theme].
     */
    @JvmOverloads
    fun draw(
        canvas: Canvas,
        x: Float,
        y: Float,
        size: Float,
        color: Int,
        theme: Map<ThemeSlot, Int> = emptyMap(),
    ) {
        val useGlyphs = glyphs && Build.VERSION.SDK_INT >= 31
        tape.draw(
            canvas = canvas,
            originX = x,
            baselineY = y,
            size = size,
            color = color,
            theme = theme,
            face = face,
            useGlyphs = useGlyphs,
            outlines = { outlines },
            paint = paint,
            glyphIds = if (useGlyphs) glyphIds else EMPTY_INTS,
            glyphPos = if (useGlyphs) glyphPos else EMPTY_FLOATS,
        )
    }

    /**
     * Its outline as one path, [size] pixels to the em, y down from the
     * baseline origin; for drawing without glyphs (a mask, an export).
     */
    fun path(size: Float): Path = tape.path(size, outlines)

    /**
     * A drawable of it, [size] pixels to the em, as large as its box (the
     * ink may overhang): e.g. for an ImageView or a compound drawable.
     */
    @JvmOverloads
    fun drawable(size: Float, color: Int, theme: Map<ThemeSlot, Int> = emptyMap()): Drawable =
        Picture(this, size, color, theme)

    private companion object {
        val EMPTY_INTS = IntArray(0)
        val EMPTY_FLOATS = FloatArray(0)
    }
}

private class Picture(
    val formula: Formula,
    val size: Float,
    val color: Int,
    val theme: Map<ThemeSlot, Int>,
) : Drawable() {
    private var alpha = 255

    override fun draw(canvas: Canvas) {
        val b = bounds
        // The alpha applies to every part, colored ones too.
        val layer = if (alpha < 255) canvas.saveLayerAlpha(null, alpha) else -1
        formula.draw(canvas, b.left.toFloat(), b.top + formula.ascent * size, size, color, theme)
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
