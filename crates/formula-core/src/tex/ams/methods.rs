//! MathJax's `ams/AmsMethods.ts`.

use crate::ast::Span;
use crate::ast::{
    AtomClass, ColumnAlign, GenFrac, Limits, Node, Operator, PairSpacing, SideSet, Style,
};
use crate::tex::base::items::{AmsArray, EqnArrayItem, EqnLayout, Layout};
use crate::tex::base::methods::math_field;
use crate::tex::base::methods::{check_eqn_env, set_array_align};
use crate::tex::node_factory::Mml;
use crate::tex::regexp::re;
use crate::tex::stack_item::EnvProp;
use crate::tex::stack_item::{StackItem, new_env};
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, PResult, ParseResult};

/// amsmath's `\minalignsep`.
use crate::tex::arrays::MIN_ALIGN_SEP;

/// An item for a display environment's or an alignment's rows, after its
/// `begin` item.
fn eqn_item(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    kind: &'static str,
    numbered: bool,
    taggable: bool,
    layout: Layout,
) -> Result<Box<EqnArrayItem>, TexError> {
    let name = begin.get_name();
    parser.push(begin)?;
    parser.configuration.tags().start(&name, taggable, numbered);
    let mut item = Box::new(EqnArrayItem::default());
    item.1 = kind;
    item.0.base_mut().env = Some(new_env());
    item.0.eqn = taggable;
    item.0.tags_started = true;
    item.0.layout = layout;
    Ok(item)
}

/// The layout of an amsmath environment that `EqnArray` makes, by name.
fn eqn_layout(name: &str, numbered: bool) -> Layout {
    let base = name.trim_end_matches('*');
    let equations = |kind, array| Layout::Equations {
        kind,
        numbered,
        array,
    };
    match base {
        "eqnarray" => equations(crate::ast::EquationKind::Align, EqnLayout::EqnArray),
        "gather" => equations(crate::ast::EquationKind::Gather, EqnLayout::Gather),
        "split" => Layout::Ams(AmsArray::Aligned {
            pair_gap: 0.0,
            pairs: None,
        }),
        "aligned" => Layout::Ams(AmsArray::Aligned {
            pair_gap: MIN_ALIGN_SEP,
            pairs: None,
        }),
        "gathered" => Layout::Ams(AmsArray::Gathered(ColumnAlign::Center)),
        "lgathered" => Layout::Ams(AmsArray::Gathered(ColumnAlign::Left)),
        "rgathered" => Layout::Ams(AmsArray::Gathered(ColumnAlign::Right)),
        _ => equations(
            crate::ast::EquationKind::Align,
            EqnLayout::Align {
                pair_gap: MIN_ALIGN_SEP,
                spacing: PairSpacing::Spread,
                pairs: None,
            },
        ),
    }
}

/// base's `EqnArray` for amsmath's environments: `align`, `gather`,
/// `split` and friends.
pub(crate) fn eqn_array(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    numbered: bool,
    taggable: bool,
) -> Result<Box<EqnArrayItem>, TexError> {
    let name = begin.get_name();
    let gather = name == "gather" || name == "gather*";
    if taggable {
        check_eqn_env(parser, !gather)?;
    }
    let layout = eqn_layout(&name, numbered);
    let mut item = eqn_item(parser, begin, "eqnarray", numbered, taggable, layout)?;
    if gather {
        item.0.base_mut().set_property("nestable", true);
    }
    Ok(item)
}

/// `AmsEqnArray`: `aligned`, `gathered` (`[pos]`).
pub(crate) fn ams_eqn_array(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let pos = parser.get_brackets(&format!("\\begin{{{}}}", begin.get_name()), false)?;
    let numbered = args.first().is_some_and(Arg::truthy);
    let taggable = args.get(1).is_some_and(Arg::truthy);
    let mut item = eqn_array(parser, begin, numbered, taggable)?;
    set_array_align(item.as_mut(), pos.as_deref());
    Ok(ParseResult::Item(item))
}

/// The number of column pairs of `alignat{n}` and friends.
fn pair_count(parser: &mut TexParser<'_>, name: &str) -> Result<usize, TexError> {
    let n = parser.get_arg(&format!("\\begin{{{name}}}"))?;
    if re!("[^0-9]").test(&n) {
        return Err(TexError::new(
            "PositiveIntegerArg",
            "Argument to %1 must be a positive integer",
            &[&format!("\\begin{{{name}}}")],
        ));
    }
    Ok(n.parse().unwrap_or(0))
}

