//! mhchemParser 4.2.1's `_mhchemTexify` (`mhchemParser.ts`): writes the
//! parts [`super::parser`] reads as TeX, and `mhchemParser.toTex`.

use super::parser::{self, Error, Machine, Parsed};
use crate::stack::{Calls, Frame, Out};
use crate::tex::regexp::RegExp;

const SIGN: &RegExp = crate::tex::regexp::compiled(r"^[+\-]");
const SCRIPT: &RegExp = crate::tex::regexp::compiled(r"[\^_]");

/// `mhchemParser.toTex(input, type)`: `input` in the `type` machine
/// (`tex`, `ce` or `pu`), as TeX. The TeX may be at most `limit` long (not
/// mhchemParser's: a part is written twice in places, so nested parts
/// would otherwise make it exponentially long); its parse nests at most
/// `depth` deep (see [`parser::go`]).
#[cfg(test)]
pub(crate) fn to_tex(
    input: &str,
    type_: &'static str,
    limit: usize,
    depth: usize,
) -> Result<String, Error> {
    let machine = super::machines::named(type_);
    crate::stack::run(|calls| async move {
        let parsed = parser::go(Some(input), machine, depth, &calls).await?;
        Texify {
            limit,
            compact: false,
            calls,
        }
        .go(&parsed, type_ != "tex")
        .await
    })
}

/// [`to_tex`], each fraction's `\mathchoice{\textstyle X}{X}{X}{X}` written
/// `\mhchemtextchoice{X}`, which sets the same (not mhchemParser's: a
/// `\pu`'s fractions nest, the ones before each in its numerator, so its
/// TeX written four times is 4^n times as long for n fractions).
pub(crate) fn to_tex_compact(
    input: &str,
    machine: &'static Machine,
    limit: usize,
    depth: usize,
) -> Result<String, Error> {
    // A stack of calls of its own: the parse and its TeX nest as deep as
    // the input, and TeX is parsed only once they are done.
    crate::stack::run(|calls| async move {
        let parsed = parser::go(Some(input), machine, depth, &calls).await?;
        Texify {
            limit,
            compact: true,
            calls,
        }
        .go(&parsed, machine.name != "tex")
        .await
    })
}

/// The writer, with the bound on what it writes.
struct Texify {
    limit: usize,
    /// Fractions as `\mhchemtextchoice{X}` (see [`to_tex_compact`]).
    compact: bool,
    /// The stack of calls its parts are written on.
    calls: Calls,
}

/// The error for TeX past the bound.
fn too_long() -> Error {
    (
        "MaxBufferSize",
        "MathJax internal buffer size exceeded; is there a recursive macro call?".into(),
    )
}

impl Texify {
    /// `\mathchoice{\textstyle X}{X}{X}{X}`, as mhchemParser writes it, or
    /// `\mhchemtextchoice{X}`.
    fn text_choice(&self, x: &str) -> String {
        if self.compact {
            format!("\\mhchemtextchoice{{{x}}}")
        } else {
            format!("\\mathchoice{{\\textstyle{x}}}{{{x}}}{{{x}}}{{{x}}}")
        }
    }

    fn check(&self, s: &str) -> Result<(), Error> {
        if s.len() > self.limit {
            Err(too_long())
        } else {
            Ok(())
        }
    }

    /// `go(input, addOuterBraces)`.
    async fn go(&self, input: &[Parsed], add_outer_braces: bool) -> Result<String, Error> {
        // Nothing to write: no call.
        if input.is_empty() {
            return Ok(String::new());
        }
        self.calls
            .call_with(|out| self.go_frame(input, add_outer_braces, out))
            .await
    }

