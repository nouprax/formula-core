# Display list IR (version 1)

The display list is the contract between `formula-core` and platform renderers.
Rust definition: `crates/formula-core/src/display.rs`. Any breaking change bumps
`IR_VERSION`.

## Coordinates

* Units are **em of the base font size**; multiply by the font size in
  points or pixels.
* The origin is the **left end of the baseline**. `x` grows right, `y` grows
  **down**, so content above the baseline has negative `y`.
* `width` is the **advance**: where text following the formula starts.
* Everything drawn lies within `x ∈ [ink_left, ink_right]`,
  `y ∈ [-ascent, descent]`, where `ink_left <= 0` and `ink_right >= width`.
  Italic glyphs can overhang their advance (italic *V* in Latin Modern Math
  advances 0.583 em but its ink reaches 0.769 em), so **size views, images
  and clip rects from the ink bounds**, not from `width`.

To place a formula inline with text, align its baseline with the text
baseline, advance by `width`, and reserve `ascent` above and `descent` below.
Allow the ink to overflow the advance box rather than clipping it.

## Items

Items are painted in order.

| Item | Fields | Meaning |
|---|---|---|
| `Glyph` | `font`, `glyph_id`, `codepoint`, `x`, `y`, `scale` | Draw glyph `glyph_id` of font `font` with its baseline origin at `(x, y)` and size `scale × font size`. |
| `Rule` | `x`, `y`, `width`, `height` | Fill the rectangle whose top-left corner is `(x, y)`. |

Renderers must draw by **glyph id**: `codepoint` is informational (debugging,
accessibility, copy and paste) and must not be re-shaped. Consecutive glyphs
with the same font and scale can be batched into one native glyph-run call.

Font `0` is the bundled math font (Latin Modern Math), whose bytes every
binding exposes as `bundled_font_data`. Glyph ids are real ids in that font,
including size variants (e.g. taller radicals) that have no codepoint of
their own; for those, `codepoint` is the base character.

Letters are emitted as Unicode Mathematical Italic (e.g. *x* is U+1D465), as
in `unicode-math`.

## JSON form

The WASM build returns the IR as JSON via `renderJson`:

```json
{
  "version": 1, "width": 0.74, "ascent": 1.127, "descent": 0.686,
  "ink_left": 0.0, "ink_right": 0.74,
  "items": [
    { "kind": "rule",  "x": 0.12, "y": -0.27, "width": 0.5, "height": 0.04 },
    { "kind": "glyph", "font": 0, "glyph_id": 97, "codepoint": "a",
      "x": 0.12, "y": -0.677, "scale": 1.0 }
  ]
}
```

## Line breaking

Line breaking follows The TeXbook; the feature set follows MathJax 4.

**Displayed formulas** (`RenderOptions::max_width`, in em, with
`overflow`):

- `Linebreak` (default) breaks a formula wider than `max_width` into lines
  of one display list, following TeXbook chapter 19:
  - Breaks fall *before* a top-level relation (`\relpenalty` 500) or binary
    operator (`\binoppenalty` 700), plus 500 per level of unclosed
    parentheses.
  - A continued line starting with a relation aligns under the first
    relation. One starting with a binary operator is indented a `\qquad`
    further.
  - Breaks are chosen with TeX's paragraph algorithm, ragged right.
  - Lines are `\baselineskip` (or `\lineskip`) apart plus `\jot`.
- `Scale` shrinks the formula to `max_width` instead of breaking it.
- `Overflow` leaves the formula as is; the host may scroll it.

A top-level `\\` (or `\break`) always breaks, aligning the relations of
the lines as `aligned` would. `\allowbreak`, `\nobreak`, `\goodbreak`,
`\badbreak` and `\penalty n` adjust or add break points.

**In-line formulas** are wrapped by the host's text engine together with
the surrounding text. `render_latex_segments` (C: `fc_render_latex_segments`,
WASM: `renderSegmentsJson`) cuts a formula where TeX allows a break:

- after a top-level relation (penalty 500) or binary operator (700),
- unless the next item is another relation or an explicit penalty.

Each segment is its own display list. All segments share the formula's
baseline. A segment carries the penalty for breaking after it (10000 never,
for the last segment; -10000 always) and `glue_after`, the space in em
between it and the next segment (0 for the last). The space at a break is
not part of either display list.

Place the segments as consecutive inline objects, aligned on their
baselines, with a breakable space of `glue_after` em between each and the
next. Keep it when both stay on one line; drop it at a line end, as TeX
discards glue at a break. Text engines already do this for a space
character, so a space whose width is adjusted to `glue_after` (letter
spacing, kerning or `word-spacing`) works.

