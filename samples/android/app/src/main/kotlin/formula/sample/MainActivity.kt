package formula.sample

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.os.Bundle
import android.util.TypedValue
import android.view.MotionEvent
import android.view.View
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.sp
import formula.compose.content
import formula.core.Renderer
import formula.host.Style
import formula.host.render

/**
 * samples/document.md in a TextView, as the host renders it; a Compose
 * Text with an in-line formula; a formula drawn on a Canvas; and an
 * interactive incremental Session preview.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        // tutorial:init
        val math = Renderer() // holds the options and the math font
        // end
        val markdown = assets.open("document.md").bufferedReader().use { it.readText() }
        val pad = px(16f)
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad.toInt(), pad.toInt(), pad.toInt(), pad.toInt())
        }

        // tutorial:face
        // Optional: set the text in the formulas' face (Computer Modern),
        // as LaTeX does. Formulas look the same in any text font.
        val text = TextView(this).apply {
            typeface = math.face
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 18f)
        }
        // end
        // Displays take the TextView's width: render once it is known.
        text.addOnLayoutChangeListener { v, left, _, right, _, oldLeft, _, oldRight, _ ->
            if (right - left != oldRight - oldLeft) {
                val width = (right - left - v.paddingLeft - v.paddingRight).toFloat()
                text.text = render(markdown, Style(text.textSize), width)
            }
        }
        column.addView(text)

        column.addView(
            ComposeView(this).apply {
                setContent {
                    // tutorial:compose
                    val formula = math.content("\\pi r^2", 18.sp, Color.Black, face = math.face)
                    BasicText(
                        buildAnnotatedString {
                            append("Compose: the area is ")
                            append(formula.text)
                            append(".")
                        },
                        style = TextStyle(fontSize = 18.sp, fontFamily = FontFamily(math.face)),
                        inlineContent = formula.inline,
                    )
                    // end
                }
            },
        )

        column.addView(Drawing(this, math), LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, px(96f).toInt()))
        column.addView(SessionView(this, math), LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, px(80f).toInt()))
        setContentView(ScrollView(this).apply { addView(column) })
    }

    private fun px(dp: Float) = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, dp, resources.displayMetrics)
}

/** A formula drawn on a Canvas, its baseline origin at a point. */
private class Drawing(context: Context, math: Renderer) : View(context) {
    private val formula = math.formula("\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", display = true)

    override fun onDraw(canvas: Canvas) {
        val size = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 24f, resources.displayMetrics)
        // tutorial:draw
        formula.draw(canvas, 0f, formula.ascent * size, size, 0xFF000000.toInt())
        // end
    }
}

/** Interactive incremental Session preview with tap-to-place caret. */
private class SessionView(context: Context, math: Renderer) : View(context) {
    private val session = math.session("\\frac{a + b}{c + d} = x_1", display = true)
    private var caretOffset = 6L
    private val caretPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF1976D2.toInt() }

    private fun sizePx() = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 22f, resources.displayMetrics)

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.action == MotionEvent.ACTION_DOWN) {
            val size = sizePx()
            val baselineY = session.bounds().ascentEm * size + size * 0.25f
            caretOffset = session.hit(event.x, event.y, 0f, baselineY, size).offset
            invalidate()
            return true
        }
        return super.onTouchEvent(event)
    }

    override fun onDraw(canvas: Canvas) {
        val size = sizePx()
        val baselineY = session.bounds().ascentEm * size + size * 0.25f
        session.draw(canvas, 0f, baselineY, size, 0xFF000000.toInt())
        canvas.drawRect(session.caret(caretOffset).rect(0f, baselineY, size), caretPaint)
    }
}
