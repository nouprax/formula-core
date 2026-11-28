//! MathJax's `base/BaseMethods.ts`: the parse methods of the base package.

use crate::ast::{AtomClass, Length, Limits, Node, Operator};
use crate::symbols;
use crate::tex::base::items::{SUB, SUP, script_of, style_switch};
use crate::tex::node_factory::{self, Mml};
use crate::tex::parse_util;
use crate::tex::source::Source;
use crate::tex::stack_item::{EnvProp, StackItem};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, PResult};
use crate::tex::unit_util;

/// The string argument `i`.
fn arg_str(args: &[Arg], i: usize) -> Option<&str> {
    args.get(i).and_then(Arg::as_str)
}

/// The number argument `i`.
fn arg_num(args: &[Arg], i: usize) -> Option<f64> {
    args.get(i).and_then(Arg::as_num)
}

/// `Open`: `{`.
pub fn open(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    let item = parser.item_factory_create("open");
    parser.push(item)?;
    DONE
}

/// `Close`: `}`.
pub fn close(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    let item = parser.item_factory_create("close");
    parser.push(item)?;
    DONE
}

/// `Bar`: `|`, an ordinary symbol.
pub fn bar(parser: &mut TexParser<'_>, c: &str, _: &[Arg]) -> PResult {
    let ch = c.chars().next().unwrap_or('|');
    parser.push_node(Node::Symbol {
        ch,
        class: AtomClass::Ord,
    })?;
    DONE
}

/// `Tilde`: `~`, plain TeX's `\penalty\@M\ `: a space where the line may
/// not break. MathJax gives `\ ` (and `\` before a line break) the same
/// method; in TeX it is the control space, interword glue where a line may
/// break.
pub fn tilde(parser: &mut TexParser<'_>, c: &str, _: &[Arg]) -> PResult {
    if c != "~" {
        parser.push_node(Node::Kern(Length::font(0.25)))?;
        return DONE;
    }
    parser.push_node(Node::Penalty(10000))?;
    parser.push_node(Node::Kern(Length::font(0.25)))?;
    DONE
}

/// `Space`: spaces are ignored in math.
pub fn space(_parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    DONE
}

/// `Superscript`: `^`.
pub fn superscript(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    script(parser, SUP)
}

/// `Subscript`: `_`.
pub fn subscript(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    script(parser, SUB)
}

/// `Superscript` and `Subscript`: the base (the node before, or the base
/// and primes of a `prime` item) waits in a `subsup` item for its script.
fn script(parser: &mut TexParser<'_>, position: &'static str) -> PResult {
    if parser.get_next().is_some_and(|c| c.is_ascii_digit()) {
        // Don't treat numbers as a unit: `x^12` is `x^1 2`.
        let at = parser.i + 1;
        let s = parser.string();
        let mut spliced = s.slice(0..at);
        spliced.push_str_at(" ", s.origin(at.min(s.len())));
        spliced.push(&s.slice_from(at));
        parser.set_string(spliced);
    }
    let mut primes = None;
    let base = if parser.stack.top(1).is_some_and(|t| t.is_kind("prime")) {
        let mut top = parser.stack.pop().expect("a prime item");
        let mut nodes = top.base_mut().take_nodes();
        primes = nodes.pop();
        nodes.pop()
    } else {
        parser.stack.prev()
    };
    let base = base.unwrap_or(Node::Row(Vec::new()));
    if script_of(&base, position).is_some() {
        return Err(if position == SUP {
            TexError::new("DoubleExponent", "Double exponent: use braces to clarify", &[])
        } else {
            TexError::new("DoubleSubscripts", "Double subscripts: use braces to clarify", &[])
        });
    }
    let base = match base {
        scripts @ Node::Scripts { .. } => scripts,
        base => Node::Scripts {
            base: Box::new(base),
            sup: None,
            sub: None,
        },
    };
    let mut item = parser.item_factory_create("subsup");
    item.base_mut().push(base);
    item.base_mut().set_property("position", position);
    if let Some(primes) = primes {
        item.base_mut().set_property("primes", primes);
    }
    parser.push(item)?;
    DONE
}

/// The primes `'`, `''`, `'''`, `''''` make (`\prime`, `\dprime`, ...).
const PRIMES: [&str; 5] = ["", "\u{2032}", "\u{2033}", "\u{2034}", "\u{2057}"];

