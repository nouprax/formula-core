// A laid-out formula and what it draws, copied out of the display list of
// the C ABI.
using System.Runtime.InteropServices;
using System.Text;
using FormulaCore.Interop;

namespace FormulaCore;

/// <summary>An sRGB color with alpha (255 is opaque).</summary>
public readonly record struct Color(byte R, byte G, byte B, byte A);

/// <summary>
/// An equation number or <c>\tag</c> the formula draws; (X, Y) is the left
/// end of its baseline, in em from the formula's baseline origin, y down.
/// </summary>
/// <param name="Text">As shown, e.g. "(3)".</param>
/// <param name="Reference">As <c>\ref</c> shows it, e.g. "3".</param>
/// <param name="Label">Its <c>\label</c>, if any.</param>
/// <param name="Number">Its automatic number; none for a <c>\tag</c>.</param>
/// <param name="X">The left end of its baseline.</param>
/// <param name="Y">Its baseline.</param>
/// <param name="Width">Its advance.</param>
public sealed record Tag(string Text, string Reference, string? Label, uint? Number, float X, float Y, float Width);

/// <summary>
/// A <c>\ref</c> or <c>\eqref</c> area, in em from the formula's baseline
/// origin, y down; (X, Y) is its top-left corner. <c>Defined</c> is false for
/// a label no formula defines (shown as ???).
/// </summary>
public sealed record Link(string Label, bool Defined, float X, float Y, float Width, float Height);

/// <summary>
/// What a formula paints, in painting order: glyph runs, rules and fills, in
/// em from its baseline origin, y down. Without a color of its own, a part
/// takes the text's.
/// </summary>
public abstract record Part(Color? Color);

/// <summary>
/// Glyphs of the math font, at <c>Scale</c> times the text's size:
/// <c>Ids[i]</c> (a glyph id) is drawn with its baseline origin at
/// (<c>Positions[2i]</c>, <c>Positions[2i + 1]</c>). <c>Codes</c> are the
/// characters they show, for search and copy.
/// </summary>
public sealed record Run(float Scale, ushort[] Ids, float[] Positions, uint[] Codes, Color? Color) : Part(Color);

/// <summary>A filled rectangle, (X, Y) its top-left corner.</summary>
public sealed record Rule(float X, float Y, float Width, float Height, Color? Color) : Part(Color);

/// <summary>Path commands, as the C ABI's <c>FcPathVerb</c>.</summary>
public enum Verb : byte
{
    /// <summary>Starts a figure at one point.</summary>
    Move = 0,
    /// <summary>A line to one point.</summary>
    Line = 1,
    /// <summary>A quadratic curve: a control point, then its end.</summary>
    Quad = 2,
    /// <summary>A cubic curve: two control points, then its end.</summary>
    Cubic = 3,
    /// <summary>Closes the figure.</summary>
    Close = 4,
}

/// <summary>
/// A filled outline (nonzero winding): each verb takes its points from
/// <c>Coords</c> in order, as x, y pairs (move and line one, quad two, cubic
/// three, close none).
/// </summary>
public sealed record Fill(Verb[] Verbs, float[] Coords, Color? Color) : Part(Color);

/// <summary>
/// Frees what the C ABI handed out (a display list, segments or a document)
/// once no formula from it is left.
/// </summary>
internal sealed unsafe class Owner
{
    private readonly void* handle;
    private readonly delegate*<void*, void> free;

    internal Owner(void* handle, delegate*<void*, void> free)
    {
        this.handle = handle;
        this.free = free;
    }

    ~Owner() => free(handle);
}

/// <summary>
/// A laid-out formula. Lengths are in em of the text it sits in: multiply by
/// the font size. It holds its display list, which is freed with the last
/// formula that uses it.
/// </summary>
public sealed unsafe class Formula
{
    private readonly Owner owner;
    private readonly FcDisplayList* list;
    private readonly FcMetrics metrics;
    private Part[]? parts;

    internal Formula(Owner owner, FcDisplayList* list)
    {
        this.owner = owner;
        this.list = list;
        metrics = Native.fc_display_list_metrics(list);
        Alt = Text.Read(Native.fc_display_list_alt_text(list)) ?? "";
        var tags = new Tag[(int)Native.fc_display_list_tag_count(list)];
        for (int i = 0; i < tags.Length; i++)
        {
            FcTag t;
            Native.fc_display_list_tag(list, (nuint)i, &t);
            tags[i] = new Tag(Text.Read(t.text) ?? "", Text.Read(t.reference) ?? "", Text.Read(t.label),
                              t.has_number ? t.number : null, t.x, t.y, t.width);
        }
        Tags = tags;
        var links = new Link[(int)Native.fc_display_list_link_count(list)];
        for (int i = 0; i < links.Length; i++)
        {
            FcLink l;
            Native.fc_display_list_link(list, (nuint)i, &l);
            links[i] = new Link(Text.Read(l.label) ?? "", l.defined, l.x, l.y, l.width, l.height);
        }
        Links = links;
    }

    /// <summary>The advance: where the text after it starts.</summary>
    public float Width => metrics.width;

