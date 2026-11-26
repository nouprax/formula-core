//! Math alphabets: `\mathbf`, `\mathbb`, `\mathcal`, ... as Unicode
//! Mathematical Alphanumeric Symbols, which OpenType math fonts provide.

/// A math alphabet (MathJax's `mathvariant`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// Upright (`\mathrm`).
    Normal,
    Italic,
    Bold,
    BoldItalic,
    /// Also `\mathcal`: Unicode has one script alphabet, and Latin Modern
    /// Math draws it with TeX's calligraphic shapes.
    Script,
    BoldScript,
    Fraktur,
    BoldFraktur,
    DoubleStruck,
    SansSerif,
    SansSerifBold,
    SansSerifItalic,
    SansSerifBoldItalic,
    Monospace,
}

impl Variant {
    /// The bold form (for `\boldsymbol`), if there is one.
    pub fn bold(self) -> Variant {
        use Variant::*;
        match self {
            Normal => Bold,
            Italic => BoldItalic,
            Script => BoldScript,
            Fraktur => BoldFraktur,
            SansSerif => SansSerifBold,
            SansSerifItalic => SansSerifBoldItalic,
            other => other,
        }
    }

    /// First code points of capital and small Latin letters, digits, and
    /// capital and small Greek letters in this alphabet.
    fn bases(self) -> (Option<u32>, Option<u32>, Option<u32>, Option<u32>) {
        use Variant::*;
        let latin = |a: u32| Some(a);
        match self {
            Normal => (None, None, None, None),
            Bold => (latin(0x1D400), Some(0x1D7CE), Some(0x1D6A8), Some(0x1D6C2)),
            Italic => (latin(0x1D434), None, Some(0x1D6E2), Some(0x1D6FC)),
            BoldItalic => (latin(0x1D468), None, Some(0x1D71C), Some(0x1D736)),
            Script => (latin(0x1D49C), None, None, None),
            BoldScript => (latin(0x1D4D0), None, None, None),
            Fraktur => (latin(0x1D504), None, None, None),
            DoubleStruck => (latin(0x1D538), Some(0x1D7D8), None, None),
            BoldFraktur => (latin(0x1D56C), None, None, None),
            SansSerif => (latin(0x1D5A0), Some(0x1D7E2), None, None),
            SansSerifBold => (latin(0x1D5D4), Some(0x1D7EC), Some(0x1D756), Some(0x1D770)),
            SansSerifItalic => (latin(0x1D608), None, None, None),
            SansSerifBoldItalic => (latin(0x1D63C), None, Some(0x1D790), Some(0x1D7AA)),
            Monospace => (latin(0x1D670), Some(0x1D7F6), None, None),
        }
    }
}

/// Letters that Unicode encodes outside the Mathematical Alphanumeric
/// Symbols block (the "holes" in it).
fn hole(v: Variant, c: char) -> Option<char> {
    use Variant::*;
    Some(match (v, c) {
        (Italic, 'h') => '\u{210E}',
        (Script, 'B') => '\u{212C}',
        (Script, 'E') => '\u{2130}',
        (Script, 'F') => '\u{2131}',
        (Script, 'H') => '\u{210B}',
        (Script, 'I') => '\u{2110}',
        (Script, 'L') => '\u{2112}',
        (Script, 'M') => '\u{2133}',
        (Script, 'R') => '\u{211B}',
        (Script, 'e') => '\u{212F}',
        (Script, 'g') => '\u{210A}',
        (Script, 'o') => '\u{2134}',
        (Fraktur, 'C') => '\u{212D}',
        (Fraktur, 'H') => '\u{210C}',
        (Fraktur, 'I') => '\u{2111}',
        (Fraktur, 'R') => '\u{211C}',
        (Fraktur, 'Z') => '\u{2128}',
        (DoubleStruck, 'C') => '\u{2102}',
        (DoubleStruck, 'H') => '\u{210D}',
        (DoubleStruck, 'N') => '\u{2115}',
        (DoubleStruck, 'P') => '\u{2119}',
        (DoubleStruck, 'Q') => '\u{211A}',
        (DoubleStruck, 'R') => '\u{211D}',
        (DoubleStruck, 'Z') => '\u{2124}',
        _ => return None,
    })
}

/// The index of a Greek letter in the Mathematical Alphanumeric Symbols
/// layout: capitals Α–Ω (ϴ in the reserved slot), ∇, then small α–ω, ∂,
/// ϵ, ϑ, ϰ, ϕ, ϱ, ϖ. `(capital, index)`.
fn greek_index(c: char) -> Option<(bool, u32)> {
    let cp = c as u32;
    Some(match c {
        '\u{0391}'..='\u{03A9}' if cp != 0x3A2 => (true, cp - 0x391),
        '\u{03F4}' => (true, 17),
        '\u{2207}' => (true, 25),
        '\u{03B1}'..='\u{03C9}' => (false, cp - 0x3B1),
        '\u{2202}' => (false, 25),
        '\u{03F5}' => (false, 26),
        '\u{03D1}' => (false, 27),
        '\u{03F0}' => (false, 28),
        '\u{03D5}' => (false, 29),
        '\u{03F1}' => (false, 30),
        '\u{03D6}' => (false, 31),
        _ => return None,
    })
}

/// `c` (a Latin letter, digit or Greek letter) in alphabet `v`; `c`
/// itself where the alphabet has no such character.
pub fn styled(c: char, v: Variant) -> char {
    if let Some(h) = hole(v, c) {
        return h;
    }
    let (latin, digits, greek_capital, greek_small) = v.bases();
    let at = |base: Option<u32>, offset: u32| base.and_then(|b| char::from_u32(b + offset));
    let mapped = match c {
        'A'..='Z' => at(latin, c as u32 - 'A' as u32),
        'a'..='z' => at(latin, 26 + c as u32 - 'a' as u32),
        '0'..='9' => at(digits, c as u32 - '0' as u32),
        _ => match greek_index(c) {
            Some((true, i)) => at(greek_capital, i),
            Some((false, i)) => at(greek_small, i),
            None => None,
        },
    };
    mapped.unwrap_or(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Variant::*;

    #[test]
    fn maps_letters_digits_and_greek() {
        assert_eq!(styled('A', Bold), '𝐀');
        assert_eq!(styled('z', Bold), '𝐳');
        assert_eq!(styled('7', Bold), '𝟕');
        assert_eq!(styled('x', Italic), '𝑥');
        assert_eq!(styled('h', Italic), 'ℎ');
        assert_eq!(styled('R', DoubleStruck), 'ℝ');
        assert_eq!(styled('A', DoubleStruck), '𝔸');
        assert_eq!(styled('1', DoubleStruck), '𝟙');
        assert_eq!(styled('L', Script), 'ℒ');
        assert_eq!(styled('A', Script), '𝒜');
        assert_eq!(styled('g', Fraktur), '𝔤');
        assert_eq!(styled('H', Fraktur), 'ℌ');
        assert_eq!(styled('Γ', Bold), '𝚪');
        assert_eq!(styled('α', BoldItalic), '𝜶');
        assert_eq!(styled('ϰ', Italic), '𝜘');
        assert_eq!(styled('∇', Bold), '𝛁');
        assert_eq!(styled('a', Monospace), '𝚊');
        assert_eq!(styled('0', SansSerifBold), '𝟬');
        // No such character: unchanged.
        assert_eq!(styled('α', DoubleStruck), 'α');
        assert_eq!(styled('5', Italic), '5');
        assert_eq!(styled('+', Bold), '+');
        assert_eq!(styled('a', Normal), 'a');
    }
}
