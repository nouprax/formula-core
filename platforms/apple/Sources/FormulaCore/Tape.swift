import CoreGraphics
import CoreText
import Foundation

/// One em in 16.16 fixed-point `EmUnit`s (`2^16`).
public let oneEm: Int32 = 65_536

let emUnit: CGFloat = 1.0 / 65_536.0

/// Host-themeable semantic color design-token slot (`IR_VERSION = 1`).
public enum ThemeSlot: UInt8, Hashable, Sendable, CaseIterable {
    case inkPrimary = 0
    case inkMuted = 1
    case errorStroke = 2
    case errorSurface = 3
    case tokenRed = 4
    case tokenBlue = 5
    case tokenGreen = 6
    case tokenOrange = 7
    case tokenPurple = 8
    case tokenCyan = 9
    case tokenYellow = 10
    case tokenNeutral = 11
}

enum FlatOp: UInt8 {
    case fillRect = 0
    case strokeRect = 1
    case drawChar = 2
    case drawLine = 3
    case fillContour = 4
}

enum PathVerb: UInt8 {
    case moveTo = 0
    case lineTo = 1
    case quadTo = 2
    case cubicTo = 3
    case close = 4
}

struct PaintKey: Equatable {
    var kind: UInt8
    var slot: UInt8
    var fixed: UInt32

    var isColored: Bool {
        kind == 2 || (kind == 1 && slot != 0)
    }

    func explicit(_ theme: [ThemeSlot: CGColor]) -> CGColor? {
        switch kind {
        case 0:
            return nil
        case 1:
            if let s = ThemeSlot(rawValue: slot), let override = theme[s] {
                return override
            }
            if slot == 0 {
                return nil
            }
            return srgb(fixed)
        case 2:
            return srgb(fixed)
        default:
            return nil
        }
    }

    func resolve(_ foreground: CGColor, _ theme: [ThemeSlot: CGColor]) -> CGColor {
        explicit(theme) ?? foreground
    }

    private func srgb(_ c: UInt32) -> CGColor {
        let r = CGFloat((c >> 24) & 0xFF) / 255.0
        let g = CGFloat((c >> 16) & 0xFF) / 255.0
        let b = CGFloat((c >> 8) & 0xFF) / 255.0
        let a = CGFloat(c & 0xFF) / 255.0
        return CGColor(srgbRed: r, green: g, blue: b, alpha: a)
    }
}

struct TapeCmd {
    var op: UInt8
    var slot: UInt8
    var dirMask: UInt8
    var dashed: UInt8
    var paint: PaintKey
    var shapeId: UInt16
    var u: Int32
    var v: Int32
    var width: Int32
    var ascent: Int32
    var descent: Int32
    var thickness: Int32
    var scale: Int32
    var codepoint: UInt32
    var stepStart: UInt32
    var stepCount: UInt32
    var srcStart: UInt32
    var srcEnd: UInt32
}

struct TapeStep {
    var verb: UInt8
    var u1: Int32
    var v1: Int32
    var u2: Int32
    var v2: Int32
    var u: Int32
    var v: Int32
}

/// Decodes a 4-byte-aligned little-endian `FCTP` (`IR_VERSION = 1`) command tape.
struct Tape {
    static let magic: UInt32 = 0x5054_4346 // "FCTP"
    static let version: UInt32 = 1

    var width: Int32
    var ascent: Int32
    var descent: Int32
    var inkStart: Int32
    var inkEnd: Int32
    var cmds: [TapeCmd]
    var steps: [TapeStep]
    var tags: [Tag]
    var links: [Link]
    var colored: Bool

