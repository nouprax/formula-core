//! MathJax's `ParseUtil.ts`: what parse methods share.

use super::source::Source;
use super::tex_error::TexError;
use super::tex_parser::TexParser;

/// `addArgs(parser, s1, s2)`: `s1` then `s2`, with a space between a
/// control word ending `s1` and a letter starting `s2`; an error past
/// `maxBuffer`.
pub fn add_args(parser: &TexParser<'_>, s1: &Source, s2: &Source) -> Result<Source, TexError> {
    let mut s1 = s1.clone();
    if s2.starts_with(|c: char| c.is_ascii_alphabetic()) && ends_with_control_word(&s1) {
        let at = s1.origin(s1.len().saturating_sub(1));
        s1.push_str_at(" ", at);
    }
    let max = parser
        .options()
        .get("maxBuffer")
        .and_then(|v| v.as_num())
        .unwrap_or(5.0 * 1024.0) as usize;
    if s1.len() + s2.len() > max {
        return Err(TexError::new(
            "MaxBufferSize",
            "MathJax internal buffer size exceeded; is there a recursive macro call?",
            &[],
        ));
    }
    Ok(s1.concat(s2))
}

/// `/(^|[^\\])(\\\\)*\\[a-z]+$/i`: `s` ends with a control word (letters
/// after a backslash that is not itself escaped).
fn ends_with_control_word(s: &str) -> bool {
    let b = s.as_bytes();
    let letters = b.iter().rev().take_while(|c| c.is_ascii_alphabetic()).count();
    if letters == 0 || letters == b.len() {
        return false;
    }
    let before = &b[..b.len() - letters];
    let slashes = before.iter().rev().take_while(|&&c| c == b'\\').count();
    slashes % 2 == 1
}

/// `checkMaxMacros(parser, isMacro)`: counts a substitution; an error past
/// `maxMacros`.
pub fn check_max_macros(parser: &mut TexParser<'_>, is_macro: bool) -> Result<(), TexError> {
    parser.macro_count += 1;
    let max = parser
        .options()
        .get("maxMacros")
        .and_then(|v| v.as_num())
        .unwrap_or(1000.0) as usize;
    if parser.macro_count <= max {
        return Ok(());
    }
    Err(if is_macro {
        TexError::new(
            "MaxMacroSub1",
            "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
            &[],
        )
    } else {
        TexError::new(
            "MaxMacroSub2",
            "MathJax maximum substitution count exceeded; is there a recursive latex environment?",
            &[],
        )
    })
}

/// `substituteArgs(parser, args, str)`: `str` with `#1`... replaced by the
/// arguments and `##` by `#`.
pub fn substitute_args(parser: &TexParser<'_>, args: &[Source], s: &Source) -> Result<Source, TexError> {
    let mut text = Source::default();
    let mut newstring = Source::default();
    let mut i = 0;
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let piece = |from: usize, len: usize| s.slice(from..from + len);
    while i < chars.len() {
        let (at, c) = chars[i];
        i += 1;
        if c == '\\' {
            text.push(&piece(at, c.len_utf8()));
            if let Some(&(at2, c2)) = chars.get(i) {
                text.push(&piece(at2, c2.len_utf8()));
                i += 1;
            }
        } else if c == '#' {
            let next = chars.get(i).copied();
            i += 1;
            match next {
                Some((at2, '#')) => text.push(&piece(at2, 1)),
                Some((_, d)) if ('1'..='9').contains(&d) && (d as usize - '0' as usize) <= args.len() => {
                    newstring = add_args(parser, &add_args(parser, &newstring, &text)?, &args[d as usize - '1' as usize])?;
                    text = Source::default();
                }
                _ => {
                    return Err(TexError::new("IllegalMacroParam", "Illegal macro parameter reference", &[]));
                }
            }
        } else {
            text.push(&piece(at, c.len_utf8()));
        }
    }
    add_args(parser, &newstring, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_words_are_found_at_the_end() {
        assert!(ends_with_control_word(r"a\foo"));
        assert!(!ends_with_control_word(r"a\\foo"));
        assert!(ends_with_control_word(r"\\\foo"));
        assert!(!ends_with_control_word("foo"));
    }
}
