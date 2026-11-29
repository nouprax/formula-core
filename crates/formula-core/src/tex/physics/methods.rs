//! MathJax's `physics/PhysicsMethods.ts`, its commands as physics.sty
//! defines them.
//!
//! physics.sty defines its commands with xparse; each here reads its
//! arguments by the same specification (`s` a star, `t\big` a size, `g` an
//! optional group, `o` an optional `[...]`, `d()` an optional `(...)`,
//! `t\ket` a token) and puts what physics.sty expands it to in its place in
//! the input, as TeX expands a macro.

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

/// physics.sty's commands of its sections 2.1 to 2.7 (automatic bracing,
/// vector notation, operators, quick quad text, derivatives, Dirac
/// notation, matrices), by name: what each expands to in place.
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
        "diffd" => if flag(parser, "italicdiff") {
            "d"
        } else {
            r"\mathrm{d}"
        }
        .to_string(),
        "differential" | "dd" => differential_source(parser, name, r"\diffd", &mut slots)?,
        "variation" | "var" => differential_source(parser, name, r"\delta", &mut slots)?,
        "derivative"
        | "dv"
        | "partialderivative"
        | "pderivative"
        | "pdv"
        | "functionalderivative"
        | "fderivative"
        | "fdv" => derivative_source(parser, name, cs, &mut slots)?,
        "bra" => bra_source(parser, name, &mut slots)?,
        "ket" | "innerproduct" | "ip" | "braket" | "outerproduct" | "dyad" | "ketbra" | "op"
        | "expectationvalue" | "expval" | "ev" | "matrixelement" | "matrixel" | "mel" => {
            dirac_source(parser, name, cs, &mut slots)?
        }
        "matrixquantity" | "mqty" => {
            format!(
                "{{{}}}",
                matrix_quantity_source(parser, name, false, &mut slots)?
            )
        }
        "smallmatrixquantity" | "smqty" => matrix_quantity_source(parser, name, true, &mut slots)?,
        "pmqty" | "Pmqty" | "bmqty" | "vmqty" | "spmqty" | "sPmqty" | "sbmqty" | "svmqty"
        | "matrixdeterminant" | "mdet" | "smdet" => {
            let body = slots.put(parser.get_arg(name)?);
            match cs {
                "pmqty" => format!(r"\begin{{pmatrix}}{body}\end{{pmatrix}}"),
                "Pmqty" => {
                    format!(r"\left\lgroup\begin{{matrix}}{body}\end{{matrix}}\right\rgroup")
                }
                "bmqty" => format!(r"\begin{{bmatrix}}{body}\end{{bmatrix}}"),
                "vmqty" | "matrixdeterminant" | "mdet" => {
                    format!(r"\begin{{vmatrix}}{body}\end{{vmatrix}}")
                }
                "spmqty" => format!(r"\pqty{{\begin{{smallmatrix}}{body}\end{{smallmatrix}}}}"),
                "sPmqty" => format!(
                    r"\left\lgroup\begin{{smallmatrix}}{body}\end{{smallmatrix}}\right\rgroup"
                ),
                "sbmqty" => format!(r"\bqty{{\begin{{smallmatrix}}{body}\end{{smallmatrix}}}}"),
                _ => format!(r"\vqty{{\begin{{smallmatrix}}{body}\end{{smallmatrix}}}}"),
            }
        }
        "identitymatrix" | "imat" => identity_matrix_source(parser, name)?,
        "xmatrix" | "xmat" => x_matrix_source(parser, name, &mut slots)?,
        "zeromatrix" | "zmat" => {
            let rows = slots.put(parser.get_arg(name)?);
            let cols = match xp_group(parser, name, &mut slots)? {
                Some(c) => c,
                None => rows.clone(),
            };
            format!(r"\xmatrix{{0}}{{{rows}}}{{{cols}}}")
        }
        "paulimatrix" | "pmat" => pauli_matrix_source(parser, name, &mut slots)?,
        "diagonalmatrix" | "dmat" => diagonal_matrix_source(parser, name, false, &mut slots)?,
        "antidiagonalmatrix" | "admat" => diagonal_matrix_source(parser, name, true, &mut slots)?,
        _ => return Err(TexError::new("NotYet", "%1 is not yet translated", &[name])),
    };
    expand(parser, &source, &slots)
}

