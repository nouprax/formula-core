import Foundation

// Reads the packed form of a display list and of its glyph outlines
// (docs/ir.md, "Packed form"): one little-endian buffer whose arrays are
// each a u32 count and its elements, zero-padded to 4 bytes.

enum Op: UInt8 {
    case run = 0
    case rule = 1
    case path = 2
}

enum Verb: UInt8 {
    case move = 0
    case line = 1
    case quad = 2
    case cubic = 3
    case close = 4
}

/// Filled paths: path i has verbs[verbStart[i]..<verbStart[i + 1]] and its
/// points (x, y pairs) from coords[coordStart[i]].
struct Paths {
    var verbStart: [UInt32]
    var coordStart: [UInt32]
    var verbs: [UInt8]
    var coords: [Float]
}

/// A display list in em, y down from the baseline origin. Color indices:
/// 0 is the text color, n is palette[n - 1] (0xRRGGBBAA).
struct Packed {
    var width: Float
    var ascent: Float
    var descent: Float
    var start: Float
    var end: Float
    var ops: [UInt8]
    var palette: [UInt32]
    /// Run i is glyphs runStart[i]..<runStart[i + 1].
    var runStart: [UInt32]
    var runScale: [Float]
    var runColor: [UInt32]
    var ids: [UInt16]
    /// Baseline origins, x, y per glyph.
    var positions: [Float]
    /// x, y (top left), width, height per rule.
    var rules: [Float]
    var ruleColor: [UInt32]
    var paths: Paths
    var pathColor: [UInt32]

    static let magic: UInt32 = 0x4C50_4346 // "FCPL"
    static let version: UInt32 = 1

    init(_ data: Data) throws {
        var r = Reader(data)
        try r.header(Packed.magic)
        width = try r.f32()
        ascent = try r.f32()
        descent = try r.f32()
        start = try r.f32()
        end = try r.f32()
        ops = try r.array(UInt8.self)
        palette = try r.array(UInt32.self)
        runStart = try r.array(UInt32.self)
        _ = try r.array(UInt16.self) // run fonts: the bundled font is the only one
        runScale = try r.floats()
        runColor = try r.array(UInt32.self)
        ids = try r.array(UInt16.self)
        _ = try r.array(UInt32.self) // code points
        positions = try r.floats()
        rules = try r.floats()
        ruleColor = try r.array(UInt32.self)
        paths = try r.paths()
        pathColor = try r.array(UInt32.self)
    }
}

struct Reader {
    private let data: Data
    private var offset = 0

    init(_ data: Data) {
        self.data = data
    }

    mutating func u32() throws -> UInt32 {
        guard offset + 4 <= data.count else { throw MathError.packed }
        let v = data.withUnsafeBytes { $0.loadUnaligned(fromByteOffset: offset, as: UInt32.self) }
        offset += 4
        return UInt32(littleEndian: v)
    }

    mutating func f32() throws -> Float {
        Float(bitPattern: try u32())
    }

    mutating func array<T: FixedWidthInteger>(_: T.Type) throws -> [T] {
        let count = Int(try u32())
        let size = MemoryLayout<T>.size
        let bytes = count * size
        guard offset + bytes <= data.count else { throw MathError.packed }
        let base = offset
        let out = data.withUnsafeBytes { raw in
            (0..<count).map { T(littleEndian: raw.loadUnaligned(fromByteOffset: base + $0 * size, as: T.self)) }
        }
        offset += (bytes + 3) / 4 * 4
        return out
    }

    mutating func floats() throws -> [Float] {
        try array(UInt32.self).map(Float.init(bitPattern:))
    }

    mutating func paths() throws -> Paths {
        Paths(
            verbStart: try array(UInt32.self),
            coordStart: try array(UInt32.self),
            verbs: try array(UInt8.self),
            coords: try floats())
    }

    mutating func header(_ magic: UInt32) throws {
        guard try u32() == magic, try u32() == Packed.version else { throw MathError.packed }
    }
}
