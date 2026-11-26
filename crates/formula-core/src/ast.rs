//! Math AST produced by the parser and consumed by layout.

/// TeX atom classes; they drive inter-atom spacing (TeXbook chapter 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomClass {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    /// Fractions and `\left ... \right` groups.
    Inner,
}

/// The operator of a [`Node::Operator`].
#[derive(Debug, Clone, PartialEq)]
pub enum Operator {
    /// A large operator symbol such as `∑` or `∫`.
    Large(char),
    /// An operator name set in upright letters, such as `lim` or `sin`.
    Name(String),
    /// An operator symbol kept at its size in every style (`\smallint`).
    Small(char),
    /// `\mathop{...}`: any material as an operator.
    Body(Box<Node>),
}

/// Where the scripts of an operator go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limits {
    /// Above and below in display style, at the side otherwise (`\sum`, `\lim`).
    Display,
    /// Always above and below (`\limits`).
    Always,
    /// Always at the side (`\nolimits`, and the default for `\int`, `\sin`).
    Never,
}

/// Horizontal alignment of an array column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnAlign {
    Left,
    Center,
    Right,
}

/// TeX math styles (TeXbook chapter 17). Cramped variants are chosen by
/// layout from the context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    /// Display (block) math, e.g. `$$...$$`.
    Display,
    /// Inline math, e.g. `$...$`.
    #[default]
    Text,
    Script,
    ScriptScript,
}

/// A grid of cells: the body of `matrix`, `cases`, `aligned`, `array`, ...
/// All lengths are in em at the cell style's size.
#[derive(Debug, Clone, PartialEq)]
pub struct Array {
    /// Cells, row by row; each cell is a [`Node::Row`].
    pub rows: Vec<Vec<Node>>,
    /// Alignment of each column; columns beyond the list are centered.
    pub columns: Vec<ColumnAlign>,
    /// Space between column `j` and `j + 1` at index `j`; the last entry
    /// repeats for further columns.
    pub column_gaps: Vec<f32>,
    /// Space before the first and after the last column.
    pub edge: f32,
    /// The style cells are set in, whatever style surrounds the array:
    /// display for `aligned`, text for `matrix`, script for `smallmatrix`.
    pub style: Style,
    /// Baseline-to-baseline distance of normal rows (`\baselineskip` ×
    /// `\arraystretch`); rows get struts of 70% / 30% of it.
    pub row_height: f32,
    /// Extra space between all rows (`\jot` in `aligned`).
    pub row_gap: f32,
    /// Extra space after each row, from `\\[<dimen>]`.
    pub extra_gaps: Vec<f32>,
}

/// `\tag`, `\notag` and `\label` of one equation: a display, or one row of
/// a numbered environment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TagSpec {
    /// `\tag{text}`, and whether it is shown as is (`\tag*`) rather than in
    /// parentheses.
    pub tag: Option<(String, bool)>,
    /// `\notag` / `\nonumber`.
    pub no_tag: bool,
    /// `\label{name}`.
    pub label: Option<String>,
}

/// The amsmath display environments that can number their equations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquationKind {
    /// A display without an environment, with `\tag` or `\label` on it.
    Display,
    /// `equation`: one equation.
    Equation,
    /// `align`: rows of alternately right- and left-aligned columns.
    Align,
    /// `gather`: centered rows.
    Gather,
    /// `multline`: one equation over several lines, the first flush left,
    /// the last flush right, the others centered.
    Multline,
}

/// A numbered display environment. `align` and `gather` have one tag per
/// row; the others one for the whole display.
#[derive(Debug, Clone, PartialEq)]
pub struct Equations {
    pub kind: EquationKind,
    /// Whether equations get automatic numbers (the unstarred environments).
    pub numbered: bool,
    /// `Display` and `Equation`: the formula. `Align` and `Gather`: an
    /// [`Array`]. `Multline`: one [`Node::Row`] per line.
    pub body: Vec<Node>,
    /// One per row for `Align` and `Gather`, else exactly one.
    pub tags: Vec<TagSpec>,
}

