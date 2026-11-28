//! MathJax's `Tags.ts`: equation numbers, `\tag` and `\label`.

use std::collections::HashMap;

use super::node_factory::Mml;

use super::options::OptionList;
use super::stack_item::Env;

/// Makes a kind of tags (`TagsClass`).
pub type TagsConstructor = fn() -> Box<dyn Tags>;

/// `Tags`.
pub trait Tags {
    /// `finalize(node, env)`: the formula's node, with its number or tag.
    fn finalize(&mut self, node: Mml, _env: &Env) -> Mml {
        node
    }

    /// `resetTag`.
    fn reset_tag(&mut self) {}
}

/// `NoTags`.
#[derive(Default)]
pub struct NoTags;

impl Tags for NoTags {}

/// `TagsFactory`: the kinds of tags, by name.
pub struct TagsFactory {
    tags: HashMap<&'static str, TagsConstructor>,
}

impl TagsFactory {
    pub fn new(tags: &HashMap<&'static str, TagsConstructor>) -> Self {
        let mut all: HashMap<&'static str, TagsConstructor> = HashMap::new();
        all.insert("none", || Box::new(NoTags));
        all.extend(tags.iter().map(|(k, v)| (*k, *v)));
        TagsFactory { tags: all }
    }

    /// `TagsFactory.OPTIONS`.
    pub fn options() -> OptionList {
        crate::options! { "tags" => "none" }
    }

    /// Tags that do nothing.
    pub fn none() -> Box<dyn Tags> {
        Box::new(NoTags)
    }

    /// `addTags`.
    pub fn add_tags(&mut self, tags: &[(&'static str, TagsConstructor)]) {
        self.tags.extend(tags.iter().copied());
    }

    /// `create(name)` for the `tags` option, `none` for a name not known.
    pub fn create(&self, options: &OptionList) -> Result<Box<dyn Tags>, String> {
        let name = options.get("tags").and_then(|t| t.as_str()).unwrap_or("none");
        let constructor = self.tags.get(name).or_else(|| self.tags.get("none")).expect("none");
        Ok(constructor())
    }
}
