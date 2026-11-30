// The wrapper against the core: metrics, parts, pieces, documents and
// errors, as the other platforms' wrapper tests check them.
using FormulaCore;

int failures = 0;
void Check(bool condition, string what)
{
    if (!condition)
    {
        Console.Error.WriteLine($"FAIL: {what}");
        failures++;
    }
}

var math = new Renderer();

// A formula's box and ink.
{
    Formula f = math.Formula(@"\frac{a}{b} + f", display: true);
    Check(f.Width > 0 && f.Ascent > 0 && f.Descent > 0, $"metrics {f.Width} {f.Ascent} {f.Descent}");
    Check(f.Start <= 0 && f.End >= f.Width, $"ink {f.Start} {f.End}");
    Check(f.Alt == @"\frac{a}{b} + f", $"alt '{f.Alt}'");
    Check(f.Parts.OfType<Run>().Any() && f.Parts.OfType<Rule>().Count() == 1, "a run and the fraction's rule");
    foreach (Run r in f.Parts.OfType<Run>())
    {
        Check(r.Positions.Length == 2 * r.Ids.Length && r.Codes.Length == r.Ids.Length, "run arrays");
        Check(r.Color is null, "no color");
    }
    // The outline covers what the parts cover.
    IReadOnlyList<Fill> outline = f.Outline();
    Check(outline.Count == f.Parts.OfType<Run>().Sum(r => r.Ids.Length) + 1, $"{outline.Count} outlines");
    foreach (Fill o in outline)
    {
        int points = o.Verbs.Sum(v => v switch { Verb.Move or Verb.Line => 1, Verb.Quad => 2, Verb.Cubic => 3, _ => 0 });
        Check(o.Coords.Length == 2 * points, "fill coords");
        for (int i = 0; i < o.Coords.Length; i += 2)
        {
            Check(o.Coords[i] >= f.Start - 0.01 && o.Coords[i] <= f.End + 0.01, $"x {o.Coords[i]} in the ink");
            Check(o.Coords[i + 1] >= -f.Ascent - 0.01 && o.Coords[i + 1] <= f.Descent + 0.01, $"y {o.Coords[i + 1]} in the box");
        }
    }
}

// Colors.
{
    Formula f = math.Formula(@"{\color{red} x} y");
    Check(f.Parts.OfType<Run>().Any(r => r.Color == new Color(255, 0, 0, 255)), "a red run");
    Check(f.Parts.OfType<Run>().Any(r => r.Color is null), "a run in the text's color");
}

// Pieces: breaks after relations and binary operators, with glue.
{
    IReadOnlyList<Piece> pieces = math.Pieces("a + b = c");
    Check(pieces.Count == 3, $"{pieces.Count} pieces");
    Check(pieces.Take(2).All(p => p.Penalty < 10000 && p.Glue > 0), "breaks with glue");
    Check(pieces.All(p => p.Formula.Alt == "a + b = c"), "the whole formula's alt");
    IReadOnlyList<Piece> times = math.Pieces(@"(a+b)\*(c+d)");
    Check(times.Count(p => p.Discretionary is { Width: > 0 }) == 1, @"\* has a ×");
    IReadOnlyList<Piece> forced = math.Pieces(@"x \\ y");
    Check(forced[0].Penalty <= -10000, @"\\ forces a break");
}

// A document: numbers continue and \eqref sees a later \label.
{
    var options = new Options { Tags = Numbers.Ams, Packages = ["noerrors"] };
    var doc = new Renderer(options);
    IReadOnlyList<Outcome> outcomes = doc.Document(
    [
        new(@"\eqref{b}", false),
        new(@"\begin{equation} x \label{a} \end{equation}", true),
        new(@"\begin{equation} y \label{b} \end{equation}", true),
        new(@"\frac{", false),
    ], width: 30);
    Check(outcomes[0].Formula!.Links.Count == 1 && outcomes[0].Formula!.Links[0].Defined, "eqref defined");
    Check(outcomes[2].Formula!.Tags.Single().Number == 2, "numbers continue");
    Check(outcomes[3].Error is { Length: > 0 } && outcomes[3].Formula is not null, "noerrors shows the source");
    IReadOnlyDictionary<string, string> labels = Renderer.Labels(outcomes);
    Check(labels.Count == 2 && labels["b"] == "2", "labels");
    Formula later = doc.Extend(labels).Formula(@"\ref{a}");
    Check(later.Links.Single().Defined, "extend");
}

// Errors.
{
    try
    {
        math.Formula(@"\frac{");
        Check(false, "a parse error throws");
    }
    catch (MathException e)
    {
        Check(e.Status == Status.Parse && e.Message.Length > 0, $"{e.Status}: {e.Message}");
    }
    try
    {
        new Renderer(new Options { Packages = ["nonesuch"] }).Formula("x");
        Check(false, "an unknown package throws");
    }
    catch (MathException e)
    {
        Check(e.Status == Status.Invalid, $"{e.Status}");
    }
    Outcome o = new Renderer(new Options { Packages = ["noerrors"] }).Recover(@"\frac{");
    Check(o.Error is not null && o.Formula is { Width: > 0 }, "recover");
    Check(math.Recover("x").Error is null, "recover without an error");
}

// Package options.
{
    var config = new Dictionary<string, IReadOnlyDictionary<string, string>>
    {
        ["nonesuch"] = new Dictionary<string, string> { ["key"] = "value" },
    };
    try
    {
        new Renderer(new Options { Config = config }).Formula("x");
        Check(false, "an unknown package option throws");
    }
    catch (MathException e)
    {
        Check(e.Status == Status.Invalid, $"{e.Status}");
    }
}

// The font.
Check(Renderer.Font.Length > 100000 && Renderer.Font[0] == (byte)'O', "the bundled font");

// Formulas outlive the renderer and each other; the lists are freed after.
{
    var kept = new List<Formula>();
    for (int i = 0; i < 200; i++)
    {
        kept.Add(new Renderer().Pieces($"x_{i} + y")[1].Formula);
    }
    GC.Collect();
    GC.WaitForPendingFinalizers();
    Check(kept.All(f => f.Parts.Count > 0), "pieces kept alive");
}

Console.WriteLine(failures == 0 ? "ok" : $"{failures} failed");
return failures;
