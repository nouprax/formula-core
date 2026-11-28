//! MathJax's `StackItemFactory.ts`: makes stack items by kind.

use std::collections::HashMap;

use crate::ast::Node;
use crate::stack_item_basics;

use super::parse_options::ParseOptions;
use super::stack_item::{BaseItem, Check, StackItem, base_check_item};
use super::tex_error::TexError;

/// Makes an item of a kind (`StackItemClass`).
pub(crate) type ItemConstructor = fn() -> Box<dyn StackItem>;

/// `StackItemFactory`: the kinds of item the configured packages define.
#[derive(Clone, Default)]
pub(crate) struct StackItemFactory {
    kinds: HashMap<&'static str, ItemConstructor>,
}

impl StackItemFactory {
    /// A factory for `items` and MathJax's default kind, `dummy`.
    pub(crate) fn new(items: &HashMap<&'static str, ItemConstructor>) -> Self {
        let mut kinds = items.clone();
        kinds
            .entry("dummy")
            .or_insert(|| Box::new(DummyItem::default()));
        StackItemFactory { kinds }
    }

    /// `setNodeClass`.
    pub(crate) fn set_node_class(&mut self, kind: &'static str, constructor: ItemConstructor) {
        self.kinds.insert(kind, constructor);
    }

    /// `create(kind)`: an item of `kind`, or a `dummy` one for a kind not
    /// defined.
    pub(crate) fn create(&self, kind: &str) -> Box<dyn StackItem> {
        let constructor = self
            .kinds
            .get(kind)
            .or_else(|| self.kinds.get("dummy"))
            .expect("the dummy kind is always defined");
        let mut item = constructor();
        // `BaseItem`'s constructor: an open item has an environment of its
        // own.
        if item.is_open() && item.base().env.is_none() {
            item.base_mut().env = Some(super::stack_item::new_env());
        }
        item
    }

    /// `create('mml', node)`.
    pub(crate) fn create_mml(&self, node: Node) -> Box<dyn StackItem> {
        let mut item = self.create("mml");
        item.base_mut().push(node);
        item
    }
}

/// `DummyItem`: the item a kind not defined makes.
#[derive(Default)]
pub(crate) struct DummyItem {
    base: BaseItem,
}

impl StackItem for DummyItem {
    stack_item_basics!("dummy");

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}
