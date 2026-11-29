//! MathJax's `newcommand/NewcommandUtil.ts`.

use crate::tex::regexp::re;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::token::Macro;
use crate::tex::token_map::{CommandMap, MacroMethod};
use crate::tex::types::Arg;
use crate::tex::unit_util;

/// `NewcommandTables`.
pub(crate) const NEW_DELIMITER: &str = "new-Delimiter";
pub(crate) const NEW_COMMAND: &str = "new-Command";
pub(crate) const NEW_ENVIRONMENT: &str = "new-Environment";

/// `GetCsNameArgument`: a control sequence's name, from an argument
/// (`{\cs}`, `\cs`).
pub(crate) fn get_cs_name_argument(
    parser: &mut TexParser<'_>,
    name: &str,
) -> Result<String, TexError> {
    let mut cs = unit_util::trim_spaces(&parser.get_arg(name)?);
    if let Some(rest) = cs.strip_prefix('\\') {
        cs = rest.to_string();
    }
    if !re!("^(.|[a-z]+)$", "i").test(&cs) {
        return Err(TexError::new(
            "IllegalControlSequenceName",
            "Illegal control sequence name for %1",
            &[name],
        ));
    }
    check_protected_macros(parser, &cs)?;
    Ok(cs)
}

/// `checkProtectedMacros`.
pub(crate) fn check_protected_macros(parser: &TexParser<'_>, cs: &str) -> Result<(), TexError> {
    let protected = parser
        .options()
        .get("protectedMacros")
        .and_then(|p| {
            p.as_list()
                .map(|l| l.iter().any(|m| m.as_str() == Some(cs)))
        })
        .unwrap_or(false);
    if protected {
        return Err(TexError::new(
            "ProtectedMacro",
            "The control sequence %1 can't be redefined",
            &[&format!("\\{cs}")],
        ));
    }
    Ok(())
}

/// `addMacro`: defines `\cs`, parsed by `func` with `attr`.
pub(crate) fn add_macro(
    parser: &mut TexParser<'_>,
    cs: &str,
    func: MacroMethod,
    attr: Vec<Arg>,
) -> Result<(), TexError> {
    add_macro_token(parser, cs, func, attr, "")
}

use std::borrow::Cow;

use crate::tex::source::Source;
use crate::tex::token::Token;
use crate::tex::token_map::{DelimiterMap, EnvMethod, EnvironmentMap};
use crate::tex::types::HandlerType;

/// `GetCSname`: the control sequence after `\def`, `\let`.
pub(crate) fn get_cs_name(parser: &mut TexParser<'_>, cmd: &str) -> Result<String, TexError> {
    if parser.get_next() != Some('\\') {
        return Err(TexError::new(
            "MissingCS",
            "%1 must be followed by a control sequence",
            &[cmd],
        ));
    }
    let cs = unit_util::trim_spaces(&parser.get_arg(cmd)?);
    let cs = cs.get(1..).unwrap_or("").to_string();
    check_protected_macros(parser, &cs)?;
    Ok(cs)
}

/// `GetArgCount`: `[n]`, a number of parameters.
pub(crate) fn get_arg_count(
    parser: &mut TexParser<'_>,
    name: &str,
) -> Result<Option<String>, TexError> {
    let Some(n) = parser.get_brackets(name, false)? else {
        return Ok(None);
    };
    let n = unit_util::trim_spaces(&n);
    if n.is_empty() {
        return Ok(Some(n));
    }
    if !re!("^[0-9]+$").test(&n) {
        return Err(TexError::new(
            "IllegalParamNumber",
            "Illegal number of parameters specified in %1",
            &[name],
        ));
    }
    Ok(Some(n))
}

/// What `\def`'s parameter text is: a number of undelimited parameters, or
/// the number and the text before and after each (`None` where there is
/// none).
pub(crate) enum Template {
    Count(usize),
    Params(usize, Vec<Option<String>>),
}

