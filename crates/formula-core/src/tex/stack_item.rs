//! MathJax's `StackItem.ts`: the items of the parser's stack.
//!
//! Each kind of item implements [`StackItem`]; what all items share
//! (MathJax's `MmlStack` and `BaseItem`) is in [`BaseItem`], which every
//! item has. MathJax's `checkItem` returns the items to push in place of
//! the top one, which can include the top item itself (`this`) and the item
//! being pushed (`item`): here [`Pushed::This`] and [`Pushed::Item`] stand
//! for those, and [`Stack`](super::stack::Stack) moves them.

use crate::ast::Span;
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::Node;

use super::parse_options::ParseOptions;
use super::tex_error::TexError;

/// `EnvProp`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum EnvProp {
    Str(String),
    Num(f64),
    Bool(bool),
}

impl EnvProp {
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            EnvProp::Str(s) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn as_num(&self) -> Option<f64> {
        match self {
            EnvProp::Num(n) => Some(*n),
            _ => None,
        }
    }

    /// [`EnvProp::as_num`], for `Option::and_then` on a reference.
    pub(crate) fn as_num_ref(&self) -> Option<f64> {
        self.as_num()
    }

    /// JavaScript's truthiness.
    pub(crate) fn truthy(&self) -> bool {
        match self {
            EnvProp::Str(s) => !s.is_empty(),
            EnvProp::Num(n) => *n != 0.0 && !n.is_nan(),
            EnvProp::Bool(b) => *b,
        }
    }
}

/// `EnvList`: the settings in effect (`font`, `style`, ...).
pub(crate) type EnvList = HashMap<String, EnvProp>;

/// An `EnvList` that items share, as MathJax's items share one object.
pub(crate) type Env = Rc<RefCell<EnvList>>;

/// A new, empty environment.
pub(crate) fn new_env() -> Env {
    Rc::new(RefCell::new(EnvList::new()))
}

/// `Prop`: a value an item keeps (`PropList`'s values).
#[derive(Debug, Clone)]
pub(crate) enum Prop {
    Str(String),
    Num(f64),
    Bool(bool),
    Node(Node),
    /// Nodes an item set aside (MathJax keeps them as a row node).
    Nodes(Vec<Node>),
}

impl Prop {
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Prop::Str(s) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn as_num(&self) -> Option<f64> {
        match self {
            Prop::Num(n) => Some(*n),
            _ => None,
        }
    }

    /// JavaScript's truthiness.
    pub(crate) fn truthy(&self) -> bool {
        match self {
            Prop::Str(s) => !s.is_empty(),
            Prop::Num(n) => *n != 0.0 && !n.is_nan(),
            Prop::Bool(b) => *b,
            Prop::Node(_) | Prop::Nodes(_) => true,
        }
    }
}

impl From<&str> for Prop {
    fn from(s: &str) -> Self {
        Prop::Str(s.to_string())
    }
}

impl From<String> for Prop {
    fn from(s: String) -> Self {
        Prop::Str(s)
    }
}

impl From<bool> for Prop {
    fn from(b: bool) -> Self {
        Prop::Bool(b)
    }
}

impl From<f64> for Prop {
    fn from(n: f64) -> Self {
        Prop::Num(n)
    }
}

impl From<Vec<Node>> for Prop {
    fn from(n: Vec<Node>) -> Self {
        Prop::Nodes(n)
    }
}

impl From<Node> for Prop {
    fn from(n: Node) -> Self {
        Prop::Node(n)
    }
}

/// `PropList`.
pub(crate) type PropList = HashMap<&'static str, Prop>;

/// What `checkItem` asks to push in place of the top item.
pub(crate) enum Pushed {
    /// A new item.
    New(Box<dyn StackItem>),
    /// A node (pushed as an `mml` item).
    Node(Node),
    /// The top item itself (MathJax's `this`).
    This,
    /// The item being pushed (MathJax's `item`).
    Item,
}

/// `CheckType`: the items to push in place of the top one (`None`: keep
/// it), and whether the item being pushed is to be pushed. `keep`: the top
/// item takes the item being pushed ([`StackItem::keep`]), as bussproofs'
/// `ProofTreeItem` pushes it onto a stack of its own.
pub(crate) struct Check {
    pub top: Option<Vec<Pushed>>,
    pub success: bool,
    pub keep: bool,
}

