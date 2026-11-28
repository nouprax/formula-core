//! The token maps of MathJax's `bboldx` package, generated from MathJax
//! 4.1.3 by `scripts/gen-tex-maps.mjs`; do not edit (but for `\bfbblambda`,
//! whose character MathJax mistypes).

#![allow(clippy::all, unused_imports)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use crate::tex::map_handler::MapHandler;
use crate::tex::token::{Macro, Token};
use crate::tex::token_map::*;
use crate::tex::types::Arg;

/// `bboldx`.
pub(crate) static BBOLDX: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "mathbb",
            crate::tex::bboldx::methods::choose_font as _,
            &[
                Arg::Str(Cow::Borrowed("-bboldx")),
                Arg::Str(Cow::Borrowed("-bboldx-light")),
                Arg::Str(Cow::Borrowed("-bboldx-bold")),
            ],
        ),
        (
            "mathbfbb",
            crate::tex::bboldx::methods::choose_font as _,
            &[
                Arg::Str(Cow::Borrowed("-bboldx-bold")),
                Arg::Str(Cow::Borrowed("-bboldx")),
                Arg::Str(Cow::Borrowed("-bboldx-bold")),
            ],
        ),
        (
            "imathbb",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\bbdotlessi"))],
        ),
        (
            "jmathbb",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\bbdotlessj"))],
        ),
        (
            "imathbfbb",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\bfbbdotlessi"))],
        ),
        (
            "jmathbfbb",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\bfbbdotlessj"))],
        ),
    ])
});

/// `bboldx-mathchar0miNormal`.
pub(crate) static BBOLDX_MATHCHAR0MI_NORMAL: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("bbGamma", Some("Γ"), None),
            ("bbDelta", Some("∆"), None),
            ("bbTheta", Some("Θ"), None),
            ("bbLambda", Some("Λ"), None),
            ("bbXi", Some("Ξ"), None),
            ("bbPi", Some("Π"), None),
            ("bbSigma", Some("Σ"), None),
            ("bbUpsilon", Some("Υ"), None),
            ("bbPhi", Some("Φ"), None),
            ("bbPsi", Some("Ψ"), None),
            ("bbOmega", Some("Ω"), None),
            ("bbalpha", Some("α"), None),
            ("bbbeta", Some("β"), None),
            ("bbgamma", Some("γ"), None),
            ("bbdelta", Some("δ"), None),
            ("bbepsilon", Some("ε"), None),
            ("bbzeta", Some("ζ"), None),
            ("bbeta", Some("η"), None),
            ("bbtheta", Some("θ"), None),
            ("bbiota", Some("ι"), None),
            ("bbkappa", Some("κ"), None),
            ("bblambda", Some("λ"), None),
            ("bbmu", Some("µ"), None),
            ("bbnu", Some("ν"), None),
            ("bbxi", Some("ξ"), None),
            ("bbpi", Some("π"), None),
            ("bbrho", Some("ρ"), None),
            ("bbsigma", Some("σ"), None),
            ("bbtau", Some("τ"), None),
            ("bbupsilon", Some("υ"), None),
            ("bbphi", Some("φ"), None),
            ("bbchi", Some("χ"), None),
            ("bbpsi", Some("ψ"), None),
            ("bbomega", Some("ω"), None),
            ("bbdotlessi", Some("ı"), None),
            ("bbdotlessj", Some("ȷ"), None),
        ])
    });

/// `bboldx-delimiterNormal`.
pub(crate) static BBOLDX_DELIMITER_NORMAL: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("bbLparen", Some("("), None),
            ("bbRparen", Some(")"), None),
            ("bbLbrack", Some("["), None),
            ("bbRbrack", Some("]"), None),
            ("bbLangle", Some("〈"), None),
            ("bbRangle", Some("〉"), None),
        ])
    });

/// `bboldx-mathchar0miBold`.
pub(crate) static BBOLDX_MATHCHAR0MI_BOLD: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("bfbbGamma", Some("Γ"), None),
            ("bfbbDelta", Some("∆"), None),
            ("bfbbTheta", Some("Θ"), None),
            ("bfbbLambda", Some("Λ"), None),
            ("bfbbXi", Some("Ξ"), None),
            ("bfbbPi", Some("Π"), None),
            ("bfbbSigma", Some("Σ"), None),
            ("bfbbUpsilon", Some("Υ"), None),
            ("bfbbPhi", Some("Φ"), None),
            ("bfbbPsi", Some("Ψ"), None),
            ("bfbbOmega", Some("Ω"), None),
            ("bfbbalpha", Some("α"), None),
            ("bfbbbeta", Some("β"), None),
            ("bfbbgamma", Some("γ"), None),
            ("bfbbdelta", Some("δ"), None),
            ("bfbbepsilon", Some("ε"), None),
            ("bfbbzeta", Some("ζ"), None),
            ("bfbbeta", Some("η"), None),
            ("bfbbtheta", Some("θ"), None),
            ("bfbbiota", Some("ι"), None),
            ("bfbbkappa", Some("κ"), None),
            // MathJax has "\u03BFBB" (ο then "BB"), a typo for λ (U+03BB):
            // bboldx.sty's \bfbblambda is a bold λ.
            ("bfbblambda", Some("λ"), None),
            ("bfbbmu", Some("µ"), None),
            ("bfbbnu", Some("ν"), None),
            ("bfbbxi", Some("ξ"), None),
            ("bfbbpi", Some("π"), None),
            ("bfbbrho", Some("ρ"), None),
            ("bfbbsigma", Some("σ"), None),
            ("bfbbtau", Some("τ"), None),
            ("bfbbupsilon", Some("υ"), None),
            ("bfbbphi", Some("φ"), None),
            ("bfbbchi", Some("χ"), None),
            ("bfbbpsi", Some("ψ"), None),
            ("bfbbomega", Some("ω"), None),
            ("bfbbdotlessi", Some("ı"), None),
            ("bfbbdotlessj", Some("ȷ"), None),
        ])
    });

/// `bboldx-delimiterBold`.
pub(crate) static BBOLDX_DELIMITER_BOLD: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("bfbbLparen", Some("("), None),
            ("bfbbRparen", Some(")"), None),
            ("bfbbLbrack", Some("["), None),
            ("bfbbRbrack", Some("]"), None),
            ("bfbbLangle", Some("〈"), None),
            ("bfbbRangle", Some("〉"), None),
        ])
    });

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("bboldx", Some(&*BBOLDX))));
    r.register(Rc::new(CharacterMap::new(
        "bboldx-mathchar0miNormal",
        Some(crate::tex::bboldx::methods::mathchar0mi_normal),
        Some(&*BBOLDX_MATHCHAR0MI_NORMAL),
    )));
    r.register(Rc::new(CharacterMap::new(
        "bboldx-delimiterNormal",
        Some(crate::tex::bboldx::methods::delimiter_normal),
        Some(&*BBOLDX_DELIMITER_NORMAL),
    )));
    r.register(Rc::new(CharacterMap::new(
        "bboldx-mathchar0miBold",
        Some(crate::tex::bboldx::methods::mathchar0mi_bold),
        Some(&*BBOLDX_MATHCHAR0MI_BOLD),
    )));
    r.register(Rc::new(CharacterMap::new(
        "bboldx-delimiterBold",
        Some(crate::tex::bboldx::methods::delimiter_bold),
        Some(&*BBOLDX_DELIMITER_BOLD),
    )));
}
