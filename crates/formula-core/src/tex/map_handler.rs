//! MathJax's `MapHandler.ts`: the registry of token maps, and the handlers
//! that look a token up in the maps of a kind.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::rc::Rc;

use super::prioritized_list::PrioritizedList;
use super::tex_error::TexError;
use super::tex_parser::TexParser;
use super::token_index::{self, Hits};
use super::token_map::{Entry, StrMethod, TableHasher, TokenMap};
use super::types::{HandlerType, PResult, ParseResult};

/// `FallbackConfig`: a configuration's fallback methods, by kind.
pub(crate) type FallbackConfig = &'static [(HandlerType, StrMethod)];

/// `MapHandler`: token maps by name. MathJax's is global; this one belongs
/// to a parser configuration, and packages register their maps into it
/// when they are configured. The maps' names are the program's own.
#[derive(Default, Clone)]
pub(crate) struct MapHandler {
    maps: HashMap<Cow<'static, str>, Rc<dyn TokenMap>, BuildHasherDefault<TableHasher>>,
}

impl MapHandler {
    pub(crate) fn register(&mut self, map: Rc<dyn TokenMap>) {
        self.maps.insert(map.name().clone(), map);
    }

    pub(crate) fn get_map(&self, name: &str) -> Option<Rc<dyn TokenMap>> {
        self.maps.get(name).cloned()
    }

    /// The maps registered.
    #[cfg(test)]
    pub(crate) fn maps(&self) -> impl Iterator<Item = &Rc<dyn TokenMap>> {
        self.maps.values()
    }
}

/// `SubHandler`: the maps of one kind in order of priority, and the
/// fallback for a token none of them has.
#[derive(Default, Clone)]
pub(crate) struct SubHandler {
    configuration: PrioritizedList<Rc<dyn TokenMap>>,
    fallback: PrioritizedList<StrMethod>,
}

