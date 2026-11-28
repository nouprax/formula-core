//! MathJax's `ams/AmsConfiguration.ts`.

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::tags::{NoTags, Tags};
use crate::tex::types::HandlerType;

use super::mappings;

/// `AmsTags`.
fn ams_tags() -> Box<dyn Tags> {
    Box::new(NoTags::default())
}

/// ams's options.
fn options() -> OptionList {
    crate::options! {
        "multlineWidth" => "",
        "ams" => crate::options! {
            "operatornamePattern" => OptValue::Str("/^[-*a-zA-Z0-9]+/".into()),
            "multlineWidth" => "100%",
            "multlineIndent" => "1em",
        },
    }
}

use crate::tex::types::Arg;
use std::borrow::Cow;

/// amsmath.dtx's `\pod`, `\pmod`, `\mod` (`\if@display` as a
/// `\mathchoice`, as MathJax has it), `\operator@font` as `\rm`; `\bmod`
/// with its `\penalty900`.
static AMSMATH_TABLE: crate::tex::token_map::MacroTable<crate::tex::token_map::MacroMethod> = &[
    (
        "pod",
        crate::tex::base::methods::r#macro as _,
        &[
            Arg::Str(Cow::Borrowed(
                "\\allowbreak\\mathchoice{\\mkern18mu}{\\mkern8mu}{\\mkern8mu}{\\mkern8mu}(#1)",
            )),
            Arg::Num(1.0),
        ],
    ),
    (
        "pmod",
        crate::tex::base::methods::r#macro as _,
        &[
            Arg::Str(Cow::Borrowed("\\pod{\\mathord{\\rm mod}\\mkern6mu #1}")),
            Arg::Num(1.0),
        ],
    ),
    (
        "mod",
        crate::tex::base::methods::r#macro as _,
        &[
            Arg::Str(Cow::Borrowed(
                "\\allowbreak\\mathchoice{\\mkern18mu}{\\mkern12mu}{\\mkern12mu}{\\mkern12mu}\\mathord{\\rm mod}\\,\\,#1",
            )),
            Arg::Num(1.0),
        ],
    ),
    ("bmod", super::methods::bmod as _, &[]),
    // amsbsy's `\pmb` (MathJax's is `\rlap{#1}\kern1px{#1}`).
    ("pmb", super::methods::pmb as _, &[]),
    // amsopn.sty's: `\operator@font lim` (set as `\lim` is) with a line or
    // arrow under or over it, in a `\mathop` (MathJax's is `\mmlToken{mi}`).
    (
        "varliminf",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\mathop{\\underline{\\lim}}"))],
    ),
    (
        "varlimsup",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\mathop{\\overline{\\lim}}"))],
    ),
    (
        "varinjlim",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed(
            "\\mathop{\\underrightarrow{\\lim}}",
        ))],
    ),
    (
        "varprojlim",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\mathop{\\underleftarrow{\\lim}}"))],
    ),
];

/// amsmath's definitions of commands MathJax defines otherwise: the map,
/// listed last, is looked in first.
static AMSMATH: std::sync::LazyLock<
    std::collections::HashMap<&'static str, crate::tex::token::Macro>,
> = std::sync::LazyLock::new(|| crate::tex::token_map::macro_map(AMSMATH_TABLE));

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "AMSmath-amsmath",
        Some(&*AMSMATH),
    )));
}

/// `AmsConfiguration`.
pub(crate) static AMS: Configuration = Configuration {
    name: "ams",
    handler: &[
        (HandlerType::Character, &["AMSmath-operatorLetter"]),
        (
            HandlerType::Delimiter,
            &["AMSsymbols-delimiter", "AMSmath-delimiter"],
        ),
        (
            HandlerType::Macro,
            &[
                "AMSsymbols-mathchar0mi",
                "AMSsymbols-mathchar0mo",
                "AMSsymbols-delimiter",
                "AMSsymbols-macros",
                "AMSmath-mathchar0mo",
                "AMSmath-macros",
                "AMSmath-delimiter",
                "AMSmath-amsmath",
            ],
        ),
        (HandlerType::Environment, &["AMSmath-environment"]),
    ],
    tags: &[("ams", ams_tags)],
    options,
    maps,
    config: Some((
        crate::tex::newcommand::configuration::newcommand_config,
        None,
    )),
    ..Configuration::EMPTY
};
