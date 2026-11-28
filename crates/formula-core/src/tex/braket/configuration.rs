//! MathJax's `braket` package, as braket.sty defines its commands.
//!
//! MathJax's braket sets its commands with a stack item of its own; here
//! they expand as braket.sty's macros do (with MathJax's `\\ketbra` and
//! `\\Ketbra`, which braket.sty lacks, as MathJax defines them).

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::parse_util;
use crate::tex::source::Source;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult, ParseResult};

/// The source braket.sty makes of `\\name{arg}`. `\\Braket` and `\\Set` take
/// each `|` in the argument (outside inner braces) for a `\\middle|` between
/// groups, `||` and `\\|` for a `\\middle\\|`, spaced by `\\,` or `\\;`;
/// `\\set` takes each `|` for a `\\mid` between groups.
fn braket_source(parser: &mut TexParser<'_>, name: &str) -> Result<String, TexError> {
        let arg = parser.get_arg(name)?.to_string();
        let bars = |middle: &dyn Fn(bool) -> String, double: bool| -> String {
            let mut out = String::from("{");
            let mut depth = 0usize;
            let mut chars = arg.char_indices().peekable();
            while let Some((_, c)) = chars.next() {
                match c {
                    '\\' => {
                        let next = chars.next().map(|(_, n)| n);
                        if depth == 0 && double && next == Some('|') {
                            out.push_str(&middle(true));
                        } else {
                            out.push('\\');
                            out.extend(next);
                        }
                    }
                    '{' => {
                        depth += 1;
                        out.push(c);
                    }
                    '}' => {
                        depth = depth.saturating_sub(1);
                        out.push(c);
                    }
                    '|' if depth == 0 => {
                        // \@ifnextchar: `|`, spaces skipped, then `|`.
                        let mut look = chars.clone();
                        while look.peek().is_some_and(|(_, n)| n.is_whitespace()) {
                            look.next();
                        }
                        if double && look.peek().is_some_and(|(_, n)| *n == '|') {
                            look.next();
                            chars = look;
                            out.push_str(&middle(true));
                        } else {
                            out.push_str(&middle(false));
                        }
                    }
                    _ => out.push(c),
                }
            }
            out.push('}');
            out
        };
        Ok(match &name[1..] {
            "bra" => format!(r"\mathinner{{\langle{{{arg}}}|}}"),
            "ket" => format!(r"\mathinner{{|{{{arg}}}\rangle}}"),
            "braket" => format!(r"\mathinner{{\langle{{{arg}}}\rangle}}"),
            // A space ends \langle, as TeX's tokens end before #1.
            "Bra" => format!(r"\left\langle {arg}\right|"),
            "Ket" => format!(r"\left|{arg}\right\rangle"),
            "ketbra" => {
                let second = parser.get_arg(name)?.to_string();
                format!(r"{{\vert {{{arg}}} \rangle\langle {{{second}}} \vert}}")
            }
            "Ketbra" => {
                let second = parser.get_arg(name)?.to_string();
                format!(
                    r"{{\left\vert {{{arg}}} \right\rangle\left\langle {{{second}}} \right\vert}}"
                )
            }
            "Braket" => {
                let body = bars(
                    &|double| {
                        let bar = if double { r"\|" } else { "|" };
                        format!(r"}}\,\middle{bar}\,{{")
                    },
                    true,
                );
                format!(r"\left\langle{body}\right\rangle")
            }
            "Set" => {
                let body = bars(
                    &|double| {
                        let bar = if double { r"\|" } else { "|" };
                        format!(r"}}\;\middle{bar}\;{{")
                    },
                    true,
                );
                format!(r"\left\{{\:{body}\:\right\}}")
            }
            "set" => {
                let body = bars(&|_| r"}\mid{".to_string(), false);
                format!(r"\mathinner{{\lbrace\,{body}\,\rbrace}}")
            }
            _ => unreachable!("braket command"),
        })
}

/// `Braket`: `\\bra`, `\\ket`, `\\braket`, `\\set` and the others: their
/// braket.sty expansion in their place.
pub fn braket(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let source = braket_source(parser, name)?;
    let at = parser.origin();
    let rest = parser.rest();
    let spliced = parse_util::add_args(parser, &Source::synthetic(&source, at), &rest)?;
    parser.splice(spliced);
    parse_util::check_max_macros(parser, true)?;
    DONE
}

/// `Bar`: `|` inside MathJax's braket items, which braket.sty's macros do
/// not need: the character as it is.
pub fn bar(_parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    Ok(ParseResult::Done(false))
}

static MACROS: std::sync::LazyLock<std::collections::HashMap<&'static str, crate::tex::token::Macro>> =
    std::sync::LazyLock::new(|| {
        crate::tex::token_map::macro_map(&[
            ("bra", braket as _, &[]),
            ("ket", braket as _, &[]),
            ("braket", braket as _, &[]),
            ("set", braket as _, &[]),
            ("Bra", braket as _, &[]),
            ("Ket", braket as _, &[]),
            ("Braket", braket as _, &[]),
            ("Set", braket as _, &[]),
            ("ketbra", braket as _, &[]),
            ("Ketbra", braket as _, &[]),
        ])
    });

fn maps(registry: &mut MapHandler) {
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new("Braket-macros", Some(&*MACROS))));
}

/// `BraketConfiguration`.
pub static CONFIGURATION: Configuration = Configuration {
    name: "braket",
    handler: &[(HandlerType::Macro, &["Braket-macros"])],
    maps,
    priority: Some(3),
    ..Configuration::EMPTY
};
