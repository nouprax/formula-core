//! MathJax's `setoptions/SetOptionsConfiguration.ts`.
//!
//! The options a formula sets are the parse options, which last from
//! formula to formula as MathJax's do (`render_document`'s formulas share
//! them; `render_latex` makes them for its one formula).
//!
//! MathJax's `filterPackage`, `filterOption` and `filterValue` options are
//! functions a page may replace; here they are the functions of this module,
//! and the host sets only the policy they read (`allowPackageDefault`,
//! `allowOptionsDefault`, `allowOptions`). Beyond MathJax's:
//! - the jax's `maxMacros` (which MathJax's list misspells `maxMaxros`),
//!   `maxTemplateSubtitutions` and `packages` (`package` in MathJax's list)
//!   may not be set either, so that a formula cannot raise its own bounds;
//! - an option formula-core does not read while it parses a formula (one
//!   read when the package is configured, or one of MathJax's that only
//!   its output uses: `multlineWidth`, `tagIndent`, ...) is an error,
//!   rather than set to no effect ([`filter_effect`]);
//! - a regular expression (`/re/flags`), which MathJax makes a `RegExp`
//!   of, is an error: formula-core reads no option as one.

use crate::tex::options::{Def, Defaults, EXPANDABLE};
use std::sync::LazyLock;

use std::borrow::Cow;
use std::rc::Rc;

use crate::tex::configuration::{Configuration, configuration_handler};
use crate::tex::options::{OptValue, OptionList};
use crate::tex::parse_options::ParseOptions;
use crate::tex::prioritized_list::DEFAULT_PRIORITY;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::token::Macro;
use crate::tex::token_map::{CommandMap, Entry};
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

/// The `setoptions` option `key`.
fn setting(parser: &TexParser<'_>, key: &str) -> Option<OptValue> {
    parser
        .options()
        .get("setoptions")
        .and_then(OptValue::as_map)
        .and_then(|m| m.get(key))
        .cloned()
}

/// `allowOptions[extension]`.
fn allowed(parser: &TexParser<'_>, extension: &str) -> Option<OptValue> {
    setting(parser, "allowOptions")
        .as_ref()
        .and_then(OptValue::as_map)
        .and_then(|m| m.get(extension))
        .cloned()
}

/// A policy's flag (`allowPackageDefault`, `allowOptionsDefault`), true
/// unless set otherwise.
fn default_allows(parser: &TexParser<'_>, key: &str) -> bool {
    setting(parser, key).is_none_or(|v| v.truthy())
}

/// `SetOptionsUtil.filterPackage`: whether options can be set for
/// `extension` (`tex` for the jax's own), an error if not.
pub(crate) fn filter_package(parser: &TexParser<'_>, extension: &str) -> Result<(), TexError> {
    if extension != "tex" && configuration_handler::get(extension).is_none() {
        return Err(TexError::new(
            "NotAPackage",
            "Not a defined package: %1",
            &[extension],
        ));
    }
    let options = allowed(parser, extension);
    if (options.is_none() && !default_allows(parser, "allowPackageDefault"))
        || options == Some(OptValue::Bool(false))
    {
        return Err(TexError::new(
            "PackageNotSettable",
            "Options can't be set for package \"%1\"",
            &[extension],
        ));
    }
    Ok(())
}

/// `SetOptionsUtil.filterOption`: whether `option` of `extension` can be
/// set, and exists, an error if not.
pub(crate) fn filter_option(
    parser: &TexParser<'_>,
    extension: &str,
    option: &str,
) -> Result<(), TexError> {
    let is_tex = extension == "tex";
    // `allowOptions[extension] || {}`: `true` allows the package, not its
    // options one by one.
    let allow = allowed(parser, extension)
        .as_ref()
        .and_then(OptValue::as_map)
        .and_then(|m| m.get(option))
        .filter(|v| !matches!(v, OptValue::Map(_)))
        .cloned();
    if allow == Some(OptValue::Bool(false))
        || (allow.is_none() && !default_allows(parser, "allowOptionsDefault"))
    {
        return Err(if is_tex {
            TexError::new(
                "TeXOptionNotSettable",
                "Option \"%1\" is not allowed to be set",
                &[option],
            )
        } else {
            TexError::new(
                "OptionNotSettable",
                "Option \"%1\" is not allowed to be set for package %2",
                &[option, extension],
            )
        });
    }
    let exists = {
        let options = parser.options();
        if is_tex {
            options.contains_key(option)
        } else {
            options
                .get(extension)
                .and_then(OptValue::as_map)
                .is_some_and(|m| m.contains_key(option))
        }
    };
    if !exists {
        return Err(if is_tex {
            TexError::new("InvalidTexOption", "Invalid TeX option \"%1\"", &[option])
        } else {
            TexError::new(
                "InvalidOptionKey",
                "Invalid option \"%1\" for package \"%2\"",
                &[option, extension],
            )
        });
    }
    Ok(())
}

