package formula.core

import android.graphics.Canvas
import android.graphics.Paint
import android.text.Layout
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextPaint
import android.text.style.AlignmentSpan
import android.text.style.LineHeightSpan
import android.text.style.MetricAffectingSpan
import android.text.style.ReplacementSpan
import android.text.style.TtsSpan
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

/** U+FFFC OBJECT REPLACEMENT CHARACTER: what a [FormulaSpan] replaces. */
private const val OBJECT = "\uFFFC"

/** U+2060 WORD JOINER: no line break on either side of it. */
private const val JOINER = "\u2060"

/** U+00A0 NO-BREAK SPACE. */
private const val NBSP = "\u00A0"

/** U+200E LEFT-TO-RIGHT MARK. */
private const val LRM = "\u200E"

/**
 * U+2066 LEFT-TO-RIGHT ISOLATE and U+2069 POP DIRECTIONAL ISOLATE: a formula
 * reads left to right, even in right-to-left text, and leaves the text
 * around it as it is.
 */
private const val LRI = "\u2066"
private const val PDI = "\u2069"

/**
 * One formula, or one piece of one, in text. The text engine sees a box
 * as wide as the formula's advance and from its ascent to its descent, so
 * it puts it on the baseline and makes the line tall enough for it; the
 * ink may overhang the box. Its size is the text's where it is laid out
 * (1 em of the formula is the paint's text size), so a formula follows
 * size spans such as a heading's. Parts without a color of their own take
 * [color], or, if null, the paint's (the TextView's text color).
 *
 * A host that draws text itself (its own [Layout]) finds the formula here.
 */
open class FormulaSpan internal constructor(
    val formula: Formula,
    val color: Int?,
    /** <= 0 em: negative glue after the piece narrows its box instead. */
    private val trim: Float,
) : ReplacementSpan() {
    /** Drawn after it where the line breaks after it (the `×` of `\*`). */
    open val mark: Formula? get() = null

    /** Whether the last layout broke the line right after it, showing [mark]. */
    open val marked: Boolean get() = false

    /**
     * The box's width at text size [size] pixels: whole pixels, since a
     * replacement's width is an integer; the space after it makes up the
     * rest ([rest]).
     */
    internal fun advance(size: Float) = floor(max(0f, (formula.width + trim) * size))

    internal fun rest(size: Float) = max(0f, (formula.width + trim) * size) - advance(size)

    override fun getSize(paint: Paint, text: CharSequence?, start: Int, end: Int, fm: Paint.FontMetricsInt?): Int {
        val size = paint.textSize
        if (fm != null) {
            paint.getFontMetricsInt(fm)
            fm.ascent = min(fm.ascent, -ceil(formula.ascent * size).toInt())
            fm.descent = max(fm.descent, ceil(formula.descent * size).toInt())
            fm.top = min(fm.top, fm.ascent)
            fm.bottom = max(fm.bottom, fm.descent)
        }
        return advance(size).toInt()
    }

    override fun draw(
        canvas: Canvas, text: CharSequence?, start: Int, end: Int, x: Float, top: Int, y: Int, bottom: Int, paint: Paint,
    ) {
        val size = paint.textSize
        val c = color ?: paint.color
        formula.draw(canvas, x, y.toFloat(), size, c)
        val m = mark
        if (m != null && marked) m.draw(canvas, x + formula.width * size, y.toFloat(), size, c)
    }
}

/**
 * A piece after which a `\*` may break the line. No text engine shows text
 * only where a line breaks, so it finds out from the layout: StaticLayout
 * calls a [LineHeightSpan] for each line of its paragraph with the line's
 * range, and it draws its `×` when its line ends right after it (and the
 * spaces that follow). The `×` is not reserved in the line: where the line
 * is full, it reaches into the end padding by its width (about 0.95 em).
 */
internal class Marked(formula: Formula, color: Int?, trim: Float, override val mark: Formula) :
    FormulaSpan(formula, color, trim), LineHeightSpan {
    override var marked = false
        private set

    override fun chooseHeight(text: CharSequence, start: Int, end: Int, spanstartv: Int, lineHeight: Int, fm: Paint.FontMetricsInt) {
        val s = text as? Spanned ?: return
        val at = s.getSpanStart(this)
        if (at < start || at >= end) return
        // Only what a line end drops or what draws nothing may follow it on
        // its line: spaces, a joiner, the end of an isolate. Not a
        // paragraph's end, where no line breaks.
        marked = end < text.length && (s.getSpanEnd(this) until end).all { text[it] in DROPPED }
    }

    private companion object {
        const val DROPPED = " \u00A0\u2060\u2069"
    }
}

