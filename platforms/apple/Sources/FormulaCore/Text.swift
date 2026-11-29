import CoreGraphics
import CoreText
import Foundation

#if canImport(UIKit)
    import UIKit
    typealias NativeFont = UIFont
    typealias NativeColor = UIColor
    typealias NativeView = UIView
    typealias NativeImage = UIImage
#elseif canImport(AppKit)
    import AppKit
    typealias NativeFont = NSFont
    typealias NativeColor = NSColor
    typealias NativeView = NSView
    typealias NativeImage = NSImage
#endif

extension NSAttributedString.Key {
    /// On each attachment character of `inline` and `display`: the
    /// `Formula` it shows, for hosts that draw it themselves (Core Text,
    /// which also gets a `kCTRunDelegateAttributeName` with its metrics).
    public static let formula = NSAttributedString.Key("FormulaCore.formula")
}

/// U+2060 WORD JOINER: no line break on either side of it.
private let joiner = "\u{2060}"
/// U+2066 LEFT-TO-RIGHT ISOLATE and U+2069 POP DIRECTIONAL ISOLATE: a
/// formula reads left to right, even in right-to-left text, and leaves the
/// text around it as it is.
let isolate = ("\u{2066}", "\u{2069}")

extension Renderer {
    #if canImport(UIKit)
        /// An in-line formula as attributed text for `font`: one attachment
        /// per piece, joined by spaces the text engine may break at and
        /// drops at a line end. Parts without a color of their own take
        /// `color` (dynamic colors follow dark mode). With `formula`, a
        /// formula already laid out (by `document` or `recover`), it is one
        /// attachment.
        public func inline(
            _ latex: String, font: UIFont, color: UIColor = .label, formula: Formula? = nil
        ) throws -> NSAttributedString {
            try inline(latex, font: font as CTFont, attributes: [.font: font], color: color, formula: formula)
        }

        /// A displayed formula as a paragraph of its own, `width` points
        /// wide (the text container's width): centered, or, numbered, as
        /// wide as `width` from the start of the line.
        public func display(
            _ latex: String, font: UIFont, width: CGFloat, color: UIColor = .label, formula: Formula? = nil
        ) throws -> NSAttributedString {
            try display(latex, font: font as CTFont, attributes: [.font: font], width: width, color: color, formula: formula)
        }
    #elseif canImport(AppKit)
        /// An in-line formula as attributed text for `font`: one attachment
        /// per piece, joined by spaces the text engine may break at and
        /// drops at a line end. Parts without a color of their own take
        /// `color` (dynamic colors follow dark mode). With `formula`, a
        /// formula already laid out (by `document` or `recover`), it is one
        /// attachment.
        public func inline(
            _ latex: String, font: NSFont, color: NSColor = .labelColor, formula: Formula? = nil
        ) throws -> NSAttributedString {
            try inline(latex, font: font as CTFont, attributes: [.font: font], color: color, formula: formula)
        }

        /// A displayed formula as a paragraph of its own, `width` points
        /// wide (the text container's width): centered, or, numbered, as
        /// wide as `width` from the start of the line.
        public func display(
            _ latex: String, font: NSFont, width: CGFloat, color: NSColor = .labelColor, formula: Formula? = nil
        ) throws -> NSAttributedString {
            try display(latex, font: font as CTFont, attributes: [.font: font], width: width, color: color, formula: formula)
        }
    #endif

