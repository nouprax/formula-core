//! MathJax's `extpfeil` package (`extpfeil/ExtpfeilConfiguration.ts`).

#![allow(unused_imports)]

use crate::ast::Node;
use crate::tex::base::methods::math_field;
use crate::tex::configuration::Configuration;
use crate::tex::enclose_util::EncloseOptions;
use crate::tex::map_handler::MapHandler;
use crate::tex::stack_item::EnvProp;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::mappings;

/// `ExtpfeilMethods.NewExtArrow`: `\Newextarrow{\cs}{l,r}{char}`: an
/// extensible arrow like extpfeil's.
pub(crate) fn new_ext_arrow(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = parser.get_arg(name)?.to_string();
    let space = parser.get_arg(name)?.to_string();
    let chr = parser.get_arg(name)?.to_string();
    // `\` and a name: one character, or letters.
    let named = cs.strip_prefix('\\').filter(|n| {
        !n.is_empty() && (n.chars().count() == 1 || n.bytes().all(|b| b.is_ascii_alphabetic()))
    });
    if named.is_none() {
        return Err(TexError::new(
            "NewextarrowArg1",
            "First argument to %1 must be a control sequence name",
            &[name],
        ));
    }
    let parts: Vec<&str> = space.split(',').collect();
    let ok = parts.len() == 2
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    if !ok {
        return Err(TexError::new(
            "NewextarrowArg2",
            "Second argument to %1 must be two integers separated by a comma",
            &[name],
        ));
    }
    let code = match chr.strip_prefix("0x").or_else(|| chr.strip_prefix("0X")) {
        Some(hex) if !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()) => {
            u32::from_str_radix(hex, 16).ok()
        }
        Some(_) => None,
        None => chr
            .parse::<u32>()
            .ok()
            .filter(|_| !chr.is_empty() && chr.bytes().all(|b| b.is_ascii_digit())),
    };
    let Some(code) = code else {
        return Err(TexError::new(
            "NewextarrowArg3",
            "Third argument to %1 must be a unicode character number",
            &[name],
        ));
    };
    let (l, r): (f64, f64) = (
        parts[0].trim().parse().unwrap_or(0.0),
        parts[1].trim().parse().unwrap_or(0.0),
    );
    crate::tex::newcommand::util::add_macro(
        parser,
        &cs[1..],
        crate::tex::ams::methods::x_arrow,
        vec![
            Arg::Num(f64::from(code)),
            Arg::Num(l),
            Arg::Num(r),
            Arg::Bool(true),
        ],
    )?;
    DONE
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// The `extpfeil` package's configuration.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "extpfeil",
    handler: &[(HandlerType::Macro, &["extpfeil"])],
    maps,
    config: Some((
        crate::tex::newcommand::configuration::newcommand_config,
        None,
    )),
    ..Configuration::EMPTY
};
