# Windows, C#

A C# wrapper over the C ABI of `crates/formula-core-ffi` (Composition IR
`IR_VERSION = 1`), and XAML for WinUI 3 on top of it. Tutorial:
[docs/tutorial/dotnet.md](../../../docs/tutorial/dotnet.md).

- `FormulaCore/` (net8.0, any OS): `Renderer`, `Options`, `Formula` (its
  metrics, `Bounds`, `Alt`, `Tags`, `Links`, `Tape()`, `Steps()`,
  `TapeBytes()`, `Parts`, and `Outline()`), `Session` (`Session.Source`,
  `Reset`, `Edit`, `Bounds`, `Stats`, `Tape()`, `Steps()`, `Parts()`,
  `Hit`, `Caret`, `Selection`), `Piece`, `Outcome`, `Source`,
  `MathException`. The P/Invoke declarations are not written by hand: the
  build generates them from `crates/formula-core-ffi/src/lib.rs` with
  [csbindgen](https://github.com/Cysharp/csbindgen)
  (`cargo run -p formula-core-ffi --features csharp --bin csharp-bindgen
  -- <file>`) into `obj/Native.g.cs`. It copies the native library of
  `target/<FormulaCoreProfile>` (`release` by default) next to its output.
- `FormulaCore.WinUI/` (Windows App SDK 2.2): `Box`, a formula as a
  `Canvas` of `Glyphs` (by `shape_id`), `Rectangle`s (filled rules and
  stroked borders) and `Path`s, sitting on the baseline in an
  `InlineUIContainer`; `Fragment`, an in-line formula as a `RichTextBlock`'s
  inlines (`Append`) or as neutral `Items` (for Reactor). It ships the math
  font as content, `FormulaCore/NewCMMath-Regular.otf`.
- `Tests/`: the wrapper's tests, a console app (`dotnet run`), on any OS.

```sh
cargo build -p formula-core-ffi --release
dotnet run --project platforms/windows/dotnet/Tests
```

Samples, in [`samples/windows/dotnet`](../../../samples/windows/dotnet),
over a tiny Markdown host (`host/`): `xaml/` (a WinUI 3 XAML app) and
`reactor/` (a [Microsoft.UI.Reactor](https://github.com/microsoft/microsoft-ui-reactor)
app). Started with `--test`, each runs `check/` in itself: geometry of the
laid-out page, glyphs against outlines, and screenshots against
`golden/`.

CI: `.github/workflows/windows.yml` (job `dotnet`, `windows-2025`) runs
the tests and both samples' tests; `bindings.yml` runs the wrapper's tests
on Linux.
