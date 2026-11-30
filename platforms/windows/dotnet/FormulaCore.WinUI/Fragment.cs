// An in-line formula as the pieces of a RichTextBlock's text, so that it
// wraps with the paragraph where TeX may break it.
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;

namespace FormulaCore.WinUI;

/// <summary>
/// One inline of a <see cref="Fragment"/>: a formula's <see cref="Box"/> (in an
/// <see cref="InlineUIContainer"/>), text (a <see cref="Microsoft.UI.Xaml.Documents.Run"/>
/// with that <see cref="TextElement.CharacterSpacing"/>), or a line break.
/// </summary>
/// <param name="Box">Makes the box, for an InlineUIContainer; null for text and breaks.</param>
/// <param name="Text">The run's text; null for a box or a break.</param>
/// <param name="Spacing">The run's character spacing, in 1/1000 em.</param>
public sealed record Item(Func<Box>? Box, string? Text, int Spacing);

/// <summary>
/// An in-line formula as inlines of a RichTextBlock, in a left-to-right
/// embedding, each box after a left-to-right mark (U+200E): XAML orders a
/// box by its neighbors, not by the embedding. One box per piece, joined by spaces the text may break at
/// (U+0020), or not (U+00A0, or U+2060 without glue), as wide as TeX's glue,
/// and a line break at <c>\\</c>. XAML does not say where it broke a line, so
/// a <c>\*</c> shows no ×.
/// </summary>
public sealed class Fragment
{
    private const string Embed = "\u202A\u200E\u2060"; // LEFT-TO-RIGHT EMBEDDING, MARK, WORD JOINER
    private const string Mark = "\u200E"; // LEFT-TO-RIGHT MARK
    private const string Pop = "\u202C"; // POP DIRECTIONAL FORMATTING

    /// <summary>
    /// <paramref name="pieces"/> for text <paramref name="size"/> DIPs to the em,
    /// formulas in <paramref name="ink"/>. <paramref name="space"/> is the
    /// advance (em) of a space in the text's font (see <see cref="Measure"/>):
    /// a space's character spacing makes it as wide as the glue.
    /// </summary>
    public Fragment(IReadOnlyList<Piece> pieces, double size, Brush ink, Space space)
    {
        var items = new List<Item> { new(null, Embed, 0) };
        foreach (Piece p in pieces)
        {
            Piece piece = p;
            items.Add(new Item(() => new Box(piece.Formula, size, ink) { Piece = piece }, null, 0));
            // XAML resolves a box's direction from its neighbors, not from the
            // embedding: a mark on each side keeps it left to right.
            items.Add(new Item(null, Mark, 0));
            if (p.Penalty <= -10000)
            {
                items.Add(new Item(null, null, 0));
            }
            else if (p.Penalty < 10000)
            {
                items.Add(new Item(null, " ", Spacing(p.Glue, space.Normal)));
            }
            else if (p.Glue != 0)
            {
                items.Add(new Item(null, "\u00A0", Spacing(p.Glue, space.Fixed)));
            }
            else
            {
                items.Add(new Item(null, "\u2060", 0));
            }
        }
        items.Add(new Item(null, Pop, 0));
        Items = items;
        Alt = pieces.Count > 0 ? pieces[0].Formula.Alt : "";
    }

    /// <summary>A formula already laid out (by Document or Recover), as one box.</summary>
    public Fragment(Formula formula, double size, Brush ink, Space space)
        : this(new[] { new Piece(formula, 10000, 0, null) }, size, ink, space)
    {
    }

    /// <summary>The inlines, in order.</summary>
    public IReadOnlyList<Item> Items { get; }

    /// <summary>The formula's description, for accessibility.</summary>
    public string Alt { get; }

    /// <summary>Appends the inlines to <paramref name="inlines"/> (a Paragraph's, a Span's).</summary>
    public void Append(InlineCollection inlines)
    {
        foreach (Item i in Items)
        {
            if (i.Box is { } box)
            {
                inlines.Add(new InlineUIContainer { Child = box() });
            }
            else if (i.Text is { } text)
            {
                inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = text, CharacterSpacing = i.Spacing });
            }
            else
            {
                inlines.Add(new LineBreak());
            }
        }
    }

    /// <summary>
    /// The advances (em) of U+0020 and U+00A0 in a font, as XAML sets them:
    /// measured on a TextBlock. Call it on the UI thread.
    /// </summary>
    public static Space Measure(FontFamily family, Windows.UI.Text.FontWeight weight = default,
                                Windows.UI.Text.FontStyle style = Windows.UI.Text.FontStyle.Normal)
    {
        const double em = 1000;
        double Width(string text)
        {
            var t = new TextBlock
            {
                Text = text,
                FontFamily = family,
                FontSize = em,
                FontStyle = style,
                UseLayoutRounding = false,
            };
            if (weight.Weight != 0)
            {
                t.FontWeight = weight;
            }
            t.Measure(new Windows.Foundation.Size(double.PositiveInfinity, double.PositiveInfinity));
            return t.DesiredSize.Width;
        }
        double bars = Width("||");
        return new Space((Width("| |") - bars) / em, (Width("|\u00A0|") - bars) / em);
    }

    private static int Spacing(float glue, double space) => (int)Math.Round((glue - space) * 1000);
}

/// <summary>The advances (em) of a breaking space (U+0020) and a no-break space (U+00A0) in the text's font.</summary>
public readonly record struct Space(double Normal, double Fixed);
