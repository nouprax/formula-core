//! MathJax's `ParseUtil.ts`: what parse methods share.

use super::source::Source;
use super::tex_error::TexError;
use super::tex_parser::TexParser;
use crate::ast::Span;

/// `addArgs(parser, s1, s2)`: `s1` then `s2`, with a space between a
/// control word ending `s1` and a letter starting `s2`; an error past
/// `maxBuffer`.
pub(crate) fn add_args(
    parser: &TexParser<'_>,
    s1: &Source,
    s2: &Source,
) -> Result<Source, TexError> {
    let mut s1 = s1.clone();
    if s2.starts_with(|c: char| c.is_ascii_alphabetic()) && ends_with_control_word(&s1) {
        let at = s1.byte_span(s1.len().saturating_sub(1));
        s1.push_str_at(" ", at);
    }
    let max = parser
        .options()
        .get("maxBuffer")
        .and_then(|v| v.as_num())
        .unwrap_or(5.0 * 1024.0) as usize;
    if s1.len() + s2.len() > max {
        return Err(TexError::new(
            "MaxBufferSize",
            "MathJax internal buffer size exceeded; is there a recursive macro call?",
            &[],
        ));
    }
    Ok(s1.concat(s2))
}

/// `/(^|[^\\])(\\\\)*\\[a-z]+$/i`: `s` ends with a control word (letters
/// after a backslash that is not itself escaped).
fn ends_with_control_word(s: &str) -> bool {
    let b = s.as_bytes();
    let letters = b
        .iter()
        .rev()
        .take_while(|c| c.is_ascii_alphabetic())
        .count();
    if letters == 0 || letters == b.len() {
        return false;
    }
    let before = &b[..b.len() - letters];
    let slashes = before.iter().rev().take_while(|&&c| c == b'\\').count();
    slashes % 2 == 1
}

/// `checkMaxMacros(parser, isMacro)`: counts a substitution; an error past
/// `maxMacros`.
pub(crate) fn check_max_macros(parser: &mut TexParser<'_>, is_macro: bool) -> Result<(), TexError> {
    // Counted for the whole formula, not per parser: an argument's parser
    // would otherwise start again (see the departures).
    let count = parser.configuration.macros.get() + 1;
    parser.configuration.macros.set(count);
    let max = parser
        .options()
        .get("maxMacros")
        .and_then(|v| v.as_num())
        .unwrap_or(1000.0) as usize;
    if count <= max {
        return Ok(());
    }
    Err(if is_macro {
        TexError::new(
            "MaxMacroSub1",
            "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
            &[],
        )
    } else {
        TexError::new(
            "MaxMacroSub2",
            "MathJax maximum substitution count exceeded; is there a recursive latex environment?",
            &[],
        )
    })
}

/// `substituteArgs(parser, args, str)`: `str` with `#1`... replaced by the
/// arguments and `##` by `#`.
pub(crate) fn substitute_args(
    parser: &TexParser<'_>,
    args: &[Source],
    s: &Source,
) -> Result<Source, TexError> {
    let mut text = Source::default();
    let mut newstring = Source::default();
    let mut i = 0;
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let piece = |from: usize, len: usize| s.slice(from..from + len);
    while i < chars.len() {
        let (at, c) = chars[i];
        i += 1;
        if c == '\\' {
            text.push(&piece(at, c.len_utf8()));
            if let Some(&(at2, c2)) = chars.get(i) {
                text.push(&piece(at2, c2.len_utf8()));
                i += 1;
            }
        } else if c == '#' {
            let next = chars.get(i).copied();
            i += 1;
            match next {
                Some((at2, '#')) => text.push(&piece(at2, 1)),
                Some((_, d))
                    if ('1'..='9').contains(&d) && (d as usize - '0' as usize) <= args.len() =>
                {
                    newstring = add_args(
                        parser,
                        &add_args(parser, &newstring, &text)?,
                        &args[d as usize - '1' as usize],
                    )?;
                    text = Source::default();
                }
                _ => {
                    return Err(TexError::new(
                        "IllegalMacroParam",
                        "Illegal macro parameter reference",
                        &[],
                    ));
                }
            }
        } else {
            text.push(&piece(at, c.len_utf8()));
        }
    }
    add_args(parser, &newstring, &text)
}

use crate::ast::{Node, Text, TextPiece};

use super::node_factory::{self, Mml};
use super::stack_item::EnvList;

