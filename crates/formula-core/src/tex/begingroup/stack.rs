//! MathJax's `begingroup/BegingroupStack.ts`: the groups `\begingroup`
//! opens, each with maps of its own for the definitions made in it.

use std::rc::Rc;

use crate::tex::newcommand::configuration::NEWCOMMAND_PRIORITY;
use crate::tex::newcommand::util::{NEW_COMMAND, NEW_DELIMITER, NEW_ENVIRONMENT};
use crate::tex::parse_methods;
use crate::tex::parse_options::ParseOptions;
use crate::tex::tex_error::TexError;
use crate::tex::token_map::{CharacterMap, CommandMap, DelimiterMap, EnvironmentMap, TokenMap};
use crate::tex::types::HandlerType;

/// `BegingroupStack.handlerConfig`: where a group's maps go.
const HANDLER_CONFIG: &[(HandlerType, &[&str])] = &[
    (HandlerType::Delimiter, &[NEW_DELIMITER]),
    (HandlerType::Environment, &[NEW_ENVIRONMENT]),
    (HandlerType::Macro, &[NEW_DELIMITER, NEW_COMMAND]),
];

/// `BegingroupStack.handlerMap`: the handler a map of definitions is
/// looked up in.
fn handler_of(name: &str) -> HandlerType {
    match name {
        NEW_DELIMITER => HandlerType::Delimiter,
        NEW_ENVIRONMENT => HandlerType::Environment,
        _ => HandlerType::Macro,
    }
}

/// `BegingroupStack`: the groups open, as the priorities of their maps
/// (each group's before the one it is in), and the maps `\global`
/// definitions go in. It lasts from formula to formula, as a group does
/// that a formula leaves open.
#[derive(Clone)]
pub(crate) struct BegingroupStack {
    /// `i`: the priority of the innermost group's maps.
    i: i32,
    /// `top`: `i` when the last formula ended.
    top: i32,
    /// `base`: `i` with no group open (or only the sandbox).
    base: i32,
    /// `global`: the maps of the outermost definitions, by name.
    global: Vec<(&'static str, Rc<dyn TokenMap>)>,
}

impl BegingroupStack {
    /// `new BegingroupStack(parser)`.
    pub(crate) fn new(options: &ParseOptions) -> Self {
        let mut stack = BegingroupStack {
            i: NEWCOMMAND_PRIORITY,
            top: NEWCOMMAND_PRIORITY,
            base: NEWCOMMAND_PRIORITY,
            global: Vec::new(),
        };
        stack.get_global(options);
        stack
    }

    /// `getGlobal`: the maps of definitions now registered.
    fn get_global(&mut self, options: &ParseOptions) {
        let configuration = options.configuration();
        self.global = [NEW_DELIMITER, NEW_ENVIRONMENT, NEW_COMMAND]
            .into_iter()
            .filter_map(|name| Some((name, configuration.registry.get_map(name)?)))
            .collect();
    }

    /// `checkGlobal(tokens, maps)`: for a `\global` definition of each
    /// token, in the map of its name: the token is taken out of the maps
    /// of the groups open, and the global maps are given.
    pub(crate) fn check_global(
        &self,
        options: &ParseOptions,
        tokens: &[&str],
        maps: &[&str],
    ) -> Vec<Rc<dyn TokenMap>> {
        let handlers = options.handlers();
        let mut out = Vec::new();
        for (token, name) in tokens.iter().zip(maps) {
            let Some(global) = self.global.iter().find(|(n, _)| n == name).map(|(_, m)| m) else {
                continue;
            };
            if let Some(handler) = handlers.get(handler_of(name)) {
                for map in handler.maps() {
                    if Rc::ptr_eq(map, global) {
                        break;
                    }
                    if map.contains(token) {
                        remove(map, token);
                    }
                }
            }
            out.push(Rc::clone(global));
        }
        out
    }

    /// `push`: a group, with maps of its own before the others.
    pub(crate) fn push(&mut self, options: &ParseOptions) {
        let mut configuration = options.configuration_mut();
        let registry = Rc::make_mut(&mut configuration.registry);
        registry.register(Rc::new(DelimiterMap(CharacterMap::new(
            NEW_DELIMITER,
            Some(parse_methods::delimiter),
            None,
        ))));
        registry.register(Rc::new(CommandMap::new(NEW_COMMAND, None)));
        registry.register(Rc::new(EnvironmentMap::new(
            NEW_ENVIRONMENT,
            parse_methods::environment,
            None,
        )));
        let registry = Rc::clone(&configuration.registry);
        self.i -= 1;
        Rc::make_mut(&mut configuration.handlers).add(&registry, HANDLER_CONFIG, &[], self.i);
    }

    /// `pop`: ends the innermost group, its definitions going with it.
    pub(crate) fn pop(&mut self, options: &ParseOptions) -> Result<(), TexError> {
        if self.i == self.base {
            return Err(TexError::new(
                "MissingBegingroup",
                "Missing \\begingroup or extra \\endgroup",
                &[],
            ));
        }
        let mut configuration = options.configuration_mut();
        let registry = Rc::clone(&configuration.registry);
        Rc::make_mut(&mut configuration.handlers).remove(&registry, HANDLER_CONFIG);
        let outer: Vec<_> = [NEW_COMMAND, NEW_ENVIRONMENT, NEW_DELIMITER]
            .into_iter()
            .filter_map(|name| configuration.handlers.retrieve(name))
            .collect();
        let registry = Rc::make_mut(&mut configuration.registry);
        for map in outer {
            registry.register(map);
        }
        self.i += 1;
        Ok(())
    }

    /// `finish`: the groups open when a formula ends stay open.
    pub(crate) fn finish(&mut self) {
        self.top = self.i;
    }

    /// `remove`: ends the groups a formula opened and did not finish.
    pub(crate) fn remove(&mut self, options: &ParseOptions) {
        while self.i < self.top {
            if self.pop(options).is_err() {
                break;
            }
        }
    }

    /// `reset`: ends every group (but the sandbox).
    pub(crate) fn reset(&mut self, options: &ParseOptions) {
        self.top = self.base;
        self.remove(options);
    }

    /// `sandbox`: ends every group, and opens one that `\endgroup` cannot
    /// end, whose maps take the global definitions.
    pub(crate) fn sandbox(&mut self, options: &ParseOptions) {
        self.base = NEWCOMMAND_PRIORITY;
        self.reset(options);
        self.push(options);
        self.get_global(options);
        self.base = NEWCOMMAND_PRIORITY - 1;
    }
}

/// `map.remove(token)`, for the maps of definitions.
fn remove(map: &Rc<dyn TokenMap>, token: &str) {
    let any = map.as_any();
    if let Some(m) = any.downcast_ref::<CommandMap>() {
        m.0.map.remove(token);
    } else if let Some(m) = any.downcast_ref::<DelimiterMap>() {
        m.0.map.remove(token);
    } else if let Some(m) = any.downcast_ref::<EnvironmentMap>() {
        m.map.remove(token);
    }
}

/// `begingroupStack(parser)`: `f` of the stack, if the package is loaded.
pub(crate) fn with_stack<R>(
    options: &ParseOptions,
    f: impl FnOnce(&mut BegingroupStack) -> R,
) -> Option<R> {
    let mut stack = {
        let data = options.package_data.borrow();
        data.get("begingroup")?
            .value
            .downcast_ref::<BegingroupStack>()?
            .clone()
    };
    let result = f(&mut stack);
    options.package_data("begingroup", || stack.clone(), |s| *s = stack.clone());
    Some(result)
}
