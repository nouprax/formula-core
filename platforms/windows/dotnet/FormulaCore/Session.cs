// Stateful sub-millisecond incremental TeX editing session (`FcSession`) over
// the unified Composition IR (`IR_VERSION = 1`).
using FormulaCore.Interop;

namespace FormulaCore;

/// <summary>Incremental CST/IR/frame/table reuse statistics from the last <see cref="Session"/> step.</summary>
public readonly record struct StepStats(
    uint CstRebuilt,
    uint CstReused,
    uint IrRebuilt,
    uint IrReused,
    uint FrameHits,
    uint FrameMisses,
    uint CellsComputed,
    uint CellsReused);

/// <summary>Spatial hit-test result returned by <see cref="Session.Hit"/>.</summary>
public readonly record struct HitResult(
    int Offset,
    CaretSide Side,
    FrameRole Role,
    uint SrcStart,
    uint SrcLen,
    int Distance);

/// <summary>Scaled caret geometry in <c>EmUnit</c> (<c>1 em == 65536</c>, <c>U</c> right, <c>VBase</c> up).</summary>
public readonly record struct CaretGeometry(
    int U,
    int VBase,
    int Ascent,
    int Descent,
    int Scale,
    FrameRole Role);

/// <summary>Highlight box covering <c>[U, U + Width] × [V, V + ExtentV]</c> in <c>EmUnit</c>.</summary>
public readonly record struct SelectionRect(int U, int V, int Width, int ExtentV);

/// <summary>
/// Stateful incremental TeX editing session backed by <c>FcSession</c>,
/// exposing <see cref="FlatCmd"/> tapes, <see cref="Part"/>s, and spatial
/// hit-test, caret, and selection queries.
/// </summary>
public sealed unsafe class Session : IDisposable
{
    private nint handle;

    /// <summary>Creates an empty incremental <see cref="Session"/>.</summary>
    public Session(bool display = true)
    {
        FcSession* ptr = Native.fc_session_create(display ? FcMathMode.Disp : FcMathMode.Inline);
        if (ptr == null)
        {
            throw new MathException(Status.Invalid, "failed to create FcSession");
        }
        handle = (nint)ptr;
    }

    private Session(FcSession* ptr)
    {
        handle = (nint)ptr;
    }

    /// <summary>Creates an incremental <see cref="Session"/> initialized with <paramref name="latex"/>.</summary>
    public static Session Source(string latex, bool display = true)
    {
        byte[] utf8 = Text.Write(latex);
        FcSession* ptr;
        fixed (byte* p = utf8)
        {
            ptr = Native.fc_session_source(p, display ? FcMathMode.Disp : FcMathMode.Inline);
        }
        if (ptr == null)
        {
            string msg = Text.Read(Native.fc_last_error_message()) ?? "invalid UTF-8 source";
            throw new MathException(Status.Invalid, msg);
        }
        return new Session(ptr);
    }

    /// <summary>Replaces the entire TeX source buffer.</summary>
    public void Reset(string latex)
    {
        FcSession* ptr = Ptr();
        byte[] utf8 = Text.Write(latex);
        fixed (byte* p = utf8)
        {
            Renderer.Check(Native.fc_session_reset(ptr, p));
        }
        GC.KeepAlive(this);
    }

    /// <summary>Applies an incremental UTF-8 byte edit <c>[start, end)</c> replaced by <paramref name="text"/>.</summary>
    public void Edit(int start, int end, string text)
    {
        if (start < 0 || end < start)
        {
            throw new ArgumentOutOfRangeException(nameof(start));
        }
        FcSession* ptr = Ptr();
        byte[] utf8 = Text.Write(text);
        fixed (byte* p = utf8)
        {
            Renderer.Check(Native.fc_session_edit(ptr, (nuint)start, (nuint)end, p));
        }
        GC.KeepAlive(this);
    }

    /// <summary>Root box and horizontal ink bounds in 16.16 <c>EmUnit</c> (<c>1 em == 65536</c>).</summary>
    public EmBounds Bounds
    {
        get
        {
            FcBounds b = Native.fc_session_bounds(Ptr());
            GC.KeepAlive(this);
            return new EmBounds(b.width, b.ascent, b.descent, b.ink_start, b.ink_end);
        }
    }

    /// <summary>Incremental CST/IR/frame/table reuse counters from the last compile or edit step.</summary>
    public StepStats Stats
    {
        get
        {
            FcStepStats s = Native.fc_session_stats(Ptr());
            GC.KeepAlive(this);
            return new StepStats(
                s.cst_rebuilt,
                s.cst_reused,
                s.ir_rebuilt,
                s.ir_reused,
                s.frame_hits,
                s.frame_misses,
                s.cells_computed,
                s.cells_reused);
        }
    }

