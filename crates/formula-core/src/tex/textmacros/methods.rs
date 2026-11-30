//! MathJax's `textmacros/TextMacrosMethods.ts`, and text-base's fallbacks.

use crate::ast::Node;
use crate::ast::Span;
use crate::tex::source::Source;
use crate::tex::stack_item::EnvProp;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::token_map::{Entry, MacroMethod};
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::text_parser::Piece;

/// The text parser's state (every method here is for text).
fn state<'p>(parser: &'p mut TexParser<'_>) -> &'p mut super::text_parser::TextState {
    parser.text.as_mut().expect("a text parser")
}

/// Adds `s` to the text (`parser.text += s`).
fn add(parser: &mut TexParser<'_>, s: &str) {
    state(parser).text.push_str(s);
}

/// text-base's fallback for a character: it is text.
pub(crate) fn character(parser: &mut TexParser<'_>, c: &str) -> PResult {
    add(parser, c);
    DONE
}

/// text-base's fallback for a macro: one the math parser defines by a
/// replacement text (`\newcommand`) is expanded; any other is an error
/// (undefined ones the math parser's: "Undefined control sequence").
pub(crate) async fn macro_fallback(parser: &mut TexParser<'_>, name: &str) -> PResult {
    if let Some(entry) = parser.lookup_math(HandlerType::Macro, name) {
        let replacement = |f: MacroMethod| {
            std::ptr::fn_addr_eq(f, crate::tex::base::methods::r#macro as MacroMethod)
                || std::ptr::fn_addr_eq(
                    f,
                    crate::tex::newcommand::methods::macro_with_template as MacroMethod,
                )
        };
        if !matches!(&entry, Entry::Macro(m) if replacement(m.func)) {
            return Err(TexError::new(
                "MathMacro",
                "%1 is only supported in math mode",
                &[&format!("\\{name}")],
            ));
        }
    }
    parser.parse_math(HandlerType::Macro, name).await
}

/// `Comment`: `%`, to the end of the line.
pub(crate) fn comment(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    let s = parser.string().as_str();
    let end = s[parser.i..]
        .find('\n')
        .map_or(s.len(), |j| parser.i + j + 1);
    parser.i = end;
    DONE
}

/// `Math`: `$...$` and `\(...\)`: the math in a parser of its own, with the
/// text's environment, an Ord atom in the text.
pub(crate) async fn math(parser: &mut TexParser<'_>, open: &str, _: &[Arg]) -> PResult {
    parser.save_text();
    let open = if open == "$" { "$" } else { "\\(" };
    let s = parser.string();
    let b = s.as_str();
    let start = parser.i;
    let mut braces = 0usize;
    let mut j = start;
    while j < b.len() {
        let c = b[j..].chars().next().expect("in range");
        match c {
            '\\' => {
                let rest = &b[j + 1..];
                let len = match rest.chars().next() {
                    Some(c) if c.is_ascii_alphabetic() => rest
                        .find(|c: char| !c.is_ascii_alphabetic())
                        .unwrap_or(rest.len()),
                    Some(c) => c.len_utf8(),
                    None => 0,
                };
                if braces == 0 && open == "\\(" && rest.starts_with(')') {
                    let math = s.slice(start..j);
                    return math_found(parser, math, open, j + 2).await;
                }
                j += 1 + len;
                continue;
            }
            '$' if braces == 0 && open == "$" => {
                let math = s.slice(start..j);
                return math_found(parser, math, open, j + 1).await;
            }
            '{' => braces += 1,
            '}' => {
                if braces == 0 {
                    return Err(TexError::new(
                        "ExtraCloseMissingOpen",
                        "Extra close brace or missing open brace",
                        &[],
                    ));
                }
                braces -= 1;
            }
            _ => {}
        }
        j += c.len_utf8();
    }
    Err(TexError::new(
        "MathNotTerminated",
        "Math mode is not properly terminated",
        &[],
    ))
}

/// The math of [`math`], `math`, after which the text goes on at `next`.
async fn math_found(parser: &mut TexParser<'_>, math: Source, open: &str, next: usize) -> PResult {
    let env = parser.stack.env().borrow().clone();
    let source = format!(
        "{open}{}{}",
        math.as_str(),
        if open == "$" { "$" } else { "\\)" }
    );
    let mml = parser.parser(math, env).await?.mml();
    let node = crate::tex::node_factory::ord_atom(
        mml.map_or(Vec::new(), crate::tex::node_factory::Mml::into_nodes),
    );
    state(parser).pieces().push(Piece::Math { node, source });
    parser.i = next;
    DONE
}

/// `MathModeOnly`: `^` and `_`.
pub(crate) fn math_mode_only(_parser: &mut TexParser<'_>, c: &str, _: &[Arg]) -> PResult {
    Err(TexError::new(
        "MathModeOnly",
        "'%1' allowed only in math mode",
        &[c],
    ))
}

/// `Misplaced`: `&` and `#`.
pub(crate) fn misplaced(_parser: &mut TexParser<'_>, c: &str, _: &[Arg]) -> PResult {
    Err(TexError::new("Misplaced", "Misplaced '%1'", &[c]))
}

/// `OpenBrace`: a group, with a copy of the environment. It nests the
/// formula a level deeper (its text becomes a row of its own).
pub(crate) fn open_brace(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    let levels = &parser.configuration.levels;
    if levels.get() + 1 > crate::tex::parse_options::MAX_DEPTH {
        return Err(crate::tex::stack::too_deep());
    }
    levels.set(levels.get() + 1);
    let env = std::rc::Rc::clone(parser.stack.env());
    let copy = std::rc::Rc::new(std::cell::RefCell::new(env.borrow().clone()));
    parser.stack.set_env(copy);
    state(parser).frames.push(super::text_parser::Frame {
        pieces: Vec::new(),
        env: Some(env),
        switched: false,
    });
    DONE
}

/// `CloseBrace`: the group ends, and its environment with it.
pub(crate) fn close_brace(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    if state(parser).frames.len() < 2 {
        return Err(TexError::new(
            "ExtraCloseMissingOpen",
            "Extra close brace or missing open brace",
            &[],
        ));
    }
    parser.save_text();
    let levels = &parser.configuration.levels;
    levels.set(levels.get().saturating_sub(1));
    if let Some(env) = state(parser).close_group() {
        parser.stack.set_env(env);
    }
    DONE
}

/// `OpenQuote`: `` ` `` and ``` `` ```.
pub(crate) fn open_quote(parser: &mut TexParser<'_>, c: &str, _: &[Arg]) -> PResult {
    quote(parser, c, "\u{201C}", "\u{2018}")
}

/// `CloseQuote`: `'` and `''`.
pub(crate) fn close_quote(parser: &mut TexParser<'_>, c: &str, _: &[Arg]) -> PResult {
    quote(parser, c, "\u{201D}", "\u{2019}")
}

fn quote(parser: &mut TexParser<'_>, c: &str, double: &str, single: &str) -> PResult {
    if parser.string().as_str()[parser.i..].starts_with(c) {
        parser.i += c.len();
        add(parser, double);
    } else {
        add(parser, single);
    }
    DONE
}

/// `Tilde`: a no-break space.
pub(crate) fn tilde(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    add(parser, "\u{a0}");
    DONE
}

/// `Space`: one space for any run of them.
pub(crate) fn space(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    add(parser, " ");
    parser.get_next();
    DONE
}

/// `SelfQuote`: `\$`, `\{`, ...: the character.
pub(crate) fn self_quote(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    add(parser, &name[1..]);
    DONE
}

/// `Insert`: a character.
pub(crate) fn insert(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    let c = args.first().and_then(Arg::as_str).unwrap_or("").to_string();
    add(parser, &c);
    DONE
}

/// `Accent`: `\'e` and friends: the accent over the argument.
pub(crate) async fn accent(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let accent = args
        .first()
        .and_then(Arg::as_str)
        .and_then(|a| a.chars().next())
        .unwrap_or('´');
    let body = parser.parse_arg(name).await?.into_node();
    parser.push_node(Node::Accent {
        accent,
        body: Box::new(body),
        stretchy: false,
        span: Span::NONE,
    })?;
    DONE
}

/// The text of the argument, in the font `variant`.
async fn text_arg(parser: &mut TexParser<'_>, name: &str, variant: &str) -> PResult {
    parser.save_text();
    let arg = parser.get_arg(name)?;
    let mut env = parser.stack.env().borrow().clone();
    env.insert("mathvariant".into(), EnvProp::Str(variant.to_string()));
    let source = arg.as_str().to_string();
    let nodes = parser.text_parser(arg, env).await?.text_nodes(&source);
    parser.push_all(nodes)?;
    DONE
}

/// `Emph`: the argument in italic, or upright in italic text.
pub(crate) async fn emph(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let italic = parser
        .stack
        .env_get("mathvariant")
        .and_then(|v| v.as_str().map(String::from))
        .as_deref()
        == Some("-tex-mathit");
    text_arg(parser, name, if italic { "normal" } else { "-tex-mathit" }).await
}

/// `TextFont`: `\frak{...}`, `\Bbb{...}`.
pub(crate) async fn text_font(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let variant = args
        .first()
        .and_then(Arg::as_str)
        .unwrap_or("normal")
        .to_string();
    text_arg(parser, name, &variant).await
}

/// `SetFont`: `\bf` and friends, for the rest of the group.
pub(crate) fn set_font(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    parser.save_text();
    let variant = args
        .first()
        .and_then(Arg::as_str)
        .unwrap_or("normal")
        .to_string();
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("mathvariant".into(), EnvProp::Str(variant));
    DONE
}

/// `SetSize`: `\large` and friends, for the rest of the group.
/// The sizes are LaTeX's, as in math (MathJax's text has its own).
pub(crate) fn set_size(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    parser.save_text();
    let size = crate::tex::base::methods::latex_size(name)
        .or_else(|| args.first().and_then(Arg::as_num))
        .unwrap_or(1.0);
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("mathsize".into(), EnvProp::Num(size));
    let st = state(parser);
    st.pieces()
        .push(Piece::Node(Node::SizeSwitch(size as f32, Span::NONE)));
    st.frames.last_mut().expect("a group").switched = true;
    DONE
}

/// `CheckAutoload`: `\color`, `\ref`, ...: the math parser's command, with
/// the text parser.
pub(crate) async fn check_autoload(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    parser.parse_math(HandlerType::Macro, &name[1..]).await
}
