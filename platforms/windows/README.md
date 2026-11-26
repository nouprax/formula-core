# Windows

Bindings: the C ABI in `crates/formula-core-ffi` (`include/formula_core.h`), linked as
`formula_core_ffi.dll` or the static `formula_core_ffi.lib`.

```bash
cargo build -p formula-core-ffi --release --target x86_64-pc-windows-msvc
```

Usage is shown in `tests/c/smoke.c`.

Renderer plan:

* Load the bundled font (`fc_bundled_font_data`) as an in-memory DirectWrite
  font collection.
* Draw `Glyph` items with `ID2D1RenderTarget::DrawGlyphRun`, batching
  consecutive glyphs of the same scale into one `DWRITE_GLYPH_RUN`.
* Draw `Rule` items with `FillRectangle`.

Line breaking: pass an `FcRenderOptions` with `max_width` (em) to
`fc_render_latex` for displayed formulas. For in-line formulas,
`fc_render_latex_segments` returns segments to place as separate inline
objects (e.g. DirectWrite inline objects) so the text layout can wrap
between them. Separate them with a space of `fc_segments_glue_after` em,
which the layout keeps within a line and drops at a line end.
