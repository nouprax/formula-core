package formula.host

import android.graphics.Paint
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.sp
import androidx.test.ext.junit.runners.AndroidJUnit4
import formula.compose.content
import formula.core.Renderer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

// Compose places inline content by alignment, not at a baseline: each
// piece's placeholder is centered on the text and tall enough that the
// formula, drawn at its offset, has its baseline on the text's.
@RunWith(AndroidJUnit4::class)
class ComposeTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun placeholdersSitOnTheBaseline() {
        val math = Renderer()
        val latex = "\\left(\\frac{a}{b}\\right)^{\\frac{p}{q}} + x_1 + \\sum_{k=1}^{n} k"
        val pieces = math.pieces(latex)
        val formula = math.content(latex, 18.sp, Color.Black, face = math.face)
        var result: TextLayoutResult? = null
        rule.setContent {
            BasicText(
                buildAnnotatedString {
                    append("Text before ")
                    append(formula.text)
                    append(" and after.")
                },
                style = TextStyle(fontSize = 18.sp, fontFamily = FontFamily(math.face)),
                inlineContent = formula.inline,
                onTextLayout = { result = it },
            )
        }
        rule.waitForIdle()
        val r = result!!
        val size = with(r.layoutInput.density) { 18.sp.toPx() }
        val m = Paint().apply {
            typeface = math.face
            textSize = size
        }.fontMetricsInt
        val rects = r.placeholderRects.filterNotNull()
        assertEquals(pieces.size, rects.size)
        for ((i, rect) in rects.withIndex()) {
            val f = pieces[i].formula
            val line = r.getLineForVerticalPosition(rect.center.y)
            // Where the content draws the formula's baseline (Compose's
            // placement in whole pixels, as in formula.compose).
            val baseline = rect.top - ((m.ascent + m.descent - rect.height.toInt()) / 2)
            assertEquals("baseline of piece $i", r.getLineBaseline(line), baseline, 0.5f)
            assertTrue("line top of piece $i", r.getLineTop(line) <= baseline - f.ascent * size + 0.5f)
            assertTrue("line bottom of piece $i", r.getLineBottom(line) >= baseline + f.descent * size - 0.5f)
        }
    }

    // An empty formula has no alternate text; Compose needs some.
    @Test
    fun emptyFormula() {
        val math = Renderer()
        val formula = math.content(" ", 18.sp, Color.Black)
        rule.setContent { BasicText(formula.text, inlineContent = formula.inline) }
        rule.waitForIdle()
    }

    @Test
    fun sessionFormulaComposable() {
        val session = Renderer().session("\\frac{a}{b}", display = true)
        val revision = mutableIntStateOf(0)
        rule.setContent {
            formula.compose.SessionFormula(
                session = session,
                revision = revision.intValue,
                size = 18.sp,
                color = Color.Black,
            )
        }
        rule.waitForIdle()
        rule.runOnIdle {
            session.edit(6, 7, "x+y")
            revision.intValue = 1
        }
        rule.waitForIdle()
    }
}
