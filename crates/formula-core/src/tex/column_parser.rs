//! MathJax's `ColumnParser.ts`: reads an array's preamble (`{l|c@{.}r}`).
//!
//! MathJax adds `\hspace` material to cells next to rules and `@{}` or
//! `!{}` columns (`addRule`, `addAt`, `addBang`), to make up for the
//! `\arraycolsep` MathML's tables lack. The AST has TeX's own column
//! spaces (see [`crate::tex::base::items`]), so none is added here.

use std::cell::RefCell;
use std::collections::HashMap;

use super::parse_util;
use super::source::Source;
use super::tex_error::TexError;
use super::tex_parser::TexParser;
use super::unit_util;

/// `ColumnState`: what the preamble says, column by column (`j`), as it is
/// read (`template` from `i` on).
#[derive(Debug, Default, Clone)]
pub(crate) struct ColumnState {
    pub template: String,
    pub i: usize,
    /// The current column specifier, for error messages.
    pub c: String,
    pub j: usize,
    /// `calign`: `left`, `center`, `right`.
    pub calign: Vec<String>,
    /// `cwidth`: the widths of `p`, `m`, `b`, `w` columns.
    pub cwidth: Vec<String>,
    /// `cspace`: the space before each column (`"0"` around `@{}`).
    pub cspace: Vec<String>,
    /// `clines`: the rule before each column (`solid`, `dashed`), and after
    /// the last.
    pub clines: Vec<String>,
    /// `cstart`, `cend`: the `>{...}` and `<{...}` material of each column.
    pub cstart: Vec<String>,
    pub cend: Vec<String>,
    /// `cextra`: the columns `@{}` and `!{}` make.
    pub cextra: Vec<bool>,
    /// `ralign`: a paragraph column's vertical alignment, width and
    /// alignment.
    pub ralign: Vec<Option<(String, String, String)>>,
    /// array.sty's `w` and `W` columns: math in a box of the width (MathJax
    /// sets them as text, as it sets `p` columns).
    pub cfixed: Vec<bool>,
}

/// A column specifier defined by `\newcolumntype`: its replacement and
/// number of arguments.
#[derive(Debug, Clone)]
pub(crate) struct MacroColumn {
    pub macro_text: String,
    pub n: usize,
}

/// `ColumnParser`. Its `columnHandler` table is MathJax's; the column types
/// `\newcolumntype` defines are kept beside it.
#[derive(Debug, Default)]
pub(crate) struct ColumnParser {
    pub defined: RefCell<HashMap<char, MacroColumn>>,
}

/// `MAXCOLUMNS`.
const MAX_COLUMNS: usize = 10000;
/// The longest a preamble may grow to as `*{n}{cols}` expands.
const MAX_TEMPLATE: usize = 1 << 20;

fn set<T: Default + Clone>(v: &mut Vec<T>, j: usize, value: T) {
    if v.len() <= j {
        v.resize(j + 1, T::default());
    }
    v[j] = value;
}

fn get(v: &[String], j: usize) -> &str {
    v.get(j).map_or("", String::as_str)
}

impl ColumnParser {
    /// `process(parser, template, array)`: the state the preamble gives,
    /// starting from what the array already has in `state` (`cstart`,
    /// `cend`, `ralign`, `cextra`).
    pub(crate) fn process(
        &self,
        parser: &TexParser<'_>,
        template: &str,
        mut state: ColumnState,
    ) -> Result<ColumnState, TexError> {
        state.template = template.to_string();
        state.i = 0;
        state.j = 0;
        if template.starts_with('{') && template.ends_with('}') {
            let braced = self.get_braces(&mut state)?;
            if braced.len() == template.len() - 2 {
                state.template = braced;
            }
            state.i = 0;
        }
        let mut n = 0;
        while state.i < state.template.len() {
            n += 1;
            if n > MAX_COLUMNS {
                return Err(TexError::new(
                    "MaxColumns",
                    "Too many column specifiers (perhaps looping column definitions?)",
                    &[],
                ));
            }
            let c = state.template[state.i..].chars().next().expect("in range");
            state.c = c.to_string();
            state.i += c.len_utf8();
            self.process_column(parser, &mut state, c)?;
        }
        Ok(state)
    }