/// `Prime`: `'`, and the primes right after it.
pub fn prime(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    let base = parser.stack.prev().unwrap_or(Node::Row(Vec::new()));
    if script_of(&base, SUP).is_some() {
        return Err(TexError::new(
            "DoubleExponentPrime",
            "Prime causes double exponent: use braces to clarify",
            &[],
        ));
    }
    let mut n = 0;
    parser.i -= 1;
    loop {
        n += 1;
        parser.i += 1;
        match parser.get_next() {
            Some('\'' | '\u{2019}') => {}
            _ => break,
        }
    }
    let sup: String = match PRIMES.get(n) {
        Some(p) => p.to_string(),
        None => "\u{2032}".repeat(n),
    };
    let primes = node_factory::ord_atom(
        sup.chars()
            .map(|ch| Node::Symbol {
                ch,
                class: AtomClass::Ord,
            })
            .collect(),
    );
    let mut item = parser.item_factory_create("prime");
    item.base_mut().push(base);
    item.base_mut().push(primes);
    parser.push(item)?;
    DONE
}

/// `Comment`: `%` to the end of the line.
pub fn comment(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    while parser.i < parser.string().len() && !parser.string()[parser.i..].starts_with('\n') {
        parser.i += parser.get_code_point().len_utf8();
    }
    DONE
}

/// `Hash`: `#` is a macro parameter, not math.
pub fn hash(_parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    Err(TexError::new(
        "CantUseHash1",
        "You can't use 'macro parameter character #' in math mode",
        &[],
    ))
}

/// `MathFont`: `\mathbf{...}` and friends: the argument in a font.
pub fn math_font(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let variant = arg_str(args, 0).unwrap_or("");
    let italic = arg_str(args, 1).unwrap_or("");
    let text = parser.get_arg(name)?;
    let mut env = parser.stack.env().borrow().clone();
    env.insert("font".into(), EnvProp::Str(variant.into()));
    env.insert("italicFont".into(), EnvProp::Str(italic.into()));
    env.insert("noAutoOP".into(), EnvProp::Bool(true));
    let mml = TexParser::new(text, &env, parser.configuration)?.mml();
    let nodes = mml.map_or(Vec::new(), Mml::into_nodes);
    parser.push_node(node_factory::ord_atom(nodes))?;
    DONE
}

