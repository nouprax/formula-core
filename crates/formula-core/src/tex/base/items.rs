//! MathJax's `base/BaseItems.ts`: the stack items of the base package.

use crate::ast::Span;
use crate::ast::{ColumnAlign, Node, Style};
use crate::stack_item_basics;
use crate::tex::node_factory::{self, Mml};
use crate::tex::parse_options::ParseOptions;
use crate::tex::stack_item::{
    BaseItem, Check, Prop, Pushed, StackItem, base_check_item, base_errors,
};
use crate::tex::tex_error::TexError;

/// The node an `mml` item stands for: its node, or a row of its nodes if
/// it holds an inferred row.
pub(crate) fn item_node(item: &mut dyn StackItem) -> Option<Node> {
    if item.get_property("inferred").is_some() {
        return Some(Node::Row(item.base_mut().take_nodes(), Span::NONE));
    }
    item.base_mut().take_first()
}

/// An `mml` item for what a parse made.
pub(crate) fn mml_item(options: &ParseOptions, mml: Mml) -> Box<dyn StackItem> {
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
        pub(crate) struct $name {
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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
                let env = self
                    .base
                    .env
                    .clone()
                    .unwrap_or_else(crate::tex::stack_item::new_env);
                let form = crate::tex::mathtools::methods::current_tag_form(options);
                mml = options.tags().finalize(mml, &env, form);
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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
            "stop" => Some((
                "ExtraOpenMissingClose",
                "Extra open brace or missing close brace",
            )),
            _ => base_errors(kind),
        }
    }

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

item!(
    /// `NullItem`: pushed for its effect on the item below; never kept.
    NullItem, "null"
);

impl StackItem for NullItem {
    stack_item_basics!("null");

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        base_check_item(self, item, options)
    }
}

/// Where a script goes: `msubsup`'s `sup` or `sub` (and `munderover`'s
/// `over` or `under`: in the AST both are [`Node::Scripts`]).
pub(crate) const SUP: &str = "sup";
pub(crate) const SUB: &str = "sub";

item!(
    /// `PrimeItem`: a base and its primes, waiting to see whether a
    /// superscript follows.
    PrimeItem, "prime"
);