/// `internalMath(parser, text, level, font)`: text in math, with its
/// `$...$`, `\(...\)` and `\ref{...}` parsed as math (in parsers of their
/// own, with no settings in effect), as one [`Node::Text`] (MathJax's
/// `mtext` and `TeXAtom` nodes, in a row). `\$`, `\{`, `\}` and `\\` are
/// their characters, and `\U{hex}` the character of that code point.
/// MathJax turns the spaces at the ends of its `mtext` nodes into no-break
/// spaces so that MathML keeps them; the AST keeps them as they are.
pub(crate) fn internal_math(
    parser: &TexParser<'_>,
    text: &Source,
    font: Option<&str>,
) -> Result<Option<Node>, TexError> {
    // textmacros' `internalMath`: the text in its text parser.
    if parser.configuration.text_handlers().is_some() {
        let mut env = EnvList::new();
        // The size around the text, for the math in it.
        if let Some(size) = parser.stack.env_get("size") {
            env.insert("size".into(), size);
        }
        if let Some(font) = font {
            env.insert(
                "mathvariant".into(),
                super::stack_item::EnvProp::Str(font.to_string()),
            );
        }
        let mut nodes =
            TexParser::new_text(text.clone(), &env, parser.configuration)?.text_nodes(text);
        return Ok(match nodes.len() {
            0 => None,
            1 => nodes.pop(),
            _ => Some(Node::Row(nodes, Span::NONE)),
        });
    }
    let source = text.to_string();
    let mut text: Vec<char> = squeeze_spaces(text).chars().collect();
    let mut parts = Vec::new();
    let (mut i, mut k) = (0usize, 0usize);
    let mut matching: &str = "";
    let mut braces = 0usize;
    // TeX's text: braces group (and are not shown), `~` is a space no line
    // breaks at. (MathJax shows both as they are.)
    let plain = |t: &[char]| {
        let mut out = String::new();
        let mut escaped = false;
        for &c in t {
            match c {
                '{' | '}' if !escaped => {}
                '~' if !escaped => out.push('\u{a0}'),
                '\n' => out.push(' '),
                c => out.push(c),
            }
            escaped = c == '\\' && !escaped;
        }
        TextPiece::Plain(out)
    };
    let math = |t: &[char]| -> Result<TextPiece, TexError> {
        let src: String = t.iter().collect();
        let mml = TexParser::new(
            Source::synthetic(&src, parser.call_span()),
            &EnvList::new(),
            parser.configuration,
        )?
        .mml();
        Ok(TextPiece::Math(node_factory::ord_atom(
            mml.map_or(Vec::new(), Mml::into_nodes),
        )))
    };
    let special = {
        let s: String = text.iter().collect();
        s.contains(['$', '{', '}', '\\'])
    };
    if special {
        while i < text.len() {
            let c = text[i];
            i += 1;
            match c {
                '$' => {
                    if matching == "$" && braces == 0 {
                        parts.push(math(&text[k..i - 1])?);
                        matching = "";
                        k = i;
                    } else if matching.is_empty() {
                        if k + 1 < i {
                            parts.push(plain(&text[k..i - 1]));
                        }
                        matching = "$";
                        k = i;
                    }
                }
                '{' if !matching.is_empty() => braces += 1,
                '}' => {
                    if matching == "}" && braces == 0 {
                        parts.push(math(&text[k..i])?);
                        matching = "";
                        k = i;
                    } else if !matching.is_empty() && braces > 0 {
                        braces -= 1;
                    }
                }
                '\\' => {
                    let rest: String = text[i..].iter().collect();
                    let reference = ["eqref", "ref"].iter().find_map(|r| {
                        let after = rest.strip_prefix(r)?;
                        let t = after.trim_start();
                        t.starts_with('{').then(|| rest.len() - t.len() + 1)
                    });
                    if matching.is_empty()
                        && let Some(len) = reference
                    {
                        if k + 1 < i {
                            parts.push(plain(&text[k..i - 1]));
                        }
                        matching = "}";
                        k = i - 1;
                        i += rest[..len].chars().count();
                        continue;
                    }
                    let Some(&c) = text.get(i) else { continue };
                    i += 1;
                    if c == '(' && matching.is_empty() {
                        if k + 2 < i {
                            parts.push(plain(&text[k..i - 2]));
                        }
                        matching = ")";
                        k = i;
                    } else if c == ')' && matching == ")" && braces == 0 {
                        parts.push(math(&text[k..i - 2])?);
                        matching = "";
                        k = i;
                    } else if matches!(c, '$' | '{' | '}' | '\\') && matching.is_empty() {
                        i -= 1;
                        text.remove(i - 1);
                    } else if c == 'U' {
                        let rest: String = text[i..].iter().collect();
                        let Some((code, len)) = raw_unicode(&rest) else {
                            return Err(TexError::new(
                                "BadRawUnicode",
                                "Argument to %1 must a hexadecimal number with 1 to 6 digits",
                                &["\\U"],
                            ));
                        };
                        let len = rest[..len].chars().count();
                        text.splice(i - 2..i + len, [code]);
                        i -= 1;
                    }
                }
                _ => {}
            }
        }
        if !matching.is_empty() {
            return Err(TexError::new(
                "MathNotTerminated",
                "Math mode is not properly terminated",
                &[],
            ));
        }
    }
    if k < text.len() {
        parts.push(plain(&text[k..]));
    }
    if parts.is_empty() {
        return Ok(None);
    }
    Ok(Some(Node::Text {
        text: Box::new(Text { source, parts }),
        variant: font.and_then(node_factory::variant),
        span: Span::NONE,
    }))
}

