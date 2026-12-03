package formula.compose

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import formula.core.Piece
import formula.core.Renderer
import formula.core.Session
import formula.core.ThemeSlot
import kotlin.math.max

/**
 * An in-line formula for a Compose `Text`: append [text] to the host's
 * `AnnotatedString` and pass [inline] (with the host's own) as the `Text`'s
 * `inlineContent`.
 */
class Content(val text: AnnotatedString, val inline: Map<String, InlineTextContent>)

/**
 * An in-line formula as Compose inline content for text [size] to the em
 * (the `fontSize` of the text where it is placed, in sp): one placeholder
 * per piece, joined where the line may break.
 * [face] is the text's typeface there, which places the formula's
 * baseline on the text's; parts without a color of their own take
 * [color]. Placeholders are named [key] and the piece's index: use one key
 * per formula of a `Text`. A placeholder cannot be drawn only where its
 * line breaks, so the line does not break at a `\*`. With `formula`, a
 * formula already laid out, it is one placeholder.
 */
fun Renderer.content(
    latex: String,
    size: TextUnit,
    color: Color,
    face: Typeface = Typeface.DEFAULT,
    formula: formula.core.Formula? = null,
    key: String = "formula:$latex",
    theme: Map<ThemeSlot, Color> = emptyMap(),
): Content {
    val pieces = formula?.let { listOf(Piece(it, 10000, 0f, null)) } ?: pieces(latex)
    val center = center(face)
    val argbTheme = if (theme.isEmpty()) emptyMap() else theme.mapValues { it.value.toArgb() }
    val inline = mutableMapOf<String, InlineTextContent>()
    val text = buildAnnotatedString {
        append("\u2066\u2060")
        for ((i, p) in pieces.withIndex()) {
            val last = i == pieces.size - 1
            val glue = if (p.penalty > -10000) p.glue else 0f
            val id = "$key#$i"
            // The alternate text is what accessibility reads and what copying
            // gives; Compose takes none empty (an empty formula's is).
            appendInlineContent(id, if (i == 0) p.formula.alt.ifEmpty { "\uFFFC" } else "\uFFFC")
            inline[id] = piece(p.formula, glue, center, size, face, color, argbTheme)
            when {
                // A new paragraph ends the isolate: close it and open it again.
                p.penalty <= -10000 -> append(if (last) "\u2069\n" else "\u2069\n\u2066")
                // U+200B ZERO WIDTH SPACE: a break; the glue is in the placeholder.
                p.penalty < 10000 && p.discretionary == null -> append("\u200B")
                else -> append("\u2060")
            }
        }
        if (pieces.last().penalty > -10000) append("\u2069")
    }
    return Content(text, inline)
}

/**
 * The center of [face]'s text, in em below the baseline (negative: above),
 * as Compose's `PlaceholderVerticalAlign.TextCenter` takes it: halfway
 * between its ascent and descent.
 */
private fun center(face: Typeface): Float {
    val m = Paint().apply {
        typeface = face
        textSize = 1000f
    }.fontMetrics
    return (m.ascent + m.descent) / 2000f
}

/**
 * One piece as a placeholder centered on the text, tall enough to hold the
 * formula with its baseline on the text's: Compose has no "baseline at
 * this offset" alignment. Its width takes the glue after it.
 */
private fun piece(
    f: formula.core.Formula,
    glue: Float,
    center: Float,
    text: TextUnit,
    face: Typeface,
    color: Color,
    theme: Map<ThemeSlot, Int>,
): InlineTextContent {
    val half = max(f.ascent + center, f.descent - center)
    val height = 2 * half
    val width = max(0f, f.width + glue)
    return InlineTextContent(Placeholder(width.em, height.em, PlaceholderVerticalAlign.TextCenter)) {
        val paint = remember { Paint() }
        Canvas(Modifier.fillMaxSize()) {
            // Compose makes the placeholder ceil(height × text size) pixels
            // tall and puts its top at (ascent + descent - height) / 2 from
            // the baseline, in the text's whole-pixel metrics.
            val size = text.toPx()
            paint.typeface = face
            paint.textSize = size
            val m = paint.fontMetricsInt
            val px = this.size.height.toInt()
            val baseline = -((m.ascent + m.descent - px) / 2).toFloat()
            drawIntoCanvas { f.draw(it.nativeCanvas, 0f, baseline, size, color.toArgb(), theme) }
        }
    }
}

/**
 * A formula on its own, [size] to the em, as large as its box (the ink may
 * overhang it).
 */
@Composable
fun Formula(
    latex: String,
    renderer: Renderer,
    modifier: Modifier = Modifier,
    size: TextUnit = 16.sp,
    color: Color = Color.Black,
    display: Boolean = false,
    theme: Map<ThemeSlot, Color> = emptyMap(),
) {
    val f = remember(latex, renderer, display) { renderer.formula(latex, display) }
    val argbTheme = remember(theme) { if (theme.isEmpty()) emptyMap() else theme.mapValues { it.value.toArgb() } }
    val density = LocalDensity.current
    val px = with(density) { size.toPx() }
    val box = with(density) { DpSize((f.width * px).toDp(), ((f.ascent + f.descent) * px).toDp()) }
    Canvas(modifier.size(box).semantics { contentDescription = f.alt }) {
        drawIntoCanvas { f.draw(it.nativeCanvas, 0f, f.ascent * px, px, color.toArgb(), argbTheme) }
    }
}

/**
 * Renders the current snapshot of an incremental [Session] at [size] to the em.
 * Pass an incrementing [revision] whenever [Session.edit] or [Session.reset] is called
 * so Compose recomposes and redraws.
 */
@Composable
fun SessionFormula(
    session: Session,
    revision: Int = 0,
    modifier: Modifier = Modifier,
    size: TextUnit = 16.sp,
    color: Color = Color.Black,
    theme: Map<ThemeSlot, Color> = emptyMap(),
) {
    val bounds = remember(session, revision) { session.bounds() }
    val argbTheme = remember(theme) { if (theme.isEmpty()) emptyMap() else theme.mapValues { it.value.toArgb() } }
    val density = LocalDensity.current
    val px = with(density) { size.toPx() }
    val box = with(density) {
        DpSize(
            (max(0f, bounds.widthEm) * px).toDp(),
            (max(0f, bounds.ascentEm + bounds.descentEm) * px).toDp(),
        )
    }
    Canvas(modifier.size(box)) {
        // Reference revision inside draw scope so edits trigger canvas invalidation too.
        if (revision >= 0) {
            drawIntoCanvas {
                session.draw(it.nativeCanvas, 0f, bounds.ascentEm * px, px, color.toArgb(), argbTheme)
            }
        }
    }
}
