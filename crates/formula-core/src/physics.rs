//! The physics package (physics.sty 1.3, MathJax's `physics` extension):
//! its commands, as physics.sty defines them, by the names MathJax's
//! extension has.
//!
//! physics.sty defines its commands with xparse; each here reads its
//! arguments by the same specification (`s` a star, `t\big` a size, `g` an
//! optional group, `o` an optional `[...]`, `d()` an optional `(...)`) and
//! puts what physics.sty expands it to in its place in the input, read on
//! with the formula, as TeX expands a macro.

use super::{Command, Error, Node, Parser};

/// How physics was loaded, which decides whose commands are used for the
/// names other packages define too, as MathJax decides: by the order the
/// packages were registered in, the first having its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Load {
    /// By the host's configuration (MathJax's `packages`): after base in
    /// the list of packages, so before it, and its commands replace those
    /// of the same name.
    Configured,
    /// By `\require{physics}`: after the packages loaded so far, whose
    /// commands it does not replace; braket, which MathJax loads when one of
    /// its commands is first used, keeps them only if it was loaded first.
    Required { after_braket: bool },
}

/// physics's options, as MathJax's extension has them (physics.sty's
/// package options `arrowdel` and `italicdiff`; `bolddel` and `uprightdiff`
/// are its defaults).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Options {
    /// `\vnabla` (in `\grad`, `\div`, `\curl`) is `\vec{\boldsymbol\nabla}`
    /// rather than `\boldsymbol\nabla`.
    pub(super) arrowdel: bool,
    /// The differential `d` (`\dd`, `\dv`) is italic rather than upright.
    pub(super) italicdiff: bool,
}

impl Options {
    /// Sets option `key` to `value` (`true` or `false`): MathJax's error
    /// for a key the extension does not have or a value of another kind.
    pub(super) fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let flag = match key {
            "arrowdel" => &mut self.arrowdel,
            "italicdiff" => &mut self.italicdiff,
            _ => return Err(format!("Invalid option: {key}")),
        };
        *flag = match value {
            "true" => true,
            "false" => false,
            _ => return Err(format!("Value for key '{key}' is not of the expected type")),
        };
        Ok(())
    }
}

/// The commands of physics that base and ams define too: with physics
/// required, theirs are used.
pub(super) const BASE_NAMES: [&str; 21] = [
    "sin", "sinh", "arcsin", "cos", "cosh", "arccos", "tan", "tanh", "arctan", "csc", "sec", "cot",
    "coth", "exp", "log", "ln", "det", "Pr", "Re", "Im", "div",
];

/// The commands of physics that braket defines too.
pub(super) const BRAKET_NAMES: [&str; 3] = ["bra", "ket", "braket"];

/// Whether physics, loaded as `load`, has its way for `name`.
pub(super) fn wins(name: &str, load: Load) -> bool {
    match load {
        Load::Configured => true,
        Load::Required { after_braket } => {
            !BASE_NAMES.contains(&name) && !(after_braket && BRAKET_NAMES.contains(&name))
        }
    }
}

