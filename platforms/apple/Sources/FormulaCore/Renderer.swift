import CoreGraphics
import CoreText
import Foundation
import FormulaCoreBindings

/// Why a formula could not be laid out.
public enum MathError: Error, CustomStringConvertible, Equatable {
    /// The LaTeX does not parse; `offset` is a byte offset into it.
    case parse(reason: String, offset: Int)
    /// A `\label` defined twice in one document.
    case duplicate(label: String)
    /// A package that does not exist, or an option it does not take.
    case options(reason: String)
    /// A binary tape or outline buffer this version cannot read (a mismatched library).
    case tape

    init(_ e: FormulaCoreBindings.MathError) {
        switch e {
        case let .Parse(reason, offset): self = .parse(reason: reason, offset: Int(offset))
        case let .Duplicate(label): self = .duplicate(label: label)
        case let .Options(reason): self = .options(reason: reason)
        }
    }

    public var description: String {
        switch self {
        case let .parse(reason, offset): return "parse error at byte \(offset): \(reason)"
        case let .duplicate(label): return "label '\(label)' multiply defined"
        case let .options(reason): return "render options: \(reason)"
        case .tape: return "unsupported tape buffer"
        }
    }
}

/// Equation numbers: none, AMS (numbered environments), or every display.
public enum Numbers: Sendable {
    case none
    case ams
    case all
}

/// Where equation numbers go.
public enum Side: Sendable {
    case right, left
}

/// What a display wider than its width does.
public enum Overflow: Sendable {
    /// Breaks into lines where TeX would (the default).
    case linebreak
    /// Shrinks to the width.
    case scale
    /// Stays as it is; the host may scroll it.
    case overflow
}

/// A renderer's options, as MathJax 4 names them.
public struct Options: Sendable {
    public var tags: Numbers
    public var side: Side
    /// Equations before the first formula: its first number is one more.
    public var counter: Int
    /// Labels defined elsewhere, and what `\ref` shows for them.
    public var labels: [String: String]
    /// Packages beyond the default ones, by MathJax's names (`"noerrors"`).
    public var packages: [String]
    /// Packages' options, by package and key, as MathJax's blocks.
    public var config: [String: [String: String]]
    public var overflow: Overflow

    public init(
        tags: Numbers = .none, side: Side = .right, counter: Int = 0, labels: [String: String] = [:],
        packages: [String] = [], config: [String: [String: String]] = [:], overflow: Overflow = .linebreak
    ) {
        self.tags = tags
        self.side = side
        self.counter = counter
        self.labels = labels
        self.packages = packages
        self.config = config
        self.overflow = overflow
    }

    func core(_ width: CGFloat?) -> FormulaCoreBindings.Options {
        let overflow: FormulaCoreBindings.Overflow
        switch self.overflow {
        case .linebreak: overflow = .linebreak
        case .scale: overflow = .scale
        case .overflow: overflow = .overflow
        }
        let tags: FormulaCoreBindings.Numbers
        switch self.tags {
        case .none: tags = FormulaCoreBindings.Numbers.none
        case .ams: tags = .ams
        case .all: tags = .all
        }
        return FormulaCoreBindings.Options(
            width: width.map { Float($0) },
            overflow: overflow,
            tags: tags,
            side: side == .right ? FormulaCoreBindings.Side.right : .left,
            counter: UInt32(max(counter, 0)),
            labels: labels,
            packages: packages,
            config: config)
    }
}

/// A piece of an in-line formula, cut where TeX allows a line break.
public struct Piece {
    public var formula: Formula
    /// 10000: never break after it; -10000: always.
    public var penalty: Int
    /// The space (em) before the next piece, dropped at a line break.
    public var glue: CGFloat
    /// Drawn at the end of the line if it breaks after this piece: the
    /// pre-break material of TeX's `\discretionary` (the `×` of `\*`).
    public var discretionary: Formula?
}

/// A formula of `recover` or `document`: laid out, or why not. With the
/// `noerrors` package a formula with an error shows its source, red on
/// yellow, and has both.
public struct Outcome {
    public var formula: Formula?
    public var error: String?
}