impl SubHandler {
    /// `add`: adds the maps, the first given first, at `priority`. A map
    /// not registered is a warning, and the maps after it are not added,
    /// as MathJax's loop returns there.
    pub(crate) fn add(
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

    /// `parse`: the first map that parses the token, from map `from` on;
    /// if none does (or one says to fall back), the first fallback. With
    /// no `from`, the fallback (a map's call said to fall back: see
    /// [`Deep`](super::types::Deep), which a map or the fallback gives for
    /// the parse to run, and which comes back here with its result).
    /// `handlers` are the handlers this is the one of `kind` of.
    pub(crate) fn parse_from(
        &self,
        parser: &mut TexParser<'_>,
        handlers: &Rc<SubHandlers>,
        kind: HandlerType,
        token: &str,
        from: Option<usize>,
    ) -> PResult {
        if let Some(from) = from {
            let hits = token_index::hits(token);
            for i in from..self.configuration.len() {
                let map = Rc::clone(self.configuration.get(i).expect("in range"));
                match map.parse_indexed(parser, token, hits)? {
                    Some(ParseResult::Fallback) => break,
                    Some(ParseResult::Deep(mut call)) => {
                        call.from_map(handlers, kind, i);
                        return Ok(ParseResult::Deep(call));
                    }
                    Some(result) if result.truthy() => return Ok(result),
                    _ => {}
                }
            }
        }
        if let Some(fallback) = self.fallback.get(0) {
            if let ParseResult::Deep(mut call) = fallback(parser, token)? {
                call.from_fallback();
                return Ok(ParseResult::Deep(call));
            }
        }
        Ok(ParseResult::Done(false))
    }

    /// `lookup`: the entry of the first map that has `token`.
    pub(crate) fn lookup(&self, token: &str) -> Option<Entry> {
        let hits = token_index::hits(token);
        self.applicable_indexed(token, hits)
            .and_then(|map| map.lookup_indexed(token, hits))
    }

    /// `contains`: a map has `token`, and it does not stand for nothing.
    pub(crate) fn contains(&self, token: &str) -> bool {
        let hits = token_index::hits(token);
        match self.applicable_indexed(token, hits) {
            Some(map) => {
                !matches!(map.lookup_indexed(token, hits), Some(Entry::Token(t)) if t.char.is_none())
            }
            None => false,
        }
    }

    /// `applicable`: the first map that has `token`.
    pub(crate) fn applicable(&self, token: &str) -> Option<Rc<dyn TokenMap>> {
        self.applicable_indexed(token, token_index::hits(token))
    }

    /// [`SubHandler::applicable`], given the index's hits for `token`.
    fn applicable_indexed(&self, token: &str, hits: Hits) -> Option<Rc<dyn TokenMap>> {
        self.configuration
            .iter()
            .find(|m| m.contains_indexed(token, hits))
            .cloned()
    }

    /// `retrieve`: the map called `name`.
    pub(crate) fn retrieve(&self, name: &str) -> Option<Rc<dyn TokenMap>> {
        self.configuration
            .iter()
            .find(|m| m.name() == name)
            .cloned()
    }

    /// `remove(maps)`: takes the maps `maps` (by their registered
    /// names) out.
    pub(crate) fn remove(&mut self, registry: &MapHandler, maps: &[&str]) {
        for name in maps {
            if let Some(map) = registry.get_map(name) {
                self.configuration.remove(|m| Rc::ptr_eq(m, &map));
            }
        }
    }

    /// The maps, in order of priority.
    pub(crate) fn maps(&self) -> impl Iterator<Item = &Rc<dyn TokenMap>> {
        self.configuration.iter()
    }
}

/// `SubHandlers`: a sub-handler for each kind.
#[derive(Default, Clone)]
pub(crate) struct SubHandlers {
    map: BTreeMap<HandlerType, SubHandler>,
}

impl SubHandlers {
    /// `add`: adds a configuration's maps and fallbacks.
    pub(crate) fn add(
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
                self.map
                    .entry(kind)
                    .or_default()
                    .add(registry, &[], Some(fallback), priority);
            }
        }
    }

    /// `remove(config)`: takes a configuration's maps out (fallbacks are
    /// not taken out: begingroup, which uses this, has none).
    pub(crate) fn remove(&mut self, registry: &MapHandler, handlers: &[(HandlerType, &[&str])]) {
        for &(kind, maps) in handlers {
            if let Some(handler) = self.map.get_mut(&kind) {
                handler.remove(registry, maps);
            }
        }
    }

    pub(crate) fn get(&self, kind: HandlerType) -> Option<&SubHandler> {
        self.map.get(&kind)
    }

    /// `set`.
    pub(crate) fn set(&mut self, kind: HandlerType, handler: SubHandler) {
        self.map.insert(kind, handler);
    }

    /// `retrieve`: the map called `name`, of any kind.
    pub(crate) fn retrieve(&self, name: &str) -> Option<Rc<dyn TokenMap>> {
        self.map.values().find_map(|h| h.retrieve(name))
    }

    /// The definitions the maps hold, which [`SavedDefinitions::restore`]
    /// puts back (TeX's group around material set only to be measured).
    pub(crate) fn save(&self) -> SavedDefinitions {
        let mut saved = Vec::new();
        for h in self.map.values() {
            for m in h.configuration.iter() {
                if saved
                    .iter()
                    .any(|(s, _): &(Rc<dyn TokenMap>, _)| Rc::ptr_eq(s, m))
                {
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
pub(crate) struct SavedDefinitions(Vec<(Rc<dyn TokenMap>, Box<dyn std::any::Any>)>);

impl SavedDefinitions {
    pub(crate) fn restore(&self) {
        for (map, state) in &self.0 {
            map.restore(state.as_ref());
        }
    }
}

/// Parses with a handler kind a configuration may not have: as MathJax,
/// whose `handlers.get(kind)` would then be `undefined`, it is an error in
/// the program, not in the input.
pub(crate) fn handler(handlers: &SubHandlers, kind: HandlerType) -> Result<&SubHandler, TexError> {
    handlers
        .get(kind)
        .ok_or_else(|| TexError::new("NoHandler", "No %1 handler", &[kind.name()]))
}
