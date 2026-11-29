//! MathJax's `TokenMap.ts`: the maps from a token (a character, a control
//! sequence's name, an environment's name) to what parses it.
//!
//! MathJax builds each map from a table when its package's module is
//! loaded, and some packages change maps later (newcommand adds to its own,
//! autoload removes what it has loaded, configmacros and mathtools add).
//! Here a map's table is built once into a shared, read-only [`Table`]
//! (the `base`), and each configuration's copy of the map keeps its own
//! additions and removals over it.

use std::any::Any;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use super::stack_item::StackItem;
use super::tex_error::TexError;
use super::tex_parser::TexParser;
use super::token::{Attributes, Macro, Token};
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

/// A map's shared table, from its tokens to their entries.
///
/// Its keys are the program's own, so it is hashed with [`TableHasher`]
/// (a hash keyed at random, as `HashMap`'s is, guards a map that takes
/// keys from its input; this one takes none), which is several times
/// faster on names as short as a command's.
pub(crate) type Table<K> = HashMap<&'static str, K, BuildHasherDefault<TableHasher>>;

/// The hash of a [`Table`]: rustc's `FxHasher`, a word at a time.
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
    pattern: fn(&str) -> bool,
}

impl RegExpMap {
    pub(crate) fn new(
        name: impl Into<Cow<'static, str>>,
        parser: StrMethod,
        pattern: fn(&str) -> bool,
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
        (self.pattern)(token)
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

/// `AbstractParseMap`'s storage: a shared table and this map's own
/// additions (`Some`) and removals (`None`).
pub(crate) struct ParseMap<K: 'static> {
    base: Option<&'static Table<K>>,
    local: RefCell<HashMap<String, Option<K>>>,
}

impl<K: Clone + 'static> ParseMap<K> {
    pub(crate) fn new(base: Option<&'static Table<K>>) -> Self {
        ParseMap {
            base,
            local: RefCell::new(HashMap::new()),
        }
    }

    pub(crate) fn lookup(&self, token: &str) -> Option<K> {
        if let Some(local) = self.local.borrow().get(token) {
            return local.clone();
        }
        self.base.and_then(|b| b.get(token)).cloned()
    }

    pub(crate) fn contains(&self, token: &str) -> bool {
        if let Some(local) = self.local.borrow().get(token) {
            return local.is_some();
        }
        self.base.is_some_and(|b| b.contains_key(token))
    }

    pub(crate) fn add(&self, token: impl Into<String>, object: K) {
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
        if let Some(local) = saved.downcast_ref::<HashMap<String, Option<K>>>() {
            *self.local.borrow_mut() = local.clone();
        }
    }
}

/// The table of a [`CharacterMap`]: name, character (`None` for a name that
/// stands for nothing), attributes.
pub(crate) type CharTable = &'static [(&'static str, Option<&'static str>, Option<Attributes>)];

/// Builds a character table's shared map.
pub(crate) fn char_map(table: CharTable) -> Table<Token> {
    table
        .iter()
        .map(|&(name, char, attrs)| (name, Token::new(name, char.map(Cow::Borrowed), attrs)))
        .collect()
}

/// The table of a [`MacroMap`] or [`EnvironmentMap`]: name, method,
/// arguments.
pub(crate) type MacroTable<F> = &'static [(&'static str, F, &'static [Arg])];

/// Builds a macro table's shared map.
pub(crate) fn macro_map<F: Copy>(table: MacroTable<F>) -> Table<Macro<F>> {
    table
        .iter()
        .map(|&(name, func, args)| (name, Macro::new(name, func, args)))
        .collect()
}

/// `CharacterMap`: tokens that stand for characters, parsed by one method.
pub(crate) struct CharacterMap {
    name: Cow<'static, str>,
    parser: Option<CharMethod>,
    pub map: ParseMap<Token>,
}

impl CharacterMap {
    pub(crate) fn new(
        name: impl Into<Cow<'static, str>>,
        parser: Option<CharMethod>,
        base: Option<&'static Table<Token>>,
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
        match (self.parser, self.map.lookup(token)) {
            (Some(method), Some(mapped)) => parse_result(method(parser, &mapped)),
            _ => Ok(None),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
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
    pub map: ParseMap<Macro>,
}

impl MacroMap {
    pub(crate) fn new(
        name: impl Into<Cow<'static, str>>,
        base: Option<&'static Table<Macro>>,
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
        match self.map.lookup(token) {
            Some(m) => parse_result((m.func)(parser, &m.token, &m.args)),
            None => Ok(None),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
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
        base: Option<&'static Table<Macro>>,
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
        let Some(m) = self.0.map.lookup(token) else {
            return Ok(None);
        };
        let cs = format!("\\{token}");
        let save = std::mem::replace(&mut parser.current_cs, cs.clone());
        let result = (m.func)(parser, &format!("\\{}", m.token), &m.args);
        parser.current_cs = save;
        parse_result(result)
    }

    fn as_any(&self) -> &dyn Any {
        self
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
    pub map: ParseMap<EnvMacro>,
}

impl EnvironmentMap {
    pub(crate) fn new(
        name: impl Into<Cow<'static, str>>,
        parser: EnvParser,
        base: Option<&'static Table<EnvMacro>>,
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
        match self.map.lookup(token) {
            Some(m) => parse_result((self.parser)(parser, &m.token, m.func, &m.args)),
            None => Ok(None),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
    fn save(&self) -> Option<Box<dyn Any>> {
        self.map.save()
    }
    fn restore(&self, saved: &dyn Any) {
        self.map.restore(saved)
    }
}
