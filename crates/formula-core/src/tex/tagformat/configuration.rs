//! MathJax's `tagformat/TagFormatConfiguration.ts`.
//!
//! MathJax's options are functions (`number: n => ...`, `tag: tag =>
//! [left, tag, right]`, `ref: tag => ...`, `id`, `url`), which its
//! `tagformatConfig` puts in a `Tags` class of its own. Here they are
//! templates, which a host gives as strings: `number` with `{n}` for the
//! number (`"A{n}"`), `tag` and `ref` with `{tag}` for the tag (`"[{tag}]"`,
//! `"**{tag}**"`). formula-core numbers equations when it lays them out, so
//! the templates are read once, when the package is configured, and kept in
//! its package data for the layout: `tag` is the tag form mathtools'
//! `\usetagform{default}` (and every formula without a `\usetagform`) uses,
//! `number` makes the number an equation gets, and `ref` is `\eqref`'s form.
//! `id` and `url` only make MathML ids and links' URLs, which formula-core
//! has no counterpart for: a host may not set them.

use crate::tex::options::{Def, Defaults};

use crate::ast::TagForm;
use crate::tex::configuration::Configuration;
use crate::tex::options::OptValue;
use crate::tex::parse_options::ParseOptions;

/// What [`tagformat_config`] read from the options: `None` where they are
/// MathJax's defaults (or the package is not loaded).
#[derive(Debug, Clone, Default)]
pub(crate) struct TagFormat {
    /// `formatNumber`: the `number` template.
    pub number: Option<String>,
    /// `formatTag`: the `tag` template, as a tag form.
    pub tag: Option<TagForm>,
    /// `formatRef`: the `ref` template, as a tag form (`''`: the tag's).
    pub reference: Option<TagForm>,
}

/// The package data's name.
const DATA: &str = "tagformat";

/// `TagFormatConfiguration`'s `OPTIONS`, as templates: MathJax's defaults.
const OPTIONS: Defaults = &[(
    "tagformat",
    Def::Map(&[
        ("number", Def::Str("{n}")),
        ("tag", Def::Str("({tag})")),
        // Empty: the tag's form (MathJax's `''`).
        ("ref", Def::Str("")),
        // MathJax's `mjx-eqn:` ids and `#` URLs; not settable here.
        ("id", Def::Str("")),
        ("url", Def::Str("")),
    ]),
)];

/// Checks a value a host gives for the `tagformat` option `key`
/// (`RenderOptions::package_options`): `tag` and a non-empty `ref` must
/// have one `{tag}`; `id` and `url`, which make MathML ids and URLs, may
/// not be set.
pub(crate) fn check_option(key: &str, value: &str) -> Result<(), String> {
    match key {
        "id" | "url" => Err(format!(
            "tagformat's '{key}' option is not supported (formula-core makes no MathML ids or URLs)"
        )),
        "tag" | "ref"
            if !(key == "ref" && value.is_empty()) && value.matches("{tag}").count() != 1 =>
        {
            Err(format!(
                "tagformat's '{key}' option must contain {{tag}} once"
            ))
        }
        _ => Ok(()),
    }
}

/// A template split at `{tag}`: what goes before the tag and after it.
fn split(template: &str) -> (&str, &str) {
    template.split_once("{tag}").unwrap_or((template, ""))
}

/// The `tagformat` option `key`, as a string.
fn option(options: &ParseOptions, key: &str) -> String {
    options
        .options()
        .get("tagformat")
        .and_then(OptValue::as_map)
        .and_then(|m| m.get(key))
        .and_then(OptValue::as_str)
        .unwrap_or("")
        .to_string()
}

/// `tagformatConfig`: reads the templates. MathJax makes a `Tags` class
/// whose `formatNumber`, `formatTag` and `formatRef` call the options; here
/// the layout, which numbers the equations, asks [`number_format`], and the
/// parser [`default_tag_form`] and [`ref_form`].
fn tagformat_config(options: &ParseOptions) {
    let number = option(options, "number");
    let tag = option(options, "tag");
    let reference = option(options, "ref");
    let format = crate::stack::run(|calls| async move {
        let parser = crate::tex::tex_parser::TexParser::new(
            crate::tex::source::Source::new(""),
            crate::tex::stack_item::EnvList::new(),
            options,
            calls,
        )
        .await
        .ok()?;
        // Each part as text (MathJax's `makeTag` parses `\text{part}`).
        let form = async |template: &str| {
            let (left, right) = split(template);
            crate::tex::mathtools::methods::tag_form_of(&parser, left, right, "")
                .await
                .ok()
        };
        let format = TagFormat {
            number: (number != "{n}").then_some(number),
            tag: if tag != "({tag})" {
                form(&tag).await
            } else {
                None
            },
            reference: if reference.is_empty() {
                None
            } else {
                form(&reference).await
            },
        };
        parser.mml();
        Some(format)
    });
    let Some(format) = format else {
        return;
    };
    options.package_data(DATA, TagFormat::default, |t| *t = format);
}

/// The tag form a formula's tags take when no other is in effect: the
/// `tag` template's, or amsmath's `(tag)`.
pub(crate) fn default_tag_form(options: &ParseOptions) -> TagForm {
    options
        .package_data(DATA, TagFormat::default, |t| t.tag.clone())
        .unwrap_or_default()
}

/// `formatRef`'s form: the `ref` template's, if one is given (`\eqref`
/// then ignores the tag form in effect, as MathJax's `formatRef` does).
pub(crate) fn ref_form(options: &ParseOptions) -> Option<TagForm> {
    options.package_data(DATA, TagFormat::default, |t| t.reference.clone())
}

/// `formatNumber`'s template, if not MathJax's default.
pub(crate) fn number_format(options: &ParseOptions) -> Option<String> {
    options.package_data(DATA, TagFormat::default, |t| t.number.clone())
}

/// `formatNumber(n)`: `n` in the `number` template (every `{n}` replaced).
pub(crate) fn format_number(template: Option<&str>, n: u32) -> String {
    match template {
        Some(t) => t.replace("{n}", &n.to_string()),
        None => n.to_string(),
    }
}

/// `TagFormatConfiguration`: its config method at priority 10, after
/// mathtools' (MathJax's makes its `Tags` class from the one in effect).
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "tagformat",
    options: OPTIONS,
    config: Some((tagformat_config, Some(10))),
    ..Configuration::EMPTY
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_checked_and_numbers_formatted() {
        assert!(check_option("tag", "[{tag}]").is_ok());
        assert!(check_option("tag", "[]").is_err());
        assert!(check_option("ref", "").is_ok());
        assert!(check_option("ref", "{tag}{tag}").is_err());
        assert!(check_option("id", "x").is_err());
        assert!(check_option("number", "A").is_ok());
        assert_eq!(format_number(Some("A{n}.{n}"), 3), "A3.3");
        assert_eq!(format_number(None, 3), "3");
        assert_eq!(split("|{tag}|"), ("|", "|"));
    }
}
