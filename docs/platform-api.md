# Platform API design

Status: **agreed design** (the questions at the end are decided);
implementation follows the order of work below, one PR per step.

## Goal

A consumer on each platform should render a formula with a few lines of
the platform's own idioms, and mix formulas with text through the
platform's **native text engine**: the formula sits on the text baseline,
reserves its ascent and descent in the line, follows the text's size and
color, wraps between break points like words, and is drawn by the
platform's graphics stack. Concretely:

| Platform | Inline in text | Standalone | Drawing |
|---|---|---|---|
| iOS / macOS | `NSTextAttachment` (TextKit 1 and 2), `CTRunDelegate` (Core Text), `Text` interpolation (SwiftUI) | `FormulaView` (UIKit / AppKit), `Formula` (SwiftUI) | `CGContext`, `CGPath` |
| Android | `ReplacementSpan` (`TextView`, `StaticLayout`), `InlineTextContent` (Compose) | `FormulaView`, `Formula` composable, `Drawable` | `android.graphics.Canvas`, `Path` |
| Windows | `IDWriteInlineObject` (DirectWrite `IDWriteTextLayout`) | — (the host draws) | Direct2D, `ID2D1PathGeometry` |
| Web | `inline-block` with inline SVG, DOM / HTML fragments for the host's rich text, a `<fc-math>` element | the same, display style | SVG DOM, Canvas2D `Path2D`, SVG string for SSR |

Constraints carried over from the project's rules: the IR stays version 1
(everything below is a *view* of the same display list, not a new IR);
no process-level resident state in the library (no global caches; data
that can be computed at build time is); new dependencies only at build
time; performance is measured by instruction count.

## Main consumer: a Markdown renderer

