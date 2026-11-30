// A tiny stand-in for "your Markdown renderer": it knows paragraphs,
// `# headings`, `*emphasis*`, `[links](url)`, `$…$` and `$$…$$`, and builds
// a Spanned with formula-core's spans, as a real host would at its math
// nodes. It is sample code, not part of the library.

package formula.host

import android.graphics.Color
import android.graphics.Typeface
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.AbsoluteSizeSpan
import android.text.style.BackgroundColorSpan
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.text.style.StyleSpan
import android.text.style.URLSpan
import formula.core.Options
import formula.core.Numbers
import formula.core.Outcome
import formula.core.Renderer
import formula.core.Source
import formula.core.display
import formula.core.inline

/** A block of the document. */
sealed class Block {
    data class Heading(val text: String) : Block()
    data class Paragraph(val text: String) : Block()
    data class Display(val latex: String) : Block()
}

/** A piece of a line of text. */
sealed class Inline {
    data class Text(val text: String) : Inline()
    data class Math(val latex: String) : Inline()
    data class Emphasis(val children: List<Inline>) : Inline()
    data class Link(val href: String, val children: List<Inline>) : Inline()
}

/** Splits a document into blocks: headings, paragraphs and displays. */
fun parse(markdown: String): List<Block> {
    val blocks = mutableListOf<Block>()
    val paragraph = mutableListOf<String>()
    fun flush() {
        if (paragraph.isNotEmpty()) blocks.add(Block.Paragraph(paragraph.joinToString(" ")))
        paragraph.clear()
    }
    val lines = markdown.split("\n")
    var i = 0
    while (i < lines.size) {
        val line = lines[i].trim()
        when {
            line == "$$" -> {
                flush()
                val body = mutableListOf<String>()
                i++
                while (i < lines.size && lines[i].trim() != "$$") body.add(lines[i++])
                blocks.add(Block.Display(body.joinToString("\n").trim()))
            }
            line.startsWith("# ") -> {
                flush()
                blocks.add(Block.Heading(line.substring(2)))
            }
            line.isEmpty() -> flush()
            else -> paragraph.add(line)
        }
        i++
    }
    flush()
    return blocks
}

private val pattern = Regex("""\$([^$]+)\$|\*([^*]+)\*|\[([^\]]+)\]\(([^)]+)\)""")

/** The pieces of a line of text: text, math, emphasis and links. */
fun inlines(text: String): List<Inline> {
    val out = mutableListOf<Inline>()
    var last = 0
    for (m in pattern.findAll(text)) {
        if (m.range.first > last) out.add(Inline.Text(text.substring(last, m.range.first)))
        val (math, emphasis, label, href) = m.destructured
        out.add(
            when {
                math.isNotEmpty() -> Inline.Math(math)
                emphasis.isNotEmpty() -> Inline.Emphasis(inlines(emphasis))
                else -> Inline.Link(href, inlines(label))
            },
        )
        last = m.range.last + 1
    }
    if (last < text.length) out.add(Inline.Text(text.substring(last)))
    return out
}

/** Every formula of the blocks, in order, as `Renderer.document` takes them. */
fun formulas(blocks: List<Block>): List<Source> {
    val out = mutableListOf<Source>()
    fun walk(pieces: List<Inline>) {
        for (p in pieces) {
            when (p) {
                is Inline.Math -> out.add(Source(p.latex))
                is Inline.Emphasis -> walk(p.children)
                is Inline.Link -> walk(p.children)
                is Inline.Text -> {}
            }
        }
    }
    for (b in blocks) {
        when (b) {
            is Block.Display -> out.add(Source(b.latex, display = true))
            is Block.Heading -> walk(inlines(b.text))
            is Block.Paragraph -> walk(inlines(b.text))
        }
    }
    return out
}

/**
 * How the host sets its text: [size] pixels to the em, and the formulas'
 * [math] color if not the text's (the snapshot tests hide the text and keep
 * the formulas).
 */
class Style(val size: Float, val math: Int? = null)

/** The document as a Spanned for a TextView, [width] pixels wide (its layout's width), for displays. */
fun render(markdown: String, style: Style, width: Float): Spanned {
    val size = style.size
    // tutorial:document
    val math = Renderer(Options(tags = Numbers.Ams, packages = listOf("noerrors")))
    val blocks = parse(markdown)
    // Lay the page's formulas out together, so that numbers continue and
    // \eqref finds every \label; in-line formulas then know those labels.
    val outcomes = math.document(formulas(blocks), width / size)
    val inline = math.extend(Renderer.labels(outcomes))
    // end
    var next = 0
    val out = SpannableStringBuilder()
    fun text(pieces: List<Inline>) {
        for (p in pieces) {
            val start = out.length
            when (p) {
                is Inline.Text -> out.append(p.text)
                is Inline.Emphasis -> {
                    text(p.children)
                    out.setSpan(StyleSpan(Typeface.ITALIC), start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                }
                is Inline.Link -> {
                    text(p.children)
                    out.setSpan(URLSpan(p.href), start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                }
                is Inline.Math -> out.append(formula(inline, p.latex, outcomes[next++], style.math))
            }
        }
    }
    for ((i, b) in blocks.withIndex()) {
        when (b) {
            is Block.Heading -> {
                val start = out.length
                text(inlines(b.text))
                // A formula in a heading takes the heading's size.
                out.setSpan(RelativeSizeSpan(1.6f), start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                out.append("\n")
            }
            is Block.Paragraph -> {
                text(inlines(b.text))
                out.append("\n")
            }
            is Block.Display -> {
                val outcome = outcomes[next++]
                // tutorial:display
                val f = outcome.formula
                if (f != null) {
                    out.append(math.display(b.latex, size, width, style.math, formula = f))
                } else {
                    val start = out.length
                    out.append(b.latex + "\n")
                    out.setSpan(ForegroundColorSpan(Color.RED), start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                }
                // end
            }
        }
        if (i < blocks.size - 1) {
            // Space between blocks: an empty line, three quarters of the text's size.
            val start = out.length
            out.append("\n")
            out.setSpan(AbsoluteSizeSpan((size * 0.75f).toInt()), start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
    }
    // No line break after the last block.
    if (out.endsWith("\n")) out.delete(out.length - 1, out.length)
    return out
}

/** An in-line formula: wrapped at TeX's break points, or the host's fallback. */
fun formula(math: Renderer, latex: String, outcome: Outcome, color: Int?): CharSequence {
    // tutorial:inline
    if (outcome.error == null) runCatching { return math.inline(latex, color) }
    // With noerrors the formula shows its source, red on yellow, as one span;
    // without a formula at all, the host shows the source as code.
    outcome.formula?.let { return math.inline(latex, color, formula = it) }
    val code = SpannableStringBuilder("$$latex$")
    code.setSpan(ForegroundColorSpan(Color.RED), 0, code.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    code.setSpan(BackgroundColorSpan(0x20000000), 0, code.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    return code
    // end
}
