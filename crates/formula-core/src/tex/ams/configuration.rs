//! MathJax's `ams/AmsConfiguration.ts`.

use std::sync::LazyLock;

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
fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "multlineWidth" => "",
            "ams" => crate::options! {
                "operatornamePattern" => OptValue::Str("/^[-*a-zA-Z0-9]+/".into()),
                "multlineWidth" => "100%",
                "multlineIndent" => "1em",
            },
        }
    });
    &OPTIONS
}

use crate::tex::types::Arg;
use std::borrow::Cow;

/// amsmath.dtx's `\pod`, `\pmod`, `\mod` (`\if@display` as a
/// `\mathchoice`, as MathJax has it), `\operator@font` as `\rm`; `\bmod`
/// with its `\penalty900`; and amsmath's user commands MathJax lacks
/// (`docs/mathjax-architecture.md`, "Features from amsmath").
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
    // amsmath.dtx's `\colon`: `\nobreak\mskip2mu\mathpunct{}\nonscript
    // \mkern-\thinmuskip{:}\mskip6muplus1mu\relax` (MathJax's is a
    // punctuation `:`), the glue at its natural size.
    (
        "colon",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed(
            "\\nobreak\\mskip2mu\\mathpunct{}\\nonscript\\mkern-3mu{:}\\mskip6mu",
        ))],
    ),
    // amsmath.dtx's `\let\medspace\:` and `\let\thickspace\;`.
    (
        "medspace",
        crate::tex::base::methods::spacer as _,
        &[Arg::Num(0.2222222222222222)],
    ),
    (
        "thickspace",
        crate::tex::base::methods::spacer as _,
        &[Arg::Num(0.2777777777777778)],
    ),
    // amsmath.dtx's `\def\Hat{\hat}` and the other accents' synonyms.
    (
        "Hat",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\hat"))],
    ),
    (
        "Check",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\check"))],
    ),
    (
        "Tilde",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\tilde"))],
    ),
    (
        "Acute",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\acute"))],
    ),
    (
        "Grave",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\grave"))],
    ),
    (
        "Dot",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\dot"))],
    ),
    (
        "Ddot",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\ddot"))],
    ),
    (
        "Breve",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\breve"))],
    ),
    (
        "Bar",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\bar"))],
    ),
    (
        "Vec",
        crate::tex::base::methods::r#macro as _,
        &[Arg::Str(Cow::Borrowed("\\vec"))],
    ),
    // amsmath.dtx's `\let\DOTSB\relax` and its `\dots`, which looks for them.
    ("DOTSB", super::methods::relax as _, &[]),
    ("DOTSI", super::methods::relax as _, &[]),
    ("DOTSX", super::methods::relax as _, &[]),
    ("dots", super::methods::dots as _, &[]),
    ("hdotsfor", super::methods::hdots_for as _, &[]),
    ("intertext", super::methods::intertext as _, &[]),
    ("displaybreak", super::methods::display_break as _, &[]),
    (
        "allowdisplaybreaks",
        super::methods::display_break as _,
        &[],
    ),
    ("raisetag", super::methods::raise_tag as _, &[]),
];

/// amsmath's definitions of commands MathJax defines otherwise: the map,
/// listed last, is looked in first.
static AMSMATH: LazyLock<std::collections::HashMap<&'static str, crate::tex::token::Macro>> =
    LazyLock::new(|| crate::tex::token_map::macro_map(AMSMATH_TABLE));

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
