//! The `retry` package of MathJax's testsuite (`Begingroup.test.ts`), for
//! its records (`testdata/mathjax-suite`): there `\retry` asks for a retry,
//! as `\require` would, the first time, and does nothing on the retry, and
//! the tests check the result of the retry. formula-core loads packages at
//! once and never retries, so `\retry` does nothing: the records check that
//! formula-core gives what MathJax gives once it has retried.

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::tex_parser::TexParser;
use crate::tex::token::Macro;
use crate::tex::token_map::{CommandMap, macro_map};
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

/// `\retry`, on the retry: nothing.
fn retry(_: &mut TexParser<'_>, _: &str, _: &[Arg]) -> PResult {
    DONE
}

static RETRY: std::sync::LazyLock<std::collections::HashMap<&'static str, Macro>> =
    std::sync::LazyLock::new(|| macro_map(&[("retry", retry as _, &[])]));

fn maps(registry: &mut MapHandler) {
    registry.register(std::rc::Rc::new(CommandMap::new("retry", Some(&*RETRY))));
}

/// `Configuration.create('retry', {handler: {macro: ['retry']}})`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "retry",
    handler: &[(HandlerType::Macro, &["retry"])],
    maps,
    ..Configuration::EMPTY
};
