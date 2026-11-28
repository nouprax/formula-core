//! The AST of alignments: how an `array` item's rows become an
//! [`Array`], with TeX's and LaTeX's measures. MathJax gives its tables
//! MathML attributes (`columnspacing`, `rowspacing`); the AST has TeX's
//! own (`\arraycolsep`, struts, `\baselineskip`), set here.

use crate::ast::Span;
use crate::ast::{Array, ColumnAlign, Interline, LineStyle, Node, Position, Style};
use crate::display::Color;

/// LaTeX's array strut: 70% and 30% of the 12pt `\baselineskip`.
pub(crate) const ARRAY_STRUT: (f32, f32) = (0.84, 0.36);
/// amsmath's subarray strut: 70% and 30% of the script `\baselineskip`.
pub(crate) const SUBARRAY_STRUT: (f32, f32) = (0.49, 0.21);
/// amsmath's `\minalignsep`: 10pt between the column pairs of an
/// alignment.
pub(crate) const MIN_ALIGN_SEP: f32 = 1.0;
/// `\jot`: 3pt.
pub(crate) const JOT: f32 = 0.3;

/// The rows of an alignment, as its item collects them.
#[derive(Debug, Default, Clone)]
pub(crate) struct Rows {
    pub cells: Vec<Vec<Node>>,
    /// Space after each row, from `\\[<dimen>]`.
    pub extra_gaps: Vec<f32>,
    /// Whether each extra gap is in an absolute unit.
    pub absolute_gaps: Vec<bool>,
    /// Rules above each row, and below the last.
    pub hlines: Vec<Vec<LineStyle>>,
    /// `\shoveleft` / `\shoveright` of each row (`multline`).
    pub shoves: Vec<Option<ColumnAlign>>,
    /// colortbl's color behind each cell.
    pub backgrounds: Vec<Vec<Option<Color>>>,
    /// The rows that are amsmath's `\intertext` lines.
    pub intertexts: Vec<usize>,
}

/// A grid of `rows` as a LaTeX array sets it: centered text-style cells
/// with struts, touching rows, no space between columns.
pub(crate) fn grid(rows: &mut Rows) -> Array {
    let n = rows.cells.len();
    rows.extra_gaps.resize(n, 0.0);
    rows.absolute_gaps.resize(n, false);
    Array {
        rows: std::mem::take(&mut rows.cells),
        columns: Vec::new(),
        column_gaps: vec![0.0],
        edge: 0.0,
        edge_right: None,
        rule_offsets: Vec::new(),
        style: Style::Text,
        strut: ARRAY_STRUT,
        interline: Interline::NONE,
        mathstrut: false,
        extra_gaps: std::mem::take(&mut rows.extra_gaps),
        absolute_gaps: std::mem::take(&mut rows.absolute_gaps),
        hlines: std::mem::take(&mut rows.hlines),
        vlines: Vec::new(),
        position: Position::Center,
        backgrounds: std::mem::take(&mut rows.backgrounds),
        row_aligns: Vec::new(),
        min_width: None,
        intertexts: std::mem::take(&mut rows.intertexts),
        sides: None,
    }
}

/// amsmath's alignments (`aligned`, `align`, `split`, ...): pairs of
/// columns aligned right and left, `pair_gap` apart, in display style,
/// with `\strut@` and `\openup\jot` (`jot`). Each left-aligned cell starts
/// with an empty Ord (`{}#`), so `&=` keeps the space before the relation.
pub(crate) fn aligned(base: Array, pair_gap: f32, jot: f32) -> Array {
    let columns = base.rows.iter().map(Vec::len).max().unwrap_or(0);
    let rows = base
        .rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .enumerate()
                .map(|(j, mut cell)| match &mut cell {
                    Node::Row(items, _) if j % 2 == 1 => {
                        let mut items = std::mem::take(items);
                        items.insert(0, Node::Row(Vec::new(), Span::NONE));
                        Node::Row(items, Span::NONE)
                    }
                    _ => cell,
                })
                .collect()
        })
        .collect();
    Array {
        rows,
        columns: (0..columns)
            .map(|j| {
                if j % 2 == 0 {
                    ColumnAlign::Right
                } else {
                    ColumnAlign::Left
                }
            })
            .collect(),
        column_gaps: (0..columns.saturating_sub(1).max(1))
            .map(|j| if j % 2 == 0 { 0.0 } else { pair_gap })
            .collect(),
        style: Style::Display,
        interline: Interline::openup(jot),
        ..base
    }
}

/// `gathered` (and `gather`, `multline`): centered rows in display style,
/// with `\strut@` and `\openup\jot` (`jot`).
pub(crate) fn gathered(base: Array, jot: f32) -> Array {
    Array {
        columns: Vec::new(),
        column_gaps: vec![0.0],
        style: Style::Display,
        interline: Interline::openup(jot),
        ..base
    }
}

