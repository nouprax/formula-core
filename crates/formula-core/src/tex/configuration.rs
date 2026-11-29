//! MathJax's `Configuration.ts`: what a package configures, the registry
//! of packages, and the configuration the parser is built from.

use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::Node;

use super::map_handler::{FallbackConfig, MapHandler, SubHandlers};
use super::options::{OptionList, default_options};
use super::parse_options::ParseOptions;
use super::prioritized_list::{DEFAULT_PRIORITY, PrioritizedList};
use super::stack_item_factory::ItemConstructor;
use super::tags::TagsConstructor;
use super::types::HandlerType;

/// A pre-filter: changes the TeX string before it is parsed.
pub(crate) type PreFilter = fn(&mut String, &ParseOptions);
/// A post-filter: changes the AST after it is parsed.
pub(crate) type PostFilter = fn(&mut Node, &ParseOptions);
/// `InitMethod`.
pub(crate) type InitMethod = fn(&mut ParserConfiguration);
/// `ConfigMethod`: run once the parse options exist. MathJax gives it the
/// configuration and the jax; the parse options give both here.
pub(crate) type ConfigMethod = fn(&ParseOptions);
/// A node creator of `NODES` for the node factory's `error` kind (the one
/// kind a package gives one for, noerrors'): the node a formula that has
/// an error shows, from the error's message, its id and the formula.
pub(crate) type ErrorNodeMethod = fn(message: &str, id: &str, expr: &str) -> Node;

/// `Configuration`: a package (`Configuration.create(name, {...})`).
///
/// MathJax's packages make their token maps when their modules load, and
/// name them in `handler`; here `maps` makes them, into the registry of
/// the configuration that loads the package.
pub(crate) struct Configuration {
    pub name: &'static str,
    pub handler: &'static [(HandlerType, &'static [&'static str])],
    pub fallback: FallbackConfig,
    pub items: &'static [(&'static str, ItemConstructor)],
    pub tags: &'static [(&'static str, TagsConstructor)],
    /// `nodes`: node creators by kind (`error` only).
    pub nodes: &'static [(&'static str, ErrorNodeMethod)],
    /// `options`: the package's defaults, built once.
    pub options: fn() -> &'static OptionList,
    pub maps: fn(&mut MapHandler),
    pub preprocessors: &'static [(PreFilter, Option<i32>)],
    pub postprocessors: &'static [(PostFilter, Option<i32>)],
    pub init: Option<(InitMethod, Option<i32>)>,
    pub config: Option<(ConfigMethod, Option<i32>)>,
    pub priority: Option<i32>,
    /// `parser`: the parser the package is for (`'tex'`, or textmacros's
    /// `'text'`).
    pub parser: &'static str,
    /// The packages this one's definitions use, configured before it
    /// wherever it is (not MathJax's: physics, which physics.sty's
    /// `\RequirePackage{amsmath}` gives `\operatorname` and `\boldsymbol`).
    pub requires: &'static [&'static str],
}

impl Configuration {
    /// A package with nothing configured, to fill in with `..`.
    pub(crate) const EMPTY: Configuration = Configuration {
        name: "",
        handler: &[],
        fallback: &[],
        items: &[],
        tags: &[],
        nodes: &[],
        options: || {
            static NONE: OptionList = OptionList::new();
            &NONE
        },
        maps: |_| {},
        preprocessors: &[],
        postprocessors: &[],
        init: None,
        config: None,
        priority: None,
        parser: "tex",
        requires: &[],
    };

    /// `priority`: the package's, or the default.
    pub(crate) fn priority(&self) -> i32 {
        self.priority.unwrap_or(DEFAULT_PRIORITY)
    }

    /// The priority a processor gets: its own, or the package's
    /// (`makeProcessor`).
    fn processor_priority(&self, own: Option<i32>) -> i32 {
        own.unwrap_or_else(|| self.priority())
    }
}

/// `ConfigurationHandler`: the packages there are, by name.
pub(crate) mod configuration_handler {
    use super::Configuration;

    /// `ConfigurationHandler.get`. (In the tests, also the testsuite's own
    /// `retry` package.)
    pub(crate) fn get(name: &str) -> Option<&'static Configuration> {
        let found = crate::tex::packages::ALL
            .iter()
            .copied()
            .find(|c| c.name == name);
        #[cfg(test)]
        let found = found.or_else(|| {
            (name == crate::tex::retry::CONFIGURATION.name)
                .then_some(&crate::tex::retry::CONFIGURATION)
        });
        found
    }
}

