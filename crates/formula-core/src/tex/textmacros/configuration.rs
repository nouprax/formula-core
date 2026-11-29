//! MathJax's `textmacros/TextMacrosConfiguration.ts`.

use std::sync::LazyLock;

use crate::tex::configuration::{Configuration, ParserConfiguration};
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::parse_options::ParseOptions;
use crate::tex::types::HandlerType;

fn text_base_maps(registry: &mut MapHandler) {
    super::text_base::mappings::register(registry);
}

/// `TextBaseConfiguration`: the text parser's.
pub(crate) static TEXT_BASE: Configuration = Configuration {
    name: "text-base",
    parser: "text",
    priority: Some(1),
    handler: &[
        (HandlerType::Character, &["command", "text-special"]),
        (HandlerType::Macro, &["text-macros"]),
    ],
    fallback: &[
        (HandlerType::Character, super::methods::character),
        (HandlerType::Macro, super::methods::macro_fallback),
    ],
    maps: text_base_maps,
    ..Configuration::EMPTY
};

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "textmacros" => crate::options! {
                "packages" => OptValue::from(vec![OptValue::from("text-base")]),
            },
        }
    });
    &OPTIONS
}

/// `config`: the text parser's configuration, of the packages the
/// `textmacros.packages` option names (`text-base`), whose handlers the
/// parse options keep (MathJax's text parser has parse options of its own,
/// which share these' options and package data; here they are these).
fn config(options: &ParseOptions) {
    build_text_handlers(options);
}

/// Adds the text package `name` (`text-textcomp`) to the text parser's
/// (`textmacros.packages`), and configures it if textmacros is.
pub(crate) fn add_text_package(options: &ParseOptions, name: &str) {
    {
        let mut all = options.options_mut();
        if let Some(OptValue::Map(t)) = all.get_mut("textmacros") {
            if let Some(OptValue::List(list)) = std::sync::Arc::make_mut(t).get_mut("packages") {
                if !list.iter().any(|p| p.as_str() == Some(name)) {
                    std::sync::Arc::make_mut(list).push(OptValue::from(name.to_string()));
                }
            }
        }
    }
    if options.text_handlers().is_some() {
        build_text_handlers(options);
    }
}

/// The text parser's handlers, of the packages `textmacros.packages` names.
fn build_text_handlers(options: &ParseOptions) {
    let packages: Vec<String> = options
        .options()
        .get("textmacros")
        .and_then(OptValue::as_map)
        .and_then(|t| t.get("packages"))
        .and_then(|p| match p {
            OptValue::List(list) => Some(
                list.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_else(|| vec!["text-base".to_string()]);
    let packages: Vec<(&str, Option<i32>)> = packages.iter().map(|p| (p.as_str(), None)).collect();
    if let Ok(mut text) = ParserConfiguration::new(&packages, &["tex", "text"]) {
        text.init();
        options.set_text_handlers(std::rc::Rc::clone(&text.handlers));
    }
}

/// `TextMacrosConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "textmacros",
    priority: Some(1),
    options,
    config: Some((config, None)),
    ..Configuration::EMPTY
};
