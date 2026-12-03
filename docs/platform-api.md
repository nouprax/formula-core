# Platform API Design

Status: **agreed architecture** across `formula-core`, its thin FFI/UniFFI/WASM bindings, and the four native platform SDKs.

---

## Goal

A consumer on every platform renders static and interactive math in a few lines of native idioms, mixing formulas seamlessly with surrounding prose through the platform's **native text engine**: each formula sits on the text baseline, reserves its exact ascent and descent, inherits ambient font size and theme colors without relayout, wraps at TeX break points alongside words, and supports sub-millisecond incremental editing via `Session`:

| Platform | Inline in Rich Text | Standalone / Interactive | Native Graphics Stack |
|---|---|---|---|
| **iOS / macOS** (`FormulaCore` SwiftPM) | `NSTextAttachment` (TextKit 1 & 2), `CTRunDelegate` (Core Text), `Text` interpolation (SwiftUI) | `FormulaView` (UIKit / AppKit), `Formula` (SwiftUI), `Session` editor view | `CTFontDrawGlyphs`, `CGContext`, `CGPath` |
| **Android** (`formula-core-android` AAR) | `ReplacementSpan` (`TextView`, `StaticLayout`), `InlineTextContent` (Jetpack Compose) | `FormulaView`, `Formula` composable, `Drawable`, `Session` editor | `android.graphics.Canvas`, `Path` (`FCGO`), `Canvas.drawGlyphs` (API 31+) |
| **Windows C++** (`formula_core.hpp`) | `IDWriteInlineObject` (`IDWriteTextLayout`) | Offscreen WIC / Direct2D surfaces, `fc::Session` | Direct2D `DrawGlyphRun` (`DWRITE_GLYPH_RUN`), `ID2D1PathGeometry` |
| **Windows .NET** (`FormulaCore`, `FormulaCore.WinUI`) | `InlineUIContainer` (`RichTextBlock` XAML & Reactor) | `Box` (`Canvas`), `Session` | WinUI 3 XAML `Glyphs`, `Rectangle`, `Path` |
| **Web** (`formula-core` TypeScript + WASM) | `inline-block` `<span class="fc-math">` with inline SVG, DOM / SSR HTML fragments, `<fc-math>` | Display block, Canvas2D painter, `Session` live editor | Canvas2D `Path2D` (`FCGO`), SVG DOM (`<defs>` + `<use>`) |

