// The samples' tests, run in the app itself (`--test`), on the XAML the
// sample built: geometry, exact (every formula sits on its line's baseline,
// its box is the core's metrics times the font size, pieces are as far
// apart as their glue and wrap only at breaks), and pixels, with a tolerance
// (the page drawn by RenderTargetBitmap against a golden PNG per sample;
// the text is drawn clear, the formulas by formula-core). The XAML and
// Reactor samples share them. Results go to check.log next to the
// executable; the process exits with the number of failed checks.
// FORMULA_CORE_UPDATE_SNAPSHOTS=1 rewrites the goldens, and a missing one is
// written and printed (base64) to the log, and fails.
using FormulaCore;
using FormulaCore.WinUI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using System.Runtime.InteropServices.WindowsRuntime;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;

namespace Check;

public static class Tests
{
    /// <summary>The text's size in the samples, DIPs.</summary>
    public const double Size = 18;

    /// <summary>The page's width in the samples, DIPs.</summary>
    public const double Width = 600;

    private static readonly List<string> log = [];
    private static int failures;

    /// <summary>
    /// Writes an exception that ends the process to check.log, for CI: call
    /// it first thing.
    /// </summary>
    public static void Guard()
    {
        AppDomain.CurrentDomain.UnhandledException += (_, e) =>
            File.AppendAllText(Path.Combine(AppContext.BaseDirectory, "check.log"), $"FAIL unhandled: {e.ExceptionObject}\n");
    }

    // Between the probe's two frames, in DIPs.
    private const double Gap = 40;

    /// <summary>Whether the app was started to run the tests.</summary>
    public static bool Enabled => Environment.GetCommandLineArgs().Contains("--test");