    private func inline(
        _ latex: String, font: CTFont, attributes: [NSAttributedString.Key: Any], color: NativeColor,
        formula: Formula?
    ) throws -> NSAttributedString {
        let size = CTFontGetSize(font)
        let pieces = try formula.map { [Piece(formula: $0, penalty: 10000, glue: 0, discretionary: nil)] } ?? self.pieces(latex)
        let out = NSMutableAttributedString(string: joiner + isolate.0, attributes: attributes)
        let space = advance(of: " ", in: font)
        for (i, p) in pieces.enumerated() {
            let last = i == pieces.count - 1
            let box = Box(p.formula, size: size, color: color, mark: p.discretionary, label: i == 0 ? p.formula.alt : nil)
            var a = attributes
            if p.penalty >= 10000, !last, p.glue != 0 {
                // No break here: the space is the attachment's own kern.
                a[.kern] = p.glue * size
            }
            out.append(box.string(a))
            // A `\*`'s `×` takes its width at the end of the piece, as an
            // empty attachment, so that the line it ends at a break has room
            // for it. The attachment's own kern gives the width back on one
            // line; TextKit drops a line's last kern, so a break keeps it.
            // (The space after it cannot: a glyph's advance stays >= 0.)
            let mark = p.penalty < 10000 ? (p.discretionary?.width ?? 0) * size : 0
            if mark != 0 {
                var r = attributes
                r[.kern] = -mark
                out.append(NSAttributedString(string: joiner, attributes: attributes))
                out.append(Room(width: mark).string(r))
            }
            if p.penalty <= -10000 {
                // U+2028 LINE SEPARATOR: a forced break within the paragraph.
                out.append(NSAttributedString(string: "\u{2028}", attributes: attributes))
            } else if p.penalty < 10000 {
                // A breakable space, `glue` em wide: the kern makes up the
                // difference to the text font's own space.
                var s = attributes
                s[.kern] = p.glue * size - space
                out.append(NSAttributedString(string: " ", attributes: s))
            } else {
                out.append(NSAttributedString(string: joiner, attributes: attributes))
            }
        }
        out.append(NSAttributedString(string: isolate.1, attributes: attributes))
        return out
    }

    private func display(
        _ latex: String, font: CTFont, attributes: [NSAttributedString.Key: Any], width: CGFloat, color: NativeColor,
        formula: Formula?
    ) throws -> NSAttributedString {
        let size = CTFontGetSize(font)
        let f = try formula ?? self.formula(latex, display: true, width: width / size)
        let style = NSMutableParagraphStyle()
        // A numbered display is as wide as the column: it starts the line.
        style.alignment = f.tags.isEmpty ? .center : .natural
        style.baseWritingDirection = .leftToRight
        var a = attributes
        a[.paragraphStyle] = style
        let out = NSMutableAttributedString(attributedString: Box(f, size: size, color: color, mark: nil, label: f.alt).string(a))
        out.append(NSAttributedString(string: "\n", attributes: a))
        return out
    }

    private func advance(of text: String, in font: CTFont) -> CGFloat {
        var chars = Array(text.utf16)
        var glyphs = [CGGlyph](repeating: 0, count: chars.count)
        guard CTFontGetGlyphsForCharacters(font, &chars, &glyphs, chars.count) else { return 0 }
        return CGFloat(CTFontGetAdvancesForGlyphs(font, .horizontal, glyphs, nil, glyphs.count))
    }
}

/// The attachment of one formula (or piece of one): its bounds are the
/// formula's box, `width` wide and from `ascent` above to `descent` below
/// the baseline, so the text engine puts it on the baseline; TextKit 2
/// draws it with a view, vector and unclipped, so the ink may overhang.
final class Box: NSTextAttachment {
    let formula: Formula
    let size: CGFloat
    let color: NativeColor
    /// Drawn after it where the line breaks after it (the `×` of `\*`).
    let mark: Formula?
    /// The alt text, on the formula's first piece only.
    let label: String?

    init(_ formula: Formula, size: CGFloat, color: NativeColor, mark: Formula?, label: String?) {
        self.formula = formula
        self.size = size
        self.color = color
        self.mark = mark
        self.label = label
        super.init(data: nil, ofType: nil)
        bounds = CGRect(
            x: 0, y: -formula.descent * size, width: formula.width * size,
            height: (formula.ascent + formula.descent) * size)
        allowsTextAttachmentView = true
    }

    required init?(coder: NSCoder) {
        nil
    }

