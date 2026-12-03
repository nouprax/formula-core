// The renderer: options in, formulas out, over the C ABI (`FcFormula`).
using System.Runtime.InteropServices;
using FormulaCore.Interop;

namespace FormulaCore;

/// <summary>Equation numbers: none (only <c>\tag</c>), AMS (the numbered environments), or every display.</summary>
public enum Numbers
{
    /// <summary>Only <c>\tag</c>.</summary>
    None,
    /// <summary>The unstarred amsmath environments.</summary>
    Ams,
    /// <summary>Also every display without an environment.</summary>
    All,
}

/// <summary>Where equation numbers go.</summary>
public enum Side
{
    /// <summary>At the right margin.</summary>
    Right,
    /// <summary>At the left margin.</summary>
    Left,
}

/// <summary>What a display wider than its width does.</summary>
public enum Overflow
{
    /// <summary>Breaks into lines where TeX would (the default).</summary>
    Linebreak,
    /// <summary>Shrinks to the width.</summary>
    Scale,
    /// <summary>Stays as it is; the host may scroll it.</summary>
    Overflow,
}

/// <summary>Why the C ABI refused a formula: its <c>FcStatus</c>.</summary>
public enum Status
{
    /// <summary>An option or argument it does not take.</summary>
    Invalid = 1,
    /// <summary>The LaTeX does not parse.</summary>
    Parse = 2,
    /// <summary>A <c>\label</c> defined twice in a document.</summary>
    Duplicate = 3,
}

/// <summary>A formula the core could not lay out, and why.</summary>
public sealed class MathException(Status status, string message) : Exception(message)
{
    /// <summary>The C ABI's status.</summary>
    public Status Status { get; } = status;
}

/// <summary>A renderer's options, as MathJax 4 names them.</summary>
public sealed record Options
{
    /// <summary>Which displays are numbered.</summary>
    public Numbers Tags { get; init; } = Numbers.None;

    /// <summary>Where the numbers go.</summary>
    public Side Side { get; init; } = Side.Right;

    /// <summary>Equations before the first formula: its first number is one more.</summary>
    public uint Counter { get; init; }

    /// <summary>Labels defined elsewhere, and what <c>\ref</c> shows for them.</summary>
    public IReadOnlyDictionary<string, string> Labels { get; init; } = new Dictionary<string, string>();

    /// <summary>Packages beyond the default ones, by MathJax's names ("noerrors").</summary>
    public IReadOnlyList<string> Packages { get; init; } = [];

    /// <summary>Packages' options, by package and key, as MathJax's blocks.</summary>
    public IReadOnlyDictionary<string, IReadOnlyDictionary<string, string>> Config { get; init; } =
        new Dictionary<string, IReadOnlyDictionary<string, string>>();

    /// <summary>What a display wider than its width does.</summary>
    public Overflow Overflow { get; init; } = Overflow.Linebreak;
}

/// <summary>
/// A piece of an in-line formula, cut where TeX allows a line break
/// (docs/ir.md, "Line breaking").
/// </summary>
/// <param name="Formula">The piece.</param>
/// <param name="Penalty">10000: never break after it; -10000: always.</param>
/// <param name="Glue">The space (em) before the next piece, dropped at a line break.</param>
/// <param name="Discretionary">
/// Drawn at the end of the line if it breaks after this piece: the pre-break
/// material of TeX's <c>\discretionary</c> (the × of <c>\*</c>).
/// </param>
public sealed record Piece(Formula Formula, int Penalty, float Glue, Formula? Discretionary);

/// <summary>
/// A formula of <see cref="Renderer.Recover"/> or <see cref="Renderer.Document"/>:
/// laid out, or why not. With the noerrors package a formula with an error
/// shows its source, red on yellow, and has both.
/// </summary>
public sealed record Outcome(Formula? Formula, string? Error);

/// <summary>A formula of a document: its LaTeX, and whether it is displayed.</summary>
public readonly record struct Source(string Latex, bool Display = false);

/// <summary>
/// Lays formulas out with its options. It holds nothing else: the same input
/// always gives the same output. LaTeX goes in as .NET strings (UTF-16) and
/// crosses the C ABI as UTF-8.
/// </summary>
public sealed unsafe class Renderer(Options? options = null)
{
    /// <summary>Its options.</summary>
    public Options Options { get; } = options ?? new Options();

    /// <summary>The family name of the math font (Computer Modern), as the bundled data names it.</summary>
    public const string Family = "NewComputerModern Math";

