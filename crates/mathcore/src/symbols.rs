//! Character and control-sequence tables.

use crate::ast::AtomClass::{self, *};

/// Classifies a literal input character, mapping ASCII operators to their
/// proper math codepoints (e.g. `-` → U+2212 MINUS SIGN).
pub fn classify_char(c: char) -> (char, AtomClass) {
    match c {
        '-' => ('\u{2212}', Bin),
        '*' => ('\u{2217}', Bin),
        '+' => ('+', Bin),
        '=' | '<' | '>' | ':' => (c, Rel),
        '(' | '[' => (c, Open),
        ')' | ']' => (c, Close),
        ',' | ';' => (c, Punct),
        _ => (c, Ord),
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
        // Large operators
        "sum" => ('∑', Op),
        "prod" => ('∏', Op),
        "int" => ('∫', Op),
        "oint" => ('∮', Op),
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
