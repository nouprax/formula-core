//! Stage-2 lowering (incremental & strict) for `physics`, `bussproofs` (`prooftree`),
//! `amscd` (`CD`), `empheq` side delimiters, `textcomp`, `\mmlToken`, `\breakAlign`,
//! `\hdotsfor`, and `\penalty`.

use std::sync::Arc;

use super::*;
use crate::cst::CstNode;
use crate::semantic::{ColSpec, InferenceSpec, ProofLineSpec, StrokeKind};

// ============================================================================
// `textcomp` (all 117 symbols from `textcomp/mappings.rs`)
// ============================================================================

pub(crate) fn textcomp_symbol(name: &str) -> Option<&'static str> {
    match name {
        "textasciicircum" => Some("^"),
        "textasciitilde" => Some("~"),
        "textasteriskcentered" => Some("*"),
        "textbackslash" => Some("\\"),
        "textbar" => Some("|"),
        "textbraceleft" => Some("{"),
        "textbraceright" => Some("}"),
        "textbullet" => Some("•"),
        "textdagger" => Some("†"),
        "textdaggerdbl" => Some("‡"),
        "textellipsis" => Some("…"),
        "textemdash" => Some("—"),
        "textendash" => Some("–"),
        "textexclamdown" => Some("¡"),
        "textgreater" => Some(">"),
        "textless" => Some("<"),
        "textordfeminine" => Some("ª"),
        "textordmasculine" => Some("º"),
        "textparagraph" => Some("¶"),
        "textperiodcentered" => Some("·"),
        "textquestiondown" => Some("¿"),
        "textquotedblleft" => Some("“"),
        "textquotedblright" => Some("”"),
        "textquoteleft" => Some("‘"),
        "textquoteright" => Some("’"),
        "textsection" => Some("§"),
        "textunderscore" => Some("_"),
        "textvisiblespace" => Some("␣"),
        "textacutedbl" => Some("˝"),
        "textasciiacute" => Some("´"),
        "textasciibreve" => Some("˘"),
        "textasciicaron" => Some("ˇ"),
        "textasciidieresis" => Some("¨"),
        "textasciimacron" => Some("¯"),
        "textgravedbl" => Some("˵"),
        "texttildelow" => Some("˷"),
        "textbaht" => Some("฿"),
        "textcent" => Some("¢"),
        "textcolonmonetary" => Some("₡"),
        "textcurrency" => Some("¤"),
        "textdollar" => Some("$"),
        "textdong" => Some("₫"),
        "texteuro" => Some("€"),
        "textflorin" => Some("ƒ"),
        "textguarani" => Some("₲"),
        "textlira" => Some("₤"),
        "textnaira" => Some("₦"),
        "textpeso" => Some("₱"),
        "textsterling" => Some("£"),
        "textwon" => Some("₩"),
        "textyen" => Some("¥"),
        "textcircledP" => Some("℗"),
        "textcompwordmark" => Some("\u{200c}"),
        "textcopyleft" => Some("🄯"),
        "textcopyright" => Some("©"),
        "textregistered" => Some("®"),
        "textservicemark" => Some("℠"),
        "texttrademark" => Some("™"),
        "textbardbl" => Some("‖"),
        "textbigcircle" => Some("◯"),
        "textblank" => Some("␢"),
        "textbrokenbar" => Some("¦"),
        "textdiscount" => Some("⁒"),
        "textestimated" => Some("℮"),
        "textinterrobang" => Some("‽"),
        "textinterrobangdown" => Some("⸘"),
        "textmusicalnote" => Some("♪"),
        "textnumero" => Some("№"),
        "textopenbullet" => Some("◦"),
        "textpertenthousand" => Some("‱"),
        "textperthousand" => Some("‰"),
        "textrecipe" => Some("℞"),
        "textreferencemark" => Some("※"),
        "textlangle" => Some("〈"),
        "textrangle" => Some("〉"),
        "textlbrackdbl" => Some("⟦"),
        "textrbrackdbl" => Some("⟧"),
        "textlquill" => Some("⁅"),
        "textrquill" => Some("⁆"),
        "textcelsius" => Some("℃"),
        "textdegree" => Some("°"),
        "textdiv" => Some("÷"),
        "textdownarrow" => Some("↓"),
        "textfractionsolidus" => Some("⁄"),
        "textleftarrow" => Some("←"),
        "textlnot" => Some("¬"),
        "textmho" => Some("℧"),
        "textminus" => Some("−"),
        "textmu" => Some("µ"),
        "textohm" => Some("Ω"),
        "textonehalf" => Some("½"),
        "textonequarter" => Some("¼"),
        "textonesuperior" => Some("¹"),
        "textpm" => Some("±"),
        "textrightarrow" => Some("→"),
        "textsurd" => Some("√"),
        "textthreequarters" => Some("¾"),
        "textthreesuperior" => Some("³"),
        "texttimes" => Some("×"),
        "texttwosuperior" => Some("²"),
        "textuparrow" => Some("↑"),
        "textborn" => Some("*"),
        "textdied" => Some("†"),
        "textdivorced" => Some("⚮"),
        "textmarried" => Some("⚭"),
        "textcentoldstyle" => Some("¢"),
        "textdollaroldstyle" => Some("$"),
        "textzerooldstyle" => Some("0"),
        "textoneoldstyle" => Some("1"),
        "texttwooldstyle" => Some("2"),
        "textthreeoldstyle" => Some("3"),
        "textfouroldstyle" => Some("4"),
        "textfiveoldstyle" => Some("5"),
        "textsixoldstyle" => Some("6"),
        "textsevenoldstyle" => Some("7"),
        "texteightoldstyle" => Some("8"),
        "textnineoldstyle" => Some("9"),
        _ => None,
    }
}

// ============================================================================
// `empheq` Delimiter Helpers
// ============================================================================

pub(crate) fn empheq_delim_command(name: &str) -> Option<(Option<char>, bool)> {
    Some(match name {
        "empheqlbrace" | "empheqbiglbrace" => (Some('{'), true),
        "empheqrbrace" | "empheqbigrbrace" => (Some('}'), false),
        "empheqlbrack" | "empheqbiglbrack" => (Some('['), true),
        "empheqrbrack" | "empheqbigrbrack" => (Some(']'), false),
        "empheqlparen" | "empheqbiglparen" => (Some('('), true),
        "empheqrparen" | "empheqbigrparen" => (Some(')'), false),
        "empheqlvert" | "empheqbiglvert" => (Some('|'), true),
        "empheqrvert" | "empheqbigrvert" => (Some('|'), false),
        "empheqlVert" | "empheqbiglVert" => (Some('\u{2016}'), true),
        "empheqrVert" | "empheqbigrVert" => (Some('\u{2016}'), false),
        "empheqlangle" | "empheqbiglangle" => (Some('\u{27E8}'), true),
        "empheqrangle" | "empheqbigrangle" => (Some('\u{27E9}'), false),
        "empheqlceil" | "empheqbiglceil" => (Some('\u{2308}'), true),
        "empheqrceil" | "empheqbigrceil" => (Some('\u{2309}'), false),
        "empheqlfloor" | "empheqbiglfloor" => (Some('\u{230A}'), true),
        "empheqrfloor" | "empheqbigrfloor" => (Some('\u{230B}'), false),
        _ => return None,
    })
}

fn is_bussproofs_tree_only_cmd(name: &str) -> bool {
    matches!(
        name,
        "AxiomC"
            | "AXC"
            | "Axiom"
            | "UnaryInfC"
            | "UIC"
            | "BinaryInfC"
            | "BIC"
            | "TrinaryInfC"
            | "TernaryInfC"
            | "TIC"
            | "QuaternaryInfC"
            | "QuinaryInfC"
            | "UnaryInf"
            | "BinaryInf"
            | "TrinaryInf"
            | "TernaryInf"
            | "QuaternaryInf"
            | "QuinaryInf"
            | "LeftLabel"
            | "LL"
            | "RightLabel"
            | "RL"
            | "noLine"
            | "solidLine"
            | "singleLine"
            | "dashedLine"
            | "dottedLine"
            | "doubleLine"
            | "alwaysNoLine"
            | "alwaysSolidLine"
            | "alwaysSingleLine"
            | "alwaysDashedLine"
            | "alwaysDottedLine"
            | "alwaysDoubleLine"
            | "rootAtTop"
            | "alwaysRootAtTop"
            | "rootAtBottom"
            | "alwaysRootAtBottom"
    )
}

fn physics_quick_quad_word(name: &str) -> Option<&'static str> {
    Some(match name {
        "qcc" => "c.c.",
        "qif" => "if ",
        "qthen" => "then ",
        "qelse" => "else ",
        "qotherwise" => "otherwise ",
        "qunless" => "unless ",
        "qgiven" => "given ",
        "qusing" => "using ",
        "qassume" => "assume ",
        "qsince" => "since ",
        "qlet" => "let ",
        "qfor" => "for ",
        "qall" => "all ",
        "qeven" => "even ",
        "qodd" => "odd ",
        "qinteger" => "integer ",
        "qand" => "and ",
        "qor" => "or ",
        "qas" => "as ",
        "qin" => "in ",
        _ => return None,
    })
}

fn physics_renamed_operator(name: &str) -> Option<&'static str> {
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

fn is_physics_trig_cmd(name: &str) -> bool {
    matches!(
        name,
        "sin"
            | "cos"
            | "tan"
            | "csc"
            | "sec"
            | "cot"
            | "arcsin"
            | "arccos"
            | "arctan"
            | "arccsc"
            | "arcsec"
            | "arccot"
            | "asin"
            | "acos"
            | "atan"
            | "acsc"
            | "asec"
            | "acot"
            | "sinh"
            | "cosh"
            | "tanh"
            | "csch"
            | "sech"
            | "coth"
            | "log"
            | "ln"
    )
}

fn physics_plain_op_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "trace" => "tr",
        "Trace" => "Tr",
        "rank" => "rank",
        "erf" => "erf",
        "Residue" => "Res",
        "asinh" => "sinh",
        "acosh" => "cosh",
        "atanh" => "tanh",
        "acsch" => "csch",
        "asech" => "sech",
        "acoth" => "coth",
        _ => return None,
    })
}

pub(crate) fn is_extra_pkg_command(name: &str) -> bool {
    textcomp_symbol(name).is_some()
        || empheq_delim_command(name).is_some()
        || is_bussproofs_tree_only_cmd(name)
        || physics_quick_quad_word(name).is_some()
        || physics_renamed_operator(name).is_some()
        || is_physics_trig_cmd(name)
        || physics_plain_op_name(name).is_some()
        || matches!(
            name,
            "empheql"
                | "empheqr"
                | "empheqbigl"
                | "empheqbigr"
                | "mmlToken"
                | "breakAlign"
                | "penalty"
                | "hdotsfor"
                | "intertext"
                | "shortintertext"
                | "bordermatrix"
                | "minCDarrowwidth"
                | "minCDarrowheight"
                | "DisplayProof"
                | "fCenter"
                | "qty"
                | "quantity"
                | "pqty"
                | "bqty"
                | "vqty"
                | "Bqty"
                | "abs"
                | "absolutevalue"
                | "norm"
                | "eval"
                | "evaluated"
                | "order"
                | "comm"
                | "commutator"
                | "acomm"
                | "anticommutator"
                | "pb"
                | "poissonbracket"
                | "diffd"
                | "dd"
                | "differential"
                | "dv"
                | "derivative"
                | "pdv"
                | "pderivative"
                | "partialderivative"
                | "fdv"
                | "fderivative"
                | "functionalderivative"
                | "var"
                | "variation"
                | "vb"
                | "vectorbold"
                | "va"
                | "vectorarrow"
                | "vu"
                | "vectorunit"
                | "vnabla"
                | "gradientnabla"
                | "grad"
                | "gradient"
                | "div"
                | "divergence"
                | "curl"
                | "laplacian"
                | "vdot"
                | "dotproduct"
                | "cross"
                | "crossproduct"
                | "cp"
                | "divisionsymbol"
                | "divsymbol"
                | "qq"
                | "qqtext"
                | "qc"
                | "qcomma"
                | "bra"
                | "ket"
                | "braket"
                | "ev"
                | "expval"
                | "expectationvalue"
                | "ip"
                | "innerproduct"
                | "dyad"
                | "ketbra"
                | "op"
                | "outerproduct"
                | "mel"
                | "matrixel"
                | "matrixelement"
                | "mqty"
                | "matrixquantity"
                | "pmqty"
                | "Pmqty"
                | "bmqty"
                | "vmqty"
                | "Bmqty"
                | "smqty"
                | "smallmatrixquantity"
                | "spmqty"
                | "sPmqty"
                | "sbmqty"
                | "svmqty"
                | "sBmqty"
                | "mdet"
                | "matrixdeterminant"
                | "smdet"
                | "smallmatrixdeterminant"
                | "imat"
                | "identitymatrix"
                | "xmat"
                | "xmatrix"
                | "zmat"
                | "zeromatrix"
                | "pmat"
                | "paulimatrix"
                | "dmat"
                | "diagonalmatrix"
                | "admat"
                | "antidiagonalmatrix"
                | "principalvalue"
                | "pv"
                | "PV"
                | "Re"
                | "Im"
                | "real"
                | "imaginary"
                | "exp"
                | "det"
                | "Pr"
                | "tr"
                | "Tr"
                | "Res"
                | "flatfrac"
        )
}

fn make_empty_row_item(rel_start: u32, src_len: u32, ctx: &mut LowerCtx<'_, '_>) -> SemanticItem {
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Row {
                items: Arc::from(&[][..]),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    }
}

fn make_malformed_extra(
    name: &str,
    rel_start: u32,
    total_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Malformed {
                label: format!("\\{name}"),
            },
        )),
    }
}