/// `AlignAt`: `alignat{n}`, `alignat*{n}`, `alignedat[pos]{n}`: pairs of
/// columns with no space between them.
pub(crate) fn align_at(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let numbered = args.first().is_some_and(Arg::truthy);
    let taggable = args.get(1).is_some_and(Arg::truthy);
    let name = begin.get_name();
    let valign = if taggable {
        None
    } else {
        parser.get_brackets(&format!("\\begin{{{name}}}"), false)?
    };
    let pairs = pair_count(parser, &name)?;
    if taggable {
        check_eqn_env(parser, true)?;
    }
    let layout = if taggable {
        Layout::Equations {
            kind: crate::ast::EquationKind::Align,
            numbered,
            array: EqnLayout::Align {
                pair_gap: 0.0,
                spacing: PairSpacing::Fixed,
                pairs: Some(pairs),
            },
        }
    } else {
        Layout::Ams(AmsArray::Aligned {
            pair_gap: 0.0,
            pairs: Some(pairs),
        })
    };
    let mut item = eqn_item(parser, begin, "eqnarray", numbered, taggable, layout)?;
    if !taggable {
        set_array_align(item.as_mut(), valign.as_deref());
    }
    Ok(ParseResult::Item(item))
}

/// `Multline`: `multline`, `multline*`.
pub(crate) fn multline(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let numbered = args.first().is_some_and(Arg::truthy);
    check_eqn_env(parser, true)?;
    let layout = Layout::Equations {
        kind: crate::ast::EquationKind::Multline,
        numbered,
        array: EqnLayout::Multline,
    };
    let item = eqn_item(parser, begin, "multline", numbered, true, layout)?;
    Ok(ParseResult::Item(item))
}

/// `FlalignArray`: `flalign`, `flalign*`: pairs spread to the margins.
pub(crate) fn flalign_array(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let numbered = args.first().is_some_and(Arg::truthy);
    check_eqn_env(parser, true)?;
    let layout = Layout::Equations {
        kind: crate::ast::EquationKind::Align,
        numbered,
        array: EqnLayout::Align {
            pair_gap: MIN_ALIGN_SEP,
            spacing: PairSpacing::Flush,
            pairs: None,
        },
    };
    let item = eqn_item(parser, begin, "flalign", numbered, true, layout)?;
    Ok(ParseResult::Item(item))
}

/// `XalignAt`: `xalignat{n}`, `xalignat*{n}`, `xxalignat{n}` (`padded`).
pub(crate) fn xalign_at(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let numbered = args.first().is_some_and(Arg::truthy);
    let padded = args.get(1).is_some_and(Arg::truthy);
    let name = begin.get_name();
    let pairs = pair_count(parser, &name)?;
    check_eqn_env(parser, true)?;
    let layout = Layout::Equations {
        kind: crate::ast::EquationKind::Align,
        numbered,
        array: EqnLayout::Align {
            pair_gap: MIN_ALIGN_SEP,
            // xalignat (padded) spreads its pairs as align does; xxalignat
            // sets them flush with the margins.
            spacing: if padded {
                PairSpacing::Spread
            } else {
                PairSpacing::Flush
            },
            pairs: Some(pairs),
        },
    };
    // `FlalignItem`: taggable if numbered (xxalignat is not).
    let mut item = eqn_item(parser, begin, "flalign", numbered, numbered, layout)?;
    // `FlalignItem`'s `xalignat`: its error for a cell too many.
    item.0.base_mut().set_property("xalignat", name);
    Ok(ParseResult::Item(item))
}

/// `HandleShove`: `\shoveleft`, `\shoveright` at the start of a line of
/// `multline`.
pub(crate) fn handle_shove(parser: &mut TexParser<'_>, _name: &str, args: &[Arg]) -> PResult {
    let shove = args
        .first()
        .and_then(Arg::as_str)
        .unwrap_or("left")
        .to_string();
    let cs = parser.current_cs.clone();
    let top = parser.stack.top_mut(1).expect("a start item");
    if !top.is_kind("multline") {
        return Err(TexError::new(
            "CommandOnlyAllowedInEnv",
            "%1 only allowed in %2 environment",
            &[&cs, "multline"],
        ));
    }
    if top.size() > 0 {
        return Err(TexError::new(
            "CommandAtTheBeginingOfLine",
            "%1 must come at the beginning of the line",
            &[&cs],
        ));
    }
    top.base_mut().set_property("shove", shove);
    DONE
}

