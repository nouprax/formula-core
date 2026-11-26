# Windows

Bindings: the C ABI in `crates/math-core-ffi` (`include/math_core.h`), linked as
`math_core_ffi.dll` or the static `math_core_ffi.lib`.

```bash
cargo build -p math-core-ffi --release --target x86_64-pc-windows-msvc
```

Usage is shown in `tests/c/smoke.c`.

Renderer plan:

* Load the bundled font (`mc_bundled_font_data`) as an in-memory DirectWrite
  font collection.
* Draw `Glyph` items with `ID2D1RenderTarget::DrawGlyphRun`, batching
  consecutive glyphs of the same scale into one `DWRITE_GLYPH_RUN`.
* Draw `Rule` items with `FillRectangle`.
