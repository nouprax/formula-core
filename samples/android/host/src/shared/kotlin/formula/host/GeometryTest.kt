package formula.host

import android.text.Layout
import android.text.SpannableStringBuilder
import android.text.TextDirectionHeuristics
import android.text.StaticLayout
import android.view.View
import android.widget.TextView
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import formula.core.Renderer
import formula.core.inline
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

// Geometry, exact: every formula's box is the core's metrics times the
// text size, its line is tall enough for it, and lines wrap only between
// pieces. These run on the JVM (Robolectric, the SDKs in
// robolectric.properties) and on a device or emulator.
@RunWith(AndroidJUnit4::class)
class GeometryTest {
    private val size = 18f

    @Test
    fun boxesSitInTheirLines() {
        for (width in listOf(600, 430, 310)) {
            val text = render(markdown, Style(size), width.toFloat())
            val layout = layout(text, width, paint(size))
            val boxes = boxes(layout, paint(size))
            assertTrue("formulas at $width: ${boxes.size}", boxes.size > 40)
            var wrapped = false
            for ((i, b) in boxes.withIndex()) {
                val f = b.span.formula
                val what = "${f.alt} at $width"
                val em = b.size
                assertTrue(what, em > 0f)
                // The box is the advance, in whole pixels (the space after
                // it has the rest), from the ascent to the descent.
                assertEquals(what, (f.width * em).toInt().toFloat(), b.right - b.left, 1.01f)
                assertTrue("$what: line top", layout.getLineTop(b.line) <= b.baseline - f.ascent * em + 0.5f)
                assertTrue("$what: line bottom", layout.getLineBottom(b.line) >= b.baseline + f.descent * em - 0.5f)
                if (i > 0 && boxes[i - 1].span.formula.alt == f.alt && boxes[i - 1].line != b.line) wrapped = true
            }
            if (width < 400) assertTrue("a long formula wraps at $width", wrapped)
        }
    }

    // Pieces joined without a break (penalty 10000) stay on one line, and
    // on one line each piece starts where TeX puts it: the previous one's
    // advance and glue after it.
    @Test
    fun piecesWrapOnlyAtBreaks() {
        val math = Renderer()
        val latex = "f(x) = a_0 + a_1 x + a_2 x^2 + a_3 x^3 + a_4 x^4 + a_5 x^5"
        val pieces = math.pieces(latex)
        val text = SpannableStringBuilder("Text before ").append(math.inline(latex)).append(", and text after.")
        for (width in listOf(500, 300, 200, 120)) {
            val boxes = boxes(layout(text, width, paint(size)), paint(size))
            assertEquals(pieces.size, boxes.size)
            for (i in 1 until boxes.size) {
                if (boxes[i].line == boxes[i - 1].line) {
                    val advance = boxes[i].left - boxes[i - 1].left
                    val want = (pieces[i - 1].formula.width + pieces[i - 1].glue) * size
                    assertEquals("advance of piece ${i - 1} at $width", want, advance, 0.05f)
                }
                if (pieces[i - 1].penalty >= 10000) assertEquals("piece $i wrapped at $width", boxes[i - 1].line, boxes[i].line)
            }
        }
    }

    // A \* shows its × where the line breaks after it, and only there.
    @Test
    fun discretionaryShowsAtBreaks() {
        val math = Renderer()
        val latex = "(a + b)\\*(c + d)\\*(e + f)\\*(g + h)\\*(i + j)\\*(k + l)"
        val pieces = math.pieces(latex)
        val text = SpannableStringBuilder("A discretionary times shows at a break: ").append(math.inline(latex))
        var broke = 0
        for (width in 420 downTo 120 step 7) {
            val boxes = boxes(layout(text, width, paint(size)), paint(size))
            assertEquals(pieces.size, boxes.size)
            for (i in 0 until boxes.size - 1) {
                if (pieces[i].discretionary == null) continue
                val breaks = boxes[i + 1].line != boxes[i].line
                if (breaks) broke++
                assertEquals("× of piece $i at $width", breaks, boxes[i].span.marked)
            }
        }
        assertTrue(broke > 0)
    }

    // Negative glue between pieces (an explicit kern at a break) still
    // pulls the next piece back on one line.
    @Test
    fun negativeGlue() {
        val math = Renderer()
        val latex = "a\\allowbreak\\kern-0.2em b"
        val pieces = math.pieces(latex)
        val i = pieces.indexOfFirst { it.glue < 0 }
        assertTrue(i >= 0)
        val boxes = boxes(layout(math.inline(latex), 500, paint(size)), paint(size))
        assertEquals(pieces.size, boxes.size)
        val advance = boxes[i + 1].left - boxes[i].left
        assertEquals((pieces[i].formula.width + pieces[i].glue) * size, advance, 0.05f)
    }

