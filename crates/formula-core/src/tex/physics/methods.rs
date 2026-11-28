//! MathJax's `physics/PhysicsMethods.ts`, its commands as physics.sty
//! defines them.
//!
//! physics.sty defines its commands with xparse; each here reads its
//! arguments by the same specification (`s` a star, `t\big` a size, `g` an
//! optional group, `o` an optional `[...]`, `d()` an optional `(...)`) and
//! puts what physics.sty expands it to in its place in the input, as TeX
//! expands a macro. The commands of physics.sty's sections 2.5 to 2.7
//! (derivatives, Dirac notation, matrices) are not translated yet.

use crate::tex::parse_util::{self, Slots};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, PResult, ParseResult};

/// physics's option `key`.
fn flag(parser: &TexParser<'_>, key: &str) -> bool {
    parser
        .options()
        .get("physics")
        .and_then(|p| p.as_map().and_then(|m| m.get(key)).map(|v| v.truthy()))
        .unwrap_or(false)
}

/// Puts `text` in place of the command, as its expansion.
fn expand(parser: &mut TexParser<'_>, text: &str, slots: &Slots) -> PResult {
    let at = parser.call_span();
    let rest = parser.rest();
    let spliced = parse_util::add_args(parser, &slots.fill(text, at), &rest)?;
    parser.splice(spliced);
    parse_util::check_max_macros(parser, true)?;
    DONE
}

/// xparse's `s`: a star.
fn xp_star(parser: &mut TexParser<'_>) -> bool {
    parser.get_next() == Some('*') && {
        parser.i += 1;
        true
    }
}