    /// `processColumn`.
    fn process_column(
        &self,
        parser: &TexParser<'_>,
        state: &mut ColumnState,
        c: char,
    ) -> Result<(), TexError> {
        // A column type `\newcolumntype` defined, built-in ones too: MathJax
        // puts its handler in `columnHandler` in place of the built-in one.
        let defined = self.defined.borrow().get(&c).cloned();
        if let Some(m) = defined {
            return self.macro_column(parser, state, &m.macro_text, m.n);
        }
        let j = state.j;
        match c {
            'l' => self.align(state, "left"),
            'c' => self.align(state, "center"),
            'r' => self.align(state, "right"),
            'p' => self.get_column(state, "top", "left")?,
            'm' => self.get_column(state, "middle", "left")?,
            'b' => self.get_column(state, "bottom", "left")?,
            'w' | 'W' => {
                set(&mut state.cfixed, j, true);
                self.get_column(state, "top", "")?
            }
            '|' => self.add_rule(state, "solid"),
            ':' => self.add_rule(state, "dashed"),
            '>' => {
                let braces = self.get_braces(state)?;
                let old = get(&state.cstart, j).to_string();
                set(&mut state.cstart, j, braces + &old);
            }
            '<' => {
                let braces = self.get_braces(state)?;
                let k = j.saturating_sub(1);
                let old = get(&state.cend, k).to_string();
                set(&mut state.cend, k, braces + &old);
            }
            '@' => {
                let braces = self.get_braces(state)?;
                self.add_at(state, &braces);
            }
            '!' => {
                let braces = self.get_braces(state)?;
                self.add_bang(state, &braces);
            }
            '*' => self.repeat(state)?,
            '{' => {
                state.i -= 1;
                let braces = self.get_braces(state)?;
                let mut chars = braces.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => self.process_column(parser, state, c)?,
                    _ => {
                        return Err(TexError::new(
                            "BadPreamToken",
                            "Illegal pream-token (%1)",
                            &[&braces],
                        ));
                    }
                }
            }
            'P' => self.macro_column(parser, state, ">{$}p{#1}<{$}", 1)?,
            'M' => self.macro_column(parser, state, ">{$}m{#1}<{$}", 1)?,
            'B' => self.macro_column(parser, state, ">{$}b{#1}<{$}", 1)?,
            ' ' | '\n' => {}
            c => {
                return Err(TexError::new(
                    "BadPreamToken",
                    "Illegal pream-token (%1)",
                    &[&c.to_string()],
                ));
            }
        }
        Ok(())
    }

    fn align(&self, state: &mut ColumnState, align: &str) {
        set(&mut state.calign, state.j, align.to_string());
        state.j += 1;
    }

    /// `getColumn`.
    fn get_column(
        &self,
        state: &mut ColumnState,
        ralign: &str,
        calign: &str,
    ) -> Result<(), TexError> {
        let calign = if calign.is_empty() {
            self.get_align(state)?
        } else {
            calign.to_string()
        };
        let width = self.get_dimen(state)?;
        let j = state.j;
        set(&mut state.calign, j, calign.clone());
        set(&mut state.cwidth, j, width.clone());
        set(
            &mut state.ralign,
            j,
            Some((ralign.to_string(), width, calign)),
        );
        state.j += 1;
        Ok(())
    }

    /// `getDimen`.
    fn get_dimen(&self, state: &mut ColumnState) -> Result<String, TexError> {
        let dim = self.get_braces(state)?;
        if unit_util::match_dimen(&dim, false).is_none() {
            return Err(TexError::new(
                "MissingColumnDimOrUnits",
                "Missing dimension or its units for %1 column declaration",
                &[&state.c],
            ));
        }
        Ok(dim)
    }

    /// `getAlign`.
    fn get_align(&self, state: &mut ColumnState) -> Result<String, TexError> {
        let align = self.get_braces(state)?;
        Ok(match align.to_lowercase().as_str() {
            "l" => "left",
            "c" => "center",
            "r" => "right",
            _ => "",
        }
        .to_string())
    }

    /// `getBraces`: the next argument of the template, a group's contents
    /// or one character.
    pub(crate) fn get_braces(&self, state: &mut ColumnState) -> Result<String, TexError> {
        // Spaces, a line break and tabs too, as TeX reads them (MathJax
        // skips the space character only).
        while state.template[state.i..].starts_with(|c: char| c.is_ascii_whitespace()) {
            state.i += 1;
        }
        if state.i >= state.template.len() {
            return Err(TexError::new(
                "MissingArgForColumn",
                "Missing argument for %1 column declaration",
                &[&state.c],
            ));
        }
        if !state.template[state.i..].starts_with('{') {
            let c = state.template[state.i..].chars().next().expect("in range");
            state.i += c.len_utf8();
            return Ok(c.to_string());
        }
        state.i += 1;
        let i = state.i;
        let mut braces = 1;
        let mut chars = state.template[i..].char_indices();
        while let Some((k, c)) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '{' => braces += 1,
                '}' => {
                    braces -= 1;
                    if braces == 0 {
                        state.i = i + k + 1;
                        return Ok(state.template[i..i + k].to_string());
                    }
                }
                _ => {}
            }
        }
        state.i = state.template.len();
        Err(TexError::new(
            "MissingCloseBrace",
            "Missing close brace",
            &[],
        ))
    }

    /// `macroColumn`: a column type defined by a macro, its arguments
    /// substituted into the template in its place.
    fn macro_column(
        &self,
        parser: &TexParser<'_>,
        state: &mut ColumnState,
        macro_text: &str,
        n: usize,
    ) -> Result<(), TexError> {
        let mut args = Vec::new();
        for _ in 0..n {
            args.push(Source::synthetic(
                &self.get_braces(state)?,
                parser.call_span(),
            ));
        }
        let text = parse_util::substitute_args(
            parser,
            &args,
            &Source::synthetic(macro_text, parser.call_span()),
        )?;
        state.template = format!("{}{}", text.as_str(), &state.template[state.i..]);
        state.i = 0;
        Ok(())
    }

    /// `addRule`. Rules side by side (`||`) are in one gap, as array.sty
    /// sets them, `\doublerulesep` apart (MathJax puts a column of `\,`
    /// between them).
    fn add_rule(&self, state: &mut ColumnState, rule: &str) {
        let j = state.j;
        let rules = match get(&state.clines, j) {
            "" => rule.to_string(),
            before => format!("{before} {rule}"),
        };
        set(&mut state.clines, j, rules);
    }

    /// `addAt`: `@{...}`, a column of its own with no space around it.
    fn add_at(&self, state: &mut ColumnState, macro_text: &str) {
        let j = state.j;
        set(&mut state.cextra, j, true);
        set(&mut state.calign, j, "center".to_string());
        set(&mut state.cstart, j, macro_text.to_string());
        set(&mut state.cspace, j, "0".to_string());
        state.j += 1;
        set(&mut state.cspace, state.j, "0".to_string());
    }

    /// `addBang`: `!{...}`, a column of its own with the usual space
    /// around it.
    fn add_bang(&self, state: &mut ColumnState, macro_text: &str) {
        let j = state.j;
        set(&mut state.cextra, j, true);
        set(&mut state.calign, j, "center".to_string());
        set(&mut state.cstart, j, macro_text.to_string());
        if get(&state.cspace, j).is_empty() {
            set(&mut state.cspace, j, ".5em".to_string());
        }
        state.j += 1;
        set(&mut state.cspace, state.j, ".5em".to_string());
    }

    /// `repeat`: `*{n}{cols}`.
    fn repeat(&self, state: &mut ColumnState) -> Result<(), TexError> {
        let num = self.get_braces(state)?;
        let cols = self.get_braces(state)?;
        // `parseInt`: a number JavaScript holds exactly (not past 2^53).
        let n: usize = match num.parse::<u64>() {
            Ok(n) if n.to_string() == num && n <= 1 << 53 => n as usize,
            _ => {
                return Err(TexError::new(
                    "ColArgNotNum",
                    "First argument to %1 column specifier must be a number",
                    &["*"],
                ));
            }
        };
        // More copies than there may be specifiers, or a template too long
        // to go through: the error the loop would come to.
        let too_many = || {
            TexError::new(
                "MaxColumns",
                "Too many column specifiers (perhaps looping column definitions?)",
                &[],
            )
        };
        if !cols.is_empty() && n > MAX_COLUMNS {
            return Err(too_many());
        }
        let rest = &state.template[state.i..];
        if cols.len().saturating_mul(n).saturating_add(rest.len()) > MAX_TEMPLATE {
            return Err(too_many());
        }
        state.template = cols.repeat(n) + rest;
        state.i = 0;
        Ok(())
    }
}