    /// The attachment character with `attributes`, the formula, and a run
    /// delegate for Core Text.
    func string(_ attributes: [NSAttributedString.Key: Any]) -> NSAttributedString {
        let s = NSMutableAttributedString(attributedString: NSAttributedString(attachment: self))
        var a = attributes
        a[.formula] = formula
        a[NSAttributedString.Key(kCTRunDelegateAttributeName as String)] = delegate()
        s.addAttributes(a, range: NSRange(location: 0, length: s.length))
        return s
    }

    private func delegate() -> CTRunDelegate? {
        var callbacks = CTRunDelegateCallbacks(
            version: kCTRunDelegateCurrentVersion,
            dealloc: { Unmanaged<Box>.fromOpaque($0).release() },
            getAscent: { Unmanaged<Box>.fromOpaque($0).takeUnretainedValue().bounds.maxY },
            getDescent: { -Unmanaged<Box>.fromOpaque($0).takeUnretainedValue().bounds.minY },
            getWidth: { Unmanaged<Box>.fromOpaque($0).takeUnretainedValue().bounds.width })
        return CTRunDelegateCreate(&callbacks, Unmanaged.passRetained(self).toOpaque())
    }

    // TextKit 2.
    override func attachmentBounds(
        for attributes: [NSAttributedString.Key: Any], location: NSTextLocation, textContainer: NSTextContainer?,
        proposedLineFragment: CGRect, position: CGPoint
    ) -> CGRect {
        bounds
    }

    // TextKit 1.
    override func attachmentBounds(
        for textContainer: NSTextContainer?, proposedLineFragment lineFrag: CGRect, glyphPosition position: CGPoint,
        characterIndex charIndex: Int
    ) -> CGRect {
        bounds
    }

    override func viewProvider(
        for parentView: NativeView?, location: NSTextLocation, textContainer: NSTextContainer?
    ) -> NSTextAttachmentViewProvider? {
        let provider = Provider(
            textAttachment: self, parentView: parentView, textLayoutManager: textContainer?.textLayoutManager,
            location: location)
        provider.tracksTextAttachmentViewBounds = true
        return provider
    }

    #if canImport(UIKit)
        // TextKit 1 and text without views: an image of the box (ink
        // beyond it is cut off).
        override func image(forBounds imageBounds: CGRect, textContainer: NSTextContainer?, characterIndex charIndex: Int)
            -> UIImage?
        {
            let fill = color.resolvedColor(with: .current).cgColor
            return UIGraphicsImageRenderer(size: bounds.size).image { c in
                formula.draw(in: c.cgContext, at: CGPoint(x: 0, y: formula.ascent * size), size: size, color: fill)
            }
        }
    #elseif canImport(AppKit)
        override func image(forBounds imageBounds: CGRect, textContainer: NSTextContainer?, characterIndex charIndex: Int)
            -> NSImage?
        {
            NSImage(size: bounds.size, flipped: true) { [self] _ in
                guard let ctx = NSGraphicsContext.current?.cgContext else { return false }
                formula.draw(in: ctx, at: CGPoint(x: 0, y: formula.ascent * size), size: size, color: color.cgColor)
                return true
            }
        }
    #endif
}

/// Empty room as wide as a `\*`'s `×`, which the line keeps where it
/// breaks after the piece.
final class Room: NSTextAttachment {
    init(width: CGFloat) {
        super.init(data: nil, ofType: nil)
        bounds = CGRect(x: 0, y: 0, width: width, height: 0)
    }

    required init?(coder: NSCoder) {
        nil
    }

    func string(_ attributes: [NSAttributedString.Key: Any]) -> NSAttributedString {
        let s = NSMutableAttributedString(attributedString: NSAttributedString(attachment: self))
        s.addAttributes(attributes, range: NSRange(location: 0, length: s.length))
        var callbacks = CTRunDelegateCallbacks(
            version: kCTRunDelegateCurrentVersion,
            dealloc: { Unmanaged<Room>.fromOpaque($0).release() },
            getAscent: { _ in 0 },
            getDescent: { _ in 0 },
            getWidth: { Unmanaged<Room>.fromOpaque($0).takeUnretainedValue().bounds.width })
        if let d = CTRunDelegateCreate(&callbacks, Unmanaged.passRetained(self).toOpaque()) {
            s.addAttribute(NSAttributedString.Key(kCTRunDelegateAttributeName as String), value: d, range: NSRange(location: 0, length: s.length))
        }
        return s
    }

