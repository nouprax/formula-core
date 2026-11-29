//! MathJax's `autoload/AutoloadConfiguration.ts`. Every package is built
//! in, so loading one is configuring it (MathJax's loader fetches it).

use crate::tex::options::{Def, Defaults, EXPANDABLE};

use std::rc::Rc;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{Key, OptValue};
use crate::tex::parse_options::ParseOptions;
use crate::tex::source::Source;
use crate::tex::tex_parser::TexParser;
use crate::tex::token::Macro;
use crate::tex::token_map::CommandMap;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

const MACROS: &str = "autoload-macros";
const ENVIRONMENTS: &str = "autoload-environments";

/// An `autoload` entry's macros and environments: `[macros]` or
/// `[[macros], [environments]]`.
fn split(def: &OptValue) -> (Vec<Key>, Vec<Key>) {
    let names = |v: &OptValue| match v {
        OptValue::List(l) => l
            .iter()
            .filter_map(|n| match n {
                OptValue::Str(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    match def {
        OptValue::List(l) if l.len() == 2 && matches!(l[0], OptValue::List(_)) => {
            (names(&l[0]), names(&l[1]))
        }
        other => (names(other), Vec::new()),
    }
}

/// The map `name`, a command map.
fn with_map(options: &ParseOptions, name: &str, f: impl FnOnce(&CommandMap)) {
    if let Some(map) = options.handlers().retrieve(name) {
        if let Some(map) = map.as_any().downcast_ref::<CommandMap>() {
            f(map);
        }
    }
}

/// `Autoload`: `[extension, isMacro]`: the extension's commands are its
/// own from now on, and the command is read again after it is loaded.
fn autoload(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let extension = args.first().and_then(Arg::as_str).unwrap_or("").to_string();
    let is_macro = args.get(1).is_some_and(Arg::truthy);
    if crate::tex::configuration::configuration_handler::get(&extension).is_some() {
        let def = parser
            .options()
            .get("autoload")
            .and_then(OptValue::as_map)
            .and_then(|a| a.get(extension.as_str()))
            .cloned();
        if let Some(def) = def {
            let (macros, envs) = split(&def);
            with_map(parser.configuration, MACROS, |m| {
                macros.iter().for_each(|n| m.0.map.remove(n))
            });
            with_map(parser.configuration, ENVIRONMENTS, |m| {
                envs.iter().for_each(|n| m.0.map.remove(n))
            });
        }
        let at = parser.call_span();
        let again = if is_macro {
            format!("{name} ")
        } else {
            format!("\\begin{{{}}}", &name[1..])
        };
        let mut text = Source::synthetic(&again, at);
        text.push(&parser.rest());
        parser.splice(text);
    }
    crate::tex::require::configuration::require_load(parser, &extension)?;
    DONE
}

fn maps(registry: &mut MapHandler) {
    registry.register(Rc::new(CommandMap::new(MACROS, None)));
    registry.register(Rc::new(CommandMap::new(ENVIRONMENTS, None)));
}

/// `configAutoload`: a command of each extension that nothing defines yet
/// (and `\color`) loads it.
fn config(options: &ParseOptions) {
    let defs: Vec<(Key, OptValue)> = match options.options().get("autoload") {
        Some(OptValue::Map(m)) => m
            .iter()
            .filter(|(k, _)| *k != EXPANDABLE)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        _ => Vec::new(),
    };
    let handlers = options.handlers();
    for (extension, def) in defs {
        let (macros, envs) = split(&def);
        for name in macros {
            let defined = handlers
                .get(HandlerType::Macro)
                .is_some_and(|h| h.applicable(&name).is_some());
            if !defined || name == "color" {
                let args = vec![Arg::Str(extension.clone()), Arg::Bool(true)];
                with_map(options, MACROS, |m| {
                    m.0.map
                        .add(name.clone(), Macro::new(name.clone(), autoload as _, args))
                });
            }
        }
        for name in envs {
            let defined = handlers
                .get(HandlerType::Environment)
                .is_some_and(|h| h.applicable(&name).is_some());
            if !defined {
                let args = vec![Arg::Str(extension.clone()), Arg::Bool(false)];
                with_map(options, ENVIRONMENTS, |m| {
                    m.0.map
                        .add(name.clone(), Macro::new(name.clone(), autoload as _, args))
                });
            }
        }
    }
    if !options.package_data.borrow().contains_key("require") {
        crate::tex::require::configuration::config(options);
    }
}

const OPTIONS: Defaults = &[
    (
        "autoload",
        Def::Map(&[
            (EXPANDABLE, Def::Bool(true)),
            (
                "action",
                Def::List(&[Def::Str("toggle"), Def::Str("mathtip"), Def::Str("texttip")]),
            ),
            (
                "amscd",
                Def::List(&[Def::List(&[]), Def::List(&[Def::Str("CD")])]),
            ),
            ("bbox", Def::List(&[Def::Str("bbox")])),
            ("boldsymbol", Def::List(&[Def::Str("boldsymbol")])),
            (
                "braket",
                Def::List(&[
                    Def::Str("bra"),
                    Def::Str("ket"),
                    Def::Str("braket"),
                    Def::Str("set"),
                    Def::Str("Bra"),
                    Def::Str("Ket"),
                    Def::Str("Braket"),
                    Def::Str("Set"),
                    Def::Str("ketbra"),
                    Def::Str("Ketbra"),
                ]),
            ),
            (
                "bussproofs",
                Def::List(&[Def::List(&[]), Def::List(&[Def::Str("prooftree")])]),
            ),
            (
                "cancel",
                Def::List(&[
                    Def::Str("cancel"),
                    Def::Str("bcancel"),
                    Def::Str("xcancel"),
                    Def::Str("cancelto"),
                ]),
            ),
            (
                "color",
                Def::List(&[
                    Def::Str("color"),
                    Def::Str("definecolor"),
                    Def::Str("textcolor"),
                    Def::Str("colorbox"),
                    Def::Str("fcolorbox"),
                ]),
            ),
            ("enclose", Def::List(&[Def::Str("enclose")])),
            (
                "extpfeil",
                Def::List(&[
                    Def::Str("xtwoheadrightarrow"),
                    Def::Str("xtwoheadleftarrow"),
                    Def::Str("xmapsto"),
                    Def::Str("xlongequal"),
                    Def::Str("xtofrom"),
                    Def::Str("Newextarrow"),
                ]),
            ),
            (
                "html",
                Def::List(&[
                    Def::Str("data"),
                    Def::Str("href"),
                    Def::Str("class"),
                    Def::Str("style"),
                    Def::Str("cssId"),
                ]),
            ),
            ("mhchem", Def::List(&[Def::Str("ce"), Def::Str("pu")])),
            (
                "newcommand",
                Def::List(&[
                    Def::Str("newcommand"),
                    Def::Str("renewcommand"),
                    Def::Str("newenvironment"),
                    Def::Str("renewenvironment"),
                    Def::Str("def"),
                    Def::Str("let"),
                ]),
            ),
            (
                "unicode",
                Def::List(&[Def::Str("unicode"), Def::Str("U"), Def::Str("char")]),
            ),
            ("verb", Def::List(&[Def::Str("verb")])),
        ]),
    ),
    // `initAutoload`: require's options, if require is not configured.
    crate::tex::require::configuration::OPTIONS[0],
];

/// `AutoloadConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "autoload",
    handler: &[
        (HandlerType::Macro, &[MACROS]),
        (HandlerType::Environment, &[ENVIRONMENTS]),
    ],
    options: OPTIONS,
    maps,
    config: Some((config, None)),
    priority: Some(10),
    ..Configuration::EMPTY
};