    /// <summary>The unified Composition IR format version (<c>1</c>).</summary>
    public static uint Version => Native.fc_ir_version();

    /// <summary>The bundled math font (OpenType): the glyph ids of a <see cref="Run"/> are its.</summary>
    public static ReadOnlySpan<byte> Font
    {
        get
        {
            nuint n;
            byte* data = Native.fc_bundled_font_data(&n);
            return new ReadOnlySpan<byte>(data, (int)n);
        }
    }

    /// <summary>These options with more labels defined (e.g. from <see cref="Labels"/>).</summary>
    public Renderer Extend(IReadOnlyDictionary<string, string> labels)
    {
        var all = new Dictionary<string, string>(Options.Labels);
        foreach (var (k, v) in labels)
        {
            all[k] = v;
        }
        return new Renderer(Options with { Labels = all });
    }

    /// <summary>
    /// Lays <paramref name="latex"/> out, in-line or displayed; a display wider
    /// than <paramref name="width"/> em (if given) is broken or scaled, per
    /// <see cref="Options.Overflow"/>.
    /// </summary>
    public Formula Formula(string latex, bool display = false, float? width = null)
    {
        using var call = new Call(Options, display, width);
        byte[] source = Text.Write(latex);
        FcFormula* formula;
        fixed (byte* s = source)
        {
            Check(Native.fc_render_latex(s, call.Options, &formula));
        }
        return Own(formula);
    }

    /// <summary>
    /// <see cref="Formula"/>, and with the noerrors package a formula with an
    /// error is laid out as its source, red on yellow, with its error.
    /// </summary>
    public Outcome Recover(string latex, bool display = false, float? width = null)
    {
        using var call = new Call(Options, display, width);
        byte[] source = Text.Write(latex);
        FcFormula* formula;
        FcStatus s;
        fixed (byte* p = source)
        {
            s = Native.fc_render_latex_recover(p, call.Options, &formula);
        }
        if (s == FcStatus.Recovered)
        {
            string error = Text.Read(Native.fc_last_error_message()) ?? "";
            return new Outcome(Own(formula), error);
        }
        Check(s);
        return new Outcome(Own(formula), null);
    }

    /// <summary>An in-line formula cut where TeX allows a line break, for the text layout to wrap.</summary>
    public IReadOnlyList<Piece> Pieces(string latex)
    {
        using var call = new Call(Options, false, null);
        byte[] source = Text.Write(latex);
        FcSegments* segments;
        fixed (byte* p = source)
        {
            Check(Native.fc_render_latex_segments(p, call.Options, &segments));
        }
        var owner = new Owner(segments, &FreeSegments);
        var out_ = new Piece[(int)Native.fc_segments_count(segments)];
        for (int i = 0; i < out_.Length; i++)
        {
            FcFormula* mark = Native.fc_segments_pre_break(segments, (nuint)i);
            out_[i] = new Piece(new Formula(owner, Native.fc_segments_formula(segments, (nuint)i)),
                                Native.fc_segments_penalty(segments, (nuint)i),
                                Native.fc_segments_glue_after(segments, (nuint)i),
                                mark == null ? null : new Formula(owner, mark));
        }
        GC.KeepAlive(owner);
        return out_;
    }

    /// <summary>
    /// A page's formulas in order, displays <paramref name="width"/> em wide:
    /// numbers continue from one to the next and <c>\ref</c> sees every
    /// <c>\label</c>, even a later one.
    /// </summary>
    public IReadOnlyList<Outcome> Document(IReadOnlyList<Source> formulas, float? width = null)
    {
        using var call = new Call(Options, false, width);
        var sources = new byte*[formulas.Count];
        var styles = new FcStyle[formulas.Count];
        var handles = new GCHandle[formulas.Count];
        try
        {
            for (int i = 0; i < formulas.Count; i++)
            {
                handles[i] = GCHandle.Alloc(Text.Write(formulas[i].Latex), GCHandleType.Pinned);
                sources[i] = (byte*)handles[i].AddrOfPinnedObject();
                styles[i] = formulas[i].Display ? FcStyle.Display : FcStyle.Text;
            }
            FcDocument* doc;
            fixed (byte** s = sources)
            fixed (FcStyle* t = styles)
            {
                Check(Native.fc_render_document(s, t, (nuint)formulas.Count, call.Options, &doc));
            }
            var owner = new Owner(doc, &FreeDocument);
            var out_ = new Outcome[formulas.Count];
            for (int i = 0; i < out_.Length; i++)
            {
                FcFormula* f = Native.fc_document_formula(doc, (nuint)i);
                out_[i] = new Outcome(f == null ? null : new Formula(owner, f),
                                      Text.Read(Native.fc_document_error(doc, (nuint)i)));
            }
            GC.KeepAlive(owner);
            return out_;
        }
        finally
        {
            foreach (GCHandle h in handles)
            {
                if (h.IsAllocated)
                {
                    h.Free();
                }
            }
        }
    }