impl Check {
    /// `BaseItem.fail`.
    pub(crate) const FAIL: Check = Check {
        top: None,
        success: false,
        keep: false,
    };
    /// `BaseItem.success`.
    pub(crate) const SUCCESS: Check = Check {
        top: None,
        success: true,
        keep: false,
    };
    /// `BaseItem.fail`, the item kept by the top one.
    pub(crate) const KEEP: Check = Check {
        top: None,
        success: false,
        keep: true,
    };

    /// `[[...pushed], true]`.
    pub(crate) fn replace(pushed: Vec<Pushed>) -> Check {
        Check {
            top: Some(pushed),
            success: true,
            keep: false,
        }
    }
}

/// What every item has: MathJax's `MmlStack` (the nodes) and `BaseItem`
/// (the properties and the environment).
#[derive(Debug, Default)]
pub(crate) struct BaseItem {
    nodes: Vec<Node>,
    properties: PropList,
    /// `env`: open items have one of their own; others get the stack's
    /// when they are pushed.
    pub env: Option<Env>,
    pub global: Option<Env>,
    /// `startI`, `stopI`: where the item's command starts and ends in the
    /// string the parser was parsing. (Its `startStr`, that string, is not
    /// kept: nothing reads it, and keeping it would copy the string again
    /// after each expansion.)
    pub start_i: usize,
    pub stop_i: usize,
    /// The span of the call that pushed the item: a node it makes when it
    /// is closed spans from its call to the closing item's.
    pub span: Span,
}

impl BaseItem {
    /// `Push`.
    pub(crate) fn push(&mut self, node: Node) {
        self.nodes.push(node);
    }

    /// `Pop`.
    pub(crate) fn pop(&mut self) -> Option<Node> {
        self.nodes.pop()
    }

    /// `First`: the node on top, the last pushed (MathJax's `First` is
    /// `_nodes[Size() - 1]`).
    pub(crate) fn first(&self) -> Option<&Node> {
        self.nodes.last()
    }

    pub(crate) fn first_mut(&mut self) -> Option<&mut Node> {
        self.nodes.last_mut()
    }

    /// Takes the `First` node out (MathJax reads `item.First` and drops
    /// the item).
    pub(crate) fn take_first(&mut self) -> Option<Node> {
        self.nodes.pop()
    }

    /// `First = node`.
    pub(crate) fn set_first(&mut self, node: Node) {
        match self.nodes.last_mut() {
            Some(first) => *first = node,
            None => self.nodes.push(node),
        }
    }

    /// `Size`.
    pub(crate) fn size(&self) -> usize {
        self.nodes.len()
    }

    pub(crate) fn take_nodes(&mut self) -> Vec<Node> {
        std::mem::take(&mut self.nodes)
    }

    pub(crate) fn get_property(&self, key: &str) -> Option<&Prop> {
        self.properties.get(key)
    }

    pub(crate) fn take_property(&mut self, key: &str) -> Option<Prop> {
        self.properties.remove(key)
    }

    pub(crate) fn set_property(&mut self, key: &'static str, value: impl Into<Prop>) -> &mut Self {
        self.properties.insert(key, value.into());
        self
    }

    /// `getName`.
    pub(crate) fn get_name(&self) -> String {
        self.get_property("name")
            .and_then(Prop::as_str)
            .unwrap_or_default()
            .to_string()
    }

    /// `clearEnv`.
    pub(crate) fn clear_env(&self) {
        if let Some(env) = &self.env {
            env.borrow_mut().clear();
        }
    }
}

/// `StackItem`.
pub(crate) trait StackItem: Any {
    /// `kind`.
    fn kind(&self) -> &'static str;
    fn base(&self) -> &BaseItem;
    fn base_mut(&mut self) -> &mut BaseItem;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn into_any(self: Box<Self>) -> Box<dyn Any>;

    /// `isOpen`: the item starts a group (and has an environment of its
    /// own).
    fn is_open(&self) -> bool {
        false
    }

