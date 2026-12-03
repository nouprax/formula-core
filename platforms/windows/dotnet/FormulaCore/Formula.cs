// A laid-out formula and its Composition IR (`IR_VERSION = 1`) tape, steps,
// batched drawing parts, and glyph outlines over the C ABI (`FcFormula`).
using System.Runtime.InteropServices;
using System.Text;
using FormulaCore.Interop;

namespace FormulaCore;

/// <summary>An sRGB color with alpha (255 is opaque).</summary>
public readonly record struct Color(byte R, byte G, byte B, byte A);

/// <summary>
/// Deterministic 16.16 fixed-point box and horizontal ink bounds in <c>EmUnit</c>
/// (<see cref="Formula.OneEm"/> = <c>65536</c>, <c>u</c> right, <c>v</c> up).
/// </summary>
public readonly record struct EmBounds(int Width, int Ascent, int Descent, int InkStart, int InkEnd);

/// <summary>Flat command opcode in a Composition IR tape.</summary>
public enum FlatOp : byte
{
    /// <summary>Filled axis-aligned rectangle covering <c>[u, u + width] × [v - descent, v + ascent]</c>.</summary>
    FillRect = 0,
    /// <summary>Stroked border around <c>[u, u + width] × [v - descent, v + ascent]</c>.</summary>
    StrokeRect = 1,
    /// <summary>Positioned OpenType shape/glyph at baseline origin <c>(u, v)</c>.</summary>
    DrawChar = 2,
    /// <summary>Diagonal stroke(s) across <c>[u, u + width] × [v - descent, v + ascent]</c>.</summary>
    DrawLine = 3,
    /// <summary>Filled vector contour (nonzero winding) over <c>Steps[StepStart..StepStart + StepCount]</c>.</summary>
    FillContour = 4,
}

/// <summary>Paint specification kind in a <see cref="FlatCmd"/>.</summary>
public enum PaintKind : byte
{
    /// <summary>Inherits the host foreground brush/color.</summary>
    Inherit = 0,
    /// <summary>Uses a host theme override for <c>ThemeSlot</c>, or falls back to <c>FixedColor</c>.</summary>
    Semantic = 1,
    /// <summary>Explicit sRGB color packed as <c>0xRRGGBBAA</c>.</summary>
    FixedSrgb = 2,
}

/// <summary>Semantic role of a layout frame in the Composition IR.</summary>
public enum FrameRole : byte
{
    /// <summary>Horizontal row sequence.</summary>
    Row = 0,
    /// <summary>Braced group scope.</summary>
    GroupScope = 1,
    /// <summary>Generalized fraction.</summary>
    Fraction = 2,
    /// <summary>Radical root/radicand.</summary>
    Radical = 3,
    /// <summary>Base with superscript/subscript.</summary>
    Scripts = 4,
    /// <summary>Left/right delimited group.</summary>
    Delimited = 5,
    /// <summary>Math accent or over/under brace.</summary>
    Accent = 6,
    /// <summary>Matrix or alignment array.</summary>
    Table = 7,
    /// <summary>Single cell in a table.</summary>
    TableCell = 8,
    /// <summary>Boxed or enclosed container.</summary>
    Boxed = 9,
    /// <summary>Text-mode run.</summary>
    TextRun = 10,
    /// <summary>Recovered parse error box.</summary>
    ErrorBox = 11,
}

/// <summary>Caret attachment side at a UTF-8 byte boundary.</summary>
public enum CaretSide : byte
{
    /// <summary>Attached to the preceding item (left/upstream).</summary>
    Upstream = 0,
    /// <summary>Attached to the following item (right/downstream).</summary>
    Downstream = 1,
}

/// <summary>Path commands, matching the C ABI's <c>FcPathVerb</c> / <c>PathVerb</c>.</summary>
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
/// One flat drawing command from a Composition IR tape (<c>1 em == 65536</c>,
/// <c>U</c> right, <c>V</c> up above baseline).
/// </summary>
public readonly record struct FlatCmd(
    FlatOp Op,
    byte Slot,
    byte DirMask,
    bool Dashed,
    PaintKind PaintKind,
    byte ThemeSlot,
    ushort ShapeId,
    uint FixedColor,
    int U,
    int V,
    int Width,
    int Ascent,
    int Descent,
    int Thickness,
    int Scale,
    uint Codepoint,
    uint StepStart,
    uint StepCount,
    uint SrcStart,
    uint SrcEnd);