/// `SetFont`: `\rm` and friends: the font to the end of the group.
pub fn set_font(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    let font = arg_str(args, 0).unwrap_or("");
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("font".into(), EnvProp::Str(font.into()));
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

/// `SetStyle`: `\displaystyle` and friends.
pub fn set_style(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    let tex_style = arg_str(args, 0).unwrap_or("T").to_string();
    {
        let env = parser.stack.env();
        let mut env = env.borrow_mut();
        env.insert("style".into(), EnvProp::Str(tex_style.clone()));
        env.insert("level".into(), EnvProp::Num(arg_num(args, 2).unwrap_or(0.0)));
    }
    let mut item = parser.item_factory_create("style");
    item.base_mut().set_property("switch", style_switch(&tex_style));
    parser.push(item)?;
    DONE
}

/// LaTeX's sizes at 10pt (size10.clo), where MathJax's differ: MathJax
/// 4's `\tiny` is 0.6, `\large` 1.095, `\Large` 1.2, and so on.
fn latex_size(name: &str) -> Option<f64> {
    Some(match name {
        "\\tiny" => 0.5,
        "\\large" => 1.2,
        "\\Large" => 1.44,
        "\\LARGE" => 1.728,
        "\\huge" => 2.074,
        "\\Huge" => 2.488,
        _ => return None,
    })
}

/// `SetSize`: `\large` and friends. The LaTeX commands set LaTeX's sizes;
/// `\Tiny`, `\SMALL`, `\Small` and `\HUGE`, which only MathJax has,
/// MathJax's.
pub fn set_size(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let size = latex_size(name).or_else(|| arg_num(args, 0)).unwrap_or(1.0);
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("size".into(), EnvProp::Num(size));
    let mut item = parser.item_factory_create("style");
    item.base_mut().set_property("switch", Node::SizeSwitch(size as f32));
    parser.push(item)?;
    DONE
}

/// `NamedFn`: `\sin` and friends: an operator name, with no limits.
pub fn named_fn(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let id = arg_str(args, 0).map_or_else(|| name[1..].to_string(), String::from);
    let text = symbols::operator_name(&name[1..]).map_or(id, |(t, _)| t.to_string());
    let mut item = parser.item_factory_create("fn");
    item.base_mut().push(Node::Operator {
        op: Operator::Name(text),
        limits: Limits::Never,
    });
    parser.push(item)?;
    DONE
}

/// `NamedOp`: `\lim` and friends: an operator name with limits in display
/// style.
pub fn named_op(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let id = arg_str(args, 0).map_or_else(|| name[1..].to_string(), String::from);
    let (text, limits) = symbols::operator_name(&name[1..]).map_or((id, Limits::Display), |(t, l)| (t.to_string(), l));
    parser.push_node(Node::Operator {
        op: Operator::Name(text),
        limits,
    })?;
    DONE
}

/// The operator `node` is or has as its base, to change its limits.
fn operator_mut(node: &mut Node) -> Option<&mut Limits> {
    match node {
        Node::Operator { limits, .. } => Some(limits),
        Node::Scripts { base, .. } => operator_mut(base),
        _ => None,
    }
}

/// `Limits`: `\limits` and `\nolimits`, on the operator before.
pub fn limits(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    let limits = args.first().is_some_and(Arg::truthy);
    let cs = parser.current_cs.clone();
    let Some(op) = parser.stack.prev_peek_mut().and_then(operator_mut) else {
        return Err(TexError::new("MisplacedLimits", "%1 is allowed only on operators", &[&cs]));
    };
    *op = if limits { Limits::Always } else { Limits::Never };
    DONE
}

/// `Over`: `\over`, `\atop`, `\above`, `\choose` and friends.
pub fn over(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let open = arg_str(args, 0).map(String::from);
    let close = arg_str(args, 1).map(String::from);
    let mut item = parser.item_factory_create("over");
    item.base_mut().set_property("name", parser.current_cs.clone());
    if open.is_some() || close.is_some() {
        item.base_mut().set_property("ldelim", open.clone().unwrap_or_default());
        item.base_mut().set_property("rdelim", close.clone().unwrap_or_default());
    } else if name.ends_with("withdelims") {
        let l = parser.get_delimiter(name, false)?;
        let r = parser.get_delimiter(name, false)?;
        item.base_mut().set_property("ldelim", l);
        item.base_mut().set_property("rdelim", r);
    }
    if name.starts_with("\\above") {
        let dimen = parser.get_dimen(name)?;
        let em = unit_util::dimen2em(&dimen) as f64;
        item.base_mut().set_property("thickness", em);
    } else if name.starts_with("\\atop") || open.is_some() || close.is_some() {
        item.base_mut().set_property("thickness", 0.0);
    }
    parser.push(item)?;
    DONE
}

/// `Frac`: `\frac{num}{den}`.
pub fn frac(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let num = node_factory::ord_atom(parser.parse_arg(name)?.into_nodes());
    let den = node_factory::ord_atom(parser.parse_arg(name)?.into_nodes());
    parser.push_node(Node::Frac {
        num: Box::new(num),
        den: Box::new(den),
    })?;
    DONE
}

/// `Sqrt`: `\sqrt[n]{arg}`.
pub fn sqrt(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let n = parser.get_brackets(name, false)?;
    let mut arg = parser.get_arg(name)?;
    if arg.as_str() == "\\frac" {
        let a = parser.get_arg(&arg)?;
        let b = parser.get_arg(&arg)?;
        let at = arg.origin(0);
        arg.push_str_at("{", at);
        arg.push(&a);
        arg.push_str_at("}{", at);
        arg.push(&b);
        arg.push_str_at("}", at);
    }
    let radicand = node_factory::ord_atom(parser.sub_parse(arg)?.map_or(Vec::new(), Mml::into_nodes));
    let node = match n.filter(|n| !n.is_empty()) {
        None => Node::Sqrt(Box::new(radicand)),
        Some(n) => Node::Root {
            degree: Box::new(parse_root(parser, n)?),
            radicand: Box::new(radicand),
        },
    };
    parser.push_node(node)?;
    DONE
}

/// `Root`: `\root n \of {arg}`.
pub fn root(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let n = parser.get_up_to(name, "\\of")?;
    let radicand = node_factory::ord_atom(parser.parse_arg(name)?.into_nodes());
    let degree = parse_root(parser, n)?;
    parser.push_node(Node::Root {
        degree: Box::new(degree),
        radicand: Box::new(radicand),
    })?;
    DONE
}

/// `parseRoot`: a root's degree, where `\uproot` and `\leftroot` may be
/// used.
fn parse_root(parser: &mut TexParser<'_>, n: Source) -> Result<Node, TexError> {
    let mut env = parser.stack.env().borrow().clone();
    env.insert("inRoot".into(), EnvProp::Bool(true));
    let mml = TexParser::new(n, &env, parser.configuration)?.mml();
    Ok(Node::Row(mml.map_or(Vec::new(), Mml::into_nodes)))
}

/// `LeftRight`: `\left`, `\middle` and `\right`, by their names.
pub fn left_right(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let first = &name[1..];
    let delim = parser.get_delimiter(name, false)?;
    let mut item = parser.item_factory_create(first);
    item.base_mut().set_property("delim", delim);
    if let Some(color) = parser.stack.env_get("color") {
        item.base_mut().set_property("color", color.as_str().unwrap_or_default());
    }
    parser.push(item)?;
    DONE
}

/// `TeXAtom`: `\mathord`, `\mathop`, `\mathbin` and friends, by TeX class.
pub fn tex_atom(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let class = tex_class(arg_num(args, 0).unwrap_or(0.0));
    if class == AtomClass::Op {
        let arg = parser.get_arg(name)?;
        let body = parser.sub_parse(arg)?.map_or(Vec::new(), Mml::into_nodes);
        let mut item = parser.item_factory_create("fn");
        item.base_mut().push(Node::Operator {
            op: Operator::Body(Box::new(node_factory::ord_atom(body))),
            limits: Limits::Display,
        });
        parser.push(item)?;
        return DONE;
    }
    let body = parser.parse_arg(name)?.into_nodes();
    parser.push_node(Node::Atom {
        class,
        body: Box::new(node_factory::ord_atom(body)),
    })?;
    DONE
}

/// MathJax's `TEXCLASS` numbers.
pub fn tex_class(n: f64) -> AtomClass {
    match n as i32 {
        1 => AtomClass::Op,
        2 => AtomClass::Bin,
        3 => AtomClass::Rel,
        4 => AtomClass::Open,
        5 => AtomClass::Close,
        6 => AtomClass::Punct,
        7 => AtomClass::Inner,
        _ => AtomClass::Ord,
    }
}

/// `Accent`: `\hat` and friends.
pub fn accent(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let body = parser.parse_arg(name)?.into_node();
    let (accent, stretchy) = symbols::accent_command(&name[1..]).unwrap_or_else(|| {
        let c = arg_str(args, 0).and_then(|s| s.chars().next()).unwrap_or('\u{302}');
        (c, args.get(1).is_some_and(Arg::truthy))
    });
    parser.push_node(Node::Accent {
        accent,
        body: Box::new(body),
        stretchy,
    })?;
    DONE
}

/// `Spacer`: `\,` and friends: math glue, in em of the math quad.
pub fn spacer(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let node = match symbols::space_command(&name[1..]) {
        Some(Length {
            em,
            unit: crate::ast::LengthUnit::Math,
        }) => Node::Space(em),
        Some(length) => Node::Kern(length),
        None => Node::Space(arg_num(args, 0).unwrap_or(0.0) as f32),
    };
    parser.push_node(node)?;
    DONE
}

/// `Macro`: a macro's replacement text, with its arguments substituted,
/// in place of the macro.
pub fn r#macro(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let at = parser.string().origin(parser.i.saturating_sub(1));
    let mut text = Source::synthetic(arg_str(args, 0).unwrap_or(""), at);
    let argcount = arg_num(args, 1).unwrap_or(0.0) as usize;
    if argcount > 0 {
        let mut values = Vec::new();
        if let Some(def) = arg_str(args, 2) {
            let optional = parser.get_brackets(name, false)?;
            values.push(optional.unwrap_or_else(|| Source::synthetic(def, at)));
        }
        while values.len() < argcount {
            values.push(parser.get_arg(name)?);
        }
        text = parse_util::substitute_args(parser, &values, &text)?;
    }
    let rest = parser.rest();
    let spliced = parse_util::add_args(parser, &text, &rest)?;
    parser.splice(spliced);
    parse_util::check_max_macros(parser, true)?;
    DONE
}

