package formula.core

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.RectF
import android.os.Build
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min

// The library on its own, on Robolectric's native graphics at the SDKs of
// robolectric.properties (API 30 draws outlines, 35 glyphs by id).
@RunWith(RobolectricTestRunner::class)
class FormulaTest {
    private val math = Renderer()

    @Test
    fun metrics() {
        val f = math.formula("x^2")
        assertTrue(f.width > 0f && f.ascent > 0f && f.descent >= 0f)
        assertTrue(f.start <= f.end)
        assertEquals("x^2", f.alt)
        assertFalse(f.colored)
        assertTrue(math.formula("{\\color{red} y}").colored)
    }

    @Test
    fun errors() {
        val e = assertThrows(MathException.Parse::class.java) { math.formula("\\frac{a}") }
        assertTrue(e.message!!.startsWith("parse error"))
        val recovered = Renderer(Options(packages = listOf("noerrors"))).recover("\\frac{a}")
        assertNotNull(recovered.formula)
        assertNotNull(recovered.error)
        assertTrue(recovered.formula!!.colored)
        assertThrows(MathException.Options::class.java) { Renderer(Options(packages = listOf("nope"))).formula("x") }
        assertThrows(MathException.Tape::class.java) { Tape(byteArrayOf(0, 1, 2, 3)) }
    }

    @Test
    fun document() {
        val r = Renderer(Options(tags = Numbers.Ams))
        val out = r.document(
            listOf(
                Source("\\eqref{b}"),
                Source("\\begin{equation} a \\label{a} \\end{equation}", display = true),
                Source("\\begin{equation} b \\label{b} \\end{equation}", display = true),
            ),
            width = 30f,
        )
        assertEquals(3, out.size)
        assertEquals(listOf("1"), out[1].formula!!.tags.map { it.reference })
        assertEquals(mapOf("a" to "1", "b" to "2"), Renderer.labels(out))
        assertEquals("b", out[0].formula!!.links.single().label)
        assertNull(out[0].error)
    }

    @Test
    fun pieces() {
        val pieces = math.pieces("(a + b)\\*(c + d)")
        assertTrue(pieces.size > 1)
        assertNotNull(pieces.first { it.penalty == 50 }.discretionary)
    }

    // Glyphs drawn by id and from their outlines cover the same pixels.
    @Test
    fun glyphsMatchOutlines() {
        val f = math.formula("\\int_0^1 \\frac{x^2}{\\sqrt{1 + x}}\\,dx", display = true)
        val size = 40f
        fun picture(glyphs: Boolean): Bitmap {
            f.glyphs = glyphs
            val b = Bitmap.createBitmap(400, 160, Bitmap.Config.ARGB_8888)
            val c = Canvas(b)
            c.drawColor(Color.WHITE)
            f.draw(c, 10f, 10f + f.ascent * size, size, Color.BLACK)
            return b
        }
        val outlines = picture(false)
        var ink = 0
        for (y in 0 until outlines.height) for (x in 0 until outlines.width) if (outlines.getPixel(x, y) != Color.WHITE) ink++
        assertTrue("outlines draw", ink > 500)
        if (Build.VERSION.SDK_INT < 31) return
        val glyphs = picture(true)
        var drawn = 0
        for (y in 0 until glyphs.height) for (x in 0 until glyphs.width) if (glyphs.getPixel(x, y) != Color.WHITE) drawn++
        assertTrue("glyphs draw: $drawn of $ink", drawn > ink / 2)
        // The font rasterizer and the path filler anti-alias edges
        // differently: a pixel differs when it is dark in one picture and
        // the other has no ink within a pixel of it.
        fun dark(b: Bitmap, x: Int, y: Int) = (b.getPixel(x, y) and 0xFF) < 128
        fun near(b: Bitmap, x: Int, y: Int): Boolean {
            for (v in max(0, y - 1)..min(b.height - 1, y + 1)) {
                for (u in max(0, x - 1)..min(b.width - 1, x + 1)) if ((b.getPixel(u, v) and 0xFF) < 224) return true
            }
            return false
        }
        var different = 0
        for (y in 0 until glyphs.height) {
            for (x in 0 until glyphs.width) {
                if (dark(glyphs, x, y) && !near(outlines, x, y) || dark(outlines, x, y) && !near(glyphs, x, y)) different++
            }
        }
        assertTrue("$different of $ink pixels differ", different <= 10)
    }