/// `open node close`, if there are delimiters.
pub(crate) fn delimited(open: Option<char>, node: Node, close: Option<char>) -> Node {
    if open.is_some() || close.is_some() {
        Node::Delimited {
            open,
            body: vec![node],
            close,
            span: Span::NONE,
        }
    } else {
        node
    }
}

/// The thin space plain TeX's alignment macros put around them (`\,`).
fn thin() -> Node {
    Node::Space(3.0 / 18.0, Span::NONE)
}

/// Plain TeX's alignment macros (the TeXbook, appendix B), by name.
pub(crate) fn plain(name: &str, mut rows: Rows) -> Node {
    match name {
        "matrix" | "pmatrix" => {
            // \null\,\vcenter{\normalbaselines \ialign{\hfil$#$\hfil&&
            // \quad\hfil$#$\hfil\crcr \mathstrut\crcr
            // \noalign{\kern-\baselineskip} #1\crcr \mathstrut\crcr
            // \noalign{\kern-\baselineskip}}}\,
            let array = Array {
                column_gaps: vec![1.0],
                strut: (0.0, 0.0),
                interline: Interline::NORMAL,
                mathstrut: true,
                ..grid(&mut rows)
            };
            let matrix = Node::Row(
                vec![
                    Node::Row(Vec::new(), Span::NONE),
                    thin(),
                    Node::Array(Box::new(array), Span::NONE),
                    thin(),
                ],
                Span::NONE,
            );
            if name == "pmatrix" {
                delimited(Some('('), matrix, Some(')'))
            } else {
                matrix
            }
        }
        "cases" => {
            let array = Array {
                columns: vec![ColumnAlign::Left; 2],
                column_gaps: vec![1.0],
                strut: (0.0, 0.0),
                interline: Interline::NORMAL,
                ..grid(&mut rows)
            };
            Node::Delimited {
                open: Some('{'),
                body: vec![thin(), Node::Array(Box::new(array), Span::NONE)],
                close: None,
                span: Span::NONE,
            }
        }
        "eqalign" => {
            let array = Array {
                strut: (0.85, 0.35),
                ..aligned(grid(&mut rows), 0.0, JOT)
            };
            Node::Row(
                vec![
                    Node::Row(Vec::new(), Span::NONE),
                    thin(),
                    Node::Array(Box::new(array), Span::NONE),
                    thin(),
                ],
                Span::NONE,
            )
        }
        _ => Node::Array(
            Box::new(Array {
                strut: (0.0, 0.0),
                ..gathered(grid(&mut rows), JOT)
            }),
            Span::NONE,
        ),
    }
}

/// LaTeX's eqnarray: `\hfil$\displaystyle{#}$` & `\hskip2\arraycolsep
/// \hfil${#}$\hfil` & `\hskip2\arraycolsep$\displaystyle{#}$\hfil`, the
/// middle column in text style, at \normalbaselines with \jot more after
/// each `\\`.
pub(crate) fn eqnarray(base: Array, jot: f32) -> Array {
    let n = base.rows.len();
    let rows = base
        .rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .enumerate()
                .map(|(j, mut cell)| match &mut cell {
                    Node::Row(items, _) if j == 1 => {
                        let mut items = std::mem::take(items);
                        items.insert(0, Node::StyleSwitch(Style::Text, Span::NONE));
                        Node::Row(items, Span::NONE)
                    }
                    _ => cell,
                })
                .collect()
        })
        .collect();
    let extra_gaps = base
        .extra_gaps
        .iter()
        .enumerate()
        .map(|(i, gap)| if i + 1 < n { gap + jot } else { *gap })
        .collect();
    Array {
        rows,
        columns: vec![ColumnAlign::Right, ColumnAlign::Center, ColumnAlign::Left],
        column_gaps: vec![1.0],
        style: Style::Display,
        strut: (0.0, 0.0),
        interline: Interline::NORMAL,
        extra_gaps,
        ..base
    }
}

/// amsmath's smallmatrix: `\null\,\vcenter{\baselineskip6\ex@
/// \lineskip1.5\ex@ \lineskiplimit\lineskip ...}\,`, script-style cells a
/// \thickspace apart; \ex@ is 1pt at 10pt.
pub(crate) fn small_matrix(base: Array) -> Node {
    let array = Array {
        column_gaps: vec![5.0 / 18.0],
        style: Style::Script,
        strut: (0.0, 0.0),
        interline: Interline {
            baselineskip: 0.6,
            lineskip: 0.15,
            lineskiplimit: 0.15,
        },
        ..base
    };
    Node::Row(
        vec![
            Node::Row(Vec::new(), Span::NONE),
            Node::Space(3.0 / 18.0, Span::NONE),
            Node::Array(Box::new(array), Span::NONE),
            Node::Space(3.0 / 18.0, Span::NONE),
        ],
        Span::NONE,
    )
}