/// `GetTemplate`.
pub(crate) fn get_template(
    parser: &mut TexParser<'_>,
    cmd: &str,
    cs: &str,
) -> Result<Template, TexError> {
    parser.get_next();
    let mut params: Vec<Option<String>> = Vec::new();
    let mut n = 0usize;
    let mut i = parser.i;
    let set = |params: &mut Vec<Option<String>>, n: usize, text: String| {
        if params.len() <= n {
            params.resize(n + 1, None);
        }
        params[n] = Some(text);
    };
    while parser.i < parser.string().len() {
        let c = parser.get_next();
        match c {
            Some('#') => {
                if i != parser.i {
                    let text = parser.string()[i..parser.i].to_string();
                    set(&mut params, n, text);
                }
                parser.i += 1;
                let d = parser.peek_char();
                let Some(d) = d.filter(|&d| re!("^[1-9]$").test_char(d)) else {
                    return Err(TexError::new(
                        "CantUseHash2",
                        "Illegal use of # in template for %1",
                        &[cs],
                    ));
                };
                n += 1;
                if d as usize - '0' as usize != n {
                    return Err(TexError::new(
                        "SequentialParam",
                        "Parameters for %1 must be numbered sequentially",
                        &[cs],
                    ));
                }
                i = parser.i + 1;
            }
            Some('{') => {
                if i != parser.i {
                    let text = parser.string()[i..parser.i].to_string();
                    set(&mut params, n, text.clone());
                    let before_empty = params[..n]
                        .iter()
                        .all(|p| p.as_deref().is_none_or(str::is_empty));
                    if re!("^ +").replace(&text, "").is_empty() && before_empty {
                        return Ok(Template::Count(n));
                    }
                }
                return Ok(if params.is_empty() {
                    Template::Count(n)
                } else {
                    Template::Params(n, params)
                });
            }
            _ => {}
        }
        parser.i += parser.peek_char().map_or(1, char::len_utf8);
    }
    Err(TexError::new(
        "MissingReplacementString",
        "Missing replacement string for definition of %1",
        &[cmd],
    ))
}

/// `GetParameter`: a parameter delimited by `param` (undelimited if
/// `None`).
pub(crate) fn get_parameter(
    parser: &mut TexParser<'_>,
    name: &str,
    param: Option<&str>,
) -> Result<Source, TexError> {
    let Some(param) = param else {
        return parser.get_arg(name);
    };
    let mut i = parser.i;
    let mut j = 0usize;
    let mut has_braces = false;
    while parser.i < parser.string().len() {
        let c = parser.peek_char().unwrap_or('\0');
        if c == '{' {
            has_braces = parser.i == i;
            parser.get_arg(name)?;
            j = parser.i - i;
        } else if match_param(parser, param) {
            if has_braces {
                i += 1;
                j -= 2;
            }
            return Ok(parser.string().slice(i..i + j));
        } else if c == '\\' {
            parser.i += 1;
            has_braces = false;
            let rest = &parser.string()[parser.i..];
            // `parser.i += match[0].length`: the match's length in UTF-16
            // units, from here (a line terminator `.` passed over is one
            // unit), to the end of the character it ends in.
            if let Some((a, b)) = re!("[a-z]+|.", "i").find(rest).and_then(|m| m[0]) {
                let mut units = rest[a..b].encode_utf16().count();
                let mut len = 0;
                for c in rest.chars() {
                    if units == 0 {
                        break;
                    }
                    units = units.saturating_sub(c.len_utf16());
                    len += c.len_utf8();
                }
                parser.i += len;
            }
            j = parser.i - i;
        } else {
            parser.i += c.len_utf8();
            j += c.len_utf8();
            has_braces = false;
        }
    }
    Err(TexError::new(
        "RunawayArgument",
        "Runaway argument for %1?",
        &[name],
    ))
}

/// `MatchParam`: whether `param` is next (and is not the start of a
/// longer control word), going past it if it is.
pub(crate) fn match_param(parser: &mut TexParser<'_>, param: &str) -> bool {
    let s = &parser.string()[parser.i..];
    if !s.starts_with(param) {
        return false;
    }
    if re!(r"\\[a-z]+$", "i").test(param)
        && s[param.len()..]
            .chars()
            .next()
            .is_some_and(|c| re!("[a-z]", "i").test_char(c))
    {
        return false;
    }
    parser.i += param.len();
    true
}

/// The error for newcommand's maps missing.
fn not_loaded() -> TexError {
    TexError::new("NoNewcommand", "The newcommand package is not loaded", &[])
}

/// `checkGlobal(parser, tokens, maps)`: the maps the definitions of
/// `tokens` go in, by name: the innermost group's (`handlers.retrieve`),
/// or, after `\global`, begingroup's global ones (the tokens taken out of
/// the groups' maps).
fn check_global(
    parser: &TexParser<'_>,
    tokens: &[&str],
    maps: &[&str],
) -> Result<Vec<std::rc::Rc<dyn crate::tex::token_map::TokenMap>>, TexError> {
    let global = parser.stack.env_get("isGlobal").is_some_and(|g| g.truthy());
    let options = parser.configuration;
    let found = if global {
        crate::tex::begingroup::stack::with_stack(options, |s| {
            s.check_global(options, tokens, maps)
        })
    } else {
        None
    };
    let found = match found {
        Some(found) => found,
        None => {
            let handlers = options.handlers();
            maps.iter()
                .map(|name| handlers.retrieve(name).ok_or_else(not_loaded))
                .collect::<Result<_, _>>()?
        }
    };
    if found.len() != maps.len() {
        return Err(not_loaded());
    }
    Ok(found)
}