/// <summary>
/// One vector contour step in <c>EmUnit</c> (<c>1 em == 65536</c>, <c>U</c> right, <c>V</c> up).
/// </summary>
public readonly record struct PathStep(Verb Verb, int U1, int V1, int U2, int V2, int U, int V);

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
/// What a formula paints, in painting order: glyph runs, rules, stroked borders
/// and fills, in em from its baseline origin, y down. Without a color of its
/// own, a part takes the text's.
/// </summary>
public abstract record Part(Color? Color);

/// <summary>
/// Consecutive glyphs of the math font sharing scale and color, at <c>Scale</c>
/// times the text's size: <c>Ids[i]</c> (an OpenType <c>shape_id</c>) is drawn
/// with its baseline origin at (<c>Positions[2i]</c>, <c>Positions[2i + 1]</c>).
/// <c>Codes</c> are the codepoints they show, for search and copy.
/// </summary>
public sealed record Run(float Scale, ushort[] Ids, float[] Positions, uint[] Codes, Color? Color) : Part(Color);

/// <summary>A filled rectangle, (X, Y) its top-left corner in y-down em.</summary>
public sealed record Rule(float X, float Y, float Width, float Height, Color? Color) : Part(Color);

/// <summary>An inset stroked border rectangle, (X, Y) its top-left corner in y-down em.</summary>
public sealed record StrokeRule(float X, float Y, float Width, float Height, float Thickness, bool Dashed, Color? Color)
    : Part(Color);

/// <summary>
/// A filled outline (nonzero winding): each verb takes its points from
/// <c>Coords</c> in order, as x, y pairs (move and line one, quad two, cubic
/// three, close none).
/// </summary>
public sealed record Fill(Verb[] Verbs, float[] Coords, Color? Color) : Part(Color);

/// <summary>
/// Frees what the C ABI handed out (a formula, segments or a document)
/// once no managed wrapper referencing it remains.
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
/// Shared tape-to-parts decoder converting <c>FcFlatCmd</c> + <c>FcPathStep</c>
/// (<c>u</c> right, <c>v</c> up in <c>EmUnit</c>) into <c>y</c>-down <see cref="Part"/>s.
/// </summary>
internal static unsafe class TapeReader
{
    internal const float InvEm = 1.0f / Formula.OneEm;
    private const byte SlantUp = 1;
    private const byte SlantDown = 2;

    internal static Color UnpackColor(uint c) =>
        new((byte)((c >> 24) & 0xFF), (byte)((c >> 16) & 0xFF), (byte)((c >> 8) & 0xFF), (byte)(c & 0xFF));

    internal static Color? ResolvePaint(byte paintKind, byte themeSlot, uint fixedColor,
                                        IReadOnlyDictionary<byte, Color>? theme)
    {
        if (paintKind == (byte)PaintKind.Inherit)
        {
            return null;
        }
        if (paintKind == (byte)PaintKind.Semantic)
        {
            if (theme is not null && theme.TryGetValue(themeSlot, out Color overrideColor))
            {
                return overrideColor;
            }
            if (themeSlot == 0)
            {
                return null;
            }
            return UnpackColor(fixedColor);
        }
        if (paintKind == (byte)PaintKind.FixedSrgb)
        {
            return UnpackColor(fixedColor);
        }
        return null;
    }

    internal static FlatCmd[] ReadCmds(FcFlatCmd* cmds, int count)
    {
        if (cmds == null || count <= 0)
        {
            return [];
        }
        var out_ = new FlatCmd[count];
        for (int i = 0; i < count; i++)
        {
            ref readonly FcFlatCmd c = ref cmds[i];
            out_[i] = new FlatCmd(
                (FlatOp)c.op,
                c.slot,
                c.dir_mask,
                c.dashed != 0,
                (PaintKind)c.paint_kind,
                c.theme_slot,
                c.shape_id,
                c.fixed_color,
                c.u,
                c.v,
                c.width,
                c.ascent,
                c.descent,
                c.thickness,
                c.scale,
                c.codepoint,
                c.step_start,
                c.step_count,
                c.src_start,
                c.src_end);
        }
        return out_;
    }

