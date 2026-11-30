# Math in your text on Windows (C++, DirectWrite)

This tutorial puts TeX formulas into text that your own code lays out
with DirectWrite: a Markdown renderer, a chat view, an editor preview.
formula-core lays the formula out and hands you inline objects
(`IDWriteInlineObject`) for your `IDWriteTextLayout`. They sit on the
baseline, at the text's size and color, and the text wraps between them
where TeX would break a line. Direct2D draws them, glyphs by id from the
bundled math font.

Every snippet below is quoted from the sample,
[`samples/windows`](../../samples/windows), which renders
[`samples/document.md`](../../samples/document.md) in a Win32 window and
is the header's integration test. To build it you need Visual Studio 2022
or later (MSVC), CMake 3.20 and Rust:

```sh
cargo build -p formula-core-ffi --release        # formula_core_ffi.dll and its import library
cmake -S samples/windows -B build/windows
cmake --build build/windows --config Release
build/windows/Release/sample.exe
```

The C++ API is one header,
[`platforms/windows/include/formula_core.hpp`](../../platforms/windows/include/formula_core.hpp),
over the C ABI (`formula_core.h`), for Windows 10 1703 and later. Add
[`platforms/windows`](../../platforms/windows) to your CMake build and link
`formula_core`, or put both `include` folders on your include path and link
`formula_core_ffi.dll.lib`, `d2d1.lib` and `dwrite.lib`. It is not
published as a package yet.

## Load it once

```cpp samples/windows/app/main.cpp#init
fc::Renderer math(app.write.Get()); // holds the options and the math font
```

