//! MathJax's `newcommand/NewcommandConfiguration.ts`.

use std::sync::LazyLock;

use std::rc::Rc;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::parse_methods;
use crate::tex::parse_options::ParseOptions;
use crate::tex::token_map::{CharacterMap, CommandMap, DelimiterMap, EnvironmentMap};
use crate::tex::types::HandlerType;

use super::{mappings, util};

/// `NewcommandPriority`: the maps of definitions come before all others.
pub(crate) const NEWCOMMAND_PRIORITY: i32 = -100;

/// `NewcommandConfig`: makes the maps that definitions go in (once per
/// parse options; they last from formula to formula), and puts them first.
pub(crate) fn newcommand_config(options: &ParseOptions) {
    if options.package_data.borrow().contains_key("newcommand") {
        return;
    }
    options.package_data.borrow_mut().insert(
        "newcommand".into(),
        super::super::parse_options::PackageData::new(()),
    );
    let mut configuration = options.configuration_mut();
    let registry = Rc::make_mut(&mut configuration.registry);
    registry.register(Rc::new(DelimiterMap(CharacterMap::new(
        util::NEW_DELIMITER,
        Some(parse_methods::delimiter),
        None,
    ))));
    registry.register(Rc::new(CommandMap::new(util::NEW_COMMAND, None)));
    registry.register(Rc::new(EnvironmentMap::new(
        util::NEW_ENVIRONMENT,
        parse_methods::environment,
        None,
    )));
    let registry = Rc::clone(&configuration.registry);
    Rc::make_mut(&mut configuration.handlers).add(
        &registry,
        &[
            (HandlerType::Character, &[]),
            (HandlerType::Delimiter, &[util::NEW_DELIMITER]),
            (
                HandlerType::Macro,
                &[util::NEW_DELIMITER, util::NEW_COMMAND],
            ),
            (HandlerType::Environment, &[util::NEW_ENVIRONMENT]),
        ],
        &[],
        NEWCOMMAND_PRIORITY,
    );
}

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "maxMacros" => 1000.0,
            "protectedMacros" => OptValue::from(vec!["begingroupSandbox".into()]),
        }
    });
    &OPTIONS
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `NewcommandConfiguration`.
pub(crate) static NEWCOMMAND: Configuration = Configuration {
    name: "newcommand",
    handler: &[(HandlerType::Macro, &["Newcommand-macros"])],
    items: &[("beginEnv", || {
        Box::new(super::items::BeginEnvItem::default())
    })],
    options,
    maps,
    config: Some((newcommand_config, None)),
    ..Configuration::EMPTY
};