/// `ParserConfiguration`: the packages loaded, merged.
#[derive(Clone)]
pub(crate) struct ParserConfiguration {
    init_method: PrioritizedList<InitMethod>,
    config_method: PrioritizedList<ConfigMethod>,
    pub configurations: PrioritizedList<&'static Configuration>,
    parsers: Vec<&'static str>,
    /// The token maps the loaded packages made.
    pub registry: Rc<MapHandler>,
    pub handlers: Rc<SubHandlers>,
    pub items: HashMap<&'static str, ItemConstructor>,
    pub tags: HashMap<&'static str, TagsConstructor>,
    /// `nodes`, which MathJax's TeX jax gives its node factory
    /// (`setCreator`).
    pub nodes: HashMap<&'static str, ErrorNodeMethod>,
    pub options: OptionList,
    pub preprocessors: PrioritizedList<PreFilter>,
    pub postprocessors: PrioritizedList<PostFilter>,
}

impl ParserConfiguration {
    /// `new ParserConfiguration(packages, parsers)`: the packages are added
    /// last first, then merged in order of priority. A package not known
    /// is left out (MathJax warns "Package '<name>' not found. Omitted.").
    pub(crate) fn new(
        packages: &[(&str, Option<i32>)],
        parsers: &[&'static str],
    ) -> Result<Self, String> {
        let mut config = ParserConfiguration {
            init_method: PrioritizedList::default(),
            config_method: PrioritizedList::default(),
            configurations: PrioritizedList::default(),
            parsers: parsers.to_vec(),
            registry: Rc::new(MapHandler::default()),
            handlers: Rc::new(SubHandlers::default()),
            items: HashMap::new(),
            tags: HashMap::new(),
            nodes: HashMap::new(),
            options: OptionList::new(),
            preprocessors: PrioritizedList::default(),
            postprocessors: PrioritizedList::default(),
        };
        for &(name, priority) in packages.iter().rev() {
            config.add_package(name, priority)?;
        }
        let configured: Vec<_> = config
            .configurations
            .iter_with_priority()
            .map(|(c, p)| (*c, p))
            .collect();
        for (conf, priority) in configured {
            config.append(conf, Some(priority));
        }
        Ok(config)
    }

    /// `init`.
    pub(crate) fn init(&mut self) {
        let methods: Vec<_> = self.init_method.iter().copied().collect();
        for method in methods {
            method(self);
        }
    }

    /// The config methods, in order (`configMethod`).
    pub(crate) fn config_methods(&self) -> Vec<ConfigMethod> {
        self.config_method.iter().copied().collect()
    }

    /// `addPackage`.
    pub(crate) fn add_package(&mut self, name: &str, priority: Option<i32>) -> Result<(), String> {
        if let Some(conf) = self.get_package(name)? {
            self.configurations
                .add(conf, priority.unwrap_or_else(|| conf.priority()));
        }
        Ok(())
    }

    /// `getPackage`.
    pub(crate) fn get_package(&self, name: &str) -> Result<Option<&'static Configuration>, String> {
        let conf = configuration_handler::get(name);
        if let Some(conf) = conf
            && !self.parsers.contains(&conf.parser)
        {
            return Err(format!("Package '{name}' doesn't target the proper parser"));
        }
        Ok(conf)
    }

    /// `append`: merges a package's handlers, items, tags, options and
    /// methods.
    pub(crate) fn append(&mut self, conf: &'static Configuration, priority: Option<i32>) {
        let priority = priority
            .filter(|p| *p != 0)
            .unwrap_or_else(|| conf.priority());
        if let Some((init, p)) = conf.init {
            self.init_method.add(init, conf.processor_priority(p));
        }
        if let Some((config, p)) = conf.config {
            self.config_method.add(config, conf.processor_priority(p));
        }
        (conf.maps)(Rc::make_mut(&mut self.registry));
        Rc::make_mut(&mut self.handlers).add(&self.registry, conf.handler, conf.fallback, priority);
        self.items.extend(conf.items.iter().copied());
        self.tags.extend(conf.tags.iter().copied());
        self.nodes.extend(conf.nodes.iter().copied());
        default_options(&mut self.options, &[(conf.options)()]);
    }

    /// `addFilters`.
    pub(crate) fn add_filters(&mut self, conf: &'static Configuration) {
        for &(pre, p) in conf.preprocessors {
            self.preprocessors.add(pre, conf.processor_priority(p));
        }
        for &(post, p) in conf.postprocessors {
            self.postprocessors.add(post, conf.processor_priority(p));
        }
    }
}