    /// <summary>
    /// The labels the formulas of a document define and what <c>\ref</c>
    /// shows for each, for <see cref="Extend"/>.
    /// </summary>
    public static IReadOnlyDictionary<string, string> Labels(IEnumerable<Outcome> outcomes)
    {
        var out_ = new Dictionary<string, string>();
        foreach (Outcome o in outcomes)
        {
            foreach (Tag t in o.Formula?.Tags ?? [])
            {
                if (t.Label is { } label)
                {
                    out_[label] = t.Reference;
                }
            }
        }
        return out_;
    }

    private static Formula Own(FcFormula* formula) => new(new Owner(formula, &FreeFormula), formula);

    private static void FreeFormula(void* p) => Native.fc_formula_free((FcFormula*)p);

    private static void FreeSegments(void* p) => Native.fc_segments_free((FcSegments*)p);

    private static void FreeDocument(void* p) => Native.fc_document_free((FcDocument*)p);

    internal static void Check(FcStatus s)
    {
        if (s == FcStatus.Ok)
        {
            return;
        }
        string message = Text.Read(Native.fc_last_error_message()) ?? s.ToString();
        throw new MathException(s switch
        {
            FcStatus.ParseError => Status.Parse,
            FcStatus.DuplicateLabel => Status.Duplicate,
            _ => Status.Invalid,
        }, message);
    }

    /// <summary>The C options of one call, in native memory freed after it.</summary>
    private sealed class Call : IDisposable
    {
        private readonly List<nint> blocks = [];

        internal Call(Options o, bool display, float? width)
        {
            var labels = (FcLabel*)Alloc(sizeof(FcLabel) * Math.Max(1, o.Labels.Count));
            int n = 0;
            foreach (var (k, v) in o.Labels)
            {
                labels[n++] = new FcLabel { name = Write(k), reference = Write(v) };
            }
            var packages = (byte**)Alloc(sizeof(byte*) * Math.Max(1, o.Packages.Count));
            for (int i = 0; i < o.Packages.Count; i++)
            {
                packages[i] = Write(o.Packages[i]);
            }
            int count = o.Config.Values.Sum(keys => keys.Count);
            var config = (FcPackageOption*)Alloc(sizeof(FcPackageOption) * Math.Max(1, count));
            int c = 0;
            foreach (var (package, keys) in o.Config)
            {
                foreach (var (k, v) in keys)
                {
                    config[c++] = new FcPackageOption { package = Write(package), key = Write(k), value = Write(v) };
                }
            }
            Options = (FcRenderOptions*)Alloc(sizeof(FcRenderOptions));
            *Options = new FcRenderOptions
            {
                style = display ? FcStyle.Display : FcStyle.Text,
                max_width = width ?? 0,
                overflow = o.Overflow switch
                {
                    Overflow.Scale => FcOverflow.Scale,
                    Overflow.Overflow => FcOverflow.Overflow,
                    _ => FcOverflow.Linebreak,
                },
                tags = o.Tags switch
                {
                    Numbers.Ams => FcTagMode.Ams,
                    Numbers.All => FcTagMode.All,
                    _ => FcTagMode.None,
                },
                tag_side = o.Side == Side.Left ? FcTagSide.Left : FcTagSide.Right,
                equation_counter = o.Counter,
                labels = n == 0 ? null : labels,
                label_count = (nuint)n,
                packages = o.Packages.Count == 0 ? null : packages,
                package_count = (nuint)o.Packages.Count,
                package_options = c == 0 ? null : config,
                package_option_count = (nuint)c,
            };
        }

        internal FcRenderOptions* Options { get; }

        public void Dispose()
        {
            foreach (nint b in blocks)
            {
                NativeMemory.Free((void*)b);
            }
        }

        private void* Alloc(int bytes)
        {
            void* p = NativeMemory.AllocZeroed((nuint)bytes);
            blocks.Add((nint)p);
            return p;
        }

        private byte* Write(string s)
        {
            byte[] bytes = Text.Write(s);
            var p = (byte*)Alloc(bytes.Length);
            bytes.CopyTo(new Span<byte>(p, bytes.Length));
            return p;
        }
    }
}
