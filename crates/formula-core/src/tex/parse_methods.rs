//! MathJax's `ParseMethods.ts`: the parse methods of the base maps that
//! other packages use as well.

use crate::ast::Span;
use crate::ast::{AtomClass, Node, Operator};
use crate::symbols::{self, Kind};
use crate::tex::regexp::re;

use super::node_factory;
use super::tex_parser::TexParser;
use super::token::Token;
use super::token_map::EnvMethod;
use super::types::{Arg, DONE, HandlerType, PResult, ParseResult};

/// The environment in effect, copied.
fn env(parser: &TexParser<'_>) -> super::stack_item::EnvList {
    parser.stack.env().borrow().clone()
}

/// `variable`: a letter.
pub(crate) fn variable(parser: &mut TexParser<'_>, c: &str) -> PResult {
    let ch = c.chars().next().unwrap_or_default();
    let node = node_factory::typed_char(ch, &env(parser));
    parser.push_node(node)?;
    DONE
}

/// `digit`: a number, as `numberPattern` matches it. TeX sets each digit
/// (and the decimal point) as an Ord atom of its own, so the number is its
/// characters; `{,}` is a grouped comma.
pub(crate) fn digit(parser: &mut TexParser<'_>, _c: &str) -> PResult {
    let start = parser.i - 1;
    let rest = &parser.string()[start..];
    let Some(n) = number_pattern(rest) else {
        return Ok(ParseResult::Done(false));
    };
    let text = rest[..n].to_string();
    parser.i = start + n;
    let env = env(parser);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            // `{,}`: the comma in a group (an Ord).
            let comma = chars.next().unwrap_or(',');
            chars.next();
            parser.push_node(node_factory::ord_atom(vec![node_factory::typed_char(
                comma, &env,
            )]))?;
        } else {
            parser.push_node(node_factory::typed_char(c, &env))?;
        }
    }
    DONE
}

/// base's `numberPattern`,
/// `/^(?:[0-9]+(?:\{,\}[0-9]{3})*(?:\.[0-9]*)?|\.[0-9]+)/`: the length of
/// the number at the start of `s`.
pub(crate) fn number_pattern(s: &str) -> Option<usize> {
    re!(r"^(?:[0-9]+(?:\{,\}[0-9]{3})*(?:\.[0-9]*)?|\.[0-9]+)").end(s)
}

/// `controlSequence`: a control sequence, by its name.
pub(crate) fn control_sequence(parser: &mut TexParser<'_>, _c: &str) -> PResult {
    let name = parser.get_cs();
    // The macro's method may parse arguments in parsers of their own
    // ([`ParseResult::Deep`]).
    Ok(ParseResult::Deep(Box::new(move |parser| {
        Box::pin(async move {
            // Handled, by a map or the fallback (MathJax's returns nothing).
            parser.parse(HandlerType::Macro, &name).await?;
            Ok(ParseResult::Done(true))
        })
    })))
}

/// A map's character as a `char`.
fn char_of(token: &Token) -> char {
    token
        .char
        .as_deref()
        .and_then(|c| c.chars().next())
        .unwrap_or_default()
}

/// A symbol command's class and kind: TeX's (the generated table), or
/// `class` and fixed if TeX does not define it.
fn tex_symbol(token: &Token, class: AtomClass) -> (char, AtomClass, Kind) {
    symbols::symbol_command(&token.token).unwrap_or((char_of(token), class, Kind::Fixed))
}

/// `lcGreek`: lowercase Greek, which TeX sets in italic.
pub(crate) fn lc_greek(parser: &mut TexParser<'_>, mchar: &Token) -> PResult {
    let node = node_factory::symbol(
        char_of(mchar),
        AtomClass::Ord,
        Kind::GreekLower,
        &env(parser),
    );
    parser.push_node(node)?;
    DONE
}

/// `ucGreek`: uppercase Greek, upright and in the math font (TeX's class
/// 7).
pub(crate) fn uc_greek(parser: &mut TexParser<'_>, mchar: &Token) -> PResult {
    let node = node_factory::symbol(char_of(mchar), AtomClass::Ord, Kind::Variable, &env(parser));
    parser.push_node(node)?;
    DONE
}

