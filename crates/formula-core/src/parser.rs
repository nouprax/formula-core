//! A LaTeX math parser.
//!
//! Supported: literal characters, `{...}` groups, `^` / `_`, `\frac`,
//! `\sqrt`, `\left ... \right`, `\big`-style delimiters, large operators
//! with `\limits` / `\nolimits`, operator names (`\lim`, `\sin`,
//! `\operatorname`), spacing commands, math alphabets (`\mathbf`, ...),
//! text (`\text`, ...), environments, equation tags, and the symbol tables
//! generated from MathJax (`symbol_table.rs`).

use crate::ast::{
    AdjustedLimits, Array, AtomClass, ColumnAlign, Enclose, EquationKind, Equations, GenFrac,
    Interline, LapSide, Length, LengthUnit, Limits, LineStyle, Node, Notation, Operator,
    PairSpacing, Position, SideSet, Strike, Style, TagForm, TagSpec, Text, TextPiece,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::display::Color;
use crate::error::Error;
use crate::symbols;
use crate::variants::Variant;

pub fn parse(src: &str) -> Result<Node, Error> {
    parse_with(src, &Operators::default())
}

/// What a formula defines for itself and the formulas after it: as in
/// MathJax, a definition lasts beyond the formula that makes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Definitions {
    /// `\DeclareMathOperator`: each name's text and whether it takes
    /// limits (`\DeclareMathOperator*`).
    operators: BTreeMap<String, (String, bool)>,
    /// `\newcolumntype`: each column type's number of arguments and
    /// replacement.
    columns: BTreeMap<char, (usize, String)>,
    /// `\definecolor`: each color's name and value.
    colors: BTreeMap<String, Color>,
    /// extpfeil's `\Newextarrow` (MathJax's): each arrow's character and
    /// its spaces in mu before and after the labels.
    arrows: BTreeMap<String, (char, u16, u16)>,
    /// mathtools' `\DeclarePairedDelimiter` and its X and XPP forms.
    paired: BTreeMap<String, Paired>,
    /// mathtools' tag forms (`\newtagform`), `default` aside.
    tag_forms: BTreeMap<String, RawTagForm>,
    /// The tag form `\usetagform` chose; `None` is `default`.
    tag_form: Option<String>,
    /// Whether a tag form's text is being parsed: a form used in it (by
    /// `\eqref`) is not parsed again, which would not end.
    forming: bool,
    /// mathtools' options `\mathtoolsset` set (MathJax's lasting, as its
    /// options do), by key: the others have their defaults.
    mathtools: BTreeMap<String, String>,
    /// `\MakeAboxedCommand`: each command's box command and whether it is
    /// one of math (MathJax's starred form).
    aboxed: BTreeMap<String, (String, bool)>,
    /// The packages loaded beyond the default ones, in the order MathJax
    /// looks them up in.
    packages: packages::Loaded,
    /// physics's options (MathJax's): `\vnabla` an arrow (`arrowdel`),
    /// and the differential `d` italic (`italicdiff`).
    physics_options: physics::Options,
    /// Whether the host's packages and options are loaded: once, before
    /// the first formula, as MathJax configures its input.
    host_loaded: bool,
}

/// Loads the host's packages and their options for the formulas parsed
/// with `operators`, once, before the first of them, as MathJax configures
/// its input before it typesets: what the formulas set or load later stays.
pub(crate) fn load_packages(
    operators: &Operators,
    packages: &[String],
    options: &BTreeMap<String, BTreeMap<String, String>>,
) -> Result<(), Error> {
    let mut defs = operators.borrow_mut();
    if defs.host_loaded {
        return Ok(());
    }
    defs.packages.configure(packages)?;
    for (package, values) in options {
        for (key, value) in values {
            match package.as_str() {
                "physics" => defs
                    .physics_options
                    .set(key, value)
                    .map_err(Error::Options)?,
                "mathtools" => {
                    mt_option_check(key, value).map_err(Error::Options)?;
                    defs.mathtools.insert(key.clone(), value.trim().to_string());
                }
                name if packages::package(name).is_some()
                    || packages::DEFAULT_PACKAGES.contains(&name) =>
                {
                    return Err(Error::Options(format!("Invalid option: {key}")));
                }
                name => return Err(Error::Options(format!("unknown package '{name}'"))),
            }
        }
    }
    defs.host_loaded = true;
    Ok(())
}

/// [`Operators`] with every package loaded but physics, which redefines
/// base's commands: for the tests of the packages' commands.
#[cfg(test)]
pub(crate) fn all_packages() -> Operators {
    let operators = Operators::default();
    let names: Vec<String> = packages::PACKAGES
        .iter()
        .map(|p| p.name.to_string())
        .filter(|name| name != "physics")
        .collect();
    load_packages(&operators, &names, &BTreeMap::new()).expect("packages this parser has");
    operators
}

/// [`parse`] with [`all_packages`].
#[cfg(test)]
pub(crate) fn parse_all(src: &str) -> Result<Node, Error> {
    parse_with(src, &all_packages())
}

#[path = "physics.rs"]
mod physics;

#[path = "packages.rs"]
mod packages;

/// MathJax's extensions its `\require` does not load (its `allow` option).
const NOT_REQUIRABLE: [&str; 6] = [
    "base",
    "autoload",
    "configmacros",
    "tagformat",
    "setoptions",
    "texhtml",
];

/// The keys of MathJax's mathtools options `\mathtoolsset` sets (its
/// `pairedDelimiters`, `tagforms` and `allow-mathtoolsset` are the host's),
/// with what their values must be.
const MT_OPTIONS: [(&str, MtValue); 17] = [
    ("multlined-gap", MtValue::Dimen),
    ("multlined-pos", MtValue::OneOf("tcb")),
    ("multlined-width", MtValue::Dimen),
    ("firstline-afterskip", MtValue::Dimen),
    ("lastline-preskip", MtValue::Dimen),
    ("smallmatrix-align", MtValue::OneOf("lcr")),
    ("shortvdotsadjustabove", MtValue::Dimen),
    ("shortvdotsadjustbelow", MtValue::Dimen),
    ("centercolon", MtValue::Boolean),
    ("centercolon-offset", MtValue::Dimen),
    ("thincolon-dx", MtValue::Dimen),
    ("thincolon-dw", MtValue::Dimen),
    ("use-unicode", MtValue::Boolean),
    ("legacycolonsymbols", MtValue::Boolean),
    ("prescript-sub-format", MtValue::Text),
    ("prescript-sup-format", MtValue::Text),
    ("prescript-arg-format", MtValue::Text),
];

/// Whether `value` is one mathtools option `key` may have: MathJax's error
/// if not, as its `keyvalOptions` gives.
fn mt_option_check(key: &str, value: &str) -> Result<(), String> {
    let Some(&(_, kind)) = MT_OPTIONS.iter().find(|(k, _)| *k == key) else {
        return Err(format!("Invalid option: {key}"));
    };
    let valid = match kind {
        MtValue::Dimen => value.trim().is_empty() || dimen(value, 0).is_ok(),
        MtValue::OneOf(letters) => value.trim().len() == 1 && letters.contains(value.trim()),
        MtValue::Boolean => value == "true" || value == "false",
        MtValue::Text => true,
    };
    if valid {
        Ok(())
    } else {
        Err(format!("Value for key '{key}' is not of the expected type"))
    }
}

/// What a mathtools option's value may be: a dimension (or nothing, for
/// the default), one of some letters, `true` or `false`, or any text (a
/// command).
#[derive(Debug, Clone, Copy)]
enum MtValue {
    Dimen,
    OneOf(&'static str),
    Boolean,
    Text,
}

/// The definitions in effect where a reference is, for the math in the
/// tag it shows, parsed there as MathJax's `internalMath` parses it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DefinitionsAt(pub(crate) Rc<Definitions>);

/// A tag form as `\newtagform` defines it: its left and right text as
/// written, parsed where the form is used, and its format.
#[derive(Debug, Clone, PartialEq)]
struct RawTagForm {
    left: String,
    right: String,
    format: String,
}

impl Default for RawTagForm {
    /// mathtools' `default` form, amsmath's: `(tag)`.
    fn default() -> RawTagForm {
        RawTagForm {
            left: "(".into(),
            right: ")".into(),
            format: String::new(),
        }
    }
}

/// A paired delimiter of mathtools' `\DeclarePairedDelimiterXPP`: its
/// number of arguments, the material before and after it, its delimiters,
/// and its body (`#1` for `\DeclarePairedDelimiter`), which may use
/// `\delimsize`.
#[derive(Debug, Clone, PartialEq)]
struct Paired {
    args: usize,
    pre: String,
    open: String,
    close: String,
    post: String,
    body: String,
}

impl Definitions {
    /// The tag form in effect.
    fn current_tag_form(&self) -> RawTagForm {
        // `default` may have been renewed.
        let name = self.tag_form.as_deref().unwrap_or("default");
        self.tag_forms.get(name).cloned().unwrap_or_default()
    }
}

/// The macros a formula has expanded so far, in all its parsers: MathJax
/// counts a parser's own (`maxMacros`), and reads a macro's arguments in the
/// parser that expanded it, where this one may read them apart. How deep
/// expansions nest is bounded only as nesting is ([`MAX_DEPTH`]).
type Expansions = Rc<std::cell::Cell<usize>>;

/// MathJax's `maxMacros`: how many macros a formula may expand.
const MAX_MACROS: usize = 1000;

/// MathJax's error for a macro that uses itself.
fn recursive_macro(at: usize) -> Error {
    Error::parse(
        "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
        at,
    )
}

/// [`Definitions`] shared by the formulas of a document.
pub(crate) type Operators = Rc<RefCell<Definitions>>;

/// Parses `src`, using and adding to `operators`.
pub(crate) fn parse_with(src: &str, operators: &Operators) -> Result<Node, Error> {
    parse_inner(src, operators, 1.0, 0, &Expansions::default())
}

/// `text` (a tag's, which `\ref` shows) set at `size`, its math parsed
/// with `definitions` (those of the formula with the reference, as MathJax
/// parses a reference's tag where it is); as written if that fails.
pub(crate) fn text_with(text: &str, definitions: &Definitions, size: f32) -> Text {
    let operators = Rc::new(RefCell::new(definitions.clone()));
    top_parser("", &operators, size, 0, &Expansions::default())
        .text_math(text.to_string(), None)
        .map_or_else(|_| Text::plain(text), |t| *t)
}

/// Parses `src` at `size`, `depth` atoms deep (inside text in a formula),
/// counting its expansions in `expansions`.
fn parse_inner(
    src: &str,
    operators: &Operators,
    size: f32,
    depth: u32,
    expansions: &Expansions,
) -> Result<Node, Error> {
    let mut p = top_parser(src, operators, size, depth, expansions);
    let items = p.parse_row(End::Input);
    end_formula(&mut p, items)
}

/// The formula `p` parsed as `items` (kept out of [`parse_inner`], whose
/// frame is on the stack while it parses).
fn end_formula(p: &mut Parser, items: Result<Vec<Node>, Error>) -> Result<Node, Error> {
    // Offsets in the source as given, not in its expansions.
    let tag = std::mem::take(&mut p.tag);
    // Only a display with a tag is numbered in a form.
    let tag_form = if tag == TagSpec::default() {
        TagForm::default()
    } else {
        p.tag_form()
    };
    items
        .and_then(|items| formula(items, p.equations_at, tag, tag_form))
        .map_err(|e| match e {
            Error::Parse { message, offset } => Error::parse(message, p.source_offset(offset)),
            other => other,
        })
}

/// The tag form in effect after the formulas parsed with `operators`, its
/// text math with the definitions made so far.
pub(crate) fn tag_form_in_effect(operators: &Operators) -> TagForm {
    top_parser("", operators, 1.0, 0, &Expansions::default()).tag_form()
}

/// A parser of the formula `src` at `size`, `depth` atoms deep, counting
/// its expansions in `expansions`.
fn top_parser(
    src: &str,
    operators: &Operators,
    size: f32,
    depth: u32,
    expansions: &Expansions,
) -> Parser {
    Parser {
        src: src.into(),
        pos: 0,
        edits: Vec::new(),
        macros: Rc::clone(expansions),
        nest: 0,
        depth,
        tag: TagSpec::default(),
        untaggable: None,
        equations_at: None,
        font: None,
        bold: false,
        infix: Vec::new(),
        multline_nest: None,
        shove: None,
        operators: Rc::clone(operators),
        hsize: None,
        closed_hsize: None,
        table: None,
        size,
        align: Align::default(),
    }
}

/// The formula of the top-level `items`, given where a numbered
/// environment in it starts, its tags and the tag form in effect at its
/// end (kept out of [`parse_inner`], whose frame is on the stack while it
/// parses).
#[inline(never)]
fn formula(
    mut items: Vec<Node>,
    equations_at: Option<usize>,
    tag: TagSpec,
    tag_form: TagForm,
) -> Result<Node, Error> {
    // A numbered environment is the whole formula; its rows carry the tags.
    if let Some(at) = equations_at {
        if items.len() != 1 {
            return Err(Error::parse(
                "a numbered environment must be the whole formula",
                at,
            ));
        }
        if tag != TagSpec::default() {
            return Err(outside_tag(at));
        }
        return Ok(items.remove(0));
    }
    // `\tag` or `\label` on a plain display.
    if tag != TagSpec::default() {
        return Ok(Node::Equations(Box::new(Equations {
            kind: EquationKind::Display,
            numbered: false,
            body: vec![Node::Row(items)],
            tags: vec![tag],
            spacing: PairSpacing::Natural,
            tags_left: false,
            shoves: Vec::new(),
            tag_forms: vec![tag_form],
        })));
    }
    Ok(Node::Row(items))
}

/// The parser of a command, after its name: given the parser, the name and
/// where the command starts.
type Command = fn(&mut Parser, &str, usize) -> Result<Node, Error>;

/// What terminates a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// End of input.
    Input,
    /// A `}` closing a group (consumed).
    Brace,
    /// A `\right` closing a `\left` (not consumed).
    Right,
    /// A cell of an environment, ended by `&`, `\\`, `\cr` or `\end` (not
    /// consumed).
    Cell,
    /// A cell of a plain TeX alignment (`\matrix{...}`), ended by `&`,
    /// `\\`, `\cr` or `}` (not consumed).
    BraceCell,
    /// An optional `[...]` argument, ended by `]` (consumed).
    Bracket,
    /// The body of an environment that is no level of nesting of its own
    /// (mathtools' `spreadlines`, which may hold a display alignment),
    /// ended by `\end` (not consumed).
    Wrapper,
}

struct Parser {
    /// The source, with the macros expanded so far in place of their uses.
    src: Rc<str>,
    pos: usize,
    /// Each expansion made in `src`: where, the length of the use it
    /// replaced, and the length of its text, to report errors at the
    /// original source's offsets.
    edits: Vec<(usize, usize, usize)>,
    /// How many macros the formula has expanded, as MathJax's parser
    /// counts them to stop a recursive one ([`Expansions`]).
    macros: Expansions,
    /// How many rows deep the parser is below the top level.
    nest: u32,
    /// How many levels deep the parser is, in this formula and in the ones
    /// whose text holds it (a bound on its recursion: [`MAX_DEPTH`]).
    depth: u32,
    /// `\tag`, `\notag` and `\label` of the current equation.
    tag: TagSpec,
    /// The innermost environment that cannot take tags (`aligned`, ...).
    untaggable: Option<String>,
    /// Where a numbered environment starts, if the formula has one.
    equations_at: Option<usize>,
    /// The math font (`\mathbf`, `\bf`, ...); `None` is TeX's default.
    font: Option<Variant>,
    /// Inside `\boldsymbol`.
    bold: bool,
    /// For each row being parsed, the `\over`-style fraction splitting it.
    infix: Vec<Option<Infix>>,
    /// The nesting level of the cells of a `multline` row being parsed,
    /// where `\shoveleft` and `\shoveright` may start the row.
    multline_nest: Option<u32>,
    /// The current `multline` row's `\shoveleft` or `\shoveright`.
    shove: Option<ColumnAlign>,
    /// `\DeclareMathOperator` definitions.
    operators: Operators,
    /// MathJax's `\hsize`, which lasts to the end of its group, in em of
    /// the base size.
    hsize: Option<f32>,
    /// The font size set by `\large` and friends, to the end of its group.
    size: f32,
    /// `hsize` at the end of the group parsed last.
    closed_hsize: Option<f32>,
    /// colortbl's colors in the alignment being parsed, if any.
    table: Option<TableColors>,
    /// The alignment whose cells are being parsed, for mathtools.
    align: Align,
}

/// colortbl's colors while an alignment is parsed (MathJax's
/// ColorArrayItem): `\cellcolor` for the current cell, `\rowcolor` for
/// the current row, `\columncolor` for each column.
#[derive(Debug, Clone, Default)]
struct TableColors {
    cell: Option<Color>,
    row: Option<Color>,
    columns: Vec<Option<Color>>,
    /// The current row and column.
    at: (usize, usize),
    /// Where the current cell's source starts, past any colortbl commands
    /// at its start (which add nothing to it).
    cell_start: usize,
}

/// The alignment whose cells are being parsed, as mathtools' commands
/// for its rows see it.
#[derive(Debug, Clone, Copy)]
struct Align {
    /// TeX's `\jot` (in em), which mathtools' `spreadlines` sets: the
    /// space `\openup` adds between the rows of amsmath's alignments.
    jot: f32,
    /// Whether `jot` is in an absolute unit (pt, mm, ...), which does not
    /// follow the font size, as spreadlines' dimension may be.
    jot_absolute: bool,
    /// The nesting level of the cells being parsed, and whether they are
    /// an equation array's (`align`, `aligned`, `gather`, ...: MathJax's
    /// EqnArrayItem), where mathtools' row commands work.
    cells: Option<(u32, bool)>,
    /// The column of the current cell.
    column: usize,
    /// Space added above and below the current row (in em): mathtools'
    /// `\MTFlushSpaceAbove` and friends.
    gaps: (f32, f32),
}

impl Default for Align {
    fn default() -> Self {
        Align {
            jot: JOT,
            jot_absolute: false,
            cells: None,
            column: 0,
            gaps: (0.0, 0.0),
        }
    }
}

/// MathJax's EqnArrayItem environments, in which mathtools' commands for
/// alignment rows work.
const EQN_ARRAYS: [&str; 19] = [
    "align",
    "align*",
    "aligned",
    "alignat",
    "alignat*",
    "alignedat",
    "gather",
    "gather*",
    "gathered",
    "lgathered",
    "rgathered",
    "split",
    "eqnarray",
    "eqnarray*",
    "flalign",
    "flalign*",
    "xalignat",
    "xalignat*",
    "xxalignat",
];

/// MathJax's `shortvdotsadjustabove` and `shortvdotsadjustbelow`: the
/// space `\MTFlushSpaceAbove` and `\MTFlushSpaceBelow` take off a row of
/// `\vdotswithin`. (mathtools' 2.15\jot and \jot assume TeX's \vdots, a
/// box 15pt high with 6pt of space at its top; \vdots is a glyph here, as
/// in MathJax.)
const SHORTVDOTS_ADJUST: f32 = 0.2;

/// TeX's `\jot`, 3pt.
const JOT: f32 = 0.3;

/// Where `\over` and friends split a row, and the fraction they make.
#[derive(Debug, Clone, Copy)]
struct Infix {
    at: usize,
    thickness: Option<f32>,
    open: Option<char>,
    close: Option<char>,
}

/// Plain TeX's generalized fractions at the start of `rest`.
fn infix_command(rest: &str) -> Option<&'static str> {
    let rest = rest.strip_prefix('\\')?;
    [
        "overwithdelims",
        "atopwithdelims",
        "abovewithdelims",
        "over",
        "atop",
        "above",
        "choose",
        "brace",
        "brack",
    ]
    .into_iter()
    .find(|name| {
        rest.strip_prefix(name)
            .is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_alphabetic()))
    })
}

impl Parser {
    /// The input left to read.
    fn rest(&self) -> &str {
        &self.src[self.pos..]
    }

    /// The input read since `start`.
    fn slice(&self, start: usize) -> &str {
        &self.src[start..self.pos]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }

    /// Whether the input continues with the control sequence `\name`. A
    /// control word must not be followed by another letter.
    fn at_command(&self, name: &str) -> bool {
        let word = name.starts_with(|c: char| c.is_ascii_alphabetic());
        let rest = self.rest();
        rest.strip_prefix('\\')
            .and_then(|r| r.strip_prefix(name))
            .is_some_and(|after| !word || !after.starts_with(|c: char| c.is_ascii_alphabetic()))
    }

    fn eat_command(&mut self, name: &str) -> bool {
        let found = self.at_command(name);
        if found {
            self.pos += 1 + name.len();
        }
        found
    }

    /// Parses a sequence of atoms up to `end`.
    fn parse_row(&mut self, end: End) -> Result<Vec<Node>, Error> {
        crate::stack::grown(|| self.parse_row_here(end))
    }

    /// [`Parser::parse_row`] on the stack as it is.
    fn parse_row_here(&mut self, end: End) -> Result<Vec<Node>, Error> {
        // A row is a level too: a parser of text a row's command reads (a
        // definition's check, a tag form's math) may come back to it with
        // no atom between.
        if self.depth >= MAX_DEPTH {
            return Err(too_deep(self.pos));
        }
        let nested = !matches!(end, End::Input | End::Wrapper);
        self.nest += u32::from(nested);
        self.depth += 1;
        // A font switch (`\bf`) and `\hsize` last to the end of the group.
        let font = (self.font, self.bold);
        let hsize = self.hsize;
        let size = self.size;
        self.infix.push(None);
        let row = self.parse_row_items(end);
        let infix = self.infix.pop().flatten();
        (self.font, self.bold) = font;
        self.closed_hsize = std::mem::replace(&mut self.hsize, hsize);
        self.size = size;
        let row = row.map(|mut items| match infix {
            Some(f) => {
                let den = items.split_off(f.at);
                // A size set before `\over` is a font change in TeX: it
                // covers the denominator and the fraction too, while what
                // came before it in the numerator keeps its size. (A style
                // switch, a list item, stays in the numerator.)
                let size = items.iter().rev().find_map(|n| match n {
                    Node::SizeSwitch(size) => Some(*size),
                    _ => None,
                });
                // So does a color.
                let color = items.iter().rev().find_map(|n| match n {
                    Node::ColorSwitch(color) => Some(*color),
                    _ => None,
                });
                vec![Node::GenFrac(Box::new(GenFrac {
                    num: Node::Row(items),
                    den: Node::Row(den),
                    thickness: f.thickness,
                    style: None,
                    open: f.open,
                    close: f.close,
                    num_align: ColumnAlign::Center,
                    den_align: ColumnAlign::Center,
                    size,
                    color: color.flatten(),
                }))]
            }
            None => items,
        });
        self.nest -= u32::from(nested);
        self.depth -= 1;
        row
    }

    /// Records `\tag`, `\notag`, `\nonumber` or `\label` at `at`.
    fn parse_tag_command(&mut self, at: usize) -> Result<(), Error> {
        let not_allowed = |p: &Self, cmd: &str| -> Result<(), Error> {
            match &p.untaggable {
                Some(env) => Err(Error::parse(
                    format!(r"\{cmd} not allowed in {env} environment"),
                    at,
                )),
                None => Ok(()),
            }
        };
        if self.eat_command("tag") {
            not_allowed(self, "tag")?;
            if self.tag.tag.is_some() {
                return Err(Error::parse(r"multiple \tag", at));
            }
            let star = self.peek() == Some('*');
            if star {
                self.bump();
            }
            let arg_at = self.pos;
            let text = self.parse_text_arg()?;
            let text = self.tag_text(text, Some(arg_at))?;
            // It clears an earlier \notag; a later one still removes it, as in
            // MathJax (its `getTag` gives no tag while `noTag` is set).
            self.tag.tag = Some((*text, star));
            self.tag.no_tag = false;
        } else if self.eat_command("notag") || self.eat_command("nonumber") {
            // In a nested environment (`aligned`) it marks that environment's
            // own, never shown, tag, so it has no effect: MathJax's notag()
            // sets noTag on the innermost environment.
            if self.untaggable.is_none() {
                self.tag.no_tag = true;
            }
        } else if self.eat_command("label") {
            // Allowed anywhere: as in MathJax, whose label survives nested
            // environments, it names the enclosing equation.
            let label = self.parse_text_arg()?;
            if label.is_empty() {
                return Ok(());
            }
            if self.tag.label.is_some() {
                return Err(Error::parse(r"multiple \label", at));
            }
            self.tag.label = Some(label);
        }
        Ok(())
    }

    fn parse_row_items(&mut self, end: End) -> Result<Vec<Node>, Error> {
        let mut items: Vec<Node> = Vec::new();
        loop {
            self.skip_ws();
            let at = self.pos;
            let mut join = Join::Push;
            match self.peek() {
                None if end == End::Input => return Ok(items),
                None => return Err(unclosed(end, at)),
                Some(']') if end == End::Bracket => {
                    self.bump();
                    return Ok(items);
                }
                Some('}') if end == End::Brace => {
                    self.bump();
                    return Ok(items);
                }
                Some(c @ ('^' | '_')) => {
                    self.bump();
                    join = Join::Script(c);
                }
                Some('\\' | '&' | '}' | '~') => match self.row_control(end, &mut items, at)? {
                    RowStep::Next => continue,
                    RowStep::End => return Ok(items),
                    RowStep::Atom(j) => join = j,
                },
                Some(_) => {}
            }
            // The one recursive call, so that this frame, paid at every
            // level of nesting, holds one call's temporaries.
            let atom = self.parse_atom()?;
            join_atom(&mut items, atom, join, at)?;
        }
    }

    /// The items of a row that are not atoms (`&`, `~`, `\\`, `\over`,
    /// `\limits`, switches and definitions, ...), at `at`; what comes next.
    /// Kept out of [`Parser::parse_row_items`], whose frame is paid at each
    /// level of nesting.
    #[inline(never)]
    fn row_control(
        &mut self,
        end: End,
        items: &mut Vec<Node>,
        at: usize,
    ) -> Result<RowStep, Error> {
        // A command of a package not loaded is not defined (MathJax's
        // packages, autoloaded if one of them is).
        if let Some(name) = self.control_word_at() {
            let name = name.to_string();
            if !self.user_defined(&name)
                && self.provider(packages::Kind::Macro, &name) == packages::Provider::Missing
            {
                return Err(unknown_command(&name, at));
            }
        }
        match self.peek() {
            // TeX's tie, `\penalty10000\ `: an interword space no line
            // breaks at (MathJax sets it as a space too).
            Some('~') => {
                self.bump();
                items.push(Node::Penalty(NO_BREAK));
                items.push(space_node(Length::font(0.25)));
            }
            Some('&') => {
                return match end {
                    End::Cell | End::BraceCell => Ok(RowStep::End),
                    _ => Err(Error::parse("'&' outside an environment", at)),
                };
            }
            Some('}') if end == End::BraceCell => return Ok(RowStep::End),
            Some('\\') if self.at_command("cr") => {
                return match end {
                    End::Cell | End::BraceCell => Ok(RowStep::End),
                    _ => Err(Error::parse(r"misplaced \cr", at)),
                };
            }
            Some('\\') if self.at_command("hline") || self.at_command("hdashline") => {
                let name = if self.at_command("hline") {
                    "hline"
                } else {
                    "hdashline"
                };
                return Err(Error::parse(format!(r"misplaced \{name}"), at));
            }
            Some('\\') if self.at_command("shoveleft") || self.at_command("shoveright") => {
                let left = self.eat_command("shoveleft");
                let name = if left { "shoveleft" } else { "shoveright" };
                if !left {
                    self.eat_command("shoveright");
                }
                if self.multline_nest != Some(self.nest) {
                    return Err(Error::parse(
                        format!(
                            r"\{name} can only appear within the multline or multlined environments"
                        ),
                        at,
                    ));
                }
                if !items.is_empty() || self.shove.is_some() {
                    return Err(Error::parse(
                        format!(r"\{name} must come at the beginning of the line"),
                        at,
                    ));
                }
                self.shove = Some(if left {
                    ColumnAlign::Left
                } else {
                    ColumnAlign::Right
                });
                // mathtools' \shoveleft[dimen]: the line that far
                // from the margin (amsmath's takes no `[dimen]`).
                let mathtools = self.provider(packages::Kind::Macro, name)
                    == packages::Provider::Package("mathtools");
                let shift = match if mathtools {
                    self.optional_arg()?
                } else {
                    None
                } {
                    Some((d, at)) if !d.trim().is_empty() => Some(Node::Kern(Length {
                        em: dimen(&d, at)?,
                        unit: length_unit(&d),
                    })),
                    _ => None,
                };
                // The line, after (or before) the shift: parsed by the
                // caller, not in this frame.
                if left {
                    items.extend(shift);
                    return Ok(RowStep::Atom(Join::Shove(None)));
                }
                return Ok(RowStep::Atom(Join::Shove(shift.map(Box::new))));
            }
            Some('\\') if self.at_command("\\") => {
                match end {
                    End::Cell | End::BraceCell => return Ok(RowStep::End),
                    // At the top level, `\\` forces a line break (as in
                    // MathJax); elsewhere it is an error, as in LaTeX.
                    End::Input => {
                        self.eat_command("\\");
                        items.push(Node::Penalty(FORCE_BREAK));
                    }
                    _ => return Err(Error::parse(r"'\\' outside an environment", at)),
                }
            }
            Some('\\') if self.at_command("end") => {
                return match end {
                    End::Cell | End::Wrapper => Ok(RowStep::End),
                    _ => Err(Error::parse(r"\end without a matching \begin", at)),
                };
            }
            Some('\\') if size_command(self.rest()).is_some() => {
                // MathJax's \tiny ... \HUGE in math: the rest of the
                // group at that size.
                let (name, size) = size_command(self.rest()).unwrap();
                self.eat_command(name);
                self.size = size;
                items.push(Node::SizeSwitch(size));
            }
            Some('\\') if self.at_command("hsize") => {
                // MathJax's \hsize=<dimen>: the width of \vbox and
                // friends in this group.
                self.eat_command("hsize");
                self.skip_ws();
                if self.peek() == Some('=') {
                    self.bump();
                }
                // An em (or ex, mu) here is the em of the size in
                // effect, as TeX turns a dimension into a length when it
                // is set; pt, mm, cm and in are absolute.
                let start = self.pos;
                let d = self.read_dimen()?;
                let relative = relative_unit(self.slice(start));
                self.hsize = Some(if relative { d * self.size } else { d });
            }
            Some('\\') if self.at_command("DeclareMathOperator") => {
                self.eat_command("DeclareMathOperator");
                self.declare_operator(at)?;
            }
            // MathJax's \require: a statement, no atom.
            Some('\\') if self.at_command("require") => {
                self.eat_command("require");
                self.require("require", at)?;
            }
            Some('\\')
                if ["cellcolor", "rowcolor", "columncolor"]
                    .iter()
                    .any(|n| self.at_command(n)) =>
            {
                let name = ["cellcolor", "rowcolor", "columncolor"]
                    .into_iter()
                    .find(|n| self.at_command(n))
                    .expect("one of them");
                self.eat_command(name);
                self.table_color(name, at)?;
            }
            Some('\\') if self.at_command("definecolor") => {
                // \definecolor{name}{model}{spec}, as MathJax's color
                // package has it: lasting beyond the formula.
                self.eat_command("definecolor");
                let name = self.parse_text_arg()?;
                let model_at = self.pos;
                let model = self.parse_text_arg()?;
                let spec = self.parse_text_arg()?;
                let color = {
                    let defs = self.operators.borrow();
                    crate::color::color(&model, &spec, &defs.colors)
                }
                .map_err(|e| Error::parse(e, model_at))?;
                self.operators.borrow_mut().colors.insert(name, color);
            }
            // mathtools' statements and expansions.
            // mathtools' \prescript: its atoms in place (\mathop{}, the
            // \mathopen with the scripts, the argument), as its macro
            // expands. Parsed by the caller, not in this frame.
            Some('\\') if self.at_command("prescript") => return Ok(RowStep::Atom(Join::Splice)),
            Some('\\') if self.mt_in_row_at() => self.mt_in_row(items, at)?,
            Some('\\') if self.at_command("Newextarrow") => {
                self.eat_command("Newextarrow");
                self.new_ext_arrow()?;
            }
            Some('\\') if self.at_command("newcolumntype") => {
                self.eat_command("newcolumntype");
                self.new_column_type(at)?;
            }
            Some('\\') if self.at_command("breakAlign") => {
                // Only at the start of a cell, where parse_rows reads it.
                self.eat_command("breakAlign");
                let kind = self.parse_text_arg()?;
                return Err(Error::parse(
                    match kind.as_str() {
                        "c" => r"\breakAlign{c} must be at the beginning of an alignment entry",
                        "r" => r"\breakAlign{r} must be at the beginning of an alignment row",
                        "t" => r"\breakAlign{t} must be at the beginning of an alignment",
                        _ => r"first argument to \breakAlign must be one of c, r, or t",
                    },
                    at,
                ));
            }
            Some('\\') if style_command(self.rest()).is_some() => {
                // Like TeX, a style switch applies to the rest of the
                // group; it stays an item of this list.
                let (name, style) = style_command(self.rest()).unwrap();
                self.eat_command(name);
                items.push(Node::StyleSwitch(style));
            }
            Some('\\')
                if ["tag", "notag", "nonumber", "label"]
                    .iter()
                    .any(|c| self.at_command(c)) =>
            {
                self.parse_tag_command(at)?;
            }
            Some('\\') if font_switch(self.rest()).is_some() => {
                // `\bf` and friends: the rest of the group in that font.
                let (name, font) = font_switch(self.rest()).unwrap();
                self.eat_command(name);
                self.font = font;
            }
            Some('\\')
                if ["iff", "implies", "impliedby"]
                    .iter()
                    .any(|c| self.at_command(c)) =>
            {
                // `\;\Longleftrightarrow\;` in this list, so the arrow
                // keeps its relation spacing and is a break point.
                let name = ["iff", "implies", "impliedby"]
                    .into_iter()
                    .find(|c| self.at_command(c))
                    .unwrap_or("iff");
                self.eat_command(name);
                items.extend(implication(name).unwrap_or_default());
            }
            Some('\\') if MODULAR.iter().any(|c| self.at_command(c)) => {
                // Spliced into this list, so their penalties are break
                // points and \bmod is a binary operator here.
                let name = MODULAR
                    .into_iter()
                    .find(|c| self.at_command(c))
                    .unwrap_or("bmod");
                self.eat_command(name);
                let mut expansion = self.modular(name)?;
                items.append(&mut expansion);
            }
            Some('\\') if infix_command(self.rest()).is_some() => {
                // Plain TeX's generalized fractions split the group:
                // `{a \over b}`.
                let name = infix_command(self.rest()).unwrap_or("over");
                self.eat_command(name);
                if self.infix.last().is_some_and(Option::is_some) {
                    return Err(Error::parse(format!(r"ambiguous use of \{name}"), at));
                }
                let (mut open, mut close) = match name {
                    "choose" => (Some('('), Some(')')),
                    "brace" => (Some('{'), Some('}')),
                    "brack" => (Some('['), Some(']')),
                    _ => (None, None),
                };
                if name.ends_with("withdelims") {
                    open = self.parse_delimiter()?;
                    close = self.parse_delimiter()?;
                }
                let thickness = if name.starts_with("above") {
                    Some(self.read_dimen()?)
                } else if name.starts_with("atop") || !name.starts_with("over") {
                    // \atop forms and \choose, \brace, \brack.
                    Some(0.0)
                } else {
                    None
                };
                if let Some(top) = self.infix.last_mut() {
                    *top = Some(Infix {
                        at: items.len(),
                        thickness,
                        open,
                        close,
                    });
                }
            }
            Some('\\') if self.at_command("middle") => {
                if end != End::Right {
                    return Err(Error::parse(r"\middle outside \left ... \right", at));
                }
                self.eat_command("middle");
                items.push(Node::Middle(self.parse_delimiter()?));
            }
            Some('}') => return Err(Error::parse("unexpected '}'", at)),
            Some('\\') if self.at_command("right") => {
                return match end {
                    End::Right => Ok(RowStep::End),
                    _ => Err(Error::parse(r"\right without a matching \left", at)),
                };
            }
            Some('\\') if self.at_command("limits") || self.at_command("nolimits") => {
                let limits = if self.eat_command("limits") {
                    Limits::Always
                } else {
                    self.eat_command("nolimits");
                    Limits::Never
                };
                // As in TeX, the modifier applies to the last operator
                // even if scripts are already attached (`\int_0\limits^1`).
                let last = match items.last_mut() {
                    Some(Node::Scripts { base, .. }) => Some(base.as_mut()),
                    other => other,
                };
                match last {
                    Some(Node::Operator { limits: l, .. }) => *l = limits,
                    // After \adjustlimits, its second operator's.
                    Some(Node::AdjustLimits(a)) => Rc::make_mut(a).limits = limits,
                    _ => {
                        return Err(Error::parse(
                            r"\limits and \nolimits must follow an operator",
                            at,
                        ));
                    }
                }
            }
            _ => return Ok(RowStep::Atom(Join::Push)),
        }
        Ok(RowStep::Next)
    }

    /// The expansion of `\bmod`, `\pmod`, `\pod` or `\mod` (amsmath).
    fn modular(&mut self, name: &str) -> Result<Vec<Node>, Error> {
        if name == "bmod" {
            // \nonscript\mskip-\medmuskip\mkern5mu\mathbin{mod}\penalty900
            // \mkern5mu\nonscript\mskip-\medmuskip
            let Node::Atom { body, .. } = upright_word("mod") else {
                unreachable!()
            };
            return Ok(vec![
                Node::NonScript,
                Node::Space(-4.0 / 18.0),
                Node::Space(5.0 / 18.0),
                Node::Atom {
                    class: AtomClass::Bin,
                    body,
                },
                Node::Penalty(900),
                Node::Space(5.0 / 18.0),
                Node::NonScript,
                Node::Space(-4.0 / 18.0),
            ]);
        }
        let arg = self.parse_atom()?;
        // \allowbreak\if@display\mkern18mu\else\mkern8mu (12mu for \mod)\fi
        let lead = |other: f32| {
            Node::Choice(Box::new([
                Node::Space(1.0),
                Node::Space(other / 18.0),
                Node::Space(other / 18.0),
                Node::Space(other / 18.0),
            ]))
        };
        let paren = |ch: char, class: AtomClass| Node::Symbol { ch, class };
        Ok(match name {
            "mod" => vec![
                Node::Penalty(0),
                lead(12.0),
                upright_word("mod"),
                Node::Space(6.0 / 18.0),
                arg,
            ],
            "pmod" => vec![
                Node::Penalty(0),
                lead(8.0),
                paren('(', AtomClass::Open),
                upright_word("mod"),
                Node::Space(6.0 / 18.0),
                arg,
                paren(')', AtomClass::Close),
            ],
            _ => vec![
                Node::Penalty(0),
                lead(8.0),
                paren('(', AtomClass::Open),
                arg,
                paren(')', AtomClass::Close),
            ],
        })
    }

    /// A tag's text, its math parsed in a group of its own (with a copy of
    /// the definitions), as TeX sets a tag in a box: what it defines is its
    /// own, and a reference showing it defines it again.
    fn tag_text(&self, text: String, at: Option<usize>) -> Result<Box<Text>, Error> {
        let mut group = self.text_command_parser();
        // At the size it is set at, apart from the formula's.
        group.size = 1.0;
        group.operators = Rc::new(RefCell::new(self.operators.borrow().clone()));
        group.text_math(text, at)
    }

    /// A paragraph's text (`\parbox`, a `p` column), its lines as the
    /// author ended them, each with its math parsed ([`Parser::text_math`]).
    fn paragraph_text(&mut self, text: &str, at: Option<usize>) -> Result<Box<[Text]>, Error> {
        // A loop, not iterator adapters, whose frames would be on the stack
        // while each line's math is parsed.
        let mut lines = Vec::new();
        for line in crate::paragraph::forced_lines(text) {
            lines.push(*self.text_math(line.to_string(), at)?);
        }
        Ok(lines.into_boxed_slice())
    }

    /// Text-mode material (for [`Node::Text`] and friends): its `$...$`
    /// math parsed here, with the definitions in effect, which it shares
    /// (what it defines lasts), as MathJax's `internalMath` parses it; a
    /// level deeper, in nesting and in macros' expansions. Errors are
    /// reported at `at` if given.
    ///
    /// A `\tag` or `\label` in its math is the row's or display's around it,
    /// as amsmath's set theirs globally and MathJax's parsers share their
    /// tags; where `\tag` is not allowed, it is not in the text either.
    fn text_math(&mut self, text: String, at: Option<usize>) -> Result<Box<Text>, Error> {
        let mut parts = Vec::new();
        for part in text_parts(&text) {
            match part {
                TextPart::Text(t) => parts.push(TextPiece::Plain(t)),
                TextPart::Math(math) => {
                    let node = self.inner_math(math).map_err(|e| match (e, at) {
                        (Error::Parse { message, .. }, Some(at)) => Error::parse(message, at),
                        (other, _) => other,
                    })?;
                    parts.push(TextPiece::Math(node));
                }
            }
        }
        Ok(Box::new(Text {
            source: text,
            parts,
        }))
    }

    /// `math` in text, a level deeper, with the tag and label of the row or
    /// display around it ([`Parser::text_math`]).
    fn inner_math(&mut self, math: &str) -> Result<Node, Error> {
        let mut inner = top_parser(
            math,
            &self.operators,
            self.size,
            self.depth + 1,
            &self.macros,
        );
        inner.tag = std::mem::take(&mut self.tag);
        inner.untaggable = self.untaggable.clone();
        let items = inner.parse_row(End::Input);
        self.tag = std::mem::take(&mut inner.tag);
        items
            .and_then(|items| {
                formula(
                    items,
                    inner.equations_at,
                    TagSpec::default(),
                    TagForm::default(),
                )
            })
            .map_err(|e| match e {
                Error::Parse { message, offset } => {
                    Error::parse(message, inner.source_offset(offset))
                }
                other => other,
            })
    }

    /// colortbl's `\cellcolor`, `\rowcolor` and `\columncolor` (MathJax's
    /// TableColor), after the command's name.
    fn table_color(&mut self, name: &str, at: usize) -> Result<(), Error> {
        let (color, _) = self.parse_color("")?;
        let Some(t) = self.table.as_ref() else {
            return Err(Error::parse(format!(r"unsupported use of \{name}"), at));
        };
        let (row, column) = t.at;
        let first = self.src[t.cell_start.min(at)..at].trim().is_empty();
        let t = self.table.as_mut().expect("in an alignment");
        match name {
            "cellcolor" => t.cell = Some(color),
            "rowcolor" => {
                if column > 0 || !first {
                    return Err(Error::parse(
                        r"\rowcolor must be at the beginning of a row",
                        at,
                    ));
                }
                t.row = Some(color);
            }
            _ => {
                if row > 0 && t.columns.get(column).copied().flatten() != Some(color) {
                    return Err(Error::parse(
                        r"\columncolor must be in the top row or preamble",
                        at,
                    ));
                }
                if t.columns.len() <= column {
                    t.columns.resize(column + 1, None);
                }
                t.columns[column] = Some(color);
                // colortbl's overhangs, [left][right]: the cell is colored
                // to its column's edges anyway.
                if self.optional_arg()?.is_some() {
                    self.optional_arg()?;
                }
            }
        }
        // The cell's content starts after the whole command, arguments
        // and all, when nothing came before it.
        if first {
            let end = self.pos;
            if let Some(t) = self.table.as_mut() {
                t.cell_start = end;
            }
        }
        Ok(())
    }

    /// `text` (a text cell's source) without its colortbl commands, which
    /// text mode would not read, done first, as they act on the cell.
    fn table_colors_in_text(&mut self, text: &str, at: usize) -> Result<String, Error> {
        const NAMES: [&str; 3] = ["cellcolor", "rowcolor", "columncolor"];
        if !NAMES.iter().any(|n| text.contains(n)) {
            return Ok(text.to_string());
        }
        let mut out = String::with_capacity(text.len());
        let mut commands = String::new();
        let mut rest = text;
        while let Some(i) = rest.find(['\\', '$']) {
            out.push_str(&rest[..i]);
            if rest[i..].starts_with('$') {
                // Math is left to its own parser: a colortbl command there
                // is an inner alignment's. As text_parts reads it, a `$` in
                // braces does not end it.
                let math = &rest[i + 1..];
                let mut depth = 0usize;
                let mut end = math.len();
                let mut chars = math.char_indices();
                while let Some((j, c)) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                        }
                        '{' => depth += 1,
                        '}' => depth = depth.saturating_sub(1),
                        '$' if depth == 0 => {
                            end = j + 1;
                            break;
                        }
                        _ => {}
                    }
                }
                out.push_str(&rest[i..i + 1 + end]);
                rest = &rest[i + 1 + end..];
                continue;
            }
            let after = &rest[i + 1..];
            let Some(name) = NAMES.iter().find(|n| {
                after.starts_with(*n)
                    && !after[n.len()..].starts_with(|c: char| c.is_ascii_alphabetic())
            }) else {
                // Another command, or an escaped character: kept.
                let len = 1 + after.chars().next().map_or(0, char::len_utf8);
                out.push_str(&rest[i..i + len]);
                rest = &rest[i + len..];
                continue;
            };
            // The command and its arguments: `[..]`s and `{..}`s.
            let mut sub = Parser {
                pos: 0,
                ..self.sub_parser(&after[name.len()..])
            };
            // As table_color reads them: `[model]{spec}`, and for
            // \columncolor its two overhangs, `[left][right]`.
            sub.optional_arg()?;
            sub.parse_raw_arg()?;
            if *name == "columncolor" && sub.optional_arg()?.is_some() {
                sub.optional_arg()?;
            }
            let len = 1 + name.len() + sub.pos;
            commands.push_str(&rest[i..i + len]);
            rest = &rest[i + len..];
        }
        out.push_str(rest);
        self.parse_cell_source(&commands, at)?;
        Ok(out)
    }

    /// Reads `[model]{spec}` as a color, the model `default` if not given;
    /// also returns the model.
    fn parse_color(&mut self, default: &str) -> Result<(Color, String), Error> {
        let model = self
            .optional_arg()?
            .map_or_else(|| default.to_string(), |(m, _)| m);
        self.skip_ws();
        let at = self.pos;
        let spec = self.parse_text_arg()?;
        let defs = self.operators.borrow();
        let color =
            crate::color::color(&model, &spec, &defs.colors).map_err(|e| Error::parse(e, at))?;
        Ok((color, model))
    }

    /// Whether a mathtools command handled in a row's list is next: a tag
    /// form or paired-delimiter definition, a command for the rows of an
    /// alignment, or a paired delimiter.
    fn mt_in_row_at(&self) -> bool {
        MT_ROW_COMMANDS.iter().any(|n| self.at_command(n))
            || self.paired_at().is_some()
            || self.aboxed_at().is_some()
    }

    /// Handles [`Parser::mt_in_row_at`]'s command, after `items` in its row:
    /// a statement, or a row command or paired delimiter replaced by its
    /// expansion in the input (kept out of `parse_row_items`, whose stack
    /// frame each level of nesting pays).
    #[inline(never)]
    fn mt_in_row(&mut self, items: &[Node], at: usize) -> Result<(), Error> {
        if let Some(name) = MT_ROW_COMMANDS.iter().find(|n| self.at_command(n)) {
            self.eat_command(name);
            match *name {
                "newtagform" | "renewtagform" | "usetagform" => self.tag_form_command(name, at)?,
                "mathtoolsset" => self.mathtools_set(at)?,
                "MakeAboxedCommand" => self.make_aboxed(at)?,
                "MoveEqLeft" | "Aboxed" | "ArrowBetweenLines" | "shortvdotswithin"
                | "MTFlushSpaceAbove" | "MTFlushSpaceBelow" => {
                    self.mt_row_command(name, at, items.is_empty())?;
                }
                _ => self.declare_paired(name)?,
            }
            return Ok(());
        }
        // A command \MakeAboxedCommand made: \Aboxed with its box.
        if let Some(name) = self.aboxed_at() {
            self.eat_command(&name);
            return self.mt_row_command(&name, at, items.is_empty());
        }
        // A paired delimiter: its use replaced by its expansion, which the
        // list goes on with, as TeX expands a macro.
        let name = self.paired_at().expect("a paired delimiter");
        self.eat_command(&name);
        let source = self.paired_source(&name)?;
        self.splice(at, &source)
    }

    /// mathtools' commands for the rows of an alignment, after their
    /// names, at `at`, `first` if nothing is before them in their cell:
    /// each is replaced by the source it stands for, as mathtools' macros
    /// expand, after setting the row's spaces and checking it is in an
    /// equation array's cell, as MathJax checks.
    #[inline(never)]
    fn mt_row_command(&mut self, name: &str, at: usize, first: bool) -> Result<(), Error> {
        // In a cell of an equation array itself, not in a group in one.
        let cells = self.align.cells.filter(|&(nest, _)| nest == self.nest);
        let in_eqn_array = |p: &Self, cmd: &str| -> Result<(), Error> {
            match p.align.cells {
                Some((nest, true)) if nest == p.nest => Ok(()),
                _ => Err(Error::parse(
                    format!(r"\{cmd} can only be used in aligment environments"),
                    at,
                )),
            }
        };
        // TeX's \lineskip in an alignment after \openup\jot: what
        // \ArrowBetweenLines takes off above and below its row.
        let lineskip = Interline::openup(self.jot()).lineskip;
        let source = match name {
            // \kern#1em&\kern-#1em, `[2]` by default.
            "MoveEqLeft" => {
                let n = self
                    .optional_arg()?
                    .map_or_else(|| "2".to_string(), |(n, _)| n);
                let n = n.trim();
                let minus = n
                    .strip_prefix('-')
                    .map_or_else(|| format!("-{}", n.trim_start_matches('+')), str::to_string);
                format!(r"\kern{n}em&\kern{minus}em")
            }
            // `\Aboxed{left & right}`: the boxed equation over both cells,
            // `left` in the left one as wide as it is with \fboxsep and
            // \fboxrule before it, the rest in the right one. As TeX's
            // \@Aboxed, `left` is set twice, measured (in a group: its
            // definitions there are its own, its labels and tags count)
            // and in the box, and `right` once, in the box: its \phantom
            // here only lays it out (\MTAboxedphantom, without effects),
            // after `left`, as in the box, for what `left` defines.
            // The box hangs back from the end of the right cell over both.
            "Aboxed" => {
                in_eqn_array(self, name)?;
                let arg = self.raw_command_arg()?;
                let (left, right) = split_at_tabs(&arg);
                let mut boxed = String::new();
                push_joined(&mut boxed, left);
                push_joined(&mut boxed, right);
                format!(
                    r"\kern3.4pt\MTAboxedphantom*{{{left}{{}}}}&\MTAboxedphantom[{{{left}}}]{{{{}}{right}}}\kern3.4pt\mathllap{{\boxed{{{boxed}}}}}"
                )
            }
            // A command `\MakeAboxedCommand` made: as \Aboxed, but the
            // space on each side is half the width of an empty box (TeX's
            // `\settowidth\@tempdimc{#2{}}` and `\kern0.5\@tempdimc`), and
            // the box is `box{$\displaystyle left right$}`, or MathJax's
            // `box{left{}right}` for a box of math (starred).
            _ if self.operators.borrow().aboxed.contains_key(name) => {
                in_eqn_array(self, name)?;
                let (boxer, math) = self.operators.borrow().aboxed[name].clone();
                let arg = self.raw_command_arg()?;
                let (left, right) = split_at_tabs(&arg);
                let mut boxed = String::new();
                if math {
                    push_joined(&mut boxed, left);
                    boxed.push_str("{}");
                    push_joined(&mut boxed, right);
                } else {
                    boxed.push_str(r"$\displaystyle ");
                    push_joined(&mut boxed, left);
                    push_joined(&mut boxed, right);
                    boxed.push('$');
                }
                let half = format!(r"\MTAboxedhalf{{{boxer}{{}}}}");
                format!(
                    r"{half}\MTAboxedphantom*{{{left}{{}}}}&\MTAboxedphantom[{{{left}}}]{{{{}}{right}}}{half}\mathllap{{{boxer}{{{boxed}}}}}"
                )
            }
            // `\ArrowBetweenLines*[symbol]` (`\Updownarrow`), on a row of
            // its own: the symbol and a \quad in the first column (after a
            // \quad in the third, starred), not numbered, \lineskip
            // closer to the rows around.
            "ArrowBetweenLines" => {
                in_eqn_array(self, name)?;
                if self.align.column > 0 || !first {
                    return Err(Error::parse(
                        format!(r"\{name} must be on a row by itself"),
                        at,
                    ));
                }
                self.skip_ws();
                let star = self.peek() == Some('*');
                if star {
                    self.bump();
                }
                let symbol = self
                    .optional_arg()?
                    .map_or_else(|| r"\Updownarrow".to_string(), |(s, _)| s);
                self.align.gaps = (-lineskip, -lineskip);
                let mut out = String::new();
                if star {
                    push_joined(&mut out, r"\notag&&\quad");
                    push_joined(&mut out, &symbol);
                } else {
                    push_joined(&mut out, &symbol);
                    push_joined(&mut out, r"\quad\notag");
                }
                out.push_str(r"\cr");
                out
            }
            // `\shortvdotswithin*{symbol}`: \MTFlushSpaceAbove, then
            // `&\vdotswithin{symbol}` (`\vdotswithin{symbol}&` starred),
            // then \MTFlushSpaceBelow; outside a grid, MathJax's
            // \vdotswithin alone.
            "shortvdotswithin" => {
                self.skip_ws();
                let star = self.peek() == Some('*');
                if star {
                    self.bump();
                }
                let symbol = self.raw_command_arg()?;
                match cells {
                    None => format!(r"\vdotswithin{{{symbol}}}"),
                    Some(_) if star => {
                        format!(r"\MTFlushSpaceAbove\vdotswithin{{{symbol}}}&\MTFlushSpaceBelow")
                    }
                    Some(_) => {
                        format!(r"\MTFlushSpaceAbove&\vdotswithin{{{symbol}}}\MTFlushSpaceBelow")
                    }
                }
            }
            // As MathJax: the space above the row less
            // `shortvdotsadjustabove` (.2em), the row not numbered, as in
            // mathtools.
            "MTFlushSpaceAbove" => {
                in_eqn_array(self, name)?;
                self.align.gaps.0 = -self
                    .mt_length("shortvdotsadjustabove")
                    .map_or(SHORTVDOTS_ADJUST, |l| self.font_relative(l));
                r"\notag".to_string()
            }
            // As MathJax: the end of the row, the space below it less
            // `shortvdotsadjustbelow` (.2em).
            _ => {
                in_eqn_array(self, name)?;
                self.align.gaps.1 = -self
                    .mt_length("shortvdotsadjustbelow")
                    .map_or(SHORTVDOTS_ADJUST, |l| self.font_relative(l));
                r"\cr".to_string()
            }
        };
        self.splice(at, &source)
    }

    /// TeX's `\jot` in em of the size here (an absolute one, so that the
    /// size an alignment's glue is scaled by leaves it as given).
    fn jot(&self) -> f32 {
        if self.align.jot_absolute {
            self.align.jot / self.size
        } else {
            self.align.jot
        }
    }

    /// The tag form in effect, the math in its text parsed with the
    /// definitions made so far, in a group of its own (as TeX sets a tag in
    /// a box); as written if that fails, and in the form's own math (a
    /// form used there by `\eqref`).
    fn tag_form(&self) -> TagForm {
        self.tag_form_sized(1.0)
    }

    /// [`Parser::tag_form`] at `size`: a tag's (normal size) or, for
    /// `\eqref`, the size where it is.
    fn tag_form_sized(&self, size: f32) -> TagForm {
        let form = self.operators.borrow().current_tag_form();
        let forming = std::mem::replace(&mut self.operators.borrow_mut().forming, true);
        // Each use is set in a group, as TeX sets a tag in a box: what its
        // math defines is its own, and defined again at the next use.
        let mut group = self.text_command_parser();
        group.size = size;
        group.operators = Rc::new(RefCell::new(self.operators.borrow().clone()));
        let mut parse = |text: &str| {
            if forming {
                return Text::plain(text);
            }
            group
                .text_math(text.to_string(), None)
                .map_or_else(|_| Text::plain(text), |t| *t)
        };
        let (left, right) = (parse(&form.left), parse(&form.right));
        self.operators.borrow_mut().forming = forming;
        TagForm {
            left,
            right,
            format: form.format,
        }
    }

    /// The `\phantom` of a braced argument parsed apart, with a copy of
    /// the definitions (a group's), and labels and tags of its own
    /// (starred: the equation's, as when TeX measures material in a box),
    /// after the optional argument, parsed with it but not kept, for its
    /// definitions: `\Aboxed`'s measures of its parts.
    #[inline(never)]
    fn measured_phantom(&mut self) -> Result<Node, Error> {
        self.skip_ws();
        let counts = self.peek() == Some('*');
        if counts {
            self.bump();
        }
        let before = self.optional_arg()?;
        self.skip_ws();
        let at = self.pos;
        let arg = self.parse_raw_arg()?;
        let definitions = Rc::new(RefCell::new(self.operators.borrow().clone()));
        let mut sub = self.sub_parser(&arg);
        if let Some((before, before_at)) = before {
            // In braces, which keep a `]` in it from ending the argument.
            let before = before
                .trim()
                .strip_prefix('{')
                .and_then(|b| b.strip_suffix('}'))
                .unwrap_or(&before);
            let mut first = self.sub_parser(before);
            first.operators = Rc::clone(&definitions);
            first.untaggable = None;
            // As one list with what follows: its switches (`\bf`) go on.
            first.infix.push(None);
            first.parse_row_items(End::Input).map_err(|e| match e {
                Error::Parse { message, .. } => Error::parse(message, before_at),
                other => other,
            })?;
            (sub.font, sub.bold, sub.size, sub.hsize) =
                (first.font, first.bold, first.size, first.hsize);
        }
        sub.operators = definitions;
        if counts {
            sub.tag = std::mem::take(&mut self.tag);
            sub.untaggable = self.untaggable.clone();
        } else {
            sub.untaggable = None;
        }
        let body = sub.parse_row(End::Input);
        if counts {
            self.tag = std::mem::take(&mut sub.tag);
        }
        let body = body.map_err(|e| match e {
            Error::Parse { message, .. } => Error::parse(message, at),
            other => other,
        })?;
        // In display style, as the box sets it (TeX's \@Aboxed measures
        // `$\displaystyle#1{}$`).
        let mut items = vec![Node::StyleSwitch(Style::Display)];
        items.extend(body);
        Ok(Node::Phantom {
            body: Box::new(Node::Row(items)),
            h: true,
            v: true,
        })
    }

    /// mathtools' `\newtagform{name}[format]{left}{right}`,
    /// `\renewtagform` and `\usetagform{name}` after their names, lasting
    /// beyond the formula; `default` is amsmath's `(tag)`, and MathJax's
    /// `\usetagform{}` goes back to it.
    fn tag_form_command(&mut self, command: &str, at: usize) -> Result<(), Error> {
        let name = self.parse_raw_arg()?.trim().to_string();
        if command == "usetagform" {
            let mut defs = self.operators.borrow_mut();
            if name.is_empty() || name == "default" {
                defs.tag_form = None;
            } else if defs.tag_forms.contains_key(&name) {
                defs.tag_form = Some(name);
            } else {
                return Err(Error::parse(format!("Undefined tag form: {name}"), at));
            }
            return Ok(());
        }
        if name.is_empty() {
            return Err(Error::parse("Tag form name can't be empty", at));
        }
        let format = self.optional_arg()?.map(|(f, _)| f).unwrap_or_default();
        let left = self.parse_raw_arg()?;
        let right = self.parse_raw_arg()?;
        // Their math is parsed where the form is used, with the definitions
        // there, as MathJax parses it; it is checked here, with a copy of
        // the definitions, so that what it defines is defined only there.
        let mut check = self.text_command_parser();
        check.operators = Rc::new(RefCell::new(self.operators.borrow().clone()));
        check.text_math(left.clone(), Some(at))?;
        check.text_math(right.clone(), Some(at))?;
        let mut defs = self.operators.borrow_mut();
        let exists = name == "default" || defs.tag_forms.contains_key(&name);
        if command == "newtagform" && exists {
            return Err(Error::parse(format!("Duplicate tag form: {name}"), at));
        }
        if command == "renewtagform" && !exists {
            return Err(Error::parse(format!("Undefined tag form: {name}"), at));
        }
        defs.tag_forms.insert(
            name,
            RawTagForm {
                left,
                right,
                format: format.trim().to_string(),
            },
        );
        Ok(())
    }

    /// Parses mathtools' `\DeclarePairedDelimiter{\cs}{open}{close}`,
    /// `\DeclarePairedDelimiterX{\cs}[n]{open}{close}{body}` and
    /// `\DeclarePairedDelimiterXPP{\cs}[n]{pre}{open}{close}{post}{body}`
    /// (and the plural spellings MathJax keeps) after the name: a command
    /// lasting beyond the formula, as MathJax's.
    fn declare_paired(&mut self, decl: &str) -> Result<(), Error> {
        let at = self.pos;
        let cs = self.raw_command_arg()?;
        let cs = cs.trim();
        let name = cs.strip_prefix('\\').unwrap_or(cs);
        let valid = name.chars().count() == 1
            || (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic()));
        if !valid {
            return Err(Error::parse(
                format!(r"Illegal control sequence name for \{decl}"),
                at,
            ));
        }
        let x = decl.contains('X');
        let args = if x {
            match self.optional_arg()? {
                Some((n, at)) => {
                    let n = n.trim();
                    if n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) {
                        return Err(Error::parse(
                            format!(r"Illegal number of parameters specified in \{decl}"),
                            at,
                        ));
                    }
                    match n.parse::<usize>() {
                        // As in TeX, at most nine.
                        Ok(n) if n <= 9 => n,
                        _ => {
                            return Err(Error::parse(
                                format!(r"Illegal number of parameters specified in \{decl}"),
                                at,
                            ));
                        }
                    }
                }
                None => 0,
            }
        } else {
            1
        };
        let pp = decl.ends_with("PP");
        let pre = if pp {
            self.parse_raw_arg()?
        } else {
            String::new()
        };
        let open = self.parse_raw_arg()?;
        let close = self.parse_raw_arg()?;
        let post = if pp {
            self.parse_raw_arg()?
        } else {
            String::new()
        };
        let body = if x {
            self.parse_raw_arg()?
        } else {
            "#1".to_string()
        };
        if self.is_defined(name) {
            return Err(Error::parse(
                format!(r"Command \{name} already defined"),
                at,
            ));
        }
        self.operators.borrow_mut().paired.insert(
            name.to_string(),
            Paired {
                args,
                pre,
                open,
                close,
                post,
                body,
            },
        );
        Ok(())
    }

    /// Replaces the macro use from `at` to the parser's position with its
    /// `expansion` and goes back to `at`, to read the expansion and what
    /// follows it as one input, as MathJax's parser does (its
    /// `ParseUtil.addArgs`, with a space where a control word would run
    /// into a letter, and its limits on substitutions and on the input).
    fn splice(&mut self, at: usize, expansion: &str) -> Result<(), Error> {
        // MathJax's maxBuffer.
        const MAX_BUFFER: usize = 5 * 1024;
        self.macros.set(self.macros.get() + 1);
        if self.macros.get() > MAX_MACROS {
            return Err(recursive_macro(at));
        }
        let rest = self.rest();
        let mut text = String::with_capacity(at + 1 + expansion.len() + 1 + rest.len());
        text.push_str(&self.src[..at]);
        push_joined(&mut text, expansion);
        push_joined(&mut text, rest);
        // What is left to read, as MathJax's buffer holds it.
        if text.len() - at > MAX_BUFFER {
            return Err(Error::parse(
                "MathJax internal buffer size exceeded; is there a recursive macro call?",
                at,
            ));
        }
        let inserted = text.len() - at - rest.len();
        let removed = self.pos - at;
        self.edits.push((at, removed, inserted));
        self.src = text.into();
        self.pos = at;
        Ok(())
    }

    /// `pos` in the source as given: before the expansions made since, or
    /// at the use whose expansion holds it.
    fn source_offset(&self, mut pos: usize) -> usize {
        for &(at, removed, inserted) in self.edits.iter().rev() {
            if pos >= at + inserted {
                pos = pos - inserted + removed;
            } else if pos > at {
                pos = at;
            }
        }
        pos
    }

    /// [`Parser::parse_source`] for a macro's expansion read as an argument,
    /// which may use macros in turn, but not without end.
    fn parse_expansion(&mut self, source: &str, at: usize) -> Result<Vec<Node>, Error> {
        // The expansion counts with the formula's (`splice`'s count).
        self.macros.set(self.macros.get() + 1);
        if self.macros.get() > MAX_MACROS {
            return Err(recursive_macro(at));
        }
        let mut sub = self.sub_parser(source);
        sub.parse_row(End::Input).map_err(|e| match e {
            Error::Parse { message, .. } => Error::parse(message, at),
            other => other,
        })
    }

    /// A paired delimiter `name` where an argument is read: its atoms in a
    /// group.
    #[inline(never)]
    fn paired_group(&mut self, name: &str) -> Result<Node, Error> {
        let at = self.pos;
        let source = self.paired_source(name)?;
        Ok(Node::Row(self.parse_expansion(&source, at)?))
    }

    /// The name of a command `\MakeAboxedCommand` made at the parser's
    /// position, if one.
    fn aboxed_at(&self) -> Option<String> {
        let rest = self.rest().strip_prefix('\\')?;
        let len = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        // A control symbol is its one character.
        let len = if len > 0 {
            len
        } else {
            rest.chars().next().map_or(0, char::len_utf8)
        };
        let name = &rest[..len];
        self.operators
            .borrow()
            .aboxed
            .contains_key(name)
            .then(|| name.to_string())
    }

    /// Whether `\name` is a command: one a definition made, or one the
    /// parser knows as its own (anything but an unknown command). Only a
    /// command of its own is parsed to see: a definition's use may define
    /// this one again, without end.
    fn is_defined(&self, name: &str) -> bool {
        let made = {
            let defs = self.operators.borrow();
            defs.paired.contains_key(name)
                || defs.aboxed.contains_key(name)
                || defs.operators.contains_key(name)
                || defs.arrows.contains_key(name)
        };
        let unknown = format!("unknown command '\\{name}'");
        made || match self.sub_parser(&format!("\\{name}")).parse_row(End::Input) {
            Ok(_) => true,
            Err(Error::Parse { message, .. }) => message != unknown,
            Err(_) => true,
        }
    }

    /// mathtools' `\mathtoolsset{key=value,...}` after its name, at `at`:
    /// MathJax's options, which last beyond the formula as its do; a key
    /// it does not have is an error, as MathJax's `keyvalOptions` gives.
    fn mathtools_set(&mut self, at: usize) -> Result<(), Error> {
        let text = self.parse_raw_arg()?;
        let mut set = Vec::new();
        for (key, value) in keyval(&text) {
            mt_option_check(&key, &value).map_err(|e| Error::parse(e, at))?;
            set.push((key, value.trim().to_string()));
        }
        self.operators.borrow_mut().mathtools.extend(set);
        Ok(())
    }

    /// A mathtools option's value as `\mathtoolsset` set it, if it did.
    fn mt_option(&self, key: &str) -> Option<String> {
        self.operators.borrow().mathtools.get(key).cloned()
    }

    /// A part of `\prescript` (`sup`, `sub` or `arg`): with mathtools'
    /// `prescript-pos-format` if set, `format{part}` in its place, as its
    /// `\MT_prescript_pos:{#1}` expands.
    fn prescript_part(&mut self, pos: &str) -> Result<Node, Error> {
        let format = self
            .mt_option(&format!("prescript-{pos}-format"))
            .filter(|f| !f.is_empty());
        let Some(format) = format else {
            return self.parse_atom();
        };
        self.skip_ws();
        let at = self.pos;
        let part = self.raw_command_arg()?;
        // In place of the part, read on with the formula, as the macro
        // expands: a \tag or \label in it is the equation's. In a group, as
        // the box mathtools measures it in, so a format that declares
        // (`\color{red}`, `\scriptstyle`) keeps to the part.
        self.splice(at, &format!("{{{format}{{{part}}}}}"))?;
        self.parse_atom()
    }

    /// Where `name` (of `kind`) is looked up, by the packages loaded and
    /// in MathJax's order (autoloading the package that has it if need be).
    fn provider(&self, kind: packages::Kind, name: &str) -> packages::Provider {
        self.operators.borrow_mut().packages.provider(kind, name)
    }

    /// Whether the formula's own definitions define `\name`, which MathJax
    /// looks up before any package.
    fn user_defined(&self, name: &str) -> bool {
        let defs = self.operators.borrow();
        defs.paired.contains_key(name)
            || defs.aboxed.contains_key(name)
            || defs.operators.contains_key(name)
            || defs.arrows.contains_key(name)
    }

    /// The name of the control word at the parser's position, if one.
    fn control_word_at(&self) -> Option<&str> {
        let rest = self.rest().strip_prefix('\\')?;
        let len = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        (len > 0).then(|| &rest[..len])
    }

    /// MathJax's `\require{package}` after its name, at `at`: loads the
    /// package for the rest of the formula and the formulas after it, as
    /// MathJax loads it for the rest of the page.
    #[inline(never)]
    fn require(&mut self, name: &str, at: usize) -> Result<(), Error> {
        let package = self.parse_raw_arg()?;
        let package = package.trim();
        if package.is_empty()
            || !package
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(Error::parse(
                format!(r"Argument for \{name} is not a valid package name"),
                at,
            ));
        }
        if NOT_REQUIRABLE.contains(&package) {
            return Err(Error::parse(
                format!(r#"Extension "{package}" is not allowed to be loaded"#),
                at,
            ));
        }
        // Registered after what is loaded so far, with its dependencies
        // first, as MathJax adds a required package's handlers after the
        // others: it does not replace what they define.
        match packages::package(package) {
            Some(p) => self.operators.borrow_mut().packages.register(p),
            None if packages::DEFAULT_PACKAGES.contains(&package) => {}
            None => {
                return Err(Error::parse(
                    format!(r#"Extension "{package}" is not available"#),
                    at,
                ));
            }
        }
        Ok(())
    }

    /// A mathtools option that is a dimension, if set to one.
    fn mt_length(&self, key: &str) -> Option<Length> {
        let value = self.mt_option(key).filter(|v| !v.trim().is_empty())?;
        Some(Length {
            em: dimen(&value, 0).ok()?,
            unit: length_unit(&value),
        })
    }

    /// `length` in em of the current font size, as rows' gaps are kept:
    /// an absolute length is the same at any size (as [`Parser::jot`]).
    fn font_relative(&self, length: Length) -> f32 {
        if length.unit == LengthUnit::Absolute {
            length.em / self.size
        } else {
            length.em
        }
    }

    /// A mathtools option that is `true` or `false`, `false` by default.
    fn mt_flag(&self, key: &str) -> bool {
        self.mt_option(key).is_some_and(|v| v == "true")
    }

    /// mathtools' `\MakeAboxedCommand\cmd\box` after its name, at `at`
    /// (MathJax's `*` for a box of math): `\cmd` is `\Aboxed` with `\box`.
    fn make_aboxed(&mut self, at: usize) -> Result<(), Error> {
        self.skip_ws();
        let math = self.peek() == Some('*');
        if math {
            self.bump();
        }
        let cs = |p: &mut Self| -> Result<String, Error> {
            let cs = p.raw_command_arg()?;
            let cs = cs.trim();
            let name = cs.strip_prefix('\\').unwrap_or(cs);
            let valid = name.chars().count() == 1
                || (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic()));
            if !valid {
                return Err(Error::parse(
                    r"Illegal control sequence name for \MakeAboxedCommand",
                    at,
                ));
            }
            Ok(name.to_string())
        };
        let name = cs(self)?;
        let boxer = cs(self)?;
        if self.is_defined(&name) {
            return Err(Error::parse(
                format!(r"Command \{name} already defined"),
                at,
            ));
        }
        self.operators
            .borrow_mut()
            .aboxed
            .insert(name, (format!("\\{boxer}"), math));
        Ok(())
    }

    /// The name of the paired delimiter at the parser's position, if one.
    fn paired_at(&self) -> Option<String> {
        let rest = self.rest().strip_prefix('\\')?;
        let len = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let len = if len > 0 {
            len
        } else {
            rest.chars().next().map_or(0, char::len_utf8)
        };
        let name = &rest[..len];
        self.operators
            .borrow()
            .paired
            .contains_key(name)
            .then(|| name.to_string())
    }

    /// The source a use of the paired delimiter `name` expands to, its
    /// star, size and arguments read: mathtools' wrappers,
    /// `\mathopen{}\mathclose{\left open body \right close}` starred,
    /// `\mathopen{\sizel open} body \mathclose{\sizer close}` with a size,
    /// `\mathopen open body \mathclose close` without (a `.` left out),
    /// `\delimsize` in the body being `\middle`, the size, or nothing.
    fn paired_source(&mut self, name: &str) -> Result<String, Error> {
        let paired = self
            .operators
            .borrow()
            .paired
            .get(name)
            .cloned()
            .expect("defined");
        self.skip_ws();
        let star = self.peek() == Some('*');
        if star {
            self.bump();
        }
        let size = if star {
            None
        } else {
            self.optional_arg()?
                .map(|(s, _)| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let mut args = Vec::with_capacity(paired.args);
        for _ in 0..paired.args {
            args.push(self.raw_command_arg()?);
        }
        let substitute = |text: &str| -> String {
            let mut out = String::with_capacity(text.len());
            let mut chars = text.chars().peekable();
            while let Some(c) = chars.next() {
                match (c, chars.peek()) {
                    // A control symbol (`\#`) is one token, not a `#`.
                    ('\\', Some(_)) => {
                        out.push(c);
                        out.extend(chars.next());
                    }
                    ('#', Some(d)) if d.is_ascii_digit() && *d != '0' => {
                        let k = d.to_digit(10).expect("a digit") as usize;
                        chars.next();
                        let arg = args.get(k - 1).map_or("", String::as_str);
                        push_joined(&mut out, arg);
                        // TeX substitutes tokens: a control word ending the
                        // argument, or before an empty one, stays one before
                        // a letter of the body.
                        if ends_in_control_word(&out)
                            && chars.peek().is_some_and(|c| c.is_ascii_alphabetic())
                        {
                            out.push(' ');
                        }
                    }
                    ('#', Some('#')) => {
                        chars.next();
                        out.push('#');
                    }
                    _ => out.push(c),
                }
            }
            out
        };
        let delimsize = if star {
            r"\middle"
        } else {
            size.as_deref().unwrap_or("")
        };
        let body = self.delimsize_in(&substitute(&paired.body), delimsize);
        let (pre, post) = (substitute(&paired.pre), substitute(&paired.post));
        let (open, close) = (paired.open.trim(), paired.close.trim());
        // The pieces, joined as tokens: a control word stays one.
        let (open_part, close_part) = if star {
            (
                format!(r"\mathopen{{}}\mathclose{{\left{open} "),
                format!(r"\right{close}}}"),
            )
        } else if let Some(size) = &size {
            (
                format!(r"\mathopen{{{size}l{open}}}"),
                format!(r"\mathclose{{{size}r{close}}}"),
            )
        } else {
            let open = if open == "." {
                String::new()
            } else {
                format!(r"\mathopen{{{open}}}")
            };
            let close = if close == "." {
                String::new()
            } else {
                format!(r"\mathclose{{{close}}}")
            };
            (open, close)
        };
        let mut out = String::new();
        for piece in [&pre, &open_part, &body, &close_part, &post] {
            push_joined(&mut out, piece);
        }
        Ok(out)
    }

    /// `text`, a paired delimiter's body, with each `\delimsize` in it
    /// `with`, as mathtools sets `\delimsize` for the body; but a nested
    /// paired delimiter's use is kept as it is, as that delimiter sets
    /// its own for its arguments.
    fn delimsize_in(&self, text: &str, with: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(i) = rest.find('\\') {
            out.push_str(&rest[..i]);
            let after = &rest[i + 1..];
            let letters = after
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(after.len());
            // A control symbol (`\\`, `\{`) is one token.
            let len = if letters > 0 {
                letters
            } else {
                after.chars().next().map_or(0, char::len_utf8)
            };
            let name = &after[..len];
            if name == "delimsize" {
                push_joined(&mut out, with);
                // A control word ends before a letter that followed it.
                if ends_in_control_word(&out)
                    && after[len..].starts_with(|c: char| c.is_ascii_alphabetic())
                {
                    out.push(' ');
                }
                rest = &after[len..];
                continue;
            }
            let token = 1 + len;
            let used = if self.operators.borrow().paired.contains_key(name) {
                self.paired_use_len(&rest[i..], name).unwrap_or(token)
            } else {
                token
            };
            out.push_str(&rest[i..i + used]);
            rest = &rest[i + used..];
        }
        out.push_str(rest);
        out
    }

    /// The length of the use of the paired delimiter `name` that `text`
    /// starts with, read as [`Parser::paired_source`] reads it; `None` if
    /// it lacks its arguments.
    fn paired_use_len(&self, text: &str, name: &str) -> Option<usize> {
        let args = self.operators.borrow().paired.get(name)?.args;
        let mut sub = Parser {
            pos: 1 + name.len(),
            ..self.sub_parser(text)
        };
        sub.skip_ws();
        if sub.peek() == Some('*') {
            sub.bump();
        } else {
            sub.optional_arg().ok()?;
        }
        for _ in 0..args {
            sub.raw_command_arg().ok()?;
        }
        Some(sub.pos)
    }

    /// Parses `\DeclareMathOperator[*]{\name}{text}` after its name.
    fn declare_operator(&mut self, at: usize) -> Result<(), Error> {
        let limits = self.peek() == Some('*');
        if limits {
            self.bump();
        }
        self.skip_ws();
        let name_at = self.pos;
        let name = if self.peek() == Some('\\') {
            self.bump();
            match self.peek() {
                Some(c) if c.is_ascii_alphabetic() => self.command_name(name_at)?.to_string(),
                Some(c) => {
                    self.bump();
                    c.to_string()
                }
                None => String::new(),
            }
        } else {
            let arg = self.parse_raw_arg()?;
            let arg = arg.trim();
            arg.strip_prefix('\\').unwrap_or(arg).to_string()
        };
        let valid = name.chars().count() == 1
            || (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic()));
        if !valid {
            return Err(Error::parse(
                r"illegal control sequence name for \DeclareMathOperator",
                at,
            ));
        }
        let text = self.parse_text_arg()?;
        self.operators
            .borrow_mut()
            .operators
            .insert(name, (text, limits));
        Ok(())
    }

    /// An extensible arrow `ch` with `\xrightarrow[under]{over}`'s
    /// arguments and amsmath's `\ext@arrow` spaces `kerns`.
    fn ext_arrow(&mut self, ch: char, kerns: [u16; 4]) -> Result<Node, Error> {
        self.mt_arrow(ch, kerns, kerns, None, (false, false))
    }

    /// [`Parser::ext_arrow`] as mathtools builds its arrows: the label
    /// under spaced by `under_kerns`, the arrow at least as wide as
    /// `natural`, and `\ ` before and after each label as `pad` says.
    fn mt_arrow(
        &mut self,
        ch: char,
        kerns: [u16; 4],
        under_kerns: [u16; 4],
        natural: Option<char>,
        pad: (bool, bool),
    ) -> Result<Node, Error> {
        let at = self.pos;
        let under = match self.optional_arg()? {
            Some((text, at)) => Some(Node::Row(self.parse_source(&text, at)?)),
            None => None,
        };
        let over = self.parse_atom()?;
        let over = (!matches!(&over, Node::Row(items) if items.is_empty())).then_some(over);
        // mathtools' `{\ #1}`: the label is never empty then.
        let padded = |label: Option<Node>, parser: &Self| -> Result<Option<Box<Node>>, Error> {
            if !pad.0 && !pad.1 {
                return Ok(label.map(Box::new));
            }
            let space = || parser.parse_source(r"\ ", at);
            let mut items = Vec::new();
            if pad.0 {
                items.extend(space()?);
            }
            items.extend(label);
            if pad.1 {
                items.extend(space()?);
            }
            Ok(Some(Box::new(Node::Row(items))))
        };
        let (over, under) = (padded(over, self)?, padded(under, self)?);
        Ok(Node::XArrow {
            ch,
            over,
            under,
            kerns,
            under_kerns,
            natural,
        })
    }

    /// mathtools' multlined options: `[pos][width]`, or `[width]` alone.
    fn multlined_options(&mut self) -> Result<(Position, Option<Length>), Error> {
        let position = |p: &str| match p {
            "t" => Some(Position::Top),
            "c" => Some(Position::Center),
            "b" => Some(Position::Bottom),
            _ => None,
        };
        let width = |w: &str, at: usize| -> Result<Option<Length>, Error> {
            if w.trim().is_empty() {
                return Ok(None);
            }
            let em = dimen(w, at).map_err(|_| {
                Error::parse(r"Width for \begin{multlined} must be a dimension", at)
            })?;
            Ok(Some(Length {
                em,
                unit: length_unit(w),
            }))
        };
        // Their defaults, mathtools' `multlined-pos` and `multlined-width`.
        let default_position = self
            .mt_option("multlined-pos")
            .and_then(|p| position(&p))
            .unwrap_or(Position::Center);
        let default_width = self.mt_length("multlined-width");
        let Some((first, at)) = self.optional_arg()? else {
            return Ok((default_position, default_width));
        };
        if let Some(p) = position(first.trim()) {
            let w = match self.optional_arg()? {
                Some((w, at)) => width(&w, at)?,
                None => default_width,
            };
            return Ok((p, w));
        }
        Ok((default_position, width(&first, at)?))
    }

    /// The `[l]`, `[c]` or `[r]` of mathtools' matrices (`c` if none).
    fn mt_column_align(&mut self, default: &str) -> Result<ColumnAlign, Error> {
        let at = self.pos;
        let (a, at) = self.optional_arg()?.unwrap_or((default.to_string(), at));
        Ok(match a.trim() {
            "l" => ColumnAlign::Left,
            "c" => ColumnAlign::Center,
            "r" => ColumnAlign::Right,
            other => {
                return Err(Error::parse(format!("illegal pream-token ({other})"), at));
            }
        })
    }

    /// mathtools' `[\displaystyle]` style option: the style, or `None`
    /// (the current one) if none or another is given, as MathJax ignores it.
    fn mt_style_option(&mut self) -> Result<Option<Style>, Error> {
        Ok(self
            .optional_arg()?
            .and_then(|(text, _)| match style_command(text.trim()) {
                Some((name, style)) if text.trim().len() == name.len() + 1 => Some(style),
                _ => None,
            }))
    }

    /// The single atom `source` expands to (a macro's body), in place of
    /// the command.
    fn expand(&self, source: &str, at: usize) -> Result<Node, Error> {
        let mut nodes = self.parse_source(source, at)?;
        Ok(if nodes.len() == 1 {
            nodes.remove(0)
        } else {
            Node::Row(nodes)
        })
    }

    /// Parses MathJax's `\Newextarrow{\cs}{before,after}{char}` after its
    /// name: an extensible arrow `\cs`, lasting beyond the formula.
    fn new_ext_arrow(&mut self) -> Result<(), Error> {
        let at = self.pos;
        // As MathJax's GetArgument, untrimmed: `{ \cs }` is not a name.
        let cs = self.raw_command_arg()?;
        let spaces = self.parse_raw_arg()?;
        let chr = self.parse_raw_arg()?;
        let name = cs.strip_prefix('\\').filter(|n| {
            n.chars().count() == 1 || (!n.is_empty() && n.chars().all(|c| c.is_ascii_alphabetic()))
        });
        let Some(name) = name else {
            return Err(Error::parse(
                r"First argument to \Newextarrow must be a control sequence name",
                at,
            ));
        };
        let spaces = spaces
            .split_once(',')
            .filter(|(a, b)| {
                [a, b]
                    .iter()
                    .all(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()))
            })
            .and_then(|(a, b)| Some((a.parse::<u16>().ok()?, b.parse::<u16>().ok()?)));
        let Some((before, after)) = spaces else {
            return Err(Error::parse(
                r"Second argument to \Newextarrow must be two integers separated by a comma",
                at,
            ));
        };
        let code = match chr.get(..2) {
            Some("0x" | "0X") if chr.len() > 2 => u32::from_str_radix(&chr[2..], 16).ok(),
            _ if !chr.is_empty() && chr.chars().all(|c| c.is_ascii_digit()) => chr.parse().ok(),
            _ => None,
        };
        let Some(ch) = code.and_then(char::from_u32) else {
            return Err(Error::parse(
                r"Third argument to \Newextarrow must be a unicode character number",
                at,
            ));
        };
        self.operators
            .borrow_mut()
            .arrows
            .insert(name.to_string(), (ch, before, after));
        Ok(())
    }

    /// An argument as TeX reads one: a group's text, or a single token, a
    /// control sequence whole (`\cs`).
    fn raw_command_arg(&mut self) -> Result<String, Error> {
        self.skip_ws();
        let start = self.pos;
        if self.peek() == Some('\\') {
            self.bump();
            match self.peek() {
                Some(c) if c.is_ascii_alphabetic() => {
                    self.command_name(start)?;
                }
                Some(_) => {
                    self.bump();
                }
                None => {}
            }
            return Ok(self.src[start..self.pos].to_string());
        }
        // The group's text as it is: trimming could split a control space.
        self.parse_raw_arg()
    }

    /// The source braket.sty makes of `\name{arg}` (with MathJax's
    /// `\ketbra` and `\Ketbra`, which braket.sty lacks, as MathJax defines
    /// them). `\Braket` and `\Set` take each `|` in the argument (outside
    /// inner braces) for a `\middle|` between groups, `||` and `\|` for a
    /// `\middle\|`, spaced by `\,` or `\;`; `\set` takes each `|` for a
    /// `\mid` between groups.
    fn braket(&mut self, name: &str) -> Result<String, Error> {
        let arg = self.raw_command_arg()?;
        let bars = |middle: &dyn Fn(bool) -> String, double: bool| -> String {
            let mut out = String::from("{");
            let mut depth = 0usize;
            let mut chars = arg.char_indices().peekable();
            while let Some((_, c)) = chars.next() {
                match c {
                    '\\' => {
                        let next = chars.next().map(|(_, n)| n);
                        if depth == 0 && double && next == Some('|') {
                            out.push_str(&middle(true));
                        } else {
                            out.push('\\');
                            out.extend(next);
                        }
                    }
                    '{' => {
                        depth += 1;
                        out.push(c);
                    }
                    '}' => {
                        depth = depth.saturating_sub(1);
                        out.push(c);
                    }
                    '|' if depth == 0 => {
                        // \@ifnextchar: `|`, spaces skipped, then `|`.
                        let mut look = chars.clone();
                        while look.peek().is_some_and(|(_, n)| n.is_whitespace()) {
                            look.next();
                        }
                        if double && look.peek().is_some_and(|(_, n)| *n == '|') {
                            look.next();
                            chars = look;
                            out.push_str(&middle(true));
                        } else {
                            out.push_str(&middle(false));
                        }
                    }
                    _ => out.push(c),
                }
            }
            out.push('}');
            out
        };
        Ok(match name {
            "bra" => format!(r"\mathinner{{\langle{{{arg}}}|}}"),
            "ket" => format!(r"\mathinner{{|{{{arg}}}\rangle}}"),
            "braket" => format!(r"\mathinner{{\langle{{{arg}}}\rangle}}"),
            // A space ends \langle, as TeX's tokens end before #1.
            "Bra" => format!(r"\left\langle {arg}\right|"),
            "Ket" => format!(r"\left|{arg}\right\rangle"),
            "ketbra" => {
                let second = self.raw_command_arg()?;
                format!(r"{{\vert {{{arg}}} \rangle\langle {{{second}}} \vert}}")
            }
            "Ketbra" => {
                let second = self.raw_command_arg()?;
                format!(
                    r"{{\left\vert {{{arg}}} \right\rangle\left\langle {{{second}}} \right\vert}}"
                )
            }
            "Braket" => {
                let body = bars(
                    &|double| {
                        let bar = if double { r"\|" } else { "|" };
                        format!(r"}}\,\middle{bar}\,{{")
                    },
                    true,
                );
                format!(r"\left\langle{body}\right\rangle")
            }
            "Set" => {
                let body = bars(
                    &|double| {
                        let bar = if double { r"\|" } else { "|" };
                        format!(r"}}\;\middle{bar}\;{{")
                    },
                    true,
                );
                format!(r"\left\{{\:{body}\:\right\}}")
            }
            "set" => {
                let body = bars(&|_| r"}\mid{".to_string(), false);
                format!(r"\mathinner{{\lbrace\,{body}\,\rbrace}}")
            }
            _ => unreachable!("braket command"),
        })
    }

    /// Parses `\newcolumntype{c}[n]{spec}` after its name (array.sty, as
    /// MathJax has it): a column type `c` that stands for `spec`, its `#1`
    /// to `#n` replaced by the arguments that follow `c`.
    fn new_column_type(&mut self, at: usize) -> Result<(), Error> {
        let name = self.parse_raw_arg()?;
        let mut chars = name.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return Err(Error::parse(
                format!("column specifier must be exactly one character: {name}"),
                at,
            ));
        };
        let n = match self.optional_arg()? {
            None => 0,
            Some((n, _)) => {
                let n = n.trim();
                if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(Error::parse(
                        format!(
                            r"the number of arguments of \newcolumntype must be an integer, not '{n}'"
                        ),
                        at,
                    ));
                }
                // TeX's macros have at most nine parameters.
                match n.parse::<usize>() {
                    Ok(k) if k <= 9 => k,
                    _ => {
                        return Err(Error::parse(
                            r"\newcolumntype takes at most 9 arguments",
                            at,
                        ));
                    }
                }
            }
        };
        let spec = self.parse_raw_arg()?;
        self.operators.borrow_mut().columns.insert(c, (n, spec));
        Ok(())
    }

    /// Reads the `\breakAlign{type}{align}`s at the start of a cell, row
    /// `row` and column `column` of an alignment: MathJax's vertical
    /// alignment of cells it breaks into lines. As in TeX, the cells of an
    /// alignment are not broken here, so it has no effect; its arguments
    /// and place are checked as MathJax checks them.
    fn break_align(&mut self, row: usize, column: usize) -> Result<(), Error> {
        loop {
            self.skip_ws();
            let at = self.pos;
            if !self.eat_command("breakAlign") {
                return Ok(());
            }
            let kind = self.parse_text_arg()?;
            let align = self.parse_raw_arg()?;
            let (most, misplaced) = match kind.as_str() {
                "c" => (1, false),
                "r" => (usize::MAX, column > 0),
                "t" => (usize::MAX, row > 0 || column > 0),
                _ => {
                    return Err(Error::parse(
                        r"first argument to \breakAlign must be one of c, r, or t",
                        at,
                    ));
                }
            };
            if misplaced {
                let place = if kind == "r" {
                    "an alignment row"
                } else {
                    "an alignment"
                };
                return Err(Error::parse(
                    format!(r"\breakAlign{{{kind}}} must be at the beginning of {place}"),
                    at,
                ));
            }
            let letters: Vec<char> = align.chars().filter(|c| !c.is_whitespace()).collect();
            if let Some(bad) = letters.iter().find(|c| !matches!(c, 't' | 'b' | 'm' | 'c')) {
                return Err(Error::parse(
                    format!("invalid alignment character: {bad}"),
                    at,
                ));
            }
            if letters.len() > most {
                return Err(Error::parse(
                    format!("too many alignment characters: {align}"),
                    at,
                ));
            }
        }
    }

    /// Parses one atom: a character, a group, or a command with its
    /// arguments.
    ///
    /// Every level of nesting goes through here (the parser's recursion),
    /// so this is where its depth is bounded, and its frame is kept small.
    fn parse_atom(&mut self) -> Result<Node, Error> {
        crate::stack::grown(|| self.parse_atom_here())
    }

    /// [`Parser::parse_atom`] on the stack as it is.
    fn parse_atom_here(&mut self) -> Result<Node, Error> {
        self.skip_ws();
        let start = self.pos;
        if self.depth >= MAX_DEPTH {
            return Err(too_deep(start));
        }
        self.depth += 1;
        let atom = match self.bump() {
            Some('{') => self.parse_row(End::Brace).map(group),
            Some('\\') => self.parse_command(start),
            c => self.char_atom(c, start),
        };
        self.depth -= 1;
        atom
    }

    /// The atom of the character `c` (read at `start`), or the error.
    #[inline(never)]
    fn char_atom(&self, c: Option<char>, start: usize) -> Result<Node, Error> {
        match c {
            None => Err(Error::parse("expected an argument", start)),
            Some(c @ ('}' | '^' | '_')) => Err(Error::parse(format!("unexpected '{c}'"), start)),
            // mathtools' `centercolon`: `:` is \vcentcolon.
            Some(':')
                if self.mt_flag("centercolon")
                    && self.operators.borrow().packages.has("mathtools") =>
            {
                self.expand(r"\mathrel{\mathop\ordinarycolon}", start)
            }
            Some(c) => {
                let (ch, class, kind) = symbols::classify_char(c);
                let ch = symbols::styled(ch, kind, self.font, self.bold);
                Ok(Node::Symbol { ch, class })
            }
        }
    }

    /// `\parbox`'s `[pos]` and `{width}`.
    #[inline(never)]
    fn parbox_options(&mut self) -> Result<(Position, Length), Error> {
        let at = self.pos;
        let position = match self.optional_arg()?.as_ref().map(|(p, _)| p.trim()) {
            None | Some("c" | "m") => Position::Center,
            Some("t") => Position::Top,
            Some("b") => Position::Bottom,
            Some(other) => {
                return Err(Error::parse(
                    format!("unknown \\parbox position '{other}'"),
                    at,
                ));
            }
        };
        Ok((position, self.read_length()?))
    }

    /// The colors of `\colorbox` and `\fcolorbox` (`name`): the background
    /// and the frame's.
    #[inline(never)]
    fn colorbox_colors(&mut self, name: &str) -> Result<(Color, Option<Color>), Error> {
        // The background's model defaults to the frame's.
        let (rule_color, model) = if name == "fcolorbox" {
            let (color, model) = self.parse_color("")?;
            (Some(color), model)
        } else {
            (None, String::new())
        };
        let (background, _) = self.parse_color(&model)?;
        Ok((background, rule_color))
    }

    /// The `[width][pos]` of `\framebox`, `\makebox` and `\mathmakebox`, if
    /// given: an empty width is the natural width.
    #[inline(never)]
    fn box_options(&mut self) -> Result<Option<(Option<Length>, ColumnAlign)>, Error> {
        let width = match self.optional_arg()? {
            Some((w, at)) if !w.trim().is_empty() => Some(Length {
                em: dimen(&w, at)?,
                unit: length_unit(&w),
            }),
            Some(_) => None,
            None => return Ok(None),
        };
        let align = match self.optional_arg()?.map(|(p, _)| p) {
            Some(p) if p.trim() == "l" => ColumnAlign::Left,
            Some(p) if p.trim() == "r" => ColumnAlign::Right,
            _ => ColumnAlign::Center,
        };
        Ok(Some((width, align)))
    }

    /// `\enclose`'s notations and `[attributes]`.
    #[inline(never)]
    fn enclose_args(&mut self) -> Result<(Vec<Notation>, EncloseOptions), Error> {
        let notations = notations(&self.parse_raw_arg()?);
        let options = self.optional_arg()?.map(|(o, _)| o).unwrap_or_default();
        Ok((notations, EncloseOptions::read(&options)))
    }

    /// The degree `[n]` of `\sqrt`, if given.
    #[inline(never)]
    fn root_degree(&mut self) -> Result<Option<Node>, Error> {
        let before = self.pos;
        self.skip_ws();
        if self.peek() != Some('[') {
            self.pos = before;
            return Ok(None);
        }
        let (degree, at) = self.optional_arg()?.unwrap_or_default();
        self.parse_degree(&degree, at).map(Some)
    }

    /// The alignment `[l]`, `[c]` or `[r]` of `\cfrac`'s numerator.
    #[inline(never)]
    fn cfrac_align(&mut self) -> Result<ColumnAlign, Error> {
        Ok(match self.optional_arg()? {
            None => ColumnAlign::Center,
            Some((a, at)) => match a.trim() {
                "l" => ColumnAlign::Left,
                "r" => ColumnAlign::Right,
                "c" | "" => ColumnAlign::Center,
                other => {
                    return Err(Error::parse(
                        format!(r"illegal alignment '{other}' in \cfrac"),
                        at,
                    ));
                }
            },
        })
    }

    /// Reads a command name after `\`: a run of letters, or one other character.
    fn command_name(&mut self, start: usize) -> Result<Rc<str>, Error> {
        let src = Rc::clone(&self.src);
        let name_start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.bump();
        }
        // TeX reads a line end (and a tab) as a space, so `\` before one is
        // the control space `\ `, as MathJax's GetCS reads it too.
        if self.pos == name_start && matches!(self.peek(), Some('\n' | '\r' | '\t')) {
            if self.bump() == Some('\r') && self.peek() == Some('\n') {
                self.bump();
            }
            return Ok(" ".into());
        }
        if self.pos == name_start && self.bump().is_none() {
            return Err(Error::parse("expected a command name after '\\'", start));
        }
        Ok(src[name_start..self.pos].into())
    }

    /// Parses a command after its `\`.
    ///
    /// Each level of nesting passes through here, so this frame is paid
    /// once per level: it only looks up the command's parser and calls it.
    /// The parsers are functions of their own (closures that capture
    /// nothing), each with its own frame, and only the one in use is on
    /// the stack. (In a debug build, one function's frame holds every
    /// arm's locals and temporaries side by side.)
    fn parse_command(&mut self, start: usize) -> Result<Node, Error> {
        let name = self.command_name(start)?;
        let command = self.command(&name);
        command(self, &name, start)
    }

    /// The parser of the command `\name`: what it reads after the name.
    fn command(&self, name: &str) -> Command {
        if name == "require" {
            return |p, name, at| {
                p.require(name, at)?;
                Ok(Node::Row(Vec::new()))
            };
        }
        {
            let defs = self.operators.borrow();
            // A paired delimiter where an argument is read: its atoms in
            // a group.
            if defs.paired.contains_key(name) {
                return |p, name, _| p.paired_group(name);
            }
            if defs.arrows.contains_key(name) {
                return |p, name, _| {
                    // MathJax's xArrow: the labels `before` and `after` mu
                    // from their ends, and measured with them.
                    let (ch, before, after) = p.operators.borrow().arrows[name];
                    p.ext_arrow(ch, [before, after, before, after])
                };
            }
            if defs.operators.contains_key(name) {
                return |p, name, _| {
                    let (text, limits) = p.operators.borrow().operators[name].clone();
                    Ok(Node::Operator {
                        op: Operator::Name(text),
                        limits: if limits {
                            Limits::Display
                        } else {
                            Limits::Never
                        },
                    })
                };
            }
        }
        // Then the packages, in MathJax's order, after the formula's own
        // definitions, which MathJax looks up first (its newcommand table).
        match self.provider(packages::Kind::Macro, name) {
            packages::Provider::Missing => {
                return |_, name, start| Err(unknown_command(name, start));
            }
            packages::Provider::Package("physics") => {
                return physics::command(name).expect("a physics command");
            }
            _ => {}
        }
        match name {
            "vbox" | "vtop" | "vcenter" => |p, name, _| {
                // MathJax: the box is \hsize wide if \hsize is set, around
                // it or in it.
                p.skip_ws();
                let group = p.peek() == Some('{');
                let body = Box::new(p.parse_atom()?);
                let width = if group { p.closed_hsize } else { p.hsize };
                Ok(Node::VBox {
                    body,
                    position: match name {
                        "vtop" => Position::Top,
                        "vcenter" => Position::Center,
                        _ => Position::Bottom,
                    },
                    width,
                })
            },
            "moveleft" | "moveright" => |p, name, _| {
                // MathJax: the next atom moved by the dimension, its width
                // unchanged.
                let d = p.read_length()?;
                Ok(Node::Shift {
                    dx: if name == "moveright" { d } else { -d },
                    dy: Length::default(),
                    body: Box::new(p.parse_atom()?),
                })
            },
            "nonscript" => |_, _, _| Ok(Node::NonScript),
            "parbox" => |p, _, _| {
                // MathJax's \parbox[pos]{width}{text} (LaTeX's, without the
                // height and inner position).
                let (position, width) = p.parbox_options()?;
                let text = p.parse_raw_arg()?;
                let text = p.paragraph_text(&text, None)?;
                Ok(Node::ParBox {
                    text,
                    width,
                    position,
                    strut: (0.0, 0.0),
                })
            },
            // Plain TeX: \discretionary{\thinspace\the\textfont2\char2}{}{}.
            "*" => |_, _, _| {
                Ok(Node::Discretionary {
                    pre_break: Box::new(Node::Row(vec![
                        Node::Space(1.0 / 6.0),
                        Node::Symbol {
                            ch: '×',
                            class: AtomClass::Ord,
                        },
                    ])),
                })
            },
            // MathJax's \array{...}: plain TeX's \matrix.
            "array" => |p, _, start| p.plain_alignment("matrix", start),
            "frac" => |p, _, _| {
                let num = Box::new(p.parse_atom()?);
                let den = Box::new(p.parse_atom()?);
                Ok(Node::Frac { num, den })
            },
            "sqrt" => |p, _, _| {
                let degree = p.root_degree()?;
                let radicand = Box::new(p.parse_atom()?);
                Ok(match degree {
                    Some(degree) => Node::Root {
                        degree: Box::new(degree),
                        radicand,
                    },
                    None => Node::Sqrt(radicand),
                })
            },
            "overline" => |p, _, _| Ok(Node::Overline(Box::new(p.parse_atom()?))),
            "underline" => |p, _, _| Ok(Node::Underline(Box::new(p.parse_atom()?))),
            "overbrace"
            | "underbrace"
            | "overparen"
            | "underparen"
            | "underrightarrow"
            | "underleftarrow"
            | "underleftrightarrow" => |p, name, _| {
                let (ch, limits) = match name {
                    "overbrace" => ('⏞', true),
                    "underbrace" => ('⏟', true),
                    "overparen" => ('⏜', true),
                    "underparen" => ('⏝', true),
                    "underrightarrow" => ('→', false),
                    "underleftarrow" => ('←', false),
                    _ => ('↔', false),
                };
                Ok(Node::Brace {
                    body: Box::new(p.parse_atom()?),
                    over: name.starts_with("over"),
                    ch,
                    limits,
                })
            },
            "overunderset" => |p, _, _| {
                let over = Box::new(p.parse_atom()?);
                let under = Box::new(p.parse_atom()?);
                let base = p.parse_atom()?;
                let class = stack_class(&base);
                Ok(Node::Stack {
                    base: Box::new(base),
                    over: Some(over),
                    under: Some(under),
                    class,
                })
            },
            "stackbin" => |p, _, _| {
                let over = Box::new(p.parse_atom()?);
                Ok(Node::Stack {
                    base: Box::new(p.parse_atom()?),
                    over: Some(over),
                    under: None,
                    class: AtomClass::Bin,
                })
            },
            "buildrel" => |p, name, _| {
                // Plain TeX's `\buildrel top \over bottom`.
                let at = p.pos;
                let top = p.until_command("over", name, at)?;
                let over = Box::new(Node::Row(p.parse_source(&top, at)?));
                Ok(Node::Stack {
                    base: Box::new(p.parse_atom()?),
                    over: Some(over),
                    under: None,
                    class: AtomClass::Rel,
                })
            },
            // amsmath's \xrightarrow and \xleftarrow, and extpfeil's
            // arrows: \ext@arrow with the package's spaces in mu (before
            // and after each label, then before and after it when the
            // arrow is measured).
            "xrightarrow" => |p, _, _| p.ext_arrow('→', ARROW_0359),
            "xleftarrow" => |p, _, _| p.ext_arrow('←', ARROW_3095),
            "xtwoheadrightarrow" => |p, _, _| p.ext_arrow('\u{21A0}', [0, 5, 40, 0]),
            "xtwoheadleftarrow" => |p, _, _| p.ext_arrow('\u{219E}', [5, 0, 0, 40]),
            "xmapsto" => |p, _, _| p.ext_arrow('\u{21A6}', [0, 5, 9, 9]),
            "xlongequal" => |p, _, _| p.ext_arrow('=', [5, 5, 9, 9]),
            "xtofrom" => |p, _, _| p.ext_arrow('\u{21C4}', [5, 5, 40, 0]),
            // mathtools' arrows (\ext@arrow, with its spaces and labels).
            "xleftrightarrow" => |p, _, _| p.ext_arrow('↔', ARROW_3095),
            "xLeftarrow" => |p, _, _| p.mt_arrow('⇐', ARROW_0055, ARROW_0055, None, (true, false)),
            "xRightarrow" => |p, _, _| p.mt_arrow('⇒', ARROW_0055, ARROW_0055, None, (false, true)),
            "xLeftrightarrow" => {
                |p, _, _| p.mt_arrow('⇔', ARROW_0055, ARROW_0055, None, (true, true))
            }
            "xhookleftarrow" => |p, _, _| p.ext_arrow('↩', ARROW_3095),
            "xhookrightarrow" => |p, _, _| p.ext_arrow('↪', ARROW_3095),
            "xrightharpoondown" => |p, _, _| p.ext_arrow('⇁', ARROW_0359),
            "xrightharpoonup" => |p, _, _| p.ext_arrow('⇀', ARROW_0359),
            "xleftharpoondown" => |p, _, _| p.ext_arrow('↽', ARROW_3095),
            "xleftharpoonup" => |p, _, _| p.ext_arrow('↼', ARROW_3095),
            // Two arrows, each with one label (and the other's phantom):
            // over the upper with its spaces, under the lower with its.
            "xleftrightharpoons" => {
                |p, _, _| p.mt_arrow('⇋', ARROW_3095, ARROW_0359, None, (false, false))
            }
            "xrightleftharpoons" => {
                |p, _, _| p.mt_arrow('⇌', ARROW_0359, ARROW_3095, None, (false, false))
            }
            // As wide as \longrightarrow at least (its fill's natural width).
            "xlongrightarrow" => {
                |p, _, _| p.mt_arrow('→', ARROW_0359, ARROW_0359, Some('⟶'), (false, false))
            }
            "xlongleftarrow" => {
                |p, _, _| p.mt_arrow('←', ARROW_3095, ARROW_3095, Some('⟵'), (false, false))
            }
            "xLongrightarrow" => {
                |p, _, _| p.mt_arrow('⇒', ARROW_0359, ARROW_0359, Some('⟹'), (false, true))
            }
            "xLongleftarrow" => {
                |p, _, _| p.mt_arrow('⇐', ARROW_3095, ARROW_3095, Some('⟸'), (true, false))
            }
            // mathtools' commands.
            name if is_mt_command(name) => mt_command(name),
            // centernot.sty: \not centered on the argument, a relation
            // (\mathrel); MathJax's slash is U+29F8 (its \not's).
            "centernot" => |p, _, _| {
                let base = p.parse_atom()?;
                Ok(Node::CenterOver {
                    base: Box::new(base),
                    over: Box::new(Node::Symbol {
                        ch: '\u{29F8}',
                        class: AtomClass::Ord,
                    }),
                    class: AtomClass::Rel,
                })
            },
            // MathJax's \centerOver{base}{over}: of the base's class.
            "centerOver" => |p, _, _| {
                let base = p.parse_atom()?;
                let over = p.parse_atom()?;
                let class = centered_class(&base);
                Ok(Node::CenterOver {
                    base: Box::new(base),
                    over: Box::new(over),
                    class,
                })
            },
            "bra" | "ket" | "braket" | "set" | "Bra" | "Ket" | "Braket" | "Set" | "ketbra"
            | "Ketbra" => |p, name, _| {
                let at = p.pos;
                // The expansion is one atom: \mathinner, \left...\right
                // or a group. It takes the place of the command, not a
                // group around it.
                let source = p.braket(name)?;
                let mut nodes = p.parse_source(&source, at)?;
                Ok(if nodes.len() == 1 {
                    nodes.remove(0)
                } else {
                    Node::Row(nodes)
                })
            },
            "cfrac" => |p, _, _| {
                let num_align = p.cfrac_align()?;
                let num = p.parse_atom()?;
                let den = p.parse_atom()?;
                Ok(cfrac(num_align, num, den))
            },
            "sideset" => |p, _, _| {
                let pre = p.parse_atom()?;
                let post = p.parse_atom()?;
                let base = p.parse_atom()?;
                Ok(sideset(pre, post, base))
            },
            "crampedsubstack" => |p, _, _| {
                let at = p.pos;
                let body = p.parse_raw_arg()?;
                p.expand(
                    &format!(r"\begin{{crampedsubarray}}{{c}}{body}\end{{crampedsubarray}}"),
                    at,
                )
            },
            "substack" => |p, _, _| {
                let at = p.pos;
                let body = p.parse_raw_arg()?;
                let src = format!(r"\begin{{subarray}}{{c}}{body}\end{{subarray}}");
                let mut items = p.parse_source(&src, at)?;
                Ok(if items.len() == 1 {
                    items.remove(0)
                } else {
                    Node::Row(items)
                })
            },
            "idotsint" => |_, _, _| {
                // amsmath's \MultiIntegral: ∫⋯∫ as one operator.
                let int = || Node::Operator {
                    op: Operator::Large('∫'),
                    limits: Limits::Never,
                };
                Ok(Node::Operator {
                    op: Operator::Body(Box::new(Node::Row(vec![
                        int(),
                        Node::Symbol {
                            ch: '⋯',
                            class: AtomClass::Inner,
                        },
                        int(),
                    ]))),
                    limits: Limits::Never,
                })
            },
            "varliminf" | "varlimsup" | "varinjlim" | "varprojlim" => |_, name, _| {
                let lim = Box::new(Node::Operator {
                    op: Operator::Name("lim".into()),
                    limits: Limits::Display,
                });
                let body = match name {
                    "varliminf" => Node::Underline(lim),
                    "varlimsup" => Node::Overline(lim),
                    _ => Node::Brace {
                        body: lim,
                        over: false,
                        ch: if name == "varinjlim" { '→' } else { '←' },
                        limits: false,
                    },
                };
                Ok(Node::Operator {
                    op: Operator::Body(Box::new(body)),
                    limits: Limits::Display,
                })
            },
            "boxed" => |p, _, _| {
                // amsmath: \fbox{$\displaystyle#1$}.
                let body = p.parse_atom()?;
                Ok(frame(
                    Node::Row(vec![Node::StyleSwitch(Style::Display), body]),
                    0.3,
                    0.04,
                ))
            },
            // MathJax's color package (LaTeX's color, with CSS names):
            // \color[model]{spec} for the rest of the group.
            "color" => |p, _, _| Ok(Node::ColorSwitch(Some(p.parse_color("")?.0))),
            "textcolor" => |p, _, _| {
                let (color, _) = p.parse_color("")?;
                Ok(Node::Colored {
                    color,
                    body: Box::new(p.parse_atom()?),
                })
            },
            // \colorbox[model]{spec}{text} and MathJax's
            // \fcolorbox[model]{frame}[model]{background}{text}: text in a
            // box of color, \fboxsep around it, as LaTeX's color package
            // sets them; \fcolorbox framed by a \fboxrule.
            "colorbox" | "fcolorbox" => |p, name, _| {
                let at = p.pos;
                let (background, rule_color) = p.colorbox_colors(name)?;
                let text = p.parse_raw_arg()?;
                let text = p.text_math(text, Some(at))?;
                let rule = if rule_color.is_some() { 0.04 } else { 0.0 };
                Ok(framed(
                    Node::Text {
                        text,
                        variant: None,
                    },
                    [Length::absolute(0.3), Length::absolute(rule)],
                    (None, ColumnAlign::Center),
                    Some(background),
                    rule_color,
                ))
            },
            // MathJax's \bbox[options]{math}: a padding, a background
            // color and a CSS style, of which the border is drawn.
            "bbox" => |p, _, _| {
                let at = p.pos;
                let options = p.optional_arg()?.map(|(o, _)| o).unwrap_or_default();
                let body = p.parse_atom()?;
                bbox(&options, at, body)
            },
            // MathJax's \enclose{notations}[attributes]{math}: MathML's
            // menclose. Unknown notations are dropped, as MathJax drops
            // them.
            "enclose" => |p, _, _| {
                let (notations, options) = p.enclose_args()?;
                let body = p.parse_atom()?;
                Ok(options.enclose(notations, body))
            },
            // MathJax's cancel package: \cancel[attributes]{math} and
            // \cancelto[attributes]{value}{math}, the attributes being
            // \enclose's.
            "cancel" | "bcancel" | "xcancel" | "cancelto" => |p, name, _| {
                let options = p.optional_arg()?.map(|(o, _)| o).unwrap_or_default();
                let options = EncloseOptions::read(&options);
                let to = if name == "cancelto" {
                    Some(Box::new(p.parse_atom()?))
                } else {
                    None
                };
                let body = p.parse_atom()?;
                let strike = match name {
                    "bcancel" => Strike::Down,
                    "xcancel" => Strike::Cross,
                    _ => Strike::Up,
                };
                Ok(options.wrap(Node::Cancel {
                    strike,
                    body: Box::new(body),
                    to,
                    thickness: options.thickness,
                }))
            },
            "fbox" | "framebox" | "makebox" => |p, name, _| {
                // \framebox[width][pos]{text}; \fbox has neither option.
                let at = p.pos;
                let size = if name == "fbox" {
                    None
                } else {
                    p.box_options()?
                };
                let text = p.parse_raw_arg()?;
                let text = p.text_math(text, Some(at))?;
                let (padding, rule) = if name == "makebox" {
                    (0.0, 0.0)
                } else {
                    (0.3, 0.04)
                };
                Ok(framed(
                    Node::Text {
                        text,
                        variant: None,
                    },
                    [Length::absolute(padding), Length::absolute(rule)],
                    size.unwrap_or((None, ColumnAlign::Center)),
                    None,
                    None,
                ))
            },
            "bmod" | "pod" | "pmod" | "mod" => |p, name, _| Ok(Node::Row(p.modular(name)?)),
            "root" => |p, name, _| {
                // Plain TeX's `\root n \of x`.
                let at = p.pos;
                let degree = p.until_command("of", name, at)?;
                let degree = p.parse_degree(&degree, at)?;
                let radicand = Box::new(p.parse_atom()?);
                Ok(Node::Root {
                    degree: Box::new(degree),
                    radicand,
                })
            },
            "uproot" | "leftroot" => |_, name, start| {
                Err(Error::parse(
                    format!(r"\{name} can appear only within a root"),
                    start,
                ))
            },
            "TeX" | "LaTeX" => |p, name, start| {
                let src = if name == "TeX" {
                    r"\mathrm{T\kern-.14em\lower.5ex{E}\kern-.115em X}"
                } else {
                    r"\mathrm{L\kern-.325em\raise.21em{\scriptstyle{A}}\kern-.17em T\kern-.14em\lower.5ex{E}\kern-.115em X}"
                };
                Ok(Node::Row(p.parse_source(src, start)?))
            },
            "skew" => |p, _, _| {
                // Plain TeX: {{#2{#3\mkern#1mu}\mkern-#1mu}{}}.
                let at = p.pos;
                let amount = p.parse_text_arg()?;
                let amount: f32 = amount
                    .trim()
                    .parse()
                    .map_err(|_| Error::parse(r"\skew takes a number", at))?;
                let accent = p.parse_raw_arg()?;
                let body = p.parse_raw_arg()?;
                let src =
                    format!(r"{{{{{accent}{{{body}\mkern{amount}mu}}\mkern-{amount}mu}}{{}}}}");
                Ok(Node::Row(p.parse_source(&src, at)?))
            },
            "pmb" => |p, _, _| {
                // Poor man's bold: the argument overprinted, slightly offset.
                let at = p.pos;
                let body = p.parse_raw_arg()?;
                let src = format!(r"\rlap{{{body}}}\kern.025em{{{body}}}");
                Ok(Node::Row(p.parse_source(&src, at)?))
            },
            "rule" => |p, _, _| {
                let raise = match p.optional_arg()? {
                    Some((r, at)) => Length {
                        em: dimen(&r, at)?,
                        unit: length_unit(&r),
                    },
                    None => Length::default(),
                };
                let width = p.read_length()?;
                let height = p.read_length()?;
                Ok(Node::Rule {
                    width,
                    height,
                    depth: Length::default(),
                    raise,
                    visible: true,
                })
            },
            "Rule" | "Space" => |p, name, _| {
                Ok(Node::Rule {
                    width: p.read_length()?,
                    height: p.read_length()?,
                    depth: p.read_length()?,
                    raise: Length::default(),
                    visible: name == "Rule",
                })
            },
            "hspace" => |p, _, _| {
                if p.peek() == Some('*') {
                    p.bump();
                }
                Ok(Node::Kern(p.read_length()?))
            },
            "hskip" | "kern" | "mskip" | "mkern" | "mspace" => {
                |p, _, _| Ok(Node::Kern(p.read_length()?))
            }
            "raise" | "lower" => |p, name, _| {
                let d = p.read_length()?;
                Ok(Node::Shift {
                    dx: Length::default(),
                    dy: if name == "raise" { d } else { -d },
                    body: Box::new(p.parse_atom()?),
                })
            },
            "llap" | "rlap" => |p, name, _| {
                Ok(Node::Lap {
                    side: if name == "llap" {
                        LapSide::Left
                    } else {
                        LapSide::Right
                    },
                    body: Box::new(p.parse_atom()?),
                })
            },
            "matrix" | "pmatrix" | "cases" | "eqalign" | "displaylines" | "eqalignno"
            | "leqalignno" => |p, name, start| p.plain_alignment(name, start),
            "mathchoice" => |p, _, _| {
                let d = p.parse_atom()?;
                let t = p.parse_atom()?;
                let s = p.parse_atom()?;
                let ss = p.parse_atom()?;
                Ok(Node::Choice(Box::new([d, t, s, ss])))
            },
            "overset" | "underset" | "stackrel" => |p, name, _| {
                let script = Box::new(p.parse_atom()?);
                let base = p.parse_atom()?;
                // amsmath gives \overset the class of what its base contains
                // (\binrel@), so `\overset{def}{=}` is a relation;
                // \stackrel is always one.
                let class = if name == "stackrel" {
                    AtomClass::Rel
                } else {
                    match &base {
                        Node::Row(items) if items.len() == 1 => items[0].class(),
                        other => other.class(),
                    }
                    .unwrap_or(AtomClass::Ord)
                };
                let (over, under) = if name == "underset" {
                    (None, Some(script))
                } else {
                    (Some(script), None)
                };
                Ok(Node::Stack {
                    base: Box::new(base),
                    over,
                    under,
                    class,
                })
            },
            "dfrac" | "tfrac" | "binom" | "dbinom" | "tbinom" => |p, name, _| {
                let num = p.parse_atom()?;
                let den = p.parse_atom()?;
                let style = match name {
                    "dfrac" | "dbinom" => Some(Style::Display),
                    "tfrac" | "tbinom" => Some(Style::Text),
                    _ => None,
                };
                let binom = name.ends_with("binom");
                Ok(Node::GenFrac(Box::new(GenFrac {
                    num,
                    den,
                    thickness: binom.then_some(0.0),
                    style,
                    open: binom.then_some('('),
                    close: binom.then_some(')'),
                    num_align: ColumnAlign::Center,
                    den_align: ColumnAlign::Center,
                    size: None,
                    color: None,
                })))
            },
            "genfrac" => |p, _, _| p.parse_genfrac(),
            // Line-break control (TeXbook chapter 14; MathJax 4's set).
            "allowbreak" => |_, _, _| Ok(Node::Penalty(0)),
            "nobreak" => |_, _, _| Ok(Node::Penalty(NO_BREAK)),
            "break" | "newline" => |_, _, _| Ok(Node::Penalty(FORCE_BREAK)),
            "goodbreak" => |_, _, _| Ok(Node::Penalty(-500)),
            "badbreak" => |_, _, _| Ok(Node::Penalty(500)),
            "penalty" => |p, _, _| {
                // TeX syntax `\penalty-500`, also accepted as `\penalty{-500}`.
                p.skip_ws();
                let at = p.pos;
                let text = if p.peek() == Some('{') {
                    p.parse_text_arg()?
                } else {
                    let rest = p.rest();
                    let len = rest
                        .char_indices()
                        .find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+'))))
                        .map_or(rest.len(), |(i, _)| i);
                    let text = rest[..len].to_string();
                    p.pos += len;
                    text
                };
                let value: i32 = text
                    .trim()
                    .parse()
                    .map_err(|_| Error::parse(format!("invalid penalty '{text}'"), at))?;
                Ok(Node::Penalty(value.clamp(FORCE_BREAK, NO_BREAK)))
            },
            "phantom" | "hphantom" | "vphantom" => |p, name, _| {
                Ok(Node::Phantom {
                    body: Box::new(p.parse_atom()?),
                    h: name != "vphantom",
                    v: name != "hphantom",
                })
            },
            // \vphantom{(}: as tall and deep as a parenthesis.
            "mathstrut" => |_, _, _| {
                Ok(Node::Phantom {
                    body: Box::new(Node::Symbol {
                        ch: '(',
                        class: AtomClass::Open,
                    }),
                    h: false,
                    v: true,
                })
            },
            // LaTeX: 70% / 30% of \baselineskip (12pt for a 10pt font).
            "strut" => |_, _, _| {
                Ok(Node::Strut {
                    height: 0.84,
                    depth: 0.36,
                })
            },
            "smash" => |p, _, _| {
                let before = p.pos;
                p.skip_ws();
                let (top, bottom) = if p.peek() == Some('[') {
                    p.bump();
                    let at = p.pos;
                    let Some(len) = p.src[at..].find(']') else {
                        return Err(Error::parse("unclosed '[': expected ']'", at));
                    };
                    let which = p.src[at..at + len].trim();
                    p.pos = at + len + 1;
                    match which {
                        "t" => (true, false),
                        "b" => (false, true),
                        "tb" | "bt" | "" => (true, true),
                        other => {
                            return Err(Error::parse(
                                format!("invalid \\smash option '{other}'"),
                                at,
                            ));
                        }
                    }
                } else {
                    p.pos = before;
                    (true, true)
                };
                Ok(Node::Smash {
                    body: Box::new(p.parse_atom()?),
                    top,
                    bottom,
                })
            },
            "begin" => |p, _, _| p.parse_environment(),
            "left" => |p, _, _| {
                let open = p.parse_delimiter()?;
                let body = p.parse_row(End::Right)?;
                p.eat_command("right");
                let close = p.parse_delimiter()?;
                Ok(Node::Delimited { open, body, close })
            },
            "mathop" => |p, _, _| {
                Ok(Node::Operator {
                    op: Operator::Body(Box::new(p.parse_atom()?)),
                    limits: Limits::Display,
                })
            },
            "mathord" | "mathbin" | "mathrel" | "mathopen" | "mathclose" | "mathpunct"
            | "mathinner" => |p, name, _| {
                let class = match name {
                    "mathord" => AtomClass::Ord,
                    "mathbin" => AtomClass::Bin,
                    "mathrel" => AtomClass::Rel,
                    "mathopen" => AtomClass::Open,
                    "mathclose" => AtomClass::Close,
                    "mathpunct" => AtomClass::Punct,
                    _ => AtomClass::Inner,
                };
                Ok(Node::Atom {
                    class,
                    body: Box::new(p.parse_atom()?),
                })
            },
            "not" => |p, _, _| {
                // A relation with a negated form (`\not=` is ≠); otherwise
                // TeX's zero-width slash over the next atom.
                let next = p.parse_atom()?;
                if let Node::Symbol { ch, class } = next {
                    if let Some(negated) = symbols::negated(ch) {
                        return Ok(Node::Symbol { ch: negated, class });
                    }
                }
                let class = next.class().unwrap_or(AtomClass::Rel);
                Ok(Node::Atom {
                    class,
                    body: Box::new(Node::Row(vec![
                        Node::Atom {
                            class: AtomClass::Rel,
                            body: Box::new(next),
                        },
                        Node::Symbol {
                            ch: '\u{0338}',
                            class: AtomClass::Rel,
                        },
                    ])),
                })
            },
            "dots" => |p, _, _| {
                // amsmath: centered before a binary operator or relation.
                let ch = match p.next_class() {
                    Some(AtomClass::Bin | AtomClass::Rel) => '\u{22EF}',
                    _ => '\u{2026}',
                };
                Ok(Node::Symbol {
                    ch,
                    class: AtomClass::Inner,
                })
            },
            // In a list these are expanded by `parse_row_items`; as an
            // argument they are a relation atom.
            "iff" | "implies" | "impliedby" => |_, name, _| {
                Ok(Node::Atom {
                    class: AtomClass::Rel,
                    body: Box::new(Node::Row(implication(name).unwrap_or_default())),
                })
            },
            "ref" | "eqref" => |p, name, _| {
                let label = p.parse_text_arg()?;
                let eq = (name == "eqref").then(|| Box::new(p.tag_form_sized(p.size)));
                let definitions = DefinitionsAt(Rc::new(p.operators.borrow().clone()));
                Ok(Node::Ref {
                    label,
                    eq,
                    definitions,
                })
            },
            "operatorname" => |p, _, _| {
                let limits = if p.peek() == Some('*') {
                    p.bump();
                    Limits::Display
                } else {
                    Limits::Never
                };
                let name = p.parse_text_arg()?;
                Ok(Node::Operator {
                    op: Operator::Name(name),
                    limits,
                })
            },
            _ => table_command(name),
        }
    }

    /// Parses the delimiter after `\left`, `\right` or `\big`. `None` is `.`.
    fn parse_delimiter(&mut self) -> Result<Option<char>, Error> {
        self.skip_ws();
        let start = self.pos;
        match self.bump() {
            None => Err(Error::parse("expected a delimiter", start)),
            Some('\\') => {
                let name = self.command_name(start)?;
                if self.provider(packages::Kind::Delimiter, &name) == packages::Provider::Missing {
                    return Err(Error::parse(
                        format!("'\\{name}' is not a delimiter"),
                        start,
                    ));
                }
                symbols::delimiter_command(&name)
                    .map(Some)
                    .ok_or_else(|| Error::parse(format!("'\\{name}' is not a delimiter"), start))
            }
            Some(c) => symbols::delimiter_char(c)
                .ok_or_else(|| Error::parse(format!("'{c}' is not a delimiter"), start)),
        }
    }

    /// Parses `\begin{name} ... \end{name}` after `\begin`.
    ///
    /// In three parts, so that only this one's frame is on the stack while
    /// the cells (which may nest environments) are parsed: the arguments,
    /// the rows, then the environment made of them.
    fn parse_environment(&mut self) -> Result<Node, Error> {
        if self.rest().trim_start().starts_with("{spreadlines}") {
            return self.spreadlines();
        }
        let mut env = self.begin_environment()?;
        let rows = self.parse_rows(
            RowsEnd::Env(&env.name),
            env.per_row_tags,
            env.kind == Some(EquationKind::Multline) || env.name == "multlined",
            &env.modes,
            env.colortbl,
        );
        self.untaggable = env.outer_untaggable.take();
        self.end_environment(env, rows)
    }

    /// mathtools' `spreadlines` environment, `{spreadlines}{dimen}` after
    /// `\begin`: its body with `\jot` that dimension, which amsmath's
    /// alignments in it open their rows up by.
    #[inline(never)]
    fn spreadlines(&mut self) -> Result<Node, Error> {
        self.parse_text_arg()?;
        self.skip_ws();
        let at = self.pos;
        let spread = self.parse_raw_arg()?;
        // An absolute dimension stays as given whatever the size where the
        // alignments are.
        let jot = dimen(&spread, at)?;
        let absolute = !relative_unit(&spread);
        let outer = (self.align.jot, self.align.jot_absolute);
        (self.align.jot, self.align.jot_absolute) = (jot, absolute);
        let body = self.parse_row(End::Wrapper);
        (self.align.jot, self.align.jot_absolute) = outer;
        let mut body = body?;
        let at = self.pos;
        self.eat_command("end");
        let name = self.parse_text_arg()?;
        if name != "spreadlines" {
            return Err(Error::parse(
                format!(r"\begin{{spreadlines}} ended by \end{{{name}}}"),
                at,
            ));
        }
        // A display environment in it is its whole body, and stays the
        // whole formula, so its tags are numbered; anything else is a
        // group, as the environment is one in TeX (its switches end there).
        let display = body.iter().any(|n| matches!(n, Node::Equations(_)));
        if display && body.len() == 1 {
            return Ok(body.remove(0));
        }
        if display {
            return Err(Error::parse(
                "a numbered environment must be the whole formula",
                at,
            ));
        }
        Ok(Node::Row(body))
    }

    /// Reads an environment's name and arguments after `\begin`, and
    /// enters it.
    #[inline(never)]
    fn begin_environment(&mut self) -> Result<Box<Environment>, Error> {
        let name_at = self.pos;
        let name = self.parse_text_arg()?;
        // One of a package not loaded is not defined.
        if self.provider(packages::Kind::Environment, &name) == packages::Provider::Missing {
            return Err(Error::parse(
                format!("unknown environment '{name}'"),
                name_at,
            ));
        }
        let base = name.strip_suffix('*').unwrap_or(&name);
        let starred = name.ends_with('*');
        // The display environments, and whether they number their equations.
        let display = match (base, starred) {
            ("equation" | "align" | "gather" | "multline", _)
            | ("alignat" | "xalignat" | "flalign" | "eqnarray", _) => Some(!starred),
            ("displaymath" | "xxalignat", false) => Some(false),
            _ => None,
        };
        // Arguments: amsmath's position, `array`'s columns, the number of
        // column pairs of `alignat` and friends.
        let position = if matches!(
            name.as_str(),
            "aligned" | "alignedat" | "gathered" | "lgathered" | "rgathered"
        ) {
            self.parse_position()?
        } else {
            Position::Center
        };
        let preamble = if matches!(
            name.as_str(),
            "array" | "subarray" | "darray" | "crampedsubarray"
        ) {
            let at = self.pos;
            let spec = self.parse_text_arg()?;
            let columns = self.operators.borrow().columns.clone();
            Some((column_spec(&spec, at, &columns)?, at))
        } else {
            None
        };
        // mathtools' matrices and small matrices: the alignment of all
        // their columns, `[c]` by default (the fenced small matrices take
        // none unless starred).
        // mathtools' multlined: `[pos][width]` or `[width]`.
        let (mult_position, mult_width) = if name == "multlined" {
            self.multlined_options()?
        } else {
            (Position::Center, None)
        };
        // The space after its first line and before its last: mathtools'
        // `firstline-afterskip` and `lastline-preskip`, \multlinegap
        // (10pt) by default, or MathJax's `multlined-gap` if set.
        let gap = self
            .mt_length("multlined-gap")
            .unwrap_or(Length::absolute(1.0));
        let mult_gaps = (
            self.mt_length("firstline-afterskip").unwrap_or(gap),
            self.mt_length("lastline-preskip").unwrap_or(gap),
        );
        let mt_align = match name.as_str() {
            "matrix*" | "pmatrix*" | "bmatrix*" | "Bmatrix*" | "vmatrix*" | "Vmatrix*" => {
                Some(self.mt_column_align("c")?)
            }
            // `smallmatrix-align` by default.
            "smallmatrix*" | "psmallmatrix*" | "bsmallmatrix*" | "Bsmallmatrix*"
            | "vsmallmatrix*" | "Vsmallmatrix*" => {
                let default = self.mt_option("smallmatrix-align");
                Some(self.mt_column_align(default.as_deref().unwrap_or("c"))?)
            }
            "psmallmatrix" | "bsmallmatrix" | "Bsmallmatrix" | "vsmallmatrix" | "Vsmallmatrix" => {
                Some(ColumnAlign::Center)
            }
            _ => None,
        };
        let mut modes = preamble
            .as_ref()
            .map_or_else(Vec::new, |(p, _)| p.cell_modes());
        // mathtools' starred cases: the second column is text.
        if matches!(name.as_str(), "cases*" | "dcases*" | "rcases*" | "drcases*") {
            modes = vec![
                CellMode::Math,
                CellMode::Text {
                    pre: String::new(),
                    post: String::new(),
                    paragraph: None,
                },
            ];
        }
        let indent = if name == "indentalign" {
            Some(self.parse_indent_args(&name)?)
        } else {
            None
        };
        let pairs = if matches!(base, "alignat" | "xalignat" | "xxalignat") || name == "alignedat" {
            Some(self.parse_count(&name)?)
        } else {
            None
        };

        let kind = display.map(|_| match base {
            "equation" | "displaymath" => EquationKind::Equation,
            "gather" => EquationKind::Gather,
            "multline" => EquationKind::Multline,
            _ => EquationKind::Align,
        });
        let per_row_tags = matches!(kind, Some(EquationKind::Align | EquationKind::Gather));
        let outer_untaggable = self.untaggable.take();
        if kind.is_some() {
            self.begin_display(
                &format!(r"\begin{{{name}}}"),
                name_at,
                outer_untaggable.is_some(),
            )?;
            if name == "xxalignat" {
                // amsmath gives it no \tag: its pairs reach both margins.
                self.untaggable = Some(name.clone());
            }
        } else {
            self.untaggable = Some(name.clone());
        }
        // colortbl's commands, as MathJax takes them: in its array items
        // (array, the matrices, cases), not in the display alignments or
        // amsmath's aligned and gathered, which are other items there.
        let colortbl = kind.is_none()
            && !matches!(
                base,
                "aligned"
                    | "alignedat"
                    | "gathered"
                    | "split"
                    | "indentalign"
                    | "math"
                    | "multlined"
            );
        Ok(Box::new(Environment {
            name,
            name_at,
            display,
            position,
            preamble,
            mult_position,
            mult_width,
            mult_gaps,
            mt_align,
            modes,
            indent,
            pairs,
            kind,
            per_row_tags,
            outer_untaggable,
            colortbl,
        }))
    }

    /// The environment `env` made of its `rows`.
    #[inline(never)]
    #[allow(
        clippy::boxed_local,
        reason = "boxed to keep it out of the caller's frame"
    )]
    fn end_environment(
        &mut self,
        env: Box<Environment>,
        rows: Result<Rows, Error>,
    ) -> Result<Node, Error> {
        let mut rows = rows?;
        let Environment {
            name,
            name_at,
            display,
            position,
            preamble,
            mult_position,
            mult_width,
            mult_gaps,
            mt_align,
            indent,
            pairs,
            kind,
            ..
        } = *env;
        let base = name.strip_suffix('*').unwrap_or(&name);
        if let Some(n) = pairs {
            check_pairs(&rows, n, &name, name_at)?;
        }
        if base == "eqnarray" {
            check_columns(&rows, 3, &name, name_at)?;
        }

        if let Some(kind) = kind {
            let numbered = display == Some(true);
            let spacing = match base {
                "align" | "xalignat" => PairSpacing::Spread,
                "flalign" | "xxalignat" => PairSpacing::Flush,
                "alignat" => PairSpacing::Fixed,
                _ => PairSpacing::Natural,
            };
            let body = match base {
                "alignat" => Some(aligned(grid(&mut rows), 0.0, self.jot())),
                "eqnarray" => Some(eqnarray(grid(&mut rows), self.jot())),
                _ if kind == EquationKind::Align => {
                    Some(aligned(grid(&mut rows), MIN_ALIGN_SEP, self.jot()))
                }
                _ => None,
            };
            return self.equations(kind, numbered, rows, body, spacing, false, name_at);
        }

        let mut base = grid(&mut rows);
        let matrix = |base: Array| Array {
            column_gaps: vec![1.0],
            ..base
        };
        let (open, close, body) = match name.as_str() {
            "matrix" => (None, None, matrix(base)),
            // mathtools: an array of `[align]` columns, no \arraycolsep at
            // its ends, as amsmath's matrix.
            "matrix*" | "pmatrix*" | "bmatrix*" | "Bmatrix*" | "vmatrix*" | "Vmatrix*" => {
                let align = mt_align.expect("an alignment");
                let n = base.rows.iter().map(Vec::len).max().unwrap_or(0);
                let body = Array {
                    columns: vec![align; n],
                    ..matrix(base)
                };
                let (open, close) = match base_name(&name) {
                    "pmatrix" => (Some('('), Some(')')),
                    "bmatrix" => (Some('['), Some(']')),
                    "Bmatrix" => (Some('{'), Some('}')),
                    "vmatrix" => (Some('|'), Some('|')),
                    "Vmatrix" => (Some('‖'), Some('‖')),
                    _ => (None, None),
                };
                (open, close, body)
            }
            // mathtools' small matrices: smallmatrix with `[align]` columns,
            // and fenced: `\mathopen{}\mathclose\bgroup\left( ... \right)\egroup`.
            "smallmatrix*" | "psmallmatrix" | "psmallmatrix*" | "bsmallmatrix"
            | "bsmallmatrix*" | "Bsmallmatrix" | "Bsmallmatrix*" | "vsmallmatrix"
            | "vsmallmatrix*" | "Vsmallmatrix" | "Vsmallmatrix*" => {
                let align = mt_align.expect("an alignment");
                let n = base.rows.iter().map(Vec::len).max().unwrap_or(0);
                let small = small_matrix(Array {
                    columns: vec![align; n],
                    ..base
                });
                let (open, close) = match base_name(&name) {
                    "psmallmatrix" => ('(', ')'),
                    "bsmallmatrix" => ('[', ']'),
                    "Bsmallmatrix" => ('{', '}'),
                    "vsmallmatrix" => ('|', '|'),
                    "Vsmallmatrix" => ('‖', '‖'),
                    _ => return Ok(small),
                };
                return Ok(Node::Row(vec![
                    Node::Atom {
                        class: AtomClass::Open,
                        body: Box::new(Node::Row(Vec::new())),
                    },
                    Node::Atom {
                        class: AtomClass::Close,
                        body: Box::new(delimited(Some(open), small, Some(close))),
                    },
                ]));
            }
            // mathtools' cases: \left\{ (or \right\}) around a \vcenter of
            // two left-aligned columns \quad apart, with \strut@ and
            // \spread@equation, in display style for the `d` ones; the
            // starred ones' second column is text.
            "dcases" | "dcases*" | "rcases" | "rcases*" | "drcases" | "drcases*" | "cases*" => {
                let display = name.starts_with('d');
                let body = Array {
                    columns: vec![ColumnAlign::Left; 2],
                    column_gaps: vec![1.0],
                    style: if display { Style::Display } else { Style::Text },
                    interline: Interline::openup(self.jot()),
                    ..base
                };
                if name.starts_with("rcases") || name.starts_with("drcases") {
                    (None, Some('}'), body)
                } else {
                    (Some('{'), None, body)
                }
            }
            // mathtools' multlined: one line per row in display style, with
            // \strut@ and \spread@equation, the first flush left and
            // \multlinegap from the right, the last flush right and as far
            // from the left, the others centered unless shoved; at least
            // `[width]` wide.
            "multlined" => {
                let lines = one_column(std::mem::take(&mut base.rows), "multlined", name_at)?;
                let n = lines.len();

                let mut row_aligns = Vec::with_capacity(n);
                let rows_out = lines
                    .into_iter()
                    .enumerate()
                    .map(|(i, line)| {
                        let mut items = vec![Node::Row(Vec::new())];
                        let shove = rows.shoves.get(i).copied().flatten();
                        let align = match shove {
                            Some(align) => align,
                            None if n == 1 => ColumnAlign::Left,
                            None if i == 0 => ColumnAlign::Left,
                            None if i + 1 == n => ColumnAlign::Right,
                            None => ColumnAlign::Center,
                        };
                        if n > 1 && i + 1 == n {
                            items.push(Node::Kern(mult_gaps.1));
                        }
                        match line {
                            Node::Row(mut row) => items.append(&mut row),
                            other => items.push(other),
                        }
                        if n > 1 && i == 0 {
                            items.push(Node::Kern(mult_gaps.0));
                        }
                        row_aligns.push(Some(align));
                        vec![Node::Row(items)]
                    })
                    .collect();
                (
                    None,
                    None,
                    Array {
                        rows: rows_out,
                        position: mult_position,
                        row_aligns,
                        min_width: mult_width,
                        ..gathered(base, self.jot())
                    },
                )
            }
            // mathtools' \newgathered: gathered's rows flush left or right.
            "lgathered" | "rgathered" => {
                let align = if name == "lgathered" {
                    ColumnAlign::Left
                } else {
                    ColumnAlign::Right
                };
                (
                    None,
                    None,
                    Array {
                        position,
                        columns: vec![align],
                        ..gathered(base, self.jot())
                    },
                )
            }
            "pmatrix" => (Some('('), Some(')'), matrix(base)),
            "bmatrix" => (Some('['), Some(']'), matrix(base)),
            "Bmatrix" => (Some('{'), Some('}'), matrix(base)),
            "vmatrix" => (Some('|'), Some('|'), matrix(base)),
            "Vmatrix" => (Some('‖'), Some('‖'), matrix(base)),
            "smallmatrix" => return Ok(small_matrix(base)),
            // amsmath: \left\{ with two left-aligned columns, \quad apart,
            // and \arraystretch 1.2.
            "cases" => (
                Some('{'),
                None,
                Array {
                    columns: vec![ColumnAlign::Left; 2],
                    column_gaps: vec![1.0],
                    strut: (1.2 * ARRAY_STRUT.0, 1.2 * ARRAY_STRUT.1),
                    ..base
                },
            ),
            "aligned" | "alignedat" => {
                let gap = if pairs.is_some() { 0.0 } else { MIN_ALIGN_SEP };
                (
                    None,
                    None,
                    Array {
                        position,
                        ..aligned(base, gap, self.jot())
                    },
                )
            }
            "gathered" => (
                None,
                None,
                Array {
                    position,
                    ..gathered(base, self.jot())
                },
            ),
            // amsmath's split: one pair of columns, no space between them.
            "split" => (None, None, aligned(base, 0.0, self.jot())),
            "array" | "subarray" | "darray" | "crampedsubarray" => {
                let (preamble, at) = preamble.expect("an array's preamble");
                let array = match name.as_str() {
                    // mathtools: subarray's, its cells cramped.
                    "crampedsubarray" => {
                        let array =
                            self.preamble_array(&preamble, 0.0, SUBARRAY_STRUT, base, at)?;
                        let rows = array
                            .rows
                            .iter()
                            .map(|row| {
                                row.iter()
                                    .map(|cell| Node::Cramped {
                                        level: None,
                                        body: Box::new(cell.clone()),
                                    })
                                    .collect()
                            })
                            .collect();
                        Array {
                            rows,
                            style: Style::Script,
                            strut: SUBARRAY_STRUT,
                            ..array
                        }
                    }
                    // amsmath: script style, rows a script baselineskip
                    // apart, no space between columns.
                    "subarray" => Array {
                        style: Style::Script,
                        strut: SUBARRAY_STRUT,
                        ..self.preamble_array(&preamble, 0.0, SUBARRAY_STRUT, base, at)?
                    },
                    // LaTeX's array: \arraycolsep (5pt) on each side of a
                    // column; MathJax's darray sets it in display style.
                    _ => Array {
                        style: if name == "darray" {
                            Style::Display
                        } else {
                            Style::Text
                        },
                        ..self.preamble_array(&preamble, 0.5, ARRAY_STRUT, base, at)?
                    },
                };
                (None, None, array)
            }
            "indentalign" => {
                // Lines split by `\\` are forced line breaks.
                let mut items = Vec::new();
                for (i, line) in one_column(base.rows, "indentalign", name_at)?
                    .into_iter()
                    .enumerate()
                {
                    if i > 0 {
                        items.push(Node::Penalty(FORCE_BREAK));
                    }
                    match line {
                        Node::Row(mut row) => items.append(&mut row),
                        other => items.push(other),
                    }
                }
                let (aligns, shifts) =
                    indent.unwrap_or(([ColumnAlign::Center; 3], [Length::default(); 3]));
                return Ok(Node::IndentAlign {
                    body: Box::new(Node::Row(items)),
                    aligns,
                    shifts,
                });
            }
            "math" => {
                // LaTeX's in-line math environment: its body in text style.
                let mut items = vec![Node::StyleSwitch(Style::Text)];
                for (i, line) in one_column(base.rows, "math", name_at)?
                    .into_iter()
                    .enumerate()
                {
                    if i > 0 {
                        items.push(Node::Penalty(FORCE_BREAK));
                    }
                    items.push(line);
                }
                return Ok(Node::Row(items));
            }
            _ => {
                return Err(Error::parse(
                    format!("unknown environment '{name}'"),
                    name_at,
                ));
            }
        };
        Ok(delimited(open, Node::Array(Box::new(body)), close))
    }

    /// Checks that a display environment is at the top level and has no
    /// tag outside it, and records where it starts.
    fn begin_display(&mut self, name: &str, at: usize, in_untaggable: bool) -> Result<(), Error> {
        if self.nest > 0 || in_untaggable {
            return Err(Error::parse(
                format!(r"{name} must be at the top level"),
                at,
            ));
        }
        if self.tag != TagSpec::default() {
            return Err(outside_tag(at));
        }
        self.equations_at = Some(at);
        Ok(())
    }

    /// Parses MathJax's `indentalign` arguments, `[first][shift][last]{lcr}`:
    /// the alignment and shift of the first, middle and last lines. A
    /// missing shift is the one before it; a missing alignment the one
    /// before it, or centered.
    fn parse_indent_args(&mut self, name: &str) -> Result<([ColumnAlign; 3], [Length; 3]), Error> {
        let mut given = [None; 3];
        for slot in &mut given {
            if let Some((text, at)) = self.optional_arg()? {
                if !text.trim().is_empty() {
                    let em = dimen(text.trim(), at).map_err(|_| {
                        Error::parse(
                            format!(r"bracket argument to \begin{{{name}}} must be a dimension"),
                            at,
                        )
                    })?;
                    *slot = Some(Length {
                        em,
                        unit: length_unit(&text),
                    });
                }
            }
        }
        let first = given[0].unwrap_or_default();
        let shift = given[1].or(given[0]).unwrap_or_default();
        let last = given[2].unwrap_or(shift);
        self.skip_ws();
        let at = self.pos;
        let lcr = self.parse_text_arg()?;
        let aligns: Vec<ColumnAlign> = lcr
            .chars()
            .map(|c| match c {
                'l' => Some(ColumnAlign::Left),
                'c' => Some(ColumnAlign::Center),
                'r' => Some(ColumnAlign::Right),
                _ => None,
            })
            .collect::<Option<_>>()
            .filter(|a: &Vec<ColumnAlign>| a.len() <= 3)
            .ok_or_else(|| {
                Error::parse("alignment must be one to three copies of l, c, or r", at)
            })?;
        let pick = |i: usize| {
            aligns
                .get(i)
                .or(aligns.get(1))
                .or(aligns.first())
                .copied()
                .unwrap_or(ColumnAlign::Center)
        };
        Ok(([pick(0), pick(1), pick(2)], [first, shift, last]))
    }

    /// Parses amsmath's optional position argument: `[t]`, `[c]` or `[b]`.
    fn parse_position(&mut self) -> Result<Position, Error> {
        let at = self.pos;
        let arg = self.optional_arg()?;
        Ok(match arg.as_ref().map(|(text, _)| text.trim()) {
            None | Some("c") => Position::Center,
            Some("t") => Position::Top,
            Some("b") => Position::Bottom,
            Some(other) => {
                return Err(Error::parse(format!("unknown position '{other}'"), at));
            }
        })
    }

    /// Parses the number of column pairs of `alignat` and friends.
    fn parse_count(&mut self, name: &str) -> Result<usize, Error> {
        self.skip_ws();
        let at = self.pos;
        let text = self.parse_text_arg()?;
        text.parse::<usize>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| {
                Error::parse(
                    format!(r"argument to \begin{{{name}}} must be a positive integer"),
                    at,
                )
            })
    }

    /// Parses the rows of an environment, up to `\end{name}`, or of a plain
    /// TeX alignment, up to the closing `}`. Rows end with `\\` or `\cr`,
    /// cells with `&`; `\hline` and `\hdashline` may start a row.
    /// `modes` say how the cells of each column are read (math beyond
    /// them).
    fn parse_rows(
        &mut self,
        end: RowsEnd,
        per_row_tags: bool,
        multline: bool,
        modes: &[CellMode],
        colortbl: bool,
    ) -> Result<Rows, Error> {
        // A nested grid (in a shoved line) has rows of its own.
        let eqn_array = matches!(end, RowsEnd::Env(name) if EQN_ARRAYS.contains(&name));
        let outer = self.enter_rows(colortbl, eqn_array);
        let mut out = Box::<Rows>::default();
        // The grid is a level of nesting, and its cells one below it.
        self.depth += 1;
        let result = self.parse_rows_into(&mut out, end, per_row_tags, multline, modes);
        self.depth -= 1;
        self.leave_rows(outer, out, result)
    }

    /// Starts the rows of a grid, with colortbl's commands if `colortbl`:
    /// the state of the grid around it.
    #[inline(never)]
    fn enter_rows(&mut self, colortbl: bool, eqn_array: bool) -> Box<OuterRows> {
        // Its cells are a row a level down.
        let align = Align {
            cells: Some((self.nest + 1, eqn_array)),
            column: 0,
            gaps: (0.0, 0.0),
            ..self.align
        };
        Box::new(OuterRows {
            multline_nest: self.multline_nest.take(),
            shove: self.shove.take(),
            table: std::mem::replace(&mut self.table, colortbl.then(TableColors::default)),
            align: std::mem::replace(&mut self.align, align),
        })
    }

    /// Ends the rows `out` of a grid parsed with `result`, back in the grid
    /// `outer` around it.
    #[inline(never)]
    #[allow(
        clippy::boxed_local,
        reason = "boxed to keep them out of the caller's frame"
    )]
    fn leave_rows(
        &mut self,
        outer: Box<OuterRows>,
        out: Box<Rows>,
        result: Result<bool, Error>,
    ) -> Result<Rows, Error> {
        let OuterRows {
            multline_nest,
            shove,
            table,
            align,
        } = *outer;
        self.multline_nest = multline_nest;
        self.shove = shove;
        self.table = table;
        self.align = align;
        let last_blank = result?;
        Ok(finish_rows(*out, last_blank))
    }

    /// Parses rows into `out`, as [`Parser::parse_rows`] does; whether the
    /// last row is a single cell with nothing in its source (after a final
    /// `\\`, which starts no row: TeX's \crcr).
    ///
    /// This and [`Parser::parse_cell`] are on the stack while a cell is
    /// parsed, at each level of nesting: what is done between cells is
    /// done in other functions.
    fn parse_rows_into(
        &mut self,
        out: &mut Rows,
        end: RowsEnd,
        per_row_tags: bool,
        multline: bool,
        modes: &[CellMode],
    ) -> Result<bool, Error> {
        let cell_end = match end {
            RowsEnd::Env(_) => End::Cell,
            RowsEnd::Brace => End::BraceCell,
        };
        let mut last_blank;
        loop {
            out.hlines.push(self.parse_hlines());
            self.shove = None;
            let mut row = Vec::new();
            let mut backgrounds = Vec::new();
            let last = loop {
                let cell_start = self.start_cell(out.cells.len(), row.len())?;
                let mode = modes.get(row.len()).unwrap_or(&CellMode::Math);
                let cell = self.parse_cell(mode, cell_end, multline)?;
                last_blank = row.is_empty() && self.src[cell_start..self.pos].trim().is_empty();
                backgrounds.push(self.cell_background(row.len()));
                row.push(cell);
                if let Some(last) = self.end_cell(end, out)? {
                    break last;
                }
            };
            self.end_row(out, row, backgrounds, per_row_tags);
            if last {
                return Ok(last_blank);
            }
        }
    }

    /// Adds the `row` just parsed, its cells' `backgrounds`, its shove and
    /// (if `per_row_tags`) its tag to `out`.
    #[inline(never)]
    fn end_row(
        &mut self,
        out: &mut Rows,
        row: Vec<Node>,
        backgrounds: Vec<Option<Color>>,
        per_row_tags: bool,
    ) {
        out.cells.push(row);
        out.backgrounds.push(backgrounds);
        if let Some(t) = self.table.as_mut() {
            t.row = None;
        }
        out.shoves.push(self.shove.take());
        // mathtools' space above and below the row: on the gaps after the
        // row before it and after it (if it ends with `\\` or `\cr`).
        let (above, below) = std::mem::take(&mut self.align.gaps);
        let row = out.cells.len() - 1;
        for (i, add) in [(row.checked_sub(1), above), (Some(row), below)] {
            if let Some(i) = i.filter(|&i| i < out.extra_gaps.len() && add != 0.0) {
                // An absolute gap does not follow the font size.
                out.extra_gaps[i] += if out.absolute_gaps[i] {
                    add * self.size
                } else {
                    add
                };
            }
        }
        if per_row_tags {
            out.tags.push(std::mem::take(&mut self.tag));
            // The tag form in effect as the row ends is its own.
            out.tag_forms.push(self.tag_form());
        }
    }

    /// Starts the cell in `column` of `row`: where its source starts.
    #[inline(never)]
    fn start_cell(&mut self, row: usize, column: usize) -> Result<usize, Error> {
        self.skip_ws();
        let cell_start = self.pos;
        self.align.column = column;
        if let Some(t) = self.table.as_mut() {
            t.at = (row, column);
            t.cell_start = cell_start;
        }
        self.break_align(row, column)?;
        Ok(cell_start)
    }

    /// Parses a cell in `mode`, up to `end`; `multline` if its row is a
    /// line of `multline` or `multlined`.
    fn parse_cell(&mut self, mode: &CellMode, end: End, multline: bool) -> Result<Node, Error> {
        match mode {
            CellMode::Math => {
                self.multline_nest = multline.then_some(self.nest + 1);
                let items = self.parse_row(end);
                self.multline_nest = None;
                items.map(Node::Row)
            }
            CellMode::Text {
                pre,
                post,
                paragraph,
            } => self.parse_text_cell(end, pre, post, *paragraph),
            CellMode::Wrapped { pre, post } => self.parse_wrapped_cell(end, pre, post),
            CellMode::Raw => self.parse_raw_cell(end),
        }
    }

    /// Parses a cell read as it is written, up to `end`: a tag's math.
    #[inline(never)]
    fn parse_raw_cell(&mut self, end: End) -> Result<Node, Error> {
        let at = self.pos;
        let (raw, _) = self.raw_cell(end)?;
        let raw = raw.trim();
        Ok(Node::Row(if raw.is_empty() {
            Vec::new()
        } else {
            // Parsed here, as a tag's text, with the definitions in effect
            // here.
            vec![Node::Text {
                text: self.tag_text(format!("${raw}$"), Some(at))?,
                variant: None,
            }]
        }))
    }

    /// Parses a cell with source around it (`>{...}`, `<{...}`), up to `end`.
    #[inline(never)]
    fn parse_wrapped_cell(&mut self, end: End, pre: &str, post: &str) -> Result<Node, Error> {
        let (raw, at) = self.raw_cell(end)?;
        self.parse_cell_source(&join_source(&join_source(pre, &raw), post), at)
            .map(Node::Row)
    }

    /// colortbl: the background of the cell just parsed, in `column`: the
    /// cell's color, else the row's, else the column's.
    #[inline(never)]
    fn cell_background(&mut self, column: usize) -> Option<Color> {
        self.table.as_mut().and_then(|t| {
            t.cell
                .take()
                .or(t.row)
                .or(t.columns.get(column).copied().flatten())
        })
    }

    /// Reads what ends a cell: `None` after a `&`, else whether the rows
    /// end there (and not at a `\\` or `\cr`, whose gaps go to `out`).
    #[inline(never)]
    fn end_cell(&mut self, end: RowsEnd, out: &mut Rows) -> Result<Option<bool>, Error> {
        if self.peek() == Some('&') {
            self.bump();
            return Ok(None);
        }
        if self.eat_command("\\") {
            let (gap, absolute) = self.parse_optional_dimen()?;
            out.extra_gaps.push(gap);
            out.absolute_gaps.push(absolute);
            return Ok(Some(false));
        }
        if self.eat_command("cr") {
            out.extra_gaps.push(0.0);
            out.absolute_gaps.push(false);
            return Ok(Some(false));
        }
        match end {
            RowsEnd::Env(name) => {
                let at = self.pos;
                self.eat_command("end");
                let end_name = self.parse_text_arg()?;
                if end_name != name {
                    return Err(Error::parse(
                        format!(r"\begin{{{name}}} ended by \end{{{end_name}}}"),
                        at,
                    ));
                }
            }
            RowsEnd::Brace => {
                self.bump();
            }
        }
        Ok(Some(true))
    }

    /// Parses the `\hline`s and `\hdashline`s at the start of a row.
    fn parse_hlines(&mut self) -> Vec<LineStyle> {
        let mut lines = Vec::new();
        loop {
            self.skip_ws();
            if self.eat_command("hline") {
                lines.push(LineStyle::Solid);
            } else if self.eat_command("hdashline") {
                lines.push(LineStyle::Dashed);
            } else {
                return lines;
            }
        }
    }

    /// `base` with the columns of `preamble`, `colsep` (\arraycolsep) on
    /// each side of a column: `@{}` and `!{}` material in columns of its
    /// own, `w` cells in boxes of their width.
    fn preamble_array(
        &self,
        preamble: &Preamble,
        colsep: f32,
        strut: (f32, f32),
        base: Array,
        at: usize,
    ) -> Result<Array, Error> {
        // The material of `@{}` and `!{}`, the same in each row.
        let mut extras = Vec::new();
        for col in &preamble.columns {
            extras.push(match &col.kind {
                ColumnKind::Extra { content, .. } => {
                    // A `<{...}` after it goes after its material.
                    let source = join_source(content, &col.post);
                    Some(Node::Row(self.parse_source(&source, at)?))
                }
                _ => None,
            });
        }
        // Each row's backgrounds, at the columns its cells go to.
        let mut backgrounds = Vec::with_capacity(base.rows.len());
        let rows = base
            .rows
            .into_iter()
            .enumerate()
            .map(|(i, row)| {
                let given = row.len();
                let colors = base.backgrounds.get(i).cloned().unwrap_or_default();
                let mut colors = colors.into_iter();
                let mut row_colors = Vec::new();
                let mut cells = row.into_iter();
                let mut out = Vec::new();
                // The columns of the preamble before this one.
                let mut before = 0;
                for (col, extra) in preamble.columns.iter().zip(&extras) {
                    if let Some(extra) = extra {
                        // In the template of the column before (or of the
                        // first): there if that column is.
                        if before > given {
                            break;
                        }
                        out.push(extra.clone());
                        row_colors.push(None);
                        continue;
                    }
                    before += 1;
                    let Some(cell) = cells.next() else { break };
                    row_colors.push(colors.next().flatten());
                    out.push(match (&col.kind, cell) {
                        (ColumnKind::Fixed(width), cell) => Node::Row(vec![Node::Frame {
                            body: Box::new(cell),
                            padding: Length::default(),
                            rule: Length::default(),
                            width: Some(*width),
                            align: col.align,
                            background: None,
                            rule_color: None,
                            rule_style: LineStyle::Solid,
                        }]),
                        (ColumnKind::Paragraph(..), Node::Row(mut items)) => {
                            for item in &mut items {
                                if let Node::ParBox { strut: s, .. } = item {
                                    *s = strut;
                                }
                            }
                            Node::Row(items)
                        }
                        (_, cell) => cell,
                    });
                }
                // Cells beyond the preamble.
                out.extend(cells);
                row_colors.extend(colors);
                backgrounds.push(row_colors);
                out
            })
            .collect();
        let pads = preamble.pads(colsep);
        let mut column_gaps: Vec<f32> = pads.windows(2).map(|p| p[0].1 + p[1].0).collect();
        column_gaps.push(2.0 * colsep);
        Ok(Array {
            rows,
            columns: preamble.columns.iter().map(|c| c.align).collect(),
            vlines: preamble.lines.clone(),
            column_gaps,
            edge: pads.first().map_or(colsep, |p| p.0),
            edge_right: pads.last().map(|p| p.1),
            rule_offsets: pads.iter().map(|p| p.1).collect(),
            backgrounds,
            ..base
        })
    }

    /// The source of a cell, up to the `&`, `\\`, `\cr`, `}` or `\end`
    /// that ends it (outside groups and environments), and where it starts.
    fn raw_cell(&mut self, end: End) -> Result<(String, usize), Error> {
        let start = self.pos;
        let (mut depth, mut envs) = (0, 0usize);
        loop {
            let rest = self.rest();
            if depth == 0
                && envs == 0
                && (rest.starts_with('&')
                    || self.at_command("\\")
                    || self.at_command("cr")
                    || (end == End::BraceCell && rest.starts_with('}'))
                    || (end == End::Cell && self.at_command("end")))
            {
                break;
            }
            if depth == 0 && self.eat_command("begin") {
                envs += 1;
                continue;
            }
            if depth == 0 && self.at_command("end") {
                // Here only in a brace-delimited cell, or inside an
                // environment of the cell's own.
                let Some(open) = envs.checked_sub(1) else {
                    return Err(Error::parse(
                        r"\end without a \begin in this cell",
                        self.pos,
                    ));
                };
                self.eat_command("end");
                envs = open;
                continue;
            }
            match self.bump() {
                None => return Err(Error::parse("unclosed group: expected '}'", self.pos)),
                Some('\\') => {
                    self.bump();
                }
                Some('{') => depth += 1,
                Some('}') => depth -= 1,
                Some(_) => {}
            }
        }
        Ok((self.src[start..self.pos].trim().to_string(), start))
    }

    /// A cell in text mode, with `pre` and `post` around it; a paragraph
    /// if `paragraph` gives its width and position.
    fn parse_text_cell(
        &mut self,
        end: End,
        pre: &str,
        post: &str,
        paragraph: Option<(Length, Position)>,
    ) -> Result<Node, Error> {
        let (raw, at) = self.raw_cell(end)?;
        let source = join_source(&join_source(pre, &raw), post);
        let source = self.table_colors_in_text(&source, at)?;
        if let Some((width, position)) = paragraph {
            return Ok(Node::Row(vec![Node::ParBox {
                text: self.paragraph_text(&source, Some(at))?,
                width,
                position,
                strut: (0.0, 0.0),
            }]));
        }
        let text = self.text_math(source, Some(at))?;
        Ok(Node::Row(if text.source.is_empty() {
            Vec::new()
        } else {
            vec![Node::Text {
                text,
                variant: None,
            }]
        }))
    }

    /// Parses the `{...}` argument of a plain TeX alignment macro
    /// (`\matrix`, `\cases`, `\eqalign`, ...), whose rows end with `\cr`.
    fn plain_rows(
        &mut self,
        per_row_tags: bool,
        modes: &[CellMode],
        colortbl: bool,
    ) -> Result<Rows, Error> {
        self.skip_ws();
        let at = self.pos;
        if self.bump() != Some('{') {
            return Err(Error::parse("expected '{'", at));
        }
        self.parse_rows(RowsEnd::Brace, per_row_tags, false, modes, colortbl)
    }

    /// Plain TeX's alignment macros (The TeXbook, appendix B).
    fn plain_alignment(&mut self, name: &str, start: usize) -> Result<Node, Error> {
        let outer_untaggable = self.untaggable.take();
        let rows = match self.begin_plain_alignment(name, start, outer_untaggable.is_some()) {
            Ok((modes, colortbl)) => self.plain_rows(false, &modes, colortbl),
            Err(e) => Err(e),
        };
        self.untaggable = outer_untaggable;
        self.end_plain_alignment(name, start, rows)
    }

    /// Enters the plain TeX alignment `\name` at `start` (`in_untaggable`
    /// if in an environment that takes no tags): how its columns' cells
    /// are read, and whether colortbl's commands apply in it.
    #[inline(never)]
    fn begin_plain_alignment(
        &mut self,
        name: &str,
        start: usize,
        in_untaggable: bool,
    ) -> Result<(Vec<CellMode>, bool), Error> {
        if matches!(name, "eqalignno" | "leqalignno") {
            self.begin_display(&format!(r"\{name}"), start, in_untaggable)?;
            // The number column's source, set as math with the row's tag.
            let mut modes = vec![CellMode::Math; 2];
            modes.push(CellMode::Raw);
            return Ok((modes, false));
        }
        self.untaggable = Some(format!(r"\{name}"));
        let modes = if name == "cases" {
            text_column(1)
        } else {
            Vec::new()
        };
        // MathJax's \matrix and \cases are its array items.
        Ok((modes, matches!(name, "matrix" | "pmatrix" | "cases")))
    }

    /// The plain TeX alignment `\name` made of its `rows` (kept apart from
    /// [`Parser::plain_alignment`], whose frame is on the stack while the
    /// cells are parsed).
    #[inline(never)]
    fn end_plain_alignment(
        &mut self,
        name: &str,
        start: usize,
        rows: Result<Rows, Error>,
    ) -> Result<Node, Error> {
        let mut rows = rows?;
        let thin = || Node::Space(3.0 / 18.0);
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
                let matrix = Node::Row(vec![
                    Node::Row(Vec::new()),
                    thin(),
                    Node::Array(Box::new(array)),
                    thin(),
                ]);
                Ok(if name == "pmatrix" {
                    delimited(Some('('), matrix, Some(')'))
                } else {
                    matrix
                })
            }
            "cases" => {
                // \left\{\,\vcenter{\normalbaselines \ialign{$#\hfil$&
                // \quad#\hfil\crcr #1\crcr}}\right. -- the second column
                // in text mode.
                check_columns(&rows, 2, name, start)?;
                let array = Array {
                    columns: vec![ColumnAlign::Left; 2],
                    column_gaps: vec![1.0],
                    strut: (0.0, 0.0),
                    interline: Interline::NORMAL,
                    ..grid(&mut rows)
                };
                Ok(Node::Delimited {
                    open: Some('{'),
                    body: vec![thin(), Node::Array(Box::new(array))],
                    close: None,
                })
            }
            "eqalign" => {
                // \null\,\vcenter{\openup\jot \ialign{\strut\hfil
                // $\displaystyle{#}$&$\displaystyle{{}#}$\hfil\crcr
                // #1\crcr}}\, -- plain TeX's \strut is 8.5pt + 3.5pt.
                check_columns(&rows, 2, name, start)?;
                let array = Array {
                    strut: (0.85, 0.35),
                    ..aligned(grid(&mut rows), 0.0, self.jot())
                };
                Ok(Node::Row(vec![
                    Node::Row(Vec::new()),
                    thin(),
                    Node::Array(Box::new(array)),
                    thin(),
                ]))
            }
            "displaylines" => {
                // \displ@y \halign{\hbox to\displaywidth{$\hfil
                // \displaystyle#\hfil$}\crcr #1\crcr}
                check_columns(&rows, 1, name, start)?;
                Ok(Node::Array(Box::new(Array {
                    strut: (0.0, 0.0),
                    ..gathered(grid(&mut rows), self.jot())
                })))
            }
            _ => {
                // \eqalignno and \leqalignno: \eqalign's two columns at
                // \openup\jot, without struts, and a third column with the
                // equation number, in math, in the margin.
                check_columns(&rows, 3, name, start)?;
                let mut tags = Vec::with_capacity(rows.cells.len());
                for row in &mut rows.cells {
                    // The tag column is math, parsed where it is: shown as
                    // given.
                    let tag = match row.len() {
                        3 => match row.pop() {
                            Some(Node::Row(mut items)) => match items.pop() {
                                Some(Node::Text { text, .. }) => Some((*text, true)),
                                _ => None,
                            },
                            _ => None,
                        },
                        _ => None,
                    };
                    tags.push(TagSpec {
                        tag,
                        ..TagSpec::default()
                    });
                }
                rows.tags = tags;
                let array = Array {
                    strut: (0.0, 0.0),
                    ..aligned(grid(&mut rows), 0.0, self.jot())
                };
                self.equations(
                    EquationKind::Align,
                    false,
                    rows,
                    Some(array),
                    PairSpacing::Natural,
                    name == "leqalignno",
                    start,
                )
            }
        }
    }

    /// Builds a display environment from its rows; `body` is the grid of
    /// an alignment.
    #[allow(clippy::too_many_arguments)]
    fn equations(
        &mut self,
        kind: EquationKind,
        numbered: bool,
        mut rows: Rows,
        body: Option<Array>,
        spacing: PairSpacing,
        tags_left: bool,
        at: usize,
    ) -> Result<Node, Error> {
        if kind == EquationKind::Equation && rows.hlines.iter().any(|l| !l.is_empty()) {
            return Err(Error::parse(r"misplaced \hline", at));
        }
        // Each row's tag form, where the rows carry their tags.
        let row_forms = if matches!(kind, EquationKind::Align | EquationKind::Gather) {
            rows.tag_forms.clone()
        } else {
            Vec::new()
        };
        let (body, tags, shoves) = match kind {
            EquationKind::Equation | EquationKind::Display => {
                // Lines split by `\\` are forced line breaks, as at the top level.
                let mut items = Vec::new();
                for (i, line) in one_column(rows.cells, "equation", at)?
                    .into_iter()
                    .enumerate()
                {
                    if i > 0 {
                        items.push(Node::Penalty(FORCE_BREAK));
                    }
                    match line {
                        Node::Row(mut row) => items.append(&mut row),
                        other => items.push(other),
                    }
                }
                (
                    vec![Node::Row(items)],
                    vec![std::mem::take(&mut self.tag)],
                    Vec::new(),
                )
            }
            EquationKind::Multline => {
                let mut base = grid(&mut rows);
                // Each line is `$\displaystyle{}#$`: a leading relation or
                // binary operator keeps its space.
                let lines = one_column(std::mem::take(&mut base.rows), "multline", at)?;
                let lines = lines.into_iter().map(|line| {
                    let mut items = vec![Node::Row(Vec::new())];
                    match line {
                        Node::Row(mut row) => items.append(&mut row),
                        other => items.push(other),
                    }
                    vec![Node::Row(items)]
                });
                let array = Array {
                    rows: lines.collect(),
                    ..gathered(base, self.jot())
                };
                (
                    vec![Node::Array(Box::new(array))],
                    vec![std::mem::take(&mut self.tag)],
                    rows.shoves,
                )
            }
            EquationKind::Align => {
                let array =
                    body.unwrap_or_else(|| aligned(grid(&mut rows), MIN_ALIGN_SEP, self.jot()));
                (vec![Node::Array(Box::new(array))], rows.tags, Vec::new())
            }
            EquationKind::Gather => (
                vec![Node::Array(Box::new(gathered(grid(&mut rows), self.jot())))],
                rows.tags,
                Vec::new(),
            ),
        };
        let mut seen = std::collections::BTreeSet::new();
        if let Some(label) = tags
            .iter()
            .filter_map(|t| t.label.as_ref())
            .find(|l| !seen.insert(*l))
        {
            return Err(Error::parse(
                format!("label '{label}' multiply defined"),
                at,
            ));
        }
        // Rows with forms of their own; otherwise the form in effect now.
        let current = self.tag_form();
        let mut tag_forms = row_forms;
        tag_forms.resize(tags.len(), current);
        Ok(Node::Equations(Box::new(Equations {
            kind,
            numbered,
            body,
            tags,
            spacing,
            tags_left,
            shoves,
            tag_forms,
        })))
    }

    /// Parses an optional `[<dimen>]` after `\\`, in em; 0 if absent.
    /// Also returns whether its unit is absolute (pt, mm, cm, in).
    fn parse_optional_dimen(&mut self) -> Result<(f32, bool), Error> {
        let before = self.pos;
        self.skip_ws();
        if self.peek() != Some('[') {
            self.pos = before;
            return Ok((0.0, false));
        }
        self.bump();
        let start = self.pos;
        let Some(len) = self.src[start..].find(']') else {
            return Err(Error::parse("unclosed '[': expected ']'", start));
        };
        let text = self.src[start..start + len].trim();
        self.pos = start + len + 1;
        Ok((dimen(text, start)?, !relative_unit(text)))
    }

    /// Parses `\genfrac{left}{right}{thickness}{style}{num}{den}` after `\genfrac`.
    fn parse_genfrac(&mut self) -> Result<Node, Error> {
        let text_arg = |p: &mut Self| -> Result<(String, usize), Error> {
            p.skip_ws();
            let at = p.pos + 1;
            Ok((p.parse_text_arg()?, at))
        };
        let (open, at) = text_arg(self)?;
        let open = delimiter_text(&open, at)?;
        let (close, at) = text_arg(self)?;
        let close = delimiter_text(&close, at)?;
        let (thickness, at) = text_arg(self)?;
        let thickness = if thickness.is_empty() {
            None
        } else {
            Some(dimen(&thickness, at)?)
        };
        let (style, at) = text_arg(self)?;
        let style = match style.as_str() {
            "" => None,
            "0" => Some(Style::Display),
            "1" => Some(Style::Text),
            "2" => Some(Style::Script),
            "3" => Some(Style::ScriptScript),
            other => {
                return Err(Error::parse(
                    format!("invalid \\genfrac style '{other}'"),
                    at,
                ));
            }
        };
        let num = self.parse_atom()?;
        let den = self.parse_atom()?;
        Ok(Node::GenFrac(Box::new(GenFrac {
            num,
            den,
            thickness,
            style,
            open,
            close,
            num_align: ColumnAlign::Center,
            den_align: ColumnAlign::Center,
            size: None,
            color: None,
        })))
    }

    /// The text up to `\name` at this group's level, consumed with it
    /// (`\buildrel ... \over`, `\root ... \of`).
    fn until_command(&mut self, name: &str, cmd: &str, at: usize) -> Result<String, Error> {
        let start = self.pos;
        let mut depth = 0;
        while self.pos < self.src.len() {
            if depth == 0 && self.at_command(name) {
                let text = self.src[start..self.pos].to_string();
                self.eat_command(name);
                return Ok(text);
            }
            match self.bump() {
                Some('\\') => {
                    self.bump();
                }
                Some('{') => depth += 1,
                Some('}') if depth == 0 => break,
                Some('}') => depth -= 1,
                _ => {}
            }
        }
        Err(Error::parse(format!(r"\{cmd} without \{name}"), at))
    }

    /// A parser for the text of a tag or a tag form that a command of a
    /// row reads ([`ROW_COMMAND_LEVELS`] levels down).
    fn text_command_parser(&self) -> Parser {
        let mut sub = self.sub_parser("");
        sub.depth += ROW_COMMAND_LEVELS;
        sub
    }

    /// A parser of `src` in the current font and definitions, one level
    /// down, for an argument's text or a macro's expansion.
    fn sub_parser(&self, src: &str) -> Parser {
        Parser {
            src: src.into(),
            pos: 0,
            edits: Vec::new(),
            macros: Rc::clone(&self.macros),
            nest: self.nest + 1,
            depth: self.depth,
            tag: TagSpec::default(),
            untaggable: Some("argument".into()),
            equations_at: None,
            font: self.font,
            bold: self.bold,
            infix: Vec::new(),
            multline_nest: None,
            shove: None,
            operators: Rc::clone(&self.operators),
            hsize: self.hsize,
            closed_hsize: None,
            table: None,
            size: self.size,
            // Not in the alignment's cells, but with its \jot.
            align: Align {
                jot: self.align.jot,
                jot_absolute: self.align.jot_absolute,
                ..Align::default()
            },
        }
    }

    /// Parses `src` (an argument's text, or a macro's expansion) as a list
    /// in the current font; errors are reported at `at`.
    fn parse_source(&self, src: &str, at: usize) -> Result<Vec<Node>, Error> {
        let mut sub = self.sub_parser(src);
        sub.parse_row(End::Input).map_err(|e| match e {
            Error::Parse { message, .. } => Error::parse(message, at),
            other => other,
        })
    }

    /// Parses `src`, a cell's source with material around it, as the cell
    /// itself would be: `\tag`, `\label` and `\notag` in it apply to the
    /// equation around, as in a cell parsed in place.
    fn parse_cell_source(&mut self, src: &str, at: usize) -> Result<Vec<Node>, Error> {
        let mut sub = Parser {
            src: src.into(),
            pos: 0,
            edits: Vec::new(),
            macros: Rc::clone(&self.macros),
            nest: self.nest,
            depth: self.depth,
            tag: std::mem::take(&mut self.tag),
            untaggable: self.untaggable.clone(),
            equations_at: None,
            font: self.font,
            bold: self.bold,
            infix: Vec::new(),
            multline_nest: None,
            shove: None,
            operators: Rc::clone(&self.operators),
            hsize: self.hsize,
            closed_hsize: None,
            // colortbl's commands in it act on the cell, from its start.
            table: self.table.as_ref().map(|t| TableColors {
                cell_start: 0,
                ..t.clone()
            }),
            size: self.size,
            // The cell's place in its alignment.
            align: self.align,
        };
        let result = sub.parse_row(End::Input);
        self.tag = sub.tag;
        self.align.gaps = sub.align.gaps;
        if let (Some(t), Some(sub_t)) = (self.table.as_mut(), sub.table) {
            *t = TableColors {
                cell_start: t.cell_start,
                ..sub_t
            };
        }
        result.map_err(|e| match e {
            Error::Parse { message, .. } => Error::parse(message, at),
            other => other,
        })
    }

    /// A root's degree, with amsmath's leading `\uproot{n}` and
    /// `\leftroot{n}` (in mu) moving it.
    fn parse_degree(&self, text: &str, at: usize) -> Result<Node, Error> {
        let mut rest = text.trim_start();
        let (mut up, mut left) = (0.0f32, 0.0f32);
        loop {
            let (cmd, value) = if let Some(r) = rest.strip_prefix(r"\uproot") {
                ("uproot", r)
            } else if let Some(r) = rest.strip_prefix(r"\leftroot") {
                ("leftroot", r)
            } else {
                break;
            };
            let value = value.trim_start();
            let integer = value
                .strip_prefix('{')
                .and_then(|v| v.split_once('}'))
                .and_then(|(n, after)| n.trim().parse::<i32>().ok().map(|n| (n, after)));
            let Some((n, after)) = integer else {
                return Err(Error::parse(
                    format!(r"the argument to \{cmd} must be an integer"),
                    at,
                ));
            };
            if cmd == "uproot" {
                up = n as f32 / 18.0;
            } else {
                left = n as f32 / 18.0;
            }
            rest = after.trim_start();
        }
        let degree = Node::Row(self.parse_source(rest, at)?);
        Ok(if up == 0.0 && left == 0.0 {
            degree
        } else {
            Node::Shift {
                dx: Length::math(-left),
                dy: Length::math(up),
                body: Box::new(degree),
            }
        })
    }

    /// An optional `[...]` argument's text and offset, if there is one.
    fn optional_arg(&mut self) -> Result<Option<(String, usize)>, Error> {
        let before = self.pos;
        self.skip_ws();
        if self.peek() != Some('[') {
            self.pos = before;
            return Ok(None);
        }
        self.bump();
        let start = self.pos;
        let mut depth = 0;
        while let Some(c) = self.bump() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                ']' if depth == 0 => {
                    return Ok(Some((self.src[start..self.pos - 1].to_string(), start)));
                }
                '\\' => {
                    self.bump();
                }
                _ => {}
            }
        }
        Err(Error::parse("missing ']'", self.pos))
    }

    /// A dimension: `{1.5em}`, or TeX's `1.5em`, `-3mu`, `.5ex`. TeX's
    /// `plus` / `minus` stretch is read and ignored.
    /// Reads a dimension, keeping whether its unit is absolute.
    fn read_length(&mut self) -> Result<Length, Error> {
        self.skip_ws();
        let start = self.pos;
        let em = self.read_dimen()?;
        Ok(Length {
            em,
            unit: length_unit(self.slice(start)),
        })
    }

    fn read_dimen(&mut self) -> Result<f32, Error> {
        self.skip_ws();
        let at = self.pos;
        if self.peek() == Some('{') {
            let text = self.parse_text_arg()?;
            return dimen(&text, at + 1);
        }
        let number = |p: &mut Self| {
            while p
                .peek()
                .is_some_and(|c| matches!(c, '-' | '+' | '.' | ' ') || c.is_ascii_digit())
            {
                p.bump();
            }
            // A unit is two letters (`em`, `mu`, `pt`, ...).
            for _ in 0..2 {
                if p.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                    p.bump();
                }
            }
        };
        number(self);
        let value = dimen(self.slice(at), at)?;
        for word in ["plus", "minus"] {
            let before = self.pos;
            self.skip_ws();
            if self.rest().starts_with(word) {
                self.pos += word.len();
                number(self);
                // `fil`, `fill`, `filll`.
                while self.peek() == Some('l') {
                    self.bump();
                }
            } else {
                self.pos = before;
            }
        }
        Ok(value)
    }
}

/// A delimiter written as plain text (a `\genfrac` argument); empty or `.`
/// is the null delimiter.
fn delimiter_text(text: &str, at: usize) -> Result<Option<char>, Error> {
    let text = text.trim();
    let found = if text.is_empty() {
        Some(None)
    } else if let Some(name) = text.strip_prefix('\\') {
        symbols::delimiter_command(name).map(Some)
    } else {
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => symbols::delimiter_char(c),
            _ => None,
        }
    };
    found.ok_or_else(|| Error::parse(format!("'{text}' is not a delimiter"), at))
}

/// Converts a TeX dimension such as `2pt` or `-0.5em` to em, relative to a
/// 10pt font.
/// Whether a dimension's unit is relative to the font size (em, ex, mu).
fn relative_unit(text: &str) -> bool {
    length_unit(text) != LengthUnit::Absolute
}

/// The unit of a dimension's text.
fn length_unit(text: &str) -> LengthUnit {
    let unit: String = text
        .trim_start_matches(|c: char| !c.is_ascii_alphabetic())
        .chars()
        .take(2)
        .collect();
    match unit.as_str() {
        "em" | "ex" => LengthUnit::Font,
        "mu" => LengthUnit::Math,
        _ => LengthUnit::Absolute,
    }
}

fn dimen(text: &str, start: usize) -> Result<f32, Error> {
    let text = text.trim();
    {
        let unit_at = text
            .find(|c: char| c.is_ascii_alphabetic())
            .unwrap_or(text.len());
        let (number, unit) = text.split_at(unit_at);
        let number: f32 = number
            .trim()
            .parse()
            .map_err(|_| Error::parse(format!("invalid dimension '{text}'"), start))?;
        // Relative to a 10pt font: 1em = 10pt.
        let em_per_unit = match unit.trim() {
            "em" => 1.0,
            "ex" => 0.431,
            "pt" => 0.1,
            "mm" => 0.2845,
            "cm" => 2.845,
            "in" => 7.227,
            "pc" => 1.2,
            // 1/72 in; pdfTeX's \pdfpxdimen is 1bp too.
            "bp" | "px" => 7.227 / 72.0,
            "dd" => 0.1 * 1238.0 / 1157.0,
            "cc" => 1.2 * 1238.0 / 1157.0,
            "sp" => 0.1 / 65536.0,
            "mu" => 1.0 / 18.0,
            _ => return Err(Error::parse(format!("invalid dimension '{text}'"), start)),
        };
        Ok(number * em_per_unit)
    }
}

impl Parser {
    /// The class of the next token, without consuming or parsing it: a
    /// character or a symbol command. A group is an Ord atom; anything else
    /// is unknown.
    fn next_class(&self) -> Option<AtomClass> {
        let rest = self.rest().trim_start();
        let mut chars = rest.chars();
        match chars.next()? {
            '{' => Some(AtomClass::Ord),
            '\\' => {
                let after = &rest[1..];
                let len = after
                    .find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(after.len())
                    .max(after.chars().next().map_or(0, char::len_utf8));
                let name = &after[..len.min(after.len())];
                symbols::symbol_command(name)
                    .map(|(_, class, _)| class)
                    .or_else(|| symbols::large_operator(name).map(|_| AtomClass::Op))
            }
            '}' | '&' | '^' | '_' => None,
            c => Some(symbols::classify_char(c).1),
        }
    }

    /// Parses an argument as text, spaces included: a `{...}` group (nested
    /// braces kept), or a single character.
    fn parse_raw_arg(&mut self) -> Result<String, Error> {
        self.skip_ws();
        let start = self.pos;
        match self.bump() {
            Some('{') => {}
            Some(c) => return Ok(c.to_string()),
            None => return Err(Error::parse("expected an argument", start)),
        }
        let text_start = self.pos;
        let mut depth = 0;
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    self.bump();
                }
                '{' => depth += 1,
                '}' if depth == 0 => return Ok(self.src[text_start..self.pos - 1].to_string()),
                '}' => depth -= 1,
                _ => {}
            }
        }
        Err(Error::parse("unclosed group: expected '}'", self.pos))
    }

    /// Parses a `{...}` argument as plain text (no nesting), e.g. for `\operatorname`.
    fn parse_text_arg(&mut self) -> Result<String, Error> {
        self.skip_ws();
        let start = self.pos;
        if self.bump() != Some('{') {
            return Err(Error::parse("expected '{'", start));
        }
        // Escapes (`\}`) and nested braces stay part of the text.
        let text_start = self.pos;
        let mut depth = 0;
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    self.bump();
                }
                '{' => depth += 1,
                '}' if depth == 0 => {
                    return Ok(self.src[text_start..self.pos - 1].trim().to_string());
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        Err(Error::parse("unclosed group: expected '}'", self.pos))
    }
}

/// The rows `out` as [`Parser::parse_rows`] returns them; `last_blank` if
/// the last is a single cell with nothing in its source.
#[inline(never)]
fn finish_rows(mut out: Rows, last_blank: bool) -> Rows {
    // A trailing `\\` does not start a new row; rules after it go below
    // the last row.
    if out.cells.len() > 1
        && last_blank
        && out.cells.last().is_some_and(|row| row.len() == 1)
        && out.tags.last().is_none_or(|t| *t == TagSpec::default())
        && out.shoves.last() == Some(&None)
    {
        out.cells.pop();
        out.tags.pop();
        out.shoves.pop();
        out.backgrounds.pop();
    }
    out.extra_gaps.resize(out.cells.len(), 0.0);
    out.absolute_gaps.resize(out.cells.len(), false);
    out
}

/// The state of the grid around one whose rows are being parsed.
struct OuterRows {
    multline_nest: Option<u32>,
    shove: Option<ColumnAlign>,
    table: Option<TableColors>,
    align: Align,
}

/// An environment being parsed: its name and arguments.
struct Environment {
    name: String,
    /// Where its name starts.
    name_at: usize,
    /// For a display environment, whether it numbers its equations.
    display: Option<bool>,
    /// amsmath's position (`aligned` and friends).
    position: Position,
    /// The columns of `array` and friends, and where they are given.
    preamble: Option<(Preamble, usize)>,
    /// mathtools' multlined options.
    mult_position: Position,
    mult_width: Option<Length>,
    mult_gaps: (Length, Length),
    /// The alignment of mathtools' matrices' columns.
    mt_align: Option<ColumnAlign>,
    /// How each column's cells are parsed.
    modes: Vec<CellMode>,
    /// `indentalign`'s arguments.
    indent: Option<([ColumnAlign; 3], [Length; 3])>,
    /// The number of column pairs of `alignat` and friends.
    pairs: Option<usize>,
    /// The kind of a display environment.
    kind: Option<EquationKind>,
    /// Whether each row takes its own tag.
    per_row_tags: bool,
    /// The environment around it that takes no tags.
    outer_untaggable: Option<String>,
    /// Whether colortbl's commands apply in it.
    colortbl: bool,
}

/// What ends a list of rows.
#[derive(Debug, Clone, Copy)]
enum RowsEnd<'n> {
    /// `\end{name}`.
    Env(&'n str),
    /// The `}` closing a plain TeX alignment's argument.
    Brace,
}

/// The rows of an environment or plain TeX alignment, as parsed.
#[derive(Debug, Default)]
struct Rows {
    cells: Vec<Vec<Node>>,
    /// One per row, if the rows take tags.
    tags: Vec<TagSpec>,
    /// The tag form in effect at the end of each row, with `tags`.
    tag_forms: Vec<TagForm>,
    /// Space after each row, from `\\[<dimen>]`.
    extra_gaps: Vec<f32>,
    /// Whether each extra gap is in an absolute unit.
    absolute_gaps: Vec<bool>,
    /// Rules above each row, and below the last.
    hlines: Vec<Vec<LineStyle>>,
    /// `\shoveleft` / `\shoveright` of each row (`multline`).
    shoves: Vec<Option<ColumnAlign>>,
    /// colortbl's color behind each cell.
    backgrounds: Vec<Vec<Option<Color>>>,
}

/// LaTeX's array strut: 70% and 30% of the 12pt \baselineskip.
const ARRAY_STRUT: (f32, f32) = (0.84, 0.36);
/// amsmath's subarray strut: 70% and 30% of the script \baselineskip.
const SUBARRAY_STRUT: (f32, f32) = (0.49, 0.21);
/// amsmath's \minalignsep: 10pt between the column pairs of an alignment.
const MIN_ALIGN_SEP: f32 = 1.0;

/// A grid of `rows` as a LaTeX array sets it: centered text-style cells
/// with struts, touching rows, no space between columns.
fn grid(rows: &mut Rows) -> Array {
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
    }
}

/// amsmath's alignments (`aligned`, `align`, `split`, ...): pairs of
/// columns aligned right and left, `pair_gap` apart, in display style, with
/// \strut@ and \openup\jot (`jot`). Each left-aligned cell starts with an empty
/// Ord (`{}#`), so `&=` keeps the space before the relation.
fn aligned(base: Array, pair_gap: f32, jot: f32) -> Array {
    let columns = base.rows.iter().map(Vec::len).max().unwrap_or(0);
    let rows = base
        .rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .enumerate()
                .map(|(j, cell)| match cell {
                    Node::Row(mut items) if j % 2 == 1 => {
                        items.insert(0, Node::Row(Vec::new()));
                        Node::Row(items)
                    }
                    other => other,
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
/// with \strut@ and \openup\jot (`jot`).
fn gathered(base: Array, jot: f32) -> Array {
    Array {
        columns: Vec::new(),
        column_gaps: vec![0.0],
        style: Style::Display,
        interline: Interline::openup(jot),
        ..base
    }
}

/// LaTeX's eqnarray: `\hfil$\displaystyle{#}$` & `\hskip2\arraycolsep
/// \hfil${#}$\hfil` & `\hskip2\arraycolsep$\displaystyle{#}$\hfil`, the
/// middle column in text style, at \normalbaselines with \jot more after
/// each `\\`.
fn eqnarray(base: Array, jot: f32) -> Array {
    let n = base.rows.len();
    let rows = base
        .rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .enumerate()
                .map(|(j, cell)| match cell {
                    Node::Row(mut items) if j == 1 => {
                        items.insert(0, Node::StyleSwitch(Style::Text));
                        Node::Row(items)
                    }
                    other => other,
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
fn small_matrix(base: Array) -> Node {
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
    Node::Row(vec![
        Node::Row(Vec::new()),
        Node::Space(3.0 / 18.0),
        Node::Array(Box::new(array)),
        Node::Space(3.0 / 18.0),
    ])
}

/// An environment's name without its star.
fn base_name(name: &str) -> &str {
    name.strip_suffix('*').unwrap_or(name)
}

/// `node`, with delimiters around it if there are any.
fn delimited(open: Option<char>, node: Node, close: Option<char>) -> Node {
    if open.is_some() || close.is_some() {
        Node::Delimited {
            open,
            body: vec![node],
            close,
        }
    } else {
        node
    }
}

/// How the cells of an `array` column are set.
#[derive(Debug, Clone, PartialEq)]
enum ColumnKind {
    /// `l`, `c`, `r`: math.
    Math,
    /// `p{w}`, `m{w}`, `b{w}`: a paragraph of text `w` wide (LaTeX's
    /// \parbox), standing on its first line, centered, or on its last.
    Paragraph(Length, Position),
    /// `w{a}{w}`, `W{a}{w}`: math in a box `w` wide (array.sty).
    Fixed(Length),
    /// `@{...}` (no \arraycolsep beside it) and `!{...}` (kept): the same
    /// math in every row.
    Extra { content: String, spaced: bool },
}

/// One column of an `array` preamble.
#[derive(Debug, Clone)]
struct ColumnSpec {
    align: ColumnAlign,
    kind: ColumnKind,
    /// `>{...}` and `<{...}`: source put before and after each cell.
    pre: String,
    post: String,
}

/// An `array` preamble: its columns, and the rules before each column and
/// after the last.
#[derive(Debug, Clone)]
struct Preamble {
    columns: Vec<ColumnSpec>,
    lines: Vec<Vec<LineStyle>>,
}

/// How many column specifiers a preamble may expand to (MathJax's guard
/// against looping `\newcolumntype`s).
const MAX_COLUMN_TOKENS: usize = 10000;
/// How long, in bytes, a preamble may grow as it is expanded: a bound on
/// the work and memory of `*{n}{...}` and column types (an error like
/// MathJax's for too many specifiers beyond it).
const MAX_PREAMBLE_LEN: usize = 20000;

/// The error for a preamble that expands too far.
fn too_many_columns(at: usize) -> Error {
    Error::parse(
        "too many column specifiers (perhaps looping column definitions?)",
        at,
    )
}

/// `head` and then `rest`, the preamble still to read, if not too long.
fn expanded(head: &str, rest: &str, at: usize) -> Result<String, Error> {
    if head.len().saturating_add(rest.len()) > MAX_PREAMBLE_LEN {
        return Err(too_many_columns(at));
    }
    Ok(join_source(head, rest))
}

/// A braced argument of a column specifier `c` at `*i` in `template` (or a
/// single character), after white space.
fn column_arg(template: &str, i: &mut usize, c: char, at: usize) -> Result<String, Error> {
    let rest = &template[*i..];
    // Any white space, which TeX reads as a space.
    let skipped = rest.len() - rest.trim_start().len();
    *i += skipped;
    let rest = &template[*i..];
    let Some(first) = rest.chars().next() else {
        return Err(Error::parse(
            format!("missing argument for {c} column declaration"),
            at,
        ));
    };
    if first != '{' {
        *i += first.len_utf8();
        return Ok(first.to_string());
    }
    let mut depth = 0;
    let mut chars = rest.char_indices();
    while let Some((k, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    *i += k + 1;
                    return Ok(rest[1..k].to_string());
                }
            }
            _ => {}
        }
    }
    Err(Error::parse("missing close brace", at))
}

/// `text` with each `#k` replaced by the `k`th of `args`, and `##` by `#`,
/// as TeX reads a macro's replacement text.
fn substitute_args(text: &str, args: &[String]) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    // Whether `out` ends with an argument, which a letter must not continue.
    let mut after_arg = false;
    while let Some(c) = chars.next() {
        if c != '#' {
            if std::mem::take(&mut after_arg) {
                out = join_source(&out, c.encode_utf8(&mut [0; 4]));
            } else {
                out.push(c);
            }
            continue;
        }
        match chars.peek().copied() {
            Some('#') => {
                chars.next();
                out.push('#');
            }
            Some(d) => match d
                .to_digit(10)
                .and_then(|k| args.get((k as usize).checked_sub(1)?))
            {
                Some(arg) => {
                    chars.next();
                    out = join_source(&out, arg);
                    after_arg = true;
                }
                None => out.push('#'),
            },
            None => out.push('#'),
        }
    }
    out
}

/// A width argument of a `p`, `m`, `b`, `w` or `W` column.
fn column_width(template: &str, i: &mut usize, c: char, at: usize) -> Result<Length, Error> {
    let arg = column_arg(template, i, c, at)?;
    let em = dimen(&arg, at).map_err(|_| {
        Error::parse(
            format!("missing dimension or its units for {c} column declaration"),
            at,
        )
    })?;
    Ok(Length {
        em,
        unit: length_unit(&arg),
    })
}

/// Parses an `array` preamble, as MathJax's ColumnParser reads it: `l c r`,
/// `p m b` paragraphs, `w W` fixed widths, `| :` rules, `> <` source around
/// cells, `@ !` material between columns, `*{n}{...}` repetition, `{...}`
/// groups, MathJax's `P M B` (math paragraphs) and the column types of
/// `\newcolumntype`.
fn column_spec(
    spec: &str,
    at: usize,
    defined: &BTreeMap<char, (usize, String)>,
) -> Result<Preamble, Error> {
    let mut template = spec.trim().to_string();
    let mut i = 0;
    let mut columns: Vec<ColumnSpec> = Vec::new();
    let mut lines: Vec<Vec<LineStyle>> = vec![Vec::new()];
    let mut pending_pre = String::new();
    let mut steps = 0;
    let push = |columns: &mut Vec<ColumnSpec>,
                lines: &mut Vec<Vec<LineStyle>>,
                pre: &mut String,
                align: ColumnAlign,
                kind: ColumnKind| {
        columns.push(ColumnSpec {
            align,
            kind,
            pre: std::mem::take(pre),
            post: String::new(),
        });
        lines.push(Vec::new());
    };
    while let Some(c) = template[i..].chars().next() {
        steps += 1;
        if steps > MAX_COLUMN_TOKENS {
            return Err(too_many_columns(at));
        }
        i += c.len_utf8();
        // A column type of \newcolumntype, which can redefine any other.
        if let Some((n, replacement)) = defined.get(&c) {
            let mut args = Vec::with_capacity(*n);
            for _ in 0..*n {
                args.push(column_arg(&template, &mut i, c, at)?);
            }
            let text = substitute_args(replacement, &args);
            template = expanded(&text, &template[i..], at)?;
            i = 0;
            continue;
        }
        match c {
            'l' | 'c' | 'r' => {
                let align = match c {
                    'l' => ColumnAlign::Left,
                    'c' => ColumnAlign::Center,
                    _ => ColumnAlign::Right,
                };
                push(
                    &mut columns,
                    &mut lines,
                    &mut pending_pre,
                    align,
                    ColumnKind::Math,
                );
            }
            'p' | 'm' | 'b' => {
                let width = column_width(&template, &mut i, c, at)?;
                let position = match c {
                    'p' => Position::Top,
                    'm' => Position::Center,
                    _ => Position::Bottom,
                };
                push(
                    &mut columns,
                    &mut lines,
                    &mut pending_pre,
                    ColumnAlign::Left,
                    ColumnKind::Paragraph(width, position),
                );
            }
            'w' | 'W' => {
                let align = match column_arg(&template, &mut i, c, at)?.trim() {
                    "l" => ColumnAlign::Left,
                    "c" => ColumnAlign::Center,
                    "r" => ColumnAlign::Right,
                    other => {
                        return Err(Error::parse(
                            format!("illegal alignment '{other}' for {c} column declaration"),
                            at,
                        ));
                    }
                };
                let width = column_width(&template, &mut i, c, at)?;
                push(
                    &mut columns,
                    &mut lines,
                    &mut pending_pre,
                    align,
                    ColumnKind::Fixed(width),
                );
            }
            '|' | ':' => {
                let style = if c == '|' {
                    LineStyle::Solid
                } else {
                    LineStyle::Dashed
                };
                lines.last_mut().expect("a boundary").push(style);
            }
            '>' => {
                let arg = column_arg(&template, &mut i, c, at)?;
                pending_pre = join_source(&arg, &pending_pre);
            }
            '<' => {
                let arg = column_arg(&template, &mut i, c, at)?;
                if let Some(last) = columns.last_mut() {
                    last.post = join_source(&arg, &last.post);
                }
            }
            '@' | '!' => {
                let content = column_arg(&template, &mut i, c, at)?;
                push(
                    &mut columns,
                    &mut lines,
                    &mut String::new(),
                    ColumnAlign::Center,
                    ColumnKind::Extra {
                        content,
                        spaced: c == '!',
                    },
                );
            }
            '*' => {
                let count = column_arg(&template, &mut i, c, at)?;
                let body = column_arg(&template, &mut i, c, at)?;
                let n: usize = count
                    .parse()
                    .ok()
                    .filter(|n: &usize| n.to_string() == count)
                    .ok_or_else(|| {
                        Error::parse("first argument to * column specifier must be a number", at)
                    })?;
                // Bounded before it is built.
                if n.saturating_mul(body.len()) > MAX_PREAMBLE_LEN {
                    return Err(too_many_columns(at));
                }
                template = expanded(&body.repeat(n), &template[i..], at)?;
                i = 0;
            }
            '{' => {
                i -= 1;
                let group = column_arg(&template, &mut i, c, at)?;
                template = format!("{group}{}", &template[i..]);
                i = 0;
            }
            // MathJax's paragraph columns of math.
            'P' | 'M' | 'B' => {
                let width = column_arg(&template, &mut i, c, at)?;
                let kind = c.to_ascii_lowercase();
                template = expanded(
                    &format!(">{{$}}{kind}{{{width}}}<{{$}}"),
                    &template[i..],
                    at,
                )?;
                i = 0;
            }
            c if c.is_whitespace() => {}
            _ => return Err(Error::parse(format!("illegal pream-token ({c})"), at)),
        }
    }
    Ok(Preamble { columns, lines })
}

/// `a` followed by `b`, a space between them if `a` ends with a control
/// word that `b` would continue (MathJax's ParseUtil.addArgs).
fn join_source(a: &str, b: &str) -> String {
    let trailing_letters = a.len() - a.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len();
    let head = &a[..a.len() - trailing_letters];
    let backslashes = head.len() - head.trim_end_matches('\\').len();
    let control_word = trailing_letters > 0 && backslashes % 2 == 1;
    if control_word && b.starts_with(|c: char| c.is_ascii_alphabetic()) {
        format!("{a} {b}")
    } else {
        format!("{a}{b}")
    }
}

/// Cell modes with column `n` in text mode (plain TeX's `\cases` and
/// `\eqalignno`), the others math.
fn text_column(n: usize) -> Vec<CellMode> {
    let mut modes = vec![CellMode::Math; n];
    modes.push(CellMode::Text {
        pre: String::new(),
        post: String::new(),
        paragraph: None,
    });
    modes
}

/// How the cells of a column are read.
#[derive(Debug, Clone, PartialEq)]
enum CellMode {
    /// Math, parsed in place.
    Math,
    /// Math with source around it (`>{...}`, `<{...}`), parsed again.
    Wrapped { pre: String, post: String },
    /// Its source, parsed as a tag's text (`\eqalignno`'s numbers, set as
    /// math in the row's tag).
    Raw,
    /// Text, with source around it, set as a paragraph of the given width
    /// and position if any.
    Text {
        pre: String,
        post: String,
        paragraph: Option<(Length, Position)>,
    },
}

impl Preamble {
    /// How the cells written in the source are read: one mode per column
    /// that is not `@{}` or `!{}`.
    fn cell_modes(&self) -> Vec<CellMode> {
        self.columns
            .iter()
            .filter_map(|col| {
                let (pre, post) = (col.pre.clone(), col.post.clone());
                match &col.kind {
                    ColumnKind::Extra { .. } => None,
                    ColumnKind::Paragraph(width, position) => Some(CellMode::Text {
                        pre,
                        post,
                        paragraph: Some((*width, *position)),
                    }),
                    _ if pre.is_empty() && post.is_empty() => Some(CellMode::Math),
                    _ => Some(CellMode::Wrapped { pre, post }),
                }
            })
            .collect()
    }

    /// The space on each side of each column: `colsep` (half the space
    /// between two columns), none beside `@{}` material, none around `@{}`
    /// or `!{}` material itself.
    fn pads(&self, colsep: f32) -> Vec<(f32, f32)> {
        let mut pads: Vec<(f32, f32)> = self
            .columns
            .iter()
            .map(|col| match col.kind {
                ColumnKind::Extra { .. } => (0.0, 0.0),
                _ => (colsep, colsep),
            })
            .collect();
        // A rule between `@{}` and a column keeps the column's space, as
        // MathJax's ColumnParser has it.
        for (k, col) in self.columns.iter().enumerate() {
            if matches!(col.kind, ColumnKind::Extra { spaced: false, .. }) {
                if k > 0 && self.lines[k].is_empty() {
                    pads[k - 1].1 = 0.0;
                }
                if k + 1 < pads.len() && self.lines[k + 1].is_empty() {
                    pads[k + 1].0 = 0.0;
                }
            }
        }
        pads
    }
}

/// The parser of a mathtools command.
fn mt_command(name: &str) -> Command {
    match name {
        // mathtools' \mathllap[style]{math} and friends: `{}\llap{$style
        // math$}`, the cramped ones in the cramped style.
        "mathllap" | "mathrlap" | "mathclap" | "crampedllap" | "crampedrlap" | "crampedclap" => {
            |p, name, _| {
                let level = p.mt_style_option()?;
                let body = p.parse_atom()?;
                let cramped = name.starts_with("cramped");
                let body = if cramped {
                    Node::Cramped {
                        level,
                        body: Box::new(body),
                    }
                } else {
                    match level {
                        Some(level) => Node::Row(vec![Node::StyleSwitch(level), body]),
                        None => body,
                    }
                };
                let side = match name.as_bytes()[name.len() - 4] {
                    b'l' => LapSide::Left,
                    b'r' => LapSide::Right,
                    _ => LapSide::Center,
                };
                Ok(Node::Lap {
                    side,
                    body: Box::new(body),
                })
            }
        }
        // mathtools' text laps: \clap{text}, \textllap, \textrlap,
        // \textclap.
        "clap" | "textllap" | "textrlap" | "textclap" => |p, name, _| {
            let text = p.parse_raw_arg()?;
            let text = p.text_math(text, None)?;
            let side = match name {
                "textllap" => LapSide::Left,
                "textrlap" => LapSide::Right,
                _ => LapSide::Center,
            };
            Ok(Node::Lap {
                side,
                body: Box::new(Node::Text {
                    text,
                    variant: None,
                }),
            })
        },
        // mathtools' \cramped[style]{math}: the math in the cramped style.
        "cramped" => |p, _, _| {
            let level = p.mt_style_option()?;
            Ok(Node::Cramped {
                level,
                body: Box::new(p.parse_atom()?),
            })
        },
        // mathtools' \mathmbox{math} (\mbox{$math$} in the current
        // style) and \mathmakebox[width][pos]{math} (\makebox's).
        "mathmbox" => |p, _, _| Ok(Node::Row(vec![p.parse_atom()?])),
        "mathmakebox" => |p, _, _| {
            let size = p.box_options()?;
            let body = p.parse_atom()?;
            Ok(match size {
                None => Node::Row(vec![body]),
                Some(size) => framed(body, [Length::default(); 2], size, None, None),
            })
        },
        // mathtools' colons: \vcentcolon (\mathrel{\mathop:}, centered
        // on the axis), \ordinarycolon, and the relations made of them.
        // (Its `:` is \ordinarycolon, the character's own, for `:` may be
        // \vcentcolon itself: mathtools' `centercolon`.) MathJax's name
        // for it is \vcentercolon.
        "vcentcolon" | "vcentercolon" => |p, _, _| {
            let at = p.pos;
            p.expand(r"\mathrel{\mathop\ordinarycolon}", at)
        },
        "ordinarycolon" => |_, _, _| {
            Ok(Node::Symbol {
                ch: ':',
                class: AtomClass::Rel,
            })
        },
        name if mt_colon(name, false).is_some() => |p, name, _| {
            let at = p.pos;
            let legacy = p.mt_flag("legacycolonsymbols");
            // MathJax's `use-unicode`: the character, where there is one.
            if p.mt_flag("use-unicode") {
                if let Some(ch) = mt_colon_char(name, legacy) {
                    return Ok(Node::Symbol {
                        ch,
                        class: AtomClass::Rel,
                    });
                }
            }
            let source = mt_colon(name, legacy).expect("a colon relation");
            // The pieces are relations, with no space between them.
            p.expand(&format!(r"\mathrel{{{source}}}"), at)
        },
        // mathtools' \bigtimes: a large × of a size by style, centered
        // on the axis, taking limits in display style.
        "bigtimes" => |p, _, _| {
            let at = p.pos;
            let size =
                |size: &str| format!(r"{{\vcenter{{{size}\textstyle\mkern-2mu\times\mkern-2mu}}}}");
            let source = format!(
                r"\mathop{{\mathchoice{}{}{}{}}}",
                size(r"\huge"),
                size(r"\LARGE"),
                size(""),
                size(r"\footnotesize")
            );
            p.expand(&source, at)
        },
        // mathtools' \splitfrac and \splitdfrac: a fraction with no rule,
        // its numerator to the left and its denominator to the right,
        // a \quad apart, the denominator with a \mathstrut.
        "splitfrac" | "splitdfrac" => |p, name, _| {
            let at = p.pos;
            let num = p.raw_command_arg()?;
            let den = p.raw_command_arg()?;
            let text = if name == "splitfrac" {
                r"\textstyle "
            } else {
                ""
            };
            let num = p.parse_source(&[text, &num, r"\quad"].concat(), at)?;
            let den = p.parse_source(&[text, r"\quad\mathstrut ", &den].concat(), at)?;
            Ok(split_frac(name, num, den))
        },
        // mathtools' \xmathstrut[down]{up}: a phantom ( taller by `up`
        // and deeper by `down` (default `up`) times its height.
        "xmathstrut" => |p, _, _| {
            let at = p.pos;
            let down = p.optional_arg()?.map(|(d, _)| d);
            let up = p.raw_command_arg()?;
            let number = |n: &str| -> Result<f32, Error> {
                let n = n.trim();
                let digits = n.strip_prefix(['+', '-']).unwrap_or(n);
                let valid = !digits.is_empty()
                    && digits != "."
                    && digits.chars().filter(|c| *c == '.').count() <= 1
                    && digits.chars().all(|c| c.is_ascii_digit() || c == '.');
                valid
                    .then(|| n.parse().ok())
                    .flatten()
                    .ok_or_else(|| Error::parse(r"Argument to \xmathstrut is not a number", at))
            };
            let up = number(&up)?;
            let down = match down {
                Some(d) => number(&d)?,
                None => up,
            };
            Ok(Node::XMathStrut { up, down })
        },
        // mathtools' \overbracket[thickness][height]{math} and
        // \underbracket: an operator taking limits.
        "overbracket" | "underbracket" => |p, name, _| {
            let mut length = |default: f32| -> Result<Length, Error> {
                Ok(match p.optional_arg()? {
                    Some((d, at)) if !d.trim().is_empty() => Length {
                        em: dimen(&d, at)?,
                        unit: length_unit(&d),
                    },
                    _ => Length::font(default),
                })
            };
            // \braceld's height in cmex10 (its TFM), and .7 x-height.
            let thickness = length(0.12)?;
            let height = length(0.7 * 0.430_555)?;
            let body = p.parse_atom()?;
            Ok(Node::Operator {
                op: Operator::Body(Box::new(Node::Bracket {
                    body: Box::new(body),
                    over: name == "overbracket",
                    thickness,
                    height,
                })),
                limits: Limits::Always,
            })
        },
        // mathtools' \nuparrow and \ndownarrow (\nrightarrow and
        // \nleftarrow turned), as MathJax draws them: the arrow with a
        // stroke across.
        "nuparrow" | "ndownarrow" => |p, name, _| {
            let at = p.pos;
            let (arrow, dy) = if name == "nuparrow" {
                (r"\uparrow", ".06em")
            } else {
                (r"\downarrow", ".25em")
            };
            let source = format!(
                r"\mathrel{{\centerOver{{{arrow}}}{{\raise{dy}{{\enclose{{updiagonalstrike}}[data-thickness=.05em,data-padding=0]{{\Space{{.4em}}{{.2em}}{{0em}}}}}}}}}}"
            );
            p.expand(&source, at)
        },
        // mathtools' \vdotswithin{symbol}: \vdots centered in a box as
        // wide as `{}symbol{}`.
        // \Aboxed's measure of a part: its \phantom, parsed apart.
        "MTAboxedphantom" => |p, _, _| p.measured_phantom(),
        // Half the width of its argument, drawing nothing.
        "MTAboxedhalf" => |p, _, _| Ok(Node::HalfPhantom(Box::new(p.parse_atom()?))),
        "vdotswithin" => |p, _, _| {
            // `{}#1{}`: the argument's tokens, not a group of them, so
            // `=` keeps its spaces.
            let at = p.pos;
            let symbol = p.raw_command_arg()?;
            let width = p.parse_source(&["{}", &symbol, "{}"].concat(), at)?;
            let vdots = p.expand(r"\vdots", at)?;
            Ok(vdots_within(width, vdots))
        },
        // mathtools' \refeq: \ref, without parentheses.
        "refeq" => |p, _, _| {
            let at = p.pos;
            let label = p.parse_raw_arg()?;
            p.expand(&format!(r"\ref{{{label}}}"), at)
        },
        // mathtools' \prescript{sup}{sub}{arg}: `\mathop{}`, the scripts on
        // an `\mathopen` as tall as `arg`, then `arg`.
        "prescript" => |p, _, _| {
            let sup = p.prescript_part("sup")?;
            let sub = p.prescript_part("sub")?;
            let arg = p.prescript_part("arg")?;
            Ok(Node::Row(vec![
                Node::Operator {
                    op: Operator::Body(Box::new(Node::Row(Vec::new()))),
                    limits: Limits::Never,
                },
                Node::PreScripts(Box::new([sup, sub])),
                arg,
            ]))
        },
        // mathtools' \adjustlimits{op}_{limit}{op}_{limit}.
        "adjustlimits" => |p, _, _| {
            let at = p.pos;
            let op1 = p.parse_atom()?;
            let sub = |p: &mut Parser| -> Result<Node, Error> {
                p.skip_ws();
                if p.peek() != Some('_') {
                    return Err(Error::parse(
                        r"Use of \adjustlimits doesn't match its definition",
                        at,
                    ));
                }
                p.bump();
                p.parse_atom()
            };
            let lim1 = sub(p)?;
            let op2 = p.parse_atom()?;
            let lim2 = sub(p)?;
            Ok(Node::AdjustLimits(Rc::new(AdjustedLimits {
                parts: [op1, lim1, op2, lim2],
                sup: None,
                limits: Limits::Always,
            })))
        },
        _ => unreachable!("not a mathtools command: {name}"),
    }
}

/// Whether `name` is one of the mathtools commands of
/// [`Parser::mt_command`].
fn is_mt_command(name: &str) -> bool {
    mt_colon(name, false).is_some()
        || matches!(
            name,
            "mathllap"
                | "mathrlap"
                | "mathclap"
                | "crampedllap"
                | "crampedrlap"
                | "crampedclap"
                | "clap"
                | "textllap"
                | "textrlap"
                | "textclap"
                | "cramped"
                | "mathmbox"
                | "mathmakebox"
                | "vcentcolon"
                | "vcentercolon"
                | "ordinarycolon"
                | "bigtimes"
                | "splitfrac"
                | "splitdfrac"
                | "xmathstrut"
                | "overbracket"
                | "underbracket"
                | "nuparrow"
                | "ndownarrow"
                | "refeq"
                | "vdotswithin"
                | "MTAboxedphantom"
                | "MTAboxedhalf"
                | "prescript"
                | "adjustlimits"
        )
}

/// The parts of `text` before its first `&` and between it and the next
/// (outside braces), as TeX's `\@Aboxed#1&#2&#3\ENDDNE` reads
/// `text&&\ENDDNE`.
fn split_at_tabs(text: &str) -> (&str, &str) {
    let mut tabs = Vec::new();
    let mut depth = 0usize;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '&' if depth == 0 => tabs.push(i),
            _ => {}
        }
    }
    match tabs[..] {
        [] => (text, ""),
        [a] => (&text[..a], &text[a + 1..]),
        [a, b, ..] => (&text[..a], &text[a + 1..b]),
    }
}

/// Appends `text` to `out` as tokens: a space between a control word ending
/// `out` and a letter starting `text`, which would otherwise lengthen it.
fn push_joined(out: &mut String, text: &str) {
    if ends_in_control_word(out) && text.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out.push(' ');
    }
    out.push_str(text);
}

/// Whether `text` ends in a control word (`\alpha`), which a letter after
/// it would lengthen.
fn ends_in_control_word(text: &str) -> bool {
    let letters = text.len()
        - text
            .trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .len();
    letters > 0 && {
        let before = &text[..text.len() - letters];
        // A backslash not itself escaped.
        let slashes = before.len() - before.trim_end_matches('\\').len();
        slashes % 2 == 1
    }
}

/// The mathtools commands [`Parser::mt_in_row`] handles, longer names
/// before their prefixes.
const MT_ROW_COMMANDS: [&str; 17] = [
    "MoveEqLeft",
    "Aboxed",
    "MakeAboxedCommand",
    "mathtoolsset",
    "ArrowBetweenLines",
    "shortvdotswithin",
    "MTFlushSpaceAbove",
    "MTFlushSpaceBelow",
    "newtagform",
    "renewtagform",
    "usetagform",
    "DeclarePairedDelimiterXPP",
    "DeclarePairedDelimitersXPP",
    "DeclarePairedDelimiterX",
    "DeclarePairedDelimitersX",
    "DeclarePairedDelimiter",
    "DeclarePairedDelimiters",
];

/// mathtools' colon relations: the source of each, pieces of relations
/// with negative kerns between; with `legacycolonsymbols`, \coloneq,
/// \Coloneq, \eqcolon and \Eqcolon are its older ones, with a dash.
fn mt_colon(name: &str, legacy: bool) -> Option<&'static str> {
    const DBL: &str = r"\vcentcolon\mathrel{\mkern-.9mu}\vcentcolon";
    if legacy {
        let older = match name {
            "coloneq" => "colondash",
            "Coloneq" => "Colondash",
            "eqcolon" => "dashcolon",
            "Eqcolon" => "Dashcolon",
            _ => name,
        };
        return mt_colon(older, false);
    }
    Some(match name {
        "dblcolon" => DBL,
        "coloneqq" | "coloneq" => r"\vcentcolon\mathrel{\mkern-1.2mu}=",
        "Coloneqq" | "Coloneq" => r"\dblcolon\mathrel{\mkern-1.2mu}=",
        "eqqcolon" | "eqcolon" => r"=\mathrel{\mkern-1.2mu}\vcentcolon",
        "Eqqcolon" | "Eqcolon" => r"=\mathrel{\mkern-1.2mu}\dblcolon",
        "colonapprox" => r"\vcentcolon\mathrel{\mkern-1.2mu}\approx",
        "Colonapprox" => r"\dblcolon\mathrel{\mkern-1.2mu}\approx",
        "colonsim" => r"\vcentcolon\mathrel{\mkern-1.2mu}\sim",
        "Colonsim" => r"\dblcolon\mathrel{\mkern-1.2mu}\sim",
        "approxcolon" => r"\approx\mathrel{\mkern-1.2mu}\vcentcolon",
        "Approxcolon" => r"\approx\mathrel{\mkern-1.2mu}\dblcolon",
        "simcolon" => r"\sim\mathrel{\mkern-1.2mu}\vcentcolon",
        "Simcolon" => r"\sim\mathrel{\mkern-1.2mu}\dblcolon",
        "colondash" => r"\vcentcolon\mathrel{\mkern-1.2mu}\mathrel{-}",
        "Colondash" => r"\dblcolon\mathrel{\mkern-1.2mu}\mathrel{-}",
        "dashcolon" => r"\mathrel{-}\mathrel{\mkern-1.2mu}\vcentcolon",
        "Dashcolon" => r"\mathrel{-}\mathrel{\mkern-1.2mu}\dblcolon",
        _ => return None,
    })
}

/// MathJax's characters for mathtools' colon relations, with its
/// `use-unicode` (and `legacycolonsymbols`, `legacy`), where it has one.
fn mt_colon_char(name: &str, legacy: bool) -> Option<char> {
    Some(match (name, legacy) {
        ("coloneqq", _) | ("coloneq", false) => '\u{2254}',
        // (MathJax gives \Coloneq U+2A7A, a greater-than with a circle in
        // it; it is \Coloneqq, `::=`, as mathtools defines it.)
        ("Coloneqq", _) | ("Coloneq", false) => '\u{2A74}',
        ("eqqcolon", _) | ("eqcolon", false) => '\u{2255}',
        ("dblcolon", _) => '\u{2237}',
        ("dashcolon", _) | ("eqcolon", true) => '\u{2239}',
        _ => return None,
    })
}

/// amsmath's `\ext@arrow` spaces of its own and mathtools' arrows.
const ARROW_0359: [u16; 4] = [0, 3, 5, 9];
const ARROW_3095: [u16; 4] = [3, 0, 9, 5];
const ARROW_0055: [u16; 4] = [0, 0, 5, 5];

/// How deep a formula may nest, in levels: an error beyond it, not a stack
/// overflow. Each atom is a level, and so is each row (the formula's, a
/// group's, a cell's, `\left ... \right`'s, math in text), each grid of
/// cells and each text holding math: `{...}` around an atom adds two
/// levels, `\frac{a}{...}` three, `\begin{matrix}...\end{matrix}` and
/// `\text{$...$}` three. A level takes at most about 1.5 KB of stack in a
/// debug build (much less optimized), so a formula this deep parses on a
/// 2 MiB stack, the default of Rust's threads and tests.
const MAX_DEPTH: u32 = 800;

/// The levels a tag's or tag form's text counts beyond its math's: the
/// commands of a row that read it have larger stack frames than an atom's
/// (about 6 KB in a debug build), and a definition used in the text may
/// come back to them, so a level stays within [`MAX_DEPTH`]'s budget.
const ROW_COMMAND_LEVELS: u32 = 5;

/// The error for a command not defined (or whose package is not loaded),
/// at `at`.
fn unknown_command(name: &str, at: usize) -> Error {
    Error::parse(format!("unknown command '\\{name}'"), at)
}

/// The error for an atom nested deeper than [`MAX_DEPTH`], at `at`.
#[inline(never)]
fn too_deep(at: usize) -> Error {
    Error::parse(
        format!("formula nested too deeply (more than {MAX_DEPTH} levels)"),
        at,
    )
}

/// The atom of a `{...}` group's `items`. As in TeX (tex.web §1186), a
/// group holding a single Ord character is that character, so `\hat{f}`
/// and `{x}^2` behave like `\hat f` and `x^2`. Other single atoms stay
/// grouped, which is how `{=}` acts as an Ord.
fn group(mut items: Vec<Node>) -> Node {
    if let [
        Node::Symbol {
            class: AtomClass::Ord,
            ..
        },
    ] = items.as_slice()
    {
        return items.remove(0);
    }
    Node::Row(items)
}

/// What follows an item of a row that is not an atom.
enum RowStep {
    /// The next item.
    Next,
    /// The end of the row.
    End,
    /// An atom (a command that is not a row item), which joins the row so.
    Atom(Join),
}

/// How an atom joins its row.
enum Join {
    /// As the next item.
    Push,
    /// As the superscript (`^`) or subscript (`_`) of the last item.
    Script(char),
    /// As a shoved line of `multline`: its items, then the given one.
    Shove(Option<Box<Node>>),
    /// Its items, in place (`\prescript`'s, as its macro expands).
    Splice,
}

/// Adds `atom`, read at `at`, to `items` as `join` says.
#[inline(never)]
fn join_atom(items: &mut Vec<Node>, atom: Node, join: Join, at: usize) -> Result<(), Error> {
    match join {
        Join::Push => items.push(atom),
        Join::Script(c) => attach_script(items, c, atom, at)?,
        Join::Splice => match atom {
            Node::Row(atoms) => items.extend(atoms),
            other => items.push(other),
        },
        Join::Shove(after) => {
            match atom {
                Node::Row(mut row) => items.append(&mut row),
                other => items.push(other),
            }
            items.extend(after.map(|node| *node));
        }
    }
    Ok(())
}

/// The error for a row whose input ended before `end`, at `at`.
#[inline(never)]
fn unclosed(end: End, at: usize) -> Error {
    match end {
        End::Input => unreachable!("the input ends the row"),
        End::Brace | End::BraceCell => Error::parse("unclosed group: expected '}'", at),
        End::Right => Error::parse(r"missing \right", at),
        End::Cell | End::Wrapper => Error::parse(r"missing \end", at),
        End::Bracket => Error::parse("missing ']'", at),
    }
}

/// Attaches `arg` to the last of `items` as its superscript (`c` is `^`)
/// or subscript (`_`), at `at`.
#[inline(never)]
fn attach_script(items: &mut Vec<Node>, c: char, arg: Node, at: usize) -> Result<(), Error> {
    // After \adjustlimits, a superscript is its second operator's, whose
    // subscript is set.
    if let Some(Node::AdjustLimits(a)) = items.last_mut() {
        let a = Rc::make_mut(a);
        return match (c, &a.sup) {
            ('^', None) => {
                a.sup = Some(arg);
                Ok(())
            }
            ('^', Some(_)) => Err(Error::parse("double superscript", at)),
            _ => Err(Error::parse("double subscript", at)),
        };
    }
    // Scripts right after a style switch have an empty base.
    let base = match items.pop() {
        Some(
            switch @ (Node::StyleSwitch(_)
            | Node::SizeSwitch(_)
            | Node::ColorSwitch(_)
            | Node::NonScript),
        ) => {
            items.push(switch);
            Node::Row(Vec::new())
        }
        Some(node) => node,
        None => Node::Row(Vec::new()),
    };
    let (base, mut sup, mut sub) = match base {
        Node::Scripts { base, sup, sub } => (base, sup, sub),
        other => (Box::new(other), None, None),
    };
    let (slot, what) = if c == '^' {
        (&mut sup, "superscript")
    } else {
        (&mut sub, "subscript")
    };
    if slot.is_some() {
        return Err(Error::parse(format!("double {what}"), at));
    }
    *slot = Some(Box::new(arg));
    items.push(Node::Scripts { base, sup, sub });
    Ok(())
}

/// The parser of a command from the symbol tables (a symbol, a large
/// operator, an accent, a font, ...), or of an unknown command.
fn table_command(name: &str) -> Command {
    if big_delimiter(name).is_some() {
        |p, name, _| {
            let (height, class) = big_delimiter(name).expect("a big delimiter");
            let delim = p.parse_delimiter()?;
            Ok(Node::SizedDelimiter {
                delim,
                height,
                class,
            })
        }
    } else if symbols::large_operator(name).is_some() {
        |_, name, _| {
            let (ch, limits) = symbols::large_operator(name).expect("a large operator");
            Ok(Node::Operator {
                op: Operator::Large(ch),
                limits,
            })
        }
    } else if symbols::operator_name(name).is_some() {
        |_, name, _| {
            let (text, limits) = symbols::operator_name(name).expect("an operator name");
            Ok(Node::Operator {
                op: Operator::Name(text.to_string()),
                limits,
            })
        }
    } else if symbols::accent_command(name).is_some() {
        |p, name, _| {
            let (accent, stretchy) = symbols::accent_command(name).expect("an accent");
            Ok(Node::Accent {
                accent,
                body: Box::new(p.parse_atom()?),
                stretchy,
            })
        }
    } else if symbols::space_command(name).is_some() {
        |_, name, _| Ok(space_node(symbols::space_command(name).expect("a space")))
    } else if symbols::symbol_command(name).is_some() {
        |p, name, _| {
            let (ch, class, kind) = symbols::symbol_command(name).expect("a symbol");
            let ch = symbols::styled(ch, kind, p.font, p.bold);
            if class == AtomClass::Op {
                // An operator that is not large (`\smallint`): an Op atom,
                // so it takes `\limits` (TeX's default is \displaylimits),
                // but it keeps its size.
                return Ok(Node::Operator {
                    op: Operator::Small(ch),
                    limits: Limits::Display,
                });
            }
            Ok(Node::Symbol { ch, class })
        }
    } else if math_font(name).is_some() {
        |p, name, _| {
            // `\mathbf{...}`: the argument in that font.
            let outer = p.font;
            p.font = math_font(name).expect("a math font");
            let arg = p.parse_atom();
            p.font = outer;
            arg
        }
    } else if name == "boldsymbol" {
        |p, _, _| {
            let outer = p.bold;
            p.bold = true;
            let arg = p.parse_atom();
            p.bold = outer;
            arg
        }
    } else if text_command(name).is_some() {
        |p, name, _| {
            let variant = text_command(name).expect("a text command");
            let text = p.parse_raw_arg()?;
            let text = p.text_math(text, None)?;
            Ok(Node::Text { text, variant })
        }
    } else {
        |_, name, start| Err(Error::parse(format!("unknown command '\\{name}'"), start))
    }
}

/// The class MathJax's `\centerOver` takes: its base's, that of the first
/// atom in the base's braces, else Ord.
fn centered_class(base: &Node) -> AtomClass {
    match base {
        Node::Row(items) => items.first().and_then(Node::class),
        other => other.class(),
    }
    .unwrap_or(AtomClass::Ord)
}

/// MathJax's `readKeyval`: `key=value` pairs separated by commas outside
/// braces, each trimmed and its outer braces removed; a key alone is
/// `true`.
fn keyval(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut parts = Vec::new();
    let (mut depth, mut from) = (0usize, 0);
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[from..]);
    let clean = |t: &str| {
        let mut t = t.trim();
        while t.starts_with('{') && braced(t) {
            t = &t[1..t.len() - 1];
        }
        t.to_string()
    };
    for part in parts {
        let (key, value) = match split_top_level(part, '=') {
            Some((k, v)) => (clean(k), clean(v)),
            None => (clean(part), "true".to_string()),
        };
        if !key.is_empty() {
            out.push((key, value));
        }
    }
    out
}

/// Whether `text`'s first brace closes at its end.
fn braced(text: &str) -> bool {
    let mut depth = 0;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1 == text.len();
                }
            }
            _ => {}
        }
    }
    false
}

/// `text` split at its first `sep` outside braces.
fn split_top_level(text: &str, sep: char) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            c if c == sep && depth == 0 => return Some((&text[..i], &text[i + 1..])),
            _ => {}
        }
    }
    None
}

/// A MathML length as MathJax reads one (`length2em`): a number with a
/// unit, a unit alone (1 of it), a percentage of `size` or a number times
/// `size` (`size` in em). `None` where MathJax falls back to `size`.
/// Absolute units stay absolute; em, ex and mu follow the style.
fn mathml_length(text: &str, size: f32) -> Option<Length> {
    let text = text.trim();
    let end = text
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+'))))
        .map_or(text.len(), |(i, _)| i);
    let (number, rest) = text.split_at(end);
    let m: f32 = if number.is_empty() {
        1.0
    } else {
        number.parse().ok()?
    };
    let unit = ["pt", "em", "ex", "mu", "px", "pc", "in", "mm", "cm", "%"]
        .into_iter()
        .find(|u| rest.starts_with(u));
    if number.is_empty() && unit.is_none() {
        return None;
    }
    Some(match unit {
        Some("%") => Length::math(m / 100.0 * size),
        Some(u @ ("em" | "ex" | "mu")) => Length::math(dimen(&format!("{m}{u}"), 0).ok()?),
        Some(u) => Length::absolute(dimen(&format!("{m}{u}"), 0).ok()?),
        None => Length::math(m * size),
    })
}

/// The attributes of MathJax's `\enclose`, `\cancel` and `\cancelto`
/// (ENCLOSE_OPTIONS); other keys are dropped, as MathJax drops them.
#[derive(Debug, Default)]
struct EncloseOptions {
    /// `mathcolor` (or the older `color`): everything's color.
    color: Option<Color>,
    /// `mathbackground` (or `background`): the color behind.
    background: Option<Color>,
    /// `data-thickness`: the lines' thickness.
    thickness: Option<Length>,
    /// `data-padding`.
    padding: Option<Length>,
    /// `data-arrowhead`: the arrowheads' shape, as MathJax gives it.
    arrowhead: Option<String>,
}

impl EncloseOptions {
    /// `data-arrowhead`'s three numbers, MathJax's defaults for those
    /// missing or not numbers.
    fn arrowhead(&self) -> [f32; 3] {
        let mut out = [4.0, 2.0, 1.0];
        if let Some(text) = &self.arrowhead {
            for (slot, part) in out.iter_mut().zip(text.split_whitespace()) {
                // parseFloat: the longest number at the start.
                if let Some(v) = (1..=part.len())
                    .rev()
                    .filter(|&n| part.is_char_boundary(n))
                    .find_map(|n| part[..n].parse::<f32>().ok().filter(|v| v.is_finite()))
                {
                    *slot = v;
                }
            }
        }
        out
    }

    fn read(text: &str) -> EncloseOptions {
        let mut out = EncloseOptions::default();
        let (mut color, mut mathcolor, mut background, mut mathbackground) =
            (None, None, None, None);
        for (key, value) in keyval(text) {
            // MathML hands colors to CSS, which ignores what it can't read.
            match key.as_str() {
                "color" => color = Some(crate::color::css(&value)),
                "mathcolor" => mathcolor = Some(crate::color::css(&value)),
                "background" => background = Some(crate::color::css(&value)),
                "mathbackground" => mathbackground = Some(crate::color::css(&value)),
                "data-thickness" => out.thickness = mathml_length(&value, THICKNESS),
                "data-padding" => out.padding = mathml_length(&value, PADDING),
                "data-arrowhead" => out.arrowhead = Some(value),
                _ => {}
            }
        }
        // MathJax: mathcolor || color, mathbackground || background.
        out.color = mathcolor.or(color).flatten();
        out.background = mathbackground.or(background).flatten();
        out
    }

    /// `node` in the options' colors, keeping its class: MathJax colors
    /// the menclose itself.
    /// `body` enclosed in the `notations` with these options.
    #[inline(never)]
    fn enclose(&self, notations: Vec<Notation>, body: Node) -> Node {
        self.wrap(Node::Enclose(Box::new(Enclose {
            notations,
            body,
            padding: self.padding,
            thickness: self.thickness,
            arrowhead: self.arrowhead(),
        })))
    }

    fn wrap(&self, node: Node) -> Node {
        let class = node.class();
        let node = match self.background {
            Some(background) => Node::Frame {
                body: Box::new(node),
                padding: Length::default(),
                rule: Length::default(),
                width: None,
                align: ColumnAlign::Center,
                background: Some(background),
                rule_color: None,
                rule_style: LineStyle::Solid,
            },
            None => node,
        };
        let node = match self.color {
            Some(color) => Node::Colored {
                color,
                body: Box::new(node),
            },
            None => node,
        };
        match class {
            Some(class) if node.class() != Some(class) => Node::Atom {
                class,
                body: Box::new(node),
            },
            _ => node,
        }
    }
}

/// MathJax's menclose defaults, in em: the padding and the lines'
/// thickness.
const PADDING: f32 = 0.2;
const THICKNESS: f32 = 0.067;

/// Whether `part` of `\bbox`'s options is its padding (MathJax's pattern).
/// The notations of `\enclose` named in `names` (separated by spaces or
/// commas), unknown ones dropped as MathJax drops them.
#[inline(never)]
fn notations(names: &str) -> Vec<Notation> {
    let mut notations: Vec<Notation> = Vec::new();
    let names = names.split(|c: char| c == ',' || c.is_whitespace());
    for name in names.filter(|n| !n.is_empty()) {
        if let Some(n) = Notation::from_name(name)
            && !notations.contains(&n)
        {
            notations.push(n);
        }
    }
    // MathJax's removeRedundantNotations: in order, each notation still
    // there removes those it makes redundant.
    let mut k = 0;
    while k < notations.len() {
        let removes = notations[k].removes();
        let before = notations[..k]
            .iter()
            .filter(|n| removes.contains(n))
            .count();
        notations.retain(|n| !removes.contains(n));
        k = k + 1 - before;
    }
    notations
}

/// MathJax's `\bbox[options]{math}` of `body`, its options given at `at`.
#[inline(never)]
fn bbox(options: &str, at: usize, body: Node) -> Result<Node, Error> {
    let twice = |what: &str| Error::parse(format!(r"{what} specified twice in \bbox"), at);
    let (mut padding, mut background, mut border) = (None, None, None);
    for part in options.split(',').map(str::trim) {
        if part.is_empty() {
            continue;
        }
        if bbox_padding(part) {
            if padding.is_some() {
                return Err(twice("padding"));
            }
            padding = Some(Length {
                em: dimen(part, at)?,
                unit: length_unit(part),
            });
        } else if part
            .strip_prefix('#')
            .map_or(part.chars().all(|c| c.is_ascii_alphanumeric()), |hex| {
                matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
            })
        {
            if background.is_some() {
                return Err(twice("background"));
            }
            background = Some(
                crate::color::css(part)
                    .ok_or_else(|| Error::parse(format!("undefined color '{part}'"), at))?,
            );
        } else if part.split_once(':').is_some_and(|(k, _)| {
            !k.is_empty() && k.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
        }) {
            if border.is_some() {
                return Err(twice("style"));
            }
            border = Some(css_border(part, at)?);
        } else {
            return Err(Error::parse(
                format!("\"{part}\" doesn't look like a color, a padding dimension, or a style"),
                at,
            ));
        }
    }
    let border = border.unwrap_or_default();
    Ok(Node::Frame {
        body: Box::new(body),
        padding: padding.unwrap_or_default(),
        rule: border.width,
        width: None,
        align: ColumnAlign::Center,
        background,
        rule_color: border.color,
        rule_style: border.style,
    })
}

/// `body` in a box: `padding` around it, framed by a `rule` of
/// `rule_color`, at least `width` wide with the body aligned `align` in
/// it, on a `background`.
#[inline(never)]
fn framed(
    body: Node,
    [padding, rule]: [Length; 2],
    (width, align): (Option<Length>, ColumnAlign),
    background: Option<Color>,
    rule_color: Option<Color>,
) -> Node {
    Node::Frame {
        body: Box::new(body),
        padding,
        rule,
        width,
        align,
        background,
        rule_color,
        rule_style: LineStyle::Solid,
    }
}

/// mathtools' `\splitfrac` and `\splitdfrac` (`name`) of the rows `num`
/// and `den`: a fraction with no rule, its numerator to the left and its
/// denominator to the right.
#[inline(never)]
fn split_frac(name: &str, num: Vec<Node>, den: Vec<Node>) -> Node {
    Node::GenFrac(Box::new(GenFrac {
        num: Node::Row(num),
        den: Node::Row(den),
        thickness: Some(0.0),
        style: Some(if name == "splitfrac" {
            Style::Text
        } else {
            Style::Display
        }),
        open: None,
        close: None,
        num_align: ColumnAlign::Left,
        den_align: ColumnAlign::Right,
        size: None,
        color: None,
    }))
}

/// mathtools' `\vdotswithin`: `vdots` centered in a box as wide as the
/// row `width`.
#[inline(never)]
fn vdots_within(width: Vec<Node>, vdots: Node) -> Node {
    let width = Node::Phantom {
        body: Box::new(Node::Row(width)),
        h: true,
        v: false,
    };
    Node::Row(vec![Node::CenterOver {
        base: Box::new(width),
        over: Box::new(vdots),
        class: AtomClass::Ord,
    }])
}

/// amsmath's `\cfrac[num_align]{num}{den}`:
/// {\displaystyle\frac{\strut[\hfill]#2[\hfill]}{#3}}\kern-\nulldelimiterspace.
#[inline(never)]
fn cfrac(num_align: ColumnAlign, num: Node, den: Node) -> Node {
    Node::Row(vec![
        Node::GenFrac(Box::new(GenFrac {
            num: Node::Row(vec![strut(), num]),
            den,
            thickness: None,
            style: Some(Style::Display),
            open: None,
            close: None,
            num_align,
            den_align: ColumnAlign::Center,
            size: None,
            color: None,
        })),
        Node::Space(-0.12),
    ])
}

/// amsmath's `\sideset{pre}{post}{base}`.
#[inline(never)]
fn sideset(pre: Node, post: Node, base: Node) -> Node {
    let (pre_sub, pre_sup) = side_scripts(pre);
    let (post_sub, post_sup) = side_scripts(post);
    Node::SideSet(Box::new(SideSet {
        base,
        pre_sub,
        pre_sup,
        post_sub,
        post_sup,
    }))
}

fn bbox_padding(part: &str) -> bool {
    let unit_at = part
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(part.len());
    let (number, unit) = part.split_at(unit_at);
    // `\.\d+` or `\d+(\.\d*)?`.
    let all_digits = |t: &str| t.chars().all(|c| c.is_ascii_digit());
    let digits = match number.split_once('.') {
        Some(("", frac)) => !frac.is_empty() && all_digits(frac),
        Some((int, frac)) => !int.is_empty() && all_digits(int) && all_digits(frac),
        None => !number.is_empty() && all_digits(number),
    };
    digits && matches!(unit, "pt" | "em" | "ex" | "mu" | "px" | "in" | "cm" | "mm")
}

/// The border of a CSS style, as `\bbox` takes it.
#[derive(Debug, Clone, Copy, Default)]
struct Border {
    width: Length,
    style: LineStyle,
    color: Option<Color>,
}

/// The border that the CSS declarations `style` give: `border` (width,
/// style and color, in any order) and `border-width`, `border-style`,
/// `border-color`. Other properties have nothing to draw here. As in CSS,
/// a border has a style or none at all, is 3px (`medium`) unless given,
/// and is in the text's color unless given.
fn css_border(style: &str, at: usize) -> Result<Border, Error> {
    let mut width = None;
    let mut line = None;
    let mut color = None;
    for declaration in style.split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        let property = property.trim().to_ascii_lowercase();
        let words: Vec<&str> = value.split_whitespace().collect();
        let all = |kinds: &[&str]| property == "border" || kinds.contains(&property.as_str());
        for word in words {
            let lower = word.to_ascii_lowercase();
            if all(&["border-style"])
                && matches!(
                    lower.as_str(),
                    "solid" | "dashed" | "dotted" | "double" | "none" | "hidden"
                )
            {
                line = Some(lower);
            } else if all(&["border-width"]) && (bbox_padding(word) || lower.ends_with("px")) {
                width = Some(Length {
                    em: dimen(word, at)?,
                    unit: length_unit(word),
                });
            } else if all(&["border-width"])
                && matches!(lower.as_str(), "thin" | "medium" | "thick")
            {
                let px = match lower.as_str() {
                    "thin" => 1.0,
                    "medium" => 3.0,
                    _ => 5.0,
                };
                width = Some(Length::absolute(px * 7.227 / 72.0));
            } else if all(&["border-color"]) {
                color = Some(
                    crate::color::css(word)
                        .ok_or_else(|| Error::parse(format!("undefined color '{word}'"), at))?,
                );
            }
        }
    }
    let style = match line.as_deref() {
        Some("dashed" | "dotted") => LineStyle::Dashed,
        Some("solid" | "double") => LineStyle::Solid,
        _ => return Ok(Border::default()),
    };
    Ok(Border {
        width: width.unwrap_or(Length::absolute(3.0 * 7.227 / 72.0)),
        style,
        color,
    })
}

/// The only cell of each row of a one-column environment.
fn one_column(cells: Vec<Vec<Node>>, what: &str, at: usize) -> Result<Vec<Node>, Error> {
    cells
        .into_iter()
        .map(|row| match <[Node; 1]>::try_from(row) {
            Ok([cell]) => Ok(cell),
            Err(_) => Err(Error::parse(
                format!("the rows of {what} must have exactly one column"),
                at,
            )),
        })
        .collect()
}

/// Checks that no row has more than `n` columns.
fn check_columns(rows: &Rows, n: usize, what: &str, at: usize) -> Result<(), Error> {
    if rows.cells.iter().any(|row| row.len() > n) {
        return Err(Error::parse(format!("too many columns in {what}"), at));
    }
    Ok(())
}

/// Checks that no row of `alignat{n}` and friends has more than `n` pairs
/// (amsmath's "Extra & on this line").
fn check_pairs(rows: &Rows, n: usize, name: &str, at: usize) -> Result<(), Error> {
    check_columns(rows, 2 * n, name, at)
}

fn outside_tag(at: usize) -> Error {
    Error::parse(
        r"\tag, \notag and \label must be inside the environment",
        at,
    )
}

/// The character `~` becomes in text: a space no line breaks at.
pub(crate) const NO_BREAK_SPACE: char = '\u{a0}';

/// A piece of text-mode material, as in `\tag{...}`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TextPart<'a> {
    /// Text, with `\$`-style escapes resolved.
    Text(String),
    /// The source of a `$...$` formula.
    Math(&'a str),
}

/// Splits text at `$...$` formulas. An unclosed `$` runs to the end.
pub(crate) fn text_parts(text: &str) -> Vec<TextPart<'_>> {
    let mut parts = Vec::new();
    let mut plain = String::new();
    let mut chars = text.char_indices();
    while let Some((i, ch)) = chars.next() {
        match ch {
            // `\$`, `\{`, `\ `: the character. Other commands (`\textbf`) are
            // not text-mode commands we set; their name is dropped and their
            // argument shown as text.
            '\\' => match chars.next() {
                Some((_, c)) if c.is_ascii_alphabetic() => {
                    while chars
                        .clone()
                        .next()
                        .is_some_and(|(_, c)| c.is_ascii_alphabetic())
                    {
                        chars.next();
                    }
                }
                // A line end or tab after `\` is the control space.
                Some((_, '\r')) => {
                    if chars.clone().next().is_some_and(|(_, c)| c == '\n') {
                        chars.next();
                    }
                    plain.push(' ');
                }
                Some((_, '\n' | '\t')) => plain.push(' '),
                Some((_, c)) => plain.push(c),
                None => {}
            },
            // Braces group, as in TeX; `~` is a space no line breaks at
            // (a no-break space).
            '{' | '}' => {}
            '~' => plain.push(NO_BREAK_SPACE),
            '$' => {
                // As MathJax's internalMath, a `$` in braces does not end
                // the math.
                let start = i + 1;
                let mut end = text.len();
                let mut depth = 0usize;
                while let Some((j, c)) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                        }
                        '{' => depth += 1,
                        '}' => depth = depth.saturating_sub(1),
                        '$' if depth == 0 => {
                            end = j;
                            break;
                        }
                        _ => {}
                    }
                }
                if !plain.is_empty() {
                    parts.push(TextPart::Text(std::mem::take(&mut plain)));
                }
                parts.push(TextPart::Math(&text[start..end]));
            }
            c => plain.push(c),
        }
    }
    if !plain.is_empty() {
        parts.push(TextPart::Text(plain));
    }
    parts
}

/// TeX's infinite penalty: never break here.
pub const NO_BREAK: i32 = 10000;
/// TeX's minus-infinite penalty: always break here.
pub const FORCE_BREAK: i32 = -10000;

/// The class `\overset` and friends take from their base (amsmath's
/// `\binrel@`).
fn stack_class(base: &Node) -> AtomClass {
    match base {
        Node::Row(items) if items.len() == 1 => items[0].class(),
        other => other.class(),
    }
    .unwrap_or(AtomClass::Ord)
}

/// LaTeX's `\strut`: 70% and 30% of a 1.2 em `\baselineskip`.
fn strut() -> Node {
    Node::Strut {
        height: 0.84,
        depth: 0.36,
    }
}

/// `body` framed as `\fbox` (`\fboxsep`, `\fboxrule`).
fn frame(body: Node, padding: f32, rule: f32) -> Node {
    Node::Frame {
        body: Box::new(body),
        padding: Length::absolute(padding),
        rule: Length::absolute(rule),
        width: None,
        align: ColumnAlign::Center,
        background: None,
        rule_color: None,
        rule_style: LineStyle::Solid,
    }
}

/// A word in upright letters, as an Ord atom (`mod`).
/// amsmath's modular-arithmetic commands, expanded in place.
const MODULAR: [&str; 4] = ["bmod", "pmod", "pod", "mod"];

fn upright_word(word: &str) -> Node {
    Node::Atom {
        class: AtomClass::Ord,
        body: Box::new(Node::Row(
            word.chars()
                .map(|ch| Node::Symbol {
                    ch,
                    class: AtomClass::Ord,
                })
                .collect(),
        )),
    }
}

/// `\sideset`'s scripts: `{_a^b}` parses to scripts on an empty base.
fn side_scripts(arg: Node) -> (Option<Node>, Option<Node>) {
    let scripts = match arg {
        Node::Row(mut items) if items.len() == 1 => items.remove(0),
        other => other,
    };
    match scripts {
        Node::Scripts { sup, sub, .. } => (sub.map(|b| *b), sup.map(|b| *b)),
        _ => (None, None),
    }
}

/// A space command's node: math glue follows the style ([`Node::Space`]),
/// font em do not ([`Node::Kern`]).
fn space_node(length: Length) -> Node {
    match length.unit {
        LengthUnit::Math => Node::Space(length.em),
        _ => Node::Kern(length),
    }
}

/// `\iff`, `\implies` and `\impliedby`: `\;`, the long arrow, `\;`.
fn implication(name: &str) -> Option<Vec<Node>> {
    let ch = match name {
        "iff" => '\u{27FA}',
        "implies" => '\u{27F9}',
        "impliedby" => '\u{27F8}',
        _ => return None,
    };
    let thick = symbols::space_command(";")?.em;
    Some(vec![
        Node::Space(thick),
        Node::Symbol {
            ch,
            class: AtomClass::Rel,
        },
        Node::Space(thick),
    ])
}

/// Math alphabet commands taking an argument (`\mathbf{x}`), and their
/// font; `None` is TeX's default (`\mathnormal`). As in MathJax, the
/// `\sym...` forms of unicode-math are the same alphabets.
fn math_font(name: &str) -> Option<Option<Variant>> {
    use Variant::*;
    let name = name
        .strip_prefix("math")
        .or_else(|| name.strip_prefix("sym"))
        .or(match name {
            "Bbb" => Some("bb"),
            "frak" => Some("frak"),
            _ => None,
        })?;
    Some(Some(match name {
        "normal" => return Some(None),
        "rm" | "up" => Normal,
        "it" => Italic,
        "bf" | "bfup" => Bold,
        "bfit" => BoldItalic,
        "bb" => DoubleStruck,
        "frak" => Fraktur,
        "bffrak" => BoldFraktur,
        "scr" | "cal" => Script,
        "bfscr" | "bfcal" => BoldScript,
        "sf" | "sfup" => SansSerif,
        "bfsf" | "bfsfup" => SansSerifBold,
        "sfit" => SansSerifItalic,
        "bfsfit" => SansSerifBoldItalic,
        "tt" => Monospace,
        _ => return None,
    }))
}

/// Plain TeX's font switches (`\bf`, `\rm`, ...) at the start of `rest`:
/// they set the rest of the group.
fn font_switch(rest: &str) -> Option<(&'static str, Option<Variant>)> {
    use Variant::*;
    let rest = rest.strip_prefix('\\')?;
    [
        ("rm", Some(Normal)),
        ("mit", Some(Italic)),
        ("it", Some(Italic)),
        ("bf", Some(Bold)),
        ("cal", Some(Script)),
        ("sf", Some(SansSerif)),
        ("tt", Some(Monospace)),
        // Old-style digits are not in the math font; digits stay upright.
        ("oldstyle", Some(Normal)),
    ]
    .into_iter()
    .find(|(name, _)| {
        rest.strip_prefix(name)
            .is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_alphabetic()))
    })
}

/// Text commands (`\text{...}`) and the alphabet of their letters and
/// digits; `None` is upright.
fn text_command(name: &str) -> Option<Option<Variant>> {
    use Variant::*;
    Some(match name {
        "text" | "mbox" | "hbox" | "textrm" | "textup" | "textnormal" => None,
        "textit" => Some(Italic),
        "textbf" => Some(Bold),
        "textsf" => Some(SansSerif),
        "texttt" => Some(Monospace),
        _ => return None,
    })
}

/// `\tiny` ... `\HUGE` at the start of `rest`, and the size it sets. The
/// LaTeX commands have LaTeX's sizes at 10pt (size10.clo); `\Tiny`,
/// `\SMALL`, `\Small` and `\HUGE`, which only MathJax has, MathJax's.
fn size_command(rest: &str) -> Option<(&'static str, f32)> {
    let rest = rest.strip_prefix('\\')?;
    [
        ("Tiny", 0.5),
        ("tiny", 0.5),
        ("scriptsize", 0.7),
        ("SMALL", 0.7),
        ("Small", 0.8),
        ("footnotesize", 0.8),
        ("small", 0.9),
        ("normalsize", 1.0),
        ("large", 1.2),
        ("Large", 1.44),
        ("LARGE", 1.728),
        ("huge", 2.074),
        ("Huge", 2.488),
        ("HUGE", 2.49),
    ]
    .into_iter()
    .find(|(name, _)| {
        rest.strip_prefix(name)
            .is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_alphabetic()))
    })
}

/// `\displaystyle` and friends at the start of `rest`.
fn style_command(rest: &str) -> Option<(&'static str, Style)> {
    let rest = rest.strip_prefix('\\')?;
    [
        ("displaystyle", Style::Display),
        ("textstyle", Style::Text),
        ("scriptstyle", Style::Script),
        ("scriptscriptstyle", Style::ScriptScript),
    ]
    .into_iter()
    .find(|(name, _)| {
        rest.strip_prefix(name)
            .is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_alphabetic()))
    })
}

/// `\big` and friends: total delimiter height in em, and the atom class the
/// `l` / `r` / `m` suffix selects.
fn big_delimiter(name: &str) -> Option<(f32, AtomClass)> {
    let (size, class) = match name.as_bytes().last() {
        Some(b'l') if name.len() > 3 => (&name[..name.len() - 1], AtomClass::Open),
        Some(b'r') => (&name[..name.len() - 1], AtomClass::Close),
        Some(b'm') => (&name[..name.len() - 1], AtomClass::Rel),
        _ => (name, AtomClass::Ord),
    };
    // Heights as in amsmath / KaTeX: 1.2, 1.8, 2.4 and 3.0 em.
    let height = match size {
        "big" => 1.2,
        "Big" => 1.8,
        "bigg" => 2.4,
        "Bigg" => 3.0,
        _ => return None,
    };
    Some((height, class))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The commands of every package but physics: [`parse_all`].
    fn parse(src: &str) -> Result<Node, Error> {
        parse_all(src)
    }
    use crate::ast::AtomClass;

    fn sym(ch: char, class: AtomClass) -> Node {
        Node::Symbol { ch, class }
    }

    fn row(src: &str) -> Vec<Node> {
        let Node::Row(items) = parse(src).unwrap() else {
            panic!()
        };
        items
    }

    #[test]
    fn parses_scripts_in_either_order() {
        let a = parse("x_1^2").unwrap();
        let b = parse("x^2_1").unwrap();
        assert_eq!(a, b);
        assert!(matches!(
            &row("x_1^2")[0],
            Node::Scripts {
                sup: Some(_),
                sub: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn group_can_take_its_own_superscript() {
        assert!(parse("{x^2}^3").is_ok());
        assert_eq!(parse("x^2^3"), Err(Error::parse("double superscript", 3)));
    }

    #[test]
    fn parses_frac_with_single_char_args() {
        assert_eq!(
            row(r"\frac12")[0],
            Node::Frac {
                num: Box::new(sym('1', AtomClass::Ord)),
                den: Box::new(sym('2', AtomClass::Ord)),
            }
        );
    }

    #[test]
    fn maps_minus_and_commands() {
        let items = row(r"a - \alpha \leq b");
        assert_eq!(items[0], sym('\u{1D44E}', AtomClass::Ord), "math italic a");
        assert_eq!(items[1], sym('\u{2212}', AtomClass::Bin));
        assert_eq!(
            items[2],
            sym('\u{1D6FC}', AtomClass::Ord),
            "math italic alpha"
        );
        assert_eq!(items[3], sym('≤', AtomClass::Rel));
    }

    #[test]
    fn parses_left_right_with_null_and_command_delimiters() {
        let items = row(r"\left( x \right. + \left\langle y \right\rVert");
        assert_eq!(
            items[0],
            Node::Delimited {
                open: Some('('),
                body: vec![sym('\u{1D465}', AtomClass::Ord)],
                close: None,
            }
        );
        assert!(matches!(
            &items[2],
            Node::Delimited {
                open: Some('⟨'),
                close: Some('‖'),
                ..
            }
        ));
    }

    #[test]
    fn nested_left_right_and_scripts_on_the_group() {
        let items = row(r"\left[ \left( a \right) \right]^2");
        let Node::Scripts { base, sup, .. } = &items[0] else {
            panic!("{items:?}")
        };
        assert!(sup.is_some());
        let Node::Delimited { body, .. } = base.as_ref() else {
            panic!()
        };
        assert!(matches!(
            body[0],
            Node::Delimited {
                open: Some('('),
                ..
            }
        ));
    }

    #[test]
    fn parses_big_delimiters_with_class_suffixes() {
        let items = row(r"\big( \Bigl[ \biggr] \Biggm|");
        let expect = [
            (Some('('), 1.2, AtomClass::Ord),
            (Some('['), 1.8, AtomClass::Open),
            (Some(']'), 2.4, AtomClass::Close),
            (Some('|'), 3.0, AtomClass::Rel),
        ];
        for (item, (delim, height, class)) in items.iter().zip(expect) {
            assert_eq!(
                *item,
                Node::SizedDelimiter {
                    delim,
                    height,
                    class
                }
            );
        }
    }

    #[test]
    fn parses_operators_and_limits_modifiers() {
        let items = row(
            r"\sum \int \int\limits \sum\nolimits \lim \sin \operatorname{tr} \operatorname*{argmax}",
        );
        let ops: Vec<(Operator, Limits)> = items
            .into_iter()
            .map(|n| match n {
                Node::Operator { op, limits } => (op, limits),
                other => panic!("{other:?}"),
            })
            .collect();
        use Limits::*;
        assert_eq!(
            ops,
            [
                (Operator::Large('∑'), Display),
                (Operator::Large('∫'), Never),
                (Operator::Large('∫'), Always),
                (Operator::Large('∑'), Never),
                (Operator::Name("lim".into()), Display),
                (Operator::Name("sin".into()), Never),
                (Operator::Name("tr".into()), Never),
                (Operator::Name("argmax".into()), Display),
            ]
        );
    }

    #[test]
    fn limits_modifiers_apply_after_scripts_too() {
        for src in [r"\int_0\limits^1", r"\int_0^1\limits", r"\int\limits_0^1"] {
            let items = row(src);
            assert_eq!(items.len(), 1, "{src}");
            let Node::Scripts { base, sup, sub } = &items[0] else {
                panic!("{src}: {items:?}")
            };
            assert!(sup.is_some() && sub.is_some(), "{src}");
            assert_eq!(
                **base,
                Node::Operator {
                    op: Operator::Large('∫'),
                    limits: Limits::Always
                },
                "{src}"
            );
        }
        let Node::Scripts { base, .. } = &row(r"\sum_{i=1}^n\nolimits")[0] else {
            panic!()
        };
        assert!(matches!(
            **base,
            Node::Operator {
                limits: Limits::Never,
                ..
            }
        ));
        assert_eq!(
            parse(r"x^2\limits"),
            Err(Error::parse(
                r"\limits and \nolimits must follow an operator",
                3
            ))
        );
    }

    #[test]
    fn limits_apply_before_scripts() {
        let items = row(r"\int\limits_a^b");
        let Node::Scripts { base, .. } = &items[0] else {
            panic!()
        };
        assert_eq!(
            **base,
            Node::Operator {
                op: Operator::Large('∫'),
                limits: Limits::Always
            }
        );
    }

    fn array(node: &Node) -> &Array {
        match node {
            Node::Array(a) => a,
            Node::Delimited { body, .. } => array(body.last().unwrap()),
            // `\null\,` grid `\,`, as plain TeX's \matrix and smallmatrix.
            Node::Row(items) if items.len() == 4 => array(&items[2]),
            other => panic!("not an array: {other:?}"),
        }
    }

    #[test]
    fn parses_environment_cells_and_rows() {
        let items = row(r"\begin{pmatrix} a & b \\ c & d \\ \end{pmatrix}");
        let Node::Delimited { open, close, .. } = &items[0] else {
            panic!("{items:?}")
        };
        assert_eq!((*open, *close), (Some('('), Some(')')));
        let a = array(&items[0]);
        assert_eq!(a.rows.len(), 2, "a trailing \\\\ does not add a row");
        assert!(a.rows.iter().all(|r| r.len() == 2));
        assert_eq!(
            a.rows[1][0],
            Node::Row(vec![sym('\u{1D450}', AtomClass::Ord)])
        );
        assert_eq!(a.style, Style::Text);
    }

    #[test]
    fn environments_choose_delimiters_and_alignment() {
        let delims = |src: &str| match &row(src)[0] {
            Node::Delimited { open, close, .. } => (*open, *close),
            _ => (None, None),
        };
        let x = |env: &str| format!(r"\begin{{{env}}} x \end{{{env}}}");
        assert_eq!(delims(&x("matrix")), (None, None));
        assert_eq!(delims(&x("bmatrix")), (Some('['), Some(']')));
        assert_eq!(delims(&x("Bmatrix")), (Some('{'), Some('}')));
        assert_eq!(delims(&x("vmatrix")), (Some('|'), Some('|')));
        assert_eq!(delims(&x("Vmatrix")), (Some('‖'), Some('‖')));
        assert_eq!(delims(&x("cases")), (Some('{'), None));
        assert_eq!(array(&row(&x("smallmatrix"))[0]).style, Style::Script);

        let a = array(&row(r"\begin{array}{l|cr} a & b & c \end{array}")[0]).clone();
        use ColumnAlign::*;
        assert_eq!(a.columns, [Left, Center, Right]);
        let a = array(&row(r"\begin{aligned} x &= 1 & y &= 2 \end{aligned}")[0]).clone();
        assert_eq!(a.columns, [Right, Left, Right, Left]);
        assert_eq!(a.column_gaps, [0.0, 1.0, 0.0]);
        assert_eq!(a.style, Style::Display);
        // Left-aligned cells start with an empty Ord so `=` keeps its space.
        let Node::Row(cell) = &a.rows[0][1] else {
            panic!()
        };
        assert_eq!(cell[0], Node::Row(vec![]));
        assert_eq!(cell[1], sym('=', AtomClass::Rel));
    }

    #[test]
    fn parses_row_spacing_dimensions() {
        let a =
            array(&row(r"\begin{matrix} a \\[6pt] b \\[-0.5em] c \\ d \end{matrix}")[0]).clone();
        assert_eq!(a.rows.len(), 4);
        let expect = [0.6, -0.5, 0.0, 0.0];
        for (got, want) in a.extra_gaps.iter().zip(expect) {
            assert!((got - want).abs() < 1e-6, "{:?}", a.extra_gaps);
        }
        // `\\` followed by a bracketed cell, as in LaTeX, is read as a dimension.
        assert_eq!(
            parse(r"\begin{matrix} a \\ [x] \end{matrix}"),
            Err(Error::parse("invalid dimension 'x'", 21))
        );
    }

    #[test]
    fn parses_middle_inside_left_right() {
        let items = row(r"\left\{ x \middle| x > 0 \right\}");
        let Node::Delimited { body, .. } = &items[0] else {
            panic!()
        };
        assert_eq!(body[1], Node::Middle(Some('|')));
    }

    #[test]
    fn reads_array_preambles() {
        let err = |src: &str| match parse(src) {
            Err(Error::Parse { message, .. }) => message,
            other => panic!("{other:?}"),
        };
        // MathJax's errors.
        assert_eq!(
            err(r"\begin{array}{cp} a \end{array}"),
            "missing argument for p column declaration"
        );
        assert_eq!(
            err(r"\begin{array}{p{wide}} a \end{array}"),
            "missing dimension or its units for p column declaration"
        );
        assert_eq!(
            err(r"\begin{array}{*{x}{c}} a \end{array}"),
            "first argument to * column specifier must be a number"
        );
        assert_eq!(
            err(r"\newcolumntype{X}{XX} \begin{array}{X} a \end{array}"),
            "too many column specifiers (perhaps looping column definitions?)"
        );
        assert_eq!(
            err(r"\begin{array}{w{x}{1em}} a \end{array}"),
            "illegal alignment 'x' for w column declaration"
        );
        assert_eq!(
            err(r"\newcolumntype{XY}{c}"),
            "column specifier must be exactly one character: XY"
        );
        assert_eq!(
            err(r"\begin{array}{cc} 1 & \breakAlign{r}{t} 2 \end{array}"),
            r"\breakAlign{r} must be at the beginning of an alignment row"
        );
        assert_eq!(
            err(r"\begin{array}{c} 1 \\ \breakAlign{t}{t} 2 \end{array}"),
            r"\breakAlign{t} must be at the beginning of an alignment"
        );
        assert_eq!(
            err(r"\begin{array}{c} 1 \breakAlign{c}{t} \end{array}"),
            r"\breakAlign{c} must be at the beginning of an alignment entry"
        );
        assert_eq!(
            err(r"\begin{array}{c} \breakAlign{c}{tb} 1 \end{array}"),
            "too many alignment characters: tb"
        );
        assert_eq!(
            err(r"\begin{array}{c} \breakAlign{x}{t} 1 \end{array}"),
            r"first argument to \breakAlign must be one of c, r, or t"
        );
        assert_eq!(
            err(r"\begin{array}{c} \breakAlign{c}{q} 1 \end{array}"),
            "invalid alignment character: q"
        );
        // A huge repetition is an error, not an allocation.
        assert_eq!(
            err(r"\begin{array}{*{18446744073709551615}{cc}} x \end{array}"),
            "too many column specifiers (perhaps looping column definitions?)"
        );
        assert_eq!(
            err(r"\begin{array}{*{100000}{c}} x \end{array}"),
            "too many column specifiers (perhaps looping column definitions?)"
        );
        assert_eq!(
            err(r"\begin{array}{*{1000}{*{1000}{*{1000}{c}}}} x \end{array}"),
            "too many column specifiers (perhaps looping column definitions?)"
        );
        // An argument ending in a control word stays one token.
        assert!(
            parse(r"\newcolumntype{Z}[1]{>{#1x}c}\begin{array}{Z{\mathbf}}y\end{array}").is_ok()
        );
        assert_eq!(substitute_args(r"#1x", &[r"\bf".into()]), r"\bf x");
        assert_eq!(substitute_args(r"#1x", &[r"\,".into()]), r"\,x");
        // In math in text, a `$` in braces does not end it (MathJax's
        // internalMath).
        assert_eq!(
            text_parts(r"a $x{$}y$ b"),
            [
                TextPart::Text("a ".into()),
                TextPart::Math("x{$}y"),
                TextPart::Text(" b".into())
            ]
        );
        // Operators in column types reach math in text.
        assert!(
            parse(r"\DeclareMathOperator{\foo}{foo}\newcolumntype{Z}{>{\foo}c}\parbox{4em}{$\begin{array}{Z}x\end{array}$}")
                .is_ok()
        );
        // A trailing `\\` starts no row, whatever the columns.
        let rows = |src: &str| match parse(src) {
            Ok(Node::Row(items)) => match &items[..] {
                [Node::Array(a)] => a.rows.len(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        };
        for spec in ["c", "p{4em}", ">{x}c", "c<{x}", "w{l}{2em}", "c@{x}"] {
            let src = format!(r"\begin{{array}}{{{spec}}} a \\ \end{{array}}");
            assert_eq!(rows(&src), 1, "{spec}");
            let src = format!(r"\begin{{array}}{{{spec}}} a \\ \\ \end{{array}}");
            assert_eq!(rows(&src), 2, "{spec}");
        }
        // An `\end` with no `\begin` in a text cell is an error, not a panic.
        assert!(parse(r"\cases{1 & \end{x}}").is_err());
        assert!(parse(r"\begin{array}{>{}c} a \end{x} \end{array}").is_err());
        // A \label in a re-read cell labels the equation.
        let label = |src: &str| match parse(src) {
            Ok(Node::Equations(eq)) => eq.tags[0].label.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            label(r"\begin{equation}\begin{array}{>{x}c}y\label{foo}\end{array}\end{equation}"),
            label(r"\begin{equation}\begin{array}{c}y\label{foo}\end{array}\end{equation}")
        );
        assert!(
            label(r"\begin{equation}\begin{array}{>{x}c}y\label{foo}\end{array}\end{equation}")
                .is_some()
        );
        // A newline or tab before an argument is a space, as in TeX.
        assert!(parse("\\begin{array}{p\n{4em}} hello \\end{array}").is_ok());
        assert!(parse("\\begin{array}{w\t{l}\n\t{4em}} hello \\end{array}").is_ok());
        assert!(parse("\\begin{array}{*\n{2}\n{c}} a & b \\end{array}").is_ok());
        // At most nine arguments, as in TeX.
        assert_eq!(
            err(r"\newcolumntype{Z}[18446744073709551615]{c}\begin{array}{Z}x\end{array}"),
            r"\newcolumntype takes at most 9 arguments"
        );
        assert_eq!(
            err(r"\newcolumntype{Z}[10]{c}"),
            r"\newcolumntype takes at most 9 arguments"
        );
        // Column types reach math in text.
        assert!(parse(r"\newcolumntype{Z}{c}\parbox{4em}{$\begin{array}{Z}x\end{array}$}").is_ok());
        assert!(parse(r"\newcolumntype{Z}{c}\text{$\begin{array}{Z}x\end{array}$}").is_ok());
        // Arguments are substituted, `##` is `#`, and a control word stays
        // one: >{\bf}c reads `\bf x`, not `\bfx`.
        assert_eq!(
            substitute_args("#1@{#2}##", &["c".into(), "x".into()]),
            "c@{x}#"
        );
        assert_eq!(join_source(r"\mathbf", "x"), r"\mathbf x");
        assert_eq!(join_source(r"\\", "x"), r"\\x");
        assert_eq!(join_source(r"\,", "x"), r"\,x");
        assert_eq!(
            parse(r"\begin{array}{>{\mathbf}c} x \end{array}"),
            parse(r"\begin{array}{c} \mathbf x \end{array}")
        );
        // Environments in a re-read cell keep their own `&` and `\\`.
        assert!(
            parse(r"\begin{array}{>{}c} \begin{matrix} a & b \\ c & d \end{matrix} \end{array}")
                .is_ok()
        );
        // A text cell of plain TeX's \cases.
        assert!(parse(r"\cases{1 & if $x > 0$ \cr 0 & otherwise}").is_ok());
    }

    #[test]
    fn reads_colors() {
        let err = |src: &str| match parse(src) {
            Err(Error::Parse { message, .. }) => message,
            other => panic!("{other:?}"),
        };
        // MathJax's color errors.
        assert_eq!(err(r"\color{nope} x"), "undefined color 'nope'");
        assert_eq!(
            err(r"\color[rgb]{1,0} x"),
            "color values for the rgb model require 3 numbers"
        );
        assert_eq!(
            err(r"\color[cmyk]{0,0,0,1} x"),
            "color model 'cmyk' not defined"
        );
        assert_eq!(
            err(r"\definecolor{a}{RGB}{300,0,0}"),
            "color values for the RGB model must be between 0 and 255"
        );
        // colortbl's.
        assert_eq!(err(r"\cellcolor{red} x"), r"unsupported use of \cellcolor");
        assert_eq!(
            err(r"\begin{array}{cc} a & \rowcolor{red} b \end{array}"),
            r"\rowcolor must be at the beginning of a row"
        );
        assert_eq!(
            err(r"\begin{array}{c} a \rowcolor{red} \end{array}"),
            r"\rowcolor must be at the beginning of a row"
        );
        assert_eq!(
            err(r"\begin{array}{c} a \\ \columncolor{red} b \end{array}"),
            r"\columncolor must be in the top row or preamble"
        );
        // Only in arrays (MathJax's ColorArrayItem): not in the display
        // alignments or amsmath's aligned and gathered, which MathJax makes
        // other items.
        for env in [
            "multline", "align", "gather", "aligned", "gathered", "split", "eqnarray",
        ] {
            let src = format!(r"\begin{{{env}}} \cellcolor{{red}} x \end{{{env}}}");
            assert_eq!(err(&src), r"unsupported use of \cellcolor", "{env}");
        }
        for env in ["matrix", "pmatrix", "cases", "smallmatrix"] {
            let src = format!(r"\begin{{{env}}} \cellcolor{{red}} x \end{{{env}}}");
            assert!(parse(&src).is_ok(), "{env}");
        }
        assert!(parse(r"\matrix{\cellcolor{red} x}").is_ok());
        assert!(parse(r"\begin{subarray}{c} \cellcolor{red} x \end{subarray}").is_ok());
        // A colortbl command at a cell's start adds nothing to it.
        assert!(
            parse(r"\begin{array}{>{\columncolor{red}}c} \rowcolor{blue} a \end{array}").is_ok()
        );
        assert!(parse(r"\begin{array}{c} \cellcolor{red} \rowcolor{blue} a \end{array}").is_ok());
        assert!(parse(r"\begin{array}{c} \columncolor{red}[1pt][2pt] a \end{array}").is_ok());
        assert!(
            parse(r"\begin{array}{>{\columncolor{red}[1pt][2pt]}c} \rowcolor{blue} x \end{array}")
                .is_ok()
        );
        // \bbox's.
        assert_eq!(
            err(r"\bbox[1pt,2pt]{x}"),
            r"padding specified twice in \bbox"
        );
        assert_eq!(
            err(r"\bbox[red,blue]{x}"),
            r"background specified twice in \bbox"
        );
        assert_eq!(
            err(r"\bbox[border:1px solid,color:red]{x}"),
            r"style specified twice in \bbox"
        );
        assert_eq!(
            err(r"\bbox[1 pt]{x}"),
            r#""1 pt" doesn't look like a color, a padding dimension, or a style"#
        );
        assert_eq!(err(r"\bbox[nope]{x}"), "undefined color 'nope'");
        // MathJax's padding pattern: `.5pt` and `5.pt` are dimensions.
        assert!(bbox_padding(".5pt") && bbox_padding("5.pt") && bbox_padding("5px"));
        assert!(!bbox_padding("5") && !bbox_padding(".pt") && !bbox_padding("5bp"));
        // TeX's other units, and pdfTeX's px (1bp).
        assert!((dimen("1pc", 0).unwrap() - 1.2).abs() < 1e-6);
        assert!((dimen("72bp", 0).unwrap() - 7.227).abs() < 1e-4);
        assert!((dimen("72px", 0).unwrap() - 7.227).abs() < 1e-4);
        assert!((dimen("1157dd", 0).unwrap() - 123.8).abs() < 1e-2);
        assert!((dimen("1cc", 0).unwrap() - 12.0 * dimen("1dd", 0).unwrap()).abs() < 1e-5);
        assert!((dimen("65536sp", 0).unwrap() - 0.1).abs() < 1e-6);
    }

    #[test]
    fn reports_environment_errors() {
        assert_eq!(
            parse(r"\begin{matrix} a"),
            Err(Error::parse(r"missing \end", 16))
        );
        assert_eq!(
            parse(r"\begin{matrix} a \end{pmatrix}"),
            Err(Error::parse(r"\begin{matrix} ended by \end{pmatrix}", 17))
        );
        assert_eq!(
            parse(r"\begin{foo} a \end{foo}"),
            Err(Error::parse("unknown environment 'foo'", 6))
        );
        assert_eq!(
            parse(r"\begin{array}{lx} a \end{array}"),
            Err(Error::parse("illegal pream-token (x)", 13))
        );
        assert_eq!(
            parse("a & b"),
            Err(Error::parse("'&' outside an environment", 2))
        );
        // At the top level `\\` is a forced line break; inside a group it is
        // an error, as in LaTeX.
        assert_eq!(
            parse(r"{a \\ b}"),
            Err(Error::parse(r"'\\' outside an environment", 3))
        );
        assert_eq!(
            parse(r"a \end{matrix}"),
            Err(Error::parse(r"\end without a matching \begin", 2))
        );
        assert_eq!(
            parse(r"a \middle| b"),
            Err(Error::parse(r"\middle outside \left ... \right", 2))
        );
        // `&` inside a braced group of a cell is not a cell separator.
        assert_eq!(
            parse(r"\begin{matrix} {a & b} \end{matrix}"),
            Err(Error::parse("'&' outside an environment", 18))
        );
    }

    #[test]
    fn style_switches_take_the_rest_of_the_group() {
        let items = row(r"a {\scriptstyle b c} d");
        assert_eq!(items.len(), 3);
        assert_eq!(
            items[1],
            Node::Row(vec![
                Node::StyleSwitch(Style::Script),
                sym('\u{1D44F}', AtomClass::Ord),
                sym('\u{1D450}', AtomClass::Ord),
            ])
        );
        // Inside \left ... \right the switch stays in the delimited body.
        let items = row(r"\left( \displaystyle x \right) y");
        assert_eq!(items.len(), 2);
        // Scripts right after a switch get an empty base.
        let items = row(r"\displaystyle ^2");
        assert_eq!(items[0], Node::StyleSwitch(Style::Display));
        assert!(matches!(&items[1], Node::Scripts { base, .. } if **base == Node::Row(vec![])));
        assert!(parse(r"\textstyles").is_err(), "not a style command");
    }

    #[test]
    fn parses_accents_and_over_under_constructs() {
        let items = row(r"\hat x \widehat{xy} \overline a \underline b \overbrace{c}^{d}");
        assert_eq!(
            items[0],
            Node::Accent {
                accent: '\u{0302}',
                body: Box::new(sym('\u{1D465}', AtomClass::Ord)),
                stretchy: false,
            }
        );
        assert!(matches!(&items[1], Node::Accent { stretchy: true, .. }));
        assert!(matches!(&items[2], Node::Overline(_)));
        assert!(matches!(&items[3], Node::Underline(_)));
        let Node::Scripts { base, sup, .. } = &items[4] else {
            panic!("{items:?}")
        };
        assert!(matches!(**base, Node::Brace { over: true, .. }) && sup.is_some());
    }

    #[test]
    fn text_arguments_keep_escapes_and_nested_braces() {
        let Node::GenFrac(g) = &row(r"\genfrac{\{}{\}}{0pt}{}{a}{b}")[0] else {
            panic!()
        };
        assert_eq!((g.open, g.close), (Some('{'), Some('}')));
        let Node::Operator { op, .. } = &row(r"\operatorname{a{b}c}")[0] else {
            panic!()
        };
        assert_eq!(*op, Operator::Name("a{b}c".into()));
    }

    #[test]
    fn parses_phantoms_struts_and_smash() {
        let items = row(r"\phantom{x} \hphantom{x} \vphantom{x} \mathstrut \strut");
        let flags: Vec<(bool, bool)> = items[..4]
            .iter()
            .map(|n| match n {
                Node::Phantom { h, v, .. } => (*h, *v),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            flags,
            [(true, true), (true, false), (false, true), (false, true)]
        );
        assert_eq!(
            items[4],
            Node::Strut {
                height: 0.84,
                depth: 0.36
            }
        );
        let smash = |src: &str| match &row(src)[0] {
            Node::Smash { top, bottom, .. } => (*top, *bottom),
            other => panic!("{other:?}"),
        };
        assert_eq!(smash(r"\smash{y}"), (true, true));
        assert_eq!(smash(r"\smash[t]{y}"), (true, false));
        assert_eq!(smash(r"\smash[b]{y}"), (false, true));
        assert_eq!(
            parse(r"\smash[x]{y}"),
            Err(Error::parse(r"invalid \smash option 'x'", 7))
        );
    }

    #[test]
    fn single_ord_groups_are_their_character() {
        assert_eq!(parse(r"\hat{f}"), parse(r"\hat f"));
        assert_eq!(parse("{x}^2"), parse("x^2"));
        // Other single atoms stay grouped, so `{=}` is an Ord.
        assert_eq!(row("{=}")[0], Node::Row(vec![sym('=', AtomClass::Rel)]));
        assert!(matches!(&row("{xy}")[0], Node::Row(items) if items.len() == 2));
    }

    #[test]
    fn parses_roots_with_an_optional_degree() {
        assert!(matches!(&row(r"\sqrt x")[0], Node::Sqrt(_)));
        let Node::Root { degree, radicand } = &row(r"\sqrt[3]{x}")[0] else {
            panic!()
        };
        assert_eq!(**degree, Node::Row(vec![sym('3', AtomClass::Ord)]));
        assert_eq!(**radicand, sym('\u{1D465}', AtomClass::Ord));
        // A `]` inside braces does not end the degree.
        let Node::Root { degree, .. } = &row(r"\sqrt[{]}]{x}")[0] else {
            panic!()
        };
        assert!(matches!(&**degree, Node::Row(items) if items.len() == 1));
        assert_eq!(parse(r"\sqrt[3"), Err(Error::parse("missing ']'", 7)));
    }

    #[test]
    fn stacks_take_the_class_of_their_base() {
        let class = |src: &str| match &row(src)[0] {
            Node::Stack { class, .. } => *class,
            other => panic!("{other:?}"),
        };
        assert_eq!(class(r"\overset{def}{=}"), AtomClass::Rel);
        assert_eq!(class(r"\underset{x}{+}"), AtomClass::Bin);
        assert_eq!(class(r"\overset{a}{bc}"), AtomClass::Ord);
        assert_eq!(class(r"\stackrel{?}{x}"), AtomClass::Rel);
    }

    #[test]
    fn parses_generalized_fractions() {
        let gf = |src: &str| match row(src).into_iter().next() {
            Some(Node::GenFrac(g)) => *g,
            other => panic!("{other:?}"),
        };
        let g = gf(r"\binom{n}{k}");
        assert_eq!(
            (g.thickness, g.style, g.open, g.close),
            (Some(0.0), None, Some('('), Some(')'))
        );
        assert_eq!(gf(r"\dbinom{n}{k}").style, Some(Style::Display));
        assert_eq!(gf(r"\tfrac12").style, Some(Style::Text));
        let g = gf(r"\genfrac{\langle}{]}{2pt}{0}{a}{b}");
        assert_eq!((g.open, g.close), (Some('⟨'), Some(']')));
        assert!((g.thickness.unwrap() - 0.2).abs() < 1e-6);
        assert_eq!(g.style, Some(Style::Display));
        let g = gf(r"\genfrac{}{}{}{}{a}{b}");
        assert_eq!(
            (g.open, g.close, g.thickness, g.style),
            (None, None, None, None)
        );
        assert_eq!(
            parse(r"\genfrac{x}{}{}{}{a}{b}"),
            Err(Error::parse("'x' is not a delimiter", 9))
        );
        assert_eq!(
            parse(r"\genfrac{}{}{}{7}{a}{b}"),
            Err(Error::parse(r"invalid \genfrac style '7'", 15))
        );
    }

    #[test]
    fn reports_errors_with_offsets() {
        assert_eq!(
            parse("{a"),
            Err(Error::parse("unclosed group: expected '}'", 2))
        );
        assert_eq!(parse("a}"), Err(Error::parse("unexpected '}'", 1)));
        assert_eq!(
            parse(r"\foo"),
            Err(Error::parse("unknown command '\\foo'", 0))
        );
        assert_eq!(
            parse(r"\frac{a}"),
            Err(Error::parse("expected an argument", 8))
        );
        assert_eq!(parse(r"\left( a"), Err(Error::parse(r"missing \right", 8)));
        assert_eq!(
            parse(r"a \right)"),
            Err(Error::parse(r"\right without a matching \left", 2))
        );
        assert_eq!(
            parse(r"\left x \right)"),
            Err(Error::parse("'x' is not a delimiter", 6))
        );
        assert_eq!(
            parse(r"\left\alpha \right)"),
            Err(Error::parse("'\\alpha' is not a delimiter", 5))
        );
        assert_eq!(
            parse(r"x\limits"),
            Err(Error::parse(
                r"\limits and \nolimits must follow an operator",
                1
            ))
        );
    }

    fn equations(node: Node) -> Equations {
        match node {
            Node::Equations(eq) => *eq,
            other => panic!("not numbered: {other:?}"),
        }
    }

    fn spec(tag: Option<(&str, bool)>, no_tag: bool, label: Option<&str>) -> TagSpec {
        TagSpec {
            tag: tag.map(|(t, star)| (Text::plain(t), star)),
            no_tag,
            label: label.map(str::to_string),
        }
    }

    #[test]
    fn parses_tags_and_labels_on_a_display() {
        let eq = equations(parse(r"x \tag{A} \label{a}").unwrap());
        assert_eq!(eq.kind, EquationKind::Display);
        assert!(!eq.numbered);
        assert_eq!(eq.tags, [spec(Some(("A", false)), false, Some("a"))]);
        assert_eq!(eq.body, [Node::Row(row("x"))]);
        // \tag* is shown as is. \notag after \tag is recorded (and removes the
        // tag when numbering); before it, \tag overrides it, as in MathJax.
        let eq = equations(parse(r"x \tag*{A} \notag").unwrap());
        assert_eq!(eq.tags, [spec(Some(("A", true)), true, None)]);
        let eq = equations(parse(r"x \nonumber \tag{A}").unwrap());
        assert_eq!(eq.tags, [spec(Some(("A", false)), false, None)]);
        // Without any of them, a display is a plain row.
        assert!(matches!(parse("x").unwrap(), Node::Row(_)));
        // An empty \label is ignored.
        assert!(matches!(parse(r"x \label{}").unwrap(), Node::Row(_)));
    }

    #[test]
    fn parses_numbered_environments() {
        let eq = equations(
            parse(r"\begin{align} a &= b \label{one} \\ c &= d \notag \end{align}").unwrap(),
        );
        assert_eq!((eq.kind, eq.numbered), (EquationKind::Align, true));
        assert_eq!(
            eq.tags,
            [spec(None, false, Some("one")), spec(None, true, None)]
        );
        let Node::Array(array) = &eq.body[0] else {
            panic!("align body is an array")
        };
        assert_eq!(array.columns, [ColumnAlign::Right, ColumnAlign::Left]);

        let eq = equations(parse(r"\begin{gather*} a \\ b \\ \end{gather*}").unwrap());
        assert_eq!((eq.kind, eq.numbered), (EquationKind::Gather, false));
        assert_eq!(eq.tags.len(), 2, "a trailing \\\\ adds no row");

        // equation and multline have one tag for all their lines.
        let eq = equations(parse(r"\begin{equation} a \\ b \tag{1} \end{equation}").unwrap());
        assert_eq!(eq.tags, [spec(Some(("1", false)), false, None)]);
        assert_eq!(
            eq.body,
            [Node::Row(vec![
                sym('\u{1D44E}', AtomClass::Ord),
                Node::Penalty(FORCE_BREAK),
                sym('\u{1D44F}', AtomClass::Ord),
            ])]
        );
        let eq = equations(parse(r"\begin{multline*} a \\ b \\ c \end{multline*}").unwrap());
        assert_eq!((eq.kind, eq.numbered), (EquationKind::Multline, false));
        let Node::Array(array) = &eq.body[0] else {
            panic!("multline body is an array")
        };
        assert_eq!(array.rows.len(), 3);
    }

    #[test]
    fn parses_references() {
        // The definitions in effect: those of the packages loaded.
        let loaded = DefinitionsAt(Rc::new(all_packages().borrow().clone()));
        assert_eq!(
            row(r"\ref{a}\eqref{b}"),
            [
                Node::Ref {
                    label: "a".into(),
                    eq: None,
                    definitions: loaded.clone(),
                },
                Node::Ref {
                    label: "b".into(),
                    eq: Some(Box::default()),
                    definitions: loaded,
                }
            ]
        );
    }

    #[test]
    fn splits_text_at_math() {
        assert_eq!(
            text_parts(r"a $x^2$ \$b$c"),
            [
                TextPart::Text("a ".into()),
                TextPart::Math("x^2"),
                TextPart::Text(" $b".into()),
                TextPart::Math("c"),
            ]
        );
    }

    #[test]
    fn reports_tag_errors() {
        let err = |src: &str| match parse(src) {
            Err(Error::Parse { message, .. }) => message,
            other => panic!("{src}: {other:?}"),
        };
        assert_eq!(err(r"x \tag{1} \tag{2}"), r"multiple \tag");
        assert_eq!(err(r"x \label{a} \label{b}"), r"multiple \label");
        assert_eq!(
            err(r"\begin{aligned} a \tag{1} \end{aligned}"),
            r"\tag not allowed in aligned environment"
        );
        assert_eq!(
            err(r"\begin{align} a \label{x} \\ b \label{x} \end{align}"),
            "label 'x' multiply defined"
        );
        assert_eq!(
            err(r"x + \begin{equation} y \end{equation}"),
            "a numbered environment must be the whole formula"
        );
        assert_eq!(
            err(r"{\begin{equation} y \end{equation}}"),
            r"\begin{equation} must be at the top level"
        );
        assert_eq!(
            err(r"\begin{pmatrix} \begin{gather} y \end{gather} \end{pmatrix}"),
            r"\begin{gather} must be at the top level"
        );
        assert_eq!(
            err(r"\tag{1} \begin{equation} y \end{equation}"),
            r"\tag, \notag and \label must be inside the environment"
        );
        assert_eq!(
            err(r"\begin{multline} a & b \end{multline}"),
            "the rows of multline must have exactly one column"
        );
        // Math in a tag is checked too.
        assert_eq!(err(r"x \tag{$\nope$}"), r"unknown command '\nope'");
    }

    fn chars(src: &str) -> String {
        fn walk(n: &Node, out: &mut String) {
            match n {
                Node::Symbol { ch, .. } => out.push(*ch),
                Node::Row(items) => items.iter().for_each(|i| walk(i, out)),
                Node::Atom { body, .. } => walk(body, out),
                _ => {}
            }
        }
        let mut out = String::new();
        walk(&parse(src).unwrap(), &mut out);
        out
    }

    #[test]
    fn math_fonts_follow_tex() {
        // Letters, digits and capital Greek take the font; lowercase Greek
        // stays italic except in \boldsymbol.
        assert_eq!(chars(r"\mathbf{x2\Gamma\alpha}"), "𝐱𝟐𝚪𝛼");
        assert_eq!(chars(r"\boldsymbol{x2\Gamma\alpha}"), "𝒙𝟐𝚪𝜶");
        assert_eq!(chars(r"\mathit{\Gamma} \mathrm{x} \Bbb R \frak g"), "𝛤xℝ𝔤");
        // \symbf is \mathbf; \mathnormal is the default.
        assert_eq!(chars(r"\symbf{x} \mathnormal{x}"), "𝐱𝑥");
        // Font switches last to the end of the group.
        assert_eq!(chars(r"{\bf x} x \rm y"), "𝐱𝑥y");
        // Symbols other than letters keep their shape; \boldsymbol makes
        // bold those Unicode has bold forms of.
        assert_eq!(chars(r"\mathbf{+\nabla\partial}"), "+∇∂");
        assert_eq!(chars(r"\boldsymbol{+\nabla\partial}"), "+𝛁𝝏");
    }

    #[test]
    fn parses_text_commands() {
        assert_eq!(
            row(r"\text{ if $x$ }\textbf{b}"),
            [
                Node::Text {
                    // Its math parsed with it.
                    text: Box::new(Text {
                        source: " if $x$ ".into(),
                        parts: vec![
                            TextPiece::Plain(" if ".into()),
                            TextPiece::Math(Node::Row(vec![sym('𝑥', AtomClass::Ord)])),
                            TextPiece::Plain(" ".into()),
                        ],
                    }),
                    variant: None
                },
                Node::Text {
                    text: Box::new(Text::plain("b")),
                    variant: Some(Variant::Bold)
                }
            ]
        );
        // Math inside text is parsed with the formula, sharing its
        // definitions, as MathJax's internalMath: what it defines lasts.
        assert!(parse(r"\text{a $\nope$}").is_err());
        assert!(parse(r"\text{$\DeclareMathOperator{\opp}{opp}$}\opp x").is_ok());
        assert!(parse(r"\DeclarePairedDelimiter{\pp}{(}{)}\text{$\pp{x}$}").is_ok());
        // Braces group; escapes are their character; ~ is a space.
        assert_eq!(
            text_parts(r"a{b}\{c\}~\textbf{d}"),
            [TextPart::Text("ab{c}\u{a0}d".into())]
        );
    }

    #[test]
    fn parses_negations_atoms_and_dots() {
        assert_eq!(chars(r"\not= \not\in \not<"), "≠∉≮");
        // Without a negated form: TeX's slash over the atom, of its class.
        let Node::Atom { class, .. } = &row(r"\not\models")[0] else {
            panic!("an atom")
        };
        assert_eq!(*class, AtomClass::Rel);
        assert_eq!(chars(r"\not\models"), "⊧\u{0338}");
        assert_eq!(row(r"\mathbin{x}")[0].class(), Some(AtomClass::Bin));
        assert!(matches!(
            row(r"\mathop{x}")[0],
            Node::Operator {
                op: Operator::Body(_),
                limits: Limits::Display
            }
        ));
        assert_eq!(chars(r"\dots + \dots, \dots"), "⋯+…,…");
        // A small operator takes \limits.
        assert!(matches!(
            &row(r"\smallint\limits_0^1")[0],
            Node::Scripts { base, .. } if matches!(
                base.as_ref(),
                Node::Operator { op: Operator::Small('∫'), limits: Limits::Always }
            )
        ));
    }

    #[test]
    fn dots_looks_ahead_without_parsing_twice() {
        // Each \dots only peeks at the next token, so nesting stays linear.
        let src = format!("{}x{}", r"\dots{".repeat(200), "}".repeat(200));
        let start = std::time::Instant::now();
        parse(&src).unwrap();
        assert!(start.elapsed().as_secs_f32() < 1.0, "{:?}", start.elapsed());
        // A group is an Ord atom: low dots.
        assert_eq!(chars(r"\dots{+}"), "…+");
        // Only before a binary operator or relation are they centered, as in
        // MathJax (the `\sum` is an operator node, not collected here).
        assert_eq!(chars(r"\dots\leq \dots\sum \dots\alpha"), "⋯≤……𝛼");
    }

    /// `x` in `n` nestings of `open` ... `close`.
    fn nested(open: &str, close: &str, n: usize) -> String {
        format!("{}x{}", open.repeat(n), close.repeat(n))
    }

    #[test]
    fn hundreds_of_levels_parse() {
        // On the test thread's 2 MiB stack, in a debug build too: each
        // level's stack frames are small (see `Parser::parse_command`).
        for (open, close) in [
            (r"\enclose{radical}{", "}"),
            (r"\frac{a}{", "}"),
            (r"\sqrt{", "}"),
            (r"\left(", r"\right)"),
            (r"\text{$", "$}"),
            (r"\begin{matrix}", r"\end{matrix}"),
        ] {
            assert!(parse(&nested(open, close, 200)).is_ok(), "{open}");
        }
    }

    #[test]
    fn deeper_nesting_is_an_error_not_an_overflow() {
        // Each of these takes its own path through the parser; nested past
        // MAX_DEPTH, each is an error, still on a 2 MiB stack in a debug
        // build. A new command whose frames grow the stack per level of
        // nesting shows here as a stack overflow.
        for (open, close) in [
            ("{", "}"),
            ("x^{", "}"),
            (r"\frac{a}{", "}"),
            (r"\cfrac{a}{", "}"),
            (r"\dfrac{a}{", "}"),
            (r"\sqrt ", ""),
            (r"\sqrt[3]{", "}"),
            (r"\enclose{radical}", ""),
            (r"\bbox[red,2pt]", ""),
            (r"\cancelto{0}{", "}"),
            (r"\sideset{_1}{^2}{", "}"),
            (r"\mathchoice{a}{b}{c}{", "}"),
            (r"\overunderset{a}{b}{", "}"),
            (r"\underbrace{", "}"),
            (r"\hat{", "}"),
            (r"\mathbf{", "}"),
            (r"\boxed{", "}"),
            (r"\textcolor{red}{", "}"),
            (r"\left(", r"\right)"),
            (r"\xrightarrow{", "}"),
            (r"\mathllap{", "}"),
            (r"\mathmakebox[2em]{", "}"),
            (r"\splitfrac{a}{", "}"),
            (r"\vdotswithin{", "}"),
            (r"\substack{", "}"),
            (r"\bra{", "}"),
            (r"\text{$", "$}"),
            (r"\fbox{$", "$}"),
            (r"\colorbox{red}{$", "$}"),
            (r"\begin{matrix}", r"\end{matrix}"),
            (r"\begin{array}{c}", r"\end{array}"),
            (r"\pmatrix{", "}"),
            (r"\cases{", "&x}"),
            (r"\begin{multlined}a\\\shoveleft{", r"}\end{multlined}"),
        ] {
            match parse(&nested(open, close, 1000)) {
                Err(Error::Parse { message, .. }) => {
                    assert!(
                        message.starts_with("formula nested too deeply"),
                        "{open}: {message}"
                    );
                }
                other => panic!("{open}: {other:?}"),
            }
        }
        // A group is two levels (its atom and its row), below the formula's
        // row: the error is at the first atom too deep.
        let max = (MAX_DEPTH as usize - 1) / 2;
        assert!(parse(&nested("{", "}", max)).is_ok());
        assert_eq!(
            parse(&nested("{", "}", max + 1)),
            Err(Error::parse(
                format!("formula nested too deeply (more than {MAX_DEPTH} levels)"),
                max + 1
            ))
        );
    }

    #[test]
    fn implications_are_relations_in_the_list() {
        // \iff is \;\Longleftrightarrow\; in the enclosing list, so the arrow
        // keeps its relation spacing and is a break point.
        assert_eq!(row(r"a \iff b"), row(r"a \;\Longleftrightarrow\; b"));
        assert_eq!(row(r"\implies"), row(r"\;\Longrightarrow\;"));
        assert_eq!(row(r"\impliedby"), row(r"\;\Longleftarrow\;"));
    }

    #[test]
    fn parses_infix_fractions() {
        let frac = |src: &str| match row(src).as_slice() {
            [Node::Row(items)] => match items.as_slice() {
                [Node::GenFrac(g)] => (**g).clone(),
                other => panic!("{src}: {other:?}"),
            },
            other => panic!("{src}: {other:?}"),
        };
        let g = frac(r"{a + b \over c}");
        assert_eq!(g.thickness, None);
        assert!(matches!(&g.num, Node::Row(items) if items.len() == 3));
        assert_eq!(frac(r"{n \choose k}").open, Some('('));
        assert_eq!(frac(r"{n \brack k}").close, Some(']'));
        assert_eq!(frac(r"{n \brace k}").open, Some('{'));
        assert_eq!(frac(r"{x \atop y}").thickness, Some(0.0));
        assert_eq!(frac(r"{x \above 2pt y}").thickness, Some(0.2));
        // \overwithdelims keeps the bar; \atopwithdelims drops it.
        let g = frac(r"{a \overwithdelims ( ) b}");
        assert_eq!((g.open, g.close, g.thickness), (Some('('), Some(')'), None));
        assert_eq!(frac(r"{a \atopwithdelims ( ) b}").thickness, Some(0.0));
        let g = frac(r"{x \abovewithdelims [ ] 1pt y}");
        assert_eq!(
            (g.open, g.close, g.thickness),
            (Some('['), Some(']'), Some(0.1))
        );
        // At the top level too, and an error twice in one group.
        assert!(matches!(row(r"a \over b")[0], Node::GenFrac(_)));
        assert_eq!(
            parse(r"{a \over b \over c}"),
            Err(Error::parse(r"ambiguous use of \over", 11))
        );
    }

    #[test]
    fn parses_dimensions_in_tex_and_latex_forms() {
        let space = |src: &str| match row(src).as_slice() {
            [Node::Kern(length)] => length.em,
            [Node::Space(em)] => *em,
            other => panic!("{src}: {other:?}"),
        };
        // The unit is kept: absolute or relative to the font size.
        assert!(matches!(
            row(r"\kern3pt")[0],
            Node::Kern(Length {
                unit: LengthUnit::Absolute,
                ..
            })
        ));
        assert!(matches!(
            row(r"\kern1em")[0],
            Node::Kern(Length {
                unit: LengthUnit::Font,
                ..
            })
        ));
        assert!(matches!(
            row(r"\mkern1mu")[0],
            Node::Kern(Length {
                unit: LengthUnit::Math,
                ..
            })
        ));
        assert!((space(r"\kern3pt") - 0.3).abs() < 1e-6);
        assert!((space(r"\kern -0.5em") + 0.5).abs() < 1e-6);
        assert!((space(r"\mkern18mu") - 1.0).abs() < 1e-6);
        assert!((space(r"\mskip 9mu plus 2mu minus 1fil") - 0.5).abs() < 1e-6);
        assert!((space(r"\hskip 1em plus 1fill") - 1.0).abs() < 1e-6);
        assert!((space(r"\hspace{2em}") - 2.0).abs() < 1e-6);
        assert!((space(r"\hspace*{1em}") - 1.0).abs() < 1e-6);
        assert!((space(r"\negthickspace") + 5.0 / 18.0).abs() < 1e-6);
        assert!(parse(r"\kern 3").is_err());
    }

    #[test]
    fn parses_amsmath_constructions() {
        // \xrightarrow[under]{over}: an empty label is no label.
        let Node::XArrow { over, under, .. } = &row(r"\xrightarrow[a]{}")[0] else {
            panic!("an arrow")
        };
        assert!(over.is_none() && under.is_some());
        assert_eq!(row(r"\xleftarrow{f}")[0].class(), Some(AtomClass::Rel));
        // \cfrac: display style, a strut in the numerator, its alignment.
        let Node::Row(items) = &row(r"\cfrac[l]{1}{x}")[0] else {
            panic!("a row")
        };
        let Node::GenFrac(g) = &items[0] else {
            panic!("a fraction")
        };
        assert_eq!(
            (g.style, g.num_align),
            (Some(Style::Display), ColumnAlign::Left)
        );
        assert_eq!(
            parse(r"\cfrac[x]{1}{2}"),
            Err(Error::parse(r"illegal alignment 'x' in \cfrac", 7))
        );
        // \sideset: scripts before and after.
        let Node::SideSet(set) = &row(r"\sideset{_a}{^b}\sum")[0] else {
            panic!("a sideset")
        };
        assert!(set.pre_sub.is_some() && set.pre_sup.is_none());
        assert!(set.post_sup.is_some() && set.post_sub.is_none());
        assert_eq!(row(r"\sideset{}{'}\sum")[0].class(), Some(AtomClass::Op));
        // \buildrel ... \over, \overunderset, \stackbin.
        assert_eq!(row(r"\buildrel a \over =")[0].class(), Some(AtomClass::Rel));
        assert_eq!(
            row(r"\overunderset{a}{b}{+}")[0].class(),
            Some(AtomClass::Bin)
        );
        assert_eq!(row(r"\stackbin{a}{x}")[0].class(), Some(AtomClass::Bin));
        assert!(parse(r"\buildrel a").is_err());
        // \substack is a script-style subarray.
        let Node::Array(a) = &row(r"\substack{a\\b}")[0] else {
            panic!("an array")
        };
        assert_eq!((a.rows.len(), a.style), (2, Style::Script));
        // Braces, parens and under-arrows.
        assert_eq!(row(r"\overparen{x}")[0].class(), Some(AtomClass::Op));
        assert_eq!(row(r"\underrightarrow{x}")[0].class(), Some(AtomClass::Ord));
    }

    #[test]
    fn parses_roots_with_moved_degrees() {
        let Node::Root { degree, .. } = &row(r"\root 3 \of x")[0] else {
            panic!("a root")
        };
        assert!(matches!(&**degree, Node::Row(items) if items.len() == 1));
        // amsmath's \uproot and \leftroot are in mu.
        let Node::Root { degree, .. } = &row(r"\sqrt[\uproot{2}\leftroot{-3} n]{x}")[0] else {
            panic!("a root")
        };
        let Node::Shift { dx, dy, .. } = &**degree else {
            panic!("a moved degree")
        };
        assert!((dx.em - 3.0 / 18.0).abs() < 1e-6 && (dy.em - 2.0 / 18.0).abs() < 1e-6);
        assert_eq!(
            parse(r"\uproot{2} x"),
            Err(Error::parse(r"\uproot can appear only within a root", 0))
        );
        assert!(parse(r"\sqrt[\uproot{x} n]{y}").is_err());
        assert!(parse(r"\root 3 x").is_err());
    }

    #[test]
    fn parses_alignments_and_rules() {
        // `\hline`s start rows; one after the last `\\` goes below.
        let a = array(&row(r"\begin{array}{|c:c|} \hline a & b \\ \hline\hdashline c & d \\ \hline \end{array}")[0]).clone();
        assert_eq!(a.rows.len(), 2);
        assert_eq!(
            a.hlines,
            [
                vec![LineStyle::Solid],
                vec![LineStyle::Solid, LineStyle::Dashed],
                vec![LineStyle::Solid]
            ]
        );
        assert_eq!(
            a.vlines,
            [
                vec![LineStyle::Solid],
                vec![LineStyle::Dashed],
                vec![LineStyle::Solid]
            ]
        );
        // Positions of aligned and friends.
        let pos = |src: &str| array(&row(src)[0]).position;
        assert_eq!(pos(r"\begin{aligned}[t] a \end{aligned}"), Position::Top);
        assert_eq!(
            pos(r"\begin{gathered}[b] a \end{gathered}"),
            Position::Bottom
        );
        assert_eq!(
            pos(r"\begin{alignedat}{1} a & b \end{alignedat}"),
            Position::Center
        );
        // A grid inside a shoved line keeps the shove.
        let Node::Equations(eq) =
            parse(r"\begin{multline*}a\\\shoveleft{\begin{matrix}b\end{matrix}}\\c\end{multline*}")
                .unwrap()
        else {
            panic!()
        };
        assert_eq!(eq.shoves, [None, Some(ColumnAlign::Left), None]);
        // Plain TeX's \cases has its second column in text mode.
        let cases = row(r"\cases{1 & if $x$ \cr}");
        let Node::Delimited { body, .. } = &cases[0] else {
            panic!("{cases:?}")
        };
        let Node::Array(a) = &body[1] else { panic!() };
        assert!(matches!(&a.rows[0][1], Node::Row(t) if matches!(&t[..], [Node::Text { .. }])));
        // The equation environments' spacing.
        let spacing = |src: &str| match parse(src).unwrap() {
            Node::Equations(eq) => eq.spacing,
            other => panic!("{other:?}"),
        };
        assert_eq!(spacing(r"\begin{align} a \end{align}"), PairSpacing::Spread);
        assert_eq!(
            spacing(r"\begin{flalign*} a \end{flalign*}"),
            PairSpacing::Flush
        );
        assert_eq!(
            spacing(r"\begin{alignat}{1} a \end{alignat}"),
            PairSpacing::Fixed
        );
        assert_eq!(
            spacing(r"\begin{eqnarray} a \end{eqnarray}"),
            PairSpacing::Natural
        );
        for (src, message) in [
            (
                r"\begin{aligned}[x] a \end{aligned}",
                "unknown position 'x'",
            ),
            (
                r"\begin{alignat}{0} a \end{alignat}",
                r"argument to \begin{alignat} must be a positive integer",
            ),
            (
                r"\begin{xxalignat*}{1} a \end{xxalignat*}",
                "unknown environment 'xxalignat*'",
            ),
            (
                r"\begin{eqnarray} a & b & c & d \end{eqnarray}",
                "too many columns in eqnarray",
            ),
            (r"\begin{matrix} a \hline \end{matrix}", r"misplaced \hline"),
            (r"a \cr b", r"misplaced \cr"),
            (
                r"\begin{equation} \hline a \end{equation}",
                r"misplaced \hline",
            ),
            (
                r"x + \eqalignno{a & b \cr}",
                "a numbered environment must be the whole formula",
            ),
            (
                r"{\eqalignno{a & b \cr}}",
                r"\eqalignno must be at the top level",
            ),
            (
                r"\shoveleft{a}",
                r"\shoveleft can only appear within the multline or multlined environments",
            ),
            (r"\matrix a", "expected '{'"),
        ] {
            match parse(src) {
                Err(Error::Parse { message: m, .. }) => assert_eq!(m, message, "{src}"),
                other => panic!("{src}: {other:?}"),
            }
        }
    }

    #[test]
    fn parses_mod_boxes_and_small_commands() {
        // \pmod: \allowbreak, the display/text space, (mod n), in the list.
        let items = row(r"\pmod{n}");
        assert!(matches!(items[0], Node::Penalty(0)));
        // \bmod is a binary operator; as an argument it stays one node.
        assert!(row(r"a\bmod b").iter().any(|n| matches!(
            n,
            Node::Atom {
                class: AtomClass::Bin,
                ..
            }
        )));
        assert!(matches!(&row(r"x^\pmod n")[0], Node::Scripts { .. }));
        assert!(matches!(&items[1], Node::Choice(c) if c[0] == Node::Space(1.0)));
        assert!(matches!(
            &row(r"\boxed{x}")[0],
            Node::Frame { rule, .. } if rule.em > 0.0
        ));
        assert!(matches!(
            &row(r"\makebox[2em][r]{x}")[0],
            Node::Frame { rule, width: Some(w), align: ColumnAlign::Right, .. }
                if rule.em == 0.0 && (w.em - 2.0).abs() < 1e-6 && w.unit != LengthUnit::Absolute
        ));
        assert!(matches!(
            &row(r"\rule[-1pt]{1em}{2pt}")[0],
            Node::Rule { visible: true, raise, .. }
                if (raise.em + 0.1).abs() < 1e-6 && raise.unit == LengthUnit::Absolute
        ));
        assert!(matches!(
            &row(r"\Space{1em}{1em}{0em}")[0],
            Node::Rule { visible: false, .. }
        ));
        assert!(matches!(
            &row(r"\raise.5em{x}")[0],
            Node::Shift { dy, .. } if dy.em == 0.5 && dy.unit != LengthUnit::Absolute
        ));
        assert!(matches!(
            &row(r"\llap{x}")[0],
            Node::Lap {
                side: LapSide::Left,
                ..
            }
        ));
        assert!(matches!(
            &row(r"\mathchoice{a}{b}{c}{d}")[0],
            Node::Choice(_)
        ));
        for src in [
            r"\TeX",
            r"\LaTeX",
            r"\pmb{x}",
            r"\skew{3}{\hat}{A}",
            r"\idotsint",
            r"\varliminf",
        ] {
            parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
        }
        assert!(parse(r"\skew{a}{\hat}{A}").is_err());
    }

    #[test]
    fn reads_cancel_and_its_attributes() {
        use crate::display::Color;
        let x = || Box::new(sym('\u{1D465}', AtomClass::Ord));
        let cancel = |strike, to| Node::Cancel {
            strike,
            body: x(),
            to,
            thickness: None,
        };
        assert_eq!(row(r"\cancel x"), [cancel(Strike::Up, None)]);
        assert_eq!(row(r"\bcancel{x}"), [cancel(Strike::Down, None)]);
        assert_eq!(row(r"\xcancel{x}"), [cancel(Strike::Cross, None)]);
        // MathJax reads \cancelto[attributes]{value}{math}.
        assert_eq!(
            row(r"\cancelto{0}{x}"),
            [cancel(Strike::Up, Some(Box::new(sym('0', AtomClass::Ord))))]
        );
        // \enclose's attributes: colors around it, a thickness for the lines.
        let red = Color::rgb(255, 0, 0);
        let items: [Node; 1] = row(r"\cancel[mathcolor=red, mathbackground={#ff0}]{x}")
            .try_into()
            .unwrap();
        let [Node::Colored { color, body }] = items else {
            panic!()
        };
        assert_eq!(color, red);
        assert!(matches!(
            *body,
            Node::Frame { background: Some(c), .. } if c == Color::rgb(255, 255, 0)
        ));
        // mathcolor wins over color; unknown keys and colors are dropped.
        assert!(matches!(
            &row(r"\cancel[color=blue,mathcolor=red,foo=bar]{x}")[0],
            Node::Colored { color, .. } if *color == red
        ));
        assert_eq!(
            row(r"\cancel[color=nonsense]{x}"),
            [cancel(Strike::Up, None)]
        );
        assert!(matches!(
            &row(r"\cancel[data-thickness=2pt]{x}")[0],
            Node::Cancel { thickness: Some(t), .. } if *t == Length::absolute(0.2)
        ));
    }

    #[test]
    fn reads_enclose_notations() {
        let notations = |src: &str| match &row(src)[0] {
            Node::Enclose(e) => e.notations.clone(),
            other => panic!("{other:?}"),
        };
        use Notation::*;
        // Commas or spaces; unknown names and repeats dropped.
        assert_eq!(
            notations(r"\enclose{circle, box nope circle}{x}"),
            [Circle, Box]
        );
        // MathJax's redundant notations go, in order: box takes the sides,
        // an arrow its strike, the first of two synonyms the second.
        assert_eq!(notations(r"\enclose{top left box}{x}"), [Box]);
        assert_eq!(
            notations(r"\enclose{actuarial bottom}{x}"),
            [Actuarial, Bottom]
        );
        assert_eq!(
            notations(r"\enclose{horizontalstrike rightarrow}{x}"),
            [RightArrow]
        );
        assert_eq!(
            notations(r"\enclose{northeastarrow updiagonalarrow}{x}"),
            [NorthEastArrow]
        );
        assert_eq!(notations(r"\enclose{}{x}"), []);
        // The attributes, and the arrowhead's defaults where missing or not
        // numbers (parseFloat reads a number's start).
        let Node::Enclose(e) =
            &row(r"\enclose{box}[data-padding=5%, data-arrowhead=6 x 2.5q]{x}")[0]
        else {
            panic!()
        };
        assert_eq!(e.arrowhead, [6.0, 2.0, 2.5]);
        assert!(
            matches!(e.padding, Some(Length { em, unit: LengthUnit::Math }) if (em - 0.01).abs() < 1e-6)
        );
        assert_eq!(e.thickness, None);
        // MathJax's menclose takes its body's class.
        assert_eq!(row(r"\enclose{box}{+}")[0].class(), Some(AtomClass::Bin));
        assert_eq!(row(r"\enclose{box}+")[0].class(), Some(AtomClass::Bin));
        assert_eq!(row(r"\enclose{box}{{+}}")[0].class(), Some(AtomClass::Ord));
        assert_eq!(row(r"\enclose{box}{a+b}")[0].class(), Some(AtomClass::Ord));
    }

    #[test]
    fn reads_mathml_lengths_and_keyvals() {
        assert_eq!(mathml_length("2pt", 0.2), Some(Length::absolute(0.2)));
        assert_eq!(mathml_length(".5em", 0.2), Some(Length::math(0.5)));
        assert_eq!(mathml_length("em", 0.2), Some(Length::math(1.0)));
        assert_eq!(mathml_length("50%", 0.2), Some(Length::math(0.1)));
        assert_eq!(mathml_length("3", 0.2), Some(Length::math(0.6)));
        assert_eq!(mathml_length("thick", 0.2), None);
        assert_eq!(
            keyval(" a = {b,c} , d,e={{f}}"),
            [
                ("a".to_string(), "b,c".to_string()),
                ("d".to_string(), "true".to_string()),
                ("e".to_string(), "f".to_string())
            ]
        );
    }

    #[test]
    fn reads_upgreek_gensymb_and_extpfeil() {
        // Upright, untouched by the math fonts.
        assert_eq!(
            row(r"\upalpha\Upgamma"),
            [sym('α', AtomClass::Ord), sym('Γ', AtomClass::Ord)]
        );
        assert_eq!(row(r"\mathbf{\upalpha}"), row(r"\mathbf\upalpha"));
        assert_eq!(row(r"\degree\celsius\ohm\micro\perthousand").len(), 5);
        assert_eq!(row(r"\celsius")[0], sym('\u{2103}', AtomClass::Ord));
        // extpfeil.sty's \ext@arrow spaces.
        let Node::XArrow { ch, kerns, .. } = &row(r"\xtwoheadrightarrow{f}")[0] else {
            panic!()
        };
        assert_eq!((*ch, *kerns), ('\u{21A0}', [0, 5, 40, 0]));
        let Node::XArrow { ch, under, .. } = &row(r"\xlongequal[a]{}")[0] else {
            panic!()
        };
        assert_eq!(*ch, '=');
        assert!(under.is_some());
    }

    #[test]
    fn defines_ext_arrows() {
        // MathJax's \Newextarrow{\cs}{before,after}{char}: the spaces both
        // around the label and in its measure.
        let Node::XArrow { ch, kerns, .. } =
            &row(r"\Newextarrow{\xfoo}{10,15}{0x21CC} \xfoo{a}")[0]
        else {
            panic!()
        };
        assert_eq!((*ch, *kerns), ('\u{21CC}', [10, 15, 10, 15]));
        assert!(matches!(
            &row(r"\Newextarrow\xbar{1,2}{8652}\xbar{a}")[0],
            Node::XArrow { ch: '\u{21CC}', .. }
        ));
        let err = |src: &str| match parse(src) {
            Err(Error::Parse { message, .. }) => message,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            err(r"\Newextarrow{x}{1,2}{0x2192}"),
            r"First argument to \Newextarrow must be a control sequence name"
        );
        assert_eq!(
            err(r"\Newextarrow{\a}{1;2}{0x2192}"),
            r"Second argument to \Newextarrow must be two integers separated by a comma"
        );
        assert_eq!(
            err(r"\Newextarrow{\a}{1,2}{arrow}"),
            r"Third argument to \Newextarrow must be a unicode character number"
        );
        // Lasting beyond the formula, into text too.
        let ops = all_packages();
        parse_with(r"\Newextarrow{\xfoo}{1,2}{0x2192}", &ops).unwrap();
        assert!(parse_with(r"\xfoo{a} \text{and $\xfoo{b}$}", &ops).is_ok());
        assert!(parse(r"\xfoo{a}").is_err());
    }

    #[test]
    fn reads_centernot_and_braket() {
        // centernot.sty: a relation; \centerOver: of its base's class.
        assert_eq!(row(r"\centernot{x}")[0].class(), Some(AtomClass::Rel));
        assert_eq!(row(r"\centerOver{+}{x}")[0].class(), Some(AtomClass::Bin));
        assert_eq!(row(r"\centerOver{{+}}{x}")[0].class(), Some(AtomClass::Ord));
        // braket.sty, as its macros expand.
        let same = |a: &str, b: &str| assert_eq!(row(a), row(b), "{a}");
        same(r"\bra{a}", r"\mathinner{\langle{a}|}");
        same(r"\ket{a}", r"\mathinner{|{a}\rangle}");
        same(r"\braket{a|b}", r"\mathinner{\langle{a|b}\rangle}");
        same(r"\Bra{a}", r"\left\langle a\right|");
        same(r"\Ket{a}", r"\left|a\right\rangle");
        same(r"\Bra{b}", r"\left\langle b\right|");
        // \Braket and \Set: each bar a \middle between groups, || and \| a
        // double one; bars in inner braces are left alone.
        same(
            r"\Braket{a|b||c\|d|{e|f}}",
            r"\left\langle{a}\,\middle|\,{b}\,\middle\|\,{c}\,\middle\|\,{d}\,\middle|\,{{e|f}}\right\rangle",
        );
        same(r"\Set{x|x>0}", r"\left\{\:{x}\;\middle|\;{x>0}\:\right\}");
        // \set: \mid between groups.
        same(
            r"\set{x|y|z}",
            r"\mathinner{\lbrace\,{x}\mid{y}\mid{z}\,\rbrace}",
        );
        // MathJax's \ketbra and \Ketbra.
        same(r"\ketbra{a}{b}", r"{\vert {a} \rangle\langle {b} \vert}");
        // An argument without braces is one token: a control sequence whole.
        same(r"\ket\psi", r"\ket{\psi}");
        same(r"\bra\phi x", r"\bra{\phi}x");
        same(r"\ketbra\psi\phi", r"\ketbra{\psi}{\phi}");
        same(r"\Set\Omega", r"\Set{\Omega}");
        // A braced argument is kept whole: a control space at its end too.
        same(r"\ket{\psi\ }", r"\mathinner{|{\psi\ }\rangle}");
    }

    #[test]
    fn a_backslash_before_a_line_end_is_a_control_space() {
        // TeX reads the end of a line as a space, so `\` there is `\ `;
        // so is `\` before a tab. MathJax's GetCS reads the same.
        let space = row(r"a\ b");
        for src in ["a\\\nb", "a\\\r\nb", "a\\\rb", "a\\\tb", "a\\\n   b"] {
            assert_eq!(row(src), space, "{src:?}");
        }
        // In text too.
        assert_eq!(text_parts("a\\\nb"), [TextPart::Text("a b".into())]);
        assert_eq!(text_parts("a\\\r\nb"), [TextPart::Text("a b".into())]);
    }

    #[test]
    fn reads_mathtools_arrows() {
        let arrow = |src: &str| match &row(src)[0] {
            Node::XArrow {
                ch,
                kerns,
                under_kerns,
                natural,
                over,
                ..
            } => (*ch, *kerns, *under_kerns, *natural, over.clone()),
            other => panic!("{other:?}"),
        };
        // mathtools.dtx's \ext@arrow digits.
        assert_eq!(arrow(r"\xleftrightarrow{a}").1, [3, 0, 9, 5]);
        assert_eq!(arrow(r"\xhookrightarrow{a}").1, [3, 0, 9, 5]);
        assert_eq!(arrow(r"\xrightharpoonup{a}").1, [0, 3, 5, 9]);
        // The pairs space each label as its own arrow does.
        let (ch, over, under, ..) = arrow(r"\xrightleftharpoons{a}");
        assert_eq!((ch, over, under), ('⇌', [0, 3, 5, 9], [3, 0, 9, 5]));
        // Long arrows are at least \longrightarrow wide.
        assert_eq!(arrow(r"\xlongrightarrow{a}").3, Some('⟶'));
        // \xRightarrow's label is `#2\ `: never empty.
        let (ch, kerns, _, _, over) = arrow(r"\xRightarrow{}");
        assert_eq!((ch, kerns), ('⇒', [0, 0, 5, 5]));
        assert_eq!(over.map(|o| *o), Some(Node::Row(row(r"\ "))));
    }

    #[test]
    fn reads_mathtools_boxes_and_colons() {
        // \mathllap[style]{math}: a lap, in that style if one is named.
        assert_eq!(
            row(r"\mathclap[\scriptstyle]{x}"),
            [Node::Lap {
                side: LapSide::Center,
                body: Box::new(Node::Row(vec![
                    Node::StyleSwitch(Style::Script),
                    sym('\u{1D465}', AtomClass::Ord)
                ])),
            }]
        );
        // MathJax ignores another option.
        assert_eq!(row(r"\mathrlap[foo]{x}"), row(r"\rlap{x}"));
        assert!(matches!(
            &row(r"\crampedllap{x}")[0],
            Node::Lap { side: LapSide::Left, body } if matches!(**body, Node::Cramped { level: None, .. })
        ));
        assert!(matches!(
            &row(r"\cramped[\displaystyle]{x}")[0],
            Node::Cramped {
                level: Some(Style::Display),
                ..
            }
        ));
        // mathtools' colon relations, as its macros expand (a relation
        // atom of relations).
        assert_eq!(
            row(r"\coloneqq"),
            row(r"\mathrel{\mathrel{\mathop:}\mathrel{\mkern-1.2mu}=}")
        );
        assert_eq!(row(r"\coloneq"), row(r"\coloneqq"));
        assert_eq!(row(r"\ordinarycolon"), [sym(':', AtomClass::Rel)]);
        // \splitfrac: no rule, the numerator left, the denominator right.
        let Node::GenFrac(g) = &row(r"\splitfrac{a}{b}")[0] else {
            panic!()
        };
        assert_eq!(
            (g.thickness, g.num_align, g.den_align, g.style),
            (
                Some(0.0),
                ColumnAlign::Left,
                ColumnAlign::Right,
                Some(Style::Text)
            )
        );
        // \xmathstrut[down]{up}: down defaults to up; numbers only.
        assert_eq!(
            row(r"\xmathstrut{.5}"),
            [Node::XMathStrut { up: 0.5, down: 0.5 }]
        );
        assert_eq!(
            row(r"\xmathstrut[-.2]{1}"),
            [Node::XMathStrut {
                up: 1.0,
                down: -0.2
            }]
        );
        assert!(matches!(
            parse(r"\xmathstrut{x}"),
            Err(Error::Parse { message, .. }) if message == r"Argument to \xmathstrut is not a number"
        ));
        // \overbracket: an operator with limits, the bracket's sizes
        // defaulting to \braceld's height and .7 x-height.
        let Node::Operator {
            op: Operator::Body(b),
            limits: Limits::Always,
        } = &row(r"\overbracket{x}")[0]
        else {
            panic!()
        };
        assert!(
            matches!(**b, Node::Bracket { over: true, thickness, .. } if thickness == Length::font(0.12))
        );
        assert!(matches!(
            &row(r"\underbracket[2pt][1em]{x}")[0],
            Node::Operator { op: Operator::Body(b), .. }
                if matches!(**b, Node::Bracket { over: false, thickness, height, .. }
                    if thickness == Length::absolute(0.2) && height.em == 1.0)
        ));
        // \lparen and \rparen are delimiters.
        assert!(parse(r"\left\lparen x \right\rparen").is_ok());
    }

    #[test]
    fn reads_mathtools_alignment_rows() {
        let same = |a: &str, b: &str| assert_eq!(parse(a).unwrap(), parse(b).unwrap(), "{a}");
        let err = |src: &str| match parse(src) {
            Err(Error::Parse { message, .. }) => message,
            other => panic!("{other:?}"),
        };
        // The array of an `aligned`, and of an `align*`'s equations.
        // (Through groups of one item, as spreadlines makes.)
        let array = |src: &str| -> Array {
            let mut node = parse(src).unwrap();
            loop {
                node = match node {
                    // (After a size switch too.)
                    Node::Row(mut items)
                        if items.len() == 1
                            || (items.len() == 2 && matches!(items[0], Node::SizeSwitch(_))) =>
                    {
                        items.pop().expect("an item")
                    }
                    Node::Array(a) => return *a,
                    Node::Equations(eq) => match &eq.body[0] {
                        Node::Array(a) => return (**a).clone(),
                        other => panic!("{other:?}"),
                    },
                    other => panic!("{other:?}"),
                }
            }
        };
        // \MoveEqLeft[n]: \kern n em & \kern -n em, 2 by default.
        same(
            r"\begin{aligned}\MoveEqLeft a+b\\&=c\end{aligned}",
            r"\begin{aligned}\kern2em&\kern-2em a+b\\&=c\end{aligned}",
        );
        same(
            r"\begin{aligned}\MoveEqLeft[-1.5] a\\&=c\end{aligned}",
            r"\begin{aligned}\kern-1.5em&\kern1.5em a\\&=c\end{aligned}",
        );
        // \Aboxed{left & right}: the box over both cells, the left cell as
        // wide as `left{}` with \fboxsep and \fboxrule.
        same(
            r"\begin{aligned}\Aboxed{f(x) &= y} \\ g &= z\end{aligned}",
            r"\begin{aligned}\kern3.4pt\phantom{\displaystyle f(x) {}}&
            \phantom{\displaystyle {}= y}\kern3.4pt\mathllap{\boxed{f(x) = y}} \\ g &= z\end{aligned}",
        );
        // An & in braces is the argument's (as in TeX, not one in an
        // environment alone); a third part is dropped.
        same(
            r"\begin{aligned}\Aboxed{{\begin{matrix}a&b\end{matrix}}&=c&d}\end{aligned}",
            r"\begin{aligned}\kern3.4pt\phantom{\displaystyle {\begin{matrix}a&b\end{matrix}}{}}&
            \phantom{\displaystyle {}=c}\kern3.4pt\mathllap{\boxed{{\begin{matrix}a&b\end{matrix}}=c}}\end{aligned}",
        );
        // As in TeX, the right part is set once (its labels and tags count
        // once), the left one twice: its definitions are a group's when it
        // is measured, but a label in it is given twice.
        let numbered = parse(
            r"\begin{align}\Aboxed{a&=b\label{foo}}\\\Aboxed{\DeclarePairedDelimiter{\pp}{(}{)}\pp{c}&=d\tag{T}}\end{align}",
        )
        .unwrap();
        let Node::Equations(eq) = numbered else {
            panic!("{numbered:?}")
        };
        assert_eq!(eq.tags[0].label.as_deref(), Some("foo"));
        assert_eq!(eq.tags[1].tag, Some((Text::plain("T"), false)));
        assert_eq!(
            err(r"\begin{align}\Aboxed{a\label{foo}&=b}\end{align}"),
            r"multiple \label"
        );
        // The right part is measured after the left one, as the box sets
        // them: in its switches (the boxed rows equal with the switch given
        // again on the right).
        same(
            r"\begin{aligned}\Aboxed{\bf a&=bbb}\end{aligned}",
            r"\begin{aligned}\kern3.4pt\MTAboxedphantom*{\bf a{}}&\phantom{\displaystyle {}\bf=bbb}\kern3.4pt\mathllap{\boxed{\bf a=bbb}}\end{aligned}",
        );
        // Both parts are measured in display style, as the box sets them.
        same(
            r"\begin{aligned}\scriptstyle\Aboxed{a&=bbb}\end{aligned}",
            r"\begin{aligned}\scriptstyle\kern3.4pt\phantom{\displaystyle a{}}&\phantom{\displaystyle{}=bbb}\kern3.4pt\mathllap{\boxed{a=bbb}}\end{aligned}",
        );
        // An absolute spreadlines dimension is as given at any size.
        assert_eq!(
            array(
                r"\large\begin{spreadlines}{10pt}\begin{aligned}a\\b\end{aligned}\end{spreadlines}"
            )
            .interline,
            Interline::openup(1.0 / 1.2)
        );
        // What the left part defines is known in the right one, as in the
        // box that sets them together.
        assert!(
            parse(
                r"\begin{aligned}\Aboxed{\DeclarePairedDelimiter{\pq}{(}{)} a&=\pq{b}}\end{aligned}"
            )
            .is_ok()
        );
        assert_eq!(
            err(r"\Aboxed{a&b}"),
            r"\Aboxed can only be used in aligment environments"
        );
        // Only in an equation array's cell, not in a group in one.
        assert_eq!(
            err(r"\begin{matrix}\Aboxed{a&b}\end{matrix}"),
            r"\Aboxed can only be used in aligment environments"
        );
        assert!(parse(r"\begin{aligned}{\Aboxed{a&b}}\end{aligned}").is_err());
        // \ArrowBetweenLines[symbol]: a row of its own, \lineskip (1pt +
        // \jot) closer to the rows around it, not numbered.
        let arrow = array(r"\begin{align*}a&=b\\\ArrowBetweenLines c&=d\end{align*}");
        let plain = array(r"\begin{align*}a&=b\\\Updownarrow\quad\cr c&=d\end{align*}");
        assert_eq!(arrow.rows, plain.rows);
        assert_eq!(arrow.extra_gaps, [-0.4, -0.4, 0.0]);
        let tags = |src: &str| match parse(src).unwrap() {
            Node::Equations(eq) => eq.tags.iter().map(|t| t.no_tag).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            tags(r"\begin{align}a&=b\\\ArrowBetweenLines[\Downarrow] c&=d\end{align}"),
            [false, true, false]
        );
        let starred = array(r"\begin{align*}a&=b\\\ArrowBetweenLines* c&=d\end{align*}");
        let manual = array(r"\begin{align*}a&=b\\&&\quad\Updownarrow\cr c&=d\end{align*}");
        assert_eq!(starred.rows, manual.rows);
        assert_eq!(
            err(r"\begin{align*}a&\ArrowBetweenLines\end{align*}"),
            r"\ArrowBetweenLines must be on a row by itself"
        );
        assert_eq!(
            err(r"\begin{align*}x\ArrowBetweenLines\end{align*}"),
            r"\ArrowBetweenLines must be on a row by itself"
        );
        // \shortvdotswithin{symbol}: \MTFlushSpaceAbove &\vdotswithin{symbol}
        // \MTFlushSpaceBelow, the row MathJax's .2em closer to those around.
        let dots = array(r"\begin{align*}a&=b\\\shortvdotswithin{=}&=c\end{align*}");
        let manual = array(r"\begin{align*}a&=b\\&\vdotswithin{=}\cr&=c\end{align*}");
        assert_eq!(dots.rows, manual.rows);
        assert_eq!(dots.extra_gaps, [-0.2, -0.2, 0.0]);
        let starred = array(r"\begin{align*}a=&b\\\shortvdotswithin*{=}=&c\end{align*}");
        let manual = array(r"\begin{align*}a=&b\\\vdotswithin{=}&\cr=&c\end{align*}");
        assert_eq!(starred.rows, manual.rows);
        // A gap given with \\ is kept, in its unit.
        let given = array(r"\begin{align*}a&=b\\[2pt]\shortvdotswithin{=}&=c\end{align*}");
        assert!((given.extra_gaps[0] - 0.0).abs() < 1e-6 && given.absolute_gaps[0]);
        assert_eq!(
            tags(r"\begin{align}a&=b\\\shortvdotswithin{=}&=c\end{align}"),
            [false, true, false]
        );
        // Outside a grid it is \vdotswithin; in a matrix, an error.
        same(r"\shortvdotswithin{=}", r"\vdotswithin{=}");
        assert_eq!(
            err(r"\begin{matrix}\shortvdotswithin{=}\end{matrix}"),
            r"\MTFlushSpaceAbove can only be used in aligment environments"
        );
        // spreadlines{dimen}: \jot that dimension in the alignments in it.
        let spread = |src: &str| array(src).interline;
        assert_eq!(
            spread(r"\begin{spreadlines}{2em}\begin{aligned}a\\b\end{aligned}\end{spreadlines}"),
            Interline::openup(2.0)
        );
        assert_eq!(
            spread(r"\begin{aligned}a\\b\end{aligned}"),
            Interline::OPENUP
        );
        // It is no level of nesting: it may hold a display alignment, the
        // whole formula.
        let spread_align =
            array(r"\begin{spreadlines}{2em}\begin{align}a&=b\\c&=d\end{align}\end{spreadlines}");
        assert_eq!(spread_align.interline, Interline::openup(2.0));
        assert!(
            parse(r"x\begin{spreadlines}{2em}\begin{align}a\end{align}\end{spreadlines}").is_err()
        );
        // In a display, it may hold more than an alignment; and it is a
        // group: a switch in it ends with it.
        assert!(
            parse(r"\begin{equation}\begin{spreadlines}{1em}\begin{aligned}a&=b\end{aligned}+c\end{spreadlines}\end{equation}")
                .is_ok()
        );
        same(
            r"\begin{spreadlines}{1em}\color{red}\end{spreadlines}x",
            r"{\color{red}}x",
        );
        // Nor with other material in it, which would leave its tags out.
        assert_eq!(
            err(
                r"\begin{spreadlines}{1em}\displaystyle\begin{align}a&=b\tag{A}\end{align}\end{spreadlines}"
            ),
            "a numbered environment must be the whole formula"
        );
        // Each alignment takes the \jot in effect where it is: an inner
        // spreadlines' is kept in an outer one's equation.
        let nested = parse(
            r"\begin{spreadlines}{2em}\begin{equation}\begin{spreadlines}{3pt}
            \begin{aligned}a\\b\end{aligned}\end{spreadlines}\end{equation}\end{spreadlines}",
        )
        .unwrap();
        let Node::Equations(eq) = nested else {
            panic!("{nested:?}")
        };
        let Node::Row(body) = &eq.body[0] else {
            panic!("{eq:?}")
        };
        // (In the inner spreadlines' group.)
        let Some(Node::Row(group)) = body.first() else {
            panic!("{body:?}")
        };
        let Some(Node::Array(inner)) = group.first() else {
            panic!("{group:?}")
        };
        assert_eq!(inner.interline, Interline::OPENUP);
        assert!(
            parse(r"\begin{spreadlines}{1em}a\end{aligned}").is_err()
                && parse(r"\begin{spreadlines}{1em}a&b\end{spreadlines}").is_err()
        );
    }

    #[test]
    fn reads_mathtools_environments() {
        let array = |src: &str| -> Array {
            fn find(n: &Node) -> Option<&Array> {
                match n {
                    Node::Array(a) => Some(a),
                    Node::Row(items) | Node::Delimited { body: items, .. } => {
                        items.iter().find_map(find)
                    }
                    Node::Atom { body, .. } => find(body),
                    _ => None,
                }
            }
            find(&parse(src).unwrap())
                .cloned()
                .unwrap_or_else(|| panic!("{src}"))
        };
        // matrix*[align]: every column so; c by default; l, c or r only.
        let m = array(r"\begin{pmatrix*}[r] 1 & 2 \\ 3 & 4 \end{pmatrix*}");
        assert_eq!(m.columns, [ColumnAlign::Right; 2]);
        assert_eq!(
            array(r"\begin{matrix*} 1 & 2 \end{matrix*}").columns,
            [ColumnAlign::Center; 2]
        );
        assert!(parse(r"\begin{bmatrix*}[x] 1 \end{bmatrix*}").is_err());
        // The small ones: script style, \thickspace apart; fenced, as
        // \mathopen{}\mathclose{\left(...\right)}.
        let s = array(r"\begin{bsmallmatrix*}[l] 1 & 2 \end{bsmallmatrix*}");
        assert_eq!(
            (s.style, s.columns.clone()),
            (Style::Script, vec![ColumnAlign::Left; 2])
        );
        let fenced = row(r"\begin{psmallmatrix} 1 \end{psmallmatrix}");
        let [Node::Row(atoms)] = fenced.as_slice() else {
            panic!()
        };
        assert!(matches!(
            atoms.as_slice(),
            [
                Node::Atom {
                    class: AtomClass::Open,
                    ..
                },
                Node::Atom {
                    class: AtomClass::Close,
                    ..
                }
            ]
        ));
        // mathtools' cases: two left columns a \quad apart, \spread@equation;
        // display style for the d ones; the starred ones' second column text.
        let d = array(r"\begin{dcases} a & b \end{dcases}");
        assert_eq!(
            (
                d.style,
                d.columns.clone(),
                d.column_gaps.clone(),
                d.interline
            ),
            (
                Style::Display,
                vec![ColumnAlign::Left; 2],
                vec![1.0],
                Interline::OPENUP
            )
        );
        assert_eq!(
            array(r"\begin{rcases} a & b \end{rcases}").style,
            Style::Text
        );
        let star = array(r"\begin{cases*} 1 & if $x$ odd \end{cases*}");
        assert!(
            matches!(&star.rows[0][1], Node::Row(items) if matches!(items[0], Node::Text { .. }))
        );
        assert!(matches!(
            &row(r"\begin{rcases} a \end{rcases}")[0],
            Node::Delimited {
                open: None,
                close: Some('}'),
                ..
            }
        ));
        // lgathered and rgathered: gathered flush left or right.
        let l = array(r"\begin{lgathered}[t] a \\ bb \end{lgathered}");
        assert_eq!(
            (l.columns.clone(), l.position),
            (vec![ColumnAlign::Left], Position::Top)
        );
        // multlined: first line left with \multlinegap after, last right
        // with it before, the others centered or shoved; [pos][width].
        let m =
            array(r"\begin{multlined}[b][10em] a \\ b \\ \shoveright[1em]{c} \\ d \end{multlined}");
        assert_eq!(
            m.row_aligns,
            [
                Some(ColumnAlign::Left),
                Some(ColumnAlign::Center),
                Some(ColumnAlign::Right),
                Some(ColumnAlign::Right)
            ]
        );
        assert_eq!(
            (m.position, m.min_width),
            (Position::Bottom, Some(Length::font(10.0)))
        );
        let gap = Node::Kern(Length::absolute(1.0));
        assert!(matches!(&m.rows[0][0], Node::Row(items) if items.last() == Some(&gap)));
        assert!(matches!(&m.rows[3][0], Node::Row(items) if items[1] == gap));
        assert!(
            matches!(&m.rows[2][0], Node::Row(items) if matches!(items.last(), Some(Node::Kern(_))))
        );
        assert_eq!(
            array(r"\begin{multlined}[5em] a \end{multlined}").min_width,
            Some(Length::font(5.0))
        );
        assert!(matches!(
            parse(r"\begin{multlined}[wide] a \end{multlined}"),
            Err(Error::Parse { message, .. }) if message == r"Width for \begin{multlined} must be a dimension"
        ));
        // crampedsubarray: subarray's, its cells cramped.
        let c = array(r"\begin{crampedsubarray}{c} a \end{crampedsubarray}");
        assert!(matches!(&c.rows[0][0], Node::Cramped { level: None, .. }));
        assert_eq!(
            row(r"\crampedsubstack{a}"),
            row(r"\begin{crampedsubarray}{c}a\end{crampedsubarray}")
        );
    }

    #[test]
    fn reads_paired_delimiters() {
        let defs = all_packages();
        let p = |src: &str| {
            parse_with(src, &defs).map(|n| match n {
                Node::Row(items) => items,
                other => vec![other],
            })
        };
        p(r"\DeclarePairedDelimiter{\abs}{\lvert}{\rvert}").unwrap();
        p(r"\DeclarePairedDelimiterX{\inner}[2]{\langle}{\rangle}{#1,\delimsize\vert #2}").unwrap();
        p(r"\DeclarePairedDelimiterXPP{\Prob}[1]{\mathbb{P}}{[}{]}{_0}{#1}").unwrap();
        let same = |a: &str, b: &str| assert_eq!(p(a).unwrap(), p(b).unwrap(), "{a}");
        // As mathtools' wrappers: in place, a size by \bigl and \bigr,
        // starred \left and \right in a \mathclose.
        same(r"\abs{x+y}", r"\mathopen{\lvert}x+y\mathclose{\rvert}");
        same(
            r"\abs[\big]{x}",
            r"\mathopen{\bigl\lvert}x\mathclose{\bigr\rvert}",
        );
        same(
            r"\abs*{x}",
            r"\mathopen{}\mathclose{\left\lvert x\right\rvert}",
        );
        // \delimsize: nothing, the size, or \middle.
        same(
            r"\inner{a}{b}",
            r"\mathopen{\langle}a,\vert b\mathclose{\rangle}",
        );
        same(
            r"\inner[\Big]{a}{b}",
            r"\mathopen{\Bigl\langle}a,\Big\vert b\mathclose{\Bigr\rangle}",
        );
        same(
            r"\inner*{a}{b}",
            r"\mathopen{}\mathclose{\left\langle a,\middle\vert b\right\rangle}",
        );
        // As mathtools sets it for each delimiter's body: one in an
        // argument is the delimiter's around it, one in a nested
        // delimiter's argument that delimiter's.
        p(r"\DeclarePairedDelimiterX{\given}[1]{(}{)}{#1}").unwrap();
        same(
            r"\abs*{a\delimsize|b}",
            r"\mathopen{}\mathclose{\left\lvert a\middle|b\right\rvert}",
        );
        same(
            r"\abs{\given*{a\delimsize|b}}",
            r"\mathopen{\lvert}\given*{a\delimsize|b}\mathclose{\rvert}",
        );
        same(
            r"\abs{\given[\big]{a\delimsize|b}c\delimsize|d}",
            r"\mathopen{\lvert}\given[\big]{a\delimsize|b}c|d\mathclose{\rvert}",
        );
        same(r"\Prob{A}", r"\mathbb{P}\mathopen{[}A\mathclose{]}_0");
        // Scripts go on the closing atom; an argument is a group.
        same(r"\abs{x}^2", r"\mathopen{\lvert}x\mathclose{\rvert}^2");
        same(
            r"\frac{\abs{x}}{2}",
            r"\frac{\mathopen{\lvert}x\mathclose{\rvert}}{2}",
        );
        // MathJax's errors.
        let err = |src: &str| match p(src) {
            Err(Error::Parse { message, .. }) => message,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            err(r"\DeclarePairedDelimiter{\abs}{|}{|}"),
            r"Command \abs already defined"
        );
        assert_eq!(
            err(r"\DeclarePairedDelimiter{\frac}{|}{|}"),
            r"Command \frac already defined"
        );
        assert_eq!(
            err(r"\DeclarePairedDelimiter{\a b}{|}{|}"),
            r"Illegal control sequence name for \DeclarePairedDelimiter"
        );
        assert_eq!(
            err(r"\DeclarePairedDelimiterX{\nn}[x]{|}{|}{#1}"),
            r"Illegal number of parameters specified in \DeclarePairedDelimiterX"
        );
        // A delimiter that uses itself stops, as MathJax's macros do.
        p(r"\DeclarePairedDelimiterX{\loop}[1]{(}{)}{\loop{#1}}").unwrap();
        // It grows what is left to read past MathJax's buffer first.
        assert_eq!(
            err(r"\loop{x}"),
            "MathJax internal buffer size exceeded; is there a recursive macro call?"
        );
        // One that does not grow it stops at the count of substitutions.
        p(r"\DeclarePairedDelimiterXPP{\spin}[0]{}{.}{.}{\spin}{}").unwrap();
        assert_eq!(
            err(r"\spin"),
            "MathJax maximum macro substitution count exceeded; is here a recursive macro call?"
        );
        // Defined for text math too.
        assert!(p(r"\text{and $\abs{x}$}").is_ok());
        // Nesting is fine, as deep as nesting goes: as in MathJax, only the
        // count of substitutions bounds them, not how deep they are.
        let nested = (0..100).fold("x".to_string(), |s, _| format!(r"\abs*{{{s}}}"));
        assert!(p(&nested).is_ok(), "{:?}", p(&nested));
        // A delimiter that uses itself through text math, an argument parsed
        // on its own, or a group of its expansion goes a level deeper each
        // time, and stops where nesting does (MathJax parses text math and
        // a box's content with parsers of their own, each with a count of
        // its own: it would recurse without end).
        let too_deep = "formula nested too deeply (more than 800 levels)";
        p(r"\DeclarePairedDelimiterX{\viatext}[0]{(}{)}{\text{$\viatext$}}").unwrap();
        assert_eq!(err(r"\viatext"), too_deep);
        p(r"\DeclarePairedDelimiterX{\viafrac}[0]{(}{)}{\splitfrac{\viafrac}{x}}").unwrap();
        assert_eq!(err(r"\viafrac"), too_deep);
        p(r"\DeclarePairedDelimiterX{\viabox}[0]{(}{)}{\boxed{\viabox}}").unwrap();
        assert_eq!(err(r"\viabox"), too_deep);
        // One that grows what is left to read stops at the buffer.
        p(r"\DeclarePairedDelimiterX{\viaenv}[0]{(}{)}{\begin{matrix}\viaenv\end{matrix}}")
            .unwrap();
        assert!(err(r"\viaenv").starts_with("MathJax internal buffer size exceeded"));
        // Substitutions are counted in all the formula's parsers, so one
        // that doubles at each level stops at the count, not in time
        // exponential in the depth.
        p(r"\DeclarePairedDelimiterX{\twice}[1]{(}{)}{#1#1}").unwrap();
        let doubled = (0..13).fold("x".to_string(), |s, _| format!(r"\twice{{{s}}}"));
        assert_eq!(
            err(&doubled),
            "MathJax maximum macro substitution count exceeded; is here a recursive macro call?"
        );
        // Groups nested in an argument are fine.
        let groups = (0..12).fold("x".to_string(), |s, _| format!(r"\frac{{{s}}}{{y}}"));
        assert!(p(&format!(r"\abs{{{groups}}}")).is_ok());
        // Its expansion is read with what follows as one input, so an `&`
        // in it ends a cell, as a macro's does.
        p(r"\DeclarePairedDelimiterX{\both}[2]{.}{.}{#1&#2}").unwrap();
        same(
            r"\begin{matrix}\both{a}{b}\end{matrix}",
            r"\begin{matrix}a&b\end{matrix}",
        );
        // An error is at its offset in the source as given: past an
        // expansion, or at the use whose expansion holds it.
        let offset = |src: &str| match p(src) {
            Err(Error::Parse { offset, .. }) => offset,
            other => panic!("{other:?}"),
        };
        assert_eq!(offset(r"\abs{x}}"), 7);
        assert_eq!(offset(r"y\abs{x^^}"), 1);
        // An argument keeps its tokens: a control word stays one before a
        // letter of the body.
        p(r"\DeclarePairedDelimiterX{\after}[1]{(}{)}{#1x}").unwrap();
        same(r"\after{\alpha}", r"\mathopen{(}\alpha x\mathclose{)}");
        // In place in a \left ... \right, a \middle in it is theirs.
        same(
            r"\left(\abs{x\middle|y}\right)",
            r"\left(\mathopen{\lvert}x\middle|y\mathclose{\rvert}\right)",
        );
        assert!(p(r"\abs{x\middle|y}").is_err());
        // `\#` is a character, not a parameter.
        p(r"\DeclarePairedDelimiterX{\hashy}[1]{(}{)}{\#1+#1}").unwrap();
        same(r"\hashy{x}", r"\mathopen{(}\#1+x\mathclose{)}");
        // In place, the equation's \label, \tag and \notag in an argument
        // are the equation's.
        let eq = |src: &str| match parse_with(src, &defs).unwrap() {
            Node::Equations(eq) => eq.tags[0].clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            eq(r"\begin{equation}\abs{x\label{inabs}}\end{equation}")
                .label
                .as_deref(),
            Some("inabs")
        );
        assert!(eq(r"\begin{equation}\abs{x\notag}\end{equation}").no_tag);
        assert_eq!(
            eq(r"\begin{equation}\abs{x\tag{A}}\end{equation}").tag,
            Some((Text::plain("A"), false))
        );
        p(r"\DeclarePairedDelimiterX{\front}[1]{(}{)}{\alpha#1}").unwrap();
        same(r"\front{x}", r"\mathopen{(}\alpha x\mathclose{)}");
        // So is one before an empty argument, or several.
        p(r"\DeclarePairedDelimiterX{\twoargs}[2]{(}{)}{\alpha#1#2x}").unwrap();
        same(r"\twoargs{}{}", r"\mathopen{(}\alpha x\mathclose{)}");
        // In place, a font switch outlasts the expansion, as in TeX.
        same(
            r"\abs{\bf x}y",
            r"\mathopen{\lvert}\bf x\mathclose{\rvert}y",
        );
        same(
            r"{\abs{\bf x}y}z",
            r"{\mathopen{\lvert}\bf x\mathclose{\rvert}y}z",
        );
        // At most nine arguments, as in TeX.
        assert_eq!(
            err(r"\DeclarePairedDelimiterX{\many}[999999999999999999999999999999]{(}{)}{#1}"),
            r"Illegal number of parameters specified in \DeclarePairedDelimiterX"
        );
        assert_eq!(
            err(r"\DeclarePairedDelimiterX{\ten}[10]{(}{)}{#1}"),
            r"Illegal number of parameters specified in \DeclarePairedDelimiterX"
        );
    }

    #[test]
    fn reads_prescript_adjustlimits_and_tag_forms() {
        // A form with math, in effect: its math is set with the form in
        // effect too, which is not set again in it.
        let defs = all_packages();
        for src in [
            r"\newtagform{f}{$x$}{]}\usetagform{f}x",
            r"x\tag{1}",
            r"\begin{align}a\\b\end{align}",
            r"\text{$\eqref{a}$}",
        ] {
            assert!(parse_with(src, &defs).is_ok(), "{src}");
        }
        // Its math parsed, as written in its source.
        let left = tag_form_in_effect(&defs).left;
        assert_eq!(left.source, "$x$");
        assert!(matches!(&left.parts[..], [TextPiece::Math(_)]), "{left:?}");
        // \prescript: \mathop{}, then the scripts on an \mathopen as tall
        // as the argument, then the argument, in place.
        let items = row(r"x\prescript{14}{2}{C}");
        assert!(matches!(
            items[1],
            Node::Operator {
                limits: Limits::Never,
                ..
            }
        ));
        assert!(matches!(&items[2], Node::PreScripts(_)));
        assert_eq!(items[2].class(), Some(AtomClass::Open));
        assert_eq!(items.len(), 4);
        // Each part once: nested ones grow the tree in step with the input.
        let nested = (0..20).fold("x".to_string(), |s, i| match i % 3 {
            0 => format!(r"\prescript{{}}{{}}{{{s}}}"),
            1 => format!(r"\prescript{{{s}}}{{a}}{{y}}"),
            _ => format!(r"\prescript{{a}}{{{s}}}{{y}}"),
        });
        assert!(format!("{:?}", parse(&nested).unwrap()).len() < 20_000);
        // \adjustlimits needs its subscripts.
        assert!(matches!(
            &row(r"\adjustlimits\lim_{n}\max_{p}")[0],
            Node::AdjustLimits(_)
        ));
        assert!(parse(r"\adjustlimits\lim^{n}\max_{p}").is_err());
        // Tag forms last beyond the formula; \usetagform{} goes back.
        let defs = all_packages();
        let form = |src: &str| match parse_with(src, &defs).unwrap() {
            Node::Equations(eq) => eq.tag_forms[0].clone(),
            other => panic!("{other:?}"),
        };
        parse_with(r"\newtagform{brackets}[\textbf]{[}{]}", &defs).unwrap();
        assert_eq!(form(r"\begin{equation}x\end{equation}"), TagForm::default());
        parse_with(r"\usetagform{brackets}", &defs).unwrap();
        let brackets = form(r"\begin{equation}x\end{equation}");
        assert_eq!(brackets.apply("3"), "[3]");
        assert_eq!(brackets.variant(), Some(Variant::Bold));
        assert!(matches!(&parse_with(r"\eqref{a}", &defs).unwrap(),
            Node::Row(items) if matches!(&items[0], Node::Ref { eq: Some(f), .. } if **f == brackets)));
        parse_with(r"\usetagform{}", &defs).unwrap();
        assert_eq!(form(r"\begin{equation}x\end{equation}"), TagForm::default());
        let err = |src: &str| match parse_with(src, &defs) {
            Err(Error::Parse { message, .. }) => message,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            err(r"\newtagform{brackets}{(}{)}"),
            "Duplicate tag form: brackets"
        );
        assert_eq!(
            err(r"\newtagform{default}{(}{)}"),
            "Duplicate tag form: default"
        );
        assert_eq!(
            err(r"\renewtagform{nope}{(}{)}"),
            "Undefined tag form: nope"
        );
        assert_eq!(err(r"\usetagform{nope}"), "Undefined tag form: nope");
        assert_eq!(err(r"\newtagform{}{(}{)}"), "Tag form name can't be empty");
        parse_with(r"\renewtagform{brackets}{<}{>}", &defs).unwrap();
        // Each row takes the form in effect as it ends.
        let defs2 = all_packages();
        parse_with(r"\newtagform{brackets}{[}{]}", &defs2).unwrap();
        let Node::Equations(eq) = parse_with(
            r"\begin{align}a&=b\\\usetagform{brackets}c&=d\end{align}",
            &defs2,
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!(eq.tag_forms[0].apply("1"), "(1)");
        assert_eq!(eq.tag_forms[1].apply("2"), "[2]");
        // A renewed default is the default.
        parse_with(r"\renewtagform{default}{[}{]}", &defs).unwrap();
        parse_with(r"\usetagform{default}", &defs).unwrap();
        assert_eq!(form(r"\begin{equation}x\end{equation}").apply("1"), "[1]");
        // Text math still parses with the default renewed.
        assert!(parse_with(r"\text{$x$}", &defs).is_ok());
    }
}
