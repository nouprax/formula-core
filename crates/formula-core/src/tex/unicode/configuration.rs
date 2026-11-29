//! MathJax's `unicode/UnicodeConfiguration.ts`.

use crate::ast::Span;
use crate::ast::{Node, Text};
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::regexp::{is_js_space, re};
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
        // The height and depth (`HDsplit`) are set aside.
        let compact = re!(" ", "g").replace(&hd, "");
        if re!(r"^(\d+(\.\d*)?|\.\d+),(\d+(\.\d*)?|\.\d+)$").test(&compact) {
            font = parser.get_brackets_or(name, "")?.to_string();
        } else {
            font = hd;
        }
    }
    if re!(";").test(&font) {
        return Err(TexError::new(
            "BadFont",
            "Font name for %1 can't contain semicolons",
            &[&cs],
        ));
    }
    let arg = crate::tex::unit_util::trim_spaces(&parser.get_arg(name)?);
    let n = re!("^0x").replace(&arg, "x");
    let code = if !re!("^(x[0-9A-Fa-f]+|[0-9]+)$").test(&n) {
        None
    } else if re!("^x").test(&n) {
        u32::from_str_radix(&n[1..], 16).ok()
    } else {
        n.parse().ok()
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
    let hex = parser.get_arg(name)?;
    let hex = hex.trim_matches(is_js_space);
    if !re!("^[0-9A-F]{1,6}$").test(hex) {
        let cs = parser.current_cs.clone();
        return Err(TexError::new(
            "BadRawUnicode",
            "Argument to %1 must a hexadecimal number with 1 to 6 digits",
            &[&cs],
        ));
    }
    let c = u32::from_str_radix(hex, 16)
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
    let number = |m: Option<crate::tex::regexp::Match>, radix: u32| match m {
        Some(m) => (
            u32::from_str_radix(m.get(1), radix)
                .ok()
                .and_then(char::from_u32),
            m.end,
        ),
        None => (None, 0),
    };
    let (c, len) = match next {
        Some('\'') => number(re!("^'([0-7]{1,7}) ?", "u").exec(&s), 8),
        Some('"') => number(re!("^\"([0-9A-F]{1,6}) ?").exec(&s), 16),
        Some('`') => match re!(r"^`(?:(\\\S)|(.))", "u").exec(&s) {
            Some(m) if m.groups[2].is_some() => (m.get(2).chars().next(), m.end),
            Some(_) => {
                // `\cs`: its name, one character.
                parser.i += 2;
                let name = parser.get_cs();
                let mut chars = name.chars();
                let first = chars.next();
                if chars.next().is_some() {
                    return Err(TexError::new(
                        "InvalidAlphanumeric",
                        "Invalid alphanumeric constant for %1",
                        &[&cs],
                    ));
                }
                (first, 0)
            }
            None => (None, 0),
        },
        _ => number(re!("^([0-9]{1,7}) ?").exec(&s), 10),
    };
    let Some(c) = c else {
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

pub(crate) static UNICODE: crate::tex::token_map::MacroTable<crate::tex::token_map::MacroMethod> =
    &[
        ("unicode", unicode as _, &[]),
        ("U", raw_unicode as _, &[]),
        ("char", char_command as _, &[]),
    ];

fn maps(registry: &mut MapHandler) {
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "unicode",
        Some(&UNICODE),
    )));
}

/// `UnicodeConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "unicode",
    handler: &[(HandlerType::Macro, &["unicode"])],
    maps,
    ..Configuration::EMPTY
};
