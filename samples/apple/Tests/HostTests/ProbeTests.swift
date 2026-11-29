// Temporary: measures how TextKit 2 treats kerns and attachments at breaks.
import AppKit
import XCTest

final class ProbeTests: XCTestCase {
    let font = NSFont.systemFont(ofSize: 20)

    func s(_ t: String, _ kern: CGFloat? = nil) -> NSAttributedString {
        var a: [NSAttributedString.Key: Any] = [.font: font]
        if let k = kern { a[.kern] = k }
        return NSAttributedString(string: t, attributes: a)
    }

    func att(_ w: CGFloat, _ kern: CGFloat? = nil) -> NSAttributedString {
        let t = NSTextAttachment(data: nil, ofType: nil)
        t.bounds = CGRect(x: 0, y: 0, width: w, height: 0)
        t.image = NSImage(size: NSSize(width: max(w, 1), height: 1))
        let m = NSMutableAttributedString(attachment: t)
        m.addAttribute(.font, value: font, range: NSRange(location: 0, length: m.length))
        if let k = kern { m.addAttribute(.kern, value: k, range: NSRange(location: 0, length: m.length)) }
        return m
    }

    func report(_ name: String, _ parts: [NSAttributedString], width: CGFloat) {
        let text = NSMutableAttributedString()
        parts.forEach { text.append($0) }
        let layout = Layout(text, width: width)
        var out = "probe \(name) w=\(width):"
        layout.manager.enumerateTextLayoutFragments(from: layout.manager.documentRange.location, options: [.ensuresLayout]) { f in
            for line in f.textLineFragments {
                let r = line.characterRange
                out += " |"
                for i in r.location..<(r.location + r.length) {
                    let c = (text.string as NSString).character(at: i)
                    let x = line.locationForCharacter(at: i).x
                    out += String(format: " %04X@%.1f", c, x)
                }
                out += String(format: " end@%.1f", line.typographicBounds.width)
            }
            return true
        }
        print(out)
    }

    func testProbe() {
        let space = s(" ").size().width
        let ccaa = s("cc aa").size().width
        print("probe space=\(space) ccaa=\(ccaa)")
        let j = "\u{2060}"
        let configs: [(String, [NSAttributedString])] = [
            ("spaceneg", [s("cc aa"), s(" ", -space - 10), s("bb")]),
            ("spacezero", [s("cc aa"), s(" ", -space), s("bb")]),
            ("attkern", [s("cc aa"), att(20, -20), s(" "), s("bb")]),
            ("attkernhalf", [s("cc aa"), att(20, -10), s(" "), s("bb")]),
            ("joinerkern", [s("cc aa"), s(j), att(20), s(j, -20), s(" "), s("bb")]),
            ("joinerneg", [s("cc aa"), s(j, -20), s("bb")]),
            ("letterkern", [s("cc a"), s("a", -20), att(20), s(" "), s("bb")]),
            ("lettpos", [s("cc a"), s("a", 20), s(" "), s("bb")]),
            ("plainatt", [s("cc aa"), att(20), s(" "), s("bb")]),
            ("shy", [s("cc aa"), s("\u{00AD}"), s("bb")]),
            ("shykern", [s("cc a"), s("a", 10), s("\u{00AD}"), s("bb")]),
        ]
        for (name, parts) in configs {
            report(name, parts, width: 1000)
            report(name, parts, width: ccaa + 10)
        }
    }
}
