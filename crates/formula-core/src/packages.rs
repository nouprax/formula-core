//! MathJax's TeX extensions as packages: which package each command,
//! environment and delimiter belongs to, which packages are loaded and in
//! what order, and so which package a name is looked up in, as MathJax 4
//! looks it up.
//!
//! MathJax loads `base`, `ams`, `newcommand`, `require` and `autoload` by
//! default (its `input/tex` component; this parser has no `newcommand` and
//! `textmacros` yet). The packages listed in [`PACKAGES`] are loaded by the
//! host (`RenderOptions::packages`, MathJax's `packages`), by
//! `\require{name}`, or, for those MathJax autoloads, when one of their
//! commands is first used.
//!
//! MathJax looks a name up in its handlers in order and the first that
//! knows it has its way (checked with MathJax 4.1.3): the configured
//! packages, those later in the list first (so a configured package comes
//! before `base`); then the packages registered since, by `\require` or
//! autoload, in the order they were; then the autoload table, which
//! registers the package and looks again.

use super::{Error, physics};

/// What kind of name a package defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A command (MathJax's macro and character maps).
    Macro,
    /// An environment.
    Environment,
    /// A delimiter (after `\left`, `\big` and friends).
    Delimiter,
}

/// A package: one of MathJax's TeX extensions this parser has.
#[derive(Debug)]
pub(super) struct Package {
    pub(super) name: &'static str,
    /// The extensions it needs (MathJax's `dependencies`), registered
    /// before it.
    dependencies: &'static [&'static str],
    macros: &'static [&'static str],
    environments: &'static [&'static str],
    delimiters: &'static [&'static str],
    /// Whether MathJax 4's default configuration loads it when one of its
    /// commands is first used (its `autoload` list).
    autoload: bool,
}

impl Package {
    fn defines(&self, kind: Kind, name: &str) -> bool {
        match kind {
            Kind::Macro => self.macros.contains(&name),
            Kind::Environment => self.environments.contains(&name),
            Kind::Delimiter => self.delimiters.contains(&name),
        }
    }
}

/// The packages MathJax 4 loads by default (its `input/tex` component),
/// which `\require` loads again to no effect.
pub(super) const DEFAULT_PACKAGES: [&str; 4] = ["ams", "newcommand", "require", "autoload"];

/// The names `base` and `ams` define that a package defines too.
fn base_defines(kind: Kind, name: &str) -> bool {
    match kind {
        Kind::Macro => {
            physics::BASE_NAMES.contains(&name) || matches!(name, "shoveleft" | "shoveright")
        }
        Kind::Environment => name == "smallmatrix",
        Kind::Delimiter => false,
    }
}