/// Reads 1 delimiter token for `\empheql`, `\empheqr`, `\empheqbigl`, `\empheqbigr`,
/// expanding user macros, mapping `'.'` to `Ok(None)`, and reporting
/// `MissingOrUnrecognizedDelim` when missing or unrecognized.
fn read_empheq_delimiter_token(
    cmd_name: &str,
    rel_start: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> (Option<char>, u32) {
    loop {
        stream.skip_ws_and_comments();
        let Some(it) = stream.next() else {
            let len = cmd_end.saturating_sub(rel_start);
            ctx.strict_err(
                "MissingOrUnrecognizedDelim",
                format!("Missing or unrecognized delimiter for \\{cmd_name}"),
                rel_start,
                len,
            );
            return (None, cmd_end);
        };
        let it_start = it.rel_start();
        let it_len = it.src_len();
        let end_rel = it_start.saturating_add(it_len).max(cmd_end);
        let Some(tok) = it.as_token() else {
            ctx.strict_err(
                "MissingOrUnrecognizedDelim",
                format!("Missing or unrecognized delimiter for \\{cmd_name}"),
                rel_start,
                end_rel.saturating_sub(rel_start),
            );
            return (None, end_rel);
        };

        if tok.kind() == TokenKind::ControlWord {
            let (cs, is_frozen_builtin) = split_control_word_name(tok.as_str());
            if !is_frozen_builtin
                && let Some(mac) = ctx.probe_macro(cs)
                && ctx.budget.expansions < MAX_EXPANSIONS
            {
                ctx.budget.expansions += 1;
                if let Some((exp_toks, tot_end)) =
                    expand_macro_invocation(&mac, stream, it_start, it_len, ctx)
                {
                    stream.push_expanded_tokens(
                        &exp_toks,
                        it_start,
                        tot_end.saturating_sub(it_start),
                    );
                    continue;
                }
            }
            if let Some(ch) = match_known_delim_cs(cs) {
                return (Some(ch), end_rel);
            }
            ctx.strict_err(
                "MissingOrUnrecognizedDelim",
                format!("Missing or unrecognized delimiter for \\{cmd_name}"),
                rel_start,
                end_rel.saturating_sub(rel_start),
            );
            return (None, end_rel);
        }

        if tok.kind() == TokenKind::ControlChar {
            let (s, is_frozen_builtin) = split_control_word_name(tok.as_str());
            if !is_frozen_builtin
                && !s.is_empty()
                && let Some(mac) = ctx.probe_macro(s)
                && ctx.budget.expansions < MAX_EXPANSIONS
            {
                ctx.budget.expansions += 1;
                if let Some((exp_toks, tot_end)) =
                    expand_macro_invocation(&mac, stream, it_start, it_len, ctx)
                {
                    stream.push_expanded_tokens(
                        &exp_toks,
                        it_start,
                        tot_end.saturating_sub(it_start),
                    );
                    continue;
                }
            }
            let ch_opt = match s {
                "{" => Some('{'),
                "}" => Some('}'),
                "|" => Some('\u{2016}'),
                "/" => Some('/'),
                "\\" => Some('\\'),
                _ => None,
            };
            if let Some(ch) = ch_opt {
                return (Some(ch), end_rel);
            }
            ctx.strict_err(
                "MissingOrUnrecognizedDelim",
                format!("Missing or unrecognized delimiter for \\{cmd_name}"),
                rel_start,
                end_rel.saturating_sub(rel_start),
            );
            return (None, end_rel);
        }

        let s = tok.as_str();
        if s == "." {
            return (None, end_rel);
        }
        if let Some(ch) = match_known_delim_literal(s) {
            return (Some(ch), end_rel);
        }
        ctx.strict_err(
            "MissingOrUnrecognizedDelim",
            format!("Missing or unrecognized delimiter for \\{cmd_name}"),
            rel_start,
            end_rel.saturating_sub(rel_start),
        );
        return (None, end_rel);
    }
}

fn match_known_delim_cs(cs: &str) -> Option<char> {
    Some(match cs {
        "lvert" | "rvert" | "vert" | "arrowvert" | "bracevert" => '|',
        "lVert" | "rVert" | "Vert" | "Arrowvert" => '\u{2016}',
        "langle" => '\u{27E8}',
        "rangle" => '\u{27E9}',
        "lfloor" => '\u{230A}',
        "rfloor" => '\u{230B}',
        "lceil" => '\u{2308}',
        "rceil" => '\u{2309}',
        "lbrace" => '{',
        "rbrace" => '}',
        "lbrack" => '[',
        "rbrack" => ']',
        "lparen" => '(',
        "rparen" => ')',
        "lgroup" => '\u{27EE}',
        "rgroup" => '\u{27EF}',
        "lmoustache" => '\u{23B0}',
        "rmoustache" => '\u{23B1}',
        "ulcorner" => '\u{231C}',
        "urcorner" => '\u{231D}',
        "llcorner" => '\u{231E}',
        "lrcorner" => '\u{231F}',
        "uparrow" => '\u{2191}',
        "downarrow" => '\u{2193}',
        "updownarrow" => '\u{2195}',
        "Uparrow" => '\u{21D1}',
        "Downarrow" => '\u{21D3}',
        "Updownarrow" => '\u{21D5}',
        "backslash" => '\\',
        _ => return crate::semantic::font_pkgs::lookup_bboldx_delim(cs),
    })
}

fn match_known_delim_literal(s: &str) -> Option<char> {
    Some(match s {
        "(" => '(',
        ")" => ')',
        "[" => '[',
        "]" => ']',
        "|" => '|',
        "/" => '/',
        "\\" => '\\',
        "<" | "\u{27E8}" | "\u{2329}" => '\u{27E8}',
        ">" | "\u{27E9}" | "\u{232A}" => '\u{27E9}',
        "\u{2016}" => '\u{2016}',
        "\u{230A}" => '\u{230A}',
        "\u{230B}" => '\u{230B}',
        "\u{2308}" => '\u{2308}',
        "\u{2309}" => '\u{2309}',
        "\u{27EE}" => '\u{27EE}',
        "\u{27EF}" => '\u{27EF}',
        "\u{23B0}" => '\u{23B0}',
        "\u{23B1}" => '\u{23B1}',
        "\u{231C}" => '\u{231C}',
        "\u{231D}" => '\u{231D}',
        "\u{231E}" => '\u{231E}',
        "\u{231F}" => '\u{231F}',
        "\u{2191}" => '\u{2191}',
        "\u{2193}" => '\u{2193}',
        "\u{2195}" => '\u{2195}',
        "\u{21D1}" => '\u{21D1}',
        "\u{21D3}" => '\u{21D3}',
        "\u{21D5}" => '\u{21D5}',
        "\u{27E6}" => '\u{27E6}',
        "\u{27E7}" => '\u{27E7}',
        "\u{27EA}" => '\u{27EA}',
        "\u{27EB}" => '\u{27EB}',
        "\u{2985}" => '\u{2985}',
        "\u{2986}" => '\u{2986}',
        _ => return None,
    })
}

// ============================================================================
// `\mmlToken` Validation Constants & Helpers
// ============================================================================

const MML_TOKENS: &[(&str, &str)] = &[
    ("mi", ""),
    ("mn", ""),
    (
        "mo",
        "accent fence form largeop linebreak linebreakstyle lspace maxsize minsize movablelimits rspace separator stretchy symmetric",
    ),
    ("mtext", ""),
    ("mspace", "depth height linebreak width"),
    ("ms", "lquote rquote"),
    ("mglyph", "alt height index src valign width"),
];

const MML_TOKEN_DEFAULTS: &str = "altimg alttext cdgroup dir display displaystyle indentalign indentalignfirst indentalignlast indentshift indentshiftfirst indentshiftlast indenttarget infixlinebreakstyle linebreakmultchar lineleading mathbackground mathcolor mathsize mathvariant maxwidth overflow scriptlevel scriptminsize scriptsizemultiplier";

const MML_TOKEN_ALLOW: &str =
    "fontfamily fontsize fontweight fontstyle color background id class href style";

fn parse_mml_attrs<'a>(
    kind: &str,
    own_allowed: &str,
    raw_attr: &'a str,
) -> Result<Vec<(&'a str, &'a str)>, (&'static str, String)> {
    let mut rest = raw_attr.trim_start();
    let mut out = Vec::new();
    while !rest.is_empty() {
        let key_len = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        if key_len == 0 {
            let bad = rest
                .split(|c: char| c.is_ascii_whitespace() || c == '=')
                .next()
                .unwrap_or(rest);
            return Err((
                "InvalidMathMLAttr",
                format!("Invalid MathML attribute: {bad}"),
            ));
        }
        let key = &rest[..key_len];
        let after_key = rest[key_len..].trim_start();
        let Some(after_eq) = after_key.strip_prefix('=') else {
            let bad = rest
                .split(|c: char| c.is_ascii_whitespace() || c == '=')
                .next()
                .unwrap_or(rest);
            return Err((
                "InvalidMathMLAttr",
                format!("Invalid MathML attribute: {bad}"),
            ));
        };
        let val_start = after_eq.trim_start();
        let (val, tail) = if let Some(q_rest) = val_start.strip_prefix('\'') {
            let Some(end_q) = q_rest.find('\'') else {
                return Err((
                    "InvalidMathMLAttr",
                    format!("Invalid MathML attribute: {key}"),
                ));
            };
            if q_rest[..end_q].contains('\n') {
                return Err((
                    "InvalidMathMLAttr",
                    format!("Invalid MathML attribute: {key}"),
                ));
            }
            (&q_rest[..end_q], &q_rest[end_q + 1..])
        } else if let Some(q_rest) = val_start.strip_prefix('"') {
            let Some(end_q) = q_rest.find('"') else {
                return Err((
                    "InvalidMathMLAttr",
                    format!("Invalid MathML attribute: {key}"),
                ));
            };
            if q_rest[..end_q].contains('\n') {
                return Err((
                    "InvalidMathMLAttr",
                    format!("Invalid MathML attribute: {key}"),
                ));
            }
            (&q_rest[..end_q], &q_rest[end_q + 1..])
        } else {
            let vlen = val_start.find([' ', ',', '\n']).unwrap_or(val_start.len());
            (&val_start[..vlen], &val_start[vlen..])
        };

        let known = |list: &str| list.split(' ').any(|k| k == key);
        if !known(own_allowed) && !known(MML_TOKEN_DEFAULTS) && !known(MML_TOKEN_ALLOW) {
            return Err((
                "UnknownAttrForElement",
                format!("{key} is not a recognized attribute for {kind}"),
            ));
        }
        if !val.is_empty() {
            out.push((key, val));
        }
        let tail = tail.trim_start();
        rest = tail.strip_prefix(',').unwrap_or(tail).trim_start();
    }
    Ok(out)
}

fn replace_mml_unicode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let hex = |s: &str| u32::from_str_radix(s, 16).ok().and_then(char::from_u32);
        if let Some(u) = after.strip_prefix('U') {
            if let Some(inner) = u.strip_prefix('{') {
                let t = inner.trim_start();
                let n = t.bytes().take_while(u8::is_ascii_hexdigit).count();
                let tail = t[n..].trim_start();
                if (1..=6).contains(&n)
                    && tail.starts_with('}')
                    && let Some(c) = hex(&t[..n])
                {
                    out.push(c);
                    rest = &tail[1..];
                    continue;
                }
            } else if u.len() >= 4
                && u.as_bytes()[..4].iter().all(u8::is_ascii_hexdigit)
                && let Some(c) = hex(&u[..4])
            {
                out.push(c);
                rest = &u[4..];
                continue;
            }
        }
        if let Some(r) = after.strip_prefix('\\') {
            out.push('\\');
            rest = r;
            continue;
        }
        out.push('\\');
        rest = after;
    }
    out.push_str(rest);
    out
}

// ============================================================================
// Main Extra Command Dispatcher
// ============================================================================

pub(crate) enum ExtraCmdOut {
    Item(SemanticItem),
    Expanded,
}