/// xparse's `t\word`: whether the control word `\word` is next, going past
/// it if it is.
fn xp_token(parser: &mut TexParser<'_>, word: &str) -> bool {
    let before = parser.i;
    parser.get_next();
    let rest = &parser.string()[parser.i..];
    let found = rest
        .strip_prefix('\\')
        .and_then(|r| r.strip_prefix(word))
        .is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic()));
    if found {
        parser.i += 1 + word.len();
    } else {
        parser.i = before;
    }
    found
}

/// `^{n}` for an order given, else nothing.
fn power(order: Option<String>) -> String {
    order.map(|n| format!("^{{{n}}}")).unwrap_or_default()
}

/// physics.sty's `\differential` (`\dd`) and `\variation` (`\var`), `o g d()`:
/// the symbol `sym` (`\diffd` or `\delta`), to the power given, then the
/// argument in braces or in parentheses sized to it.
fn differential_source(
    parser: &mut TexParser<'_>,
    name: &str,
    sym: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let pow = power(xp_brackets(parser, name, slots)?);
    let group = xp_group(parser, name, slots)?;
    let paren = xp_delimited(parser, '(', ')', slots)?;
    Ok(match (group, paren) {
        (None, None) => format!("{sym}{pow}"),
        (None, Some(p)) => format!(r"\mathinner{{{sym}{pow}{}}}", argument(&p)),
        (Some(g), p) => {
            let after = p.map(|p| format!(" ({p})")).unwrap_or_default();
            format!(r"\mathinner{{{sym}{pow}{g}}}{after}")
        }
    })
}

/// physics.sty's `\derivative` (`\dv`, `s o m g d()`), `\partialderivative`
/// (`\pdv`, `s o m g g d()`) and `\functionalderivative` (`\fdv`, `s o m g
/// d()`): a fraction (`\flatfrac` starred) of `\diffd`, `\partial` or
/// `\variation`; with one argument, the operator, applied to what is in
/// parentheses after it.
fn derivative_source(
    parser: &mut TexParser<'_>,
    name: &str,
    cs: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let (d, partial) = match cs {
        "derivative" | "dv" => (r"\diffd", false),
        "partialderivative" | "pderivative" | "pdv" => (r"\partial", true),
        _ => (r"\variation", false),
    };
    let frac = if xp_star(parser) {
        r"\flatfrac"
    } else {
        r"\frac"
    };
    let pow = power(xp_brackets(parser, name, slots)?);
    let first = slots.put(parser.get_arg(name)?);
    let second = xp_group(parser, name, slots)?;
    let third = if partial {
        xp_group(parser, name, slots)?
    } else {
        None
    };
    let paren = xp_delimited(parser, '(', ')', slots)?;
    Ok(match (second, third) {
        // `\pdv{f}{x}{y}`: the second derivative by both.
        (Some(x), Some(y)) => format!(r"{frac}{{\partial^2 {first}}}{{\partial {x} \partial {y}}}"),
        (Some(x), None) => format!("{frac}{{{d}{pow} {first}}}{{{d} {x}{pow}}}"),
        (None, _) => {
            let op = format!("{frac}{{{d}{pow}}}{{{d} {first}{pow}}}");
            match paren {
                Some(p) => format!("{op} {}", argument(&p)),
                None => op,
            }
        }
    })
}

