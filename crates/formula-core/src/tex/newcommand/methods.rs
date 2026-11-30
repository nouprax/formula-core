//! MathJax's `newcommand/NewcommandMethods.ts`.

use crate::tex::parse_util;
use crate::tex::regexp::re;
use crate::tex::source::Source;
use crate::tex::stack_item::{EnvProp, StackItem};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::token_map::{CharacterMap, DelimiterMap, Entry};
use crate::tex::types::{Arg, DONE, HandlerType, PResult, ParseResult};
use crate::tex::unit_util;

use super::util::{self, Template};

/// An optional string argument as an [`Arg`]: `Null` if there is none.
fn opt(s: Option<String>) -> Arg {
    s.map_or(Arg::Null, Arg::from)
}

/// Pushes the `null` item definitions end with.
fn null(parser: &mut TexParser<'_>) -> Result<(), TexError> {
    let item = parser.item_factory_create("null");
    parser.push(item)
}

/// `NewCommand`: `\newcommand{\cs}[n][default]{definition}` (and
/// `\renewcommand`).
pub(crate) fn new_command(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = util::get_cs_name_argument(parser, name)?;
    let n = util::get_arg_count(parser, name)?;
    let default = parser.get_brackets(name, false)?.map(|s| s.to_string());
    let def = parser.get_arg(name)?.to_string();
    util::add_macro(
        parser,
        &cs,
        crate::tex::base::methods::r#macro,
        vec![def.into(), opt(n), opt(default)],
    )?;
    null(parser)?;
    DONE
}

/// `NewEnvironment`: `\newenvironment{name}[n][default]{begin}{end}`.
pub(crate) fn new_environment(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let env = unit_util::trim_spaces(&parser.get_arg(name)?);
    let n = util::get_arg_count(parser, name)?;
    let default = parser.get_brackets(name, false)?.map(|s| s.to_string());
    let bdef = parser.get_arg(name)?.to_string();
    let edef = parser.get_arg(name)?.to_string();
    util::add_environment(
        parser,
        &env,
        crate::tex::types::deep!(env begin_env),
        vec![
            Arg::Bool(true),
            bdef.into(),
            edef.into(),
            opt(n),
            opt(default),
        ],
    )?;
    null(parser)?;
    DONE
}

/// `MacroDef`: `\def\cs<parameters>{definition}`.
pub(crate) fn macro_def(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = util::get_cs_name(parser, name)?;
    let params = util::get_template(parser, name, &format!("\\{cs}"))?;
    let def = parser.get_arg(name)?.to_string();
    match params {
        Template::Count(n) => util::add_macro(
            parser,
            &cs,
            crate::tex::base::methods::r#macro,
            vec![def.into(), Arg::Num(n as f64)],
        )?,
        Template::Params(n, params) => {
            let mut attr = vec![Arg::from(def), Arg::from(n.to_string())];
            attr.extend(params.into_iter().map(opt));
            util::add_macro(parser, &cs, macro_with_template, attr)?;
        }
    }
    null(parser)?;
    DONE
}

/// `Let`: `\let\cs=token`: `\cs` is what `token` is now.
pub(crate) fn r#let(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = util::get_cs_name(parser, name)?;
    let mut c = parser.get_next();
    if c == Some('=') {
        parser.i += 1;
        c = parser.get_next();
    }
    null(parser)?;
    if c == Some('\\') {
        let other = util::get_cs_name(parser, name)?;
        if cs == other {
            return DONE;
        }
        let handlers = parser.configuration.handlers();
        let map = handlers
            .get(HandlerType::Macro)
            .and_then(|h| h.applicable(&other));
        if let Some(map) = map {
            match map.lookup(&other) {
                Some(Entry::Macro(m)) => {
                    util::add_macro_token(parser, &cs, m.func, m.args.to_vec(), &m.token)?;
                    return DONE;
                }
                Some(Entry::Token(_))
                    if map.as_any().is::<CharacterMap>() && !map.as_any().is::<DelimiterMap>() =>
                {
                    let map_name = map.name().to_string();
                    util::add_macro(
                        parser,
                        &cs,
                        util::let_character,
                        vec![map_name.into(), other.into()],
                    )?;
                    return DONE;
                }
                _ => {}
            }
        }
        let delim = handlers
            .get(HandlerType::Delimiter)
            .and_then(|h| h.lookup(&format!("\\{other}")));
        if let Some(Entry::Token(token)) = delim {
            util::add_delimiter(parser, &format!("\\{cs}"), token.char, token.attributes)?;
            return DONE;
        }
        util::check_protected_macros(parser, &cs)?;
        util::undefine_macro(parser, &cs)?;
        util::undefine_delimiter(parser, &format!("\\{cs}"))?;
        return DONE;
    }
    let ch = parser.peek_char().unwrap_or(' ');
    parser.i += ch.len_utf8();
    let ch = ch.to_string();
    let delim = parser
        .configuration
        .handlers()
        .get(HandlerType::Delimiter)
        .and_then(|h| h.lookup(&ch));
    if let Some(Entry::Token(token)) = delim {
        util::add_delimiter(parser, &format!("\\{cs}"), token.char, token.attributes)?;
        return DONE;
    }
    util::add_macro(
        parser,
        &cs,
        crate::tex::base::methods::r#macro,
        vec![ch.into()],
    )?;
    DONE
}