pub(crate) async fn try_lower_extra_command(
    name: &str,
    rel_start: u32,
    src_len: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<ExtraCmdOut> {
    if matches!(
        name,
        "imat"
            | "identitymatrix"
            | "xmat"
            | "xmatrix"
            | "zmat"
            | "zeromatrix"
            | "pmat"
            | "paulimatrix"
            | "dmat"
            | "diagonalmatrix"
            | "admat"
            | "antidiagonalmatrix"
    ) {
        return lower_physics_grid_generator(name, rel_start, cmd_end, stream, mode, ctx).await;
    }
    try_lower_extra_command_item(name, rel_start, src_len, cmd_end, stream, mode, ctx)
        .await
        .map(ExtraCmdOut::Item)
}

async fn try_lower_extra_command_item(
    name: &str,
    rel_start: u32,
    src_len: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    if let Some(sym_str) = textcomp_symbol(name) {
        let tmode = ScopeMode {
            in_text: true,
            font: if mode.font == FontChoice::DefaultMath {
                FontChoice::Roman
            } else {
                mode.font
            },
            bold_mode: mode.bold_mode,
        };
        let mut chars = sym_str.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            return Some(make_text_char_item(ch, rel_start, src_len, tmode, ctx));
        }
        let items: Vec<SemanticItem> = sym_str
            .chars()
            .map(|c| make_text_char_item(c, 0, src_len, tmode, ctx))
            .collect();
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::Row {
                    items: items.into(),
                    is_brace_scope: true,
                    edit_zone: false,
                },
            )),
        });
    }

    if let Some((delim, open)) = empheq_delim_command(name) {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::DisplayDelimiter {
                    delim,
                    open,
                    numcases: false,
                },
            )),
        });
    }

    if matches!(name, "empheql" | "empheqr") {
        let (delim, end_rel) = read_empheq_delimiter_token(name, rel_start, cmd_end, stream, ctx);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::DisplayDelimiter {
                    delim,
                    open: name == "empheql",
                    numcases: false,
                },
            )),
        });
    }

    if matches!(name, "empheqbigl" | "empheqbigr") {
        let (delim, end_rel) = read_empheq_delimiter_token(name, rel_start, cmd_end, stream, ctx);
        let total_len = end_rel.saturating_sub(rel_start);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len: total_len,
            node: Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::FixedDelim {
                    delim,
                    target_total_em: em_ratio(ONE_EM, 6, 5),
                    class: if name == "empheqbigl" {
                        SemAtomClass::Open
                    } else {
                        SemAtomClass::Close
                    },
                },
            )),
        });
    }

    if is_bussproofs_tree_only_cmd(name) {
        ctx.strict_err(
            "IllegalProofCommand",
            "Proof commands only allowed in prooftree environment.",
            rel_start,
            src_len,
        );
        return Some(make_malformed_extra(name, rel_start, src_len, ctx));
    }

    if let Some(word) = physics_quick_quad_word(name) {
        let star = consume_optional_star(stream);
        let before = if star { "" } else { r"\quad" };
        let tex = format!(r"{before}\text{{{word}}}\quad");
        return Some(lower_inline_macro_tex(&tex, rel_start, src_len, mode, ctx).await);
    }

    if let Some(op_lbl) = physics_renamed_operator(name) {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::OpAtom {
                    large_ch: None,
                    small_ch: None,
                    label: Some(op_lbl.to_string()),
                    body: None,
                    limits: SemLimits::Side,
                },
            )),
        });
    }

    if let Some(op_lbl) = physics_plain_op_name(name) {
        if matches!(
            name,
            "asinh" | "acosh" | "atanh" | "acsch" | "asech" | "acoth"
        ) {
            return Some(
                lower_inline_macro_tex(
                    &format!(r"\operatorname{{{op_lbl}}}^{{-1}}"),
                    rel_start,
                    src_len,
                    mode,
                    ctx,
                )
                .await,
            );
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::OpAtom {
                    large_ch: None,
                    small_ch: None,
                    label: Some(op_lbl.to_string()),
                    body: None,
                    limits: SemLimits::Side,
                },
            )),
        });
    }

    if is_physics_trig_cmd(name) {
        let mut end_rel = cmd_end;
        let Some(power_opt) = xp_brackets(name, rel_start, stream, &mut end_rel, ctx) else {
            return Some(make_malformed_extra(
                name,
                rel_start,
                end_rel.saturating_sub(rel_start),
                ctx,
            ));
        };
        let Some(paren_opt) = xp_delimited('(', ')', rel_start, stream, &mut end_rel, ctx) else {
            return Some(make_malformed_extra(
                name,
                rel_start,
                end_rel.saturating_sub(rel_start),
                ctx,
            ));
        };
        let total_len = end_rel.saturating_sub(rel_start);
        let op = format!(r"\operatorname{{{name}}}");
        let tex = match (power_opt, paren_opt) {
            (power, Some(p)) => {
                let pow = power.map(|n| format!("^{{{n}}}")).unwrap_or_default();
                format!(r"{op}{pow}\mathopen{{}}\mathclose{{\left({p}\right)}}")
            }
            (Some(b), None) => format!("{op}[{b}]"),
            (None, None) => op,
        };
        return Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await);
    }

    match name {
        "penalty" => {
            stream.skip_ws_and_comments();
            let mut digits = String::new();
            let mut end_rel = cmd_end;
            if stream
                .peek()
                .and_then(StreamItem::as_token)
                .is_some_and(|t| matches!(t.as_str(), "-" | "+"))
            {
                let tok = stream.next().unwrap();
                end_rel = end_rel.max(tok.rel_start() + tok.src_len());
                if let Some(t) = tok.as_token() {
                    digits.push_str(t.as_str());
                }
            }
            while let Some(it) = stream.peek() {
                if let Some(t) = it.as_token()
                    && t.as_str().chars().all(|c| c.is_ascii_digit())
                    && !t.as_str().is_empty()
                {
                    let consumed = stream.next().unwrap();
                    end_rel = end_rel.max(consumed.rel_start() + consumed.src_len());
                    if let Some(ct) = consumed.as_token() {
                        digits.push_str(ct.as_str());
                    }
                } else {
                    break;
                }
            }
            let val = digits.parse::<i32>().unwrap_or(0).clamp(-10_000, 10_000);
            let total_len = end_rel.saturating_sub(rel_start);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(total_len, SemanticKind::Penalty(val))),
            })
        }

        "breakAlign" => {
            let mut end_rel = cmd_end;
            let Some(arg1) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(arg2) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let t1 = arg1.trim();
            let t2 = arg2.trim();
            if !matches!(t1, "c" | "r" | "t") {
                ctx.strict_err(
                    "BreakAlignArg1",
                    "First argument to \\breakAlign must be one of c, r, or t",
                    rel_start,
                    total_len,
                );
                return Some(make_malformed_extra(name, rel_start, total_len, ctx));
            }
            if let Some(bad) = t2.chars().find(|&c| !matches!(c, 't' | 'b' | 'm' | 'c')) {
                ctx.strict_err(
                    "InvalidAlignChar",
                    format!("Invalid alignment character: {bad}"),
                    rel_start,
                    total_len,
                );
                return Some(make_malformed_extra(name, rel_start, total_len, ctx));
            }
            if t1 == "c" && t2.chars().count() > 1 {
                ctx.strict_err(
                    "TooManyAlignChars",
                    format!("Too many alignment characters: {t2}"),
                    rel_start,
                    total_len,
                );
                return Some(make_malformed_extra(name, rel_start, total_len, ctx));
            }
            Some(make_empty_row_item(rel_start, total_len, ctx))
        }

        "mmlToken" => {
            let mut end_rel = cmd_end;
            let Some(kind_raw) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx)
            else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(attrs_opt) = xp_brackets(name, rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(raw_txt) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx)
            else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let kind = kind_raw.trim();
            let Some((_, own_allowed)) = MML_TOKENS.iter().find(|(k, _)| *k == kind) else {
                ctx.strict_err(
                    "NotMathMLToken",
                    format!("{kind} is not a token element"),
                    rel_start,
                    total_len,
                );
                return Some(make_malformed_extra(name, rel_start, total_len, ctx));
            };
            let attrs_str = attrs_opt.as_deref().unwrap_or("");
            let parsed_attrs = match parse_mml_attrs(kind, own_allowed, attrs_str) {
                Ok(v) => v,
                Err((err_id, err_msg)) => {
                    ctx.strict_err(err_id, err_msg, rel_start, total_len);
                    return Some(make_malformed_extra(name, rel_start, total_len, ctx));
                }
            };
            let get_attr = |k: &str| {
                parsed_attrs
                    .iter()
                    .find(|(ak, _)| *ak == k)
                    .map(|(_, av)| *av)
            };
            let decoded_txt = replace_mml_unicode(&raw_txt);
            if kind == "mspace" {
                if let Some(w_str) = get_attr("width")
                    && let Some(dim) = parse_dim_str(w_str)
                {
                    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                    return Some(SemanticItem {
                        rel_src_start: rel_start,
                        src_len: total_len,
                        node: Arc::new(SemanticNode::new(total_len, SemanticKind::Kern(dim))),
                    });
                }
                return Some(make_empty_row_item(rel_start, total_len, ctx));
            }
            if kind == "mglyph" {
                return Some(make_empty_row_item(rel_start, total_len, ctx));
            }

            let mut fc = FontChoice::Roman;
            let mut bold = false;
            if let Some(v) = get_attr("mathvariant") {
                match v {
                    "italic" | "-tex-mathit" => fc = FontChoice::Italic,
                    "bold" => {
                        fc = FontChoice::Bold;
                        bold = true;
                    }
                    "bold-italic" => {
                        fc = FontChoice::BoldItalic;
                        bold = true;
                    }
                    "double-struck" => fc = FontChoice::DoubleStruck,
                    "fraktur" => fc = FontChoice::Frak,
                    "bold-fraktur" => {
                        fc = FontChoice::BoldFrak;
                        bold = true;
                    }
                    "script" | "-tex-calligraphic" => fc = FontChoice::ScriptFont,
                    "bold-script" | "-tex-bold-calligraphic" => {
                        fc = FontChoice::BoldCal;
                        bold = true;
                    }
                    "sans-serif" => fc = FontChoice::Sans,
                    "bold-sans-serif" => {
                        fc = FontChoice::SansBold;
                        bold = true;
                    }
                    "sans-serif-italic" => fc = FontChoice::SansItalic,
                    "monospace" => fc = FontChoice::Mono,
                    _ => fc = FontChoice::Roman,
                }
            }
            let in_text = kind == "mtext" || kind == "ms";
            let final_txt = if kind == "ms" {
                format!(
                    "{}{decoded_txt}{}",
                    get_attr("lquote").unwrap_or("\""),
                    get_attr("rquote").unwrap_or("\"")
                )
            } else {
                decoded_txt
            };
            let cls = if kind == "mo" {
                let mut ch_it = final_txt.chars();
                if let (Some(c), None) = (ch_it.next(), ch_it.next()) {
                    let (_, ac, _) = classify_char(c);
                    if ac != AtomClass::Ord {
                        conv_atom_class(ac)
                    } else {
                        SemAtomClass::Rel
                    }
                } else {
                    SemAtomClass::Rel
                }
            } else {
                SemAtomClass::Ord
            };
            if kind == "mi" && final_txt.chars().count() == 1 && get_attr("mathvariant").is_none() {
                fc = FontChoice::DefaultMath;
            }
            let m = ScopeMode {
                in_text,
                font: fc,
                bold_mode: bold,
            };
            let items: Vec<SemanticItem> = final_txt
                .chars()
                .map(|c| {
                    if in_text {
                        make_text_char_item(c, 0, total_len, m, ctx)
                    } else {
                        make_symbol_item(
                            c,
                            SemAtomClass::Ord,
                            if fc == FontChoice::DefaultMath {
                                SymKind::Letter
                            } else {
                                SymKind::Fixed
                            },
                            0,
                            total_len,
                            m,
                            ctx,
                        )
                    }
                })
                .collect();
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(2);
            let row = Arc::new(SemanticNode::new(
                total_len,
                SemanticKind::Row {
                    items: items.into(),
                    is_brace_scope: true,
                    edit_zone: false,
                },
            ));
            let node = if cls != SemAtomClass::Ord {
                Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::ClassOverride {
                        class: cls,
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: total_len,
                            node: row,
                        },
                    },
                ))
            } else {
                row
            };
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node,
            })
        }

        "hdotsfor" => {
            let (opt_s, e_opt) = read_optional_bracket_str(stream).unwrap_or_default();
            let (cols_s, e_cols) = read_braced_str(stream).unwrap_or_default();
            let total_len = e_opt.max(e_cols).max(cmd_end).saturating_sub(rel_start);
            let spread = if opt_s.trim().is_empty() {
                1.0f32
            } else {
                opt_s.trim().parse::<f32>().unwrap_or(1.0).max(0.0)
            };
            let columns = cols_s.trim().parse::<u32>().unwrap_or(1).max(1);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Some(SemanticItem {
                rel_src_start: rel_start,
                src_len: total_len,
                node: Arc::new(SemanticNode::new(
                    total_len,
                    SemanticKind::DotsFor {
                        columns,
                        spread_em: em_from_f32(spread),
                    },
                )),
            })
        }

        "minCDarrowwidth" | "minCDarrowheight" => {
            let mut end_rel = cmd_end;
            let Some(dim_s) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            if parse_dim_str(dim_s.trim()).is_some() {
                let key = format!("@{name}");
                let toks = lex_tokens(dim_s.trim());
                ctx.install_macro(key, MacroDef::simple(0, None, toks.into()), false);
            } else {
                ctx.strict_err(
                    "MissingDimOrUnits",
                    format!("Missing dimension or its units for \\{name}"),
                    rel_start,
                    total_len,
                );
                return Some(make_malformed_extra(name, rel_start, total_len, ctx));
            }
            Some(make_empty_row_item(rel_start, total_len, ctx))
        }

        // `bussproofs.sty` & `HEAD:bussproofs/methods.rs`: `\fCenter` makes nothing (`\relax`) by default.
        "fCenter" | "DisplayProof" => Some(make_empty_row_item(rel_start, src_len, ctx)),

        // ====================================================================
        // `physics` Package Commands
        // ====================================================================
        "vdot" | "dotproduct" => {
            Some(lower_inline_macro_tex(r"\boldsymbol\cdot", rel_start, src_len, mode, ctx).await)
        }
        "cross" | "crossproduct" | "cp" => {
            Some(lower_inline_macro_tex(r"\times", rel_start, src_len, mode, ctx).await)
        }
        "divisionsymbol" | "divsymbol" => {
            Some(lower_inline_macro_tex(r"\mathbin{÷}", rel_start, src_len, mode, ctx).await)
        }
        "real" => Some(make_symbol_item(
            '\u{211C}',
            SemAtomClass::Ord,
            SymKind::Fixed,
            rel_start,
            src_len,
            ScopeMode {
                in_text: false,
                font: FontChoice::Roman,
                bold_mode: false,
            },
            ctx,
        )),
        "imaginary" => Some(make_symbol_item(
            '\u{2111}',
            SemAtomClass::Ord,
            SymKind::Fixed,
            rel_start,
            src_len,
            ScopeMode {
                in_text: false,
                font: FontChoice::Roman,
                bold_mode: false,
            },
            ctx,
        )),
        "vnabla" | "gradientnabla" => {
            let (_, arrowdel) = ctx.physics_opts();
            let tex = if arrowdel {
                r"\vec{\boldsymbol{\nabla}}"
            } else {
                r"\boldsymbol{\nabla}"
            };
            Some(lower_inline_macro_tex(tex, rel_start, src_len, mode, ctx).await)
        }
        "vb" | "vectorbold" | "va" | "vectorarrow" | "vu" | "vectorunit" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let Some(arg) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let tex = match (name, star) {
                ("vb" | "vectorbold", true) => format!(r"\boldsymbol{{{arg}}}"),
                ("vb" | "vectorbold", false) => format!(r"\mathbf{{{arg}}}"),
                ("va" | "vectorarrow", true) => format!(r"\vec{{\boldsymbol{{{arg}}}}}"),
                ("va" | "vectorarrow", false) => format!(r"\vec{{\mathbf{{{arg}}}}}"),
                (_, true) => format!(r"\boldsymbol{{\hat{{{arg}}}}}"),
                (_, false) => format!(r"\mathbf{{\hat{{{arg}}}}}"),
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "grad" | "gradient" | "laplacian" => {
            let (_, arrowdel) = ctx.physics_opts();
            let op = if name == "laplacian" {
                r"\nabla^2"
            } else if arrowdel {
                r"\vec{\boldsymbol{\nabla}}"
            } else {
                r"\boldsymbol{\nabla}"
            };
            let mut end_rel = cmd_end;
            let Some(tex) =
                read_operator_application_source(name, op, rel_start, stream, &mut end_rel, ctx)
            else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "div" | "divergence" | "curl" => {
            let (_, arrowdel) = ctx.physics_opts();
            let vnabla = if arrowdel {
                r"\vec{\boldsymbol{\nabla}}"
            } else {
                r"\boldsymbol{\nabla}"
            };
            let op = if name == "curl" {
                format!(r"{vnabla} \times")
            } else {
                format!(r"{vnabla} \boldsymbol\cdot")
            };
            let mut end_rel = cmd_end;
            let group = xp_group(stream, &mut end_rel);
            let Some(bracket) = xp_brackets(name, rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(paren) = xp_delimited('(', ')', rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let tex = match (group, bracket, paren) {
                (Some(g), bracket, paren) => {
                    let mut out = format!("{op} {{{g}}}");
                    push_rest_args(&mut out, bracket, paren, None);
                    out
                }
                (None, Some(b), paren) => {
                    let mut out = format!(r"{op} {{\left[{b}\right]}}");
                    push_rest_args(&mut out, None, paren, None);
                    out
                }
                (None, None, Some(p)) => format!(r"{op} {{\left({p}\right)}}"),
                (None, None, None) => op,
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "exp" | "det" | "Pr" | "tr" | "Tr" | "Res" => {
            let op = format!(r"\operatorname{{{name}}}");
            let mut end_rel = cmd_end;
            let group = xp_group(stream, &mut end_rel);
            let Some(bracket) = xp_brackets(name, rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(paren) = xp_delimited('(', ')', rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let tex = match (group, bracket, paren) {
                (Some(g), bracket, paren) => {
                    let mut out = physics_fbraces(false, None, r"\lbrace", r"\rbrace", &op, &g);
                    push_rest_args(&mut out, bracket, paren, None);
                    out
                }
                (None, Some(b), paren) => {
                    let mut out = physics_fbraces(false, None, r"\lbrack", r"\rbrack", &op, &b);
                    push_rest_args(&mut out, None, paren, None);
                    out
                }
                (None, None, Some(p)) => physics_fbraces(false, None, "(", ")", &op, &p),
                (None, None, None) => op,
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "principalvalue" | "pv" | "PV" => {
            let symbol = if name == "PV" {
                r"\mathrm{P.V.}"
            } else {
                r"\mathcal{P}"
            };
            let mut end_rel = cmd_end;
            let tex = match xp_group(stream, &mut end_rel) {
                Some(arg) => format!(r"{symbol}\mathord{{{arg}}}"),
                None => symbol.to_string(),
            };
            let total_len = end_rel.saturating_sub(rel_start);
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "Re" | "Im" => {
            let op = format!(r"\operatorname{{{name}}}");
            let mut end_rel = cmd_end;
            let tex = match xp_group(stream, &mut end_rel) {
                Some(arg) => physics_fbraces(false, None, r"\lbrace", r"\rbrace", &op, &arg),
                None => op,
            };
            let total_len = end_rel.saturating_sub(rel_start);
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "qty" | "quantity" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let size = xp_size(stream, &mut end_rel);
            let brace = xp_group(stream, &mut end_rel);
            let Some(bracket) = xp_brackets(name, rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(paren) = xp_delimited('(', ')', rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(bar) = xp_delimited('|', '|', rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let mut out = String::new();
            if let Some(b) = brace {
                out.push_str(&physics_braces_inner(
                    star, size, r"\lbrace", r"\rbrace", &b,
                ));
                push_rest_args(&mut out, bracket, paren, bar);
            } else if let Some(b) = bracket {
                out.push_str(&physics_braces_inner(star, size, "[", "]", &b));
                push_rest_args(&mut out, None, paren, bar);
            } else if let Some(p) = paren {
                out.push_str(&physics_braces_inner(star, size, "(", ")", &p));
                push_rest_args(&mut out, None, None, bar);
            } else if let Some(v) = bar {
                out.push_str(&physics_braces_inner(star, size, r"\lvert", r"\rvert", &v));
            } else {
                out.push_str("()");
            }
            let tex = format!("{{{out}}}");
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "pqty" | "bqty" | "vqty" | "Bqty" | "abs" | "absolutevalue" | "norm" | "order" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let size = xp_size(stream, &mut end_rel);
            let Some(body) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let tex = if name == "order" {
                physics_fbraces(star, size, "(", ")", r"\mathcal{O}", &body)
            } else {
                let (open, close) = match name {
                    "pqty" => ("(", ")"),
                    "bqty" => (r"\lbrack", r"\rbrack"),
                    "vqty" | "abs" | "absolutevalue" => (r"\lvert", r"\rvert"),
                    "Bqty" => (r"\lbrace", r"\rbrace"),
                    _ => (r"\lVert", r"\rVert"),
                };
                format!(
                    "{{{}}}",
                    physics_braces_inner(star, size, open, close, &body)
                )
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "eval" | "evaluated" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let size = xp_size(stream, &mut end_rel);
            let group = xp_group(stream, &mut end_rel);
            let Some(bracket) = xp_delimited('[', '|', rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(paren) = xp_delimited('(', '|', rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let fenced = |open: &str, body: &str| {
                if let Some(sz) = size {
                    if open == "." {
                        format!("{{{body}}}\\{sz}r\\rvert ")
                    } else {
                        format!("\\{sz}l{open}{{{body}}}\\{sz}r\\rvert ")
                    }
                } else {
                    let phantom = if star {
                        format!(r"\vphantom{{{body}}}")
                    } else {
                        String::new()
                    };
                    let inner = if star {
                        format!(r"\smash{{{body}}}")
                    } else {
                        body.to_string()
                    };
                    format!(r"{phantom}\left{open}{inner}\vphantom{{\int}}\right\rvert ")
                }
            };
            let tex = match (group, bracket, paren) {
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
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "comm" | "commutator" | "acomm" | "anticommutator" | "pb" | "poissonbracket" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let size = xp_size(stream, &mut end_rel);
            let Some(a) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(b) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let (open, close) = if name.starts_with("comm") {
                (r"\lbrack", r"\rbrack")
            } else {
                (r"\lbrace", r"\rbrace")
            };
            let inner = format!("{a},{b}");
            let tex = format!(
                "{{{}}}",
                physics_braces_inner(star, size, open, close, &inner)
            );
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "diffd" => {
            let (italicdiff, _) = ctx.physics_opts();
            let tex = if italicdiff { "d" } else { r"\mathrm{d}" };
            Some(lower_inline_macro_tex(tex, rel_start, src_len, mode, ctx).await)
        }
        "dd" | "differential" | "var" | "variation" => {
            let (italicdiff, _) = ctx.physics_opts();
            let d_sym = if matches!(name, "var" | "variation") {
                r"\delta"
            } else if italicdiff {
                "d"
            } else {
                r"\mathrm{d}"
            };
            let mut end_rel = cmd_end;
            let Some(pow_opt) = xp_brackets(name, rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let group = xp_group(stream, &mut end_rel);
            let Some(paren) = xp_delimited('(', ')', rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let pow = pow_opt.map(|n| format!("^{{{n}}}")).unwrap_or_default();
            let tex = match (group, paren) {
                (None, None) => format!("{d_sym}{pow}"),
                (None, Some(p)) => {
                    format!(
                        r"\mathinner{{{d_sym}{pow}\mathopen{{}}\mathclose{{\left({p}\right)}}}}"
                    )
                }
                (Some(g), p) => {
                    let after = p.map(|p| format!(" ({p})")).unwrap_or_default();
                    format!(r"\mathinner{{{d_sym}{pow}{{{g}}}}}{after}")
                }
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "dv"
        | "derivative"
        | "pdv"
        | "pderivative"
        | "partialderivative"
        | "fdv"
        | "fderivative"
        | "functionalderivative" => {
            let (italicdiff, _) = ctx.physics_opts();
            let (d_sym, partial) = match name {
                "dv" | "derivative" => (if italicdiff { "d" } else { r"\mathrm{d}" }, false),
                "pdv" | "pderivative" | "partialderivative" => (r"\partial", true),
                _ => (r"\delta", false),
            };
            let flat = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let Some(ord_opt) = xp_brackets(name, rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(first) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let second = xp_group(stream, &mut end_rel);
            let third = if partial && second.is_some() {
                xp_group(stream, &mut end_rel)
            } else {
                None
            };
            let paren = if second.is_none() {
                let Some(p_opt) = xp_delimited('(', ')', rel_start, stream, &mut end_rel, ctx)
                else {
                    return Some(make_malformed_extra(
                        name,
                        rel_start,
                        end_rel.saturating_sub(rel_start),
                        ctx,
                    ));
                };
                p_opt
            } else {
                None
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let pow = ord_opt.map(|n| format!("^{{{n}}}")).unwrap_or_default();
            let (num, den) = match (&second, &third) {
                (Some(x), Some(y)) => (
                    format!(r"\partial^{{2}} {first}"),
                    format!(r"\partial {x} \partial {y}"),
                ),
                (Some(x), None) => (format!("{d_sym}{pow} {first}"), format!("{d_sym} {x}{pow}")),
                (None, _) => (format!("{d_sym}{pow}"), format!("{d_sym} {first}{pow}")),
            };
            let frac_tex = if flat {
                format!(r"\left.{num}\middle/{den}\right.")
            } else {
                format!(r"\frac{{{num}}}{{{den}}}")
            };
            let tex = match paren {
                Some(p) => format!(r"{frac_tex} \mathopen{{}}\mathclose{{\left({p}\right)}}"),
                None => frac_tex,
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "flatfrac" => {
            let mut end_rel = cmd_end;
            let Some(a) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(b) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            Some(
                lower_inline_macro_tex(
                    &format!(r"\left.{a}\middle/{b}\right."),
                    rel_start,
                    total_len,
                    mode,
                    ctx,
                )
                .await,
            )
        }
        "qq" | "qqtext" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let Some(txt) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let before = if star { "" } else { r"\quad" };
            let tex = format!(r"{before}\text{{{txt}}}\quad");
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "qc" | "qcomma" => {
            Some(lower_inline_macro_tex(r",\quad", rel_start, src_len, mode, ctx).await)
        }
        "bra" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let Some(bra_arg) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx)
            else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            if xp_control_word(stream, "ket", &mut end_rel) {
                let ket_star = consume_optional_star(stream);
                let ket_arg = read_optional_ket_arg(stream, &mut end_rel).unwrap_or_default();
                let total_len = end_rel.saturating_sub(rel_start);
                let any_star = star || ket_star;
                let tex = if any_star {
                    format!(
                        r"\vphantom{{{bra_arg}{ket_arg}}}\left\langle\smash{{{bra_arg}}}\middle\vert\smash{{{ket_arg}}}\right\rangle"
                    )
                } else {
                    format!(r"\left\langle{{{bra_arg}}}\middle\vert{{{ket_arg}}}\right\rangle")
                };
                return Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await);
            }
            let total_len = end_rel.saturating_sub(rel_start);
            let tex = if star {
                format!(r"\vphantom{{{bra_arg}}}\left\langle\smash{{{bra_arg}}}\right\rvert")
            } else {
                format!(r"\left\langle{{{bra_arg}}}\right\rvert")
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "ket" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let Some(a) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let tex = if star {
                format!(r"\vphantom{{{a}}}\left\lvert\smash{{{a}}}\right\rangle")
            } else {
                format!(r"\left\lvert{{{a}}}\right\rangle")
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "braket" | "ip" | "innerproduct" | "dyad" | "ketbra" | "op" | "outerproduct" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let Some(a) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let b_opt = xp_group(stream, &mut end_rel);
            let total_len = end_rel.saturating_sub(rel_start);
            let is_inner = matches!(name, "braket" | "ip" | "innerproduct");
            let (open, middle, close) = if is_inner {
                (r"\langle", r"\middle\vert", r"\rangle")
            } else {
                (r"\lvert", r"\middle\rangle\!\middle\langle", r"\rvert")
            };
            let both = b_opt.clone().unwrap_or_else(|| a.clone());
            let tex = if star {
                let phantom = match &b_opt {
                    Some(b) => format!("{a}{b}"),
                    None => a.clone(),
                };
                format!(
                    r"\vphantom{{{phantom}}}\left{open}\smash{{{a}}}{middle}\smash{{{both}}}\right{close}"
                )
            } else {
                format!(r"\left{open}{{{a}}}{middle}{{{both}}}\right{close}")
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "ev" | "expval" | "expectationvalue" => {
            let star = consume_optional_star(stream);
            let double = if star {
                consume_optional_star(stream)
            } else {
                false
            };
            let mut end_rel = cmd_end;
            let Some(op_arg) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx)
            else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let psi_opt = xp_group(stream, &mut end_rel);
            let total_len = end_rel.saturating_sub(rel_start);
            let tex = match psi_opt {
                None if star => {
                    format!(r"\vphantom{{{op_arg}}}\left\langle\smash{{{op_arg}}}\right\rangle")
                }
                None => format!(r"\left\langle{{{op_arg}}}\right\rangle"),
                Some(s) if star && double => format!(
                    r"\left\langle{{{s}}}\middle\vert{{{op_arg}}}\middle\vert{{{s}}}\right\rangle"
                ),
                Some(s) if star => format!(
                    r"\vphantom{{{op_arg}{s}}}\left\langle\smash{{{s}}}\middle\vert\smash{{{op_arg}}}\middle\vert\smash{{{s}}}\right\rangle"
                ),
                Some(s) => format!(
                    r"\vphantom{{{op_arg}}}\left\langle{{{s}}}\middle\vert\smash{{{op_arg}}}\middle\vert{{{s}}}\right\rangle"
                ),
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "mel" | "matrixel" | "matrixelement" => {
            let star = consume_optional_star(stream);
            let double = if star {
                consume_optional_star(stream)
            } else {
                false
            };
            let mut end_rel = cmd_end;
            let Some(l) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(op_arg) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx)
            else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(r) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let tex = if star && double {
                format!(
                    r"\left\langle{{{l}}}\middle\vert{{{op_arg}}}\middle\vert{{{r}}}\right\rangle"
                )
            } else if star {
                format!(
                    r"\vphantom{{{l}{op_arg}{r}}}\left\langle\smash{{{l}}}\middle\vert\smash{{{op_arg}}}\middle\vert\smash{{{r}}}\right\rangle"
                )
            } else {
                format!(
                    r"\vphantom{{{op_arg}}}\left\langle{{{l}}}\middle\vert\smash{{{op_arg}}}\middle\vert{{{r}}}\right\rangle"
                )
            };
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "mqty" | "matrixquantity" | "smqty" | "smallmatrixquantity" => {
            let star = consume_optional_star(stream);
            let is_small = name.starts_with('s');
            let env_n = if is_small { "smallmatrix" } else { "matrix" };
            let mut end_rel = cmd_end;
            let group = xp_group(stream, &mut end_rel);
            let Some(bracket) = xp_brackets(name, rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(paren) = xp_delimited('(', ')', rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let Some(bar) = xp_delimited('|', '|', rel_start, stream, &mut end_rel, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let mut out = String::new();
            if let Some(g) = group {
                out.push_str(&format!(r"\begin{{{env_n}}}{g}\end{{{env_n}}} "));
                push_rest_args(&mut out, bracket, paren, bar);
            } else if let Some(b) = bracket {
                out.push_str(&format!(
                    r"\left[\begin{{{env_n}}}{b}\end{{{env_n}}}\right] "
                ));
                push_rest_args(&mut out, None, paren, bar);
            } else if let Some(p) = paren {
                if star {
                    out.push_str(&format!(
                        r"\left\lgroup\begin{{{env_n}}}{p}\end{{{env_n}}}\right\rgroup "
                    ));
                } else {
                    out.push_str(&format!(
                        r"\left(\begin{{{env_n}}}{p}\end{{{env_n}}}\right) "
                    ));
                }
                push_rest_args(&mut out, None, None, bar);
            } else if let Some(v) = bar {
                out.push_str(&format!(
                    r"\left\lvert\begin{{{env_n}}}{v}\end{{{env_n}}}\right\rvert "
                ));
            } else {
                out.push_str("()");
            }
            let tex = format!(r"\mathord{{{out}}}");
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        "pmqty"
        | "Pmqty"
        | "bmqty"
        | "vmqty"
        | "Bmqty"
        | "mdet"
        | "matrixdeterminant"
        | "spmqty"
        | "sPmqty"
        | "sbmqty"
        | "svmqty"
        | "sBmqty"
        | "smdet"
        | "smallmatrixdeterminant" => {
            let is_small = name.starts_with('s');
            let env_n = if is_small { "smallmatrix" } else { "matrix" };
            let mut end_rel = cmd_end;
            let Some(body) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                ));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let (open, close) = match name {
                "pmqty" | "spmqty" => ("(", ")"),
                "Pmqty" | "sPmqty" => (r"\lgroup", r"\rgroup"),
                "bmqty" | "sbmqty" => ("[", "]"),
                "vmqty"
                | "mdet"
                | "matrixdeterminant"
                | "svmqty"
                | "smdet"
                | "smallmatrixdeterminant" => (r"\lvert", r"\rvert"),
                _ => (r"\lbrace", r"\rbrace"),
            };
            let tex = format!(r"\left{open}\begin{{{env_n}}}{body}\end{{{env_n}}}\right{close}");
            Some(lower_inline_macro_tex(&tex, rel_start, total_len, mode, ctx).await)
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
async fn splice_or_wrap_physics_grid(
    name: &str,
    prefix: &str,
    grid_cells: &str,
    suffix: &str,
    has_grid_seps: bool,
    rel_start: u32,
    total_len: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<ExtraCmdOut> {
    if ctx.budget.expansions >= MAX_EXPANSIONS {
        if ctx.is_strict() {
            ctx.strict_err_at(
                "MaxMacroSub1",
                "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
                stream.err_offset(ctx),
            );
            return Some(ExtraCmdOut::Expanded);
        }
        ctx.issue(
            "macro-loop",
            "macro expansion limit exceeded",
            rel_start,
            total_len,
        );
        return Some(ExtraCmdOut::Item(make_malformed_extra(
            name, rel_start, total_len, ctx,
        )));
    }
    ctx.budget.expansions = ctx.budget.expansions.saturating_add(1);

    let splice_into_stream = ctx.is_strict() || ctx.at_table_cell_top || !has_grid_seps;
    let expanded = if splice_into_stream {
        format!("{prefix}{grid_cells}{suffix}")
    } else {
        format!(r"{prefix}\begin{{matrix}}{grid_cells}\end{{matrix}}{suffix}")
    };

    if ctx.is_strict() && expanded.len() > ctx.max_buffer() {
        ctx.strict_err(
            "MaxBufferSize",
            "MathJax internal buffer size exceeded; is there a recursive macro call?",
            rel_start,
            total_len,
        );
        return Some(ExtraCmdOut::Expanded);
    }
    if !ctx.is_strict()
        && ctx.budget.expanded_bytes.saturating_add(expanded.len())
            > crate::semantic::lower::MAX_EXPANDED_BYTES
    {
        ctx.issue(
            "macro-buffer",
            "macro expansion buffer limit exceeded",
            rel_start,
            total_len,
        );
        return Some(ExtraCmdOut::Item(make_malformed_extra(
            name, rel_start, total_len, ctx,
        )));
    }
    ctx.budget.expanded_bytes = ctx.budget.expanded_bytes.saturating_add(expanded.len());

    if splice_into_stream {
        let toks = lex_tokens(&expanded);
        if !ctx.is_strict()
            && ctx.budget.expanded_tokens.saturating_add(toks.len())
                > crate::semantic::lower::MAX_EXPANDED_TOKENS
        {
            ctx.issue(
                "macro-buffer",
                "macro expansion buffer limit exceeded",
                rel_start,
                total_len,
            );
            return Some(ExtraCmdOut::Item(make_malformed_extra(
                name, rel_start, total_len, ctx,
            )));
        }
        ctx.budget.expanded_tokens = ctx.budget.expanded_tokens.saturating_add(toks.len());
        let abs_origin = ctx.scope_abs_base.saturating_add(rel_start);
        stream.push_expanded_tokens_with_origin(
            &toks,
            rel_start,
            total_len,
            abs_origin,
            abs_origin.saturating_add(total_len),
        );
        Some(ExtraCmdOut::Expanded)
    } else {
        Some(ExtraCmdOut::Item(
            lower_inline_macro_tex(&expanded, rel_start, total_len, mode, ctx).await,
        ))
    }
}

async fn lower_physics_grid_generator(
    name: &str,
    rel_start: u32,
    cmd_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<ExtraCmdOut> {
    match name {
        "imat" | "identitymatrix" => {
            let mut end_rel = cmd_end;
            let Some(n_s) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                )));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let Some(n_val) = parse_physics_matrix_size(&n_s, false) else {
                ctx.strict_err("InvalidNumber", "Invalid number", rel_start, total_len);
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name, rel_start, total_len, ctx,
                )));
            };
            if n_val <= 1 {
                return splice_or_wrap_physics_grid(
                    name, "", "1", "", false, rel_start, total_len, stream, mode, ctx,
                )
                .await;
            }
            let n = n_val as usize;
            if physics_grid_len(n, n, n.saturating_mul(n)) > ctx.max_buffer() {
                ctx.strict_err(
                    "MaxBufferSize",
                    "MathJax internal buffer size exceeded; is there a recursive macro call?",
                    rel_start,
                    total_len,
                );
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name, rel_start, total_len, ctx,
                )));
            }
            let mut rows = Vec::with_capacity(n);
            for r in 0..n {
                let cols: Vec<&str> = (0..n).map(|c| if r == c { "1" } else { "0" }).collect();
                rows.push(cols.join("&"));
            }
            let joined = rows.join(r"\\");
            splice_or_wrap_physics_grid(
                name, "", &joined, "", true, rel_start, total_len, stream, mode, ctx,
            )
            .await
        }
        "xmat" | "xmatrix" => {
            let star = consume_optional_star(stream);
            let mut end_rel = cmd_end;
            let Some(entry) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                )));
            };
            let Some(r_s) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                )));
            };
            let Some(c_s) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                )));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let (Some(r_val), Some(c_val)) = (
                parse_physics_matrix_size(&r_s, true),
                parse_physics_matrix_size(&c_s, true),
            ) else {
                ctx.strict_err("InvalidNumber", "Invalid number", rel_start, total_len);
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name, rel_start, total_len, ctx,
                )));
            };
            let nr = r_val.max(1) as usize;
            let nc = c_val.max(1) as usize;
            if check_xmat_buffer_exceeded(star, entry.len(), nr, nc, ctx.max_buffer()) {
                ctx.strict_err(
                    "MaxBufferSize",
                    "MathJax internal buffer size exceeded; is there a recursive macro call?",
                    rel_start,
                    total_len,
                );
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name, rel_start, total_len, ctx,
                )));
            }
            let cells = build_xmat_cells(star, &entry, nr, nc);
            splice_or_wrap_physics_grid(
                name,
                "",
                &cells,
                "",
                nr > 1 || nc > 1,
                rel_start,
                total_len,
                stream,
                mode,
                ctx,
            )
            .await
        }
        "zmat" | "zeromatrix" => {
            let mut end_rel = cmd_end;
            let Some(r_s) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                )));
            };
            let c_opt = xp_group(stream, &mut end_rel);
            let total_len = end_rel.saturating_sub(rel_start);
            let c_s = c_opt.as_deref().unwrap_or(&r_s);
            let (Some(r_val), Some(c_val)) = (
                parse_physics_matrix_size(&r_s, true),
                parse_physics_matrix_size(c_s, true),
            ) else {
                ctx.strict_err("InvalidNumber", "Invalid number", rel_start, total_len);
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name, rel_start, total_len, ctx,
                )));
            };
            let nr = r_val.max(1) as usize;
            let nc = c_val.max(1) as usize;
            if check_xmat_buffer_exceeded(false, 1, nr, nc, ctx.max_buffer()) {
                ctx.strict_err(
                    "MaxBufferSize",
                    "MathJax internal buffer size exceeded; is there a recursive macro call?",
                    rel_start,
                    total_len,
                );
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name, rel_start, total_len, ctx,
                )));
            }
            let cells = build_xmat_cells(false, "0", nr, nc);
            splice_or_wrap_physics_grid(
                name,
                "",
                &cells,
                "",
                nr > 1 || nc > 1,
                rel_start,
                total_len,
                stream,
                mode,
                ctx,
            )
            .await
        }
        "pmat" | "paulimatrix" => {
            let mut end_rel = cmd_end;
            let Some(arg) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx) else {
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                )));
            };
            let total_len = end_rel.saturating_sub(rel_start);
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
            let mat_opt = match &arg[..first] {
                "0" => Some(r"1&0\\0&1"),
                "1" | "x" | "X" => Some(r"0&1\\1&0"),
                "2" | "y" | "Y" => Some(r"0&-i\\i&0"),
                "3" | "z" | "Z" => Some(r"1&0\\0&-1"),
                _ => None,
            };
            let rest = &arg[first..];
            match mat_opt {
                Some(m) => {
                    splice_or_wrap_physics_grid(
                        name, rest, m, "", true, rel_start, total_len, stream, mode, ctx,
                    )
                    .await
                }
                None => {
                    splice_or_wrap_physics_grid(
                        name, rest, "", "", false, rel_start, total_len, stream, mode, ctx,
                    )
                    .await
                }
            }
        }
        "dmat" | "diagonalmatrix" | "admat" | "antidiagonalmatrix" => {
            let anti = name.starts_with('a');
            let mut end_rel = cmd_end;
            let Some(fill_opt) = xp_brackets(name, rel_start, stream, &mut end_rel, ctx) else {
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                )));
            };
            let Some(list_s) = read_mandatory_arg(name, rel_start, &mut end_rel, stream, ctx)
            else {
                return Some(ExtraCmdOut::Item(make_malformed_extra(
                    name,
                    rel_start,
                    end_rel.saturating_sub(rel_start),
                    ctx,
                )));
            };
            let total_len = end_rel.saturating_sub(rel_start);
            let filler = fill_opt.unwrap_or_default();
            let mut items = split_top_level_commas(&list_s);
            let mut after = String::new();
            if items.len() > 8 {
                for extra in items.split_off(8) {
                    after.push('{');
                    after.push_str(extra);
                    after.push('}');
                }
            }
            let n = items.len();
            if n == 0 {
                return splice_or_wrap_physics_grid(
                    name, "", "", &after, false, rel_start, total_len, stream, mode, ctx,
                )
                .await;
            }
            if n == 1 {
                return splice_or_wrap_physics_grid(
                    name, "", items[0], &after, false, rel_start, total_len, stream, mode, ctx,
                )
                .await;
            }
            let mut rows = Vec::with_capacity(n);
            for (r, item) in items.iter().enumerate().take(n) {
                let target_c = if anti { n - 1 - r } else { r };
                let cols: Vec<String> = (0..n)
                    .map(|c| {
                        if c == target_c {
                            format!(r"\mqty{{{item}}}")
                        } else {
                            filler.clone()
                        }
                    })
                    .collect();
                rows.push(cols.join("&"));
            }
            let joined = rows.join(r"\\");
            splice_or_wrap_physics_grid(
                name, "", &joined, &after, true, rel_start, total_len, stream, mode, ctx,
            )
            .await
        }
        _ => None,
    }
}

