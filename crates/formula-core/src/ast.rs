//! Math AST produced by the parser and consumed by layout.

/// TeX atom classes; they drive inter-atom spacing (TeXbook chapter 18).
use crate::display::Color;
use std::rc::Rc;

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

/// What a length from the input is measured in, which says what it
/// follows (The TeXbook, chapters 10 and 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LengthUnit {
    /// em and ex: the text font's, as TeX takes them in math too. They
    /// follow the font size set by `\large` and friends, but not the math
    /// style: `\quad` in a subscript is as wide as outside it.
    #[default]
    Font,
    /// mu: 1/18 of the math quad of the current style, so smaller in
    /// script styles (`\,`, `\mkern`, `\mskip`).
    Math,
    /// pt, mm, cm, in, ...: neither.
    Absolute,
}

/// A length from the input, in em at the base size, and its unit.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Length {
    pub em: f32,
    pub unit: LengthUnit,
}

impl Length {
    /// `em` in the text font's em.
    pub const fn font(em: f32) -> Length {
        Length {
            em,
            unit: LengthUnit::Font,
        }
    }

    /// `em` in math units, given in em (18 mu each).
    pub const fn math(em: f32) -> Length {
        Length {
            em,
            unit: LengthUnit::Math,
        }
    }

    /// `em` em of the base size, whatever the size and style.
    pub const fn absolute(em: f32) -> Length {
        Length {
            em,
            unit: LengthUnit::Absolute,
        }
    }
}

impl std::ops::Neg for Length {
    type Output = Length;
    fn neg(self) -> Length {
        Length {
            em: -self.em,
            ..self
        }
    }
}

/// How a rule is drawn: `\hline` and `|` are solid, `\hdashline` and `:`
/// (arydshln) dashed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
}

/// TeX's interline glue: consecutive rows are `baselineskip` apart,
/// baseline to baseline, unless that leaves less than `lineskiplimit`
/// between them; then they are `lineskip` apart, bottom to top. In em of
/// the text size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interline {
    pub baselineskip: f32,
    pub lineskip: f32,
    pub lineskiplimit: f32,
}

impl Interline {
    /// No glue: rows touch (LaTeX's arrays, whose rows have struts).
    pub const NONE: Interline = Interline {
        baselineskip: 0.0,
        lineskip: 0.0,
        lineskiplimit: 0.0,
    };
    /// Plain TeX's `\normalbaselines` (12pt, 1pt and 0pt at 10pt).
    pub const NORMAL: Interline = Interline {
        baselineskip: 1.2,
        lineskip: 0.1,
        lineskiplimit: 0.0,
    };
    /// `\normalbaselines` after `\openup\jot` (3pt more each), as in
    /// displayed alignments.
    pub const OPENUP: Interline = Interline::openup(0.3);

    /// `\normalbaselines` after `\openup` by `jot` (in em): mathtools'
    /// `spreadlines` sets `\jot`.
    pub const fn openup(jot: f32) -> Interline {
        Interline {
            baselineskip: Interline::NORMAL.baselineskip + jot,
            lineskip: Interline::NORMAL.lineskip + jot,
            lineskiplimit: Interline::NORMAL.lineskiplimit + jot,
        }
    }

    /// The distance between the baselines of a row `prev_depth` deep and
    /// the next one, `height` high.
    pub fn distance(&self, prev_depth: f32, height: f32) -> f32 {
        if self.baselineskip - prev_depth - height >= self.lineskiplimit {
            self.baselineskip
        } else {
            prev_depth + height + self.lineskip
        }
    }
}

/// A grid of cells: the body of `matrix`, `cases`, `aligned`, `array`, ...
/// Horizontal lengths are in em at the cell style's size.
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
    /// Space after the last column, if not `edge` (`@{...}` at the end).
    pub edge_right: Option<f32>,
    /// Where the rules between column `j` and `j + 1` stand: this far
    /// after column `j`, at index `j`; half the gap if missing. (A `|` after
    /// an `@{}` column stands right after it, before the next column's
    /// \arraycolsep.)
    pub rule_offsets: Vec<f32>,
    /// The style cells are set in, whatever style surrounds the array:
    /// display for `aligned`, text for `matrix`, script for `smallmatrix`.
    pub style: Style,
    /// Least height and depth of each row (a strut), in em of the text
    /// size: LaTeX's `\arraystretch` times 70% and 30% of `\baselineskip`.
    pub strut: (f32, f32),
    /// The glue between rows.
    pub interline: Interline,
    /// Plain TeX's `\matrix`: a `\mathstrut` row before the first row and
    /// after the last, each followed by `\kern-\baselineskip`, so the
    /// grid is at least as tall as a parenthesis.
    pub mathstrut: bool,
    /// Extra space after each row, from `\\[<dimen>]`.
    pub extra_gaps: Vec<f32>,
    /// Whether each of `extra_gaps` is in an absolute unit (pt, mm, cm,
    /// in), which does not follow the font size; em, ex and mu do.
    pub absolute_gaps: Vec<bool>,
    /// Horizontal rules above row `i` at index `i`, and below the last row
    /// at index `rows.len()` (`\hline`, `\hdashline`); several are
    /// `\doublerulesep` apart. Missing entries have none.
    pub hlines: Vec<Vec<LineStyle>>,
    /// Vertical rules before column `j` at index `j`, and after the last
    /// column at index `columns` (`|` and `:` in `array`).
    pub vlines: Vec<Vec<LineStyle>>,
    /// Where the grid's baseline is (`[t]`, `[c]`, `[b]` of `aligned`).
    pub position: Position,
    /// colortbl's `\cellcolor`, `\rowcolor` and `\columncolor`: the color
    /// behind each cell, row by row, filling the cell between its column
    /// boundaries and its row's top and bottom. Missing entries have none.
    pub backgrounds: Vec<Vec<Option<Color>>>,
    /// mathtools' multlined: how each row's cells are aligned, if not as
    /// their columns are (`None`).
    pub row_aligns: Vec<Option<ColumnAlign>>,
    /// mathtools' multlined: the first column's least width.
    pub min_width: Option<Length>,
    /// amsmath's `\intertext{text}`: the rows that are a line of text
    /// between the alignment's rows, in increasing order. Such a row has
    /// one cell, set at the alignment's left edge, which takes no part in
    /// the columns' widths, so the rows around it keep their alignment.
    pub intertexts: Vec<usize>,
    /// empheq's `left` and `right` material, and the left-hand side and
    /// brace of cases.sty's `numcases` (`[left, right]`): math lists in text
    /// style set before and after the grid on its baseline, the grid
    /// itself taking part in their spacing as an Ord atom would (empheq's
    /// `$left\EQ_innerbox:{display}right$`). A
    /// [`Node::DisplayDelimiter`] in them is as tall as the grid. (MathJax
    /// puts them in a column of the table, `EmpheqUtil.left` and `right`.)
    pub sides: Option<Box<[Node; 2]>>,
}

/// The vertical position of a grid, as amsmath's `[t]`, `[c]` and `[b]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Position {
    /// On the first row's baseline (`\vtop`).
    Top,
    /// Centered on the math axis (`\vcenter`).
    #[default]
    Center,
    /// On the last row's baseline (`\vbox`).
    Bottom,
}

/// `\tag`, `\notag` and `\label` of one equation: a display, or one row of
/// a numbered environment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TagSpec {
    /// `\tag{text}`, and whether it is shown as is (`\tag*`) rather than in
    /// parentheses.
    pub tag: Option<(Text, bool)>,
    /// `\notag` / `\nonumber`.
    pub no_tag: bool,
    /// `\label{name}`.
    pub label: Option<String>,
    /// amsmath's `\raisetag{dimen}`: how far the tag is moved up when it
    /// is set on a line of its own (amsmath's `\raise@tag`, which has no
    /// effect on a tag in its normal place).
    pub raise: Option<Length>,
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
    /// How `Align` spreads its column pairs across the display width.
    pub spacing: PairSpacing,
    /// Tags go in the left margin whatever the options say (`\leqalignno`).
    pub tags_left: bool,
    /// `Multline`: lines moved by `\shoveleft` / `\shoveright`.
    pub shoves: Vec<Option<ColumnAlign>>,
    /// mathtools' tag form in effect (`\usetagform`) for each of `tags`,
    /// when its row ended, for its number or `\tag` (not `\tag*`).
    pub tag_forms: Vec<TagForm>,
    /// cases.sty's `subnumcases`: the rows numbered automatically share
    /// one equation number, each with a letter after it (`3a`, `3b`, ...),
    /// as LaTeX's `subequations` numbers them (MathJax's `CasesTags`).
    pub sub_numbered: bool,
}

/// Text-mode material (`\text`, a tag): text, with `$...$` math in it,
/// parsed where the text is, with the definitions made there (as MathJax's
/// `internalMath`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Text {
    /// As written: what a tag shows as plain text, and `\ref` refers to.
    pub source: String,
    /// The text (escapes resolved) and the math in it, in order.
    pub parts: Vec<TextPiece>,
}

/// What a reference's tag is parsed with when the reference is laid out
/// (MathJax parses it where the reference is, with the definitions made
/// there): a tag's text as written and the size it is set at, as text.
/// Not part of what a node is: any two compare equal.
#[derive(Clone, Default)]
pub struct RefContext(pub Option<Rc<RefParse>>);

/// [`RefContext`]'s parser (boxed, so that a node keeps a thin pointer).
pub type RefParse = Box<dyn Fn(&str, f32) -> Text>;

impl RefContext {
    pub fn new(parse: impl Fn(&str, f32) -> Text + 'static) -> Self {
        RefContext(Some(Rc::new(Box::new(parse))))
    }

    /// `text` parsed, plain if there is nothing to parse it with.
    pub fn text(&self, text: &str, size: f32) -> Text {
        match &self.0 {
            Some(parse) => parse(text, size),
            None => Text::plain(text),
        }
    }
}

impl std::fmt::Debug for RefContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RefContext")
    }
}