/// `\genfrac` and the fractions derived from it (`\dfrac`, `\binom`, ...).
#[derive(Debug, Clone, PartialEq)]
pub struct GenFrac {
    pub num: Node,
    pub den: Node,
    /// Rule thickness in em; `None` for the font's, `Some(0.0)` for no rule.
    pub thickness: Option<f32>,
    /// Style override (`\dfrac`, `\tfrac`); `None` follows the context.
    pub style: Option<Style>,
    pub open: Option<char>,
    pub close: Option<char>,
    /// Where a numerator narrower than the fraction goes (`\cfrac[l]`).
    pub num_align: ColumnAlign,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Symbol {
        ch: char,
        class: AtomClass,
    },
    /// Explicit horizontal space, in em (at the current style's scale).
    Space(f32),
    /// A sequence of nodes; also what a `{...}` group parses to.
    Row(Vec<Node>),
    Scripts {
        base: Box<Node>,
        sup: Option<Box<Node>>,
        sub: Option<Box<Node>>,
    },
    Frac {
        num: Box<Node>,
        den: Box<Node>,
    },
    Sqrt(Box<Node>),
    /// `\sqrt[degree]{radicand}`.
    Root {
        degree: Box<Node>,
        radicand: Box<Node>,
    },
    /// An accent over `body` (TeX rule 12): `\hat` uses the accent as is,
    /// `\widehat` (`stretchy`) a size variant as wide as the body.
    Accent {
        accent: char,
        body: Box<Node>,
        stretchy: bool,
    },
    /// `\overline` (rule 9).
    Overline(Box<Node>),
    /// `\underline` (rule 10).
    Underline(Box<Node>),
    /// `\overbrace`, `\underparen`, `\underrightarrow`, ...: `ch` stretched
    /// to the body's width above or below it. With `limits` (braces and
    /// parens) it is an operator whose scripts go above and below.
    Brace {
        body: Box<Node>,
        over: bool,
        ch: char,
        limits: bool,
    },
    /// `\overset`, `\underset`, `\stackrel`: a base with material centered
    /// above or below it, spaced as `class`.
    Stack {
        base: Box<Node>,
        over: Option<Box<Node>>,
        under: Option<Box<Node>>,
        class: AtomClass,
    },
    GenFrac(Box<GenFrac>),
    /// `\phantom`, `\hphantom`, `\vphantom` (and `\mathstrut`): the body's
    /// width (`h`) and/or height and depth (`v`), drawing nothing.
    Phantom {
        body: Box<Node>,
        h: bool,
        v: bool,
    },
    /// `\smash` (`\smash[t]`, `\smash[b]`): draws the body but reports no
    /// height (`top`) and/or depth (`bottom`).
    Smash {
        body: Box<Node>,
        top: bool,
        bottom: bool,
    },
    /// A TeX penalty between atoms: where a line may (or must, or must not)
    /// break. `\allowbreak` is 0, `\nobreak` 10000 (never), `\break` and a
    /// top-level `\\` -10000 (always).
    Penalty(i32),
    /// `\strut`: an invisible rule of the given height and depth, in em.
    Strut {
        height: f32,
        depth: f32,
    },
    /// A large operator (`\sum`, `\int`) or an operator name (`\lim`, `\sin`).
    Operator {
        op: Operator,
        limits: Limits,
    },
    /// `\left( ... \right)`: delimiters stretched to the height of `body`.
    /// `None` is the null delimiter `.`.
    Delimited {
        open: Option<char>,
        body: Vec<Node>,
        close: Option<char>,
    },
    /// `\middle|` inside `\left ... \right`: grows with the outer delimiters.
    Middle(Option<char>),
    /// `\displaystyle` and friends: the following items of the same list are
    /// set in this style. Like TeX's style nodes it stays inline, so spacing
    /// and `\middle` see the surrounding atoms.
    StyleSwitch(Style),
    /// An environment's grid of cells, centered on the math axis.
    Array(Box<Array>),
    /// `\big(` and friends: a delimiter of a fixed total height, in em.
    SizedDelimiter {
        delim: Option<char>,
        height: f32,
        class: AtomClass,
    },
    /// Text (`\text`, equation tags): upright, or in `variant`
    /// (`\textbf`, ...), with `$...$` as in-line math.
    Text {
        text: String,
        variant: Option<crate::variants::Variant>,
    },
    /// `\ref{label}` (`eq: false`) or `\eqref{label}`: the label's tag.
    Ref {
        label: String,
        eq: bool,
    },
    /// A numbered display environment; only at the top level.
    Equations(Box<Equations>),
    /// `\mathbin{...}`, `\mathrel{...}`, ...: `body` as an atom of `class`.
    Atom {
        class: AtomClass,
        body: Box<Node>,
    },
    /// `\xrightarrow[under]{over}` (amsmath's `\ext@arrow`): `ch` stretched
    /// under and over script-style labels, which get `kerns` mu before and
    /// after them (left over, right over, left measure, right measure).
    XArrow {
        ch: char,
        over: Option<Box<Node>>,
        under: Option<Box<Node>>,
        kerns: [f32; 4],
    },
    /// `\mathchoice`: one of four bodies by style (display, text, script,
    /// scriptscript).
    Choice(Box<[Node; 4]>),
    /// `\raise`, `\lower`, `\uproot`, `\leftroot`: `body` moved right by `dx`
    /// and up by `dy` (em), its box moving with it.
    Shift {
        dx: f32,
        dy: f32,
        body: Box<Node>,
    },
    /// `\llap` / `\rlap`: `body` with no width, sticking out left or right.
    Lap {
        left: bool,
        body: Box<Node>,
    },
    /// `\fbox`, `\boxed`, `\framebox`, `\makebox`: `body` padded by `padding`
    /// and framed by rules `rule` thick (none if 0), optionally `width` wide
    /// with the body aligned in it.
    Frame {
        body: Box<Node>,
        padding: f32,
        rule: f32,
        width: Option<f32>,
        align: ColumnAlign,
    },
    /// `\rule`, `\Rule`, `\Space`: a box of the given size, filled if
    /// `visible`.
    Rule {
        width: f32,
        height: f32,
        depth: f32,
        visible: bool,
    },
    /// `\sideset{_a^b}{_c^d}\sum`: scripts before and after an operator.
    SideSet(Box<SideSet>),
}