The main consumer is not an app calling us directly but **another
library that renders Markdown**. It parses the input, finds the math
(`$…$`, `$$…$$`, ```` ```math ````, whatever its syntax is), hands each
formula to formula-core, and builds the platform's rich text from its own
layout data plus our results. So:

- **The unit is one formula**, given by the host: its LaTeX, display or
  in-line, and the host's style *at that point* (font size, color, the
  text font's metrics, the available width for a display). A formula in
  a heading is bigger; one inside a link or emphasis takes that color.
  Nothing is global to a page.
- **Finding math is the host's job.** Delimiters are the Markdown
  dialect's, not MathJax's. A FindTeX translation stays possible as an
  optional helper for plain text, but is not on the main path.
- **The result is a building block for the host's rich text**, in the
  platform's own types, that the host inserts wherever it is building
  text: an attributed-string fragment (`NSAttributedString` with
  attachments), a `Spanned` fragment, DirectWrite inline objects, a DOM
  node / HTML string. These are the platform's standard text types only:
  the API assumes nothing about the host's parser, its AST or its
  extension points, so any Markdown (or other rich-text) renderer can use
  it, and the wrappers depend on no such library. In-line math is a fragment of several
  pieces (the segments and the breakable spaces between them), so the
  host's line breaker wraps it with the text, and the host does not need
  to know about segments. The fragment carries each segment's penalty
  in the platform's own terms: an ordinary penalty is a breakable space
  of `glue_after` em; -10000 (`\\`) is a forced
  line break (U+2028 LINE SEPARATOR in an attributed string or
  DirectWrite text, `\n` in a `Spanned`, `<br>` in the DOM); 10000 is a
  space the line may not break at (U+00A0 sized to `glue_after`, or a
  word joiner when there is no space).
  A segment with a `pre_break` (the `×` of `\*`, penalty 50) is drawn
  with it only when the line actually breaks after that segment. No
  native text engine shows text conditionally at a break, so the
  wrapper finds out after layout: it asks where the engine put the
  segment and the next one (TextKit's line fragments, `Layout.getLineForOffset`,
  `IDWriteTextLayout::HitTestTextPosition`, `getClientRects()` in the
  DOM); if they are on different lines, the segment draws its
  `pre_break` after its own advance, on its baseline. The `pre_break`
  is not reserved in the line, so it may reach into the margin by its
  width (a thin space and `×`, about 0.95 em); reserving it would need
  the engine to lay the paragraph out again with a wider segment, which
  the wrapper does only when the host asks for exact margins.
- **A level below that, a measured formula**: metrics plus
  `draw(context, origin, size, color)`, for hosts that lay out text
  themselves (a custom Core Text or Compose layout, a canvas renderer).
- **Display math is a block the host places**: it gives the width
  (`max_width`) and gets a block with a height, a baseline and, for
  numbered equations, the full width. Numbering and `\ref` across the
  page need every formula in order, so the host can render all of a
  document's formulas in one `document(...)` call (still per formula
  results, in order) before building its text.
- **Errors come back as data**: the host chooses to show the noerrors
  rendering (source red on yellow) or fall back to its own code span.
- **Pure and repeatable**: the same input gives the same result on any
  thread, with no state kept between calls (the project's rule). A host
  that re-renders on every edit may cache results by input itself.
- **Copy and accessibility travel with the block**: each piece carries
  the LaTeX source (so copying the rendered text gives `$…$` back where
  the platform allows) and an accessibility label.

The host-facing call is the same on every platform, in its own types:

```
Renderer(options)                                  // packages, tags…; created and kept by the host
  inline(latex, font) -> Fragment                  // NSAttributedString / Spanned / inline objects / Node
  display(latex, font, width) -> Block             // a view / drawable / layout object / Node
  formula(latex, display) -> Formula               // metrics + draw, for self-laid-out hosts
  document([(latex, display)], font) -> [Result]   // a page's formulas, numbered together

font = the platform's own text font or style (UIFont, TextPaint,
Compose's TextStyle, a DirectWrite size; the web inherits CSS): its
size, its color (or "inherit from the text"), and its ascent / descent
where the platform needs them for alignment (Compose). As in TeX, math is
set at the text's size: 1 em of the formula is 1 em of the surrounding
text.
```

Names: public functions, properties and parameters are single words where
one says it (`outlines`, not `glyphOutlines`), and avoid the letters g, y
and j where a plain word does (`pieces`, `start`, `end`), except for terms
(`glue`, `penalty`, `display`) and abbreviations (`svg`, `json`). Languages
that use snake_case (Rust, C, the C++ header) keep their snake_case names.

## What existed before this design

As of the design (step 1 and the single-word renaming have since
replaced the record and JSON forms below with `Renderer` and `Formula`),
the core (`crates/formula-core`) returns a `DisplayList`: positioned
glyph ids of the bundled New Computer Modern Math font, rules and filled
paths, in em of the base font size, origin at the left end of the
baseline, y down, with `width` (advance), `ascent`, `descent`,
`ink_left`, `ink_right`, plus `tags` and `links` ([ir.md](ir.md)). Entry
points: `render_latex`, `render_latex_recover`, `render_latex_segments`
(in-line math cut at TeX's break points, with `penalty`, `glue_after`,
`pre_break`) and `render_document`.

Three binding crates mirror it:

| Crate | Consumers | Shape |
|---|---|---|
| `formula-core-ffi` | Windows, any C/C++ host | Opaque `FcDisplayList`; one call per item (`fc_display_list_item`, `…_item_color`, `…_item_path_command`), per tag and per link. |
| `formula-core-uniffi` | Swift, Kotlin | `DisplayList` as a UniFFI record: the whole list, items as an enum, copied into the foreign language. |
| `formula-core-wasm` | Web | JSON strings (`renderJson`, `renderSegmentsJson`, `renderDocumentJson`, `renderRecoverJson`) and `renderSvg`. |

CI (`bindings.yml`) compiles and runs the C smoke test and generates the
Swift and Kotlin sources; nothing compiles or runs them. `platforms/*`
hold READMEs with a "renderer plan" each, but no renderer code.

## Gaps

1. **No renderer on any platform.** Every consumer has to write the paint
   loop, the font loading, the inline integration and the y-flip
   themselves, and get the ink-versus-advance subtleties right. This is
   the main gap.
2. **No glyph outlines outside Rust.** The core reads them
   (`MathFont::glyph_outline`) but only `renderSvg` uses them. The web
   cannot draw a glyph by id at all (neither Canvas2D nor CSS can), and
   Android's `Canvas.drawGlyphs` needs API 31; both need outlines.
3. **Chatty or copying transport.** C needs one call per item and per
   path command. UniFFI copies each item as an enum value (through JNA on
   Android, one allocation per item and per path command). WASM builds a
   JSON string that JavaScript parses again. None hands the platform what
   it draws with: runs of glyphs of the same font, size and color.
4. **No building blocks for a host's rich text.** A Markdown renderer
   needs, per formula, something it can put into the text it is
   building (an attachment, a span, an inline object, a node), styled by
   the text around it; today it gets a display list and has to write
   that itself.
5. **No host-font matching.** The display list is in em of "the base font
   size"; nothing says how that relates to the surrounding text. MathJax's
   CHTML output scales math so its x-height matches the surrounding
   font's (`matchFontHeight: true`); its SVG output and TeX do not (math
   at the text's size). The wrappers follow TeX (decided below), but
   no binding says so yet.
6. **No accessibility text.** Nothing gives VoiceOver, TalkBack, UI
   Automation or ARIA a label, nor copy-and-paste text.
7. **Segments are awkward to use.** Each platform README explains how to
   place segments, glue and `pre_break` by hand; that logic belongs in the
   wrappers, once.
8. **Packaging.** No Swift package, AAR, npm package or C++ header; the
   READMEs say "not yet automated".

## Design

Three layers. Only the first is Rust; the third is written in each
platform's language and contains all platform-specific code.

```
formula-core            DisplayList (IR v1)  +  views: runs, outlines, metrics, a11y
   │
bindings (thin)         C ABI / UniFFI / wasm-bindgen: an opaque Formula handle with packed arrays
   │
platform wrappers       Swift (FormulaCore), Kotlin (formula-core-android), C++ (formula_core.hpp + DirectWrite), TS (npm)
```

### 1. Core additions (Rust, platform-independent)

All of these are derived from the display list; none changes IR v1.

- **Glyph runs.** `DisplayList::runs()` groups consecutive glyphs of the
  same font, scale and color into runs: one glyph-id array and one
  position array each. This is exactly what `CTFontDrawGlyphs`,
  `DWRITE_GLYPH_RUN`, `Canvas.drawGlyphs` and an SVG `<use>` loop take.
  Rules and paths stay items between runs, so painting order is kept.
- **Outlines.** `glyph_outlines(ids)` returns the outline of each
  distinct glyph id once (the dedup `svg.rs` already does), in em, y
  down. Platforms that draw paths build one native path per id and reuse
  it within the formula.
- **Packed form.** A `PackedFormula` built once from a display list:
  flat `f32`/`u16`/`u32` arrays (run headers, glyph ids, positions,
  rules, path verbs and coordinates, colors, tags, links) plus the
  metrics. Every binding exposes these arrays without per-item calls; in
  WASM they are typed-array views of linear memory.
- **Font metrics.** The math font's `axis_height` and its ascender and
  descender in em (from its `OS/2` and `MATH` tables), for wrappers that
  need them next to the host font's (Compose's placeholder alignment).
- **Accessibility and copy text.** `Formula::source()` (the LaTeX) and
  `Formula::alt_text()` (for now the source, normalized; a speech form
  needs MathJax's semantic enrichment and is out of scope here).
- **FindTeX (optional, later).** A translation of MathJax 4.1.3's
  `FindTeX`, for apps with plain text rather than Markdown. Not on the
  main path: a Markdown host finds math with its own syntax.

### 2. Bindings (thin, the same shape everywhere)

One opaque handle replaces the record and JSON forms:

```
Renderer(options)                       // packages, tags, overflow…; no hidden global state
  .formula(latex, mode) -> Formula      // throws MathError
  .recover(latex, mode) -> Recovered    // with noerrors: the formula and its error
  .pieces(latex) -> [Piece]             // Piece = Formula + penalty + glue + discretionary
  .document([(latex, mode)]) -> [Outcome]

Formula
  width, ascent, descent, start, end    // em; start and end bound the ink
  packed / outlines                     // one buffer each: runs, rules, paths, tags; glyph outlines
  alt, tags, links
```

C keeps its current functions (no break for existing users) and adds
array accessors (`fc_formula_runs`, `fc_formula_glyph_ids`,
`fc_formula_positions`, …) that return pointers into the handle. UniFFI
turns `Formula` into an `Object` with methods returning `Vec<f32>` /
`Vec<u16>` (one copy per array, not per item). WASM exports a
`Formula` class whose getters are `Float32Array` / `Uint16Array` views.
The existing JSON and record functions stay until the wrappers replace
them in the READMEs.

### 3. Platform wrappers

The wrappers own the platform font object (made from
`font()` by the `Renderer` the app creates and keeps, not a
library global), the paint loop, the inline integration and the segment
handling. Lengths cross into the platform as `em × fontSize`.

The wrappers do not lay text out themselves. The platform's text engine
lays out the paragraph (line breaking, bidi, selection, Dynamic Type,
font fallback for the text); each formula, or each segment of one, is an
inline object in it that reports its advance, ascent and descent and
draws itself where the engine puts it. Only the inside of that object is
drawn by formula-core's paint loop, with the platform's graphics API.

Drawing by glyph id, per platform:

| Platform | By glyph id | Font from memory | Outlines (fallback) |
|---|---|---|---|
| iOS / macOS | `CTFontDrawGlyphs` (all supported versions) | `CTFontManagerCreateFontDescriptorFromData`, no registration | `CTFontCreatePathForGlyph` |
| Android 12+ (API 31) | `Canvas.drawGlyphs(…, Font, Paint)` | `Font.Builder(ByteBuffer)` (API 29) | — |
| Android < 12 | none public (`Canvas.drawText` shapes characters; size variants have no character) | — | `android.graphics.Path` from the core's outlines |
| Windows | `ID2D1RenderTarget::DrawGlyphRun` with `DWRITE_GLYPH_RUN` | `IDWriteInMemoryFontFileLoader` (Windows 10 1703), or a custom loader | `IDWriteFontFace::GetGlyphRunOutline` |
| Web | none (Canvas2D `fillText` and CSS shape text) | — | SVG `<path>` / `Path2D` from the core's outlines |

#### iOS / macOS (Swift package `FormulaCore`)

```swift
import FormulaCore

let math = Renderer()                           // holds the CTFont made from the bundled font

// A host (any Markdown renderer) building an NSAttributedString, at an in-line formula
// (color: taken from .foregroundColor where it is drawn):
output.append(try math.inline(node.latex, font: currentFont))   // attachments + breakable spaces
// at a display formula: a block it lays out as a paragraph of its own
let block = try math.display(node.latex, font: currentFont, width: containerWidth)
output.append(block.string)                              // or block.view / block.draw(in:at:)

// For a SwiftUI host building Text:
let text: Text = try math.text(node.latex, style: .body)        // Text(Image) pieces, concatenable

// SwiftUI
Text("Euler: \(try math.inline("e^{i\\pi}+1=0"), font: .body)")   // Text interpolation
Formula("\\int_0^1 x\\,dx", mode: .display)                     // a View

// Core Graphics
formula.draw(in: ctx, at: baselineOrigin, fontSize: 17, color: .label)
let path: CGPath = formula.path(fontSize: 17)
```

- Attachments are an `NSTextAttachment` subclass whose `bounds` is
  `(0, -descent, width, ascent + descent) × size` (y up): the layout
  advance is the formula's `width`, never the ink width, so italic
  overhang adds no space after it or between segments, and TextKit puts
  it on the baseline and reserves its height. The ink overhang
  (`start`, `end - width`) is drawn outside those bounds, unclipped;
  drawing is vector (`draw(in:)` / an attachment view provider), not a
  bitmap. Core Text hosts get a `CTRunDelegate` whose width is `width`
  and whose ascent and descent are the formula's.
- In-line math becomes one attachment per segment, joined by a space
  whose `.kern` makes it `glue` em: TextKit keeps it within a line
  and drops it at a line end, as TeX discards glue. Where a `\*`'s `×`
  would not fit after its piece, the attachment's bounds (which TextKit
  asks for at each place it tries in a line) take the `×`'s width too,
  so the line breaks before the piece: a line that breaks after it has
  room for the `×`, as TeX counts a discretionary's pre-break material.
  (TextKit ignores an attachment's kern and keeps each advance >= 0, so
  room that only a break keeps cannot be made with kerns.)
  Negative glue (an explicit `\kern` at a break) narrows the piece's
  attachment instead, since a space cannot have a negative advance; the
  ink keeps its width.
- Color: items without a color take the attributed string's
  `.foregroundColor` (so dark mode and tint follow the text).
- Accessibility: each attachment's `accessibilityLabel` is the alt text.
- SwiftUI's `Text` can only concatenate `Text`, including `Text(Image)`.
  The interpolation makes each segment an `Image(size:label:renderer:)`
  (iOS 16 / macOS 13) drawn with `GraphicsContext`, as a `Text` with
  `baselineOffset(-descent)`, joined by `Text(" ")` spaces with tracking
  sized to `glue`. The image's label is the alt text. Limits: the
  wrapper takes a text style or size (SwiftUI's `Font` does not expose its
  point size), resolves Dynamic Type through `UIFontMetrics`, and passes
  the foreground color in; a formula inside `Text` cannot be a link.
- TextKit 2 (`UITextView` / `NSTextView` on iOS 16 / macOS 13 by
  default): the same attachment, sized by
  `attachmentBounds(for:location:textContainer:proposedLineFragment:position:)`
  and drawn by an `NSTextAttachmentViewProvider` (iOS 15 / macOS 12) whose
  view does not clip, so the ink overhang shows. TextKit 1 uses the
  `glyphPosition:characterIndex:` variant of the same method.

#### Android (Kotlin library, AAR)

```kotlin
val math = Renderer()                            // holds the math font, made from the bundled bytes

// A host (any Markdown renderer) building a Spanned, at an in-line formula
// (size and color: the paint's where it is laid out):
builder.append(math.inline(node.latex))                // FormulaSpans + breakable spaces
// at a display formula: a paragraph of its own
builder.append(math.display(node.latex, textSizePx, widthPx))

// A Compose host building an AnnotatedString:
val formula = math.content(node.latex, fontSize, color, face)   // append(formula.text); inlineContent = formula.inline

// Compose
Formula("\\int_0^1 x\\,dx", math, display = true)

// Canvas
formula.draw(canvas, x, baselineY, textSizePx, color)
```

- `FormulaSpan : ReplacementSpan`: `getSize` returns the advance at the
  paint's text size and writes `-ascent`/`descent` into the
  `FontMetricsInt` (so the line grows for tall formulas); `draw` paints at
  the given baseline `y` with the span's color, or the paint's for
  uncolored items. The advance is a whole number of pixels (`getSize`
  returns an `int`); the space after the piece makes up the rest.
- Glyphs are drawn with `Canvas.drawGlyphs` on API 31+, and from the
  outlines as `Path`s below (built once per glyph id per formula).
- In-line math: one span per segment, separated by a space whose
  horizontal scale (`textScaleX`, from a `MetricAffectingSpan`) sizes it
  to `glue`, so `StaticLayout` breaks there and drops it at a line end; a
  no-break space likewise where the penalty is 10000.
- A segment with a `pre_break` is also a `LineHeightSpan`: StaticLayout
  calls `chooseHeight` with each line's range of the paragraph, so the
  span knows whether its line ends right after it, and draws the `×`
  then. The `×` is not reserved (a replacement's width cannot depend on
  the break); a full line's reaches into the end padding.
- Compose's inline content (`InlineTextContent` + `Placeholder`) has no
  "baseline at this offset" alignment. `content` uses
  `PlaceholderVerticalAlign.TextCenter`, whose center is a known distance
  `c = (fontAscent + fontDescent) / 2` from the baseline, y down, with
  Android's signed font metrics (`ascent` negative, `descent` positive,
  as Compose's own placement computes it), and makes the placeholder tall enough,
  `2 × max(ascent + c, descent - c)`, to hold the formula with its
  baseline on the text's; the formula is drawn offset by that much. The
  cost is unused room on one side of tall or deep formulas. The sample's
  tests check the baselines on the JVM and on emulators. The glue is in
  each placeholder's width, and the line does not break at a `\*`.
- Accessibility: a `TtsSpan` with the alt text over each formula; in
  Compose, the placeholder's alternate text.

#### Windows (C++ header over the C ABI, DirectWrite / Direct2D)

```cpp
#include <formula_core.hpp>

fc::Renderer math{factory};                          // loads the bundled font from memory

// A host (any Markdown renderer) building an IDWriteTextLayout, at an in-line formula:
fc::Fragment f = math.fragment(node.latex, sizeDip);
text += f.text();                                    // U+FFFC per piece, the spaces between, an LTR embedding
// ... after creating the layout:
f.apply(layout, position, target, textBrush);        // SetInlineObject per piece, the spaces' widths

// at a display formula: one object as wide as the layout, on a line of its own
fc::Fragment d = math.display(node.latex, sizeDip, widthDip);

// Direct2D
formula.draw(target, baselineOrigin, sizeDip, brush);
```

- `IDWriteInlineObject::GetMetrics` reports `width`, `height = ascent +
  descent` and `baseline = ascent`; `GetOverhangMetrics` reports the ink
  overhang. Break conditions are neutral; the characters between pieces
  carry the penalties, as on the other platforms (U+0020, U+00A0 or
  U+2060, U+2028), inside U+202A … U+202C: DirectWrite does not know the
  isolates. The spaces' widths are set with `SetCharacterSpacing` (no
  advance of their own, the glue as their minimum advance).
- Drawing uses `DrawGlyphRun` per run (the core's runs map 1:1 onto
  `DWRITE_GLYPH_RUN`) and `FillRectangle` / `FillGeometry`. Direct2D's
  `DrawTextLayout` passes an inline object neither its target nor the
  text's brush, so `apply` takes them; a brush set as the range's drawing
  effect takes the brush's place, as for text.
- A `\*`'s `×` is drawn when `HitTestTextPosition` shows a line break
  right after its piece; it is not reserved in the line.
- RAII handles (`fc::Formula`, copies sharing one list) wrap the C ABI,
  so C users and C++ users share one library.
- Accessibility: the hosting control exposes the alt text
  (`fragment.alt()`) through UI Automation (`Name`).

#### Windows (C# over the C ABI, WinUI 3)

```csharp
using FormulaCore;
using FormulaCore.WinUI;

var math = new Renderer();                            // options only; the C ABI holds the font

// A host (any Markdown renderer) building a RichTextBlock, at an in-line formula:
Space space = Fragment.Measure(block.FontFamily);     // a space's advance in the text's font
new Fragment(math.Pieces(node.Latex), sizeDip, ink, space).Append(paragraph.Inlines);

// Reactor: the same fragment's items as RichTextInline records
fragment.Items.Select(i => i.Box is { } box ? InlineUI(box) : ...);

// any XAML element tree
var box = new Box(math.Formula(latex, display: true), sizeDip, ink);
```

- The P/Invoke declarations are generated from `formula-core-ffi`'s
  Rust source at build time (csbindgen, its `csharp` feature), so they
  cannot drift from the C ABI. `FormulaCore` (net8.0) is the
  platform-neutral part: `Renderer`, `Formula` with its `Parts` (runs,
  rules, fills, copied once per array) and `Outline()`, `Piece`,
  `Outcome`; it runs and is tested on Linux too.
- `FormulaCore.WinUI` puts a formula into XAML: a `Box` (a `Canvas`) the
  formula's box in size, with a bottom margin of minus its descent, so an
  `InlineUIContainer` puts it on the baseline. Glyphs are XAML `Glyphs`
  elements by glyph id from the bundled font, which ships next to the app
  as content (`Glyphs` load a font from the app's files only); rules are
  `Rectangle`s and fills `Path`s.
- A `Fragment` is one box per piece, joined by runs of U+0020, U+00A0 or
  U+2060 (or a `LineBreak` at `\\`) in an LTR embedding; a run's
  `CharacterSpacing` makes its space as wide as the glue. XAML does not
  say where it broke a line, so a `\*` shows no `×`, and its line height
  does not grow for a box's descent.
- Accessibility: each box's `AutomationProperties.Name` is the alt text.

#### Web (npm package `formula-core`, TypeScript)

```ts
import { init, Renderer } from "formula-core";
await init();                                     // loads the WASM module
const math = new Renderer();

// A host (any Markdown renderer) building DOM or HTML, at an in-line formula:
node.replaceWith(math.inline(latex));             // DOM: <span class="fc-math"> pieces with inline SVG
el.append(math.display(latex));                   // display math block
// HTML strings, for HTML-string renderers and server-side rendering (Node, no DOM needed)
const html = math.html(latex, { display: false });

// Canvas2D
math.formula(latex).draw(ctx, x, baselineY, fontSizePx);
```

- Each formula is an `inline-block` sized in `em`
  (`width: <advance>em; height: <ascent+descent>em; vertical-align:
  -<descent>em`), so it follows the surrounding `font-size` and sits on
  the baseline with no measuring in JavaScript; the SVG inside overflows
  the box by the ink overhang instead of being clipped, and uses
  `fill="currentColor"` for uncolored items.
- Glyphs are SVG `<path>`s from the outlines (the browser cannot draw a
  glyph by id), shared per page through `<use>` of one hidden `<defs>`
  the page owns (not a library global).
- In-line math: one box per piece with a break opportunity and a gap of
  `glue` em between them.
- Accessibility: `role="math"`, `aria-label` with the alt text; the
  drawing is hidden from assistive technology, but `\ref`/`\eqref` links
  are not, and each is named by the number it shows. Copying gives the
  LaTeX source.

### Data flow of an inline formula (all platforms)

1. The wrapper reads the host text's size in points / pixels / DIPs
   (`UIFont.pointSize`, `Paint.textSize`, the text format's size, CSS
   `em`).
2. `Renderer.pieces(latex)` returns the pieces (segments) in em.
3. Each segment becomes one native inline object with metrics
   `advance = width × size`, `ascent × size` above and `descent × size`
   below the baseline, and its ink overhang reported where the API takes
   it.
4. The text engine lines it up and wraps; the object draws its runs,
   rules and paths at the baseline origin it is given, in the text's
   color unless an item has its own.

## Sample apps, tests and tutorials

Each platform gets a sample app in `samples/<platform>/`. It is three
things at once: the wrapper's integration test, its snapshot test, and
the code the tutorial shows.

| Sample | What it shows | How it is tested in CI |
|---|---|---|
| `samples/web` | A page rendered by a tiny Markdown-like host, DOM and HTML-string paths, `<fc-math>`, Canvas2D | Playwright on Linux (here too) |
| `samples/apple` | A host over the package (iOS and macOS) and a macOS SwiftUI app: an `NSTextView` with TextKit 2, SwiftUI `Text`, Core Graphics drawing | `swift test` on the macOS runner (geometry, screenshots) and `xcodebuild test` on the iOS simulator (geometry) |
| `samples/android` | One app: a `TextView` with spans, Compose `Text` with inline content, `Canvas` drawing; API 31+ and a pre-31 device for the outline path | JVM screenshot tests (Robolectric native graphics) and an emulator job for API 26 and 34 |
| `samples/windows` | A Win32 C++ app: an `IDWriteTextLayout` with inline objects, Direct2D drawing; a WinUI 3 XAML (C++/WinRT) app with `RichTextBlock` | A test binary on the Windows runner that renders off-screen through WIC; the WinUI app is built |
| `samples/windows/dotnet` | Two C# WinUI 3 apps over `FormulaCore.WinUI`: XAML (a `RichTextBlock` built in code-behind) and Reactor (`Microsoft.UI.Reactor`'s `RichTextBlock` records) | Each app runs its tests in itself (`--test`): geometry of the XAML text engine's layout, glyphs against outlines, and `RenderTargetBitmap` screenshots; the wrapper's own tests also on Linux |

The host in every sample is the same small, repo-internal stand-in for
"a Markdown renderer": it splits paragraphs, `*emphasis*`, `[links](…)`,
`# headings`, `$…$` and `$$…$$` and builds the platform's rich text with
the wrapper's fragments, as a real host would. It depends on no
third-party Markdown library, and the API does not depend on it. Every
sample renders the same document, `samples/document.md`: in-line math in
running text, inside emphasis, a link and a heading; tall and deep
formulas that change line heights; forced breaks (`\\`) and long in-line
formulas that wrap; colors (`\color`) next to inherited text color, in
light and dark mode; display math with numbers and `\eqref`; a formula
with an error (noerrors and the host's own fallback); right-to-left text
around a formula.

Snapshot tests come in two layers:

1. **Geometry, exact.** Each sample exports, per formula, the rectangle
   and baseline the platform's text engine gave it, next to the text
   baseline of its line. The test asserts the formula's baseline equals
   the text's (to a device pixel), that its advance and height are the
   core's metrics times the font size, and that wrapping only happens at
   segment boundaries. These do not depend on anti-aliasing, so they are
   strict and the same on every platform.
2. **Pixels, with a tolerance.** A screenshot of the document is
   compared with a golden PNG per platform (and per OS version the
   runner pins), allowing a small per-pixel difference for
   anti-aliasing. Goldens are regenerated like the core's SVG snapshots,
   with `FORMULA_CORE_UPDATE_SNAPSHOTS=1`, and reviewed in the PR diff.

Tutorials (`docs/tutorial/<platform>.md`) quote the sample code instead
of copying it: each snippet comes from a marked region in the sample
(`// tutorial:inline-fragment` … `// end`), and a CI step checks that
every quoted region still exists and matches, so the tutorial can never
show code that no longer compiles.

The core's own checks stay as they are: views (runs, outlines, packed
arrays) in `cargo test`, instruction counts for the packed form in the
gungraun benchmarks.

## Order of work

Each step is its own PR.

1. Core views: runs, outlines, font metrics, alt text, packed form; C,
   UniFFI and WASM accessors for them.
2. Web package, with `samples/web`, its tests and tutorial (testable
   here end to end). This PR also adds `samples/document.md`, the shared
   host and the tutorial-snippet check.
3. Swift package, with `samples/apple`.
4. Android library, with `samples/android`.
5. Windows C++ header, with `samples/windows` (Win32 and WinUI 3 XAML).
6. Windows C# wrapper over the C ABI (declarations generated from the
   Rust source), with `samples/windows/dotnet` (WinUI 3 XAML and Reactor).
7. Later, optional: FindTeX for plain-text hosts.

## Open questions


1. ~~How glyphs are drawn.~~ **Decided:** native glyph runs from the
   bundled font wherever the platform can draw by glyph id (Apple,
   Windows, Android 31+); the core's outlines only where it cannot (web,
   Android below 31).
2. ~~Size relative to the surrounding text.~~ **Decided:** as The
   TeXbook does: math is set at the text's size (`\textfont` at the
   current size; 1 em of the formula is the text's em), with no scaling
   to match x-heights. MathJax's SVG output does the same; its CHTML
   output's `matchFontHeight` is an HTML-output option formula-core does
   not have, so this is not a departure.
3. ~~Platforms and order.~~ **Decided:** web, Swift, Kotlin, Windows
   C++, then a C# / WinUI wrapper. Packages are not published for now
   (SwiftPM, Maven, npm, NuGet later); they are built and tested in the
   repo.
