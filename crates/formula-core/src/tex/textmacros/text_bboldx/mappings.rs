//! The token maps of MathJax's `text-bboldx` package, generated from MathJax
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

/// `text-bboldx`.
pub(crate) static TEXT_BBOLDX: LazyLock<HashMap<&'static str, Macro>> = LazyLock::new(|| {
    macro_map(&[
        (
            "textbb",
            crate::tex::bboldx::methods::choose_text_font as _,
            &[
                Arg::Str(Cow::Borrowed("-bboldx")),
                Arg::Str(Cow::Borrowed("-bboldx-light")),
                Arg::Str(Cow::Borrowed("-bboldx-bold")),
            ],
        ),
        (
            "textbfbb",
            crate::tex::bboldx::methods::choose_text_font as _,
            &[
                Arg::Str(Cow::Borrowed("-bboldx-bold")),
                Arg::Str(Cow::Borrowed("-bboldx")),
                Arg::Str(Cow::Borrowed("-bboldx-bold")),
            ],
        ),
        (
            "itextbb",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\txtbbdotlessi"))],
        ),
        (
            "jtextbb",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\txtbbdotlessj"))],
        ),
        (
            "itextbfbb",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\txtbfbbdotlessi"))],
        ),
        (
            "jtextbfbb",
            crate::tex::base::methods::r#macro as _,
            &[Arg::Str(Cow::Borrowed("\\txtbfbbdotlessj"))],
        ),
    ])
});

/// `text-bboldx-mathchar0miNormal`.
pub(crate) static TEXT_BBOLDX_MATHCHAR0MI_NORMAL: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("txtbbGamma", Some("Γ"), None),
            ("txtbbDelta", Some("∆"), None),
            ("txtbbTheta", Some("Θ"), None),
            ("txtbbLambda", Some("Λ"), None),
            ("txtbbXi", Some("Ξ"), None),
            ("txtbbPi", Some("Π"), None),
            ("txtbbSigma", Some("Σ"), None),
            ("txtbbUpsilon", Some("Υ"), None),
            ("txtbbPhi", Some("Φ"), None),
            ("txtbbPsi", Some("Ψ"), None),
            ("txtbbOmega", Some("Ω"), None),
            ("txtbbalpha", Some("α"), None),
            ("txtbbbeta", Some("β"), None),
            ("txtbbgamma", Some("γ"), None),
            ("txtbbdelta", Some("δ"), None),
            ("txtbbepsilon", Some("ε"), None),
            ("txtbbzeta", Some("ζ"), None),
            ("txtbbeta", Some("η"), None),
            ("txtbbtheta", Some("θ"), None),
            ("txtbbiota", Some("ι"), None),
            ("txtbbkappa", Some("κ"), None),
            ("txtbblambda", Some("λ"), None),
            ("txtbbmu", Some("µ"), None),
            ("txtbbnu", Some("ν"), None),
            ("txtbbxi", Some("ξ"), None),
            ("txtbbpi", Some("π"), None),
            ("txtbbrho", Some("ρ"), None),
            ("txtbbsigma", Some("σ"), None),
            ("txtbbtau", Some("τ"), None),
            ("txtbbupsilon", Some("υ"), None),
            ("txtbbphi", Some("φ"), None),
            ("txtbbchi", Some("χ"), None),
            ("txtbbpsi", Some("ψ"), None),
            ("txtbbomega", Some("ω"), None),
            ("txtbbdotlessi", Some("ı"), None),
            ("txtbbdotlessj", Some("ȷ"), None),
        ])
    });

/// `text-bboldx-delimiterNormal`.
pub(crate) static TEXT_BBOLDX_DELIMITER_NORMAL: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("txtbbLparen", Some("("), None),
            ("txtbbRparen", Some(")"), None),
            ("txtbbLbrack", Some("["), None),
            ("txtbbRbrack", Some("]"), None),
            ("txtbbLangle", Some("〈"), None),
            ("txtbbRangle", Some("〉"), None),
        ])
    });