/// The scripts of `\sideset` around its operator.
#[derive(Debug, Clone, PartialEq)]
pub struct SideSet {
    pub base: Node,
    pub pre_sub: Option<Node>,
    pub pre_sup: Option<Node>,
    pub post_sub: Option<Node>,
    pub post_sup: Option<Node>,
}

impl Node {
    /// The atom class used for spacing, or `None` for nodes that do not take
    /// part in inter-atom spacing (explicit spaces).
    pub fn class(&self) -> Option<AtomClass> {
        match self {
            Node::Symbol { class, .. } | Node::SizedDelimiter { class, .. } => Some(*class),
            Node::Space(_) | Node::Middle(_) | Node::StyleSwitch(_) | Node::Penalty(_) => None,
            Node::Scripts { base, .. } => base.class(),
            Node::Operator { .. } | Node::SideSet(_) => Some(AtomClass::Op),
            Node::Brace { limits, .. } => Some(if *limits {
                AtomClass::Op
            } else {
                AtomClass::Ord
            }),
            Node::XArrow { .. } => Some(AtomClass::Rel),
            Node::Choice(_) => None,
            Node::Shift { .. } | Node::Lap { .. } | Node::Frame { .. } | Node::Rule { .. } => {
                Some(AtomClass::Ord)
            }
            Node::Stack { class, .. } | Node::Atom { class, .. } => Some(*class),
            Node::GenFrac(_) => Some(AtomClass::Inner),
            Node::Root { .. }
            | Node::Phantom { .. }
            | Node::Smash { .. }
            | Node::Strut { .. }
            | Node::Accent { .. }
            | Node::Overline(_)
            | Node::Underline(_) => Some(AtomClass::Ord),
            Node::Frac { .. } | Node::Delimited { .. } => Some(AtomClass::Inner),
            // In TeX a braced group is an Ord atom, and so is a radical.
            Node::Row(_) | Node::Sqrt(_) | Node::Array(_) => Some(AtomClass::Ord),
            Node::Text { .. } | Node::Ref { .. } | Node::Equations(_) => Some(AtomClass::Ord),
        }
    }
}
