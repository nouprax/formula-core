//! MathJax's `MapHandler.ts`: the registry of token maps, and the handlers
//! that look a token up in the maps of a kind.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::rc::Rc;

use super::prioritized_list::PrioritizedList;
use super::tex_error::TexError;
use super::tex_parser::TexParser;
use super::token_map::{Entry, StrMethod, TokenMap};
use super::types::{HandlerType, PResult, ParseResult};

/// `HandlerConfig`: a configuration's maps, by kind, by name.
pub type HandlerConfig = &'static [(HandlerType, &'static [&'static str])];
/// `FallbackConfig`: a configuration's fallback methods, by kind.
pub type FallbackConfig = &'static [(HandlerType, StrMethod)];

/// `MapHandler`: token maps by name. MathJax's is global; this one belongs
/// to a parser configuration, and packages register their maps into it
/// when they are configured.
#[derive(Default, Clone)]
pub struct MapHandler {
    maps: HashMap<String, Rc<dyn TokenMap>>,
}

impl MapHandler {
    pub fn register(&mut self, map: Rc<dyn TokenMap>) {
        self.maps.insert(map.name().to_string(), map);
    }

    pub fn get_map(&self, name: &str) -> Option<Rc<dyn TokenMap>> {
        self.maps.get(name).cloned()
    }
}

/// `SubHandler`: the maps of one kind in order of priority, and the
/// fallback for a token none of them has.
#[derive(Default, Clone)]
pub struct SubHandler {
    configuration: PrioritizedList<Rc<dyn TokenMap>>,
    fallback: PrioritizedList<StrMethod>,
}

impl SubHandler {
    /// `add`: adds the maps, the first given first, at `priority`. A map
    /// not registered is a warning, and the maps after it are not added,
    /// as MathJax's loop returns there.
    pub fn add(
        &mut self,
        registry: &MapHandler,
        maps: &[&str],
        fallback: Option<StrMethod>,
        priority: i32,
    ) {
        for name in maps.iter().rev() {
            let Some(map) = registry.get_map(name) else {
                // MathJax warns: "Configuration '<name>' not found! Omitted."
                return;
            };
            self.configuration.add(map, priority);
        }
        if let Some(fallback) = fallback {
            self.fallback.add(fallback, priority);
        }
    }

    /// `remove`.
    pub fn remove(&mut self, maps: &[&str], fallback: Option<StrMethod>) {
        for name in maps {
            if let Some(map) = self.retrieve(name) {
                self.configuration.remove_by(|m| Rc::ptr_eq(m, &map));
            }
        }
        if let Some(fallback) = fallback {
            self.fallback.remove_by(|f| std::ptr::fn_addr_eq(*f, fallback));
        }
    }

    /// `parse`: the first map that parses the token; if none does (or one
    /// says to fall back), the first fallback.
    pub fn parse(&self, parser: &mut TexParser<'_>, token: &str) -> PResult {
        for i in 0..self.configuration.len() {
            let map = Rc::clone(self.configuration.get(i).expect("in range"));
            match map.parse(parser, token)? {
                Some(ParseResult::Fallback) => break,
                Some(result) if result.truthy() => return Ok(result),
                _ => {}
            }
        }
        if let Some(fallback) = self.fallback.get(0) {
            fallback(parser, token)?;
        }
        Ok(ParseResult::Done(false))
    }

    /// `lookup`: the entry of the first map that has `token`.
    pub fn lookup(&self, token: &str) -> Option<Entry> {
        self.applicable(token).and_then(|map| map.lookup(token))
    }

    /// `contains`: a map has `token`, and it does not stand for nothing.
    pub fn contains(&self, token: &str) -> bool {
        match self.applicable(token) {
            Some(map) => !matches!(map.lookup(token), Some(Entry::Token(t)) if t.char.is_none()),
            None => false,
        }
    }

    /// `applicable`: the first map that has `token`.
    pub fn applicable(&self, token: &str) -> Option<Rc<dyn TokenMap>> {
        self.configuration.iter().find(|m| m.contains(token)).cloned()
    }

    /// `retrieve`: the map called `name`.
    pub fn retrieve(&self, name: &str) -> Option<Rc<dyn TokenMap>> {
        self.configuration.iter().find(|m| m.name() == name).cloned()
    }

    /// The maps' names, in order (MathJax's `toString`).
    pub fn names(&self) -> Vec<String> {
        self.configuration.iter().map(|m| m.name().to_string()).collect()
    }
}

/// `SubHandlers`: a sub-handler for each kind.
#[derive(Default, Clone)]
pub struct SubHandlers {
    map: BTreeMap<HandlerType, SubHandler>,
}

impl SubHandlers {
    /// `add`: adds a configuration's maps and fallbacks.
    pub fn add(
        &mut self,
        registry: &MapHandler,
        handlers: &[(HandlerType, &[&str])],
        fallbacks: FallbackConfig,
        priority: i32,
    ) {
        for &(kind, maps) in handlers {
            let fallback = fallbacks.iter().find(|(k, _)| *k == kind).map(|(_, f)| *f);
            self.map
                .entry(kind)
                .or_default()
                .add(registry, maps, fallback, priority);
        }
        // A fallback of a kind the configuration has no maps of
        // (noundefined's): MathJax adds it with an empty list of maps.
        for &(kind, fallback) in fallbacks {
            if !handlers.iter().any(|(k, _)| *k == kind) {
                self.map.entry(kind).or_default().add(registry, &[], Some(fallback), priority);
            }
        }
    }

    /// `remove`.
    pub fn remove(&mut self, handlers: &[(HandlerType, &[&str])], fallbacks: FallbackConfig) {
        for &(kind, maps) in handlers {
            if let Some(sub) = self.map.get_mut(&kind) {
                let fallback = fallbacks.iter().find(|(k, _)| *k == kind).map(|(_, f)| *f);
                sub.remove(maps, fallback);
            }
        }
    }

    pub fn get(&self, kind: HandlerType) -> Option<&SubHandler> {
        self.map.get(&kind)
    }

    /// `set`.
    pub fn set(&mut self, kind: HandlerType, handler: SubHandler) {
        self.map.insert(kind, handler);
    }

    /// `retrieve`: the map called `name`, of any kind.
    pub fn retrieve(&self, name: &str) -> Option<Rc<dyn TokenMap>> {
        self.map.values().find_map(|h| h.retrieve(name))
    }

    /// The definitions the maps hold, which [`SavedDefinitions::restore`]
    /// puts back (TeX's group around material set only to be measured).
    pub fn save(&self) -> SavedDefinitions {
        let mut saved = Vec::new();
        for h in self.map.values() {
            for m in h.configuration.iter() {
                if saved.iter().any(|(s, _): &(Rc<dyn TokenMap>, _)| Rc::ptr_eq(s, m)) {
                    continue;
                }
                if let Some(state) = m.save() {
                    saved.push((Rc::clone(m), state));
                }
            }
        }
        SavedDefinitions(saved)
    }
}

/// [`SubHandlers::save`]'s definitions.
pub struct SavedDefinitions(Vec<(Rc<dyn TokenMap>, Box<dyn std::any::Any>)>);

impl SavedDefinitions {
    pub fn restore(&self) {
        for (map, state) in &self.0 {
            map.restore(state.as_ref());
        }
    }
}

/// Parses with a handler kind a configuration may not have: as MathJax,
/// whose `handlers.get(kind)` would then be `undefined`, it is an error in
/// the program, not in the input.
pub fn handler<'h>(handlers: &'h SubHandlers, kind: HandlerType) -> Result<&'h SubHandler, TexError> {
    handlers
        .get(kind)
        .ok_or_else(|| TexError::new("NoHandler", "No %1 handler", &[kind.name()]))
}