/// `SetOptionsUtil.filterValue`: the value to give the option. MathJax
/// makes a `RegExp` of `/re/flags`; formula-core reads no option as one,
/// so it is an error.
pub(crate) fn filter_value(
    _parser: &TexParser<'_>,
    _extension: &str,
    option: &str,
    value: OptValue,
) -> Result<OptValue, TexError> {
    let OptValue::Str(text) = &value else {
        return Ok(value);
    };
    let regexp = text.len() >= 2
        && text.starts_with('/')
        && text
            .rfind('/')
            .is_some_and(|end| end > 0 && text[end + 1..].chars().all(|c| "dgimsuvy".contains(c)));
    if regexp {
        return Err(TexError::new(
            "RegExpNotSupported",
            "Option \"%1\" can't be set to a regular expression",
            &[option],
        ));
    }
    Ok(value)
}

/// The options formula-core reads while it parses a formula, by package
/// (`tex` the jax's own), besides mathtools' (those `\mathtoolsset` sets,
/// and `allow-mathtoolsset`). Setting another one could change nothing.
const TAKE_EFFECT: &[(&str, &[&str])] = &[
    // Read by the layout, from what the parse leaves in effect.
    ("tex", &["tagSide"]),
    ("bbm", &["bold"]),
    ("bboldx", &["bfbb", "light"]),
    ("dsfont", &["sans"]),
    ("noundefined", &["color", "background", "size"]),
    ("physics", &["italicdiff", "arrowdel"]),
    ("units", &["loose", "ugly"]),
];

/// Not MathJax's: whether setting `option` of `extension` takes effect
/// (see [`TAKE_EFFECT`]), and its value is one it may have; an error if
/// not, rather than an option set to no effect.
pub(crate) fn filter_effect(
    extension: &str,
    option: &str,
    value: &OptValue,
) -> Result<(), TexError> {
    let text = match value {
        OptValue::Str(s) => s.to_string(),
        OptValue::Bool(b) => b.to_string(),
        _ => String::new(),
    };
    let invalid = || {
        TexError::new(
            "InvalidValue",
            "Value for key '%1' is not of the expected type",
            &[option],
        )
    };
    if extension == "mathtools"
        && (crate::tex::mathtools::methods::is_mt_option(option) || option == "allow-mathtoolsset")
    {
        if option == "allow-mathtoolsset" {
            return Ok(());
        }
        return crate::tex::mathtools::methods::mt_option_check(option, &text)
            .map_err(|_| invalid());
    }
    let takes_effect = TAKE_EFFECT
        .iter()
        .any(|(p, keys)| *p == extension && keys.contains(&option));
    if !takes_effect {
        return Err(if extension == "tex" {
            TexError::new(
                "OptionNoEffect",
                "Option \"%1\" has no effect when set in a formula",
                &[option],
            )
        } else {
            TexError::new(
                "OptionNoEffect",
                "Option \"%1\" of package \"%2\" has no effect when set in a formula",
                &[option, extension],
            )
        });
    }
    if (extension, option) == ("tex", "tagSide") && !matches!(text.as_str(), "left" | "right") {
        return Err(invalid());
    }
    Ok(())
}

/// `SetOptions`: `\setOptions[package]{key=value,...}` (the jax's own
/// options without a package, or with `tex`).
fn set_options(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let extension = parser
        .get_brackets(name, false)?
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "tex".to_string());
    let text = parser.get_arg(name)?.to_string();
    // `ParseUtil.keyvalOptions`: a key alone is `true`, and `true` and
    // `false` are booleans.
    let options: Vec<(String, OptValue)> = crate::tex::enclose_util::keyval(&text)
        .into_iter()
        .filter(|(key, _)| !key.is_empty())
        .map(|(key, value)| {
            let value = match value.as_str() {
                "true" => OptValue::Bool(true),
                "false" => OptValue::Bool(false),
                _ => OptValue::from(value),
            };
            (key, value)
        })
        .collect();
    filter_package(parser, &extension)?;
    for (key, value) in options {
        filter_option(parser, &extension, &key)?;
        let value = filter_value(parser, &extension, &key, value)?;
        filter_effect(&extension, &key, &value)?;
        let mut all = parser.configuration.options_mut();
        if extension == "tex" {
            all.insert(key.into(), value);
        } else if let Some(OptValue::Map(block)) = all.get_mut(extension.as_str()) {
            std::sync::Arc::make_mut(block).insert(key.into(), value);
        }
    }
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

static SET_OPTIONS: LazyLock<crate::tex::token_map::Table<Macro>> =
    LazyLock::new(|| crate::tex::token_map::macro_map(&[("setOptions", set_options as _, &[])]));

