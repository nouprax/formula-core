//! The token maps of MathJax's `upgreek` package, generated from MathJax
//! 4.1.3 by `scripts/gen-tex-maps.mjs`; do not edit.

#![allow(clippy::all, unused_imports)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use crate::tex::map_handler::MapHandler;
use crate::tex::token::{Macro, Token};
use crate::tex::token_map::*;
use crate::tex::types::Arg;

/// `upgreek`.
pub(crate) static UPGREEK: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {
    char_map(&[
        ("upalpha", Some("α"), None),
        ("upbeta", Some("β"), None),
        ("upgamma", Some("γ"), None),
        ("updelta", Some("δ"), None),
        ("upepsilon", Some("ϵ"), None),
        ("upzeta", Some("ζ"), None),
        ("upeta", Some("η"), None),
        ("uptheta", Some("θ"), None),
        ("upiota", Some("ι"), None),
        ("upkappa", Some("κ"), None),
        ("uplambda", Some("λ"), None),
        ("upmu", Some("μ"), None),
        ("upnu", Some("ν"), None),
        ("upxi", Some("ξ"), None),
        ("upomicron", Some("ο"), None),
        ("uppi", Some("π"), None),
        ("uprho", Some("ρ"), None),
        ("upsigma", Some("σ"), None),
        ("uptau", Some("τ"), None),
        ("upupsilon", Some("υ"), None),
        ("upphi", Some("ϕ"), None),
        ("upchi", Some("χ"), None),
        ("uppsi", Some("ψ"), None),
        ("upomega", Some("ω"), None),
        ("upvarepsilon", Some("ε"), None),
        ("upvartheta", Some("ϑ"), None),
        ("upvarpi", Some("ϖ"), None),
        ("upvarrho", Some("ϱ"), None),
        ("upvarsigma", Some("ς"), None),
        ("upvarphi", Some("φ"), None),
        ("Upgamma", Some("Γ"), None),
        ("Updelta", Some("Δ"), None),
        ("Uptheta", Some("Θ"), None),
        ("Uplambda", Some("Λ"), None),
        ("Upxi", Some("Ξ"), None),
        ("Uppi", Some("Π"), None),
        ("Upsigma", Some("Σ"), None),
        ("Upupsilon", Some("Υ"), None),
        ("Upphi", Some("Φ"), None),
        ("Uppsi", Some("Ψ"), None),
        ("Upomega", Some("Ω"), None),
    ])
});

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CharacterMap::new(
        "upgreek",
        Some(crate::tex::upgreek::configuration::mathchar0mi_normal),
        Some(&*UPGREEK),
    )));
}
