//! Character and control-sequence tables.

use crate::ast::AtomClass::{self, *};
use crate::ast::Limits;

/// Maps a letter to its Mathematical Italic codepoint, as TeX sets variables
/// in italic (Latin letters and lowercase Greek). Other characters are
/// returned unchanged.
pub fn math_italic(c: char) -> char {
    let offset = |base: u32, first: char| char::from_u32(base + (c as u32 - first as u32));
    let mapped = match c {
        'h' => Some('\u{210E}'), // PLANCK CONSTANT occupies the italic h slot.
        'a'..='z' => offset(0x1D44E, 'a'),
        'A'..='Z' => offset(0x1D434, 'A'),
        'α'..='ω' => offset(0x1D6FC, 'α'),
        'ϵ' => Some('\u{1D716}'),
        'ϑ' => Some('\u{1D717}'),
        'ϕ' => Some('\u{1D719}'),
        'ϱ' => Some('\u{1D71A}'),
        'ϖ' => Some('\u{1D71B}'),
        _ => None,
    };
    mapped.unwrap_or(c)
}

/// Inverse of [`math_italic`] for Latin letters (used by the test font).
pub fn upright(c: char) -> char {
    let back = |base: u32, first: char| char::from_u32(first as u32 + (c as u32 - base));
    match c as u32 {
        0x210E => 'h',
        0x1D44E..=0x1D467 => back(0x1D44E, 'a').unwrap_or(c),
        0x1D434..=0x1D44D => back(0x1D434, 'A').unwrap_or(c),
        _ => c,
    }
}

/// Classifies a literal input character, mapping ASCII operators to their
/// proper math codepoints (e.g. `-` → U+2212 MINUS SIGN) and letters to
/// math italic.
pub fn classify_char(c: char) -> (char, AtomClass) {
    match c {
        '-' => ('\u{2212}', Bin),
        '*' => ('\u{2217}', Bin),
        '+' => ('+', Bin),
        '=' | '<' | '>' | ':' => (c, Rel),
        '(' | '[' => (c, Open),
        ')' | ']' => (c, Close),
        ',' | ';' => (c, Punct),
        _ => (math_italic(c), Ord),
    }
}

/// Explicit spacing commands, in em.
pub fn space_command(name: &str) -> Option<f32> {
    Some(match name {
        "," => 3.0 / 18.0,
        ":" | ">" => 4.0 / 18.0,
        ";" => 5.0 / 18.0,
        "!" => -3.0 / 18.0,
        " " => 0.25,
        "quad" => 1.0,
        "qquad" => 2.0,
        _ => return None,
    })
}

/// Control sequences that map to a single symbol.
pub fn symbol_command(name: &str) -> Option<(char, AtomClass)> {
    Some(match name {
        // Greek, lowercase
        "alpha" => ('α', Ord),
        "beta" => ('β', Ord),
        "gamma" => ('γ', Ord),
        "delta" => ('δ', Ord),
        "epsilon" => ('ϵ', Ord),
        "varepsilon" => ('ε', Ord),
        "zeta" => ('ζ', Ord),
        "eta" => ('η', Ord),
        "theta" => ('θ', Ord),
        "iota" => ('ι', Ord),
        "kappa" => ('κ', Ord),
        "lambda" => ('λ', Ord),
        "mu" => ('μ', Ord),
        "nu" => ('ν', Ord),
        "xi" => ('ξ', Ord),
        "pi" => ('π', Ord),
        "rho" => ('ρ', Ord),
        "sigma" => ('σ', Ord),
        "tau" => ('τ', Ord),
        "upsilon" => ('υ', Ord),
        "phi" => ('ϕ', Ord),
        "varphi" => ('φ', Ord),
        "chi" => ('χ', Ord),
        "psi" => ('ψ', Ord),
        "omega" => ('ω', Ord),
        // Greek, uppercase
        "Gamma" => ('Γ', Ord),
        "Delta" => ('Δ', Ord),
        "Theta" => ('Θ', Ord),
        "Lambda" => ('Λ', Ord),
        "Xi" => ('Ξ', Ord),
        "Pi" => ('Π', Ord),
        "Sigma" => ('Σ', Ord),
        "Phi" => ('Φ', Ord),
        "Psi" => ('Ψ', Ord),
        "Omega" => ('Ω', Ord),
        // Binary operators
        "pm" => ('±', Bin),
        "mp" => ('∓', Bin),
        "times" => ('×', Bin),
        "div" => ('÷', Bin),
        "cdot" => ('⋅', Bin),
        "circ" => ('∘', Bin),
        "cup" => ('∪', Bin),
        "cap" => ('∩', Bin),
        // Relations
        "le" | "leq" => ('≤', Rel),
        "ge" | "geq" => ('≥', Rel),
        "ne" | "neq" => ('≠', Rel),
        "approx" => ('≈', Rel),
        "equiv" => ('≡', Rel),
        "sim" => ('∼', Rel),
        "in" => ('∈', Rel),
        "subset" => ('⊂', Rel),
        "to" | "rightarrow" => ('→', Rel),
        "leftarrow" => ('←', Rel),
        "Rightarrow" => ('⇒', Rel),
        // Misc
        "infty" => ('∞', Ord),
        "partial" => ('∂', Ord),
        "nabla" => ('∇', Ord),
        "forall" => ('∀', Ord),
        "exists" => ('∃', Ord),
        "ldots" => ('…', Ord),
        "cdots" => ('⋯', Ord),
        // Delimiters
        "{" | "lbrace" => ('{', Open),
        "}" | "rbrace" => ('}', Close),
        "langle" => ('⟨', Open),
        "rangle" => ('⟩', Close),
        "|" => ('‖', Ord),
        _ => return None,
    })
}

