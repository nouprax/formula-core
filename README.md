# math-core

A platform-independent math formula engine written in Rust. It parses LaTeX,
lays it out with TeX rules driven by an OpenType `MATH` font, and emits a flat
**display list IR** (positioned glyph ids and rules). Each platform only paints
that list with its native graphics stack, so layout is identical everywhere and
nothing runs in JavaScript.

```
LaTeX ──► parser ──► AST ──► layout ──► DisplayList (IR) ──► platform renderer
                               ▲                              ├─ iOS/macOS  CoreText + CoreGraphics
                     OpenType MATH font                       ├─ Android    Canvas / Skia
                     (parsed in the core)                     ├─ Windows    DirectWrite + Direct2D
                                                              └─ Web        WASM + Canvas2D / SVG
```

## Crates

| Crate | Purpose | Consumers |
|---|---|---|
| `crates/mathcore` | Parser, layout, IR, debug SVG | everything |
| `crates/mathcore-ffi` | Stable C ABI + `include/mathcore.h` | Windows, any C/C++ host |
| `crates/mathcore-uniffi` | Generated Swift and Kotlin APIs | iOS, macOS, Android |
| `crates/mathcore-wasm` | `wasm-bindgen` entry points | Web |

Platform integration notes live in [`platforms/`](platforms); the IR contract is
specified in [`docs/ir.md`](docs/ir.md).

## Quick start

```bash
cargo test --workspace
```

```bash
cargo run -p mathcore --example svg -- '\frac{a+b}{2} = \sqrt{x_1^2}' > out.svg
```

```bash
scripts/gen-bindings.sh
```

## Status

Early skeleton. Working end to end: a LaTeX subset (`^`, `_`, `\frac`, `\sqrt`,
Greek letters, common operators and relations, spacing commands), TeX
inter-atom spacing, script/fraction/radical layout, and all four bindings.

Next steps, roughly in order:

1. Replace `StubFont` with an OpenType-backed `MathFont` (via `ttf-parser`)
   reading the `MATH` table of a bundled font (see [`fonts/`](fonts)).
2. Stretchy delimiters (`\left` / `\right`) and radicals via MATH glyph
   variants and glyph assembly.
3. Display-style limits for large operators (`\sum`, `\prod`).
4. Matrices and environments, accents, `\text`, `\mathrm` and other font styles.
5. Platform renderers, semantic groups for hit testing and accessibility, and
   line breaking for long equations.
