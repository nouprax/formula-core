package formula.host

import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.text.Layout
import android.text.Spanned
import android.text.StaticLayout
import android.text.TextPaint
import android.text.style.MetricAffectingSpan
import androidx.test.platform.app.InstrumentationRegistry
import formula.core.FormulaSpan
import formula.core.Renderer
import java.io.File

/** samples/document.md, shared by every platform's sample: the file on the JVM, an asset on a device. */
val markdown: String by lazy {
    val file = File("../../document.md")
    if (file.exists()) {
        file.readText()
    } else {
        InstrumentationRegistry.getInstrumentation().context.assets.open("document.md").bufferedReader().use { it.readText() }
    }
}

/** The text's paint: [size] pixels to the em, in the formulas' face, as the sample app sets it. */
fun paint(size: Float, color: Int = 0xFF000000.toInt()) = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
    typeface = Renderer().face
    textSize = size
    this.color = color
}

/** [text] laid out [width] pixels wide, as a TextView does (font padding included). */
fun layout(text: CharSequence, width: Int, paint: TextPaint): StaticLayout =
    StaticLayout.Builder.obtain(text, 0, text.length, paint, width).setIncludePad(true).build()

/**
 * A laid-out span: its formula's em (the text size where it is), its
 * box's left and right edges, the baseline of its line, and its line.
 */
class Placed(val span: FormulaSpan, val size: Float, val left: Float, val right: Float, val baseline: Int, val line: Int)

/** Each formula span of [layout], in text order. */
fun boxes(layout: Layout, paint: TextPaint): List<Placed> {
    val text = layout.text as Spanned
    val spans = text.getSpans(0, text.length, FormulaSpan::class.java).sortedBy { text.getSpanStart(it) }
    val path = Path()
    val bounds = RectF()
    return spans.map { span ->
        val at = text.getSpanStart(span)
        val line = layout.getLineForOffset(at)
        // The size spans where it is (a heading's), as the layout applies them.
        val p = TextPaint(paint)
        for (s in text.getSpans(at, at + 1, MetricAffectingSpan::class.java)) {
            if (s !is FormulaSpan) s.updateMeasureState(p)
        }
        layout.getSelectionPath(at, at + 1, path)
        @Suppress("DEPRECATION")
        path.computeBounds(bounds, true)
        Placed(span, p.textSize, bounds.left, bounds.right, layout.getLineBaseline(line), line)
    }
}
