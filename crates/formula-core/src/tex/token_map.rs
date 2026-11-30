//! MathJax's `TokenMap.ts`: the maps from a token (a character, a control
//! sequence's name, an environment's name) to what parses it.
//!
//! MathJax builds each map from a table when its package's module is
//! loaded, and some packages change maps later (newcommand adds to its own,
//! autoload removes what it has loaded, configmacros and mathtools add).
//! Here a map's table is a constant, the program's own (the `base`), and
//! each configuration's copy of the map keeps its own additions and
//! removals over it. A token is found in the tables by the index made from
//! them when the program is built ([`super::token_index`]), which hashes
//! the token once for all of a handler's maps.

use std::any::Any;
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::hash::Hasher;

use super::regexp::RegExp;
use super::stack_item::StackItem;
use super::tex_error::TexError;
use super::tex_parser::TexParser;
use super::token::{Attributes, Macro, Token};
use super::token_index::{self, Hits, TableRef};
use super::types::{Arg, PResult, ParseResult};

/// A `ParseMethod` given the token a regular-expression map matched, or
/// the token a fallback gets.
pub(crate) type StrMethod = fn(&mut TexParser<'_>, &str) -> PResult;
/// A `ParseMethod` given a character map's [`Token`].
pub(crate) type CharMethod = fn(&mut TexParser<'_>, &Token) -> PResult;
/// A `ParseMethod` given a macro's name (with its backslash, in a
/// [`CommandMap`]) and the macro's arguments.
pub(crate) type MacroMethod = fn(&mut TexParser<'_>, &str, &[Arg]) -> PResult;
/// An environment's `ParseMethod`: given the environment's `begin` item
/// and its arguments, it gives the item to push.
pub(crate) type EnvMethod = fn(&mut TexParser<'_>, Box<dyn StackItem>, &[Arg]) -> PResult;
/// An environment map's own parser (base's `ParseMethods.environment`):
/// given the environment's name, its method and its arguments.
pub(crate) type EnvParser = fn(&mut TexParser<'_>, &str, EnvMethod, &[Arg]) -> PResult;

/// An environment map's entry.
pub(crate) type EnvMacro = Macro<EnvMethod>;

/// The hash of the tables' index and of the registry of maps, whose keys
/// are the program's own: rustc's `FxHasher`, a word at a time (a hash
/// keyed at random, as `HashMap`'s is, guards a map that takes keys from
/// its input; these take none), several times faster on names as short as
/// a command's.
#[derive(Default, Clone, Copy)]
pub(crate) struct TableHasher(u64);

impl TableHasher {
    fn add(&mut self, word: u64) {
        const K: u64 = 0x517c_c1b7_2722_0a95;
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(K);
    }
}

impl Hasher for TableHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut words = bytes.chunks_exact(8);
        for word in &mut words {
            self.add(u64::from_le_bytes(word.try_into().expect("8 bytes")));
        }
        let rest = words.remainder();
        let mut last = [0u8; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.add(u64::from_le_bytes(last) ^ ((rest.len() as u64) << 56));
    }

    fn write_u8(&mut self, byte: u8) {
        self.add(u64::from(byte));
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// What a map has for a token: `lookup`'s result.
#[derive(Debug, Clone)]
pub(crate) enum Entry {
    /// A regular-expression map's match: the token itself.
    Str,
    Token(Token),
    Macro(Macro),
    Environment(EnvMacro),
}

impl Entry {
    pub(crate) fn as_token(&self) -> Option<&Token> {
        match self {
            Entry::Token(t) => Some(t),
            _ => None,
        }
    }

    /// The entry's arguments (`macro.args`), for macro and environment
    /// entries.
    pub(crate) fn args(&self) -> &[Arg] {
        match self {
            Entry::Macro(m) => &m.args,
            Entry::Environment(m) => &m.args,
            _ => &[],
        }
    }
}

/// `TokenMap`.
pub(crate) trait TokenMap: Any {
    /// The map's name, which the registry knows it by.
    fn name(&self) -> &Cow<'static, str>;
    fn contains(&self, token: &str) -> bool;
    /// `lookup`: the map's entry for `token`.
    fn lookup(&self, token: &str) -> Option<Entry>;
    /// `parse`: parses `token` if the map has it; `None` (MathJax's
    /// `null`) if not.
    fn parse(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
    ) -> Result<Option<ParseResult>, TexError>;
    fn as_any(&self) -> &dyn Any;
    /// [`TokenMap::contains`], given the index's [`Hits`] for `token`.
    fn contains_indexed(&self, token: &str, _hits: Hits) -> bool {
        self.contains(token)
    }
    /// [`TokenMap::lookup`], given the index's [`Hits`] for `token`.
    fn lookup_indexed(&self, token: &str, _hits: Hits) -> Option<Entry> {
        self.lookup(token)
    }
    /// [`TokenMap::parse`], given the index's [`Hits`] for `token`.
    fn parse_indexed(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
        _hits: Hits,
    ) -> Result<Option<ParseResult>, TexError> {
        self.parse(parser, token)
    }
    /// The map's constant table, as the index knows it.
    #[cfg(test)]
    fn table(&self) -> Option<TableRef> {
        None
    }
    /// The map's own additions and removals (what definitions made), which
    /// [`TokenMap::restore`] puts back: a group's definitions undone.
    fn save(&self) -> Option<Box<dyn Any>> {
        None
    }
    fn restore(&self, _saved: &dyn Any) {}
}

/// `parseResult`: a method's result, `void` being `true`.
fn parse_result(result: PResult) -> Result<Option<ParseResult>, TexError> {
    result.map(Some)
}

/// `RegExpMap`: the tokens a pattern matches (`letter`, `digit`,
/// `command`), parsed by one method.
pub(crate) struct RegExpMap {
    name: Cow<'static, str>,
    parser: StrMethod,
    pattern: &'static RegExp,
}

impl RegExpMap {
    pub(crate) fn new(
        name: impl Into<Cow<'static, str>>,
        parser: StrMethod,
        pattern: &'static RegExp,
    ) -> Self {
        RegExpMap {
            name: name.into(),
            parser,
            pattern,
        }
    }
}

impl TokenMap for RegExpMap {
    fn name(&self) -> &Cow<'static, str> {
        &self.name
    }

    fn contains(&self, token: &str) -> bool {
        self.pattern.test(token)
    }

    fn lookup(&self, token: &str) -> Option<Entry> {
        self.contains(token).then_some(Entry::Str)
    }

    fn parse(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
    ) -> Result<Option<ParseResult>, TexError> {
        if !self.contains(token) {
            return Ok(None);
        }
        parse_result((self.parser)(parser, token))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A table's entry: its token, and the entry a map has for it.
pub(crate) trait TableEntry: Copy + 'static {
    type Entry: Clone + 'static;
    fn token(&self) -> &'static str;
    fn entry(&self) -> Self::Entry;
    /// The table, as the index knows it.
    fn table(table: &'static &'static [Self]) -> TableRef;
}

/// The table of a [`CharacterMap`]: name, character (`None` for a name that
/// stands for nothing), attributes.
pub(crate) type CharTable = &'static [CharEntry];
/// A [`CharTable`]'s entry.
pub(crate) type CharEntry = (&'static str, Option<&'static str>, Option<Attributes>);

impl TableEntry for CharEntry {
    type Entry = Token;
    fn token(&self) -> &'static str {
        self.0
    }
    fn entry(&self) -> Token {
        Token::new(self.0, self.1.map(Cow::Borrowed), self.2)
    }
    fn table(table: &'static &'static [Self]) -> TableRef {
        TableRef::Char(table)
    }
}

/// The table of a [`MacroMap`] or [`EnvironmentMap`]: name, method,
/// arguments.
pub(crate) type MacroTable<F> = &'static [(&'static str, F, &'static [Arg])];

impl TableEntry for (&'static str, MacroMethod, &'static [Arg]) {
    type Entry = Macro;
    fn token(&self) -> &'static str {
        self.0
    }
    fn entry(&self) -> Macro {
        Macro::new(self.0, self.1, self.2)
    }
    fn table(table: &'static &'static [Self]) -> TableRef {
        TableRef::Macro(table)
    }
}

impl TableEntry for (&'static str, EnvMethod, &'static [Arg]) {
    type Entry = EnvMacro;
    fn token(&self) -> &'static str {
        self.0
    }
    fn entry(&self) -> EnvMacro {
        Macro::new(self.0, self.1, self.2)
    }
    fn table(table: &'static &'static [Self]) -> TableRef {
        TableRef::Env(table)
    }
}

/// `AbstractParseMap`'s storage: a constant table and this map's own
/// additions (`Some`) and removals (`None`).
pub(crate) struct ParseMap<E: TableEntry> {
    base: Option<&'static &'static [E]>,
    /// The base's number in the index (`None`: a table the index does not
    /// have, looked through instead), once found.
    id: OnceCell<Option<u16>>,
    local: RefCell<HashMap<String, Option<E::Entry>>>,
}

impl<E: TableEntry> ParseMap<E> {
    pub(crate) fn new(base: Option<&'static &'static [E]>) -> Self {
        ParseMap {
            base,
            id: OnceCell::new(),
            local: RefCell::new(HashMap::new()),
        }
    }

    /// The map's own entry for `token`: `Some(None)` where it removed it.
    fn local(&self, token: &str) -> Option<Option<E::Entry>> {
        let local = self.local.borrow();
        if local.is_empty() {
            return None;
        }
        local.get(token).cloned()
    }

    /// Where the base has `token`, given the index's [`Hits`] for it.
    fn position(&self, token: &str, hits: Hits) -> Option<usize> {
        let base = self.base?;
        let id = *self.id.get_or_init(|| token_index::id(E::table(base)));
        match id {
            Some(id) => hits
                .iter()
                .find(|(table, _)| *table == id)
                .map(|&(_, at)| usize::from(at)),
            // The last, as a table made from the entries would keep.
            None => base.iter().rposition(|e| e.token() == token),
        }
    }

    pub(crate) fn lookup(&self, token: &str) -> Option<E::Entry> {
        self.lookup_indexed(token, token_index::hits(token))
    }

    /// [`ParseMap::lookup`], given the index's [`Hits`] for `token`.
    pub(crate) fn lookup_indexed(&self, token: &str, hits: Hits) -> Option<E::Entry> {
        if let Some(local) = self.local(token) {
            return local;
        }
        let base = self.base?;
        self.position(token, hits).map(|at| base[at].entry())
    }

    pub(crate) fn contains(&self, token: &str) -> bool {
        self.contains_indexed(token, token_index::hits(token))
    }

    /// [`ParseMap::contains`], given the index's [`Hits`] for `token`.
    pub(crate) fn contains_indexed(&self, token: &str, hits: Hits) -> bool {
        {
            let local = self.local.borrow();
            if !local.is_empty()
                && let Some(local) = local.get(token)
            {
                return local.is_some();
            }
        }
        self.position(token, hits).is_some()
    }

    /// The base, as the index knows it.
    #[cfg(test)]
    pub(crate) fn table(&self) -> Option<TableRef> {
        self.base.map(E::table)
    }

    pub(crate) fn add(&self, token: impl Into<String>, object: E::Entry) {
        self.local.borrow_mut().insert(token.into(), Some(object));
    }

    pub(crate) fn remove(&self, token: &str) {
        self.local.borrow_mut().insert(token.to_string(), None);
    }

    /// [`TokenMap::save`].
    pub(crate) fn save(&self) -> Option<Box<dyn Any>> {
        Some(Box::new(self.local.borrow().clone()))
    }

    /// [`TokenMap::restore`].
    pub(crate) fn restore(&self, saved: &dyn Any) {
        if let Some(local) = saved.downcast_ref::<HashMap<String, Option<E::Entry>>>() {
            *self.local.borrow_mut() = local.clone();
        }
    }
}

/// `CharacterMap`: tokens that stand for characters, parsed by one method.
pub(crate) struct CharacterMap {
    name: Cow<'static, str>,
    parser: Option<CharMethod>,
    pub map: ParseMap<CharEntry>,
}

impl CharacterMap {
    pub(crate) fn new(
        name: impl Into<Cow<'static, str>>,
        parser: Option<CharMethod>,
        base: Option<&'static CharTable>,
    ) -> Self {
        CharacterMap {
            name: name.into(),
            parser,
            map: ParseMap::new(base),
        }
    }
}

impl TokenMap for CharacterMap {
    fn name(&self) -> &Cow<'static, str> {
        &self.name
    }

    fn contains(&self, token: &str) -> bool {
        self.map.contains(token)
    }

    fn lookup(&self, token: &str) -> Option<Entry> {
        self.map.lookup(token).map(Entry::Token)
    }

    fn parse(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
    ) -> Result<Option<ParseResult>, TexError> {
        self.parse_indexed(parser, token, token_index::hits(token))
    }

    fn parse_indexed(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
        hits: Hits,
    ) -> Result<Option<ParseResult>, TexError> {
        match (self.parser, self.map.lookup_indexed(token, hits)) {
            (Some(method), Some(mapped)) => parse_result(method(parser, &mapped)),
            _ => Ok(None),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn contains_indexed(&self, token: &str, hits: Hits) -> bool {
        self.map.contains_indexed(token, hits)
    }
    fn lookup_indexed(&self, token: &str, hits: Hits) -> Option<Entry> {
        self.map.lookup_indexed(token, hits).map(Entry::Token)
    }
    #[cfg(test)]
    fn table(&self) -> Option<TableRef> {
        self.map.table()
    }
    fn save(&self) -> Option<Box<dyn Any>> {
        self.map.save()
    }
    fn restore(&self, saved: &dyn Any) {
        self.map.restore(saved)
    }
}

/// `DelimiterMap`: a character map of delimiters, whose tokens are parsed
/// as control sequences (`\` and the token).
pub(crate) struct DelimiterMap(pub CharacterMap);

impl TokenMap for DelimiterMap {
    fn name(&self) -> &Cow<'static, str> {
        self.0.name()
    }

    fn contains(&self, token: &str) -> bool {
        self.0.contains(token)
    }

    fn lookup(&self, token: &str) -> Option<Entry> {
        self.0.lookup(token)
    }

    fn parse(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
    ) -> Result<Option<ParseResult>, TexError> {
        self.0.parse(parser, &format!("\\{token}"))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn contains_indexed(&self, token: &str, hits: Hits) -> bool {
        self.0.map.contains_indexed(token, hits)
    }
    fn lookup_indexed(&self, token: &str, hits: Hits) -> Option<Entry> {
        self.0.lookup_indexed(token, hits)
    }
    #[cfg(test)]
    fn table(&self) -> Option<TableRef> {
        self.0.map.table()
    }
    fn save(&self) -> Option<Box<dyn Any>> {
        self.0.map.save()
    }
    fn restore(&self, saved: &dyn Any) {
        self.0.map.restore(saved)
    }
}

/// `MacroMap`: tokens each parsed by a method of their own, with arguments.
pub(crate) struct MacroMap {
    name: Cow<'static, str>,
    pub map: ParseMap<(&'static str, MacroMethod, &'static [Arg])>,
}

impl MacroMap {
    pub(crate) fn new(
        name: impl Into<Cow<'static, str>>,
        base: Option<&'static MacroTable<MacroMethod>>,
    ) -> Self {
        MacroMap {
            name: name.into(),
            map: ParseMap::new(base),
        }
    }
}

impl TokenMap for MacroMap {
    fn name(&self) -> &Cow<'static, str> {
        &self.name
    }

    fn contains(&self, token: &str) -> bool {
        self.map.contains(token)
    }

    fn lookup(&self, token: &str) -> Option<Entry> {
        self.map.lookup(token).map(Entry::Macro)
    }

    fn parse(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
    ) -> Result<Option<ParseResult>, TexError> {
        self.parse_indexed(parser, token, token_index::hits(token))
    }

    fn parse_indexed(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
        hits: Hits,
    ) -> Result<Option<ParseResult>, TexError> {
        match self.map.lookup_indexed(token, hits) {
            Some(m) => parse_result((m.func)(parser, &m.token, &m.args)),
            None => Ok(None),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn contains_indexed(&self, token: &str, hits: Hits) -> bool {
        self.map.contains_indexed(token, hits)
    }
    fn lookup_indexed(&self, token: &str, hits: Hits) -> Option<Entry> {
        self.map.lookup_indexed(token, hits).map(Entry::Macro)
    }
    #[cfg(test)]
    fn table(&self) -> Option<TableRef> {
        self.map.table()
    }
    fn save(&self) -> Option<Box<dyn Any>> {
        self.map.save()
    }
    fn restore(&self, saved: &dyn Any) {
        self.map.restore(saved)
    }
}

/// `CommandMap`: a macro map of control sequences. Its methods get the name
/// with its backslash, and `currentCS` is the command while they run.
pub(crate) struct CommandMap(pub MacroMap);

impl CommandMap {
    pub(crate) fn new(
        name: impl Into<Cow<'static, str>>,
        base: Option<&'static MacroTable<MacroMethod>>,
    ) -> Self {
        CommandMap(MacroMap::new(name, base))
    }
}

impl TokenMap for CommandMap {
    fn name(&self) -> &Cow<'static, str> {
        self.0.name()
    }

    fn contains(&self, token: &str) -> bool {
        self.0.contains(token)
    }

    fn lookup(&self, token: &str) -> Option<Entry> {
        self.0.lookup(token)
    }

    fn parse(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
    ) -> Result<Option<ParseResult>, TexError> {
        self.parse_indexed(parser, token, token_index::hits(token))
    }

    fn parse_indexed(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
        hits: Hits,
    ) -> Result<Option<ParseResult>, TexError> {
        let Some(m) = self.0.map.lookup_indexed(token, hits) else {
            return Ok(None);
        };
        let cs = format!("\\{token}");
        let save = std::mem::replace(&mut parser.current_cs, cs.clone());
        let result = (m.func)(parser, &format!("\\{}", m.token), &m.args);
        parser.current_cs = save;
        match result {
            // `currentCS` is the command while its call runs, too.
            Ok(ParseResult::Deep(call)) => Ok(Some(ParseResult::Deep(Box::new(move |parser| {
                Box::pin(async move {
                    let save = std::mem::replace(&mut parser.current_cs, cs);
                    let result = call(parser).await;
                    parser.current_cs = save;
                    result
                })
            })))),
            result => parse_result(result),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn contains_indexed(&self, token: &str, hits: Hits) -> bool {
        self.0.map.contains_indexed(token, hits)
    }
    fn lookup_indexed(&self, token: &str, hits: Hits) -> Option<Entry> {
        self.0.lookup_indexed(token, hits)
    }
    #[cfg(test)]
    fn table(&self) -> Option<TableRef> {
        self.0.map.table()
    }
    fn save(&self) -> Option<Box<dyn Any>> {
        self.0.map.save()
    }
    fn restore(&self, saved: &dyn Any) {
        self.0.map.restore(saved)
    }
}

/// `EnvironmentMap`: environments, each with a method of its own, all
/// parsed by the map's parser.
pub(crate) struct EnvironmentMap {
    name: Cow<'static, str>,
    parser: EnvParser,
    pub map: ParseMap<(&'static str, EnvMethod, &'static [Arg])>,
}

impl EnvironmentMap {
    pub(crate) fn new(
        name: impl Into<Cow<'static, str>>,
        parser: EnvParser,
        base: Option<&'static MacroTable<EnvMethod>>,
    ) -> Self {
        EnvironmentMap {
            name: name.into(),
            parser,
            map: ParseMap::new(base),
        }
    }
}

impl TokenMap for EnvironmentMap {
    fn name(&self) -> &Cow<'static, str> {
        &self.name
    }

    fn contains(&self, token: &str) -> bool {
        self.map.contains(token)
    }

    fn lookup(&self, token: &str) -> Option<Entry> {
        self.map.lookup(token).map(Entry::Environment)
    }

    fn parse(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
    ) -> Result<Option<ParseResult>, TexError> {
        self.parse_indexed(parser, token, token_index::hits(token))
    }

    fn parse_indexed(
        &self,
        parser: &mut TexParser<'_>,
        token: &str,
        hits: Hits,
    ) -> Result<Option<ParseResult>, TexError> {
        match self.map.lookup_indexed(token, hits) {
            Some(m) => parse_result((self.parser)(parser, &m.token, m.func, &m.args)),
            None => Ok(None),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn contains_indexed(&self, token: &str, hits: Hits) -> bool {
        self.map.contains_indexed(token, hits)
    }
    fn lookup_indexed(&self, token: &str, hits: Hits) -> Option<Entry> {
        self.map.lookup_indexed(token, hits).map(Entry::Environment)
    }
    #[cfg(test)]
    fn table(&self) -> Option<TableRef> {
        self.map.table()
    }
    fn save(&self) -> Option<Box<dyn Any>> {
        self.map.save()
    }
    fn restore(&self, saved: &dyn Any) {
        self.map.restore(saved)
    }
}
