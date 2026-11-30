// A tiny stand-in for "your Markdown renderer": it knows paragraphs,
// `# headings`, `*emphasis*`, `[links](url)`, `$…$` and `$$…$$`, and builds
// an NSAttributedString with formula-core's attachments, as a real host
// would at its math nodes. It is sample code, not part of the package.

import CoreGraphics
import Foundation
import FormulaCore

#if canImport(UIKit)
    import UIKit
    public typealias HostFont = UIFont
    public typealias HostColor = UIColor
#elseif canImport(AppKit)
    import AppKit
    public typealias HostFont = NSFont
    public typealias HostColor = NSColor
#endif

/// A block of the document.
public enum Block: Equatable {
    case heading(String)
    case paragraph(String)
    case display(String)
}

/// A piece of a line of text.
public indirect enum Inline: Equatable {
    case text(String)
    case math(String)
    case emphasis([Inline])
    case link(String, [Inline])
}

/// Splits a document into blocks: headings, paragraphs and displays.
public func parse(_ markdown: String) -> [Block] {
    var blocks: [Block] = []
    var paragraph: [String] = []
    func flush() {
        if !paragraph.isEmpty { blocks.append(.paragraph(paragraph.joined(separator: " "))) }
        paragraph = []
    }
    let lines = markdown.components(separatedBy: "\n")
    var i = 0
    while i < lines.count {
        let line = lines[i].trimmingCharacters(in: .whitespaces)
        if line == "$$" {
            flush()
            var body: [String] = []
            i += 1
            while i < lines.count, lines[i].trimmingCharacters(in: .whitespaces) != "$$" {
                body.append(lines[i])
                i += 1
            }
            blocks.append(.display(body.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)))
        } else if line.hasPrefix("# ") {
            flush()
            blocks.append(.heading(String(line.dropFirst(2))))
        } else if line.isEmpty {
            flush()
        } else {
            paragraph.append(line)
        }
        i += 1
    }
    flush()
    return blocks
}

/// The pieces of a line of text: text, math, emphasis and links.
public func inlines(_ text: String) -> [Inline] {
    var out: [Inline] = []
    var rest = Substring(text)
    var plain = ""
    func flush() {
        if !plain.isEmpty { out.append(.text(plain)) }
        plain = ""
    }
    while let c = rest.first {
        if c == "$", let close = rest.dropFirst().firstIndex(of: "$") {
            flush()
            out.append(.math(String(rest[rest.index(after: rest.startIndex)..<close])))
            rest = rest[rest.index(after: close)...]
        } else if c == "*", let close = rest.dropFirst().firstIndex(of: "*") {
            flush()
            out.append(.emphasis(inlines(String(rest[rest.index(after: rest.startIndex)..<close]))))
            rest = rest[rest.index(after: close)...]
        } else if c == "[", let mid = rest.range(of: "]("), let close = rest[mid.upperBound...].firstIndex(of: ")") {
            flush()
            let label = String(rest[rest.index(after: rest.startIndex)..<mid.lowerBound])
            out.append(.link(String(rest[mid.upperBound..<close]), inlines(label)))
            rest = rest[rest.index(after: close)...]
        } else {
            plain.append(c)
            rest = rest.dropFirst()
        }
    }
    flush()
    return out
}

/// Every formula of the blocks, in order, as `Renderer.document` takes them.
func formulas(_ blocks: [Block]) -> [(latex: String, display: Bool)] {
    var out: [(latex: String, display: Bool)] = []
    func walk(_ pieces: [Inline]) {
        for p in pieces {
            switch p {
            case let .math(latex): out.append((latex, false))
            case let .emphasis(children), let .link(_, children): walk(children)
            case .text: break
            }
        }
    }
    for b in blocks {
        switch b {
        case let .display(latex): out.append((latex, true))
        case let .heading(text), let .paragraph(text): walk(inlines(text))
        }
    }
    return out
}

