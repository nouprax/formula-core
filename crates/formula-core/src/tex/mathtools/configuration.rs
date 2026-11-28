//! MathJax's `mathtools/MathtoolsConfiguration.ts`.

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::types::HandlerType;

use super::mappings;

/// mathtools' options (`\mathtoolsset` and the configuration's
/// `mathtools` block).
fn options() -> OptionList {
    crate::options! {
        "mathtools" => crate::options! {
            // Unset: `\\multlinegap`, 10pt, as mathtools.sty has it
            // (MathJax's default is 1em).
            "multlined-gap" => "",
            "multlined-pos" => "c",
            "multlined-width" => "",
            "firstline-afterskip" => "",
            "lastline-preskip" => "",
            "smallmatrix-align" => "c",
            "shortvdotsadjustabove" => ".2em",
            "shortvdotsadjustbelow" => ".2em",
            "centercolon" => false,
            "centercolon-offset" => ".04em",
            "thincolon-dx" => "-.04em",
            "thincolon-dw" => "-.08em",
            "use-unicode" => false,
            "legacycolonsymbols" => false,
            "prescript-sub-format" => "",
            "prescript-sup-format" => "",
            "prescript-arg-format" => "",
            "allow-mathtoolsset" => true,
            "pairedDelimiters" => OptValue::Map(OptionList::new()),
            "tagforms" => OptValue::Map(OptionList::new()),
        },
    }
}

/// mathtools.sty's commands MathJax's mathtools lacks: `\vcentcolon`
/// (MathJax has it as `\vcentercolon`), which mathtools documents and its
/// colon relations are made of; and the internal commands `\Aboxed` is
/// made of, as mathtools.sty's `\@Aboxed`; and `\adjustlimits` as
/// mathtools.sty defines it.
static MATHTOOLS_TEX: std::sync::LazyLock<std::collections::HashMap<&'static str, crate::tex::token::Macro>> =
    std::sync::LazyLock::new(|| {
        crate::tex::token_map::macro_map(&[
            (
                "vcentcolon",
                super::methods::center_colon as _,
                &[crate::tex::types::Arg::Bool(true), crate::tex::types::Arg::Bool(true)],
            ),
            // `\Aboxed`'s measures of its parts.
            ("MTAboxedphantom", super::methods::aboxed_phantom as _, &[]),
            ("MTAboxedcut", super::methods::aboxed_cut as _, &[]),
            ("MTAboxedhalf", super::methods::aboxed_half as _, &[]),
            // As mathtools.sty (this map, listed last, is looked in before
            // MathJax's, whose `\adjustlimits` is a template).
            ("adjustlimits", super::methods::adjust_limits as _, &[]),
            // Its arrows as mathtools.sty spaces and sizes them.
            ("xLeftarrow", super::methods::mt_arrow as _, &[]),
            ("xRightarrow", super::methods::mt_arrow as _, &[]),
            ("xLeftrightarrow", super::methods::mt_arrow as _, &[]),
            ("xleftrightharpoons", super::methods::mt_arrow as _, &[]),
            ("xrightleftharpoons", super::methods::mt_arrow as _, &[]),
            ("xlongrightarrow", super::methods::mt_arrow as _, &[]),
            ("xlongleftarrow", super::methods::mt_arrow as _, &[]),
            ("xLongrightarrow", super::methods::mt_arrow as _, &[]),
            ("xLongleftarrow", super::methods::mt_arrow as _, &[]),
        ])
    });

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "mathtools-mathtools",
        Some(&*MATHTOOLS_TEX),
    )));
}

/// `MathtoolsConfiguration`.
pub static CONFIGURATION: Configuration = Configuration {
    name: "mathtools",
    handler: &[
        (HandlerType::Character, &["mathtools-characters"]),
        (HandlerType::Delimiter, &["mathtools-delimiters"]),
        (HandlerType::Macro, &["mathtools-macros", "mathtools-delimiters", "mathtools-mathtools"]),
        (HandlerType::Environment, &["mathtools-environments"]),
    ],
    items: &[("multlined", || Box::new(crate::tex::base::items::EqnArrayItem::default()))],
    options,
    maps,
    config: Some((crate::tex::newcommand::configuration::newcommand_config, None)),
    ..Configuration::EMPTY
};
