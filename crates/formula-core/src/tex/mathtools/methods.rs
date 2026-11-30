//! MathJax's `mathtools/MathtoolsMethods.ts`.

use crate::ast::Span;
use crate::ast::{AtomClass, ColumnAlign, GenFrac, LapSide, Length, Limits, Node, Operator, Style};
use crate::tex::base::methods::math_field;
use crate::tex::node_factory::Mml;
use crate::tex::options::OptValue;
use crate::tex::parse_util;
use crate::tex::regexp::re;
use crate::tex::source::Source;
use crate::tex::stack_item::StackItem;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};
use crate::tex::unit_util;

/// mathtools' option `key`.
pub(crate) fn option(parser: &TexParser<'_>, key: &str) -> Option<OptValue> {
    parser
        .options()
        .get("mathtools")?
        .as_map()?
        .get(key)
        .cloned()
}

/// Whether mathtools' option `key` is set.
fn flag(parser: &TexParser<'_>, key: &str) -> bool {
    option(parser, key).is_some_and(|v| v.truthy())
}

/// Replaces the rest of the string with `text` and it (a macro's
/// expansion).
fn expand(parser: &mut TexParser<'_>, text: &str) -> PResult {
    let at = parser.call_span();
    expand_source(parser, &Source::synthetic(text, at))
}

/// [`expand`] of text that keeps where its parts come from (a macro's
/// arguments in it).
fn expand_source(parser: &mut TexParser<'_>, text: &Source) -> PResult {
    parser.splice_args(text)?;
    parse_util::check_max_macros(parser, true)?;
    DONE
}

fn arg_str(args: &[Arg], i: usize) -> Option<&str> {
    args.get(i).and_then(Arg::as_str)
}

/// `PairedDelimiters`: a delimiter pair `\DeclarePairedDelimiter` made, as
/// mathtools.sty expands it: `\mathopen{open}body\mathclose{close}`; with a
/// size, `\mathopen{\bigl open}...`; starred,
/// `\mathopen{}\mathclose\bgroup\left open body\right close\egroup`, where
/// `\delimsize` is `\middle`. (MathJax sets the unstarred pair without
/// `\mathopen` and `\mathclose`, and the starred one in `\mathopen`.)
pub(crate) fn paired_delimiters(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let open = arg_str(args, 0).unwrap_or("").to_string();
    let close = arg_str(args, 1).unwrap_or("").to_string();
    let body = arg_str(args, 2).unwrap_or("#1").to_string();
    let n = args.get(3).map_or(Some(1.0), Arg::as_num).unwrap_or(0.0) as usize;
    let pre = arg_str(args, 4).unwrap_or("").to_string();
    let post = arg_str(args, 5).unwrap_or("").to_string();
    let star = parser.get_star();
    let size = if star {
        None
    } else {
        parser.get_brackets(name, false)?.map(|s| s.to_string())
    };
    let at = parser.call_span();
    let (mut pre, mut body, mut post) = (
        Source::synthetic(&pre, at),
        Source::synthetic(&body, at),
        Source::synthetic(&post, at),
    );
    if n > 0 {
        let mut values = Vec::new();
        for _ in 0..n {
            values.push(parser.get_arg(name)?);
        }
        pre = parse_util::substitute_args(parser, &values, &pre)?;
        body = parse_util::substitute_args(parser, &values, &body)?;
        post = parse_util::substitute_args(parser, &values, &post)?;
    }
    let delim = if star {
        "\\middle".to_string()
    } else {
        size.clone().unwrap_or_default()
    };
    let body = body.replace_re(re!(r"\\delimsize", "g"), &delim, at);
    let (before, after) = if star {
        (
            format!("\\mathopen{{}}\\mathclose{{\\left{open}"),
            format!("\\right{close}}}"),
        )
    } else if let Some(size) = size.filter(|s| !s.trim().is_empty()) {
        (
            format!("\\mathopen{{{size}l{open}}}"),
            format!("\\mathclose{{{size}r{close}}}"),
        )
    } else {
        (
            format!("\\mathopen{{{open}}}"),
            format!("\\mathclose{{{close}}}"),
        )
    };
    let mut text = pre;
    text.push_str_at(&before, at);
    text.push(&body);
    text.push_str_at(&after, at);
    text.push(&post);
    expand_source(parser, &text)
}

/// `MathtoolsUtil.addPairedDelims`.
fn add_paired_delims(parser: &mut TexParser<'_>, cs: &str, args: Vec<Arg>) -> Result<(), TexError> {
    if parser.contains(HandlerType::Macro, cs) {
        return Err(TexError::new(
            "CommadExists",
            "Command %1 already defined",
            &[&format!("\\{cs}")],
        ));
    }
    crate::tex::newcommand::util::add_macro(parser, cs, paired_delimiters, args)
}

fn null(parser: &mut TexParser<'_>) -> PResult {
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

/// `DeclarePairedDelimiter`: `\DeclarePairedDelimiter{\cs}{open}{close}`.
pub(crate) fn declare_paired_delimiter(
    parser: &mut TexParser<'_>,
    name: &str,
    _: &[Arg],
) -> PResult {
    let cs = crate::tex::newcommand::util::get_cs_name_argument(parser, name)?;
    let open = parser.get_arg(name)?.to_string();
    let close = parser.get_arg(name)?.to_string();
    add_paired_delims(parser, &cs, vec![open.into(), close.into()])?;
    null(parser)
}

/// `DeclarePairedDelimiterX`: `\DeclarePairedDelimiterX{\cs}[n]{open}{close}{body}`.
pub(crate) fn declare_paired_delimiter_x(
    parser: &mut TexParser<'_>,
    name: &str,
    _: &[Arg],
) -> PResult {
    let cs = crate::tex::newcommand::util::get_cs_name_argument(parser, name)?;
    let n = crate::tex::newcommand::util::get_arg_count(parser, name)?;
    let open = parser.get_arg(name)?.to_string();
    let close = parser.get_arg(name)?.to_string();
    let body = parser.get_arg(name)?.to_string();
    let n = n.map_or(Arg::Num(0.0), Arg::from);
    add_paired_delims(parser, &cs, vec![open.into(), close.into(), body.into(), n])?;
    null(parser)
}

/// `DeclarePairedDelimiterXPP`: `...{\cs}[n]{pre}{open}{close}{post}{body}`.
pub(crate) fn declare_paired_delimiter_xpp(
    parser: &mut TexParser<'_>,
    name: &str,
    _: &[Arg],
) -> PResult {
    let cs = crate::tex::newcommand::util::get_cs_name_argument(parser, name)?;
    let n = crate::tex::newcommand::util::get_arg_count(parser, name)?;
    let pre = parser.get_arg(name)?.to_string();
    let open = parser.get_arg(name)?.to_string();
    let close = parser.get_arg(name)?.to_string();
    let post = parser.get_arg(name)?.to_string();
    let body = parser.get_arg(name)?.to_string();
    let n = n.map_or(Arg::Num(0.0), Arg::from);
    add_paired_delims(
        parser,
        &cs,
        vec![
            open.into(),
            close.into(),
            body.into(),
            n,
            pre.into(),
            post.into(),
        ],
    )?;
    null(parser)
}

/// The `[style]` mathtools' laps and `\cramped` take: `\displaystyle` and
/// friends.
fn style_option(parser: &mut TexParser<'_>, name: &str) -> Result<Option<Style>, TexError> {
    let text = parser.get_brackets_or(name, "")?;
    Ok(match text.trim() {
        "\\displaystyle" => Some(Style::Display),
        "\\textstyle" => Some(Style::Text),
        "\\scriptstyle" => Some(Style::Script),
        "\\scriptscriptstyle" => Some(Style::ScriptScript),
        _ => None,
    })
}

/// `MathLap`: `\mathllap[style]{math}` and friends (`cramped` for the
/// `\crampedllap` ones).
pub(crate) async fn math_lap(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let pos = arg_str(args, 0).unwrap_or("c");
    let cramped = args.get(1).is_some_and(Arg::truthy);
    let level = style_option(parser, name)?;
    let body = math_field(parser, name).await?;
    let body = if cramped {
        Node::Cramped {
            level,
            body: Box::new(body),
            span: Span::NONE,
        }
    } else {
        match level {
            Some(level) => Node::Row(vec![Node::StyleSwitch(level, Span::NONE), body], Span::NONE),
            None => body,
        }
    };
    parser.push_node(Node::Lap {
        side: lap_side(pos),
        body: Box::new(body),
        span: Span::NONE,
    })?;
    DONE
}

fn lap_side(pos: &str) -> LapSide {
    match pos {
        "l" => LapSide::Left,
        "r" => LapSide::Right,
        _ => LapSide::Center,
    }
}

/// `Cramped`: `\cramped[style]{math}`.
pub(crate) async fn cramped(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let level = style_option(parser, name)?;
    let body = math_field(parser, name).await?;
    parser.push_node(Node::Cramped {
        level,
        body: Box::new(body),
        span: Span::NONE,
    })?;
    DONE
}

/// `MtLap`: `\clap{text}`, `\textllap` and friends.
pub(crate) async fn mt_lap(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let text = parser.get_arg(name)?;
    let body = parse_util::internal_math(parser, &text, None)
        .await?
        .unwrap_or(Node::Row(Vec::new(), Span::NONE));
    parser.push_node(Node::Lap {
        side: lap_side(arg_str(args, 0).unwrap_or("c")),
        body: Box::new(body),
        span: Span::NONE,
    })?;
    DONE
}

/// `MathMakeBox`: `\mathmakebox[width][pos]{math}`.
pub(crate) async fn math_make_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let width = parser.get_brackets(name, false)?;
    let pos = parser.get_brackets(name, false)?;
    let body = math_field(parser, name).await?;
    let node = match width {
        None => Node::Row(vec![body], Span::NONE),
        Some(w) => {
            let width = if w.trim().is_empty() {
                None
            } else {
                unit_util::length(&w)
            };
            let align = match pos.as_deref().map(str::trim) {
                Some("l") => ColumnAlign::Left,
                Some("r") => ColumnAlign::Right,
                _ => ColumnAlign::Center,
            };
            Node::Frame {
                body: Box::new(body),
                padding: Length::default(),
                rule: Length::default(),
                width,
                align,
                background: None,
                rule_color: None,
                rule_style: crate::ast::LineStyle::Solid,
                span: Span::NONE,
            }
        }
    };
    parser.push_node(node)?;
    DONE
}

