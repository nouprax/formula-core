//! MathJax's `base/BaseMethods.ts`: the parse methods of the base package.

use crate::ast::Span;
use crate::ast::{AtomClass, ColumnAlign, Length, Limits, Node, Operator};
use crate::symbols;
use crate::tex::base::items::start_entry;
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
pub(crate) fn open(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    let item = parser.item_factory_create("open");
    parser.push(item)?;
    DONE
}

/// `Close`: `}`.
pub(crate) fn close(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    let item = parser.item_factory_create("close");
    parser.push(item)?;
    DONE
}

/// `Bar`: `|`, an ordinary symbol.
pub(crate) fn bar(parser: &mut TexParser<'_>, c: &str, _: &[Arg]) -> PResult {
    let ch = c.chars().next().unwrap_or('|');
    parser.push_node(Node::Symbol {
        ch,
        class: AtomClass::Ord,
        span: Span::NONE,
    })?;
    DONE
}

/// `Tilde`: `~`, plain TeX's `\penalty\@M\ `: a space where the line may
/// not break. MathJax gives `\ ` (and `\` before a line break) the same
/// method; in TeX it is the control space, interword glue where a line may
/// break.
pub(crate) fn tilde(parser: &mut TexParser<'_>, c: &str, _: &[Arg]) -> PResult {
    if c != "~" {
        parser.push_node(Node::Kern(Length::font(0.25), Span::NONE))?;
        return DONE;
    }
    parser.push_node(Node::Penalty(10000, Span::NONE))?;
    parser.push_node(Node::Kern(Length::font(0.25), Span::NONE))?;
    DONE
}

/// `Space`: spaces are ignored in math.
pub(crate) fn space(_parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    DONE
}

/// `Superscript`: `^`.
pub(crate) fn superscript(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    script(parser, SUP)
}

