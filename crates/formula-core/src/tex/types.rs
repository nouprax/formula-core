//! MathJax's `Types.ts` and `HandlerTypes.ts`: the kinds of handlers and
//! what parse methods take and give.

use std::borrow::Cow;

use crate::stack::Out;

use super::tex_parser::TexParser;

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
    /// parser to run (`deep!`): its result is the token's. (Boxed: a
    /// result is passed back through every handler, and most are small.)
    Deep(Box<Deep>),
}

/// A frame of a method's call, on the parser's stack of calls
/// ([`crate::stack::Calls::call_with`]): what the method returns goes to
/// `Out`.
pub(crate) type Frame<'p> = crate::stack::Frame<'p>;

/// A method's call that has yet to run: it runs with the parser that
/// parsed the token, on the parser's stack of calls (so that what it
/// parses, nested as deep as it may be, goes no deeper on the machine's
/// stack), and gives the token's result ([`Deep::run`]).
///
/// Parsing a token is not an `async fn`: the handlers look the token up
/// and call its method there and then, and only a method that parses
/// further gives a `Deep`, which goes back to where the token was read
/// (`TexParser::parse_all`, or an `async` method parsing a token itself),
/// which runs it. It holds what the handlers it went back through had
/// still to do once the method has returned: where they were in the
/// parse (`saveI`, `currentCS`), and what they do with its result.
pub(crate) struct Deep {
    call: Call,
    /// `currentCS` while it runs: a command's (`CommandMap`).
    pub(crate) cs: Option<String>,
    /// Whether the stack item it gives is pushed (an environment's).
    pub(crate) push: bool,
    /// `saveI` while it runs: as the parse that called it set it.
    save_i: usize,
    /// What the handler whose map gave it does with its result.
    then: Then,
    /// The token that handler parses, if not the one where the call goes
    /// back to (a command's name, `controlSequence`'s).
    token: Option<String>,
    /// Whether a command's parse gave it (`controlSequence`): the command
    /// is then handled, whatever the result.
    command: bool,
}

/// What a handler does with the result of a [`Deep`] call one of its maps
/// gave (`SubHandler.parse`).
pub(crate) enum Then {
    /// Nothing yet: no handler has had it.
    Open,
    /// A map's: a result that is not one goes on to the next map (a
    /// `FALLBACK` to the fallback), with the handlers of `kind`.
    Maps {
        handlers: std::rc::Rc<super::map_handler::SubHandlers>,
        kind: HandlerType,
        next: usize,
    },
    /// The fallback's: the token is handled by nothing (`false`).
    Fallback,
}

/// A macro's method as `deep!` makes it: its frame, given the macro's
/// name and arguments.
pub(crate) type MacroFrame =
    for<'p, 'a> fn(&'p mut TexParser<'a>, &'p str, &'p [Arg], Out<PResult>) -> Frame<'p>;