    internal static PathStep[] ReadSteps(FcPathStep* steps, int count)
    {
        if (steps == null || count <= 0)
        {
            return [];
        }
        var out_ = new PathStep[count];
        for (int i = 0; i < count; i++)
        {
            ref readonly FcPathStep s = ref steps[i];
            out_[i] = new PathStep((Verb)s.verb, s.u1, s.v1, s.u2, s.v2, s.u, s.v);
        }
        return out_;
    }

    internal static Part[] ReadParts(FcFlatCmd* cmds, int cmdCount, FcPathStep* steps, int stepCount,
                                     IReadOnlyDictionary<byte, Color>? theme = null)
    {
        if (cmds == null || cmdCount <= 0)
        {
            return [];
        }

        var parts = new List<Part>(cmdCount);
        int i = 0;
        while (i < cmdCount)
        {
            ref readonly FcFlatCmd cmd = ref cmds[i];
            Color? color = ResolvePaint(cmd.paint_kind, cmd.theme_slot, cmd.fixed_color, theme);

            if (cmd.op == (byte)FlatOp.DrawChar)
            {
                if (cmd.shape_id == 0)
                {
                    i++;
                    continue;
                }
                int scaleEm = cmd.scale;
                int end = i + 1;
                int glyphCount = 1;
                while (end < cmdCount)
                {
                    ref readonly FcFlatCmd next = ref cmds[end];
                    if (next.op != (byte)FlatOp.DrawChar || next.shape_id == 0 || next.scale != scaleEm)
                    {
                        break;
                    }
                    Color? nextColor = ResolvePaint(next.paint_kind, next.theme_slot, next.fixed_color, theme);
                    if (nextColor != color)
                    {
                        break;
                    }
                    glyphCount++;
                    end++;
                }

                var ids = new ushort[glyphCount];
                var positions = new float[glyphCount * 2];
                var codes = new uint[glyphCount];
                for (int k = 0; k < glyphCount; k++)
                {
                    ref readonly FcFlatCmd g = ref cmds[i + k];
                    ids[k] = g.shape_id;
                    positions[2 * k] = g.u * InvEm;
                    positions[2 * k + 1] = -g.v * InvEm;
                    codes[k] = g.codepoint;
                }
                parts.Add(new Run(scaleEm * InvEm, ids, positions, codes, color));
                i = end;
                continue;
            }

            if (cmd.op == (byte)FlatOp.FillRect)
            {
                float x = cmd.u * InvEm;
                float y = -((long)cmd.v + cmd.ascent) * InvEm;
                float w = cmd.width * InvEm;
                float h = ((long)cmd.ascent + cmd.descent) * InvEm;
                parts.Add(new Rule(x, y, w, h, color));
            }
            else if (cmd.op == (byte)FlatOp.StrokeRect)
            {
                float th = cmd.thickness * InvEm;
                if (th > 0)
                {
                    float x = cmd.u * InvEm;
                    float y = -((long)cmd.v + cmd.ascent) * InvEm;
                    float w = cmd.width * InvEm;
                    float h = ((long)cmd.ascent + cmd.descent) * InvEm;
                    parts.Add(new StrokeRule(x, y, w, h, th, cmd.dashed != 0, color));
                }
            }
            else if (cmd.op == (byte)FlatOp.DrawLine)
            {
                float th = cmd.thickness * InvEm;
                if (cmd.dir_mask != 0 && th > 0)
                {
                    float x0 = cmd.u * InvEm;
                    float x1 = ((long)cmd.u + cmd.width) * InvEm;
                    float yTop = -((long)cmd.v + cmd.ascent) * InvEm;
                    float yBot = -((long)cmd.v - cmd.descent) * InvEm;
                    var verbs = new List<Verb>(10);
                    var coords = new List<float>(16);
                    if ((cmd.dir_mask & SlantUp) != 0)
                    {
                        AddSlantQuad(verbs, coords, x0, yBot, x1, yTop, th);
                    }
                    if ((cmd.dir_mask & SlantDown) != 0)
                    {
                        AddSlantQuad(verbs, coords, x0, yTop, x1, yBot, th);
                    }
                    if (verbs.Count > 0)
                    {
                        parts.Add(new Fill([.. verbs], [.. coords], color));
                    }
                }
            }
            else if (cmd.op == (byte)FlatOp.FillContour)
            {
                int start = (int)cmd.step_start;
                int count = (int)cmd.step_count;
                if (count > 0 && steps != null && start >= 0 && start + count <= stepCount)
                {
                    var verbs = new Verb[count];
                    var coords = new List<float>(count * 2);
                    for (int k = 0; k < count; k++)
                    {
                        ref readonly FcPathStep st = ref steps[start + k];
                        var verb = (Verb)st.verb;
                        verbs[k] = verb;
                        switch (verb)
                        {
                            case Verb.Move:
                            case Verb.Line:
                                coords.Add(st.u * InvEm);
                                coords.Add(-st.v * InvEm);
                                break;
                            case Verb.Quad:
                                coords.Add(st.u1 * InvEm);
                                coords.Add(-st.v1 * InvEm);
                                coords.Add(st.u * InvEm);
                                coords.Add(-st.v * InvEm);
                                break;
                            case Verb.Cubic:
                                coords.Add(st.u1 * InvEm);
                                coords.Add(-st.v1 * InvEm);
                                coords.Add(st.u2 * InvEm);
                                coords.Add(-st.v2 * InvEm);
                                coords.Add(st.u * InvEm);
                                coords.Add(-st.v * InvEm);
                                break;
                        }
                    }
                    parts.Add(new Fill(verbs, [.. coords], color));
                }
            }
            i++;
        }

        return [.. parts];
    }

