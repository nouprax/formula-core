//! MathJax's `base/BaseItems.ts`: the stack items of the base package.

use crate::ast::{Node, Style};
use crate::stack_item_basics;
use crate::tex::node_factory::{self, Mml};
use crate::tex::parse_options::ParseOptions;
use crate::tex::stack_item::{BaseItem, Check, Prop, Pushed, StackItem, base_check_item, base_errors};
use crate::tex::tex_error::TexError;

/// The node an `mml` item stands for: its node, or a row of its nodes if
/// it holds an inferred row.
pub fn item_node(item: &mut dyn StackItem) -> Option<Node> {
    if item.get_property("inferred").is_some() {
        return Some(Node::Row(item.base_mut().take_nodes()));
    }
    item.base_mut().take_first()
}

/// An `mml` item for what a parse made.
pub fn mml_item(options: &ParseOptions, mml: Mml) -> Box<dyn StackItem> {
    match mml {
        Mml::Node(node) => options.item_factory().create_mml(node),
        Mml::Inferred(nodes) => {
            let mut item = options.item_factory().create("mml");
            for node in nodes {
                item.base_mut().push(node);
            }
            item.base_mut().set_property("inferred", true);
            item
        }
    }
}

macro_rules! item {
    ($(#[$doc:meta])* $name:ident, $kind:literal) => {
        $(#[$doc])*
        #[derive(Default)]
        pub struct $name {
            base: BaseItem,
        }
    };
}

item!(
    /// `StartItem`: the bottom of a parser's stack.
    StartItem, "start"
);

impl StackItem for StartItem {
    stack_item_basics!("start");

    fn is_open(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        if item.is_kind("stop") {
            let nodes = self.base.take_nodes();
            let mut mml = node_factory::to_mml_inferred(nodes, false);
            let inner = self
                .base
                .global
                .as_ref()
                .and_then(|g| g.borrow().get("isInner").cloned())
                .is_some_and(|p| p.truthy());
            if !inner {
                let env = self.base.env.clone().unwrap_or_else(crate::tex::stack_item::new_env);
                mml = options.tags().finalize(mml, &env);
            }
            return Ok(Check::replace(vec![Pushed::New(mml_item(options, mml))]));
        }
        base_check_item(self, item, options)
    }
}

item!(
    /// `StopItem`: the end of a parse.
    StopItem, "stop"
);

impl StackItem for StopItem {
    stack_item_basics!("stop");

    fn is_close(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

item!(
    /// `OpenItem`: `{`.
    OpenItem, "open"
);

impl StackItem for OpenItem {
    stack_item_basics!("open");

    fn is_open(&self) -> bool {
        true
    }

    fn errors(&self, kind: &str) -> Option<(&'static str, &'static str)> {
        match kind {
            "stop" => Some(("ExtraOpenMissingClose", "Extra open brace or missing close brace")),
            _ => base_errors(kind),
        }
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        if item.is_kind("close") {
            let nodes = self.base.take_nodes();
            let node = node_factory::ord_atom(nodes);
            return Ok(Check::replace(vec![Pushed::Node(node)]));
        }
        base_check_item(self, item, options)
    }
}

item!(
    /// `CloseItem`: `}`.
    CloseItem, "close"
);

impl StackItem for CloseItem {
    stack_item_basics!("close");

    fn is_close(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

item!(
    /// `NullItem`: pushed for its effect on the item below; never kept.
    NullItem, "null"
);

impl StackItem for NullItem {
    stack_item_basics!("null");

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

item!(
    /// `MmlItem`: a finished node.
    MmlItem, "mml"
);

impl StackItem for MmlItem {
    stack_item_basics!("mml");

    fn is_final(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

/// Where a script goes: `msubsup`'s `sup` or `sub` (and `munderover`'s
/// `over` or `under`: in the AST both are [`Node::Scripts`]).
pub const SUP: &str = "sup";
pub const SUB: &str = "sub";

item!(
    /// `PrimeItem`: a base and its primes, waiting to see whether a
    /// superscript follows.
    PrimeItem, "prime"
);

impl StackItem for PrimeItem {
    stack_item_basics!("prime");

    fn check_item(&mut self, item: &mut dyn StackItem, _options: &ParseOptions) -> Result<Check, TexError> {
        let mut nodes = self.base.take_nodes();
        let primes = nodes.pop().unwrap_or(Node::Row(Vec::new()));
        let base = nodes.pop().unwrap_or(Node::Row(Vec::new()));
        let node = match base {
            Node::Scripts { base, sup: None, sub } => Node::Scripts {
                base,
                sup: Some(Box::new(primes)),
                sub,
            },
            base => Node::Scripts {
                base: Box::new(base),
                sup: Some(Box::new(primes)),
                sub: None,
            },
        };
        let _ = item;
        Ok(Check::replace(vec![Pushed::Node(node), Pushed::Item]))
    }
}

item!(
    /// `SubsupItem`: a base waiting for its script.
    SubsupItem, "subsup"
);

impl StackItem for SubsupItem {
    stack_item_basics!("subsup");

    fn errors(&self, kind: &str) -> Option<(&'static str, &'static str)> {
        match kind {
            "stop" => Some(("MissingScript", "Missing superscript or subscript argument")),
            "sup" => Some(("MissingOpenForSup", "Missing open brace for superscript")),
            "sub" => Some(("MissingOpenForSub", "Missing open brace for subscript")),
            _ => base_errors(kind),
        }
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        if item.is_kind("open") || item.is_kind("left") {
            return Ok(Check::SUCCESS);
        }
        let position = self
            .base
            .get_property("position")
            .and_then(Prop::as_str)
            .unwrap_or(SUP)
            .to_string();
        if item.is_kind("mml") {
            let mut script = item_node(item).unwrap_or(Node::Row(Vec::new()));
            let primes = self.base.take_property("primes").and_then(|p| match p {
                Prop::Node(n) => Some(n),
                _ => None,
            });
            let mut top = self.base.take_first().unwrap_or(Node::Row(Vec::new()));
            if let Some(primes) = primes {
                if position != SUP {
                    set_script(&mut top, SUP, primes);
                } else {
                    script = Node::Row(vec![primes, script]);
                }
            }
            set_script(&mut top, &position, script);
            return Ok(Check::replace(vec![Pushed::Node(top)]));
        }
        base_check_item(self, item, options)?;
        let (id, message) = self.errors(&position).expect("sub and sup have errors");
        Err(TexError::new(id, message, &[]))
    }
}

/// `NodeUtil.setChild(top, position, script)` on a [`Node::Scripts`].
pub fn set_script(top: &mut Node, position: &str, script: Node) {
    if let Node::Scripts { sup, sub, .. } = top {
        let slot = if position == SUB { sub } else { sup };
        *slot = Some(Box::new(script));
    }
}

/// The script of `position` of a [`Node::Scripts`] (`getChildAt`).
pub fn script_of<'n>(node: &'n Node, position: &str) -> Option<&'n Node> {
    match node {
        Node::Scripts { sup, sub, .. } => {
            let slot = if position == SUB { sub } else { sup };
            slot.as_deref()
        }
        _ => None,
    }
}

item!(
    /// `OverItem`: `\over` and friends, waiting for the denominator.
    OverItem, "over"
);

impl OverItem {
    pub fn new() -> Self {
        let mut item = OverItem::default();
        item.base.set_property("name", "\\over");
        item
    }
}

impl StackItem for OverItem {
    stack_item_basics!("over");

    fn is_close(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        if item.is_kind("over") {
            return Err(TexError::new("AmbiguousUseOf", "Ambiguous use of %1", &[&item.get_name()]));
        }
        if item.is_close() {
            let num = match self.base.take_property("num") {
                Some(Prop::Nodes(nodes)) => nodes,
                _ => Vec::new(),
            };
            let den = self.base.take_nodes();
            let thickness = self.base.get_property("thickness").and_then(Prop::as_num).map(|t| t as f32);
            let ldelim = self.base.get_property("ldelim").and_then(Prop::as_str).map(String::from);
            let rdelim = self.base.get_property("rdelim").and_then(Prop::as_str).map(String::from);
            let node = node_factory::over(num, den, thickness, ldelim.as_deref(), rdelim.as_deref());
            return Ok(Check::replace(vec![Pushed::Node(node), Pushed::Item]));
        }
        base_check_item(self, item, options)
    }
}

item!(
    /// `LeftItem`: `\left`, waiting for `\right`.
    LeftItem, "left"
);

impl StackItem for LeftItem {
    stack_item_basics!("left");

    fn is_open(&self) -> bool {
        true
    }

    fn errors(&self, kind: &str) -> Option<(&'static str, &'static str)> {
        match kind {
            "stop" => Some(("ExtraLeftMissingRight", "Extra \\left or missing \\right")),
            _ => base_errors(kind),
        }
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        if item.is_kind("right") {
            let open = self.base.get_property("delim").and_then(Prop::as_str).map(String::from);
            let close = item.get_property("delim").and_then(Prop::as_str).map(String::from);
            let body = self.base.take_nodes();
            let node = node_factory::fenced(open.as_deref(), body, close.as_deref());
            return Ok(Check::replace(vec![Pushed::Node(node)]));
        }
        if item.is_kind("middle") {
            let delim = item.get_property("delim").and_then(Prop::as_str).map(String::from);
            self.base.push(Node::Middle(node_factory::delimiter_char(delim.as_deref())));
            // \middle closes the group: the environment starts over.
            if let Some(env) = &self.base.env {
                env.borrow_mut().clear();
            }
            return Ok(Check::replace(vec![Pushed::This]));
        }
        base_check_item(self, item, options)
    }
}

item!(
    /// `Middle`: `\middle`.
    MiddleItem, "middle"
);

impl StackItem for MiddleItem {
    stack_item_basics!("middle");

    fn is_close(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

item!(
    /// `RightItem`: `\right`.
    RightItem, "right"
);

impl StackItem for RightItem {
    stack_item_basics!("right");

    fn is_close(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

item!(
    /// `BeginItem`: `\begin{name}`, waiting for its `\end`.
    BeginItem, "begin"
);

impl StackItem for BeginItem {
    stack_item_basics!("begin");

    fn is_open(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        if item.is_kind("end") {
            if item.get_name() != self.get_name() {
                return Err(TexError::new(
                    "EnvBadEnd",
                    "\\begin{%1} ended with \\end{%2}",
                    &[&self.get_name(), &item.get_name()],
                ));
            }
            let nodes = self.base.take_nodes();
            let mml = node_factory::to_mml_inferred(nodes, false);
            return Ok(Check::replace(vec![Pushed::New(mml_item(options, mml))]));
        }
        if item.is_kind("stop") {
            return Err(TexError::new("EnvMissingEnd", "Missing \\end{%1}", &[&self.get_name()]));
        }
        base_check_item(self, item, options)
    }
}

item!(
    /// `EndItem`: `\end{name}`.
    EndItem, "end"
);

impl StackItem for EndItem {
    stack_item_basics!("end");

    fn is_close(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

item!(
    /// `StyleItem`: `\displaystyle`, `\large`, ...: the nodes after it, to
    /// the end of the group, in the style. In the AST the switch stays in
    /// the list, as TeX's style nodes do, so the nodes go on in it.
    StyleItem, "style"
);

impl StackItem for StyleItem {
    stack_item_basics!("style");

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        if !item.is_close() {
            return base_check_item(self, item, options);
        }
        let mut nodes = Vec::new();
        if let Some(Prop::Node(switch)) = self.base.take_property("switch") {
            nodes.push(switch);
        }
        nodes.extend(self.base.take_nodes());
        Ok(Check::replace(vec![
            Pushed::New(mml_item(options, Mml::Inferred(nodes))),
            Pushed::Item,
        ]))
    }
}

/// The style switch `\displaystyle` and friends make, by MathJax's names
/// (`D`, `T`, `S`, `SS`).
pub fn style_switch(tex_style: &str) -> Node {
    Node::StyleSwitch(match tex_style {
        "D" => Style::Display,
        "T" => Style::Text,
        "S" => Style::Script,
        _ => Style::ScriptScript,
    })
}

item!(
    /// `CellItem`: `&` and `\\`.
    CellItem, "cell"
);

impl StackItem for CellItem {
    stack_item_basics!("cell");

    fn is_close(&self) -> bool {
        true
    }

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

item!(
    /// `FnItem`: a function name (`\sin`), and what follows it. MathJax
    /// puts an invisible function application between them; TeX puts
    /// nothing, so the item only passes the next one on.
    FnItem, "fn"
);

impl StackItem for FnItem {
    stack_item_basics!("fn");

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        if let Some(top) = self.base.take_first() {
            if item.is_open() {
                self.base.push(top);
                return Ok(Check::SUCCESS);
            }
            return Ok(Check::replace(vec![Pushed::Node(top), Pushed::Item]));
        }
        base_check_item(self, item, options)
    }
}

item!(
    /// `PositionItem`: `\raise`, `\lower`, `\moveleft`, `\moveright`,
    /// waiting for their box.
    PositionItem, "position"
);

impl StackItem for PositionItem {
    stack_item_basics!("position");

    fn check_item(&mut self, item: &mut dyn StackItem, options: &ParseOptions) -> Result<Check, TexError> {
        if item.is_close() {
            return Err(TexError::new("MissingBoxFor", "Missing box for %1", &[&self.get_name()]));
        }
        if item.is_final() {
            let length = |p: Option<Prop>| match p {
                Some(Prop::Node(Node::Kern(l))) => l,
                _ => crate::ast::Length::default(),
            };
            let dx = length(self.base.take_property("dx"));
            let dy = length(self.base.take_property("dy"));
            let body = item_node(item).unwrap_or(Node::Row(Vec::new()));
            return Ok(Check::replace(vec![Pushed::Node(Node::Shift {
                dx,
                dy,
                body: Box::new(body),
            })]));
        }
        base_check_item(self, item, options)
    }
}

item!(
    /// `NonscriptItem`: `\nonscript`, on the space after it.
    NonscriptItem, "nonscript"
);

impl StackItem for NonscriptItem {
    stack_item_basics!("nonscript");

    fn check_item(&mut self, _item: &mut dyn StackItem, _options: &ParseOptions) -> Result<Check, TexError> {
        Ok(Check::replace(vec![Pushed::Node(Node::NonScript), Pushed::Item]))
    }
}

item!(
    /// `NotItem`: `\not`, on the symbol after it: a relation's negated form
    /// (`\not=` is `≠`), or else TeX's zero-width slash over it.
    NotItem, "not"
);

impl StackItem for NotItem {
    stack_item_basics!("not");

    fn check_item(&mut self, item: &mut dyn StackItem, _options: &ParseOptions) -> Result<Check, TexError> {
        if item.is_kind("open") || item.is_kind("left") {
            return Ok(Check::SUCCESS);
        }
        if item.is_kind("mml") && item.size() == 1 {
            if let Some(Node::Symbol { ch, class }) = item.first().cloned()
                && let Some(negated) = crate::symbols::negated(ch)
            {
                item.base_mut().set_first(Node::Symbol { ch: negated, class });
                return Ok(Check::replace(vec![Pushed::Item]));
            }
            let next = item_node(item).unwrap_or(Node::Row(Vec::new()));
            let class = next.class().unwrap_or(crate::ast::AtomClass::Rel);
            return Ok(Check::replace(vec![Pushed::Node(Node::Atom {
                class,
                body: Box::new(Node::Row(vec![
                    Node::Atom {
                        class: crate::ast::AtomClass::Rel,
                        body: Box::new(next),
                    },
                    Node::Symbol {
                        ch: '\u{0338}',
                        class: crate::ast::AtomClass::Rel,
                    },
                ])),
            })]));
        }
        Ok(Check::replace(vec![
            Pushed::Node(Node::Symbol {
                ch: '\u{29F8}',
                class: crate::ast::AtomClass::Rel,
            }),
            Pushed::Item,
        ]))
    }
}

item!(
    /// `DotsItem`: `\dots`, centered before a binary operator or a
    /// relation (amsmath), low otherwise.
    DotsItem, "dots"
);

impl StackItem for DotsItem {
    stack_item_basics!("dots");

    fn check_item(&mut self, item: &mut dyn StackItem, _options: &ParseOptions) -> Result<Check, TexError> {
        if item.is_kind("open") || item.is_kind("left") {
            return Ok(Check::SUCCESS);
        }
        let mut dots = self.base.take_property("ldots");
        if item.is_kind("mml")
            && matches!(
                item.first().and_then(Node::class),
                Some(crate::ast::AtomClass::Bin | crate::ast::AtomClass::Rel)
            )
        {
            dots = self.base.take_property("cdots");
        }
        let dots = match dots {
            Some(Prop::Node(n)) => n,
            _ => Node::Row(Vec::new()),
        };
        Ok(Check::replace(vec![Pushed::Node(dots), Pushed::Item]))
    }
}

item!(
    /// `BreakItem`: a line-break command: in TeX, a penalty in the list.
    BreakItem, "break"
);

impl StackItem for BreakItem {
    stack_item_basics!("break");

    fn check_item(&mut self, _item: &mut dyn StackItem, _options: &ParseOptions) -> Result<Check, TexError> {
        let penalty = self.base.get_property("linebreak").and_then(Prop::as_num).unwrap_or(0.0);
        Ok(Check::replace(vec![Pushed::Node(Node::Penalty(penalty as i32)), Pushed::Item]))
    }
}

/// The items of the base package (`BaseConfiguration`'s `items`).
pub static KINDS: &[(&str, crate::tex::stack_item_factory::ItemConstructor)] = &[
        ("start", || Box::new(StartItem::default())),
        ("stop", || Box::new(StopItem::default())),
        ("open", || Box::new(OpenItem::default())),
        ("close", || Box::new(CloseItem::default())),
        ("null", || Box::new(NullItem::default())),
        ("prime", || Box::new(PrimeItem::default())),
        ("subsup", || Box::new(SubsupItem::default())),
        ("over", || Box::new(OverItem::new())),
        ("left", || Box::new(LeftItem::default())),
        ("middle", || Box::new(MiddleItem::default())),
        ("right", || Box::new(RightItem::default())),
        ("begin", || Box::new(BeginItem::default())),
        ("end", || Box::new(EndItem::default())),
        ("style", || Box::new(StyleItem::default())),
        ("cell", || Box::new(CellItem::default())),
        ("mml", || Box::new(MmlItem::default())),
        ("fn", || Box::new(FnItem::default())),
        ("position", || Box::new(PositionItem::default())),
        ("nonscript", || Box::new(NonscriptItem::default())),
        ("not", || Box::new(NotItem::default())),
        ("dots", || Box::new(DotsItem::default())),
        ("break", || Box::new(BreakItem::default())),
];