/// The packages this parser has, with the names MathJax 4's extension of
/// each defines that this parser has (from their mappings: `Mappings.ts`
/// and `Configuration.ts`).
pub(super) const PACKAGES: [Package; 13] = [
    Package {
        name: "bbox",
        dependencies: &[],
        macros: &["bbox"],
        environments: &[],
        delimiters: &[],
        autoload: true,
    },
    Package {
        name: "boldsymbol",
        dependencies: &[],
        macros: &["boldsymbol"],
        environments: &[],
        delimiters: &[],
        autoload: true,
    },
    Package {
        name: "braket",
        dependencies: &[],
        macros: &[
            "bra", "ket", "braket", "set", "Bra", "Ket", "Braket", "Set", "ketbra", "Ketbra",
        ],
        environments: &[],
        delimiters: &[],
        autoload: true,
    },
    Package {
        name: "cancel",
        dependencies: &["enclose"],
        macros: &["cancel", "bcancel", "xcancel", "cancelto"],
        environments: &[],
        delimiters: &[],
        autoload: true,
    },
    Package {
        name: "centernot",
        dependencies: &[],
        macros: &["centerOver", "centernot"],
        environments: &[],
        delimiters: &[],
        autoload: false,
    },
    Package {
        name: "color",
        dependencies: &[],
        macros: &["color", "textcolor", "definecolor", "colorbox", "fcolorbox"],
        environments: &[],
        delimiters: &[],
        autoload: true,
    },
    Package {
        name: "colortbl",
        dependencies: &["color"],
        macros: &["cellcolor", "rowcolor", "columncolor"],
        environments: &[],
        delimiters: &[],
        autoload: false,
    },
    Package {
        name: "enclose",
        dependencies: &[],
        macros: &["enclose"],
        environments: &[],
        delimiters: &[],
        autoload: true,
    },
    Package {
        name: "extpfeil",
        dependencies: &["ams"],
        macros: &[
            "xtwoheadrightarrow",
            "xtwoheadleftarrow",
            "xmapsto",
            "xlongequal",
            "xtofrom",
            "Newextarrow",
        ],
        environments: &[],
        delimiters: &[],
        autoload: true,
    },
    Package {
        name: "gensymb",
        dependencies: &[],
        macros: &["ohm", "degree", "celsius", "perthousand", "micro"],
        environments: &[],
        delimiters: &[],
        autoload: false,
    },
    Package {
        name: "mathtools",
        dependencies: &["ams", "boldsymbol"],
        macros: &[
            "shoveleft",
            "shoveright",
            "xleftrightarrow",
            "xLeftarrow",
            "xRightarrow",
            "xLeftrightarrow",
            "xhookleftarrow",
            "xhookrightarrow",
            "xmapsto",
            "xrightharpoondown",
            "xleftharpoondown",
            "xrightleftharpoons",
            "xrightharpoonup",
            "xleftharpoonup",
            "xleftrightharpoons",
            "xlongrightarrow",
            "xlongleftarrow",
            "xLongrightarrow",
            "xLongleftarrow",
            "mathllap",
            "mathrlap",
            "mathclap",
            "clap",
            "textllap",
            "textrlap",
            "textclap",
            "cramped",
            "crampedllap",
            "crampedrlap",
            "crampedclap",
            "crampedsubstack",
            "mathmbox",
            "mathmakebox",
            "overbracket",
            "underbracket",
            "refeq",
            "MoveEqLeft",
            "Aboxed",
            "MakeAboxedCommand",
            "ArrowBetweenLines",
            "vdotswithin",
            "shortvdotswithin",
            "MTFlushSpaceAbove",
            "MTFlushSpaceBelow",
            "DeclarePairedDelimiter",
            "DeclarePairedDelimiterX",
            "DeclarePairedDelimiterXPP",
            "DeclarePairedDelimiters",
            "DeclarePairedDelimitersX",
            "DeclarePairedDelimitersXPP",
            // mathtools.sty's name for MathJax's \vcentercolon.
            "vcentcolon",
            "vcentercolon",
            "ordinarycolon",
            "MTThinColon",
            "coloneqq",
            "Coloneqq",
            "coloneq",
            "Coloneq",
            "eqqcolon",
            "Eqqcolon",
            "eqcolon",
            "Eqcolon",
            "colonapprox",
            "Colonapprox",
            "colonsim",
            "Colonsim",
            "dblcolon",
            "approxcolon",
            "Approxcolon",
            "simcolon",
            "Simcolon",
            "colondash",
            "Colondash",
            "dashcolon",
            "Dashcolon",
            "nuparrow",
            "ndownarrow",
            "bigtimes",
            "splitfrac",
            "splitdfrac",
            "xmathstrut",
            "prescript",
            "newtagform",
            "renewtagform",
            "usetagform",
            "adjustlimits",
            "mathtoolsset",
            "lparen",
            "rparen",
        ],
        environments: &[
            "dcases",
            "rcases",
            "drcases",
            "dcases*",
            "rcases*",
            "drcases*",
            "cases*",
            "matrix*",
            "pmatrix*",
            "bmatrix*",
            "Bmatrix*",
            "vmatrix*",
            "Vmatrix*",
            "smallmatrix*",
            "psmallmatrix",
            "psmallmatrix*",
            "bsmallmatrix",
            "bsmallmatrix*",
            "Bsmallmatrix",
            "Bsmallmatrix*",
            "vsmallmatrix",
            "vsmallmatrix*",
            "Vsmallmatrix",
            "Vsmallmatrix*",
            "crampedsubarray",
            "multlined",
            "spreadlines",
            "lgathered",
            "rgathered",
        ],
        delimiters: &["lparen", "rparen"],
        autoload: false,
    },
    Package {
        name: "physics",
        dependencies: &[],
        macros: physics::MACROS,
        environments: &[],
        delimiters: &[],
        autoload: false,
    },
    Package {
        name: "upgreek",
        dependencies: &[],
        macros: &[
            "upalpha",
            "upbeta",
            "upgamma",
            "updelta",
            "upepsilon",
            "upzeta",
            "upeta",
            "uptheta",
            "upiota",
            "upkappa",
            "uplambda",
            "upmu",
            "upnu",
            "upxi",
            "upomicron",
            "uppi",
            "uprho",
            "upsigma",
            "uptau",
            "upupsilon",
            "upphi",
            "upchi",
            "uppsi",
            "upomega",
            "upvarepsilon",
            "upvartheta",
            "upvarpi",
            "upvarrho",
            "upvarsigma",
            "upvarphi",
            "Upgamma",
            "Updelta",
            "Uptheta",
            "Uplambda",
            "Upxi",
            "Uppi",
            "Upsigma",
            "Upupsilon",
            "Upphi",
            "Uppsi",
            "Upomega",
        ],
        environments: &[],
        delimiters: &[],
        autoload: false,
    },
];

