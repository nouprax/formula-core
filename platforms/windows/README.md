# Windows

The C++ header `formula_core.hpp` (C++17, Windows 10 1703 and later) over
the C ABI of `crates/formula-core-ffi` (`formula_core.h`), with DirectWrite
and Direct2D. Tutorial: [docs/tutorial/windows.md](../../docs/tutorial/windows.md).

Build, on Windows with MSVC:

```sh
cargo build -p formula-core-ffi --release   # target/release/formula_core_ffi.dll and .dll.lib
cmake -S samples/windows -B build/windows   # the Win32 sample and its tests
cmake --build build/windows --config Release
build/windows/Release/tests.exe
```

This folder's `CMakeLists.txt` defines the interface target
`formula_core` (the two include folders, the import library, `d2d1` and
`dwrite`); `FORMULA_CORE_PROFILE`, `FORMULA_CORE_LIB` and
`FORMULA_CORE_DLL` say where the Rust library is. Copy the DLL next to
your executable, as the sample does. C hosts use `formula_core.h` alone;
`tests/c/smoke.c` shows it.

The header, namespace `fc`:

- `fc::Renderer(factory, fc::Options{...})` holds the options and the
  math font, loaded from the bundled bytes with an in-memory font file
  loader registered with that factory while the renderer lives (not
  installed, and not a process-wide cache). Its methods are `formula`,
  `recover`, `pieces`, `document`, `extend` and `Renderer::labels`, as in
  the other wrappers; `face()` is the math font's `IDWriteFontFace`, and
  `collection()` a font collection of it, to set text in it.
- `fc::Formula` has `width()`, `ascent()` and `descent()` in em, the
  ink's `start()` and `end()`, `bounds()` (`EmUnit`), `alt()`, `tags()`,
  `links()`, `tape()`, `steps()`, and `tape_bytes()` (`FCTP`). It draws
  with `draw(target, origin, size, brush)` (batching consecutive `DrawChar`
  commands into `DrawGlyphRun` calls) or gives its outline with
  `path(factory, size)` (`GetGlyphRunOutline`, rects, slants and contours).
  Copies share one `FcFormula`.
- `fc::Session` (`fc::Session::source(latex, display)`) provides incremental
  sub-millisecond editing (`reset`, `edit`) over `FcSession`, exposing
  `bounds()`, `stats()`, `tape()`, `steps()`, `hit(u, v)`,
  `caret(offset, upstream)`, `selection(start, end)`, and Direct2D `draw`.
- `fragment(latex, size)` and `display(latex, size, width)` give a
  `fc::Fragment`: text to insert into the host's text (`text()`), and
  `apply(layout, position, target, brush)`, which sets one
  `IDWriteInlineObject` (`fc::Box`) per piece and the spaces' widths:
  - Each box reports the formula's advance, height and baseline
    (`GetMetrics`) and its ink overhang (`GetOverhangMetrics`). Its break
    conditions are neutral: the characters around it decide.
  - Pieces are joined by U+0020 where TeX may break, U+00A0 or U+2060
    where it may not, and U+2028 at `\\`. A space's width is the glue:
    `SetCharacterSpacing` takes its own advance away and sets the glue as
    its minimum advance. Negative glue narrows the piece's box instead.
  - The fragment is a left-to-right embedding (U+202A … U+202C), with a
    word joiner after its start: DirectWrite does not know the isolates.
  - DirectWrite's `DrawTextLayout` gives an inline object neither the
    Direct2D target nor the text's brush, so `apply` takes both. A brush
    set as the range's drawing effect takes the brush's place.
  - A piece after which a `\*` may break draws its `×` when the layout put
    a line break right after it (`HitTestTextPosition` of the characters
    after it). The `×` is not reserved: a full line's reaches into the
    margin.
  - A display is one box as wide as `width`, the formula centered in it,
    or numbered from its start.
  - `fc::box(object)` finds the `fc::Box` behind a layout's inline object.

Samples, in [`samples/windows`](../../samples/windows), over a tiny
Markdown host (`host/`):

- `app/`: a Win32 app (CMake), with its tests in `tests/` (geometry, and
  pixel goldens drawn off-screen through WIC).
- `winui/`: a WinUI 3 XAML app (C++/WinRT, MSBuild, unpackaged), whose
  `RichTextBlock` holds each piece of a formula as an image in an
  `InlineUIContainer`.

CI (`.github/workflows/windows.yml`, `windows-2025`) runs the tests,
builds the WinUI app and starts it.

C#: [`dotnet/`](dotnet) (a wrapper over the same C ABI, and XAML for
WinUI 3 and Reactor).