/// Large operators, with where their scripts go by default.
pub fn large_operator(name: &str) -> Option<(char, Limits)> {
    use Limits::*;
    Some(match name {
        "sum" => ('∑', Display),
        "prod" => ('∏', Display),
        "coprod" => ('∐', Display),
        "bigcup" => ('⋃', Display),
        "bigcap" => ('⋂', Display),
        "bigvee" => ('⋁', Display),
        "bigwedge" => ('⋀', Display),
        "bigoplus" => ('⨁', Display),
        "bigotimes" => ('⨂', Display),
        "bigodot" => ('⨀', Display),
        "biguplus" => ('⨄', Display),
        "bigsqcup" => ('⨆', Display),
        "int" => ('∫', Never),
        "iint" => ('∬', Never),
        "iiint" => ('∭', Never),
        "oint" => ('∮', Never),
        "oiint" => ('∯', Never),
        _ => return None,
    })
}

/// Operator names set in upright letters (`\lim`, `\sin`, ...), with where
/// their scripts go by default.
pub fn operator_name(name: &str) -> Option<Limits> {
    Some(match name {
        "lim" | "liminf" | "limsup" | "max" | "min" | "sup" | "inf" | "det" | "gcd" | "Pr" => {
            Limits::Display
        }
        "arg" | "deg" | "dim" | "exp" | "hom" | "ker" | "lg" | "ln" | "log" | "sin" | "cos"
        | "tan" | "cot" | "sec" | "csc" | "sinh" | "cosh" | "tanh" | "coth" | "arcsin"
        | "arccos" | "arctan" => Limits::Never,
        _ => return None,
    })
}

/// Delimiters given as a control sequence after `\left`, `\right` or `\big`.
pub fn delimiter_command(name: &str) -> Option<char> {
    Some(match name {
        "{" | "lbrace" => '{',
        "}" | "rbrace" => '}',
        "langle" => '⟨',
        "rangle" => '⟩',
        "|" | "Vert" | "lVert" | "rVert" => '‖',
        "vert" | "lvert" | "rvert" => '|',
        "lfloor" => '⌊',
        "rfloor" => '⌋',
        "lceil" => '⌈',
        "rceil" => '⌉',
        "backslash" => '\\',
        "uparrow" => '↑',
        "downarrow" => '↓',
        "updownarrow" => '↕',
        "Uparrow" => '⇑',
        "Downarrow" => '⇓',
        "Updownarrow" => '⇕',
        _ => return None,
    })
}

/// Delimiters given as a literal character; `None` for the null delimiter `.`.
pub fn delimiter_char(c: char) -> Option<Option<char>> {
    Some(match c {
        '.' => None,
        '<' => Some('⟨'),
        '>' => Some('⟩'),
        '(' | ')' | '[' | ']' | '|' | '/' => Some(c),
        _ => return None,
    })
}

/// Accent commands: the combining accent character, and whether it stretches
/// to the width of its body (`\\widehat`) or keeps its size (`\\hat`).
pub fn accent_command(name: &str) -> Option<(char, bool)> {
    Some(match name {
        "hat" => ('\u{0302}', false),
        "check" => ('\u{030C}', false),
        "tilde" => ('\u{0303}', false),
        "acute" => ('\u{0301}', false),
        "grave" => ('\u{0300}', false),
        "dot" => ('\u{0307}', false),
        "ddot" => ('\u{0308}', false),
        "breve" => ('\u{0306}', false),
        "bar" => ('\u{0304}', false),
        "vec" => ('\u{20D7}', false),
        "mathring" => ('\u{030A}', false),
        "widehat" => ('\u{0302}', true),
        "widetilde" => ('\u{0303}', true),
        "widecheck" => ('\u{030C}', true),
        "overrightarrow" => ('\u{20D7}', true),
        "overleftarrow" => ('\u{20D6}', true),
        "overleftrightarrow" => ('\u{20E1}', true),
        _ => return None,
    })
}