// ============================================================================
// `physics` xparse Argument & Matrix Helpers
// ============================================================================

fn read_mandatory_arg(
    name: &str,
    rel_start: u32,
    end_rel: &mut u32,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<String> {
    stream.skip_ws_and_comments();
    let is_missing = match stream.peek() {
        None => true,
        Some(it) => it
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::CloseBrace),
    };
    if is_missing {
        ctx.strict_err(
            "MissingArgFor",
            format!("Missing argument for \\{name}"),
            rel_start,
            end_rel.saturating_sub(rel_start),
        );
        return None;
    }
    let (s, e) = read_braced_str(stream)?;
    *end_rel = (*end_rel).max(e);
    Some(s)
}

fn xp_size(stream: &mut TokenStream, end_rel: &mut u32) -> Option<&'static str> {
    let mut size = None;
    for candidate in ["big", "Big", "bigg", "Bigg"] {
        stream.skip_ws_and_comments();
        let matched = stream
            .peek()
            .and_then(StreamItem::as_token)
            .is_some_and(|t| {
                t.kind() == TokenKind::ControlWord
                    && split_control_word_name(t.as_str()).0 == candidate
            });
        if matched && let Some(it) = stream.next() {
            *end_rel = (*end_rel).max(it.rel_start().saturating_add(it.src_len()));
            size = Some(candidate);
        }
    }
    size
}