/// `Genfrac`: `\genfrac{left}{right}{thickness}{style}{num}{den}`, and
/// `\frac`, `\dfrac`, `\tfrac`, `\binom` and friends, which give its first
/// four arguments (`\frac` is TeX's plain fraction).
pub(crate) async fn genfrac(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let given = |i: usize| args.get(i).and_then(Arg::as_str).map(String::from);
    let left = match given(0) {
        Some(l) => l,
        None => parser.get_delimiter_arg(name)?.unwrap_or_default(),
    };
    let right = match given(1) {
        Some(r) => r,
        None => parser.get_delimiter_arg(name)?.unwrap_or_default(),
    };
    let thick = match given(2) {
        Some(t) => t,
        None => parser.get_arg(name)?.to_string(),
    };
    let style = match given(3) {
        Some(s) => s,
        None => crate::tex::unit_util::trim_spaces(&parser.get_arg(name)?),
    };
    let num = math_field(parser, name).await?;
    let den = math_field(parser, name).await?;
    if name == "\\frac" {
        parser.push_node(Node::Frac {
            num: Box::new(num),
            den: Box::new(den),
            span: Span::NONE,
        })?;
        return DONE;
    }
    let style = match style.as_str() {
        "" => None,
        "0" => Some(Style::Display),
        "1" => Some(Style::Text),
        "2" => Some(Style::Script),
        "3" => Some(Style::ScriptScript),
        _ => {
            return Err(TexError::new(
                "BadMathStyleFor",
                "Bad math style for %1",
                &[&parser.current_cs],
            ));
        }
    };
    let thickness = if thick.trim().is_empty() {
        None
    } else {
        Some(crate::tex::unit_util::length(&thick).map_or(0.0, |l| l.em))
    };
    let delim = |d: &str| -> Option<char> {
        if d.is_empty() || d == "." {
            return None;
        }
        parser.convert_delimiter(d).and_then(|c| c.chars().next())
    };
    let (open, close) = (delim(&left), delim(&right));
    parser.push_node(Node::GenFrac(
        Box::new(GenFrac {
            num,
            den,
            thickness,
            style,
            open,
            close,
            num_align: ColumnAlign::Center,
            den_align: ColumnAlign::Center,
            size: None,
            color: None,
        }),
        Span::NONE,
    ))?;
    DONE
}

/// `CFrac`: amsmath's `\cfrac[pos]{num}{den}`: `l` and `r` set the
/// numerator flush left or right; anything else centers it, as amsmath
/// tests only for `l` and `r` (MathJax allows only those and none).
pub(crate) async fn c_frac(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let lr = crate::tex::unit_util::trim_spaces(&parser.get_brackets_or(name, "")?);
    let align = match lr.as_str() {
        "l" => ColumnAlign::Left,
        "r" => ColumnAlign::Right,
        _ => ColumnAlign::Center,
    };
    let num = math_field(parser, name).await?;
    let den = math_field(parser, name).await?;
    parser.push_node(cfrac(align, num, den))?;
    DONE
}