/// Renders formulas with one set of options, which the host creates and
/// keeps. It holds the options and the math font, nothing else: the same
/// input gives the same output, whatever was rendered before.
public final class Renderer {
    public let options: Options
    let face: Face
    private let core: FormulaCoreBindings.Renderer

    public convenience init(_ options: Options = Options()) {
        self.init(options, face: Face())
    }

    private init(_ options: Options, face: Face) {
        self.options = options
        self.face = face
        core = FormulaCoreBindings.Renderer(options: options.core(nil))
    }

    /// These options with more labels defined (e.g. from `Renderer.labels`).
    public func extend(_ labels: [String: String]) -> Renderer {
        var options = self.options
        options.labels.merge(labels) { _, new in new }
        return Renderer(options, face: face)
    }

    /// The math font at `size` points, e.g. to set text in the formulas'
    /// face (Computer Modern), as LaTeX does.
    public func font(size: CGFloat) -> CTFont {
        face.font(size)
    }

    /// Creates an incremental `Session` sharing this renderer's loaded math font.
    public func session(_ latex: String? = nil, display: Bool = false) -> Session {
        let mode: FormulaCoreBindings.Mode = display ? .display : .text
        let s = latex.map { FormulaCoreBindings.Session.source(latex: $0, mode: mode) }
            ?? FormulaCoreBindings.Session(mode: mode)
        return Session(s, face: face)
    }

    /// Lays `latex` out, in-line or displayed; a display wider than
    /// `width` em is broken or scaled, per `options.overflow`.
    public func formula(_ latex: String, display: Bool = false, width: CGFloat? = nil) throws -> Formula {
        do {
            return try Formula(with(width).formula(latex: latex, mode: display ? .display : .text), face: face)
        } catch let e as FormulaCoreBindings.MathError {
            throw MathError(e)
        }
    }

    /// `formula`, and with the `noerrors` package a formula with an error
    /// is laid out as its source, red on yellow, with its error.
    public func recover(_ latex: String, display: Bool = false, width: CGFloat? = nil) throws -> Outcome {
        do {
            let r = try with(width).recover(latex: latex, mode: display ? .display : .text)
            return Outcome(formula: try Formula(r.formula, face: face), error: r.error.map { MathError($0).description })
        } catch let e as FormulaCoreBindings.MathError {
            throw MathError(e)
        }
    }

    /// An in-line formula cut where TeX allows a line break, for the text
    /// engine to wrap.
    public func pieces(_ latex: String) throws -> [Piece] {
        do {
            return try core.pieces(latex: latex).map {
                Piece(
                    formula: try Formula($0.formula, face: face), penalty: Int($0.penalty),
                    glue: CGFloat($0.glue), discretionary: try $0.discretionary.map { try Formula($0, face: face) })
            }
        } catch let e as FormulaCoreBindings.MathError {
            throw MathError(e)
        }
    }

    /// A page's formulas in order, displays `width` em wide: numbers
    /// continue from one to the next and `\ref` sees every `\label`, even a
    /// later one.
    public func document(_ formulas: [(latex: String, display: Bool)], width: CGFloat? = nil) -> [Outcome] {
        let sources = formulas.map { Source(latex: $0.latex, mode: $0.display ? .display : .text) }
        return with(width).document(formulas: sources).map {
            switch $0 {
            case let .rendered(formula):
                return Outcome(formula: try? Formula(formula, face: face), error: nil)
            case let .recovered(formula, error):
                return Outcome(formula: try? Formula(formula, face: face), error: error)
            case let .failed(error):
                return Outcome(formula: nil, error: error)
            }
        }
    }

    /// The labels the formulas of a document define and what `\ref`
    /// shows for each, for `extend`.
    public static func labels(_ outcomes: [Outcome]) -> [String: String] {
        var labels: [String: String] = [:]
        for o in outcomes {
            for t in o.formula?.tags ?? [] {
                if let label = t.label { labels[label] = t.reference }
            }
        }
        return labels
    }

    private func with(_ width: CGFloat?) -> FormulaCoreBindings.Renderer {
        width == nil ? core : FormulaCoreBindings.Renderer(options: options.core(width))
    }
}