/// `MathMBox`: `\mathmbox{math}`.
pub(crate) async fn math_m_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let body = math_field(parser, name).await?;
    parser.push_node(Node::Row(vec![body], Span::NONE))?;
    DONE
}

/// `SplitFrac`: `\splitfrac{num}{den}`, `\splitdfrac`.
pub(crate) async fn split_frac(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let num = parser.get_arg(name)?;
    let den = parser.get_arg(name)?;
    let text = if name == "\\splitfrac" {
        "\\textstyle "
    } else {
        ""
    };
    let at = parser.call_span();
    let parse = async |p: &TexParser<'_>, s: String| -> Result<Vec<Node>, TexError> {
        Ok(p.sub_parse(Source::synthetic(&s, at))
            .await?
            .map_or(Vec::new(), Mml::into_nodes))
    };
    let num = parse(parser, format!("{text}{num}\\quad")).await?;
    let den = parse(parser, format!("{text}\\quad\\mathstrut {den}")).await?;
    parser.push_node(split_frac_node(&name[1..], num, den))?;
    DONE
}

/// `XMathStrut`: `\xmathstrut[down]{up}`.
pub(crate) fn x_math_strut(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let down = parser.get_brackets(name, false)?;
    let up = parser.get_arg(name)?;
    let number = |n: &str| -> Result<f32, TexError> {
        let n = n.trim_matches(crate::tex::regexp::is_js_space);
        let valid = re!(r"^[-+]?(?:\d+(?:\.\d*)?|\.\d+)$").test(n);
        // TeX's bound on a factor of a dimension ("Dimension too large",
        // the TeXbook, chapter 10), which TeX goes on with.
        valid
            .then(|| n.parse::<f32>().ok())
            .flatten()
            .map(|v| {
                use crate::tex::unit_util::MAX_FACTOR;
                v.clamp(-MAX_FACTOR, MAX_FACTOR)
            })
            .ok_or_else(|| TexError::new("NotANumber", "Argument to %1 is not a number", &[name]))
    };
    let up = number(&up)?;
    let down = match down {
        Some(d) => number(&d)?,
        None => up,
    };
    parser.push_node(Node::XMathStrut {
        up,
        down,
        span: Span::NONE,
    })?;
    DONE
}

/// `UnderOverBracket`: `\overbracket[thickness][height]{math}`,
/// `\underbracket`.
pub(crate) async fn under_over_bracket(
    parser: &mut TexParser<'_>,
    name: &str,
    _: &[Arg],
) -> PResult {
    let mut length = |default: f32| -> Result<Length, TexError> {
        Ok(match parser.get_brackets(name, false)? {
            Some(d) if !d.trim().is_empty() => unit_util::length(&d).ok_or_else(|| {
                TexError::new(
                    "MissingDimOrUnits",
                    "Missing dimension or its units for %1",
                    &[name],
                )
            })?,
            _ => Length::font(default),
        })
    };
    let thickness = length(0.12)?;
    let height = length(0.7 * 0.430_555)?;
    let body = math_field(parser, name).await?;
    parser.push_node(Node::Operator {
        op: Operator::Body(Box::new(Node::Bracket {
            body: Box::new(body),
            over: name == "\\overbracket",
            thickness,
            height,
            span: Span::NONE,
        })),
        limits: Limits::Always,
        span: Span::NONE,
    })?;
    DONE
}

/// `NArrow`: `\nuparrow`, `\ndownarrow`: the arrow with a slash.
pub(crate) fn n_arrow(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    use crate::ast::{AtomClass, Enclose, LengthUnit, Notation};
    // As MathJax builds it: the arrow, with a struck-out space centered on
    // it, raised (without the centernot and enclose packages it uses).
    let (arrow, dy) = if name == "\\nuparrow" {
        ('↑', 0.06)
    } else {
        ('↓', 0.25)
    };
    let font = |em: f32| Length {
        em,
        unit: LengthUnit::Font,
    };
    let strike = Node::Enclose(
        Box::new(Enclose {
            notations: vec![Notation::UpDiagonalStrike],
            body: Node::Row(
                vec![Node::Rule {
                    width: font(0.4),
                    height: font(0.2),
                    depth: font(0.0),
                    raise: font(0.0),
                    visible: false,
                    span: Span::NONE,
                }],
                Span::NONE,
            ),
            padding: Some(Length {
                em: 0.0,
                unit: LengthUnit::Math,
            }),
            thickness: Some(Length {
                em: 0.05,
                unit: LengthUnit::Math,
            }),
            arrowhead: [4.0, 2.0, 1.0],
        }),
        Span::NONE,
    );
    let over = Node::Row(
        vec![Node::Shift {
            dx: font(0.0),
            dy: font(dy),
            body: Box::new(Node::Row(vec![strike], Span::NONE)),
            span: Span::NONE,
        }],
        Span::NONE,
    );
    parser.push_node(Node::Atom {
        class: AtomClass::Rel,
        body: Box::new(Node::Row(
            vec![Node::CenterOver {
                base: Box::new(Node::Row(
                    vec![Node::Symbol {
                        ch: arrow,
                        class: AtomClass::Rel,
                        span: Span::NONE,
                    }],
                    Span::NONE,
                )),
                over: Box::new(over),
                class: AtomClass::Rel,
                span: Span::NONE,
            }],
            Span::NONE,
        )),
        span: Span::NONE,
    })?;
    DONE
}

