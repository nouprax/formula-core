//! MathJax's `base/BaseConfiguration.ts`.

use std::sync::LazyLock;

use std::rc::Rc;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::node_factory;
use crate::tex::options::OptionList;
use crate::tex::parse_methods;
use crate::tex::parse_options::ParseOptions;
use crate::tex::tags::{NoTags, Tags};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::token_map::RegExpMap;
use crate::tex::types::{DONE, HandlerType, PResult};

use super::{items, mappings};

/// `Other`: a character no map has, as TeX's math code gives it (`-` and
/// `*` remapped to `−` and `∗`).
pub(crate) fn other(parser: &mut TexParser<'_>, c: &str) -> PResult {
    let remapped = parser
        .configuration
        .configuration()
        .registry
        .get_map("remap")
        .and_then(|m| m.lookup(c))
        .and_then(|e| {
            e.as_token()
                .and_then(|t| t.char.as_ref().map(|c| c.to_string()))
        });
    let ch = remapped
        .as_deref()
        .unwrap_or(c)
        .chars()
        .next()
        .unwrap_or_default();
    let env = parser.stack.env().borrow().clone();
    let node = if remapped.is_some() {
        node_factory::typed_char(c.chars().next().unwrap_or_default(), &env)
    } else {
        node_factory::typed_char(ch, &env)
    };
    parser.push_node(node)?;
    DONE
}

/// `csUndefined`.
fn cs_undefined(_parser: &mut TexParser<'_>, name: &str) -> PResult {
    Err(TexError::new(
        "UndefinedControlSequence",
        "Undefined control sequence %1",
        &[&format!("\\{name}")],
    ))
}

/// `envUndefined`.
fn env_undefined(_parser: &mut TexParser<'_>, env: &str) -> PResult {
    Err(TexError::new(
        "UnknownEnv",
        "Unknown environment '%1'",
        &[env],
    ))
}

/// `BaseTags`.
fn base_tags() -> Box<dyn Tags> {
    Box::new(NoTags::default())
}

/// base's options.
fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "maxMacros" => 1000.0,
            "digits" => "",
            "baseURL" => "",
        }
    });
    &OPTIONS
}

/// base's config method: makes the `letter` and `digit` maps (MathJax's
/// from the `initialLetter` and `initialDigit` patterns) and adds them to
/// the character handler before the others.
fn config(options: &ParseOptions) {
    let mut configuration = options.configuration_mut();
    let registry = Rc::make_mut(&mut configuration.registry);
    registry.register(Rc::new(RegExpMap::new(
        "digit",
        parse_methods::digit,
        |t| t.starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == ','),
    )));
    registry.register(Rc::new(RegExpMap::new(
        "letter",
        parse_methods::variable,
        |t| t.starts_with(|c: char| c.is_ascii_alphabetic()),
    )));
    let registry = Rc::clone(&configuration.registry);
    let handlers = Rc::make_mut(&mut configuration.handlers);
    let mut character = handlers
        .get(HandlerType::Character)
        .cloned()
        .unwrap_or_default();
    character.add(&registry, &["letter", "digit"], None, 4);
    handlers.set(HandlerType::Character, character);
}

/// Registers base's maps.
fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `BaseConfiguration`.
pub(crate) static BASE: Configuration = Configuration {
    name: "base",
    handler: &[
        (HandlerType::Character, &["command", "special"]),
        (HandlerType::Delimiter, &["delimiter"]),
        (
            HandlerType::Macro,
            &[
                "delimiter",
                "macros",
                "lcGreek",
                "ucGreek",
                "mathchar0mi",
                "mathchar0mo",
                "mathchar7",
            ],
        ),
        (HandlerType::Environment, &["environment"]),
    ],
    fallback: &[
        (HandlerType::Character, other),
        (HandlerType::Macro, cs_undefined),
        (HandlerType::Environment, env_undefined),
    ],
    items: items::KINDS,
    tags: &[("base", base_tags)],
    options,
    maps,
    config: Some((config, None)),
    ..Configuration::EMPTY
};
