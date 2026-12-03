import CoreGraphics
import Foundation
import FormulaCoreBindings

/// Semantic role of a Composition IR container frame.
public enum FrameRole: UInt8, Hashable, Sendable {
    case row = 0
    case groupScope = 1
    case fraction = 2
    case radical = 3
    case scripts = 4
    case delimited = 5
    case accent = 6
    case table = 7
    case tableCell = 8
    case boxed = 9
    case textRun = 10
    case errorBox = 11
}

/// Caret attachment direction at a UTF-8 byte boundary.
public enum CaretSide: UInt8, Hashable, Sendable {
    case upstream = 0
    case downstream = 1
}

/// Intrinsic baseline-relative box metrics in 16.16 `EmUnit` (`oneEm == 65_536`).
public struct Bounds: Hashable, Sendable {
    public var width: Int32
    public var ascent: Int32
    public var descent: Int32
    public var inkStart: Int32
    public var inkEnd: Int32

    public var widthEm: CGFloat { CGFloat(width) * emUnit }
    public var ascentEm: CGFloat { CGFloat(ascent) * emUnit }
    public var descentEm: CGFloat { CGFloat(descent) * emUnit }
    public var inkStartEm: CGFloat { CGFloat(inkStart) * emUnit }
    public var inkEndEm: CGFloat { CGFloat(inkEnd) * emUnit }

    public init(width: Int32, ascent: Int32, descent: Int32, inkStart: Int32 = 0, inkEnd: Int32 = 0) {
        self.width = width
        self.ascent = ascent
        self.descent = descent
        self.inkStart = inkStart
        self.inkEnd = inkEnd
    }
}

/// Incremental subtree/cell reuse counters from the most recent `Session` step.
public struct Stats: Hashable, Sendable {
    public var cstRebuilt: UInt32
    public var cstReused: UInt32
    public var irRebuilt: UInt32
    public var irReused: UInt32
    public var frameHits: UInt32
    public var frameMisses: UInt32
    public var cellsComputed: UInt32
    public var cellsReused: UInt32
}

/// Spatial hit-test result for a point `(u, v)` (`u` right, `v` up in `EmUnit`).
public struct Hit: Hashable, Sendable {
    public var offset: Int
    public var side: CaretSide
    public var role: FrameRole
    public var start: Int
    public var len: Int
    public var distance: Int32
}

/// Visual caret geometry (`u` right, `vBase` up from baseline in `EmUnit`).
public struct Caret: Hashable, Sendable {
    public var u: Int32
    public var vBase: Int32
    public var ascent: Int32
    public var descent: Int32
    public var scale: Int32
    public var role: FrameRole

    /// Converts this caret into a `y`-down screen rectangle for baseline `origin` and `size` points/em.
    public func rect(at origin: CGPoint, size: CGFloat, width: CGFloat = 1.5) -> CGRect {
        let unit = size * emUnit
        let x = origin.x + CGFloat(u) * unit
        let top = origin.y - CGFloat(Int64(vBase) + Int64(ascent)) * unit
        let height = CGFloat(Int64(ascent) + Int64(descent)) * unit
        return CGRect(x: x - width * 0.5, y: top, width: width, height: max(height, 0))
    }
}

/// Highlight rectangle `[u, u + width] × [v, v + extentV]` (`u` right, `v` up in `EmUnit`).
public struct Rect: Hashable, Sendable {
    public var u: Int32
    public var v: Int32
    public var width: Int32
    public var extentV: Int32

    /// Converts this highlight rectangle into `y`-down screen coordinates for baseline `origin` and `size` points/em.
    public func rect(at origin: CGPoint, size: CGFloat) -> CGRect {
        let unit = size * emUnit
        let x = origin.x + CGFloat(u) * unit
        let top = origin.y - CGFloat(Int64(v) + Int64(extentV)) * unit
        return CGRect(
            x: x,
            y: top,
            width: max(CGFloat(width) * unit, 0),
            height: max(CGFloat(extentV) * unit, 0))
    }
}

/// Incremental Composition IR editing session with subtree reuse and spatial hit/caret/selection queries.
public final class Session {
    private let core: FormulaCoreBindings.Session
    let face: Face
    private var cachedTape: Tape?

    public convenience init(display: Bool = false) {
        self.init(FormulaCoreBindings.Session(mode: display ? .display : .text), face: Face())
    }

