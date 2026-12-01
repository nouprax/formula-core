//! MathJax's `extpfeil` package (`extpfeil/ExtpfeilConfiguration.ts`).

#![allow(unused_imports)]

use crate::ast::Node;
use crate::tex::base::methods::math_field;
use crate::tex::configuration::Configuration;
use crate::tex::enclose_util::EncloseOptions;
use crate::tex::map_handler::MapHandler;
use crate::tex::regexp::re;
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
    if !re!(r"^\\([a-z]+|.)$", "i").test(&cs) {
        return Err(TexError::new(
            "NewextarrowArg1",
            "First argument to %1 must be a control sequence name",
            &[name],
        ));
    }
    let Some(space) = re!(r"^(\d+),(\d+)$").exec(&space) else {
        return Err(TexError::new(
            "NewextarrowArg2",
            "Second argument to %1 must be two integers separated by a comma",
            &[name],
        ));
    };
    // `parseInt(chr)`: hexadecimal after `0x`.
    let code = re!("^(\\d+|0x[0-9A-F]+)$", "i")
        .test(&chr)
        .then(|| match chr.get(..2) {
            Some("0x" | "0X") => u32::from_str_radix(&chr[2..], 16).ok(),
            _ => chr.parse::<u32>().ok(),
        })
        .flatten();
    let Some(code) = code else {
        return Err(TexError::new(
            "NewextarrowArg3",
            "Third argument to %1 must be a unicode character number",
            &[name],
        ));
    };
    let (l, r): (f64, f64) = (
        space.get(1).parse().unwrap_or(0.0),
        space.get(2).parse().unwrap_or(0.0),
    );
    crate::tex::newcommand::util::add_macro(
        parser,
        &cs[1..],
        crate::tex::types::deep!(crate::tex::ams::methods::x_arrow),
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
