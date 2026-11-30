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
/// U+00A0 NO-BREAK SPACE.
private let nbsp = "\u{00A0}"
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
        // The isolate first: a joiner right after the host's space would take
        // away the break there (UAX #14 keeps word joiners before spaces' breaks).
        let out = NSMutableAttributedString(string: isolate.0 + joiner, attributes: attributes)
        for (i, p) in pieces.enumerated() {
            let last = i == pieces.count - 1
            // Glue is the width of a character after the piece: TextKit
            // ignores an attachment's kern. A character's advance stays
            // >= 0, so negative glue (`\kern-0.2em`) narrows the piece's
            // box instead; its ink, drawn unclipped, keeps its width.
            let space = p.penalty > -10000 && !last ? p.glue * size : 0
            let box = Box(
                p.formula, size: size, color: color, mark: p.discretionary, label: i == 0 ? p.formula.alt : nil,
                trim: min(space, 0))
            out.append(box.string(attributes))
            if p.penalty <= -10000 {
                // U+2028 LINE SEPARATOR: a forced break within the paragraph.
                out.append(NSAttributedString(string: "\u{2028}", attributes: attributes))
            } else if p.penalty < 10000 {
                // A breakable space, `glue` em wide, which a line end drops.
                out.append(glue(max(space, 0), " ", font, attributes))
            } else if space != 0 {
                // No break here: U+00A0 NO-BREAK SPACE.
                out.append(glue(max(space, 0), nbsp, font, attributes))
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

    /// `text` (a space) `width` points wide: its kern makes up the
    /// difference to the font's own.
    private func glue(
        _ width: CGFloat, _ text: String, _ font: CTFont, _ attributes: [NSAttributedString.Key: Any]
    ) -> NSAttributedString {
        var a = attributes
        a[.kern] = width - advance(of: text, in: font)
        return NSAttributedString(string: text, attributes: a)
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

    /// `trim` (<= 0 points) narrows the box: negative glue after it.
    init(_ formula: Formula, size: CGFloat, color: NativeColor, mark: Formula?, label: String?, trim: CGFloat = 0) {
        self.formula = formula
        self.size = size
        self.color = color
        self.mark = mark
        self.label = label
        super.init(data: nil, ofType: nil)
        bounds = CGRect(
            x: 0, y: -formula.descent * size, width: max(formula.width * size + trim, 0),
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
        fit(position.x, proposedLineFragment.width - 2 * (textContainer?.lineFragmentPadding ?? 0))
    }

    // TextKit 1.
    override func attachmentBounds(
        for textContainer: NSTextContainer?, proposedLineFragment lineFrag: CGRect, glyphPosition position: CGPoint,
        characterIndex charIndex: Int
    ) -> CGRect {
        fit(position.x, lineFrag.width - 2 * (textContainer?.lineFragmentPadding ?? 0))
    }

    /// The bounds at `x` in a line `width` wide. TextKit asks for them at
    /// each place it tries in a line and breaks before what does not fit.
    /// A piece after which a `\*` may break, and whose `×` would not fit
    /// after it here, takes the `×`'s width too: the line then breaks
    /// before it, unless it starts the line, and a line that breaks after
    /// it has room for the `×`, as TeX counts a discretionary's pre-break
    /// material.
    private func fit(_ x: CGFloat, _ width: CGFloat) -> CGRect {
        guard let m = mark, x > 0 else { return bounds }
        let room = m.width * size
        guard x + bounds.width <= width, x + bounds.width + room > width else { return bounds }
        var b = bounds
        b.size.width += room
        return b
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
        // beyond it, and a `\*`'s `×`, are cut off).
        override func image(forBounds imageBounds: CGRect, textContainer: NSTextContainer?, characterIndex charIndex: Int)
            -> UIImage?
        {
            let fill = color.resolvedColor(with: .current).cgColor
            return UIGraphicsImageRenderer(size: imageBounds.size).image { c in
                formula.draw(in: c.cgContext, at: CGPoint(x: 0, y: formula.ascent * size), size: size, color: fill)
            }
        }
    #elseif canImport(AppKit)
        override func image(forBounds imageBounds: CGRect, textContainer: NSTextContainer?, characterIndex charIndex: Int)
            -> NSImage?
        {
            NSImage(size: imageBounds.size, flipped: true) { [self] _ in
                guard let ctx = NSGraphicsContext.current?.cgContext else { return false }
                formula.draw(in: ctx, at: CGPoint(x: 0, y: formula.ascent * size), size: size, color: color.cgColor)
                return true
            }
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
        // a no-break space.
        let end = lines[i].characterRange.upperBound
        guard end > offset else { return false }
        for k in (offset + 1)..<max(offset + 1, end) {
            let c = text.character(at: k)
            if [0x20, 0xA0, 0x2028, 0x2060, 0x2069].contains(c) { continue }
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