/// `HandleTag`: `\tag{text}`, `\tag*{text}`.
pub(crate) async fn handle_tag(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = parser.current_cs.clone();
    {
        let mut tags = parser.configuration.tags();
        let current = tags.state().current.clone();
        if !current.taggable && !current.env.is_empty() {
            return Err(TexError::new(
                "CommandNotAllowedInEnv",
                "%1 not allowed in %2 environment",
                &[&cs, &current.env],
            ));
        }
        if current.tag.is_some() {
            return Err(TexError::new("MultipleCommand", "Multiple %1", &[&cs]));
        }
    }
    let star = parser.get_star();
    let tag = parser.get_arg(name)?.trim_spaces();
    // The tag is set before its text is parsed (MathJax parses it when the
    // equation is finished): a `\tag` in it is a second one. Its text is
    // set in a group, as TeX sets a tag in a box: what it defines is its
    // own.
    parser
        .configuration
        .tags()
        .tag(crate::ast::Text::plain(&tag), star);
    // At normal size, whatever size the formula is at.
    let definitions = parser.configuration.handlers().save();
    let columns = parser.configuration.column_parser.defined.borrow().clone();
    let size = parser.stack.env().borrow_mut().remove("size");
    let parsed = crate::tex::parse_util::internal_math(parser, &tag, None).await;
    if let Some(size) = size {
        parser.stack.env().borrow_mut().insert("size".into(), size);
    }
    definitions.restore();
    *parser.configuration.column_parser.defined.borrow_mut() = columns;
    let text = crate::tex::parse_util::as_text(parsed?, &tag);
    parser.configuration.tags().tag(text, star);
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

/// `xArrow`: amsmath's `\xrightarrow[below]{above}` and
/// `\xleftarrow`: `\ext@arrow` with its spaces, in mu, before and after
/// each label and the arrow (0359 and 3095).
pub(crate) async fn x_arrow(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let ch = args
        .first()
        .and_then(Arg::as_num)
        .and_then(|c| char::from_u32(c as u32))
        .unwrap_or('→');
    // The spaces of the arrow's `\ext@arrow`: amsmath's and extpfeil's,
    // and `l,r` for the arrows `\Newextarrow` defines.
    let n = |i: usize| args.get(i).and_then(Arg::as_num).unwrap_or(0.0) as u16;
    let kerns: [u16; 4] = match &name[1..] {
        "xleftarrow" | "xleftrightarrow" | "xhookleftarrow" | "xhookrightarrow"
        | "xleftharpoondown" | "xleftharpoonup" => [3, 0, 9, 5],
        "xtwoheadrightarrow" => [0, 5, 40, 0],
        "xtwoheadleftarrow" => [5, 0, 0, 40],
        "xmapsto" => [0, 5, 9, 9],
        "xlongequal" => [5, 5, 9, 9],
        "xtofrom" => [5, 5, 40, 0],
        // mhchem's (MhchemMethods.xArrow): MathJax's spaces measure the
        // labels, which are set as amsmath sets those of the arrows
        // pointing the same way.
        name if name.starts_with("mhchemx") => {
            let (l, r) = (n(1), n(2));
            match l.cmp(&r) {
                std::cmp::Ordering::Less => [0, 3, l, r],
                std::cmp::Ordering::Greater => [3, 0, l, r],
                std::cmp::Ordering::Equal => [3, 3, l, r],
            }
        }
        _ if args.get(3).is_some_and(Arg::truthy) => [n(1), n(2), n(1), n(2)],
        _ => [0, 3, 5, 9],
    };
    let under = match parser.get_brackets(name, false)? {
        Some(text) => Some(std::rc::Rc::new(Node::Row(
            parser
                .sub_parse(text)
                .await?
                .map_or(Vec::new(), Mml::into_nodes),
            Span::NONE,
        ))),
        None => None,
    };
    let over = math_field(parser, name).await?;
    let over =
        (!matches!(&over, Node::Row(items, _) if items.is_empty())).then(|| std::rc::Rc::new(over));
    parser.push_node(Node::XArrow {
        ch,
        over,
        under,
        kerns,
        under_kerns: kerns,
        natural: None,
        span: Span::NONE,
    })?;
    DONE
}

/// `MultiIntegral`: `\idotsint`: amsmath's `\MultiIntegral`, one operator
/// of `\int\cdots\int` (MathJax sets three atoms).
pub(crate) fn multi_integral(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let int = || Node::Operator {
        op: Operator::Large('∫'),
        limits: Limits::Never,
        span: Span::NONE,
    };
    parser.push_node(Node::Operator {
        op: Operator::Body(Box::new(Node::Row(
            vec![
                int(),
                Node::Symbol {
                    ch: '⋯',
                    class: AtomClass::Inner,
                    span: Span::NONE,
                },
                int(),
            ],
            Span::NONE,
        ))),
        limits: Limits::Never,
        span: Span::NONE,
    })?;
    DONE
}

/// `SideSet`: `\sideset{pre}{post}{base}`.
pub(crate) async fn side_set(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let pre = math_field(parser, name).await?;
    let post = math_field(parser, name).await?;
    let base = math_field(parser, name).await?;
    parser.push_node(sideset(pre, post, base))?;
    DONE
}

/// `HandleOperatorName`: `\operatorname{name}`, `\operatorname*{name}`:
/// the name in upright letters (`-` and `*` as letters) as an operator,
/// with limits in display style if starred. A name of letters is set as
/// one word; any other is parsed as math.
pub(crate) async fn handle_operator_name(
    parser: &mut TexParser<'_>,
    name: &str,
    _: &[Arg],
) -> PResult {
    let star = parser.get_star();
    let op = crate::tex::unit_util::trim_spaces(&parser.get_arg(name)?);
    let limits = if star { Limits::Display } else { Limits::Never };
    // Braces group in TeX: `a{b}c` is the word `abc`.
    let letters: String = op.chars().filter(|c| !matches!(c, '{' | '}')).collect();
    let word = !letters.is_empty()
        && letters
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '*' | ' '));
    let node = if word {
        Node::Operator {
            op: Operator::Name(letters),
            limits,
            span: Span::NONE,
        }
    } else {
        let mut env = parser.stack.env().borrow().clone();
        env.insert("font".into(), EnvProp::Str("normal".into()));
        env.insert("operatorLetters".into(), EnvProp::Bool(true));
        env.insert("noAutoOP".into(), EnvProp::Bool(true));
        let at = parser.call_span();
        let mml = parser
            .parser(crate::tex::source::Source::synthetic(&op, at), env)
            .await?
            .mml();
        Node::Operator {
            op: Operator::Body(Box::new(Node::Row(
                mml.map_or(Vec::new(), Mml::into_nodes),
                Span::NONE,
            ))),
            limits,
            span: Span::NONE,
        }
    };
    let mut item = parser.item_factory_create("fn");
    item.base_mut().push(node);
    parser.push(item)?;
    DONE
}