    private static void AddSlantQuad(List<Verb> verbs, List<float> coords, float ax, float ay, float bx, float by,
                                     float thickness)
    {
        float dx = bx - ax;
        float dy = by - ay;
        float len = MathF.Sqrt(dx * dx + dy * dy);
        float half = thickness * 0.5f;
        if (len <= 0 || half <= 0)
        {
            return;
        }
        float nx = (-dy / len) * half;
        float ny = (dx / len) * half;
        verbs.AddRange([Verb.Move, Verb.Line, Verb.Line, Verb.Line, Verb.Close]);
        coords.AddRange([
            ax + nx, ay + ny,
            bx + nx, by + ny,
            bx - nx, by - ny,
            ax - nx, ay - ny,
        ]);
    }

    internal static IReadOnlyList<Fill> ReadOutlines(FcShapeOutlines* outlines, IReadOnlyList<Part> parts)
    {
        var out_ = new List<Fill>();
        foreach (Part p in parts)
        {
            switch (p)
            {
                case Run r when outlines != null:
                    for (int i = 0; i < r.Ids.Length; i++)
                    {
                        nuint at = Native.fc_shape_outlines_find(outlines, r.Ids[i]);
                        ushort id;
                        FcFill f;
                        if (at == nuint.MaxValue || !Native.fc_shape_outlines_get(outlines, at, &id, &f))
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
                    AddRectFill(out_, r.X, r.Y, r.Width, r.Height, r.Color);
                    break;
                case StrokeRule sr:
                    {
                        float th = Math.Min(sr.Thickness, Math.Min(sr.Width * 0.5f, sr.Height * 0.5f));
                        AddRectFill(out_, sr.X, sr.Y, sr.Width, th, sr.Color);
                        AddRectFill(out_, sr.X, sr.Y + sr.Height - th, sr.Width, th, sr.Color);
                        AddRectFill(out_, sr.X, sr.Y + th, th, Math.Max(0, sr.Height - 2 * th), sr.Color);
                        AddRectFill(out_, sr.X + sr.Width - th, sr.Y + th, th, Math.Max(0, sr.Height - 2 * th), sr.Color);
                        break;
                    }
                case Fill f:
                    out_.Add(f);
                    break;
            }
        }
        return out_;
    }

    private static void AddRectFill(List<Fill> out_, float x, float y, float w, float h, Color? color)
    {
        if (w <= 0 || h <= 0)
        {
            return;
        }
        out_.Add(new Fill(
            [Verb.Move, Verb.Line, Verb.Line, Verb.Line, Verb.Close],
            [x, y, x + w, y, x + w, y + h, x, y + h],
            color));
    }
}

/// <summary>
/// A laid-out formula over <c>FcFormula</c>. Lengths are in em of the text it
/// sits in: multiply by the font size. Underlying native memory is released
/// once no formula referencing it remains.
/// </summary>
public sealed unsafe class Formula
{
    /// <summary>One em in 16.16 fixed-point <c>EmUnit</c> (<c>65536</c>).</summary>
    public const int OneEm = 65536;