/// `setoptionsConfig`: the `setoptions` map, in front of the standard
/// maps; and, if the `require` package's `\require` is there, `\Require`
/// for it and a `\require[options]{package}` that loads the package and
/// sets its options (`\Require{#2}\setOptions[#2]{#1}`).
fn setoptions_config(options: &ParseOptions) {
    let mut configuration = options.configuration_mut();
    let map = CommandMap::new("setoptions", Some(&*SET_OPTIONS));
    let require = configuration
        .handlers
        .get(HandlerType::Macro)
        .and_then(|h| h.lookup("require"));
    if let Some(Entry::Macro(require)) = require {
        map.0
            .map
            .add("Require", Macro::new("Require", require.func, Vec::new()));
        map.0.map.add(
            "require",
            Macro::new(
                "require",
                crate::tex::base::methods::r#macro as _,
                vec![
                    Arg::Str(Cow::Borrowed("\\Require{#2}\\setOptions[#2]{#1}")),
                    Arg::Num(2.0),
                    Arg::Str(Cow::Borrowed("")),
                ],
            ),
        );
    }
    Rc::make_mut(&mut configuration.registry).register(Rc::new(map));
    let registry = Rc::clone(&configuration.registry);
    let handlers = Rc::make_mut(&mut configuration.handlers);
    let mut macros = handlers
        .get(HandlerType::Macro)
        .cloned()
        .unwrap_or_default();
    macros.add(&registry, &["setoptions"], None, DEFAULT_PRIORITY - 1);
    handlers.set(HandlerType::Macro, macros);
}

/// `SetOptionsConfiguration`'s `OPTIONS` (without the filter functions,
/// which are this module's). The jax's options a formula may not set are
/// MathJax's and `maxMacros`, `maxTemplateSubtitutions` and `packages`
/// (see the module's documentation).
const OPTIONS: Defaults = &[(
    "setoptions",
    Def::Map(&[
        ("allowPackageDefault", Def::Bool(true)),
        ("allowOptionsDefault", Def::Bool(true)),
        (
            "allowOptions",
            Def::Map(&[
                (EXPANDABLE, Def::Bool(true)),
                (
                    "tex",
                    Def::Map(&[
                        ("FindTeX", Def::Bool(false)),
                        ("formatError", Def::Bool(false)),
                        ("package", Def::Bool(false)),
                        ("baseURL", Def::Bool(false)),
                        ("tags", Def::Bool(false)),
                        ("maxBuffer", Def::Bool(false)),
                        ("maxMaxros", Def::Bool(false)),
                        ("macros", Def::Bool(false)),
                        ("environments", Def::Bool(false)),
                        // Not MathJax's (its list misspells them).
                        ("maxMacros", Def::Bool(false)),
                        ("maxTemplateSubtitutions", Def::Bool(false)),
                        ("packages", Def::Bool(false)),
                    ]),
                ),
                ("setoptions", Def::Bool(false)),
                ("autoload", Def::Bool(false)),
                ("require", Def::Bool(false)),
                ("configmacros", Def::Bool(false)),
                ("tagformat", Def::Bool(false)),
            ]),
        ),
    ]),
)];

/// The `setoptions` block a host gives (`RenderOptions::package_options`):
/// `allowPackageDefault` and `allowOptionsDefault`, and `allowOptions`
/// with dotted keys for its nested values (`allowOptions.ams = true`,
/// `allowOptions.ams.multlineWidth = true`), each `true` or `false`.
pub(crate) fn host_options(
    values: &std::collections::BTreeMap<String, String>,
) -> Result<OptionList, String> {
    let flag = |key: &str, value: &str| match value.trim() {
        "true" => Ok(OptValue::Bool(true)),
        "false" => Ok(OptValue::Bool(false)),
        _ => Err(format!("Value for key '{key}' is not of the expected type")),
    };
    let mut block = OptionList::new();
    let mut allow = OptionList::new();
    for (key, value) in values {
        let path: Vec<&str> = key.split('.').collect();
        match path[..] {
            ["allowPackageDefault" | "allowOptionsDefault"] => {
                block.insert(key.clone().into(), flag(key, value)?);
            }
            ["allowOptions", package] | ["allowOptions", package, _] => {
                if package != "tex" && configuration_handler::get(package).is_none() {
                    return Err(format!("unknown package '{package}' in {key}"));
                }
                let value = flag(key, value)?;
                match (path.get(2), allow.get_mut(package)) {
                    (None, None) => {
                        allow.insert(package.to_string().into(), value);
                    }
                    (Some(option), None) => {
                        allow.insert(
                            package.to_string().into(),
                            OptValue::from(crate::options! { option.to_string() => value }),
                        );
                    }
                    (Some(option), Some(OptValue::Map(options))) => {
                        std::sync::Arc::make_mut(options).insert(option.to_string().into(), value);
                    }
                    _ => {
                        return Err(format!(
                            "allowOptions.{package} is given both for the package and for its options"
                        ));
                    }
                }
            }
            _ => return Err(format!("Invalid option: {key}")),
        }
    }
    if !allow.is_empty() {
        block.insert("allowOptions".into(), OptValue::from(allow));
    }
    Ok(block)
}

/// `SetOptionsConfiguration`: priority 3, before the `require` package's
/// (5), whose `\require` its config method redefines.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "setoptions",
    options: OPTIONS,
    config: Some((setoptions_config, None)),
    priority: Some(3),
    ..Configuration::EMPTY
};