/// `HandleDeclareOp`: `\DeclareMathOperator{\cs}{name}` (and `*`): `\cs`
/// is `\operatorname{name}`, from here on (newcommand's table, which lasts
/// beyond the formula).
pub(crate) fn handle_declare_op(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let star = if parser.get_star() { "*" } else { "" };
    let cs = crate::tex::newcommand::util::get_cs_name_argument(parser, name)?;
    let op = parser.get_arg(name)?.to_string();
    crate::tex::newcommand::util::add_macro(
        parser,
        &cs,
        crate::tex::base::methods::r#macro,
        vec![Arg::from(format!("\\operatorname{star}{{{op}}}"))],
    )?;
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

/// `operatorLetter`: `-` and `*` are letters in `\operatorname`'s name.
pub(crate) fn operator_letter(parser: &mut TexParser<'_>, c: &str) -> PResult {
    if parser
        .stack
        .env_get("operatorLetters")
        .is_some_and(|p| p.truthy())
    {
        let env = parser.stack.env().borrow().clone();
        let ch = c.chars().next().unwrap_or('-');
        parser.push_node(crate::tex::node_factory::symbol(
            ch,
            AtomClass::Ord,
            crate::symbols::Kind::Fixed,
            &env,
        ))?;
        return DONE;
    }
    Ok(ParseResult::Done(false))
}

/// amsmath's `\sideset{pre}{post}{base}`.
#[inline(never)]
fn sideset(pre: Node, post: Node, base: Node) -> Node {
    let (pre_sub, pre_sup) = side_scripts(pre);
    let (post_sub, post_sup) = side_scripts(post);
    Node::SideSet(
        Box::new(SideSet {
            base,
            pre_sub,
            pre_sup,
            post_sub,
            post_sup,
        }),
        Span::NONE,
    )
}

/// `\sideset`'s scripts: `{_a^b}` parses to scripts on an empty base.
/// Under html's `\style`, the scripts of the node it is on, each in the
/// style.
fn side_scripts(arg: Node) -> (Option<Node>, Option<Node>) {
    // The styles the scripts are under, outermost first (a loop: they may
    // nest as deep as the formula).
    let mut styles = Vec::new();
    let mut node = arg;
    loop {
        let mut scripts = match node {
            Node::Row(ref mut items, _) if items.len() == 1 => items.remove(0),
            other => other,
        };
        match &mut scripts {
            Node::Scripts { sup, sub, .. } => {
                let styled = |mut n: Node| {
                    for &(color, background, rule, rule_color, rule_style, span) in
                        styles.iter().rev()
                    {
                        n = Node::Styled {
                            body: Box::new(n),
                            color,
                            background,
                            rule,
                            rule_color,
                            rule_style,
                            span,
                        };
                    }
                    n
                };
                return (
                    sub.take().map(|b| styled(*b)),
                    sup.take().map(|b| styled(*b)),
                );
            }
            Node::Styled {
                body,
                color,
                background,
                rule,
                rule_color,
                rule_style,
                span,
            } => {
                styles.push((*color, *background, *rule, *rule_color, *rule_style, *span));
                node = std::mem::replace(body.as_mut(), Node::Row(Vec::new(), Span::NONE));
            }
            _ => return (None, None),
        }
    }
}

/// amsmath's `\cfrac[num_align]{num}{den}`:
/// {\displaystyle\frac{\strut[\hfill]#2[\hfill]}{#3}}\kern-\nulldelimiterspace.
#[inline(never)]
fn cfrac(num_align: ColumnAlign, num: Node, den: Node) -> Node {
    Node::Row(
        vec![
            Node::GenFrac(
                Box::new(GenFrac {
                    num: Node::Row(vec![strut(), num], Span::NONE),
                    den,
                    thickness: None,
                    style: Some(Style::Display),
                    open: None,
                    close: None,
                    num_align,
                    den_align: ColumnAlign::Center,
                    size: None,
                    color: None,
                }),
                Span::NONE,
            ),
            Node::Space(-0.12, Span::NONE),
        ],
        Span::NONE,
    )
}

/// LaTeX's `\strut`.
fn strut() -> Node {
    Node::Strut {
        height: 0.84,
        depth: 0.36,
        span: Span::NONE,
    }
}

/// amsmath's `\bmod`: `\nonscript\mskip-\medmuskip\mkern5mu
/// \mathbin{\operator@font mod}\penalty900\mkern5mu\nonscript
/// \mskip-\medmuskip`.
pub(crate) async fn bmod(parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    let at = parser.call_span();
    let part = async |parser: &mut TexParser<'_>, tex: &str| -> Result<(), TexError> {
        let nodes = parser
            .sub_parse(crate::tex::source::Source::synthetic(tex, at))
            .await?
            .map_or(Vec::new(), Mml::into_nodes);
        parser.push_all(nodes)
    };
    part(
        parser,
        "\\nonscript\\mskip-4mu\\mkern5mu\\mathbin{\\rm mod}",
    )
    .await?;
    parser.push_node(Node::Penalty(900, Span::NONE))?;
    part(parser, "\\mkern5mu\\nonscript\\mskip-4mu").await?;
    DONE
}

