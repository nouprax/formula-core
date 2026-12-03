import CoreGraphics
import Foundation
import XCTest

@testable import FormulaCore

final class FormulaTests: XCTestCase {
    let math = Renderer(Options(tags: .ams, packages: ["noerrors", "cancel", "enclose"]))

    func testMetrics() throws {
        let f = try math.formula("x^2")
        XCTAssertGreaterThan(f.width, 0)
        XCTAssertGreaterThan(f.ascent, 0)
        XCTAssertLessThanOrEqual(f.start, f.end)
        XCTAssertEqual(f.alt, "x^2")
        XCTAssertFalse(f.colored)
        XCTAssertTrue(try math.formula("{\\color{red} y}").colored)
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
        XCTAssertThrowsError(try Tape(Data([0, 1, 2, 3]))) { e in
            XCTAssertEqual(e as? MathError, .tape)
        }
    }

    func testDocument() throws {
        let outcomes = math.document(
            [("\\eqref{e}", false), ("\\begin{equation}x\\label{e}\\end{equation}", true)], width: 30)
        XCTAssertEqual(outcomes.count, 2)
        XCTAssertEqual(Renderer.labels(outcomes), ["e": "1"])
        XCTAssertEqual(outcomes[0].formula?.links.first?.label, "e")
        XCTAssertEqual(outcomes[1].formula?.tags.first?.text, "(1)")
    }

    // Glyphs drawn by id, rules, borders, slant lines, contours, and theme overrides render cleanly.
    func testDrawAndTapePrimitives() throws {
        let f = try math.formula("\\int_0^1 \\boxed{\\xcancel{x}} + \\enclose{circle}{y}\\,dx", display: true)
        let outlines = try f.outlines()
        XCTAssertFalse(outlines.ids.isEmpty)
        XCTAssertNotNil(outlines.path(for: outlines.ids[0]))

        let size: CGFloat = 40
        let w = Int(ceil((f.end - min(f.start, 0)) * size)) + 8
        let h = Int(ceil((f.ascent + f.descent) * size)) + 8
        let ctx = CGContext(
            data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        // Bitmap contexts are y up: flip to the y-down space `draw` takes.
        ctx.translateBy(x: 0, y: CGFloat(h))
        ctx.scaleBy(x: 1, y: -1)
        f.draw(
            in: ctx, at: CGPoint(x: 4 - min(f.start, 0) * size, y: 4 + f.ascent * size), size: size,
            color: CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1))
        let bytes = ctx.data!.assumingMemoryBound(to: UInt8.self)
        var red = 0
        for i in 0..<(ctx.bytesPerRow * h / 4) where bytes[4 * i] > 128 && bytes[4 * i + 3] > 128 {
            red += 1
        }
        XCTAssertGreaterThan(red, 50)
        XCTAssertFalse(f.path(size: size).isEmpty)

        // Semantic ThemeSlot override maps \color{red} to custom green ink.
        let semantic = try math.formula("{\\color{red} x}")
        let tc = CGContext(
            data: nil, width: 64, height: 64, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        tc.translateBy(x: 0, y: 64)
        tc.scaleBy(x: 1, y: -1)
        semantic.draw(
            in: tc, at: CGPoint(x: 8, y: 44), size: 40,
            color: CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1),
            theme: [.tokenRed: CGColor(srgbRed: 0, green: 1, blue: 0, alpha: 1)])
        let tbytes = tc.data!.assumingMemoryBound(to: UInt8.self)
        var green = 0
        for i in 0..<(tc.bytesPerRow * 64 / 4)
        where tbytes[4 * i + 1] > 180 && tbytes[4 * i] < 40 && tbytes[4 * i + 3] > 180 {
            green += 1
        }
        XCTAssertGreaterThan(green, 20)
    }

    func testSession() throws {
        let session = math.session("\\frac{a+b}{c+d}", display: true)
        XCTAssertGreaterThan(session.bounds().width, 0)
        XCTAssertGreaterThan(session.bounds().ascent, 0)

        session.edit(start: 6, end: 7, text: "x_1")
        XCTAssertGreaterThanOrEqual(session.stats().frameHits, 2)

        let caret = session.caret(offset: 6, upstream: false)
        XCTAssertGreaterThan(caret.scale, 0)
        XCTAssertGreaterThan(caret.rect(at: CGPoint(x: 10, y: 40), size: 24).height, 0)

        let hit = session.hit(u: caret.u + 1000, v: caret.vBase + 4000)
        XCTAssertLessThanOrEqual(hit.offset, 20)

        let sel = session.selection(start: 6, end: 9)
        XCTAssertFalse(sel.isEmpty)
        XCTAssertGreaterThan(sel[0].rect(at: CGPoint(x: 10, y: 40), size: 24).width, 0)

        XCTAssertFalse(try session.path(size: 24).isEmpty)

        session.reset("x + y")
        XCTAssertGreaterThan(session.bounds().widthEm, 0)
    }
}