/// physics.sty's `\bra` (`s m t\ket s g`): a bra, or with `\ket` after it
/// an inner product (`\braket`).
fn bra_source(
    parser: &mut TexParser<'_>,
    name: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let star = xp_star(parser);
    let bra = slots.put(parser.get_arg(name)?);
    let ket = xp_token(parser, "ket");
    let ket_star = xp_star(parser);
    let group = xp_group(parser, name, slots)?;
    let star_text = if ket_star { "*" } else { "" };
    Ok(if ket {
        match (star, ket_star, group) {
            (true, _, None) => format!(r"\braket*{{{bra}}}{{}} {star_text}"),
            (true, _, Some(g)) | (false, true, Some(g)) => format!(r"\braket*{{{bra}}}{{{g}}}"),
            (false, true, None) => format!(r"\braket{{{bra}}}{{}} *"),
            (false, false, g) => format!(r"\braket{{{bra}}}{{{}}}", g.unwrap_or_default()),
        }
    } else {
        let bra = if star {
            format!(r"\vphantom{{{bra}}}\left\langle\smash{{{bra}}}\right\rvert")
        } else {
            format!(r"\left\langle{{{bra}}}\right\rvert")
        };
        format!("{bra}{star_text}{}", group.unwrap_or_default())
    })
}

/// physics.sty's other Dirac notation: `\ket` (`s m`), `\innerproduct`
/// (`\braket`, `\ip`: `s m g`), `\outerproduct` (`\dyad`, `\ketbra`, `\op`:
/// `s m g`), `\expectationvalue` (`\expval`, `\ev`: `s s m g`) and
/// `\matrixelement` (`\matrixel`, `\mel`: `s s m m m`). Starred, the
/// delimiters are not sized by the contents (`\smash`ed, with a
/// `\vphantom`).
fn dirac_source(
    parser: &mut TexParser<'_>,
    name: &str,
    cs: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let star = xp_star(parser);
    let smash = |a: &str| format!(r"\smash{{{a}}}");
    let plain = |a: &str| format!("{{{a}}}");
    Ok(match cs {
        "ket" => {
            let a = slots.put(parser.get_arg(name)?);
            if star {
                format!(r"\vphantom{{{a}}}\left\lvert{}\right\rangle", smash(&a))
            } else {
                format!(r"\left\lvert{}\right\rangle", plain(&a))
            }
        }
        "innerproduct" | "ip" | "braket" | "outerproduct" | "dyad" | "ketbra" | "op" => {
            let a = slots.put(parser.get_arg(name)?);
            let b = xp_group(parser, name, slots)?;
            let inner = matches!(cs, "innerproduct" | "ip" | "braket");
            let (open, middle, close) = if inner {
                (r"\langle", r"\middle\vert", r"\rangle")
            } else {
                (r"\lvert", r"\middle\rangle\!\middle\langle", r"\rvert")
            };
            let both = b.clone().unwrap_or_else(|| a.clone());
            if star {
                let phantom = match &b {
                    Some(b) => format!("{a}{b}"),
                    None => a.clone(),
                };
                format!(
                    r"\vphantom{{{phantom}}}\left{open}{}{middle}{}\right{close}",
                    smash(&a),
                    smash(&both)
                )
            } else {
                format!(
                    r"\left{open}{}{middle}{}\right{close}",
                    plain(&a),
                    plain(&both)
                )
            }
        }
        "expectationvalue" | "expval" | "ev" => {
            let double = xp_star(parser);
            let op = slots.put(parser.get_arg(name)?);
            match xp_group(parser, name, slots)? {
                None if star => {
                    format!(r"\vphantom{{{op}}}\left\langle{}\right\rangle", smash(&op))
                }
                None => format!(r"\left\langle{}\right\rangle", plain(&op)),
                Some(s) if star && double => format!(
                    r"\left\langle{}\middle\vert{}\middle\vert{}\right\rangle",
                    plain(&s),
                    plain(&op),
                    plain(&s)
                ),
                Some(s) if star => format!(
                    r"\vphantom{{{op}{s}}}\left\langle{}\middle\vert{}\middle\vert{}\right\rangle",
                    smash(&s),
                    smash(&op),
                    smash(&s)
                ),
                Some(s) => format!(
                    r"\vphantom{{{op}}}\left\langle{}\middle\vert{}\middle\vert{}\right\rangle",
                    plain(&s),
                    smash(&op),
                    plain(&s)
                ),
            }
        }
        _ => {
            let double = xp_star(parser);
            let l = slots.put(parser.get_arg(name)?);
            let op = slots.put(parser.get_arg(name)?);
            let r = slots.put(parser.get_arg(name)?);
            if star && double {
                format!(
                    r"\left\langle{}\middle\vert{}\middle\vert{}\right\rangle",
                    plain(&l),
                    plain(&op),
                    plain(&r)
                )
            } else if star {
                format!(
                    r"\vphantom{{{l}{op}{r}}}\left\langle{}\middle\vert{}\middle\vert{}\right\rangle",
                    smash(&l),
                    smash(&op),
                    smash(&r)
                )
            } else {
                format!(
                    r"\vphantom{{{op}}}\left\langle{}\middle\vert{}\middle\vert{}\right\rangle",
                    plain(&l),
                    smash(&op),
                    plain(&r)
                )
            }
        }
    })
}