/// `VDotsWithin`: `\vdotswithin{symbol}`: `\vdots` centered in a box as
/// wide as the symbol.
pub(crate) async fn v_dots_within(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let symbol = parser.get_arg(name)?;
    let at = parser.call_span();
    let width = parser
        .sub_parse(Source::synthetic(&format!("{{}}{symbol}{{}}"), at))
        .await?
        .map_or(Vec::new(), Mml::into_nodes);
    let vdots = parser
        .sub_parse(Source::synthetic("\\vdots", at))
        .await?
        .map_or(Node::Row(Vec::new(), Span::NONE), Mml::into_node);
    parser.push_node(vdots_within(width, vdots))?;
    DONE
}

/// `CenterColon`: `:` (when `centercolon` is set), `\vcentcolon`,
/// `\ordinarycolon`.
pub(crate) fn center_colon(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let center = args.first().is_some_and(Arg::truthy);
    let force = args.get(1).is_some_and(Arg::truthy);
    if center && (flag(parser, "centercolon") || force) {
        return expand(parser, "\\mathrel{\\mathop\\ordinarycolon}");
    }
    let _ = name;
    parser.push_node(Node::Symbol {
        ch: ':',
        class: AtomClass::Rel,
        span: Span::NONE,
    })?;
    DONE
}

/// `Relation`: mathtools' colon relations (`\coloneqq` and friends), as
/// mathtools.sty builds them; with `use-unicode`, the Unicode character
/// for them (where there is one).
pub(crate) fn relation(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let name = &name[1..];
    let legacy = flag(parser, "legacycolonsymbols");
    if flag(parser, "use-unicode")
        && let Some(ch) = mt_colon_char(name, legacy)
    {
        parser.push_node(Node::Symbol {
            ch,
            class: AtomClass::Rel,
            span: Span::NONE,
        })?;
        return DONE;
    }
    let source = mt_colon(name, legacy).unwrap_or(":");
    expand(parser, &format!("\\mathrel{{{source}}}"))
}

/// mathtools' tag forms (`MathtoolsTags`' `mtFormats` and `mtCurrent`),
/// which last from formula to formula.
#[derive(Default, Clone)]
pub(crate) struct TagForms {
    pub forms: std::collections::BTreeMap<String, crate::ast::TagForm>,
    pub current: Option<String>,
}

/// The tag form in effect: the current one, or the default: tagformat's
/// `tag` template if it has one, amsmath's otherwise (MathJax's
/// `super.formatTag`).
pub(crate) fn current_tag_form(
    options: &crate::tex::parse_options::ParseOptions,
) -> crate::ast::TagForm {
    options
        .package_data("mathtools-tagforms", TagForms::default, |t| {
            t.current.as_ref().and_then(|c| t.forms.get(c)).cloned()
        })
        .unwrap_or_else(|| crate::tex::tagformat::configuration::default_tag_form(options))
}

/// Text in a tag form, as text in math.
async fn form_text(parser: &TexParser<'_>, text: &str) -> Result<crate::ast::Text, TexError> {
    Ok(parse_util::as_text(
        parse_util::internal_math(parser, &Source::synthetic(text, parser.call_span()), None)
            .await?,
        text,
    ))
}

/// `NewTagForm`: `\newtagform{name}[format]{left}{right}` (`renew` for
/// `\renewtagform`). The `default` form is amsmath's, which may be renewed
/// (as mathtools.sty has it).
pub(crate) async fn new_tag_form(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let renew = args.first().is_some_and(Arg::truthy);
    let id = parser.get_arg(name)?.trim().to_string();
    if id.is_empty() {
        return Err(TexError::new(
            "InvalidTagFormID",
            "Tag form name can't be empty",
            &[],
        ));
    }
    let format = parser.get_brackets_or(name, "")?.trim().to_string();
    let left = parser.get_arg(name)?.to_string();
    let right = parser.get_arg(name)?.to_string();
    let exists = id == "default"
        || parser
            .configuration
            .package_data("mathtools-tagforms", TagForms::default, |t| {
                t.forms.contains_key(&id)
            });
    if !renew && exists {
        return Err(TexError::new(
            "DuplicateTagForm",
            "Duplicate tag form: %1",
            &[&id],
        ));
    }
    if renew && !exists {
        return Err(TexError::new(
            "UndefinedTagForm",
            "Undefined tag form: %1",
            &[&id],
        ));
    }
    let form = tag_form_of(parser, &left, &right, &format).await?;
    parser
        .configuration
        .package_data("mathtools-tagforms", TagForms::default, |t| {
            t.forms.insert(id, form)
        });
    null(parser)
}

/// A tag form: `left` and `right` as text, `format` the command applied
/// to the tag.
pub(crate) async fn tag_form_of(
    parser: &TexParser<'_>,
    left: &str,
    right: &str,
    format: &str,
) -> Result<crate::ast::TagForm, TexError> {
    Ok(crate::ast::TagForm {
        left: form_text(parser, left).await?,
        right: form_text(parser, right).await?,
        format: format.to_string(),
    })
}

/// `UseTagForm`: `\usetagform{name}` (`default` or empty: amsmath's).
pub(crate) fn use_tag_form(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let id = parser.get_arg(name)?.trim().to_string();
    let known = parser
        .configuration
        .package_data("mathtools-tagforms", TagForms::default, |t| {
            t.forms.contains_key(&id)
        });
    if !id.is_empty() && id != "default" && !known {
        return Err(TexError::new(
            "UndefinedTagForm",
            "Undefined tag form: %1",
            &[&id],
        ));
    }
    parser
        .configuration
        .package_data("mathtools-tagforms", TagForms::default, |t| {
            t.current = (!id.is_empty() && (id != "default" || t.forms.contains_key("default")))
                .then_some(id);
        });
    null(parser)
}

/// The `\jot` mathtools' `spreadlines` set, inside one.
pub(crate) fn spread_jot(options: &crate::tex::parse_options::ParseOptions) -> Option<f32> {
    options.package_data("mathtools-spread", Vec::<f32>::new, |s| s.last().copied())
}