    /// <summary>
    /// A formula drawn twice, by glyph id and as its outline (Paths), for
    /// the test that they cover the same pixels; ids "glyphs" and "outline".
    /// </summary>
    public static FrameworkElement Probe()
    {
        var math = new Renderer();
        Formula f = math.Formula(@"\int_0^1 \frac{\sqrt{x}}{1 + x^2}\,dx = \cancel{y}", true);
        const double em = 40;
        var ink = new SolidColorBrush(Microsoft.UI.Colors.Black);
        var glyphs = new Box(f, em, ink) { Margin = new Thickness(0) };
        var outline = new Canvas { Width = glyphs.Width, Height = glyphs.Height };
        foreach (Fill fill in f.Outline())
        {
            outline.Children.Add(new Microsoft.UI.Xaml.Shapes.Path { Data = Box.Geometry(fill, em, f.Ascent * em), Fill = ink });
        }
        Border Frame(FrameworkElement child, string id)
        {
            double width = Math.Ceiling((f.End - f.Start) * em) + 8;
            double height = Math.Ceiling((f.Ascent + f.Descent) * em) + 8;
            var b = new Border
            {
                Child = child,
                Width = width,
                Height = height,
                Padding = new Thickness(-f.Start * em + 4, 4, 0, 0),
                Background = new SolidColorBrush(Microsoft.UI.Colors.White),
                HorizontalAlignment = HorizontalAlignment.Left,
                VerticalAlignment = VerticalAlignment.Top,
            };
            child.HorizontalAlignment = HorizontalAlignment.Left;
            child.VerticalAlignment = VerticalAlignment.Top;
            AutomationProperties.SetAutomationId(b, id);
            return b;
        }
        // Side by side in one bitmap: a Glyphs element's bounds are the
        // font's line, taller than its ink, and a bitmap of an element takes
        // in all its children's bounds, so two bitmaps would not line up.
        var panel = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = Gap,
            HorizontalAlignment = HorizontalAlignment.Left,
        };
        panel.Children.Add(Frame(glyphs, "glyphs"));
        panel.Children.Add(Frame(outline, "outline"));
        AutomationProperties.SetAutomationId(panel, "probe");
        return panel;
    }

    /// <summary>
    /// Runs the tests once <paramref name="root"/> is laid out: the pages in
    /// the Borders with ids "light" and "dark", and the probe.
    /// </summary>
    public static void Run(FrameworkElement root, string name)
    {
        var timer = root.DispatcherQueue.CreateTimer();
        // Glyphs load their font as they first draw: give them time.
        timer.Interval = TimeSpan.FromSeconds(3);
        timer.IsRepeating = false;
        timer.Tick += async (_, _) =>
        {
            try
            {
                Geometry(Find<Border>(root, "light") ?? throw new InvalidOperationException("no light page"));
                await Glyphs(root);
                await Snapshot(Find<Border>(root, "light")!, $"document-{name}-light.png");
                await Snapshot(Find<Border>(root, "dark") ?? throw new InvalidOperationException("no dark page"),
                               $"document-{name}-dark.png");
            }
            catch (Exception e)
            {
                Fail($"{e.GetType().Name}: {e.Message}\n{e.StackTrace}");
            }
            log.Add(failures == 0 ? "ok" : $"{failures} failed");
            File.WriteAllLines(Path.Combine(AppContext.BaseDirectory, "check.log"), log);
            Environment.Exit(failures);
        };
        timer.Start();
    }

    private static void Fail(string what)
    {
        failures++;
        log.Add("FAIL " + what);
    }

    private static void Check(bool condition, string what)
    {
        if (!condition)
        {
            Fail(what);
        }
    }

    private static void Close(double a, double b, double tolerance, string what) =>
        Check(Math.Abs(a - b) <= tolerance, $"{what}: {a:F3} vs {b:F3}");

    /// <summary>A formula's box as the RichTextBlock placed it.</summary>
    private sealed record Placed(Box Box, double X, double Baseline, double Width, int Paragraph);

    private static void Geometry(Border page)
    {
        var blocks = new List<RichTextBlock>();
        Collect(page, blocks);
        Check(blocks.Count == 1, $"{blocks.Count} RichTextBlocks");
        RichTextBlock text = blocks[0];
        var placed = new List<Placed>();
        int index = 0;
        foreach (Microsoft.UI.Xaml.Documents.Block block in text.Blocks)
        {
            if (block is Paragraph p)
            {
                Walk(p.Inlines, text, placed, index);
            }
            index++;
        }
        Check(placed.Count > 40, $"{placed.Count} boxes");
        int displays = 0;
        bool wrapped = false;
        // The first line's baseline: the heading's formula sits on it.
        Close(placed[0].Baseline, text.BaselineOffset, 0.5, "the first formula on the first baseline");
        for (int i = 0; i < placed.Count; i++)
        {
            Placed b = placed[i];
            Formula f = b.Box.Formula;
            string what = $"{f.Alt} (box {i})";
            Check(b.Box.Size >= Size, what + ": its em");
            Close(b.Box.ActualHeight, (f.Ascent + f.Descent) * b.Box.Size, 0.01, what + ": height");
            if (b.Box.Piece is null && f.Tags.Count > 0)
            {
                displays++;
                Close(b.Width, Width, 0.01, what + ": a numbered display's width");
                continue;
            }
            Close(b.Width, f.Width * b.Box.Size, 0.01, what + ": width");
            if (i == 0 || placed[i - 1].Box.Piece is not { } before || b.Box.Piece is null ||
                placed[i - 1].Paragraph != b.Paragraph || placed[i - 1].Box.Formula.Alt != f.Alt)
            {
                continue;
            }
            // The next piece of the same formula.
            bool line = Math.Abs(placed[i - 1].Baseline - b.Baseline) < 0.5;
            if (line)
            {
                double gap = b.X - (placed[i - 1].X + placed[i - 1].Width);
                Close(gap, before.Glue * b.Box.Size, 1.0, what + ": the glue before it");
            }
            else
            {
                wrapped = true;
                Check(before.Penalty < 10000, what + ": wrapped where TeX may not break");
            }
        }
        Check(displays >= 1, $"{displays} numbered displays");
        Check(wrapped, "no formula wraps");
        log.Add($"geometry: {placed.Count} boxes, {displays} numbered displays");
    }

    private static void Walk(InlineCollection inlines, RichTextBlock text, List<Placed> out_, int paragraph)
    {
        foreach (Inline i in inlines)
        {
            if (i is Span s)
            {
                Walk(s.Inlines, text, out_, paragraph);
            }
            else if (i is InlineUIContainer { Child: Box box })
            {
                Windows.Foundation.Point at = box.TransformToVisual(text).TransformPoint(new Windows.Foundation.Point(0, 0));
                out_.Add(new Placed(box, at.X, at.Y + box.Formula.Ascent * box.Size, box.ActualWidth, paragraph));
            }
        }
    }

    /// <summary>Glyphs drawn by id and the outline cover the same pixels, to a pixel.</summary>
    private static async Task Glyphs(FrameworkElement root)
    {
        StackPanel probe = Find<StackPanel>(root, "probe") ?? throw new InvalidOperationException("no probe");
        (int w, int h, byte[] p) = await Pixels(probe);
        double scale = probe.XamlRoot.RasterizationScale;
        int frame = (int)Math.Round(Find<Border>(probe, "glyphs")!.ActualWidth * scale);
        int gap = (int)Math.Round(Gap * scale);
        // What the glyphs' bounds add on the left; the outline's add nothing.
        int left = w - 2 * frame - gap;
        Check(left >= 0, $"probe {w} px wide, its frames {frame} px");
        if (left < 0)
        {
            return;
        }
        // Dark pixels: the ink, on white; a frame's pixel (x, y).
        bool Covered(int at, int x, int y) => x >= 0 && y >= 0 && x < frame && y < h && p[(y * w + at + x) * 4] < 128;
        bool Around(int at, int x, int y)
        {
            for (int dy = -1; dy <= 1; dy++)
            {
                for (int dx = -1; dx <= 1; dx++)
                {
                    if (Covered(at, x + dx, y + dy))
                    {
                        return true;
                    }
                }
            }
            return false;
        }
        int a = left, b = left + frame + gap;
        int solid = 0, stray = 0;
        for (int y = 0; y < h; y++)
        {
            for (int x = 0; x < frame; x++)
            {
                solid += Covered(a, x, y) ? 1 : 0;
                stray += (Covered(a, x, y) && !Around(b, x, y)) || (Covered(b, x, y) && !Around(a, x, y)) ? 1 : 0;
            }
        }
        Check(solid > 100, $"glyphs drew {solid} pixels");
        Check(stray == 0, $"{stray} pixels of the glyphs and the outline are more than a pixel apart");
        log.Add($"glyphs: {solid} pixels, {stray} apart");
    }

    private static async Task<(int, int, byte[])> Pixels(UIElement element)
    {
        var bitmap = new RenderTargetBitmap();
        await bitmap.RenderAsync(element);
        IBuffer buffer = await bitmap.GetPixelsAsync();
        return (bitmap.PixelWidth, bitmap.PixelHeight, buffer.ToArray());
    }

    private static async Task Snapshot(Border page, string name)
    {
        (int w, int h, byte[] actual) = await Pixels(page);
        string file = Path.Combine(Golden(), name);
        byte[] png = await Encode(w, h, actual);
        bool update = Environment.GetEnvironmentVariable("FORMULA_CORE_UPDATE_SNAPSHOTS") is not null;
        if (update || !File.Exists(file))
        {
            File.WriteAllBytes(file, png);
            Dump(png, name);
            Check(update, $"{name}: no golden; wrote it (and printed it above)");
            return;
        }
        (int gw, int gh, byte[] golden) = await Decode(file);
        if (gw != w || gh != h)
        {
            Fail($"{name}: {w}x{h}, golden {gw}x{gh}");
            Dump(png, "actual-" + name);
            return;
        }
        int different = 0;
        for (int i = 0; i < actual.Length; i += 4)
        {
            int d = 0;
            for (int c = 0; c < 4; c++)
            {
                d = Math.Max(d, Math.Abs(actual[i + c] - golden[i + c]));
            }
            different += d > 51 ? 1 : 0; // 0.2
        }
        double ratio = (double)different / (w * h);
        if (ratio > 0.002)
        {
            Dump(png, "actual-" + name);
        }
        Check(ratio <= 0.002, $"{name}: {different} pixels differ");
        log.Add($"{name}: {w}x{h}, {different} pixels differ");
    }

    /// <summary>samples/windows/dotnet/golden, found from the executable's folder upwards.</summary>
    private static string Golden()
    {
        for (var d = new DirectoryInfo(AppContext.BaseDirectory); d is not null; d = d.Parent)
        {
            string samples = Path.Combine(d.FullName, "samples", "windows", "dotnet");
            if (Directory.Exists(samples))
            {
                return Directory.CreateDirectory(Path.Combine(samples, "golden")).FullName;
            }
        }
        throw new DirectoryNotFoundException("samples/windows/dotnet/golden");
    }

    private static async Task<byte[]> Encode(int w, int h, byte[] pixels)
    {
        using var stream = new InMemoryRandomAccessStream();
        BitmapEncoder encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, stream);
        encoder.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, (uint)w, (uint)h, 96, 96, pixels);
        await encoder.FlushAsync();
        var out_ = new byte[stream.Size];
        stream.Seek(0);
        await stream.ReadAsync(out_.AsBuffer(), (uint)out_.Length, InputStreamOptions.None);
        return out_;
    }

    private static async Task<(int, int, byte[])> Decode(string file)
    {
        using var stream = new InMemoryRandomAccessStream();
        await stream.WriteAsync(File.ReadAllBytes(file).AsBuffer());
        stream.Seek(0);
        BitmapDecoder decoder = await BitmapDecoder.CreateAsync(stream);
        PixelDataProvider data = await decoder.GetPixelDataAsync(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied,
            new BitmapTransform(), ExifOrientationMode.IgnoreExifOrientation, ColorManagementMode.DoNotColorManage);
        return ((int)decoder.PixelWidth, (int)decoder.PixelHeight, data.DetachPixelData());
    }

    /// <summary>Prints a PNG to the log as base64 in numbered lines, so that a run's output can be turned back into the file.</summary>
    private static void Dump(byte[] png, string name)
    {
        string text = Convert.ToBase64String(png);
        int n = 0;
        for (int at = 0; at < text.Length; at += 1000, n++)
        {
            log.Add($"png {name} {n} {text.Substring(at, Math.Min(1000, text.Length - at))}");
        }
        log.Add($"png {name} done {n}");
    }

    private static T? Find<T>(DependencyObject root, string id) where T : FrameworkElement
    {
        if (root is T t && AutomationProperties.GetAutomationId(t) == id)
        {
            return t;
        }
        for (int i = 0, n = VisualTreeHelper.GetChildrenCount(root); i < n; i++)
        {
            if (Find<T>(VisualTreeHelper.GetChild(root, i), id) is { } found)
            {
                return found;
            }
        }
        return null;
    }

    private static void Collect(DependencyObject root, List<RichTextBlock> out_)
    {
        if (root is RichTextBlock r)
        {
            out_.Add(r);
            return;
        }
        for (int i = 0, n = VisualTreeHelper.GetChildrenCount(root); i < n; i++)
        {
            Collect(VisualTreeHelper.GetChild(root, i), out_);
        }
    }
}