impl PartialEq for RefContext {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A piece of [`Text`].
#[derive(Debug, Clone, PartialEq)]
pub enum TextPiece {
    Plain(String),
    Math(Node),
}

impl Text {
    /// Text without math.
    pub fn plain(text: &str) -> Text {
        Text {
            source: text.to_string(),
            parts: vec![TextPiece::Plain(text.to_string())],
        }
    }
}

/// A tag form of mathtools' `\newtagform{name}[format]{left}{right}`: a tag
/// is shown as `left format{tag} right`.
#[derive(Debug, Clone, PartialEq)]
pub struct TagForm {
    pub left: Text,
    pub right: Text,
    /// A command for the tag (`\textbf`), or empty.
    pub format: String,
}

impl Default for TagForm {
    /// mathtools' `default` form, amsmath's: `(tag)`.
    fn default() -> TagForm {
        TagForm {
            left: Text::plain("("),
            right: Text::plain(")"),
            format: String::new(),
        }
    }
}

impl TagForm {
    /// `tag` in this form, as text: `left tag right`.
    pub fn apply(&self, tag: &str) -> String {
        format!("{}{tag}{}", self.left.source, self.right.source)
    }

    /// The font the format sets the tag in: `\textbf` bold, `\textit`
    /// italic, `\textsf` sans serif, `\texttt` monospace; `None` for none
    /// or another command, which is shown as plain text.
    pub fn variant(&self) -> Option<crate::variants::Variant> {
        use crate::variants::Variant::*;
        match self.format.trim() {
            r"\textbf" => Some(Bold),
            r"\textit" | r"\emph" => Some(Italic),
            r"\textsf" => Some(SansSerif),
            r"\texttt" => Some(Monospace),
            _ => None,
        }
    }
}

/// How amsmath places the column pairs of an alignment in the display
/// width (`\measure@`, by `\xatlevel@`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PairSpacing {
    /// Not column pairs: the grid is centered as a whole, as TeX centers
    /// an equation beside its `\eqno` (`gather`, `eqnarray`,
    /// `\eqalignno`).
    #[default]
    Natural,
    /// Pairs side by side, centered (`alignat`).
    Fixed,
    /// The space left over shared equally by the margins and the gaps
    /// between pairs, each at least `\minalignsep`: `align`, `xalignat`.
    Spread,
    /// Flush with both margins, the space shared by the gaps between
    /// pairs: `flalign`, `xxalignat`.
    Flush,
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
    /// Where a narrower denominator goes (mathtools' `\splitfrac`).
    pub den_align: ColumnAlign,
    /// The font size of the fraction and its denominator, if a size set in
    /// the numerator before `\over` reaches past it; the numerator starts
    /// at the size around the fraction.
    pub size: Option<f32>,
    /// Likewise the color a `\color` in the numerator before `\over` sets:
    /// TeX's color stays in effect to the end of the group, so the rule,
    /// the denominator and a right delimiter take it.
    pub color: Option<Color>,
}

/// A span of the formula's source: bytes `start..end` of what the user
/// typed. Nodes that text spliced in by a macro made have the span of the
/// macro's call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Default for Span {
    /// [`Span::NONE`].
    fn default() -> Span {
        Span::NONE
    }
}

impl Span {
    /// No span yet: the parser gives the node one.
    pub const NONE: Span = Span {
        start: u32::MAX,
        end: u32::MAX,
    };

    pub fn new(start: u32, end: u32) -> Span {
        Span { start, end }
    }

    pub fn is_none(self) -> bool {
        self == Span::NONE
    }

