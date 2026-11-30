package formula.core

import android.graphics.Path
import java.nio.ByteBuffer
import java.nio.ByteOrder

// Reads the packed form of a display list and of its glyph outlines
// (docs/ir.md, "Packed form"): one little-endian buffer whose arrays are
// each a u32 count and its elements, zero-padded to 4 bytes.

internal object Op {
    const val RUN = 0
    const val RULE = 1
    const val PATH = 2
}

/**
 * Filled paths in em, y down: path i has verbs[verbStart[i] until
 * verbStart[i + 1]] and its points (x, y pairs) from coords[coordStart[i]].
 */
internal class Paths(
    val verbStart: IntArray,
    val coordStart: IntArray,
    val verbs: ByteArray,
    val coords: FloatArray,
) {
    val count get() = verbStart.size - 1

    /** Path [i] in em. */
    fun path(i: Int): Path {
        val out = Path()
        var c = coordStart[i]
        for (v in verbStart[i] until verbStart[i + 1]) {
            when (verbs[v].toInt()) {
                0 -> out.moveTo(coords[c], coords[c + 1]).also { c += 2 }
                1 -> out.lineTo(coords[c], coords[c + 1]).also { c += 2 }
                2 -> out.quadTo(coords[c], coords[c + 1], coords[c + 2], coords[c + 3]).also { c += 4 }
                3 -> out.cubicTo(
                    coords[c], coords[c + 1], coords[c + 2], coords[c + 3], coords[c + 4], coords[c + 5],
                ).also { c += 6 }
                else -> out.close()
            }
        }
        return out
    }
}

/**
 * A display list in em, y down from the baseline origin. Color indices: 0
 * is the text color, n is palette[n - 1] (0xRRGGBBAA).
 */
internal class Packed(bytes: ByteArray) {
    val width: Float
    val ascent: Float
    val descent: Float
    val start: Float
    val end: Float
    val ops: ByteArray
    val palette: IntArray

    /** Run i is glyphs runStart[i] until runStart[i + 1]. */
    val runStart: IntArray
    val runScale: FloatArray
    val runColor: IntArray
    val ids: IntArray

    /** Baseline origins, x, y per glyph. */
    val positions: FloatArray

    /** x, y (top left), width, height per rule. */
    val rules: FloatArray
    val ruleColor: IntArray
    val paths: Paths
    val pathColor: IntArray

    init {
        val r = Reader(bytes, MAGIC)
        width = r.f32()
        ascent = r.f32()
        descent = r.f32()
        start = r.f32()
        end = r.f32()
        ops = r.u8()
        palette = r.u32()
        runStart = r.u32()
        r.u16() // run fonts: the bundled font is the only one
        runScale = r.f32s()
        runColor = r.u32()
        ids = r.u16()
        r.u32() // code points
        positions = r.f32s()
        rules = r.f32s()
        ruleColor = r.u32()
        paths = r.paths()
        pathColor = r.u32()
    }

    companion object {
        const val MAGIC = 0x4C504346 // "FCPL"
        const val VERSION = 1
    }
}

/**
 * The outlines of a formula's distinct glyphs, sorted by id, in em, y down;
 * each made into a `Path` once, when first drawn.
 */
internal class Outlines(bytes: ByteArray) {
    private val ids: IntArray
    private val paths: Paths
    private val made: Array<Path?>

    init {
        val r = Reader(bytes, MAGIC)
        ids = r.u16()
        paths = r.paths()
        made = arrayOfNulls(ids.size)
    }

    /** The outline of glyph [id], or null if the formula has none. */
    fun path(id: Int): Path? {
        val i = ids.binarySearch(id)
        if (i < 0) return null
        return made[i] ?: paths.path(i).also { made[i] = it }
    }

    companion object {
        const val MAGIC = 0x4F474346 // "FCGO"
    }
}

internal class Reader(bytes: ByteArray, magic: Int) {
    private val b: ByteBuffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)

    init {
        if (b.remaining() < 8 || b.int != magic || b.int != Packed.VERSION) throw MathException.Packed()
    }

    fun f32(): Float = check(4).float

    private fun count(size: Int): Int {
        val n = check(4).int
        if (n < 0 || n.toLong() * size > b.remaining()) throw MathException.Packed()
        return n
    }

    private fun check(bytes: Int): ByteBuffer {
        if (b.remaining() < bytes) throw MathException.Packed()
        return b
    }

    private fun pad(bytes: Int) {
        val skip = (4 - bytes % 4) % 4
        b.position(minOf(b.limit(), b.position() + skip))
    }

    fun u8(): ByteArray {
        val n = count(1)
        val out = ByteArray(n)
        b.get(out)
        pad(n)
        return out
    }

    fun u16(): IntArray {
        val n = count(2)
        val out = IntArray(n) { b.short.toInt() and 0xFFFF }
        pad(2 * n)
        return out
    }

    fun u32(): IntArray {
        val n = count(4)
        return IntArray(n) { b.int }
    }

    fun f32s(): FloatArray {
        val n = count(4)
        return FloatArray(n) { b.float }
    }

    fun paths() = Paths(u32(), u32(), u8(), f32s())
}
