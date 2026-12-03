package formula.core

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.os.Build
import formula.core.bindings.Mode
import formula.core.bindings.Session as CoreSession
import kotlin.math.max
import kotlin.math.roundToInt

/** Semantic role of a Composition IR container frame. */
enum class FrameRole(val code: Int) {
    Row(0),
    GroupScope(1),
    Fraction(2),
    Radical(3),
    Scripts(4),
    Delimited(5),
    Accent(6),
    Table(7),
    TableCell(8),
    Boxed(9),
    TextRun(10),
    ErrorBox(11);

    companion object {
        private val byCode = entries.associateBy { it.code }
        fun fromCode(code: Int): FrameRole = byCode[code] ?: Row
    }
}

/** Caret attachment direction at a UTF-8 byte boundary. */
enum class CaretSide(val code: Int) {
    Upstream(0),
    Downstream(1);

    companion object {
        fun fromCode(code: Int): CaretSide = if (code == 0) Upstream else Downstream
    }
}

/** Intrinsic baseline-relative box metrics in 16.16 `EmUnit` ([ONE_EM] = `65_536`). */
data class Bounds(
    val width: Int,
    val ascent: Int,
    val descent: Int,
    val inkStart: Int = 0,
    val inkEnd: Int = 0,
) {
    val widthEm: Float get() = width * EM_SCALE
    val ascentEm: Float get() = ascent * EM_SCALE
    val descentEm: Float get() = descent * EM_SCALE
    val inkStartEm: Float get() = inkStart * EM_SCALE
    val inkEndEm: Float get() = inkEnd * EM_SCALE
}

/** Incremental subtree/cell reuse counters from the most recent [Session] step. */
data class Stats(
    val cstRebuilt: Int,
    val cstReused: Int,
    val irRebuilt: Int,
    val irReused: Int,
    val frameHits: Int,
    val frameMisses: Int,
    val cellsComputed: Int,
    val cellsReused: Int,
)

/** Spatial hit-test result for a point `(u, v)` (`u` right, `v` up in `EmUnit`). */
data class Hit(
    val offset: Long,
    val side: CaretSide,
    val role: FrameRole,
    val start: Int,
    val len: Int,
    val distance: Int,
)

/** Visual caret geometry (`u` right, `vBase` up from baseline in `EmUnit`). */
data class Caret(
    val u: Int,
    val vBase: Int,
    val ascent: Int,
    val descent: Int,
    val scale: Int,
    val role: FrameRole,
) {
    /** Converts this caret into a `y`-down screen [RectF] for `(originX, baselineY)` and [size] px/em. */
    @JvmOverloads
    fun rect(originX: Float, baselineY: Float, size: Float, thickness: Float = 2f): RectF {
        val unit = size * EM_SCALE
        val x = originX + u * unit
        val top = baselineY - (vBase.toLong() + ascent.toLong()) * unit
        val bottom = baselineY - (vBase.toLong() - descent.toLong()) * unit
        val half = thickness * 0.5f
        return RectF(x - half, top, x + half, max(top, bottom))
    }
}

/** Highlight rectangle `[u, u + width] × [v, v + extentV]` (`u` right, `v` up in `EmUnit`). */
data class Rect(
    val u: Int,
    val v: Int,
    val width: Int,
    val extentV: Int,
) {
    /** Converts this highlight rectangle into a `y`-down screen [RectF] for `(originX, baselineY)` and [size] px/em. */
    fun rect(originX: Float, baselineY: Float, size: Float): RectF {
        val unit = size * EM_SCALE
        val left = originX + u * unit
        val top = baselineY - (v.toLong() + extentV.toLong()) * unit
        val w = max(0f, width * unit)
        val h = max(0f, extentV * unit)
        return RectF(left, top, left + w, top + h)
    }
}

/**
 * Incremental Composition IR editing session with subtree reuse and spatial
 * hit/caret/selection queries.
 */
class Session internal constructor(private val core: CoreSession, private val face: Face) {
    constructor(display: Boolean = false) : this(
        CoreSession(if (display) Mode.DISPLAY else Mode.TEXT),
        Face(),
    )

    constructor(latex: String, display: Boolean = false) : this(
        CoreSession.source(latex, if (display) Mode.DISPLAY else Mode.TEXT),
        Face(),
    )

