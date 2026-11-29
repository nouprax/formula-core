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

`Renderer(options:)` holds the options; its `formula(latex:style:)`,
`recover(latex:style:)`, `segments(latex:)` and `document(formulas:)` return
`Formula` objects whose `packed()` is the packed form of
[docs/ir.md](../../docs/ir.md#packed-form) (glyph runs ready for
`CTFontDrawGlyphs`) as one `Data`, with `metrics()` (`width`, `ascent`,
`descent`, and the ink's `left` and `right`) and `alt()`.

Renderer plan:

* Load the bundled math font (`font()`) with
  `CTFontManagerCreateFontDescriptorFromData`; `metrics()` gives its
  vertical metrics.
* Draw glyph runs with `CTFontDrawGlyphs`; draw rules with `CGContext.fill`.
  Flip `y` if drawing in a bottom-up CoreGraphics context.
* Inline in text with an `NSTextAttachment` whose bounds use `ascent`/`descent`;
  SwiftUI via `Canvas`.

Line breaking: pass `Options(width:overflow:...)` with the view width in em
for displayed formulas. For in-line formulas use `segments(latex:)` and add
one `NSTextAttachment` per segment, so TextKit can wrap between them.
Separate them with a space sized to `glue` em (e.g. with the `.kern`
attribute): TextKit keeps it within a line and drops it at a line end. A
segment's `discretionary` (from `\*`), if any, is drawn at the end of the
line when the line breaks after it.

Equation numbers: set `tags` (and `side`, `counter`, `labels`) in
`Options`. A numbered display is as wide as `width`: draw it at the start of
the line instead of centering it. Its `tags()` give each number's position
and label; make each of its `links()` (`\ref`, `\eqref`) a link over that
area (e.g. an `.link` attribute or a SwiftUI `Link`). For a whole document
use `document(formulas:)`, which continues the numbering and resolves
references, even to later equations.

Errors: with `"noerrors"` in `Options.packages`, `recover(latex:style:)`
returns a `Recovered` whose `formula` shows a formula with an error as its
source (red on yellow) and whose `error` is the `MathError`; in a document
such a formula is `Entry.recovered(formula:message:)`.
