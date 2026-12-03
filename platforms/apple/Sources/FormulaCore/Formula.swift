import CoreGraphics
import CoreText
import Foundation
import FormulaCoreBindings

/// The bundled math font, made from its bytes for one `Renderer` or `Session`
/// (not registered with the system, and not a process-wide cache).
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

    public init(
        text: String, number: Int?, reference: String, label: String?, x: CGFloat, y: CGFloat, width: CGFloat
    ) {
        self.text = text
        self.number = number
        self.reference = reference
        self.label = label
        self.x = x
        self.y = y
        self.width = width
    }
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

    public init(label: String, defined: Bool, x: CGFloat, y: CGFloat, width: CGFloat, height: CGFloat) {
        self.label = label
        self.defined = defined
        self.x = x
        self.y = y
        self.width = width
        self.height = height
    }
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

    private let core: FormulaCoreBindings.Formula
    let tape: Tape
    let face: Face

    init(_ core: FormulaCoreBindings.Formula, face: Face) throws {
        self.core = core
        self.face = face
        tape = try Tape(core.tape())
        let m = core.metrics()
        width = CGFloat(m.width)
        ascent = CGFloat(m.ascent)
        descent = CGFloat(m.descent)
        start = CGFloat(m.start)
        end = CGFloat(m.end)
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

    /// Whether any part has an explicit or semantic color (`\color`, `noerrors`);
    /// parts without one take the host foreground color.
    public var colored: Bool { tape.colored }

    /// Draws it with its baseline origin at `origin`, `size` points to the
    /// em, in a context whose y axis points down (UIKit, SwiftUI, a
    /// flipped `NSView`). Glyphs are drawn by id with Core Text; parts
    /// without a color of their own take `color`, and semantic design tokens
    /// may be overridden in `theme`.
    public func draw(
        in ctx: CGContext, at origin: CGPoint, size: CGFloat, color: CGColor, theme: [ThemeSlot: CGColor] = [:]
    ) {
        tape.draw(in: ctx, at: origin, size: size, color: color, theme: theme, face: face)
    }

    /// Its outline as one path, `size` points to the em, y down from the
    /// baseline origin; for drawing without glyphs (a mask, an export).
    public func path(size: CGFloat) -> CGPath {
        let out = CGMutablePath()
        paint(size) { part, _ in out.addPath(part) }
        return out
    }

    /// Each part of it in painting order, as a path (y down, `size` points
    /// to the em) and its explicit color (`nil` for the host foreground).
    func paint(_ size: CGFloat, theme: [ThemeSlot: CGColor] = [:], _ part: (CGPath, CGColor?) -> Void) {
        tape.paint(size, theme: theme, face: face, part)
    }

    func outlines() throws -> Outlines {
        try Outlines(core.outlines())
    }
}
