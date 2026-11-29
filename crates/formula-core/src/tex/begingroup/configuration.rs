//! MathJax's `begingroup/BegingroupConfiguration.ts`.

use std::sync::LazyLock;

use crate::ast::Node;
use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::options::{OptValue, OptionList};
use crate::tex::parse_options::{PackageData, ParseOptions};
use crate::tex::types::HandlerType;

use super::mappings;
use super::stack::{BegingroupStack, with_stack};

fn options() -> &'static OptionList {
    static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
        crate::options! {
            "begingroup" => crate::options! {
                "allowGlobal" => OptValue::from(
                    ["let", "def", "newcommand", "DeclareMathOperator", "Newextarrow"]
                        .into_iter()
                        .map(OptValue::from)
                        .collect::<Vec<_>>(),
                ),
            },
        }
    });
    &OPTIONS
}

/// The `config` method: the stack of groups, in the package's data, over
/// newcommand's maps (made first if newcommand has not made them).
fn config(options: &ParseOptions) {
    crate::tex::newcommand::configuration::newcommand_config(options);
    let stack = BegingroupStack::new(options);
    options
        .package_data
        .borrow_mut()
        .insert("begingroup".into(), PackageData::new(stack));
}

/// The pre-filter: the groups a formula opened but did not finish end
/// (`begingroupStack(parser).remove()`).
fn remove(_tex: &mut String, options: &ParseOptions) {
    with_stack(options, |s| s.remove(options));
}

/// The post-filter: the groups open stay open for the formulas after
/// (`begingroupStack(parser).finish()`).
fn finish(_node: &mut Node, options: &ParseOptions) {
    with_stack(options, BegingroupStack::finish);
}

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
}

/// `BegingroupConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "begingroup",
    handler: &[(HandlerType::Macro, &["begingroup"])],
    options,
    maps,
    config: Some((config, None)),
    preprocessors: &[(remove, None)],
    postprocessors: &[(finish, None)],
    ..Configuration::EMPTY
};
