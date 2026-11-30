import CoreGraphics
import XCTest

@testable import FormulaCore

final class FormulaTests: XCTestCase {
    let math = Renderer(Options(tags: .ams, packages: ["noerrors"]))

    func testMetrics() throws {
        let f = try math.formula("x^2")
        XCTAssertGreaterThan(f.width, 0)
        XCTAssertGreaterThan(f.ascent, 0)
        XCTAssertLessThanOrEqual(f.start, f.end)
        XCTAssertEqual(f.alt, "x^2")
    }

    func testPieces() throws {
        let pieces = try math.pieces("a + b = c")
        XCTAssertEqual(pieces.count, 3)
        XCTAssertEqual(pieces[0].penalty, 700)
        XCTAssertEqual(pieces[1].penalty, 500)
        XCTAssertGreaterThan(pieces[0].glue, 0)
        XCTAssertNotNil(try math.pieces("a\\*b")[0].discretionary)
    }

    func testErrors() throws {
        XCTAssertThrowsError(try Renderer().formula("\\frac{a}")) { e in
            guard case .parse = e as? MathError else { return XCTFail("\(e)") }
        }
        let o = try math.recover("\\frac{a}")
        XCTAssertNotNil(o.formula)
        XCTAssertNotNil(o.error)
        XCTAssertTrue(o.formula!.colored)
    }

    func testDocument() throws {
        let outcomes = math.document(
            [("\\eqref{e}", false), ("\\begin{equation}x\\label{e}\\end{equation}", true)], width: 30)
        XCTAssertEqual(outcomes.count, 2)
        XCTAssertEqual(Renderer.labels(outcomes), ["e": "1"])
        XCTAssertEqual(outcomes[0].formula?.links.first?.label, "e")
        XCTAssertEqual(outcomes[1].formula?.tags.first?.text, "(1)")
    }

    // Glyphs drawn by id land inside the formula's box, in the given color.
    func testDraw() throws {
        let f = try math.formula("\\int_0^1 x\\,dx", display: true)
        let size: CGFloat = 40
        let w = Int(ceil((f.end - min(f.start, 0)) * size)) + 4
        let h = Int(ceil((f.ascent + f.descent) * size)) + 4
        let ctx = CGContext(
            data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        // Bitmap contexts are y up: flip to the y-down space `draw` takes.
        ctx.translateBy(x: 0, y: CGFloat(h))
        ctx.scaleBy(x: 1, y: -1)
        f.draw(in: ctx, at: CGPoint(x: 2 - min(f.start, 0) * size, y: 2 + f.ascent * size), size: size,
               color: CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1))
        let bytes = ctx.data!.assumingMemoryBound(to: UInt8.self)
        var red = 0
        for i in 0..<(ctx.bytesPerRow * h / 4) where bytes[4 * i] > 128 && bytes[4 * i + 3] > 128 {
            red += 1
        }
        XCTAssertGreaterThan(red, 50)
        XCTAssertFalse(f.path(size: size).isEmpty)
    }
}
