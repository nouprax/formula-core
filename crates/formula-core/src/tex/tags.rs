//! MathJax's `Tags.ts`: equation numbers, `\tag` and `\label`.
//!
//! MathJax numbers equations as it parses them. formula-core's AST says
//! which rows are numbered and what `\tag` and `\label` give them
//! ([`TagSpec`]), and the numbers are given when a document is laid out
//! (`RenderOptions::tags`, `render_document`), so a formula parses the same
//! wherever it is in a document. The tags here collect what `\tag`,
//! `\notag` and `\label` say, environment by environment, as MathJax's do.

use std::sync::LazyLock;

use crate::ast::Span;
use std::collections::HashMap;

use crate::ast::{Node, TagSpec, Text};

use super::node_factory::Mml;
use super::options::OptionList;
use super::stack_item::{Env, EnvProp};

/// Makes a kind of tags (`TagsClass`).
pub(crate) type TagsConstructor = fn() -> Box<dyn Tags>;

/// `TagInfo`: what the environment being parsed says about its tags.
#[derive(Debug, Clone, Default)]
pub(crate) struct TagInfo {
    /// `env`: the environment's name (empty for the formula itself).
    pub env: String,
    pub taggable: bool,
    /// `tag`: `\tag{...}`'s text, and whether it is shown as is (`\tag*`).
    pub tag: Option<(Text, bool)>,
    /// `noTag`: `\notag`.
    pub no_tag: bool,
    /// `labelId`: `\label{...}`.
    pub label: String,
    /// amsmath's `\raise@tag`, which `\raisetag{dimen}` sets.
    pub raise: Option<crate::ast::Length>,
}

/// `Tags`.
pub(crate) trait Tags {
    /// The state they share (MathJax's `AbstractTags` fields).
    fn state(&mut self) -> &mut AbstractTags;

    /// `start(env, taggable, defaultTags)`. Equations are numbered at
    /// layout, so `defaultTags` is not kept.
    fn start(&mut self, env: &str, taggable: bool, _default_tags: bool) {
        let s = self.state();
        let label = std::mem::take(&mut s.current.label);
        let current = std::mem::take(&mut s.current);
        s.stack.push(current);
        s.current = TagInfo {
            env: env.to_string(),
            taggable,
            label,
            ..TagInfo::default()
        };
    }

    /// `end`.
    fn end(&mut self) {
        let s = self.state();
        let label = s.current.label.clone();
        let current = s.stack.pop().unwrap_or_default();
        let ended = std::mem::replace(&mut s.current, current);
        s.history.push(ended);
        if !label.is_empty() && s.current.label.is_empty() {
            s.current.label = label;
        }
    }

    /// `tag(tag, noFormat)`.
    fn tag(&mut self, tag: Text, no_format: bool) {
        let s = self.state();
        s.current.tag = Some((tag, no_format));
        s.current.no_tag = false;
    }

    /// `notag`.
    fn notag(&mut self) {
        let s = self.state();
        s.current.tag = None;
        s.current.no_tag = true;
    }

    /// `label`.
    fn label(&mut self) -> String {
        self.state().current.label.clone()
    }

    fn set_label(&mut self, label: &str) {
        self.state().current.label = label.to_string();
    }

    /// `getTag`: what the row (or equation) gets, taken out of the current
    /// tag info. A numbered environment's row with no `\tag` and no
    /// `\notag` gets the next number when the document is laid out.
    fn get_tag(&mut self) -> TagSpec {
        let s = self.state();
        let label = std::mem::take(&mut s.current.label);
        if !label.is_empty() {
            s.labels.insert(label.clone(), ());
        }
        TagSpec {
            tag: s.current.tag.take(),
            no_tag: std::mem::take(&mut s.current.no_tag),
            label: (!label.is_empty()).then_some(label),
            // Emptied for each equation, as amsmath's `\raise@tag`.
            raise: s.current.raise.take(),
        }
    }

    /// `resetTag`.
    fn reset_tag(&mut self) {
        let s = self.state();
        s.history.clear();
        s.stack.clear();
        s.current = TagInfo::default();
        s.labels.clear();
    }