/// physics's command `\name`, if it has one and it is used (loaded as
/// `load`).
pub(super) fn command(name: &str, load: Load) -> Option<Command> {
    let command: Command = match name {
        // Section 2.1: automatic bracing.
        "quantity" | "qty" => |p, _, at| {
            let source = p.quantity()?;
            p.physics_expand(at, &source)
        },
        "pqty" | "bqty" | "vqty" | "Bqty" | "absolutevalue" | "abs" | "norm" => |p, name, at| {
            let (open, close) = match name {
                "pqty" => ("(", ")"),
                "bqty" => (r"\lbrack", r"\rbrack"),
                "vqty" | "absolutevalue" | "abs" => (r"\lvert", r"\rvert"),
                "Bqty" => (r"\lbrace", r"\rbrace"),
                _ => (r"\lVert", r"\rVert"),
            };
            let (star, size) = p.xp_braces_options();
            let body = p.raw_command_arg()?;
            let source = braces(star, size, open, close, &body);
            p.physics_expand(at, &source)
        },
        "order" => |p, _, at| {
            let (star, size) = p.xp_braces_options();
            let body = p.raw_command_arg()?;
            let source = fbraces(star, size, "(", ")", r"\mathcal{O}", &body);
            p.physics_expand(at, &source)
        },
        "evaluated" | "eval" => |p, _, at| {
            let source = p.evaluated()?;
            p.physics_expand(at, &source)
        },
        "commutator" | "comm" | "anticommutator" | "acomm" | "poissonbracket" | "pb" => {
            |p, name, at| {
                let (open, close) = if name.starts_with("comm") {
                    (r"\lbrack", r"\rbrack")
                } else {
                    (r"\lbrace", r"\rbrace")
                };
                let (star, size) = p.xp_braces_options();
                let a = p.raw_command_arg()?;
                let b = p.raw_command_arg()?;
                let source = braces(star, size, open, close, &format!("{a},{b}"));
                p.physics_expand(at, &source)
            }
        }
        // Section 2.2: vector notation.
        "vectorbold" | "vb" | "vectorarrow" | "va" | "vectorunit" | "vu" => |p, name, at| {
            let star = p.xp_star();
            let arg = p.raw_command_arg()?;
            let source = match (name, star) {
                ("vectorbold" | "vb", true) => format!(r"\boldsymbol{{{arg}}}"),
                ("vectorbold" | "vb", false) => format!(r"\mathbf{{{arg}}}"),
                ("vectorarrow" | "va", true) => format!(r"\vec{{\boldsymbol{{{arg}}}}}"),
                ("vectorarrow" | "va", false) => format!(r"\vec{{\mathbf{{{arg}}}}}"),
                (_, true) => format!(r"\boldsymbol{{\hat{{{arg}}}}}"),
                (_, false) => format!(r"\mathbf{{\hat{{{arg}}}}}"),
            };
            p.physics_expand(at, &source)
        },
        // physics.sty's `bolddel`, or `arrowdel`.
        "vnabla" | "gradientnabla" => |p, _, at| {
            let source = if p.operators.borrow().physics_options.arrowdel {
                r"\vec{\boldsymbol\nabla}"
            } else {
                r"\boldsymbol\nabla"
            };
            p.physics_expand(at, source)
        },
        "dotproduct" | "vdot" => |p, _, at| p.physics_expand(at, r"\boldsymbol\cdot"),
        "crossproduct" | "cross" | "cp" => |p, _, at| p.physics_expand(at, r"\boldsymbol\times"),
        // The commands physics.sty renames (MathJax's `divsymbol` is
        // physics2's name for `\divisionsymbol`).
        "divisionsymbol" | "divsymbol" => |p, _, at| p.physics_expand(at, r"\mathbin{÷}"),
        "real" => |p, _, at| p.physics_expand(at, "ℜ"),
        "imaginary" => |p, _, at| p.physics_expand(at, "ℑ"),
        "gradient" | "grad" | "laplacian" => |p, name, at| {
            let op = if name == "laplacian" {
                r"\nabla^2"
            } else {
                r"\vnabla"
            };
            let source = p.operator_application(op)?;
            p.physics_expand(at, &source)
        },
        "divergence" | "div" | "curl" => |p, name, at| {
            let op = if name == "curl" {
                r"\vnabla \cross"
            } else {
                r"\vnabla \vdot"
            };
            let source = p.vector_operator(op)?;
            p.physics_expand(at, &source)
        },
        // Section 2.3: operators.
        name if trig_operator(name).is_some() => |p, name, at| {
            let op = trig_operator(name).expect("a trig operator");
            let source = p.trig_braces(&op)?;
            p.physics_expand(at, &source)
        },
        "exp" | "det" | "Pr" | "tr" | "Tr" | "Res" => |p, name, at| {
            let op = match name {
                "tr" => r"\operatorname{tr}".to_string(),
                "Tr" => r"\operatorname{Tr}".to_string(),
                "Res" => r"\operatorname{Res}".to_string(),
                other => format!(r"\operatorname{{{other}}}"),
            };
            let source = p.op_braces(&op)?;
            p.physics_expand(at, &source)
        },
        "trace" | "Trace" | "rank" | "erf" | "Residue" => |p, name, at| {
            let text = match name {
                "trace" => "tr",
                "Trace" => "Tr",
                "Residue" => "Res",
                other => other,
            };
            p.physics_expand(at, &format!(r"\operatorname{{{text}}}"))
        },
        "principalvalue" | "pv" | "PV" => |p, name, at| {
            let symbol = if name == "PV" {
                r"\mathrm{P.V.}"
            } else {
                r"\mathcal{P}"
            };
            let source = match p.xp_group()? {
                Some(arg) => format!(r"{symbol}\mathord{{{arg}}}"),
                None => symbol.to_string(),
            };
            p.physics_expand(at, &source)
        },
        "Re" | "Im" => |p, name, at| {
            let op = format!(r"\operatorname{{{name}}}");
            let source = match p.xp_group()? {
                Some(arg) => fbraces(false, None, r"\lbrace", r"\rbrace", &op, &arg),
                None => op,
            };
            p.physics_expand(at, &source)
        },
        // The operators physics.sty renames before redefining them.
        name if renamed_operator(name).is_some() => |p, name, at| {
            let text = renamed_operator(name).expect("a renamed operator");
            p.physics_expand(at, &format!(r"\operatorname{{{text}}}"))
        },
        // Section 2.4: quick quad text.
        "qqtext" | "qq" => |p, _, at| {
            let star = p.xp_star();
            let text = p.raw_command_arg()?;
            p.physics_expand(at, &qq(star, &text))
        },
        "qcomma" | "qc" => |p, _, at| p.physics_expand(at, r",\quad"),
        name if quick_quad_word(name).is_some() => |p, name, at| {
            let word = quick_quad_word(name).expect("a quick quad word");
            let star = p.xp_star();
            p.physics_expand(at, &qq(star, word))
        },
        _ => return None,
    };
    wins(name, load).then_some(command)
}

