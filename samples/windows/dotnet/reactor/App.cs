// The WinUI Reactor sample (C#): samples/document.md as a Reactor
// RichTextBlock, described in C# instead of XAML. Each formula (each piece of
// an in-line one) is a FormulaCore.WinUI.Box, embedded with InlineUI, and
// joined to the next by a run as wide as TeX's glue.
using FormulaCore.WinUI;
using Host;
using Microsoft.UI.Reactor;
using Microsoft.UI.Reactor.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using static Microsoft.UI.Reactor.Factories;
using Outcome = FormulaCore.Outcome;

Check.Tests.Guard();
Start();

// Apart from the guard, so that an assembly that fails to load fails here,
// once the guard is listening.
[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
static void Start() => ReactorApp.Run<Sample.App>("formula-core (WinUI Reactor, C#)", 720, 900);

namespace Sample
{
    internal sealed class App : Component
    {
        private const double Size = Check.Tests.Size;
        private const double Width = Check.Tests.Width;

        public override Element Render()
        {
            string markdown = Markdown.Document();
            if (!Check.Tests.Enabled)
            {
                var ink = (Brush)Application.Current.Resources["TextFillColorPrimaryBrush"];
                return ScrollViewer(Page(markdown, null, ink).Margin(16));
            }
            // The tests: the page on light and dark, its text clear, and the probe.
            var clear = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
            return ScrollViewer(VStack(16,
                Frame(Page(markdown, clear, new SolidColorBrush(Microsoft.UI.Colors.Black)), "light", "#FFFFFFFF"),
                Frame(Page(markdown, clear, new SolidColorBrush(Microsoft.UI.Colors.White)), "dark", "#FF1E1E1E"),
                XamlHost(Check.Tests.Probe)
            ).Padding(16)).OnMount(root => Check.Tests.Run(root, "reactor"));
        }

        // The tests' pages are on fixed colors, not the theme's.
        private static Element Frame(Element page, string id, string background) =>
            Border(page).Background(background).Padding(16)
                .HorizontalAlignment(HorizontalAlignment.Left).AutomationId(id);

        /// <summary>The page, its text in <paramref name="text"/> (null: the theme's), its formulas in <paramref name="ink"/>.</summary>
        private static RichTextBlockElement Page(string markdown, Brush? text, Brush ink)
        {
            var page = new Host.Page(markdown, Width, Size);
            var family = new FontFamily("Segoe UI");
            // The advance of a space in the RichTextBlock's font, for the glue.
            Space space = Fragment.Measure(family);

            // tutorial:reactor
            // An in-line formula as Reactor inlines: a box per piece, and the
            // runs between them.
            static IEnumerable<RichTextInline> Inlines(Fragment f, bool italic) => f.Items.Select(i =>
                i.Box is { } box ? InlineUI(box)
                : i.Text is { } t ? new RichTextRun(t) { CharacterSpacing = i.Spacing, IsItalic = italic }
                : (RichTextInline)new RichTextLineBreak());
            // end

            void Walk(IEnumerable<Node> nodes, List<RichTextInline> out_, double em, bool italic, bool link)
            {
                foreach (Node n in nodes)
                {
                    switch (n.Kind)
                    {
                        case Node.Kinds.Text:
                            out_.Add(new RichTextRun(n.Value)
                            {
                                IsItalic = italic,
                                TextDecorations = link ? Windows.UI.Text.TextDecorations.Underline : null,
                            });
                            break;
                        case Node.Kinds.Math:
                            Outcome o = page.Next();
                            if (o.Error is null)
                            {
                                out_.AddRange(Inlines(new Fragment(page.Running.Pieces(n.Value), em, ink, space), italic));
                            }
                            else if (o.Formula is not null)
                            {
                                out_.AddRange(Inlines(new Fragment(o.Formula, em, ink, space), italic));
                            }
                            else
                            {
                                out_.Add(new RichTextRun($"${n.Value}$")
                                {
                                    Foreground = new SolidColorBrush(Microsoft.UI.Colors.Red),
                                });
                            }
                            break;
                        case Node.Kinds.Emphasis:
                            Walk(n.Children, out_, em, true, link);
                            break;
                        default:
                            // A Hyperlink holds only text, so a link is underlined.
                            Walk(n.Children, out_, em, italic, true);
                            break;
                    }
                }
            }

            var paragraphs = new List<RichTextParagraph>();
            foreach (Host.Block b in page.Blocks)
            {
                var inlines = new List<RichTextInline>();
                double em = Size;
                Microsoft.UI.Xaml.TextAlignment? alignment = null;
                double below = 0.75;
                if (b.Kind == Host.Block.Kinds.Display)
                {
                    Outcome o = page.Next();
                    if (o.Formula is { } f)
                    {
                        bool numbered = f.Tags.Count > 0;
                        alignment = numbered ? Microsoft.UI.Xaml.TextAlignment.Left : Microsoft.UI.Xaml.TextAlignment.Center;
                        inlines.Add(InlineUI(() => new Box(f, Size, ink, numbered ? Width : 0)));
                        // The line is not deeper for the box's descent.
                        below += f.Descent;
                    }
                    else
                    {
                        inlines.Add(new RichTextRun(b.Text));
                    }
                }
                else
                {
                    em = b.Kind == Host.Block.Kinds.Heading ? Size * 1.6 : Size;
                    Walk(Markdown.Inlines(b.Text), inlines, em, false, false);
                }
                paragraphs.Add(new RichTextParagraph([.. inlines])
                {
                    Margin = new Thickness(0, 0, 0, Size * below),
                    FontSize = em,
                    TextAlignment = alignment,
                });
            }
            RichTextBlockElement block = RichTextBlock([.. paragraphs]) with
            {
                FontFamily = family,
                FontSize = Size,
                TextWrapping = TextWrapping.Wrap,
                Foreground = text,
            };
            return block.Width(Width);
        }
    }
}
