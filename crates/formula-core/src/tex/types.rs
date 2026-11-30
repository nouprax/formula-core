//! MathJax's `Types.ts` and `HandlerTypes.ts`: the kinds of handlers and
//! what parse methods take and give.

use std::borrow::Cow;
use std::future::Future;

use super::stack_item::StackItem;
use super::tex_error::TexError;

/// `HandlerType`: the four kinds of token a configuration handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum HandlerType {
    Delimiter,
    Macro,
    Character,
    Environment,
}

impl HandlerType {
    /// MathJax's name for the kind (`'delimiter'`, ...).
    pub(crate) fn name(self) -> &'static str {
        match self {
            HandlerType::Delimiter => "delimiter",
            HandlerType::Macro => "macro",
            HandlerType::Character => "character",
            HandlerType::Environment => "environment",
        }
    }
}

/// `Args`: an extra argument a token map gives a parse method
/// (`boolean | number | string | null`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Arg {
    Null,
    Bool(bool),
    Num(f64),
    Str(Cow<'static, str>),
}

impl Arg {
    /// The argument as a string, or `None` for any other kind.
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Arg::Str(s) => Some(s),
            _ => None,
        }
    }

    /// The argument as a number: a number, or a string of one (as
    /// JavaScript compares a string with a number).
    pub(crate) fn as_num(&self) -> Option<f64> {
        match self {
            Arg::Num(n) => Some(*n),
            Arg::Str(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    /// JavaScript's truthiness, which MathJax's methods test their
    /// arguments with.
    pub(crate) fn truthy(&self) -> bool {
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
pub(crate) enum ParseResult {
    /// `true` (and `void`, which `parseResult` turns into `true`): the
    /// token was handled. `false`: it was not, and the next map is tried.
    Done(bool),
    /// `SubHandler.FALLBACK`: stop looking and use the fallback.
    Fallback,
    /// A stack item, which the environment handler pushes.
    Item(Box<dyn StackItem>),
    /// A method that parses arguments in parsers of their own (an `async
    /// fn`, see [`crate::stack`]), given what it was given, for the
    /// parser to run (`deep!`): its result is the token's.
    Deep(Deep),
}

/// A method's call that has yet to run: it runs with the parser that
/// parsed the token, and gives the token's result.
pub(crate) type Deep = Box<
    dyn for<'p, 'a> FnOnce(
        &'p mut super::tex_parser::TexParser<'a>,
    ) -> std::pin::Pin<Box<dyn Future<Output = PResult> + 'p>>,
>;

/// A table's entry for an `async fn` method: a method of the table's type
/// that gives the call for the parser to run ([`ParseResult::Deep`]).
/// `deep!(method)` for a macro's method (`fn(parser, name, args)`),
/// `deep!(str method)` for one given a token (`fn(parser, token)`),
/// `deep!(char method)` for one given a character map's token, and
/// `deep!(env method)` for an environment's (`fn(parser, begin, args)`).
macro_rules! deep {
    (str $method:path) => {
        |_: &mut $crate::tex::tex_parser::TexParser<'_>, token: &str| {
            let token = token.to_owned();
            Ok($crate::tex::types::ParseResult::Deep(Box::new(
                move |parser| Box::pin(async move { $method(parser, &token).await }),
            )))
        }
    };
    (char $method:path) => {
        |_: &mut $crate::tex::tex_parser::TexParser<'_>, token: &$crate::tex::token::Token| {
            let token = token.clone();
            Ok($crate::tex::types::ParseResult::Deep(Box::new(
                move |parser| Box::pin(async move { $method(parser, &token).await }),
            )))
        }
    };
    (env $method:path) => {
        |_: &mut $crate::tex::tex_parser::TexParser<'_>,
         begin: Box<dyn $crate::tex::stack_item::StackItem>,
         args: &[$crate::tex::types::Arg]| {
            let args = args.to_vec();
            Ok($crate::tex::types::ParseResult::Deep(Box::new(
                move |parser| Box::pin(async move { $method(parser, begin, &args).await }),
            )))
        }
    };
    ($method:path) => {
        |_: &mut $crate::tex::tex_parser::TexParser<'_>,
         name: &str,
         args: &[$crate::tex::types::Arg]| {
            let (name, args) = (name.to_owned(), args.to_vec());
            Ok($crate::tex::types::ParseResult::Deep(Box::new(
                move |parser| Box::pin(async move { $method(parser, &name, &args).await }),
            )))
        }
    };
}
pub(crate) use deep;

impl ParseResult {
    /// JavaScript's truthiness of the result, as `SubHandler.parse` tests it.
    pub(crate) fn truthy(&self) -> bool {
        !matches!(self, ParseResult::Done(false))
    }
}

impl std::fmt::Debug for ParseResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseResult::Done(b) => write!(f, "Done({b})"),
            ParseResult::Fallback => write!(f, "Fallback"),
            ParseResult::Item(item) => write!(f, "Item({})", item.kind()),
            ParseResult::Deep(_) => write!(f, "Deep"),
        }
    }
}

/// The result of a parse method.
pub(crate) type PResult = Result<ParseResult, TexError>;

/// `parseResult`: a method that returns nothing has handled its token.
pub(crate) const DONE: PResult = Ok(ParseResult::Done(true));