    init(_ data: Data) throws {
        var r = TapeReader(data)
        try r.header(Tape.magic)
        width = try r.i32()
        ascent = try r.i32()
        descent = try r.i32()
        inkStart = try r.i32()
        inkEnd = try r.i32()

        let cmdCount = Int(try r.u32())
        guard cmdCount >= 0 else { throw MathError.tape }
        let cmdBytes = cmdCount.multipliedReportingOverflow(by: 60)
        guard !cmdBytes.overflow, r.remaining >= cmdBytes.partialValue else { throw MathError.tape }

        var decodedCmds: [TapeCmd] = []
        decodedCmds.reserveCapacity(cmdCount)
        var hasColor = false
        data.withUnsafeBytes { raw in
            var base = r.offset
            for _ in 0..<cmdCount {
                let op = raw.load(fromByteOffset: base, as: UInt8.self)
                let slot = raw.load(fromByteOffset: base + 1, as: UInt8.self)
                let dirMask = raw.load(fromByteOffset: base + 2, as: UInt8.self)
                let dashed = raw.load(fromByteOffset: base + 3, as: UInt8.self)
                let paintKind = raw.load(fromByteOffset: base + 4, as: UInt8.self)
                let themeSlot = raw.load(fromByteOffset: base + 5, as: UInt8.self)
                let shapeId = UInt16(littleEndian: raw.loadUnaligned(fromByteOffset: base + 6, as: UInt16.self))
                let fixed = UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 8, as: UInt32.self))
                let u = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 12, as: Int32.self))
                let v = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 16, as: Int32.self))
                let w = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 20, as: Int32.self))
                let asc = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 24, as: Int32.self))
                let desc = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 28, as: Int32.self))
                let th = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 32, as: Int32.self))
                let sc = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 36, as: Int32.self))
                let cp = UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 40, as: UInt32.self))
                let stepStart = UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 44, as: UInt32.self))
                let stepCount = UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 48, as: UInt32.self))
                let srcStart = UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 52, as: UInt32.self))
                let srcEnd = UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 56, as: UInt32.self))
                let paint = PaintKey(kind: paintKind, slot: themeSlot, fixed: fixed)
                if paint.isColored { hasColor = true }
                decodedCmds.append(
                    TapeCmd(
                        op: op, slot: slot, dirMask: dirMask, dashed: dashed, paint: paint, shapeId: shapeId,
                        u: u, v: v, width: w, ascent: asc, descent: desc, thickness: th, scale: sc,
                        codepoint: cp, stepStart: stepStart, stepCount: stepCount, srcStart: srcStart, srcEnd: srcEnd))
                base += 60
            }
        }
        r.advance(cmdBytes.partialValue)

        let stepCount = Int(try r.u32())
        guard stepCount >= 0 else { throw MathError.tape }
        let stepBytes = stepCount.multipliedReportingOverflow(by: 28)
        guard !stepBytes.overflow, r.remaining >= stepBytes.partialValue else { throw MathError.tape }

        var decodedSteps: [TapeStep] = []
        decodedSteps.reserveCapacity(stepCount)
        data.withUnsafeBytes { raw in
            var base = r.offset
            for _ in 0..<stepCount {
                let verb = raw.load(fromByteOffset: base, as: UInt8.self)
                let u1 = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 4, as: Int32.self))
                let v1 = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 8, as: Int32.self))
                let u2 = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 12, as: Int32.self))
                let v2 = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 16, as: Int32.self))
                let u = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 20, as: Int32.self))
                let v = Int32(littleEndian: raw.loadUnaligned(fromByteOffset: base + 24, as: Int32.self))
                decodedSteps.append(TapeStep(verb: verb, u1: u1, v1: v1, u2: u2, v2: v2, u: u, v: v))
                base += 28
            }
        }
        r.advance(stepBytes.partialValue)

        for cmd in decodedCmds where cmd.op == FlatOp.fillContour.rawValue {
            guard UInt64(cmd.stepStart) + UInt64(cmd.stepCount) <= UInt64(decodedSteps.count) else {
                throw MathError.tape
            }
        }

        var decodedTags: [Tag] = []
        if r.remaining >= 4 {
            let markCount = Int(try r.u32())
            guard markCount >= 0, markCount <= r.remaining / 24 else { throw MathError.tape }
            decodedTags.reserveCapacity(markCount)
            for _ in 0..<markCount {
                let text = try r.utf8()
                let reference = try r.utf8()
                let rawLabel = try r.utf8()
                let hasLabel = try r.u32() != 0
                let hasNumber = try r.u32() != 0
                let numberVal = try r.u32()
                let mu = try r.i32()
                let mv = try r.i32()
                let mw = try r.i32()
                decodedTags.append(
                    Tag(
                        text: text,
                        number: hasNumber ? Int(numberVal) : nil,
                        reference: reference,
                        label: hasLabel ? rawLabel : nil,
                        x: CGFloat(mu) * emUnit,
                        y: -CGFloat(mv) * emUnit,
                        width: CGFloat(mw) * emUnit))
            }
        }

        var decodedLinks: [Link] = []
        if r.remaining >= 4 {
            let linkCount = Int(try r.u32())
            guard linkCount >= 0, linkCount <= r.remaining / 28 else { throw MathError.tape }
            decodedLinks.reserveCapacity(linkCount)
            for _ in 0..<linkCount {
                let label = try r.utf8()
                let defined = try r.u32() != 0
                let lu = try r.i32()
                let lv = try r.i32()
                let lw = try r.i32()
                let lasc = try r.i32()
                let ldesc = try r.i32()
                decodedLinks.append(
                    Link(
                        label: label,
                        defined: defined,
                        x: CGFloat(lu) * emUnit,
                        y: -CGFloat(Int64(lv) + Int64(lasc)) * emUnit,
                        width: CGFloat(lw) * emUnit,
                        height: CGFloat(Int64(lasc) + Int64(ldesc)) * emUnit))
            }
        }

        cmds = decodedCmds
        steps = decodedSteps
        tags = decodedTags
        links = decodedLinks
        colored = hasColor
    }

    func draw(
        in ctx: CGContext, at origin: CGPoint, size: CGFloat, color: CGColor, theme: [ThemeSlot: CGColor], face: Face
    ) {
        guard size > 0, !cmds.isEmpty else { return }
        let unit = size * emUnit
        ctx.saveGState()
        defer { ctx.restoreGState() }
        // Flip around the baseline origin so `(0, 0)` is the baseline origin and `+y` points UP,
        // matching both `FCTP`'s `(u, v)` coordinates and Core Text's `CTFontDrawGlyphs` expectation.
        ctx.translateBy(x: origin.x, y: origin.y)
        ctx.scaleBy(x: 1, y: -1)
        ctx.textMatrix = .identity

        var fonts: [Int32: CTFont] = [:]
        func font(for scale: Int32) -> CTFont {
            if let cached = fonts[scale] { return cached }
            let created = face.font(CGFloat(scale) * unit)
            fonts[scale] = created
            return created
        }

        var i = 0
        while i < cmds.count {
            let cmd = cmds[i]
            switch FlatOp(rawValue: cmd.op) {
            case .drawChar:
                if cmd.shapeId != 0 {
                    var j = i + 1
                    while j < cmds.count,
                        cmds[j].op == FlatOp.drawChar.rawValue,
                        cmds[j].shapeId != 0,
                        cmds[j].scale == cmd.scale,
                        cmds[j].paint == cmd.paint
                    {
                        j += 1
                    }
                    if cmd.scale > 0 {
                        let count = j - i
                        var glyphs = [CGGlyph](repeating: 0, count: count)
                        var points = [CGPoint](repeating: .zero, count: count)
                        for k in 0..<count {
                            let c = cmds[i + k]
                            glyphs[k] = CGGlyph(c.shapeId)
                            points[k] = CGPoint(x: CGFloat(c.u) * unit, y: CGFloat(c.v) * unit)
                        }
                        ctx.setFillColor(cmd.paint.resolve(color, theme))
                        CTFontDrawGlyphs(font(for: cmd.scale), glyphs, points, count, ctx)
                    }
                    i = j
                    continue
                } else if cmd.codepoint != 0, cmd.scale > 0, let scalar = UnicodeScalar(cmd.codepoint) {
                    let str = String(scalar)
                    let base = font(for: cmd.scale)
                    let fallback = CTFontCreateForString(
                        base, str as CFString, CFRange(location: 0, length: str.utf16.count))
                    let attrs: [CFString: Any] = [
                        kCTFontAttributeName: fallback,
                        kCTForegroundColorAttributeName: cmd.paint.resolve(color, theme),
                    ]
                    if let attrStr = CFAttributedStringCreate(nil, str as CFString, attrs as CFDictionary) {
                        let line = CTLineCreateWithAttributedString(attrStr)
                        ctx.textPosition = CGPoint(x: CGFloat(cmd.u) * unit, y: CGFloat(cmd.v) * unit)
                        CTLineDraw(line, ctx)
                    }
                }

            case .fillRect:
                let w = CGFloat(Int64(cmd.width)) * unit
                let h = CGFloat(Int64(cmd.ascent) + Int64(cmd.descent)) * unit
                if w > 0, h > 0 {
                    ctx.setFillColor(cmd.paint.resolve(color, theme))
                    let y = CGFloat(Int64(cmd.v) - Int64(cmd.descent)) * unit
                    ctx.fill(CGRect(x: CGFloat(cmd.u) * unit, y: y, width: w, height: h))
                }

            case .strokeRect:
                let w = CGFloat(Int64(cmd.width)) * unit
                let h = CGFloat(Int64(cmd.ascent) + Int64(cmd.descent)) * unit
                let th = CGFloat(cmd.thickness) * unit
                if w > 0, h > 0, th > 0 {
                    let y = CGFloat(Int64(cmd.v) - Int64(cmd.descent)) * unit
                    let outer = CGRect(x: CGFloat(cmd.u) * unit, y: y, width: w, height: h)
                    let half = min(th * 0.5, min(w, h) * 0.5)
                    ctx.saveGState()
                    ctx.setStrokeColor(cmd.paint.resolve(color, theme))
                    ctx.setLineWidth(th)
                    ctx.setLineJoin(.miter)
                    if cmd.dashed != 0 {
                        ctx.setLineDash(phase: 0, lengths: [max(th * 3, size * 0.1), max(th * 2, size * 0.08)])
                    }
                    ctx.stroke(outer.insetBy(dx: half, dy: half))
                    ctx.restoreGState()
                }

            case .drawLine:
                let th = CGFloat(cmd.thickness) * unit
                if cmd.dirMask != 0, th > 0 {
                    let x0 = CGFloat(cmd.u) * unit
                    let x1 = CGFloat(Int64(cmd.u) + Int64(cmd.width)) * unit
                    let yBot = CGFloat(Int64(cmd.v) - Int64(cmd.descent)) * unit
                    let yTop = CGFloat(Int64(cmd.v) + Int64(cmd.ascent)) * unit
                    ctx.saveGState()
                    ctx.setStrokeColor(cmd.paint.resolve(color, theme))
                    ctx.setLineWidth(th)
                    ctx.setLineCap(.butt)
                    if cmd.dashed != 0 {
                        ctx.setLineDash(phase: 0, lengths: [max(th * 3, size * 0.1), max(th * 2, size * 0.08)])
                    }
                    if cmd.dirMask & 1 != 0 {
                        ctx.move(to: CGPoint(x: x0, y: yBot))
                        ctx.addLine(to: CGPoint(x: x1, y: yTop))
                    }
                    if cmd.dirMask & 2 != 0 {
                        ctx.move(to: CGPoint(x: x0, y: yTop))
                        ctx.addLine(to: CGPoint(x: x1, y: yBot))
                    }
                    ctx.strokePath()
                    ctx.restoreGState()
                }

            case .fillContour:
                if cmd.stepCount > 0 {
                    ctx.setFillColor(cmd.paint.resolve(color, theme))
                    ctx.addPath(contour(start: Int(cmd.stepStart), count: Int(cmd.stepCount), unit: unit, ySign: 1))
                    ctx.fillPath(using: .winding)
                }

            case nil:
                break
            }
            i += 1
        }
    }

    /// Yields each painted part in painting order as a filled `y`-down `CGPath`
    /// (`size` points to the em, relative to `(0, 0)` at baseline origin) and
    /// its explicit color (`nil` when inheriting host foreground).
    func paint(
        _ size: CGFloat, theme: [ThemeSlot: CGColor], face: Face, _ part: (CGPath, CGColor?) -> Void
    ) {
        guard size > 0, !cmds.isEmpty else { return }
        let unit = size * emUnit
        var fonts: [Int32: CTFont] = [:]
        func font(for scale: Int32) -> CTFont {
            if let cached = fonts[scale] { return cached }
            let created = face.font(CGFloat(scale) * unit)
            fonts[scale] = created
            return created
        }

        var i = 0
        while i < cmds.count {
            let cmd = cmds[i]
            switch FlatOp(rawValue: cmd.op) {
            case .drawChar:
                if cmd.shapeId != 0 {
                    var j = i + 1
                    while j < cmds.count,
                        cmds[j].op == FlatOp.drawChar.rawValue,
                        cmds[j].shapeId != 0,
                        cmds[j].scale == cmd.scale,
                        cmds[j].paint == cmd.paint
                    {
                        j += 1
                    }
                    if cmd.scale > 0 {
                        let f = font(for: cmd.scale)
                        let shape = CGMutablePath()
                        for k in i..<j {
                            let c = cmds[k]
                            var t = CGAffineTransform(
                                a: 1, b: 0, c: 0, d: -1,
                                tx: CGFloat(c.u) * unit, ty: -CGFloat(c.v) * unit)
                            if let glyph = CTFontCreatePathForGlyph(f, CGGlyph(c.shapeId), &t) {
                                shape.addPath(glyph)
                            }
                        }
                        part(shape, cmd.paint.explicit(theme))
                    }
                    i = j
                    continue
                } else if cmd.codepoint != 0, cmd.scale > 0, let scalar = UnicodeScalar(cmd.codepoint) {
                    let str = String(scalar)
                    let base = font(for: cmd.scale)
                    let fallback = CTFontCreateForString(
                        base, str as CFString, CFRange(location: 0, length: str.utf16.count))
                    var utf16 = Array(str.utf16)
                    var glyphs = [CGGlyph](repeating: 0, count: utf16.count)
                    if CTFontGetGlyphsForCharacters(fallback, &utf16, &glyphs, utf16.count), let g = glyphs.first {
                        var t = CGAffineTransform(
                            a: 1, b: 0, c: 0, d: -1,
                            tx: CGFloat(cmd.u) * unit, ty: -CGFloat(cmd.v) * unit)
                        if let path = CTFontCreatePathForGlyph(fallback, g, &t) {
                            part(path, cmd.paint.explicit(theme))
                        }
                    }
                }

            case .fillRect:
                let w = CGFloat(Int64(cmd.width)) * unit
                let h = CGFloat(Int64(cmd.ascent) + Int64(cmd.descent)) * unit
                if w > 0, h > 0 {
                    let top = -CGFloat(Int64(cmd.v) + Int64(cmd.ascent)) * unit
                    let rect = CGRect(x: CGFloat(cmd.u) * unit, y: top, width: w, height: h)
                    part(CGPath(rect: rect, transform: nil), cmd.paint.explicit(theme))
                }

            case .strokeRect:
                let w = CGFloat(Int64(cmd.width)) * unit
                let h = CGFloat(Int64(cmd.ascent) + Int64(cmd.descent)) * unit
                let th = CGFloat(cmd.thickness) * unit
                if w > 0, h > 0, th > 0 {
                    let top = -CGFloat(Int64(cmd.v) + Int64(cmd.ascent)) * unit
                    let outer = CGRect(x: CGFloat(cmd.u) * unit, y: top, width: w, height: h)
                    let half = min(th * 0.5, min(w, h) * 0.5)
                    var basePath = CGPath(rect: outer.insetBy(dx: half, dy: half), transform: nil)
                    if cmd.dashed != 0 {
                        basePath = basePath.copy(
                            dashingWithPhase: 0, lengths: [max(th * 3, size * 0.1), max(th * 2, size * 0.08)])
                    }
                    let stroked = basePath.copy(
                        strokingWithWidth: th, lineCap: .butt, lineJoin: .miter, miterLimit: 4)
                    part(stroked, cmd.paint.explicit(theme))
                }

            case .drawLine:
                let th = CGFloat(cmd.thickness) * unit
                if cmd.dirMask != 0, th > 0 {
                    let x0 = CGFloat(cmd.u) * unit
                    let x1 = CGFloat(Int64(cmd.u) + Int64(cmd.width)) * unit
                    let yBot = -CGFloat(Int64(cmd.v) - Int64(cmd.descent)) * unit
                    let yTop = -CGFloat(Int64(cmd.v) + Int64(cmd.ascent)) * unit
                    let lines = CGMutablePath()
                    if cmd.dirMask & 1 != 0 {
                        lines.move(to: CGPoint(x: x0, y: yBot))
                        lines.addLine(to: CGPoint(x: x1, y: yTop))
                    }
                    if cmd.dirMask & 2 != 0 {
                        lines.move(to: CGPoint(x: x0, y: yTop))
                        lines.addLine(to: CGPoint(x: x1, y: yBot))
                    }
                    var basePath: CGPath = lines
                    if cmd.dashed != 0 {
                        basePath = basePath.copy(
                            dashingWithPhase: 0, lengths: [max(th * 3, size * 0.1), max(th * 2, size * 0.08)])
                    }
                    let stroked = basePath.copy(
                        strokingWithWidth: th, lineCap: .butt, lineJoin: .miter, miterLimit: 4)
                    part(stroked, cmd.paint.explicit(theme))
                }

            case .fillContour:
                if cmd.stepCount > 0 {
                    part(
                        contour(start: Int(cmd.stepStart), count: Int(cmd.stepCount), unit: unit, ySign: -1),
                        cmd.paint.explicit(theme))
                }

            case nil:
                break
            }
            i += 1
        }
    }

    private func contour(start: Int, count: Int, unit: CGFloat, ySign: CGFloat) -> CGPath {
        let out = CGMutablePath()
        func pt(_ u: Int32, _ v: Int32) -> CGPoint {
            CGPoint(x: CGFloat(u) * unit, y: ySign * CGFloat(v) * unit)
        }
        for k in start..<(start + count) {
            let st = steps[k]
            switch PathVerb(rawValue: st.verb) {
            case .moveTo:
                out.move(to: pt(st.u, st.v))
            case .lineTo:
                out.addLine(to: pt(st.u, st.v))
            case .quadTo:
                out.addQuadCurve(to: pt(st.u, st.v), control: pt(st.u1, st.v1))
            case .cubicTo:
                out.addCurve(to: pt(st.u, st.v), control1: pt(st.u1, st.v1), control2: pt(st.u2, st.v2))
            case .close, nil:
                out.closeSubpath()
            }
        }
        return out
    }
}

