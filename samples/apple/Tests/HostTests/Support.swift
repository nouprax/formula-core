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

/// TextKit 2 without views: the document laid out `width` points wide.
final class Layout {
    let storage = NSTextContentStorage()
    let manager = NSTextLayoutManager()
    let container: NSTextContainer
    let text: NSAttributedString

    init(_ text: NSAttributedString, width: CGFloat) {
        self.text = text
        container = NSTextContainer(size: CGSize(width: width, height: .greatestFiniteMagnitude))
        container.lineFragmentPadding = 0
        manager.textContainer = container
        storage.addTextLayoutManager(manager)
        storage.attributedString = text
        manager.ensureLayout(for: manager.documentRange)
    }

    /// Each formula attachment: its formula, its font size (em), its frame and the baseline of
    /// its line, in the text container (y down), and its line's index.
    func boxes() -> [(formula: Formula, size: CGFloat, frame: CGRect, baseline: CGFloat, line: Int)] {
        var out: [(Formula, CGFloat, CGRect, CGFloat, Int)] = []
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
}