    public convenience init(_ latex: String, display: Bool = false) {
        self.init(
            FormulaCoreBindings.Session.source(latex: latex, mode: display ? .display : .text),
            face: Face())
    }

    init(_ core: FormulaCoreBindings.Session, face: Face) {
        self.core = core
        self.face = face
    }

    /// Replaces the entire LaTeX buffer.
    public func reset(_ latex: String) {
        cachedTape = nil
        core.reset(latex: latex)
    }

    /// Applies an incremental UTF-8 byte edit replacing `start..<end` with `text`.
    public func edit(start: Int, end: Int, text: String) {
        cachedTape = nil
        core.edit(start: UInt64(max(0, start)), end: UInt64(max(0, end)), text: text)
    }

    /// Current root frame bounds in `EmUnit`.
    public func bounds() -> Bounds {
        let b = core.bounds()
        return Bounds(
            width: b.width, ascent: b.ascent, descent: b.descent, inkStart: b.inkStart, inkEnd: b.inkEnd)
    }

    /// Reuse statistics from the latest layout step.
    public func stats() -> Stats {
        let s = core.stats()
        return Stats(
            cstRebuilt: s.cstRebuilt,
            cstReused: s.cstReused,
            irRebuilt: s.irRebuilt,
            irReused: s.irReused,
            frameHits: s.frameHits,
            frameMisses: s.frameMisses,
            cellsComputed: s.cellsComputed,
            cellsReused: s.cellsReused)
    }

    /// Spatial hit-test at `(u, v)` (`u` right, `v` up in `EmUnit`).
    public func hit(u: Int32, v: Int32) -> Hit {
        let h = core.hit(u: u, v: v)
        return Hit(
            offset: Int(h.utf8Offset),
            side: CaretSide(rawValue: h.side) ?? .downstream,
            role: FrameRole(rawValue: h.role) ?? .row,
            start: Int(h.srcStart),
            len: Int(h.srcLen),
            distance: h.distance)
    }

    /// Spatial hit-test from a `y`-down screen `point` relative to baseline `origin` at `size` points/em.
    public func hit(at point: CGPoint, origin: CGPoint, size: CGFloat) -> Hit {
        guard size > 0 else { return hit(u: 0, v: 0) }
        let scale = CGFloat(oneEm) / size
        let u = Int32(((point.x - origin.x) * scale).rounded())
        let v = Int32(((origin.y - point.y) * scale).rounded())
        return hit(u: u, v: v)
    }

    /// Visual caret box at UTF-8 byte `offset`.
    public func caret(offset: Int, upstream: Bool = false) -> Caret {
        let c = core.caret(offset: UInt64(max(0, offset)), upstream: upstream)
        return Caret(
            u: c.u,
            vBase: c.vBase,
            ascent: c.ascent,
            descent: c.descent,
            scale: c.scale,
            role: FrameRole(rawValue: c.role) ?? .row)
    }

    /// Visual highlight rectangles for UTF-8 byte span `start..<end`.
    public func selection(start: Int, end: Int) -> [Rect] {
        core.selection(start: UInt64(max(0, start)), end: UInt64(max(0, end))).map {
            Rect(u: $0.u, v: $0.v, width: $0.width, extentV: $0.extentV)
        }
    }

    /// Draws the current snapshot with its baseline origin at `origin`, `size` points to the em,
    /// in a `y`-down `CGContext`.
    public func draw(
        in ctx: CGContext, at origin: CGPoint, size: CGFloat, color: CGColor, theme: [ThemeSlot: CGColor] = [:]
    ) throws {
        try tape().draw(in: ctx, at: origin, size: size, color: color, theme: theme, face: face)
    }

    /// Returns the current snapshot's vector outline as a `y`-down `CGPath` (`size` points to the em).
    public func path(size: CGFloat) throws -> CGPath {
        let t = try tape()
        let out = CGMutablePath()
        t.paint(size, theme: [:], face: face) { part, _ in out.addPath(part) }
        return out
    }

    func tape() throws -> Tape {
        if let cached = cachedTape { return cached }
        let decoded = try Tape(core.tape())
        cachedTape = decoded
        return decoded
    }

    func outlines() throws -> Outlines {
        try Outlines(core.outlines())
    }
}
