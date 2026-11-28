//! MathJax's `Stack.ts`: the parser's stack of items.

use std::rc::Rc;

use crate::ast::Node;

use super::parse_options::{MAX_DEPTH, ParseOptions};
use super::stack_item::{Env, EnvList, Prop, Pushed, StackItem, new_env};
use super::tex_error::TexError;

/// `Stack`.
pub struct Stack<'a> {
    options: &'a ParseOptions,
    /// `global`: what all of the parse's items share (`isInner`).
    pub global: Env,
    stack: Vec<Box<dyn StackItem>>,
    env: Env,
}

impl<'a> Stack<'a> {
    /// `new Stack(factory, env, inner)`: a stack with a `start` item.
    pub fn new(options: &'a ParseOptions, env: Option<EnvList>, inner: bool) -> Self {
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
        }
    }

    /// `env`: the environment in effect.
    pub fn env(&self) -> &Env {
        &self.env
    }

    pub fn set_env(&mut self, env: Env) {
        self.env = env;
    }

    /// A setting of the environment in effect.
    pub fn env_get(&self, key: &str) -> Option<super::stack_item::EnvProp> {
        self.env.borrow().get(key).cloned()
    }

    /// `Push(...args)` for one item.
    pub fn push(&mut self, mut item: Box<dyn StackItem>) -> Result<(), TexError> {
        item.base_mut().global = Some(Rc::clone(&self.global));
        let check = match self.stack.last_mut() {
            Some(top) => top.check_item(item.as_mut(), self.options)?,
            None => super::stack_item::Check::SUCCESS,
        };
        if !check.success {
            return Ok(());
        }
        if let Some(pushed) = check.top {
            let mut this = self.pop();
            let mut item = Some(item);
            for p in pushed {
                let next = match p {
                    Pushed::New(new) => new,
                    Pushed::Node(node) => self.options.item_factory().create_mml(node),
                    Pushed::This => this.take().expect("this is pushed once"),
                    Pushed::Item => item.take().expect("item is pushed once"),
                };
                self.push(next)?;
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
                return Err(TexError::new(
                    "MaxDepth",
                    "formula nested too deeply (more than %1 levels)",
                    &[&MAX_DEPTH.to_string()],
                ));
            }
            self.options.levels.set(levels);
            self.stack.push(item);
        }
        Ok(())
    }

    /// `Push(node)`: a node, as an `mml` item.
    pub fn push_node(&mut self, node: Node) -> Result<(), TexError> {
        let item = self.options.item_factory().create_mml(node);
        self.push(item)
    }

    /// `Pop`.
    pub fn pop(&mut self) -> Option<Box<dyn StackItem>> {
        let mut item = self.stack.pop()?;
        self.options.levels.set(self.options.levels.get().saturating_sub(1));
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
    pub fn top(&self, n: usize) -> Option<&dyn StackItem> {
        let len = self.stack.len();
        (n >= 1 && len >= n).then(|| self.stack[len - n].as_ref())
    }

    pub fn top_mut(&mut self, n: usize) -> Option<&mut Box<dyn StackItem>> {
        let len = self.stack.len();
        if n >= 1 && len >= n {
            Some(&mut self.stack[len - n])
        } else {
            None
        }
    }

    /// `Prev()`: takes the top item's last node.
    pub fn prev(&mut self) -> Option<Node> {
        self.stack.last_mut()?.base_mut().pop()
    }

    /// `Prev(true)`: the top item's `First` node, left in place.
    pub fn prev_peek(&self) -> Option<&Node> {
        self.stack.last()?.base().first()
    }

    /// `Prev(true)`, to change it.
    pub fn prev_peek_mut(&mut self) -> Option<&mut Node> {
        self.stack.last_mut()?.base_mut().first_mut()
    }

    /// `height`.
    pub fn height(&self) -> usize {
        self.stack.len()
    }

    /// The top item's property, which methods read often.
    pub fn top_property(&self, key: &str) -> Option<&Prop> {
        self.stack.last()?.base().get_property(key)
    }
}

impl Drop for Stack<'_> {
    fn drop(&mut self) {
        let levels = self.options.levels.get().saturating_sub(self.stack.len());
        self.options.levels.set(levels);
    }
}
