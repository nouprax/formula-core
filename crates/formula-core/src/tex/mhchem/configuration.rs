//! MathJax's `mhchem/MhchemConfiguration.ts`.

use std::sync::LazyLock;

use crate::ast::{AtomClass, Node, Span};
use crate::tex::configuration::Configuration;
use crate::tex::source::Source;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::token::Token;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};

use super::regexp::RegExp;
use super::{mappings, parser, texify};
use crate::tex::parse_options::MAX_DEPTH;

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
static REPLACEMENTS: LazyLock<Vec<(Replacement, RegExp)>> = LazyLock::new(|| {
    vec![
        (
            Replacement::With("\\mhchemx$3[$1]{$2}"),
            RegExp::new(r"\\underset{\\lower2mu{(.*?)}}{\\overset{(.*?)}{\\long(.*?)}}"),
        ),
        (
            Replacement::With("\\mhchemx$2{$1}"),
            RegExp::new(r"\\overset{(.*?)}{\\long(.*?)}"),
        ),
        (
            Replacement::With("\\mhchemBondTD"),
            RegExp::new(r"\\rlap\{\\lower\.1em\{-\}\}\\raise\.1em\{\\tripledash\}"),
        ),
        (
            Replacement::With("\\mhchemBondTDD"),
            RegExp::new(r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise\.2em\{\\tripledash\}\}-"),
        ),
        (
            Replacement::With("\\mhchemBondDTD"),
            RegExp::new(r"\\rlap\{\\lower\.2em\{-\}\}\\rlap\{\\raise.2em\{-\}\}\\tripledash"),
        ),
        (
            Replacement::Arrow,
            RegExp::new(
                r"\\(x?(?:long)?(?:left|right|[Ll]eftright|[Rr]ightleft)(?:arrow|harpoons))",
            ),
        ),
    ]
});

/// `tex` with `MhchemReplacements` made: MathJax's mhchem arrows and
/// bonds for the TeX that mhchemParser writes for them.
pub(crate) fn replace(tex: &str) -> String {
    let mut tex = tex.to_string();
    for (replacement, pattern) in REPLACEMENTS.iter() {
        tex = match replacement {
            Replacement::With(with) => pattern.replace_all_with(&tex, with),
            Replacement::Arrow => pattern.replace_all(&tex, |m| {
                let mharrow = format!("mhchem{}", m.get(1));
                if mappings::MHCHEM_CHARS.contains_key(mharrow.as_str())
                    || mappings::MHCHEM.contains_key(mharrow.as_str())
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
/// formula's `\ce`s and `\pu`s may make all together, `maxBuffer` or 1024
/// times the formula's length if more (not MathJax's: see `texify::to_tex`
/// and the departures). mhchemParser writes each fraction of a `\pu` four
/// times, in the styles of a `\mathchoice`, the fractions before it in its
/// numerator: `\pu{a//a//a//a//a//b}` (16 bytes) is 46 KB of TeX. A bound
/// for each call alone does not do: a `\pu` in a `\pu`'s fraction is
/// written in each copy and made into TeX again for each, so nested
/// `\pu`s take time exponential in their depth, a call at a time. The
/// bound for the formula keeps the time linear in its length, and lets a
/// `\pu` of two fractions in one of two through (300 times its length).
fn limit(parser: &TexParser<'_>) -> usize {
    let max = parser
        .options()
        .get("maxBuffer")
        .and_then(|v| v.as_num())
        .unwrap_or(5.0 * 1024.0) as usize;
    let total = max.max(parser.configuration.length.get().saturating_mul(1024));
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

/// `MhchemMethods.Machine`: `\ce{...}` and `\pu{...}`: the argument as
/// mhchemParser writes it in TeX (`args[0]`, `ce` or `pu`, is its
/// machine), with `MhchemReplacements` made, put in place of the command
/// and parsed on. The TeX has the span of the call.
pub(crate) fn machine(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let machine = match args.first().and_then(Arg::as_str) {
        Some("pu") => "pu",
        _ => "ce",
    };
    let arg = parser.get_arg(name)?;
    let limit = limit(parser);
    // mhchemParser's recursion nests as the formula does, within the
    // parser's bound.
    let depth = MAX_DEPTH.saturating_sub(parser.configuration.levels.get());
    let tex = parser::with_depth_bound(depth, || texify::to_tex(&arg, machine, limit))
        .map_err(|(id, message)| TexError::new(id, &message, &[]))?;
    written(parser, tex.len());
    let tex = replace(&tex);
    let at = parser.call_span();
    let mut string = Source::synthetic(&tex, at);
    string.push(&parser.rest());
    parser.splice(string);
    DONE
}

/// `MhchemConfiguration`.
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "mhchem",
    handler: &[(HandlerType::Macro, &["mhchem", "mhchem-chars"])],
    maps: mappings::register,
    ..Configuration::EMPTY
};
