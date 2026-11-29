//! MathJax's `texhtml/TexHtmlConfiguration.ts`.
//!
//! With `allowTexHTML`, MathJax puts the HTML of a `<tex-html>` tag in the
//! formula as it is, for the browser to lay out. formula-core lays out
//! math and has no HTML layout, and the option would put unfiltered HTML
//! in the output (MathJax ships it off for that reason): `allowTexHTML`
//! stays `false`, and setting it to `true` is refused (`check_options`).
//! `<` then reads as `<`, as it does without the package.
//!
//! Not carried over: the `config` hook that teaches MathJax's page search
//! (`HTMLDomStrings`) to keep `<tex-html>` tags, and the pre- and
//! postprocessors that hand the parser the document's DOM adaptor; they
//! work on a page, not on a formula.

use std::sync::LazyLock;

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, HandlerType, PResult, ParseResult};

use super::mappings;

/// `HtmlNodeMethods.TexHTML`: a `<tex-html>` tag, when `allowTexHTML` is
/// set; it never is here, so the `<` is left to the other maps.
pub(crate) fn tex_html(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    debug_assert!(
        !parser
            .options()
            .get("allowTexHTML")
            .is_some_and(OptValue::truthy)
    );
    Ok(ParseResult::Done(false))
}

/// The error for options that set `allowTexHTML` to `true`.
pub(crate) fn check_options(options: &OptionList) -> Result<(), String> {
    if options.get("allowTexHTML").is_some_and(OptValue::truthy) {
        return Err(
            "texhtml's allowTexHTML cannot be true: formula-core lays out math, not HTML"
                .to_string(),
        );
    }
    Ok(())
}

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! { "allowTexHTML" => false }
    });
    &OPTIONS
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `TexHtmlConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "texhtml",
    handler: &[(HandlerType::Character, &["tex-html"])],
    options,
    maps,
    ..Configuration::EMPTY
};
