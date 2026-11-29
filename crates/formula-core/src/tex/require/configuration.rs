//! MathJax's `require/RequireConfiguration.ts`. Every package is built in,
//! so loading one is configuring it (MathJax's loader fetches it first).

use std::sync::LazyLock;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::parse_options::ParseOptions;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

/// The packages loaded so far (MathJax's `packageData.require.required`).
#[derive(Debug, Default, Clone)]
pub(crate) struct Required(pub Vec<String>);

/// `RequireLoad`: loads `name` if it is allowed, and not loaded yet, for
/// the rest of the formula and the formulas after it.
pub(crate) fn require_load(parser: &mut TexParser<'_>, name: &str) -> Result<(), TexError> {
    let (allowed, prefix) = {
        let options = parser.options();
        let require = options.get("require").and_then(OptValue::as_map);
        let prefix = require
            .and_then(|r| r.get("prefix"))
            .and_then(OptValue::as_str)
            .unwrap_or("tex")
            .to_string();
        let extension = format!("[{prefix}]/{name}");
        let allow = require
            .and_then(|r| r.get("allow"))
            .and_then(OptValue::as_map);
        let default = require
            .and_then(|r| r.get("defaultAllow"))
            .is_none_or(OptValue::truthy);
        let allowed = allow
            .and_then(|a| a.get(extension.as_str()).or_else(|| a.get(name)))
            .map_or(default, OptValue::truthy);
        (allowed, prefix)
    };
    let extension = format!("[{prefix}]/{name}");
    if !allowed {
        return Err(TexError::new(
            "BadRequire",
            "Extension \"%1\" is not allowed to be loaded",
            &[&extension],
        ));
    }
    if crate::tex::configuration::configuration_handler::get(name).is_none() {
        return Err(TexError::new(
            "RequireFail",
            "Extension \"%1\" failed to load",
            &[name],
        ));
    }
    register_extension(parser, name)
}

/// The `[tex]` dependencies of each package (MathJax's loader's
/// `dependencies`, of `components/src/dependencies.js`; `input/tex-base`
/// is always there).
const DEPENDENCIES: &[(&str, &[&str])] = &[
    ("ams", &["newcommand"]),
    ("autoload", &["require"]),
    ("bboldx", &["textmacros"]),
    ("begingroup", &["newcommand"]),
    ("cancel", &["enclose"]),
    ("cases", &["empheq"]),
    ("colortbl", &["color"]),
    ("configmacros", &["newcommand"]),
    ("empheq", &["ams"]),
    ("extpfeil", &["newcommand", "ams"]),
    ("mathtools", &["newcommand", "ams", "boldsymbol"]),
    ("mhchem", &["ams"]),
    ("textcomp", &["textmacros"]),
];

/// The packages `name` needs loaded first: its dependencies, and those its
/// definitions use ([`Configuration::requires`]).
pub(crate) fn dependencies(name: &str) -> Vec<&'static str> {
    let mut deps: Vec<&'static str> = DEPENDENCIES
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(&[][..], |(_, d)| d)
        .to_vec();
    if let Some(conf) = crate::tex::configuration::configuration_handler::get(name) {
        for r in conf.requires {
            if !deps.contains(r) {
                deps.push(r);
            }
        }
    }
    deps
}

/// `RegisterExtension`: loads `name`, its dependencies first
/// (`RegisterDependencies`), if it is not loaded yet.
fn register_extension(parser: &mut TexParser<'_>, name: &str) -> Result<(), TexError> {
    let required = parser
        .configuration
        .package_data("require", Required::default, |r| {
            r.0.iter().any(|p| p == name)
        });
    if required {
        return Ok(());
    }
    parser
        .configuration
        .package_data("require", Required::default, |r| r.0.push(name.to_string()));
    for dependency in dependencies(name) {
        register_extension(parser, dependency)?;
    }
    // `ProcessExtension`.
    let user = OptionList::new();
    parser
        .configuration
        .add_package(name, &user)
        .map_err(|e| TexError::new("RequireFail", &e, &[]))
}

/// `Require`: `\require{package}`.
fn require(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let required = parser.get_arg(name)?.to_string();
    if required.is_empty()
        || !required
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(TexError::new(
            "BadPackageName",
            "Argument for %1 is not a valid package name",
            &[name],
        ));
    }
    require_load(parser, &required)?;
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

static REQUIRE: LazyLock<std::collections::HashMap<&'static str, crate::tex::token::Macro>> =
    LazyLock::new(|| crate::tex::token_map::macro_map(&[("require", require as _, &[])]));

fn maps(registry: &mut MapHandler) {
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "require",
        Some(&*REQUIRE),
    )));
}

pub(crate) fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "require" => crate::options! {
                "allow" => crate::tex::options::expandable(crate::options! {
                    "base" => false,
                    "autoload" => false,
                    "configmacros" => false,
                    "tagformat" => false,
                    "setoptions" => false,
                    "texhtml" => false,
                }),
                "defaultAllow" => true,
                "prefix" => "tex",
            },
        }
    });
    &OPTIONS
}

/// `config`: the packages the configuration has are loaded already.
pub(crate) fn config(options: &ParseOptions) {
    let packages: Vec<String> = options
        .options()
        .get("packages")
        .and_then(|p| match p {
            OptValue::List(list) => Some(
                list.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default();
    options.package_data("require", Required::default, |r| r.0 = packages);
}

/// `RequireConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "require",
    handler: &[(HandlerType::Macro, &["require"])],
    options,
    maps,
    config: Some((config, None)),
    ..Configuration::EMPTY
};
