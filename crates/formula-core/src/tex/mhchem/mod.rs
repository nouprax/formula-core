//! MathJax's `mhchem` package: mhchem's `\ce` and `\pu`, which
//! mhchemParser (4.2.1, translated in `parser`, `machines` and `texify`)
//! writes as TeX, and the arrows and bonds of MathJax's mhchem font.

pub(crate) mod configuration;
pub(crate) mod machines;
pub(crate) mod mappings;
pub(crate) mod parser;
pub(crate) mod regexp;
#[cfg(test)]
mod regexp_tree;
pub(crate) mod regexps;
#[cfg(test)]
mod tests;
pub(crate) mod texify;
