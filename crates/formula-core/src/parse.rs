//! Setting up the TeX parser ([`crate::tex`]) for a formula's options,
//! and parsing with it.

use crate::ast::Node;
use crate::equations::TagSide;
use crate::error::Error;
use crate::render::RenderOptions;
use crate::tex;

/// The packages a formula always has: MathJax's defaults and the
/// extensions formula-core has always loaded.
const DEFAULT_PACKAGES: [&str; 19] = [
    "base",
    "ams",
    "newcommand",
    "textmacros",
    "require",
    "autoload",
    "configmacros",
    "color",
    "colortbl",
    "cancel",
    "enclose",
    "bbox",
    "boldsymbol",
    "centernot",
    "upgreek",
    "gensymb",
    "extpfeil",
    "mathtools",
    "braket",
];

/// The priority of the packages `RenderOptions::packages` adds: before
/// the defaults' (textmacros has 1; MathJax takes 0 for none, as
/// `priority || config.priority`).
const ADDED_PRIORITY: f64 = -1.0;

/// The TeX parser for `options`: the default packages, the packages
/// `options.packages` adds, with `options.package_options`.
pub(crate) fn tex_engine(options: &RenderOptions) -> Result<tex::TeX, Error> {
    use tex::options::{OptValue, OptionList};
    let mut packages: Vec<String> = DEFAULT_PACKAGES.iter().map(|p| p.to_string()).collect();
    for package in &options.packages {
        if tex::configuration::configuration_handler::get(package).is_none() {
            return Err(Error::Options(format!("unknown package '{package}'")));
        }
        if !packages.contains(package) {
            packages.push(package.clone());
        }
    }
    let mut user = OptionList::new();
    // The added packages first in looking a command up (MathJax's
    // `[name, priority]`, a priority before every default package's), so
    // their commands replace those of the same name.
    let entry = |p: &String| {
        if DEFAULT_PACKAGES.contains(&p.as_str()) {
            OptValue::from(p.clone())
        } else {
            OptValue::from(vec![
                OptValue::from(p.clone()),
                OptValue::Num(ADDED_PRIORITY),
            ])
        }
    };
    user.insert(
        "packages".into(),
        OptValue::from(packages.iter().map(entry).collect::<Vec<_>>()),
    );
    // The jax's `tagSide`, which setoptions' `\setOptions` may change.
    let side = match options.tag_side {
        TagSide::Right => "right",
        TagSide::Left => "left",
    };
    user.insert("tagSide".into(), OptValue::from(side));
    for (package, values) in &options.package_options {
        if tex::configuration::configuration_handler::get(package).is_none() {
            return Err(Error::Options(format!("unknown package '{package}'")));
        }
        // setoptions' policy, whose `allowOptions` is nested (dotted keys).
        if package == "setoptions" {
            let block =
                tex::setoptions::configuration::host_options(values).map_err(Error::Options)?;
            user.insert(package.clone().into(), OptValue::from(block));
            continue;
        }
        // Checked against the package's own options (loaded or not: a
        // formula may load it with `\require`).
        let defaults = tex::configuration::configuration_handler::get(package)
            .map(|c| tex::options::option_list(c.options))
            .unwrap_or_default();
        // A block named after the package; texhtml's `allowTexHTML` is
        // one of the jax's own options, as MathJax has it.
        let top_level = package == "texhtml";
        let own = if top_level {
            defaults
        } else {
            defaults
                .get(package.as_str())
                .and_then(OptValue::as_map)
                .cloned()
                .unwrap_or_default()
        };
        for (key, value) in values {
            match own.get(key.as_str()) {
                None => return Err(Error::Options(format!("Invalid option: {key}"))),
                Some(OptValue::Bool(_)) if !matches!(value.trim(), "true" | "false") => {
                    return Err(Error::Options(format!(
                        "Value for key '{key}' is not of the expected type"
                    )));
                }
                _ => {}
            }
            if package == "mathtools" {
                tex::mathtools::methods::mt_option_check(key, value).map_err(Error::Options)?;
            }
            if package == "tagformat" {
                tex::tagformat::configuration::check_option(key, value).map_err(Error::Options)?;
            }
        }
        let mut block = OptionList::new();
        for (key, value) in values {
            // A boolean option's "true" and "false"; any other is a string
            // ("true" is a template like another for tagformat, whose
            // templates are kept as given, spaces and all).
            let value = match (own.get(key.as_str()), value.trim()) {
                (Some(OptValue::Bool(_)), v) => OptValue::Bool(v == "true"),
                _ if package == "tagformat" => OptValue::from(value.clone()),
                (_, v) => OptValue::from(v.to_string()),
            };
            block.insert(key.clone().into(), value);
        }
        if top_level {
            // `allowTexHTML` can only be false, texhtml's default (loaded
            // or not, so it need not be among the jax's options).
            tex::texhtml::configuration::check_options(&block).map_err(Error::Options)?;
        } else {
            user.insert(package.clone().into(), OptValue::from(block));
        }
    }
    tex::TeX::new(&user).map_err(Error::Options)
}

/// Parses `latex`, displayed or not, with the TeX parser `tex` (whose
/// definitions persist from formula to formula).
pub(crate) fn parse(latex: &str, display: bool, tex: &tex::TeX) -> Result<Node, Error> {
    tex.compile(latex, display).map_err(tex_error)
}

/// A formula parsed as a display with the default packages (for tests).
#[cfg(test)]
pub(crate) fn parse_default(latex: &str) -> Result<Node, Error> {
    parse(latex, true, &tex_engine(&RenderOptions::default())?)
}

/// A TeX parser's error as formula-core's.
pub(crate) fn tex_error(e: tex::tex_error::TexError) -> Error {
    Error::parse(e.message, e.at.unwrap_or(0) as usize)
}
