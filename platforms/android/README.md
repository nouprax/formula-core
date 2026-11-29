# Android

Bindings: UniFFI-generated Kotlin (`scripts/gen-bindings.sh`), which loads the
native library through JNA.

Build (requires the Android NDK and `cargo-ndk`; not yet automated):

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
```

```bash
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o android/src/main/jniLibs build -p formula-core-uniffi --release
```

`MathRenderer(options)` holds the options; its `formula`,
`formulaRecover`, `segments` and `document` return `Formula` objects
whose `packed()` is the packed form of
[docs/ir.md](../../docs/ir.md#packed-form) (glyph runs ready for
`Canvas.drawGlyphs`) as one `ByteArray`, and `glyphOutlines()` the
outlines for API levels before 31, with `metrics()` and `altText()`.

Renderer plan:

* Load the bundled font (`bundledFontData()`) with `Font.Builder` /
  `Typeface.CustomFallbackBuilder`.
* Draw `Glyph` items with `Canvas.drawGlyphs` (API 31+); on older APIs fall
  back to glyph outlines exported from the core as paths.
* Draw `Rule` items with `Canvas.drawRect`.
* Inline in text with a `ReplacementSpan`; Compose via `Canvas`.

Line breaking: pass `RenderOptions(style, maxWidth, overflow)` with the view
width in em for displayed formulas. For in-line formulas use
`renderLatexSegments` and add one `ReplacementSpan` per segment, so
`StaticLayout` can wrap between them. Separate them with a space sized to
`glueAfter` em (e.g. with `ScaleXSpan` or letter spacing): the layout keeps it
within a line and drops it at a line end. A segment's `preBreak` (from `\*`),
if any, is drawn at the end of the line when the line breaks after it.

Equation numbers: set `tags` (and `tagSide`, `equationCounter`, `labels`) in
`RenderOptions`. A numbered display is as wide as `maxWidth`: draw it at the
start of the line instead of centering it. Its `tags` give each number's
position and label; make each of its `links` (`\ref`, `\eqref`) a
`ClickableSpan` over that area. For a whole document use `renderDocument`,
which continues the numbering and resolves references, even to later
equations.

Errors: with `"noerrors"` in `RenderOptions.packages`, `renderLatexRecover`
returns a `RecoveredFormula` whose `list` shows a formula with an error as
its source (red on yellow) and whose `error` is the `MathException`; in a
document such a formula is `DocumentFormula.Recovered`.
