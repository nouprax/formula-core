# Windows

Bindings: the C ABI in `crates/formula-core-ffi` (`include/formula_core.h`), linked as
`formula_core_ffi.dll` or the static `formula_core_ffi.lib`.

```bash
cargo build -p formula-core-ffi --release --target x86_64-pc-windows-msvc
```

Usage is shown in `tests/c/smoke.c`.

`fc_display_list_ops` and `fc_display_list_run` / `_rule` / `_fill`
give the list as glyph runs (one `DWRITE_GLYPH_RUN` each), rules and
fills in painting order, pointing into the list
([docs/ir.md](../../docs/ir.md#packed-form)).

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
`fc_segments_pre_break` (from `\*`), if not NULL, is drawn at the end of the
line when the line breaks after that segment.

Equation numbers: set `tags` (and `tag_side`, `equation_counter`, `labels`)
in `FcRenderOptions`. A numbered display is as wide as `max_width`: draw it
at the start of the line instead of centering it. `fc_display_list_tag` gives
each number's position and label, and `fc_display_list_link` the `\ref` /
`\eqref` areas to make clickable. For a whole document,
`fc_render_document` numbers the formulas in order and resolves references,
even to later equations.

Errors: with `"noerrors"` in `FcRenderOptions.packages`,
`fc_render_latex_recover` returns `FC_STATUS_RECOVERED` for a formula with
an error, with a list that shows its source (red on yellow) in `*out` and
the message in `fc_last_error_message`; in a document,
`fc_document_status` is `FC_STATUS_RECOVERED` and the formula has both
`fc_document_list` and `fc_document_error`.