fn xp_group(stream: &mut TokenStream, end_rel: &mut u32) -> Option<String> {
    stream.skip_ws_and_comments();
    let is_brace = stream.peek().is_some_and(|it| {
        matches!(
            it,
            StreamItem::Cst {
                elem: CstElement::Node(n),
                ..
            } if n.kind == NodeKind::BraceScope
        ) || it
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::OpenBrace)
    });
    if is_brace && let Some((s, e)) = read_braced_str(stream) {
        *end_rel = (*end_rel).max(e);
        Some(s)
    } else {
        None
    }
}

fn xp_brackets(
    name: &str,
    rel_start: u32,
    stream: &mut TokenStream,
    end_rel: &mut u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<Option<String>> {
    stream.skip_ws_and_comments();
    let is_open = stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| t.kind() == TokenKind::OpenBracket);
    if !is_open {
        return Some(None);
    }
    let open_it = stream.next().unwrap();
    *end_rel = (*end_rel).max(open_it.rel_start().saturating_add(open_it.src_len()));
    let mut out = String::new();
    let mut brace_depth = 0i32;

    while let Some(it) = stream.next() {
        *end_rel = (*end_rel).max(it.rel_start().saturating_add(it.src_len()));
        match it {
            StreamItem::Cst {
                elem: CstElement::Node(n),
                ..
            } => {
                out.push_str(&n.reconstruct_text());
            }
            StreamItem::Cst {
                elem: CstElement::Token(tok),
                ..
            }
            | StreamItem::Expanded { tok, .. } => {
                match tok.kind() {
                    TokenKind::OpenBrace => brace_depth += 1,
                    TokenKind::CloseBrace => {
                        if brace_depth <= 0 {
                            ctx.strict_err(
                                "ExtraCloseLooking",
                                "Extra close brace while looking for ']'",
                                rel_start,
                                end_rel.saturating_sub(rel_start),
                            );
                            return None;
                        }
                        brace_depth -= 1;
                    }
                    TokenKind::CloseBracket if brace_depth == 0 => {
                        return Some(Some(out));
                    }
                    _ => {}
                }
                out.push_str(tok.as_str());
            }
        }
    }
    ctx.strict_err(
        "MissingCloseBracket",
        format!("Could not find closing ']' for argument to \\{name}"),
        rel_start,
        end_rel.saturating_sub(rel_start),
    );
    None
}

fn xp_delimited(
    open_ch: char,
    close_ch: char,
    rel_start: u32,
    stream: &mut TokenStream,
    end_rel: &mut u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<Option<String>> {
    stream.skip_ws_and_comments();
    let mut open_buf = [0u8; 4];
    let open_s = open_ch.encode_utf8(&mut open_buf);
    let is_open = stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| t.as_str() == open_s);
    if !is_open {
        return Some(None);
    }
    let open_it = stream.next().unwrap();
    *end_rel = (*end_rel).max(open_it.rel_start().saturating_add(open_it.src_len()));
    let mut close_buf = [0u8; 4];
    let close_s = close_ch.encode_utf8(&mut close_buf);
    let mut out = String::new();
    let mut brace_depth = 0usize;
    let mut nested = 0usize;

    while let Some(it) = stream.next() {
        *end_rel = (*end_rel).max(it.rel_start().saturating_add(it.src_len()));
        match it {
            StreamItem::Cst {
                elem: CstElement::Node(n),
                ..
            } => {
                out.push_str(&n.reconstruct_text());
            }
            StreamItem::Cst {
                elem: CstElement::Token(tok),
                ..
            }
            | StreamItem::Expanded { tok, .. } => {
                let s = tok.as_str();
                match tok.kind() {
                    TokenKind::OpenBrace => {
                        brace_depth += 1;
                        out.push_str(s);
                    }
                    TokenKind::CloseBrace => {
                        brace_depth = brace_depth.saturating_sub(1);
                        out.push_str(s);
                    }
                    _ if brace_depth == 0 && s == close_s && nested == 0 => {
                        return Some(Some(out));
                    }
                    _ if brace_depth == 0 && s == close_s => {
                        nested -= 1;
                        out.push_str(s);
                    }
                    _ if brace_depth == 0 && open_ch != close_ch && s == open_s => {
                        nested += 1;
                        out.push_str(s);
                    }
                    _ => out.push_str(s),
                }
            }
        }
    }
    ctx.strict_err(
        "MissingCloseDelim",
        format!("Missing {close_ch}"),
        rel_start,
        end_rel.saturating_sub(rel_start),
    );
    None
}

