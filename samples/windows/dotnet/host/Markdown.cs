// A tiny stand-in for "your Markdown renderer": it knows paragraphs,
// `# headings`, `*emphasis*`, `[links](url)`, `$…$` and `$$…$$`. The XAML
// and Reactor samples build their RichTextBlock from its blocks, as a real
// host would at its math nodes. It is sample code, not part of the library.
using FormulaCore;

namespace Host;

/// <summary>A block of the document.</summary>
public sealed record Block(Block.Kinds Kind, string Text)
{
    public enum Kinds { Heading, Paragraph, Display }
}

/// <summary>A piece of a line of text: text, math, emphasis or a link (its target in Value).</summary>
public sealed record Node(Node.Kinds Kind, string Value, IReadOnlyList<Node> Children)
{
    public enum Kinds { Text, Math, Emphasis, Link }
}

public static class Markdown
{
    /// <summary>Splits a document into blocks: headings, paragraphs and displays.</summary>
    public static List<Block> Parse(string markdown)
    {
        var blocks = new List<Block>();
        var paragraph = new List<string>();
        void Flush()
        {
            if (paragraph.Count > 0)
            {
                blocks.Add(new Block(Block.Kinds.Paragraph, string.Join(' ', paragraph)));
            }
            paragraph.Clear();
        }
        string[] lines = markdown.Split('\n');
        for (int i = 0; i < lines.Length; i++)
        {
            string line = lines[i].Trim(' ', '\t', '\r');
            if (line == "$$")
            {
                Flush();
                var body = new List<string>();
                for (i++; i < lines.Length && lines[i].Trim(' ', '\t', '\r') != "$$"; i++)
                {
                    body.Add(lines[i].Trim(' ', '\t', '\r'));
                }
                blocks.Add(new Block(Block.Kinds.Display, string.Join('\n', body)));
            }
            else if (line.StartsWith("# ", StringComparison.Ordinal))
            {
                Flush();
                blocks.Add(new Block(Block.Kinds.Heading, line[2..]));
            }
            else if (line.Length == 0)
            {
                Flush();
            }
            else
            {
                paragraph.Add(line);
            }
        }
        Flush();
        return blocks;
    }

    /// <summary>The pieces of a line of text.</summary>
    public static List<Node> Inlines(string text)
    {
        var out_ = new List<Node>();
        var plain = new System.Text.StringBuilder();
        void Flush()
        {
            if (plain.Length > 0)
            {
                out_.Add(new Node(Node.Kinds.Text, plain.ToString(), Array.Empty<Node>()));
            }
            plain.Clear();
        }
        int i = 0;
        while (i < text.Length)
        {
            char c = text[i];
            int close, mid;
            if (c == '$' && (close = text.IndexOf('$', i + 1)) >= 0)
            {
                Flush();
                out_.Add(new Node(Node.Kinds.Math, text[(i + 1)..close], Array.Empty<Node>()));
                i = close + 1;
            }
            else if (c == '*' && (close = text.IndexOf('*', i + 1)) >= 0)
            {
                Flush();
                out_.Add(new Node(Node.Kinds.Emphasis, "", Inlines(text[(i + 1)..close])));
                i = close + 1;
            }
            else if (c == '[' && (mid = text.IndexOf("](", i, StringComparison.Ordinal)) >= 0 &&
                     (close = text.IndexOf(')', mid + 2)) >= 0)
            {
                Flush();
                out_.Add(new Node(Node.Kinds.Link, text[(mid + 2)..close], Inlines(text[(i + 1)..mid])));
                i = close + 1;
            }
            else
            {
                plain.Append(c);
                i++;
            }
        }
        Flush();
        return out_;
    }

    /// <summary>Every formula of the blocks, in order, as Renderer.Document takes them.</summary>
    public static List<Source> Formulas(IEnumerable<Block> blocks)
    {
        var out_ = new List<Source>();
        void Walk(IEnumerable<Node> nodes)
        {
            foreach (Node n in nodes)
            {
                if (n.Kind == Node.Kinds.Math)
                {
                    out_.Add(new Source(n.Value));
                }
                else
                {
                    Walk(n.Children);
                }
            }
        }
        foreach (Block b in blocks)
        {
            if (b.Kind == Block.Kinds.Display)
            {
                out_.Add(new Source(b.Text, true));
            }
            else
            {
                Walk(Inlines(b.Text));
            }
        }
        return out_;
    }

    /// <summary>samples/document.md, found from the executable's folder upwards.</summary>
    public static string Document()
    {
        for (var d = new DirectoryInfo(AppContext.BaseDirectory); d is not null; d = d.Parent)
        {
            string file = System.IO.Path.Combine(d.FullName, "samples", "document.md");
            if (File.Exists(file))
            {
                return File.ReadAllText(file);
            }
        }
        return "samples/document.md not found.";
    }
}

/// <summary>
/// The page's formulas, laid out together so that numbers continue and
/// \eqref finds every \label; in-line formulas then know those labels.
/// Hand out each formula's outcome in document order with Next.
/// </summary>
public sealed class Page
{
    public Page(string markdown, double width, double size)
    {
        // tutorial:document
        var options = new Options { Tags = Numbers.Ams, Packages = new[] { "noerrors" } };
        var math = new Renderer(options);
        Blocks = Markdown.Parse(markdown);
        // Lay the page's formulas out together, so that numbers continue and
        // \eqref finds every \label; in-line formulas then know those labels.
        Outcomes = math.Document(Markdown.Formulas(Blocks), (float)(width / size));
        Running = math.Extend(Renderer.Labels(Outcomes));
        // end
    }

    public List<Block> Blocks { get; }

    public IReadOnlyList<Outcome> Outcomes { get; }

    /// <summary>The renderer for in-line formulas, which knows the page's labels.</summary>
    public Renderer Running { get; }

    private int next;

    /// <summary>The next formula's outcome, in document order.</summary>
    public Outcome Next() => Outcomes[next++];
}