    // path() is the outline of everything draw() fills.
    @Test
    fun path() {
        val f = math.formula("\\sqrt{x} + \\overline{y}")
        val bounds = RectF()
        @Suppress("DEPRECATION")
        f.path(10f).computeBounds(bounds, true)
        assertTrue(bounds.width() > 0f)
        assertTrue(bounds.top >= -f.ascent * 10f - 0.5f)
        assertTrue(bounds.bottom <= f.descent * 10f + 0.5f)
    }

    @Test
    fun colorsAndThemeOverrides() {
        val f = math.formula("{\\color{red} x}")
        val b = Bitmap.createBitmap(60, 60, Bitmap.Config.ARGB_8888)
        f.draw(Canvas(b), 10f, 40f, 40f, Color.BLUE)
        var red = 0
        for (y in 0 until b.height) for (x in 0 until b.width) if (b.getPixel(x, y) == Color.RED) red++
        assertTrue("red pixels: $red", red > 20)

        val themed = Bitmap.createBitmap(60, 60, Bitmap.Config.ARGB_8888)
        f.draw(Canvas(themed), 10f, 40f, 40f, Color.BLUE, mapOf(ThemeSlot.TokenRed to Color.GREEN))
        var green = 0
        for (y in 0 until themed.height) for (x in 0 until themed.width) if (themed.getPixel(x, y) == Color.GREEN) green++
        assertTrue("green pixels: $green", green > 20)
    }

    @Test
    fun tapePrimitives() {
        val r = Renderer(Options(packages = listOf("cancel", "enclose")))
        val f = r.formula("\\boxed{\\xcancel{x}} + \\enclose{circle}{y}", display = true)
        val b = Bitmap.createBitmap(240, 120, Bitmap.Config.ARGB_8888)
        val c = Canvas(b)
        c.drawColor(Color.WHITE)
        f.draw(c, 12f, 12f + f.ascent * 32f, 32f, Color.BLACK)
        var ink = 0
        for (y in 0 until b.height) for (x in 0 until b.width) if (b.getPixel(x, y) != Color.WHITE) ink++
        assertTrue("tape primitives draw: $ink", ink > 100)
        val bounds = RectF()
        @Suppress("DEPRECATION")
        f.path(20f).computeBounds(bounds, true)
        assertTrue(bounds.width() > 0f)
    }

    @Test
    fun session() {
        val session = math.session("\\frac{a+b}{c+d}", display = true)
        assertTrue(session.bounds().width > 0)
        assertTrue(session.bounds().ascent > 0)

        session.edit(6, 7, "x_1")
        assertTrue(session.stats().frameHits >= 2)

        val caret = session.caret(6, upstream = false)
        assertTrue(caret.scale > 0)
        val caretRect = caret.rect(10f, 50f, 24f)
        assertTrue(caretRect.height() > 0f)

        val hit = session.hit(caret.u + 1000, caret.vBase + 4000)
        assertTrue(hit.offset <= 20L)

        val sel = session.selection(6, 9)
        assertTrue(sel.isNotEmpty())
        assertTrue(sel[0].rect(10f, 50f, 24f).width() > 0f)

        val bmp = Bitmap.createBitmap(200, 120, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        canvas.drawColor(Color.WHITE)
        session.draw(canvas, 10f, 60f, 28f, Color.BLACK)
        var ink = 0
        for (y in 0 until bmp.height) for (x in 0 until bmp.width) if (bmp.getPixel(x, y) != Color.WHITE) ink++
        assertTrue("session draws ink: $ink", ink > 50)

        val pathBounds = RectF()
        @Suppress("DEPRECATION")
        session.path(24f).computeBounds(pathBounds, true)
        assertTrue(pathBounds.width() > 0f)

        session.reset("x + y")
        assertTrue(session.bounds().widthEm > 0f)
    }

    @Test
    fun drawable() {
        val f = math.formula("x")
        val d = f.drawable(20f, Color.BLACK)
        assertEquals(ceil(f.width * 20f).toInt(), d.intrinsicWidth)
    }
}
