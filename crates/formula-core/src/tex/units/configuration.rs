//! MathJax's `units/UnitsConfiguration.ts`.

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::parse_util::{self, Slots};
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
fn value(
    parser: &mut TexParser<'_>,
    name: &str,
    slots: &mut Slots,
) -> Result<String, crate::tex::tex_error::TexError> {
    let val = parser.get_brackets(name, false)?;
    Ok(match val.filter(|v| !v.is_empty()) {
        Some(v) => {
            let space = if flag(parser, "loose") { "~" } else { "\\," };
            format!("{}{space}", slots.put(v))
        }
        None => String::new(),
    })
}

/// `UnitsMethods.Unit`: `\units[value]{unit}`, units.sty's `\unit`: the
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
/// sets it in math (`\@UnitsNiceFrac`): the numerator one style smaller
/// (script in display and text, scriptscript in script and
/// scriptscript), raised so that its top is a full-size `M`'s; then a
/// slash, `\mkern-2mu` and `\mkern-1mu` from them; then the denominator
/// in the numerator's style, on the baseline. The raise is the difference
/// of Computer Modern's `M` heights (cmr10's, cmr7's and cmr5's
/// 6.83pt, 4.78pt and 3.42pt): 2.05pt in display and text, 1.37pt in
/// script and scriptscript, where nicefrac.sty raises as in script. The
/// font is nicefrac.sty's default, none (MathJax's is `\mathrm`). With
/// the `ugly` option, `\frac{font{num}}{font{den}}` (`\@UnitsUglyFrac`).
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
    let part = |raise: &str, style: &str| {
        format!(
            "{{\\raise{raise}{{\\{style}{font}{{{num}}}}}\\mkern-2mu/\\mkern-1mu{{\\{style}{font}{{{den}}}}}}}"
        )
    };
    let text = format!(
        "\\mathchoice{}{}{}{}",
        part(".205em", "scriptstyle"),
        part(".205em", "scriptstyle"),
        part(".137em", "scriptscriptstyle"),
        part(".137em", "scriptscriptstyle"),
    );
    expand(parser, &text, &slots)
}

fn options() -> OptionList {
    crate::options! {
        "units" => crate::options! { "loose" => false, "ugly" => false },
    }
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `UnitsConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "units",
    handler: &[(HandlerType::Macro, &["units"])],
    options,
    maps,
    ..Configuration::EMPTY
};