    /// <summary>Reads the current flat Composition IR commands (<c>FcFlatCmd</c>).</summary>
    public IReadOnlyList<FlatCmd> Tape()
    {
        nuint count;
        FcFlatCmd* ptr = Native.fc_session_tape(Ptr(), &count);
        FlatCmd[] out_ = TapeReader.ReadCmds(ptr, (int)count);
        GC.KeepAlive(this);
        return out_;
    }

    /// <summary>Reads the current contour steps (<c>FcPathStep</c>).</summary>
    public IReadOnlyList<PathStep> Steps()
    {
        nuint count;
        FcPathStep* ptr = Native.fc_session_steps(Ptr(), &count);
        PathStep[] out_ = TapeReader.ReadSteps(ptr, (int)count);
        GC.KeepAlive(this);
        return out_;
    }

    /// <summary>
    /// Converts the current snapshot's tape and contour steps into <c>y</c>-down
    /// batched <see cref="Part"/>s (<see cref="Run"/>, <see cref="Rule"/>,
    /// <see cref="StrokeRule"/>, <see cref="Fill"/>).
    /// </summary>
    public IReadOnlyList<Part> Parts(IReadOnlyDictionary<byte, Color>? theme = null)
    {
        FcSession* s = Ptr();
        nuint cmdCount, stepCount;
        FcFlatCmd* cmds = Native.fc_session_tape(s, &cmdCount);
        FcPathStep* steps = Native.fc_session_steps(s, &stepCount);
        Part[] out_ = TapeReader.ReadParts(cmds, (int)cmdCount, steps, (int)stepCount, theme);
        GC.KeepAlive(this);
        return out_;
    }

    /// <summary>
    /// Converts the current snapshot into filled <see cref="Fill"/> outlines
    /// (glyphs included) in painting order.
    /// </summary>
    public IReadOnlyList<Fill> Outline(IReadOnlyDictionary<byte, Color>? theme = null)
    {
        FcSession* s = Ptr();
        IReadOnlyList<Part> parts = Parts(theme);
        FcShapeOutlines* outlines = Native.fc_session_outlines(s);
        try
        {
            return TapeReader.ReadOutlines(outlines, parts);
        }
        finally
        {
            Native.fc_shape_outlines_free(outlines);
            GC.KeepAlive(this);
        }
    }

    /// <summary>Performs a spatial hit-test at <c>(u, v)</c> (<c>u</c> right, <c>v</c> up in <c>EmUnit</c>).</summary>
    public HitResult Hit(int u, int v)
    {
        FcHitOutcome h = Native.fc_session_hit(Ptr(), u, v);
        GC.KeepAlive(this);
        return new HitResult((int)h.utf8_offset, (CaretSide)h.side, (FrameRole)h.role, h.src_start, h.src_len, h.distance);
    }

    /// <summary>Computes scaled caret geometry at UTF-8 byte offset <paramref name="utf8Offset"/>.</summary>
    public CaretGeometry Caret(int utf8Offset, bool upstream = false)
    {
        if (utf8Offset < 0)
        {
            throw new ArgumentOutOfRangeException(nameof(utf8Offset));
        }
        FcCaretBox c = Native.fc_session_caret(Ptr(), (nuint)utf8Offset, upstream ? (byte)0 : (byte)1);
        GC.KeepAlive(this);
        return new CaretGeometry(c.u, c.v_base, c.ascent, c.descent, c.scale, (FrameRole)c.role);
    }

    /// <summary>Computes highlight boxes for UTF-8 byte range <c>[startUtf8, endUtf8)</c>.</summary>
    public IReadOnlyList<SelectionRect> Selection(int startUtf8, int endUtf8)
    {
        if (startUtf8 < 0 || endUtf8 < startUtf8)
        {
            return [];
        }
        nuint count;
        FcRectBox* ptr = Native.fc_session_selection(Ptr(), (nuint)startUtf8, (nuint)endUtf8, &count);
        if (ptr == null || count == 0)
        {
            GC.KeepAlive(this);
            return [];
        }
        var out_ = new SelectionRect[(int)count];
        for (int i = 0; i < out_.Length; i++)
        {
            ref readonly FcRectBox r = ref ptr[i];
            out_[i] = new SelectionRect(r.u, r.v, r.width, r.extent_v);
        }
        GC.KeepAlive(this);
        return out_;
    }

    /// <summary>Releases the native <c>FcSession</c> handle.</summary>
    public void Dispose()
    {
        Release();
        GC.SuppressFinalize(this);
    }

    /// <summary>Finalizer releasing the native <c>FcSession</c> handle if not disposed.</summary>
    ~Session() => Release();

    private FcSession* Ptr()
    {
        nint raw = Volatile.Read(ref handle);
        ObjectDisposedException.ThrowIf(raw == 0, this);
        return (FcSession*)raw;
    }

    private void Release()
    {
        nint raw = Interlocked.Exchange(ref handle, 0);
        if (raw != 0)
        {
            Native.fc_session_free((FcSession*)raw);
        }
    }
}
