//! MathJax's `braket` package, as braket.sty defines its commands.
//!
//! MathJax's braket sets its commands with a stack item of its own; here
//! they expand as braket.sty's macros do (with MathJax's `\\ketbra` and
//! `\\Ketbra`, which braket.sty lacks, as MathJax defines them).

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::parse_util::{self, Slots};
use crate::tex::source::Source;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

/// The source braket.sty makes of `\\name{arg}`. `\\Braket` and `\\Set` take
/// each `|` in the argument (outside inner braces) for a `\\middle|` between
/// groups, `||` and `\\|` for a `\\middle\\|`, spaced by `\\,` or `\\;`;
/// `\\set` takes each `|` for a `\\mid` between groups.
fn braket_source(parser: &mut TexParser<'_>, name: &str) -> Result<Source, TexError> {
    let source = parser.get_arg(name)?;
    let at = parser.call_span();
    let mut slots = Slots::default();
    let arg = slots.put(source.clone());
    // The argument with its bars replaced, as an argument of its own
    // (each character keeps where it was typed).
    let bars = |slots: &mut Slots, middle: &dyn Fn(bool) -> String, double: bool| -> String {
        let mut out = Source::synthetic("{", at);
        let mut depth = 0usize;
        let mut chars = source.char_indices().peekable();
        let copy =
            |out: &mut Source, i: usize, c: char| out.push(&source.slice(i..i + c.len_utf8()));
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => {
                    let next = chars.next();
                    if depth == 0 && double && next.is_some_and(|(_, n)| n == '|') {
                        out.push_str_at(&middle(true), at);
                    } else {
                        copy(&mut out, i, c);
                        if let Some((j, n)) = next {
                            copy(&mut out, j, n);
                        }
                    }
                }
                '{' => {
                    depth += 1;
                    copy(&mut out, i, c);
                }
                '}' => {
                    depth = depth.saturating_sub(1);
                    copy(&mut out, i, c);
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
                        out.push_str_at(&middle(true), at);
                    } else {
                        out.push_str_at(&middle(false), at);
                    }
                }
                _ => copy(&mut out, i, c),
            }
        }
        out.push_str_at("}", at);
        slots.put(out)
    };
    let text = match &name[1..] {
        "bra" => format!(r"\mathinner{{\langle{{{arg}}}|}}"),
        "ket" => format!(r"\mathinner{{|{{{arg}}}\rangle}}"),
        "braket" => format!(r"\mathinner{{\langle{{{arg}}}\rangle}}"),
        // A space ends \langle, as TeX's tokens end before #1.
        "Bra" => format!(r"\left\langle {arg}\right|"),
        "Ket" => format!(r"\left|{arg}\right\rangle"),
        "ketbra" => {
            let second = slots.put(parser.get_arg(name)?);
            format!(r"{{\vert {{{arg}}} \rangle\langle {{{second}}} \vert}}")
        }
        "Ketbra" => {
            let second = slots.put(parser.get_arg(name)?);
            format!(r"{{\left\vert {{{arg}}} \right\rangle\left\langle {{{second}}} \right\vert}}")
        }
        "Braket" => {
            let body = bars(
                &mut slots,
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
                &mut slots,
                &|double| {
                    let bar = if double { r"\|" } else { "|" };
                    format!(r"}}\;\middle{bar}\;{{")
                },
                true,
            );
            format!(r"\left\{{\:{body}\:\right\}}")
        }
        "set" => {
            let body = bars(&mut slots, &|_| r"}\mid{".to_string(), false);
            format!(r"\mathinner{{\lbrace\,{body}\,\rbrace}}")
        }
        _ => unreachable!("braket command"),
    };
    Ok(slots.fill(&text, at))
}

/// `Braket`: `\\bra`, `\\ket`, `\\braket`, `\\set` and the others: their
/// braket.sty expansion in their place.
pub(crate) fn braket(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let source = braket_source(parser, name)?;
    let rest = parser.rest();
    let spliced = parse_util::add_args(parser, &source, &rest)?;
    parser.splice(spliced);
    parse_util::check_max_macros(parser, true)?;
    DONE
}

static MACROS: std::sync::LazyLock<crate::tex::token_map::Table<crate::tex::token::Macro>> =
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
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "Braket-macros",
        Some(&*MACROS),
    )));
}

/// `BraketConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "braket",
    handler: &[(HandlerType::Macro, &["Braket-macros"])],
    maps,
    priority: Some(3),
    ..Configuration::EMPTY
};