/// How the host sets its text.
public struct Style {
    public var font: HostFont
    /// The text's color; formulas take it too, unless they set their own.
    public var color: HostColor
    /// The formulas' color, if not the text's (the snapshot tests hide the
    /// text and keep the formulas).
    public var math: HostColor?

    public init(font: HostFont, color: HostColor, math: HostColor? = nil) {
        self.font = font
        self.color = color
        self.math = math
    }
}

/// The document as attributed text, `width` points wide (the text
/// container's width less its padding), for displays.
public func render(_ markdown: String, style: Style, width: CGFloat) -> NSAttributedString {
    let size = style.font.pointSize
    // tutorial:document
    let math = Renderer(Options(tags: .ams, packages: ["noerrors"]))
    let blocks = parse(markdown)
    // Lay the page's formulas out together, so that numbers continue and
    // \eqref finds every \label; in-line formulas then know those labels.
    let outcomes = math.document(formulas(blocks), width: width / size)
    let inline = math.extend(Renderer.labels(outcomes))
    // end
    var next = 0
    let out = NSMutableAttributedString()
    let paragraph = NSMutableParagraphStyle()
    paragraph.paragraphSpacing = size * 0.75
    paragraph.baseWritingDirection = .natural
    func text(_ pieces: [Inline], _ font: HostFont, _ extra: [NSAttributedString.Key: Any] = [:]) -> NSAttributedString {
        let s = NSMutableAttributedString()
        var attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: style.color, .paragraphStyle: paragraph]
        attributes.merge(extra) { _, new in new }
        for p in pieces {
            switch p {
            case let .text(t):
                s.append(NSAttributedString(string: t, attributes: attributes))
            case let .emphasis(children):
                s.append(text(children, font, extra.merging([.obliqueness: 0.2]) { _, new in new }))
            case let .link(href, children):
                s.append(text(children, font, extra.merging([.link: URL(string: href) ?? href]) { _, new in new }))
            case let .math(latex):
                let piece = formula(inline, latex, outcomes[next], font: font, color: style.math ?? style.color)
                let m = NSMutableAttributedString(attributedString: piece)
                m.addAttributes(attributes.filter { $0.key != .font }, range: NSRange(location: 0, length: m.length))
                s.append(m)
                next += 1
            }
        }
        return s
    }
    for (i, b) in blocks.enumerated() {
        let end = i == blocks.count - 1 ? "" : "\n"
        switch b {
        case let .heading(t):
            out.append(text(inlines(t), style.font.withSize(size * 1.6)))
            out.append(NSAttributedString(string: end, attributes: [.font: style.font, .paragraphStyle: paragraph]))
        case let .paragraph(t):
            out.append(text(inlines(t), style.font))
            out.append(NSAttributedString(string: end, attributes: [.font: style.font, .paragraphStyle: paragraph]))
        case let .display(latex):
            let outcome = outcomes[next]
            next += 1
            // tutorial:display
            if let f = outcome.formula {
                out.append(try! math.display(latex, font: style.font, width: width, color: style.math ?? style.color, formula: f))
            } else {
                out.append(NSAttributedString(string: latex + "\n", attributes: [.font: style.font, .foregroundColor: HostColor.red]))
            }
            // end
        }
    }
    return out
}

/// An in-line formula: wrapped at TeX's break points, or the host's fallback.
func formula(_ math: Renderer, _ latex: String, _ outcome: Outcome, font: HostFont, color: HostColor) -> NSAttributedString {
    // tutorial:inline
    if outcome.error == nil, let s = try? math.inline(latex, font: font, color: color) { return s }
    // With noerrors the formula shows its source, red on yellow, as one box;
    // without a formula at all, the host shows the source as code.
    if let f = outcome.formula, let s = try? math.inline(latex, font: font, color: color, formula: f) { return s }
    return NSAttributedString(string: "$\(latex)$", attributes: [.font: font, .foregroundColor: HostColor.red])
    // end
}