/// xparse's `t\big t\Big t\bigg t\Bigg`, as physics.sty tests them in
/// turn: the size given, if one.
fn xp_size(parser: &mut TexParser<'_>) -> Option<&'static str> {
    let mut size = None;
    for name in ["big", "Big", "bigg", "Bigg"] {
        parser.get_next();
        let rest = &parser.string()[parser.i..];
        let word = rest.strip_prefix('\\').map(|r| {
            &r[..r
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(r.len())]
        });
        if word == Some(name) {
            parser.i += 1 + name.len();
            size = Some(name);
        }
    }
    size
}

/// `\@braces`'s `s t\big t\Big t\bigg t\Bigg`.
fn xp_braces_options(parser: &mut TexParser<'_>) -> (bool, Option<&'static str>) {
    let star = xp_star(parser);
    (star, xp_size(parser))
}

/// xparse's `g`: a group, if one is next.
fn xp_group(
    parser: &mut TexParser<'_>,
    name: &str,
    slots: &mut Slots,
) -> Result<Option<String>, TexError> {
    if parser.get_next() == Some('{') {
        Ok(Some(slots.put(parser.get_arg(name)?)))
    } else {
        Ok(None)
    }
}

/// xparse's `o`: `[...]`, if next.
fn xp_brackets(
    parser: &mut TexParser<'_>,
    name: &str,
    slots: &mut Slots,
) -> Result<Option<String>, TexError> {
    Ok(parser.get_brackets(name, false)?.map(|s| slots.put(s)))
}

/// xparse's `d<open><close>`: what is between `open` and the `close` that
/// matches it (outside groups; nested pairs when they differ), if `open`
/// is next.
fn xp_delimited(
    parser: &mut TexParser<'_>,
    open: char,
    close: char,
    slots: &mut Slots,
) -> Result<Option<String>, TexError> {
    let before = parser.i;
    if parser.get_next() != Some(open) {
        parser.i = before;
        return Ok(None);
    }
    let s = parser.string().as_str().to_string();
    let start = parser.i + open.len_utf8();
    let (mut groups, mut nested) = (0usize, 0usize);
    let mut chars = s[start..].char_indices();
    while let Some((j, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => groups += 1,
            '}' => groups = groups.saturating_sub(1),
            c if c == close && groups == 0 && nested == 0 => {
                parser.i = start + j + close.len_utf8();
                return Ok(Some(slots.put(parser.string().slice(start..start + j))));
            }
            c if c == close && groups == 0 => nested -= 1,
            c if c == open && open != close && groups == 0 => nested += 1,
            _ => {}
        }
    }
    Err(TexError::new(
        "MissingCloseDelim",
        "Missing %1",
        &[&close.to_string()],
    ))
}

/// physics.sty's `\qqtext`: `text` with a `\quad` after it, and before it
/// unless starred.
fn qq(star: bool, text: &str) -> String {
    let before = if star { "" } else { r"\quad" };
    format!(r"{before}\text{{{text}}}\quad")
}

/// physics.sty's `\@braces`: `body` between `open` and `close`, sized to it
/// (`\left`...`\right`), at a fixed `\big` size, or (starred) not sized by
/// it (`\smash`ed, with a `\vphantom` after for its height), in a group.
fn braces(star: bool, size: Option<&str>, open: &str, close: &str, body: &str) -> String {
    let inner = if star {
        format!(r"\left{open}\smash{{{body}}}\right{close}\vphantom{{{body}}}")
    } else if let Some(size) = size {
        format!(r"\{size}l{open}{{{body}}}\{size}r{close}")
    } else {
        format!(r"\left{open}{{{body}}}\right{close}")
    };
    format!("{{{inner}}}")
}

/// physics.sty's `\fbraces`: `function`, then `body` between `open` and
/// `close` as its argument (`\argopen` ... `\argclose`: a closing atom, so
/// no space between the function and it).
fn fbraces(
    star: bool,
    size: Option<&str>,
    open: &str,
    close: &str,
    function: &str,
    body: &str,
) -> String {
    let argument = if star {
        format!(
            r"\mathopen{{}}\mathclose{{\left{open}\smash{{{body}}}\right{close}}}\vphantom{{{body}}}"
        )
    } else if let Some(size) = size {
        // \argopen*\bigl( {body} \argclose*\bigr): the \bigr after the
        // group \argclose* ends.
        format!(r"\mathopen{{}}\mathclose{{\{size}l{open}{{{body}}}}}\{size}r{close}")
    } else {
        format!(r"\mathopen{{}}\mathclose{{\left{open}{{{body}}}\right{close}}}")
    };
    format!("{function}{argument}")
}

/// physics.sty's `\argopen(text\argclose)`.
fn argument(text: &str) -> String {
    format!(r"\mathopen{{}}\mathclose{{\left({text}\right)}}")
}

/// The others of `[...]`, `(...)`, `|...|` after the first, as they are.
fn rest_args(
    out: &mut String,
    bracket: Option<String>,
    paren: Option<String>,
    bar: Option<String>,
) {
    if let Some(b) = bracket {
        out.push_str(&format!("[{b}]"));
    }
    if let Some(p) = paren {
        out.push_str(&format!("({p})"));
    }
    if let Some(v) = bar {
        out.push_str(&format!("|{v}|"));
    }
}

/// physics.sty's `\@quantity` (`t\big t\Big t\bigg t\Bigg g o d() d||`):
/// the first of `{...}`, `[...]`, `(...)` and `|...|` given sized by its
/// content, the others after it as they are; `()` if none.
fn quantity_source(
    parser: &mut TexParser<'_>,
    name: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let size = xp_size(parser);
    let brace = xp_group(parser, name, slots)?;
    let bracket = xp_brackets(parser, name, slots)?;
    let paren = xp_delimited(parser, '(', ')', slots)?;
    let bar = xp_delimited(parser, '|', '|', slots)?;
    let (left, right) = match size {
        Some(size) => (format!(r"\{size}l"), format!(r"\{size}r")),
        None => (r"\left".to_string(), r"\right".to_string()),
    };
    let mut out = String::new();
    if let Some(brace) = brace {
        out.push_str(&format!(r"{left}\lbrace {brace}{right}\rbrace "));
        rest_args(&mut out, bracket, paren, bar);
    } else if let Some(bracket) = bracket {
        out.push_str(&format!(r"{left}[{bracket}{right}] "));
        rest_args(&mut out, None, paren, bar);
    } else if let Some(paren) = paren {
        out.push_str(&format!(r"{left}({paren}{right}) "));
        rest_args(&mut out, None, None, bar);
    } else if let Some(bar) = bar {
        out.push_str(&format!(r"{left}\lvert{{{bar}}}{right}\rvert "));
    } else {
        out.push_str("()");
    }
    Ok(format!("{{{out}}}"))
}

/// physics.sty's `\evaluated` (`s g d[| d(|`): the expression, sized to it
/// and at least to an integral, and a bar sized with it.
fn evaluated_source(
    parser: &mut TexParser<'_>,
    name: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let star = xp_star(parser);
    let group = xp_group(parser, name, slots)?;
    let bracket = xp_delimited(parser, '[', '|', slots)?;
    let paren = xp_delimited(parser, '(', '|', slots)?;
    let fenced = |open: &str, body: &str| {
        let phantom = if star {
            format!(r"\vphantom{{{body}}}")
        } else {
            String::new()
        };
        let body = if star {
            format!(r"\smash{{{body}}}")
        } else {
            body.to_string()
        };
        format!(r"{phantom}\left{open}{body}\vphantom{{\int}}\right\rvert ")
    };
    Ok(match (group, bracket, paren) {
        (Some(g), bracket, paren) => {
            let mut out = fenced(".", &g);
            if let Some(b) = bracket {
                out.push_str(&format!("[{b}|"));
            }
            if let Some(p) = paren {
                out.push_str(&format!("({p}|"));
            }
            out
        }
        (None, Some(b), paren) => {
            let mut out = fenced("[", &b);
            if let Some(p) = paren {
                out.push_str(&format!("({p}|"));
            }
            out
        }
        (None, None, Some(p)) => fenced("(", &p),
        (None, None, None) => {
            r"\mathopen{}\mathclose{\left.\vphantom{\int}\right\rvert}".to_string()
        }
    })
}

/// physics.sty's `\gradient` and `\laplacian` (`g o d()`): `op`, then its
/// argument.
fn operator_application_source(
    parser: &mut TexParser<'_>,
    name: &str,
    op: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let group = xp_group(parser, name, slots)?;
    let bracket = xp_brackets(parser, name, slots)?;
    let paren = xp_delimited(parser, '(', ')', slots)?;
    Ok(match (group, bracket, paren) {
        (Some(g), bracket, paren) => {
            let mut out = format!("{op} {g}");
            rest_args(&mut out, bracket, paren, None);
            out
        }
        (None, Some(b), paren) => {
            let mut out = fbraces(false, None, r"\lbrack", r"\rbrack", op, &b);
            rest_args(&mut out, None, paren, None);
            out
        }
        (None, None, Some(p)) => fbraces(false, None, "(", ")", op, &p),
        (None, None, None) => op.to_string(),
    })
}

/// physics.sty's `\divergence` and `\curl` (`g o d()`): `op`, then its
/// argument as a `\quantity`.
fn vector_operator_source(
    parser: &mut TexParser<'_>,
    name: &str,
    op: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let group = xp_group(parser, name, slots)?;
    let bracket = xp_brackets(parser, name, slots)?;
    let paren = xp_delimited(parser, '(', ')', slots)?;
    Ok(match (group, bracket, paren) {
        (Some(g), bracket, paren) => {
            let mut out = format!("{op} {g}");
            rest_args(&mut out, bracket, paren, None);
            out
        }
        (None, Some(b), paren) => {
            let mut out = format!(r"{op} \quantity[{b}]");
            rest_args(&mut out, None, paren, None);
            out
        }
        (None, None, Some(p)) => format!(r"{op} \quantity({p})"),
        (None, None, None) => op.to_string(),
    })
}

/// physics.sty's `\trigbraces` (`o d()`): `op`, with `[power]` a power of
/// it before `(argument)`, the argument in parentheses sized to it;
/// without one, `[...]` stays as it is.
fn trig_braces_source(
    parser: &mut TexParser<'_>,
    name: &str,
    op: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let power = xp_brackets(parser, name, slots)?;
    let paren = xp_delimited(parser, '(', ')', slots)?;
    Ok(match (power, paren) {
        (power, Some(p)) => {
            let power = power.map(|n| format!("^{{{n}}}")).unwrap_or_default();
            format!("{op}{power}{}", argument(&p))
        }
        (Some(b), None) => format!("{op}[{b}]"),
        (None, None) => op.to_string(),
    })
}

/// physics.sty's `\opbraces` (`g o d()`): `op`, then the first of `{...}`,
/// `[...]` and `(...)` given as its argument, sized to it, the others
/// after it as they are.
fn op_braces_source(
    parser: &mut TexParser<'_>,
    name: &str,
    op: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let group = xp_group(parser, name, slots)?;
    let bracket = xp_brackets(parser, name, slots)?;
    let paren = xp_delimited(parser, '(', ')', slots)?;
    Ok(match (group, bracket, paren) {
        (Some(g), bracket, paren) => {
            let mut out = fbraces(false, None, r"\lbrace", r"\rbrace", op, &g);
            rest_args(&mut out, bracket, paren, None);
            out
        }
        (None, Some(b), paren) => {
            let mut out = fbraces(false, None, r"\lbrack", r"\rbrack", op, &b);
            rest_args(&mut out, None, paren, None);
            out
        }
        (None, None, Some(p)) => fbraces(false, None, "(", ")", op, &p),
        (None, None, None) => op.to_string(),
    })
}

/// The operators physics.sty gives automatic parentheses (`\trigbraces`).
const TRIG: [&str; 26] = [
    "sin", "cos", "tan", "csc", "sec", "cot", "arcsin", "arccos", "arctan", "arccsc", "arcsec",
    "arccot", "asin", "acos", "atan", "acsc", "asec", "acot", "sinh", "cosh", "tanh", "csch",
    "sech", "coth", "log", "ln",
];

/// The operators physics.sty renames before redefining them (`\let\sine
/// \sin`, ...), by new name: their text.
fn renamed_operator(name: &str) -> Option<&'static str> {
    Some(match name {
        "sine" => "sin",
        "hypsine" => "sinh",
        "arcsine" => "arcsin",
        "asine" => "asin",
        "cosine" => "cos",
        "hypcosine" => "cosh",
        "arccosine" => "arccos",
        "acosine" => "acos",
        "tangent" => "tan",
        "hyptangent" => "tanh",
        "arctangent" => "arctan",
        "atangent" => "atan",
        "cosecant" => "csc",
        "hypcosecant" => "csch",
        "arccosecant" => "arccsc",
        "acosecant" => "acsc",
        "secant" => "sec",
        "hypsecant" => "sech",
        "arcsecant" => "arcsec",
        "asecant" => "asec",
        "cotangent" => "cot",
        "hypcotangent" => "coth",
        "arccotangent" => "arccot",
        "acotangent" => "acot",
        "exponential" => "exp",
        "logarithm" => "log",
        "naturallogarithm" => "ln",
        "determinant" => "det",
        "Probability" => "Pr",
        _ => return None,
    })
}