`fc::Renderer` takes your DirectWrite factory. It holds options (`tags`,
`labels`, `packages`, `overflow`, …, MathJax 4's names) and the math
font, loaded from memory for this renderer (not installed, and not a
process-wide cache), and nothing else. The same input always gives the
same output, so you can make one per document, or one per set of options.
LaTeX goes in as UTF-8.

Lengths are in em of the surrounding text. As in TeX, 1 em of a formula is
1 em of its text, so you pass the text's size, in DIPs, where you insert a
formula; a heading's formulas are larger. The text font does not matter;
the sample sets its text in the formulas' own face, which is optional:

```cpp samples/windows/app/main.cpp#font
// Optional: set the text in the formulas' face (Computer Modern),
// as LaTeX does. Formulas look the same in any text font.
style.collection = math->collection();
style.family = L"NewComputerModern Math";
```

## In-line formulas in your text

At an in-line math node, make a fragment with `math.fragment(latex,
size)` and append its `text()` to the text you are building: one U+FFFC
per piece TeX may break between, joined by spaces that the layout drops
at a line end, so a long formula wraps with the paragraph:

```cpp samples/windows/host/host.cpp#inline
if (!outcome.error) {
    return math.fragment(latex, size);
}
// With noerrors the formula shows its source, red on yellow, as one box;
// without a formula at all, the host shows the source as code.
if (outcome.formula) {
    return math.fragment(latex, size, &*outcome.formula);
}
return std::nullopt;
```

Once the layout exists, `apply` puts the inline objects into it, at the
position where you appended the fragment's text, and sets the width of
the spaces between pieces to TeX's glue:

```cpp samples/windows/host/host.cpp#apply
ComPtr<IDWriteTextLayout> out;
check(factory->CreateTextLayout(t.text.data(), static_cast<UINT32>(t.text.size()), format.Get(), width, 1e6f,
                                &out),
      "CreateTextLayout");
for (const Text::Math &m : t.math) {
    m.fragment.apply(out.Get(), m.at, style.target, style.math ? style.math : style.text);
}
```

Draw the layout as usual, with `ID2D1RenderTarget::DrawTextLayout`.

- Each object's metrics are the formula's box: its advance, and its
  ascent and descent around the baseline, so the layout puts it on the
  baseline and makes the line tall enough. The ink may overhang the box
  (an italic letter's), and `GetOverhangMetrics` says by how much.
- DirectWrite does not hand an inline object the Direct2D target it draws
  on (`DrawTextLayout` passes none), so `apply` takes it, and the text's
  brush: the one you pass to `DrawTextLayout`. A brush set as the drawing
  effect of the fragment's range takes its place, as it does for text.
  Parts with a color of their own (`\color`) take theirs. If you create
  the target again (`D2DERR_RECREATE_TARGET`), apply the fragments again
  to new layouts.
- The fragment sits in a left-to-right embedding (U+202A … U+202C), so it
  reads left to right in right-to-left text. DirectWrite does not know the
  isolates (U+2066 … U+2069) that the other platforms use.
- The spaces between pieces are U+0020 where the line may break, U+00A0
  where it may not, and U+2028 at a `\\`. Their width is set with
  `IDWriteTextLayout1::SetCharacterSpacing`: no advance of their own, and
  a minimum advance of the glue.
- A `\*` (a discretionary times) shows `×` only where the line breaks
  after it. The piece's object asks the layout where its line ends when it
  draws, and draws the `×` after itself then. The `×` is not reserved in
  the line: where the line is full, it reaches into the margin by its width
  (about 0.95 em).
- With `DWRITE_WORD_WRAPPING_WRAP` (the default), when a run with no
  break opportunity is wider than the line, DirectWrite breaks it anyway:
  for a formula, between pieces that TeX keeps together.
  `DWRITE_WORD_WRAPPING_WHOLE_WORD` lets such a run overflow instead, as
  TeX does.
- Accessibility: inline objects have none of their own. `fragment.alt()`
  is a description of the formula (its source); give it to UI Automation
  through the control that shows the text.

To find the formulas in a layout, e.g. to draw them yourself, ask the
layout for its inline objects: `fc::box(object)` gives the `fc::Box` (its
formula, size and position), or null for an object that is not one.

## Displays, numbers and references

A displayed formula takes the width of your layout. Pass the page's
formulas to `document`, in order, so that equation numbers continue and
`\eqref` sees every `\label`, even a later one; in-line formulas get those
labels through `extend`:

```cpp samples/windows/host/host.cpp#document
fc::Options options;
options.tags = fc::Numbers::ams;
options.packages = {"noerrors"};
fc::Renderer math(factory, options);
std::vector<Block> blocks = parse(markdown);
// Lay the page's formulas out together, so that numbers continue and
// \eqref finds every \label; in-line formulas then know those labels.
std::vector<fc::Outcome> outcomes = math.document(formulas(blocks), width / size);
fc::Renderer running = math.extend(fc::Renderer::labels(outcomes));
```

Then use each display as `document` laid it out. `display` returns a
fragment of one object as wide as the layout: the formula centered in it,
or, numbered, from its start. Put it on a line of its own (the sample
gives each block its own layout):

```cpp samples/windows/host/host.cpp#display
if (outcome.formula) {
    fc::Fragment f = math.display(b.text, size, width, &*outcome.formula);
    t.text = f.text();
    t.math.push_back({0, std::move(f)});
} else {
    t.text = fc::widen(b.text);
    t.errors.push_back({0, static_cast<UINT32>(t.text.size())});
}
```

## Direct2D

A `fc::Formula` draws itself on a Direct2D target, its baseline origin at
a point, `size` DIPs to the em:

```cpp samples/windows/app/main.cpp#draw
fc::Formula f = math->formula("\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}", true);
f.draw(ctx, {16, y}, 32, brush); // the baseline origin, 32 DIPs to the em
```

## WinUI 3 (XAML)

XAML's text (`RichTextBlock`, `TextBlock`) is laid out by WinUI itself and
takes no DirectWrite inline objects. The second sample,
[`samples/windows/winui`](../../samples/windows/winui) (C++/WinRT,
unpackaged), shows the same document in a `RichTextBlock`: each piece of a
formula is an `Image` in an `InlineUIContainer`, drawn by `fc::Formula::draw`
into a bitmap at the display's scale, and the pieces are joined by spaces
whose `CharacterSpacing` makes them as wide as the glue:

```cpp samples/windows/winui/App.xaml.cpp#xaml
/// An in-line formula: one image per piece, joined by spaces the
/// RichTextBlock may break at (U+0020) or not (U+00A0, U+2060), and a
/// LineBreak at `\\`; inside a left-to-right embedding.
void formula(winrt::Windows::Foundation::Collections::IVector<docs::Inline> out,
             const std::vector<fc::Piece> &pieces, float em) {
    out.Append(run({wchar_t(0x202A), wchar_t(0x2060)})); // LEFT-TO-RIGHT EMBEDDING, WORD JOINER
    for (const fc::Piece &p : pieces) {
        docs::InlineUIContainer box;
        box.Child(picture(g, p.formula, em, scale, ink));
        out.Append(box);
        if (p.penalty <= -10000) {
            out.Append(docs::LineBreak());
        } else if (p.penalty < 10000) {
            out.Append(glue(L" ", p.glue));
        } else if (p.glue != 0) {
            out.Append(glue(L"\u00A0", p.glue));
        } else {
            out.Append(run(L"\u2060"));
        }
    }
    out.Append(run({wchar_t(0x202C)})); // POP DIRECTIONAL FORMATTING
}
```

An `InlineUIContainer` puts its child's bottom on the baseline, so the
image's bottom margin is minus its descent: the formula sits on the
baseline, but XAML does not make the line deeper for it. A `Hyperlink`
holds only text, so a formula cannot be inside one. XAML does not say
where it broke a line, so a `\*` shows no `×`. Build it with Visual
Studio's WinUI workload (the Windows App SDK and C++/WinRT come from
NuGet):

```sh
nuget restore samples/windows/winui/packages.config -PackagesDirectory samples/windows/packages
msbuild samples/windows/winui/winui.vcxproj /p:Configuration=Release /p:Platform=x64
```

The C# wrapper makes these XAML pieces a library of their own, for XAML
and Reactor apps: see [the C# tutorial](dotnet.md).

## What you get from a formula

`math.formula(latex, display, width)` returns a `fc::Formula` with:

- `width()` (the advance), `ascent()` and `descent()`, in em;
- the ink's `start()` and `end()` (italic letters can overhang the advance);
- `alt()`, a description for accessibility;
- `tags()` and `links()`;
- `draw(target, origin, size, brush)` and `path(factory, size)` (an
  `ID2D1PathGeometry` of its outline);
- `list()`, the display list, for the C ABI's own accessors.

Errors come back as `fc::Error`, whose `status` is the C ABI's
`FcStatus`.
