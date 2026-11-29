//! MathJax's `mathtools/MathtoolsConfiguration.ts`.

use std::sync::LazyLock;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::types::HandlerType;

use super::mappings;

/// mathtools' options (`\mathtoolsset` and the configuration's
/// `mathtools` block).
fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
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
                "pairedDelimiters" => crate::tex::options::expandable(OptionList::new()),
                "tagforms" => crate::tex::options::expandable(OptionList::new()),
            },
        }
    });
    &OPTIONS
}

/// mathtools.sty's commands MathJax's mathtools lacks: `\vcentcolon`
/// (MathJax has it as `\vcentercolon`), which mathtools documents and its
/// colon relations are made of; and the internal commands `\Aboxed` is
/// made of, as mathtools.sty's `\@Aboxed`; and `\adjustlimits` as
/// mathtools.sty defines it.
static MATHTOOLS_TEX: LazyLock<std::collections::HashMap<&'static str, crate::tex::token::Macro>> =
    LazyLock::new(|| {
        crate::tex::token_map::macro_map(&[
            (
                "vcentcolon",
                super::methods::center_colon as _,
                &[
                    crate::tex::types::Arg::Bool(true),
                    crate::tex::types::Arg::Bool(true),
                ],
            ),
            // `\Aboxed`'s measures of its parts.
            ("MTAboxedphantom", super::methods::aboxed_phantom as _, &[]),
            ("MTAboxedcut", super::methods::aboxed_cut as _, &[]),
            ("MTAboxedhalf", super::methods::aboxed_half as _, &[]),
            // As mathtools.sty (this map, listed last, is looked in before
            // MathJax's, whose `\adjustlimits` is a template).
            ("adjustlimits", super::methods::adjust_limits as _, &[]),
            // mathtools.sty's `\bigtimes`: a `\times` of a size by style,
            // centered on the axis (MathJax's is `\Large` in any style).
            (
                "bigtimes",
                crate::tex::base::methods::r#macro as _,
                &[crate::tex::types::Arg::Str(std::borrow::Cow::Borrowed(
                    "\\mathop{\\mathchoice{{\\vcenter{\\huge\\textstyle\\mkern-2mu\\times\\mkern-2mu}}}{{\\vcenter{\\LARGE\\textstyle\\mkern-2mu\\times\\mkern-2mu}}}{{\\vcenter{\\textstyle\\mkern-2mu\\times\\mkern-2mu}}}{{\\vcenter{\\footnotesize\\textstyle\\mkern-2mu\\times\\mkern-2mu}}}}",
                ))],
            ),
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

/// `MathtoolsConfig`: newcommand's configuration, then the paired
/// delimiters and tag forms the `pairedDelimiters` and `tagforms` options
/// define.
fn config(options: &crate::tex::parse_options::ParseOptions) {
    crate::tex::newcommand::configuration::newcommand_config(options);
    let entries = |key: &str| -> Vec<(String, std::sync::Arc<Vec<OptValue>>)> {
        let all = options.options();
        let Some(OptValue::Map(map)) = all
            .get("mathtools")
            .and_then(OptValue::as_map)
            .and_then(|m| m.get(key))
        else {
            return Vec::new();
        };
        map.iter()
            .filter(|(k, _)| *k != crate::tex::options::EXPANDABLE)
            .filter_map(|(k, v)| match v {
                OptValue::List(l) => Some((k.to_string(), l.clone())),
                _ => None,
            })
            .collect()
    };
    let arg = |v: &OptValue| match v {
        OptValue::Str(s) => crate::tex::types::Arg::Str(s.clone()),
        OptValue::Num(n) => crate::tex::types::Arg::Num(*n),
        _ => crate::tex::types::Arg::Null,
    };
    if let Some(map) = options.handlers().retrieve("new-Command") {
        if let Some(map) = map
            .as_any()
            .downcast_ref::<crate::tex::token_map::CommandMap>()
        {
            for (cs, def) in entries("pairedDelimiters") {
                let args: Vec<_> = def.iter().map(arg).collect();
                map.0.map.add(
                    cs.clone(),
                    crate::tex::token::Macro::new(cs, super::methods::paired_delimiters as _, args),
                );
            }
        }
    }
    let forms = entries("tagforms");
    if !forms.is_empty() {
        let Ok(parser) = crate::tex::tex_parser::TexParser::new(
            crate::tex::source::Source::new(""),
            &crate::tex::stack_item::EnvList::new(),
            options,
        ) else {
            return;
        };
        for (id, def) in forms {
            let text = |i: usize| {
                def.get(i)
                    .and_then(OptValue::as_str)
                    .unwrap_or("")
                    .to_string()
            };
            let form = super::methods::tag_form_of(&parser, &text(0), &text(1), &text(2));
            if let Ok(form) = form {
                options.package_data(
                    "mathtools-tagforms",
                    super::methods::TagForms::default,
                    |t| t.forms.insert(id, form),
                );
            }
        }
        parser.mml();
    }
}

/// `MathtoolsConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "mathtools",
    handler: &[
        (HandlerType::Character, &["mathtools-characters"]),
        (HandlerType::Delimiter, &["mathtools-delimiters"]),
        (
            HandlerType::Macro,
            &[
                "mathtools-macros",
                "mathtools-delimiters",
                "mathtools-mathtools",
            ],
        ),
        (HandlerType::Environment, &["mathtools-environments"]),
    ],
    items: &[("multlined", || {
        Box::new(crate::tex::base::items::EqnArrayItem::default())
    })],
    options,
    maps,
    config: Some((config, None)),
    ..Configuration::EMPTY
};
