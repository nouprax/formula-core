// A formula as a XAML element: its glyphs drawn by id from the bundled
// math font (Glyphs), its rules and stroked borders (Rectangle) and its
// fills (Path).
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;

namespace FormulaCore.WinUI;

/// <summary>
/// One formula, or one piece of an in-line one, as an element, <see cref="Size"/>
/// DIPs to the em. Its layout box is the formula's: <see cref="Formula.Width"/>
/// wide and <see cref="Formula.Ascent"/> + <see cref="Formula.Descent"/> tall,
/// with a bottom margin of minus the descent, so that the bottom of its margin
/// is the baseline: where an <see cref="InlineUIContainer"/> puts it. The ink
/// may overhang the box (an italic letter's); it is not clipped.
/// </summary>
public sealed class Box : Canvas
{
    /// <summary>The math font, as XAML's Glyphs load it: a file next to the app.</summary>
    public static readonly Uri Font = new("ms-appx:///FormulaCore/NewCMMath-Regular.otf");

    /// <summary>
    /// <paramref name="formula"/>, <paramref name="size"/> DIPs to the em;
    /// parts without a color of their own take <paramref name="ink"/>.
    /// </summary>
    public Box(Formula formula, double size, Brush ink, double width = 0)
    {
        Formula = formula;
        Size = size;
        double advance = Math.Max(width, formula.Width * size);
        Width = Math.Max(advance, 0);
        Height = (formula.Ascent + formula.Descent) * size;
        Margin = new Thickness(0, 0, 0, -formula.Descent * size);
        // The box is the formula's metrics as they are, not rounded to
        // pixels: the text around it is not rounded either.
        UseLayoutRounding = false;
        AutomationProperties.SetName(this, formula.Alt);
        Draw(Children, formula.Parts, size, ink, formula.Ascent * size);
    }

    /// <summary>The formula it draws.</summary>
    public Formula Formula { get; }

    /// <summary>DIPs to the em.</summary>
    public double Size { get; }

    /// <summary>For a piece: how it joins the next one (its penalty and glue).</summary>
    public Piece? Piece { get; init; }

    /// <summary>
    /// Adds the formula's parts to <paramref name="children"/> of a Canvas,
    /// its baseline origin at (0, <paramref name="baseline"/>).
    /// </summary>
    public static void Draw(UIElementCollection children, Formula formula, double size, Brush ink, double baseline) =>
        Draw(children, formula.Parts, size, ink, baseline);

    /// <summary>
    /// Adds the current <paramref name="session"/> snapshot's parts to
    /// <paramref name="children"/> of a Canvas, its baseline origin at
    /// (0, <paramref name="baseline"/>).
    /// </summary>
    public static void Draw(UIElementCollection children, Session session, double size, Brush ink, double baseline) =>
        Draw(children, session.Parts(), size, ink, baseline);

    /// <summary>
    /// Adds batched <paramref name="parts"/> to <paramref name="children"/> of a
    /// Canvas, with baseline origin at (0, <paramref name="baseline"/>).
    /// </summary>
    public static void Draw(UIElementCollection children, IReadOnlyList<Part> parts, double size, Brush ink,
                            double baseline)
    {
        var brushes = new Dictionary<Color, Brush>();
        Brush Paint(Color? c)
        {
            if (c is not { } color)
            {
                return ink;
            }
            if (!brushes.TryGetValue(color, out Brush? b))
            {
                b = new SolidColorBrush(Windows.UI.Color.FromArgb(color.A, color.R, color.G, color.B));
                brushes[color] = b;
            }
            return b;
        }
        foreach (Part part in parts)
        {
            switch (part)
            {
                case Run r:
                    // One Glyphs per glyph, at its baseline origin: a glyph
                    // drawn by shape_id, as DirectWrite's glyph runs draw them.
                    for (int i = 0; i < r.Ids.Length; i++)
                    {
                        children.Add(new Glyphs
                        {
                            FontUri = Font,
                            FontRenderingEmSize = r.Scale * size,
                            Indices = r.Ids[i].ToString(System.Globalization.CultureInfo.InvariantCulture),
                            OriginX = r.Positions[2 * i] * size,
                            OriginY = baseline + r.Positions[2 * i + 1] * size,
                            Fill = Paint(r.Color),
                        });
                    }
                    break;
                case Rule r:
                    var rect = new Rectangle { Width = r.Width * size, Height = r.Height * size, Fill = Paint(r.Color) };
                    SetLeft(rect, r.X * size);
                    SetTop(rect, baseline + r.Y * size);
                    children.Add(rect);
                    break;
                case StrokeRule sr:
                    var border = new Rectangle
                    {
                        Width = sr.Width * size,
                        Height = sr.Height * size,
                        Stroke = Paint(sr.Color),
                        StrokeThickness = sr.Thickness * size,
                    };
                    if (sr.Dashed)
                    {
                        border.StrokeDashArray = [3, 2];
                    }
                    SetLeft(border, sr.X * size);
                    SetTop(border, baseline + sr.Y * size);
                    children.Add(border);
                    break;
                case Fill f:
                    children.Add(new Microsoft.UI.Xaml.Shapes.Path
                    {
                        Data = Geometry(f, size, baseline),
                        Fill = Paint(f.Color),
                    });
                    break;
            }
        }
    }

    /// <summary>A fill as a geometry, <paramref name="size"/> DIPs to the em, its origin at (0, <paramref name="baseline"/>).</summary>
    public static PathGeometry Geometry(Fill fill, double size, double baseline)
    {
        var geometry = new PathGeometry { FillRule = FillRule.Nonzero };
        PathFigure? figure = null;
        int at = 0;
        Windows.Foundation.Point Next()
        {
            var p = new Windows.Foundation.Point(fill.Coords[at] * size, baseline + fill.Coords[at + 1] * size);
            at += 2;
            return p;
        }
        foreach (Verb v in fill.Verbs)
        {
            switch (v)
            {
                case Verb.Move:
                    figure = new PathFigure { StartPoint = Next(), IsFilled = true };
                    geometry.Figures.Add(figure);
                    break;
                case Verb.Line:
                    figure?.Segments.Add(new LineSegment { Point = Next() });
                    break;
                case Verb.Quad:
                    figure?.Segments.Add(new QuadraticBezierSegment { Point1 = Next(), Point2 = Next() });
                    break;
                case Verb.Cubic:
                    figure?.Segments.Add(new BezierSegment { Point1 = Next(), Point2 = Next(), Point3 = Next() });
                    break;
                case Verb.Close:
                    if (figure is not null)
                    {
                        figure.IsClosed = true;
                    }
                    break;
            }
        }
        return geometry;
    }
}