impl StackItem for PrimeItem {
    stack_item_basics!("prime");

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        _options: &ParseOptions,
    ) -> Result<Check, TexError> {
        let mut nodes = self.base.take_nodes();
        let primes = nodes.pop().unwrap_or(Node::Row(Vec::new(), Span::NONE));
        let base = nodes.pop().unwrap_or(Node::Row(Vec::new(), Span::NONE));
        // (Under html's `\style`, the scripts of the node it is on.)
        let node = match base {
            mut scripts if matches!(scripts.unstyled(), Node::Scripts { sup: None, .. }) => {
                if let Node::Scripts { sup, span, .. } = scripts.unstyled_mut() {
                    *sup = Some(Box::new(primes));
                    *span = Span::NONE;
                }
                scripts
            }
            base => Node::Scripts {
                base: Box::new(base),
                sup: Some(Box::new(primes)),
                sub: None,
                span: Span::NONE,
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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
            let mut script = item_node(item).unwrap_or(Node::Row(Vec::new(), Span::NONE));
            let primes = self.base.take_property("primes").and_then(|p| match p {
                Prop::Node(n) => Some(n),
                _ => None,
            });
            let mut top = self
                .base
                .take_first()
                .unwrap_or(Node::Row(Vec::new(), Span::NONE));
            if let Some(primes) = primes {
                if position != SUP {
                    set_script(&mut top, SUP, primes);
                } else {
                    script = Node::Row(vec![primes, script], Span::NONE);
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
/// After mathtools' `\adjustlimits`, a superscript is its second
/// operator's (whose subscript is set).
pub(crate) fn set_script(top: &mut Node, position: &str, script: Node) {
    // (Under html's `\style`, the scripts of the node it is on.)
    match top.unstyled_mut() {
        Node::Scripts { sup, sub, .. } => {
            let slot = if position == SUB { sub } else { sup };
            *slot = Some(Box::new(script));
        }
        Node::AdjustLimits(a, _) if position == SUP => std::rc::Rc::make_mut(a).sup = Some(script),
        _ => {}
    }
}

/// The script of `position` of a [`Node::Scripts`] (`getChildAt`).
pub(crate) fn script_of<'n>(node: &'n Node, position: &str) -> Option<&'n Node> {
    match node.unstyled() {
        Node::Scripts { sup, sub, .. } => {
            let slot = if position == SUB { sub } else { sup };
            slot.as_deref()
        }
        Node::AdjustLimits(a, _) if position == SUB => Some(&a.parts[3]),
        Node::AdjustLimits(a, _) => a.sup.as_ref(),
        _ => None,
    }
}

item!(
    /// `OverItem`: `\over` and friends, waiting for the denominator.
    OverItem, "over"
);

impl OverItem {
    pub(crate) fn new() -> Self {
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_kind("over") {
            return Err(TexError::new(
                "AmbiguousUseOf",
                "Ambiguous use of %1",
                &[&item.get_name()],
            ));
        }
        if item.is_close() {
            let num = match self.base.take_property("num") {
                Some(Prop::Nodes(nodes)) => nodes,
                _ => Vec::new(),
            };
            let den = self.base.take_nodes();
            let thickness = self
                .base
                .get_property("thickness")
                .and_then(Prop::as_num)
                .map(|t| t as f32);
            let ldelim = self
                .base
                .get_property("ldelim")
                .and_then(Prop::as_str)
                .map(String::from);
            let rdelim = self
                .base
                .get_property("rdelim")
                .and_then(Prop::as_str)
                .map(String::from);
            let node =
                node_factory::over(num, den, thickness, ldelim.as_deref(), rdelim.as_deref());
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_kind("right") {
            let open = self
                .base
                .get_property("delim")
                .and_then(Prop::as_str)
                .map(String::from);
            let close = item
                .get_property("delim")
                .and_then(Prop::as_str)
                .map(String::from);
            let body = self.base.take_nodes();
            let node = node_factory::fenced(open.as_deref(), body, close.as_deref());
            return Ok(Check::replace(vec![Pushed::Node(node)]));
        }
        if item.is_kind("middle") {
            let delim = item
                .get_property("delim")
                .and_then(Prop::as_str)
                .map(String::from);
            self.base.push(Node::Middle(
                node_factory::delimiter_char(delim.as_deref()),
                Span::NONE,
            ));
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        begin_check_item(self, item, options)
    }
}

/// `BeginItem.checkItem`, for `this` (a `begin` item or one of its
/// subclasses, as cases' `CasesBeginItem`).
pub(crate) fn begin_check_item(
    this: &mut dyn StackItem,
    item: &mut dyn StackItem,
    options: &ParseOptions,
) -> Result<Check, TexError> {
    if item.is_kind("end") {
        if item.get_name() != this.get_name() {
            return Err(TexError::new(
                "EnvBadEnd",
                "\\begin{%1} ended with \\end{%2}",
                &[&this.get_name(), &item.get_name()],
            ));
        }
        let nodes = this.base_mut().take_nodes();
        let mml = node_factory::to_mml_inferred(nodes, false);
        return Ok(Check::replace(vec![Pushed::New(mml_item(options, mml))]));
    }
    if item.is_kind("stop") {
        return Err(TexError::new(
            "EnvMissingEnd",
            "Missing \\end{%1}",
            &[&this.get_name()],
        ));
    }
    base_check_item(this, item, options)
}

/// `MstyleItem`: `indentalign`'s, a `begin` item whose contents, when its
/// `\end` comes, are set with the alignments and shifts of their lines.
pub(crate) struct MstyleItem {
    base: BaseItem,
    pub aligns: [ColumnAlign; 3],
    pub shifts: [crate::ast::Length; 3],
}

impl Default for MstyleItem {
    fn default() -> Self {
        MstyleItem {
            base: BaseItem::default(),
            aligns: [ColumnAlign::Center; 3],
            shifts: Default::default(),
        }
    }
}

impl StackItem for MstyleItem {
    stack_item_basics!("mstyle");

    fn is_open(&self) -> bool {
        true
    }

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_kind("end") && item.get_name() == self.get_name() {
            let body = Node::Row(self.base.take_nodes(), Span::NONE);
            let node = Node::IndentAlign {
                body: Box::new(body),
                aligns: self.aligns,
                shifts: self.shifts,
                span: Span::NONE,
            };
            return Ok(Check::replace(vec![Pushed::Node(node)]));
        }
        // `BeginItem.checkItem`.
        if item.is_kind("end") {
            return Err(TexError::new(
                "EnvBadEnd",
                "\\begin{%1} ended with \\end{%2}",
                &[&self.get_name(), &item.get_name()],
            ));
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

item!(
    /// `EndItem`: `\end{name}`.
    EndItem, "end"
);

impl StackItem for EndItem {
    stack_item_basics!("end");

    fn is_close(&self) -> bool {
        true
    }

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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
pub(crate) fn style_switch(tex_style: &str) -> Node {
    Node::StyleSwitch(
        match tex_style {
            "D" => Style::Display,
            "T" => Style::Text,
            "S" => Style::Script,
            _ => Style::ScriptScript,
        },
        Span::NONE,
    )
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_close() {
            return Err(TexError::new(
                "MissingBoxFor",
                "Missing box for %1",
                &[&self.get_name()],
            ));
        }
        if item.is_final() {
            let length = |p: Option<Prop>| match p {
                Some(Prop::Node(Node::Kern(l, _))) => l,
                _ => crate::ast::Length::default(),
            };
            let dx = length(self.base.take_property("dx"));
            let dy = length(self.base.take_property("dy"));
            let body = item_node(item).unwrap_or(Node::Row(Vec::new(), Span::NONE));
            return Ok(Check::replace(vec![Pushed::Node(Node::Shift {
                dx,
                dy,
                body: Box::new(body),
                span: Span::NONE,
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

    fn check_item(
        &mut self,
        _item: &mut dyn StackItem,
        _options: &ParseOptions,
    ) -> Result<Check, TexError> {
        Ok(Check::replace(vec![
            Pushed::Node(Node::NonScript { span: Span::NONE }),
            Pushed::Item,
        ]))
    }
}

item!(
    /// `NotItem`: `\not`, on the symbol after it: a relation's negated form
    /// (`\not=` is `≠`), or else TeX's zero-width slash over it.
    NotItem, "not"
);

impl StackItem for NotItem {
    stack_item_basics!("not");

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        _options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_kind("open") || item.is_kind("left") {
            return Ok(Check::SUCCESS);
        }
        if item.is_kind("mml") && item.size() == 1 {
            // (A symbol html's `\style` is on is negated in its style.)
            if let Some(mut first) = item.first().cloned()
                && let Node::Symbol { ch, .. } = first.unstyled_mut()
                && let Some(negated) = crate::symbols::negated(*ch)
            {
                *ch = negated;
                if let Node::Symbol { span, .. } = first.unstyled_mut() {
                    *span = Span::NONE;
                }
                item.base_mut().set_first(first);
                return Ok(Check::replace(vec![Pushed::Item]));
            }
            let next = item_node(item).unwrap_or(Node::Row(Vec::new(), Span::NONE));
            let class = next.class().unwrap_or(crate::ast::AtomClass::Rel);
            return Ok(Check::replace(vec![Pushed::Node(Node::Atom {
                class,
                body: Box::new(Node::Row(
                    vec![
                        Node::Atom {
                            class: crate::ast::AtomClass::Rel,
                            body: Box::new(next),
                            span: Span::NONE,
                        },
                        Node::Symbol {
                            ch: '\u{0338}',
                            class: crate::ast::AtomClass::Rel,
                            span: Span::NONE,
                        },
                    ],
                    Span::NONE,
                )),
                span: Span::NONE,
            })]));
        }
        Ok(Check::replace(vec![
            Pushed::Node(Node::Symbol {
                ch: '\u{29F8}',
                class: crate::ast::AtomClass::Rel,
                span: Span::NONE,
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

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        _options: &ParseOptions,
    ) -> Result<Check, TexError> {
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
            _ => Node::Row(Vec::new(), Span::NONE),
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

    fn check_item(
        &mut self,
        _item: &mut dyn StackItem,
        _options: &ParseOptions,
    ) -> Result<Check, TexError> {
        let penalty = self
            .base
            .get_property("linebreak")
            .and_then(Prop::as_num)
            .unwrap_or(0.0);
        Ok(Check::replace(vec![
            Pushed::Node(Node::Penalty(penalty as i32, Span::NONE)),
            Pushed::Item,
        ]))
    }
}

/// How an `array` item's rows become the AST: the environment or macro
/// that made it, with TeX's measures for it.
#[derive(Debug, Clone, Default)]
pub(crate) enum Layout {
    /// LaTeX's `array` (and MathJax's `darray`): the preamble's columns,
    /// `colsep` (`\arraycolsep`) on each side of each, in `style`.
    Preamble {
        colsep: f32,
        strut: (f32, f32),
        style: Style,
    },
    /// A plain TeX alignment macro (`\matrix`, `\cases`, `\eqalign`, ...).
    Plain(&'static str),
    /// An amsmath matrix, `cases`, or alignment in a formula.
    Ams(AmsArray),
    /// A display environment's alignment (`eqnarray`, amsmath's
    /// `align`, ...): its kind of equations and its array.
    Equations {
        kind: crate::ast::EquationKind,
        numbered: bool,
        array: EqnLayout,
    },
    #[default]
    Grid,
}

/// The array of a display environment, or of amsmath's alignments in a
/// formula.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EqnLayout {
    /// LaTeX's `eqnarray`.
    EqnArray,
    /// amsmath's `align` and friends: column pairs `pair_gap` apart
    /// (`\minalignsep`, or none for `alignat`), spread across the display
    /// as `spacing` says; `pairs` for `alignat{n}`.
    Align {
        pair_gap: f32,
        spacing: crate::ast::PairSpacing,
        pairs: Option<usize>,
    },
    /// amsmath's `gather`.
    Gather,
    /// amsmath's `multline`.
    Multline,
    /// cases.sty's `numcases` (`subnumcases` with `sub`): `$\displaystyle
    /// #$\hfil` & `\quad #\hfil` (the second column text), at
    /// `\normalbaselines` with `\jot` after each `\\` (LaTeX's `\@eqncr`).
    /// MathJax's `CasesMethods.NumCases` makes it with `EqnArray(parser,
    /// begin, true, true, 'll', 'tt')`.
    NumCases { sub: bool },
}

/// The matrices and arrays of amsmath, by environment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AmsArray {
    /// `matrix` and the fenced ones: amsmath's `\matrix@check\matrix`, an
    /// array of centered columns a `\quad` apart, no `\arraycolsep` at its
    /// ends.
    Matrix,
    /// `smallmatrix`.
    SmallMatrix,
    /// `cases`: `\left\{` and two left-aligned columns, `\quad` apart, with
    /// `\arraystretch` 1.2.
    Cases,
    /// mathtools' `dcases`, `rcases` and friends: two left-aligned columns
    /// `\quad` apart, with `\strut@` and `\spread@equation`, in display
    /// style for the `d` ones.
    MtCases { display: bool },
    /// mathtools' `matrix*` and friends: amsmath's matrix with its columns
    /// aligned as given.
    MtMatrix(ColumnAlign),
    /// mathtools' `smallmatrix*` and the fenced small matrices:
    /// `\mathopen{}\mathclose\bgroup\left( ... \right)\egroup`.
    MtSmallMatrix {
        align: ColumnAlign,
        open: Option<char>,
        close: Option<char>,
    },
    /// mathtools' `multlined`: one line per row in display style, with
    /// `\strut@` and `\spread@equation`, the first flush left and `gaps.0`
    /// from the right, the last flush right and `gaps.1` from the left, the
    /// others centered unless shoved; at least `width` wide.
    Multlined {
        width: Option<crate::ast::Length>,
        gaps: (crate::ast::Length, crate::ast::Length),
    },
    /// `aligned`, `alignedat` (`pairs`), `split`: amsmath's alignments in a
    /// formula.
    Aligned { pair_gap: f32, pairs: Option<usize> },
    /// `gathered`, and mathtools' `lgathered` and `rgathered`: its rows
    /// aligned as given.
    Gathered(ColumnAlign),
    /// amscd's `CD`: amscd.sty's `\vcenter{\baselineskip20\ex@ \lineskip
    /// 3\ex@ \lineskiplimit3\ex@ \halign{&\hfill$#$\hfill\crcr ...}}`,
    /// centered text-style cells, `column_gap` apart (MathJax's
    /// `colspace`, the `\enskip` amscd.sty puts beside its horizontal
    /// arrows) and at least `lineskip` (MathJax's `rowspace`) apart.
    /// MathJax's `AmsCdMethods.CD` sets the array's `arraydef`.
    Cd { column_gap: f32, lineskip: f32 },
}

/// What `StartEntry` reads and changes of an array: the preamble's
/// templates and where the row is.
#[derive(Debug, Default, Clone)]
pub(crate) struct EntryState {
    pub columns: crate::tex::column_parser::ColumnState,
    /// The cells of the row so far.
    pub n: usize,
    pub at_end: bool,
    pub template_subs: usize,
    /// The rows ended so far.
    pub rows: usize,
}

/// `ArrayItem`: an alignment's rows, as they are parsed.
#[derive(Default)]
pub(crate) struct ArrayItem {
    base: BaseItem,
    pub table: crate::tex::arrays::Rows,
    pub row: Vec<Node>,
    pub entry: EntryState,
    pub layout: Layout,
    /// A `StartEntry` to do once the cell item that asked for it is
    /// pushed (MathJax does it in `checkItem`, which has the parser).
    pub start_pending: bool,
    /// `EqnArrayItem`: the item is one (its rows take tags).
    pub eqn: bool,
    /// `\\jot`, which mathtools' `spreadlines` sets.
    pub jot: Option<f32>,
    /// The tags of the rows, as `EqnArrayItem.EndRow` gets them, and the
    /// tag form in effect as each row ended (mathtools').
    pub row_tags: Vec<crate::ast::TagSpec>,
    pub row_forms: Vec<crate::ast::TagForm>,
    /// mathtools' space added above and below the row being set, in em of
    /// the size third, as `\MTFlushSpaceAbove`, `\MTFlushSpaceBelow` and
    /// `\ArrowBetweenLines` set it (negative): added to the gaps after the
    /// row before it and after it when the row ends.
    pub row_adjust: (f32, f32, f32),
    /// The space taken off below the row just ended, and the size it is in,
    /// which a `\\[dimen]` after it is added to.
    below_adjust: (f32, f32),
    /// `\eqalignno`'s numbers as written, a row's third cell each (`None`
    /// for a row without one): its tags' text.
    pub tag_sources: Vec<Option<String>>,
    /// The item started tags of its own (`EqnArrayItem`'s
    /// `tags.start`), which end with it.
    pub tags_started: bool,
    /// colortbl's colors (`ColorArrayItem`), if the item takes them, and
    /// the colors of the current row's cells.
    pub color: Option<crate::tex::colortbl::configuration::ColorData>,
    row_colors: Vec<Option<crate::display::Color>>,
    /// The columns the cell being set spans, if more than one, and the
    /// span of the command that says so: amsmath's `\hdotsfor{n}`
    /// (`\multicolumn{n}c`) sets it.
    pub spanned: Option<(usize, Span)>,
}

impl ArrayItem {
    /// `EndEntry`. A paragraph column's cell (`p`, `m`, `b`) is its text
    /// in a box of the column's width, standing on its first line,
    /// centered, or on its last; array.sty's `w` cell is its math in a box
    /// of the width, aligned as the column says.
    pub(crate) fn end_entry(&mut self) {
        let nodes = self.base.take_nodes();
        let n = self.row.len();
        let cols = &self.entry.columns;
        let width = cols
            .cwidth
            .get(n)
            .filter(|w| !w.is_empty())
            .and_then(|w| crate::tex::unit_util::length(w));
        let fixed = cols.cfixed.get(n).copied().unwrap_or(false);
        // An `\hdotsfor` cell is amsmath's `\multispan`, which leaves out
        // the column's template: no fixed width, paragraph or cramped
        // style around its dots (which the array draws).
        let dots = self.spanned.is_some();
        let cell = match (cols.ralign.get(n).cloned().flatten(), width) {
            _ if dots => Node::Row(nodes, Span::NONE),
            (Some(_), Some(width)) if fixed => {
                let align = match cols.calign.get(n).map(String::as_str) {
                    Some("left") => ColumnAlign::Left,
                    Some("right") => ColumnAlign::Right,
                    _ => ColumnAlign::Center,
                };
                Node::Row(
                    vec![Node::Frame {
                        body: Box::new(Node::Row(nodes, Span::NONE)),
                        padding: crate::ast::Length::default(),
                        rule: crate::ast::Length::default(),
                        width: Some(width),
                        align,
                        background: None,
                        rule_color: None,
                        rule_style: crate::ast::LineStyle::Solid,
                        span: Span::NONE,
                    }],
                    Span::NONE,
                )
            }
            (Some((valign, _, _)), Some(width)) => {
                let position = match valign.as_str() {
                    "middle" => crate::ast::Position::Center,
                    "bottom" => crate::ast::Position::Bottom,
                    _ => crate::ast::Position::Top,
                };
                // The cell's `\text{...}`, one paragraph: a text node, or
                // a row of them when a part is styled (`\textbf`).
                let text: Vec<crate::ast::Text> = if nodes.is_empty() {
                    Vec::new()
                } else {
                    vec![crate::tex::parse_util::as_text(
                        Some(Node::Row(nodes, Span::NONE)),
                        "",
                    )]
                };
                let strut = match self.layout {
                    Layout::Preamble { strut, .. } => strut,
                    _ => crate::tex::arrays::ARRAY_STRUT,
                };
                Node::Row(
                    vec![Node::ParBox {
                        text: text.into_boxed_slice(),
                        width,
                        position,
                        strut,
                        span: Span::NONE,
                    }],
                    Span::NONE,
                )
            }
            _ => Node::Row(nodes, Span::NONE),
        };
        // A cramped style's cells (mathtools' `crampedsubarray`).
        let cell = if !dots && self.base.get_property("cramped").is_some_and(Prop::truthy) {
            Node::Cramped {
                level: None,
                body: Box::new(cell),
                span: Span::NONE,
            }
        } else {
            cell
        };
        self.row.push(cell);
        // A cell across columns (`\hdotsfor`): the columns after its first
        // are empty cells, which the next `&` comes after, as TeX's `\span`.
        let (spanned, at) = self.spanned.take().unwrap_or((1, Span::NONE));
        for _ in 1..spanned {
            self.row.push(Node::Row(Vec::new(), at));
        }
        self.entry.n = self.row.len();
        // `ColorArrayItem.EndEntry`: the cell's color, else the row's, else
        // the column's (on all the columns of a cell across them).
        if let Some(data) = self.color.as_mut() {
            let color = data
                .cell
                .take()
                .or(data.row)
                .or(data.col.get(n).copied().flatten());
            self.row_colors.resize(n, None);
            self.row_colors.extend(std::iter::repeat_n(color, spanned));
        }
    }

    /// The columns the alignment's template has, if it has a fixed number
    /// of them: LaTeX's eqnarray three, plain TeX's `\eqalign` two,
    /// `\eqalignno` three, `\displaylines` one (MathJax adds columns).
    pub(crate) fn column_limit(&self) -> Option<usize> {
        match self.layout {
            Layout::Equations {
                array: EqnLayout::EqnArray,
                ..
            } => Some(3),
            Layout::Plain("eqalign") => Some(2),
            Layout::Plain("eqalignno" | "leqalignno") => Some(3),
            Layout::Plain("displaylines") => Some(1),
            _ => None,
        }
    }

    /// Whether amsmath's `\intertext` may be used in the alignment: its
    /// `align` and `gather` environments and their relatives
    /// (`\intertext@`, which `\align@` and `\gather@` call).
    pub(crate) fn takes_intertext(&self) -> bool {
        matches!(
            self.layout,
            Layout::Equations {
                array: EqnLayout::Align { .. } | EqnLayout::Gather,
                ..
            }
        )
    }

    /// Whether the row being set is empty: no cell ended in it, nothing in
    /// the current one.
    pub(crate) fn row_is_empty(&self) -> bool {
        self.row.is_empty() && self.base.size() == 0
    }

    /// amsmath's `\intertext{text}` (`\intertext@`), at the start of a row:
    /// `line`, a row of its own (`\noalign{\vskip\belowdisplayskip
    /// \vbox{text}\vskip\abovedisplayskip}`), with no number.
    pub(crate) fn intertext(&mut self, line: Node, options: &ParseOptions) -> Result<(), TexError> {
        self.row = vec![line];
        self.end_row()?;
        let row = self.table.cells.len() - 1;
        self.table.intertexts.push(row);
        // \belowdisplayskip and \abovedisplayskip: 10pt (at 10pt) each.
        const DISPLAY_SKIP: f32 = 1.0;
        if let Some(above) = row.checked_sub(1) {
            self.table.extra_gaps[above] += DISPLAY_SKIP;
        }
        self.table.extra_gaps[row] += DISPLAY_SKIP;
        if self.eqn && !self.single_tag() {
            self.row_tags.push(crate::ast::TagSpec {
                no_tag: true,
                ..crate::ast::TagSpec::default()
            });
            self.row_forms
                .push(crate::tex::mathtools::methods::current_tag_form(options));
        }
        self.base.clear_env();
        self.start_pending = true;
        Ok(())
    }

    /// `EndRow`.
    pub(crate) fn end_row(&mut self) -> Result<(), TexError> {
        let row = std::mem::take(&mut self.row);
        let n = row.len();
        let pairs = match self.layout {
            Layout::Equations {
                array: EqnLayout::Align { pairs, .. },
                ..
            } => pairs,
            Layout::Ams(AmsArray::Aligned { pairs, .. }) => pairs,
            _ => None,
        };
        if pairs.is_some_and(|p| n > 2 * p) {
            // `FlalignItem.EndEntry`'s for xalignat and xxalignat; amsmath's
            // for `&`s beyond alignat's pairs.
            if let Some(name) = self.base.get_property("xalignat").and_then(Prop::as_str) {
                return Err(TexError::new(
                    "XalignOverflow",
                    "Extra %1 in row of %2",
                    &["&", name],
                ));
            }
            return Err(TexError::new("ExtraAmp", "Extra & on this line", &[]));
        }
        if matches!(
            self.layout,
            Layout::Equations {
                array: EqnLayout::Multline,
                ..
            }
        ) && n != 1
        {
            return Err(TexError::new(
                "MultlineRowsOneCol",
                "The rows within the %1 environment must have exactly one column",
                &["multline"],
            ));
        }
        self.table.cells.push(row);
        let mut colors = std::mem::take(&mut self.row_colors);
        colors.resize(n, None);
        self.table.backgrounds.push(colors);
        // `ColorArrayItem.EndRow`.
        if let Some(data) = self.color.as_mut() {
            data.row = None;
        }
        let shove = match self.base.take_property("shove") {
            Some(Prop::Str(s)) if s == "left" => Some(ColumnAlign::Left),
            Some(Prop::Str(s)) if s == "right" => Some(ColumnAlign::Right),
            _ => None,
        };
        self.table.shoves.push(shove);
        self.table.extra_gaps.push(0.0);
        self.table.absolute_gaps.push(false);
        // mathtools' space above and below the row: on the gaps after the
        // row before it and after it (an absolute one does not follow the
        // font size).
        let (above, below, size) = std::mem::take(&mut self.row_adjust);
        let row = self.table.cells.len() - 1;
        if let Some(i) = row.checked_sub(1).filter(|_| above != 0.0) {
            self.table.extra_gaps[i] += if self.table.absolute_gaps[i] {
                above * size
            } else {
                above
            };
        }
        self.table.extra_gaps[row] += below;
        self.below_adjust = (below, size);
        if self.table.hlines.len() < self.table.cells.len() {
            self.table.hlines.resize(self.table.cells.len(), Vec::new());
        }
        self.entry.n = 0;
        self.entry.rows = self.table.cells.len();
        self.entry.at_end = false;
        Ok(())
    }

    /// `EndTable`.
    pub(crate) fn end_table(&mut self) -> Result<(), TexError> {
        if self.base.size() > 0 || !self.row.is_empty() {
            self.end_entry();
            self.end_row()?;
        }
        Ok(())
    }

    /// Whether the rows take one tag between them (`multline`) rather than
    /// one each.
    fn single_tag(&self) -> bool {
        matches!(
            self.layout,
            Layout::Equations {
                array: EqnLayout::Multline,
                ..
            }
        )
    }

    /// `addRowSpacing`: the space after the row just ended, from
    /// `\\[dimen]`.
    pub(crate) fn add_row_spacing(&mut self, gap: crate::ast::Length) {
        let absolute = gap.unit == crate::ast::LengthUnit::Absolute;
        let (below, size) = self.below_adjust;
        if let Some(last) = self.table.extra_gaps.last_mut() {
            *last = gap.em + if absolute { below * size } else { below };
        }
        if let Some(last) = self.table.absolute_gaps.last_mut() {
            *last = absolute;
        }
    }

    /// `\hline` and friends, above the row to come.
    pub(crate) fn add_hline(&mut self, style: crate::ast::LineStyle) {
        let row = self.table.cells.len();
        if self.table.hlines.len() <= row {
            self.table.hlines.resize(row + 1, Vec::new());
        }
        self.table.hlines[row].push(style);
    }

    /// `createMml`.
    pub(crate) fn create_mml(&mut self) -> Node {
        let open = self
            .base
            .get_property("open")
            .and_then(Prop::as_str)
            .map(String::from);
        let close = self
            .base
            .get_property("close")
            .and_then(Prop::as_str)
            .map(String::from);
        let mut rows = std::mem::take(&mut self.table);
        let position = match self.base.get_property("position").and_then(Prop::as_str) {
            Some("top") => crate::ast::Position::Top,
            Some("bottom") => crate::ast::Position::Bottom,
            _ => crate::ast::Position::Center,
        };
        let node = match self.layout.clone() {
            Layout::Plain(name @ ("eqalignno" | "leqalignno")) => {
                // \eqalign's two columns at \openup\jot, without struts, and
                // a third with the equation number, in math, in the margin.
                let sources = std::mem::take(&mut self.tag_sources);
                let tags = rows
                    .cells
                    .iter_mut()
                    .enumerate()
                    .map(|(i, row)| {
                        let tag = (row.len() == 3).then(|| row.pop()).flatten().map(|cell| {
                            let source = sources.get(i).cloned().flatten().unwrap_or_default();
                            let parts = match cell {
                                Node::Row(ref items, _) if items.is_empty() => Vec::new(),
                                cell => vec![crate::ast::TextPiece::Math(cell)],
                            };
                            (
                                crate::ast::Text {
                                    source: format!("${source}$"),
                                    parts,
                                },
                                true,
                            )
                        });
                        crate::ast::TagSpec {
                            tag,
                            ..crate::ast::TagSpec::default()
                        }
                    })
                    .collect::<Vec<_>>();
                let array = crate::ast::Array {
                    strut: (0.0, 0.0),
                    ..crate::tex::arrays::aligned(
                        crate::tex::arrays::grid(&mut rows),
                        0.0,
                        crate::tex::arrays::JOT,
                    )
                };
                let tag_forms = vec![crate::ast::TagForm::default(); tags.len()];
                Node::Equations(
                    Box::new(crate::ast::Equations {
                        kind: crate::ast::EquationKind::Align,
                        numbered: false,
                        body: vec![Node::Array(Box::new(array), Span::NONE)],
                        tags,
                        spacing: crate::ast::PairSpacing::Natural,
                        tags_left: name == "leqalignno",
                        shoves: Vec::new(),
                        tag_forms,
                        sub_numbered: false,
                    }),
                    Span::NONE,
                )
            }
            Layout::Plain(name) => crate::tex::arrays::plain(name, rows),
            Layout::Preamble {
                colsep,
                strut,
                style,
            } => Node::Array(
                Box::new(crate::ast::Array {
                    style,
                    strut,
                    position,
                    ..preamble_array(
                        &self.entry.columns,
                        colsep,
                        crate::tex::arrays::grid(&mut rows),
                    )
                }),
                Span::NONE,
            ),
            Layout::Ams(ams) => {
                use crate::tex::arrays::{aligned, gathered, grid};
                let jot = self.jot.unwrap_or(crate::tex::arrays::JOT);
                let shoves = std::mem::take(&mut rows.shoves);
                let mut base = grid(&mut rows);
                let columns = |n: usize, a: ColumnAlign| vec![a; n];
                let width = base.rows.iter().map(Vec::len).max().unwrap_or(0);
                match ams {
                    AmsArray::MtCases { display } => Node::Array(
                        Box::new(crate::ast::Array {
                            columns: vec![ColumnAlign::Left; 2],
                            column_gaps: vec![1.0],
                            style: if display { Style::Display } else { Style::Text },
                            interline: crate::ast::Interline::openup(jot),
                            ..base
                        }),
                        Span::NONE,
                    ),
                    AmsArray::MtMatrix(align) => Node::Array(
                        Box::new(crate::ast::Array {
                            columns: columns(width, align),
                            column_gaps: vec![1.0],
                            ..base
                        }),
                        Span::NONE,
                    ),
                    AmsArray::MtSmallMatrix { align, open, close } => {
                        let small = crate::tex::arrays::small_matrix(crate::ast::Array {
                            columns: columns(width, align),
                            ..base
                        });
                        if open.is_none() && close.is_none() {
                            small
                        } else {
                            Node::Row(
                                vec![
                                    Node::Atom {
                                        class: crate::ast::AtomClass::Open,
                                        body: Box::new(Node::Row(Vec::new(), Span::NONE)),
                                        span: Span::NONE,
                                    },
                                    Node::Atom {
                                        class: crate::ast::AtomClass::Close,
                                        body: Box::new(crate::tex::arrays::delimited(
                                            open, small, close,
                                        )),
                                        span: Span::NONE,
                                    },
                                ],
                                Span::NONE,
                            )
                        }
                    }
                    AmsArray::Multlined { width, gaps } => {
                        let n = base.rows.len();
                        let mut row_aligns = Vec::with_capacity(n);
                        let mut out = Vec::with_capacity(n);
                        for (i, row) in std::mem::take(&mut base.rows).into_iter().enumerate() {
                            let mut items = vec![Node::Row(Vec::new(), Span::NONE)];
                            let shove = shoves.get(i).copied().flatten();
                            let align = match shove {
                                Some(a) => a,
                                None if n == 1 || i == 0 => ColumnAlign::Left,
                                None if i + 1 == n => ColumnAlign::Right,
                                None => ColumnAlign::Center,
                            };
                            if n > 1 && i + 1 == n {
                                items.push(Node::Kern(gaps.1, Span::NONE));
                            }
                            for mut cell in row {
                                match cell {
                                    Node::Row(ref mut r, _) => items.append(r),
                                    other => items.push(other),
                                }
                            }
                            if n > 1 && i == 0 {
                                items.push(Node::Kern(gaps.0, Span::NONE));
                            }
                            row_aligns.push(Some(align));
                            out.push(vec![Node::Row(items, Span::NONE)]);
                        }
                        Node::Array(
                            Box::new(crate::ast::Array {
                                rows: out,
                                position,
                                row_aligns,
                                min_width: width,
                                ..gathered(base, jot)
                            }),
                            Span::NONE,
                        )
                    }
                    AmsArray::Matrix => Node::Array(
                        Box::new(crate::ast::Array {
                            column_gaps: vec![1.0],
                            ..base
                        }),
                        Span::NONE,
                    ),
                    AmsArray::SmallMatrix => crate::tex::arrays::small_matrix(base),
                    AmsArray::Cases => Node::Array(
                        Box::new(crate::ast::Array {
                            columns: vec![ColumnAlign::Left; 2],
                            column_gaps: vec![1.0],
                            strut: (
                                1.2 * crate::tex::arrays::ARRAY_STRUT.0,
                                1.2 * crate::tex::arrays::ARRAY_STRUT.1,
                            ),
                            ..base
                        }),
                        Span::NONE,
                    ),
                    AmsArray::Aligned { pair_gap, .. } => Node::Array(
                        Box::new(crate::ast::Array {
                            position,
                            ..aligned(base, pair_gap, jot)
                        }),
                        Span::NONE,
                    ),
                    AmsArray::Cd {
                        column_gap,
                        lineskip,
                    } => Node::Array(
                        Box::new(crate::ast::Array {
                            column_gaps: vec![column_gap],
                            strut: (0.0, 0.0),
                            interline: crate::ast::Interline {
                                baselineskip: 2.0,
                                lineskip,
                                lineskiplimit: lineskip,
                            },
                            ..base
                        }),
                        Span::NONE,
                    ),
                    AmsArray::Gathered(align) => {
                        let array = gathered(base, jot);
                        let columns = vec![align; array.columns.len().max(1)];
                        Node::Array(
                            Box::new(crate::ast::Array {
                                position,
                                columns,
                                ..array
                            }),
                            Span::NONE,
                        )
                    }
                }
            }
            Layout::Equations {
                kind,
                numbered,
                array,
            } => {
                use crate::tex::arrays::{aligned, gathered, grid};
                let jot = self.jot.unwrap_or(crate::tex::arrays::JOT);
                let n = rows.cells.len();
                let shoves = std::mem::take(&mut rows.shoves);
                let mut spacing = crate::ast::PairSpacing::Natural;
                let mut tags = std::mem::take(&mut self.row_tags);
                let (body, shoves) = match array {
                    EqnLayout::EqnArray => (
                        crate::tex::arrays::eqnarray(grid(&mut rows), jot),
                        Vec::new(),
                    ),
                    EqnLayout::Align {
                        pair_gap,
                        spacing: s,
                        ..
                    } => {
                        spacing = s;
                        (aligned(grid(&mut rows), pair_gap, jot), Vec::new())
                    }
                    EqnLayout::Gather => (gathered(grid(&mut rows), jot), Vec::new()),
                    EqnLayout::NumCases { .. } => {
                        let base = grid(&mut rows);
                        let n = base.rows.len();
                        let extra_gaps = base
                            .extra_gaps
                            .iter()
                            .enumerate()
                            .map(|(i, gap)| if i + 1 < n { gap + jot } else { *gap })
                            .collect();
                        let array = crate::ast::Array {
                            columns: vec![ColumnAlign::Left; 2],
                            column_gaps: vec![1.0],
                            style: Style::Display,
                            strut: (0.0, 0.0),
                            interline: crate::ast::Interline::NORMAL,
                            extra_gaps,
                            ..base
                        };
                        (array, Vec::new())
                    }
                    EqnLayout::Multline => {
                        let mut base = grid(&mut rows);
                        base.rows = std::mem::take(&mut base.rows)
                            .into_iter()
                            .map(|row| {
                                let mut items = vec![Node::Row(Vec::new(), Span::NONE)];
                                for mut cell in row {
                                    match cell {
                                        Node::Row(ref mut r, _) => items.append(r),
                                        other => items.push(other),
                                    }
                                }
                                vec![Node::Row(items, Span::NONE)]
                            })
                            .collect();
                        (gathered(base, jot), shoves)
                    }
                };
                if array == EqnLayout::Multline {
                    tags.truncate(1);
                    tags.resize(1, crate::ast::TagSpec::default());
                } else {
                    tags.resize(n, crate::ast::TagSpec::default());
                }
                let mut tag_forms = std::mem::take(&mut self.row_forms);
                tag_forms.resize(tags.len(), tag_forms.last().cloned().unwrap_or_default());
                tag_forms.truncate(tags.len());
                Node::Equations(
                    Box::new(crate::ast::Equations {
                        kind,
                        numbered,
                        body: vec![Node::Array(Box::new(body), Span::NONE)],
                        tag_forms,
                        tags,
                        spacing,
                        tags_left: false,
                        shoves,
                        sub_numbered: array == EqnLayout::NumCases { sub: true },
                    }),
                    Span::NONE,
                )
            }
            Layout::Grid => Node::Array(Box::new(crate::tex::arrays::grid(&mut rows)), Span::NONE),
        };
        if open.is_some() || close.is_some() {
            return node_factory::fenced(open.as_deref(), vec![node], close.as_deref());
        }
        node
    }
}

/// The line styles of a boundary (`solid dashed`: `|:`).
fn line_styles(lines: &str) -> Vec<crate::ast::LineStyle> {
    lines
        .split(' ')
        .filter_map(|l| match l {
            "solid" => Some(crate::ast::LineStyle::Solid),
            "dashed" => Some(crate::ast::LineStyle::Dashed),
            _ => None,
        })
        .collect()
}

/// An array's columns from its preamble: `colsep` (`\arraycolsep`) on each
/// side of a column, none beside `@{}` material (unless a rule is between),
/// none around `@{}` or `!{}` material itself.
fn preamble_array(
    state: &crate::tex::column_parser::ColumnState,
    colsep: f32,
    base: crate::ast::Array,
) -> crate::ast::Array {
    let n = state.calign.len();
    let extra = |k: usize| state.cextra.get(k).copied().unwrap_or(false);
    let unspaced = |k: usize| extra(k) && state.cspace.get(k).is_some_and(|s| s == "0");
    let line = |k: usize| state.clines.get(k).map_or("", String::as_str);
    let mut pads: Vec<(f32, f32)> = (0..n)
        .map(|k| {
            if extra(k) {
                (0.0, 0.0)
            } else {
                (colsep, colsep)
            }
        })
        .collect();
    for k in 0..n {
        if unspaced(k) {
            if k > 0 && line(k).is_empty() {
                pads[k - 1].1 = 0.0;
            }
            if k + 1 < n && line(k + 1).is_empty() {
                pads[k + 1].0 = 0.0;
            }
        }
    }
    let mut column_gaps: Vec<f32> = pads.windows(2).map(|p| p[0].1 + p[1].0).collect();
    column_gaps.push(2.0 * colsep);
    let columns = state
        .calign
        .iter()
        .map(|a| match a.as_str() {
            "left" => ColumnAlign::Left,
            "right" => ColumnAlign::Right,
            _ => ColumnAlign::Center,
        })
        .collect();
    let vlines = (0..=n).map(|k| line_styles(line(k))).collect();
    crate::ast::Array {
        columns,
        vlines,
        column_gaps,
        edge: pads.first().map_or(colsep, |p| p.0),
        edge_right: pads.last().map(|p| p.1),
        rule_offsets: pads.iter().map(|p| p.1).collect(),
        ..base
    }
}

impl StackItem for ArrayItem {
    stack_item_basics!("array");

    fn is_open(&self) -> bool {
        true
    }

    fn copy_env(&self) -> bool {
        false
    }

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_close() && !item.is_kind("over") {
            // colortbl: a `\cellcolor` from an argument parsed apart in the
            // cell that ends.
            if let Some(data) = self.color.as_mut() {
                use crate::tex::colortbl::configuration::Cells;
                if let Some(color) =
                    options.formula_data("colortbl", Cells::default, |c| c.pending.take())
                {
                    data.cell = Some(color);
                }
            }
            if item.get_property("isEntry").is_some_and(Prop::truthy) {
                // LaTeX's eqnarray has three columns; a fourth `&` is TeX's
                // error (MathJax adds columns).
                // Plain TeX's alignment macros have as many columns as their
                // templates (`\eqalign` two, `\eqalignno` three).
                let columns = self.column_limit();
                if columns.is_some_and(|c| self.row.len() + 1 >= c) {
                    return Err(TexError::new(
                        "ExtraAlignTab",
                        "Extra alignment tab has been changed to \\cr",
                        &[],
                    ));
                }
                self.end_entry();
                self.base.clear_env();
                self.start_pending = true;
                return Ok(Check::FAIL);
            }
            if item.get_property("isCR").is_some_and(Prop::truthy) {
                self.end_entry();
                self.end_row()?;
                if self.eqn && !self.single_tag() {
                    let tag = options.tags().get_tag();
                    self.row_tags.push(tag);
                    self.row_forms
                        .push(crate::tex::mathtools::methods::current_tag_form(options));
                }
                self.base.clear_env();
                self.start_pending = true;
                return Ok(Check::FAIL);
            }
            let rows = self.table.cells.len();
            self.end_table()?;
            if self.color.is_some() {
                use crate::tex::colortbl::configuration::Cells;
                options.formula_data("colortbl", Cells::default, |c| {
                    c.open = c.open.saturating_sub(1)
                });
            }
            if self.eqn && (self.table.cells.len() > rows || self.single_tag()) {
                let tag = options.tags().get_tag();
                self.row_tags.push(tag);
                self.row_forms
                    .push(crate::tex::mathtools::methods::current_tag_form(options));
            }
            // `EqnArrayItem.EndTable`: the tags the item started end (an
            // inner alignment's, which take none, too).
            if self.tags_started {
                options.tags().end();
            }
            self.base.clear_env();
            self.jot = crate::tex::mathtools::methods::spread_jot(options);
            let node = self.create_mml();
            if self
                .base
                .get_property("requireClose")
                .is_some_and(Prop::truthy)
            {
                if item.is_kind("close") {
                    return Ok(Check::replace(vec![Pushed::Node(node)]));
                }
                return Err(TexError::new(
                    "MissingCloseBrace",
                    "Missing close brace",
                    &[],
                ));
            }
            return Ok(Check::replace(vec![Pushed::Node(node), Pushed::Item]));
        }
        base_check_item(self, item, options)
    }
}

/// `ArrayItem.StartEntry` and `getEntry`: puts the preamble's material for
/// the next cell (`>{...}`, `<{...}`, `@{...}`, a paragraph column's
/// `\text`) around its source, in the parser's string.
pub(crate) fn start_entry(
    state: &mut EntryState,
    parser: &mut crate::tex::tex_parser::TexParser<'_>,
) -> Result<(), TexError> {
    use crate::tex::parse_util::add_args;
    use crate::tex::source::Source;
    let n = state.n;
    let cols = &state.columns;
    let mut start = cols.cstart.get(n).cloned().unwrap_or_default();
    let mut end = cols.cend.get(n).cloned().unwrap_or_default();
    let fixed = cols.cfixed.get(n).copied().unwrap_or(false);
    let mut ralign = cols.ralign.get(n).cloned().flatten().filter(|_| !fixed);
    let cextra = |k: usize| cols.cextra.get(k).copied().unwrap_or(false);
    if start.is_empty() && end.is_empty() && ralign.is_none() && !cextra(n) && !cextra(n + 1) {
        return Ok(());
    }
    let Some((prefix, mut entry, term, mut found)) = get_entry(parser) else {
        return Ok(());
    };
    // A cell that starts with `\hdotsfor` is amsmath's `\multispan`, which
    // leaves out the column's template: no `>{...}`, `<{...}` or paragraph.
    let rest = entry.trim_start();
    let dots = rest
        .strip_prefix("\\hdotsfor")
        .is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic()));
    if dots {
        start.clear();
        end.clear();
        ralign = None;
    }
    if cextra(n) && (!state.at_end || cextra(n + 1)) {
        start.push('&');
    }
    if term != "&" {
        // An empty cell before `\end` starts no row, unless it is the first
        // row: a LaTeX array has at least one (MathJax's has none then).
        found = !entry.trim().is_empty()
            || n > 0
            || (!term.is_empty() && !term.starts_with("\\end"))
            || state.rows == 0;
        // (The material after an `\hdotsfor`'s columns is in its span.)
        if cextra(n + 1) && !cextra(n) && !dots {
            end.push('&');
            state.at_end = true;
        }
    }
    if !found && prefix.is_empty() {
        return Ok(());
    }
    let at = parser.call_span();
    if found {
        if !start.is_empty() {
            entry = add_args(parser, &Source::synthetic(&start, at), &entry)?;
        }
        if !end.is_empty() {
            entry = add_args(parser, &entry, &Source::synthetic(&end, at))?;
        }
        if ralign.is_some() {
            // colortbl's commands, which act on the cell from anywhere in
            // it (colortbl.dtx), done in math before the text.
            let (commands, rest) = table_colors_in_text(&keep_comment_end(entry.trim_source()));
            let mut text = commands;
            text.push_str_at("\\text{", at);
            text.push(&rest);
            text.push_str_at("}", at);
            entry = text;
        }
        if !start.is_empty() || !end.is_empty() || ralign.is_some() {
            state.template_subs += 1;
            let max = parser
                .options()
                .get("maxTemplateSubtitutions")
                .and_then(|v| v.as_num())
                .unwrap_or(10000.0) as usize;
            if state.template_subs > max {
                return Err(TexError::new(
                    "MaxTemplateSubs",
                    "Maximum template substitutions exceeded; is there an invalid use of \\\\ in the template?",
                    &[],
                ));
            }
        }
    }
    if !prefix.is_empty() {
        entry = add_args(parser, &prefix, &entry)?;
    }
    let rest = parser.rest();
    let spliced = add_args(parser, &entry, &rest)?;
    parser.splice(spliced);
    Ok(())
}

/// `getEntry`: the next cell's source (and the `\hline`s and such before
/// it), what ends it, taken out of the parser's string. `None` if the cell
/// does not end in it.
fn get_entry(
    parser: &mut crate::tex::tex_parser::TexParser<'_>,
) -> Option<(
    crate::tex::source::Source,
    crate::tex::source::Source,
    String,
    bool,
)> {
    let s = parser.string().clone();
    let b = s.as_bytes();
    let (mut braces, mut envs) = (0usize, 0usize);
    let mut i = parser.i;
    while i < b.len() {
        let rest = &s[i..];
        let (len, term): (usize, Option<&str>) = if rest.starts_with("\\\\") {
            (2, Some("\\\\"))
        } else if let Some(t) = ["\\begin", "\\end"].iter().find_map(|cmd| {
            // Any environment, which has its own alignment as in TeX
            // (MathJax's pattern has `array` only, so an inner `matrix`'s
            // `\\` would end the cell).
            let r = rest.strip_prefix(cmd)?;
            let r2 = r.trim_start();
            let close = r2.strip_prefix('{')?.find('}')?;
            Some((rest.len() - r2.len() + close + 2, *cmd))
        }) {
            (t.0, Some(t.1))
        } else if rest.starts_with("\\cr")
            && !rest[3..].starts_with(|c: char| c.is_ascii_alphabetic())
        {
            // `\cr`, not a longer control word (`\cramped`).
            (3, Some("\\cr"))
        } else if let Some(verbatim) = rest
            .strip_prefix("\\verb")
            .filter(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic()))
        {
            // `\verb` and its delimited text, which is not looked into.
            let body = verbatim.strip_prefix('*').unwrap_or(verbatim);
            let skip = rest.len() - body.len();
            i += match body.chars().next() {
                Some(d) => {
                    let after = &body[d.len_utf8()..];
                    skip + d.len_utf8() + after.find(d).map_or(after.len(), |k| k + d.len_utf8())
                }
                None => skip,
            };
            continue;
        } else if let Some(after) = rest.strip_prefix('\\') {
            let c = after.chars().next().map_or(0, char::len_utf8);
            i += 1 + c;
            continue;
        } else {
            match b[i] {
                b'&' => (1, Some("&")),
                b'{' => {
                    braces += 1;
                    i += 1;
                    continue;
                }
                b'}' => {
                    if braces == 0 {
                        return None;
                    }
                    braces -= 1;
                    i += 1;
                    continue;
                }
                // A comment, to the end of its line (`\%` is a control
                // symbol, gone past above).
                b'%' => {
                    i = rest.find('\n').map_or(b.len(), |n| i + n + 1);
                    continue;
                }
                _ => {
                    i += rest.chars().next().map_or(1, char::len_utf8);
                    continue;
                }
            }
        };
        match term {
            Some("\\begin") => {
                if braces == 0 {
                    envs += 1;
                }
                i += len;
                continue;
            }
            Some("\\end") if braces == 0 && envs > 0 => {
                envs -= 1;
                i += len;
                continue;
            }
            _ => {}
        }
        if braces > 0 || envs > 0 {
            i += len;
            continue;
        }
        let term_text = s[i..i + len].to_string();
        let entry = keep_comment_end(s.slice(parser.i..i).trim_source());
        let p = prefix_len(&entry);
        let prefix = entry.slice(0..p);
        let entry = entry.slice_from(p);
        let rest = s.slice_from(i);
        parser.splice(rest);
        return Some((prefix, entry, term_text, true));
    }
    None
}

/// `entry`, with the line break that ends a comment at its end put back
/// (trimming took it): what is added after a cell must not be in it.
fn keep_comment_end(mut entry: crate::tex::source::Source) -> crate::tex::source::Source {
    let line = entry.rsplit('\n').next().unwrap_or("");
    let mut chars = line.chars();
    let mut comment = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '%' => {
                comment = true;
                break;
            }
            _ => {}
        }
    }
    if comment {
        let at = entry.byte_span(entry.len().saturating_sub(1));
        entry.push_str_at("\n", at);
    }
    entry
}

/// `/^(?:\s*\\(?:h(?:dash)?line|hfil{1,3}|rowcolor\s*\{.*?\}))+/`.
fn prefix_len(entry: &str) -> usize {
    let mut i = 0;
    loop {
        let rest = &entry[i..];
        let t = rest.trim_start();
        let ws = rest.len() - t.len();
        // Each a whole control word (not the start of `\hlinefoo`).
        let word = |p: &str| {
            t.strip_prefix(p)
                .is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic()))
        };
        let n = ["\\hdashline", "\\hline", "\\hfilll", "\\hfill", "\\hfil"]
            .iter()
            .find(|p| word(p))
            .map(|p| p.len())
            .or_else(|| {
                if !word("\\rowcolor") {
                    return None;
                }
                let r = t.strip_prefix("\\rowcolor")?;
                let r2 = r.trim_start();
                let close = r2.strip_prefix('{')?.find('}')?;
                Some(t.len() - r2.len() + close + 2)
            });
        match n {
            Some(n) => i += ws + n,
            None => return i,
        }
    }
}

/// `EqnArrayItem`: an [`ArrayItem`] whose rows take tags.
pub(crate) struct EqnArrayItem(pub ArrayItem, pub &'static str);

impl Default for EqnArrayItem {
    fn default() -> Self {
        EqnArrayItem(ArrayItem::default(), "eqnarray")
    }
}

impl StackItem for EqnArrayItem {
    fn kind(&self) -> &'static str {
        self.1
    }
    fn base(&self) -> &BaseItem {
        self.0.base()
    }
    fn base_mut(&mut self) -> &mut BaseItem {
        self.0.base_mut()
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
    fn is_open(&self) -> bool {
        true
    }
    fn copy_env(&self) -> bool {
        false
    }
    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        self.0.check_item(item, options)
    }
}

/// The colortbl commands (`\cellcolor`, `\rowcolor`, `\columncolor` and
/// their arguments) in a text cell's source outside its math, and the
/// source without them.
fn table_colors_in_text(
    text: &crate::tex::source::Source,
) -> (crate::tex::source::Source, crate::tex::source::Source) {
    use crate::tex::source::Source;
    const NAMES: [&str; 3] = ["cellcolor", "rowcolor", "columncolor"];
    let s = text.as_str();
    let end = s.len();
    let mut commands = Source::synthetic("", text.byte_span(0));
    let mut rest = Source::synthetic("", text.byte_span(0));
    if !NAMES.iter().any(|n| s.contains(n)) {
        return (commands, text.clone());
    }
    // The end of a `[...]` or `{...}` group starting at `i`, if one does.
    let group = |i: usize, open: u8, close: u8| -> Option<usize> {
        let b = s.as_bytes();
        let mut j = i;
        while j < end && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= end || b[j] != open {
            return None;
        }
        let mut depth = 0usize;
        while j < end {
            match b[j] {
                b'\\' => j += 1,
                c if c == open && open == b'{' => depth += 1,
                c if c == close => {
                    if depth <= 1 {
                        return Some(j + 1);
                    }
                    depth -= 1;
                }
                _ => {}
            }
            j += 1;
        }
        None
    };
    let (mut i, mut last) = (0, 0);
    let mut in_math = false;
    while i < end {
        let c = s.as_bytes()[i];
        if c == b'$' {
            in_math = !in_math;
            i += 1;
            continue;
        }
        if c != b'\\' {
            i += 1;
            continue;
        }
        let after = &s[i + 1..];
        let name = NAMES.iter().find(|n| {
            after.starts_with(**n)
                && !after[n.len()..].starts_with(|c: char| c.is_ascii_alphabetic())
        });
        let Some(name) = name.filter(|_| !in_math) else {
            i += 1 + after.chars().next().map_or(0, char::len_utf8);
            continue;
        };
        let mut j = i + 1 + name.len();
        if let Some(k) = group(j, b'[', b']') {
            j = k;
        }
        let Some(k) = group(j, b'{', b'}') else {
            i = j;
            continue;
        };
        j = k;
        if *name == "columncolor" {
            if let Some(k) = group(j, b'[', b']') {
                j = k;
                if let Some(k) = group(j, b'[', b']') {
                    j = k;
                }
            }
        }
        rest.push(&text.slice(last..i));
        commands.push(&text.slice(i..j));
        last = j;
        i = j;
    }
    rest.push(&text.slice(last..end));
    (commands, rest)
}

/// A new `array` item, as the item factory makes it (colortbl's, which
/// takes colors, with that package).
pub(crate) fn new_array(parser: &crate::tex::tex_parser::TexParser<'_>) -> Box<ArrayItem> {
    parser
        .item_factory_create("array")
        .into_any()
        .downcast::<ArrayItem>()
        .unwrap_or_default()
}

/// The array item `item` is, if it is one (an `array` or an `eqnarray`).
pub(crate) fn as_array_mut(item: &mut dyn StackItem) -> Option<&mut ArrayItem> {
    if item.as_any().is::<EqnArrayItem>() {
        return item.downcast_mut::<EqnArrayItem>().map(|e| &mut e.0);
    }
    item.downcast_mut::<ArrayItem>()
}

item!(
    /// `EquationItem`: `\begin{equation}` and friends, a numbered (or not)
    /// display.
    EquationItem, "equation"
);

impl StackItem for EquationItem {
    stack_item_basics!("equation");

    fn is_open(&self) -> bool {
        true
    }

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_kind("end") {
            let nodes = self.base.take_nodes();
            if self.base.get_property("inline").is_some_and(Prop::truthy) {
                // `\begin{math}`: in-line math, a group in text style.
                options.tags().end();
                let node = Node::Row(
                    vec![
                        Node::StyleSwitch(Style::Text, Span::NONE),
                        Node::Row(nodes, Span::NONE),
                    ],
                    Span::NONE,
                );
                return Ok(Check::replace(vec![Pushed::Node(node), Pushed::Item]));
            }
            let numbered = self.base.get_property("numbered").is_some_and(Prop::truthy);
            let tag = options.tags().get_tag();
            options.tags().end();
            let node = Node::Equations(
                Box::new(crate::ast::Equations {
                    kind: crate::ast::EquationKind::Equation,
                    numbered,
                    body: vec![Node::Row(nodes, Span::NONE)],
                    tags: vec![tag],
                    spacing: crate::ast::PairSpacing::Natural,
                    tags_left: false,
                    shoves: Vec::new(),
                    tag_forms: vec![crate::tex::mathtools::methods::current_tag_form(options)],
                    sub_numbered: false,
                }),
                Span::NONE,
            );
            return Ok(Check::replace(vec![Pushed::Node(node), Pushed::Item]));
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

/// The items of the base package (`BaseConfiguration`'s `items`).
pub(crate) static KINDS: &[(&str, crate::tex::stack_item_factory::ItemConstructor)] = &[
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
    ("array", || Box::new(ArrayItem::default())),
    ("eqnarray", || Box::new(EqnArrayItem::default())),
    ("equation", || Box::new(EquationItem::default())),
];
