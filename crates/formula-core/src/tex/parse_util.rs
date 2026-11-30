//! MathJax's `ParseUtil.ts`: what parse methods share.

use super::source::Source;
use super::tex_error::TexError;
use super::tex_parser::TexParser;
use crate::ast::Span;
use crate::tex::regexp::re;

/// `addArgs(parser, s1, s2)`: `s1` then `s2`, with a space between a
/// control word ending `s1` and a letter starting `s2`; an error past
/// `maxBuffer`.
pub(crate) fn add_args(
    parser: &TexParser<'_>,
    s1: &Source,
    s2: &Source,
) -> Result<Source, TexError> {
    Ok(joined(parser, s1, s2)?.concat(s2))
}

/// `s1` as [`add_args`] puts it before `s2`: with a space after a
/// control word that `s2`'s letter would continue, and an error if the two
/// are longer than `maxBuffer`.
pub(crate) fn joined(parser: &TexParser<'_>, s1: &Source, s2: &str) -> Result<Source, TexError> {
    let mut s1 = s1.clone();
    if re!("^[a-z]", "i").test(s2) && ends_with_control_word(&s1) {
        let at = s1.byte_span(s1.len().saturating_sub(1));
        s1.push_str_at(" ", at);
    }
    check_buffer(parser, s1.len() + s2.len())?;
    Ok(s1)
}

/// An error if a string of `len` bytes is longer than `maxBuffer`.
pub(crate) fn check_buffer(parser: &TexParser<'_>, len: usize) -> Result<(), TexError> {
    let max = parser
        .options()
        .get("maxBuffer")
        .and_then(|v| v.as_num())
        .unwrap_or(5.0 * 1024.0) as usize;
    if len > max {
        return Err(TexError::new(
            "MaxBufferSize",
            "MathJax internal buffer size exceeded; is there a recursive macro call?",
            &[],
        ));
    }
    Ok(())
}

/// `/(^|[^\\])(\\\\)*\\[a-z]+$/i`: `s` ends with a control word (letters
/// after a backslash that is not itself escaped).
pub(crate) fn ends_with_control_word(s: &str) -> bool {
    re!(r"(^|[^\\])(\\\\)*\\[a-z]+$", "i").test(s)
}

/// `readKeyval(text, l3keys)`: the `key=value` pairs of `text`, separated
/// by commas outside braces, each value with where it was typed. A key
/// alone has the value `true`; a key given again keeps its place and takes
/// the later value (MathJax's options are an object).
pub(crate) fn read_keyval(text: &Source, l3keys: bool) -> Result<Vec<(String, Source)>, TexError> {
    let mut options: Vec<(String, Source)> = Vec::new();
    let mut set = |key: String, value: Source| match options.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => options.push((key, value)),
    };
    let mut rest = text.clone();
    let mut drop_brace = true;
    while !rest.is_empty() {
        let (key, end, after) = read_value(&rest, &['=', ','], l3keys, drop_brace)?;
        rest = after;
        drop_brace = false;
        if end == Some('=') {
            let (value, _, after) = read_value(&rest, &[','], l3keys, false)?;
            rest = after;
            set(key.to_string(), value);
        } else if !key.is_empty() {
            let at = key.byte_span(0);
            set(key.to_string(), Source::synthetic("true", at));
        }
    }
    Ok(options)
}

