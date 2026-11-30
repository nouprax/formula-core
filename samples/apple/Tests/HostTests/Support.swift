import CoreGraphics
import Foundation
import FormulaCore
import Host
import XCTest

#if canImport(UIKit)
    import UIKit
#elseif canImport(AppKit)
    import AppKit
#endif

/// samples/document.md, shared by every platform's sample.
let markdown = try! String(
    contentsOf: URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .appendingPathComponent("../../../document.md").standardized,
    encoding: .utf8)

/// The text in the formulas' face, as the sample app sets it.
func face(_ size: CGFloat) -> HostFont {
    Renderer().font(size: size) as HostFont
}

/// A laid-out box: its formula, its font size (em), its frame and the
/// baseline of its line in the text container (y down), and its line's index.
typealias Placed = (formula: Formula, size: CGFloat, frame: CGRect, baseline: CGFloat, line: Int)

/// A text engine without views, laying text out `width` points wide.
protocol Engine {
    init(_ text: NSAttributedString, width: CGFloat)
    /// Each formula attachment, in text order.
    func boxes() -> [Placed]
    /// How many lines.
    func lines() -> Int
}

/// Both engines, for every geometry test.
let engines: [Engine.Type] = [Layout.self, Legacy.self]

/// TextKit 2 without views.
final class Layout: Engine {
    let storage = NSTextContentStorage()
    let manager = NSTextLayoutManager()
    let container: NSTextContainer
    let text: NSAttributedString

    required init(_ text: NSAttributedString, width: CGFloat) {
        self.text = text
        container = NSTextContainer(size: CGSize(width: width, height: .greatestFiniteMagnitude))
        container.lineFragmentPadding = 0
        manager.textContainer = container
        storage.addTextLayoutManager(manager)
        storage.attributedString = text
        manager.ensureLayout(for: manager.documentRange)
    }

    func boxes() -> [Placed] {
        var out: [Placed] = []
        var lines = 0
        manager.enumerateTextLayoutFragments(from: manager.documentRange.location, options: [.ensuresLayout]) { fragment in
            let origin = fragment.layoutFragmentFrame.origin
            let start = fragment.rangeInElement.location
            let paragraph = (fragment.textElement as? NSTextParagraph)?.attributedString ?? NSAttributedString()
            paragraph.enumerateAttribute(.formula, in: NSRange(location: 0, length: paragraph.length)) { value, range, _ in
                guard let f = value as? Formula,
                    let location = storage.location(start, offsetBy: range.location)
                else { return }
                let frame = fragment.frameForTextAttachment(at: location).offsetBy(dx: origin.x, dy: origin.y)
                guard let i = fragment.textLineFragments.firstIndex(where: { NSLocationInRange(range.location, $0.characterRange) })
                else { return }
                let line = fragment.textLineFragments[i]
                let baseline = origin.y + line.typographicBounds.minY + line.glyphOrigin.y
                let font = paragraph.attribute(.font, at: range.location, effectiveRange: nil) as? HostFont
                out.append((f, font?.pointSize ?? 0, frame, baseline, lines + i))
            }
            lines += fragment.textLineFragments.count
            return true
        }
        return out
    }

    func lines() -> Int {
        var n = 0
        manager.enumerateTextLayoutFragments(from: manager.documentRange.location, options: [.ensuresLayout]) {
            n += $0.textLineFragments.count
            return true
        }
        return n
    }
}

/// TextKit 1 without views: NSLayoutManager, where attachments draw as
/// images.
final class Legacy: Engine {
    let storage: NSTextStorage
    let manager = NSLayoutManager()
    let container: NSTextContainer

    required init(_ text: NSAttributedString, width: CGFloat) {
        storage = NSTextStorage(attributedString: text)
        container = NSTextContainer(size: CGSize(width: width, height: .greatestFiniteMagnitude))
        container.lineFragmentPadding = 0
        manager.addTextContainer(container)
        storage.addLayoutManager(manager)
        manager.ensureLayout(for: container)
    }

    /// The line fragments' rects, top to bottom.
    private func rects() -> [CGRect] {
        var out: [CGRect] = []
        manager.enumerateLineFragments(forGlyphRange: NSRange(location: 0, length: manager.numberOfGlyphs)) { rect, _, _, _, _ in
            out.append(rect)
        }
        return out
    }

    func boxes() -> [Placed] {
        let lines = rects()
        var out: [Placed] = []
        storage.enumerateAttribute(.formula, in: NSRange(location: 0, length: storage.length)) { value, range, _ in
            guard let f = value as? Formula else { return }
            let glyph = manager.glyphIndexForCharacter(at: range.location)
            let line = manager.lineFragmentRect(forGlyphAt: glyph, effectiveRange: nil)
            let origin = manager.location(forGlyphAt: glyph)
            let baseline = line.minY + origin.y
            // The glyph's advance is what TextKit laid out; its height is
            // the attachment's bounds, which sit on the baseline.
            let bounds = (storage.attribute(.attachment, at: range.location, effectiveRange: nil) as? NSTextAttachment)?.bounds ?? .zero
            let frame = CGRect(
                x: line.minX + origin.x, y: baseline - bounds.maxY,
                width: manager.attachmentSize(forGlyphAt: glyph).width, height: bounds.height)
            let font = storage.attribute(.font, at: range.location, effectiveRange: nil) as? HostFont
            out.append((f, font?.pointSize ?? 0, frame, baseline, lines.firstIndex(of: line) ?? -1))
        }
        return out
    }

    func lines() -> Int {
        rects().count
    }
}