/// physics.sty's `\q...` words, by command: their text.
fn quick_quad_word(name: &str) -> Option<&'static str> {
    Some(match name {
        "qif" => "if",
        "qthen" => "then",
        "qelse" => "else",
        "qotherwise" => "otherwise",
        "qunless" => "unless",
        "qgiven" => "given",
        "qusing" => "using",
        "qassume" => "assume",
        "qsince" => "since",
        "qlet" => "let",
        "qfor" => "for",
        "qall" => "all",
        "qeven" => "even",
        "qodd" => "odd",
        "qinteger" => "integer",
        "qand" => "and",
        "qor" => "or",
        "qas" => "as",
        "qin" => "in",
        "qcc" => "c.c.",
        _ => return None,
    })
}

/// physics.sty's commands of its sections 2.1 to 2.4 (automatic bracing,
/// vector notation, operators, quick quad text), by name: what each
/// expands to in place.
pub(crate) fn physics_tex(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = &name[1..];
    let mut slots = Slots::default();
    let source = match cs {
        "quantity" | "qty" => quantity_source(parser, name, &mut slots)?,
        "pqty" | "bqty" | "vqty" | "Bqty" | "absolutevalue" | "abs" | "norm" => {
            let (open, close) = match cs {
                "pqty" => ("(", ")"),
                "bqty" => (r"\lbrack", r"\rbrack"),
                "vqty" | "absolutevalue" | "abs" => (r"\lvert", r"\rvert"),
                "Bqty" => (r"\lbrace", r"\rbrace"),
                _ => (r"\lVert", r"\rVert"),
            };
            let (star, size) = xp_braces_options(parser);
            let body = slots.put(parser.get_arg(name)?);
            braces(star, size, open, close, &body)
        }
        "order" => {
            let (star, size) = xp_braces_options(parser);
            let body = slots.put(parser.get_arg(name)?);
            fbraces(star, size, "(", ")", r"\mathcal{O}", &body)
        }
        "evaluated" | "eval" => evaluated_source(parser, name, &mut slots)?,
        "commutator" | "comm" | "anticommutator" | "acomm" | "poissonbracket" | "pb" => {
            let (open, close) = if cs.starts_with("comm") {
                (r"\lbrack", r"\rbrack")
            } else {
                (r"\lbrace", r"\rbrace")
            };
            let (star, size) = xp_braces_options(parser);
            let a = slots.put(parser.get_arg(name)?);
            let b = slots.put(parser.get_arg(name)?);
            braces(star, size, open, close, &format!("{a},{b}"))
        }
        "vectorbold" | "vb" | "vectorarrow" | "va" | "vectorunit" | "vu" => {
            let star = xp_star(parser);
            let arg = slots.put(parser.get_arg(name)?);
            match (cs, star) {
                ("vectorbold" | "vb", true) => format!(r"\boldsymbol{{{arg}}}"),
                ("vectorbold" | "vb", false) => format!(r"\mathbf{{{arg}}}"),
                ("vectorarrow" | "va", true) => format!(r"\vec{{\boldsymbol{{{arg}}}}}"),
                ("vectorarrow" | "va", false) => format!(r"\vec{{\mathbf{{{arg}}}}}"),
                (_, true) => format!(r"\boldsymbol{{\hat{{{arg}}}}}"),
                (_, false) => format!(r"\mathbf{{\hat{{{arg}}}}}"),
            }
        }
        // physics.sty's `bolddel`, or `arrowdel`.
        "vnabla" | "gradientnabla" => if flag(parser, "arrowdel") {
            r"\vec{\boldsymbol\nabla}"
        } else {
            r"\boldsymbol\nabla"
        }
        .to_string(),
        "dotproduct" | "vdot" => r"\boldsymbol\cdot".to_string(),
        "crossproduct" | "cross" | "cp" => r"\boldsymbol\times".to_string(),
        // MathJax's `divsymbol` is physics2's name for `\divisionsymbol`.
        "divisionsymbol" | "divsymbol" => r"\mathbin{÷}".to_string(),
        "real" => "ℜ".to_string(),
        "imaginary" => "ℑ".to_string(),
        "gradient" | "grad" | "laplacian" => {
            let op = if cs == "laplacian" {
                r"\nabla^2"
            } else {
                r"\vnabla"
            };
            operator_application_source(parser, name, op, &mut slots)?
        }
        "divergence" | "div" | "curl" => {
            let op = if cs == "curl" {
                r"\vnabla \cross"
            } else {
                r"\vnabla \vdot"
            };
            vector_operator_source(parser, name, op, &mut slots)?
        }
        _ if TRIG.contains(&cs) => {
            trig_braces_source(parser, name, &format!(r"\operatorname{{{cs}}}"), &mut slots)?
        }
        "exp" | "det" | "Pr" | "tr" | "Tr" | "Res" => {
            op_braces_source(parser, name, &format!(r"\operatorname{{{cs}}}"), &mut slots)?
        }
        "trace" | "Trace" | "rank" | "erf" | "Residue" => {
            let text = match cs {
                "trace" => "tr",
                "Trace" => "Tr",
                "Residue" => "Res",
                other => other,
            };
            format!(r"\operatorname{{{text}}}")
        }
        "principalvalue" | "pv" | "PV" => {
            let symbol = if cs == "PV" {
                r"\mathrm{P.V.}"
            } else {
                r"\mathcal{P}"
            };
            match xp_group(parser, name, &mut slots)? {
                Some(arg) => format!(r"{symbol}\mathord{{{arg}}}"),
                None => symbol.to_string(),
            }
        }
        "Re" | "Im" => {
            let op = format!(r"\operatorname{{{cs}}}");
            match xp_group(parser, name, &mut slots)? {
                Some(arg) => fbraces(false, None, r"\lbrace", r"\rbrace", &op, &arg),
                None => op,
            }
        }
        _ if renamed_operator(cs).is_some() => format!(
            r"\operatorname{{{}}}",
            renamed_operator(cs).expect("renamed")
        ),
        "qqtext" | "qq" => {
            let star = xp_star(parser);
            let text = slots.put(parser.get_arg(name)?);
            qq(star, &text)
        }
        "qcomma" | "qc" => r",\quad".to_string(),
        _ if quick_quad_word(cs).is_some() => {
            let star = xp_star(parser);
            qq(star, quick_quad_word(cs).expect("a word"))
        }
        _ => return Err(TexError::new("NotYet", "%1 is not yet translated", &[name])),
    };
    expand(parser, &source, &slots)
}