/// physics.sty's `\@matrixquantity` (`\mqty`) and `\smallmatrixquantity`
/// (`\smqty`), `s g o d() d||`: a matrix of the first of `{...}`, `[...]`,
/// `(...)` and `|...|` given, in the brackets those mean (`\mqty*(...)`: in
/// `\lgroup` and `\rgroup`), the others after it as they are; `()` if none.
fn matrix_quantity_source(
    parser: &mut TexParser<'_>,
    name: &str,
    small: bool,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let star = xp_star(parser);
    let group = xp_group(parser, name, slots)?;
    let bracket = xp_brackets(parser, name, slots)?;
    let paren = xp_delimited(parser, '(', ')', slots)?;
    let bar = xp_delimited(parser, '|', '|', slots)?;
    let s = if small { "s" } else { "" };
    let env = if small { "smallmatrix" } else { "matrix" };
    let mut out = String::new();
    if let Some(g) = group {
        out.push_str(&format!(r"\begin{{{env}}}{g}\end{{{env}}} "));
        rest_args(&mut out, bracket, paren, bar);
    } else if let Some(b) = bracket {
        out.push_str(&format!(r"\{s}bmqty{{{b}}} "));
        rest_args(&mut out, None, paren, bar);
    } else if let Some(p) = paren {
        let p_kind = if star { "Pmqty" } else { "pmqty" };
        out.push_str(&format!(r"\{s}{p_kind}{{{p}}}"));
        rest_args(&mut out, None, None, bar);
    } else if let Some(v) = bar {
        out.push_str(&format!(r"\{s}vmqty{{{v}}}"));
    } else {
        out.push_str("()");
    }
    Ok(format!(r"\mathord{{{out}}}"))
}

/// A matrix's size as MathJax reads it (`parseInt`): leading spaces and
/// digits, else "Invalid number".
fn matrix_size(text: &str, exact: bool) -> Result<i64, TexError> {
    let invalid = || TexError::new("InvalidNumber", "Invalid number", &[]);
    let t = if exact { text } else { text.trim_start() };
    let (sign, digits) = match t.strip_prefix(['-', '+']) {
        Some(d) => (if t.starts_with('-') { -1 } else { 1 }, d),
        None => (1, t),
    };
    let n = digits.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 || (exact && n != digits.len()) || (exact && sign == 1 && t.starts_with('+')) {
        return Err(invalid());
    }
    let value: i64 = digits[..n.min(9)].parse().map_err(|_| invalid())?;
    if exact && value.to_string() != digits {
        return Err(invalid());
    }
    Ok(sign * value)
}

/// The error for an expansion longer than `maxBuffer`, before it is made.
fn check_size(parser: &TexParser<'_>, len: usize) -> Result<(), TexError> {
    let max = parser
        .options()
        .get("maxBuffer")
        .and_then(|v| v.as_num())
        .unwrap_or(5.0 * 1024.0) as usize;
    if len > max {
        return Err(TexError::new(
            "MaxBufferSize",
            "MathJax internal buffer size exceeded; is there a recursive macro call?",
            &[],
        ));
    }
    Ok(())
}

/// The length of a `rows` by `cols` matrix whose cells are `cells` long
/// in all: with their `&` and `\\`.
fn grid_len(rows: usize, cols: usize, cells: usize) -> usize {
    rows.saturating_mul(cols.saturating_sub(1))
        .saturating_add(rows.saturating_sub(1).saturating_mul(2))
        .saturating_add(cells)
}

