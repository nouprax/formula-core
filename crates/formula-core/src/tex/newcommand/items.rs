//! MathJax's `newcommand/NewcommandItems.ts`.

use crate::stack_item_basics;
use crate::tex::base::items::mml_item;
use crate::tex::node_factory;
use crate::tex::parse_options::ParseOptions;
use crate::tex::stack_item::{BaseItem, Check, Pushed, StackItem, base_check_item};
use crate::tex::tex_error::TexError;

/// `BeginEnvItem`: a user's environment, waiting for its `\end`.
#[derive(Default)]
pub(crate) struct BeginEnvItem {
    base: BaseItem,
}

impl StackItem for BeginEnvItem {
    stack_item_basics!("beginEnv");

    fn is_open(&self) -> bool {
        true
    }

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_kind("end") {
            if item.get_name() != self.get_name() {
                return Err(TexError::new(
                    "EnvBadEnd",
                    "\\begin{%1} ended with \\end{%2}",
                    &[&self.get_name(), &item.get_name()],
                ));
            }
            let mml = node_factory::to_mml_inferred(self.base.take_nodes(), false);
            return Ok(Check::replace(vec![Pushed::New(mml_item(options, mml))]));
        }
        if item.is_kind("stop") {
            return Err(TexError::new(
                "EnvMissingEnd",
                "Missing \\end{%1}",
                &[&self.get_name()],
            ));
        }
        base_check_item(self, item, options)
    }
}