/// `SpreadLines`: `\begin{spreadlines}{dimen}`: `\jot` is the dimension
/// in the amsmath alignments in it (mathtools.sty sets `\jot`; MathJax adds
/// the dimension to the row spacing of the tables right inside it).
pub(crate) fn spread_lines(
    parser: &mut TexParser<'_>,
    mut begin: Box<dyn StackItem>,
    _: &[Arg],
) -> PResult {
    let name = begin.get_name();
    if parser
        .stack
        .env_get("closing")
        .and_then(|c| c.as_str().map(String::from))
        .as_deref()
        == Some(name.as_str())
    {
        parser.stack.env().borrow_mut().remove("closing");
        parser
            .configuration
            .package_data("mathtools-spread", Vec::<f32>::new, |s| s.pop());
        // Style switches in it (`\color`) end with it, as a group's do
        // (MathJax pops the switch's item in place of the environment's,
        // and reports "Missing \end{spreadlines}").
        while parser.stack.top(1).is_some_and(|t| t.is_kind("style")) {
            let mut style = parser.stack.pop().expect("a style item");
            let mut nodes = Vec::new();
            if let Some(crate::tex::stack_item::Prop::Node(switch)) =
                style.base_mut().take_property("switch")
            {
                nodes.push(switch);
            }
            nodes.extend(style.base_mut().take_nodes());
            parser.push_all(nodes)?;
        }
        let mut top = parser.stack.pop().expect("the spreadlines item");
        let mut nodes = top.base_mut().take_nodes();
        // A display environment in it is its whole body, and stays the
        // whole formula; anything else is a group, as the environment is.
        let node = if nodes.len() == 1 && matches!(nodes[0], Node::Equations(_, _)) {
            nodes.remove(0)
        } else {
            Node::Row(nodes, Span::NONE)
        };
        parser.push_node(node)?;
        return DONE;
    }
    let dimen = parser.get_dimen(&format!("\\begin{{{name}}}"))?;
    let length = unit_util::length(&dimen).unwrap_or_default();
    let size = parser
        .stack
        .env_get("size")
        .and_then(|s| s.as_num())
        .unwrap_or(1.0) as f32;
    let jot = if length.unit == crate::ast::LengthUnit::Absolute {
        length.em / size
    } else {
        length.em
    };
    parser
        .configuration
        .package_data("mathtools-spread", Vec::<f32>::new, |s| s.push(jot));
    // A display environment may be its first thing (MathJax's `nestStart`).
    // MathJax also checks that `spreadlines` is the formula's first thing,
    // as for a display; in mathtools.sty it is a group, which may be
    // anywhere.
    begin.base_mut().set_property("nestStart", true);
    parser.push(begin)?;
    DONE
}

/// A column alignment `l`, `c` or `r`.
fn column_align(name: &str, a: &str) -> Result<ColumnAlign, TexError> {
    Ok(match a.trim() {
        "l" => ColumnAlign::Left,
        "c" => ColumnAlign::Center,
        "r" => ColumnAlign::Right,
        other => {
            let _ = name;
            return Err(TexError::new(
                "BadPreamToken",
                "Illegal pream-token (%1)",
                &[other],
            ));
        }
    })
}

/// A delimiter given by name (`\{`, `\vert`) as its character.
fn delim(parser: &TexParser<'_>, d: Option<&str>) -> Option<char> {
    let d = d.filter(|d| !d.is_empty())?;
    // A delimiter's name (`\{`), or the character itself (`cases*`'s `{`,
    // which MathJax gives `fenced` as it is).
    parser
        .convert_delimiter(d)
        .and_then(|c| c.chars().next())
        .or_else(|| {
            let mut chars = d.chars();
            chars.next().filter(|_| chars.next().is_none())
        })
}

/// An array item of `layout` with delimiters, after the `begin` item.
fn array_after(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    layout: crate::tex::base::items::Layout,
    open: Option<char>,
    close: Option<char>,
) -> Result<Box<crate::tex::base::items::ArrayItem>, TexError> {
    let mut array = crate::tex::base::items::new_array(parser);
    array.base_mut().env = Some(crate::tex::stack_item::new_env());
    if let Some(open) = open {
        array.base_mut().set_property("open", open.to_string());
    }
    if let Some(close) = close {
        array.base_mut().set_property("close", close.to_string());
    }
    array.layout = layout;
    parser.push(begin)?;
    Ok(array)
}

/// `MtMatrix`: `matrix*[align]` and the fenced ones.
pub(crate) fn mt_matrix(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let name = format!("\\begin{{{}}}", begin.get_name());
    let align = column_align(&name, &parser.get_brackets_or(&name, "c")?)?;
    let (open, close) = (
        delim(parser, arg_str(args, 0)),
        delim(parser, arg_str(args, 1)),
    );
    let layout =
        crate::tex::base::items::Layout::Ams(crate::tex::base::items::AmsArray::MtMatrix(align));
    Ok(crate::tex::types::ParseResult::Item(array_after(
        parser, begin, layout, open, close,
    )?))
}

/// `MtSmallMatrix`: `smallmatrix*[align]`, `psmallmatrix` and friends.
pub(crate) fn mt_small_matrix(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let name = format!("\\begin{{{}}}", begin.get_name());
    let align = match arg_str(args, 2) {
        Some(a) => a.to_string(),
        None => {
            let default = option(parser, "smallmatrix-align")
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or("c".into());
            parser.get_brackets_or(&name, &default)?.to_string()
        }
    };
    let align = column_align(&name, &align)?;
    let (open, close) = (
        delim(parser, arg_str(args, 0)),
        delim(parser, arg_str(args, 1)),
    );
    let layout =
        crate::tex::base::items::Layout::Ams(crate::tex::base::items::AmsArray::MtSmallMatrix {
            align,
            open,
            close,
        });
    Ok(crate::tex::types::ParseResult::Item(array_after(
        parser, begin, layout, None, None,
    )?))
}

/// `Cases`: mathtools' starred cases (`cases*`, `dcases*`, ...), whose
/// second column is text.
pub(crate) fn cases(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    args: &[Arg],
) -> PResult {
    let display = arg_str(args, 2) == Some("D");
    let (open, close) = (
        delim(parser, arg_str(args, 0)),
        delim(parser, arg_str(args, 1)),
    );
    let name = begin.get_name();
    let layout = crate::tex::base::items::Layout::Ams(crate::tex::base::items::AmsArray::MtCases {
        display,
    });
    let mut array = array_after(parser, begin, layout, open, close)?;
    array.base_mut().set_property("casesEnv", name);
    Ok(crate::tex::types::ParseResult::Item(array))
}

/// A mathtools length option, if set.
fn length_option(parser: &TexParser<'_>, key: &str) -> Option<Length> {
    option(parser, key)
        .and_then(|v| v.as_str().map(String::from))
        .filter(|v| !v.trim().is_empty())
        .and_then(|v| unit_util::length(&v))
}

/// `MtMultlined`: `\begin{multlined}[pos][width]`.
pub(crate) fn mt_multlined(
    parser: &mut TexParser<'_>,
    begin: Box<dyn StackItem>,
    _: &[Arg],
) -> PResult {
    let name = format!("\\begin{{{}}}", begin.get_name());
    let mut pos = option(parser, "multlined-pos")
        .and_then(|v| v.as_str().map(String::from))
        .filter(|p| !p.is_empty())
        .unwrap_or("c".into());
    let mut width = option(parser, "multlined-width")
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default();
    // As mathtools.sty: `[pos][width]`, each if given (MathJax's takes the
    // default position for a `[pos]` given, and drops the set width).
    if !parser.next_is_space() && parser.peek_char() == Some('[') {
        let arg = parser.get_brackets_or(&name, &pos)?.to_string();
        if re!("^[ctb]$").test(&arg) {
            pos = arg;
            if !parser.next_is_space() && parser.peek_char() == Some('[') {
                width = parser.get_brackets_or(&name, "")?.to_string();
            }
        } else {
            width = arg;
        }
        if !width.is_empty() && unit_util::match_dimen(&width, false).is_none() {
            return Err(TexError::new(
                "BadWidth",
                "Width for %1 must be a dimension",
                &[&name],
            ));
        }
    }
    let gap = length_option(parser, "multlined-gap").unwrap_or(Length::absolute(1.0));
    let gaps = (
        length_option(parser, "firstline-afterskip").unwrap_or(gap),
        length_option(parser, "lastline-preskip").unwrap_or(gap),
    );
    let width = if width.trim().is_empty() {
        None
    } else {
        unit_util::length(&width)
    };
    let layout =
        crate::tex::base::items::Layout::Ams(crate::tex::base::items::AmsArray::Multlined {
            width,
            gaps,
        });
    parser.push(begin)?;
    let mut item = Box::new(crate::tex::base::items::EqnArrayItem::default());
    item.1 = "multlined";
    item.0.base_mut().env = Some(crate::tex::stack_item::new_env());
    item.0.layout = layout;
    crate::tex::base::methods::set_array_align(item.as_mut(), Some(&pos));
    Ok(crate::tex::types::ParseResult::Item(item))
}