/// `MacroWithTemplate`: a `\def` with delimited parameters:
/// `[text, n, params...]`.
pub(crate) fn macro_with_template(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let at = parser.call_span();
    let mut text = Source::synthetic(args.first().and_then(Arg::as_str).unwrap_or(""), at);
    let count = args.get(1).and_then(Arg::as_num).unwrap_or(0.0) as usize;
    let params: Vec<Option<&str>> = args
        .get(2..)
        .unwrap_or(&[])
        .iter()
        .map(Arg::as_str)
        .collect();
    if !params.is_empty() {
        parser.get_next();
        if let Some(first) = params[0]
            && !first.is_empty()
            && !util::match_param(parser, first)
        {
            return Err(TexError::new(
                "MismatchUseDef",
                "Use of %1 doesn't match its definition",
                &[name],
            ));
        }
        if count > 0 {
            let mut values = Vec::new();
            for i in 0..count {
                values.push(util::get_parameter(
                    parser,
                    name,
                    params.get(i + 1).copied().flatten(),
                )?);
            }
            text = parse_util::substitute_args(parser, &values, &text)?;
        }
    }
    parser.splice_args(&text)?;
    parse_util::check_max_macros(parser, true)?;
    DONE
}

/// `BeginEnv`: a user's environment, `[bdef, edef, n, default]`: at
/// `\begin`, its begin text in place, and a `beginEnv` item; at `\end`, its
/// end text parsed, and an `end` item.
pub(crate) async fn begin_env(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let name = begin.get_name();
    let at = parser.call_span();
    let mut bdef = Source::synthetic(args.first().and_then(Arg::as_str).unwrap_or(""), at);
    let mut edef = Source::synthetic(args.get(1).and_then(Arg::as_str).unwrap_or(""), at);
    let n = args.get(2).and_then(Arg::as_num).unwrap_or(0.0) as usize;
    let default = args.get(3).and_then(Arg::as_str).map(String::from);
    let closing = parser
        .stack
        .env_get("closing")
        .and_then(|c| c.as_str().map(String::from));
    if closing.as_deref() == Some(name.as_str()) {
        parser.stack.env().borrow_mut().remove("closing");
        let open = parser
            .stack
            .global
            .borrow()
            .get("beginEnv")
            .and_then(EnvProp::as_num)
            .unwrap_or(0.0);
        if open > 0.0 {
            parser
                .stack
                .global
                .borrow_mut()
                .insert("beginEnv".into(), EnvProp::Num(open - 1.0));
            if !edef.is_empty() {
                // `addArgs(parser, string.slice(0, i), edef)`: its space
                // goes after what is before `i`, its length counts all.
                let before = &parser.string()[..parser.i.min(parser.string().len())];
                let mut text = Source::default();
                if re!("^[a-z]", "i").test(&edef) && parse_util::ends_with_control_word(before) {
                    let at = parser.string().byte_span(parser.i.saturating_sub(1));
                    text.push_str_at(" ", at);
                }
                text.push(&edef);
                parse_util::check_buffer(parser, parser.i + text.len())?;
                parser
                    .parse_apart(text, async |parser| parser.parse_all().await)
                    .await?;
            }
        }
        let mut end = parser.item_factory_create("end");
        end.base_mut().set_property("name", name);
        return Ok(ParseResult::Item(end));
    }
    if n > 0 {
        let mut values = Vec::new();
        if let Some(default) = default {
            let optional = parser.get_brackets(&format!("\\begin{{{name}}}"), false)?;
            values.push(optional.unwrap_or_else(|| Source::synthetic(&default, at)));
        }
        while values.len() < n {
            values.push(parser.get_arg(&format!("\\begin{{{name}}}"))?);
        }
        bdef = parse_util::substitute_args(parser, &values, &bdef)?;
        edef = parse_util::substitute_args(parser, &[], &edef)?;
    }
    let _ = edef;
    parser.splice_args(&bdef)?;
    let count = parser
        .stack
        .global
        .borrow()
        .get("beginEnv")
        .and_then(EnvProp::as_num)
        .unwrap_or(0.0);
    parser
        .stack
        .global
        .borrow_mut()
        .insert("beginEnv".into(), EnvProp::Num(count + 1.0));
    let mut item = parser.item_factory_create("beginEnv");
    item.base_mut().set_property("name", name);
    Ok(ParseResult::Item(item))
}