fn xp_control_word(stream: &mut TokenStream, word: &str, end_rel: &mut u32) -> bool {
    stream.skip_ws_and_comments();
    let is_match = stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| {
            t.kind() == TokenKind::ControlWord && split_control_word_name(t.as_str()).0 == word
        });
    if is_match && let Some(it) = stream.next() {
        *end_rel = (*end_rel).max(it.rel_start().saturating_add(it.src_len()));
        true
    } else {
        false
    }
}

fn read_optional_ket_arg(stream: &mut TokenStream, end_rel: &mut u32) -> Option<String> {
    stream.skip_ws_and_comments();
    let can_read = match stream.peek() {
        None => false,
        Some(it) => match it.as_token() {
            Some(t) => {
                !matches!(t.kind(), TokenKind::CloseBrace | TokenKind::CellSep)
                    && !(t.kind() == TokenKind::ControlChar
                        && split_control_word_name(t.as_str()).0 == "\\")
                    && !(t.kind() == TokenKind::ControlWord
                        && matches!(
                            split_control_word_name(t.as_str()).0,
                            "end" | "right" | "middle" | "cr" | "newline"
                        ))
            }
            None => true,
        },
    };
    if can_read && let Some((s, e)) = read_braced_str(stream) {
        *end_rel = (*end_rel).max(e);
        Some(s)
    } else {
        None
    }
}

fn read_operator_application_source(
    name: &str,
    op: &str,
    rel_start: u32,
    stream: &mut TokenStream,
    end_rel: &mut u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<String> {
    let group = xp_group(stream, end_rel);
    let bracket = xp_brackets(name, rel_start, stream, end_rel, ctx)?;
    let paren = xp_delimited('(', ')', rel_start, stream, end_rel, ctx)?;
    Some(match (group, bracket, paren) {
        (Some(g), bracket, paren) => {
            let mut out = format!("{op} {{{g}}}");
            push_rest_args(&mut out, bracket, paren, None);
            out
        }
        (None, Some(b), paren) => {
            let mut out = physics_fbraces(false, None, r"\lbrack", r"\rbrack", op, &b);
            push_rest_args(&mut out, None, paren, None);
            out
        }
        (None, None, Some(p)) => physics_fbraces(false, None, "(", ")", op, &p),
        (None, None, None) => op.to_string(),
    })
}

fn physics_braces_inner(
    star: bool,
    size: Option<&str>,
    open: &str,
    close: &str,
    body: &str,
) -> String {
    if star {
        if let Some(sz) = size {
            format!(r"\{sz}l{open}\smash{{{body}}}\{sz}r{close}\vphantom{{{body}}}")
        } else {
            format!(r"\left{open}\smash{{{body}}}\right{close}\vphantom{{{body}}}")
        }
    } else if let Some(sz) = size {
        format!(r"\{sz}l{open}{{{body}}}\{sz}r{close}")
    } else {
        format!(r"\left{open}{{{body}}}\right{close}")
    }
}

fn physics_fbraces(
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
    } else if let Some(sz) = size {
        format!(r"\mathopen{{}}\mathclose{{\{sz}l{open}{{{body}}}}}\{sz}r{close}")
    } else {
        format!(r"\mathopen{{}}\mathclose{{\left{open}{{{body}}}\right{close}}}")
    };
    format!("{function}{argument}")
}

fn push_rest_args(
    out: &mut String,
    bracket: Option<String>,
    paren: Option<String>,
    bar: Option<String>,
) {
    if let Some(b) = bracket {
        out.push('[');
        out.push_str(&b);
        out.push(']');
    }
    if let Some(p) = paren {
        out.push('(');
        out.push_str(&p);
        out.push(')');
    }
    if let Some(v) = bar {
        out.push('|');
        out.push_str(&v);
        out.push('|');
    }
}

fn parse_physics_matrix_size(text: &str, exact: bool) -> Option<i64> {
    let t = if exact { text } else { text.trim_start() };
    let (sign, digits) = match t.strip_prefix(['-', '+']) {
        Some(d) => (if t.starts_with('-') { -1 } else { 1 }, d),
        None => (1, t),
    };
    let n = digits.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 || (exact && n != digits.len()) || (exact && sign == 1 && t.starts_with('+')) {
        return None;
    }
    let value: i64 = digits[..n.min(9)].parse().ok()?;
    if exact && value.to_string() != digits {
        return None;
    }
    Some(sign * value)
}

fn physics_grid_len(rows: usize, cols: usize, cells: usize) -> usize {
    rows.saturating_mul(cols.saturating_sub(1))
        .saturating_add(rows.saturating_sub(1).saturating_mul(2))
        .saturating_add(cells)
}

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

fn check_xmat_buffer_exceeded(
    star: bool,
    entry_len: usize,
    rows: usize,
    cols: usize,
    max_buf: usize,
) -> bool {
    let Some(cells) = rows.checked_mul(cols) else {
        return true;
    };
    let mut len = cells.saturating_mul(entry_len);
    if star {
        len = len.saturating_add(cells.saturating_mul(3));
        if rows > 1 {
            len = len.saturating_add(cols.saturating_mul(digits_up_to(rows)));
        }
        if cols > 1 {
            len = len.saturating_add(rows.saturating_mul(digits_up_to(cols)));
        }
    }
    physics_grid_len(rows, cols, len) > max_buf
}

fn build_xmat_cells(star: bool, entry: &str, rows: usize, cols: usize) -> String {
    let mut out_rows = Vec::with_capacity(rows);
    for i in 1..=rows {
        let mut row_cells = Vec::with_capacity(cols);
        for j in 1..=cols {
            if !star {
                row_cells.push(entry.to_string());
            } else {
                let mut sub = String::new();
                if rows > 1 {
                    sub.push_str(&i.to_string());
                }
                if cols > 1 {
                    sub.push_str(&j.to_string());
                }
                row_cells.push(format!("{entry}_{{{sub}}}"));
            }
        }
        out_rows.push(row_cells.join("&"));
    }
    out_rows.join(r"\\")
}