    /// [`Texify::write`]'s frame on the stack of calls (made by a
    /// function of its own, as `write` calls [`Texify::go`], which calls
    /// it).
    fn go_frame<'a>(
        &'a self,
        input: &'a [Parsed],
        add_outer_braces: bool,
        out: Out<Result<String, Error>>,
    ) -> Frame<'a> {
        self.calls
            .frame(|| async move { out.set(self.write(input, add_outer_braces).await) })
    }

    /// `_go(input, addOuterBraces)`'s body.
    async fn write(&self, input: &[Parsed], add_outer_braces: bool) -> Result<String, Error> {
        let mut res = String::new();
        let mut cee = false;
        for inputi in input {
            match inputi {
                Parsed::Str(s) => res.push_str(s),
                _ => {
                    res.push_str(&self.go2(inputi).await?);
                    if matches!(inputi, Parsed::P1("1st-level escape", _)) {
                        cee = true;
                    }
                }
            }
            self.check(&res)?;
        }
        if add_outer_braces && !cee && !res.is_empty() {
            res = format!("{{{res}}}");
        }
        Ok(res)
    }

    /// `_goInner(input)`.
    async fn inner(&self, input: &[Parsed]) -> Result<String, Error> {
        self.go(input, false).await
    }

    /// `_go2(buf)`.
    async fn go2(&self, buf: &Parsed) -> Result<String, Error> {
        let res = match buf {
            Parsed::Chemfive(c) => {
                let mut res = String::new();
                let mut a = self.inner(&c.a).await?;
                let b = self.inner(&c.b).await?;
                let p = self.inner(&c.p).await?;
                let mut o = self.inner(&c.o).await?;
                let q = self.inner(&c.q).await?;
                let d = self.inner(&c.d).await?;
                // a
                if !a.is_empty() {
                    if SIGN.test(&a) {
                        a = format!("{{{a}}}");
                    }
                    res += &a;
                    res += "\\,";
                }
                // b and p
                if !b.is_empty() || !p.is_empty() {
                    res += "{\\vphantom{A}}";
                    res += &format!("^{{\\hphantom{{{b}}}}}_{{\\hphantom{{{p}}}}}");
                    res += "\\mkern-1.5mu";
                    res += "{\\vphantom{A}}";
                    res += &format!("^{{\\smash[t]{{\\vphantom{{2}}}}\\llap{{{b}}}}}");
                    res += &format!("_{{\\vphantom{{2}}\\llap{{\\smash[t]{{{p}}}}}}}");
                }
                // o
                if !o.is_empty() {
                    if SIGN.test(&o) {
                        o = format!("{{{o}}}");
                    }
                    res += &o;
                }
                // q and d
                match c.d_type {
                    Some("kv") => {
                        if !d.is_empty() || !q.is_empty() {
                            res += "{\\vphantom{A}}";
                        }
                        if !d.is_empty() {
                            res += &format!("^{{{d}}}");
                        }
                        if !q.is_empty() {
                            res += &format!("_{{\\smash[t]{{{q}}}}}");
                        }
                    }
                    Some("oxidation") => {
                        if !d.is_empty() {
                            res += "{\\vphantom{A}}";
                            res += &format!("^{{{d}}}");
                        }
                        if !q.is_empty() {
                            res += "{\\vphantom{A}}";
                            res += &format!("_{{\\smash[t]{{{q}}}}}");
                        }
                    }
                    _ => {
                        if !q.is_empty() {
                            res += "{\\vphantom{A}}";
                            res += &format!("_{{\\smash[t]{{{q}}}}}");
                        }
                        if !d.is_empty() {
                            res += "{\\vphantom{A}}";
                            res += &format!("^{{{d}}}");
                        }
                    }
                }
                res
            }
            Parsed::P1("rm", p1) => format!("\\mathrm{{{p1}}}"),
            Parsed::P1("text", p1) => {
                if SCRIPT.test(p1) {
                    // `replace` with a string: the first only.
                    let p1 = p1.replacen(' ', "~", 1).replacen('-', "\\text{-}", 1);
                    format!("\\mathrm{{{p1}}}")
                } else {
                    format!("\\text{{{p1}}}")
                }
            }
            Parsed::P1("roman numeral", p1) => format!("\\mathrm{{{p1}}}"),
            Parsed::P1List("state of aggregation", p1) => {
                format!("\\mskip2mu {}", self.inner(p1).await?)
            }
            Parsed::P1List("state of aggregation subscript", p1) => {
                format!("\\mskip1mu {}", self.inner(p1).await?)
            }
            Parsed::Bond(kind) => match get_bond(kind) {
                Some(res) => res.to_string(),
                None => return Err(bug_t()),
            },
            Parsed::P1P2("frac", p1, p2) => {
                let c = format!("\\frac{{{p1}}}{{{p2}}}");
                self.text_choice(&c)
            }
            Parsed::P1P2List("pu-frac", p1, p2) => {
                let d = format!(
                    "\\frac{{{}}}{{{}}}",
                    self.inner(p1).await?,
                    self.inner(p2).await?
                );
                self.text_choice(&d)
            }
            Parsed::P1("tex-math", p1) => format!("{p1} "),
            Parsed::P1P2List(kind @ ("frac-ce" | "overset" | "underset"), p1, p2) => {
                let name = match *kind {
                    "frac-ce" => "frac",
                    k => k,
                };
                format!(
                    "\\{name}{{{}}}{{{}}}",
                    self.inner(p1).await?,
                    self.inner(p2).await?
                )
            }
            Parsed::P1P2List("underbrace", p1, p2) => {
                format!(
                    "\\underbrace{{{}}}_{{{}}}",
                    self.inner(p1).await?,
                    self.inner(p2).await?
                )
            }
            Parsed::Color(color1, color2) => {
                format!("{{\\color{{{color1}}}{{{}}}}}", self.inner(color2).await?)
            }
            Parsed::Color0(color) => format!("\\color{{{color}}}"),
            Parsed::Arrow(r, rd, rq) => {
                let rd = self.inner(rd).await?;
                let rq = self.inner(rq).await?;
                let mut arrow = get_arrow(r).ok_or_else(bug_t)?.to_string();
                if !rd.is_empty() || !rq.is_empty() {
                    if matches!(r.as_str(), "<=>" | "<=>>" | "<<=>" | "<-->") {
                        // arrows that cannot stretch correctly yet,
                        // https://github.com/mathjax/MathJax/issues/1491
                        arrow = format!("\\long{arrow}");
                        if !rd.is_empty() {
                            arrow = format!("\\overset{{{rd}}}{{{arrow}}}");
                        }
                        if !rq.is_empty() {
                            if r == "<-->" {
                                arrow = format!("\\underset{{\\lower2mu{{{rq}}}}}{{{arrow}}}");
                            } else {
                                // align with ->[][under]
                                arrow = format!("\\underset{{\\lower6mu{{{rq}}}}}{{{arrow}}}");
                            }
                        }
                        arrow = format!(" {{}}\\mathrel{{{arrow}}}{{}} ");
                    } else {
                        if !rq.is_empty() {
                            arrow += &format!("[{{{rq}}}]");
                        }
                        arrow += &format!("{{{rd}}}");
                        arrow = format!(" {{}}\\mathrel{{\\x{arrow}}}{{}} ");
                    }
                } else {
                    arrow = format!(" {{}}\\mathrel{{\\long{arrow}}}{{}} ");
                }
                arrow
            }
            Parsed::Operator(kind) => get_operator(kind).ok_or_else(bug_t)?.to_string(),
            // &, \\, \hline
            Parsed::P1("1st-level escape", p1) => format!("{p1} "),
            Parsed::Type(type_) => match *type_ {
                "space" => " ",
                "tinySkip" => "\\mkern2mu",
                "entitySkip" => "~",
                "pu-space-1" => "~",
                "pu-space-2" => "\\mkern3mu ",
                "1000 separator" => "\\mkern2mu ",
                "commaDecimal" => "{,}",
                "hyphen" => "\\text{-}",
                "addition compound" => "\\,{\\cdot}\\,",
                "electron dot" => "\\mkern1mu \\bullet\\mkern1mu ",
                "KV x" => "{\\times}",
                "prime" => "\\prime ",
                "cdot" => "\\cdot ",
                "tight cdot" => "\\mkern1mu{\\cdot}\\mkern1mu ",
                "times" => "\\times ",
                "circa" => "{\\sim}",
                "^" => "uparrow",
                "v" => "downarrow",
                "ellipsis" => "\\ldots ",
                "/" => "/",
                " / " => "\\,/\\,",
                // Missing mhchemTexify rule or unknown MhchemParser output
                _ => return Err(bug_t()),
            }
            .to_string(),
            Parsed::P1("comma enumeration L", p1) => format!("{{{p1}}}\\mkern6mu "),
            Parsed::P1("comma enumeration M", p1) => format!("{{{p1}}}\\mkern3mu "),
            Parsed::P1("comma enumeration S", p1) => format!("{{{p1}}}\\mkern1mu "),
            _ => return Err(bug_t()),
        };
        self.check(&res)?;
        Ok(res)
    }
}

