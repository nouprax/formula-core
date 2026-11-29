//! MathJax's `configmacros/ConfigMacrosConfiguration.ts`.

use std::sync::LazyLock;

use std::rc::Rc;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::parse_options::ParseOptions;
use crate::tex::token::Macro;
use crate::tex::token_map::{CommandMap, EnvironmentMap, MacroMap, MacroMethod};
use crate::tex::types::{Arg, HandlerType};

const MACROSMAP: &str = "configmacros-map";
const ACTIVEMAP: &str = "configmacros-active-map";
const ENVIRONMENTMAP: &str = "configmacros-env-map";

fn maps(registry: &mut MapHandler) {
    registry.register(Rc::new(MacroMap::new(ACTIVEMAP, None)));
    registry.register(Rc::new(CommandMap::new(MACROSMAP, None)));
    registry.register(Rc::new(EnvironmentMap::new(
        ENVIRONMENTMAP,
        crate::tex::parse_methods::environment,
        None,
    )));
}

/// An option's value as a macro's arguments: `def`, or `[def, n,
/// default]`.
fn as_args(value: &OptValue) -> Vec<Arg> {
    match value {
        OptValue::List(list) => list.iter().map(to_arg).collect(),
        other => vec![to_arg(other)],
    }
}

fn to_arg(value: &OptValue) -> Arg {
    match value {
        OptValue::Str(s) => Arg::Str(s.clone()),
        OptValue::Num(n) => Arg::Num(*n),
        OptValue::Bool(b) => Arg::Bool(*b),
        _ => Arg::Null,
    }
}

/// `setMacros`: the macros of option `name`, into the map `map`; a
/// definition whose third item is a list is a template's.
fn set_macros(options: &ParseOptions, name: &str, map: &str) {
    let Some(target) = options.handlers().retrieve(map) else {
        return;
    };
    let defs: Vec<(String, OptValue)> = match options.options().get(name) {
        Some(OptValue::Map(m)) => m
            .iter()
            .filter(|(k, _)| *k != crate::tex::options::EXPANDABLE)
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        _ => return,
    };
    for (cs, def) in defs {
        let template =
            matches!(&def, OptValue::List(l) if matches!(l.get(2), Some(OptValue::List(_))));
        let args: Vec<Arg> = match (&def, template) {
            (OptValue::List(l), true) => {
                let mut args: Vec<Arg> = l.iter().take(2).map(to_arg).collect();
                if let Some(OptValue::List(t)) = l.get(2) {
                    args.extend(t.iter().map(to_arg));
                }
                args
            }
            _ => as_args(&def),
        };
        let func: MacroMethod = if template {
            crate::tex::newcommand::methods::macro_with_template
        } else {
            crate::tex::base::methods::r#macro
        };
        let any = target.as_any();
        if let Some(m) = any.downcast_ref::<CommandMap>() {
            m.0.map.add(cs.clone(), Macro::new(cs, func, args));
        } else if let Some(m) = any.downcast_ref::<MacroMap>() {
            m.map.add(cs.clone(), Macro::new(cs, func, args));
        }
    }
}

/// `configmacrosConfig`.
fn config(options: &ParseOptions) {
    set_macros(options, "active", ACTIVEMAP);
    set_macros(options, "macros", MACROSMAP);
    let Some(target) = options.handlers().retrieve(ENVIRONMENTMAP) else {
        return;
    };
    let envs: Vec<(String, OptValue)> = match options.options().get("environments") {
        Some(OptValue::Map(m)) => m
            .iter()
            .filter(|(k, _)| *k != crate::tex::options::EXPANDABLE)
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        _ => return,
    };
    if let Some(m) = target.as_any().downcast_ref::<EnvironmentMap>() {
        for (env, def) in envs {
            let mut args = vec![Arg::Bool(true)];
            args.extend(as_args(&def));
            m.map.add(
                env.clone(),
                Macro::new(env, crate::tex::newcommand::methods::begin_env as _, args),
            );
        }
    }
}

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "active" => crate::tex::options::expandable(OptionList::new()),
            "macros" => crate::tex::options::expandable(OptionList::new()),
            "environments" => crate::tex::options::expandable(OptionList::new()),
        }
    });
    &OPTIONS
}

/// `ConfigMacrosConfiguration`; its maps at priority 3, as its `init`
/// appends them.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "configmacros",
    handler: &[
        (HandlerType::Character, &[ACTIVEMAP]),
        (HandlerType::Macro, &[MACROSMAP]),
        (HandlerType::Environment, &[ENVIRONMENTMAP]),
    ],
    items: &[("beginEnv", || {
        Box::new(crate::tex::newcommand::items::BeginEnvItem::default())
    })],
    options,
    maps,
    priority: Some(3),
    config: Some((config, None)),
    ..Configuration::EMPTY
};
