// The WinUI 3 XAML sample (C#): samples/document.md as a RichTextBlock. XAML's
// text engine takes no DirectWrite inline objects, so each formula (each
// piece of an in-line one) is a FormulaCore.WinUI.Box in an
// InlineUIContainer, joined to the next by a space as wide as TeX's glue.
using FormulaCore;
using FormulaCore.WinUI;
using Host;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Run = Microsoft.UI.Xaml.Documents.Run;

namespace Sample;

public sealed partial class MainWindow : Window
{
    private const double Size = Check.Tests.Size;
    private const double Width = Check.Tests.Width;

    public MainWindow()
    {
        InitializeComponent();
        string markdown = Markdown.Document();
        if (!Check.Tests.Enabled)
        {
            var ink = (Brush)Application.Current.Resources["TextFillColorPrimaryBrush"];
            Panel.Children.Add(Build(markdown, null, ink));
            return;
        }
        // The tests: the page on light and dark, its text clear, and the probe.
        var clear = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        Panel.Children.Add(Frame(Build(markdown, clear, new SolidColorBrush(Microsoft.UI.Colors.Black)), "light",
                                 Microsoft.UI.Colors.White));
        Panel.Children.Add(Frame(Build(markdown, clear, new SolidColorBrush(Microsoft.UI.Colors.White)), "dark",
                                 Windows.UI.Color.FromArgb(255, 30, 30, 30)));
        Panel.Children.Add(Check.Tests.Probe());
        Check.Tests.Run(Panel, "xaml");
    }

    private static Border Frame(UIElement page, string id, Windows.UI.Color background)
    {
        var b = new Border
        {
            Child = page,
            Padding = new Thickness(16),
            Background = new SolidColorBrush(background),
            HorizontalAlignment = HorizontalAlignment.Left
        };
        AutomationProperties.SetAutomationId(b, id);
        return b;
    }

    /// <summary>The page, its text in <paramref name="text"/> (null: the theme's), its formulas in <paramref name="ink"/>.</summary>
    private static RichTextBlock Build(string markdown, Brush? text, Brush ink)
    {
        var page = new Host.Page(markdown, Width, Size);
        var block = new RichTextBlock
        {
            FontFamily = new FontFamily("Segoe UI"),
            FontSize = Size,
            Width = Width,
            TextWrapping = TextWrapping.Wrap,
        };
        if (text is not null)
        {
            block.Foreground = text;
        }
        // The advance of a space in the RichTextBlock's font, for the glue.
        Space space = Fragment.Measure(block.FontFamily);

        void Walk(IEnumerable<Node> nodes, InlineCollection out_, double em)
        {
            foreach (Node n in nodes)
            {
                switch (n.Kind)
                {
                    case Node.Kinds.Text:
                        out_.Add(new Run { Text = n.Value });
                        break;
                    case Node.Kinds.Math:
                        // tutorial:inline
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
                        // end
                        break;
                    case Node.Kinds.Emphasis:
                        var italic = new Italic();
                        Walk(n.Children, italic.Inlines, em);
                        out_.Add(italic);
                        break;
                    default:
                        // A Hyperlink holds only text, so a link is underlined.
                        var link = new Underline();
                        Walk(n.Children, link.Inlines, em);
                        out_.Add(link);
                        break;
                }
            }
        }

        foreach (Host.Block b in page.Blocks)
        {
            var paragraph = new Paragraph { Margin = new Thickness(0, 0, 0, Size * 0.75) };
            if (b.Kind == Host.Block.Kinds.Display)
            {
                Outcome o = page.Next();
                if (o.Formula is { } f)
                {
                    // tutorial:display
                    // A display: centered, or numbered, as wide as the page.
                    bool numbered = f.Tags.Count > 0;
                    paragraph.TextAlignment = numbered ? TextAlignment.Left : TextAlignment.Center;
                    paragraph.Inlines.Add(new InlineUIContainer { Child = new Box(f, Size, ink, numbered ? Width : 0) });
                    // The line is not deeper for the box's descent: the
                    // paragraph's margin makes room for it.
                    paragraph.Margin = new Thickness(0, 0, 0, (0.75 + f.Descent) * Size);
                    // end
                }
                else
                {
                    paragraph.Inlines.Add(new Run { Text = b.Text });
                }
            }
            else
            {
                double em = b.Kind == Host.Block.Kinds.Heading ? Size * 1.6 : Size;
                paragraph.FontSize = em;
                Walk(Markdown.Inlines(b.Text), paragraph.Inlines, em);
            }
            block.Blocks.Add(paragraph);
        }
        return block;
    }
}