/// `readValue(text, end, l3keys, dropBrace)`: the value up to one of `end`
/// outside braces (or the end of `text`), its outer braces removed; the
/// character that ended it; the rest of `text`.
fn read_value(
    text: &Source,
    end: &[char],
    l3keys: bool,
    drop_brace: bool,
) -> Result<(Source, Option<char>, Source), TexError> {
    let mut braces = 0usize;
    // The braces the value starts with that enclose all of it, and whether
    // it is still in them. (MathJax lowers the count only at a character:
    // its `{L}{R}` is `L}{R`. Here a group or control sequence outside
    // them lowers it too, as keyval.sty takes only braces around the
    // whole value away.)
    let mut start = 0usize;
    let mut count_braces = true;
    let count = |start: usize| if l3keys { start.min(1) } else { start };
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            // A control sequence (in particular `\{` and `\}`).
            '\\' => {
                chars.next();
                start = start.min(braces);
                count_braces = false;
            }
            ' ' => {}
            '{' => {
                if count_braces {
                    start += 1;
                } else {
                    start = start.min(braces);
                }
                braces += 1;
            }
            '}' => {
                if braces == 0 {
                    return Err(TexError::new(
                        "ExtraCloseMissingOpen",
                        "Extra close brace or missing open brace",
                        &[],
                    ));
                }
                braces -= 1;
                count_braces = false;
            }
            c => {
                if braces == 0 && end.contains(&c) {
                    let value = remove_braces(&text.slice(0..i), count(start));
                    return Ok((value, Some(c), text.slice_from(i + c.len_utf8())));
                }
                if start > braces {
                    start = braces;
                }
                count_braces = false;
            }
        }
    }
    if braces > 0 {
        return Err(TexError::new(
            "ExtraOpenMissingClose",
            "Extra open brace or missing close brace",
            &[],
        ));
    }
    Ok(if drop_brace && start > 0 {
        (Source::default(), None, remove_braces(text, 1))
    } else {
        let empty = text.slice_from(text.len());
        (remove_braces(text, count(start)), None, empty)
    })
}