/// `node`, the text [`internal_math`] made, as one [`Text`] (`source` as
/// written): a row's text nodes' parts, its other nodes (text in another
/// font, sizes, accents) as parts of their own, set in place.
pub(crate) fn as_text(node: Option<Node>, source: &str) -> Text {
    let mut parts = Vec::new();
    let add = |mut node: Node, parts: &mut Vec<TextPiece>| match &mut node {
        Node::Text {
            text,
            variant: None,
            ..
        } => parts.append(&mut text.parts),
        _ => parts.push(TextPiece::Math(node)),
    };
    if let Some(mut node) = node {
        match &mut node {
            Node::Row(items, _) => {
                for item in std::mem::take(items) {
                    add(item, &mut parts);
                }
            }
            Node::Text {
                text,
                variant: None,
                ..
            } => {
                return Text {
                    source: source.to_string(),
                    parts: std::mem::take(&mut text.parts),
                };
            }
            _ => add(node, &mut parts),
        }
    }
    Text {
        source: source.to_string(),
        parts,
    }
}

/// `text.replace(/ +/g, ' ')`.
fn squeeze_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if !(c == ' ' && out.ends_with(' ')) {
            out.push(c);
        }
    }
    out
}

/// `\U`'s argument, `/^\s*(?:([0-9A-F])|\{\s*([0-9A-F]+)\s*\})/`: the
/// character and the length of the argument.
fn raw_unicode(rest: &str) -> Option<(char, usize)> {
    let t = rest.trim_start();
    let ws = rest.len() - t.len();
    let hex = |s: &str| u32::from_str_radix(s, 16).ok().and_then(char::from_u32);
    if let Some(inner) = t.strip_prefix('{') {
        let close = inner.find('}')?;
        let digits = inner[..close].trim();
        if digits.is_empty()
            || !digits
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
        {
            return None;
        }
        return Some((hex(digits)?, ws + close + 2));
    }
    let c = t
        .chars()
        .next()
        .filter(|c| c.is_ascii_digit() || ('A'..='F').contains(c))?;
    Some((hex(&c.to_string())?, ws + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_words_are_found_at_the_end() {
        assert!(ends_with_control_word(r"a\foo"));
        assert!(!ends_with_control_word(r"a\\foo"));
        assert!(ends_with_control_word(r"\\\foo"));
        assert!(!ends_with_control_word("foo"));
    }
}

/// Arguments put into text a method builds as a string (physics's and
/// braket's expansions): each is a placeholder in the string, and the
/// string's [`Source`] has the argument, with where it was typed, in its
/// place.
#[derive(Default)]
pub(crate) struct Slots(Vec<Source>);

impl Slots {
    /// The first placeholder (a private-use character).
    const FIRST: u32 = 0xF0000;

    /// The placeholder for `arg`. A method puts a few (at most nine), so
    /// the private-use characters (65534 of them) are never used up.
    pub(crate) fn put(&mut self, arg: Source) -> String {
        let c = char::from_u32(Self::FIRST + self.0.len() as u32).expect("a placeholder");
        self.0.push(arg);
        c.to_string()
    }

    /// `text`, made by the call at `at`, with the arguments in place of
    /// their placeholders.
    pub(crate) fn fill(&self, text: &str, at: Span) -> Source {
        let mut out = Source::default();
        let mut last = 0;
        for (i, c) in text.char_indices() {
            let k = (c as u32).wrapping_sub(Self::FIRST) as usize;
            if let Some(arg) = self.0.get(k) {
                out.push_str_at(&text[last..i], at);
                // `\delta` then `x` is not `\deltax` (as `addArgs` keeps them
                // apart).
                if arg.starts_with(|c: char| c.is_ascii_alphabetic())
                    && ends_with_control_word(&out)
                {
                    out.push_str_at(" ", at);
                }
                out.push(arg);
                last = i + c.len_utf8();
            }
        }
        out.push_str_at(&text[last..], at);
        out
    }
}
