//! MathJax's `mathtools/MathtoolsMethods.ts`.

use crate::ast::{AtomClass, ColumnAlign, GenFrac, LapSide, Length, Limits, Node, Operator, Style};
use crate::tex::base::methods::math_field;
use crate::tex::node_factory::Mml;
use crate::tex::options::OptValue;
use crate::tex::parse_util;
use crate::tex::source::Source;
use crate::tex::stack_item::StackItem;
use crate::tex::tex_error::TexError;
use crate::tex::tex_parser::TexParser;
use crate::tex::types::{Arg, DONE, HandlerType, PResult};
use crate::tex::unit_util;

/// mathtools' option `key`.
pub fn option(parser: &TexParser<'_>, key: &str) -> Option<OptValue> {
    parser.options().get("mathtools")?.as_map()?.get(key).cloned()
}

/// Whether mathtools' option `key` is set.
fn flag(parser: &TexParser<'_>, key: &str) -> bool {
    option(parser, key).is_some_and(|v| v.truthy())
}

/// Replaces the rest of the string with `text` and it (a macro's
/// expansion).
fn expand(parser: &mut TexParser<'_>, text: &str) -> PResult {
    let at = parser.origin();
    let rest = parser.rest();
    let spliced = parse_util::add_args(parser, &Source::synthetic(text, at), &rest)?;
    parser.splice(spliced);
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
pub fn paired_delimiters(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let open = arg_str(args, 0).unwrap_or("").to_string();
    let close = arg_str(args, 1).unwrap_or("").to_string();
    let body = arg_str(args, 2).unwrap_or("#1").to_string();
    let n = args.get(3).map_or(Some(1.0), Arg::as_num).unwrap_or(0.0) as usize;
    let pre = arg_str(args, 4).unwrap_or("").to_string();
    let post = arg_str(args, 5).unwrap_or("").to_string();
    let star = parser.get_star();
    let size = if star { None } else { parser.get_brackets(name, false)?.map(|s| s.to_string()) };
    let at = parser.origin();
    let (mut pre, mut body, mut post) = (Source::synthetic(&pre, at), Source::synthetic(&body, at), Source::synthetic(&post, at));
    if n > 0 {
        let mut values = Vec::new();
        for _ in 0..n {
            values.push(parser.get_arg(name)?);
        }
        pre = parse_util::substitute_args(parser, &values, &pre)?;
        body = parse_util::substitute_args(parser, &values, &body)?;
        post = parse_util::substitute_args(parser, &values, &post)?;
    }
    let delim = if star { "\\middle".to_string() } else { size.clone().unwrap_or_default() };
    let body = body.replace("\\delimsize", &delim);
    let text = if star {
        format!("{pre}\\mathopen{{}}\\mathclose{{\\left{open}{body}\\right{close}}}{post}")
    } else if let Some(size) = size.filter(|s| !s.trim().is_empty()) {
        format!("{pre}\\mathopen{{{size}l{open}}}{body}\\mathclose{{{size}r{close}}}{post}")
    } else {
        format!("{pre}\\mathopen{{{open}}}{body}\\mathclose{{{close}}}{post}")
    };
    expand(parser, &text)
}

/// `MathtoolsUtil.addPairedDelims`.
fn add_paired_delims(parser: &mut TexParser<'_>, cs: &str, args: Vec<Arg>) -> Result<(), TexError> {
    if parser.contains(HandlerType::Macro, cs) {
        return Err(TexError::new("CommadExists", "Command %1 already defined", &[&format!("\\{cs}")]));
    }
    crate::tex::newcommand::util::add_macro(parser, cs, paired_delimiters, args)
}

fn null(parser: &mut TexParser<'_>) -> PResult {
    let item = parser.item_factory_create("null");
    parser.push(item)?;
    DONE
}

/// `DeclarePairedDelimiter`: `\DeclarePairedDelimiter{\cs}{open}{close}`.
pub fn declare_paired_delimiter(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = crate::tex::newcommand::util::get_cs_name_argument(parser, name)?;
    let open = parser.get_arg(name)?.to_string();
    let close = parser.get_arg(name)?.to_string();
    add_paired_delims(parser, &cs, vec![open.into(), close.into()])?;
    null(parser)
}

/// `DeclarePairedDelimiterX`: `\DeclarePairedDelimiterX{\cs}[n]{open}{close}{body}`.
pub fn declare_paired_delimiter_x(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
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
pub fn declare_paired_delimiter_xpp(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let cs = crate::tex::newcommand::util::get_cs_name_argument(parser, name)?;
    let n = crate::tex::newcommand::util::get_arg_count(parser, name)?;
    let pre = parser.get_arg(name)?.to_string();
    let open = parser.get_arg(name)?.to_string();
    let close = parser.get_arg(name)?.to_string();
    let post = parser.get_arg(name)?.to_string();
    let body = parser.get_arg(name)?.to_string();
    let n = n.map_or(Arg::Num(0.0), Arg::from);
    add_paired_delims(parser, &cs, vec![open.into(), close.into(), body.into(), n, pre.into(), post.into()])?;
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
pub fn math_lap(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let pos = arg_str(args, 0).unwrap_or("c");
    let cramped = args.get(1).is_some_and(Arg::truthy);
    let level = style_option(parser, name)?;
    let body = math_field(parser, name)?;
    let body = if cramped {
        Node::Cramped { level, body: Box::new(body) }
    } else {
        match level {
            Some(level) => Node::Row(vec![Node::StyleSwitch(level), body]),
            None => body,
        }
    };
    parser.push_node(Node::Lap { side: lap_side(pos), body: Box::new(body) })?;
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
pub fn cramped(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let level = style_option(parser, name)?;
    let body = math_field(parser, name)?;
    parser.push_node(Node::Cramped { level, body: Box::new(body) })?;
    DONE
}

/// `MtLap`: `\clap{text}`, `\textllap` and friends.
pub fn mt_lap(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let text = parser.get_arg(name)?;
    let body = parse_util::internal_math(parser, &text, None)?.unwrap_or(Node::Row(Vec::new()));
    parser.push_node(Node::Lap {
        side: lap_side(arg_str(args, 0).unwrap_or("c")),
        body: Box::new(body),
    })?;
    DONE
}

/// `MathMakeBox`: `\mathmakebox[width][pos]{math}`.
pub fn math_make_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let width = parser.get_brackets(name, false)?;
    let pos = parser.get_brackets(name, false)?;
    let body = math_field(parser, name)?;
    let node = match width {
        None => Node::Row(vec![body]),
        Some(w) => {
            let width = if w.trim().is_empty() { None } else { unit_util::length(&w) };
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
            }
        }
    };
    parser.push_node(node)?;
    DONE
}

/// `MathMBox`: `\mathmbox{math}`.
pub fn math_m_box(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let body = math_field(parser, name)?;
    parser.push_node(Node::Row(vec![body]))?;
    DONE
}

/// `SplitFrac`: `\splitfrac{num}{den}`, `\splitdfrac`.
pub fn split_frac(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let num = parser.get_arg(name)?;
    let den = parser.get_arg(name)?;
    let text = if name == "\\splitfrac" { "\\textstyle " } else { "" };
    let at = parser.origin();
    let parse = |p: &TexParser<'_>, s: String| -> Result<Vec<Node>, TexError> {
        Ok(p.sub_parse(Source::synthetic(&s, at))?.map_or(Vec::new(), Mml::into_nodes))
    };
    let num = parse(parser, format!("{text}{num}\\quad"))?;
    let den = parse(parser, format!("{text}\\quad\\mathstrut {den}"))?;
    parser.push_node(split_frac_node(&name[1..], num, den))?;
    DONE
}

/// `XMathStrut`: `\xmathstrut[down]{up}`.
pub fn x_math_strut(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let down = parser.get_brackets(name, false)?;
    let up = parser.get_arg(name)?;
    let number = |n: &str| -> Result<f32, TexError> {
        let n = n.trim();
        let digits = n.strip_prefix(['+', '-']).unwrap_or(n);
        let valid = !digits.is_empty()
            && digits != "."
            && digits.chars().filter(|c| *c == '.').count() <= 1
            && digits.chars().all(|c| c.is_ascii_digit() || c == '.');
        valid
            .then(|| n.parse().ok())
            .flatten()
            .ok_or_else(|| TexError::new("NotANumber", "Argument to %1 is not a number", &[name]))
    };
    let up = number(&up)?;
    let down = match down {
        Some(d) => number(&d)?,
        None => up,
    };
    parser.push_node(Node::XMathStrut { up, down })?;
    DONE
}

/// `UnderOverBracket`: `\overbracket[thickness][height]{math}`,
/// `\underbracket`.
pub fn under_over_bracket(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let mut length = |default: f32| -> Result<Length, TexError> {
        Ok(match parser.get_brackets(name, false)? {
            Some(d) if !d.trim().is_empty() => unit_util::length(&d).ok_or_else(|| {
                TexError::new("MissingDimOrUnits", "Missing dimension or its units for %1", &[name])
            })?,
            _ => Length::font(default),
        })
    };
    let thickness = length(0.12)?;
    let height = length(0.7 * 0.430_555)?;
    let body = math_field(parser, name)?;
    parser.push_node(Node::Operator {
        op: Operator::Body(Box::new(Node::Bracket {
            body: Box::new(body),
            over: name == "\\overbracket",
            thickness,
            height,
        })),
        limits: Limits::Always,
    })?;
    DONE
}

/// `NArrow`: `\nuparrow`, `\ndownarrow`: the arrow with a slash.
pub fn n_arrow(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let (arrow, dy) = if name == "\\nuparrow" { ("\\uparrow", ".06em") } else { ("\\downarrow", ".25em") };
    expand(
        parser,
        &format!(
            "\\mathrel{{\\centerOver{{{arrow}}}{{\\raise{dy}{{\\enclose{{updiagonalstrike}}[data-thickness=.05em,data-padding=0]{{\\Space{{.4em}}{{.2em}}{{0em}}}}}}}}}}"
        ),
    )
}

/// `VDotsWithin`: `\vdotswithin{symbol}`: `\vdots` centered in a box as
/// wide as the symbol.
pub fn v_dots_within(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let symbol = parser.get_arg(name)?;
    let at = parser.origin();
    let width = parser.sub_parse(Source::synthetic(&format!("{{}}{symbol}{{}}"), at))?.map_or(Vec::new(), Mml::into_nodes);
    let vdots = parser.sub_parse(Source::synthetic("\\vdots", at))?.map_or(Node::Row(Vec::new()), Mml::into_node);
    parser.push_node(vdots_within(width, vdots))?;
    DONE
}

/// `CenterColon`: `:` (when `centercolon` is set), `\vcentcolon`,
/// `\ordinarycolon`.
pub fn center_colon(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let center = args.first().is_some_and(Arg::truthy);
    let force = args.get(1).is_some_and(Arg::truthy);
    if center && (flag(parser, "centercolon") || force) {
        return expand(parser, "\\mathrel{\\mathop\\ordinarycolon}");
    }
    let _ = name;
    parser.push_node(Node::Symbol { ch: ':', class: AtomClass::Rel })?;
    DONE
}

/// `Relation`: mathtools' colon relations (`\coloneqq` and friends), as
/// mathtools.sty builds them; with `use-unicode`, the Unicode character
/// for them (where there is one).
pub fn relation(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let name = &name[1..];
    let legacy = flag(parser, "legacycolonsymbols");
    if flag(parser, "use-unicode")
        && let Some(ch) = mt_colon_char(name, legacy)
    {
        parser.push_node(Node::Symbol { ch, class: AtomClass::Rel })?;
        return DONE;
    }
    let source = mt_colon(name, legacy).unwrap_or(":");
    expand(parser, &format!("\\mathrel{{{source}}}"))
}

/// mathtools' tag forms (`MathtoolsTags`' `mtFormats` and `mtCurrent`),
/// which last from formula to formula.
#[derive(Default)]
pub struct TagForms {
    pub forms: std::collections::BTreeMap<String, crate::ast::TagForm>,
    pub current: Option<String>,
}

/// The tag form in effect: the current one, or amsmath's.
pub fn current_tag_form(options: &crate::tex::parse_options::ParseOptions) -> crate::ast::TagForm {
    options.package_data("mathtools-tagforms", TagForms::default, |t| {
        t.current.as_ref().and_then(|c| t.forms.get(c)).cloned().unwrap_or_default()
    })
}

/// Text in a tag form, as text in math.
fn form_text(parser: &TexParser<'_>, text: &str) -> Result<crate::ast::Text, TexError> {
    Ok(match parse_util::internal_math(parser, text, None)? {
        Some(Node::Text { text, .. }) => *text,
        _ => crate::ast::Text {
            source: text.to_string(),
            parts: Vec::new(),
        },
    })
}

/// `NewTagForm`: `\newtagform{name}[format]{left}{right}` (`renew` for
/// `\renewtagform`). The `default` form is amsmath's, which may be renewed
/// (as mathtools.sty has it).
pub fn new_tag_form(parser: &mut TexParser<'_>, name: &str, args: &[Arg]) -> PResult {
    let renew = args.first().is_some_and(Arg::truthy);
    let id = parser.get_arg(name)?.trim().to_string();
    if id.is_empty() {
        return Err(TexError::new("InvalidTagFormID", "Tag form name can't be empty", &[]));
    }
    let format = parser.get_brackets_or(name, "")?.trim().to_string();
    let left = parser.get_arg(name)?.to_string();
    let right = parser.get_arg(name)?.to_string();
    let exists = id == "default"
        || parser.configuration.package_data("mathtools-tagforms", TagForms::default, |t| t.forms.contains_key(&id));
    if !renew && exists {
        return Err(TexError::new("DuplicateTagForm", "Duplicate tag form: %1", &[&id]));
    }
    if renew && !exists {
        return Err(TexError::new("UndefinedTagForm", "Undefined tag form: %1", &[&id]));
    }
    let form = crate::ast::TagForm {
        left: form_text(parser, &left)?,
        right: form_text(parser, &right)?,
        format,
    };
    parser
        .configuration
        .package_data("mathtools-tagforms", TagForms::default, |t| t.forms.insert(id, form));
    null(parser)
}

/// `UseTagForm`: `\usetagform{name}` (`default` or empty: amsmath's).
pub fn use_tag_form(parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
    let id = parser.get_arg(name)?.trim().to_string();
    let known = parser.configuration.package_data("mathtools-tagforms", TagForms::default, |t| t.forms.contains_key(&id));
    if !id.is_empty() && id != "default" && !known {
        return Err(TexError::new("UndefinedTagForm", "Undefined tag form: %1", &[&id]));
    }
    parser.configuration.package_data("mathtools-tagforms", TagForms::default, |t| {
        t.current = (!id.is_empty() && (id != "default" || t.forms.contains_key("default"))).then_some(id);
    });
    null(parser)
}

/// `MacroWithTemplate`: newcommand's.
pub use crate::tex::newcommand::methods::macro_with_template;

/// A method not yet translated.
macro_rules! pending {
    ($($name:ident),* $(,)?) => {
        $(
            #[doc = concat!("`", stringify!($name), "`: not yet translated.")]
            pub fn $name(_parser: &mut TexParser<'_>, name: &str, _: &[Arg]) -> PResult {
                Err(TexError::new("NotYet", "%1 is not yet translated", &[name]))
            }
        )*
    };
}

pending!(aboxed, arrow_between_lines, flush_space_above, flush_space_below, handle_shove, make_aboxed_command, prescript, set_options, short_v_dots_within);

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

pending_env!(cases, mt_matrix, mt_multlined, mt_small_matrix, spread_lines);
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
    Node::GenFrac(Box::new(GenFrac {
        num: Node::Row(num),
        den: Node::Row(den),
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
    }))
}

/// mathtools' `\vdotswithin`: `vdots` centered in a box as wide as the
/// row `width`.
#[inline(never)]
fn vdots_within(width: Vec<Node>, vdots: Node) -> Node {
    let width = Node::Phantom {
        body: Box::new(Node::Row(width)),
        h: true,
        v: false,
    };
    Node::Row(vec![Node::CenterOver {
        base: Box::new(width),
        over: Box::new(vdots),
        class: AtomClass::Ord,
    }])
}
