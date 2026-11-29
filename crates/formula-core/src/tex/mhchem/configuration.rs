//! MathJax's `mhchem/MhchemConfiguration.ts`.

use crate::ast::{AtomClass, Node, Span};
use crate::tex::configuration::Configuration;
use crate::tex::source::Source;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::token::Token;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::parser::Machine;
use super::{mappings, texify};
use crate::tex::parse_options::MAX_DEPTH;
use crate::tex::regexp::RegExp;
use crate::tex::regexp::compiled_with;

/// `MhchemUtils.relmo`: a character of MathJax's mhchem font (its
/// arrows and bonds) as a relation. Layout draws these characters
/// (`layout::mhchem`), the font formula-core sets math in having none of
/// them.
pub(crate) fn relmo(parser: &mut TexParser<'_>, mchar: &Token) -> PResult {
    let ch = mchar
        .char
        .as_deref()
        .and_then(|c| c.chars().next())
        .unwrap_or('\u{FFFD}');
    parser.push_node(Node::Symbol {
        ch,
        class: AtomClass::Rel,
        span: Span::NONE,
    })?;
    DONE
}

/// A replacement of `MhchemReplacements`: a string with `$n` for the
/// groups, or MathJax's function for the arrows.
enum Replacement {
    With(&'static str),
    Arrow,
}

/// `MhchemReplacements`: the patterns (MathJax's JavaScript sources, all
/// global) whose matches in mhchemParser's TeX are replaced, in order.
const REPLACEMENTS: &[(Replacement, &RegExp)] = &[
    (
        Replacement::With("\\mhchemx$3[$1]{$2}"),
        compiled_with(
            r"\\underset{\\lower2mu{(.*?)}}{\\overset{(.*?)}{\\long(.*?)}}",
            "g",
        ),
    ),
    (
        Replacement::With("\\mhchemx$2{$1}"),
        compiled_with(r"\\overset{(.*?)}{\\long(.*?)}", "g"),
    ),
    (
        Replacement::With("\\mhchemBondTD"),
        compiled_with(
            r"\\rlap\{\\lower\.1em\{-\}\}\\raise\.1em\{\\tripledash\}",
            "g",
        ),
    ),
    (
        Replacement::With("\\mhchemBondTDD"),
        compiled_with(
            r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise\.2em\{\\tripledash\}\}-",
            "g",
        ),
    ),
    (
        Replacement::With("\\mhchemBondDTD"),
        compiled_with(
            r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise.2em\{-\}\}\\tripledash",
            "g",
        ),
    ),
    (
        Replacement::Arrow,
        compiled_with(
            r"\\(x?(?:long)?(?:left|right|[Ll]eftright|[Rr]ightleft)(?:arrow|harpoons))",
            "g",
        ),
    ),
];

/// `tex` with `MhchemReplacements` made: MathJax's mhchem arrows and
/// bonds for the TeX that mhchemParser writes for them.
pub(crate) fn replace(tex: &str) -> String {
    let mut tex = tex.to_string();
    for (replacement, pattern) in REPLACEMENTS.iter() {
        tex = match replacement {
            Replacement::With(with) => pattern.replace(&tex, with),
            Replacement::Arrow => pattern.replace_with(&tex, |m| {
                let mharrow = format!("mhchem{}", m.get(1));
                use crate::tex::token_index::{TableRef, has};
                if has(TableRef::Char(&mappings::MHCHEM_CHARS), &mharrow)
                    || has(TableRef::Macro(&mappings::MHCHEM), &mharrow)
                {
                    format!("\\{mharrow}")
                } else {
                    m.get(0).to_string()
                }
            }),
        };
    }
    tex
}

/// The most TeX a `\ce` or `\pu` may make: what is left of the TeX the
/// formula's `\ce`s and `\pu`s may make all together, `maxBuffer` or 256
/// times the formula's length if more (not MathJax's: see `texify::to_tex`
/// and the departures). A bound for each call alone does not do: a `\ce`
/// writes a superscript twice, so in `\ce{^{\pu{\ce{^{\pu{...}}}}}}` each
/// `\pu` is made into TeX twice as often as the one around it, a call at a
/// time.
fn limit(parser: &TexParser<'_>) -> usize {
    let max = parser
        .options()
        .get("maxBuffer")
        .and_then(|v| v.as_num())
        .unwrap_or(5.0 * 1024.0) as usize;
    let total = max.max(parser.configuration.length.get().saturating_mul(256));
    total.saturating_sub(written(parser, 0))
}

/// The TeX the formula's `\ce`s and `\pu`s have made so far, `more` added
/// to it.
fn written(parser: &TexParser<'_>, more: usize) -> usize {
    parser.configuration.formula_data(
        "mhchem",
        || 0usize,
        |written| {
            *written = written.saturating_add(more);
            *written
        },
    )
}

/// The machines of `\ce` and `\pu`.
const CE: &Machine = super::machines::named("ce");
const PU: &Machine = super::machines::named("pu");

/// `MhchemMethods.Machine`: `\ce{...}` and `\pu{...}`: the argument as
/// mhchemParser writes it in TeX (`args[0]`, `ce` or `pu`, is its
/// machine), with `MhchemReplacements` made, put in place of the command
/// and parsed on. The TeX has the span of the call.
pub(crate) fn machine(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let machine = match args.first().and_then(Arg::as_str) {
        Some("pu") => PU,
        _ => CE,
    };
    let arg = parser.get_arg(name)?;
    let limit = limit(parser);
    // mhchemParser's recursion nests as the formula does, within the
    // parser's bound.
    let depth = MAX_DEPTH.saturating_sub(parser.configuration.levels.get());
    let tex = texify::to_tex_compact(&arg, machine, limit, depth)
        .map_err(|(id, message)| TexError::new(id, &message, &[]))?;
    written(parser, tex.len());
    let tex = replace(&tex);
    let at = parser.call_span();
    let mut string = Source::synthetic(&tex, at);
    string.push(&parser.rest());
    parser.splice(string);
    DONE
}

/// `\mhchemtextchoice{X}`: `\mathchoice{\textstyle X}{X}{X}{X}` with `X`
/// read and parsed once, which the TeX of mhchem's fractions uses
/// (`texify::to_tex_compact`; not MathJax's).
pub(crate) fn text_choice(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let body = crate::tex::base::methods::math_field(parser, name)?;
    parser.push_node(Node::TextChoice(Box::new(body), Span::NONE))?;
    DONE
}

pub(crate) static MHCHEM_TEXT_CHOICE: crate::tex::token_map::MacroTable<
    crate::tex::token_map::MacroMethod,
> = &[("mhchemtextchoice", text_choice as _, &[])];

fn maps(registry: &mut crate::tex::map_handler::MapHandler) {
    mappings::register(registry);
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "mhchem-text-choice",
        Some(&MHCHEM_TEXT_CHOICE),
    )));
}

/// `MhchemConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "mhchem",
    handler: &[(
        HandlerType::Macro,
        &["mhchem", "mhchem-chars", "mhchem-text-choice"],
    )],
    maps,
    ..Configuration::EMPTY
};
