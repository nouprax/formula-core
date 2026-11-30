# Math in your text on Windows (C#, WinUI 3)

This tutorial puts TeX formulas into text that your own code builds as a
WinUI 3 `RichTextBlock`: a Markdown renderer, a chat view, an editor
preview, written in XAML or in
[Reactor](https://github.com/microsoft/microsoft-ui-reactor). formula-core
lays the formula out and hands you XAML elements for its pieces. They sit
on the baseline, at the text's size, and the text wraps between them where
TeX would break a line. Glyphs are drawn by id from the bundled math font.

Every snippet below is quoted from the samples in
[`samples/windows/dotnet`](../../samples/windows/dotnet), which render
[`samples/document.md`](../../samples/document.md) and run their own
tests (`--test`). To build them you need Windows, the .NET 10 SDK and
Rust:

```sh
cargo build -p formula-core-ffi --release            # formula_core_ffi.dll
dotnet run --project samples/windows/dotnet/xaml -p:Platform=x64
dotnet run --project samples/windows/dotnet/reactor -p:Platform=x64
```

The library is two projects in
[`platforms/windows/dotnet`](../../platforms/windows/dotnet), not
published as packages yet; reference them as the samples do:

- `FormulaCore` (net8.0, any OS): `Renderer`, `Formula`, `Piece`, over the
  C ABI. Its P/Invoke declarations are generated from the Rust source when
  it builds (`cargo run -p formula-core-ffi --features csharp`), so they
  always match the library; it copies `formula_core_ffi.dll` next to your
  app.
- `FormulaCore.WinUI` (Windows App SDK 2.2): `Box`, a formula as an
  element, and `Fragment`, an in-line formula as a `RichTextBlock`'s
  inlines. It ships the math font next to your app
  (`FormulaCore/NewCMMath-Regular.otf`): XAML's `Glyphs` load a font only
  from the app's files.

## Lay the page's formulas out

`Renderer` holds options (`Tags`, `Labels`, `Packages`, `Overflow`, …,
MathJax 4's names) and nothing else: the same input always gives the same
output. Lengths are in em of the surrounding text: 1 em of a formula is
1 em of its text, as in TeX, so you pass the text's size, in DIPs, where
you insert a formula. Pass the page's formulas to `Document`, in order, so
that equation numbers continue and `\eqref` sees every `\label`, even a
later one; in-line formulas get those labels through `Extend`:

```csharp samples/windows/dotnet/host/Markdown.cs#document
var options = new Options { Tags = Numbers.Ams, Packages = new[] { "noerrors" } };
var math = new Renderer(options);
Blocks = Markdown.Parse(markdown);
// Lay the page's formulas out together, so that numbers continue and
// \eqref finds every \label; in-line formulas then know those labels.
Outcomes = math.Document(Markdown.Formulas(Blocks), (float)(width / size));
Running = math.Extend(Renderer.Labels(Outcomes));
```

## In-line formulas in XAML

At an in-line math node, make a `Fragment` of the formula's pieces and
append it to the inlines you are building (a `Paragraph`'s, a `Span`'s):

```csharp samples/windows/dotnet/xaml/MainWindow.xaml.cs#inline
Outcome o = page.Next();
if (o.Error is null)
{
    new Fragment(page.Running.Pieces(n.Value), em, ink, space).Append(out_);
}
else if (o.Formula is not null)
{
    // With noerrors the formula shows its source, red on
    // yellow, as one box.
    new Fragment(o.Formula, em, ink, space).Append(out_);
}
else
{
    // Without a formula at all, the host shows the source.
    out_.Add(new Run { Text = $"${n.Value}$", Foreground = new SolidColorBrush(Microsoft.UI.Colors.Red) });
}
```

- Each piece is a `Box` in an `InlineUIContainer`. Its layout box is the
  formula's: its advance wide, its ascent plus descent tall, with a bottom
  margin of minus its descent, because an `InlineUIContainer` puts its
  child's bottom on the baseline. The ink may overhang the box (an italic
  letter's); it is not clipped. XAML does not make the line deeper for the
  descent, so a deep formula can reach into the next line.
- The pieces are joined by runs of U+0020 where the line may break,
  U+00A0 where it may not, U+2060 where there is no glue, and a
  `LineBreak` at a `\\`, inside a left-to-right embedding (U+202A …
  U+202C), each box after a left-to-right mark (U+200E), so the formula
  reads left to right in right-to-left text: XAML orders a box by the
  characters around it, not by the embedding. A
  run's `CharacterSpacing` makes its space as wide as TeX's glue: it adds
  the difference to the space's own advance in the text's font, which
  `Fragment.Measure(fontFamily)` measures once, on the UI thread.
- Parts without a color of their own take the brush you pass (`ink`):
  the theme's text brush (`TextFillColorPrimaryBrush`) follows light and
  dark. Parts with a `\color` take theirs.
- XAML does not say where it broke a line, so a `\*` (a discretionary
  times) shows no `×`. A `Hyperlink` holds only text, so a formula cannot
  be inside one.
- Accessibility: each box's `AutomationProperties.Name` is the formula's
  source (`Formula.Alt`).

## Displays

`Document` laid the displays out as wide as the page. Put each in a
paragraph of its own, centered, or, numbered, in a box as wide as the
page (its numbers are at the margin):

```csharp samples/windows/dotnet/xaml/MainWindow.xaml.cs#display
// A display: centered, or numbered, as wide as the page.
bool numbered = f.Tags.Count > 0;
paragraph.TextAlignment = numbered ? TextAlignment.Left : TextAlignment.Center;
paragraph.Inlines.Add(new InlineUIContainer { Child = new Box(f, Size, ink, numbered ? Width : 0) });
// The line is not deeper for the box's descent: the
// paragraph's margin makes room for it.
paragraph.Margin = new Thickness(0, 0, 0, (0.75 + f.Descent) * Size);
```

## Reactor

Reactor describes the `RichTextBlock` as records (`RichTextParagraph`,
`RichTextRun`, `RichTextInlineUIContainer`) instead of XAML objects. A
fragment's `Items` are those inlines in a form neither side owns: a box to
make, a run's text and character spacing, or a line break. Map them to
Reactor's records:

```csharp samples/windows/dotnet/reactor/App.cs#reactor
// An in-line formula as Reactor inlines: a box per piece, and the
// runs between them.
static IEnumerable<RichTextInline> Inlines(Fragment f, bool italic) => f.Items.Select(i =>
    i.Box is { } box ? InlineUI(box)
    : i.Text is { } t ? new RichTextRun(t) { CharacterSpacing = i.Spacing, IsItalic = italic }
    : (RichTextInline)new RichTextLineBreak());
```

`InlineUI(factory)` makes the box when Reactor mounts the paragraph.
Reactor's own `Markdown` element does not know math; a host that builds
the paragraphs itself, as the sample does, can put formulas in them.

## What you get from a formula

`math.Formula(latex, display, width)` returns a `Formula` with:

- `Width` (the advance), `Ascent` and `Descent`, in em;
- the ink's `Start` and `End` (italic letters can overhang the advance);
- `Alt`, a description for accessibility;
- `Tags` and `Links`;
- `Parts`: what it paints, in order: `Run`s of glyph ids and positions of
  the bundled font (`Renderer.Font`, family `Renderer.Family`), `Rule`s
  and `Fill`s, each with its own `Color` or none;
- `Outline()`: the same as fills only, glyphs included, for a host that
  cannot draw glyphs by id.

`new Box(formula, size, ink)` draws it in any XAML tree. Errors come back
as `MathException`, whose `Status` says why.