fn split_top_level_commas(list: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut chars = list.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                let _ = chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                items.push(list[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    items.push(list[start..].trim());
    items
}

// ============================================================================
// `bussproofs` (`prooftree`) Lowering
// ============================================================================

pub(crate) async fn lower_prooftree_env_body(
    cst_node: &CstNode,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    let first_row = cst_node
        .children
        .iter()
        .position(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
        .unwrap_or(usize::MAX);
    let last_row = cst_node
        .children
        .iter()
        .rposition(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
        .unwrap_or(0);

    let mut body_elems: Vec<CstElement> = Vec::new();
    if first_row <= last_row && last_row < cst_node.children.len() {
        let mut stack: Vec<(&[CstElement], usize)> =
            vec![(&cst_node.children[first_row..=last_row], 0)];
        while let Some((slice, idx)) = stack.last_mut() {
            if *idx >= slice.len() {
                stack.pop();
                continue;
            }
            let el = &slice[*idx];
            *idx += 1;
            match el {
                CstElement::Node(n) if matches!(n.kind, NodeKind::EnvRow | NodeKind::EnvCell) => {
                    stack.push((&n.children, 0));
                }
                other => body_elems.push(other.clone()),
            }
        }
    }

    let mut stream = TokenStream::from_elements(&body_elems, 0);
    let mut stack: Vec<(SemanticItem, usize)> = Vec::new();
    let mut prefix_items: Vec<SemanticItem> = Vec::new();
    let mut default_line = ProofLineSpec::Solid;
    let mut cur_line = ProofLineSpec::Solid;
    let mut left_lbl: Option<(SemanticItem, usize)> = None;
    let mut right_lbl: Option<(SemanticItem, usize)> = None;
    let mut root_at_top = false;

    while let Some(it) = stream.next() {
        let it_start = it.rel_start();
        let it_len = it.src_len();

        if let StreamItem::Cst {
            elem: CstElement::Node(ref sub_n),
            ..
        } = it
        {
            if sub_n.kind == NodeKind::MalformedScope {
                let txt = sub_n.reconstruct_text();
                if txt.starts_with('}') {
                    ctx.strict_err(
                        "ExtraCloseMissingOpen",
                        "Extra close brace or missing open brace",
                        it_start,
                        it_len,
                    );
                } else {
                    ctx.strict_err("MissingCloseBrace", "Missing close brace", it_start, it_len);
                }
                continue;
            }
            if check_cst_exceeds_max_depth(sub_n, ctx.depth.saturating_add(1)) {
                ctx.strict_err(
                    "MaxDepth",
                    "formula nested too deeply (more than 800 levels)",
                    it_start,
                    it_len,
                );
                return Arc::new(SemanticNode::new(
                    cst_node.text_len,
                    SemanticKind::Malformed {
                        label: "max nesting exceeded".into(),
                    },
                ));
            }
            let child = lower_scope_cached(
                &ctx.calls,
                sub_n,
                ctx.scope_abs_base.saturating_add(it_start),
                mode,
                ctx.env,
                ctx.cache,
                ctx.counts,
                ctx.budget,
                ctx.depth.saturating_add(1),
                false,
            )
            .await;
            ctx.merge_child_scope(&child);
            prefix_items.push(SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: remap_synthetic_node(&child.node, 0),
            });
            continue;
        }

        let Some(tok) = it.as_token() else { continue };
        match tok.kind() {
            TokenKind::Whitespace | TokenKind::Comment => continue,
            TokenKind::DollarMark => {
                let delim = tok.as_str();
                let mut math_src = String::new();
                let mut found_close = false;
                while let Some(next_it) = stream.next() {
                    if next_it
                        .as_token()
                        .is_some_and(|t| t.kind() == TokenKind::DollarMark && t.as_str() == delim)
                    {
                        found_close = true;
                        break;
                    }
                    match next_it {
                        StreamItem::Cst {
                            elem: CstElement::Node(n),
                            ..
                        } => math_src.push_str(&n.reconstruct_text()),
                        StreamItem::Cst {
                            elem: CstElement::Token(t),
                            ..
                        }
                        | StreamItem::Expanded { tok: t, .. } => math_src.push_str(t.as_str()),
                    }
                }
                if !found_close {
                    ctx.strict_err(
                        "MathNotTerminated",
                        "Math mode is not properly terminated",
                        it_start,
                        it_len,
                    );
                }
                let lowered = lower_inline_macro_tex(&math_src, 0, 0, mode, ctx).await;
                prefix_items.push(SemanticItem {
                    rel_src_start: 0,
                    src_len: 0,
                    node: remap_synthetic_node(&lowered.node, 0),
                });
                continue;
            }
            TokenKind::ControlWord | TokenKind::ControlChar => {}
            TokenKind::CloseBrace => {
                ctx.strict_err(
                    "ExtraCloseMissingOpen",
                    "Extra close brace or missing open brace",
                    it_start,
                    it_len,
                );
                continue;
            }
            _ => continue,
        }

        let (cmd, is_frozen_builtin) = split_control_word_name(tok.as_str());
        if !is_frozen_builtin
            && !cmd.is_empty()
            && let Some(mac) = ctx.probe_macro(cmd)
        {
            if ctx.budget.expansions >= MAX_EXPANSIONS {
                ctx.strict_err(
                    "MaxMacros",
                    "MathJax maximum macro substitution count exceeded; is there a recursive macro call?",
                    it_start,
                    it_len,
                );
                break;
            }
            ctx.budget.expansions += 1;
            if let Some((exp_toks, tot_end)) =
                expand_macro_invocation(&mac, &mut stream, it_start, it_len, ctx)
            {
                stream.push_expanded_tokens(&exp_toks, it_start, tot_end.saturating_sub(it_start));
            }
            continue;
        }

        match cmd {
            "noLine" => cur_line = ProofLineSpec::None,
            "solidLine" | "singleLine" => cur_line = ProofLineSpec::Solid,
            "dashedLine" => cur_line = ProofLineSpec::Dashed,
            "dottedLine" => cur_line = ProofLineSpec::Dotted,
            "doubleLine" => cur_line = ProofLineSpec::Double,
            "alwaysNoLine" => {
                default_line = ProofLineSpec::None;
                cur_line = ProofLineSpec::None;
            }
            "alwaysSolidLine" | "alwaysSingleLine" => {
                default_line = ProofLineSpec::Solid;
                cur_line = ProofLineSpec::Solid;
            }
            "alwaysDashedLine" => {
                default_line = ProofLineSpec::Dashed;
                cur_line = ProofLineSpec::Dashed;
            }
            "alwaysDottedLine" => {
                default_line = ProofLineSpec::Dotted;
                cur_line = ProofLineSpec::Dotted;
            }
            "alwaysDoubleLine" => {
                default_line = ProofLineSpec::Double;
                cur_line = ProofLineSpec::Double;
            }
            "rootAtTop" | "alwaysRootAtTop" => root_at_top = true,
            "rootAtBottom" | "alwaysRootAtBottom" => root_at_top = false,
            "fCenter" | "DisplayProof" => {}
            "LeftLabel" | "LL" => {
                let Some(lbl_item) =
                    read_and_lower_proof_arg(cmd, it_start, it_len, false, &mut stream, ctx).await
                else {
                    continue;
                };
                let d = sem_node_depth_bounded(&lbl_item.node);
                left_lbl = Some((lbl_item, d));
            }
            "RightLabel" | "RL" => {
                let Some(lbl_item) =
                    read_and_lower_proof_arg(cmd, it_start, it_len, false, &mut stream, ctx).await
                else {
                    continue;
                };
                let d = sem_node_depth_bounded(&lbl_item.node);
                right_lbl = Some((lbl_item, d));
            }
            "AxiomC" | "AXC" => {
                let Some(ax_item) =
                    read_and_lower_proof_arg(cmd, it_start, it_len, true, &mut stream, ctx).await
                else {
                    continue;
                };
                let d = sem_node_depth_bounded(&ax_item.node);
                if ctx.depth.saturating_add(d) > MAX_NESTING {
                    ctx.strict_err(
                        "MaxDepth",
                        "formula nested too deeply (more than 800 levels)",
                        it_start,
                        it_len,
                    );
                    return Arc::new(SemanticNode::new(
                        cst_node.text_len,
                        SemanticKind::Malformed {
                            label: "max nesting exceeded".into(),
                        },
                    ));
                }
                stack.push((ax_item, d));
            }
            "Axiom" => {
                let Some(seq) =
                    read_sequent_dollar(cmd, it_start, it_len, &mut stream, mode, ctx).await
                else {
                    continue;
                };
                let d = sem_node_depth_bounded(&seq.node);
                if ctx.depth.saturating_add(d) > MAX_NESTING {
                    ctx.strict_err(
                        "MaxDepth",
                        "formula nested too deeply (more than 800 levels)",
                        it_start,
                        it_len,
                    );
                    return Arc::new(SemanticNode::new(
                        cst_node.text_len,
                        SemanticKind::Malformed {
                            label: "max nesting exceeded".into(),
                        },
                    ));
                }
                stack.push((seq, d));
            }
            "UnaryInfC" | "UIC" | "BinaryInfC" | "BIC" | "TrinaryInfC" | "TernaryInfC" | "TIC"
            | "QuaternaryInfC" | "QuinaryInfC" | "UnaryInf" | "BinaryInf" | "TrinaryInf"
            | "TernaryInf" | "QuaternaryInf" | "QuinaryInf" => {
                let arity = match cmd {
                    "UnaryInfC" | "UIC" | "UnaryInf" => 1,
                    "BinaryInfC" | "BIC" | "BinaryInf" => 2,
                    "TrinaryInfC" | "TernaryInfC" | "TIC" | "TrinaryInf" | "TernaryInf" => 3,
                    "QuaternaryInfC" | "QuaternaryInf" => 4,
                    _ => 5,
                };
                if stack.len() < arity {
                    ctx.strict_err(
                        "BadProofTree",
                        "Proof tree badly specified.",
                        it_start,
                        it_len,
                    );
                }
                let take_n = stack.len().min(arity);
                let drained: Vec<(SemanticItem, usize)> =
                    stack.drain(stack.len() - take_n..).collect();
                let premises_depth = drained.iter().map(|(_, d)| *d).max().unwrap_or(0);
                if ctx.depth.saturating_add(premises_depth).saturating_add(1) > MAX_NESTING {
                    ctx.strict_err(
                        "MaxDepth",
                        "formula nested too deeply (more than 800 levels)",
                        it_start,
                        it_len,
                    );
                    return Arc::new(SemanticNode::new(
                        cst_node.text_len,
                        SemanticKind::Malformed {
                            label: "max nesting exceeded".into(),
                        },
                    ));
                }
                let premises: Vec<SemanticItem> = drained.into_iter().map(|(it, _)| it).collect();

                let is_c_form = cmd.ends_with('C');
                let Some(conclusion) = (if is_c_form {
                    read_and_lower_proof_arg(cmd, it_start, it_len, true, &mut stream, ctx).await
                } else {
                    read_sequent_dollar(cmd, it_start, it_len, &mut stream, mode, ctx).await
                }) else {
                    continue;
                };
                let conc_depth = sem_node_depth_bounded(&conclusion.node);
                let left_pair = left_lbl.take();
                let right_pair = right_lbl.take();
                let total_depth = premises_depth
                    .max(conc_depth)
                    .max(left_pair.as_ref().map_or(0, |(_, d)| *d))
                    .max(right_pair.as_ref().map_or(0, |(_, d)| *d))
                    .saturating_add(1);
                if ctx.depth.saturating_add(total_depth) > MAX_NESTING {
                    ctx.strict_err(
                        "MaxDepth",
                        "formula nested too deeply (more than 800 levels)",
                        it_start,
                        it_len,
                    );
                    return Arc::new(SemanticNode::new(
                        cst_node.text_len,
                        SemanticKind::Malformed {
                            label: "max nesting exceeded".into(),
                        },
                    ));
                }
                let line = cur_line;
                cur_line = default_line;
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                stack.push((
                    SemanticItem {
                        rel_src_start: 0,
                        src_len: 0,
                        node: Arc::new(SemanticNode::new(
                            0,
                            SemanticKind::Inference(Box::new(InferenceSpec {
                                premises: premises.into(),
                                conclusion,
                                left: left_pair.map(|(it, _)| it),
                                right: right_pair.map(|(it, _)| it),
                                line,
                                root_at_top,
                            })),
                        )),
                    },
                    total_depth,
                ));
            }
            _ => {
                // Non-proof command inside `prooftree`: lower via inline stream (`ProofTreeItem::inner`).
                let abs_s = ctx.scope_abs_base.saturating_add(it_start);
                let mut single = TokenStream::from_items(vec![StreamItem::Expanded {
                    tok: tok.clone(),
                    rel_start: 0,
                    src_len: it_len,
                    origin_start: abs_s,
                    origin_end: abs_s.saturating_add(it_len),
                }]);
                let (lowered_items, _) =
                    lower_stream_until(&mut single, mode, ctx, StopCond::None).await;
                for mut item in lowered_items {
                    item.rel_src_start = 0;
                    item.src_len = 0;
                    item.node = remap_synthetic_node(&item.node, 0);
                    prefix_items.push(item);
                }
            }
        }
    }

    let proofs: Vec<SemanticItem> = stack.into_iter().map(|(it, _)| it).collect();
    let tree_len = if prefix_items.is_empty() {
        cst_node.text_len
    } else {
        0
    };
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let tree_node = Arc::new(SemanticNode::new(
        tree_len,
        SemanticKind::ProofTree {
            proofs: proofs.into(),
        },
    ));
    if prefix_items.is_empty() {
        tree_node
    } else {
        prefix_items.push(SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: tree_node,
        });
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        Arc::new(SemanticNode::new(
            cst_node.text_len,
            SemanticKind::Row {
                items: prefix_items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        ))
    }
}

/// Reads a `{text}` (or single-token) argument for `\AxiomC`, `\UnaryInfC`, `\LeftLabel`, `\RightLabel`
/// directly from CST elements without stringifying/re-lexing `BraceScope` subtrees.
async fn read_and_lower_proof_arg(
    cmd: &str,
    it_start: u32,
    it_len: u32,
    trim_outer_ws: bool,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    stream.skip_ws_and_comments();
    let Some(arg_it) = stream.next() else {
        ctx.strict_err(
            "MissingArgFor",
            format!("Missing argument for \\{cmd}"),
            it_start,
            it_len,
        );
        return None;
    };
    let text_mode = ScopeMode {
        in_text: true,
        font: FontChoice::Roman,
        bold_mode: false,
    };
    if let StreamItem::Cst {
        elem: CstElement::Node(ref brace_n),
        ..
    } = arg_it
        && brace_n.kind == NodeKind::BraceScope
        && brace_n.children.len() >= 2
    {
        let mut inner = &brace_n.children[1..brace_n.children.len() - 1];
        if trim_outer_ws {
            while let Some(first) = inner.first() {
                if first
                    .as_token()
                    .is_some_and(|t| matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
                {
                    inner = &inner[1..];
                } else {
                    break;
                }
            }
            while let Some(last) = inner.last() {
                if last
                    .as_token()
                    .is_some_and(|t| matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
                {
                    inner = &inner[..inner.len() - 1];
                } else {
                    break;
                }
            }
        }
        let mut sub_stream = TokenStream::from_elements(inner, 0);
        let saved_grp = ctx.enter_local_group();
        ctx.depth = ctx.depth.saturating_add(1);
        let (mut items, _) =
            lower_stream_until(&mut sub_stream, text_mode, ctx, StopCond::None).await;
        ctx.depth = ctx.depth.saturating_sub(1);
        ctx.exit_local_group(saved_grp);
        for item in &mut items {
            item.rel_src_start = 0;
            item.src_len = 0;
            item.node = remap_synthetic_node(&item.node, 0);
        }
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return Some(SemanticItem {
            rel_src_start: 0,
            src_len: 0,
            node: Arc::new(SemanticNode::new(
                0,
                SemanticKind::Row {
                    items: items.into(),
                    is_brace_scope: false,
                    edit_zone: false,
                },
            )),
        });
    }

    // Fallback for expanded brace group or single unbraced token.
    let raw_str = match arg_it {
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } => n.reconstruct_text(),
        StreamItem::Cst {
            elem: CstElement::Token(tok),
            ..
        }
        | StreamItem::Expanded { tok, .. } => {
            if tok.kind() == TokenKind::CloseBrace {
                ctx.strict_err(
                    "ExtraCloseMissingOpen",
                    "Extra close brace or missing open brace",
                    it_start,
                    it_len,
                );
                return None;
            }
            if tok.kind() == TokenKind::OpenBrace {
                let grp = collect_expanded_brace_group(stream);
                grp.iter().map(CstToken::as_str).collect()
            } else {
                tok.as_str().to_string()
            }
        }
    };
    let s = if trim_outer_ws {
        raw_str.trim()
    } else {
        raw_str.as_str()
    };
    let lowered = lower_inline_macro_tex(&format!(r"\text{{{s}}}"), 0, 0, text_mode, ctx).await;
    Some(SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: lowered.node,
    })
}

async fn read_sequent_dollar(
    cmd: &str,
    it_start: u32,
    it_len: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<SemanticItem> {
    stream.skip_ws_and_comments();
    let has_open_dollar = stream
        .peek()
        .and_then(StreamItem::as_token)
        .is_some_and(|t| t.as_str() == "$");
    if !has_open_dollar {
        ctx.strict_err(
            "IllegalUseOfCommand",
            format!("Use of \\{cmd} does not match its definition."),
            it_start,
            it_len,
        );
        return None;
    }
    let _ = stream.next();
    let mut inside = String::new();
    let mut found_close = false;
    let mut brace_depth = 0i32;
    while let Some(it) = stream.next() {
        match it {
            StreamItem::Cst {
                elem: CstElement::Node(n),
                ..
            } => inside.push_str(&n.reconstruct_text()),
            StreamItem::Cst {
                elem: CstElement::Token(tok),
                ..
            }
            | StreamItem::Expanded { tok, .. } => {
                match tok.kind() {
                    TokenKind::OpenBrace => brace_depth += 1,
                    TokenKind::CloseBrace => {
                        if brace_depth <= 0 {
                            ctx.strict_err(
                                "ExtraCloseLooking",
                                "Extra close brace while looking for $",
                                it_start,
                                it_len,
                            );
                            return None;
                        }
                        brace_depth -= 1;
                    }
                    TokenKind::DollarMark if brace_depth == 0 && tok.as_str() == "$" => {
                        found_close = true;
                        break;
                    }
                    _ => {}
                }
                inside.push_str(tok.as_str());
            }
        }
    }
    if !found_close {
        ctx.strict_err(
            "TokenNotFoundForCommand",
            format!("Could not find $ for \\{cmd}"),
            it_start,
            it_len,
        );
        return None;
    }

    const FCENTER: &str = r"\fCenter";
    let Some(at) = find_control_word_pos(&inside, FCENTER) else {
        ctx.strict_err(
            "MissingProofCommand",
            format!("Missing \\fCenter in \\{cmd}."),
            it_start,
            it_len,
        );
        return None;
    };
    let lhs = &inside[..at];
    let after = at + FCENTER.len();
    let rhs_end =
        find_control_word_pos(&inside[after..], FCENTER).map_or(inside.len(), |k| after + k);
    let rhs = &inside[after..rhs_end];

    let p0 = lower_inline_macro_tex(lhs, 0, 0, mode, ctx).await;
    let p1 = lower_inline_macro_tex(FCENTER, 0, 0, mode, ctx).await;
    let p2 = lower_inline_macro_tex(rhs, 0, 0, mode, ctx).await;
    let z = |it: SemanticItem| SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: it.node,
    };
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Some(SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::Sequent {
                parts: Box::new([z(p0), z(p1), z(p2)]),
            },
        )),
    })
}

fn find_control_word_pos(haystack: &str, needle: &str) -> Option<usize> {
    let mut offset = 0usize;
    while let Some(rel) = haystack[offset..].find(needle) {
        let pos = offset + rel;
        let after = pos + needle.len();
        if !haystack[after..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Some(pos);
        }
        offset = after;
    }
    None
}

/// Iteratively computes the nesting depth of a [`CstNode`] without C-stack recursion.
fn check_cst_exceeds_max_depth(root: &CstNode, start_depth: usize) -> bool {
    let mut stack: Vec<(&CstNode, usize)> = vec![(root, start_depth)];
    while let Some((node, d)) = stack.pop() {
        if d > MAX_NESTING {
            return true;
        }
        for el in node.children.iter() {
            if let CstElement::Node(child) = el {
                stack.push((child.as_ref(), d + 1));
            }
        }
    }
    false
}

/// Iteratively computes the tree depth of a [`SemanticNode`] (capped at `MAX_NESTING + 2`)
/// without C-stack recursion.
fn sem_node_depth_bounded(root: &SemanticNode) -> usize {
    let cap = MAX_NESTING + 2;
    let mut deepest = 0usize;
    let mut stack: Vec<(&SemanticNode, usize)> = vec![(root, 1)];
    while let Some((node, level)) = stack.pop() {
        if level > deepest {
            deepest = level;
            if deepest >= cap {
                return deepest;
            }
        }
        let next = level + 1;
        match &node.kind {
            SemanticKind::Row { items, .. } | SemanticKind::ProofTree { proofs: items } => {
                for it in items.iter() {
                    stack.push((&it.node, next));
                }
            }
            SemanticKind::OpAtom { body: Some(b), .. }
            | SemanticKind::Radical { deg: None, body: b }
            | SemanticKind::Accent { body: b, .. }
            | SemanticKind::BarLine { body: b, .. }
            | SemanticKind::HorizBrace { body: b, .. }
            | SemanticKind::Boxed { body: b, .. }
            | SemanticKind::Phantom { body: b, .. }
            | SemanticKind::Smash { body: b, .. }
            | SemanticKind::Lap { body: b, .. }
            | SemanticKind::Shift { body: b, .. }
            | SemanticKind::VBox { body: b, .. }
            | SemanticKind::ClassOverride { body: b, .. }
            | SemanticKind::Discretionary(b)
            | SemanticKind::IndentAlign { body: b, .. }
            | SemanticKind::HalfPhantom(b) => {
                stack.push((&b.node, next));
            }
            SemanticKind::Radical {
                deg: Some(d),
                body: b,
            } => {
                stack.push((&d.node, next));
                stack.push((&b.node, next));
            }
            SemanticKind::Scripts { base, sup, sub, .. } => {
                stack.push((&base.node, next));
                if let Some(s) = sup {
                    stack.push((&s.node, next));
                }
                if let Some(s) = sub {
                    stack.push((&s.node, next));
                }
            }
            SemanticKind::SideSet {
                left_sup,
                left_sub,
                right_sup,
                right_sub,
                op,
            } => {
                stack.push((&op.node, next));
                for s in [left_sup, left_sub, right_sup, right_sub]
                    .into_iter()
                    .flatten()
                {
                    stack.push((&s.node, next));
                }
            }
            SemanticKind::Frac { num, den, .. }
            | SemanticKind::CenterOver {
                base: num,
                over: den,
                ..
            } => {
                stack.push((&num.node, next));
                stack.push((&den.node, next));
            }
            SemanticKind::DelimGroup { segments, .. } => {
                for seg in segments.iter() {
                    stack.push((&seg.node, next));
                }
            }
            SemanticKind::Stack {
                base, over, under, ..
            } => {
                stack.push((&base.node, next));
                if let Some(o) = over {
                    stack.push((&o.node, next));
                }
                if let Some(u) = under {
                    stack.push((&u.node, next));
                }
            }
            SemanticKind::ExtArrow { over, under, .. } => {
                if let Some(o) = over {
                    stack.push((&o.node, next));
                }
                if let Some(u) = under {
                    stack.push((&u.node, next));
                }
            }
            SemanticKind::Strike { body, tip, .. } => {
                stack.push((&body.node, next));
                if let Some(t) = tip {
                    stack.push((&t.node, next));
                }
            }
            SemanticKind::MathChoice { choices } => {
                for c in choices.iter() {
                    stack.push((&c.node, next));
                }
            }
            SemanticKind::Table(spec) => {
                for r in spec.rows.iter() {
                    for c in r.cells.iter() {
                        stack.push((&c.node, next));
                    }
                }
            }
            SemanticKind::Inference(spec) => {
                for p in spec.premises.iter() {
                    stack.push((&p.node, next));
                }
                stack.push((&spec.conclusion.node, next));
                if let Some(ref l) = spec.left {
                    stack.push((&l.node, next));
                }
                if let Some(ref r) = spec.right {
                    stack.push((&r.node, next));
                }
            }
            SemanticKind::Sequent { parts } => {
                for p in parts.iter() {
                    stack.push((&p.node, next));
                }
            }
            SemanticKind::Enclose(spec) => {
                stack.push((&spec.body.node, next));
            }
            _ => {}
        }
    }
    deepest
}

