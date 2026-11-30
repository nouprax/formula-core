# Math in your text on iOS and macOS

This tutorial puts TeX formulas into text that your own code lays out: a
Markdown renderer, a chat view, an editor preview. formula-core lays the
formula out and hands you `NSTextAttachment`s that sit in your attributed
text as TextKit lays it out. They sit on the baseline, at the text's size
and color, and the text wraps between them where TeX would break a line.

Every snippet below is quoted from the sample,
[`samples/apple`](../../samples/apple), which renders
[`samples/document.md`](../../samples/document.md) and is the package's
integration test. To run it, on macOS:

```sh
platforms/apple/build.sh          # the Rust library as an XCFramework, and the bindings
cd samples/apple && swift run Sample
```

The package is the repository itself (`Package.swift` at its root), product
`FormulaCore`, for iOS 16 and macOS 14.

## Load it once

```swift samples/apple/Sources/Sample/App.swift#init
let math = Renderer() // holds the options and the math font
```

`Renderer` holds options (`tags`, `labels`, `packages`, `overflow`, …,
MathJax 4's names) and the math font, made from its bytes, and nothing
else. The same input always gives the same output, so you can make one per
document, or one per set of options.

Lengths are in em of the surrounding text. As in TeX, 1 em of a formula is
1 em of its text, so a formula follows the font you pass in, Dynamic Type
included. The text font does not matter; the sample sets its text in the
formulas' own face, which is optional:

```swift samples/apple/Sources/Sample/App.swift#font
// Optional: set the text in the formulas' face (Computer Modern),
// as LaTeX does. Formulas look the same in any text font.
let font = math.font(size: 18) as NSFont
```

## In-line formulas in your text

At an in-line math node, append `math.inline(latex, font:)`. It returns an
`NSAttributedString` with one attachment per piece TeX may break between,
joined by spaces that TextKit drops at a line end, so a long formula wraps
with the paragraph:

```swift samples/apple/Sources/Host/Host.swift#inline
if outcome.error == nil, let s = try? math.inline(latex, font: font, color: color) { return s }
// With noerrors the formula shows its source, red on yellow, as one box;
// without a formula at all, the host shows the source as code.
if let f = outcome.formula, let s = try? math.inline(latex, font: font, color: color, formula: f) { return s }
return NSAttributedString(string: "$\(latex)$", attributes: [.font: font, .foregroundColor: HostColor.red])
```

Each attachment's bounds are the formula's box, so TextKit puts it on the
baseline and makes room for its height. TextKit 2 draws it with a view,
as vectors and unclipped, so an italic letter's ink may overhang the box.
Glyphs are drawn by id with Core Text. Parts without a color of their own
take `color`, which defaults to the label color and follows dark mode.

A `\*` (a discretionary times) shows `×` only where the line breaks after
it. The attachment's view checks its line in TextKit 2's layout and draws
the `×` after the piece when the line ends there. The piece is followed by
a soft hyphen, stretched as wide as the `×` and clear, so that TextKit
leaves room for the `×` where it breaks the line there, and only there.

## Displays, numbers and references

A displayed formula takes the width of your text container. Pass the
page's formulas to `document`, in order, so that equation numbers continue
and `\eqref` sees every `\label`, even a later one; in-line formulas get
those labels through `extend`:

```swift samples/apple/Sources/Host/Host.swift#document
let math = Renderer(Options(tags: .ams, packages: ["noerrors"]))
let blocks = parse(markdown)
// Lay the page's formulas out together, so that numbers continue and
// \eqref finds every \label; in-line formulas then know those labels.
let outcomes = math.document(formulas(blocks), width: width / size)
let inline = math.extend(Renderer.labels(outcomes))
```

Then use each display as `document` laid it out. `display` returns a
paragraph of its own: centered, or, when numbered, as wide as the
container from the start of the line:

```swift samples/apple/Sources/Host/Host.swift#display
if let f = outcome.formula {
    out.append(try! math.display(latex, font: style.font, width: width, color: style.math ?? style.color, formula: f))
} else {
    out.append(NSAttributedString(string: latex + "\n", attributes: [.font: style.font, .foregroundColor: HostColor.red]))
}
```

## SwiftUI

`text(latex, size:)` gives a SwiftUI `Text` to concatenate with your own.
It takes the text's foreground style:

```swift samples/apple/Sources/Sample/App.swift#text
Text("SwiftUI: the area is ") + (try! math.text("\\pi r^2", size: 17)) + Text(".")
```

SwiftUI's `Text` takes no glyph ids, so these glyphs are drawn as their
outlines. A `Text` cannot show something only where its line breaks, so
it does not break at a `\*`.

## Core Graphics and Core Text

A `Formula` draws itself in a context whose y axis points down (UIKit,
SwiftUI, a flipped `NSView`), its baseline origin at a point, `size`
points to the em:

```swift samples/apple/Sources/Sample/App.swift#draw
let f = try! math.formula("\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", display: true)
f.draw(in: ctx, at: CGPoint(x: 16, y: 64), size: 32, color: NSColor.labelColor.cgColor)
```

Core Text hosts get the same attributed string. Each attachment character
carries a run delegate with the formula's metrics, and its `Formula`
under the `.formula` key, to draw where Core Text puts the run.

## What you get from a formula

`math.formula(latex, display:, width:)` returns a `Formula` with:

- `width` (the advance), `ascent` and `descent`, in em;
- the ink's `start` and `end` (italic letters can overhang the advance);
- `alt`, a description for accessibility;
- `tags` and `links`;
- `draw(in:at:size:color:)` and `path(size:)`.