/// mhchemParser's `MhchemBugT`.
fn bug_t() -> Error {
    ("MhchemBugT", "mhchem bug T. Please report.".into())
}

/// `_getArrow(a)`.
fn get_arrow(a: &str) -> Option<&'static str> {
    Some(match a {
        "->" | "\u{2192}" | "\u{27F6}" => "rightarrow",
        "<-" => "leftarrow",
        "<->" => "leftrightarrow",
        "<-->" => "leftrightarrows",
        "<=>" | "\u{21CC}" => "rightleftharpoons",
        "<=>>" => "Rightleftharpoons",
        "<<=>" => "Leftrightharpoons",
        _ => return None,
    })
}

/// `_getBond(a)`.
fn get_bond(a: &str) -> Option<&'static str> {
    Some(match a {
        "-" | "1" => "{-}",
        "=" | "2" => "{=}",
        "#" | "3" => "{\\equiv}",
        "~" => "{\\tripledash}",
        "~-" => "{\\rlap{\\lower.1em{-}}\\raise.1em{\\tripledash}}",
        "~=" | "~--" => "{\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{\\tripledash}}-}",
        "-~-" => "{\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{-}}\\tripledash}",
        "..." => "{{\\cdot}{\\cdot}{\\cdot}}",
        "...." => "{{\\cdot}{\\cdot}{\\cdot}{\\cdot}}",
        "->" => "{\\rightarrow}",
        "<-" => "{\\leftarrow}",
        "<" => "{<}",
        ">" => "{>}",
        _ => return None,
    })
}

/// `_getOperator(a)`.
fn get_operator(a: &str) -> Option<&'static str> {
    Some(match a {
        "+" => " {}+{} ",
        "-" => " {}-{} ",
        "=" => " {}={} ",
        "<" => " {}<{} ",
        ">" => " {}>{} ",
        "<<" => " {}\\ll{} ",
        ">>" => " {}\\gg{} ",
        "\\pm" => " {}\\pm{} ",
        "\\approx" | "$\\approx$" => " {}\\approx{} ",
        "v" | "(v)" => " \\downarrow{} ",
        "^" | "(^)" => " \\uparrow{} ",
        _ => return None,
    })
}
