// Pixels, with a tolerance for anti-aliasing: what formula-core draws, and
// where TextKit 2 put it. The text itself is drawn clear: its glyphs come
// from the system's rasterizer, while the formulas are drawn by
// formula-core. The goldens are per OS (the runner pins its version);
// FORMULA_CORE_UPDATE_SNAPSHOTS=1 rewrites them, and a missing one is
// written and printed (base64) to the log, and fails.

#if os(macOS)
    import AppKit
    import FormulaCore
    import Host
    import XCTest

    final class SnapshotTests: XCTestCase {
        func testLight() throws {
            try snapshot("light", NSAppearance(named: .aqua)!)
        }

        func testDark() throws {
            try snapshot("dark", NSAppearance(named: .darkAqua)!)
        }

        private func snapshot(_ scheme: String, _ appearance: NSAppearance) throws {
            let width: CGFloat = 600
            let view = NSTextView(usingTextLayoutManager: true)
            view.frame = CGRect(x: 0, y: 0, width: width + 32, height: 100)
            view.textContainerInset = NSSize(width: 16, height: 16)
            view.textContainer?.lineFragmentPadding = 0
            view.isEditable = false
            view.appearance = appearance
            let window = NSWindow(
                contentRect: view.frame, styleMask: [.borderless], backing: .buffered, defer: false)
            window.appearance = appearance
            window.contentView = view
            var text = NSAttributedString()
            appearance.performAsCurrentDrawingAppearance {
                text = render(markdown, style: Style(font: face(18), color: .clear, math: .labelColor), width: width)
            }
            view.textStorage?.setAttributedString(text)
            let manager = view.textLayoutManager!
            manager.ensureLayout(for: manager.documentRange)
            let height = manager.usageBoundsForTextContainer.height + 32
            window.setContentSize(NSSize(width: width + 32, height: ceil(height)))
            view.frame = CGRect(x: 0, y: 0, width: width + 32, height: ceil(height))
            manager.textViewportLayoutController.layoutViewport()
            view.layoutSubtreeIfNeeded()
            let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds)!
            view.cacheDisplay(in: view.bounds, to: rep)
            try compare(rep, "document-macos-\(scheme).png")
        }

        private func compare(_ rep: NSBitmapImageRep, _ name: String) throws {
            let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
                .appendingPathComponent("golden").appendingPathComponent(name)
            let png = rep.representation(using: .png, properties: [:])!
            let update = ProcessInfo.processInfo.environment["FORMULA_CORE_UPDATE_SNAPSHOTS"] != nil
            guard !update, let data = try? Data(contentsOf: url), let golden = NSBitmapImageRep(data: data) else {
                try png.write(to: url)
                print("golden \(name) begin\n\(png.base64EncodedString())\ngolden \(name) end")
                if !update { XCTFail("\(name): no golden; wrote it (and printed it above)") }
                return
            }
            XCTAssertEqual(golden.pixelsWide, rep.pixelsWide, name)
            XCTAssertEqual(golden.pixelsHigh, rep.pixelsHigh, name)
            guard golden.pixelsWide == rep.pixelsWide, golden.pixelsHigh == rep.pixelsHigh else {
                print("golden \(name) actual begin\n\(png.base64EncodedString())\ngolden \(name) actual end")
                return
            }
            var different = 0
            for y in 0..<rep.pixelsHigh {
                for x in 0..<rep.pixelsWide {
                    let a = rep.colorAt(x: x, y: y)!.usingColorSpace(.sRGB)!
                    let b = golden.colorAt(x: x, y: y)!.usingColorSpace(.sRGB)!
                    let d = max(
                        abs(a.redComponent - b.redComponent), abs(a.greenComponent - b.greenComponent),
                        abs(a.blueComponent - b.blueComponent), abs(a.alphaComponent - b.alphaComponent))
                    if d > 0.2 { different += 1 }
                }
            }
            let ratio = Double(different) / Double(rep.pixelsWide * rep.pixelsHigh)
            if ratio > 0.002 {
                print("golden \(name) actual begin\n\(png.base64EncodedString())\ngolden \(name) actual end")
            }
            XCTAssertLessThanOrEqual(ratio, 0.002, "\(name): \(different) pixels differ")
        }
    }
#endif
