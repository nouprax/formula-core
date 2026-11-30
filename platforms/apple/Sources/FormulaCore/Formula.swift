import CoreGraphics
import CoreText
import Foundation
import FormulaCoreBindings

/// The bundled math font, made from its bytes for one `Renderer` (not
/// registered with the system, and not a process-wide cache).
final class Face {
    let descriptor: CTFontDescriptor

    init() {
        let data = FormulaCoreBindings.font() as CFData
        // The bundled font is known to be valid.
        descriptor = CTFontManagerCreateFontDescriptorFromData(data)!
    }

    func font(_ size: CGFloat) -> CTFont {
        CTFontCreateWithFontDescriptor(descriptor, size, nil)
    }
}

/// An equation number or `\tag` the formula draws; (x, y) is the left end
/// of its baseline, in em from the formula's baseline origin, y down.
public struct Tag: Hashable, Sendable {
    /// As shown, e.g. `(3)`.
    public var text: String
    /// The automatic number, or nil for a `\tag`.
    public var number: Int?
    /// As `\ref` shows it, e.g. `3`.
    public var reference: String
    public var label: String?
    public var x: CGFloat
    public var y: CGFloat
    public var width: CGFloat
}

/// A `\ref` or `\eqref` area, in em from the formula's baseline origin,
/// y down; (x, y) is its top-left corner. `defined` is false for a label
/// no formula defines (shown as `???`).
public struct Link: Hashable, Sendable {
    public var label: String
    public var defined: Bool
    public var x: CGFloat
    public var y: CGFloat
    public var width: CGFloat
    public var height: CGFloat
}

/// A laid-out formula. Lengths are in em of the text it sits in: multiply
/// by the font size.
public final class Formula {
    /// The advance.
    public let width: CGFloat
    /// Above and below the baseline.
    public let ascent: CGFloat
    public let descent: CGFloat
    /// The ink's horizontal extent: italic letters can overhang the advance.
    public let start: CGFloat
    public let end: CGFloat
    /// A description for accessibility: the source, white space collapsed.
    public let alt: String
    public let tags: [Tag]
    public let links: [Link]

    let packed: Packed
    let face: Face

    init(_ core: FormulaCoreBindings.Formula, face: Face) throws {
        packed = try Packed(core.packed())
        self.face = face
        width = CGFloat(packed.width)
        ascent = CGFloat(packed.ascent)
        descent = CGFloat(packed.descent)
        start = CGFloat(packed.start)
        end = CGFloat(packed.end)
        alt = core.alt()
        tags = core.tags().map {
            Tag(
                text: $0.text, number: $0.number.map(Int.init), reference: $0.reference, label: $0.label,
                x: CGFloat($0.x), y: CGFloat($0.y), width: CGFloat($0.width))
        }
        links = core.links().map {
            Link(
                label: $0.label, defined: $0.defined, x: CGFloat($0.x), y: CGFloat($0.y),
                width: CGFloat($0.width), height: CGFloat($0.height))
        }
    }

    /// Whether any part has its own color (`\color`); the rest takes the
    /// text's.
    public var colored: Bool { !packed.palette.isEmpty }

    /// Draws it with its baseline origin at `origin`, `size` points to the
    /// em, in a context whose y axis points down (UIKit, SwiftUI, a
    /// flipped `NSView`). Glyphs are drawn by id with Core Text; parts
    /// without a color of their own take `color`.
    public func draw(in ctx: CGContext, at origin: CGPoint, size: CGFloat, color: CGColor) {
        let p = packed
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.translateBy(x: origin.x, y: origin.y)
        var run = 0
        var rule = 0
        var path = 0
        for op in p.ops {
            switch Op(rawValue: op) {
            case .run:
                let a = Int(p.runStart[run])
                let b = Int(p.runStart[run + 1])
                let font = face.font(size * CGFloat(p.runScale[run]))
                let glyphs = p.ids[a..<b].map { CGGlyph($0) }
                // Core Text draws upright in a y-up space: flip, and the
                // baseline origins with it.
                let points = (a..<b).map {
                    CGPoint(x: CGFloat(p.positions[2 * $0]) * size, y: -CGFloat(p.positions[2 * $0 + 1]) * size)
                }
                ctx.setFillColor(fill(p.runColor[run], color))
                ctx.saveGState()
                ctx.scaleBy(x: 1, y: -1)
                ctx.textMatrix = .identity
                CTFontDrawGlyphs(font, glyphs, points, glyphs.count, ctx)
                ctx.restoreGState()
                run += 1
            case .rule:
                ctx.setFillColor(fill(p.ruleColor[rule], color))
                ctx.fill(box(rule, size))
                rule += 1
            case .path:
                ctx.setFillColor(fill(p.pathColor[path], color))
                ctx.addPath(shape(p.paths, path, size))
                ctx.fillPath()
                path += 1
            case nil:
                break
            }
        }
    }

