// The sample app (macOS): samples/document.md through the Markdown-like
// host in a TextKit 2 text view, SwiftUI `Text` with a formula, and Core
// Graphics drawing. `swift run Sample` from samples/apple.

#if os(macOS)
    import AppKit
    import FormulaCore
    import Host
    import SwiftUI

    // tutorial:init
    let math = Renderer() // holds the options and the math font
    // end

    /// The document in an NSTextView with TextKit 2, re-laid out at its width.
    struct Page: NSViewRepresentable {
        let markdown: String

        final class Coordinator {
            var width: CGFloat = 0
        }

        func makeCoordinator() -> Coordinator { Coordinator() }

        func makeNSView(context: Context) -> NSScrollView {
            let scroll = NSTextView.scrollableTextView()
            let view = scroll.documentView as! NSTextView
            view.isEditable = false
            view.textContainerInset = NSSize(width: 16, height: 16)
            view.postsFrameChangedNotifications = true
            let last = context.coordinator
            NotificationCenter.default.addObserver(forName: NSView.frameDidChangeNotification, object: view, queue: .main) { _ in
                show(view, last)
            }
            show(view, last)
            return scroll
        }

        func updateNSView(_ scroll: NSScrollView, context: Context) {}

        func show(_ view: NSTextView, _ last: Coordinator) {
            let padding = view.textContainer?.lineFragmentPadding ?? 0
            let width = view.bounds.width - 2 * view.textContainerInset.width - 2 * padding
            // Lay it out again only when the width changes (not the height).
            guard width > 0, width != last.width else { return }
            last.width = width
            // tutorial:font
            // Optional: set the text in the formulas' face (Computer Modern),
            // as LaTeX does. Formulas look the same in any text font.
            let font = math.font(size: 18) as NSFont
            // end
            let text = render(markdown, style: Style(font: font, color: .labelColor), width: width)
            view.textStorage?.setAttributedString(text)
        }
    }

    /// A formula drawn with Core Graphics.
    final class Drawing: NSView {
        override var isFlipped: Bool { true }

        override func draw(_ dirtyRect: NSRect) {
            guard let ctx = NSGraphicsContext.current?.cgContext else { return }
            // tutorial:draw
            let f = try! math.formula("\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", display: true)
            f.draw(in: ctx, at: CGPoint(x: 16, y: 64), size: 32, color: NSColor.labelColor.cgColor)
            // end
        }
    }

    struct Canvas: NSViewRepresentable {
        func makeNSView(context: Context) -> Drawing { Drawing() }
        func updateNSView(_ view: Drawing, context: Context) {}
    }

    @main
    struct Sample: App {
        let markdown = (try? String(contentsOf: Sample.document, encoding: .utf8)) ?? ""

        static var document: URL {
            URL(fileURLWithPath: #filePath).deletingLastPathComponent()
                .appendingPathComponent("../../../document.md").standardized
        }

        var body: some Scene {
            WindowGroup("formula-core") {
                VStack(alignment: .leading, spacing: 12) {
                    Page(markdown: markdown)
                    // tutorial:text
                    Text("SwiftUI: the area is ") + (try! math.text("\\pi r^2", size: 17)) + Text(".")
                    // end
                    Canvas().frame(height: 100)
                }
                .padding(.bottom)
                .frame(minWidth: 480, minHeight: 640)
            }
        }
    }
#else
    @main
    enum Sample {
        static func main() {}
    }
#endif
