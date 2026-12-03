import CoreGraphics
import FormulaCore
import Host
import XCTest

#if canImport(UIKit)
    import UIKit
#elseif canImport(AppKit)
    import AppKit
#endif

// Geometry, exact: every formula sits on its line's baseline, its box is
// the core's metrics times the font size, and lines wrap only between
// pieces. Each test runs in TextKit 2 and in TextKit 1.
final class GeometryTests: XCTestCase {
    let size: CGFloat = 18

    func testBoxesSitOnTheBaseline() {
        for engine in engines {
            for width: CGFloat in [600, 430, 310] {
                let text = render(markdown, style: Style(font: face(size), color: .black), width: width)
                let boxes = engine.init(text, width: width).boxes()
                XCTAssertGreaterThan(boxes.count, 40, "at \(width) in \(engine)")
                var wrapped = false
                for (i, b) in boxes.enumerated() {
                    let f = b.formula
                    let what = "\(f.alt) at \(width) in \(engine)"
                    // The em of the text around it: a heading's is larger.
                    let em = b.size
                    XCTAssertGreaterThan(em, 0, what)
                    XCTAssertEqual(b.frame.width, f.width * em, accuracy: 0.01, what)
                    XCTAssertEqual(b.frame.height, (f.ascent + f.descent) * em, accuracy: 0.01, what)
                    XCTAssertEqual(b.frame.maxY - f.descent * em, b.baseline, accuracy: 0.5, what)
                    if i > 0, boxes[i - 1].formula.alt == f.alt, boxes[i - 1].line != b.line { wrapped = true }
                }
                if width < 400 { XCTAssertTrue(wrapped, "a long formula wraps at \(width) in \(engine)") }
            }
        }
    }

    // Pieces joined without a break (penalty 10000) stay on one line, and
    // on one line the gap between pieces is their glue.
    func testPiecesWrapOnlyAtBreaks() throws {
        let math = Renderer()
        let latex = "f(x) = a_0 + a_1 x + a_2 x^2 + a_3 x^3 + a_4 x^4 + a_5 x^5"
        let pieces = try math.pieces(latex)
        let text = NSMutableAttributedString(string: "Text before ")
        text.append(try math.inline(latex, font: face(size), color: .black))
        text.append(NSAttributedString(string: ", and text after."))
        for engine in engines {
            for width: CGFloat in [500, 300, 200, 120] {
                let boxes = engine.init(text, width: width).boxes()
                XCTAssertEqual(boxes.count, pieces.count)
                for i in 1..<boxes.count where boxes[i].line == boxes[i - 1].line {
                    let gap = boxes[i].frame.minX - boxes[i - 1].frame.maxX
                    XCTAssertEqual(gap, pieces[i - 1].glue * size, accuracy: 0.05, "gap after piece \(i - 1) at \(width) in \(engine)")
                }
                for i in 1..<boxes.count where pieces[i - 1].penalty >= 10000 {
                    XCTAssertEqual(boxes[i].line, boxes[i - 1].line, "piece \(i) wrapped at \(width) in \(engine)")
                }
            }
        }
    }

    // Where a line breaks at a \*, its × fits in the line.
    func testDiscretionaryFits() throws {
        let math = Renderer()
        let latex = "(a + b)\\*(c + d)\\*(e + f)\\*(g + h)\\*(i + j)\\*(k + l)"
        let pieces = try math.pieces(latex)
        let text = NSMutableAttributedString(string: "A discretionary times shows at a break: ")
        text.append(try math.inline(latex, font: face(size), color: .black))
        for engine in engines {
            var broke = 0
            for width in stride(from: CGFloat(420), through: 120, by: -7) {
                let boxes = engine.init(text, width: width).boxes()
                XCTAssertEqual(boxes.count, pieces.count)
                for i in 0..<(boxes.count - 1) where boxes[i + 1].line != boxes[i].line {
                    guard let mark = pieces[i].discretionary else { continue }
                    broke += 1
                    XCTAssertLessThanOrEqual(boxes[i].frame.maxX + mark.width * size, width + 0.5, "× of piece \(i) at \(width) in \(engine)")
                }
                for i in 1..<boxes.count where boxes[i].line == boxes[i - 1].line {
                    let gap = boxes[i].frame.minX - boxes[i - 1].frame.maxX
                    XCTAssertEqual(gap, pieces[i - 1].glue * size, accuracy: 0.05, "gap after piece \(i - 1) at \(width) in \(engine)")
                }
            }
            XCTAssertGreaterThan(broke, 0, "\(engine)")
        }
    }

    // Negative glue between pieces (an explicit kern at a break) still
    // pulls the next piece back on one line.
    func testNegativeGlue() throws {
        let math = Renderer()
        let latex = "a\\allowbreak\\kern-0.2em b"
        let pieces = try math.pieces(latex)
        let i = try XCTUnwrap(pieces.firstIndex { $0.glue < 0 })
        let text = try math.inline(latex, font: face(size), color: .black)
        for engine in engines {
            let boxes = engine.init(text, width: 500).boxes()
            XCTAssertEqual(boxes.count, pieces.count, "\(engine)")
            let advance = boxes[i + 1].frame.minX - boxes[i].frame.minX
            XCTAssertEqual(advance, (pieces[i].formula.width + pieces[i].glue) * size, accuracy: 0.05, "\(engine)")
        }
    }

    // In right-to-left text a formula still reads left to right.
    func testRightToLeft() throws {
        let math = Renderer()
        let style = NSMutableParagraphStyle()
        style.baseWritingDirection = .rightToLeft
        let text = NSMutableAttributedString(string: "הנוסחה ", attributes: [.paragraphStyle: style])
        text.append(try math.inline("a + b = c", font: face(size), color: .black))
        text.append(NSAttributedString(string: " באמצע", attributes: [.paragraphStyle: style]))
        text.addAttribute(.paragraphStyle, value: style, range: NSRange(location: 0, length: text.length))
        for engine in engines {
            let xs = engine.init(text, width: 500).boxes().map(\.frame.minX)
            XCTAssertEqual(xs.count, 3, "\(engine)")
            XCTAssertEqual(xs, xs.sorted(), "\(engine)")
        }
    }

    // A final \\ breaks the text after the formula.
    func testFinalBreak() throws {
        let math = Renderer()
        let text = NSMutableAttributedString(string: "one ")
        text.append(try math.inline("z = 3 \\\\", font: face(size), color: .black))
        text.append(NSAttributedString(string: "two"))
        for engine in engines {
            XCTAssertEqual(engine.init(text, width: 500).lines(), 2, "\(engine)")
        }
    }

    // Incremental Session caret and selection rects align with y-down screen geometry.
    func testSessionCaretAndSelectionGeometry() throws {
        let session = Renderer().session("\\frac{a+b}{c+d}", display: true)
        let origin = CGPoint(x: 20, y: 60)
        let caret = session.caret(offset: 6, upstream: false)
        let caretRect = caret.rect(at: origin, size: size)
        XCTAssertGreaterThan(caretRect.height, 0)
        let hit = session.hit(at: CGPoint(x: caretRect.midX, y: caretRect.midY), origin: origin, size: size)
        XCTAssertEqual(hit.offset, 6)
        session.edit(start: 6, end: 7, text: "x_1")
        XCTAssertFalse(session.selection(start: 6, end: 9).isEmpty)
    }
}