    /// Its outline as one path, `size` points to the em, y down from the
    /// baseline origin; for drawing without glyphs (a mask, an export).
    public func path(size: CGFloat) -> CGPath {
        let out = CGMutablePath()
        paint(size) { part, _ in out.addPath(part) }
        return out
    }

    /// Each part of it in painting order, as a path (y down, `size` points
    /// to the em) and its color index: 0 for the text's color, else
    /// `palette(index)`.
    func paint(_ size: CGFloat, _ part: (CGPath, UInt32) -> Void) {
        let p = packed
        var run = 0
        var rule = 0
        var path = 0
        for op in p.ops {
            switch Op(rawValue: op) {
            case .run:
                let scale = size * CGFloat(p.runScale[run])
                let font = face.font(scale)
                let shape = CGMutablePath()
                for g in Int(p.runStart[run])..<Int(p.runStart[run + 1]) {
                    // Glyph outlines are y up: flip them onto the baseline origin.
                    var t = CGAffineTransform(
                        a: 1, b: 0, c: 0, d: -1,
                        tx: CGFloat(p.positions[2 * g]) * size, ty: CGFloat(p.positions[2 * g + 1]) * size)
                    if let glyph = CTFontCreatePathForGlyph(font, CGGlyph(p.ids[g]), &t) {
                        shape.addPath(glyph)
                    }
                }
                part(shape, p.runColor[run])
                run += 1
            case .rule:
                part(CGPath(rect: box(rule, size), transform: nil), p.ruleColor[rule])
                rule += 1
            case .path:
                part(shape(p.paths, path, size), p.pathColor[path])
                path += 1
            case nil:
                break
            }
        }
    }

    /// Color index → its color (sRGB); 0 is the text's.
    func palette(_ index: UInt32) -> CGColor? {
        guard index > 0, Int(index) <= packed.palette.count else { return nil }
        let c = packed.palette[Int(index) - 1]
        let v = { (shift: UInt32) in CGFloat((c >> shift) & 0xFF) / 255 }
        return CGColor(srgbRed: v(24), green: v(16), blue: v(8), alpha: v(0))
    }

    private func fill(_ index: UInt32, _ text: CGColor) -> CGColor {
        palette(index) ?? text
    }

    private func box(_ i: Int, _ size: CGFloat) -> CGRect {
        let r = packed.rules
        return CGRect(
            x: CGFloat(r[4 * i]) * size, y: CGFloat(r[4 * i + 1]) * size,
            width: CGFloat(r[4 * i + 2]) * size, height: CGFloat(r[4 * i + 3]) * size)
    }

    private func shape(_ paths: Paths, _ i: Int, _ size: CGFloat) -> CGPath {
        let out = CGMutablePath()
        var c = Int(paths.coordStart[i])
        func point() -> CGPoint {
            defer { c += 2 }
            return CGPoint(x: CGFloat(paths.coords[c]) * size, y: CGFloat(paths.coords[c + 1]) * size)
        }
        for v in Int(paths.verbStart[i])..<Int(paths.verbStart[i + 1]) {
            switch Verb(rawValue: paths.verbs[v]) {
            case .move: out.move(to: point())
            case .line: out.addLine(to: point())
            case .quad:
                let control = point()
                out.addQuadCurve(to: point(), control: control)
            case .cubic:
                let one = point()
                let two = point()
                out.addCurve(to: point(), control1: one, control2: two)
            case .close, nil: out.closeSubpath()
            }
        }
        return out
    }
}