/// `text-bboldx-mathchar0miBold`.
pub(crate) static TEXT_BBOLDX_MATHCHAR0MI_BOLD: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("txtbfbbGamma", Some("Γ"), None),
            ("txtbfbbDelta", Some("∆"), None),
            ("txtbfbbTheta", Some("Θ"), None),
            ("txtbfbbLambda", Some("Λ"), None),
            ("txtbfbbXi", Some("Ξ"), None),
            ("txtbfbbPi", Some("Π"), None),
            ("txtbfbbSigma", Some("Σ"), None),
            ("txtbfbbUpsilon", Some("Υ"), None),
            ("txtbfbbPhi", Some("Φ"), None),
            ("txtbfbbPsi", Some("Ψ"), None),
            ("txtbfbbOmega", Some("Ω"), None),
            ("txtbfbbalpha", Some("α"), None),
            ("txtbfbbbeta", Some("β"), None),
            ("txtbfbbgamma", Some("γ"), None),
            ("txtbfbbdelta", Some("δ"), None),
            ("txtbfbbepsilon", Some("ε"), None),
            ("txtbfbbzeta", Some("ζ"), None),
            ("txtbfbbeta", Some("η"), None),
            ("txtbfbbtheta", Some("θ"), None),
            ("txtbfbbiota", Some("ι"), None),
            ("txtbfbbkappa", Some("κ"), None),
            ("txtbfbblambda", Some("λ"), None),
            ("txtbfbbmu", Some("µ"), None),
            ("txtbfbbnu", Some("ν"), None),
            ("txtbfbbxi", Some("ξ"), None),
            ("txtbfbbpi", Some("π"), None),
            ("txtbfbbrho", Some("ρ"), None),
            ("txtbfbbsigma", Some("σ"), None),
            ("txtbfbbtau", Some("τ"), None),
            ("txtbfbbupsilon", Some("υ"), None),
            ("txtbfbbphi", Some("φ"), None),
            ("txtbfbbchi", Some("χ"), None),
            ("txtbfbbpsi", Some("ψ"), None),
            ("txtbfbbomega", Some("ω"), None),
            ("txtbfbbdotlessi", Some("ı"), None),
            ("txtbfbbdotlessj", Some("ȷ"), None),
        ])
    });

/// `text-bboldx-delimiterBold`.
pub(crate) static TEXT_BBOLDX_DELIMITER_BOLD: LazyLock<HashMap<&'static str, Token>> =
    LazyLock::new(|| {
        char_map(&[
            ("txtbfbbLparen", Some("("), None),
            ("txtbfbbRparen", Some(")"), None),
            ("txtbfbbLbrack", Some("["), None),
            ("txtbfbbRbrack", Some("]"), None),
            ("txtbfbbLangle", Some("〈"), None),
            ("txtbfbbRangle", Some("〉"), None),
        ])
    });

/// Registers the package's maps.
pub(crate) fn register(r: &mut MapHandler) {
    r.register(Rc::new(CommandMap::new("text-bboldx", Some(&*TEXT_BBOLDX))));
    r.register(Rc::new(CharacterMap::new(
        "text-bboldx-mathchar0miNormal",
        Some(crate::tex::bboldx::methods::mathchar0mi_normal),
        Some(&*TEXT_BBOLDX_MATHCHAR0MI_NORMAL),
    )));
    r.register(Rc::new(CharacterMap::new(
        "text-bboldx-delimiterNormal",
        Some(crate::tex::bboldx::methods::delimiter_normal),
        Some(&*TEXT_BBOLDX_DELIMITER_NORMAL),
    )));
    r.register(Rc::new(CharacterMap::new(
        "text-bboldx-mathchar0miBold",
        Some(crate::tex::bboldx::methods::mathchar0mi_bold),
        Some(&*TEXT_BBOLDX_MATHCHAR0MI_BOLD),
    )));
    r.register(Rc::new(CharacterMap::new(
        "text-bboldx-delimiterBold",
        Some(crate::tex::bboldx::methods::delimiter_bold),
        Some(&*TEXT_BBOLDX_DELIMITER_BOLD),
    )));
}