/// A method of a token as `deep!` makes it: its frame, given the token.
pub(crate) type StrFrame =
    for<'p, 'a> fn(&'p mut TexParser<'a>, &'p str, Out<PResult>) -> Frame<'p>;

/// An environment's method as `deep!` makes it: its frame, given its
/// `\begin` item and arguments.
pub(crate) type EnvFrame =
    for<'p, 'a> fn(&'p mut TexParser<'a>, Box<dyn StackItem>, &'p [Arg], Out<PResult>) -> Frame<'p>;

/// A [`Deep`] call: the method, as `deep!` makes it, and what it is given.
pub(crate) enum Call {
    Macro(MacroFrame, String, Vec<Arg>),
    Str(StrFrame, String),
    Env(EnvFrame, Box<dyn StackItem>, Vec<Arg>),
}

impl Deep {
    /// The call, made while `parser` parses its token.
    pub(crate) fn new(parser: &TexParser<'_>, call: Call) -> Self {
        Deep {
            call,
            cs: None,
            push: false,
            save_i: parser.save_i,
            then: Then::Open,
            token: None,
            command: false,
        }
    }

    /// Where a handler's map `index` gave it: unless a handler under it
    /// had it first, what this one does with its result.
    pub(crate) fn from_map(
        &mut self,
        handlers: &std::rc::Rc<super::map_handler::SubHandlers>,
        kind: HandlerType,
        index: usize,
    ) {
        if matches!(self.then, Then::Open) {
            self.then = Then::Maps {
                handlers: std::rc::Rc::clone(handlers),
                kind,
                next: index + 1,
            };
        }
    }

    /// Where a handler's fallback gave it.
    pub(crate) fn from_fallback(&mut self) {
        if matches!(self.then, Then::Open) {
            self.then = Then::Fallback;
        }
    }

    /// `controlSequence`'s: the parse of the command `name` gave it.
    pub(crate) fn from_command(&mut self, name: String) {
        if self.token.is_none() {
            self.token = Some(name);
        }
        self.command = true;
    }

    /// Runs the call with `parser`, then what the handlers it went back
    /// through had left to do, for the token `token` (where it went back
    /// to): the token's result.
    pub(crate) async fn run(self: Box<Self>, parser: &mut TexParser<'_>, token: &str) -> PResult {
        let mut deep = self;
        loop {
            let Deep {
                call,
                cs,
                push,
                save_i,
                then,
                token: own,
                command,
            } = *deep;
            let outer = std::mem::replace(&mut parser.save_i, save_i);
            let result = deep_result(
                parser,
                call,
                cs,
                push,
                then,
                own.as_deref().unwrap_or(token),
            )
            .await;
            parser.save_i = outer;
            let result = match result? {
                // A map after it, or the fallback, gave a call in turn,
                // for the same token.
                ParseResult::Deep(mut next) => {
                    if next.token.is_none() {
                        next.token = own;
                    }
                    next.command |= command;
                    deep = next;
                    continue;
                }
                result => result,
            };
            return Ok(if command {
                ParseResult::Done(true)
            } else {
                result
            });
        }
    }
}

/// The result of `call`, and what its handler does with it then (`then`,
/// for `token`).
async fn deep_result(
    parser: &mut TexParser<'_>,
    call: Call,
    cs: Option<String>,
    push: bool,
    then: Then,
    token: &str,
) -> PResult {
    let save = cs.map(|cs| std::mem::replace(&mut parser.current_cs, cs));
    let calls = parser.calls.clone();
    let result = match call {
        Call::Macro(method, name, args) => {
            calls
                .call_with(|out| method(parser, &name, &args, out))
                .await
        }
        Call::Str(method, token) => calls.call_with(|out| method(parser, &token, out)).await,
        Call::Env(method, begin, args) => {
            calls
                .call_with(|out| method(parser, begin, &args, out))
                .await
        }
    };
    if let Some(save) = save {
        parser.current_cs = save;
    }
    let result = match result? {
        ParseResult::Item(item) if push => {
            parser.push(item)?;
            ParseResult::Done(true)
        }
        result => result,
    };
    match then {
        Then::Maps {
            handlers,
            kind,
            next,
        } if !result.truthy() || matches!(result, ParseResult::Fallback) => {
            super::map_handler::handler(&handlers, kind)?.parse_from(
                parser,
                &handlers,
                kind,
                token,
                if matches!(result, ParseResult::Fallback) {
                    None
                } else {
                    Some(next)
                },
            )
        }
        Then::Fallback => Ok(ParseResult::Done(false)),
        _ => Ok(result),
    }
}

/// A table's entry for an `async fn` method: a method of the table's type
/// that gives the call for the parser to run ([`ParseResult::Deep`]).
/// `deep!(method)` for a macro's method (`fn(parser, name, args)`),
/// `deep!(str method)` for one given a token (`fn(parser, token)`), and
/// `deep!(env method)` for an environment's (`fn(parser, begin, args)`).
/// The method's frame (a function, not a closure, for its lifetimes)
/// holds its future, boxed once.
macro_rules! deep {
    (str $method:path) => {
        |parser: &mut $crate::tex::tex_parser::TexParser<'_>, token: &str| {
            fn frame<'p>(
                parser: &'p mut $crate::tex::tex_parser::TexParser<'_>,
                token: &'p str,
                out: $crate::stack::Out<$crate::tex::types::PResult>,
            ) -> $crate::tex::types::Frame<'p> {
                let calls = parser.calls.clone();
                calls.frame(|| async move { out.set($method(parser, token).await) })
            }
            Ok($crate::tex::types::ParseResult::Deep(Box::new(
                $crate::tex::types::Deep::new(
                    parser,
                    $crate::tex::types::Call::Str(frame, token.to_owned()),
                ),
            )))
        }
    };
    (env $method:path) => {
        |parser: &mut $crate::tex::tex_parser::TexParser<'_>,
         begin: Box<dyn $crate::tex::stack_item::StackItem>,
         args: &[$crate::tex::types::Arg]| {
            fn frame<'p>(
                parser: &'p mut $crate::tex::tex_parser::TexParser<'_>,
                begin: Box<dyn $crate::tex::stack_item::StackItem>,
                args: &'p [$crate::tex::types::Arg],
                out: $crate::stack::Out<$crate::tex::types::PResult>,
            ) -> $crate::tex::types::Frame<'p> {
                let calls = parser.calls.clone();
                calls.frame(|| async move { out.set($method(parser, begin, args).await) })
            }
            Ok($crate::tex::types::ParseResult::Deep(Box::new(
                $crate::tex::types::Deep::new(
                    parser,
                    $crate::tex::types::Call::Env(frame, begin, args.to_vec()),
                ),
            )))
        }
    };
    ($method:path) => {
        |parser: &mut $crate::tex::tex_parser::TexParser<'_>,
         name: &str,
         args: &[$crate::tex::types::Arg]| {
            fn frame<'p>(
                parser: &'p mut $crate::tex::tex_parser::TexParser<'_>,
                name: &'p str,
                args: &'p [$crate::tex::types::Arg],
                out: $crate::stack::Out<$crate::tex::types::PResult>,
            ) -> $crate::tex::types::Frame<'p> {
                let calls = parser.calls.clone();
                calls.frame(|| async move { out.set($method(parser, name, args).await) })
            }
            Ok($crate::tex::types::ParseResult::Deep(Box::new(
                $crate::tex::types::Deep::new(
                    parser,
                    $crate::tex::types::Call::Macro(frame, name.to_owned(), args.to_vec()),
                ),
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
