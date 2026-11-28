//! MathJax's `begingroup/BegingroupMethods.ts`.

use crate::tex::stack_item::EnvProp;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, PResult};

use super::stack::with_stack;

/// `BegingroupMethods.begingroup`: `\begingroup`.
pub(crate) fn begingroup(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let options = parser.configuration;
    with_stack(options, |s| s.push(options));
    DONE
}

/// `BegingroupMethods.endgroup`: `\endgroup`.
pub(crate) fn endgroup(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let options = parser.configuration;
    with_stack(options, |s| s.pop(options)).unwrap_or(Ok(()))?;
    DONE
}

/// `BegingroupMethods.reset`: `\begingroupReset`.
pub(crate) fn reset(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let options = parser.configuration;
    with_stack(options, |s| s.reset(options));
    DONE
}

/// `BegingroupMethods.sandbox`: `\begingroupSandbox`.
pub(crate) fn sandbox(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let options = parser.configuration;
    with_stack(options, |s| s.sandbox(options));
    parser
        .stack
        .global
        .borrow_mut()
        .insert("isSandbox".into(), EnvProp::Bool(true));
    DONE
}

/// `BegingroupMethods.global`: `\global`, before one of the commands of
/// the `allowGlobal` option: the definition it makes is global.
pub(crate) fn global(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let i = parser.i;
    let cs = if parser.get_next() == Some('\\') {
        parser.i += 1;
        parser.get_cs()
    } else {
        String::new()
    };
    parser.i = i;
    let allowed = parser
        .options()
        .get("begingroup")
        .and_then(|b| b.as_map())
        .and_then(|b| b.get("allowGlobal"))
        .and_then(|a| {
            a.as_list()
                .map(|l| l.iter().any(|v| v.as_str() == Some(cs.as_str())))
        })
        .unwrap_or(false);
    if !allowed {
        return Err(TexError::new(
            "IllegalGlobal",
            "Invalid use of %1",
            &[&parser.current_cs],
        ));
    }
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("isGlobal".into(), EnvProp::Bool(true));
    DONE
}