    private readonly Owner owner;
    private readonly FcFormula* formula;
    private readonly FcMetrics metrics;
    private readonly FcBounds bounds;
    private Part[]? parts;

    internal Formula(Owner owner, FcFormula* formula)
    {
        this.owner = owner;
        this.formula = formula;
        metrics = Native.fc_formula_metrics(formula);
        bounds = Native.fc_formula_bounds(formula);
        Alt = Text.Read(Native.fc_formula_alt_text(formula)) ?? "";
        var tags = new Tag[(int)Native.fc_formula_tag_count(formula)];
        for (int i = 0; i < tags.Length; i++)
        {
            FcTag t;
            Native.fc_formula_tag(formula, (nuint)i, &t);
            tags[i] = new Tag(Text.Read(t.text) ?? "", Text.Read(t.reference) ?? "", Text.Read(t.label),
                              t.has_number ? t.number : null, t.x, t.y, t.width);
        }
        Tags = tags;
        var links = new Link[(int)Native.fc_formula_link_count(formula)];
        for (int i = 0; i < links.Length; i++)
        {
            FcLink l;
            Native.fc_formula_link(formula, (nuint)i, &l);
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

    /// <summary>Exact 16.16 fixed-point <c>EmUnit</c> bounds.</summary>
    public EmBounds Bounds => new(bounds.width, bounds.ascent, bounds.descent, bounds.ink_start, bounds.ink_end);

    /// <summary>A description for accessibility (UI Automation's Name): the source, white space collapsed.</summary>
    public string Alt { get; }

    /// <summary>Its equation numbers and tags.</summary>
    public IReadOnlyList<Tag> Tags { get; }

    /// <summary>Its <c>\ref</c> and <c>\eqref</c> areas.</summary>
    public IReadOnlyList<Link> Links { get; }

    /// <summary>What it paints, in painting order; read once, on first use.</summary>
    public IReadOnlyList<Part> Parts => parts ??= ReadParts();

    /// <summary>Reads the flat Composition IR commands (<c>FcFlatCmd</c>) of this formula.</summary>
    public IReadOnlyList<FlatCmd> Tape()
    {
        nuint count;
        FcFlatCmd* ptr = Native.fc_formula_tape(formula, &count);
        FlatCmd[] out_ = TapeReader.ReadCmds(ptr, (int)count);
        GC.KeepAlive(owner);
        return out_;
    }

    /// <summary>Reads the vector contour steps (<c>FcPathStep</c>) referenced by <see cref="FlatOp.FillContour"/> commands.</summary>
    public IReadOnlyList<PathStep> Steps()
    {
        nuint count;
        FcPathStep* ptr = Native.fc_formula_steps(formula, &count);
        PathStep[] out_ = TapeReader.ReadSteps(ptr, (int)count);
        GC.KeepAlive(owner);
        return out_;
    }

    /// <summary>Returns the encoded little-endian <c>FCTP</c> binary tape buffer.</summary>
    public byte[] TapeBytes()
    {
        nuint len;
        byte* ptr = Native.fc_formula_tape_bytes(formula, &len);
        byte[] out_ = ptr == null || len == 0 ? [] : new ReadOnlySpan<byte>(ptr, (int)len).ToArray();
        GC.KeepAlive(owner);
        return out_;
    }

    private Part[] ReadParts()
    {
        nuint cmdCount, stepCount;
        FcFlatCmd* cmds = Native.fc_formula_tape(formula, &cmdCount);
        FcPathStep* steps = Native.fc_formula_steps(formula, &stepCount);
        Part[] out_ = TapeReader.ReadParts(cmds, (int)cmdCount, steps, (int)stepCount);
        GC.KeepAlive(owner);
        return out_;
    }

    /// <summary>
    /// Its outline as fills, glyphs included, for a host that cannot draw a
    /// glyph by id (a mask, an export); in painting order.
    /// </summary>
    public IReadOnlyList<Fill> Outline()
    {
        FcShapeOutlines* outlines = Native.fc_shape_outlines(formula);
        try
        {
            return TapeReader.ReadOutlines(outlines, Parts);
        }
        finally
        {
            Native.fc_shape_outlines_free(outlines);
            GC.KeepAlive(owner);
        }
    }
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
