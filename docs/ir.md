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
  Italic glyphs can overhang their advance (italic *V* in New Computer Modern
  Math advances 0.583 em but its ink reaches 0.769 em), so **size views, images
  and clip rects from the ink bounds**, not from `width`.

To place a formula inline with text, align its baseline with the text
baseline, advance by `width`, and reserve `ascent` above and `descent` below.
Allow the ink to overflow the advance box rather than clipping it.

## Items

Items are painted in order.

| Item | Fields | Meaning |
|---|---|---|
| `Glyph` | `font`, `glyph_id`, `codepoint`, `x`, `y`, `scale`, `color` | Draw glyph `glyph_id` of font `font` with its baseline origin at `(x, y)` and size `scale × font size`. |
| `Rule` | `x`, `y`, `width`, `height`, `color` | Fill the rectangle whose top-left corner is `(x, y)`. |
| `Path` | `commands` (JSON `d`), `color` | Fill the outline: move, line, quadratic and cubic curve commands in the list's coordinates, closed contours filled with the **nonzero** rule. |

The IR is a fill-only subset of SVG: a glyph is a `<use>` of the glyph's
outline, a rule a `<rect>`, a path a `<path d>` with `fill-rule="nonzero"`.
Lines that are drawn stroked (`\cancel`'s slash, `\enclose`'s circle and
arrows, ...) arrive as their outlines, computed by the core, so a renderer
never strokes. Contours of one path may overlap; the nonzero rule unites
those turning the same way, and one turning the other way is a hole (a
ring).

`color` is optional: absent (`None`), draw the item in the host's text
color; present, in that sRGB color with alpha (`\color`, `\textcolor`,
`\colorbox`, `\cellcolor`, `\bbox`, ...). Backgrounds are rules painted
before what they are behind. In the C ABI, `fc_display_list_item_color`
returns an item's color (false if it has none), so `FcItem` is unchanged.
A path's `FcItem` gives its bounding box in `x`, `y`, `width`, `height`;
`fc_display_list_item_path_count` and `fc_display_list_item_path_command`
give its commands (`FcPathCommand`: a verb, control points `x1, y1`,
`x2, y2` and the end `x, y`).

Renderers must draw by **glyph id**: `codepoint` is informational (debugging,
accessibility, copy and paste) and must not be re-shaped. Consecutive glyphs
with the same font and scale can be batched into one native glyph-run call.

Font `0` is the bundled math font (New Computer Modern Math), whose bytes every
binding exposes (C: `fc_bundled_font_data`; Swift, Kotlin and WASM:
`font()`). Glyph ids are real ids in that font,
including size variants (e.g. taller radicals) that have no codepoint of
their own; for those, `codepoint` is the base character.

Letters are emitted as Unicode Mathematical Italic (e.g. *x* is U+1D465), as
in `unicode-math`.

## Tags and links

Besides `items`, a display list describes what some of its glyphs are. Both
lists are empty for most formulas; renderers that only paint can ignore
them.

| Entry | Fields | Meaning |
|---|---|---|
| `tags` | `text`, `number`, `reference`, `label`, `x`, `y`, `width` | An equation number or `\tag`, already drawn by `items`. `(x, y)` is the left end of its baseline. `text` is what is shown (`(3)`), `reference` what `\ref` shows (`3`), `number` the automatic number (none for a `\tag`), `label` the equation's `\label`. |
| `links` | `label`, `defined`, `x`, `y`, `width`, `height` | A `\ref` or `\eqref`, whose area has its top-left corner at `(x, y)`. Make it a link to the equation labelled `label`. `defined` is false for an unknown label, shown as `???`. |

## JSON form

The WASM build gives the IR as JSON (`Formula.json()`):

```json
{
  "version": 1, "width": 0.74, "ascent": 1.127, "descent": 0.686,
  "ink_left": 0.0, "ink_right": 0.74,
  "items": [
    { "kind": "rule",  "x": 0.12, "y": -0.27, "width": 0.5, "height": 0.04 },
    { "kind": "glyph", "font": 0, "glyph_id": 97, "codepoint": "a",
      "x": 0.12, "y": -0.677, "scale": 1.0, "color": "#ff0000" },
    { "kind": "path", "d": "M0.1 0.2L0.6 -0.8L0.56 -0.82L0.06 0.18Z" }
  ],
  "tags": [], "links": []
}
```

## Packed form

The same list in the shapes platforms draw with
(`crates/formula-core/src/packed.rs`). It is derived from the items and
adds nothing to them, so it is not a new IR.

- **Glyph runs.** Consecutive glyphs with the same font, scale and color
  form a run: an array of glyph ids and one of baseline origins (x, y
  pairs), as `CTFontDrawGlyphs`, `DWRITE_GLYPH_RUN` and
  `Canvas.drawGlyphs` take them. A rule or path between glyphs ends the
  run, so painting order is kept: `ops` lists, in order, `0` (the next
  run), `1` (the next rule) or `2` (the next path).