/**
 * The space after a piece: [em] of glue plus what the piece's box left
 * out of its advance, so on one line each piece starts where TeX puts it.
 * It is a space (or a no-break space), so the line may break there and
 * drops it at a line end, as TeX discards glue at a break; its width is
 * set through the paint's horizontal scale.
 */
private class Glue(private val em: Float, private val after: FormulaSpan, private val text: String) :
    MetricAffectingSpan() {
    override fun updateMeasureState(paint: TextPaint) = fit(paint)

    override fun updateDrawState(paint: TextPaint) = fit(paint)

    private fun fit(paint: TextPaint) {
        // Unhinted, fractional advances: without these flags a space's
        // width is rounded to a whole pixel.
        paint.flags = paint.flags or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG
        val size = paint.textSize
        val want = em * size + after.rest(size)
        val w = paint.measureText(text)
        if (w > 0f) paint.textScaleX = paint.textScaleX * max(want, 0.001f) / w
    }
}

/**
 * An in-line formula as text for a TextView or StaticLayout: one
 * [FormulaSpan] per piece, joined by spaces the layout may break at and
 * drops at a line end, so a long formula wraps with the paragraph. Its
 * size is the text's where it is laid out. Parts without a color of their
 * own take [color], or the paint's if null. With [formula], a formula
 * already laid out (by [Renderer.document] or [Renderer.recover]), it is
 * one span.
 */
fun Renderer.inline(latex: String, color: Int? = null, formula: Formula? = null): Spanned {
    val pieces = formula?.let { listOf(Piece(it, 10000, 0f, null)) } ?: pieces(latex)
    // The isolate first: a joiner right after the host's space would take
    // away the break there (UAX #14 keeps word joiners before spaces' breaks).
    val out = SpannableStringBuilder(LRI + JOINER)
    for ((i, p) in pieces.withIndex()) {
        val last = i == pieces.size - 1
        val glue = if (p.penalty > -10000 && !last) p.glue else 0f
        val mark = p.discretionary
        val span = if (mark != null) Marked(p.formula, color, min(glue, 0f), mark) else FormulaSpan(p.formula, color, min(glue, 0f))
        append(out, OBJECT, span)
        when {
            // A forced break; in a Spanned, a new paragraph, which ends the
            // isolate: close it and open it again after.
            p.penalty <= -10000 -> out.append(PDI + "\n" + (if (last) "" else LRI))
            // A breakable space, `glue` em wide, which a line end drops.
            p.penalty < 10000 -> append(out, " ", Glue(max(glue, 0f), span, " "))
            // No break here.
            else -> append(out, NBSP, Glue(max(glue, 0f), span, NBSP))
        }
    }
    if (pieces.last().penalty > -10000) out.append(PDI)
    val alt = pieces.firstOrNull()?.formula?.alt ?: latex
    out.setSpan(TtsSpan.TextBuilder(alt).build(), 0, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    return out
}

/**
 * A displayed formula as a paragraph of its own, for text [size] pixels
 * to the em in a layout [width] pixels wide: centered, or, numbered, as
 * wide as [width] from the start of the line. It ends with a line break.
 */
fun Renderer.display(latex: String, size: Float, width: Float, color: Int? = null, formula: Formula? = null): Spanned {
    val f = formula ?: formula(latex, display = true, width = width / size)
    // The mark makes the paragraph left to right: a numbered display starts
    // at the left even in right-to-left text.
    val out = SpannableStringBuilder(LRM)
    append(out, OBJECT, FormulaSpan(f, color, 0f))
    out.append("\n")
    val alignment = if (f.tags.isEmpty()) Layout.Alignment.ALIGN_CENTER else Layout.Alignment.ALIGN_NORMAL
    out.setSpan(AlignmentSpan.Standard(alignment), 0, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    out.setSpan(TtsSpan.TextBuilder(f.alt).build(), 0, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    return out
}

private fun append(out: SpannableStringBuilder, text: String, span: Any) {
    val start = out.length
    out.append(text)
    out.setSpan(span, start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
}
