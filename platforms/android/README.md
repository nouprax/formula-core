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

`Renderer(options)` holds the options; its `formula`, `recover`, `segments`
and `document` return `Formula` objects whose `packed()` is the packed form
of [docs/ir.md](../../docs/ir.md#packed-form) (glyph runs ready for
`Canvas.drawGlyphs`) as one `ByteArray`, and `outlines()` the outlines for
API levels before 31, with `metrics()` (`width`, `ascent`, `descent`, and
the ink's `left` and `right`) and `alt()`.

Renderer plan:

* Load the bundled font (`font()`) with `Font.Builder` /
  `Typeface.CustomFallbackBuilder`; `metrics()` gives its vertical metrics.
* Draw glyph runs with `Canvas.drawGlyphs` (API 31+); on older APIs draw
  `outlines()` as paths.
* Draw rules with `Canvas.drawRect`.
* Inline in text with a `ReplacementSpan`; Compose via `Canvas`.

Line breaking: pass `Options(width, overflow, ...)` with the view width in em
for displayed formulas. For in-line formulas use `segments` and add one
`ReplacementSpan` per segment, so `StaticLayout` can wrap between them.
Separate them with a space sized to `glue` em (e.g. with `ScaleXSpan` or
letter spacing): the layout keeps it within a line and drops it at a line
end. A segment's `discretionary` (from `\*`), if any, is drawn at the end of
the line when the line breaks after it.

Equation numbers: set `tags` (and `side`, `counter`, `labels`) in
`Options`. A numbered display is as wide as `width`: draw it at the start of
the line instead of centering it. Its `tags()` give each number's position
and label; make each of its `links()` (`\ref`, `\eqref`) a `ClickableSpan`
over that area. For a whole document use `document`, which continues the
numbering and resolves references, even to later equations.

Errors: with `"noerrors"` in `Options.packages`, `recover` returns a
`Recovered` whose `formula` shows a formula with an error as its source (red
on yellow) and whose `error` is the `MathException`; in a document such a
formula is `Entry.Recovered`.