    /// `finalize(node, env)`: a displayed formula with a `\tag`, a
    /// `\label` or a `\notag` of its own is an equation with that tag.
    fn finalize(&mut self, node: Mml, env: &Env, form: crate::ast::TagForm) -> Mml {
        let display = env.borrow().get("display").is_some_and(EnvProp::truthy);
        let s = self.state();
        // A `\notag` too, which the layout's numbering (`tags: all`) heeds,
        // and a `\raisetag`, for the number it gives.
        if !display
            || !s.current.env.is_empty()
            || (s.current.tag.is_none()
                && s.current.label.is_empty()
                && !s.current.no_tag
                && s.current.raise.is_none())
        {
            return node;
        }
        let spec = self.get_tag();
        Mml::Node(en_tag(node.into_nodes(), spec, form))
    }

    /// The labels the formula defines so far (`labels`).
    fn has_label(&mut self, label: &str) -> bool {
        self.state().labels.contains_key(label)
    }
}

/// `enTag`: a display of `nodes` with the tag `spec`.
pub(crate) fn en_tag(nodes: Vec<Node>, spec: TagSpec, form: crate::ast::TagForm) -> Node {
    Node::Equations(
        Box::new(crate::ast::Equations {
            kind: crate::ast::EquationKind::Display,
            numbered: false,
            body: vec![Node::Row(nodes, Span::NONE)],
            tags: vec![spec],
            spacing: crate::ast::PairSpacing::Natural,
            tags_left: false,
            shoves: Vec::new(),
            tag_forms: vec![form],
            sub_numbered: false,
        }),
        Span::NONE,
    )
}

/// `AbstractTags`' state.
#[derive(Debug, Default, Clone)]
pub(crate) struct AbstractTags {
    pub current: TagInfo,
    pub history: Vec<TagInfo>,
    stack: Vec<TagInfo>,
    /// `labels`: the formula's.
    pub labels: HashMap<String, ()>,
}

/// `NoTags` (`tags: 'none'`), and the tags all kinds are here: what is
/// numbered is decided at layout.
#[derive(Default)]
pub(crate) struct NoTags(AbstractTags);

impl Tags for NoTags {
    fn state(&mut self) -> &mut AbstractTags {
        &mut self.0
    }
}

/// `TagsFactory`: the kinds of tags, by name.
pub(crate) struct TagsFactory {
    tags: HashMap<&'static str, TagsConstructor>,
}

impl TagsFactory {
    pub(crate) fn new(tags: &HashMap<&'static str, TagsConstructor>) -> Self {
        let mut all: HashMap<&'static str, TagsConstructor> = HashMap::new();
        all.insert("none", || Box::new(NoTags::default()));
        all.insert("all", || Box::new(NoTags::default()));
        all.extend(tags.iter().map(|(k, v)| (*k, *v)));
        TagsFactory { tags: all }
    }

    /// `TagsFactory.OPTIONS`.
    pub(crate) fn options() -> &'static OptionList {
        static OPTIONS: LazyLock<OptionList> = LazyLock::new(|| {
            crate::options! {
                "tags" => "none",
                "tagSide" => "right",
                "tagIndent" => "0.8em",
                "useLabelIds" => true,
                "ignoreDuplicateLabels" => false,
                "tagAlign" => "baseline",
            }
        });
        &OPTIONS
    }

    /// Tags that do nothing.
    pub(crate) fn none() -> Box<dyn Tags> {
        Box::new(NoTags::default())
    }

    /// `addTags`.
    pub(crate) fn add_tags(&mut self, tags: &[(&'static str, TagsConstructor)]) {
        self.tags.extend(tags.iter().copied());
    }

    /// `create(name)` for the `tags` option, `none` for a name not known.
    pub(crate) fn create(&self, options: &OptionList) -> Result<Box<dyn Tags>, String> {
        let name = options
            .get("tags")
            .and_then(|t| t.as_str())
            .unwrap_or("none");
        let constructor = self
            .tags
            .get(name)
            .or_else(|| self.tags.get("none"))
            .expect("none");
        Ok(constructor())
    }
}
