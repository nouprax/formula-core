# Math in your text on Android

This tutorial puts TeX formulas into text that your own code lays out: a
Markdown renderer, a chat view, an editor preview. formula-core lays the
formula out and hands you spans that sit in your `Spanned` text as
`TextView` (or any `StaticLayout`) lays it out. They sit on the baseline,
at the text's size and color, and the text wraps between them where TeX
would break a line. For Jetpack Compose, the same formulas come as inline
content of a `Text`.

Every snippet below is quoted from the sample,
[`samples/android`](../../samples/android), which renders
[`samples/document.md`](../../samples/document.md) and is the library's
integration test. To build it you need the Android SDK and NDK,
[cargo-ndk](https://github.com/bbqsrc/cargo-ndk) and Gradle 8.14:

```sh
platforms/android/build.sh          # the Rust library for each ABI, and the bindings
cd samples/android && gradle :app:installDebug
```

The library is two Gradle modules in [`platforms/android`](../../platforms/android):
`formula` (package `formula.core`: spans and `Canvas` drawing) and
`compose` (package `formula.compose`), for API 26 and later. They are not
published yet: include them in your build as the sample does.

## Load it once

```kotlin samples/android/app/src/main/kotlin/formula/sample/MainActivity.kt#init
val math = Renderer() // holds the options and the math font
```

`Renderer` holds options (`tags`, `labels`, `packages`, `overflow`, …,
MathJax 4's names) and the math font, made from its bytes, and nothing
else. The same input always gives the same output, so you can make one per
document, or one per set of options.

Lengths are in em of the surrounding text. As in TeX, 1 em of a formula is
1 em of its text, so a formula follows the text size where it is laid out,
size spans included. The text font does not matter; the sample sets its
text in the formulas' own face, which is optional:

```kotlin samples/android/app/src/main/kotlin/formula/sample/MainActivity.kt#face
// Optional: set the text in the formulas' face (Computer Modern),
// as LaTeX does. Formulas look the same in any text font.
val text = TextView(this).apply {
    typeface = math.face
    setTextSize(TypedValue.COMPLEX_UNIT_SP, 18f)
}
```

## In-line formulas in your text

At an in-line math node, append `math.inline(latex)`. It returns a
`Spanned` with one `FormulaSpan` per piece TeX may break between, joined
by spaces that the layout drops at a line end, so a long formula wraps
with the paragraph:

```kotlin samples/android/host/src/main/kotlin/formula/host/Host.kt#inline
if (outcome.error == null) runCatching { return math.inline(latex, color) }
// With noerrors the formula shows its source, red on yellow, as one span;
// without a formula at all, the host shows the source as code.
outcome.formula?.let { return math.inline(latex, color, formula = it) }
val code = SpannableStringBuilder("$$latex$")
code.setSpan(ForegroundColorSpan(Color.RED), 0, code.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
code.setSpan(BackgroundColorSpan(0x20000000), 0, code.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
return code
```

Each `FormulaSpan` is a `ReplacementSpan` whose size is the formula's
box: its advance, and its ascent and descent, so the layout puts it on the
baseline and makes the line tall enough. It is drawn as vectors where the
layout puts it, and its ink may overhang the box. Glyphs are drawn by id
with `Canvas.drawGlyphs` on API 31 and later, and from their outlines as
`Path`s before. Parts without a color of their own take `color`, or, by
default, the text color of the paint it is drawn with (the `TextView`'s).
TalkBack reads the formula's source, from a `TtsSpan`.

A replacement's width is a whole number of pixels: the space after each
piece makes up the rest, so on one line each piece starts where TeX puts
it.

A `\*` (a discretionary times) shows `×` only where the line breaks after
it. The piece learns where its line ends while the layout is made (it is a
`LineHeightSpan` too) and draws the `×` after itself when the line ends
there. The `×` is not reserved in the line: where the line is full, it
reaches into the end padding by its width, about 0.95 em, so give the
`TextView` at least that much padding.

## Displays, numbers and references

A displayed formula takes the width of your layout. Pass the page's
formulas to `document`, in order, so that equation numbers continue and
`\eqref` sees every `\label`, even a later one; in-line formulas get those
labels through `extend`:

```kotlin samples/android/host/src/main/kotlin/formula/host/Host.kt#document
val math = Renderer(Options(tags = Numbers.Ams, packages = listOf("noerrors")))
val blocks = parse(markdown)
// Lay the page's formulas out together, so that numbers continue and
// \eqref finds every \label; in-line formulas then know those labels.
val outcomes = math.document(formulas(blocks), width / size)
val inline = math.extend(Renderer.labels(outcomes))
```

Then use each display as `document` laid it out. `display` returns a
paragraph of its own, ending with a line break: centered, or, when
numbered, as wide as the layout from the start of the line:

```kotlin samples/android/host/src/main/kotlin/formula/host/Host.kt#display
val f = outcome.formula
if (f != null) {
    out.append(math.display(b.latex, size, width, style.math, formula = f))
} else {
    val start = out.length
    out.append(b.latex + "\n")
    out.setSpan(ForegroundColorSpan(Color.RED), start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
}
```

## Jetpack Compose

`math.content(latex, size, color)` gives the pieces of `Text` inline content,
for text `size` to the em (its `fontSize` there, in sp):
append its `text` to your `AnnotatedString` and pass its `inline` as the
`Text`'s `inlineContent`:

```kotlin samples/android/app/src/main/kotlin/formula/sample/MainActivity.kt#compose
val formula = math.content("\\pi r^2", 18.sp, Color.Black, face = math.face)
BasicText(
    buildAnnotatedString {
        append("Compose: the area is ")
        append(formula.text)
        append(".")
    },
    style = TextStyle(fontSize = 18.sp, fontFamily = FontFamily(math.face)),
    inlineContent = formula.inline,
)
```

Compose places inline content by alignment, not at a baseline, so each
placeholder is centered on the text and tall enough that the formula,
drawn at an offset in it, has its baseline on the text's. That offset
depends on the text's font, so pass its typeface as `face` (the default is
`Typeface.DEFAULT`). A placeholder cannot be drawn only where its line
breaks, so the line does not break at a `\*`. `Formula(latex, renderer)`
is a composable of a formula on its own.

## Canvas

A `Formula` draws itself with its baseline origin at a point, `size`
pixels to the em:

```kotlin samples/android/app/src/main/kotlin/formula/sample/MainActivity.kt#draw
formula.draw(canvas, 0f, formula.ascent * size, size, 0xFF000000.toInt())
```

A host that lays text out itself finds each formula on the `FormulaSpan`s
of the `Spanned`, to draw where its layout puts them.

## What you get from a formula

`math.formula(latex, display, width)` returns a `Formula` with:

- `width` (the advance), `ascent` and `descent`, in em;
- the ink's `start` and `end` (italic letters can overhang the advance);
- `alt`, a description for accessibility;
- `tags` and `links`;
- `draw(canvas, x, y, size, color)`, `path(size)` and `drawable(size, color)`.