/// `removeBraces(text, count)`: `text` with `count` pairs of outer braces
/// removed, or, for none, its spaces at the ends (but a control space).
fn remove_braces(text: &Source, count: usize) -> Source {
    if count == 0 {
        let text = text.slice_from(re!(r"^\s+").end(text).unwrap_or(0));
        // `.replace(/([^\\\s]|^)((?:\\\\)*(?:\\\s)?)?\s+$/, '$1$2')`.
        let Some(m) = re!(r"([^\\\s]|^)((?:\\\\)*(?:\\\s)?)?\s+$").find(&text) else {
            return text;
        };
        let (start, end) = m[0].expect("a match's span");
        let kept = m[2].or(m[1]).map_or(start, |(_, e)| e);
        let mut out = text.slice(0..kept);
        out.push(&text.slice_from(end));
        return out;
    }
    let mut text = text.clone();
    for _ in 0..count {
        // `trim().slice(1, -1)`.
        let t = text.trim_source();
        let first = t.chars().next().map_or(0, char::len_utf8);
        let last = t.chars().next_back().map_or(0, char::len_utf8);
        text = if t.len() >= first + last && first > 0 && t.chars().nth(1).is_some() {
            t.slice(first..t.len() - last)
        } else {
            t.slice_from(t.len())
        };
    }
    text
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
                    if re!("[1-9]").test_char(d) && (d as usize - '0' as usize) <= args.len() =>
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
pub(crate) async fn internal_math(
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
        let mut nodes = parser
            .text_parser(text.clone(), env)
            .await?
            .text_nodes(text);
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
        let t: String = t.iter().collect();
        for c in re!(r"\n+", "g").replace(&t, " ").chars() {
            match c {
                '{' | '}' if !escaped => {}
                '~' if !escaped => out.push('\u{a0}'),
                c => out.push(c),
            }
            escaped = c == '\\' && !escaped;
        }
        TextPiece::Plain(out)
    };
    let math = async |t: &[char]| -> Result<TextPiece, TexError> {
        let src: String = t.iter().collect();
        let mml = parser
            .parser(Source::synthetic(&src, parser.call_span()), EnvList::new())
            .await?
            .mml();
        Ok(TextPiece::Math(node_factory::ord_atom(
            mml.map_or(Vec::new(), Mml::into_nodes),
        )))
    };
    let special = {
        let s: String = text.iter().collect();
        re!(r"\\?[${}\\]|\\\(|\\(?:eq)?ref\s*\{|\\U").test(&s)
    };
    if special {
        while i < text.len() {
            let c = text[i];
            i += 1;
            match c {
                '$' => {
                    if matching == "$" && braces == 0 {
                        parts.push(math(&text[k..i - 1]).await?);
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
                        parts.push(math(&text[k..i]).await?);
                        matching = "";
                        k = i;
                    } else if !matching.is_empty() && braces > 0 {
                        braces -= 1;
                    }
                }
                '\\' => {
                    let rest: String = text[i..].iter().collect();
                    if matching.is_empty()
                        && let Some(len) = re!(r"^(eq)?ref\s*\{").end(&rest)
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
                        parts.push(math(&text[k..i - 2]).await?);
                        matching = "";
                        k = i;
                    } else if re!(r"[${}\\]").test_char(c) && matching.is_empty() {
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
    re!(" +", "g").replace(text, " ")
}

/// `\U`'s argument, `/^\s*(?:([0-9A-F])|\{\s*([0-9A-F]+)\s*\})/`: the
/// character and the length of the argument.
fn raw_unicode(rest: &str) -> Option<(char, usize)> {
    let m = re!(r"^\s*(?:([0-9A-F])|\{\s*([0-9A-F]+)\s*\})").exec(rest)?;
    let digits = m.groups[1].as_deref().or(m.groups[2].as_deref())?;
    let code = u32::from_str_radix(digits, 16)
        .ok()
        .and_then(char::from_u32)?;
    Some((code, m.end))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `readKeyval` as MathJax 4.1.3's `ParseUtil.keyvalOptions` reads
    /// these (run in Node).
    #[test]
    fn keyvals_are_read_as_mathjax_reads_them() {
        let read = |t: &str| -> Result<Vec<(String, String)>, String> {
            read_keyval(&Source::new(t), false)
                .map(|o| o.into_iter().map(|(k, v)| (k, v.to_string())).collect())
                .map_err(|e| e.id.to_string())
        };
        let ok = |pairs: &[(&str, &str)]| -> Result<Vec<(String, String)>, String> {
            Ok(pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect())
        };
        assert_eq!(read("a=1,b=2"), ok(&[("a", "1"), ("b", "2")]));
        assert_eq!(read(" a = {x} , b"), ok(&[("a", "x"), ("b", "true")]));
        assert_eq!(read("{a=1,b=2}"), ok(&[("a", "1"), ("b", "2")]));
        assert_eq!(read("a={{x}}"), ok(&[("a", "x")]));
        assert_eq!(read("a= {x}y "), ok(&[("a", "{x}y")]));
        assert_eq!(read("a=x\\ "), ok(&[("a", "x\\ ")]));
        assert_eq!(read("a=x\\  "), ok(&[("a", "x\\ ")]));
        assert_eq!(read("k={a,b},c=d"), ok(&[("k", "a,b"), ("c", "d")]));
        assert_eq!(read("a=1,a=2,b"), ok(&[("a", "2"), ("b", "true")]));
        assert_eq!(read("a={x"), Err("ExtraOpenMissingClose".into()));
        assert_eq!(read("a=}"), Err("ExtraCloseMissingOpen".into()));
        assert_eq!(read("=v"), ok(&[("", "v")]));
        assert_eq!(read(",,a"), ok(&[("a", "true")]));
        assert_eq!(read("a = { x } "), ok(&[("a", " x ")]));
        assert_eq!(read("a={\\b}"), ok(&[("a", "\\b")]));
        // Only braces around the whole value are taken away (keyval.sty;
        // MathJax's are `L}{R`, see the departures).
        assert_eq!(read("a={L}{R}"), ok(&[("a", "{L}{R}")]));
        assert_eq!(read("a={{L}{R}}"), ok(&[("a", "{L}{R}")]));
        assert_eq!(read("a= {L} {R} "), ok(&[("a", "{L} {R}")]));
        assert_eq!(read("a={L}\\b{R}"), ok(&[("a", "{L}\\b{R}")]));
        assert_eq!(read("{a}{b}"), ok(&[("{a}{b}", "true")]));
    }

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
