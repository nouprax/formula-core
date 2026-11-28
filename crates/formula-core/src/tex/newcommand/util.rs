//! MathJax's `newcommand/NewcommandUtil.ts`.

use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::token::Macro;
use crate::tex::token_map::{CommandMap, MacroMethod};
use crate::tex::types::Arg;
use crate::tex::unit_util;

/// `NewcommandTables`.
pub const NEW_DELIMITER: &str = "new-Delimiter";
pub const NEW_COMMAND: &str = "new-Command";
pub const NEW_ENVIRONMENT: &str = "new-Environment";

/// `GetCsNameArgument`: a control sequence's name, from an argument
/// (`{\cs}`, `\cs`).
pub fn get_cs_name_argument(parser: &mut TexParser<'_>, name: &str) -> Result<String, TexError> {
    let mut cs = unit_util::trim_spaces(&parser.get_arg(name)?);
    if let Some(rest) = cs.strip_prefix('\\') {
        cs = rest.to_string();
    }
    let ok = {
        let mut chars = cs.chars();
        match (chars.next(), chars.next()) {
            (Some(_), None) => true,
            (Some(_), Some(_)) => cs.bytes().all(|b| b.is_ascii_alphabetic()),
            _ => false,
        }
    };
    if !ok {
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
pub fn check_protected_macros(parser: &TexParser<'_>, cs: &str) -> Result<(), TexError> {
    let protected = parser
        .options()
        .get("protectedMacros")
        .and_then(|p| p.as_list().map(|l| l.iter().any(|m| m.as_str() == Some(cs))))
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
pub fn add_macro(parser: &mut TexParser<'_>, cs: &str, func: MacroMethod, attr: Vec<Arg>) -> Result<(), TexError> {
    check_protected_macros(parser, cs)?;
    let handlers = parser.configuration.handlers();
    let Some(map) = handlers.retrieve(NEW_COMMAND) else {
        return Err(TexError::new("NoNewcommand", "The newcommand package is not loaded", &[]));
    };
    let Some(map) = map.as_any().downcast_ref::<CommandMap>() else {
        return Err(TexError::new("NoNewcommand", "The newcommand package is not loaded", &[]));
    };
    map.0.map.add(cs.to_string(), Macro::new(cs.to_string(), func, attr));
    parser.stack.env().borrow_mut().remove("isGlobal");
    Ok(())
}