/// The commands [`physics_tex`] defines.
const TEX_NAMES: &[&str] = &[
    "quantity",
    "qty",
    "pqty",
    "bqty",
    "vqty",
    "Bqty",
    "absolutevalue",
    "abs",
    "norm",
    "order",
    "evaluated",
    "eval",
    "commutator",
    "comm",
    "anticommutator",
    "acomm",
    "poissonbracket",
    "pb",
    "vectorbold",
    "vb",
    "vectorarrow",
    "va",
    "vectorunit",
    "vu",
    "vnabla",
    "gradientnabla",
    "dotproduct",
    "vdot",
    "crossproduct",
    "cross",
    "cp",
    "divisionsymbol",
    "divsymbol",
    "real",
    "imaginary",
    "gradient",
    "grad",
    "laplacian",
    "divergence",
    "div",
    "curl",
    "exp",
    "det",
    "Pr",
    "tr",
    "Tr",
    "Res",
    "trace",
    "Trace",
    "rank",
    "erf",
    "Residue",
    "principalvalue",
    "pv",
    "PV",
    "Re",
    "Im",
    "qqtext",
    "qq",
    "qcomma",
    "qc",
    "sine",
    "hypsine",
    "arcsine",
    "asine",
    "cosine",
    "hypcosine",
    "arccosine",
    "acosine",
    "tangent",
    "hyptangent",
    "arctangent",
    "atangent",
    "cosecant",
    "hypcosecant",
    "arccosecant",
    "acosecant",
    "secant",
    "hypsecant",
    "arcsecant",
    "asecant",
    "cotangent",
    "hypcotangent",
    "arccotangent",
    "acotangent",
    "exponential",
    "logarithm",
    "naturallogarithm",
    "determinant",
    "Probability",
    "qif",
    "qthen",
    "qelse",
    "qotherwise",
    "qunless",
    "qgiven",
    "qusing",
    "qassume",
    "qsince",
    "qlet",
    "qfor",
    "qall",
    "qeven",
    "qodd",
    "qinteger",
    "qand",
    "qor",
    "qas",
    "qin",
    "qcc",
];

