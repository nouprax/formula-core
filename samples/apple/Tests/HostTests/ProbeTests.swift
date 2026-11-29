// Temporary: whether TextKit 2 asks an attachment's bounds at its place in the line.
import AppKit
import XCTest

final class Spy: NSTextAttachment {
    let tag: Int
    let grow: Bool
    init(_ tag: Int, grow: Bool) {
        self.tag = tag
        self.grow = grow
        super.init(data: nil, ofType: nil)
        image = NSImage(size: NSSize(width: 20, height: 10))
    }
    required init?(coder: NSCoder) { nil }
    override func attachmentBounds(
        for attributes: [NSAttributedString.Key: Any], location: NSTextLocation, textContainer: NSTextContainer?,
        proposedLineFragment: CGRect, position: CGPoint
    ) -> CGRect {
        let w: CGFloat = grow && position.x + 40 > proposedLineFragment.maxX ? 40 : 20
        print("probe call \(grow ? "grow" : "spy") \(tag) pos=\(position) line=\(proposedLineFragment) -> \(w)")
        return CGRect(x: 0, y: 0, width: w, height: 10)
    }
}

final class ProbeTests: XCTestCase {
    func testProbe() {
        let font = NSFont.systemFont(ofSize: 20)
        for grow in [false, true] {
            let text = NSMutableAttributedString()
            for i in 0..<8 {
                text.append(NSAttributedString(string: "word ", attributes: [.font: font]))
                let a = NSMutableAttributedString(attachment: Spy(i, grow: grow))
                a.addAttribute(.font, value: font, range: NSRange(location: 0, length: a.length))
                text.append(a)
                text.append(NSAttributedString(string: " ", attributes: [.font: font]))
            }
            let layout = Layout(text, width: 200)
            var out = "probe result \(grow):"
            layout.manager.enumerateTextLayoutFragments(from: layout.manager.documentRange.location, options: [.ensuresLayout]) { f in
                for line in f.textLineFragments {
                    out += String(format: " | %d+%d end@%.1f", line.characterRange.location, line.characterRange.length, line.typographicBounds.width)
                }
                for k in 0..<text.length where (text.string as NSString).character(at: k) == 0xFFFC {
                    if let loc = layout.storage.location(f.rangeInElement.location, offsetBy: k) {
                        out += String(format: " [%d: %.1f-%.1f y%.0f]", k, f.frameForTextAttachment(at: loc).minX, f.frameForTextAttachment(at: loc).maxX, f.frameForTextAttachment(at: loc).minY)
                    }
                }
                return true
            }
            print(out)
        }
    }
}
