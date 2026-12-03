# Composition IR (`IR_VERSION = 1`)

The **Composition IR** is the sole platform-independent layout, painting, and interactive editing contract between `formula-core` and host SDKs (Apple Swift/CoreText/CoreGraphics, Android Kotlin/Canvas, Web TypeScript/WASM/Canvas2D/SVG, and Windows C++/C# DirectWrite/Direct2D/WinUI 3).

Rust definitions live in `crates/formula-core/src/ir.rs` (hierarchical `Frame` tree, `EmUnit`, `FontSlot`, `PaintToken`, `IrElement`) and `crates/formula-core/src/tape.rs` (`Snapshot`, flat `#[repr(C)]` `RenderTape`, `ShapeOutlines`, binary `FCTP`/`FCGO` wire codecs, and spatial queries). Any breaking change increments `IR_VERSION` (`1`).

Host renderers never parse TeX, never read OpenType `MATH` tables, and never invoke platform text shapers on math glyphs.

---

## 1. Coordinate System & Deterministic `EmUnit` (`Q16.16`)

### Fixed-Point `EmUnit`

All coordinates, box dimensions, rule thicknesses, and scale factors are represented in deterministic signed 32-bit `Q16.16` fixed-point em units (`pub type EmUnit = i32`), eliminating floating-point associativity drift across architectures and incremental edits:

| Constant | Value (`EmUnit`) | Meaning |
|---|---:|---|
| `IR_VERSION` | `1` | Wire and structural version of Composition IR, `FCTP`, and `FCGO`. |
| `ONE_EM` | `65_536` | `1.0 em` (`2^16`) of the surrounding base font size. |
| `HALF_EM` | `32_768` | `0.5 em` (`2^15`). |
| `ONE_PT` | `6_554` | One TeX point (`0.1 em` at a nominal `10 pt` design size). |
| `MAX_DIMEN` | `107_374_182` | TeX `\maxdimen` (`16383.99999 pt` ≈ `1638.4 em`). Intermediates clamp safely to `±20 * MAX_DIMEN` via `em_clamp`. |

Exact 64-bit symmetric integer arithmetic helpers (`em_add`, `em_sub`, `em_mul`, `em_div`, `em_ratio`, `em_from_font_units`) guarantee bit-identical layout on x86_64, ARM64, and `wasm32`. At host rasterization boundaries, `em_to_f32(val)` converts to floating-point em via `val as f32 / 65536.0` (multiply by host font size in points, pixels, or DIPs).

### Baseline-Relative `u`-Right, `v`-Up Axes

* **Origin `(0, 0)`**: The intersection of the left reference edge and the formula's mathematical **baseline**.
* **Horizontal `u` (`du`)**: Grows **rightward** (`+u` right, `-u` left).
* **Vertical `v` (`dv`)**: Grows **upward** from the baseline (`+v` above baseline, `-v` below baseline).
* **Host `y`-down conversion**: Renderers whose native canvas uses `y`-down coordinates (Android `Canvas`, HTML5 Canvas2D, SVG, Direct2D, UIKit) negate `v`:
  ```text
  y = -v
  screen_x = origin_x + (u / 65536.0) * font_size
  screen_y = baseline_y - (v / 65536.0) * font_size
  ```
  An axis-aligned box spanning `[u, u + width] × [v - descent, v + ascent]` maps in `y`-down screen space to top-left `(u, -(v + ascent))` with width `width` and height `ascent + descent`. Unflipped Core Graphics contexts (`CGContext` on macOS) use `v`-up directly (`y = +v`).

### Advance vs. Ink Bounds (`Bounds`, `ink_start`, `ink_end`)

```rust
#[repr(C)]
pub struct Bounds {
    pub width: EmUnit,
    pub ascent: EmUnit,
    pub descent: EmUnit,
}
```

* `width` is the **typographic advance**: where inline text following the formula begins.
* `ascent` (`>= 0`) extends upward above `(0, 0)` to `+ascent`; `descent` (`>= 0`) extends downward below `(0, 0)` to `-descent`. Total vertical span is `Bounds::extent_v() = em_add(ascent, descent)`.
* All painted ink lies horizontally within `u ∈ [ink_start, ink_end]` (`ink_start <= 0`, `ink_end >= bounds.width`) and vertically within `v ∈ [-descent, +ascent]`. Italic glyphs frequently overhang their advance box (for example, italic *V* in New Computer Modern Math advances `0.583 em` while its ink reaches `0.769 em`).
* **Sizing rule**: Inline text attachments report `width`, `ascent`, and `descent` to the host text engine, while views, offscreen bitmaps, and SVG `viewBox`es size their visual bounds from `[ink_start, ink_end] × [-descent, +ascent]` without clipping overhang.

---

## 2. Dual Font Addressing (`FontSlot` + `shape_id: u16`)

Every character or extensible glyph piece (`IrElement::CharAtom` and `FlatOp::DrawChar`) carries **both** font-addressing representations simultaneously:

1. **Semantic Split-Font Slot (`slot: FontSlot`) + Unicode Codepoint (`codepoint: u32`)**
   * `FontSlot` (`#[repr(u8)]`, `0..=20`, 21 semantic slots) identifies the typographic alphabet/size family for split-font hosts, diagnostics, accessibility, and copy/paste:

     | Discriminant | `FontSlot` Variant | Role |
     |---:|---|---|
     | `0` | `MainRegular` | Upright Roman digits, punctuation, operators (`\mathrm`) |
     | `1` | `MainBold` | Bold upright (`\mathbf`) |
     | `2` | `MainItalic` | Text/math italic (`\mathit`) |
     | `3` | `MainBoldItalic` | Bold text italic |
     | `4` | `MathItalic` | Default mathematical italic variables (*x* = `U+1D465`) |
     | `5` | `MathBoldItalic` | Bold mathematical italic (`\boldsymbol`) |
     | `6` | `Size1Regular` | Fixed/stepped delimiter & operator size 1 (`\big`) |
     | `7` | `Size2Regular` | Fixed/stepped delimiter & operator size 2 (`\Big`) |
     | `8` | `Size3Regular` | Fixed/stepped delimiter & operator size 3 (`\bigg`) |
     | `9` | `Size4Regular` | Fixed/stepped delimiter & operator size 4 (`\Bigg`) |
     | `10` | `AmsRegular` | AMS symbols and double-struck (`\mathbb`, `amssymb`) |
     | `11` | `CalRegular` | Calligraphic (`\mathcal`) |
     | `12` | `CalBold` | Bold calligraphic |
     | `13` | `FrakRegular` | Fraktur (`\mathfrak`) |
     | `14` | `FrakBold` | Bold Fraktur |
     | `15` | `SansRegular` | Sans-serif upright (`\mathsf`) |
     | `16` | `SansBold` | Sans-serif bold |
     | `17` | `SansItalic` | Sans-serif italic |
     | `18` | `MonoRegular` | Monospace (`\mathtt`, `\verb`) |
     | `19` | `ScriptRegular` | Formal script (`\mathscr`) |
     | `20` | `TextFallback` | Host Unicode text fallback (non-math scripts / CJK in `\text`) |

2. **Exact OpenType Glyph ID (`shape_id: u16`)**
   * Exact glyph index in the active `MathFont` (bundled **New Computer Modern Math**, exposed as static OpenType bytes via `BUNDLED_FONT_DATA` / `fc_bundled_font_data` / `font()`).
   * Includes OpenType `MATH` vertical/horizontal size variants (`vert`/`horiz` glyph variants), stretchy glyph assembly pieces (radical extenders, curly brace tips/middle/bars, extensible arrow shafts that have no standalone Unicode scalar — `codepoint` holds the base character), and stylistic alternates.
   * Native glyph renderers (`CTFontDrawGlyphs`, DirectWrite `DrawGlyphRun`, XAML `Glyphs`, Android API 31+ `Canvas.drawGlyphs`) draw directly by `shape_id` at `scale` (`scale / 65536.0 × font_size`). Path-based renderers (Web Canvas2D `Path2D`, SVG, Android `Canvas.drawPath`) look up the pre-extracted vector outline for `shape_id` in `ShapeOutlines` (`FCGO`). When `shape_id == 0` (e.g., unmapped `TextFallback` characters), the host falls back to rendering `codepoint` in `slot`.

---

## 3. Design-Token Color Model (`PaintToken` & `ThemeSlot`)

Colors on ink, background surfaces, and borders are represented by `PaintToken`:

```rust
#[repr(C)]
pub enum PaintToken {
    Inherit,
    Semantic(ThemeSlot),
    FixedSrgb(u8, u8, u8, u8),
}
```

* **`PaintToken::Inherit`** (`paint_kind = 0`): Zero-overhead default. Inherits enclosing `Frame::ink` and resolves at the root to the host's ambient text foreground color (`currentColor`, `.foregroundColor`, `Paint.color`, `ID2D1Brush`). On `Frame::surface`, `Inherit` means transparent (no background fill).
* **`PaintToken::Semantic(ThemeSlot)`** (`paint_kind = 1`): Design-token slot (`#[repr(u8)]`, `0..=11`) resolved **at paint time** by the host to platform UI colors or CSS custom properties, enabling **zero-relayout dark/light theme switching**:

  | Discriminant | `ThemeSlot` Variant | Default sRGB `(r, g, b, a)` (`default_channels()`) | Typical Usage |
  |---:|---|---|---|
  | `0` | `InkPrimary` | `(0, 0, 0, 255)` | Explicit primary foreground reset |
  | `1` | `InkMuted` | `(128, 128, 128, 160)` | Muted placeholders / secondary chrome |
  | `2` | `ErrorStroke` | `(255, 0, 0, 255)` | Malformed syntax / `noerrors` border & text |
  | `3` | `ErrorSurface` | `(255, 255, 0, 255)` | Malformed syntax / `noerrors` fill surface |
  | `4` | `TokenRed` | `(255, 0, 0, 255)` | Semantic red (`\color{red}` token mapping) |
  | `5` | `TokenBlue` | `(0, 0, 255, 255)` | Semantic blue |
  | `6` | `TokenGreen` | `(0, 128, 0, 255)` | Semantic green |
  | `7` | `TokenOrange` | `(255, 165, 0, 255)` | Semantic orange |
  | `8` | `TokenPurple` | `(128, 0, 128, 255)` | Semantic purple |
  | `9` | `TokenCyan` | `(0, 255, 255, 255)` | Semantic cyan |
  | `10` | `TokenYellow` | `(255, 255, 0, 255)` | Semantic yellow |
  | `11` | `TokenNeutral` | `(0, 0, 0, 255)` | Semantic neutral / monochrome |

* **`PaintToken::FixedSrgb(r, g, b, a)`** (`paint_kind = 2`): Explicit sRGB channels (`a = 255` opaque) produced by hex literals (`#rgb`, `#rrggbb`, `#rrggbbaa`), numeric color models (`rgb`, `RGB`, `gray`), `\definecolor` custom colors, the 68 case-sensitive `dvipsnames`, and 148 case-insensitive CSS named shades.

---

## 4. Hierarchical `Frame` Tree & `IrElement`

Stage 3 of `formula-core` composes formulas into an immutable, `Arc`-shared tree of **origin-relative (`(0, 0)`), span-relative (`0..src_len`)** `Frame` containers:

```rust
pub struct Frame {
    pub role: FrameRole,
    pub bounds: Bounds,
    pub ink: PaintToken,
    pub surface: PaintToken,
    pub border: Option<BorderSpec>,
    pub edit_zone: bool,
    pub items: Arc<[ChildItem]>,
}

pub struct ChildItem {
    pub du: EmUnit,          // Parent-relative horizontal offset (+ right)
    pub dv: EmUnit,          // Parent-relative vertical baseline offset (+ up)
    pub rel_src_start: u32,  // Parent-relative UTF-8 byte start
    pub src_len: u32,        // UTF-8 byte span length of this item
    pub content: IrElement,
}

#[repr(C)]
pub struct BorderSpec {
    pub thickness: EmUnit,
    pub dashed: bool,
    pub ink: PaintToken,
}
```

Because neither `Frame` nor `ChildItem` stores absolute coordinates or absolute document byte offsets, inserting characters before an expression or shifting a matrix column horizontally reuses existing `Arc<Frame>` subtrees in `O(1)` without rebuilding their interiors. `Frame` implements an explicit iterative heap-stack `Drop` so deeply nested trees (2,000+ levels) never overflow small native or WebAssembly stacks.

### `FrameRole` (`#[repr(u8)]`)

| Discriminant | Variant | Meaning |
|---:|---|---|
| `0` | `Row` | Horizontal math list (root formula, numerator/denominator sequence, script body) |
| `1` | `GroupScope` | Explicit `{ ... }` or `\begingroup ... \endgroup` scope |
| `2` | `Fraction` | Generalized fraction or binomial (`\frac`, `\dfrac`, `\cfrac`, `\binom`, `\genfrac`) |
| `3` | `Radical` | Square or *n*-th root (`\sqrt{x}`, `\sqrt[n]{x}`) |
| `4` | `Scripts` | Base atom with superscript, subscript, prescript, or `\sideset` |
| `5` | `Delimited` | Auto-sized `\left ... \middle ... \right` group |
| `6` | `Accent` | Math accent, `\overline`/`\underline`, or horizontal brace (`\overbrace`) |
| `7` | `Table` | `amsmath` / `array` grid (`matrix`, `pmatrix`, `align`, `cases`, `array`, ...) |
| `8` | `TableCell` | Individual cell inside a `Table` (memoized independently in Tier 1) |
| `9` | `Boxed` | Styled/framed container (`\boxed`, `\fbox`, `\colorbox`, `\fcolorbox`, `\bbox`, `\enclose`) |
| `10` | `TextRun` | Text-mode run (`\text`, `\mbox`, `textmacros`) |
| `11` | `ErrorBox` | Recoverable malformed TeX construct rendered inline |

### `IrElement` Primitives

| Variant | Fields | Semantics |
|---|---|---|
| `SubFrame(Arc<Frame>)` | child `Frame` | Nested container translated by `(du, dv)` and byte offset `rel_src_start`. |
| `CharAtom` | `slot: FontSlot`, `shape_id: u16`, `scale: EmUnit`, `codepoint: u32`, `ink_start: EmUnit`, `ink_end: EmUnit`, `ink: PaintToken`, `bounds: Bounds` | Glyph or extensible piece placed at baseline `(du, dv)`. |
| `RuleBar` | `width: EmUnit`, `thickness: EmUnit`, `ink: PaintToken` | Filled horizontal/vertical rule (`[du, du + width] × [dv, dv + thickness]`) for fraction bars, radical vincula, `\overline`, `\underline`, and table rules. |
| `SlantStroke` | `width: EmUnit`, `ascent: EmUnit`, `descent: EmUnit`, `thickness: EmUnit`, `dir_mask: u8`, `ink: PaintToken` | Diagonal strike across `[du, du + width] × [dv - descent, dv + ascent]`. `dir_mask` bits: `SLANT_UP = 0b01` (`\cancel`, bottom-left to top-right), `SLANT_DOWN = 0b10` (`\bcancel`, top-left to bottom-right), `SLANT_CROSS = 0b11` (`\xcancel`). |
| `Contour` | `bounds: Bounds`, `steps: Arc<[PathStep]>`, `ink: PaintToken` | Closed vector contour(s) filled with the **nonzero** winding rule (`\enclose` circles, rounded boxes, actuarial/phasor angles, `\cancelto` arrows). |
| `CaretStop` | `width: EmUnit`, `ascent: EmUnit`, `descent: EmUnit` | Zero-draw interactive anchor for empty `{}` placeholders (e.g., `\frac{}{x}`, `x^{}`) so hit-testing and carets land accurately inside empty slots. |

---

## 5. Flat `RenderTape` (`FlatCmd` & `PathStep`) & Binary Wire Formats (`FCTP` & `FCGO`)

Host renderers do not walk the `Frame` tree across FFI. `Snapshot::emit_tape()` (and zero-allocation reusable `Snapshot::emit_tape_into(&mut RenderTape)`) flattens the `Frame` hierarchy iteratively into a contiguous `RenderTape` in exact **painting order**:

1. Frame background `surface` (`FlatOp::FillRect`), if `surface` is explicit.
2. Child items in sequence order (translating relative `(du, dv)` and `(rel_src_start, src_len)` to root-relative `(u, v)` and `(src_start, src_end)`, resolving `PaintToken::Inherit` against enclosing ink; `CaretStop` emits zero commands).
3. Frame `border` (`FlatOp::StrokeRect`), painted over children.

Between incremental edits, `Snapshot::diff()` returns `TapeDiff { shared_prefix, shared_suffix, prev_len, next_len }`, giving exact unchanged prefix/suffix `FlatCmd` counts.

### `FlatOp` & `FlatCmd` (`#[repr(C)]`)

| `FlatOp` | Value | Geometry in Root `(u, v)` (`u` right, `v` up) |
|---|---:|---|
| `FillRect` | `0` | Filled axis-aligned rectangle `[u, u + width] × [v - descent, v + ascent]`. |
| `StrokeRect` | `1` | Stroked border around `[u, u + width] × [v - descent, v + ascent]` with `thickness` and `dashed` (`0` = solid, `1` = dashed). |
| `DrawChar` | `2` | Glyph `shape_id` (and `slot` + `codepoint`) with baseline origin at `(u, v)` scaled by `scale` (`ONE_EM = 1.0×`). |
| `DrawLine` | `3` | Diagonal line(s) across `[u, u + width] × [v - descent, v + ascent]` with `thickness` per `dir_mask` (`0x01` up-right, `0x02` down-right, `0x03` cross). |
| `FillContour` | `4` | Filled vector path `steps[step_start .. step_start + step_count]` using the **nonzero** winding rule. |

```rust
#[repr(C)]
pub struct FlatCmd {
    pub op: FlatOp,          // u8  (0..=4)
    pub slot: FontSlot,      // u8  (0..=20)
    pub dir_mask: u8,        // SLANT_UP (0x01) | SLANT_DOWN (0x02)
    pub dashed: u8,          // 0 = solid, 1 = dashed
    pub shape_id: u16,       // OpenType glyph ID in active MathFont (0 if unmapped)
    pub reserved: u16,       // 0 (alignment padding)
    pub u: EmUnit,           // i32 baseline / reference horizontal coordinate (+ right)
    pub v: EmUnit,           // i32 baseline / reference vertical coordinate (+ up)
    pub width: EmUnit,       // i32 advance or box width
    pub ascent: EmUnit,      // i32 height above v
    pub descent: EmUnit,     // i32 depth below v
    pub thickness: EmUnit,   // i32 stroke thickness (StrokeRect / DrawLine / RuleBar)
    pub scale: EmUnit,       // i32 Q16.16 scale factor (ONE_EM = 65_536)
    pub codepoint: u32,      // Unicode scalar value or extensible piece base char
    pub step_start: u32,     // Start index into RenderTape::steps() (FillContour)
    pub step_count: u32,     // Step count in RenderTape::steps() (FillContour)
    pub ink: PaintToken,     // Resolved PaintToken
    pub src_start: u32,      // Root-relative UTF-8 start byte
    pub src_end: u32,        // Root-relative UTF-8 end byte
}
```

### `PathVerb` & `PathStep` (`#[repr(C)]`, 28 bytes)

```rust
#[repr(u8)]
pub enum PathVerb {
    MoveTo = 0,   // Endpoint (u, v)
    LineTo = 1,   // Endpoint (u, v)
    QuadTo = 2,   // Control (u1, v1), endpoint (u, v)
    CubicTo = 3,  // Controls (u1, v1), (u2, v2), endpoint (u, v)
    Close = 4,    // Close current sub-contour
}

#[repr(C)]
pub struct PathStep {
    pub verb: PathVerb,      // Byte 0
    pub reserved: [u8; 3],   // Bytes 1..4 (zeroed)
    pub u1: EmUnit,          // Bytes 4..8
    pub v1: EmUnit,          // Bytes 8..12
    pub u2: EmUnit,          // Bytes 12..16
    pub v2: EmUnit,          // Bytes 16..20
    pub u: EmUnit,           // Bytes 20..24
    pub v: EmUnit,           // Bytes 24..28
}
```

In `FillContour`, `RenderTape::steps()` already translates every `PathStep` control point and endpoint into root-relative `(u, v)` `EmUnit`s (`u` right, `v` up). Overlapping contours turning the same direction unite under the **nonzero** winding rule; opposite-winding interior contours form holes (e.g., hollow rings).

### `FCTP` Little-Endian Binary Tape Format

`RenderTape::encode_tape()` / `Snapshot::encode_tape()` serializes an entire laid-out formula (`bounds`, ink bounds, `cmds`, `steps`, `marks`, and `links`) into a single 4-byte-aligned little-endian byte buffer (`magic = "FCTP"`, `version = 1`):

| Section | Byte Layout (Little-Endian) | Size |
|---|---|---|
| **Header** | `magic`: `b"FCTP"` (`0x50544346` `u32`)<br>`version`: `IR_VERSION` (`1u32`)<br>`width`, `ascent`, `descent`, `ink_start`, `ink_end` (`5 × i32` `EmUnit`) | `28` bytes |
| **Commands** | `cmd_count: u32`, followed by `cmd_count` packed **60-byte** command records:<br>• `+0`: `op: u8`, `+1`: `slot: u8`, `+2`: `dir_mask: u8`, `+3`: `dashed: u8`, `+4`: `paint_kind: u8` (`0`=Inherit, `1`=Semantic, `2`=FixedSrgb), `+5`: `theme_slot: u8`<br>• `+6..8`: `shape_id: u16`<br>• `+8..12`: `fixed_color: u32` (`0xRRGGBBAA`; carries `ThemeSlot::default_channels()` when `paint_kind == 1`, `0` when `Inherit`)<br>• `+12..40`: `u`, `v`, `width`, `ascent`, `descent`, `thickness`, `scale` (`7 × i32` `EmUnit`)<br>• `+40..60`: `codepoint`, `step_start`, `step_count`, `src_start`, `src_end` (`5 × u32`) | `4 + 60 × cmd_count` bytes |
| **Contour Steps** | `step_count: u32`, followed by `step_count` packed **28-byte** `PathStep` records (`[verb, 0, 0, 0]`, `u1`, `v1`, `u2`, `v2`, `u`, `v` as `i32` `EmUnit`) | `4 + 28 × step_count` bytes |
| **Equation Marks** | `mark_count: u32`, followed by `mark_count` `EqMark` records:<br>• `text`, `reference`, `label` (each `u32` byte length + UTF-8 bytes + `0..3` zero pad bytes to 4-byte boundary)<br>• `has_label: u32`, `has_number: u32`, `number: u32`<br>• `u: i32`, `v: i32`, `width: i32` (`EmUnit`) | variable (4-byte aligned) |
| **Link Areas** | `link_count: u32`, followed by `link_count` `LinkArea` records:<br>• `label` (`u32` byte length + UTF-8 bytes + 4-byte zero padding)<br>• `defined: u32`<br>• `u: i32`, `v: i32`, `width: i32`, `ascent: i32`, `descent: i32` (`EmUnit`) | variable (4-byte aligned) |

### `ShapeOutlines` & `FCGO` Little-Endian Glyph Outline Format

Hosts that draw vector paths instead of font glyph indices (Web Canvas2D `Path2D`, SVG, and Android `Canvas.drawPath` on API `< 31` or unified path pipelines) extract deduplicated glyph outlines via `ShapeOutlines::from_tape(&tape, font)` or `RenderTape::encode_outlines(font)`:

* **Deduplicated & Sorted**: Collects all distinct non-zero `shape_id`s from `FlatOp::DrawChar` commands in ascending `shape_id` order (`ShapeOutlines::find(shape_id)` binary-searches in `O(log N)`).
* **In-Process `EmUnit` API**: `ShapeOutlines::item(index) -> Option<(u16, &[PathStep])>` returns `(shape_id, steps)` as 28-byte `PathStep` records in `u`-right, `v`-up `EmUnit`s relative to the glyph's `(0, 0)` baseline origin.
* **`FCGO` Binary Buffer** (`ShapeOutlines::encode()`): Single 4-byte-aligned little-endian buffer (`magic = b"FCGO"` / `0x4F474346`, `version = 1`), followed by 5 length-prefixed (`u32` count + elements, 4-byte zero-padded) arrays:
  1. `ids` (`u16`, `N` sorted `shape_id`s)
  2. `verb_start` (`u32`, `N + 1` offsets; glyph `i` uses `verbs[verb_start[i] .. verb_start[i + 1]]`)
  3. `coord_start` (`u32`, `N + 1` offsets; glyph `i` uses `coords[coord_start[i] .. coord_start[i + 1]]`)
  4. `verbs` (`u8` `PathVerb`: `MoveTo=0`, `LineTo=1`, `QuadTo=2`, `CubicTo=3`, `Close=4`)
  5. `coords` (`f32` em glyph coordinates from `(0, 0)` baseline origin, `y`-down: `2` floats for `MoveTo`/`LineTo`, `4` for `QuadTo`, `6` for `CubicTo`, `0` for `Close`). To paint `DrawChar` on a `y`-down canvas (Android `Path`, Canvas2D `Path2D`, SVG), build one unit-em path per `shape_id`, scale by `(cmd.scale / 65536.0) * font_size`, and translate to `(origin_x + (cmd.u / 65536.0) * font_size, baseline_y - (cmd.v / 65536.0) * font_size)`.

---

## 6. Spatial Queries & Interactive Editing (`Snapshot`)

Every `Snapshot` provides built-in, zero-shaper interactive editing queries in `(u, v)` `EmUnit` coordinates (`u` right from root left edge, `v` up from root baseline):

### Hit-Testing: `Snapshot::hit_test(u: EmUnit, v: EmUnit) -> HitOutcome`

```rust
#[repr(u8)]
pub enum CaretSide {
    Upstream = 0,    // Attached to preceding item (left of boundary)
    Downstream = 1,  // Attached to following item (right of boundary)
}

#[repr(C)]
pub struct HitOutcome {
    pub utf8_offset: usize,
    pub side: CaretSide,
    pub role: FrameRole,
    pub src_start: u32,
    pub src_len: u32,
    pub distance: EmUnit,
}
```

* Resolves numerator vs. denominator (`FrameRole::Fraction`), base vs. superscript/subscript (`FrameRole::Scripts`), empty `{}` placeholders (`IrElement::CaretStop`), and matrix cells (`FrameRole::TableCell`).
* Feeding the geometric center of any `CharAtom` or `CaretStop` guarantees an exact round-trip to its UTF-8 source span. Outside atom boxes, vertical-weighted proximity (`4 * dv_box + du_box`) keeps pointer hits within the intended fraction, script, or row band.

### Caret Geometry: `Snapshot::caret_rect(utf8_offset: usize, side: CaretSide) -> CaretBox`

```rust
#[repr(C)]
pub struct CaretBox {
    pub u: EmUnit,
    pub v_base: EmUnit,
    pub ascent: EmUnit,
    pub descent: EmUnit,
    pub scale: EmUnit,
    pub role: FrameRole,
}
```

* Returns the visual caret bar `[u] × [v_base - descent, v_base + ascent]` and local `scale` (e.g., `~0.70 em` in `\scriptstyle`, `~0.50 em` in `\scriptscriptstyle`), with nominal caret height `0.75 em × scale` above `v_base` and `0.25 em × scale` below `v_base`, expanded to cover taller leaf atoms.

### Selection Highlights: `Snapshot::selection_rects(utf8_span: Range<usize>) -> Vec<RectBox>`

```rust
#[repr(C)]
pub struct RectBox {
    pub u: EmUnit,
    pub v: EmUnit,
    pub width: EmUnit,
    pub extent_v: EmUnit,
}
```

* Computes tight axis-aligned highlight rectangles `[u, u + width] × [v, v + extent_v]` covering `utf8_span`.
* Horizontally adjacent or overlapping boxes sharing the same baseline `v_base` (within a `0.6 em` inter-atom spacing gap) are automatically coalesced into clean continuous selection bands, while fully selected composite subframes (`Fraction`, `Radical`, `Scripts`, `Delimited`) highlight as unified boxes.

---

## 7. Equation Marks (`EqMark`), Reference Links (`LinkArea`), & Line Breaking

### Annotations (`EqMark` & `LinkArea`)

Displayed formulas with equation numbers or cross-references attach metadata to `Snapshot` (`Snapshot::marks()`, `Snapshot::links()`) and encode them at the tail of `FCTP`:

| Type | Fields | Meaning |
|---|---|---|
| `EqMark` | `text: String`, `number: Option<u32>`, `reference: String`, `label: Option<String>`, `u: EmUnit`, `v: EmUnit`, `width: EmUnit` | Equation number or `\tag` (glyphs already emitted in `RenderTape`). `(u, v)` is the left end of the mark's baseline (`u` right, `v` up). `text` is the rendered form (e.g. `(3)`), `reference` what `\ref` expands to (`3`), `number` the automatic counter (`None` for manual `\tag`), and `label` any `\label{...}`. |
| `LinkArea` | `label: String`, `defined: bool`, `u: EmUnit`, `v: EmUnit`, `width: EmUnit`, `ascent: EmUnit`, `descent: EmUnit` | Interactive `\ref` or `\eqref` hit target spanning `[u, u + width] × [v - descent, v + ascent]`. `defined` is `false` for unknown labels (rendered as `???`). |

### Line Breaking

Line breaking follows *The TeXbook*; configurable overflow and environment rules follow MathJax 4:

* **Displayed formulas** (`RenderOptions::max_width` with `Overflow`):
  * `Overflow::Linebreak` (default) breaks displays wider than `max_width` following *The TeXbook* chapter 19: breaks fall *before* top-level relations (`\relpenalty = 500`) or binary operators (`\binoppenalty = 700`), plus `500` per level of unclosed parentheses. Continued lines starting with a relation align under the first relation; those starting with a binary operator indent by an additional `\qquad`. Lines are separated by `\baselineskip` (or `\lineskip`) plus `\jot`.
  * `Overflow::Scale` scales the formula down to fit `max_width`.
  * `Overflow::Overflow` preserves natural width so the host container can scroll.
  * Top-level `\\` / `\break` forces a break; `\allowbreak`, `\nobreak`, `\goodbreak`, `\badbreak` adjust penalties; `\*` inserts plain TeX's discretionary multiplication sign (`\hyphenpenalty = 50`, thin space + `×` if broken). MathJax's `indentalign` environment overrides per-line alignment and indentation, and `\vbox` / `\vtop` / `\vcenter` with `\hsize=<dimen>` break internal paragraphs on first, last, or math-axis baselines.
* **In-line formulas** (`Renderer::pieces` / segments):
  * Cuts inline math *after* top-level relations (`500`) and binary operators (`700`) unless followed by another relation or explicit penalty, so the host's native text engine wraps math seamlessly alongside prose.
  * Each piece shares the formula baseline and carries `penalty` (`10000` never, `-10000` forced), `glue` (inter-piece breakable space in em, discarded at a line break just as TeX drops glue), and optional `discretionary` pre-break material (the `×` of `\*`, drawn only when the host text engine wraps immediately after that piece).

### Equation Numbering

* `TagMode` (`None`, `Ams`, `All`) and `TagSide` (`Right` = `\eqno`, `Left` = `\leqno`) follow MathJax 4 and `tex.web` §1199–1205.
* `\tag{...}`, `\tag*{...}`, `\notag`, `\nonumber`, `\label{...}`, `\ref{...}`, and `\eqref{...}` work across `equation`, `align`, `alignat`, `xalignat`, `flalign`, `eqnarray`, `gather`, `multline`, `numcases`, `subnumcases`, and `\eqalignno`/`\leqalignno`.
* Document-level rendering (`Renderer::document`) numbers equations sequentially from `equation_counter`, collects all `\label`s, and automatically re-lays out formulas containing forward `\ref`/`\eqref` references once all labels are known.

---

## 8. Error Recovery & Diagnostics (`ParseIssue` & `ErrorBox`)

`formula-core` supports two complementary error-handling modes without panicking or poisoning surrounding structure:

1. **Incremental Live Editing (`Session` / `Snapshot::issues()`)**:
   * Unclosed braces, incomplete commands during typing (e.g., `\frac{a}`), or malformed scopes recover locally to the innermost lexical scope, emitting an inline `FrameRole::ErrorBox` (`ThemeSlot::ErrorStroke` border/ink over `ThemeSlot::ErrorSurface`) while recording structured `ParseIssue { code, reason, utf8_offset, src_len }` diagnostics on `Snapshot::issues()`. Surrounding subtrees remain intact and cached.
2. **Whole-Formula `noerrors` Recovery (`Renderer::recover` / `Renderer::document`)**:
   * With MathJax's `noerrors` package enabled (`packages: ["noerrors"]`), a formula with a TeX error lays out its source text (`ThemeSlot::ErrorStroke` / red ink over a `ThemeSlot::ErrorSurface` / yellow background rule) and returns both the laid-out formula and the structured error diagnostic.