/// amsbsy's `\pmb{x}` in math: the argument set three times, at -.8mu, at
/// -.4mu raised by .5mu, and where it is, as wide as it is and of its
/// class (`\binrel@@`).
pub(crate) async fn pmb(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    use crate::ast::{LapSide, Length, LengthUnit};
    let body = math_field(parser, name).await?;
    // `\binrel@`: a relation or binary operator stays one.
    let class = match crate::tex::enclose_util::centered_class(&body) {
        c @ (AtomClass::Rel | AtomClass::Bin) => c,
        _ => AtomClass::Ord,
    };
    let mu = |m: f32| Length {
        em: m / 18.0,
        unit: LengthUnit::Math,
    };
    let lap = |body: &Node| Node::Lap {
        side: LapSide::Right,
        body: Box::new(body.clone()),
        span: Span::NONE,
    };
    let items = vec![
        Node::Kern(mu(-0.8), Span::NONE),
        lap(&body),
        Node::Kern(mu(0.4), Span::NONE),
        Node::Shift {
            dx: Length::default(),
            dy: mu(0.5),
            body: Box::new(lap(&body)),
            span: Span::NONE,
        },
        Node::Kern(mu(0.4), Span::NONE),
        body,
    ];
    parser.push_node(match class {
        AtomClass::Ord => Node::Row(items, Span::NONE),
        class => Node::Atom {
            class,
            body: Box::new(Node::Row(items, Span::NONE)),
            span: Span::NONE,
        },
    })?;
    DONE
}

/// amsmath.dtx's `\let\DOTSB\relax`, `\let\DOTSI\relax` and
/// `\let\DOTSX\relax`: marks that do nothing, for `\dots` to find at the
/// start of the definition of the command after it (see [`dots`]).
pub(crate) fn relax(_parser: &mut TexParser<'_>, _name: &str, _: &[Arg]) -> PResult {
    DONE
}

/// The commands amsmath.dtx defines with `\DOTSB` or `\DOTSI` first
/// (`\gdef\sum{\DOTSB\sum@\slimits@}`, `\renewcommand{\int}{\DOTSI\intop
/// \ilimits@}`, ...), which formula-core defines otherwise: what `\dots`
/// finds in them.
const DOTS_MARKED: &[(&str, char)] = &[
    ("coprod", 'B'),
    ("bigvee", 'B'),
    ("bigwedge", 'B'),
    ("biguplus", 'B'),
    ("bigcap", 'B'),
    ("bigcup", 'B'),
    ("prod", 'B'),
    ("sum", 'B'),
    ("bigotimes", 'B'),
    ("bigoplus", 'B'),
    ("bigodot", 'B'),
    ("bigsqcup", 'B'),
    ("implies", 'B'),
    ("impliedby", 'B'),
    ("And", 'B'),
    ("longrightarrow", 'B'),
    ("Longrightarrow", 'B'),
    ("longleftarrow", 'B'),
    ("Longleftarrow", 'B'),
    ("longleftrightarrow", 'B'),
    ("Longleftrightarrow", 'B'),
    ("mapsto", 'B'),
    ("longmapsto", 'B'),
    ("hookrightarrow", 'B'),
    ("hookleftarrow", 'B'),
    ("iff", 'B'),
    ("doteq", 'B'),
    ("xrightarrow", 'B'),
    ("xleftarrow", 'B'),
    ("int", 'I'),
    ("oint", 'I'),
    ("iint", 'I'),
    ("iiint", 'I'),
    ("iiiint", 'I'),
    ("idotsint", 'I'),
];

/// amsmath.dtx's `\DOTS@` test: the mark a definition starts with (`B`,
/// `I` or `X` of `\DOTSB`, `\DOTSI`, `\DOTSX`), if any.
fn dots_mark(definition: &str) -> Option<char> {
    let rest = definition.trim_start().strip_prefix("\\DOTS")?;
    let mut chars = rest.chars();
    let mark = chars.next().filter(|c| matches!(c, 'B' | 'I' | 'X'))?;
    (!chars.next().is_some_and(|c| c.is_ascii_alphabetic())).then_some(mark)
}

