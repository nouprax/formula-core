//! MathJax's `bboldx/BboldxMethods.ts`.

use std::borrow::Cow;

use crate::ast::{AtomClass, Node, Span, Text};
use crate::tex::tex_parser::TexParser;
use crate::tex::token::Token;
use crate::tex::types::{Arg, DONE, PResult};

/// `getBbxFont`: of the fonts given, the one for the `bboldx` options:
/// `bfbb` (everything bold), `light`, or neither.
fn bbx_font<'a>(parser: &TexParser<'_>, normal: &'a str, light: &'a str, bfbb: &'a str) -> &'a str {
    let options = parser.options();
    let flag = |key: &str| {
        options
            .get("bboldx")
            .and_then(|b| b.as_map().and_then(|m| m.get(key)).map(|v| v.truthy()))
            .unwrap_or(false)
    };
    if flag("bfbb") {
        bfbb
    } else if flag("light") {
        light
    } else {
        normal
    }
}

/// The three fonts a command's arguments name.
fn fonts(args: &[Arg]) -> [&str; 3] {
    let at = |i: usize| args.get(i).and_then(Arg::as_str).unwrap_or("");
    [at(0), at(1), at(2)]
}

/// `ChooseFont`: `\mathbb`, `\mathbfbb`: the argument in the font for the
/// options.
pub(crate) async fn choose_font(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let [normal, light, bfbb] = fonts(args);
    let font = bbx_font(parser, normal, light, bfbb).to_string();
    crate::tex::base::methods::math_font(parser, name, &[Arg::Str(Cow::Owned(font))]).await
}

/// `ChooseTextFont`: `\textbb`, `\textbfbb` in text.
pub(crate) async fn choose_text_font(
    parser: &mut TexParser<'_>,
    name: &str,
    args: &[Arg],
) -> PResult {
    let [normal, light, bfbb] = fonts(args);
    let font = bbx_font(parser, normal, light, bfbb).to_string();
    crate::tex::textmacros::methods::text_font(parser, name, &[Arg::Str(Cow::Owned(font))]).await
}

/// A bboldx character as Unicode has it double-struck: the Greek letters
/// and delimiters it has double-struck forms of (ℾ, ℿ, ⅀, ℽ, ℼ; ⦅ ⦆, ⟦ ⟧,
/// ⟪ ⟫); the others as they are, which no Unicode font has double-struck.
fn double_struck(c: char) -> char {
    match c {
        'Γ' => 'ℾ',
        'Π' => 'ℿ',
        'Σ' => '⅀',
        'γ' => 'ℽ',
        'π' => 'ℼ',
        '(' => '⦅',
        ')' => '⦆',
        '[' => '⟦',
        ']' => '⟧',
        '\u{2329}' => '⟪',
        '\u{232A}' => '⟫',
        c => c,
    }
}

/// Puts a bboldx character, of `class`: a math symbol, or in text, text.
fn push_char(parser: &mut TexParser<'_>, token: &Token, class: AtomClass) -> PResult {
    let c = double_struck(
        token
            .char
            .as_deref()
            .and_then(|s| s.chars().next())
            .unwrap_or('\0'),
    );
    if parser.text.is_some() {
        parser.save_text();
        parser.push_node(Node::Text {
            text: Box::new(Text::plain(&c.to_string())),
            variant: None,
            span: Span::NONE,
        })?;
    } else {
        parser.push_node(Node::Symbol {
            ch: c,
            class,
            span: Span::NONE,
        })?;
    }
    DONE
}

/// The class of a bboldx delimiter: its opening ones are `\mathopen`, its
/// closing ones `\mathclose` (MathJax's are `mo`s that MathML gives
/// these classes too).
fn delimiter_class(token: &Token) -> AtomClass {
    let name = token.token.trim_start_matches('\\');
    if name.contains("bbL") {
        AtomClass::Open
    } else {
        AtomClass::Close
    }
}

/// `mathchar0miNormal`: a Greek letter or dotless letter in the normal
/// double-struck font (as `mathchar0miBold`, the light and bold ones not
/// being told apart, see [`crate::tex::node_factory::variant`]).
pub(crate) fn mathchar0mi_normal(parser: &mut TexParser<'_>, mchar: &Token) -> PResult {
    push_char(parser, mchar, AtomClass::Ord)
}

/// `delimiterNormal`: a delimiter in the normal double-struck font, not
/// stretchy.
pub(crate) fn delimiter_normal(parser: &mut TexParser<'_>, delim: &Token) -> PResult {
    push_char(parser, delim, delimiter_class(delim))
}

/// `mathchar0miBold`: a Greek letter or dotless letter in the bold
/// double-struck font.
pub(crate) fn mathchar0mi_bold(parser: &mut TexParser<'_>, mchar: &Token) -> PResult {
    push_char(parser, mchar, AtomClass::Ord)
}

/// `delimiterBold`: a delimiter in the bold double-struck font.
pub(crate) fn delimiter_bold(parser: &mut TexParser<'_>, delim: &Token) -> PResult {
    push_char(parser, delim, delimiter_class(delim))
}
