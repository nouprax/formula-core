package formula.host

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.os.Build
import android.text.TextPaint
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.Base64
import kotlin.math.abs
import kotlin.math.max

// Pixels, with a tolerance for anti-aliasing: what formula-core draws, and
// where StaticLayout put it, on Robolectric's native graphics (the same
// Skia and text layout as a device). The text itself is drawn clear. API
// 30 draws glyphs from their outlines and API 35 by id, and their Skia
// versions rasterize differently, so each API level has its own goldens. FORMULA_CORE_UPDATE_SNAPSHOTS=1 rewrites them, and a missing
// one is written and printed (base64) to the log, and fails.
@RunWith(RobolectricTestRunner::class)
class SnapshotTest {
    @Test
    fun light() = snapshot("light", Color.WHITE, Color.BLACK)

    @Test
    fun dark() = snapshot("dark", 0xFF1E1E1E.toInt(), Color.WHITE)

    private fun snapshot(scheme: String, background: Int, math: Int) {
        val width = 600
        val paint: TextPaint = paint(18f, Color.TRANSPARENT)
        val text = render(markdown, Style(18f, math), width.toFloat())
        val layout = layout(text, width, paint)
        val bitmap = Bitmap.createBitmap(width + 32, layout.height + 32, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(background)
        canvas.translate(16f, 16f)
        layout.draw(canvas)
        compare(bitmap, "document-android-$scheme-${Build.VERSION.SDK_INT}.png")
    }

    private fun compare(bitmap: Bitmap, name: String) {
        val file = File("src/test/golden/$name")
        val png = ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
        val update = !System.getenv("FORMULA_CORE_UPDATE_SNAPSHOTS").isNullOrEmpty()
        val golden = if (update || !file.exists()) null else BitmapFactory.decodeFile(file.path)
        if (golden == null) {
            file.parentFile?.mkdirs()
            file.writeBytes(png)
            dump(png, name)
            if (!update) fail("$name: no golden; wrote it (and printed it above)")
            return
        }
        if (golden.width != bitmap.width || golden.height != bitmap.height) {
            dump(png, "actual-$name")
            assertEquals("$name: width", golden.width, bitmap.width)
            assertEquals("$name: height", golden.height, bitmap.height)
        }
        var different = 0
        for (y in 0 until bitmap.height) {
            for (x in 0 until bitmap.width) {
                val a = bitmap.getPixel(x, y)
                val b = golden.getPixel(x, y)
                var d = 0
                for (shift in intArrayOf(0, 8, 16, 24)) d = max(d, abs((a ushr shift and 0xFF) - (b ushr shift and 0xFF)))
                if (d > 51) different++
            }
        }
        val ratio = different.toDouble() / (bitmap.width * bitmap.height)
        if (ratio > 0.002) dump(png, "actual-$name")
        assertTrue("$name: $different pixels differ", ratio <= 0.002)
    }

    /**
     * Prints a PNG to the log as base64 in numbered lines, so that a CI
     * run's output can be turned back into the file.
     */
    private fun dump(png: ByteArray, name: String) {
        val text = Base64.getEncoder().encodeToString(png)
        val lines = text.chunked(1000)
        for ((i, line) in lines.withIndex()) println("png $name $i $line")
        println("png $name done ${lines.size}")
    }
}
