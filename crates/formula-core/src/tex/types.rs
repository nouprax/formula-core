//! MathJax's `Types.ts` and `HandlerTypes.ts`: the kinds of handlers and
//! what parse methods take and give.

use std::borrow::Cow;

use super::stack_item::StackItem;
use super::tex_error::TexError;

/// `HandlerType`: the four kinds of token a configuration handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HandlerType {
    Delimiter,
    Macro,
    Character,
    Environment,
}

impl HandlerType {
    /// MathJax's name for the kind (`'delimiter'`, ...).
    pub fn name(self) -> &'static str {
        match self {
            HandlerType::Delimiter => "delimiter",
            HandlerType::Macro => "macro",
            HandlerType::Character => "character",
            HandlerType::Environment => "environment",
        }
    }

    pub const ALL: [HandlerType; 4] = [
        HandlerType::Delimiter,
        HandlerType::Macro,
        HandlerType::Character,
        HandlerType::Environment,
    ];
}

/// `Args`: an extra argument a token map gives a parse method
/// (`boolean | number | string | null`).
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Null,
    Bool(bool),
    Num(f64),
    Str(Cow<'static, str>),
}

impl Arg {
    /// The argument as a string, or `None` for any other kind.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Arg::Str(s) => Some(s),
            _ => None,
        }
    }

    /// The argument as a number: a number, or a string of one (as
    /// JavaScript compares a string with a number).
    pub fn as_num(&self) -> Option<f64> {
        match self {
            Arg::Num(n) => Some(*n),
            Arg::Str(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    /// JavaScript's truthiness, which MathJax's methods test their
    /// arguments with.
    pub fn truthy(&self) -> bool {
        match self {
            Arg::Null => false,
            Arg::Bool(b) => *b,
            Arg::Num(n) => *n != 0.0 && !n.is_nan(),
            Arg::Str(s) => !s.is_empty(),
        }
    }
}

impl From<&'static str> for Arg {
    fn from(s: &'static str) -> Self {
        Arg::Str(Cow::Borrowed(s))
    }
}

impl From<String> for Arg {
    fn from(s: String) -> Self {
        Arg::Str(Cow::Owned(s))
    }
}

impl From<bool> for Arg {
    fn from(b: bool) -> Self {
        Arg::Bool(b)
    }
}

impl From<f64> for Arg {
    fn from(n: f64) -> Self {
        Arg::Num(n)
    }
}

/// `ParseResult`: what a parse method gives back
/// (`void | boolean | StackItem | symbol`).
pub enum ParseResult {
    /// `true` (and `void`, which `parseResult` turns into `true`): the
    /// token was handled. `false`: it was not, and the next map is tried.
    Done(bool),
    /// `SubHandler.FALLBACK`: stop looking and use the fallback.
    Fallback,
    /// A stack item, which the environment handler pushes.
    Item(Box<dyn StackItem>),
}

impl ParseResult {
    /// JavaScript's truthiness of the result, as `SubHandler.parse` tests it.
    pub fn truthy(&self) -> bool {
        !matches!(self, ParseResult::Done(false))
    }
}

impl std::fmt::Debug for ParseResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseResult::Done(b) => write!(f, "Done({b})"),
            ParseResult::Fallback => write!(f, "Fallback"),
            ParseResult::Item(item) => write!(f, "Item({})", item.kind()),
        }
    }
}

/// The result of a parse method.
pub type PResult = Result<ParseResult, TexError>;

/// `parseResult`: a method that returns nothing has handled its token.
pub const DONE: PResult = Ok(ParseResult::Done(true));