    internal var glyphs = face.glyphs
    private var cachedTape: Tape? = null
    private var cachedOutlines: Outlines? = null
    private var glyphIds = IntArray(0)
    private var glyphPos = FloatArray(0)

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
        hinting = Paint.HINTING_OFF
    }

    /** Replaces the entire LaTeX buffer. */
    fun reset(latex: String) {
        cachedTape = null
        cachedOutlines = null
        core.reset(latex)
    }

    /** Applies an incremental UTF-8 byte edit replacing `start until end` with [text]. */
    fun edit(start: Long, end: Long, text: String) {
        cachedTape = null
        cachedOutlines = null
        core.edit(max(0L, start).toULong(), max(0L, end).toULong(), text)
    }

    /** Convenience `Int` overload for [edit]. */
    fun edit(start: Int, end: Int, text: String) = edit(start.toLong(), end.toLong(), text)

    /** Current root frame bounds in `EmUnit`. */
    fun bounds(): Bounds {
        val b = core.bounds()
        return Bounds(b.width, b.ascent, b.descent, b.inkStart, b.inkEnd)
    }

    /** Reuse statistics from the latest layout step. */
    fun stats(): Stats {
        val s = core.stats()
        return Stats(
            cstRebuilt = s.cstRebuilt.toInt(),
            cstReused = s.cstReused.toInt(),
            irRebuilt = s.irRebuilt.toInt(),
            irReused = s.irReused.toInt(),
            frameHits = s.frameHits.toInt(),
            frameMisses = s.frameMisses.toInt(),
            cellsComputed = s.cellsComputed.toInt(),
            cellsReused = s.cellsReused.toInt(),
        )
    }

    /** Spatial hit-test at `(u, v)` (`u` right, `v` up in `EmUnit`). */
    fun hit(u: Int, v: Int): Hit {
        val h = core.hit(u, v)
        return Hit(
            offset = h.utf8Offset.toLong(),
            side = CaretSide.fromCode(h.side.toInt()),
            role = FrameRole.fromCode(h.role.toInt()),
            start = h.srcStart.toInt(),
            len = h.srcLen.toInt(),
            distance = h.distance,
        )
    }

    /** Spatial hit-test from a `y`-down screen point `(x, y)` relative to `(originX, baselineY)` at [size] px/em. */
    fun hit(x: Float, y: Float, originX: Float, baselineY: Float, size: Float): Hit {
        if (size <= 0f) return hit(0, 0)
        val scale = ONE_EM.toFloat() / size
        val u = ((x - originX) * scale).roundToInt()
        val v = ((baselineY - y) * scale).roundToInt()
        return hit(u, v)
    }

    /** Visual caret box at UTF-8 byte [offset]. */
    @JvmOverloads
    fun caret(offset: Long, upstream: Boolean = false): Caret {
        val c = core.caret(max(0L, offset).toULong(), upstream)
        return Caret(
            u = c.u,
            vBase = c.vBase,
            ascent = c.ascent,
            descent = c.descent,
            scale = c.scale,
            role = FrameRole.fromCode(c.role.toInt()),
        )
    }

    /** Convenience `Int` overload for [caret]. */
    @JvmOverloads
    fun caret(offset: Int, upstream: Boolean = false): Caret = caret(offset.toLong(), upstream)

    /** Visual highlight rectangles for UTF-8 byte span `start until end`. */
    fun selection(start: Long, end: Long): List<Rect> =
        core.selection(max(0L, start).toULong(), max(0L, end).toULong()).map {
            Rect(it.u, it.v, it.width, it.extentV)
        }

    /** Convenience `Int` overload for [selection]. */
    fun selection(start: Int, end: Int): List<Rect> = selection(start.toLong(), end.toLong())

    /**
     * Draws the current snapshot with its baseline origin at `([x], [y])`,
     * [size] pixels to the em.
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
        val t = tape()
        val useGlyphs = glyphs && Build.VERSION.SDK_INT >= 31
        if (useGlyphs && glyphIds.size < t.maxRunLen) {
            glyphIds = IntArray(t.maxRunLen)
            glyphPos = FloatArray(2 * t.maxRunLen)
        }
        t.draw(
            canvas = canvas,
            originX = x,
            baselineY = y,
            size = size,
            color = color,
            theme = theme,
            face = face,
            useGlyphs = useGlyphs,
            outlines = { outlines() },
            paint = paint,
            glyphIds = glyphIds,
            glyphPos = glyphPos,
        )
    }

    /** Returns the current snapshot's vector outline as a `y`-down [Path] ([size] pixels to the em). */
    fun path(size: Float): Path = tape().path(size, outlines())

    internal fun tape(): Tape = cachedTape ?: Tape(core.tape()).also { cachedTape = it }

    internal fun outlines(): Outlines = cachedOutlines ?: Outlines(core.outlines()).also { cachedOutlines = it }
}