/// The digits of the numbers 1 to `n`, written out.
fn digits_up_to(n: usize) -> usize {
    let (mut total, mut from, mut width) = (0usize, 1usize, 1usize);
    while from <= n {
        let to = from.saturating_mul(10).saturating_sub(1).min(n);
        total = total.saturating_add((to - from + 1).saturating_mul(width));
        if to == n {
            break;
        }
        from = to + 1;
        width += 1;
    }
    total
}

/// physics.sty's `\identitymatrix` (`\imat`, `m`): the cells of the `n` by
/// `n` identity matrix (MathJax's checks of `n`).
fn identity_matrix_source(parser: &mut TexParser<'_>, name: &str) -> Result<String, TexError> {
    let n = matrix_size(&parser.get_arg(name)?, false)?;
    if n <= 1 {
        return Ok("1".to_string());
    }
    let n = n as usize;
    check_size(parser, grid_len(n, n, n.saturating_mul(n)))?;
    Ok((0..n)
        .map(|i| {
            (0..n)
                .map(|j| if i == j { "1" } else { "0" })
                .collect::<Vec<_>>()
                .join("&")
        })
        .collect::<Vec<_>>()
        .join(r"\\"))
}

/// physics.sty's `\xmatrix` (`\xmat`, `s m m m`): the cells of a `rows` by
/// `cols` matrix of the entry, starred with its indices as a subscript
/// (only those of a dimension larger than one).
fn x_matrix_source(
    parser: &mut TexParser<'_>,
    name: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let star = xp_star(parser);
    let entry = parser.get_arg(name)?;
    let rows = matrix_size(&parser.get_arg(name)?, true)?.max(1) as usize;
    let cols = matrix_size(&parser.get_arg(name)?, true)?.max(1) as usize;
    // The cells' length: the entry each, and starred `_{ij}`, the indices
    // of a dimension larger than one.
    let cells = rows.saturating_mul(cols);
    let mut len = cells.saturating_mul(entry.len());
    if star {
        len = len.saturating_add(cells.saturating_mul(3));
        if rows > 1 {
            len = len.saturating_add(cols.saturating_mul(digits_up_to(rows)));
        }
        if cols > 1 {
            len = len.saturating_add(rows.saturating_mul(digits_up_to(cols)));
        }
    }
    check_size(parser, grid_len(rows, cols, len))?;
    let entry = slots.put(entry);
    let cell = |i: usize, j: usize| {
        if !star {
            return entry.clone();
        }
        let mut sub = String::new();
        if rows > 1 {
            sub.push_str(&i.to_string());
        }
        if cols > 1 {
            sub.push_str(&j.to_string());
        }
        format!("{entry}_{{{sub}}}")
    };
    Ok((1..=rows)
        .map(|i| (1..=cols).map(|j| cell(i, j)).collect::<Vec<_>>().join("&"))
        .collect::<Vec<_>>()
        .join(r"\\"))
}

/// physics.sty's `\paulimatrix` (`\pmat`, `m`): the cells of the Pauli
/// matrix its first token names (`0` to `3`, `x`, `y`, `z`; `0` the
/// identity), after the rest of the argument (`\let\argin=#1`).
fn pauli_matrix_source(
    parser: &mut TexParser<'_>,
    name: &str,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let arg = parser.get_arg(name)?;
    let first = match arg.strip_prefix('\\') {
        Some(r) => {
            let letters = r.bytes().take_while(u8::is_ascii_alphabetic).count();
            1 + if letters > 0 {
                letters
            } else {
                r.chars().next().map_or(0, char::len_utf8)
            }
        }
        None => arg.chars().next().map_or(0, char::len_utf8),
    };
    let matrix = match &arg[..first] {
        "0" => r"1&0\\0&1",
        "1" | "x" => r"0&1\\1&0",
        "2" | "y" => r"0&-i\\i&0",
        "3" | "z" => r"1&0\\0&-1",
        _ => "",
    };
    let rest = slots.put(arg.slice_from(first));
    Ok(format!("{rest}{matrix}"))
}