/// `Physics-tex`: physics.sty's definitions of [`TEX_NAMES`] and of the
/// operators of [`TRIG`].
pub(crate) static PHYSICS_TEX: std::sync::LazyLock<
    std::collections::HashMap<&'static str, crate::tex::token::Macro>,
> = std::sync::LazyLock::new(|| {
    let mut map = std::collections::HashMap::new();
    for name in TEX_NAMES.iter().chain(TRIG.iter()) {
        map.insert(
            *name,
            crate::tex::token::Macro::new(
                *name,
                physics_tex as crate::tex::token_map::MacroMethod,
                &[],
            ),
        );
    }
    map
});

/// MathJax's methods for the commands `Physics-tex` defines (it is looked
/// in first): physics.sty's.
macro_rules! physics_sty {
    ($($name:ident),* $(,)?) => {
        $(
            #[doc = concat!("`", stringify!($name), "`: physics.sty's definition ([`physics_tex`]).")]
            pub(crate) fn $name(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
                physics_tex(parser, name, args)
            }
        )*
    };
}

physics_sty!(
    quantity,
    eval,
    commutator,
    vnabla,
    vector_bold,
    star_macro,
    operator_application,
    vector_operator,
    expression,
    qqtext
);

/// `AutoClose`: closes MathJax's `\qty(` and friends' auto-open items. Here
/// the delimited arguments are read as physics.sty reads them, so there
/// are none: the character is the next map's.
pub(crate) fn auto_close(_parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    Ok(ParseResult::Done(false))
}

/// A method of physics.sty's sections 2.5 to 2.7 not yet translated.
macro_rules! pending {
    ($($name:ident),* $(,)?) => {
        $(
            #[doc = concat!("`", stringify!($name), "`: not yet translated.")]
            pub(crate) fn $name(_parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
                Err(TexError::new("NotYet", "%1 is not yet translated", &[name]))
            }
        )*
    };
}

pending!(
    bra,
    bra_ket,
    derivative,
    diagonal_matrix,
    diff_d,
    differential,
    expectation,
    identity_matrix,
    ket,
    ket_bra,
    matrix_element,
    matrix_quantity,
    pauli_matrix,
    x_matrix,
);