    /// `isClose`: the item ends a group.
    fn is_close(&self) -> bool {
        false
    }

    /// `isFinal`: the item is finished (an `mml` item).
    fn is_final(&self) -> bool {
        false
    }

    /// `copyEnv`: whether the item's environment starts as a copy of the
    /// one in effect.
    fn copy_env(&self) -> bool {
        true
    }

    /// `errors`: the error for an item of `kind` closing this one, as
    /// MathJax's static `errors` tables give it per class.
    fn errors(&self, kind: &str) -> Option<(&'static str, &'static str)> {
        base_errors(kind)
    }

    /// `checkItem`: what to do when `item` is pushed onto this one.
    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError>;

    /// Takes `item`, which [`StackItem::check_item`] asked to keep
    /// ([`Check::KEEP`]); MathJax's item keeps the item it is given.
    fn keep(&mut self, _item: Box<dyn StackItem>, _options: &ParseOptions) -> Result<(), TexError> {
        Ok(())
    }

    /// `isKind`.
    fn is_kind(&self, kind: &str) -> bool {
        self.kind() == kind
    }

    /// `getName`.
    fn get_name(&self) -> String {
        self.base().get_name()
    }
}

impl dyn StackItem {
    pub(crate) fn downcast_mut<T: StackItem>(&mut self) -> Option<&mut T> {
        self.as_any_mut().downcast_mut()
    }

    pub(crate) fn get_property(&self, key: &str) -> Option<&Prop> {
        self.base().get_property(key)
    }

    /// `First`.
    pub(crate) fn first(&self) -> Option<&Node> {
        self.base().first()
    }

    pub(crate) fn size(&self) -> usize {
        self.base().size()
    }
}

/// `BaseItem.errors`.
pub(crate) fn base_errors(kind: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        "end" => (
            "MissingBeginExtraEnd",
            "Missing \\begin{%1} or extra \\end{%1}",
        ),
        "close" => (
            "ExtraCloseMissingOpen",
            "Extra close brace or missing open brace",
        ),
        "right" => ("MissingLeftExtraRight", "Missing \\left or extra \\right"),
        "middle" => ("ExtraMiddle", "Extra \\middle"),
        _ => return None,
    })
}

/// `BaseItem.checkItem`: what every item does that has no rule of its own
/// for `item`.
pub(crate) fn base_check_item(
    this: &mut dyn StackItem,
    item: &mut dyn StackItem,
    _options: &ParseOptions,
) -> Result<Check, TexError> {
    if item.is_kind("over") && this.is_open() {
        let num = this.base_mut().take_nodes();
        item.base_mut().set_property("num", Prop::Nodes(num));
    }
    if item.is_kind("cell") && this.is_open() {
        if item.get_property("linebreak").is_some_and(Prop::truthy) {
            return Ok(Check::FAIL);
        }
        return Err(TexError::new(
            "Misplaced",
            "Misplaced %1",
            &[&item.get_name()],
        ));
    }
    if item.is_close()
        && let Some((id, message)) = this.errors(item.kind())
    {
        return Err(TexError::new(id, message, &[&item.get_name()]));
    }
    if !item.is_final() {
        return Ok(Check::SUCCESS);
    }
    // `this.Push(item.First)`; an inferred row's nodes go in one by one,
    // as `TexParser.Push` pushes them.
    if item.get_property("inferred").is_some() {
        for node in item.base_mut().take_nodes() {
            this.base_mut().push(node);
        }
    } else if let Some(first) = item.base_mut().take_first() {
        this.base_mut().push(first);
    }
    Ok(Check::FAIL)
}

/// Implements the parts of [`StackItem`] every item writes the same way.
#[macro_export]
macro_rules! stack_item_basics {
    ($kind:literal) => {
        fn kind(&self) -> &'static str {
            $kind
        }
        fn base(&self) -> &$crate::tex::stack_item::BaseItem {
            &self.base
        }
        fn base_mut(&mut self) -> &mut $crate::tex::stack_item::BaseItem {
            &mut self.base
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
        fn into_any(self: Box<Self>) -> Box<dyn std::any::Any> {
            self
        }
    };
}