- **Rules** are `x, y, width, height` quadruples; **paths** are verbs
  (`0` move, `1` line, `2` quad, `3` cubic, `4` close, the values of the C
  ABI's `FcPathVerb`) with their points in one coordinate array, and
  per-path start offsets into both.
- **Colors** are indices: `0` is the host's text color, `n` the n-th
  entry of `palette`.
- **Glyph outlines** (`GlyphOutlines`) are the outlines of the distinct
  glyphs of a list, sorted by glyph id, as paths in em, y down, from the
  glyph's baseline origin, for renderers that cannot draw a glyph by id
  (the web, Android before API 31): scale one by its run's scale and
  move it to each position.

The bindings give the packed form without per-item calls:

| Binding | Runs, rules, paths | Glyph outlines | Alt text |
|---|---|---|---|
| C | `fc_display_list_ops`, `fc_display_list_run` / `_rule` / `_fill` (pointers into the list) | `fc_glyph_outlines` | `fc_display_list_alt_text` |
| Swift / Kotlin | `Renderer` → `Formula.packed()` | `Formula.outlines()` | `Formula.alt()` |
| WASM | `Renderer` → `Formula.packed()` (`Uint8Array`) | `Formula.outlines()` | `Formula.alt` |

`packed()` and `outlines()` are one little-endian buffer each, so a
binding copies once:

| Offset | Content |
|---|---|
| 0 | magic `u32`: `FCPL` (packed list) or `FCGO` (glyph outlines), as bytes |
| 4 | `IR_VERSION` (`u32`) |
| 8 | packed list only: `width`, `ascent`, `descent`, `ink_left`, `ink_right` (`f32`) |
| then | arrays, each a `u32` count and its elements, zero-padded to a multiple of 4 bytes |

The arrays of a packed list, in order: `ops` (`u8`), `palette` (`u32`,
`0xRRGGBBAA`), `run_start` (`u32`, run i is glyphs `run_start[i]` to
`run_start[i + 1]`), `run_font` (`u16`), `run_scale` (`f32`),
`run_color` (`u32`), `glyph_ids` (`u16`), `codepoints` (`u32`),
`glyph_positions` (`f32`, x, y per glyph), `rules` (`f32`, four per rule),
`rule_color` (`u32`), `path_verb_start` (`u32`), `path_coord_start`
(`u32`), `path_verbs` (`u8`), `path_coords` (`f32`), `path_color`
(`u32`). Glyph outlines: `ids` (`u16`), then the four path arrays. Every
array starts 4-byte aligned, so it can be viewed in place
(`Float32Array`, `ByteBuffer.asFloatBuffer()`).

`Renderer` holds only the options it was made with; each call renders on
its own (`formula`, `recover`, `segments`, `document`), as the functions
above do. A formula's metrics are `width`, `ascent`, `descent` and the
ink's `start` and `end` (`ink_left`, `ink_right` above). The alt text is
the formula's source with white space collapsed (a segment carries the
whole formula's); `metrics()` (C: `fc_bundled_font_metrics`) gives the
font's `ascender`, `descender`, line `gap`, x-height (`ex`), `cap` height
and `axis` height in em.

Public names in Swift, Kotlin and JavaScript are single words where one
says it (`outlines`, not `glyphOutlines`), and avoid the letters g, y and
j where a plain word does (`pieces`, not `segments`; `start` and `end`, not
`left` and `right`), except for terms (`glue`, `penalty`, `tags`) and
abbreviations (`svg`, `json`); Rust and C keep their snake_case names.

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
the lines as `aligned` would. `\allowbreak`, `\nobreak`, `\goodbreak`
and `\badbreak` adjust or add break points. `\*` is plain
TeX's discretionary times: a break point (`\hyphenpenalty`, 50) that shows
a thin space and `×` at the end of a line broken there, and nothing
otherwise; TeX's `\doublehyphendemerits` and `\finalhyphendemerits`
apply. MathJax's `indentalign` environment
(`\begin{indentalign}[first][shift][last]{lcr}`) replaces the indentation
of a broken display: its first, middle and last lines are aligned left,
center or right in the width and shifted right by the given amounts.

`\vbox`, `\vtop` and `\vcenter` with MathJax's `\hsize=<dimen>` are boxes
that wide whose content is broken like a paragraph of in-line math (the
in-line break points below, lines flush left and ragged right,
`\normalbaselines` apart); the box stands on its first line's baseline
(`\vtop`), its last's (`\vbox`), or is centered on the math axis.

**In-line formulas** are wrapped by the host's text engine together with
the surrounding text. `render_latex_segments` (C: `fc_render_latex_segments`;
Swift, Kotlin and WASM: `Renderer.pieces`) cuts a formula where TeX
allows a break:

- after a top-level relation (penalty 500) or binary operator (700),
- unless the next item is another relation or an explicit penalty.

Each segment is its own display list. All segments share the formula's
baseline. A segment carries the penalty for breaking after it (10000 never;
-10000 always), `glue_after` (Swift, Kotlin and WASM: `glue`), the space in
em between it and the next segment, and `pre_break` (`discretionary`: TeX's pre-break material), a
display list to draw at the end of the line, on the same baseline, if the
line breaks after this segment (the `×` of `\*`; usually none). The space
at a break is not part of either display list. The last segment's penalty
and space are what comes between the formula and the text after it: 10000
and 0, unless the formula ends with an explicit break (`a\\`,
`a\allowbreak\quad`, `a\*`), which stays, as TeX keeps a penalty that ends
a math list.

Place the segments as consecutive inline objects, aligned on their
baselines, with a breakable space of `glue_after` em between each and the
next. Keep it when both stay on one line; drop it at a line end, as TeX
discards glue at a break. Text engines already do this for a space
character, so a space whose width is adjusted to `glue_after` (letter
spacing, kerning or `word-spacing`) works.

## Equation numbers

The commands and options follow MathJax 4; placement follows TeX's
`\eqno` and `\leqno` (tex.web §1199–1205).

- `RenderOptions::tags` chooses which displays are numbered, as MathJax's
  `tags`:
  - `None` (default): only `\tag`.
  - `Ams`: the unstarred `equation`, `align`, `alignat`, `xalignat`,
    `flalign`, `eqnarray`, `gather` and `multline`.
  - `All`: also every display without an environment.
- `\tag{…}` sets a tag shown in parentheses, and `\tag*{…}` one shown as is.
  `$…$` in a tag is math. `\notag` and `\nonumber` drop the number;
  `\label{…}` names the equation for `\ref` and `\eqref`.
- `align`, its relatives and `gather` number each row; `equation` and
  `multline` number the whole display. `\eqalignno`'s third column is the
  row's number, shown as is (on the left for `\leqalignno`). In-line
  formulas have no numbers.
- `tag_side` puts the numbers in the right (default) or left margin.

A numbered display takes the whole `max_width`, so the host places it at
the start of the line rather than centering it:

- The number sits flush with the margin, on the equation's baseline. For an
  `align` or `gather` row it is on that row; for `multline`, on the last line
  (the first, on the left); for a broken equation, on its first line, as
  MathJax's default `tagAlign`.
- The equation fits beside the number if a quad is left between them; line
  breaking leaves that room. It is then centered. If that leaves less than
  the number's width between them, it is centered in the space the number
  leaves instead, which, as in TeX, can bring it as close as half a quad.
- If the equation still does not fit beside the number, the number goes on a
  line of its own: below the equation on the right, above it on the left.
- Numbers count in the height and depth of their row, so tall ones (with
  `$…$` math) push neighbouring rows apart.
- With `max_width`, the column pairs of `align` and `xalignat` share the
  room left over with the margins, at least `\minalignsep` (1 em) apart;
  `flalign` and `xxalignat` reach both margins; `alignat` keeps its pairs
  together, centered. As in amsmath (`\measure@`, `\calc@shift@align`),
  the pairs move closer to leave a number at least `\mintagsep` (half an
  em) of room, and a number that still does not fit goes on a line of its
  own. `eqnarray` and `\eqalignno` are centered as a whole.
- Without `max_width`, the line is just wide enough for the equation, a quad
  and the number, the equation at its start (after the number, on the
  left).

Numbering continues across formulas:

- `equation_counter` is the number of equations before a formula; the first
  automatic number is one more.
- `labels` maps labels defined elsewhere to their `reference`, for `\ref`
  and `\eqref`.
- The `tags` of each result give the numbers used and the labels defined.

`render_document` (C: `fc_render_document`, WASM: `renderDocumentJson`) does
this for a page of formulas, as MathJax does. It renders them in order,
continues the numbering and collects the labels. Formulas that refer to a
later label are laid out again once all labels are known. A label defined
twice is an error for the formula that repeats it.

## Formulas with errors

With MathJax's `noerrors` package loaded (`packages: ["noerrors"]`),
`render_latex_recover` (C: `fc_render_latex_recover`; Swift, Kotlin and
WASM: `Renderer.recover`) lays a formula with an
error out as its source, as MathJax's noerrors shows it: the source as
text (line breaks as spaces), its glyphs colored red (`#ff0000`), on a
yellow (`#ffff00`) `Rule` as wide and tall as the text, drawn first. It is
not numbered. The error comes with the list (C: status
`FC_STATUS_RECOVERED` and `fc_last_error_message`; Swift, Kotlin and WASM:
a formula and its error). `render_document` does the same for each formula
(a label defined twice too), and `render_document_recover` (C:
`fc_document_status` is `FC_STATUS_RECOVERED`, with both
`fc_document_list` and `fc_document_error`; Swift/Kotlin:
`Outcome.recovered`; WASM: an `Outcome` with both `formula` and `error`)
gives each one's error. `render_latex` still returns the error alone.