/// `HandleShove`: mathtools' `\shoveleft[dimen]{math}` and
/// `\shoveright`, in `multline` and `multlined`.
pub(crate) async fn handle_shove(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let shove = arg_str(args, 0).unwrap_or("left").to_string();
    let top = parser.stack.top_mut(1).expect("a start item");
    if !top.is_kind("multline") && !top.is_kind("multlined") {
        return Err(TexError::new(
            "CommandInMultlined",
            "%1 can only appear within the multline or multlined environments",
            &[name],
        ));
    }
    if top.size() > 0 {
        return Err(TexError::new(
            "CommandAtTheBeginingOfLine",
            "%1 must come at the beginning of the line",
            &[name],
        ));
    }
    top.base_mut().set_property("shove", shove.clone());
    let shift = parser.get_brackets(name, false)?;
    let mml = parser.parse_arg(name).await?;
    match shift.and_then(|s| unit_util::length(&s)) {
        Some(shift) => {
            let mut nodes = mml.into_nodes();
            if shove == "left" {
                nodes.insert(0, Node::Kern(shift, Span::NONE));
            } else {
                nodes.push(Node::Kern(shift, Span::NONE));
            }
            parser.push_node(Node::Row(nodes, Span::NONE))?;
        }
        None => parser.push_mml(mml)?,
    }
    DONE
}

/// `SetOptions`: `\mathtoolsset{key=value,...}`: mathtools' options from
/// here on (and in the formulas after).
pub(crate) fn set_options(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    if !flag(parser, "allow-mathtoolsset") {
        return Err(TexError::new(
            "ForbiddenMathtoolsSet",
            "%1 is disabled",
            &[name],
        ));
    }
    let text = parser.get_arg(name)?.to_string();
    let mut set = Vec::new();
    for (key, value) in crate::tex::enclose_util::keyval(&text)? {
        if matches!(
            key.as_str(),
            "pairedDelimiters" | "tagforms" | "allow-mathtoolsset"
        ) {
            return Err(TexError::new(
                "InvalidOption",
                "Invalid option: %1",
                &[&key],
            ));
        }
        mt_option_check(&key, &value).map_err(|e| TexError::new("InvalidOption", &e, &[]))?;
        let value = value.trim().to_string();
        let value = match value.as_str() {
            "true" => OptValue::Bool(true),
            "false" => OptValue::Bool(false),
            _ => OptValue::from(value),
        };
        set.push((key, value));
    }
    {
        let mut options = parser.configuration.options_mut();
        if let Some(OptValue::Map(mt)) = options.get_mut("mathtools") {
            let mt = std::sync::Arc::make_mut(mt);
            for (key, value) in set {
                mt.insert(key.into(), value);
            }
        }
    }
    null(parser)
}

/// `MathtoolsUtil.getScript`: a part of `\prescript`, `format{part}` with
/// mathtools' `prescript-pos-format` (in a group, as mathtools measures it
/// in a box); `None` if empty.
async fn prescript_part(
    parser: &mut TexParser<'_>,
    name: &str,
    pos: &str,
) -> Result<Node, TexError> {
    let format = option(parser, &format!("prescript-{pos}-format"))
        .and_then(|v| v.as_str().map(String::from))
        .filter(|f| !f.is_empty());
    let Some(format) = format else {
        return math_field(parser, name).await;
    };
    let part = parser.get_arg(name)?;
    let at = parser.call_span();
    let mml = parser
        .sub_parse(Source::synthetic(&format!("{{{format}{{{part}}}}}"), at))
        .await?;
    Ok(mml.map_or(Node::Row(Vec::new(), Span::NONE), Mml::into_node))
}

/// `Prescript`: `\prescript{sup}{sub}{arg}`: mathtools' `{}^{sup}_{sub}`
/// before `arg`, as its macro expands: `\mathop{}`, the scripts, the
/// argument.
pub(crate) async fn prescript(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let sup = prescript_part(parser, name, "sup").await?;
    let sub = prescript_part(parser, name, "sub").await?;
    let arg = prescript_part(parser, name, "arg").await?;
    parser.push_node(Node::Operator {
        op: Operator::Body(Box::new(Node::Row(Vec::new(), Span::NONE))),
        limits: Limits::Never,
        span: Span::NONE,
    })?;
    parser.push_node(Node::PreScripts(Box::new([sup, sub]), Span::NONE))?;
    parser.push_node(arg)?;
    DONE
}

/// `\adjustlimits{op}_{limit}{op}_{limit}`: as mathtools.sty, the two
/// operators' lower limits on one baseline, which the deeper operator
/// decides at layout (`\adjustlimits` compares the operators' depths).
/// (MathJax's is a template of `\vphantom`s that does not compare them.)
pub(crate) async fn adjust_limits(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let mismatch = || {
        TexError::new(
            "MismatchUseDef",
            "Use of %1 doesn't match its definition",
            &[name],
        )
    };
    let sub = async |parser: &mut TexParser<'_>| -> Result<Node, TexError> {
        if parser.get_next() != Some('_') {
            return Err(mismatch());
        }
        parser.i += 1;
        Ok(parser.parse_arg(name).await?.into_node())
    };
    let op1 = parser.parse_arg(name).await?.into_node();
    let lim1 = sub(parser).await?;
    let op2 = parser.parse_arg(name).await?.into_node();
    let lim2 = sub(parser).await?;
    parser.push_node(Node::AdjustLimits(
        std::rc::Rc::new(crate::ast::AdjustedLimits {
            parts: [op1, lim1, op2, lim2],
            sup: None,
            limits: Limits::Always,
        }),
        Span::NONE,
    ))?;
    DONE
}

/// An arrow of [`mt_arrow_spec`]: the arrow, `\ext@arrow`'s spaces over
/// and under it, the arrow whose natural width it has at least (the long
/// ones, `\arrowfill@` of `\longrightarrow`), and the `\ ` before and
/// after the labels (`\xLeftarrow`'s `{\ #1}{\ #2}`).
type MtArrowSpec = (char, [u16; 4], [u16; 4], Option<char>, (bool, bool));

/// mathtools.sty's extensible arrows that MathJax sets otherwise, by name
/// ([`MtArrowSpec`]). The harpoons are two arrows with a label each, over
/// the upper with its spaces, under the lower with its.
fn mt_arrow_spec(name: &str) -> Option<MtArrowSpec> {
    const A0359: [u16; 4] = [0, 3, 5, 9];
    const A3095: [u16; 4] = [3, 0, 9, 5];
    const A0055: [u16; 4] = [0, 0, 5, 5];
    Some(match name {
        "xLeftarrow" => ('⇐', A0055, A0055, None, (true, false)),
        "xRightarrow" => ('⇒', A0055, A0055, None, (false, true)),
        "xLeftrightarrow" => ('⇔', A0055, A0055, None, (true, true)),
        "xleftrightharpoons" => ('⇋', A3095, A0359, None, (false, false)),
        "xrightleftharpoons" => ('⇌', A0359, A3095, None, (false, false)),
        "xlongrightarrow" => ('→', A0359, A0359, Some('⟶'), (false, false)),
        "xlongleftarrow" => ('←', A3095, A3095, Some('⟵'), (false, false)),
        "xLongrightarrow" => ('⇒', A0359, A0359, Some('⟹'), (false, true)),
        "xLongleftarrow" => ('⇐', A3095, A3095, Some('⟸'), (true, false)),
        _ => return None,
    })
}

