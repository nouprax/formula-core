//! MathJax's `unicode/UnicodeConfiguration.ts`.

use crate::ast::Span;
use crate::ast::{Node, Text};
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::source::Source;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

/// `Unicode`: `\unicode[h,d][font]{n}`, the character of code point `n`
/// (decimal, or hexadecimal after `x` or `0x`) as text, in the math font
/// in effect. The AST has no font families: `font`, and the height and
/// depth MathJax gives a character its font lacks, are checked and set
/// aside.
fn unicode(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = parser.current_cs.clone();
    let hd = parser.get_brackets(name, false)?.map(|s| s.to_string());
    let mut font = String::new();
    if let Some(hd) = hd {
        let compact: String = hd.chars().filter(|c| *c != ' ').collect();
        let number = |s: &str| {
            !s.is_empty()
                && s.parse::<f64>().is_ok()
                && s.chars().all(|c| c.is_ascii_digit() || c == '.')
        };
        match compact.split_once(',') {
            Some((h, d)) if number(h) && number(d) => {
                font = parser.get_brackets_or(name, "")?.to_string()
            }
            _ => font = hd,
        }
    }
    if font.contains(';') {
        return Err(TexError::new(
            "BadFont",
            "Font name for %1 can't contain semicolons",
            &[&cs],
        ));
    }
    let arg = crate::tex::unit_util::trim_spaces(&parser.get_arg(name)?);
    let n = arg
        .strip_prefix("0x")
        .map_or(arg.clone(), |h| format!("x{h}"));
    let code = match n.strip_prefix('x') {
        Some(h) if !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()) => {
            u32::from_str_radix(h, 16).ok()
        }
        None if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => n.parse().ok(),
        _ => None,
    };
    let Some(c) = code else {
        return Err(TexError::new(
            "BadUnicode",
            "Argument to %1 must be a number",
            &[&cs],
        ));
    };
    let ch = char::from_u32(c).unwrap_or('\u{fffd}');
    let variant = parser
        .stack
        .env_get("font")
        .and_then(|f| f.as_str().and_then(crate::tex::node_factory::variant));
    parser.push_node(Node::Text {
        text: Box::new(Text::plain(&ch.to_string())),
        variant,
        span: Span::NONE,
    })?;
    DONE
}

/// `RawUnicode`: `\U{hex}`, the character in place of the command.
fn raw_unicode(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let hex = parser.get_arg(name)?.trim().to_string();
    if hex.is_empty()
        || hex.len() > 6
        || !hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
    {
        let cs = parser.current_cs.clone();
        return Err(TexError::new(
            "BadRawUnicode",
            "Argument to %1 must a hexadecimal number with 1 to 6 digits",
            &[&cs],
        ));
    }
    let c = u32::from_str_radix(&hex, 16)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or('\u{fffd}');
    let mut text = Source::synthetic(&c.to_string(), parser.call_span());
    text.push(&parser.rest());
    parser.splice(text);
    DONE
}

/// `Char`: TeX's `\char` and a number (`'` octal, `"` hexadecimal, `` ` ``
/// a character): the character, as if typed.
fn char_command(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let cs = parser.current_cs.clone();
    let next = parser.get_next();
    let s = parser.string().as_str()[parser.i..].to_string();
    let digits = |s: &str, ok: fn(u8) -> bool, most: usize| {
        s.bytes().take(most).take_while(|b| ok(*b)).count()
    };
    let space = |s: &str, n: usize| n + usize::from(s[n..].starts_with(' '));
    let (c, len) = match next {
        Some('\'') => {
            let n = digits(&s[1..], |b| (b'0'..=b'7').contains(&b), 7);
            (
                u32::from_str_radix(&s[1..1 + n], 8)
                    .ok()
                    .and_then(char::from_u32),
                space(&s, 1 + n),
            )
        }
        Some('"') => {
            let n = digits(
                &s[1..],
                |b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b),
                6,
            );
            (
                u32::from_str_radix(&s[1..1 + n], 16)
                    .ok()
                    .and_then(char::from_u32),
                space(&s, 1 + n),
            )
        }
        Some('`') => {
            let rest = &s[1..];
            match rest.strip_prefix('\\') {
                Some(after) => {
                    let mut chars = after.chars();
                    let first = chars.next();
                    if first.is_some_and(|c| c.is_ascii_alphabetic())
                        && chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                    {
                        return Err(TexError::new(
                            "InvalidAlphanumeric",
                            "Invalid alphanumeric constant for %1",
                            &[&cs],
                        ));
                    }
                    (first, 2 + first.map_or(0, char::len_utf8))
                }
                None => {
                    let first = rest.chars().next();
                    (first, 1 + first.map_or(0, char::len_utf8))
                }
            }
        }
        _ => {
            let n = digits(&s, |b| b.is_ascii_digit(), 7);
            (
                s[..n].parse::<u32>().ok().and_then(char::from_u32),
                space(&s, n),
            )
        }
    };
    let Some(c) = c.filter(|_| len > 0) else {
        return Err(TexError::new(
            "MissingNumber",
            "Missing numeric constant for %1",
            &[&cs],
        ));
    };
    parser.i += len;
    let mut text = Source::synthetic(&c.to_string(), parser.call_span());
    text.push(&parser.rest());
    parser.splice(text);
    DONE
}

static UNICODE: std::sync::LazyLock<crate::tex::token_map::Table<crate::tex::token::Macro>> =
    std::sync::LazyLock::new(|| {
        crate::tex::token_map::macro_map(&[
            ("unicode", unicode as _, &[]),
            ("U", raw_unicode as _, &[]),
            ("char", char_command as _, &[]),
        ])
    });

fn maps(registry: &mut MapHandler) {
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "unicode",
        Some(&*UNICODE),
    )));
}

/// `UnicodeConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "unicode",
    handler: &[(HandlerType::Macro, &["unicode"])],
    maps,
    ..Configuration::EMPTY
};
