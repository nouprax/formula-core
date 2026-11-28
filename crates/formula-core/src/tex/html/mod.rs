//! MathJax's `html` package: `\href`, `\class`, `\cssId`, `\style` and
//! `\data`. formula-core lays a formula out itself and makes no HTML: the
//! body is typeset, `\style`'s colors and border are drawn, and the
//! attributes are dropped (see the departures in
//! `docs/mathjax-architecture.md`).

pub(crate) mod configuration;
pub(crate) mod mappings;
pub(crate) mod methods;