/// The package named `name`, if this parser has it.
pub(super) fn package(name: &str) -> Option<&'static Package> {
    PACKAGES.iter().find(|p| p.name == name)
}

/// The packages loaded for a document, in the order MathJax looks them up
/// in (besides `base` and `ams`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Loaded {
    /// By the host, in its order (the later first looked up).
    configured: Vec<&'static str>,
    /// Since, by `\require` or autoload, in the order they were.
    registered: Vec<&'static str>,
}

/// Where a name is looked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Provider {
    /// `base` or `ams` (or, if they don't define it either, no package:
    /// the parser's own error).
    Base,
    /// A package.
    Package(&'static str),
    /// A package that is not loaded: the name is not defined.
    Missing,
}

impl Loaded {
    /// Whether `name` is loaded (or loaded by default).
    pub(super) fn has(&self, name: &str) -> bool {
        DEFAULT_PACKAGES.contains(&name)
            || self.configured.contains(&name)
            || self.registered.contains(&name)
    }

    /// Loads the host's packages: those not known are an error.
    pub(super) fn configure(&mut self, names: &[String]) -> Result<(), Error> {
        for name in names {
            if DEFAULT_PACKAGES.contains(&name.as_str()) {
                continue;
            }
            let package =
                package(name).ok_or_else(|| Error::Options(format!("unknown package '{name}'")))?;
            for dependency in package.dependencies {
                if let Some(p) = super::packages::package(dependency) {
                    if !self.has(p.name) {
                        self.configured.push(p.name);
                    }
                }
            }
            if !self.has(package.name) {
                self.configured.push(package.name);
            }
        }
        Ok(())
    }

    /// Registers `package` and its dependencies after those loaded so far
    /// (MathJax's `\require`, and autoload).
    pub(super) fn register(&mut self, package: &'static Package) {
        if self.has(package.name) {
            return;
        }
        for dependency in package.dependencies {
            if let Some(p) = self::package(dependency) {
                self.register(p);
            }
        }
        self.registered.push(package.name);
    }

    /// Where `name` (of `kind`) is looked up, as MathJax looks it up:
    /// autoloading the package that has it, if one does and none before
    /// it in the order is loaded.
    pub(super) fn provider(&mut self, kind: Kind, name: &str) -> Provider {
        let owns = |p: &str| package(p).is_some_and(|p| p.defines(kind, name));
        if !PACKAGES.iter().any(|p| p.defines(kind, name)) {
            return Provider::Base;
        }
        if let Some(p) = self.configured.iter().rev().find(|p| owns(p)) {
            return Provider::Package(p);
        }
        if base_defines(kind, name) {
            return Provider::Base;
        }
        if let Some(p) = self.registered.iter().find(|p| owns(p)) {
            return Provider::Package(p);
        }
        // MathJax's autoload table: the package registered now, and the
        // name looked up again.
        if kind == Kind::Macro {
            if let Some(p) = PACKAGES
                .iter()
                .find(|p| p.autoload && p.defines(kind, name))
            {
                self.register(p);
                return self.provider(kind, name);
            }
        }
        Provider::Missing
    }
}