    // In right-to-left text a formula still reads left to right.
    @Test
    fun rightToLeft() {
        val math = Renderer()
        val text = SpannableStringBuilder("הנוסחה ").append(math.inline("a + b = c")).append(" באמצע")
        val layout = StaticLayout.Builder.obtain(text, 0, text.length, paint(size), 500)
            .setTextDirection(TextDirectionHeuristics.FIRSTSTRONG_RTL).build()
        val xs = boxes(layout, paint(size)).map { it.left }
        assertEquals(3, xs.size)
        assertEquals(xs.sorted(), xs)
        assertEquals(Layout.DIR_RIGHT_TO_LEFT, layout.getParagraphDirection(0))
    }

    // The line may break at the host's space before a formula.
    @Test
    fun breakBefore() {
        val math = Renderer()
        val word = "Before "
        val formula = math.formula("x + y")
        val width = (paint(size).measureText(word) + formula.width * size / 2).toInt()
        val text = SpannableStringBuilder(word).append(math.inline("x + y"))
        val boxes = boxes(layout(text, width, paint(size)), paint(size))
        assertTrue(boxes.all { it.line == 1 })
    }

    // After a forced break in right-to-left text, the formula still reads
    // left to right.
    @Test
    fun rightToLeftAfterBreak() {
        val math = Renderer()
        val text = SpannableStringBuilder("הנוסחה ").append(math.inline("a = 1 \\\\ b + c = d")).append(" באמצע")
        val layout = StaticLayout.Builder.obtain(text, 0, text.length, paint(size), 500)
            .setTextDirection(TextDirectionHeuristics.FIRSTSTRONG_RTL).build()
        val boxes = boxes(layout, paint(size))
        for (line in boxes.map { it.line }.distinct()) {
            val xs = boxes.filter { it.line == line }.map { it.left }
            assertEquals("line $line", xs.sorted(), xs)
        }
        assertTrue(boxes.map { it.line }.distinct().size == 2)
    }

    // A final \\ breaks the text after the formula.
    @Test
    fun finalBreak() {
        val math = Renderer()
        val text = SpannableStringBuilder("one ").append(math.inline("z = 3 \\\\")).append("two")
        assertEquals(2, layout(text, 500, paint(size)).lineCount)
    }

    // Space after a final break stays when the text goes on on the line.
    @Test
    fun finalSpace() {
        val math = Renderer()
        val latex = "a\\allowbreak\\quad"
        val piece = math.pieces(latex).single()
        assertEquals(1f, piece.glue, 1e-4f)
        val text = SpannableStringBuilder(math.inline(latex)).append("x")
        val layout = layout(text, 500, paint(size))
        val box = boxes(layout, paint(size)).single()
        val x = layout.getPrimaryHorizontal(text.length - 1)
        assertEquals(box.left + (piece.formula.width + piece.glue) * size, x, 0.5f)
    }

    // In a TextView: the same boxes, where its own layout puts them.
    @Test
    fun textView() {
        val view = TextView(ApplicationProvider.getApplicationContext())
        view.typeface = Renderer().face
        view.textSize = size // sp; the test's density makes it some pixels
        val width = 500
        val px = view.textSize
        view.text = render(markdown, Style(px), width.toFloat())
        view.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED))
        view.layout(0, 0, width, view.measuredHeight)
        val layout = view.layout
        val boxes = boxes(layout, view.paint)
        assertTrue(boxes.size > 40)
        for (b in boxes) {
            val f = b.span.formula
            assertTrue(f.alt, layout.getLineTop(b.line) <= b.baseline - f.ascent * b.size + 0.5f)
            assertTrue(f.alt, layout.getLineBottom(b.line) >= b.baseline + f.descent * b.size - 0.5f)
            assertTrue(f.alt, abs(b.right - b.left - (f.width * b.size).toInt()) <= 1.01f)
        }
    }

    // Incremental Session caret and selection rects align with y-down Canvas coordinates.
    @Test
    fun sessionCaretAndSelectionGeometry() {
        val session = Renderer().session("\\frac{a+b}{c+d}", display = true)
        val caret = session.caret(6, upstream = false)
        val rect = caret.rect(20f, 60f, size)
        assertTrue(rect.height() > 0f)
        val hit = session.hit(rect.centerX(), rect.centerY(), 20f, 60f, size)
        assertEquals(6L, hit.offset)
        session.edit(6, 7, "x_1")
        assertTrue(session.selection(6, 9).isNotEmpty())
    }
}