/// Decodes `FCGO` (`IR_VERSION = 1`) vector glyph outlines in glyph-local `y`-down em.
struct Outlines {
    static let magic: UInt32 = 0x4F47_4346 // "FCGO"

    var ids: [UInt16]
    var verbStart: [UInt32]
    var coordStart: [UInt32]
    var verbs: [UInt8]
    var coords: [Float]

    init(_ data: Data) throws {
        var r = TapeReader(data)
        try r.header(Outlines.magic)
        ids = try r.array(UInt16.self)
        verbStart = try r.array(UInt32.self)
        coordStart = try r.array(UInt32.self)
        verbs = try r.array(UInt8.self)
        coords = try r.floats()
        guard verbStart.count == ids.count + 1, coordStart.count == ids.count + 1 else {
            throw MathError.tape
        }
    }

    func path(for shapeId: UInt16) -> CGPath? {
        var lo = 0
        var hi = ids.count
        while lo < hi {
            let mid = (lo + hi) / 2
            if ids[mid] < shapeId {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        guard lo < ids.count, ids[lo] == shapeId else { return nil }
        let out = CGMutablePath()
        var c = Int(coordStart[lo])
        func nextPoint() -> CGPoint {
            defer { c += 2 }
            return CGPoint(x: CGFloat(coords[c]), y: CGFloat(coords[c + 1]))
        }
        for v in Int(verbStart[lo])..<Int(verbStart[lo + 1]) {
            switch PathVerb(rawValue: verbs[v]) {
            case .moveTo: out.move(to: nextPoint())
            case .lineTo: out.addLine(to: nextPoint())
            case .quadTo:
                let ctrl = nextPoint()
                out.addQuadCurve(to: nextPoint(), control: ctrl)
            case .cubicTo:
                let c1 = nextPoint()
                let c2 = nextPoint()
                out.addCurve(to: nextPoint(), control1: c1, control2: c2)
            case .close, nil:
                out.closeSubpath()
            }
        }
        return out
    }
}

struct TapeReader {
    private let data: Data
    private(set) var offset = 0

    init(_ data: Data) {
        self.data = data
    }

    var remaining: Int {
        data.count - offset
    }

    mutating func advance(_ bytes: Int) {
        offset += bytes
    }

    mutating func u32() throws -> UInt32 {
        guard offset + 4 <= data.count else { throw MathError.tape }
        let v = data.withUnsafeBytes { $0.loadUnaligned(fromByteOffset: offset, as: UInt32.self) }
        offset += 4
        return UInt32(littleEndian: v)
    }

    mutating func i32() throws -> Int32 {
        Int32(bitPattern: try u32())
    }

    mutating func utf8() throws -> String {
        let bytes = try array(UInt8.self)
        guard let str = String(bytes: bytes, encoding: .utf8) else { throw MathError.tape }
        return str
    }

    mutating func array<T: FixedWidthInteger>(_: T.Type) throws -> [T] {
        let count = Int(try u32())
        guard count >= 0 else { throw MathError.tape }
        let size = MemoryLayout<T>.size
        let byteCount = count.multipliedReportingOverflow(by: size)
        guard !byteCount.overflow, offset + byteCount.partialValue <= data.count else { throw MathError.tape }
        let base = offset
        let out = data.withUnsafeBytes { raw in
            (0..<count).map { T(littleEndian: raw.loadUnaligned(fromByteOffset: base + $0 * size, as: T.self)) }
        }
        let padded = (byteCount.partialValue + 3) / 4 * 4
        offset = min(data.count, offset + padded)
        return out
    }

    mutating func floats() throws -> [Float] {
        try array(UInt32.self).map(Float.init(bitPattern:))
    }

    mutating func header(_ magic: UInt32) throws {
        guard try u32() == magic, try u32() == Tape.version else { throw MathError.tape }
    }
}