    /// The span from the start of either to the end of either.
    pub fn union(self, other: Span) -> Span {
        match (self.is_none(), other.is_none()) {
            (true, _) => other,
            (_, true) => self,
            _ => Span::new(self.start.min(other.start), self.end.max(other.end)),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Node {
    Symbol {
        ch: char,
        class: AtomClass,
        /// The source span the node comes from.
        span: Span,
    },
    /// Explicit horizontal space in math units, given in em: it follows
    /// the current style (`\,`, `\;`, the spaces TeX puts between atoms).
    /// Spaces in the text font's em (`\quad`) are [`Node::Kern`]s.
    Space(f32, Span),
    /// A sequence of nodes; also what a `{...}` group parses to.
    Row(Vec<Node>, Span),
    Scripts {
        base: Box<Node>,
        sup: Option<Box<Node>>,
        sub: Option<Box<Node>>,
        /// The source span the node comes from.
        span: Span,
    },
    Frac {
        num: Box<Node>,
        den: Box<Node>,
        /// The source span the node comes from.
        span: Span,
    },
    Sqrt(Box<Node>, Span),
    /// `\sqrt[degree]{radicand}`.
    Root {
        degree: Box<Node>,
        radicand: Box<Node>,
        /// The source span the node comes from.
        span: Span,
    },
    /// An accent over `body` (TeX rule 12): `\hat` uses the accent as is,
    /// `\widehat` (`stretchy`) a size variant as wide as the body.
    Accent {
        accent: char,
        body: Box<Node>,
        stretchy: bool,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\overline` (rule 9).
    Overline(Box<Node>, Span),
    /// `\underline` (rule 10).
    Underline(Box<Node>, Span),
    /// `\overbrace`, `\underparen`, `\underrightarrow`, ...: `ch` stretched
    /// to the body's width above or below it. With `limits` (braces and
    /// parens) it is an operator whose scripts go above and below.
    Brace {
        body: Box<Node>,
        over: bool,
        ch: char,
        limits: bool,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\overset`, `\underset`, `\stackrel`: a base with material centered
    /// above or below it, spaced as `class`.
    Stack {
        base: Box<Node>,
        over: Option<Box<Node>>,
        under: Option<Box<Node>>,
        class: AtomClass,
        /// The source span the node comes from.
        span: Span,
    },
    GenFrac(Box<GenFrac>, Span),
    /// `\phantom`, `\hphantom`, `\vphantom` (and `\mathstrut`): the body's
    /// width (`h`) and/or height and depth (`v`), drawing nothing.
    Phantom {
        body: Box<Node>,
        h: bool,
        v: bool,
        /// The source span the node comes from.
        span: Span,
    },
    /// Half the body's width, drawing nothing: the space mathtools'
    /// `\MakeAboxedCommand` puts on each side of its box's content.
    HalfPhantom(Box<Node>, Span),
    /// `\smash` (`\smash[t]`, `\smash[b]`): draws the body but reports no
    /// height (`top`) and/or depth (`bottom`).
    Smash {
        body: Box<Node>,
        top: bool,
        bottom: bool,
        /// The source span the node comes from.
        span: Span,
    },
    /// A TeX penalty between atoms: where a line may (or must, or must not)
    /// break. `\allowbreak` is 0, `\nobreak` 10000 (never), `\break` and a
    /// top-level `\\` -10000 (always).
    Penalty(i32, Span),
    /// `\strut`: an invisible rule of the given height and depth, in em.
    Strut {
        height: f32,
        depth: f32,
        /// The source span the node comes from.
        span: Span,
    },
    /// A large operator (`\sum`, `\int`) or an operator name (`\lim`, `\sin`).
    Operator {
        op: Operator,
        limits: Limits,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\left( ... \right)`: delimiters stretched to the height of `body`.
    /// `None` is the null delimiter `.`.
    Delimited {
        open: Option<char>,
        body: Vec<Node>,
        close: Option<char>,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\middle|` inside `\left ... \right`: grows with the outer delimiters.
    Middle(Option<char>, Span),
    /// `\displaystyle` and friends: the following items of the same list are
    /// set in this style. Like TeX's style nodes it stays inline, so spacing
    /// and `\middle` see the surrounding atoms.
    StyleSwitch(Style, Span),
    /// `\large` and friends: the following items of the same list are set
    /// at this size, relative to the base size.
    SizeSwitch(f32, Span),
    /// `\nonscript`: the space right after it is dropped in script styles.
    NonScript {
        /// The source span the node comes from.
        span: Span,
    },
    /// `\kern`, `\hskip`, `\hspace`, `\mkern`, ...: a space of a length
    /// given in the input.
    Kern(Length, Span),
    /// A place to break a line that shows `pre_break` at the end of the
    /// line if it is broken there, and nothing otherwise (TeX's
    /// `\discretionary{pre_break}{}{}`, as in plain TeX's `\*`). The
    /// material is set at text size.
    Discretionary {
        pre_break: Box<Node>,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\vbox`, `\vtop` and `\vcenter`: a box of its content, an Ord,
    /// centered on the math axis for `\vcenter`. With a `width` (MathJax's
    /// `\hsize`), the content is broken into lines that wide, and the box
    /// is on its first line's baseline (`\vtop`), its last's (`\vbox`), or
    /// centered.
    VBox {
        body: Box<Node>,
        position: Position,
        width: Option<f32>,
        /// The source span the node comes from.
        span: Span,
    },
    /// MathJax's `indentalign` environment: when a displayed formula is
    /// broken into lines, its first, middle and last lines are aligned
    /// (left, center or right in the display width) and shifted right by
    /// these amounts (em), instead of TeX's indentation.
    IndentAlign {
        body: Box<Node>,
        aligns: [ColumnAlign; 3],
        shifts: [Length; 3],
        /// The source span the node comes from.
        span: Span,
    },
    /// `\parbox[pos]{width}{text}`, and the cells of `p{...}`, `m{...}`
    /// and `b{...}` columns: a paragraph of text (with `$...$` math)
    /// broken into justified lines `width` wide, on its first line's
    /// baseline, its last's, or centered on the axis.
    ParBox {
        /// Its lines as the author ended them (`\\`, `\newline`), each
        /// broken into lines as wide as the box.
        text: Box<[Text]>,
        width: Length,
        position: Position,
        /// In a column of an array: the array's strut, which the first line
        /// is at least as high as and the last at least as deep as
        /// (array.sty's \@arstrut and \@finalstrut), in em of the text
        /// size; (0, 0) for \parbox.
        strut: (f32, f32),
        /// The source span the node comes from.
        span: Span,
    },
    /// An environment's grid of cells, centered on the math axis.
    Array(Box<Array>, Span),
    /// `\big(` and friends: a delimiter of a fixed total height, in em.
    SizedDelimiter {
        delim: Option<char>,
        height: f32,
        class: AtomClass,
        /// The source span the node comes from.
        span: Span,
    },
    /// Text (`\text`, equation tags): upright, or in `variant`
    /// (`\textbf`, ...), with `$...$` as in-line math.
    Text {
        text: Box<Text>,
        variant: Option<crate::variants::Variant>,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\ref{label}` (`eq: None`) or `\eqref{label}`: the label's tag,
    /// for `\eqref` in the tag form in effect.
    Ref {
        label: String,
        eq: Option<Box<TagForm>>,
        /// How the tag's text is parsed: with the definitions in effect
        /// here, for the math in it.
        definitions: RefContext,
        /// The source span the node comes from.
        span: Span,
    },
    /// A numbered display environment; only at the top level.
    Equations(Box<Equations>, Span),
    /// `\mathbin{...}`, `\mathrel{...}`, ...: `body` as an atom of `class`.
    Atom {
        class: AtomClass,
        body: Box<Node>,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\xrightarrow[under]{over}` (amsmath's `\ext@arrow`): `ch` stretched
    /// under and over script-style labels, which get `kerns` mu (whole, as
    /// `\ext@arrow`'s digits) before and
    /// after them (left over, right over, left measure, right measure);
    /// the label under gets `under_kerns` (the same but for mathtools'
    /// harpoon pairs, whose two arrows space their labels differently).
    /// The arrow is at least as wide as `natural` (default `ch`): another
    /// arrow (mathtools' long arrows being as wide as `\longrightarrow`),
    /// or a length (amscd's `\minCDarrowwidth`).
    XArrow {
        ch: char,
        /// Shared: layout keeps the labels it laid out by them.
        over: Option<Rc<Node>>,
        under: Option<Rc<Node>>,
        kerns: [u16; 4],
        under_kerns: [u16; 4],
        natural: Option<ArrowWidth>,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\mathchoice`: one of four bodies by style (display, text, script,
    /// scriptscript).
    Choice(Box<[Node; 4]>, Span),
    /// `\mathchoice{\textstyle X}{X}{X}{X}` with `X` once: mhchem's
    /// fractions (`\mhchemtextchoice`; mhchemParser writes `X` four times,
    /// and a `\pu`'s fractions nest, so its TeX is exponentially long).
    TextChoice(Box<Node>, Span),
    /// `\raise`, `\lower`, `\uproot`, `\leftroot`: `body` moved right by `dx`
    /// and up by `dy` (em), its box moving with it.
    Shift {
        dx: Length,
        dy: Length,
        body: Box<Node>,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\llap`, `\rlap`, mathtools' `\clap` and friends: `body` with no
    /// width, sticking out left, right, or both ways.
    Lap {
        side: LapSide,
        body: Box<Node>,
        /// The source span the node comes from.
        span: Span,
    },
    /// units' `\nicefrac` as nicefrac.sty sets it: `num` and `den` a style
    /// smaller (script in display and text, scriptscript in script and
    /// scriptscript), the numerator raised so that its top is a full-size
    /// `M`'s, with a slash between them `\mkern-2mu` and `\mkern-1mu` from
    /// them. Each part is parsed once and set in the style chosen when the
    /// fraction is laid out (nicefrac.sty's `\mathchoice`).
    NiceFrac {
        num: Box<Node>,
        den: Box<Node>,
        /// The source span the node comes from.
        span: Span,
    },
    /// mathtools' `\cramped`: `body` in `level` (the current style if
    /// `None`), cramped. An Ord atom.
    Cramped {
        level: Option<Style>,
        body: Box<Node>,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\fbox`, `\boxed`, `\framebox`, `\makebox`: `body` padded by `padding`
    /// and framed by rules `rule` thick (none if 0), optionally `width` wide
    /// with the body aligned in it.
    Frame {
        body: Box<Node>,
        /// LaTeX's \fboxsep and \fboxrule (absolute), or `\bbox`'s padding
        /// and border.
        padding: Length,
        rule: Length,
        width: Option<Length>,
        align: ColumnAlign,
        /// `\colorbox`: the color behind it, inside the rules.
        background: Option<Color>,
        /// `\fcolorbox`: the rules' color.
        rule_color: Option<Color>,
        /// `\bbox`'s dashed or dotted border is dashed.
        rule_style: LineStyle,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\color`: the rest of the group in the color (`None`: back to the
    /// host's, where a `\mathchoice` branch that set one ends). Not an
    /// atom: like TeX's color specials, it takes no part in spacing.
    ColorSwitch(Option<Color>, Span),
    /// `\textcolor`: `body` in `color`, an Ord atom as LaTeX's
    /// `{\color{..}..}` group is.
    Colored {
        color: Color,
        body: Box<Node>,
        /// The source span the node comes from.
        span: Span,
    },
    /// html's `\style`: `body` with a style on the node itself, where
    /// MathJax puts its `style` attribute: drawn in `color`, on
    /// `background`, in a border `rule` thick, and otherwise the body: of
    /// its class, its scripts and limits placed as on it
    /// ([`Node::unstyled`]).
    Styled {
        body: Box<Node>,
        color: Option<Color>,
        background: Option<Color>,
        rule: Length,
        rule_color: Option<Color>,
        rule_style: LineStyle,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\rule`, `\Rule`, `\Space`: a box of the given size, filled if
    /// `visible`.
    Rule {
        width: Length,
        height: Length,
        depth: Length,
        /// How far the box is raised (`\rule[<raise>]`).
        raise: Length,
        visible: bool,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\sideset{_a^b}{_c^d}\sum`: scripts before and after an operator.
    SideSet(Box<SideSet>, Span),
    /// `\cancel`, `\bcancel`, `\xcancel` (`to: None`) and `\cancelto`:
    /// `body` struck out as cancel.sty strikes it, with lines `thickness`
    /// thick (cancel.sty's `\thinlines`, 0.4pt, if `None`); `\cancelto`
    /// draws an arrow with `to` at its head. An Ord atom.
    Cancel {
        strike: Strike,
        body: Box<Node>,
        to: Option<Box<Node>>,
        thickness: Option<Length>,
        /// The source span the node comes from.
        span: Span,
    },
    /// MathJax's `\enclose` (MathML's `menclose`).
    Enclose(Box<Enclose>, Span),
    /// mathtools' `\overbracket` (`over`) and `\underbracket`: `body` in
    /// display style with a square bracket over or under it, its line
    /// `thickness` thick and its ends `height` long, `gap` away.
    Bracket {
        body: Box<Node>,
        over: bool,
        thickness: Length,
        height: Length,
        /// The source span the node comes from.
        span: Span,
    },
    /// mathtools' `\xmathstrut[down]{up}`: a phantom `(` of the style,
    /// its height and depth increased by `up` and `down` times its total
    /// height.
    XMathStrut {
        up: f32,
        down: f32,
        /// The source span the node comes from.
        span: Span,
    },
    /// mathtools' `\prescript` scripts `[sup, sub]`, each measured once and
    /// the narrower aligned right to the wider, on an `\mathopen` of no
    /// width as tall as the atom after it in the list (its `\vphantom`,
    /// taken from that atom's box rather than set again).
    PreScripts(Box<[Node; 2]>, Span),
    /// mathtools' `\adjustlimits{op}_{limit}{op}_{limit}`: two operators
    /// whose lower limits share a baseline. Shared, so that its layout in
    /// a style is made once however often it is measured.
    AdjustLimits(Rc<AdjustedLimits>, Span),
    /// amsmath's `\hdotsfor[spread]{columns}` (`\hdots@for`): dots across
    /// `columns` columns of the array row it starts a cell of, the cell
    /// spanning them (`\multicolumn{columns}c`); the columns after the
    /// first are empty cells of the row. The dots are amsmath's
    /// `\xleaders\hbox{$\mkern a.\mkern a$}\hfill` with `a` `spread`
    /// times `\dotsspace@` (1.5mu), from `a` before the cell to `a` after
    /// it, ahead of what follows them in the cell. Outside an array's cell
    /// it is empty.
    DotsFor {
        columns: u32,
        spread: f32,
        /// The source span the node comes from.
        span: Span,
    },
    /// empheq's `\empheqlbrace` and friends (`open`: a left one), and the
    /// brace of cases.sty's `numcases` (`numcases`): `delim` as tall as the
    /// display beside it, when it is in an [`Array`]'s `sides` (else as
    /// for an empty display). empheq's is `\left delim\mkern-\thinmuskip
    /// \vphantom{display}\right.\kern-\nulldelimiterspace` (mirrored for a
    /// right one), with \delimiterfactor 950 and \delimitershortfall 1pt,
    /// an Inner atom; numcases' is `\hbox to10pt{\hss$\left\lbrace
    /// \vcenter to h{}\,\right.$\hss}`, `h` the display's height and depth
    /// (at least 1.5em), an Ord atom. (MathJax's are stretchy `mo`s:
    /// `EmpheqMethods.EmpheqMO` and `EmpheqDelim`, and the
    /// `\mmlToken{mo}{\U{7B}}` of `CasesMethods.NumCases`.)
    DisplayDelimiter {
        delim: Option<char>,
        open: bool,
        numcases: bool,
        /// The source span the node comes from.
        span: Span,
    },
    /// `\centernot` and MathJax's `\centerOver{base}{over}`: `over`
    /// centered on `base`, adding no width; an atom of class `class`.
    CenterOver {
        base: Box<Node>,
        over: Box<Node>,
        class: AtomClass,
        /// The source span the node comes from.
        span: Span,
    },
    /// bussproofs' `prooftree`: its proofs (one, unless it is badly
    /// specified), each a formula (an axiom) or an [`Node::Inference`],
    /// laid out as bussproofs.sty's `\DisplayProof` sets them. An Ord atom.
    ProofTree(Vec<Node>, Span),
    /// An inference of a bussproofs proof tree (`\UnaryInfC` and
    /// friends): its premises, which are formulas and inferences, over its
    /// line and its conclusion under it, laid out as bussproofs.sty lays it
    /// out. An Ord atom.
    Inference(Box<Inference>, Span),
    /// bussproofs' `\Axiom$left \fCenter right$` (and the `Inf` forms'
    /// conclusions): `[left, center, right]`, the sequent centered, in its
    /// proof tree, where `center` (what `\fCenter` makes) ends. An Ord
    /// atom.
    Sequent(Box<[Node; 3]>, Span),
}

/// An inference of a bussproofs proof tree ([`Node::Inference`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Inference {
    /// The premises, left to right: formulas (axioms, [`Node::Sequent`]s)
    /// and inferences.
    pub premises: Vec<Node>,
    /// The formula inferred.
    pub conclusion: Node,
    /// `\LeftLabel` and `\RightLabel`, beside the line.
    pub left: Option<Node>,
    pub right: Option<Node>,
    /// How the line between premises and conclusion is drawn.
    pub line: ProofLine,
    /// `\rootAtTop`: the conclusion above the line, the premises below.
    pub root_at_top: bool,
}

/// The line of an inference: bussproofs' `\noLine`, `\solidLine`,
/// `\dashedLine`, `\dottedLine` and `\doubleLine`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProofLine {
    None,
    #[default]
    Solid,
    Dashed,
    Dotted,
    Double,
}

impl Node {
    /// The source span the node comes from.
    pub fn span(&self) -> Span {
        match self {
            Node::Symbol { span, .. }
            | Node::Space(.., span)
            | Node::Row(.., span)
            | Node::Scripts { span, .. }
            | Node::Frac { span, .. }
            | Node::Sqrt(.., span)
            | Node::Root { span, .. }
            | Node::Accent { span, .. }
            | Node::Overline(.., span)
            | Node::Underline(.., span)
            | Node::Brace { span, .. }
            | Node::Stack { span, .. }
            | Node::GenFrac(.., span)
            | Node::Phantom { span, .. }
            | Node::HalfPhantom(.., span)
            | Node::Smash { span, .. }
            | Node::Penalty(.., span)
            | Node::Strut { span, .. }
            | Node::Operator { span, .. }
            | Node::Delimited { span, .. }
            | Node::Middle(.., span)
            | Node::StyleSwitch(.., span)
            | Node::SizeSwitch(.., span)
            | Node::NonScript { span, .. }
            | Node::Kern(.., span)
            | Node::Discretionary { span, .. }
            | Node::VBox { span, .. }
            | Node::IndentAlign { span, .. }
            | Node::ParBox { span, .. }
            | Node::Array(.., span)
            | Node::SizedDelimiter { span, .. }
            | Node::Text { span, .. }
            | Node::Ref { span, .. }
            | Node::Equations(.., span)
            | Node::Atom { span, .. }
            | Node::XArrow { span, .. }
            | Node::Choice(.., span)
            | Node::TextChoice(.., span)
            | Node::Shift { span, .. }
            | Node::Lap { span, .. }
            | Node::Cramped { span, .. }
            | Node::NiceFrac { span, .. }
            | Node::Frame { span, .. }
            | Node::Styled { span, .. }
            | Node::ColorSwitch(.., span)
            | Node::Colored { span, .. }
            | Node::Rule { span, .. }
            | Node::SideSet(.., span)
            | Node::Cancel { span, .. }
            | Node::Enclose(.., span)
            | Node::Bracket { span, .. }
            | Node::XMathStrut { span, .. }
            | Node::PreScripts(.., span)
            | Node::AdjustLimits(.., span)
            | Node::CenterOver { span, .. }
            | Node::DisplayDelimiter { span, .. }
            | Node::ProofTree(.., span)
            | Node::Inference(.., span)
            | Node::Sequent(.., span)
            | Node::DotsFor { span, .. } => *span,
        }
    }

    /// The node's span, to set it.
    pub fn span_mut(&mut self) -> &mut Span {
        match self {
            Node::Symbol { span, .. }
            | Node::Space(.., span)
            | Node::Row(.., span)
            | Node::Scripts { span, .. }
            | Node::Frac { span, .. }
            | Node::Sqrt(.., span)
            | Node::Root { span, .. }
            | Node::Accent { span, .. }
            | Node::Overline(.., span)
            | Node::Underline(.., span)
            | Node::Brace { span, .. }
            | Node::Stack { span, .. }
            | Node::GenFrac(.., span)
            | Node::Phantom { span, .. }
            | Node::HalfPhantom(.., span)
            | Node::Smash { span, .. }
            | Node::Penalty(.., span)
            | Node::Strut { span, .. }
            | Node::Operator { span, .. }
            | Node::Delimited { span, .. }
            | Node::Middle(.., span)
            | Node::StyleSwitch(.., span)
            | Node::SizeSwitch(.., span)
            | Node::NonScript { span, .. }
            | Node::Kern(.., span)
            | Node::Discretionary { span, .. }
            | Node::VBox { span, .. }
            | Node::IndentAlign { span, .. }
            | Node::ParBox { span, .. }
            | Node::Array(.., span)
            | Node::SizedDelimiter { span, .. }
            | Node::Text { span, .. }
            | Node::Ref { span, .. }
            | Node::Equations(.., span)
            | Node::Atom { span, .. }
            | Node::XArrow { span, .. }
            | Node::Choice(.., span)
            | Node::TextChoice(.., span)
            | Node::Shift { span, .. }
            | Node::Lap { span, .. }
            | Node::Cramped { span, .. }
            | Node::NiceFrac { span, .. }
            | Node::Frame { span, .. }
            | Node::Styled { span, .. }
            | Node::ColorSwitch(.., span)
            | Node::Colored { span, .. }
            | Node::Rule { span, .. }
            | Node::SideSet(.., span)
            | Node::Cancel { span, .. }
            | Node::Enclose(.., span)
            | Node::Bracket { span, .. }
            | Node::XMathStrut { span, .. }
            | Node::PreScripts(.., span)
            | Node::AdjustLimits(.., span)
            | Node::CenterOver { span, .. }
            | Node::DisplayDelimiter { span, .. }
            | Node::ProofTree(.., span)
            | Node::Inference(.., span)
            | Node::Sequent(.., span)
            | Node::DotsFor { span, .. } => span,
        }
    }
}

/// mathtools' `\adjustlimits{op}_{limit}{op}_{limit}`, and what follows it
/// that belongs to its second operator, `\mathop{op}\limits_{limit}`.
#[derive(Debug, Clone, PartialEq)]
pub struct AdjustedLimits {
    /// The operators and their lower limits: `[op, limit, op, limit]`.
    pub parts: [Node; 4],
    /// A superscript after it.
    pub sup: Option<Node>,
    /// `\limits` (as mathtools sets it) or `\nolimits` after it.
    pub limits: Limits,
}

/// `\enclose{notations}[attributes]{body}`: `body` with MathJax's
/// notations drawn around it, each widening the box as it needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Enclose {
    /// The notations, those another one makes redundant removed, as
    /// MathJax removes them.
    pub notations: Vec<Notation>,
    pub body: Node,
    /// `data-padding`: the space between the body and the notations
    /// (MathJax's 0.2em if `None`).
    pub padding: Option<Length>,
    /// `data-thickness`: the lines' thickness (MathJax's 0.067em if
    /// `None`).
    pub thickness: Option<Length>,
    /// `data-arrowhead`: the arrowheads' length back from the tip, half
    /// width and the depth of their notch, in thicknesses (MathJax's 4, 2
    /// and 1).
    pub arrowhead: [f32; 3],
}

/// A notation of [`Enclose`], named as MathML names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notation {
    Top,
    Right,
    Bottom,
    Left,
    /// Top and right.
    Actuarial,
    /// Bottom and right.
    Madruwb,
    UpDiagonalStrike,
    DownDiagonalStrike,
    HorizontalStrike,
    VerticalStrike,
    Box,
    RoundedBox,
    Circle,
    PhasorAngle,
    LongDiv,
    /// The body under a radical sign.
    Radical,
    UpArrow,
    DownArrow,
    LeftArrow,
    RightArrow,
    UpDownArrow,
    LeftRightArrow,
    /// Northeast, as MathML 2 had it.
    UpDiagonalArrow,
    NorthEastArrow,
    SouthEastArrow,
    NorthWestArrow,
    SouthWestArrow,
    NorthEastSouthWestArrow,
    NorthWestSouthEastArrow,
}

impl Notation {
    /// The notation MathML calls `name`.
    pub fn from_name(name: &str) -> Option<Notation> {
        use Notation::*;
        Some(match name {
            "top" => Top,
            "right" => Right,
            "bottom" => Bottom,
            "left" => Left,
            "actuarial" => Actuarial,
            "madruwb" => Madruwb,
            "updiagonalstrike" => UpDiagonalStrike,
            "downdiagonalstrike" => DownDiagonalStrike,
            "horizontalstrike" => HorizontalStrike,
            "verticalstrike" => VerticalStrike,
            "box" => Box,
            "roundedbox" => RoundedBox,
            "circle" => Circle,
            "phasorangle" => PhasorAngle,
            "longdiv" => LongDiv,
            "radical" => Radical,
            "uparrow" => UpArrow,
            "downarrow" => DownArrow,
            "leftarrow" => LeftArrow,
            "rightarrow" => RightArrow,
            "updownarrow" => UpDownArrow,
            "leftrightarrow" => LeftRightArrow,
            "updiagonalarrow" => UpDiagonalArrow,
            "northeastarrow" => NorthEastArrow,
            "southeastarrow" => SouthEastArrow,
            "northwestarrow" => NorthWestArrow,
            "southwestarrow" => SouthWestArrow,
            "northeastsouthwestarrow" => NorthEastSouthWestArrow,
            "northwestsoutheastarrow" => NorthWestSouthEastArrow,
            _ => return None,
        })
    }

    /// The notations this one makes redundant (MathJax's `remove`).
    pub fn removes(self) -> &'static [Notation] {
        use Notation::*;
        match self {
            Actuarial => &[Top, Right],
            Madruwb => &[Bottom, Right],
            Box => &[Left, Right, Top, Bottom],
            PhasorAngle => &[Bottom],
            UpArrow | DownArrow => &[VerticalStrike],
            LeftArrow | RightArrow => &[HorizontalStrike],
            UpDownArrow => &[VerticalStrike, UpArrow, DownArrow],
            LeftRightArrow => &[HorizontalStrike, LeftArrow, RightArrow],
            UpDiagonalArrow => &[UpDiagonalStrike, NorthEastArrow],
            NorthEastArrow => &[UpDiagonalStrike, UpDiagonalArrow],
            SouthEastArrow => &[DownDiagonalStrike],
            NorthWestArrow => &[DownDiagonalStrike],
            SouthWestArrow => &[UpDiagonalStrike],
            NorthEastSouthWestArrow => &[
                UpDiagonalStrike,
                NorthEastArrow,
                UpDiagonalArrow,
                SouthWestArrow,
            ],
            NorthWestSouthEastArrow => &[DownDiagonalStrike, NorthWestArrow, SouthEastArrow],
            _ => &[],
        }
    }
}

/// How wide a [`Node::XArrow`] is at least.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArrowWidth {
    /// As wide as this arrow's glyph.
    Glyph(char),
    /// This long.
    Length(Length),
}

/// Which way a [`Node::Lap`] sticks out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LapSide {
    /// `\llap`: to the left, ending where it stands.
    Left,
    /// `\rlap`: to the right, starting where it stands.
    Right,
    /// `\clap`: centered where it stands.
    Center,
}

/// The lines of [`Node::Cancel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strike {
    /// `\cancel`, `\cancelto`: from bottom left to top right.
    Up,
    /// `\bcancel`: from top left to bottom right.
    Down,
    /// `\xcancel`: both.
    Cross,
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
    /// The node a style is on (html's `\style`, [`Node::Styled`]): what it
    /// is as far as spacing, scripts and limits go.
    pub fn unstyled(&self) -> &Node {
        let mut node = self;
        while let Node::Styled { body, .. } = node {
            node = body;
        }
        node
    }

    /// [`Node::unstyled`], to change.
    pub fn unstyled_mut(&mut self) -> &mut Node {
        let mut node = self;
        while let Node::Styled { body, .. } = node {
            node = body;
        }
        node
    }

    pub fn class(&self) -> Option<AtomClass> {
        // A node that takes its class from a node in it (its body, its
        // base) passes it on: in a loop, as such nodes nest as deep as a
        // formula does.
        let mut node = self;
        let mut enclosed = false;
        let class = loop {
            node = match node {
                Node::IndentAlign { body, .. } | Node::Styled { body, .. } => body,
                Node::Scripts { base, .. } => base,
                // MathJax's menclose takes its body's class: that of a
                // single atom in its braces (MathJax reads them as the
                // argument's delimiters, not as a group), else Ord.
                Node::Enclose(e, _) => {
                    enclosed = true;
                    match &e.body {
                        Node::Row(items, _) if items.len() == 1 => &items[0],
                        body => body,
                    }
                }
                node => break node.own_class(),
            };
        };
        if enclosed {
            class.or(Some(AtomClass::Ord))
        } else {
            class
        }
    }

    /// The class of a node that does not take it from a node in it.
    fn own_class(&self) -> Option<AtomClass> {
        match self {
            Node::Symbol { class, .. } | Node::SizedDelimiter { class, .. } => Some(*class),
            Node::Space(_, _)
            | Node::Kern(_, _)
            | Node::Middle(_, _)
            | Node::StyleSwitch(_, _)
            | Node::SizeSwitch(_, _)
            | Node::ColorSwitch(_, _)
            | Node::NonScript { .. }
            | Node::Discretionary { .. }
            | Node::DotsFor { .. }
            | Node::Penalty(_, _) => None,
            Node::DisplayDelimiter { numcases, .. } => Some(if *numcases {
                AtomClass::Ord
            } else {
                AtomClass::Inner
            }),
            Node::VBox { .. } | Node::ParBox { .. } => Some(AtomClass::Ord),
            Node::IndentAlign { .. }
            | Node::Scripts { .. }
            | Node::Styled { .. }
            | Node::Enclose(..) => unreachable!("passed on by `class`"),
            Node::Operator { .. } | Node::SideSet(_, _) | Node::AdjustLimits(_, _) => {
                Some(AtomClass::Op)
            }
            Node::PreScripts(_, _) => Some(AtomClass::Open),
            Node::Brace { limits, .. } => Some(if *limits {
                AtomClass::Op
            } else {
                AtomClass::Ord
            }),
            Node::XArrow { .. } => Some(AtomClass::Rel),
            Node::Choice(_, _) | Node::TextChoice(_, _) => None,
            Node::Shift { .. }
            | Node::Lap { .. }
            | Node::Cramped { .. }
            | Node::NiceFrac { .. }
            | Node::Bracket { .. }
            | Node::XMathStrut { .. }
            | Node::Frame { .. }
            | Node::Cancel { .. }
            | Node::Rule { .. }
            | Node::ProofTree(_, _)
            | Node::Inference(_, _)
            | Node::Sequent(_, _)
            | Node::Colored { .. } => Some(AtomClass::Ord),
            Node::Stack { class, .. }
            | Node::Atom { class, .. }
            | Node::CenterOver { class, .. } => Some(*class),
            Node::Root { .. }
            | Node::Phantom { .. }
            | Node::HalfPhantom(_, _)
            | Node::Smash { .. }
            | Node::Strut { .. }
            | Node::Accent { .. }
            | Node::Overline(_, _)
            | Node::Underline(_, _) => Some(AtomClass::Ord),
            // A fraction noad is an Inner atom (tex.web §761), but LaTeX's
            // and amsmath's fractions (`\frac`, `\binom`, `\genfrac`) are
            // in braces, and `\over` and its kin take the whole group they
            // are in: a fraction next to other atoms is always an Ord one.
            Node::Frac { .. } | Node::GenFrac(_, _) => Some(AtomClass::Ord),
            Node::Delimited { .. } => Some(AtomClass::Inner),
            // In TeX a braced group is an Ord atom, and so is a radical.
            Node::Row(_, _) | Node::Sqrt(_, _) | Node::Array(_, _) => Some(AtomClass::Ord),
            Node::Text { .. } | Node::Ref { .. } | Node::Equations(_, _) => Some(AtomClass::Ord),
        }
    }
}

impl Node {
    /// Calls `f` on each node directly in this one (in its fields, its
    /// array's cells, the math in its text). Children shared with another
    /// node (an `Rc` held twice) are skipped.
    pub fn for_each_child_mut<'a>(&'a mut self, f: &mut dyn FnMut(&'a mut Node)) {
        fn text<'a>(t: &'a mut Text, f: &mut dyn FnMut(&'a mut Node)) {
            for part in &mut t.parts {
                if let TextPiece::Math(n) = part {
                    f(n);
                }
            }
        }
        match self {
            Node::Symbol { .. }
            | Node::Space(..)
            | Node::Penalty(..)
            | Node::Strut { .. }
            | Node::Operator { .. }
            | Node::Middle(..)
            | Node::StyleSwitch(..)
            | Node::SizeSwitch(..)
            | Node::NonScript { .. }
            | Node::Kern(..)
            | Node::SizedDelimiter { .. }
            | Node::ColorSwitch(..)
            | Node::Rule { .. }
            | Node::DotsFor { .. }
            | Node::DisplayDelimiter { .. }
            | Node::XMathStrut { .. } => {}
            Node::Row(nodes, _) | Node::Delimited { body: nodes, .. } => {
                nodes.iter_mut().for_each(f)
            }
            Node::Scripts { base, sup, sub, .. } => {
                f(base);
                sup.iter_mut().chain(sub.iter_mut()).for_each(|n| f(n));
            }
            Node::Frac { num, den, .. } => {
                f(num);
                f(den);
            }
            Node::Root {
                degree, radicand, ..
            } => {
                f(degree);
                f(radicand);
            }
            Node::Sqrt(body, _)
            | Node::Overline(body, _)
            | Node::Underline(body, _)
            | Node::HalfPhantom(body, _)
            | Node::Accent { body, .. }
            | Node::Brace { body, .. }
            | Node::Phantom { body, .. }
            | Node::Smash { body, .. }
            | Node::Discretionary {
                pre_break: body, ..
            }
            | Node::VBox { body, .. }
            | Node::IndentAlign { body, .. }
            | Node::Atom { body, .. }
            | Node::Shift { body, .. }
            | Node::Lap { body, .. }
            | Node::Cramped { body, .. }
            | Node::Frame { body, .. }
            | Node::Colored { body, .. }
            | Node::Styled { body, .. }
            | Node::Bracket { body, .. } => f(body),
            Node::Stack {
                base, over, under, ..
            } => {
                f(base);
                over.iter_mut().chain(under.iter_mut()).for_each(|n| f(n));
            }
            Node::CenterOver { base, over, .. } => {
                f(base);
                f(over);
            }
            Node::Cancel { body, to, .. } => {
                f(body);
                to.iter_mut().for_each(|n| f(n));
            }
            Node::GenFrac(g, _) => {
                f(&mut g.num);
                f(&mut g.den);
            }
            Node::ParBox { text: texts, .. } => texts.iter_mut().for_each(|t| text(t, f)),
            Node::Text { text: t, .. } => text(t, f),
            Node::Ref { eq, .. } => {
                if let Some(form) = eq {
                    text(&mut form.left, f);
                    text(&mut form.right, f);
                }
            }
            Node::Array(array, _) => {
                array.rows.iter_mut().flatten().for_each(&mut *f);
                if let Some(sides) = &mut array.sides {
                    sides.iter_mut().for_each(f);
                }
            }
            Node::Equations(eq, _) => {
                eq.body.iter_mut().for_each(&mut *f);
                for spec in &mut eq.tags {
                    if let Some((t, _)) = &mut spec.tag {
                        text(t, f);
                    }
                }
                for form in &mut eq.tag_forms {
                    text(&mut form.left, f);
                    text(&mut form.right, f);
                }
            }
            Node::XArrow { over, under, .. } => {
                for label in over.iter_mut().chain(under.iter_mut()) {
                    if let Some(n) = Rc::get_mut(label) {
                        f(n);
                    }
                }
            }
            Node::Choice(nodes, _) => nodes.iter_mut().for_each(f),
            Node::TextChoice(node, _) => f(node),
            Node::NiceFrac { num, den, .. } => {
                f(num);
                f(den);
            }
            Node::PreScripts(nodes, _) => nodes.iter_mut().for_each(f),
            Node::SideSet(side, _) => {
                let SideSet {
                    base,
                    pre_sub,
                    pre_sup,
                    post_sub,
                    post_sup,
                } = &mut **side;
                f(base);
                for n in [pre_sub, pre_sup, post_sub, post_sup].into_iter().flatten() {
                    f(n);
                }
            }
            Node::Enclose(e, _) => f(&mut e.body),
            Node::Inference(inference, _) => {
                let Inference {
                    premises,
                    conclusion,
                    left,
                    right,
                    ..
                } = &mut **inference;
                premises.iter_mut().for_each(&mut *f);
                f(conclusion);
                left.iter_mut().chain(right.iter_mut()).for_each(f);
            }
            Node::Sequent(parts, _) => parts.iter_mut().for_each(f),
            Node::ProofTree(proofs, _) => proofs.iter_mut().for_each(f),
            Node::AdjustLimits(limits, _) => {
                if let Some(l) = Rc::get_mut(limits) {
                    l.parts.iter_mut().for_each(&mut *f);
                    l.sup.iter_mut().for_each(f);
                }
            }
        }
    }

    /// [`Node::for_each_child_mut`], to read: the same nodes in the same
    /// order, but none shared through an `Rc` (an `Rc` the node holds alone
    /// is reached by [`Node::for_each_child_mut`]; see [`Clone for
    /// Node`](#impl-Clone-for-Node)).
    pub fn for_each_child<'a>(&'a self, f: &mut dyn FnMut(&'a Node)) {
        fn text<'a>(t: &'a Text, f: &mut dyn FnMut(&'a Node)) {
            for part in &t.parts {
                if let TextPiece::Math(n) = part {
                    f(n);
                }
            }
        }
        match self {
            Node::Symbol { .. }
            | Node::Space(..)
            | Node::Penalty(..)
            | Node::Strut { .. }
            | Node::Operator { .. }
            | Node::Middle(..)
            | Node::StyleSwitch(..)
            | Node::SizeSwitch(..)
            | Node::NonScript { .. }
            | Node::Kern(..)
            | Node::SizedDelimiter { .. }
            | Node::ColorSwitch(..)
            | Node::Rule { .. }
            | Node::DotsFor { .. }
            | Node::DisplayDelimiter { .. }
            | Node::XMathStrut { .. } => {}
            Node::Row(nodes, _) | Node::Delimited { body: nodes, .. } => nodes.iter().for_each(f),
            Node::Scripts { base, sup, sub, .. } => {
                f(base);
                sup.iter().chain(sub.iter()).for_each(|n| f(n));
            }
            Node::Frac { num, den, .. } => {
                f(num);
                f(den);
            }
            Node::Root {
                degree, radicand, ..
            } => {
                f(degree);
                f(radicand);
            }
            Node::Sqrt(body, _)
            | Node::Overline(body, _)
            | Node::Underline(body, _)
            | Node::HalfPhantom(body, _)
            | Node::Accent { body, .. }
            | Node::Brace { body, .. }
            | Node::Phantom { body, .. }
            | Node::Smash { body, .. }
            | Node::Discretionary {
                pre_break: body, ..
            }
            | Node::VBox { body, .. }
            | Node::IndentAlign { body, .. }
            | Node::Atom { body, .. }
            | Node::Shift { body, .. }
            | Node::Lap { body, .. }
            | Node::Cramped { body, .. }
            | Node::Frame { body, .. }
            | Node::Colored { body, .. }
            | Node::Styled { body, .. }
            | Node::Bracket { body, .. } => f(body),
            Node::Stack {
                base, over, under, ..
            } => {
                f(base);
                over.iter().chain(under.iter()).for_each(|n| f(n));
            }
            Node::CenterOver { base, over, .. } => {
                f(base);
                f(over);
            }
            Node::Cancel { body, to, .. } => {
                f(body);
                to.iter().for_each(|n| f(n));
            }
            Node::GenFrac(g, _) => {
                f(&g.num);
                f(&g.den);
            }
            Node::ParBox { text: texts, .. } => texts.iter().for_each(|t| text(t, f)),
            Node::Text { text: t, .. } => text(t, f),
            Node::Ref { eq, .. } => {
                if let Some(form) = eq {
                    text(&form.left, f);
                    text(&form.right, f);
                }
            }
            Node::Array(array, _) => {
                array.rows.iter().flatten().for_each(&mut *f);
                if let Some(sides) = &array.sides {
                    sides.iter().for_each(f);
                }
            }
            Node::Equations(eq, _) => {
                eq.body.iter().for_each(&mut *f);
                for spec in &eq.tags {
                    if let Some((t, _)) = &spec.tag {
                        text(t, f);
                    }
                }
                for form in &eq.tag_forms {
                    text(&form.left, f);
                    text(&form.right, f);
                }
            }
            // Shared, with an `Rc`.
            Node::XArrow { .. } => {}
            Node::Choice(nodes, _) => nodes.iter().for_each(f),
            Node::TextChoice(node, _) => f(node),
            Node::NiceFrac { num, den, .. } => {
                f(num);
                f(den);
            }
            Node::PreScripts(nodes, _) => nodes.iter().for_each(f),
            Node::SideSet(side, _) => {
                let SideSet {
                    base,
                    pre_sub,
                    pre_sup,
                    post_sub,
                    post_sup,
                } = &**side;
                f(base);
                for n in [pre_sub, pre_sup, post_sub, post_sup].into_iter().flatten() {
                    f(n);
                }
            }
            Node::Enclose(e, _) => f(&e.body),
            Node::Inference(inference, _) => {
                let Inference {
                    premises,
                    conclusion,
                    left,
                    right,
                    ..
                } = &**inference;
                premises.iter().for_each(&mut *f);
                f(conclusion);
                left.iter().chain(right.iter()).for_each(f);
            }
            Node::Sequent(parts, _) => parts.iter().for_each(f),
            Node::ProofTree(proofs, _) => proofs.iter().for_each(f),
            Node::AdjustLimits(..) => {}
        }
    }

    /// Makes every node's span cover the nodes in it (`x^2`'s scripts are
    /// made at the `^`), and gives a node made from nothing typed the span
    /// of the node it is in.
    ///
    /// A walk over the tree with a stack of its own, in two passes over the
    /// nodes in the same order (one that reaches a node before the nodes in
    /// it): the first reads each node's span and the node it is in, from
    /// which the spans covering the nodes in each are found from the last
    /// node back; the second sets them.
    pub(crate) fn fill_spans(&mut self) {
        // Each node's span and the index of the node it is in.
        let mut nodes: Vec<(Span, usize)> = Vec::new();
        let mut pending: Vec<(&mut Node, usize)> = vec![(self, usize::MAX)];
        while let Some((node, outer)) = pending.pop() {
            let index = nodes.len();
            nodes.push((node.span(), outer));
            node.for_each_child_mut(&mut |child| pending.push((child, index)));
        }
        // The nodes in a node come after it: from the last node back, each
        // node's span is whole when it is reached.
        for index in (1..nodes.len()).rev() {
            let (span, outer) = nodes[index];
            let whole = nodes[outer].0.union(span);
            nodes[outer].0 = whole;
        }
        let mut spans = nodes.into_iter().map(|(span, _)| span);
        let mut pending: Vec<(&mut Node, Span)> = vec![(self, Span::NONE)];
        while let Some((node, outer)) = pending.pop() {
            let mut span = spans.next().expect("the same nodes");
            if span.is_none() {
                span = outer;
            }
            *node.span_mut() = span;
            node.for_each_child_mut(&mut |child| pending.push((child, span)));
        }
    }
}

/// A copy of a node, made with a stack of its own (a derived `clone`
/// recurses once per level of nesting): the node with the nodes in it left
/// empty ([`Node::bare`]), then each of those the same way, in place. The
/// nodes held through an `Rc` are shared, as a derived `clone` shares them.
impl Clone for Node {
    fn clone(&self) -> Node {
        let mut copy = self.bare();
        // (Allocated only for a node with nodes in it.)
        let mut pending: Vec<(&Node, &mut Node)> = Vec::new();
        let mut from = Vec::new();
        let mut next = Some((self, &mut copy));
        while let Some((node, to)) = next.take().or_else(|| pending.pop()) {
            node.for_each_owned(&mut |child| from.push(child));
            let mut from = from.drain(..);
            // The copy holds the same nodes in the same places, and shares
            // the `Rc`s, which `for_each_owned_mut` skips as
            // `for_each_owned` does.
            to.for_each_owned_mut(&mut |child| {
                let node = from.next().expect("the copy has the node's nodes");
                *child = node.bare();
                pending.push((node, child));
            });
        }
        copy
    }
}

impl Node {
    /// [`Node::for_each_child`] and an operator's body.
    fn for_each_owned<'a>(&'a self, f: &mut dyn FnMut(&'a Node)) {
        match self {
            Node::Operator {
                op: Operator::Body(body),
                ..
            } => f(body),
            node => node.for_each_child(f),
        }
    }

    /// [`Node::for_each_child_mut`] and an operator's body.
    fn for_each_owned_mut<'a>(&'a mut self, f: &mut dyn FnMut(&'a mut Node)) {
        match self {
            Node::Operator {
                op: Operator::Body(body),
                ..
            } => f(body),
            node => node.for_each_child_mut(f),
        }
    }

    /// A copy of the node with each node [`Node::for_each_owned`] reaches
    /// in it empty (the copy has them in the same places, for
    /// [`Node::clone`] to fill).
    fn bare(&self) -> Node {
        fn empty(_: &Node) -> Node {
            Node::empty()
        }
        fn boxed(_: &Node) -> Box<Node> {
            Box::new(Node::empty())
        }
        fn all(nodes: &[Node]) -> Vec<Node> {
            nodes.iter().map(empty).collect()
        }
        fn text(t: &Text) -> Text {
            Text {
                source: t.source.clone(),
                parts: t
                    .parts
                    .iter()
                    .map(|part| match part {
                        TextPiece::Plain(p) => TextPiece::Plain(p.clone()),
                        TextPiece::Math(_) => TextPiece::Math(Node::empty()),
                    })
                    .collect(),
            }
        }
        fn form(f: &TagForm) -> TagForm {
            TagForm {
                left: text(&f.left),
                right: text(&f.right),
                format: f.format.clone(),
            }
        }
        match self {
            Node::Symbol { ch, class, span } => Node::Symbol {
                ch: *ch,
                class: *class,
                span: *span,
            },
            Node::Space(em, span) => Node::Space(*em, *span),
            Node::Row(nodes, span) => Node::Row(all(nodes), *span),
            Node::Scripts { sup, sub, span, .. } => Node::Scripts {
                base: Box::new(Node::empty()),
                sup: sup.as_deref().map(boxed),
                sub: sub.as_deref().map(boxed),
                span: *span,
            },
            Node::Frac { span, .. } => Node::Frac {
                num: Box::new(Node::empty()),
                den: Box::new(Node::empty()),
                span: *span,
            },
            Node::Sqrt(_, span) => Node::Sqrt(Box::new(Node::empty()), *span),
            Node::Root { span, .. } => Node::Root {
                degree: Box::new(Node::empty()),
                radicand: Box::new(Node::empty()),
                span: *span,
            },
            Node::Accent {
                accent,
                stretchy,
                span,
                ..
            } => Node::Accent {
                accent: *accent,
                body: Box::new(Node::empty()),
                stretchy: *stretchy,
                span: *span,
            },
            Node::Overline(_, span) => Node::Overline(Box::new(Node::empty()), *span),
            Node::Underline(_, span) => Node::Underline(Box::new(Node::empty()), *span),
            Node::Brace {
                over,
                ch,
                limits,
                span,
                ..
            } => Node::Brace {
                body: Box::new(Node::empty()),
                over: *over,
                ch: *ch,
                limits: *limits,
                span: *span,
            },
            Node::Stack {
                over,
                under,
                class,
                span,
                ..
            } => Node::Stack {
                base: Box::new(Node::empty()),
                over: over.as_deref().map(boxed),
                under: under.as_deref().map(boxed),
                class: *class,
                span: *span,
            },
            Node::GenFrac(g, span) => Node::GenFrac(
                Box::new(GenFrac {
                    num: Node::empty(),
                    den: Node::empty(),
                    ..**g
                }),
                *span,
            ),
            Node::Phantom { h, v, span, .. } => Node::Phantom {
                body: Box::new(Node::empty()),
                h: *h,
                v: *v,
                span: *span,
            },
            Node::HalfPhantom(_, span) => Node::HalfPhantom(Box::new(Node::empty()), *span),
            Node::Smash {
                top, bottom, span, ..
            } => Node::Smash {
                body: Box::new(Node::empty()),
                top: *top,
                bottom: *bottom,
                span: *span,
            },
            Node::Penalty(p, span) => Node::Penalty(*p, *span),
            Node::Strut {
                height,
                depth,
                span,
            } => Node::Strut {
                height: *height,
                depth: *depth,
                span: *span,
            },
            Node::Operator { op, limits, span } => Node::Operator {
                op: match op {
                    Operator::Large(c) => Operator::Large(*c),
                    Operator::Name(n) => Operator::Name(n.clone()),
                    Operator::Small(c) => Operator::Small(*c),
                    Operator::Body(_) => Operator::Body(Box::new(Node::empty())),
                },
                limits: *limits,
                span: *span,
            },
            Node::Delimited {
                open,
                body,
                close,
                span,
            } => Node::Delimited {
                open: *open,
                body: all(body),
                close: *close,
                span: *span,
            },
            Node::Middle(c, span) => Node::Middle(*c, *span),
            Node::StyleSwitch(style, span) => Node::StyleSwitch(*style, *span),
            Node::SizeSwitch(size, span) => Node::SizeSwitch(*size, *span),
            Node::NonScript { span } => Node::NonScript { span: *span },
            Node::Kern(length, span) => Node::Kern(*length, *span),
            Node::Discretionary { span, .. } => Node::Discretionary {
                pre_break: Box::new(Node::empty()),
                span: *span,
            },
            Node::VBox {
                position,
                width,
                span,
                ..
            } => Node::VBox {
                body: Box::new(Node::empty()),
                position: *position,
                width: *width,
                span: *span,
            },
            Node::IndentAlign {
                aligns,
                shifts,
                span,
                ..
            } => Node::IndentAlign {
                body: Box::new(Node::empty()),
                aligns: *aligns,
                shifts: *shifts,
                span: *span,
            },
            Node::ParBox {
                text: texts,
                width,
                position,
                strut,
                span,
            } => Node::ParBox {
                text: texts.iter().map(text).collect(),
                width: *width,
                position: *position,
                strut: *strut,
                span: *span,
            },
            Node::Array(array, span) => {
                let Array {
                    rows,
                    columns,
                    column_gaps,
                    edge,
                    edge_right,
                    rule_offsets,
                    style,
                    strut,
                    interline,
                    mathstrut,
                    extra_gaps,
                    absolute_gaps,
                    hlines,
                    vlines,
                    position,
                    backgrounds,
                    row_aligns,
                    min_width,
                    intertexts,
                    sides,
                } = &**array;
                Node::Array(
                    Box::new(Array {
                        rows: rows.iter().map(|row| all(row)).collect(),
                        columns: columns.clone(),
                        column_gaps: column_gaps.clone(),
                        edge: *edge,
                        edge_right: *edge_right,
                        rule_offsets: rule_offsets.clone(),
                        style: *style,
                        strut: *strut,
                        interline: *interline,
                        mathstrut: *mathstrut,
                        extra_gaps: extra_gaps.clone(),
                        absolute_gaps: absolute_gaps.clone(),
                        hlines: hlines.clone(),
                        vlines: vlines.clone(),
                        position: *position,
                        backgrounds: backgrounds.clone(),
                        row_aligns: row_aligns.clone(),
                        min_width: *min_width,
                        intertexts: intertexts.clone(),
                        sides: sides
                            .as_ref()
                            .map(|_| Box::new([Node::empty(), Node::empty()])),
                    }),
                    *span,
                )
            }
            Node::SizedDelimiter {
                delim,
                height,
                class,
                span,
            } => Node::SizedDelimiter {
                delim: *delim,
                height: *height,
                class: *class,
                span: *span,
            },
            Node::Text {
                text: t,
                variant,
                span,
            } => Node::Text {
                text: Box::new(text(t)),
                variant: *variant,
                span: *span,
            },
            Node::Ref {
                label,
                eq,
                definitions,
                span,
            } => Node::Ref {
                label: label.clone(),
                eq: eq.as_deref().map(|f| Box::new(form(f))),
                definitions: definitions.clone(),
                span: *span,
            },
            Node::Equations(eq, span) => {
                let Equations {
                    kind,
                    numbered,
                    body,
                    tags,
                    spacing,
                    tags_left,
                    shoves,
                    tag_forms,
                    sub_numbered,
                } = &**eq;
                Node::Equations(
                    Box::new(Equations {
                        kind: *kind,
                        numbered: *numbered,
                        body: all(body),
                        tags: tags
                            .iter()
                            .map(|spec| TagSpec {
                                tag: spec.tag.as_ref().map(|(t, star)| (text(t), *star)),
                                no_tag: spec.no_tag,
                                label: spec.label.clone(),
                                raise: spec.raise,
                            })
                            .collect(),
                        spacing: *spacing,
                        tags_left: *tags_left,
                        shoves: shoves.clone(),
                        tag_forms: tag_forms.iter().map(form).collect(),
                        sub_numbered: *sub_numbered,
                    }),
                    *span,
                )
            }
            Node::Atom { class, span, .. } => Node::Atom {
                class: *class,
                body: Box::new(Node::empty()),
                span: *span,
            },
            Node::XArrow {
                ch,
                over,
                under,
                kerns,
                under_kerns,
                natural,
                span,
            } => Node::XArrow {
                ch: *ch,
                over: over.clone(),
                under: under.clone(),
                kerns: *kerns,
                under_kerns: *under_kerns,
                natural: *natural,
                span: *span,
            },
            Node::Choice(_, span) => Node::Choice(
                Box::new([Node::empty(), Node::empty(), Node::empty(), Node::empty()]),
                *span,
            ),
            Node::TextChoice(_, span) => Node::TextChoice(Box::new(Node::empty()), *span),
            Node::Shift { dx, dy, span, .. } => Node::Shift {
                dx: *dx,
                dy: *dy,
                body: Box::new(Node::empty()),
                span: *span,
            },
            Node::Lap { side, span, .. } => Node::Lap {
                side: *side,
                body: Box::new(Node::empty()),
                span: *span,
            },
            Node::NiceFrac { span, .. } => Node::NiceFrac {
                num: Box::new(Node::empty()),
                den: Box::new(Node::empty()),
                span: *span,
            },
            Node::Cramped { level, span, .. } => Node::Cramped {
                level: *level,
                body: Box::new(Node::empty()),
                span: *span,
            },
            Node::Frame {
                padding,
                rule,
                width,
                align,
                background,
                rule_color,
                rule_style,
                span,
                ..
            } => Node::Frame {
                body: Box::new(Node::empty()),
                padding: *padding,
                rule: *rule,
                width: *width,
                align: *align,
                background: *background,
                rule_color: *rule_color,
                rule_style: *rule_style,
                span: *span,
            },
            Node::ColorSwitch(color, span) => Node::ColorSwitch(*color, *span),
            Node::Colored { color, span, .. } => Node::Colored {
                color: *color,
                body: Box::new(Node::empty()),
                span: *span,
            },
            Node::Styled {
                color,
                background,
                rule,
                rule_color,
                rule_style,
                span,
                ..
            } => Node::Styled {
                body: Box::new(Node::empty()),
                color: *color,
                background: *background,
                rule: *rule,
                rule_color: *rule_color,
                rule_style: *rule_style,
                span: *span,
            },
            Node::Rule {
                width,
                height,
                depth,
                raise,
                visible,
                span,
            } => Node::Rule {
                width: *width,
                height: *height,
                depth: *depth,
                raise: *raise,
                visible: *visible,
                span: *span,
            },
            Node::SideSet(side, span) => Node::SideSet(
                Box::new(SideSet {
                    base: Node::empty(),
                    pre_sub: side.pre_sub.as_ref().map(empty),
                    pre_sup: side.pre_sup.as_ref().map(empty),
                    post_sub: side.post_sub.as_ref().map(empty),
                    post_sup: side.post_sup.as_ref().map(empty),
                }),
                *span,
            ),
            Node::Cancel {
                strike,
                to,
                thickness,
                span,
                ..
            } => Node::Cancel {
                strike: *strike,
                body: Box::new(Node::empty()),
                to: to.as_deref().map(boxed),
                thickness: *thickness,
                span: *span,
            },
            Node::Enclose(e, span) => Node::Enclose(
                Box::new(Enclose {
                    notations: e.notations.clone(),
                    body: Node::empty(),
                    padding: e.padding,
                    thickness: e.thickness,
                    arrowhead: e.arrowhead,
                }),
                *span,
            ),
            Node::Bracket {
                over,
                thickness,
                height,
                span,
                ..
            } => Node::Bracket {
                body: Box::new(Node::empty()),
                over: *over,
                thickness: *thickness,
                height: *height,
                span: *span,
            },
            Node::XMathStrut { up, down, span } => Node::XMathStrut {
                up: *up,
                down: *down,
                span: *span,
            },
            Node::PreScripts(_, span) => {
                Node::PreScripts(Box::new([Node::empty(), Node::empty()]), *span)
            }
            Node::AdjustLimits(limits, span) => Node::AdjustLimits(Rc::clone(limits), *span),
            Node::DotsFor {
                columns,
                spread,
                span,
            } => Node::DotsFor {
                columns: *columns,
                spread: *spread,
                span: *span,
            },
            Node::DisplayDelimiter {
                delim,
                open,
                numcases,
                span,
            } => Node::DisplayDelimiter {
                delim: *delim,
                open: *open,
                numcases: *numcases,
                span: *span,
            },
            Node::CenterOver { class, span, .. } => Node::CenterOver {
                base: Box::new(Node::empty()),
                over: Box::new(Node::empty()),
                class: *class,
                span: *span,
            },
            Node::ProofTree(proofs, span) => Node::ProofTree(all(proofs), *span),
            Node::Inference(inference, span) => Node::Inference(
                Box::new(Inference {
                    premises: all(&inference.premises),
                    conclusion: Node::empty(),
                    left: inference.left.as_ref().map(empty),
                    right: inference.right.as_ref().map(empty),
                    line: inference.line,
                    root_at_top: inference.root_at_top,
                }),
                *span,
            ),
            Node::Sequent(_, span) => Node::Sequent(
                Box::new([Node::empty(), Node::empty(), Node::empty()]),
                *span,
            ),
        }
    }
}

impl Node {
    /// A node with nothing in it, which owns no memory: what a child is
    /// replaced with when it is moved out of a node dropped.
    const fn empty() -> Node {
        Node::Row(Vec::new(), Span::NONE)
    }

    /// Whether the node has no nodes in it.
    fn is_leaf(&self) -> bool {
        match self {
            Node::Symbol { .. }
            | Node::Space(..)
            | Node::Penalty(..)
            | Node::Strut { .. }
            | Node::Middle(..)
            | Node::StyleSwitch(..)
            | Node::SizeSwitch(..)
            | Node::NonScript { .. }
            | Node::Kern(..)
            | Node::SizedDelimiter { .. }
            | Node::ColorSwitch(..)
            | Node::Rule { .. }
            | Node::DotsFor { .. }
            | Node::DisplayDelimiter { .. }
            | Node::XMathStrut { .. } => true,
            Node::Operator { op, .. } => !matches!(op, Operator::Body(_)),
            Node::Row(nodes, _) => nodes.is_empty(),
            _ => false,
        }
    }

    /// Moves the nodes in this one that have nodes in them to `out`,
    /// leaving [`Node::empty`] in their place, and drops the others.
    /// Children shared with another node (an `Rc` held twice) stay: the
    /// other holder keeps them.
    fn take_children(&mut self, out: &mut Vec<Node>) {
        let mut take = |child: &mut Node| {
            if !child.is_leaf() {
                out.push(std::mem::replace(child, Node::empty()));
            }
        };
        match self {
            Node::Row(nodes, _) | Node::Delimited { body: nodes, .. } => {
                nodes.drain(..).for_each(|mut n| take(&mut n));
            }
            Node::Array(array, _) => {
                array
                    .rows
                    .drain(..)
                    .flatten()
                    .for_each(|mut n| take(&mut n));
                // empheq's sides.
                if let Some(sides) = &mut array.sides {
                    sides.iter_mut().for_each(take);
                }
            }
            // `for_each_child_mut` leaves an operator's body out (so
            // `fill_spans` does not reach it).
            Node::Operator {
                op: Operator::Body(body),
                ..
            } => take(body),
            // Shared children are reached only if this node holds them
            // alone (`Rc::get_mut`), else let go of.
            _ => self.for_each_child_mut(&mut take),
        }
    }
}

/// The compiler's drop recurses once per level of nesting: a formula
/// nested deep enough would overflow the stack when it is dropped. Instead the nodes in a node are
/// moved to a list of their own and dropped one by one, each emptied of
/// its nodes first, so that the drop of each recurses at most one level.
impl Drop for Node {
    fn drop(&mut self) {
        if self.is_leaf() {
            return;
        }
        let mut pending = Vec::new();
        self.take_children(&mut pending);
        while let Some(mut node) = pending.pop() {
            node.take_children(&mut pending);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_stay_small() {
        // Every level of nesting holds nodes on the stack, in the parser
        // and in layout: a larger node makes deep formulas overflow it
        // sooner. Box the payload of a variant that would grow it (48 bytes
        // and the span).
        assert!(size_of::<Node>() <= 56, "{}", size_of::<Node>());
    }

    /// Deeper than a 2 MiB stack could drop recursively, in any build.
    const DEEP: usize = 200_000;

    fn leaf() -> Node {
        Node::Symbol {
            ch: 'x',
            class: AtomClass::Ord,
            span: Span::NONE,
        }
    }

    /// `leaf` wrapped `DEEP` times by `wrap`, built, copied, walked and
    /// dropped on a thread with a 2 MiB stack (a spawned thread's default).
    /// A recursive drop, `clone` or walk overflows it, which aborts the
    /// process; the thread's name says which chain did. A copy of it
    /// wrapped a few times is the same node.
    fn drops_on_small_stack(name: &str, wrap: fn(Node) -> Node) {
        let mut node = leaf();
        for _ in 0..3 {
            node = wrap(node);
        }
        assert_eq!(node.clone(), node, "{name}");
        std::thread::Builder::new()
            .name(name.into())
            .stack_size(2 << 20)
            .spawn(move || {
                let mut node = leaf();
                for _ in 0..DEEP {
                    node = wrap(node);
                }
                let mut copy = node.clone();
                copy.fill_spans();
                let _ = copy.class();
                drop(node);
                drop(copy);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    fn text_of(node: Node) -> Text {
        Text {
            source: String::new(),
            parts: vec![TextPiece::Plain("a".into()), TextPiece::Math(node)],
        }
    }

    #[test]
    fn deep_rows_drop() {
        drops_on_small_stack("rows", |n| Node::Row(vec![n], Span::NONE));
    }

    #[test]
    fn deep_boxed_nodes_drop() {
        drops_on_small_stack("scripts", |n| Node::Scripts {
            base: Box::new(leaf()),
            sup: Some(Box::new(n)),
            sub: Some(Box::new(leaf())),
            span: Span::NONE,
        });
        drops_on_small_stack("operator body", |n| Node::Operator {
            op: Operator::Body(Box::new(n)),
            limits: Limits::Never,
            span: Span::NONE,
        });
        drops_on_small_stack("choice", |n| {
            Node::Choice(Box::new([leaf(), leaf(), n, leaf()]), Span::NONE)
        });
        drops_on_small_stack("text choice", |n| Node::TextChoice(Box::new(n), Span::NONE));
    }

    #[test]
    fn deep_boxed_structs_drop() {
        drops_on_small_stack("genfrac", |n| {
            Node::GenFrac(
                Box::new(GenFrac {
                    num: leaf(),
                    den: n,
                    thickness: None,
                    style: None,
                    open: None,
                    close: None,
                    num_align: ColumnAlign::Center,
                    den_align: ColumnAlign::Center,
                    size: None,
                    color: None,
                }),
                Span::NONE,
            )
        });
        drops_on_small_stack("sideset", |n| {
            Node::SideSet(
                Box::new(SideSet {
                    base: leaf(),
                    pre_sub: None,
                    pre_sup: Some(n),
                    post_sub: None,
                    post_sup: None,
                }),
                Span::NONE,
            )
        });
        drops_on_small_stack("enclose", |n| {
            Node::Enclose(
                Box::new(Enclose {
                    notations: vec![Notation::Box],
                    body: n,
                    padding: None,
                    thickness: None,
                    arrowhead: [4.0, 2.0, 1.0],
                }),
                Span::NONE,
            )
        });
        drops_on_small_stack("array", |n| {
            let mut rows = crate::tex::arrays::Rows {
                cells: vec![vec![leaf(), n]],
                ..Default::default()
            };
            Node::Array(Box::new(crate::tex::arrays::grid(&mut rows)), Span::NONE)
        });
        // empheq's sides.
        drops_on_small_stack("array sides", |n| {
            let mut rows = crate::tex::arrays::Rows {
                cells: vec![vec![leaf()]],
                ..Default::default()
            };
            let mut array = crate::tex::arrays::grid(&mut rows);
            array.sides = Some(Box::new([n, leaf()]));
            Node::Array(Box::new(array), Span::NONE)
        });
    }

    #[test]
    fn deep_text_drops() {
        drops_on_small_stack("text", |n| Node::Text {
            text: Box::new(text_of(n)),
            variant: None,
            span: Span::NONE,
        });
        drops_on_small_stack("parbox", |n| Node::ParBox {
            text: vec![text_of(n)].into_boxed_slice(),
            width: Length::font(4.0),
            position: Position::Top,
            strut: (0.0, 0.0),
            span: Span::NONE,
        });
        drops_on_small_stack("eqref", |n| Node::Ref {
            label: String::new(),
            eq: Some(Box::new(TagForm {
                left: text_of(n),
                right: Text::plain(")"),
                format: String::new(),
            })),
            definitions: RefContext::default(),
            span: Span::NONE,
        });
    }

    #[test]
    fn deep_proofs_drop() {
        // bussproofs' inferences nest their premises, conclusion and labels.
        fn inference(premises: Vec<Node>, conclusion: Node, left: Option<Node>) -> Node {
            Node::Inference(
                Box::new(Inference {
                    premises,
                    conclusion,
                    left,
                    right: None,
                    line: ProofLine::Solid,
                    root_at_top: false,
                }),
                Span::NONE,
            )
        }
        drops_on_small_stack("premises", |n| inference(vec![n], leaf(), None));
        drops_on_small_stack("conclusions", |n| inference(Vec::new(), n, None));
        drops_on_small_stack("labels", |n| inference(Vec::new(), leaf(), Some(n)));
        drops_on_small_stack("proof trees", |n| Node::ProofTree(vec![n], Span::NONE));
    }

    #[test]
    fn deep_styled_nodes_drop() {
        // html's `\style`, on a node that is itself styled.
        drops_on_small_stack("styled", |n| Node::Styled {
            body: Box::new(n),
            color: None,
            background: None,
            rule: Length::default(),
            rule_color: None,
            rule_style: LineStyle::Solid,
            span: Span::NONE,
        });
    }

    #[test]
    fn deep_shared_nodes_drop() {
        drops_on_small_stack("xarrow", |n| Node::XArrow {
            ch: '→',
            over: Some(Rc::new(n)),
            under: None,
            kerns: [0; 4],
            under_kerns: [0; 4],
            natural: None,
            span: Span::NONE,
        });
        drops_on_small_stack("adjustlimits", |n| {
            Node::AdjustLimits(
                Rc::new(AdjustedLimits {
                    parts: [leaf(), leaf(), leaf(), leaf()],
                    sup: Some(n),
                    limits: Limits::Always,
                }),
                Span::NONE,
            )
        });
    }

    #[test]
    fn shared_nodes_outlive_a_drop() {
        // A label held twice is only let go of by the node dropped: the
        // other holder keeps it whole.
        let label = Rc::new(Node::Row(vec![leaf(), leaf()], Span::NONE));
        let arrow = Node::XArrow {
            ch: '→',
            over: Some(Rc::clone(&label)),
            under: None,
            kerns: [0; 4],
            under_kerns: [0; 4],
            natural: None,
            span: Span::NONE,
        };
        drop(arrow);
        assert_eq!(Rc::strong_count(&label), 1);
        assert_eq!(*label, Node::Row(vec![leaf(), leaf()], Span::NONE));
    }
}
