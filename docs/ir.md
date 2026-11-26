# Display list IR (version 1)

The display list is the contract between `mathcore` and platform renderers.
Rust definition: `crates/mathcore/src/display.rs`. Any breaking change bumps
`IR_VERSION`.

## Coordinates

* Units are **em of the base font size**; multiply by the font size in
  points or pixels.
* The origin is the **left end of the baseline**. `x` grows right, `y` grows
  **down**, so content above the baseline has negative `y`.
* The formula occupies `x ∈ [0, width]`, `y ∈ [-ascent, descent]`.

To place a formula inline with text, align its baseline with the text
baseline; reserve `ascent` above and `descent` below.

## Items

Items are painted in order.

| Item | Fields | Meaning |
|---|---|---|
| `Glyph` | `font`, `glyph_id`, `codepoint`, `x`, `y`, `scale` | Draw glyph `glyph_id` of font `font` with its baseline origin at `(x, y)` and size `scale × font size`. |
| `Rule` | `x`, `y`, `width`, `height` | Fill the rectangle whose top-left corner is `(x, y)`. |

Renderers must draw by **glyph id**: `codepoint` is informational (debugging,
accessibility, copy and paste) and must not be re-shaped. Consecutive glyphs
with the same font and scale can be batched into one native glyph-run call.

Font `0` is the bundled math font. While the core still uses `StubFont`,
glyph ids are placeholders (low 16 bits of the codepoint).

## JSON form

The WASM build returns the IR as JSON via `renderJson`:

```json
{
  "version": 1, "width": 0.74, "ascent": 1.127, "descent": 0.686,
  "items": [
    { "kind": "rule",  "x": 0.12, "y": -0.27, "width": 0.5, "height": 0.04 },
    { "kind": "glyph", "font": 0, "glyph_id": 97, "codepoint": "a",
      "x": 0.12, "y": -0.677, "scale": 1.0 }
  ]
}
```
