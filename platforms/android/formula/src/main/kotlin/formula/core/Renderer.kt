package formula.core

import formula.core.bindings.MathException as CoreException
import formula.core.bindings.Mode
import formula.core.bindings.Numbers as CoreNumbers
import formula.core.bindings.Options as CoreOptions
import formula.core.bindings.Outcome as CoreOutcome
import formula.core.bindings.Overflow as CoreOverflow
import formula.core.bindings.Renderer as CoreRenderer
import formula.core.bindings.Session as CoreSession
import formula.core.bindings.Side as CoreSide
import formula.core.bindings.Source as CoreSource

/** Why a formula could not be laid out. */
sealed class MathException(message: String) : Exception(message) {
    /** The LaTeX does not parse; [offset] is a byte offset into it. */
    class Parse(val reason: String, val offset: Long) : MathException("parse error at byte $offset: $reason")

    /** A `\label` defined twice in one document. */
    class Duplicate(val label: String) : MathException("label '$label' multiply defined")

    /** A package that does not exist, or an option it does not take. */
    class Options(val reason: String) : MathException("render options: $reason")

    /** A binary tape or outline buffer this version cannot read (a mismatched library). */
    class Tape : MathException("unsupported tape buffer")

    internal companion object {
        fun of(e: CoreException): MathException = when (e) {
            is CoreException.Parse -> Parse(e.reason, e.offset.toLong())
            is CoreException.Duplicate -> Duplicate(e.label)
            is CoreException.Options -> Options(e.reason)
        }
    }
}

/** Equation numbers: none, AMS (numbered environments), or every display. */
enum class Numbers { None, Ams, All }

/** Where equation numbers go. */
enum class Side { Right, Left }

/** What a display wider than its width does. */
enum class Overflow {
    /** Breaks into lines where TeX would (the default). */
    Linebreak,

    /** Shrinks to the width. */
    Scale,

    /** Stays as it is; the host may scroll it. */
    Overflow,
}

/** A renderer's options, as MathJax 4 names them. */
data class Options(
    val tags: Numbers = Numbers.None,
    val side: Side = Side.Right,
    /** Equations before the first formula: its first number is one more. */
    val counter: Int = 0,
    /** Labels defined elsewhere, and what `\ref` shows for them. */
    val labels: Map<String, String> = emptyMap(),
    /** Packages beyond the default ones, by MathJax's names (`"noerrors"`). */
    val packages: List<String> = emptyList(),
    /** Packages' options, by package and key, as MathJax's blocks. */
    val config: Map<String, Map<String, String>> = emptyMap(),
    val overflow: Overflow = Overflow.Linebreak,
) {
    internal fun core(width: Float?) = CoreOptions(
        width = width,
        overflow = when (overflow) {
            Overflow.Linebreak -> CoreOverflow.LINEBREAK
            Overflow.Scale -> CoreOverflow.SCALE
            Overflow.Overflow -> CoreOverflow.OVERFLOW
        },
        tags = when (tags) {
            Numbers.None -> CoreNumbers.NONE
            Numbers.Ams -> CoreNumbers.AMS
            Numbers.All -> CoreNumbers.ALL
        },
        side = if (side == Side.Right) CoreSide.RIGHT else CoreSide.LEFT,
        counter = counter.coerceAtLeast(0).toUInt(),
        labels = labels,
        packages = packages,
        config = config,
    )
}

/**
 * A piece of an in-line formula, cut where TeX allows a line break.
 */
class Piece(
    val formula: Formula,
    /** 10000: never break after it; -10000: always. */
    val penalty: Int,
    /** The space (em) before the next piece, dropped at a line break. */
    val glue: Float,
    /**
     * Drawn at the end of the line if it breaks after this piece: the
     * pre-break material of TeX's `\discretionary` (the `×` of `\*`).
     */
    val discretionary: Formula?,
)

/**
 * A formula of [Renderer.recover] or [Renderer.document]: laid out, or why
 * not. With the `noerrors` package a formula with an error shows its
 * source, red on yellow, and has both.
 */
class Outcome(val formula: Formula?, val error: String?)

/** A formula of a document, for [Renderer.document]. */
data class Source(val latex: String, val display: Boolean = false)

/**
 * Renders formulas with one set of options, which the host creates and
 * keeps. It holds the options and the math font, nothing else: the same
 * input gives the same output, whatever was rendered before.
 */
class Renderer private constructor(val options: Options, internal val math: Face) {
    constructor(options: Options = Options()) : this(options, Face())

    private val core = CoreRenderer(options.core(null))

    /** These options with more labels defined (e.g. from [labels]). */
    fun extend(labels: Map<String, String>): Renderer =
        Renderer(options.copy(labels = options.labels + labels), math)

    /**
     * The math font as a Typeface, e.g. to set text in the formulas' face
     * (Computer Modern), as LaTeX does.
     */
    val face: android.graphics.Typeface get() = math.typeface

    /** Creates an incremental [Session] sharing this renderer's loaded math font. */
    @JvmOverloads
    fun session(latex: String? = null, display: Boolean = false): Session {
        val m = mode(display)
        val s = if (latex != null) CoreSession.source(latex, m) else CoreSession(m)
        return Session(s, math)
    }

    /**
     * Lays [latex] out, in-line or displayed; a display wider than [width]
     * em is broken or scaled, per [Options.overflow].
     */
    fun formula(latex: String, display: Boolean = false, width: Float? = null): Formula = wrap {
        Formula(with(width).formula(latex, mode(display)), math)
    }

    /**
     * [formula], and with the `noerrors` package a formula with an error is
     * laid out as its source, red on yellow, with its error.
     */
    fun recover(latex: String, display: Boolean = false, width: Float? = null): Outcome = wrap {
        val r = with(width).recover(latex, mode(display))
        Outcome(Formula(r.formula, math), r.error?.let { MathException.of(it).message })
    }

    /** An in-line formula cut where TeX allows a line break, for the text engine to wrap. */
    fun pieces(latex: String): List<Piece> = wrap {
        core.pieces(latex).map {
            Piece(Formula(it.formula, math), it.penalty, it.glue, it.discretionary?.let { d -> Formula(d, math) })
        }
    }

    /**
     * A page's formulas in order, displays [width] em wide: numbers continue
     * from one to the next and `\ref` sees every `\label`, even a later one.
     */
    fun document(formulas: List<Source>, width: Float? = null): List<Outcome> =
        with(width).document(formulas.map { CoreSource(it.latex, mode(it.display)) }).map {
            when (it) {
                is CoreOutcome.Rendered -> Outcome(Formula(it.formula, math), null)
                is CoreOutcome.Recovered -> Outcome(Formula(it.formula, math), it.error)
                is CoreOutcome.Failed -> Outcome(null, it.error)
            }
        }

    private fun with(width: Float?) = if (width == null) core else CoreRenderer(options.core(width))

    private fun mode(display: Boolean) = if (display) Mode.DISPLAY else Mode.TEXT

    private inline fun <T> wrap(body: () -> T): T = try {
        body()
    } catch (e: CoreException) {
        throw MathException.of(e)
    }

    companion object {
        /**
         * The labels the formulas of a document define and what `\ref`
         * shows for each, for [extend].
         */
        fun labels(outcomes: List<Outcome>): Map<String, String> {
            val out = mutableMapOf<String, String>()
            for (o in outcomes) {
                for (t in o.formula?.tags.orEmpty()) {
                    t.label?.let { out[it] = t.reference }
                }
            }
            return out
        }
    }
}