    override func attachmentBounds(
        for attributes: [NSAttributedString.Key: Any], location: NSTextLocation, textContainer: NSTextContainer?,
        proposedLineFragment: CGRect, position: CGPoint
    ) -> CGRect {
        bounds
    }

    override func attachmentBounds(
        for textContainer: NSTextContainer?, proposedLineFragment lineFrag: CGRect, glyphPosition position: CGPoint,
        characterIndex charIndex: Int
    ) -> CGRect {
        bounds
    }

    #if canImport(UIKit)
        override func image(forBounds imageBounds: CGRect, textContainer: NSTextContainer?, characterIndex charIndex: Int)
            -> UIImage?
        {
            UIImage()
        }
    #elseif canImport(AppKit)
        override func image(forBounds imageBounds: CGRect, textContainer: NSTextContainer?, characterIndex charIndex: Int)
            -> NSImage?
        {
            NSImage(size: .zero)
        }
    #endif
}

/// Makes the view that draws a `Box` in TextKit 2.
final class Provider: NSTextAttachmentViewProvider {
    override func loadView() {
        guard let box = textAttachment as? Box else { return }
        view = Ink(box, provider: self)
    }

    /// Whether the line breaks right after the attachment: its character
    /// ends a line of its paragraph, but for a space the line drops.
    func broke() -> Bool {
        guard let manager = textLayoutManager,
            let fragment = manager.textLayoutFragment(for: location),
            let paragraph = fragment.textElement as? NSTextParagraph
        else { return false }
        guard let content = manager.textContentManager as? NSTextContentStorage else { return false }
        let offset = content.offset(from: fragment.rangeInElement.location, to: location)
        let text = paragraph.attributedString.string as NSString
        let lines = fragment.textLineFragments
        guard let i = lines.firstIndex(where: { NSLocationInRange(offset, $0.characterRange) }), i < lines.count - 1
        else { return false }
        // Only what a line end drops or what draws nothing may follow it
        // on its line: a space, U+2028, a joiner, the end of an isolate, or
        // the `×`'s room (an attachment right after a joiner).
        let end = lines[i].characterRange.upperBound
        guard end > offset else { return false }
        for k in (offset + 1)..<max(offset + 1, end) {
            let c = text.character(at: k)
            if [0x20, 0x2028, 0x2060, 0x2069].contains(c) { continue }
            if c == 0xFFFC, k == offset + 2, text.character(at: offset + 1) == 0x2060 { continue }
            return false
        }
        return true
    }
}

/// The area a `Box`'s ink may cover, from the box's top left: the ink
/// may overhang the box, and a `\*`'s `×` follows it.
private func extent(_ box: Box, mark: Bool) -> CGRect {
    let f = box.formula
    let s = box.size
    var right = max(f.width, f.end)
    var top = f.ascent
    var bottom = f.descent
    if mark, let m = box.mark {
        right = max(right, f.width + m.end)
        top = max(top, m.ascent)
        bottom = max(bottom, m.descent)
    }
    let left = min(0, f.start)
    // The box's baseline is f.ascent below its top.
    return CGRect(
        x: left * s - 1, y: (f.ascent - top) * s - 1, width: (right - left) * s + 2, height: (top + bottom) * s + 2)
}

/// Draws a box's formula, and its mark if shown, in a y-down context whose
/// origin is `area`'s top left.
private func paint(_ box: Box, _ ctx: CGContext, _ area: CGRect, mark: Bool, color: CGColor) {
    let origin = CGPoint(x: -area.minX, y: box.formula.ascent * box.size - area.minY)
    box.formula.draw(in: ctx, at: origin, size: box.size, color: color)
    if mark, let m = box.mark {
        m.draw(in: ctx, at: CGPoint(x: origin.x + box.formula.width * box.size, y: origin.y), size: box.size, color: color)
    }
}

