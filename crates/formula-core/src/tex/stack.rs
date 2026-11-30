//! MathJax's `Stack.ts`: the parser's stack of items.

use crate::ast::Span;
use std::rc::Rc;

use crate::ast::Node;

use super::parse_options::{MAX_DEPTH, ParseOptions};
use super::stack_item::{Env, EnvList, Pushed, StackItem, new_env};
use super::tex_error::TexError;

/// A [`Stack`] set aside ([`Stack::suspend`]).
pub(crate) struct Suspended {
    global: Env,
    env: Env,
    stack: Vec<Box<dyn StackItem>>,
}

/// An item for [`Stack::push`] to push, or a node to push as an `mml`
/// item.
enum Next {
    Item(Box<dyn StackItem>),
    Node(Node),
}

/// `Stack`.
pub(crate) struct Stack<'a> {
    options: &'a ParseOptions,
    /// `global`: what all of the parse's items share (`isInner`).
    pub global: Env,
    stack: Vec<Box<dyn StackItem>>,
    env: Env,
    /// What [`Stack::push`] has yet to push, kept for the next push (its
    /// room allocated once per stack, not once per push).
    pending: Vec<Next>,
}

impl<'a> Stack<'a> {
    /// `new Stack(factory, env, inner)`: a stack with a `start` item.
    pub(crate) fn new(options: &'a ParseOptions, env: Option<EnvList>, inner: bool) -> Self {
        let global = new_env();
        global
            .borrow_mut()
            .insert("isInner".into(), super::stack_item::EnvProp::Bool(inner));
        let mut start = options.item_factory().create("start");
        start.base_mut().global = Some(Rc::clone(&global));
        if let Some(env) = env {
            start.base_mut().env = Some(Rc::new(std::cell::RefCell::new(env)));
        }
        let env = start.base().env.clone().unwrap_or_else(new_env);
        start.base_mut().env = Some(Rc::clone(&env));
        options.levels.set(options.levels.get() + 1);
        Stack {
            options,
            global,
            stack: vec![start],
            env,
            pending: Vec::new(),
        }
    }

    /// The stack `saved` set aside with [`Stack::suspend`], to push onto
    /// again: a stack an item keeps (bussproofs' `innerStack`), its items
    /// counting towards the nesting bound while it is in use.
    pub(crate) fn resume(options: &'a ParseOptions, saved: Suspended) -> Self {
        options.levels.set(options.levels.get() + saved.stack.len());
        Stack {
            options,
            global: saved.global,
            stack: saved.stack,
            env: saved.env,
            pending: Vec::new(),
        }
    }

    /// Sets the stack aside, for an item to keep.
    pub(crate) fn suspend(mut self) -> Suspended {
        let stack = std::mem::take(&mut self.stack);
        let levels = self.options.levels.get().saturating_sub(stack.len());
        self.options.levels.set(levels);
        Suspended {
            global: Rc::clone(&self.global),
            env: Rc::clone(&self.env),
            stack,
        }
    }

    /// `env`: the environment in effect.
    pub(crate) fn env(&self) -> &Env {
        &self.env
    }

    pub(crate) fn set_env(&mut self, env: Env) {
        self.env = env;
    }

    /// A setting of the environment in effect.
    pub(crate) fn env_get(&self, key: &str) -> Option<super::stack_item::EnvProp> {
        self.env.borrow().get(key).cloned()
    }

    /// `Push(...args)` for one item. What the top item's check gives to
    /// push in its place is pushed in turn, as MathJax's `Push` does in a
    /// call of its own, from a list of its own.
    pub(crate) fn push(&mut self, item: Box<dyn StackItem>) -> Result<(), TexError> {
        let mut pending = std::mem::take(&mut self.pending);
        let mut result = self.push_one(item, &mut pending);
        if !pending.is_empty() {
            // In order: the first is pushed first.
            pending.reverse();
            while result.is_ok()
                && let Some(next) = pending.pop()
            {
                let item = match next {
                    Next::Item(item) => item,
                    Next::Node(node) => self.create_mml(node),
                };
                let at = pending.len();
                result = self.push_one(item, &mut pending);
                pending[at..].reverse();
            }
            // What is left after an error.
            pending.clear();
        }
        self.pending = pending;
        result
    }

