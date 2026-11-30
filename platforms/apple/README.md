# iOS / macOS

The Swift package `FormulaCore` (iOS 16, macOS 14). Its `Package.swift` is
at the repository root, so the repository can be a package dependency.
Tutorial: [docs/tutorial/swift.md](../../docs/tutorial/swift.md).

Build, on macOS:

```sh
platforms/apple/build.sh   # TARGETS="aarch64-apple-darwin aarch64-apple-ios-sim" for fewer
swift test                 # the package; samples/apple has the sample and its tests
```

`build.sh` builds the Rust library (`formula-core-uniffi`) for each Apple
target and packages the static libraries with the UniFFI header as
`FormulaCoreFFI.xcframework`. It also generates the UniFFI Swift into
`Sources/FormulaCoreBindings`. Both are build outputs and are not checked
in. `FormulaCore` wraps that internal module:

- `Renderer(Options(...))` holds the options and the math font, made from
  the bundled bytes with `CTFontManagerCreateFontDescriptorFromData` and not
  registered. Its methods are `formula`, `recover`, `pieces`, `document`,
  `extend` and `Renderer.labels`, as in the web package.
- A `Formula` has these properties:
  - `width`, `ascent` and `descent`, in em;
  - the ink's `start` and `end`;
  - `alt`, `tags` and `links`.

  It draws with `draw(in:at:size:color:)` (`CTFontDrawGlyphs`, y down) or
  gives its outline with `path(size:)`.
- `inline(latex, font:color:)` and `display(latex, font:width:color:)` give
  an `NSAttributedString` for TextKit:
  - One attachment per piece, whose bounds are the formula's box.
  - Pieces are joined by breakable spaces that the `.kern` attribute makes
    `glue` em wide (TextKit ignores an attachment's own kern). No-break
    spaces and word joiners keep pieces together where TeX does not
    break, and `\\` becomes U+2028.
  - Where a `\*`'s `×` would not fit after its piece, the piece's bounds
    take the `×`'s width too (TextKit asks for them at each place it tries
    in a line), so the line breaks before it: a line that breaks after it
    has room for the `×`, as TeX counts a discretionary's pre-break material.
  - TextKit 2 draws each attachment with a view, unclipped, and shows a
    `\*`'s `×` where the line breaks after it. TextKit 1 draws an image,
    without the `×`.
  - Core Text gets a run delegate and the `Formula` under `.formula`.
- `text(latex, size:)` gives SwiftUI `Text`.