/// amsmath.dtx's `\mdots@@` lookahead for the marks: the mark of the
/// command after `\dots`, a macro whose definition starts with one (one
/// the user defines, with `\newcommand` or `\def`, or one of
/// [`DOTS_MARKED`]).
fn next_dots_mark(parser: &TexParser<'_>) -> Option<char> {
    use crate::tex::token_map::Entry;
    use crate::tex::types::HandlerType;
    // What TeX reads next: past spaces and comments, which it drops when
    // it reads a line.
    let mut rest = &parser.string()[parser.i..];
    loop {
        rest = rest.trim_start_matches(crate::tex::tex_parser::is_space);
        match rest.strip_prefix('%') {
            Some(comment) => rest = comment.split_once('\n').map_or("", |(_, after)| after),
            None => break,
        }
    }
    let rest = rest.strip_prefix('\\')?;
    let name = &rest[..rest.bytes().take_while(u8::is_ascii_alphabetic).count()];
    if name.is_empty() {
        return None;
    }
    let handlers = parser.configuration.handlers();
    let map = handlers.get(HandlerType::Macro)?.applicable(name)?;
    if map.name() == crate::tex::newcommand::util::NEW_COMMAND {
        let Some(Entry::Macro(m)) = map.lookup(name) else {
            return None;
        };
        return dots_mark(m.args.first()?.as_str()?);
    }
    DOTS_MARKED
        .iter()
        .find(|(cs, _)| *cs == name)
        .map(|(_, mark)| *mark)
}

/// amsmath.dtx's `\dots` (`\mdots@@`) in math: before a command whose
/// definition starts with `\DOTSB`, `\dotsb`; with `\DOTSI`, `\dotsi`;
/// with `\DOTSX`, `\dotso` and the `\,` its `\extra@` adds. Otherwise
/// MathJax's `\dots` (`Dots`), which looks at what follows as MathJax
/// does.
pub(crate) fn dots(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let text = match next_dots_mark(parser) {
        Some('B') => "\\dotsb",
        Some('I') => "\\dotsi",
        Some('X') => "\\dotso\\,",
        _ => return crate::tex::base::methods::dots(parser, name, args),
    };
    let at = parser.call_span();
    let text = crate::tex::source::Source::synthetic(text, at);
    parser.splice_args(&text)?;
    DONE
}

/// "Invalid number": a number amsmath's commands read that is not one.
fn invalid_number() -> TexError {
    TexError::new("InvalidNumber", "Invalid number", &[])
}

/// A TeX `<number>` given in an argument: optional signs and digits.
fn tex_integer(text: &str) -> Result<i64, TexError> {
    let t = text.trim_matches(crate::tex::tex_parser::is_space);
    let digits = t.trim_start_matches(['+', '-']);
    let negative = t[..t.len() - digits.len()].matches('-').count() % 2 == 1;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid_number());
    }
    // TeX's numbers are below 2^31.
    let value: i64 = match digits.trim_start_matches('0') {
        "" => 0,
        d if d.len() > 10 => return Err(invalid_number()),
        d => d.parse().map_err(|_| invalid_number())?,
    };
    if value > i64::from(i32::MAX) {
        return Err(invalid_number());
    }
    Ok(if negative { -value } else { value })
}

/// A TeX `<factor>` given in an argument (`\mkern#1\dotsspace@`): optional
/// signs and a decimal constant, with `.` or `,`.
fn tex_factor(text: &str) -> Result<f32, TexError> {
    let t = text.trim_matches(crate::tex::tex_parser::is_space);
    let number = t.trim_start_matches(['+', '-']);
    let negative = t[..t.len() - number.len()].matches('-').count() % 2 == 1;
    let number = number.replace(',', ".");
    let valid = !number.is_empty()
        && number != "."
        && number.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && number.matches('.').count() <= 1;
    let value: f32 = valid
        .then(|| number.parse().ok())
        .flatten()
        .filter(|v: &f32| v.is_finite() && *v < 16384.0)
        .ok_or_else(invalid_number)?;
    Ok(if negative { -value } else { value })
}

/// amsmath.dtx's `\displaybreak[n]` (`\dspbrk@`) and
/// `\allowdisplaybreaks[n]` (`\getdsp@pen`): page breaks in a display.
/// A formula has no pages: the optional argument is read (a number, from
/// 0 to 4 for `\allowdisplaybreaks`, whose `\ifcase` gives no penalty
/// otherwise) and nothing is done, wherever they are.
pub(crate) fn display_break(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    if let Some(n) = parser.get_brackets(name, false)? {
        let n = tex_integer(&n)?;
        if name == "\\allowdisplaybreaks" && !(0..=4).contains(&n) {
            return Err(invalid_number());
        }
    }
    DONE
}

/// amsmath.dtx's `\raisetag{dimen}`: the tag of the equation being set
/// (its `\raise@tag`) moves up by the dimension where it is set on a line
/// of its own; in its normal place it does not move.
pub(crate) fn raise_tag(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let dimen = parser.get_arg(name)?;
    let length = crate::tex::unit_util::length(&dimen).ok_or_else(|| {
        TexError::new(
            "MissingDimOrUnits",
            "Missing dimension or its units for %1",
            &[&parser.current_cs],
        )
    })?;
    parser.configuration.tags().state().current.raise = Some(length);
    DONE
}