    /// [`Stack::push`] of one item, adding to `pending` what is to be
    /// pushed in its place.
    #[inline]
    fn push_one(
        &mut self,
        mut item: Box<dyn StackItem>,
        pending: &mut Vec<Next>,
    ) -> Result<(), TexError> {
        item.base_mut().global = Some(Rc::clone(&self.global));
        let check = match self.stack.last_mut() {
            Some(top) => top.check_item(item.as_mut(), self.options)?,
            None => super::stack_item::Check::SUCCESS,
        };
        if check.keep {
            if let Some(top) = self.stack.last_mut() {
                top.keep(item, self.options)?;
            }
            return Ok(());
        }
        if !check.success {
            return Ok(());
        }
        if let Some(pushed) = check.top {
            let mut this = self.pop();
            // What closing the top item makes spans from its call to the
            // item's (unless the item goes on the stack after it, not
            // closing anything).
            let mut span = this.as_ref().map_or(Span::NONE, |t| t.base().span);
            if !pushed.iter().any(|p| matches!(p, Pushed::Item)) {
                span = span.union(item.base().span);
            }
            let mut item = Some(item);
            for p in pushed {
                pending.push(match p {
                    Pushed::New(new) => Next::Item(new),
                    Pushed::Node(mut node) => {
                        if node.span().is_none() {
                            *node.span_mut() = span;
                        }
                        Next::Node(node)
                    }
                    Pushed::This => Next::Item(this.take().expect("this is pushed once")),
                    Pushed::Item => Next::Item(item.take().expect("item is pushed once")),
                });
            }
            return Ok(());
        }
        let is_null = item.is_kind("null");
        match item.base().env.clone() {
            Some(env) => {
                if item.copy_env() && !Rc::ptr_eq(&env, &self.env) {
                    let current = self.env.borrow().clone();
                    env.borrow_mut().extend(current);
                }
                self.env = env;
            }
            None => item.base_mut().env = Some(Rc::clone(&self.env)),
        }
        if !is_null {
            let levels = self.options.levels.get() + 1;
            if levels > MAX_DEPTH {
                return Err(too_deep());
            }
            self.options.levels.set(levels);
            self.stack.push(item);
        }
        Ok(())
    }

    /// `Push(node)`: a node, as an `mml` item.
    pub(crate) fn push_node(&mut self, node: Node) -> Result<(), TexError> {
        let item = self.create_mml(node);
        self.push(item)
    }

    /// An `mml` item of `node`, with the node's span.
    fn create_mml(&self, node: Node) -> Box<dyn StackItem> {
        let span = node.span();
        let mut item = self.options.item_factory().create_mml(node);
        item.base_mut().span = span;
        item
    }

    /// `Pop`.
    pub(crate) fn pop(&mut self) -> Option<Box<dyn StackItem>> {
        let mut item = self.stack.pop()?;
        self.options
            .levels
            .set(self.options.levels.get().saturating_sub(1));
        if !item.is_open() {
            item.base_mut().env = None;
        }
        self.env = match self.stack.last() {
            Some(top) => top.base().env.clone().unwrap_or_else(new_env),
            None => new_env(),
        };
        Some(item)
    }

    /// `Top(n)`.
    pub(crate) fn top(&self, n: usize) -> Option<&dyn StackItem> {
        let len = self.stack.len();
        (n >= 1 && len >= n).then(|| self.stack[len - n].as_ref())
    }

    pub(crate) fn top_mut(&mut self, n: usize) -> Option<&mut Box<dyn StackItem>> {
        let len = self.stack.len();
        if n >= 1 && len >= n {
            Some(&mut self.stack[len - n])
        } else {
            None
        }
    }

    /// `Prev()`: takes the top item's last node.
    pub(crate) fn prev(&mut self) -> Option<Node> {
        self.stack.last_mut()?.base_mut().pop()
    }

    /// `Prev(true)`, to change it.
    pub(crate) fn prev_peek_mut(&mut self) -> Option<&mut Node> {
        self.stack.last_mut()?.base_mut().first_mut()
    }
}

impl Drop for Stack<'_> {
    fn drop(&mut self) {
        let levels = self.options.levels.get().saturating_sub(self.stack.len());
        self.options.levels.set(levels);
    }
}

/// The error for a formula nested deeper than [`MAX_DEPTH`].
pub(crate) fn too_deep() -> TexError {
    TexError::new(
        "MaxDepth",
        "formula nested too deeply (more than %1 levels)",
        &[&MAX_DEPTH.to_string()],
    )
}
