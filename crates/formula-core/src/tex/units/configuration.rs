//! MathJax's `units/UnitsConfiguration.ts`.

use std::sync::LazyLock;

use crate::ast::{Node, Span};
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::node_factory::{self, Mml};
use crate::tex::options::{OptValue, OptionList};
use crate::tex::parse_util::{self, Slots};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::mappings;

/// The `units` option `key` (`loose`, `ugly`).
fn flag(parser: &TexParser<'_>, key: &str) -> bool {
    parser
        .options()
        .get("units")
        .and_then(|u| u.as_map().and_then(|m| m.get(key)).map(OptValue::truthy))
        .unwrap_or(false)
}

/// Puts `text` in place of the command, as its expansion.
fn expand(parser: &mut TexParser<'_>, text: &str, slots: &Slots) -> PResult {
    let at = parser.call_span();
    let rest = parser.rest();
    let spliced = parse_util::add_args(parser, &slots.fill(text, at), &rest)?;
    parser.splice(spliced);
    parse_util::check_max_macros(parser, true)?;
    DONE
}

/// The value before a unit (`[value]`), if one is given: the value and
/// the space after it, `~` with the `loose` option and `\,` without.
fn value(parser: &mut TexParser<'_>, name: &str, slots: &mut Slots) -> Result<String, TexError> {
    let val = parser.get_brackets(name, false)?;
    Ok(match val.filter(|v| !v.is_empty()) {
        Some(v) => {
            let space = if flag(parser, "loose") { "~" } else { "\\," };
            format!("{}{space}", slots.put(v))
        }
        None => String::new(),
    })
}

/// `UnitsMethods.Unit`: `\units[value]{unit}`, and units.sty's `\unit`: the
/// unit upright, after the value.
pub(crate) fn unit(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let mut slots = Slots::default();
    let val = value(parser, name, &mut slots)?;
    let dim = slots.put(parser.get_arg(name)?);
    expand(parser, &format!("{val}\\mathrm{{{dim}}}"), &slots)
}

/// `UnitsMethods.UnitFrac`: `\unitfrac[value]{num}{den}`: a nice fraction
/// of upright units, after the value.
pub(crate) fn unit_frac(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let mut slots = Slots::default();
    let val = value(parser, name, &mut slots)?;
    let num = slots.put(parser.get_arg(name)?);
    let den = slots.put(parser.get_arg(name)?);
    expand(
        parser,
        &format!("{val}\\nicefrac[\\mathrm]{{{num}}}{{{den}}}"),
        &slots,
    )
}

/// `UnitsMethods.NiceFrac`: `\nicefrac[font]{num}{den}`, as nicefrac.sty
/// sets it in math (`\@UnitsNiceFrac`): [`Node::NiceFrac`] of `font{num}`
/// and `font{den}`, each parsed once (as MathJax parses them, in parsers
/// of their own), which layout sets in the style it is in. The font is
/// nicefrac.sty's default, none (MathJax's is `\mathrm`). With the `ugly`
/// option, `\frac{font{num}}{font{den}}` (`\@UnitsUglyFrac`).
pub(crate) fn nice_frac(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let mut slots = Slots::default();
    let font = parser
        .get_brackets(name, false)?
        .map(|f| slots.put(f))
        .unwrap_or_default();
    let num = slots.put(parser.get_arg(name)?);
    let den = slots.put(parser.get_arg(name)?);
    if flag(parser, "ugly") {
        return expand(
            parser,
            &format!("\\frac{{{font}{{{num}}}}}{{{font}{{{den}}}}}"),
            &slots,
        );
    }
    let at = parser.call_span();
    let part = |arg: &str| -> Result<Node, TexError> {
        let text = slots.fill(&format!("{font}{{{arg}}}"), at);
        let env = parser.stack.env().borrow().clone();
        let mml = TexParser::new(text, &env, parser.configuration)?.mml();
        Ok(node_factory::ord_atom(
            mml.map_or(Vec::new(), Mml::into_nodes),
        ))
    };
    let num = part(&num)?;
    let den = part(&den)?;
    parser.push_node(Node::NiceFrac {
        num: Box::new(num),
        den: Box::new(den),
        span: Span::NONE,
    })?;
    DONE
}

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "units" => crate::options! { "loose" => false, "ugly" => false },
        }
    });
    &OPTIONS
}

/// `units-tex`: units.sty's name for MathJax's `\units`.
static UNITS_TEX: LazyLock<std::collections::HashMap<&'static str, crate::tex::token::Macro>> =
    LazyLock::new(|| crate::tex::token_map::macro_map(&[("unit", unit as _, &[])]));

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "units-tex",
        Some(&*UNITS_TEX),
    )));
}

/// `UnitsConfiguration`, with `units-tex`, units.sty's `\unit`, which
/// MathJax names `\units`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "units",
    handler: &[(HandlerType::Macro, &["units", "units-tex"])],
    options,
    maps,
    ..Configuration::EMPTY
};