#if canImport(UIKit)
    /// The view of a `Box` in TextKit 2: as large as the box, with an
    /// unclipped canvas over the ink.
    final class Ink: UIView {
        let box: Box
        weak var provider: Provider?
        private let canvas: Canvas

        init(_ box: Box, provider: Provider) {
            self.box = box
            self.provider = provider
            canvas = Canvas(box)
            super.init(frame: box.bounds)
            backgroundColor = .clear
            isOpaque = false
            clipsToBounds = false
            addSubview(canvas)
            isAccessibilityElement = box.label != nil
            accessibilityLabel = box.label
            refresh()
        }

        required init?(coder: NSCoder) {
            nil
        }

        override var frame: CGRect {
            didSet { refresh() }
        }

        override var center: CGPoint {
            didSet { refresh() }
        }

        override func layoutSubviews() {
            super.layoutSubviews()
            refresh()
        }

        private func refresh() {
            let shown = box.mark != nil && provider?.broke() == true
            canvas.update(shown)
        }
    }

    final class Canvas: UIView {
        let box: Box
        private(set) var shown = false

        init(_ box: Box) {
            self.box = box
            super.init(frame: extent(box, mark: false))
            backgroundColor = .clear
            isOpaque = false
            isUserInteractionEnabled = false
            contentMode = .redraw
        }

        required init?(coder: NSCoder) {
            nil
        }

        func update(_ shown: Bool) {
            let area = extent(box, mark: shown)
            guard shown != self.shown || frame != area else { return }
            self.shown = shown
            frame = area
            setNeedsDisplay()
        }

        override func traitCollectionDidChange(_ previous: UITraitCollection?) {
            super.traitCollectionDidChange(previous)
            setNeedsDisplay()
        }

        override func draw(_ rect: CGRect) {
            guard let ctx = UIGraphicsGetCurrentContext() else { return }
            paint(box, ctx, frame, mark: shown, color: box.color.resolvedColor(with: traitCollection).cgColor)
        }
    }
#elseif canImport(AppKit)
    /// The view of a `Box` in TextKit 2: as large as the box, with an
    /// unclipped canvas over the ink.
    final class Ink: NSView {
        let box: Box
        weak var provider: Provider?
        private let canvas: Canvas

        init(_ box: Box, provider: Provider) {
            self.box = box
            self.provider = provider
            canvas = Canvas(box)
            super.init(frame: box.bounds)
            clipsToBounds = false
            addSubview(canvas)
            setAccessibilityElement(box.label != nil)
            setAccessibilityRole(.staticText)
            setAccessibilityLabel(box.label)
            refresh()
        }

        required init?(coder: NSCoder) {
            nil
        }

        override var isFlipped: Bool { true }

        override func setFrameOrigin(_ newOrigin: NSPoint) {
            super.setFrameOrigin(newOrigin)
            refresh()
        }

        override func layout() {
            super.layout()
            refresh()
        }

        private func refresh() {
            let shown = box.mark != nil && provider?.broke() == true
            canvas.update(shown)
        }
    }

    final class Canvas: NSView {
        let box: Box
        private(set) var shown = false

        init(_ box: Box) {
            self.box = box
            super.init(frame: extent(box, mark: false))
        }

        required init?(coder: NSCoder) {
            nil
        }

        override var isFlipped: Bool { true }

        func update(_ shown: Bool) {
            let area = extent(box, mark: shown)
            guard shown != self.shown || frame != area else { return }
            self.shown = shown
            frame = area
            needsDisplay = true
        }

        override func viewDidChangeEffectiveAppearance() {
            super.viewDidChangeEffectiveAppearance()
            needsDisplay = true
        }

        override func draw(_ dirtyRect: NSRect) {
            guard let ctx = NSGraphicsContext.current?.cgContext else { return }
            var fill = box.color.cgColor
            effectiveAppearance.performAsCurrentDrawingAppearance { fill = self.box.color.cgColor }
            paint(box, ctx, frame, mark: shown, color: fill)
        }
    }
#endif