/// mathtools.sty's arrows of [`mt_arrow_spec`]: `\name[under]{over}`.
pub(crate) async fn mt_arrow(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let (ch, kerns, under_kerns, natural, pad) =
        mt_arrow_spec(&name[1..]).expect("a mathtools arrow");
    let at = parser.call_span();
    let under = match parser.get_brackets(name, false)? {
        Some(text) => Some(Node::Row(
            parser
                .sub_parse(text)
                .await?
                .map_or(Vec::new(), Mml::into_nodes),
            Span::NONE,
        )),
        None => None,
    };
    let over = math_field(parser, name).await?;
    let over = (!matches!(&over, Node::Row(items, _) if items.is_empty())).then_some(over);
    // mathtools' `{\ #1}`: the label is never empty then.
    let padded = async |label: Option<Node>| -> Result<Option<std::rc::Rc<Node>>, TexError> {
        if !pad.0 && !pad.1 {
            return Ok(label.map(std::rc::Rc::new));
        }
        let space = async || -> Result<Vec<Node>, TexError> {
            Ok(parser
                .sub_parse(Source::synthetic("\\ ", at))
                .await?
                .map_or(Vec::new(), Mml::into_nodes))
        };
        let mut items = Vec::new();
        if pad.0 {
            items.extend(space().await?);
        }
        items.extend(label);
        if pad.1 {
            items.extend(space().await?);
        }
        Ok(Some(std::rc::Rc::new(Node::Row(items, Span::NONE))))
    };
    let (over, under) = (padded(over).await?, padded(under).await?);
    parser.push_node(Node::XArrow {
        ch,
        over,
        under,
        kerns,
        under_kerns,
        natural: natural.map(crate::ast::ArrowWidth::Glyph),
        span: Span::NONE,
    })?;
    DONE
}

/// `MacroWithTemplate`: newcommand's.
pub(crate) use crate::tex::newcommand::methods::macro_with_template;

/// `MathtoolsUtil.checkAlignment`: the equation array the command is in
/// (its cell, not a group in one). As in TeX, a style switch before it in
/// the cell (`\scriptstyle`) is not a group (MathJax's style item is in
/// the way).
fn check_alignment<'p>(
    parser: &'p mut TexParser<'_>,
    name: &str,
) -> Result<&'p mut crate::tex::base::items::ArrayItem, TexError> {
    let error = || {
        TexError::new(
            "NotInAlignment",
            "%1 can only be used in aligment environments",
            &[name],
        )
    };
    let mut n = 1;
    while parser.stack.top(n).is_some_and(|t| t.is_kind("style")) {
        n += 1;
    }
    let top = parser
        .stack
        .top_mut(n)
        .filter(|t| t.is_kind("eqnarray"))
        .ok_or_else(error)?;
    crate::tex::base::items::as_array_mut(top.as_mut()).ok_or_else(error)
}

/// The font size here: the size of the innermost item that sets one (an
/// array's cells start with an environment of their own, without the size
/// it is set at, as in MathJax).
fn size(parser: &TexParser<'_>) -> f32 {
    if let Some(size) = parser.stack.env_get("size") {
        return size.as_num().unwrap_or(1.0) as f32;
    }
    let mut n = 1;
    while let Some(item) = parser.stack.top(n) {
        if let Some(size) = item
            .base()
            .env
            .as_ref()
            .and_then(|e| e.borrow().get("size").cloned())
        {
            return size.as_num().unwrap_or(1.0) as f32;
        }
        n += 1;
    }
    1.0
}

/// mathtools' length option `key` in em of the size here (an absolute one
/// is the same at any size), `default` if unset or not a length.
fn font_relative_option(parser: &TexParser<'_>, key: &str, default: f32) -> f32 {
    match length_option(parser, key) {
        Some(l) if l.unit == crate::ast::LengthUnit::Absolute => l.em / size(parser),
        Some(l) => l.em,
        None => default,
    }
}

/// Splits `arg` at its first two `&`s outside braces: what is before the
/// first and between it and the second (`GetUpTo(name, '&')` twice).
fn split_at_tabs(arg: &Source) -> (Source, Source) {
    let text = arg.as_str();
    let mut tabs = Vec::new();
    let mut depth = 0usize;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '&' if depth == 0 => tabs.push(i),
            _ => {}
        }
    }
    match tabs[..] {
        [] => (
            arg.clone(),
            Source::synthetic("", arg.byte_span(text.len())),
        ),
        [a] => (arg.slice(0..a), arg.slice_from(a + 1)),
        [a, b, ..] => (arg.slice(0..a), arg.slice(a + 1..b)),
    }
}

/// Appends `text` to `out` as tokens: a space between a control word
/// ending `out` and a letter starting `text`, which would otherwise
/// lengthen it.
fn push_joined(out: &mut Source, text: &Source) {
    if ends_with_control_word(out) && text.as_str().starts_with(|c: char| c.is_ascii_alphabetic()) {
        let at = out.byte_span(out.as_str().len().saturating_sub(1));
        out.push_str_at(" ", at);
    }
    out.push(text);
}

/// Whether `s` ends with a control word (letters after an odd number of
/// backslashes).
fn ends_with_control_word(s: &str) -> bool {
    let letters = s.len() - s.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len();
    let before = &s[..s.len() - letters];
    letters > 0 && (before.len() - before.trim_end_matches('\\').len()) % 2 == 1
}

/// Puts `tex` in front of the rest of the parser's string as
/// [`push_joined`] would join them.
fn splice_joined(parser: &mut TexParser<'_>, mut tex: Source) {
    let rest = &parser.string()[parser.i.min(parser.string().len())..];
    if ends_with_control_word(&tex) && rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
        let at = tex.byte_span(tex.len().saturating_sub(1));
        tex.push_str_at(" ", at);
    }
    parser.splice(tex);
}

/// Appends `text`, produced at `at`, to `out` as tokens.
fn push_str_joined(out: &mut Source, text: &str, at: Span) {
    push_joined(out, &Source::synthetic(text, at));
}

/// `Aboxed`: `\Aboxed{left & right}`, and a command `\MakeAboxedCommand`
/// made (`[box, star]`). As mathtools.sty's `\@Aboxed`: the boxed equation
/// over both cells, `left` in the left one as wide as it is with the box's
/// space before it, the rest in the right one, the box hanging back from
/// the end of the right cell over both. `\Aboxed`'s space is `\fboxsep`
/// and `\fboxrule` (3.4pt), a made command's half the width of an empty
/// box, and its box `box{$\displaystyle left right$}`, or MathJax's
/// `box{left{}right}` starred (a box of math). `left` is set twice,
/// measured (its labels and tags counting) and in the box, and `right`
/// once, in the box: its `\phantom` only lays it out, after `left`, as in
/// the box. (MathJax sets `\rlap{\box{left{}right}}\kern.267em
/// \phantom{left}&\phantom{{}right}\kern.267em`, the parts twice, after an
/// empty cell if in a right one.)
pub(crate) fn aboxed(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    check_alignment(parser, name)?;
    let made = arg_str(args, 0).map(|b| (format!("\\{b}"), args.get(1).is_some_and(Arg::truthy)));
    let arg = parser.get_arg(name)?;
    let (left, right) = split_at_tabs(&arg);
    let at = parser.call_span();
    let mut tex = Source::synthetic("", at);
    let space = match &made {
        Some((boxer, _)) => format!("\\MTAboxedhalf{{{boxer}{{}}}}"),
        None => "\\kern3.4pt".to_string(),
    };
    push_str_joined(&mut tex, &space, at);
    push_str_joined(&mut tex, "\\MTAboxedphantom*{", at);
    tex.push(&left);
    push_str_joined(&mut tex, "{}}&\\MTAboxedphantom[{", at);
    tex.push(&left);
    push_str_joined(&mut tex, "}]{{}", at);
    tex.push(&right);
    push_str_joined(&mut tex, "}", at);
    push_str_joined(&mut tex, &space, at);
    match &made {
        None => {
            push_str_joined(&mut tex, "\\mathllap{\\boxed{", at);
            push_joined(&mut tex, &left);
            push_joined(&mut tex, &right);
            push_str_joined(&mut tex, "}}", at);
        }
        Some((boxer, math)) => {
            push_str_joined(&mut tex, &format!("\\mathllap{{{boxer}{{"), at);
            if *math {
                push_joined(&mut tex, &left);
                push_str_joined(&mut tex, "{}", at);
                push_joined(&mut tex, &right);
            } else {
                push_str_joined(&mut tex, "$\\displaystyle ", at);
                push_joined(&mut tex, &left);
                push_joined(&mut tex, &right);
                push_str_joined(&mut tex, "$", at);
            }
            push_str_joined(&mut tex, "}}", at);
        }
    }
    splice_joined(parser, tex);
    DONE
}