    /// <summary>The height above the baseline.</summary>
    public float Ascent => metrics.ascent;

    /// <summary>The depth below the baseline.</summary>
    public float Descent => metrics.descent;

    /// <summary>The ink's left end (at most 0): an italic letter can overhang the box.</summary>
    public float Start => metrics.ink_left;

    /// <summary>The ink's right end (at least <see cref="Width"/>).</summary>
    public float End => metrics.ink_right;

    /// <summary>A description for accessibility (UI Automation's Name): the source, white space collapsed.</summary>
    public string Alt { get; }

    /// <summary>Its equation numbers and tags.</summary>
    public IReadOnlyList<Tag> Tags { get; }

    /// <summary>Its <c>\ref</c> and <c>\eqref</c> areas.</summary>
    public IReadOnlyList<Link> Links { get; }

    /// <summary>What it paints, in painting order; read once, on first use.</summary>
    public IReadOnlyList<Part> Parts => parts ??= Read();

    private Part[] Read()
    {
        nuint count;
        byte* ops = Native.fc_display_list_ops(list, &count);
        var out_ = new Part[(int)count];
        nuint run = 0, rule = 0, fill = 0;
        for (int i = 0; i < out_.Length; i++)
        {
            switch (ops[i])
            {
                case 0:
                    {
                        FcGlyphRun r;
                        Native.fc_display_list_run(list, run++, &r);
                        int n = (int)r.count;
                        out_[i] = new Run(r.scale, new ReadOnlySpan<ushort>(r.glyph_ids, n).ToArray(),
                                          new ReadOnlySpan<float>(r.positions, 2 * n).ToArray(),
                                          new ReadOnlySpan<uint>(r.codepoints, n).ToArray(), Paint(r.has_color, r.color));
                        break;
                    }
                case 1:
                    {
                        FcRule r;
                        Native.fc_display_list_rule(list, rule++, &r);
                        out_[i] = new Rule(r.x, r.y, r.width, r.height, Paint(r.has_color, r.color));
                        break;
                    }
                default:
                    {
                        FcFill f;
                        Native.fc_display_list_fill(list, fill++, &f);
                        out_[i] = new Fill(MemoryMarshal.Cast<byte, Verb>(new ReadOnlySpan<byte>(f.verbs, (int)f.verb_count)).ToArray(),
                                           new ReadOnlySpan<float>(f.coords, (int)f.coord_count).ToArray(),
                                           Paint(f.has_color, f.color));
                        break;
                    }
            }
        }
        GC.KeepAlive(owner);
        return out_;
    }

    /// <summary>
    /// Its outline as fills, glyphs included, for a host that cannot draw a
    /// glyph by id (a mask, an export); in painting order.
    /// </summary>
    public IReadOnlyList<Fill> Outline()
    {
        FcGlyphOutlines* outlines = Native.fc_glyph_outlines(list);
        try
        {
            var out_ = new List<Fill>();
            foreach (Part p in Parts)
            {
                switch (p)
                {
                    case Run r:
                        for (int i = 0; i < r.Ids.Length; i++)
                        {
                            nuint at = Native.fc_glyph_outlines_find(outlines, r.Ids[i]);
                            ushort id;
                            FcFill f;
                            if (at == nuint.MaxValue || !Native.fc_glyph_outlines_get(outlines, at, &id, &f))
                            {
                                continue;
                            }
                            var coords = new ReadOnlySpan<float>(f.coords, (int)f.coord_count).ToArray();
                            for (int k = 0; k < coords.Length; k += 2)
                            {
                                coords[k] = r.Positions[2 * i] + coords[k] * r.Scale;
                                coords[k + 1] = r.Positions[2 * i + 1] + coords[k + 1] * r.Scale;
                            }
                            var verbs = MemoryMarshal.Cast<byte, Verb>(new ReadOnlySpan<byte>(f.verbs, (int)f.verb_count)).ToArray();
                            out_.Add(new Fill(verbs, coords, r.Color));
                        }
                        break;
                    case Rule r:
                        out_.Add(new Fill([Verb.Move, Verb.Line, Verb.Line, Verb.Line, Verb.Close],
                                          [r.X, r.Y, r.X + r.Width, r.Y, r.X + r.Width, r.Y + r.Height, r.X, r.Y + r.Height],
                                          r.Color));
                        break;
                    case Fill f:
                        out_.Add(f);
                        break;
                }
            }
            return out_;
        }
        finally
        {
            Native.fc_glyph_outlines_free(outlines);
            GC.KeepAlive(owner);
        }
    }

    private static Color? Paint(bool has, FcColor c) => has ? new Color(c.r, c.g, c.b, c.a) : null;
}

/// <summary>UTF-8 in and out of the C ABI.</summary>
internal static unsafe class Text
{
    internal static string? Read(byte* text) => text == null ? null : Marshal.PtrToStringUTF8((nint)text);

    /// <summary>NUL-terminated UTF-8.</summary>
    internal static byte[] Write(string text)
    {
        var out_ = new byte[Encoding.UTF8.GetByteCount(text) + 1];
        Encoding.UTF8.GetBytes(text, out_);
        return out_;
    }
}
