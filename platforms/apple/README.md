# iOS / macOS

Bindings: UniFFI-generated Swift (`scripts/gen-bindings.sh`).

Build (on macOS; not yet automated):

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim aarch64-apple-darwin x86_64-apple-darwin
```

```bash
for t in aarch64-apple-ios aarch64-apple-ios-sim aarch64-apple-darwin; do cargo build -p formula-core-uniffi --release --target $t; done
```

Package the static libraries plus `bindings/swift/*FFI.h` and the modulemap as
an XCFramework with `xcodebuild -create-xcframework`, then ship it with the
generated Swift file in a Swift package.

`MathRenderer(options:)` holds the options; its `formula(latex:style:)`,
`formulaRecover`, `segments` and `document` return `Formula` objects
whose `packed()` is the packed form of
[docs/ir.md](../../docs/ir.md#packed-form) (glyph runs ready for
`CTFontDrawGlyphs`) as one `Data`, with `metrics()` and `altText()`.

Renderer plan:

* Load the bundled math font (`bundledFontData()`) with
  `CTFontManagerCreateFontDescriptorFromData`.
* Draw `Glyph` items with `CTFontDrawGlyphs` (batch consecutive glyphs of the
  same scale); draw `Rule` items with `CGContext.fill`. Flip `y` if drawing in
  a bottom-up CoreGraphics context.
* Inline in text with an `NSTextAttachment` whose bounds use `ascent`/`descent`;
  SwiftUI via `Canvas`.

Line breaking: pass `RenderOptions(style:maxWidth:overflow:)` with the view
width in em for displayed formulas. For in-line formulas use
`renderLatexSegments` and add one `NSTextAttachment` per segment, so
TextKit can wrap between them. Separate them with a space sized to
`glueAfter` em (e.g. with the `.kern` attribute): TextKit keeps it within a
line and drops it at a line end. A segment's `preBreak` (from `\*`), if any,
is drawn at the end of the line when the line breaks after it.

Equation numbers: set `tags` (and `tagSide`, `equationCounter`, `labels`) in
`RenderOptions`. A numbered display is as wide as `maxWidth`: draw it at the
start of the line instead of centering it. Its `tags` give each number's
position and label; make each of its `links` (`\ref`, `\eqref`) a link over
that area (e.g. an `.link` attribute or a SwiftUI `Link`). For a whole
document use `renderDocument`, which continues the numbering and resolves
references, even to later equations.

Errors: with `"noerrors"` in `RenderOptions.packages`, `renderLatexRecover`
returns a `RecoveredFormula` whose `list` shows a formula with an error as
its source (red on yellow) and whose `error` is the `MathError`; in a
document such a formula is `DocumentFormula.recovered(list:message:)`.
