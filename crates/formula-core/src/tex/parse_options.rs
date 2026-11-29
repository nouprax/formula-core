//! MathJax's `ParseOptions.ts`: what all the parsers of a formula share.

use std::any::Any;
use std::cell::{Cell, Ref, RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;

use super::column_parser::ColumnParser;
use super::configuration::ParserConfiguration;
use super::map_handler::SubHandlers;
use super::options::{OptionList, default_options, user_options};
use super::stack_item_factory::{ItemConstructor, StackItemFactory};
use super::tags::{Tags, TagsConstructor, TagsFactory};
use super::token_map::version;

/// `ParseOptions`.
///
/// MathJax's TeX input jax keeps its `ParserConfiguration` and its
/// `ParseOptions` side by side, and they share the handlers; here the parse
/// options own the configuration, and its handlers are theirs.
/// The levels of nesting a parser of an argument counts for besides its
/// items (the bound on nesting is on the formula's depth, which an
/// argument parsed apart adds to as much as a group and its atom do).
const PARSER_LEVELS: usize = 2;

/// A package's data, and how it is copied.
pub(crate) struct PackageData {
    pub value: Box<dyn Any>,
    copy: fn(&dyn Any) -> Box<dyn Any>,
}

impl PackageData {
    pub(crate) fn new<T: Any + Clone>(value: T) -> Self {
        PackageData {
            value: Box::new(value),
            copy: |v| Box::new(v.downcast_ref::<T>().expect("its own type").clone()),
        }
    }
}

impl Clone for PackageData {
    fn clone(&self) -> Self {
        PackageData {
            value: (self.copy)(self.value.as_ref()),
            copy: self.copy,
        }
    }
}

/// [`ParseOptions::snapshot`]'s.
pub(crate) struct Snapshot {
    /// The maps looked in and the registry, which begingroup's groups
    /// change (each group adds maps of its own).
    registry: Rc<super::map_handler::MapHandler>,
    handlers: Rc<SubHandlers>,
    definitions: super::map_handler::SavedDefinitions,
    data: HashMap<String, PackageData>,
    options: OptionList,
    /// The column types `\newcolumntype` defined.
    columns: HashMap<char, super::column_parser::MacroColumn>,
}

pub(crate) struct ParseOptions {
    configuration: RefCell<ParserConfiguration>,
    options: RefCell<OptionList>,
    /// The versions of `configuration` and `options` (see
    /// [`super::token_map::version`]): new at each borrow to change them.
    configuration_version: Cell<u64>,
    options_version: Cell<u64>,
    item_factory: RefCell<StackItemFactory>,
    tags_factory: RefCell<TagsFactory>,
    tags: RefCell<Box<dyn Tags>>,
    /// `packageData`: what packages keep, by package.
    pub package_data: RefCell<HashMap<String, PackageData>>,
    /// What packages keep while a formula is parsed, by package, which
    /// [`ParseOptions::clear`] drops (state its parsers share).
    formula_data: RefCell<HashMap<String, Box<dyn Any>>>,
    /// textmacros' handlers for text (its `TextParser`'s configuration;
    /// MathJax's has parse options of its own, which share these' options
    /// and package data).
    text_handlers: RefCell<Option<Rc<SubHandlers>>>,
    /// The parse options themselves, once shared (what a `\ref` keeps, to
    /// parse its tag when it is laid out).
    this: RefCell<std::rc::Weak<ParseOptions>>,
    pub column_parser: ColumnParser,
    /// The number of parsers running (MathJax's `parsers` list).
    parsers: Cell<usize>,
    /// `error`.
    pub error: Cell<bool>,
    /// The items on the stacks of the parsers running: how deep the
    /// formula nests so far (see [`MAX_DEPTH`]).
    pub levels: Cell<usize>,
    /// The macros and environments expanded so far in the formula, by all
    /// its parsers (MathJax's `macroCount`, which each parser keeps).
    pub macros: Cell<usize>,
    /// The length of the formula being parsed, in bytes: what bounds the
    /// TeX mhchem writes for it (`mhchem::configuration::limit`).
    pub length: Cell<usize>,
}

/// How deep a formula may nest, in items on the stacks of its parsers: an
/// error beyond it, not a stack overflow (MathJax has no bound; its
/// browser's stack is its bound).
pub(crate) const MAX_DEPTH: usize = 800;

impl ParseOptions {
    /// `new ParseOptions(configuration, options)`: the options are the
    /// given ones over the packages' defaults. The tags are set once the
    /// packages are configured ([`ParseOptions::set_tags`]).
    pub(crate) fn new(configuration: ParserConfiguration, defaults: &[&OptionList]) -> Self {
        let mut options = OptionList::new();
        default_options(&mut options, defaults);
        default_options(&mut options, &[&configuration.options]);
        ParseOptions {
            item_factory: RefCell::new(StackItemFactory::new(&configuration.items)),
            tags_factory: RefCell::new(TagsFactory::new(&configuration.tags)),
            configuration: RefCell::new(configuration),
            options: RefCell::new(options),
            configuration_version: Cell::new(version()),
            options_version: Cell::new(version()),
            tags: RefCell::new(TagsFactory::none()),
            package_data: RefCell::new(HashMap::new()),
            formula_data: RefCell::new(HashMap::new()),
            text_handlers: RefCell::new(None),
            this: RefCell::new(std::rc::Weak::new()),
            column_parser: ColumnParser::default(),
            parsers: Cell::new(0),
            error: Cell::new(false),
            levels: Cell::new(0),
            macros: Cell::new(0),
            length: Cell::new(0),
        }
    }

    /// `configuration.config(jax)`: runs the packages' config methods and
    /// adds their filters.
    pub(crate) fn config(&self) {
        let methods = self.configuration().config_methods();
        for method in methods {
            method(self);
        }
        let configured: Vec<_> = self
            .configuration()
            .configurations
            .iter()
            .copied()
            .collect();
        for conf in configured {
            self.configuration_mut().add_filters(conf);
        }
    }

    /// `TeX.tags`: the tags the `tags` option names.
    pub(crate) fn set_tags(&self) -> Result<(), String> {
        let tags = self.tags_factory.borrow().create(&self.options())?;
        *self.tags.borrow_mut() = tags;
        Ok(())
    }

    pub(crate) fn configuration(&self) -> Ref<'_, ParserConfiguration> {
        self.configuration.borrow()
    }

    pub(crate) fn configuration_mut(&self) -> RefMut<'_, ParserConfiguration> {
        self.configuration_version.set(version());
        self.configuration.borrow_mut()
    }

    /// `handlers`: a snapshot, so that a handler can change them (as
    /// `\require` does) while a token is being parsed.
    pub(crate) fn handlers(&self) -> Rc<SubHandlers> {
        Rc::clone(&self.configuration.borrow().handlers)
    }

    /// Shares the parse options, which [`ParseOptions::shared`] gives then.
    pub(crate) fn share(self) -> Rc<ParseOptions> {
        let rc = Rc::new(self);
        *rc.this.borrow_mut() = Rc::downgrade(&rc);
        rc
    }

    /// The parse options, if they are shared.
    pub(crate) fn shared(&self) -> Option<Rc<ParseOptions>> {
        self.this.borrow().upgrade()
    }

    /// textmacros' handlers for text, if it is loaded.
    pub(crate) fn text_handlers(&self) -> Option<Rc<SubHandlers>> {
        self.text_handlers.borrow().clone()
    }

    /// Sets textmacros' handlers for text.
    pub(crate) fn set_text_handlers(&self, handlers: Rc<SubHandlers>) {
        *self.text_handlers.borrow_mut() = Some(handlers);
    }

    /// `options`.
    pub(crate) fn options(&self) -> Ref<'_, OptionList> {
        self.options.borrow()
    }

    pub(crate) fn options_mut(&self) -> RefMut<'_, OptionList> {
        self.options_version.set(version());
        self.options.borrow_mut()
    }

    /// `itemFactory`.
    pub(crate) fn item_factory(&self) -> Ref<'_, StackItemFactory> {
        self.item_factory.borrow()
    }

    /// `itemFactory.setNodeClass` for each of a package's items.
    pub(crate) fn set_item_classes(&self, items: &[(&'static str, ItemConstructor)]) {
        let mut factory = self.item_factory.borrow_mut();
        for &(kind, constructor) in items {
            factory.set_node_class(kind, constructor);
        }
    }

    /// `tags`.
    pub(crate) fn tags(&self) -> RefMut<'_, Box<dyn Tags>> {
        self.tags.borrow_mut()
    }

    /// `TagsFactory.addTags`.
    pub(crate) fn add_tags(&self, tags: &[(&'static str, TagsConstructor)]) {
        self.tags_factory.borrow_mut().add_tags(tags);
    }

    /// `pushParser`.
    /// A parser of text (textmacros') makes text, not nested nodes, and
    /// counts only for its items.
    pub(crate) fn push_parser(&self, text: bool) {
        self.parsers.set(self.parsers.get() + 1);
        self.levels
            .set(self.levels.get() + self.parser_levels(text));
    }

    /// Whether a new parser (with its start item) would nest the formula
    /// deeper than [`MAX_DEPTH`]: an argument parsed apart, as a macro
    /// that calls itself in one does, is checked before it starts.
    pub(crate) fn parser_too_deep(&self, text: bool) -> bool {
        let extra = if text || self.parsers.get() == 0 {
            0
        } else {
            PARSER_LEVELS
        };
        self.levels.get() + 1 + extra > MAX_DEPTH
    }

    /// `popParser`.
    pub(crate) fn pop_parser(&self, text: bool) {
        self.levels
            .set(self.levels.get().saturating_sub(self.parser_levels(text)));
        self.parsers.set(self.parsers.get().saturating_sub(1));
    }

    /// The levels the latest parser counts for besides its items: none
    /// for the formula's own parser or a parser of text.
    fn parser_levels(&self, text: bool) -> usize {
        if text || self.parsers.get() <= 1 {
            0
        } else {
            PARSER_LEVELS
        }
    }

    /// `clear`: ready for the next formula.
    pub(crate) fn clear(&self) {
        self.parsers.set(0);
        self.error.set(false);
        self.levels.set(0);
        self.macros.set(0);
        self.tags.borrow_mut().reset_tag();
        self.formula_data.borrow_mut().clear();
    }

    /// `ParserConfiguration.add` (as `\require` calls it): loads a package
    /// into the configuration in use, with the user's options for it.
    pub(crate) fn add_package(&self, name: &str, user: &OptionList) -> Result<(), String> {
        let conf = {
            let mut configuration = self.configuration_mut();
            let Some(conf) = configuration.get_package(name)? else {
                return Ok(());
            };
            configuration.append(conf, None);
            configuration.configurations.add(conf, conf.priority());
            configuration.init();
            conf
        };
        self.set_item_classes(conf.items);
        self.add_tags(conf.tags);
        {
            let mut options = self.options_mut();
            default_options(&mut options, &[&(conf.options)()]);
            user_options(&mut options, &[user])?;
        }
        self.configuration_mut().add_filters(conf);
        if let Some((config, _)) = conf.config {
            config(self);
        }
        Ok(())
    }

    /// The data `name` keeps for the formula being parsed, made with
    /// `make` the first time in it.
    pub(crate) fn formula_data<T: Any, R>(
        &self,
        name: &str,
        make: impl FnOnce() -> T,
        f: impl FnOnce(&mut T) -> R,
    ) -> R {
        let mut data = self.formula_data.borrow_mut();
        let entry = data
            .entry(name.to_string())
            .or_insert_with(|| Box::new(make()));
        f(entry
            .downcast_mut::<T>()
            .expect("formula data of the package's own type"))
    }

    /// The package data `name` keeps, made with `make` the first time.
    pub(crate) fn package_data<T: Any + Clone, R>(
        &self,
        name: &str,
        make: impl FnOnce() -> T,
        f: impl FnOnce(&mut T) -> R,
    ) -> R {
        let mut data = self.package_data.borrow_mut();
        let entry = data
            .entry(name.to_string())
            .or_insert_with(|| PackageData::new(make()));
        f(entry
            .value
            .downcast_mut::<T>()
            .expect("package data of the package's own type"))
    }

    /// What the formulas so far defined: the maps looked in (with
    /// begingroup's groups open here) and their definitions, the packages'
    /// data and the options (`\mathtoolsset`'s).
    pub(crate) fn snapshot(&self) -> Snapshot {
        let handlers = self.handlers();
        Snapshot {
            registry: Rc::clone(&self.configuration().registry),
            definitions: handlers.save(),
            handlers,
            data: self
                .package_data
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            options: self.options().clone(),
            columns: self.column_parser.defined.borrow().clone(),
        }
    }

    /// Puts back what [`ParseOptions::snapshot`] took.
    pub(crate) fn restore(&self, snapshot: &Snapshot) {
        {
            let mut configuration = self.configuration_mut();
            configuration.registry = Rc::clone(&snapshot.registry);
            configuration.handlers = Rc::clone(&snapshot.handlers);
        }
        snapshot.definitions.restore();
        *self.package_data.borrow_mut() = snapshot
            .data
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        *self.options_mut() = snapshot.options.clone();
        *self.column_parser.defined.borrow_mut() = snapshot.columns.clone();
    }

    /// Everything a formula can change, as it is now: what
    /// [`ParseOptions::reset`] puts back, so that the parse options can
    /// parse formula after formula, each as new parse options would.
    pub(crate) fn pristine(&self) -> Pristine {
        let text_handlers = self.text_handlers();
        Pristine {
            configuration: (
                self.configuration_version.get(),
                self.configuration().clone(),
            ),
            options: (self.options_version.get(), self.options().clone()),
            definitions: self.handlers().save(),
            text_definitions: text_handlers.as_ref().map(|h| h.save()),
            text_handlers,
            data: self
                .package_data
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            columns: self.column_parser.defined.borrow().clone(),
            item_factory: self.item_factory.borrow().clone(),
            tags_factory: self.tags_factory.borrow().clone(),
        }
    }

    /// Puts back what [`ParseOptions::pristine`] took (what did not change
    /// is left as it is), and makes new tags.
    pub(crate) fn reset(&self, pristine: &Pristine) -> Result<(), String> {
        let (version, configuration) = &pristine.configuration;
        if self.configuration_version.get() != *version {
            // `\require` (and begingroup) change the configuration, and
            // `\require` the factories.
            *self.configuration.borrow_mut() = configuration.clone();
            self.configuration_version.set(*version);
            *self.item_factory.borrow_mut() = pristine.item_factory.clone();
            *self.tags_factory.borrow_mut() = pristine.tags_factory.clone();
        }
        let (version, options) = &pristine.options;
        if self.options_version.get() != *version {
            *self.options.borrow_mut() = options.clone();
            self.options_version.set(*version);
        }
        pristine.definitions.restore();
        let same_text = match (&*self.text_handlers.borrow(), &pristine.text_handlers) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same_text {
            *self.text_handlers.borrow_mut() = pristine.text_handlers.clone();
        }
        if let Some(definitions) = &pristine.text_definitions {
            definitions.restore();
        }
        *self.package_data.borrow_mut() = pristine
            .data
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        *self.column_parser.defined.borrow_mut() = pristine.columns.clone();
        self.set_tags()
    }
}

/// [`ParseOptions::pristine`]'s.
pub(crate) struct Pristine {
    configuration: (u64, ParserConfiguration),
    options: (u64, OptionList),
    /// The definitions in the maps looked in (through the configuration's
    /// handlers, or textmacros' for text).
    definitions: super::map_handler::SavedDefinitions,
    text_definitions: Option<super::map_handler::SavedDefinitions>,
    text_handlers: Option<Rc<SubHandlers>>,
    data: HashMap<String, PackageData>,
    columns: HashMap<char, super::column_parser::MacroColumn>,
    item_factory: StackItemFactory,
    tags_factory: TagsFactory,
}