/// amsmath.dtx's `\hdotsfor[spread]{n}` (`\hdots@for`, `\shdots@for`):
/// `\multicolumn{n}c{...}` with dots across it, `spread` (1 by default)
/// times `\dotsspace@` around each. As `\multicolumn`, it starts a cell of
/// an array's row ("Misplaced" otherwise, TeX's `\omit` error), and the
/// next `&` is after the `n` columns.
pub(crate) fn hdots_for(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let spread = match parser.get_brackets(name, false)? {
        Some(spread) => tex_factor(&spread)?,
        None => 1.0,
    };
    let n = tex_integer(&parser.get_arg(name)?)?;
    if n < 1 {
        return Err(invalid_number());
    }
    // As many cells as `n - 1` `&`s make: bounded as their text would be.
    let max = parser
        .options()
        .get("maxBuffer")
        .and_then(|v| v.as_num())
        .unwrap_or(5.0 * 1024.0);
    if n as f64 > max {
        return Err(TexError::new(
            "MaxBufferSize",
            "MathJax internal buffer size exceeded; is there a recursive macro call?",
            &[],
        ));
    }
    let n = n as usize;
    let cs = parser.current_cs.clone();
    let at = parser.call_span();
    match parser
        .stack
        .top_mut(1)
        .and_then(|t| crate::tex::base::items::as_array_mut(t.as_mut()))
    {
        Some(array) if array.base().size() == 0 && array.spanned.is_none() => {
            // `n` of the preamble's columns: with the `@{...}` and `!{...}`
            // material between and after them, a column of its own here
            // but part of the template of the column before it in
            // array.sty, which `\multispan` leaves out with it.
            let columns = &array.entry.columns;
            let extra = |j: usize| columns.cextra.get(j).copied().unwrap_or(false);
            let start = array.entry.n;
            let (mut j, mut counted) = (start, 0);
            while counted < n {
                if !extra(j) {
                    counted += 1;
                }
                j += 1;
            }
            while j < columns.cextra.len() && extra(j) {
                j += 1;
            }
            let n = j - start;
            if array.column_limit().is_some_and(|c| array.entry.n + n > c) {
                return Err(TexError::new(
                    "ExtraAlignTab",
                    "Extra alignment tab has been changed to \\cr",
                    &[],
                ));
            }
            array.spanned = Some((n, at));
        }
        _ => return Err(TexError::new("Misplaced", "Misplaced %1", &[&cs])),
    }
    parser.push_node(Node::DotsFor {
        columns: n as u32,
        spread,
        span: Span::NONE,
    })?;
    DONE
}

/// amsmath.dtx's `\intertext{text}` (`\intertext@`): a line of text
/// between the rows of an `align` or `gather` environment (or a relative
/// of theirs), which keep their alignment across it. If the row before it
/// has not ended, `\\` ends it first (`\ifvmode\else\\\@empty\fi`).
/// Elsewhere, amsmath's "Invalid use of \intertext".
pub(crate) async fn intertext(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = parser.current_cs.clone();
    let text = parser.get_arg(name)?;
    let (allowed, empty) = match parser
        .stack
        .top_mut(1)
        .and_then(|t| crate::tex::base::items::as_array_mut(t.as_mut()))
    {
        Some(array) => (array.takes_intertext(), array.row_is_empty()),
        None => (false, false),
    };
    if !allowed {
        return Err(TexError::new("InvalidUse", "Invalid use of %1", &[&cs]));
    }
    // empheq's display is one box (empheq.sty's `\EQ_intertext:`).
    let in_empheq = parser
        .stack
        .global
        .borrow()
        .get("empheq")
        .and_then(|e| e.as_str().map(|e| !e.is_empty()))
        .unwrap_or(false);
    if in_empheq {
        return Err(TexError::new(
            "EmpheqIntertext",
            "You cannot use %1 inside the `empheq' environment, as `empheq' creates an unbreakable box",
            &[&cs],
        ));
    }
    let at = parser.call_span();
    if !empty {
        let mut line = crate::tex::source::Source::synthetic("\\\\\\intertext{", at);
        line.push(&text);
        line.push_str_at("}", at);
        parser.splice_args(&line)?;
        return DONE;
    }
    let mut node = crate::tex::parse_util::internal_math(parser, &text, None).await?;
    // The text has the call's span, as `\text`'s has.
    if let Some(node) = node.as_mut().filter(|n| n.span().is_none()) {
        *node.span_mut() = at;
    }
    let line = Node::Row(node.into_iter().collect(), at);
    let options = parser.configuration;
    if let Some(array) = parser
        .stack
        .top_mut(1)
        .and_then(|t| crate::tex::base::items::as_array_mut(t.as_mut()))
    {
        array.intertext(line, options)?;
    }
    DONE
}