/// `\MTAboxedphantom*[before]{body}`: the `\phantom` of `body` in display
/// style (as `\@Aboxed` measures `$\displaystyle#1{}$`), parsed after
/// `before`, which is parsed with it but not kept; its labels and tags
/// count only starred (as when TeX measures material in a box).
pub(crate) async fn aboxed_phantom(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let counts = parser.get_star();
    let before = parser.get_brackets(name, false)?;
    let body = parser.get_arg(name)?;
    let at = parser.call_span();
    let mut tex = Source::synthetic("", at);
    if let Some(before) = before {
        // In braces, which keep a `]` in it from ending the argument.
        let b = before.as_str();
        let before = match (b.find('{'), b.rfind('}')) {
            (Some(i), Some(j))
                if b[..i].trim().is_empty() && b[j + 1..].trim().is_empty() && i < j =>
            {
                before.slice(i + 1..j)
            }
            _ => before,
        };
        tex.push(&before);
        push_str_joined(&mut tex, "\\MTAboxedcut ", at);
    }
    tex.push(&body);
    // Measured in a group: what it defines is undone after it.
    let definitions = parser.configuration.handlers().save();
    let saved = (!counts).then(|| parser.configuration.tags().state().clone());
    let parsed = parser.sub_parse(tex);
    if let Some(saved) = saved {
        *parser.configuration.tags().state() = saved;
    }
    definitions.restore();
    let mut items = vec![Node::StyleSwitch(Style::Display, Span::NONE)];
    items.extend(parsed.await?.map_or(Vec::new(), Mml::into_nodes));
    parser.push_node(Node::Phantom {
        body: Box::new(Node::Row(items, Span::NONE)),
        h: true,
        v: true,
        span: Span::NONE,
    })?;
    DONE
}

/// `\MTAboxedcut`: drops what is parsed before it in its list (the part
/// of `\MTAboxedphantom` parsed only for what it defines).
pub(crate) fn aboxed_cut(parser: &mut TexParser<'_>, _: &str, _: &[Arg]) -> PResult {
    if let Some(top) = parser.stack.top_mut(1) {
        top.base_mut().take_nodes();
    }
    DONE
}

/// `\MTAboxedhalf{box}`: half the width of `box`, which is not shown
/// (TeX's `\settowidth\@tempdimc{#2{}}` and `\kern0.5\@tempdimc`).
pub(crate) async fn aboxed_half(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let body = math_field(parser, name).await?;
    parser.push_node(Node::HalfPhantom(Box::new(body), Span::NONE))?;
    DONE
}

/// `MakeAboxedCommand`: `\MakeAboxedCommand*\cs\box`, `\cs` as `\Aboxed`
/// with `\box`.
pub(crate) fn make_aboxed_command(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let star = parser.get_star();
    let cs = crate::tex::newcommand::util::get_cs_name(parser, name)?;
    let boxer = crate::tex::newcommand::util::get_cs_name(parser, &format!("{name}\\{cs}"))?;
    if parser.contains(HandlerType::Macro, &cs) {
        return Err(TexError::new(
            "AlreadyDefined",
            "%1 is already defined",
            &[&format!("\\{cs}")],
        ));
    }
    crate::tex::newcommand::util::add_macro(
        parser,
        &cs,
        aboxed,
        vec![boxer.into(), Arg::Bool(star)],
    )?;
    null(parser)
}

/// `ArrowBetweenLines`: `\ArrowBetweenLines*[symbol]` (`\Updownarrow`), on
/// a row of its own: as mathtools.sty, the symbol and a `\quad` in the
/// first column (after a `\quad` in the third, starred), the row not
/// numbered and `\lineskip` closer to the rows around. (MathJax numbers
/// the row and keeps the spaces.)
pub(crate) fn arrow_between_lines(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let size = size(parser);
    let top = check_alignment(parser, name)?;
    if top.base().size() > 0 || !top.row.is_empty() {
        return Err(TexError::new(
            "BetweenLines",
            "%1 must be on a row by itself",
            &[name],
        ));
    }
    let jot = top.jot.unwrap_or(crate::tex::arrays::JOT);
    let lineskip = crate::ast::Interline::openup(jot).lineskip;
    top.row_adjust = (-lineskip, -lineskip, size);
    let star = parser.get_star();
    let symbol = parser.get_brackets_or(name, "\\Updownarrow")?;
    let at = parser.call_span();
    let mut tex = Source::synthetic("", at);
    if star {
        push_str_joined(&mut tex, "\\notag&&\\quad", at);
        push_joined(&mut tex, &symbol);
    } else {
        push_joined(&mut tex, &symbol);
        push_str_joined(&mut tex, "\\quad\\notag", at);
    }
    push_str_joined(&mut tex, "\\cr", at);
    splice_joined(parser, tex);
    DONE
}

/// `ShortVDotsWithin`: `\shortvdotswithin*{symbol}`: `\MTFlushSpaceAbove`,
/// `&\vdotswithin{symbol}` (`\vdotswithin{symbol}&` starred), then
/// `\MTFlushSpaceBelow`; outside an alignment, `\vdotswithin` alone.
pub(crate) fn short_v_dots_within(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let in_table = parser
        .stack
        .top(1)
        .and_then(|t| {
            t.as_any()
                .downcast_ref::<crate::tex::base::items::EqnArrayItem>()
        })
        .is_some()
        || parser
            .stack
            .top(1)
            .and_then(|t| {
                t.as_any()
                    .downcast_ref::<crate::tex::base::items::ArrayItem>()
            })
            .is_some();
    let star = parser.get_star();
    let symbol = parser.get_arg(name)?;
    let at = parser.call_span();
    let mut tex = Source::synthetic("", at);
    if in_table {
        push_str_joined(
            &mut tex,
            if star {
                "\\MTFlushSpaceAbove"
            } else {
                "\\MTFlushSpaceAbove&"
            },
            at,
        );
    }
    push_str_joined(&mut tex, "\\vdotswithin{", at);
    tex.push(&symbol);
    push_str_joined(&mut tex, "}", at);
    if in_table {
        push_str_joined(
            &mut tex,
            if star {
                "&\\MTFlushSpaceBelow"
            } else {
                "\\MTFlushSpaceBelow"
            },
            at,
        );
    }
    splice_joined(parser, tex);
    DONE
}

/// `FlushSpaceAbove`: the space above the row less `shortvdotsadjustabove`
/// (.2em), and, as mathtools.sty, the row not numbered.
pub(crate) fn flush_space_above(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let adjust = font_relative_option(parser, "shortvdotsadjustabove", 0.2);
    let size = size(parser);
    let top = check_alignment(parser, name)?;
    top.row_adjust.0 = -adjust;
    top.row_adjust.2 = size;
    parser.configuration.tags().notag();
    DONE
}