/// `mathchar0mi`: an ordinary symbol.
pub(crate) fn mathchar0mi(parser: &mut TexParser<'_>, mchar: &Token) -> PResult {
    let (ch, class, kind) = tex_symbol(mchar, AtomClass::Ord);
    let node = node_factory::symbol(ch, class, kind, &env(parser));
    parser.push_node(node)?;
    DONE
}

/// `mathchar0mo`: an operator symbol: a large operator (`movesupsub`), or
/// a symbol of the class TeX gives it.
pub(crate) fn mathchar0mo(parser: &mut TexParser<'_>, mchar: &Token) -> PResult {
    if let Some((ch, limits)) = symbols::large_operator(&mchar.token) {
        parser.push_node(Node::Operator {
            op: Operator::Large(ch),
            limits,
            span: Span::NONE,
        })?;
        return DONE;
    }
    let (ch, class, kind) = tex_symbol(mchar, AtomClass::Ord);
    if class == AtomClass::Op {
        // An operator that is not large (`\smallint`, MathJax's
        // `largeop: false`): an Op atom, so it takes `\limits` (TeX's
        // default is `\displaylimits`), but it keeps its size.
        let (font, bold) = node_factory::font_of(&env(parser));
        parser.push_node(Node::Operator {
            op: Operator::Small(symbols::styled(ch, kind, font, bold)),
            limits: crate::ast::Limits::Display,
            span: Span::NONE,
        })?;
        return DONE;
    }
    let node = node_factory::symbol(ch, class, kind, &env(parser));
    parser.push_node(node)?;
    DONE
}

/// `mathchar7`: a symbol in the current math font.
pub(crate) fn mathchar7(parser: &mut TexParser<'_>, mchar: &Token) -> PResult {
    let (ch, class, _) = tex_symbol(mchar, AtomClass::Ord);
    let node = node_factory::symbol(ch, class, Kind::Variable, &env(parser));
    parser.push_node(node)?;
    DONE
}

/// `delimiter`: a delimiter used on its own.
pub(crate) fn delimiter(parser: &mut TexParser<'_>, delim: &Token) -> PResult {
    let name = delim.token.strip_prefix('\\').unwrap_or(&delim.token);
    let node = match symbols::symbol_command(name) {
        Some((ch, class, kind)) => node_factory::symbol(ch, class, kind, &env(parser)),
        None => match char_of(delim) {
            '\0' => Node::Row(Vec::new(), Span::NONE),
            c => node_factory::typed_char(c, &env(parser)),
        },
    };
    parser.push_node(node)?;
    DONE
}

/// `environment`: an environment's `begin` item, given to its method,
/// which gives the item to push. The first of `args` says whether the
/// environment is a user's (newcommand's), which the method does not get.
pub(crate) fn environment(
    parser: &mut TexParser<'_>,
    env: &str,
    func: EnvMethod,
    args: &[Arg],
) -> PResult {
    let mut begin = parser.item_factory_create("begin");
    begin.base_mut().set_property("name", env.to_string());
    let rest = args.get(1..).unwrap_or(&[]);
    let result = func(parser, begin, rest)?;
    push_item(parser, result)
}

/// Pushes the item an environment's method gave (once the method has run,
/// if it is a call to run, [`ParseResult::Deep`]); any other result is the
/// token's.
pub(crate) fn push_item(parser: &mut TexParser<'_>, result: ParseResult) -> PResult {
    match result {
        ParseResult::Item(item) => {
            parser.push(item)?;
            DONE
        }
        ParseResult::Deep(call) => Ok(ParseResult::Deep(Box::new(move |parser| {
            Box::pin(async move {
                let result = call(parser).await?;
                push_item(parser, result)
            })
        }))),
        other => Ok(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_match_base_number_pattern() {
        assert_eq!(number_pattern("12.5x"), Some(4));
        assert_eq!(number_pattern("1{,}000{,}00"), Some(7));
        assert_eq!(number_pattern(".5"), Some(2));
        assert_eq!(number_pattern("."), None);
        assert_eq!(number_pattern("3."), Some(2));
    }
}