Core architectural invariants:
* **Single Unified IR**: Everything is driven by the **Composition IR** (`IR_VERSION = 1`, see [ir.md](file:///home/antigravity/nouprax/formula-core/docs/ir.md)) in deterministic `Q16.16` fixed-point `EmUnit`s (`ONE_EM = 65_536`, `u` rightward, `v` upward from baseline) serialized via `FCTP` (command tape) and `FCGO` (deduplicated glyph outlines).
* **Zero Process-Level Global State**: No hidden library globals or background threads. `Renderer` holds immutable options; `Session` owns per-editor incremental caches (`CstNode`, `SemanticCache`, `ComposeCache`).
* **Deterministic Performance**: Instruction counts are gated in CI via Callgrind (`gungraun`); incremental keystrokes in `Session` reuse unchanged subtrees in sub-millisecond time.

---

## Two Host Modes: Static Markdown Rendering & Live `Session` Editing

### 1. Markdown & Rich-Text Rendering (`Renderer` + `Formula`)

The primary document consumer is a **Markdown or rich-text library** that parses prose (`$…$`, `$$…$$`, ```` ```math ````), hands each formula to `Renderer`, and inserts native text building blocks into its output:

* **Per-formula local styling**: Each formula takes the host text style at its insertion point (font size, foreground color, and container width for displays). As in *The TeXbook*, `1 em` of math equals `1 em` of the surrounding text (`ONE_EM = 65_536`).
* **Native line-wrapping pieces**: `Renderer.pieces(latex)` cuts inline math at TeX's top-level relation (`500`) and binary-operator (`700`) break points into segments. Wrappers join them with breakable spaces sized to `glue` em (`-10000` -> forced line break `U+2028` / `\n` / `<br>`; `10000` -> non-breaking `U+00A0` / `U+2060`), so the platform text engine wraps inline formulas naturally with surrounding words. Discretionary `\*` (`penalty = 50`) draws its `discretionary` `×` only when post-layout line inspection shows the line actually wrapped immediately after that piece.
* **Document-wide numbering & forward references**: `Renderer.document(...)` lays out all formulas on a page in order, advancing equation numbers and resolving forward `\ref` / `\eqref` `LinkArea`s automatically.
* **Zero-relayout theme switching**: Uncolored ink uses `PaintToken::Inherit` (host foreground), while semantic colors (`PaintToken::Semantic(ThemeSlot)`) resolve at paint time to dynamic platform colors or CSS variables, so toggling light/dark mode never re-parses or re-composes TeX.
* **Accessibility & copy/paste**: Every rendered fragment carries `alt` (whitespace-normalized TeX source) for VoiceOver, TalkBack, UI Automation, and ARIA `role="math"`, and copies back as TeX source where supported.

### 2. Interactive Live Math Editing (`Session`)

Interactive formula editors, notebooks, and live preview panes hold a stateful `Session` instance (`crates/formula-core/src/session.rs`) backed by the 3-stage incremental pipeline (`CST` -> `Semantic IR` -> `Frame` / `Snapshot` / `RenderTape`):

```text
Session(mode) / Session.withText(src, mode)   // Disp (block) or Inline ($...$)
  .source   -> String                         // Current UTF-8 TeX source buffer
  .reset(src)                                 // Replace full source while keeping Stage-2/3 caches
  .edit(delStart, delEnd, insertText)         // Apply UTF-8 byte edit in sub-ms time
  .bounds   -> Bounds { width, ascent, descent, start, end }  // Q16.16 EmUnit metrics
  .stats    -> StepStats                      // Rebuilt vs. reused CST, Semantic, Frame & TableCell counts
  .tape     -> FCTP bytes / [FlatCmd]         // Painting-order command tape (+ TapeDiff prefix/suffix)
  .outlines -> FCGO bytes                     // Deduplicated vector outlines for distinct shape_ids
  .hit(u, v) -> HitOutcome                    // Pointer (u-right, v-up EmUnit) -> UTF-8 byte offset & CaretSide
  .caret(utf8Offset, side) -> CaretBox        // Scaled visual caret bar [u] × [v_base - descent, v_base + ascent]
  .selection(startUtf8, endUtf8) -> [RectBox] // Baseline-coalesced highlight rectangles in EmUnit
```

Naming convention across bindings: public functions, properties, and parameters use concise single words where clear (`tape`, `outlines`, `pieces`, `start`, `end`, `source`, `reset`, `edit`, `bounds`, `stats`, `hit`, `caret`, `selection`), while Rust, C, and C++ preserve idiomatic `snake_case`.

---

## Three-Layer Architecture & Wire Consumption (`FCTP` + `FCGO`)

```text
formula-core (Rust)     3-stage pipeline: CST ──► Semantic IR ──► Composition IR (Frame / Snapshot)
                        Emits RenderTape (FCTP), ShapeOutlines (FCGO), and spatial queries
        │
bindings (thin)         formula-core-ffi (C ABI) / formula-core-uniffi (Swift, Kotlin) / formula-core-wasm (JS/TS)
                        Opaque Renderer, Formula, and Session handles; 4-byte-aligned binary buffers & #[repr(C)] pods
        │
platform SDKs           Swift (FormulaCore), Kotlin (formula-core-android), C++ (formula_core.hpp),
                        C# (FormulaCore + FormulaCore.WinUI), TypeScript (formula-core npm)
```

### Consuming `FCTP` and `FCGO` Across FFI

1. **`FCTP` Command Tape** (`RenderTape::encode_tape()` / `#[repr(C)]` `&[FlatCmd]`):
   * Carries formula metrics (`width`, `ascent`, `descent`, `ink_start`, `ink_end` in `Q16.16` `EmUnit`), followed by `FlatCmd` records in exact back-to-front painting order (`FillRect=0`, `StrokeRect=1`, `DrawChar=2`, `DrawLine=3`, `FillContour=4`), `28`-byte `PathStep` records for contours, `EqMark` annotations, and `LinkArea` hit regions.
   * Every `DrawChar` supplies **both** `shape_id: u16` (exact OpenType glyph index in bundled `NewCMMath`, including `MATH` size variants and assembly pieces) and `slot: FontSlot` + `codepoint: u32`.
2. **`FCGO` Glyph Outlines** (`ShapeOutlines::encode()`):
   * Carries deduplicated vector outlines sorted by `shape_id` (`ids`, `verb_start`, `coord_start`, `verbs`, `coords`) for platforms that render paths (`Path2D` on Web, `android.graphics.Path` on Android).
3. **`v`-Up to Host Coordinate Conversion**:
   * Composition IR coordinates use `(0, 0)` at the left baseline origin with `+u` rightward and **`+v` upward**.
   * Converting `EmUnit` to host device/CSS units at font size `S`:
     ```text
     scale_px = S / 65536.0
     // On y-down canvases (Android Canvas, Web Canvas2D/SVG, Windows Direct2D & XAML, UIKit):
     x = origin_x + cmd.u * scale_px
     y = baseline_y - cmd.v * scale_px
     rect_left   = origin_x + cmd.u * scale_px
     rect_top    = baseline_y - (cmd.v + cmd.ascent) * scale_px
     rect_width  = cmd.width * scale_px
     rect_height = (cmd.ascent + cmd.descent) * scale_px

     // Inverse mapping for pointer hit-testing into Session.hit(u, v):
     u = round((pointer_x - origin_x) * 65536.0 / S)
     v = round((baseline_y - pointer_y) * 65536.0 / S)
     ```
   * Unflipped Core Graphics contexts (`CGContext` on macOS) have native `+y` upward, so `y = baseline_y + cmd.v * scale_px` directly without negation (and pointer hits use `(pointer_y - baseline_y)`).

| Platform | Glyph Strategy | Bundled Font Loading | Outline / Contour Path API |
|---|---|---|---|
| **Apple (iOS / macOS)** | `CTFontDrawGlyphs` by `shape_id` (`CGGlyph`) | `CTFontManagerCreateFontDescriptorFromData` (in-memory, zero global registration) | `CGMutablePath` (`FillContour` `PathStep`s & `formula.path`) |
| **Android** | `FCGO` `Path` cache by `shape_id` via `Canvas.drawPath` (all APIs); `Canvas.drawGlyphs` on API 31+ | `Font.Builder(ByteBuffer)` (API 29+) | `android.graphics.Path` (`Path.FillType.WINDING` = nonzero) |
| **Web** | `FCGO` `Path2D` cache (Canvas2D) & `<defs><path>` + `<use>` (SVG) | Optional `FontFace` for fallback `<text>` | `Path2D` (`ctx.fill(p, "nonzero")`) / SVG `<path fill-rule="nonzero">` |
| **Windows C++** | `ID2D1RenderTarget::DrawGlyphRun` (`DWRITE_GLYPH_RUN` from `shape_id`) | `IDWriteInMemoryFontFileLoader` (Win10 1703+) | `ID2D1PathGeometry` (`D2D1_FILL_MODE_WINDING`) |
| **Windows .NET (WinUI 3)** | XAML `Glyphs` element (`Indices` from `shape_id`) | Bundled app font asset | XAML `Path` / `PathGeometry` (`FillRule.Nonzero`) |

---

## Platform SDK Specifications

### 1. Apple — Swift Package `FormulaCore` (iOS & macOS)

```swift
import FormulaCore

let math = Renderer()                            // Holds CTFont created in-memory from bundled NewCMMath

// Rich-text Markdown integration (TextKit 1 & 2):
output.append(try math.inline(node.latex, font: currentFont))
let block = try math.display(node.latex, font: currentFont, width: containerWidth)
output.append(block.string)

// SwiftUI integration:
Text("Euler: \(try math.inline("e^{i\\pi}+1=0", font: .body))")
Formula("\\int_0^1 x^2\\,dx", mode: .display)

// Core Graphics direct tape painting (v-up native in unflipped CGContext):
formula.draw(in: ctx, at: baselineOrigin, fontSize: 17, color: .label)

// Interactive live editing Session:
let session = Session(source: "\\frac{a+b}{c}", display: true)
session.edit(range: 6..<7, replacement: "x_1")
let hit = session.hit(u: uEm, v: vEm)
let caret = session.caret(offset: hit.utf8Offset, side: hit.side)
let highlights = session.selection(range: 6..<9)
```

* **`FCTP` Execution & Coordinates**: `FormulaCore` decodes `FCTP` (`FlatCmd` and `PathStep` records). Consecutive `DrawChar` commands with matching `(scale, ink)` are batched into `CGGlyph` (`shape_id`) and `CGPoint` arrays for a single `CTFontDrawGlyphs` call. In an unflipped `CGContext` (`+y` up), `(u, v)` maps directly to `(origin.x + em(u) * size, origin.y + em(v) * size)`. In flipped UIKit / SwiftUI `GraphicsContext` contexts (`+y` down), the painter saves the GState, translates to `(origin.x, baselineY)`, and flips vertically around each glyph baseline or negates `v` (`y = -v`) for `FillRect`, `StrokeRect`, `DrawLine`, and `CGMutablePath` contours (`CGPathFillRule.winding`).
* **Theme Tokens**: `PaintToken::Inherit` uses the attributed string's `.foregroundColor` (or SwiftUI foreground style); `PaintToken::Semantic(ThemeSlot)` resolves dynamically against `UIColor` / `NSColor` semantic traits.
* **TextKit 1 & 2 Attachments**: `NSTextAttachment` reports layout `bounds = CGRect(x: 0, y: -em(descent) * size, width: em(width) * size, height: em(ascent + descent) * size)` (`y` up from baseline), while `NSTextAttachmentViewProvider` draws unclipped so italic `[ink_start, ink_end]` overhang is never truncated. Breakable `glue` uses kerning on inter-piece spaces, and `accessibilityLabel` exposes `alt`.

### 2. Android — Kotlin AAR `formula-core-android` (Views & Jetpack Compose)

```kotlin
val math = Renderer()

// Spanned rich text (TextView / StaticLayout):
builder.append(math.inline(node.latex))
builder.append(math.display(node.latex, textSizePx, widthPx))

// Jetpack Compose AnnotatedString + InlineTextContent:
val item = math.content(node.latex, fontSize, color, typeface)

// Standalone Compose & Canvas:
Formula("\\int_0^1 x^2\\,dx", math, display = true)
formula.draw(canvas, originX, baselineY, textSizePx, color)

// Interactive live editing Session:
val session = Session.withSource("\\frac{a+b}{c}", dispMode = true)
session.edit(6u, 7u, "x_1")
val caret = session.caret(6u, upstream = false)
val rects = session.selection(6u, 9u)
```

* **`FCTP` + `FCGO` Execution & `v`-Up Conversion**: `FCGO` outlines are decoded once per formula/session into unit-em `android.graphics.Path` objects indexed by `shape_id` (`Path.FillType.WINDING` = nonzero rule). During `draw(canvas, originX, baselineY, textSizePx, color)`, each `FlatCmd` converts `Q16.16` `EmUnit` via `px = emUnit * (textSizePx / 65536f)` and negates `v` (`canvasY = baselineY - vPx`):
  * `DrawChar`: transforms the cached `shape_id` `Path` by `(scale / 65536f) * textSizePx` and translates to `(originX + uPx, baselineY - vPx)` via `Canvas.drawPath` (or batches `shape_id`s into `Canvas.drawGlyphs` on API 31+).
  * `FillRect` / `StrokeRect`: draws `RectF(originX + uPx, baselineY - (vPx + ascentPx), originX + uPx + widthPx, baselineY - (vPx - descentPx))` (`DashPathEffect` when `dashed != 0`).
  * `DrawLine`: strokes diagonal(s) across the command box per `dir_mask`.
  * `FillContour`: builds a `Path` (`WINDING`) from `steps[step_start .. step_start + step_count]` with `(originX + step.u * k, baselineY - step.v * k)`.
* **Span & Compose Alignment**: `FormulaSpan : ReplacementSpan, LineHeightSpan` reports integer advance and `-ascent` / `+descent` font metrics, joining inline pieces with `textScaleX`-sized spaces. In Compose, `InlineTextContent` uses `PlaceholderVerticalAlign.TextCenter` and offsets the baseline mathematically so the formula baseline aligns to the pixel with surrounding text. `TtsSpan` and `Placeholder` alternate text expose `alt`.

### 3. Windows — C++ (`formula_core.hpp`) & .NET 8 / WinUI 3 (`FormulaCore`)

#### C++ DirectWrite / Direct2D (`platforms/windows/include/formula_core.hpp`)

```cpp
#include <formula_core.hpp>

fc::Renderer math{dwriteFactory};                    // Loads bundled NewCMMath via IDWriteInMemoryFontFileLoader

// DirectWrite inline rich text:
fc::Fragment frag = math.fragment(node.latex, sizeDip);
text += frag.text();
frag.apply(textLayout, position, d2dTarget, textBrush);

// Direct2D standalone painting:
formula.draw(d2dTarget, baselineOriginDip, sizeDip, textBrush);

// Interactive live editing Session:
fc::Session session{"\\sqrt{x^2 + 1}", fc::MathMode::Disp};
session.edit(6, 9, "y^2");
auto tape = session.tape();                          // Zero-copy span<const FcFlatCmd>
auto hit = session.hit(uEm, vEm);
```

* **`FCTP` Execution & `v`-Up Conversion**: Wraps `formula-core-ffi` with RAII handles. Consecutive `DrawChar` commands sharing `(scale, ink)` are grouped on the fly into `DWRITE_GLYPH_RUN` (`glyphIndices` populated directly from `shape_id`, zero-advance array with explicit baseline offsets or per-run positioning) and rendered via `ID2D1RenderTarget::DrawGlyphRun` at `(origin.x + em(u) * sizeDip, origin.y - em(v) * sizeDip)`. `FillRect` / `StrokeRect` map to `FillRectangle` / `DrawRectangle` (`top = origin.y - em(v + ascent) * sizeDip`, `bottom = origin.y - em(v - descent) * sizeDip`); `FillContour` builds an `ID2D1PathGeometry` with `D2D1_FILL_MODE_WINDING` and negated `v` control/end coordinates.
* **`IDWriteInlineObject`**: Reports `width`, `height = ascent + descent`, `baseline = ascent`, and `GetOverhangMetrics` from `[ink_start, ink_end]`.

#### C# .NET 8 & WinUI 3 (`platforms/windows/dotnet`)

```csharp
using FormulaCore;
using FormulaCore.WinUI;

var math = new Renderer();
var box = new Box(math.Formula(latex, display: true), sizeDip, foregroundBrush);

// Interactive Session (cross-platform net8.0 + WinUI 3):
using var session = new Session("\\frac{1}{x+1}", display: true);
session.Edit(9, 12, "x^2+1");
ReadOnlySpan<FlatCmd> cmds = session.Tape();
CaretBox caret = session.Caret(10, CaretSide.Downstream);
```

* `csbindgen` generates P/Invoke declarations directly from `formula-core-ffi` at build time so managed types never drift from Rust `#[repr(C)]` layouts. `FormulaCore` (`net8.0`) decodes `FCTP` and `FCGO` on both Windows and Linux; `FormulaCore.WinUI` renders `DrawChar` via XAML `Glyphs` (`Indices` by `shape_id`), `FillRect`/`StrokeRect` via `Rectangle`, and `FillContour`/`DrawLine` via `Path` (`FillRule.Nonzero`), positioning elements on a `Canvas` with `Canvas.Top = em(rootAscent - v) * sizeDip`.

### 4. Web — TypeScript + WASM (`platforms/web`, npm `formula-core`)

```ts
import { init, Renderer, Session } from "formula-core";
await init();

const math = new Renderer();

// Rich-text DOM & SSR HTML strings:
node.replaceWith(math.inline(latex));             // <span class="fc-math"> pieces with inline SVG
el.append(math.display(latex));
const html = math.html(latex, { display: false }); // Pure string output for Node / SSR

// Canvas2D direct painting (FCTP + FCGO Path2D):
math.formula(latex).draw(ctx, originX, baselineY, fontSizePx);

// Interactive live editing Session:
const session = Session.withSource("\\sum_{i=1}^{n} x_i", true);
session.edit(12, 13, "N");
const hit = session.hit(uEm, vEm);
const caret = session.caret(hit.utf8Offset, hit.side);
const selection = session.selection(6, 13);
```

* **`FCTP` + `FCGO` Execution & `v`-Up Conversion**:
  * **Canvas2D**: Reads `FCTP` via `DataView` / `Int32Array` without JSON serialization, and caches one `Path2D` per distinct `shape_id` from `FCGO`. For `DrawChar`, applies `ctx.setTransform` scaling by `(cmd.scale / 65536) * fontSizePx` at `(originX + (cmd.u / 65536) * fontSizePx, baselineY - (cmd.v / 65536) * fontSizePx)` and calls `ctx.fill(glyphPath, "nonzero")`. `FillContour` builds a `Path2D` from `PathStep`s (`y = baselineY - (step.v / 65536) * fontSizePx`) filled with `"nonzero"`.
  * **DOM / Inline SVG**: Sizes outer `<span class="fc-math">` in CSS `em` (`width: <width>em; height: <ascent+descent>em; vertical-align: -<descent>em`) with unclipped SVG overflow covering `[ink_start, ink_end]`. Distinct `shape_id` outlines live in a per-container `<defs>` referenced via `<use>`, with `PaintToken::Inherit` mapped to `fill="currentColor"` and `PaintToken::Semantic(slot)` mapped to `var(--fc-token-*, <fallback>)` for zero-JS CSS dark mode.
  * **Accessibility**: Sets `role="math"` and `aria-label` (`alt`), preserves clickable `\ref`/`\eqref` `<a>` overlays from `LinkArea`, and intercepts `copy` events to place TeX source on the clipboard.

---

## Inline Formula Data Flow (All Platforms)

1. Read ambient host font size `S` in points / pixels / DIPs (`UIFont.pointSize`, `Paint.textSize`, DirectWrite font size, or CSS `1em`).
2. Obtain `Renderer.pieces(latex)` (or `Session` snapshot for an inline editor).
3. Wrap each piece in a native inline attachment reporting `advance = (width / 65536.0) * S`, `ascent = (ascent / 65536.0) * S`, `descent = (descent / 65536.0) * S`, and ink overhang `[ink_start, ink_end]`, separated by breakable glue spaces of `glue * S`.
4. When the host text engine invokes the attachment's paint callback at `(originX, baselineY)`, iterate `FCTP` in order, converting `(u, v)` (`+v` up) to host coordinates and resolving `PaintToken::Inherit` / `PaintToken::Semantic` against the host's live foreground and theme palette.

---

## Sample Apps, Verification & Tutorials

Each platform SDK ships with an end-to-end sample in `samples/<platform>/` that serves simultaneously as integration test, visual snapshot harness, and tutorial snippet source (`docs/tutorial/<platform>.md`):

| Sample | Coverage | CI Verification |
|---|---|---|
| `samples/web` | Markdown-like DOM & SSR host, `<fc-math>`, Canvas2D `Path2D`, interactive `Session` | Playwright on Linux (exact baseline/advance geometry + pixel goldens) |
| `samples/apple` | macOS & iOS TextKit 2 `NSTextView`/`UITextView`, SwiftUI `Text`, Core Graphics, `Session` | `swift test` on macOS & `xcodebuild test` on iOS Simulator |
| `samples/android` | `TextView` spans, Compose `InlineTextContent`, `Canvas` (`FCGO` `Path` & API 31+ glyphs), `Session` | Robolectric native graphics JVM tests + Android API 26 & 34 emulators |
| `samples/windows` | Win32 C++ `IDWriteTextLayout` + Direct2D (`FCTP` + `DrawGlyphRun`) & WinUI 3 XAML | Offscreen WIC geometry & pixel test binary on Windows runner |
| `samples/windows/dotnet` | C# WinUI 3 XAML & Reactor apps over `FormulaCore` + `FormulaCore.WinUI` | Self-hosted `--test` geometry & `RenderTargetBitmap` goldens + Linux `net8.0` unit tests |

All samples render `samples/document.md` and verify two strict layers:
1. **Exact Geometry**: Asserts to device-pixel precision that every formula's baseline matches the host text line's baseline, advance and vertical bounds match `(Bounds / 65536.0) × fontSize`, and line wraps occur solely at piece boundaries.
2. **Pixel Goldens**: Compares rendered light/dark mode screenshots against pinned golden PNGs (`FORMULA_CORE_UPDATE_SNAPSHOTS=1` to update).

---

## Resolved Design Decisions

1. **Glyph Rendering Strategy**: Native glyph runs by `shape_id` from bundled `NewCMMath` wherever the platform exposes glyph-index drawing (Apple `CTFontDrawGlyphs`, Windows `DrawGlyphRun` & XAML `Glyphs`, Android API 31+ `Canvas.drawGlyphs`); deduplicated `FCGO` vector outlines (`Path2D`, `android.graphics.Path`, SVG `<path>`) everywhere else.
2. **Font Sizing Relative to Prose**: Follows *The TeXbook* and MathJax SVG output (`1 em` of math == `1 em` of surrounding text, with zero heuristic x-height rescaling).
3. **Color & Theme Adaptation**: `PaintToken::Inherit` and `PaintToken::Semantic(ThemeSlot)` defer theme resolution to paint time so dark/light mode transitions require zero TeX re-parsing or re-layout.