/// `Subscript`: `_`.
pub(crate) fn subscript(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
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
        spliced.push_str_at(" ", s.byte_span(at.min(s.len())));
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
    let base = base.unwrap_or(Node::Row(Vec::new(), Span::NONE));
    if script_of(&base, position).is_some() {
        return Err(if position == SUP {
            TexError::new(
                "DoubleExponent",
                "Double exponent: use braces to clarify",
                &[],
            )
        } else {
            TexError::new(
                "DoubleSubscripts",
                "Double subscripts: use braces to clarify",
                &[],
            )
        });
    }
    // A node with scripts (under html's `\style` too, which is on it)
    // takes another in the same scripts.
    let base = match base {
        scripts
            if matches!(
                scripts.unstyled(),
                Node::Scripts { .. } | Node::AdjustLimits(_, _)
            ) =>
        {
            scripts
        }
        base => Node::Scripts {
            base: Box::new(base),
            sup: None,
            sub: None,
            span: Span::NONE,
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
pub(crate) fn prime(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    let base = parser
        .stack
        .prev()
        .unwrap_or(Node::Row(Vec::new(), Span::NONE));
    if script_of(&base, SUP).is_some() {
        return Err(TexError::new(
            "DoubleExponentPrime",
            "Prime causes double exponent: use braces to clarify",
            &[],
        ));
    }
    // MathJax's `do { n++; parser.i++; c = parser.GetNext() } while (...)`,
    // going past each prime by its length (`’` is three bytes).
    let mut n = 1;
    while let Some(c @ ('\'' | '\u{2019}')) = parser.get_next() {
        parser.i += c.len_utf8();
        n += 1;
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
                span: Span::NONE,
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
pub(crate) fn comment(parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    while parser.i < parser.string().len() && !parser.string()[parser.i..].starts_with('\n') {
        parser.i += parser.get_code_point().len_utf8();
    }
    DONE
}

/// `Hash`: `#` is a macro parameter, not math.
pub(crate) fn hash(_parser: &mut TexParser<'_>, _c: &str, _: &[Arg]) -> PResult {
    Err(TexError::new(
        "CantUseHash1",
        "You can't use 'macro parameter character #' in math mode",
        &[],
    ))
}

/// `MathFont`: `\mathbf{...}` and friends: the argument in a font.
pub(crate) fn math_font(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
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
pub(crate) fn set_font(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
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
pub(crate) fn set_style(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    let tex_style = arg_str(args, 0).unwrap_or("T").to_string();
    {
        let env = parser.stack.env();
        let mut env = env.borrow_mut();
        env.insert("style".into(), EnvProp::Str(tex_style.clone()));
        env.insert(
            "level".into(),
            EnvProp::Num(arg_num(args, 2).unwrap_or(0.0)),
        );
    }
    let mut item = parser.item_factory_create("style");
    item.base_mut()
        .set_property("switch", style_switch(&tex_style));
    parser.push(item)?;
    DONE
}

/// LaTeX's sizes at 10pt (size10.clo): MathJax 4's `\tiny` is 0.6,
/// `\large` 1.095, `\Large` 1.2, and so on, and fontsizev3's (MathJax
/// 3's) `\small` 0.85 and `\LARGE` 1.73.
pub(crate) fn latex_size(name: &str) -> Option<f64> {
    Some(match name {
        "\\tiny" => 0.5,
        "\\scriptsize" => 0.7,
        "\\footnotesize" => 0.8,
        "\\small" => 0.9,
        "\\normalsize" => 1.0,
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
pub(crate) fn set_size(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let size = latex_size(name).or_else(|| arg_num(args, 0)).unwrap_or(1.0);
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("size".into(), EnvProp::Num(size));
    let mut item = parser.item_factory_create("style");
    item.base_mut()
        .set_property("switch", Node::SizeSwitch(size as f32, Span::NONE));
    parser.push(item)?;
    DONE
}

/// `NamedFn`: `\sin` and friends: an operator name, with no limits.
pub(crate) fn named_fn(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let id = arg_str(args, 0).map_or_else(|| name[1..].to_string(), String::from);
    let text = symbols::operator_name(&name[1..]).map_or(id, |(t, _)| t.to_string());
    let mut item = parser.item_factory_create("fn");
    item.base_mut().push(Node::Operator {
        op: Operator::Name(text),
        limits: Limits::Never,
        span: Span::NONE,
    });
    parser.push(item)?;
    DONE
}

/// `NamedOp`: `\lim` and friends: an operator name with limits in display
/// style.
pub(crate) fn named_op(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let id = arg_str(args, 0).map_or_else(|| name[1..].to_string(), String::from);
    let (text, limits) = symbols::operator_name(&name[1..])
        .map_or((id, Limits::Display), |(t, l)| (t.to_string(), l));
    parser.push_node(Node::Operator {
        op: Operator::Name(text),
        limits,
        span: Span::NONE,
    })?;
    DONE
}

/// The operator `node` is or has as its base, to change its limits.
fn operator_mut(node: &mut Node) -> Option<&mut Limits> {
    match node {
        // html's `\style`, on the operator itself.
        Node::Styled { body, .. } => operator_mut(body),
        Node::Operator { limits, .. } => Some(limits),
        Node::Scripts { base, .. } => operator_mut(base),
        // After mathtools' `\adjustlimits`, its second operator's.
        Node::AdjustLimits(a, _) => Some(&mut std::rc::Rc::make_mut(a).limits),
        _ => None,
    }
}

/// `Limits`: `\limits` and `\nolimits`, on the operator before.
pub(crate) fn limits(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    let limits = args.first().is_some_and(Arg::truthy);
    let cs = parser.current_cs.clone();
    let Some(op) = parser.stack.prev_peek_mut().and_then(operator_mut) else {
        return Err(TexError::new(
            "MisplacedLimits",
            "%1 is allowed only on operators",
            &[&cs],
        ));
    };
    *op = if limits {
        Limits::Always
    } else {
        Limits::Never
    };
    DONE
}

/// `Over`: `\over`, `\atop`, `\above`, `\choose` and friends.
pub(crate) fn over(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let open = arg_str(args, 0).map(String::from);
    let close = arg_str(args, 1).map(String::from);
    let mut item = parser.item_factory_create("over");
    item.base_mut()
        .set_property("name", parser.current_cs.clone());
    if open.is_some() || close.is_some() {
        item.base_mut()
            .set_property("ldelim", open.clone().unwrap_or_default());
        item.base_mut()
            .set_property("rdelim", close.clone().unwrap_or_default());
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
pub(crate) fn frac(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let num = math_field(parser, name)?;
    let den = math_field(parser, name)?;
    parser.push_node(Node::Frac {
        num: Box::new(num),
        den: Box::new(den),
        span: Span::NONE,
    })?;
    DONE
}

/// `Sqrt`: `\sqrt[n]{arg}`.
pub(crate) fn sqrt(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let n = parser.get_brackets(name, false)?;
    let mut arg = parser.get_arg(name)?;
    if arg.as_str() == "\\frac" {
        let a = parser.get_arg(&arg)?;
        let b = parser.get_arg(&arg)?;
        let at = arg.byte_span(0);
        arg.push_str_at("{", at);
        arg.push(&a);
        arg.push_str_at("}{", at);
        arg.push(&b);
        arg.push_str_at("}", at);
    }
    let radicand =
        node_factory::ord_atom(parser.sub_parse(arg)?.map_or(Vec::new(), Mml::into_nodes));
    let node = match n.filter(|n| !n.is_empty()) {
        None => Node::Sqrt(Box::new(radicand), Span::NONE),
        Some(n) => Node::Root {
            degree: Box::new(parse_root(parser, n)?),
            radicand: Box::new(radicand),
            span: Span::NONE,
        },
    };
    parser.push_node(node)?;
    DONE
}

/// `Root`: `\root n \of {arg}`.
pub(crate) fn root(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let n = parser.get_up_to(name, "\\of")?;
    let radicand = math_field(parser, name)?;
    let degree = parse_root(parser, n)?;
    parser.push_node(Node::Root {
        degree: Box::new(degree),
        radicand: Box::new(radicand),
        span: Span::NONE,
    })?;
    DONE
}

/// `parseRoot`: a root's degree, where `\uproot` and `\leftroot` may be
/// used.
fn parse_root(parser: &mut TexParser<'_>, n: Source) -> Result<Node, TexError> {
    let mut env = parser.stack.env().borrow().clone();
    env.insert("inRoot".into(), EnvProp::Bool(true));
    let inner = TexParser::new(n, &env, parser.configuration)?;
    let global = |id: &str| {
        inner
            .stack
            .global
            .borrow()
            .get(id)
            .and_then(EnvProp::as_num_ref)
            .unwrap_or(0.0) as f32
    };
    let (up, left) = (global("upRoot"), global("leftRoot"));
    let degree = Node::Row(inner.mml().map_or(Vec::new(), Mml::into_nodes), Span::NONE);
    Ok(if up == 0.0 && left == 0.0 {
        degree
    } else {
        Node::Shift {
            dx: Length::math(-left / 18.0),
            dy: Length::math(up / 18.0),
            body: Box::new(degree),
            span: Span::NONE,
        }
    })
}

/// `LeftRight`: `\left`, `\middle` and `\right`, by their names.
pub(crate) fn left_right(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let first = &name[1..];
    let delim = parser.get_delimiter(name, false)?;
    let mut item = parser.item_factory_create(first);
    item.base_mut().set_property("delim", delim);
    if let Some(color) = parser.stack.env_get("color") {
        item.base_mut()
            .set_property("color", color.as_str().unwrap_or_default());
    }
    parser.push(item)?;
    DONE
}

/// `TeXAtom`: `\mathord`, `\mathop`, `\mathbin` and friends, by TeX class.
pub(crate) fn tex_atom(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let class = tex_class(arg_num(args, 0).unwrap_or(0.0));
    if class == AtomClass::Op {
        let body = math_field(parser, name)?;
        let mut item = parser.item_factory_create("fn");
        item.base_mut().push(Node::Operator {
            op: Operator::Body(Box::new(body)),
            limits: Limits::Display,
            span: Span::NONE,
        });
        parser.push(item)?;
        return DONE;
    }
    let body = math_field(parser, name)?;
    parser.push_node(Node::Atom {
        class,
        body: Box::new(body),
        span: Span::NONE,
    })?;
    DONE
}

/// MathJax's `TEXCLASS` numbers.
pub(crate) fn tex_class(n: f64) -> AtomClass {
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
pub(crate) fn accent(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let body = math_field(parser, name)?;
    let (accent, stretchy) = symbols::accent_command(&name[1..]).unwrap_or_else(|| {
        let c = arg_str(args, 0)
            .and_then(|s| s.chars().next())
            .unwrap_or('\u{302}');
        (c, args.get(1).is_some_and(Arg::truthy))
    });
    parser.push_node(Node::Accent {
        accent,
        body: Box::new(body),
        stretchy,
        span: Span::NONE,
    })?;
    DONE
}

/// `Spacer`: `\,` and friends: math glue, in em of the math quad.
pub(crate) fn spacer(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let node = match symbols::space_command(&name[1..]) {
        Some(Length {
            em,
            unit: crate::ast::LengthUnit::Math,
        }) => Node::Space(em, Span::NONE),
        Some(length) => Node::Kern(length, Span::NONE),
        None => Node::Space(arg_num(args, 0).unwrap_or(0.0) as f32, Span::NONE),
    };
    parser.push_node(node)?;
    DONE
}

/// `Macro`: a macro's replacement text, with its arguments substituted,
/// in place of the macro.
pub(crate) fn r#macro(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let at = parser.call_span();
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

/// A math field (the TeXbook, chapter 17): a group's list, as an Ord atom
/// of it, or the one token's node. MathJax's `GetArgument` gives the same
/// text for `\mathrel=` and `\mathrel{=}`; TeX does not treat them alike
/// (the second is an Ord atom inside), so the brace is looked at first.
pub(crate) fn math_field(parser: &mut TexParser<'_>, name: &str) -> Result<Node, TexError> {
    let braced = parser.get_next() == Some('{');
    let mml = parser.parse_arg(name)?;
    Ok(if braced {
        node_factory::ord_atom(mml.into_nodes())
    } else {
        mml.into_node()
    })
}

/// `Strut`: plain TeX's `\strut`, an invisible rule 8.6pt high and 3pt
/// deep (at 10pt, as the AST measures in em).
pub(crate) fn strut(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    parser.push_node(Node::Strut {
        height: 0.84,
        depth: 0.36,
        span: Span::NONE,
    })?;
    DONE
}

/// `Phantom`: `\phantom`, `\vphantom` (`v`) and `\hphantom` (`h`).
pub(crate) fn phantom(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let v = args.first().is_some_and(Arg::truthy);
    let h = args.get(1).is_some_and(Arg::truthy);
    let body = math_field(parser, name)?;
    parser.push_node(Node::Phantom {
        body: Box::new(body),
        h: h || !v,
        v: v || !h,
        span: Span::NONE,
    })?;
    DONE
}

/// `Smash`: `\smash[tb]{...}`.
pub(crate) fn smash(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let bt = unit_util::trim_spaces(&parser.get_brackets_or(name, "")?);
    let body = math_field(parser, name)?;
    let (top, bottom) = match bt.as_str() {
        "b" => (false, true),
        "t" => (true, false),
        _ => (true, true),
    };
    parser.push_node(Node::Smash {
        body: Box::new(body),
        top,
        bottom,
        span: Span::NONE,
    })?;
    DONE
}

/// `Lap`: `\llap` and `\rlap`.
pub(crate) fn lap(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let body = math_field(parser, name)?;
    parser.push_node(Node::Lap {
        side: if name == "\\llap" {
            crate::ast::LapSide::Left
        } else {
            crate::ast::LapSide::Right
        },
        body: Box::new(body),
        span: Span::NONE,
    })?;
    DONE
}

/// A dimension as `GetDimen` reads it, as an AST length.
fn get_length(parser: &mut TexParser<'_>, name: &str) -> Result<Length, TexError> {
    let dimen = parser.get_dimen(name)?;
    Ok(unit_util::length(&dimen).unwrap_or_default())
}

/// `RaiseLower`: `\raise` and `\lower`, on the box after.
pub(crate) fn raise_lower(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let h = get_length(parser, name)?;
    let dy = if name == "\\lower" { -h } else { h };
    let mut item = parser.item_factory_create("position");
    item.base_mut()
        .set_property("name", parser.current_cs.clone());
    item.base_mut().set_property("move", "vertical");
    item.base_mut()
        .set_property("dx", Node::Kern(Length::default(), Span::NONE));
    item.base_mut()
        .set_property("dy", Node::Kern(dy, Span::NONE));
    parser.push(item)?;
    DONE
}

/// `MoveLeftRight`: `\moveleft` and `\moveright`, on the box after.
pub(crate) fn move_left_right(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let h = get_length(parser, name)?;
    let dx = if name == "\\moveleft" { -h } else { h };
    let mut item = parser.item_factory_create("position");
    item.base_mut()
        .set_property("name", parser.current_cs.clone());
    item.base_mut().set_property("move", "horizontal");
    item.base_mut()
        .set_property("dx", Node::Kern(dx, Span::NONE));
    item.base_mut()
        .set_property("dy", Node::Kern(Length::default(), Span::NONE));
    parser.push(item)?;
    DONE
}

/// `Hskip`: `\hskip`, `\hspace`, `\mskip`, `\mspace`, and `\kern` and
/// `\mkern` (`nobreak`). The skips are glue, whose stretch and shrink
/// (`plus 1fil minus 2pt`) TeX reads as part of it (the TeXbook, chapter
/// 12); MathJax reads none, and sets them as letters. Outside an
/// alignment glue has nothing to stretch or shrink to, so the AST keeps
/// its natural width.
pub(crate) fn hskip(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    // LaTeX's `\hspace*`, a space a line break keeps: in a formula, the
    // same (MathJax has no star).
    if name == "\\hspace" {
        parser.get_star();
    }
    let length = get_length(parser, name)?;
    if !args.first().is_some_and(Arg::truthy) {
        for keyword in ["plus", "minus"] {
            skip_glue_part(parser, keyword);
        }
    }
    parser.push_node(Node::Kern(length, Span::NONE))?;
    DONE
}

/// Skips `keyword` (`plus`, `minus`) and the dimension or `fil` unit
/// after it, if they are there.
fn skip_glue_part(parser: &mut TexParser<'_>, keyword: &str) {
    let start = parser.i;
    parser.get_next();
    if !parser.string()[parser.i..].starts_with(keyword) {
        parser.i = start;
        return;
    }
    let after = parser.i + keyword.len();
    let rest = &parser.string()[after..];
    if let Some((_, _, n)) = unit_util::match_dimen(rest, true) {
        parser.i = after + n;
        return;
    }
    // A number of `fil`, `fill` or `filll`.
    let b = rest.as_bytes();
    let mut i = b.iter().take_while(|c| c.is_ascii_whitespace()).count();
    let n = b[i..]
        .iter()
        .take_while(|c| c.is_ascii_digit() || matches!(c, b'.' | b',' | b'-' | b'+'))
        .count();
    i += n;
    i += b[i..]
        .iter()
        .take_while(|c| c.is_ascii_whitespace())
        .count();
    if b[i..].starts_with(b"fil") {
        i += 3;
        i += b[i..].iter().take_while(|&&c| c == b'l').count();
        parser.i = after + i;
    } else {
        parser.i = start;
    }
}

/// `Nonscript`: `\nonscript`, on the space after.
pub(crate) fn nonscript(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let item = parser.item_factory_create("nonscript");
    parser.push(item)?;
    DONE
}

/// `Rule`: `\Rule{w}{h}{d}`, and `\Space` (`blank`).
pub(crate) fn rule_box(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let width = get_length(parser, name)?;
    let height = get_length(parser, name)?;
    let depth = get_length(parser, name)?;
    parser.push_node(Node::Rule {
        width,
        height,
        depth,
        raise: Length::default(),
        visible: arg_str(args, 0) != Some("blank"),
        span: Span::NONE,
    })?;
    DONE
}

/// `rule`: LaTeX's `\rule[raise]{w}{h}`.
pub(crate) fn rule(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let raise = match parser.get_brackets(name, false)? {
        Some(v) => unit_util::length(&v).ok_or_else(|| {
            TexError::new(
                "MissingDimOrUnits",
                "Missing dimension or its units for %1",
                &[name],
            )
        })?,
        None => Length::default(),
    };
    let width = get_length(parser, name)?;
    let height = get_length(parser, name)?;
    parser.push_node(Node::Rule {
        width,
        height,
        depth: Length::default(),
        raise,
        visible: true,
        span: Span::NONE,
    })?;
    DONE
}

/// `MakeBig`: `\big` and friends: a delimiter of a fixed size. The sizes
/// are amsmath's (`\big@size` multiples: 1.2, 1.8, 2.4 and 3 em); MathJax's
/// are 1.2, 1.62, 2.05 and 2.47 em.
pub(crate) fn make_big(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let class = tex_class(arg_num(args, 0).unwrap_or(0.0));
    let height = match arg_num(args, 1).unwrap_or(0.85) {
        s if s < 1.0 => 1.2,
        s if s < 1.3 => 1.8,
        s if s < 1.6 => 2.4,
        _ => 3.0,
    };
    let delim = parser.get_delimiter(name, true)?;
    parser.push_node(Node::SizedDelimiter {
        delim: node_factory::delimiter_char(Some(&delim)),
        height,
        class,
        span: Span::NONE,
    })?;
    DONE
}

/// The penalties MathJax's line-break commands stand for (the TeXbook,
/// chapter 14).
fn penalty(kind: &str) -> i32 {
    match kind {
        "goodbreak" => -500,
        "badbreak" => 500,
        "nobreak" => 10000,
        _ => 0,
    }
}

/// `AllowBreak`: `\allowbreak`, `\penalty0`.
pub(crate) fn allow_break(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    linebreak_item(parser, 0)
}

/// `Break`: `\break`, a forced break.
pub(crate) fn r#break(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    linebreak_item(parser, -10000)
}

/// `Linebreak`: `\goodbreak`, `\badbreak`, `\nobreak`.
pub(crate) fn linebreak(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    linebreak_item(parser, penalty(arg_str(args, 0).unwrap_or("")))
}

/// A `break` item with the penalty.
fn linebreak_item(parser: &mut TexParser<'_>, penalty: i32) -> PResult {
    let mut item = parser.item_factory_create("break");
    item.base_mut()
        .set_property("linebreak", f64::from(penalty));
    parser.push(item)?;
    DONE
}

/// `DiscretionaryTimes`: `\*`, plain TeX's
/// `\discretionary{\thinspace\the\textfont2\char2}{}{}`.
pub(crate) fn discretionary_times(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    parser.push_node(Node::Discretionary {
        pre_break: Box::new(Node::Row(
            vec![
                Node::Space(1.0 / 6.0, Span::NONE),
                Node::Symbol {
                    ch: '×',
                    class: AtomClass::Ord,
                    span: Span::NONE,
                },
            ],
            Span::NONE,
        )),
        span: Span::NONE,
    })?;
    DONE
}

/// `Not`: `\not`, on the symbol after.
pub(crate) fn not(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let item = parser.item_factory_create("not");
    parser.push(item)?;
    DONE
}

/// `Dots`: `\dots`, low or centered as what follows it.
pub(crate) fn dots(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let mut item = parser.item_factory_create("dots");
    item.base_mut().set_property(
        "ldots",
        Node::Symbol {
            ch: '\u{2026}',
            class: AtomClass::Inner,
            span: Span::NONE,
        },
    );
    item.base_mut().set_property(
        "cdots",
        Node::Symbol {
            ch: '\u{22EF}',
            class: AtomClass::Inner,
            span: Span::NONE,
        },
    );
    parser.push(item)?;
    DONE
}

/// `MathChoice`: `\mathchoice{D}{T}{S}{SS}`.
pub(crate) fn math_choice(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let mut parts = Vec::with_capacity(4);
    for _ in 0..4 {
        parts.push(math_field(parser, name)?);
    }
    let parts: [Node; 4] = parts.try_into().expect("four parts");
    parser.push_node(Node::Choice(Box::new(parts), Span::NONE))?;
    DONE
}

/// `BeginEnd`: `\begin{name}` and `\end{name}`.
pub(crate) fn begin_end(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let env = parser.get_arg(name)?.to_string();
    if env.contains('\\') {
        return Err(TexError::new(
            "InvalidEnv",
            "Invalid environment name '%1'",
            &[&env],
        ));
    }
    let entry = parser.lookup(crate::tex::types::HandlerType::Environment, &env);
    if let Some(entry) = entry
        && name == "\\end"
    {
        if !entry.args().first().is_some_and(Arg::truthy) {
            let mut item = parser.item_factory_create("end");
            item.base_mut().set_property("name", env);
            parser.push(item)?;
            return DONE;
        }
        parser
            .stack
            .env()
            .borrow_mut()
            .insert("closing".into(), EnvProp::Str(env.clone()));
    }
    parse_util::check_max_macros(parser, false)?;
    parser.parse(crate::tex::types::HandlerType::Environment, &env)
}

/// `Matrix`: plain TeX's `\matrix{...}` and the alignment macros like it.
pub(crate) fn matrix(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let Some(c) = parser.get_next() else {
        return Err(TexError::new(
            "MissingArgFor",
            "Missing argument for %1",
            &[&parser.current_cs],
        ));
    };
    if c == '{' {
        parser.i += 1;
    } else {
        // A single token is the whole body.
        let at = parser.call_span();
        let mut s = parser.string().slice(parser.i..parser.i + c.len_utf8());
        s.push_str_at("}", at);
        s.push(&parser.string().slice_from(parser.i + c.len_utf8()));
        parser.splice(s);
    }
    let mut array = crate::tex::base::items::new_array(parser);
    array.base_mut().env = Some(crate::tex::stack_item::new_env());
    array.base_mut().set_property("requireClose", true);
    array.layout = crate::tex::base::items::Layout::Plain(plain_name(name));
    if matches!(name, "\\eqalignno" | "\\leqalignno") {
        // As plain TeX's, a display's whole alignment (MathJax's is
        // anywhere), whose rows' third cells are their numbers.
        check_eqn_env(parser, false)?;
        array.tag_sources = number_sources(&parser.string()[parser.i..]);
    }
    if args.get(6).is_some_and(Arg::truthy) {
        array.base_mut().set_property("isCases", true);
    }
    parser.push(array)?;
    DONE
}

/// The third cell of each row of an alignment's body (up to its closing
/// brace), trimmed: `\eqalignno`'s numbers as written.
fn number_sources(body: &str) -> Vec<Option<String>> {
    let mut rows = Vec::new();
    let (mut cells, mut cell, mut depth) = (Vec::<String>::new(), String::new(), 0usize);
    let mut chars = body.chars().peekable();
    let mut end_row = |cells: &mut Vec<String>, cell: &mut String| {
        cells.push(std::mem::take(cell));
        rows.push(cells.get(2).map(|c| c.trim().to_string()));
        cells.clear();
    };
    while let Some(c) = chars.next() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => break,
            '}' => depth -= 1,
            '&' if depth == 0 => {
                cells.push(std::mem::take(&mut cell));
                continue;
            }
            '\\' => {
                let mut name = String::new();
                while let Some(&n) = chars.peek().filter(|n| n.is_ascii_alphabetic()) {
                    name.push(n);
                    chars.next();
                }
                if name.is_empty() {
                    if let Some(n) = chars.next() {
                        cell.push('\\');
                        cell.push(n);
                    }
                    continue;
                }
                if depth == 0 && name == "cr" {
                    end_row(&mut cells, &mut cell);
                    continue;
                }
                cell.push('\\');
                cell.push_str(&name);
                continue;
            }
            _ => {}
        }
        cell.push(c);
    }
    if !cells.is_empty() || !cell.trim().is_empty() {
        end_row(&mut cells, &mut cell);
    }
    rows
}

/// The plain TeX macro an alignment's name stands for.
fn plain_name(name: &str) -> &'static str {
    match name {
        "\\pmatrix" => "pmatrix",
        "\\cases" => "cases",
        "\\eqalign" => "eqalign",
        "\\displaylines" => "displaylines",
        "\\eqalignno" => "eqalignno",
        "\\leqalignno" => "leqalignno",
        _ => "matrix",
    }
}

/// `Entry`: `&`.
pub(crate) fn entry(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let mut item = parser.item_factory_create("cell");
    item.base_mut().set_property("isEntry", true);
    item.base_mut().set_property("name", name.to_string());
    parser.push(item)?;
    let top = parser.stack.top(1).expect("a start item");
    let env = top
        .get_property("casesEnv")
        .and_then(crate::tex::stack_item::Prop::as_str)
        .map(String::from);
    let cases = top
        .get_property("isCases")
        .is_some_and(crate::tex::stack_item::Prop::truthy);
    if !cases && env.is_none() {
        return DONE;
    }
    // The second column is text (unless it is all in a `\text{...}`).
    let s = parser.string().clone();
    let b = s.as_bytes();
    let (mut braces, mut close) = (0usize, None);
    let mut i = parser.i;
    let mut m = b.len();
    let end = env.map(|e| format!("\\end{{{e}}}"));
    while i < m {
        match b[i] {
            b'{' => {
                braces += 1;
                i += 1;
            }
            b'}' => {
                if braces == 0 {
                    m = 0;
                } else {
                    braces -= 1;
                    if braces == 0 && close.is_none() {
                        close = Some(i - parser.i);
                    }
                    i += 1;
                }
            }
            b'&' if braces == 0 => {
                return Err(TexError::new(
                    "ExtraAlignTab",
                    "Extra alignment tab in \\cases text",
                    &[],
                ));
            }
            b'\\' => {
                let rest = &s[i..];
                let cr = rest.starts_with("\\\\")
                    || (rest.starts_with("\\cr")
                        && !rest[3..].starts_with(|c: char| c.is_ascii_alphabetic()));
                if cr || end.as_ref().is_some_and(|e| rest.starts_with(e.as_str())) {
                    m = 0;
                } else {
                    i += 2;
                }
            }
            _ => i += 1,
        }
    }
    let i = i.min(b.len());
    let text = s.slice(parser.i..i);
    let trimmed = text.trim_end();
    let in_text = text.trim_start().starts_with("\\text")
        && !text.trim_start()[5..].starts_with(|c: char| c.is_ascii_alphabetic())
        && close == Some(trimmed.len().saturating_sub(1));
    if !in_text {
        let t = text.trim_spaces();
        if let Some(node) = parse_util::internal_math(parser, &t, None)? {
            parser.push_node(node)?;
        }
        parser.i = i;
    }
    DONE
}

/// `Cr`: `\cr`.
pub(crate) fn cr(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let mut item = parser.item_factory_create("cell");
    item.base_mut().set_property("isCR", true);
    item.base_mut().set_property("name", name.to_string());
    parser.push(item)?;
    DONE
}

/// `CrLaTeX`: `\\`, `\\*`, `\\[dimen]` (and `\newline`, `nobrackets`).
pub(crate) fn cr_latex(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let mut gap = None;
    if !args.first().is_some_and(Arg::truthy) {
        if parser.string()[parser.i..].starts_with('*') {
            parser.i += 1;
        }
        if parser.string()[parser.i..].starts_with('[') {
            let dim = parser.get_brackets_or(name, "")?;
            if !dim.is_empty() {
                gap = Some(unit_util::length(&dim).ok_or_else(|| {
                    TexError::new(
                        "BracketMustBeDimension",
                        "Bracket argument to %1 must be a dimension",
                        &[&parser.current_cs],
                    )
                })?);
            }
        }
    }
    let mut item = parser.item_factory_create("cell");
    item.base_mut().set_property("isCR", true);
    item.base_mut().set_property("name", name.to_string());
    item.base_mut().set_property("linebreak", true);
    parser.push(item)?;
    let array = parser
        .stack
        .top_mut(1)
        .and_then(|t| crate::tex::base::items::as_array_mut(t.as_mut()));
    match array {
        Some(array) => {
            if let Some(gap) = gap {
                array.add_row_spacing(gap);
            }
        }
        // A line break outside an alignment: TeX's forced break.
        None => parser.push_node(Node::Penalty(-10000, Span::NONE))?,
    }
    DONE
}

/// `HLine`: `\hline` and `\hdashline`, at the start of a row.
pub(crate) fn h_line(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    let style = match arg_str(args, 0) {
        Some("dashed") => crate::ast::LineStyle::Dashed,
        _ => crate::ast::LineStyle::Solid,
    };
    let cs = parser.current_cs.clone();
    match parser
        .stack
        .top_mut(1)
        .and_then(|t| crate::tex::base::items::as_array_mut(t.as_mut()))
    {
        Some(array) if array.base().size() == 0 => array.add_hline(style),
        _ => return Err(TexError::new("Misplaced", "Misplaced %1", &[&cs])),
    }
    DONE
}

/// `HFill`: `\hfill` and friends. Glue: in an alignment's cell it fills
/// the cell; elsewhere it has nothing to fill (TeX allows it in math, where
/// MathJax gives an error).
pub(crate) fn h_fill(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    parser.push_node(Node::Space(0.0, Span::NONE))?;
    DONE
}

/// `NewColumnType`: `\newcolumntype{c}[n]{spec}`.
pub(crate) fn new_column_type(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let c = parser.get_arg(name)?.to_string();
    let n = parser.get_brackets_or(name, "0")?.to_string();
    let spec = parser.get_arg(name)?.to_string();
    let mut chars = c.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        return Err(TexError::new(
            "BadColumnName",
            "Column specifier must be exactly one character: %1",
            &[&c],
        ));
    };
    let Ok(count) = n.parse::<usize>().map_err(|_| ()).and_then(|v| {
        if n.bytes().all(|b| b.is_ascii_digit()) {
            Ok(v)
        } else {
            Err(())
        }
    }) else {
        return Err(TexError::new(
            "PositiveIntegerArg",
            "Argument to %1 must be a positive integer",
            &[&n],
        ));
    };
    parser
        .configuration
        .column_parser
        .defined
        .borrow_mut()
        .insert(
            ch,
            crate::tex::column_parser::MacroColumn {
                macro_text: spec,
                n: count,
            },
        );
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

/// `Array`: an array environment: its preamble (unless `align` gives
/// it), delimiters and style.
pub(crate) fn array_item(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    open: Option<&str>,
    close: Option<&str>,
    align: Option<&str>,
    style: &str,
    layout: crate::tex::base::items::Layout,
) -> Result<Box<dyn StackItem>, TexError> {
    let align = match align {
        Some(a) => a.to_string(),
        None => parser
            .get_arg(&format!("\\begin{{{}}}", begin.get_name()))?
            .to_string(),
    };
    let mut array = crate::tex::base::items::new_array(parser);
    array.base_mut().env = Some(crate::tex::stack_item::new_env());
    let columns = std::mem::take(&mut array.entry.columns);
    array.entry.columns = parser
        .configuration
        .column_parser
        .process(parser, &align, columns)?;
    if let Some(open) = open {
        array
            .base_mut()
            .set_property("open", parser.convert_delimiter(open).unwrap_or_default());
    }
    if let Some(close) = close {
        array
            .base_mut()
            .set_property("close", parser.convert_delimiter(close).unwrap_or_default());
    }
    let _ = style;
    array.layout = layout;
    parser.push(begin)?;
    start_entry(&mut array.entry, parser)?;
    if array.color.is_some() {
        // Open, for colortbl's commands in arguments parsed apart.
        use crate::tex::colortbl::configuration::Cells;
        parser
            .configuration
            .formula_data("colortbl", Cells::default, |c| c.open += 1);
    }
    Ok(array)
}

/// `AlignedArray`: LaTeX's `array` (`[pos]{preamble}`) and MathJax's
/// `darray`.
pub(crate) fn aligned_array(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let name = format!("\\begin{{{}}}", begin.get_name());
    let align = parser.get_brackets(&name, false)?;
    let style = arg_str(args, 0).unwrap_or("");
    let layout = crate::tex::base::items::Layout::Preamble {
        colsep: 0.5,
        strut: crate::tex::arrays::ARRAY_STRUT,
        style: if style == "D" {
            crate::ast::Style::Display
        } else {
            crate::ast::Style::Text
        },
    };
    let mut item = array_item(parser, begin, None, None, None, style, layout)?;
    set_array_align(item.as_mut(), align.as_deref());
    Ok(crate::tex::types::ParseResult::Item(item))
}

/// `ParseUtil.setArrayAlign`: `[t]`, `[b]`, `[c]` (LaTeX centers on any
/// other letter).
pub(crate) fn set_array_align(item: &mut dyn StackItem, align: Option<&str>) {
    let position = match align.map(unit_util::trim_spaces).as_deref() {
        Some("t") => "top",
        Some("b") => "bottom",
        _ => "center",
    };
    item.base_mut().set_property("position", position);
}

/// `HBox`: `\text`, `\mbox`, `\hbox`, `\textbf` and friends: text, in
/// the font given.
pub(crate) fn h_box(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let text = parser.get_arg(name)?;
    let font = arg_str(args, 1).map(String::from).or_else(|| {
        parser
            .stack
            .env_get("font")
            .and_then(|f| f.as_str().map(String::from))
    });
    if let Some(node) = parse_util::internal_math(parser, &text, font.as_deref())? {
        parser.push_node(node)?;
    }
    DONE
}

/// `UnderOver`: `\overline`, `\underline`, `\overbrace` and friends, by
/// the character (in hexadecimal) MathJax puts over or under.
pub(crate) fn under_over(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let body = Box::new(math_field(parser, name)?);
    let over = name.starts_with("\\over");
    let node = match &name[1..] {
        "overline" => Node::Overline(body, Span::NONE),
        "underline" => Node::Underline(body, Span::NONE),
        cmd => {
            // Braces and parens take limits; MathJax's arrows over the body
            // are amsmath's accents.
            let (ch, limits) = match cmd {
                "overbrace" => ('⏞', true),
                "underbrace" => ('⏟', true),
                "overparen" => ('⏜', true),
                "underparen" => ('⏝', true),
                "underrightarrow" => ('→', false),
                "underleftarrow" => ('←', false),
                "underleftrightarrow" => ('↔', false),
                _ => {
                    let (accent, stretchy) =
                        symbols::accent_command(cmd).unwrap_or(('\u{20D7}', true));
                    parser.push_node(Node::Accent {
                        accent,
                        body,
                        stretchy,
                        span: Span::NONE,
                    })?;
                    return DONE;
                }
            };
            Node::Brace {
                body,
                over,
                ch,
                limits,
                span: Span::NONE,
            }
        }
    };
    parser.push_node(node)?;
    DONE
}

/// The class amsmath's `\overset` and friends give the result: their
/// base's (`\binrel@`).
fn stack_class(base: &Node) -> AtomClass {
    match base {
        Node::Row(items, _) if items.len() == 1 => items[0].class(),
        other => other.class(),
    }
    .unwrap_or(AtomClass::Ord)
}

/// `Overset`: `\overset{top}{base}`.
pub(crate) fn overset(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let top = math_field(parser, name)?;
    let base = math_field(parser, name)?;
    let class = stack_class(&base);
    parser.push_node(Node::Stack {
        base: Box::new(base),
        over: Some(Box::new(top)),
        under: None,
        class,
        span: Span::NONE,
    })?;
    DONE
}

/// `Underset`: `\underset{bottom}{base}`.
pub(crate) fn underset(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let bot = math_field(parser, name)?;
    let base = math_field(parser, name)?;
    let class = stack_class(&base);
    parser.push_node(Node::Stack {
        base: Box::new(base),
        over: None,
        under: Some(Box::new(bot)),
        class,
        span: Span::NONE,
    })?;
    DONE
}

/// `Overunderset`: `\overunderset{top}{bottom}{base}`.
pub(crate) fn overunderset(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let top = math_field(parser, name)?;
    let bot = math_field(parser, name)?;
    let base = math_field(parser, name)?;
    let class = stack_class(&base);
    parser.push_node(Node::Stack {
        base: Box::new(base),
        over: Some(Box::new(top)),
        under: Some(Box::new(bot)),
        class,
        span: Span::NONE,
    })?;
    DONE
}

/// `BuildRel`: plain TeX's `\buildrel top \over base`.
pub(crate) fn build_rel(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let top = Node::Row(parser.parse_up_to(name, "\\over")?.into_nodes(), Span::NONE);
    let base = math_field(parser, name)?;
    parser.push_node(Node::Stack {
        base: Box::new(base),
        over: Some(Box::new(top)),
        under: None,
        class: AtomClass::Rel,
        span: Span::NONE,
    })?;
    DONE
}

/// Text as `internalMath` makes it, or nothing.
fn internal_text(parser: &TexParser<'_>, text: &Source) -> Result<Node, TexError> {
    Ok(parse_util::internal_math(parser, text, None)?.unwrap_or(Node::Row(Vec::new(), Span::NONE)))
}

/// A box around text: `\fbox` and friends (LaTeX's `\fboxsep` 3pt and
/// `\fboxrule` .4pt; none for `\makebox`).
fn framed(body: Node, framed: bool, width: Option<Length>, align: ColumnAlign) -> Node {
    let (padding, rule) = if framed { (0.3, 0.04) } else { (0.0, 0.0) };
    Node::Frame {
        body: Box::new(body),
        padding: Length::absolute(padding),
        rule: Length::absolute(rule),
        width,
        align,
        background: None,
        rule_color: None,
        rule_style: crate::ast::LineStyle::Solid,
        span: Span::NONE,
    }
}

/// `[width][pos]` of `\framebox` and `\makebox`.
fn box_options(
    parser: &mut TexParser<'_>,
    name: &str,
) -> Result<(Option<Length>, ColumnAlign), TexError> {
    let width = parser.get_brackets(name, false)?;
    let pos = parser.get_brackets(name, false)?;
    let width = match width.filter(|w| !w.trim().is_empty()) {
        Some(w) => Some(unit_util::length(&w).ok_or_else(|| {
            TexError::new(
                "MissingDimOrUnits",
                "Missing dimension or its units for %1",
                &[name],
            )
        })?),
        None => None,
    };
    let align = match pos.as_deref().map(str::trim) {
        Some("l") => ColumnAlign::Left,
        Some("r") => ColumnAlign::Right,
        _ => ColumnAlign::Center,
    };
    Ok((width, align))
}

/// `FBox`: `\fbox{text}`.
pub(crate) fn f_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let text = parser.get_arg(name)?;
    let body = internal_text(parser, &text)?;
    parser.push_node(framed(body, true, None, ColumnAlign::Center))?;
    DONE
}

/// `FrameBox`: `\framebox[width][pos]{text}`.
pub(crate) fn frame_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let (width, align) = box_options(parser, name)?;
    let text = parser.get_arg(name)?;
    let body = internal_text(parser, &text)?;
    parser.push_node(framed(body, true, width, align))?;
    DONE
}

/// `MakeBox`: `\makebox[width][pos]{text}`.
pub(crate) fn make_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let (width, align) = box_options(parser, name)?;
    let text = parser.get_arg(name)?;
    let body = internal_text(parser, &text)?;
    parser.push_node(framed(body, false, width, align))?;
    DONE
}

/// `ParBox`: `\parbox[pos]{width}{text}`, a paragraph `width` wide; `\\`
/// breaks its lines.
pub(crate) fn par_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let c = parser.get_brackets_or(name, "c")?;
    let width = get_length(parser, name)?;
    let text = parser.get_arg(name)?;
    let position = match split_align_array(&c, 1)?.as_str() {
        "top" => crate::ast::Position::Top,
        "bottom" => crate::ast::Position::Bottom,
        _ => crate::ast::Position::Center,
    };
    let mut lines = Vec::new();
    // A group a line break is in goes on in the next line, as in TeX: each
    // line is in the groups open at its start, closed at its end.
    let mut depth = 0usize;
    for line in crate::paragraph::forced_lines(&text) {
        let mut d = depth;
        let mut escaped = false;
        for c in line.chars() {
            match c {
                '{' if !escaped => d += 1,
                '}' if !escaped => d = d.saturating_sub(1),
                _ => {}
            }
            escaped = c == '\\' && !escaped;
        }
        let balanced = format!("{}{line}{}", "{".repeat(depth), "}".repeat(d));
        depth = d;
        lines.push(parse_util::as_text(
            parse_util::internal_math(
                parser,
                &Source::synthetic(&balanced, parser.call_span()),
                None,
            )?,
            line,
        ));
    }
    parser.push_node(Node::ParBox {
        text: lines.into_boxed_slice(),
        width,
        position,
        strut: (0.0, 0.0),
        span: Span::NONE,
    })?;
    DONE
}

/// `splitAlignArray(align, n)`: at most `n` of `t`, `b`, `m`, `c` (spaces
/// ignored), MathJax's names for them, space separated.
pub(crate) fn split_align_array(align: &str, n: usize) -> Result<String, TexError> {
    let mut out = Vec::new();
    for c in align.chars().filter(|c| !c.is_whitespace()) {
        out.push(match c {
            't' => "top",
            'b' => "bottom",
            'm' => "middle",
            'c' => "center",
            _ => {
                return Err(TexError::new(
                    "BadBreakAlign",
                    "Invalid alignment character: %1",
                    &[&c.to_string()],
                ));
            }
        });
    }
    if out.len() > n {
        return Err(TexError::new(
            "TooManyAligns",
            "Too many alignment characters: %1",
            &[align],
        ));
    }
    Ok(out.join(" "))
}

/// `VBox`: `\vbox`, `\vtop`, `\vcenter`: a box of their content, as wide
/// as MathJax's `\hsize` if it is set (in it or around it).
pub(crate) fn v_box(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let arg = parser.get_arg(name)?;
    let env = parser.stack.env().borrow().clone();
    let inner = TexParser::new(arg, &env, parser.configuration)?;
    let width = inner
        .stack
        .env_get("hsize")
        .and_then(|h| h.as_num())
        .map(|h| h as f32);
    let nodes = inner.mml().map_or(Vec::new(), Mml::into_nodes);
    let body = match nodes.len() {
        1 => nodes.into_iter().next().expect("one node"),
        _ => Node::Row(nodes, Span::NONE),
    };
    let position = match arg_str(args, 0) {
        Some("top") => crate::ast::Position::Top,
        Some("center") => crate::ast::Position::Center,
        _ => crate::ast::Position::Bottom,
    };
    parser.push_node(Node::VBox {
        body: Box::new(body),
        position,
        width,
        span: Span::NONE,
    })?;
    DONE
}

/// `Hsize`: MathJax's `\hsize=dimen`, the width of the `\vbox`es after it in
/// the group. A relative unit is of the size in effect, as TeX turns a
/// dimension into a length when it is set.
pub(crate) fn hsize(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    if parser.get_next() == Some('=') {
        parser.i += 1;
    }
    let length = get_length(parser, name)?;
    let size = parser
        .stack
        .env_get("size")
        .and_then(|s| s.as_num())
        .unwrap_or(1.0) as f32;
    let em = if length.unit == crate::ast::LengthUnit::Absolute {
        length.em
    } else {
        length.em * size
    };
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("hsize".into(), EnvProp::Num(f64::from(em)));
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

/// `MoveRoot`: amsmath's `\uproot{n}` and `\leftroot{n}` in a root's
/// degree: the degree moved by `n` mu (amsmath's `\mskip\uproot@ mu`;
/// MathJax moves it `n`/15 em).
pub(crate) fn move_root(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let id = arg_str(args, 0).unwrap_or("upRoot");
    let cs = parser.current_cs.clone();
    if !parser.stack.env_get("inRoot").is_some_and(|p| p.truthy()) {
        return Err(TexError::new(
            "MisplacedMoveRoot",
            "%1 can appear only within a root",
            &[&cs],
        ));
    }
    if parser.stack.global.borrow().contains_key(id) {
        return Err(TexError::new(
            "MultipleMoveRoot",
            "Multiple use of %1",
            &[&cs],
        ));
    }
    let n = parser.get_arg(name)?;
    let digits: String = {
        let s = n.as_str();
        let start = s.find(|c: char| c.is_ascii_digit() || c == '-');
        match start {
            Some(i) => {
                let t = &s[i..];
                let neg = t.starts_with('-');
                let d: String = t[usize::from(neg)..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect();
                if d.is_empty() {
                    String::new()
                } else if neg {
                    format!("-{d}")
                } else {
                    d
                }
            }
            None => String::new(),
        }
    };
    let Ok(n) = digits.parse::<i32>() else {
        return Err(TexError::new(
            "IntegerArg",
            "The argument to %1 must be an integer",
            &[&cs],
        ));
    };
    parser
        .stack
        .global
        .borrow_mut()
        .insert(id.to_string(), EnvProp::Num(f64::from(n)));
    DONE
}

/// `ParseUtil.checkEqnEnv(parser, nestable)`: a display environment is the
/// first thing in the formula (or, `nestable`, in a gathering
/// environment).
pub(crate) fn check_eqn_env(parser: &TexParser<'_>, nestable: bool) -> Result<(), TexError> {
    let top = parser.stack.top(1).expect("a stack has a start item");
    let first = top.first().is_some();
    if (top
        .get_property("nestable")
        .is_some_and(crate::tex::stack_item::Prop::truthy)
        && nestable
        && !first)
        || top
            .get_property("nestStart")
            .is_some_and(crate::tex::stack_item::Prop::truthy)
    {
        return Ok(());
    }
    if !top.is_kind("start") || first {
        return Err(TexError::new(
            "ErroneousNestingEq",
            "Erroneous nesting of equation structures",
            &[],
        ));
    }
    Ok(())
}

/// `Equation`: `\begin{equation}`, `displaymath`, `math`.
pub(crate) fn equation(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let numbered = args.first().is_some_and(Arg::truthy);
    let display = args.get(1).is_none_or(Arg::truthy);
    parser
        .stack
        .env()
        .borrow_mut()
        .insert("display".into(), EnvProp::Bool(display));
    check_eqn_env(parser, true)?;
    let name = begin.get_name();
    parser.push(begin)?;
    parser
        .configuration
        .tags()
        .start("equation", true, numbered);
    let mut item = parser.item_factory_create("equation");
    item.base_mut().set_property("numbered", numbered);
    if !display {
        item.base_mut().set_property("inline", true);
    }
    item.base_mut().set_property("name", name);
    Ok(crate::tex::types::ParseResult::Item(item))
}

/// `EqnArray`: `\begin{eqnarray}` (and amsmath's alignments, with their
/// layouts): an alignment whose rows take tags.
pub(crate) fn eqn_array(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let numbered = args.first().is_some_and(Arg::truthy);
    let taggable = args.get(1).is_some_and(Arg::truthy);
    let item = crate::tex::ams::methods::eqn_array(parser, begin, numbered, taggable)?;
    Ok(crate::tex::types::ParseResult::Item(item))
}

/// `HandleNoTag`: `\notag`, `\nonumber`.
pub(crate) fn handle_no_tag(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    parser.configuration.tags().notag();
    DONE
}

/// `HandleLabel`: `\label{name}`.
pub(crate) fn handle_label(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let label = parser.get_arg(name)?.to_string();
    if label.is_empty() {
        return DONE;
    }
    let cs = parser.current_cs.clone();
    let mut tags = parser.configuration.tags();
    if !tags.label().is_empty() {
        return Err(TexError::new("MultipleCommand", "Multiple %1", &[&cs]));
    }
    if tags.has_label(&label) {
        return Err(TexError::new(
            "MultipleLabel",
            "Label '%1' multiply defined",
            &[&label],
        ));
    }
    tags.set_label(&label);
    DONE
}

/// `Array` as an environment's method (amsmath's matrices, `cases`,
/// `subarray`, `smallmatrix`): `[open, close, align, spacing, vspacing,
/// style, raggedHeight]`, laid out as amsmath sets the environment.
pub(crate) fn array(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    use crate::tex::base::items::{AmsArray, Layout};
    let open = arg_str(args, 0).map(String::from);
    let close = arg_str(args, 1).map(String::from);
    let align = arg_str(args, 2).map(String::from);
    let style = arg_str(args, 5).unwrap_or("").to_string();
    let layout = match begin.get_name().as_str() {
        // mathtools' `crampedsubarray` (style `S'`): its cells cramped.
        "subarray" | "crampedsubarray" => Layout::Preamble {
            colsep: 0.0,
            strut: crate::tex::arrays::SUBARRAY_STRUT,
            style: crate::ast::Style::Script,
        },
        "smallmatrix" => Layout::Ams(AmsArray::SmallMatrix),
        "dcases" | "drcases" => Layout::Ams(AmsArray::MtCases { display: true }),
        "rcases" => Layout::Ams(AmsArray::MtCases { display: false }),
        "cases" => Layout::Ams(AmsArray::Cases),
        _ => Layout::Ams(AmsArray::Matrix),
    };
    let mut item = array_item(
        parser,
        begin,
        open.as_deref(),
        close.as_deref(),
        align.as_deref(),
        &style,
        layout,
    )?;
    if style.ends_with('\'') {
        item.base_mut().set_property("cramped", true);
    }
    Ok(crate::tex::types::ParseResult::Item(item))
}

/// What a reference's tag is parsed with at layout: these parse options,
/// with the definitions in effect here (MathJax parses the tag where the
/// reference is).
fn ref_context(parser: &TexParser<'_>) -> crate::ast::RefContext {
    let Some(options) = parser.configuration.shared() else {
        return crate::ast::RefContext::default();
    };
    // The definitions in effect here, which the tag is parsed with.
    let here = options.snapshot();
    // Held weakly: the parse options keep nodes with this context (a tag
    // form with a `\ref` in it), which must not keep them alive.
    let options = std::rc::Rc::downgrade(&options);
    crate::ast::RefContext::new(move |text, size| {
        let Some(options) = options.upgrade() else {
            return crate::ast::Text::plain(text);
        };
        let mut env = crate::tex::stack_item::EnvList::new();
        env.insert("size".into(), EnvProp::Num(f64::from(size)));
        let now = options.snapshot();
        options.restore(&here);
        // A tag of its own, with its own bounds on expansions and nesting
        // (not those the last formula parsed left).
        let counts = (options.macros.replace(0), options.levels.replace(0));
        let text = match TexParser::new(Source::new(""), &env, &options) {
            Ok(p) => parse_util::internal_math(&p, &Source::synthetic(text, Span::NONE), None)
                .map_or_else(
                    |_| crate::ast::Text::plain(text),
                    |n| parse_util::as_text(n, text),
                ),
            Err(_) => crate::ast::Text::plain(text),
        };
        options.macros.set(counts.0);
        options.levels.set(counts.1);
        options.restore(&now);
        text
    })
}

/// `HandleRef`: `\ref{label}`, `\eqref{label}` (`eqref`): the label's
/// tag, which the document's layout finds (MathJax looks it up as it
/// parses, and parses again what referred to a label it did not have yet).
/// `\eqref`'s tag is in `formatRef`'s form: tagformat's `ref` template if
/// it has one, the tag form in effect otherwise.
pub(crate) fn handle_ref(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let label = parser.get_arg(name)?.to_string();
    let eq = args.first().is_some_and(Arg::truthy).then(|| {
        let options = parser.configuration;
        Box::new(
            crate::tex::tagformat::configuration::ref_form(options)
                .unwrap_or_else(|| crate::tex::mathtools::methods::current_tag_form(options)),
        )
    });
    parser.push_node(Node::Ref {
        label,
        eq,
        definitions: ref_context(parser),
        span: Span::NONE,
    })?;
    DONE
}

/// The attributes each MathML token element has defaults for (MathJax's
/// `node.attributes.hasDefault`, read from MathJax), and those
/// `MmlTokenAllow` allows on any.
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

/// `replaceUnicode`: `\U{hex}` and `\Uhhhh` as their characters, `\\` as
/// a backslash.
fn replace_unicode(text: &str) -> String {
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
                if (1..=6).contains(&n) && tail.starts_with('}') {
                    if let Some(c) = hex(&t[..n]) {
                        out.push(c);
                        rest = &tail[1..];
                        continue;
                    }
                }
            } else if u.len() >= 4 && u.as_bytes()[..4].iter().all(u8::is_ascii_hexdigit) {
                if let Some(c) = hex(&u[..4]) {
                    out.push(c);
                    rest = &u[4..];
                    continue;
                }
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

/// `MmlToken`: `\mmlToken{kind}[attributes]{text}`, a MathML token element
/// as the AST has it: `mi` a letter (italic alone, upright otherwise), `mn`
/// upright, `mo` an atom of the class TeX's math codes give its character
/// (a relation otherwise, as MathJax's `mo` not in its dictionary), `mtext`
/// and `ms` text, `mspace` a kern of its width. Of the attributes, which
/// are checked as MathJax checks them, `mathvariant` is kept; the AST has
/// no place for the others.
pub(crate) fn mml_token(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let kind = parser.get_arg(name)?.to_string();
    let attr = parser.get_brackets_or(name, "")?.to_string();
    let text = parser.get_arg(name)?.to_string();
    let Some((_, own)) = MML_TOKENS.iter().find(|(k, _)| *k == kind) else {
        return Err(TexError::new(
            "NotMathMLToken",
            "%1 is not a token element",
            &[&kind],
        ));
    };
    let mut attr = attr.trim_start();
    let mut values = Vec::new();
    while !attr.is_empty() {
        let n = attr.bytes().take_while(u8::is_ascii_alphabetic).count();
        let key = &attr[..n];
        let after = attr[n..].trim_start();
        let Some(after) = after.strip_prefix('=').filter(|_| n > 0) else {
            let word = attr
                .split(|c: char| c.is_whitespace() || c == '=')
                .next()
                .unwrap_or("");
            return Err(TexError::new(
                "InvalidMathMLAttr",
                "Invalid MathML attribute: %1",
                &[word],
            ));
        };
        let after = after.trim_start();
        let (value, len) = match after.chars().next() {
            Some(q @ ('\'' | '"')) => match after[1..].find([q, '\n']) {
                Some(j) if after.as_bytes()[1 + j] == q as u8 => (&after[1..j + 1], j + 2),
                _ => {
                    return Err(TexError::new(
                        "InvalidMathMLAttr",
                        "Invalid MathML attribute: %1",
                        &[key],
                    ));
                }
            },
            _ => {
                let j = after.find([' ', ',', '\n']).unwrap_or(after.len());
                (&after[..j], j)
            }
        };
        let lower = key.to_ascii_lowercase();
        let known = |list: &str| list.split(' ').any(|k| k == lower);
        if !known(own) && !known(MML_TOKEN_DEFAULTS) && !known(MML_TOKEN_ALLOW) {
            return Err(TexError::new(
                "UnknownAttrForElement",
                "%1 is not a recognized attribute for %2",
                &[key, &kind],
            ));
        }
        if !value.is_empty() {
            values.push((lower, value.to_string()));
        }
        let rest = after[len..].trim_start();
        attr = rest.strip_prefix(',').unwrap_or(rest).trim_start();
    }
    let text = replace_unicode(&text);
    let get = |k: &str| {
        values
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
    };
    let variant = get("mathvariant").and_then(node_factory::variant);
    let chars: Vec<char> = text.chars().collect();
    let upright =
        |c: char| crate::variants::styled(c, variant.unwrap_or(crate::variants::Variant::Normal));
    let word = |class: AtomClass, chars: &[char]| Node::Atom {
        class,
        body: Box::new(Node::Row(
            chars
                .iter()
                .map(|&c| Node::Symbol {
                    ch: upright(c),
                    class: AtomClass::Ord,
                    span: Span::NONE,
                })
                .collect(),
            Span::NONE,
        )),
        span: Span::NONE,
    };
    let node = match kind.as_str() {
        "mi" | "mn" => match chars[..] {
            [c] if kind == "mi" => {
                let (ch, _, k) = symbols::classify_char(c);
                let ch = match variant {
                    Some(v) => crate::variants::styled(ch, v),
                    None => symbols::styled(ch, k, None, false),
                };
                Node::Symbol {
                    ch,
                    class: AtomClass::Ord,
                    span: Span::NONE,
                }
            }
            [c] => Node::Symbol {
                ch: upright(c),
                class: AtomClass::Ord,
                span: Span::NONE,
            },
            _ => word(AtomClass::Ord, &chars),
        },
        "mo" => {
            let class = match chars[..] {
                [c] => match symbols::classify_char(c) {
                    (_, AtomClass::Ord, _) => crate::symbol_table::SYMBOLS
                        .iter()
                        .find(|(_, ch, ..)| *ch == c)
                        .map_or(AtomClass::Rel, |(_, _, class, _)| *class),
                    (_, class, _) => class,
                },
                _ => AtomClass::Rel,
            };
            match chars[..] {
                [c] => {
                    let (ch, ..) = symbols::classify_char(c);
                    Node::Symbol {
                        ch: variant.map_or(ch, |v| crate::variants::styled(ch, v)),
                        class,
                        span: Span::NONE,
                    }
                }
                _ => word(class, &chars),
            }
        }
        "mspace" => match get("width").and_then(unit_util::length) {
            Some(width) => Node::Kern(width, Span::NONE),
            None => Node::Row(Vec::new(), Span::NONE),
        },
        "ms" => {
            let text = format!(
                "{}{text}{}",
                get("lquote").unwrap_or("\""),
                get("rquote").unwrap_or("\"")
            );
            Node::Text {
                text: Box::new(crate::ast::Text::plain(&text)),
                variant,
                span: Span::NONE,
            }
        }
        "mglyph" => Node::Row(Vec::new(), Span::NONE),
        _ => Node::Text {
            text: Box::new(crate::ast::Text::plain(&text)),
            variant,
            span: Span::NONE,
        },
    };
    parser.push_node(node)?;
    DONE
}

/// `BreakAlign`: `\breakAlign{type}{align}`, MathJax's vertical alignment
/// of the cells, rows or alignment it breaks into lines. As in TeX, an
/// alignment's cells are not broken into lines here, so it does nothing;
/// its place and arguments are checked as MathJax checks them.
pub(crate) fn break_align(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = parser.current_cs.clone();
    // An `ArrayItem`, an `EqnArrayItem` too (MathJax's `instanceof`).
    let top = parser.stack.top(1).and_then(|t| {
        let any = t.as_any();
        any.downcast_ref::<crate::tex::base::items::ArrayItem>()
            .or_else(|| {
                any.downcast_ref::<crate::tex::base::items::EqnArrayItem>()
                    .map(|e| &e.0)
            })
    });
    let Some(top) = top else {
        return Err(TexError::new(
            "BreakNotInArray",
            "%1 must be used in an alignment environment",
            &[&cs],
        ));
    };
    let first = top.base().first().is_some();
    let (row, table) = (top.row.len(), top.table.cells.len());
    let kind = parser.get_arg(name)?.trim().to_string();
    match kind.as_str() {
        "c" => {
            if first {
                return Err(TexError::new(
                    "BreakFirstInEntry",
                    "%1 must be at the beginning of an alignment entry",
                    &[&format!("{cs}{{c}}")],
                ));
            }
            split_align_array(&parser.get_arg(name)?, 1).map(drop)
        }
        "r" => {
            if row > 0 || first {
                return Err(TexError::new(
                    "BreakFirstInRow",
                    "%1 must be at the beginning of an alignment row",
                    &[&format!("{cs}{{r}}")],
                ));
            }
            split_align_array(&parser.get_arg(name)?, usize::MAX).map(drop)
        }
        "t" => {
            if table > 0 || row > 0 || first {
                return Err(TexError::new(
                    "BreakFirstInTable",
                    "%1 must be at the beginning of an alignment",
                    &[&format!("{cs}{{t}}")],
                ));
            }
            split_align_array(&parser.get_arg(name)?, usize::MAX).map(drop)
        }
        _ => Err(TexError::new(
            "BreakType",
            "First argument to %1 must be one of c, r, or t",
            &[&cs],
        )),
    }?;
    DONE
}

/// `IndentAlign`: `\begin{indentalign}[first][middle][last]{lcr}`, the
/// alignments and shifts of the lines of its contents (split by `\\`), as
/// MathJax's `mstyle` sets them: a missing middle shift is the first's,
/// a missing first or last shift the middle's (MathML's defaults); one
/// alignment is every line's, two the first's and the others', three
/// each line's.
pub(crate) fn indent_align(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    _: &[Arg],
) -> PResult {
    let name = format!("\\begin{{{}}}", begin.get_name());
    let first = parser.get_brackets_or(&name, "")?.to_string();
    let shift = parser.get_brackets_or(&name, "")?.to_string();
    let last = parser.get_brackets_or(&name, "")?.to_string();
    let dimen = |d: &str| -> Result<Option<Length>, TexError> {
        if d.is_empty() {
            return Ok(None);
        }
        unit_util::length(d).map(Some).ok_or_else(|| {
            TexError::new(
                "BracketMustBeDimension",
                "Bracket argument to %1 must be a dimension",
                &[&name],
            )
        })
    };
    let (first, shift, last) = (dimen(&first)?, dimen(&shift)?, dimen(&last)?);
    let lcr = parser.get_arg(&name)?.to_string();
    let mut aligns = Vec::new();
    for c in lcr.chars() {
        aligns.push(match c {
            'l' => ColumnAlign::Left,
            'c' => ColumnAlign::Center,
            'r' => ColumnAlign::Right,
            _ => {
                return Err(TexError::new(
                    "BadAlignment",
                    "Alignment must be one to three copies of l, c, or r",
                    &[],
                ));
            }
        });
    }
    if aligns.len() > 3 {
        return Err(TexError::new(
            "BadAlignment",
            "Alignment must be one to three copies of l, c, or r",
            &[],
        ));
    }
    if aligns.len() == 1 {
        aligns.push(aligns[0]);
    }
    // MathJax's `indentalign` and friends: unset, the defaults (`auto`
    // is the first's for the middle and last lines, centered).
    let a0 = aligns.first().copied().unwrap_or(ColumnAlign::Center);
    let a1 = aligns.get(1).copied().unwrap_or(a0);
    let a2 = aligns.get(2).copied().unwrap_or(a1);
    // MathML's defaults: `indentshiftfirst` and `indentshiftlast` are
    // `indentshift`.
    let s1 = shift.or(first).unwrap_or_default();
    let s0 = first.unwrap_or(s1);
    let s2 = last.unwrap_or(s1);
    let mut item = crate::tex::base::items::MstyleItem::default();
    (item.aligns, item.shifts) = ([a0, a1, a2], [s0, s1, s2]);
    item.base_mut().set_property("name", begin.get_name());
    parser.push(Box::new(item))?;
    DONE
}