/// physics.sty's `\diagonalmatrix` (`\dmat`) and `\antidiagonalmatrix`
/// (`\admat`), `O{} >{\SplitList{,}}m`: the cells of a matrix with the
/// comma-separated entries (each a `\mqty{...}`) on its diagonal or
/// antidiagonal and the filler elsewhere; one entry is itself, and past
/// eight the others follow the matrix in braces.
fn diagonal_matrix_source(
    parser: &mut TexParser<'_>,
    name: &str,
    anti: bool,
    slots: &mut Slots,
) -> Result<String, TexError> {
    let filler = xp_brackets(parser, name, slots)?.unwrap_or_default();
    let list = parser.get_arg(name)?;
    // `\SplitList{,}`: the items at the top level, spaces trimmed.
    let mut items = Vec::new();
    let (mut depth, mut start) = (0usize, 0);
    let mut chars = list.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                items.push(list.slice(start..i).trim_source());
                start = i + 1;
            }
            _ => {}
        }
    }
    items.push(list.slice_from(start).trim_source());
    // The entries past eight, each in braces, as one text (one slot,
    // however many there are).
    let at = parser.call_span();
    let mut rest = crate::tex::source::Source::default();
    for item in items.split_off(items.len().min(8)) {
        rest.push_str_at("{", at);
        rest.push(&item);
        rest.push_str_at("}", at);
    }
    let after = if rest.is_empty() {
        String::new()
    } else {
        slots.put(rest)
    };
    let items: Vec<String> = items.into_iter().map(|i| slots.put(i)).collect();
    let n = items.len();
    let matrix = if n == 1 {
        items[0].clone()
    } else {
        (0..n)
            .map(|i| {
                (0..n)
                    .map(|j| {
                        let k = if anti { n - 1 - j } else { j };
                        if i == k {
                            format!(r"\mqty{{{}}}", items[i])
                        } else {
                            filler.clone()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("&")
            })
            .collect::<Vec<_>>()
            .join(r"\\")
    };
    Ok(format!("{matrix}{after}"))
}

/// The commands [`physics_tex`] defines.
const TEX_NAMES: &[&str] = &[
    "diffd",
    "differential",
    "dd",
    "variation",
    "var",
    "derivative",
    "dv",
    "partialderivative",
    "pderivative",
    "pdv",
    "functionalderivative",
    "fderivative",
    "fdv",
    "bra",
    "ket",
    "innerproduct",
    "ip",
    "braket",
    "outerproduct",
    "dyad",
    "ketbra",
    "op",
    "expectationvalue",
    "expval",
    "ev",
    "matrixelement",
    "matrixel",
    "mel",
    "matrixquantity",
    "mqty",
    "pmqty",
    "Pmqty",
    "bmqty",
    "vmqty",
    "smallmatrixquantity",
    "smqty",
    "spmqty",
    "sPmqty",
    "sbmqty",
    "svmqty",
    "matrixdeterminant",
    "mdet",
    "smdet",
    "identitymatrix",
    "imat",
    "xmatrix",
    "xmat",
    "zeromatrix",
    "zmat",
    "paulimatrix",
    "pmat",
    "diagonalmatrix",
    "dmat",
    "antidiagonalmatrix",
    "admat",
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
pub(crate) static PHYSICS_TEX: crate::tex::token_map::MacroTable<
    crate::tex::token_map::MacroMethod,
> = &PHYSICS_TEX_ENTRIES;

/// [`PHYSICS_TEX`]'s entries, [`TEX_NAMES`] then [`TRIG`].
static PHYSICS_TEX_ENTRIES: [(&str, crate::tex::token_map::MacroMethod, &[Arg]);
    TEX_NAMES.len() + TRIG.len()] = {
    let mut out = [(
        "",
        physics_tex as crate::tex::token_map::MacroMethod,
        &[] as &[Arg],
    ); TEX_NAMES.len() + TRIG.len()];
    let mut i = 0;
    while i < TEX_NAMES.len() {
        out[i].0 = TEX_NAMES[i];
        i += 1;
    }
    let mut j = 0;
    while j < TRIG.len() {
        out[TEX_NAMES.len() + j].0 = TRIG[j];
        j += 1;
    }
    out
};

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

physics_sty!(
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
