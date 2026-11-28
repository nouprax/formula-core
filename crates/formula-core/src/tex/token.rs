//! MathJax's `Token.ts`: what character and macro maps hold.

use std::borrow::Cow;

use super::token_map::MacroMethod;
use super::types::Arg;

/// `Attributes`: the attributes a character map gives a token, by name
/// (`texClass`, `mathvariant`, `stretchy`, ...).
pub(crate) type Attributes = &'static [(&'static str, Arg)];

/// `Token`: a character map's entry, the character `token` stands for and
/// its attributes. A `None` character marks a name that is known but
/// stands for nothing (MathJax's `null`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Token {
    pub token: Cow<'static, str>,
    pub char: Option<Cow<'static, str>>,
    pub attributes: Option<Attributes>,
}

impl Token {
    pub(crate) fn new(
        token: impl Into<Cow<'static, str>>,
        char: Option<Cow<'static, str>>,
        attributes: Option<Attributes>,
    ) -> Self {
        Token {
            token: token.into(),
            char,
            attributes,
        }
    }
}

/// `Macro`: a macro map's entry, the method that parses `token` and the
/// arguments it is given.
#[derive(Clone)]
pub(crate) struct Macro<F = MacroMethod> {
    pub token: Cow<'static, str>,
    pub func: F,
    pub args: Cow<'static, [Arg]>,
}

impl<F> Macro<F> {
    pub(crate) fn new(
        token: impl Into<Cow<'static, str>>,
        func: F,
        args: impl Into<Cow<'static, [Arg]>>,
    ) -> Self {
        Macro {
            token: token.into(),
            func,
            args: args.into(),
        }
    }
}

impl<F> std::fmt::Debug for Macro<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Macro")
            .field("token", &self.token)
            .field("args", &self.args)
            .finish()
    }
}
