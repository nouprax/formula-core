# Windows

Bindings: the C ABI in `crates/mathcore-ffi` (`include/mathcore.h`), linked as
`mathcore_ffi.dll` or the static `mathcore_ffi.lib`.

```bash
cargo build -p mathcore-ffi --release --target x86_64-pc-windows-msvc
```

Usage is shown in `tests/c/smoke.c`.

Renderer plan:

* Load the bundled font as an in-memory DirectWrite font collection.
* Draw `Glyph` items with `ID2D1RenderTarget::DrawGlyphRun`, batching
  consecutive glyphs of the same scale into one `DWRITE_GLYPH_RUN`.
* Draw `Rule` items with `FillRectangle`.
