# Android

The Android library, for API 26 and later, as two Gradle modules:
`formula` (package `formula.core`: spans for `TextView` and `StaticLayout`,
drawing on `Canvas`) and `compose` (package `formula.compose`: Jetpack
Compose). Tutorial: [docs/tutorial/android.md](../../docs/tutorial/android.md).
The sample, [samples/android](../../samples/android), includes both modules
in its build and holds the tests of the sample host.

Build (requires the Android SDK and NDK, [cargo-ndk](https://github.com/bbqsrc/cargo-ndk)
and Gradle 8.14):

```sh
platforms/android/build.sh                    # ABIS="x86_64" for fewer, PROFILE=dev for a debug build
gradle -p samples/android :formula:testDebugUnitTest :host:testDebugUnitTest   # the JVM tests (Robolectric)
gradle -p samples/android :host:connectedDebugAndroidTest                      # on a device or emulator
```

`build.sh` writes `formula/native`, a build output that is not checked
in: the UniFFI Kotlin (package `formula.core.bindings`, which calls the
Rust library through JNA), `formula-core-uniffi` for each Android ABI
with cargo-ndk, and the host's build of it for the JVM tests.
`formula.core` wraps the bindings:

- `Renderer(Options(...))` holds the options and the math font, made from
  the bundled bytes (`Font.Builder` from a buffer) and not registered. Its
  methods are `formula`, `recover`, `pieces`, `document`, `extend` and
  `Renderer.labels`, as in the other packages; `face` is the math font as
  a `Typeface`, to set text in.
- A `Formula` has these properties:
  - `width`, `ascent` and `descent`, in em;
  - the ink's `start` and `end`;
  - `alt`, `tags` and `links`.

  It draws with `draw(canvas, x, y, size, color)` (its baseline origin
  at (x, y), y down), gives its outline with `path(size)` and
  a `Drawable` with `drawable(size, color)`. Glyphs are drawn by id with
  `Canvas.drawGlyphs` on API 31 and later; before, from the core's
  outlines as `Path`s, made once per glyph and formula.
- `inline(latex)` is a `Spanned` for in-line math: one `FormulaSpan` (a
  `ReplacementSpan`) per piece, separated by spaces sized to the glue that
  the layout drops at a line end, a `\n` at a forced break and a no-break
  space where no break is allowed, inside a left-to-right isolate. The
  formula takes the size of the paint it is laid out with, so size spans
  apply to it. A piece with a `\*` is also a `LineHeightSpan`: StaticLayout
  tells it each line's range, and it draws its `×` when its line ends
  right after it.
- `display(latex, size, width)` is a `Spanned` paragraph: centered, or
  numbered, as wide as `width` from the start of the line.

`formula.compose` adds `content(latex, size, color)`, an in-line formula as
`InlineTextContent` placeholders for a Compose `Text`, and the composable
`Formula(latex, renderer)`.

Apps that minify keep JNA's and the bindings' classes, by the library's
consumer ProGuard rules.