/// The operators physics.sty gives automatic parentheses (`\trigbraces`),
/// by name: their text.
fn trig_operator(name: &str) -> Option<String> {
    const NAMES: [&str; 26] = [
        "sin", "cos", "tan", "csc", "sec", "cot", "arcsin", "arccos", "arctan", "arccsc", "arcsec",
        "arccot", "asin", "acos", "atan", "acsc", "asec", "acot", "sinh", "cosh", "tanh", "csch",
        "sech", "coth", "log", "ln",
    ];
    NAMES
        .contains(&name)
        .then(|| format!(r"\operatorname{{{name}}}"))
}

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

/// physics.sty's `\qqtext`: `text` with a \quad after it, and before it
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

impl Parser {
    /// Puts `source` in place of the command from `at`, as its expansion,
    /// and reads the first atom of it.
    fn physics_expand(&mut self, at: usize, source: &str) -> Result<Node, Error> {
        self.splice(at, source)?;
        self.parse_atom()
    }

    /// xparse's `s`: a star.
    fn xp_star(&mut self) -> bool {
        self.skip_ws();
        let star = self.peek() == Some('*');
        if star {
            self.bump();
        }
        star
    }

    /// xparse's `t\big t\Big t\bigg t\Bigg`, as physics.sty tests them in
    /// turn: the size given, if one.
    fn xp_size(&mut self) -> Option<&'static str> {
        let mut size = None;
        for name in ["big", "Big", "bigg", "Bigg"] {
            self.skip_ws();
            if self.eat_command(name) {
                size = Some(name);
            }
        }
        size
    }

    /// `\@braces`'s `s t\big t\Big t\bigg t\Bigg`, which the commands
    /// built on it take before their argument (their `l`).
    fn xp_braces_options(&mut self) -> (bool, Option<&'static str>) {
        let star = self.xp_star();
        (star, self.xp_size())
    }

    /// xparse's `g`: a group, if one is next.
    fn xp_group(&mut self) -> Result<Option<String>, Error> {
        self.skip_ws();
        if self.peek() == Some('{') {
            self.parse_raw_arg().map(Some)
        } else {
            Ok(None)
        }
    }

    /// xparse's `o`: `[...]`, if next.
    fn xp_brackets(&mut self) -> Result<Option<String>, Error> {
        Ok(self.optional_arg()?.map(|(text, _)| text))
    }

    /// xparse's `d<open><close>`: what is between `open` and the `close`
    /// that matches it (outside groups; nested pairs when they differ), if
    /// `open` is next.
    fn xp_delimited(&mut self, open: char, close: char) -> Result<Option<String>, Error> {
        let before = self.pos;
        self.skip_ws();
        if self.peek() != Some(open) {
            self.pos = before;
            return Ok(None);
        }
        let at = self.pos;
        self.bump();
        let start = self.pos;
        let (mut groups, mut nested) = (0usize, 0usize);
        while let Some(c) = self.peek() {
            match c {
                '\\' => {
                    self.bump();
                }
                '{' => groups += 1,
                '}' => groups = groups.saturating_sub(1),
                c if c == close && groups == 0 && nested == 0 => {
                    let text = self.src[start..self.pos].to_string();
                    self.bump();
                    return Ok(Some(text));
                }
                c if c == close && groups == 0 => nested -= 1,
                c if c == open && open != close && groups == 0 => nested += 1,
                _ => {}
            }
            self.bump();
        }
        Err(Error::parse(format!("missing '{close}'"), at))
    }

    /// physics.sty's `\@quantity` (`t\big t\Big t\bigg t\Bigg g o d() d||`):
    /// the first of `{...}`, `[...]`, `(...)` and `|...|` given sized by
    /// its content, the others after it as they are; `()` if none.
    fn quantity(&mut self) -> Result<String, Error> {
        let size = self.xp_size();
        let brace = self.xp_group()?;
        let bracket = self.xp_brackets()?;
        let paren = self.xp_delimited('(', ')')?;
        let bar = self.xp_delimited('|', '|')?;
        let (left, right) = match size {
            Some(size) => (format!(r"\{size}l"), format!(r"\{size}r")),
            None => (r"\left".to_string(), r"\right".to_string()),
        };
        let mut out = String::new();
        let rest = |out: &mut String,
                    bracket: Option<String>,
                    paren: Option<String>,
                    bar: Option<String>| {
            if let Some(b) = bracket {
                out.push_str(&format!("[{b}]"));
            }
            if let Some(p) = paren {
                out.push_str(&format!("({p})"));
            }
            if let Some(v) = bar {
                out.push_str(&format!("|{v}|"));
            }
        };
        if let Some(brace) = brace {
            out.push_str(&format!(r"{left}\lbrace {brace}{right}\rbrace "));
            rest(&mut out, bracket, paren, bar);
        } else if let Some(bracket) = bracket {
            out.push_str(&format!(r"{left}[{bracket}{right}] "));
            rest(&mut out, None, paren, bar);
        } else if let Some(paren) = paren {
            out.push_str(&format!(r"{left}({paren}{right}) "));
            rest(&mut out, None, None, bar);
        } else if let Some(bar) = bar {
            out.push_str(&format!(r"{left}\lvert{{{bar}}}{right}\rvert "));
        } else {
            out.push_str("()");
        }
        Ok(format!("{{{out}}}"))
    }

    /// physics.sty's `\evaluated` (`s g d[| d(|`): the expression, sized to
    /// it and at least to an integral, and a bar sized with it.
    fn evaluated(&mut self) -> Result<String, Error> {
        let star = self.xp_star();
        let group = self.xp_group()?;
        let bracket = self.xp_delimited('[', '|')?;
        let paren = self.xp_delimited('(', '|')?;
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

    /// physics.sty's `\gradient` and `\laplacian` (`g o d()`): `op`, then
    /// its argument.
    fn operator_application(&mut self, op: &str) -> Result<String, Error> {
        let group = self.xp_group()?;
        let bracket = self.xp_brackets()?;
        let paren = self.xp_delimited('(', ')')?;
        Ok(match (group, bracket, paren) {
            (Some(g), bracket, paren) => {
                let mut out = format!("{op} {g}");
                if let Some(b) = bracket {
                    out.push_str(&format!("[{b}]"));
                }
                if let Some(p) = paren {
                    out.push_str(&format!("({p})"));
                }
                out
            }
            (None, Some(b), paren) => {
                let mut out = fbraces(false, None, r"\lbrack", r"\rbrack", op, &b);
                if let Some(p) = paren {
                    out.push_str(&format!("({p})"));
                }
                out
            }
            (None, None, Some(p)) => fbraces(false, None, "(", ")", op, &p),
            (None, None, None) => op.to_string(),
        })
    }

    /// physics.sty's `\divergence` and `\curl` (`g o d()`): `op`, then its
    /// argument as a `\quantity`.
    fn vector_operator(&mut self, op: &str) -> Result<String, Error> {
        let group = self.xp_group()?;
        let bracket = self.xp_brackets()?;
        let paren = self.xp_delimited('(', ')')?;
        Ok(match (group, bracket, paren) {
            (Some(g), bracket, paren) => {
                let mut out = format!("{op} {g}");
                if let Some(b) = bracket {
                    out.push_str(&format!("[{b}]"));
                }
                if let Some(p) = paren {
                    out.push_str(&format!("({p})"));
                }
                out
            }
            (None, Some(b), paren) => {
                let mut out = format!(r"{op} \quantity[{b}]");
                if let Some(p) = paren {
                    out.push_str(&format!("({p})"));
                }
                out
            }
            (None, None, Some(p)) => format!(r"{op} \quantity({p})"),
            (None, None, None) => op.to_string(),
        })
    }

    /// physics.sty's `\trigbraces` (`o d()`): `op`, with `[power]` a power
    /// of it before `(argument)`, the argument in parentheses sized to it;
    /// without one, `[...]` stays as it is.
    fn trig_braces(&mut self, op: &str) -> Result<String, Error> {
        let power = self.xp_brackets()?;
        let paren = self.xp_delimited('(', ')')?;
        Ok(match (power, paren) {
            (power, Some(p)) => {
                let power = power.map(|n| format!("^{{{n}}}")).unwrap_or_default();
                format!("{op}{power}{}", argument(&p))
            }
            (Some(b), None) => format!("{op}[{b}]"),
            (None, None) => op.to_string(),
        })
    }

    /// physics.sty's `\opbraces` (`g o d()`): `op`, then the first of
    /// `{...}`, `[...]` and `(...)` given as its argument, sized to it, the
    /// others after it as they are.
    fn op_braces(&mut self, op: &str) -> Result<String, Error> {
        let group = self.xp_group()?;
        let bracket = self.xp_brackets()?;
        let paren = self.xp_delimited('(', ')')?;
        Ok(match (group, bracket, paren) {
            (Some(g), bracket, paren) => {
                let mut out = fbraces(false, None, r"\lbrace", r"\rbrace", op, &g);
                if let Some(b) = bracket {
                    out.push_str(&format!("[{b}]"));
                }
                if let Some(p) = paren {
                    out.push_str(&format!("({p})"));
                }
                out
            }
            (None, Some(b), paren) => {
                let mut out = fbraces(false, None, r"\lbrack", r"\rbrack", op, &b);
                if let Some(p) = paren {
                    out.push_str(&format!("({p})"));
                }
                out
            }
            (None, None, Some(p)) => fbraces(false, None, "(", ")", op, &p),
            (None, None, None) => op.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MathJax's physics commands of sections 2.1 to 2.4 (automatic
    /// bracing, vectors, operators, quick quad text).
    const MATHJAX_NAMES: &[&str] = &[
        "quantity",
        "qty",
        "pqty",
        "bqty",
        "vqty",
        "Bqty",
        "absolutevalue",
        "abs",
        "norm",
        "evaluated",
        "eval",
        "order",
        "commutator",
        "comm",
        "anticommutator",
        "acomm",
        "poissonbracket",
        "pb",
        "dotproduct",
        "vdot",
        "crossproduct",
        "cross",
        "cp",
        "gradientnabla",
        "divsymbol",
        "divisionsymbol",
        "real",
        "imaginary",
        "vnabla",
        "vectorbold",
        "vb",
        "vectorarrow",
        "va",
        "vectorunit",
        "vu",
        "gradient",
        "grad",
        "divergence",
        "div",
        "curl",
        "laplacian",
        "sin",
        "sinh",
        "arcsin",
        "asin",
        "cos",
        "cosh",
        "arccos",
        "acos",
        "tan",
        "tanh",
        "arctan",
        "atan",
        "csc",
        "csch",
        "arccsc",
        "acsc",
        "sec",
        "sech",
        "arcsec",
        "asec",
        "cot",
        "coth",
        "arccot",
        "acot",
        "exp",
        "log",
        "ln",
        "det",
        "Pr",
        "tr",
        "trace",
        "Tr",
        "Trace",
        "rank",
        "erf",
        "Residue",
        "Res",
        "principalvalue",
        "pv",
        "PV",
        "Re",
        "Im",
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
        "qqtext",
        "qq",
        "qcomma",
        "qc",
        "qcc",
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
    ];

    #[test]
    fn has_mathjax_commands() {
        for name in MATHJAX_NAMES {
            assert!(command(name, Load::Configured).is_some(), "{name}");
        }
    }

    #[test]
    fn names_base_defines_too_are_listed() {
        // With physics required, base's commands are used for the names it
        // defines too: exactly those of BASE_NAMES (and braket's).
        for name in MATHJAX_NAMES {
            let known = match crate::parser::parse(&format!("\\{name}")) {
                Err(Error::Parse { message, .. }) => !message.starts_with("unknown command"),
                _ => true,
            };
            let listed = BASE_NAMES.contains(name) || BRAKET_NAMES.contains(name);
            assert_eq!(known, listed, "{name}");
        }
    }
}