/// A method not yet translated.
macro_rules! pending {
    ($($name:ident),* $(,)?) => {
        $(
            #[doc = concat!("`", stringify!($name), "`: not yet translated.")]
            pub fn $name(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
                let _ = parser;
                Err(TexError::new("NotYet", "%1 is not yet translated", &[name]))
            }
        )*
    };
}

pending!(
    allow_break, begin_end, break_align, build_rel, cr, cr_latex,
    discretionary_times, dots, entry, f_box, frame_box, h_box, h_fill, h_line, handle_label,
    hsize, hskip, lap, linebreak, make_big, make_box, math_choice, matrix,
    mml_token, move_left_right, move_root, new_column_type, nonscript, not, overset, overunderset,
    par_box, phantom, raise_lower, rule, smash, strut, under_over, underset, v_box, r#break,
    handle_ref, handle_no_tag,
);

/// An environment method not yet translated.
macro_rules! pending_env {
    ($($name:ident),* $(,)?) => {
        $(
            #[doc = concat!("`", stringify!($name), "`: not yet translated.")]
            pub fn $name(_parser: &mut TexParser<'_>, begin: Box<dyn StackItem>, _: &[Arg]) -> PResult {
                Err(TexError::new("NotYet", "%1 is not yet translated", &[&begin.get_name()]))
            }
        )*
    };
}

pending_env!(aligned_array, eqn_array, equation, indent_align);