// ============================================================================
// `amscd` (`CD`) Commutative Diagram Lowering
// ============================================================================

pub(crate) async fn lower_cd_env_body(
    cst_node: &CstNode,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Arc<SemanticNode> {
    let (colspace, rowspace, harrowsize, varrowsize, hide_horiz) = ctx.amscd_opts();

    let col_gap_dim =
        parse_dim_str(&colspace).unwrap_or_else(|| SemDim::fixed_em(em_from_f32(0.5)));
    let row_gap_em = parse_dim_str(&rowspace).map_or_else(|| em_from_f32(0.5), |d| d.value);

    let minw_dim = ctx
        .probe_macro("@minCDarrowwidth")
        .and_then(|d| {
            let s: String = d.body.iter().map(CstToken::as_str).collect();
            parse_dim_str(s.trim())
                .or_else(|| s.trim().parse::<EmUnit>().ok().map(SemDim::fixed_em))
        })
        .or_else(|| parse_dim_str(&harrowsize))
        .unwrap_or_else(|| SemDim::fixed_em(em_from_f32(3.0)));

    let minh_em = ctx
        .probe_macro("@minCDarrowheight")
        .and_then(|d| {
            let s: String = d.body.iter().map(CstToken::as_str).collect();
            parse_dim_str(s.trim())
                .map(|dim| dim.value)
                .or_else(|| s.trim().parse::<EmUnit>().ok())
        })
        .or_else(|| parse_dim_str(&varrowsize).map(|d| d.value))
        .unwrap_or_else(|| em_from_f32(1.75));

    let saved_grp = ctx.enter_local_group();

    let first_row = cst_node
        .children
        .iter()
        .position(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
        .unwrap_or(usize::MAX);
    let last_row = cst_node
        .children
        .iter()
        .rposition(|c| c.as_node().is_some_and(|n| n.kind == NodeKind::EnvRow))
        .unwrap_or(0);

    let mut raw_rows: Vec<String> = Vec::new();
    if first_row <= last_row && last_row < cst_node.children.len() {
        for el in &cst_node.children[first_row..=last_row] {
            if let Some(rn) = el.as_node().filter(|n| n.kind == NodeKind::EnvRow) {
                raw_rows.push(rn.reconstruct_text());
            }
        }
    }

    let make_empty_cell = || SemanticItem {
        rel_src_start: 0,
        src_len: 0,
        node: Arc::new(SemanticNode::new(
            0,
            SemanticKind::Row {
                items: Arc::from(&[][..]),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    };

    let mut rows_out: Vec<TableRow> = Vec::new();
    let mut max_cols = 0usize;

    for (r_idx, row_str) in raw_rows.iter().enumerate() {
        if r_idx + 1 == raw_rows.len() && row_str.trim().is_empty() && !rows_out.is_empty() {
            continue;
        }
        let arrow_row = r_idx % 2 == 1;
        let mut cells: Vec<SemanticItem> = Vec::new();
        let mut cur_buf = String::new();
        let chars: Vec<char> = row_str.chars().collect();
        let mut i = 0usize;

        while i < chars.len() {
            let ch = chars[i];
            if ch == '\\' && i + 1 < chars.len() {
                cur_buf.push(ch);
                cur_buf.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if ch == '&' {
                let trimmed = cur_buf.trim().to_string();
                cur_buf.clear();
                if !trimmed.is_empty() {
                    let it = lower_inline_macro_tex(&trimmed, 0, 0, mode, ctx).await;
                    cells.push(SemanticItem {
                        rel_src_start: 0,
                        src_len: 0,
                        node: it.node,
                    });
                } else if cells.is_empty() {
                    cells.push(make_empty_cell());
                }
                i += 1;
                continue;
            }
            if ch == '@' {
                let mut look = i + 1;
                while look < chars.len() && chars[look].is_whitespace() {
                    look += 1;
                }
                if let Some(&dir) = chars.get(look)
                    && matches!(dir, '>' | '<' | 'V' | 'A' | '=' | '|' | '.')
                {
                    let trimmed = cur_buf.trim().to_string();
                    cur_buf.clear();
                    if !trimmed.is_empty() {
                        let it = lower_inline_macro_tex(&trimmed, 0, 0, mode, ctx).await;
                        cells.push(SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: it.node,
                        });
                    }
                    let pad = (cells.len() + usize::from(!arrow_row)) % 2;
                    for _ in 0..pad {
                        cells.push(make_empty_cell());
                    }
                    i = look + 1;
                    let arrow_cell = match dir {
                        '|' => SemanticItem {
                            rel_src_start: 0,
                            src_len: 0,
                            node: Arc::new(SemanticNode::new(
                                0,
                                SemanticKind::FixedDelim {
                                    delim: Some('\u{2016}'),
                                    target_total_em: minh_em.max(em_from_f32(1.8)),
                                    class: SemAtomClass::Ord,
                                },
                            )),
                        },
                        '=' => {
                            let rule_a = SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: Arc::new(SemanticNode::new(
                                    0,
                                    SemanticKind::Rule {
                                        width: minw_dim,
                                        ascent: SemDim::fixed_em(em_from_f32(0.04)),
                                        descent: SemDim::ZERO,
                                        raise: SemDim::font_em(em_from_f32(0.24)),
                                        visible: true,
                                    },
                                )),
                            };
                            let back = SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: Arc::new(SemanticNode::new(
                                    0,
                                    SemanticKind::Kern(SemDim {
                                        value: -minw_dim.value,
                                        unit: minw_dim.unit,
                                    }),
                                )),
                            };
                            let rule_b = SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: Arc::new(SemanticNode::new(
                                    0,
                                    SemanticKind::Rule {
                                        width: minw_dim,
                                        ascent: SemDim::fixed_em(em_from_f32(0.04)),
                                        descent: SemDim::ZERO,
                                        raise: SemDim::ZERO,
                                        visible: true,
                                    },
                                )),
                            };
                            let inner_row = Arc::new(SemanticNode::new(
                                0,
                                SemanticKind::Row {
                                    items: Arc::from([rule_a, back, rule_b]),
                                    is_brace_scope: false,
                                    edit_zone: false,
                                },
                            ));
                            SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: Arc::new(SemanticNode::new(
                                    0,
                                    SemanticKind::ClassOverride {
                                        class: SemAtomClass::Rel,
                                        body: SemanticItem {
                                            rel_src_start: 0,
                                            src_len: 0,
                                            node: inner_row,
                                        },
                                    },
                                )),
                            }
                        }
                        '.' => make_empty_cell(),
                        '>' | '<' => {
                            let a_str = read_cd_chars_until(&chars, &mut i, dir, ctx);
                            let b_str = read_cd_chars_until(&chars, &mut i, dir, ctx);
                            let ov = if a_str.trim().is_empty() {
                                Some(make_empty_cell())
                            } else {
                                let it = lower_inline_macro_tex(&a_str, 0, 0, mode, ctx).await;
                                Some(SemanticItem {
                                    rel_src_start: 0,
                                    src_len: 0,
                                    node: it.node,
                                })
                            };
                            let un = if b_str.trim().is_empty() {
                                None
                            } else {
                                let it = lower_inline_macro_tex(&b_str, 0, 0, mode, ctx).await;
                                Some(SemanticItem {
                                    rel_src_start: 0,
                                    src_len: 0,
                                    node: it.node,
                                })
                            };
                            let ext_arrow = SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: Arc::new(SemanticNode::new(
                                    0,
                                    SemanticKind::ExtArrow {
                                        arrow_ch: if dir == '>' { '\u{2192}' } else { '\u{2190}' },
                                        over: ov,
                                        under: un,
                                        min_width_em: minw_dim.value,
                                        custom_kerns_mu: None,
                                    },
                                )),
                            };
                            if hide_horiz {
                                let smashed = SemanticItem {
                                    rel_src_start: 0,
                                    src_len: 0,
                                    node: Arc::new(SemanticNode::new(
                                        0,
                                        SemanticKind::Smash {
                                            body: ext_arrow,
                                            zero_ascent: true,
                                            zero_descent: true,
                                        },
                                    )),
                                };
                                let strut = SemanticItem {
                                    rel_src_start: 0,
                                    src_len: 0,
                                    node: Arc::new(SemanticNode::new(
                                        0,
                                        SemanticKind::Rule {
                                            width: SemDim::ZERO,
                                            ascent: SemDim::font_em(em_from_f32(0.67)),
                                            descent: SemDim::ZERO,
                                            raise: SemDim::ZERO,
                                            visible: false,
                                        },
                                    )),
                                };
                                SemanticItem {
                                    rel_src_start: 0,
                                    src_len: 0,
                                    node: Arc::new(SemanticNode::new(
                                        0,
                                        SemanticKind::Row {
                                            items: Arc::from([smashed, strut]),
                                            is_brace_scope: false,
                                            edit_zone: false,
                                        },
                                    )),
                                }
                            } else {
                                ext_arrow
                            }
                        }
                        _ => {
                            let a_str = read_cd_chars_until(&chars, &mut i, dir, ctx);
                            let b_str = read_cd_chars_until(&chars, &mut i, dir, ctx);
                            let arrow_ch = if dir == 'V' { '\u{2193}' } else { '\u{2191}' };
                            let mut seq = Vec::new();
                            if !a_str.trim().is_empty() {
                                let l = lower_inline_macro_tex(
                                    &format!(r"\llap{{\vcenter{{\scriptstyle {a_str}}}}}"),
                                    0,
                                    0,
                                    mode,
                                    ctx,
                                )
                                .await;
                                seq.push(SemanticItem {
                                    rel_src_start: 0,
                                    src_len: 0,
                                    node: l.node,
                                });
                            }
                            seq.push(SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: Arc::new(SemanticNode::new(
                                    0,
                                    SemanticKind::FixedDelim {
                                        delim: Some(arrow_ch),
                                        target_total_em: minh_em.max(em_from_f32(1.8)),
                                        class: SemAtomClass::Ord,
                                    },
                                )),
                            });
                            if !b_str.trim().is_empty() {
                                let r = lower_inline_macro_tex(
                                    &format!(r"\rlap{{\vcenter{{\scriptstyle {b_str}}}}}"),
                                    0,
                                    0,
                                    mode,
                                    ctx,
                                )
                                .await;
                                seq.push(SemanticItem {
                                    rel_src_start: 0,
                                    src_len: 0,
                                    node: r.node,
                                });
                            }
                            SemanticItem {
                                rel_src_start: 0,
                                src_len: 0,
                                node: Arc::new(SemanticNode::new(
                                    0,
                                    SemanticKind::Row {
                                        items: seq.into(),
                                        is_brace_scope: false,
                                        edit_zone: false,
                                    },
                                )),
                            }
                        }
                    };
                    cells.push(arrow_cell);
                    continue;
                }
            }
            cur_buf.push(ch);
            i += 1;
        }
        let trimmed = cur_buf.trim().to_string();
        if !trimmed.is_empty() {
            let it = lower_inline_macro_tex(&trimmed, 0, 0, mode, ctx).await;
            cells.push(SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: it.node,
            });
        }
        if cells.is_empty() {
            cells.push(make_empty_cell());
        }
        max_cols = max_cols.max(cells.len());
        rows_out.push(TableRow {
            cells: cells.into(),
            extra_space: SemDim::ZERO,
            row_surface: PaintToken::Inherit,
            cell_surfaces: Arc::from(&[][..]),
            col0_placement: None,
        });
    }

    ctx.exit_local_group(saved_grp);

    let num_cols = max_cols.max(1);
    let cols: Vec<ColSpec> = (0..num_cols)
        .map(|c| ColSpec {
            align: ColPlacement::Mid,
            gap_after: if c + 1 < num_cols {
                col_gap_dim
            } else {
                SemDim::ZERO
            },
        })
        .collect();
    let n_rows = rows_out.len();
    let spec = TableSpec {
        env_name: "CD".to_string(),
        rows: rows_out.into(),
        cols: cols.into(),
        array_slots: None,
        cell_style: Some(MathLevel::Inline),
        cell_cramped: false,
        anchor: VertAnchor::Axis,
        open_delim: None,
        close_delim: None,
        row_baseline_em: em_from_f32(2.0),
        row_line_gap_em: row_gap_em,
        strut_ascent_em: 0,
        strut_descent_em: 0,
        edge_pad_em: 0,
        min_width: None,
        col_surfaces: Arc::from(&[][..]),
        h_rules: vec![StrokeKind::None; n_rows + 1].into(),
        h_rule_runs: None,
        v_rules: vec![StrokeKind::None; num_cols + 1].into(),
        is_pair_alignment: false,
        mathstrut: false,
        intertexts: vec![false; n_rows].into(),
        sides: None,
    };
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    Arc::new(SemanticNode::new(
        cst_node.text_len,
        SemanticKind::Table(Box::new(spec)),
    ))
}

fn read_cd_chars_until(
    chars: &[char],
    i: &mut usize,
    stop: char,
    ctx: &mut LowerCtx<'_, '_>,
) -> String {
    while *i < chars.len() && chars[*i].is_whitespace() {
        *i += 1;
    }
    let mut out = String::new();
    let mut brace_depth = 0i32;
    while *i < chars.len() {
        let c = chars[*i];
        *i += 1;
        if c == '\\' {
            out.push(c);
            if *i < chars.len() {
                if chars[*i].is_ascii_alphabetic() {
                    while *i < chars.len() && chars[*i].is_ascii_alphabetic() {
                        out.push(chars[*i]);
                        *i += 1;
                    }
                } else {
                    out.push(chars[*i]);
                    *i += 1;
                }
            }
            continue;
        }
        if c == '{' {
            brace_depth += 1;
            out.push(c);
        } else if c == '}' {
            if brace_depth <= 0 {
                ctx.strict_err(
                    "ExtraCloseLooking",
                    format!("Extra close brace while looking for {stop}"),
                    0,
                    0,
                );
                return out;
            }
            brace_depth -= 1;
            out.push(c);
        } else if brace_depth == 0 && c == stop {
            return out;
        } else {
            out.push(c);
        }
    }
    ctx.strict_err(
        "TokenNotFoundForCommand",
        format!("Could not find {stop} for @"),
        0,
        0,
    );
    out
}