/// `FlushSpaceBelow`: the end of the row, the space below it less
/// `shortvdotsadjustbelow` (.2em).
pub(crate) fn flush_space_below(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let adjust = font_relative_option(parser, "shortvdotsadjustbelow", 0.2);
    let size = size(parser);
    let top = check_alignment(parser, name)?;
    top.row_adjust.1 = -adjust;
    top.row_adjust.2 = size;
    let at = parser.call_span();
    let tex = Source::synthetic("\\cr", at);
    splice_joined(parser, tex);
    DONE
}

/// mathtools' colon relations: the source of each, pieces of relations
/// with negative kerns between; with `legacycolonsymbols`, \coloneq,
/// \Coloneq, \eqcolon and \Eqcolon are its older ones, with a dash.
fn mt_colon(name: &str, legacy: bool) -> Option<&'static str> {
    const DBL: &str = r"\vcentcolon\mathrel{\mkern-.9mu}\vcentcolon";
    if legacy {
        let older = match name {
            "coloneq" => "colondash",
            "Coloneq" => "Colondash",
            "eqcolon" => "dashcolon",
            "Eqcolon" => "Dashcolon",
            _ => name,
        };
        return mt_colon(older, false);
    }
    Some(match name {
        "dblcolon" => DBL,
        "coloneqq" | "coloneq" => r"\vcentcolon\mathrel{\mkern-1.2mu}=",
        "Coloneqq" | "Coloneq" => r"\dblcolon\mathrel{\mkern-1.2mu}=",
        "eqqcolon" | "eqcolon" => r"=\mathrel{\mkern-1.2mu}\vcentcolon",
        "Eqqcolon" | "Eqcolon" => r"=\mathrel{\mkern-1.2mu}\dblcolon",
        "colonapprox" => r"\vcentcolon\mathrel{\mkern-1.2mu}\approx",
        "Colonapprox" => r"\dblcolon\mathrel{\mkern-1.2mu}\approx",
        "colonsim" => r"\vcentcolon\mathrel{\mkern-1.2mu}\sim",
        "Colonsim" => r"\dblcolon\mathrel{\mkern-1.2mu}\sim",
        "approxcolon" => r"\approx\mathrel{\mkern-1.2mu}\vcentcolon",
        "Approxcolon" => r"\approx\mathrel{\mkern-1.2mu}\dblcolon",
        "simcolon" => r"\sim\mathrel{\mkern-1.2mu}\vcentcolon",
        "Simcolon" => r"\sim\mathrel{\mkern-1.2mu}\dblcolon",
        "colondash" => r"\vcentcolon\mathrel{\mkern-1.2mu}\mathrel{-}",
        "Colondash" => r"\dblcolon\mathrel{\mkern-1.2mu}\mathrel{-}",
        "dashcolon" => r"\mathrel{-}\mathrel{\mkern-1.2mu}\vcentcolon",
        "Dashcolon" => r"\mathrel{-}\mathrel{\mkern-1.2mu}\dblcolon",
        _ => return None,
    })
}

/// MathJax's characters for mathtools' colon relations, with its
/// `use-unicode` (and `legacycolonsymbols`, `legacy`), where it has one.
fn mt_colon_char(name: &str, legacy: bool) -> Option<char> {
    Some(match (name, legacy) {
        ("coloneqq", _) | ("coloneq", false) => '\u{2254}',
        // (MathJax gives \Coloneq U+2A7A, a greater-than with a circle in
        // it; it is \Coloneqq, `::=`, as mathtools defines it.)
        ("Coloneqq", _) | ("Coloneq", false) => '\u{2A74}',
        ("eqqcolon", _) | ("eqcolon", false) => '\u{2255}',
        ("dblcolon", _) => '\u{2237}',
        ("dashcolon", _) | ("eqcolon", true) => '\u{2239}',
        _ => return None,
    })
}

/// mathtools' `\splitfrac` and `\splitdfrac` (`name`) of the rows `num`
/// and `den`: a fraction with no rule, its numerator to the left and its
/// denominator to the right.
#[inline(never)]
fn split_frac_node(name: &str, num: Vec<Node>, den: Vec<Node>) -> Node {
    Node::GenFrac(
        Box::new(GenFrac {
            num: Node::Row(num, Span::NONE),
            den: Node::Row(den, Span::NONE),
            thickness: Some(0.0),
            style: Some(if name == "splitfrac" {
                Style::Text
            } else {
                Style::Display
            }),
            open: None,
            close: None,
            num_align: ColumnAlign::Left,
            den_align: ColumnAlign::Right,
            size: None,
            color: None,
        }),
        Span::NONE,
    )
}

/// mathtools' `\vdotswithin`: `vdots` centered in a box as wide as the
/// row `width`.
#[inline(never)]
fn vdots_within(width: Vec<Node>, vdots: Node) -> Node {
    let width = Node::Phantom {
        body: Box::new(Node::Row(width, Span::NONE)),
        h: true,
        v: false,
        span: Span::NONE,
    };
    Node::Row(
        vec![Node::CenterOver {
            base: Box::new(width),
            over: Box::new(vdots),
            class: AtomClass::Ord,
            span: Span::NONE,
        }],
        Span::NONE,
    )
}

/// The keys of MathJax's mathtools options `\mathtoolsset` sets (its
/// `pairedDelimiters`, `tagforms` and `allow-mathtoolsset` are the host's),
/// with what their values must be.
const MT_OPTIONS: [(&str, MtValue); 17] = [
    ("multlined-gap", MtValue::Dimen),
    ("multlined-pos", MtValue::OneOf("tcb")),
    ("multlined-width", MtValue::Dimen),
    ("firstline-afterskip", MtValue::Dimen),
    ("lastline-preskip", MtValue::Dimen),
    ("smallmatrix-align", MtValue::OneOf("lcr")),
    ("shortvdotsadjustabove", MtValue::Dimen),
    ("shortvdotsadjustbelow", MtValue::Dimen),
    ("centercolon", MtValue::Boolean),
    ("centercolon-offset", MtValue::Dimen),
    ("thincolon-dx", MtValue::Dimen),
    ("thincolon-dw", MtValue::Dimen),
    ("use-unicode", MtValue::Boolean),
    ("legacycolonsymbols", MtValue::Boolean),
    ("prescript-sub-format", MtValue::Text),
    ("prescript-sup-format", MtValue::Text),
    ("prescript-arg-format", MtValue::Text),
];

/// What a mathtools option's value may be: a dimension (or nothing, for
/// the default), one of some letters, `true` or `false`, or any text (a
/// command).
#[derive(Debug, Clone, Copy)]
enum MtValue {
    Dimen,
    OneOf(&'static str),
    Boolean,
    Text,
}

/// Whether `key` is one of the mathtools options `\mathtoolsset` sets.
pub(crate) fn is_mt_option(key: &str) -> bool {
    MT_OPTIONS.iter().any(|(k, _)| *k == key)
}

/// Whether `value` is one mathtools option `key` may have: MathJax's error
/// if not, as its `keyvalOptions` gives.
pub(crate) fn mt_option_check(key: &str, value: &str) -> Result<(), String> {
    let Some(&(_, kind)) = MT_OPTIONS.iter().find(|(k, _)| *k == key) else {
        return Err(format!("Invalid option: {key}"));
    };
    let valid = match kind {
        MtValue::Dimen => value.trim().is_empty() || unit_util::length(value.trim()).is_some(),
        // Empty (`{}`) too, which MathJax's string option takes; it is
        // the default then.
        MtValue::OneOf(letters) => {
            value.trim().is_empty() || (value.trim().len() == 1 && letters.contains(value.trim()))
        }
        MtValue::Boolean => value == "true" || value == "false",
        MtValue::Text => true,
    };
    if valid {
        Ok(())
    } else {
        Err(format!("Value for key '{key}' is not of the expected type"))
    }
}