/// A map of definitions as its type.
fn map_as<T: 'static>(
    map: &std::rc::Rc<dyn crate::tex::token_map::TokenMap>,
) -> Result<&T, TexError> {
    map.as_any().downcast_ref::<T>().ok_or_else(not_loaded)
}

/// `addDelimiter`: `\cs` is the delimiter `char`.
pub(crate) fn add_delimiter(
    parser: &mut TexParser<'_>,
    cs: &str,
    char: Option<Cow<'static, str>>,
    attributes: Option<crate::tex::token::Attributes>,
) -> Result<(), TexError> {
    let name = &cs[1..];
    check_protected_macros(parser, name)?;
    let maps = check_global(parser, &[name, cs], &[NEW_COMMAND, NEW_DELIMITER])?;
    map_as::<CommandMap>(&maps[0])?.0.map.remove(name);
    map_as::<DelimiterMap>(&maps[1])?
        .0
        .map
        .add(cs.to_string(), Token::new(cs.to_string(), char, attributes));
    parser.stack.env().borrow_mut().remove("isGlobal");
    Ok(())
}

/// `addMacro` with the token the macro gives its method.
pub(crate) fn add_macro_token(
    parser: &mut TexParser<'_>,
    cs: &str,
    func: MacroMethod,
    attr: Vec<Arg>,
    token: &str,
) -> Result<(), TexError> {
    check_protected_macros(parser, cs)?;
    let macros = check_global(parser, &[cs], &[NEW_COMMAND])?;
    undefine_delimiter(parser, &format!("\\{cs}"))?;
    let token = if token.is_empty() { cs } else { token };
    map_as::<CommandMap>(&macros[0])?
        .0
        .map
        .add(cs.to_string(), Macro::new(token.to_string(), func, attr));
    parser.stack.env().borrow_mut().remove("isGlobal");
    Ok(())
}

/// `addEnvironment`.
pub(crate) fn add_environment(
    parser: &mut TexParser<'_>,
    env: &str,
    func: EnvMethod,
    attr: Vec<Arg>,
) -> Result<(), TexError> {
    let envs = check_global(parser, &[env], &[NEW_ENVIRONMENT])?;
    map_as::<EnvironmentMap>(&envs[0])?
        .map
        .add(env.to_string(), Macro::new(env.to_string(), func, attr));
    parser.stack.env().borrow_mut().remove("isGlobal");
    Ok(())
}

/// A macro that is undefined: its maps say to fall back.
fn undefined(_parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> crate::tex::types::PResult {
    Ok(crate::tex::types::ParseResult::Fallback)
}

/// `undefineMacro`.
pub(crate) fn undefine_macro(parser: &mut TexParser<'_>, cs: &str) -> Result<(), TexError> {
    let macros = check_global(parser, &[cs], &[NEW_COMMAND])?;
    let macros = map_as::<CommandMap>(&macros[0])?;
    macros.0.map.remove(cs);
    let defined = parser
        .configuration
        .handlers()
        .get(HandlerType::Macro)
        .is_some_and(|h| h.applicable(cs).is_some());
    if defined {
        macros.0.map.add(
            cs.to_string(),
            Macro::new(cs.to_string(), undefined, Vec::new()),
        );
        undefine_delimiter(parser, &format!("\\{cs}"))?;
    }
    parser.stack.env().borrow_mut().remove("isGlobal");
    Ok(())
}

/// `undefineDelimiter`.
pub(crate) fn undefine_delimiter(parser: &mut TexParser<'_>, cs: &str) -> Result<(), TexError> {
    let delims = check_global(parser, &[cs], &[NEW_DELIMITER])?;
    let delims = map_as::<DelimiterMap>(&delims[0])?;
    delims.0.map.remove(cs);
    let defined = parser
        .configuration
        .handlers()
        .get(HandlerType::Delimiter)
        .is_some_and(|h| h.applicable(cs).is_some());
    if defined {
        delims
            .0
            .map
            .add(cs.to_string(), Token::new(cs.to_string(), None, Some(&[])));
    }
    parser.stack.env().borrow_mut().remove("isGlobal");
    Ok(())
}

/// The character map `name`'s method for a token `\let` copied
/// (`(p) => map.parser(p, macro)`): `args` are the map's name and the
/// token's name.
pub(crate) fn let_character(
    parser: &mut TexParser<'_>,
    _name: &str,
    args: &[Arg],
) -> crate::tex::types::PResult {
    let map = args.first().and_then(Arg::as_str).unwrap_or("");
    let token = args.get(1).and_then(Arg::as_str).unwrap_or("");
    let map = parser.configuration.configuration().registry.get_map(map);
    match map {
        Some(map) => Ok(map
            .parse(parser, token)?
            .unwrap_or(crate::tex::types::ParseResult::Done(false))),
        None => Ok(crate::tex::types::ParseResult::Done(false)),
    }
}
