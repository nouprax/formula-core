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
within a line and drops it at a line end.
